use super::charts::{activity, Charts, Date, Share, PROGRESS, TOP};
use super::store::{both, has_profile};
use super::ultrastar::{IMPORTED, ROUNDS};
use super::*;
use crate::ContestKind;
use rusqlite::{params, types::ValueRef, OptionalExtension};
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum View {
    #[default]
    Overview,
    Highscores,
    Songs,
    Players,
    PlayerScores,
    /// Singers by the contests that they have won.
    Contestants,
    Contests,
    /// The table of one contest.
    Standings,
    History,
    Attempt,
    /// Artists by how often their songs were sung.
    Artists,
    /// Singers by their average score at each difficulty.
    Averages,
    /// Songs of the library that nobody has sung, see [`super::library_page`].
    NeverSung,
    /// Every result that comes from UltraStar, also those without a song.
    Imported,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub view: View,
    pub song: String,
    pub player: String,
    pub contest: String,
    pub attempt: String,
    pub search: String,
    pub category: String,
    pub difficulty: String,
    pub mode: String,
    pub since: i64,
    pub until: i64,
    pub version: i64,
    /// Only contests of this kind and in this state.
    pub kind: Option<ContestKind>,
    pub status: Option<ContestStatus>,
    /// The first row to read, out of all rows.
    pub first: usize,
    pub reverse: bool,
    pub sort_column: Option<usize>,
}
/// The last column of the records and of the history. Only duets fill it, and it
/// is left out when no result of the table belongs to a part.
const PART: &str = "Part";
impl Default for Query {
    fn default() -> Self {
        Self {
            view: View::Overview,
            song: String::new(),
            player: String::new(),
            contest: String::new(),
            attempt: String::new(),
            search: String::new(),
            category: String::new(),
            difficulty: String::new(),
            mode: String::new(),
            since: 0,
            until: i64::MAX,
            version: SCORING_VERSION,
            kind: None,
            status: None,
            first: 0,
            reverse: false,
            sort_column: None,
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Label(String),
    /// A team without a name. The display language supplies the label.
    TeamNumber(usize),
    Date(i64),
}
impl Cell {
    pub fn text(&self) -> String {
        match self {
            Self::Text(s) | Self::Label(s) => s.clone(),
            Self::TeamNumber(n) => format!("Team {n}"),
            Self::Date(t) => t.to_string(),
        }
    }
}
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub key: String,
    pub cells: Vec<Cell>,
    pub about: Subject,
}
#[derive(Clone, Debug, Default)]
pub struct Spotlight {
    pub name: String,
    pub detail: String,
    pub value: i64,
    /// The part of a duet in which the highest score was sung, otherwise 0.
    pub part: u8,
}
#[derive(Clone, Debug, Default)]
pub struct Page {
    pub headers: Vec<&'static str>,
    /// The place of the first of these rows among all of them.
    pub first: usize,
    pub rows: Vec<Row>,
    pub total: usize,
    /// The first of each: songs by plays, singers by performances, songs by points.
    pub highlights: Vec<Vec<Spotlight>>,
    pub summary: Vec<(&'static str, i64)>,
    pub charts: Box<Charts>,
    pub created: i64,
}

impl Page {
    /// Whether a result of the table belongs to a part of a duet.
    pub fn names_parts(&self) -> bool {
        self.headers.last() == Some(&PART)
    }
}

/// The singing history per song, by chart fingerprint.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongHistory(HashMap<String, SongPast>);

impl SongHistory {
    pub fn get(&self, key: &str) -> Option<&SongPast> {
        self.0.get(key)
    }
    pub fn insert(&mut self, key: String, past: SongPast) {
        self.0.insert(key, past);
    }
    /// What the statistics do with an edited chart, until they are read again.
    /// If the new key has a past already, only they can join the two, and only
    /// they can take a past apart.
    pub fn move_song(&mut self, change: &SongMove) {
        if change.shared || self.0.contains_key(&change.new) {
            return;
        }
        let Some(mut past) = self.0.remove(&change.old) else {
            return;
        };
        for records in [&mut past.best, &mut past.own] {
            change.conversion.convert(records);
        }
        self.0.insert(change.new.clone(), past);
    }
}

/// Best results per part and entry of `DIFFICULTIES`. A solo song uses part 0
/// only, a duet the parts 1 and 2.
pub type PartRecords = [[Option<BestResult>; 3]; 3];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongPast {
    /// Rounds that were sung to the end, here or in UltraStar.
    pub plays: u32,
    /// Best result of anybody.
    pub best: PartRecords,
    /// The same for the profile that was asked for.
    pub own: PartRecords,
}

impl SongPast {
    /// The best result at one difficulty, in a duet that of the better part.
    pub fn top(&self, level: usize) -> Option<&BestResult> {
        let results = self
            .best
            .iter()
            .filter_map(|part| part.get(level)?.as_ref());
        // Of equal results the first part wins.
        results.reduce(|best, next| if next.score > best.score { next } else { best })
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct BestResult {
    pub name: String,
    pub score: i64,
    /// 0 in a solo song, 1 or 2 in a duet.
    pub part: u8,
}

/// The best results of one song, best first, per entry of `DIFFICULTIES`.
pub type Leaders = [Vec<BestResult>; 3];

/// One singer in the ranking of a song.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Ranked {
    pub name: String,
    pub score: i64,
    /// When it was sung, in seconds since 1970. 0 is unknown.
    pub sung: i64,
}

/// All singers of one song, best first, per part (0 in a solo song) and entry of
/// `DIFFICULTIES`.
pub type Ranking = [[Vec<Ranked>; 3]; 3];

/// No list on a screen needs more singers.
const RANKED_MAX: usize = 1000;

/// Results that can hold a record: not those of a part that its song lost.
pub(super) const HOLDS_RECORD: &str = "(part!=2 OR song NOT IN (SELECT song FROM dissolved_duets))";

/// The results of all players that the filters of a page let through.
const RESULTS: &str = "SELECT a.id,a.song,a.title,a.artist,a.category,a.mode,a.started,a.ended,a.status,a.version,p.slot,p.player,p.name,p.difficulty,p.score,p.hit,p.scored,p.streak,p.initial,p.final,p.changed,p.part
    FROM attempts a JOIN known_performances p ON p.attempt=a.id
    WHERE COALESCE(a.ended,a.started)>=?1 AND COALESCE(a.ended,a.started)<?2
    AND (p.score IS NOT NULL OR a.status IN ('in_progress','interrupted'))
    AND (?3='' OR a.mode=?3) AND (?4='' OR p.difficulty=?4)
    AND (?5='' OR a.song=?5) AND (?6='' OR p.player=?6)
    AND (?7='' OR a.category=?7) AND (?8='' OR instr(lower(a.title||' '||a.artist||' '||p.name),lower(?8))>0)
    AND (?9=0 OR a.version=?9)";

/// The mode of the attempts of a contest `c`. The column has only two of them since 1.0.
const SUNG_AS: &str = "CASE c.kind WHEN 'teams' THEN 'sing' ELSE 'challenge' END";

impl Store {
    /// The best score that anybody reached in the song of
    /// `attempt` before, for every player of the attempt: same scoring rules,
    /// same part and same difficulty as the player, sung to the end. Results from
    /// UltraStar count, too.
    pub fn records_before(&self, attempt: &str) -> Result<Vec<Option<i64>>> {
        self.db
            .prepare(&format!(
                "SELECT (SELECT max(best) FROM ({} UNION ALL
                   SELECT (SELECT max(score) FROM ({IMPORTED}) WHERE song=now.song
                   AND part=own.part AND difficulty=own.initial)))
                 FROM ({}) own JOIN attempts now ON now.id=?1 ORDER BY own.slot",
                both(
                    "SELECT (SELECT max(p.score) FROM attempts a
                     JOIN performances p ON p.attempt=a.id WHERE a.song=now.song AND a.version=now.version AND a.id!=now.id
                     AND a.status='completed' AND p.hit IS NOT NULL AND p.part=own.part
                     AND p.difficulty=own.initial) AS best"
                ),
                both("SELECT slot,part,initial FROM performances WHERE attempt=?1"),
            ))
            .and_then(|mut records| records.query_map([attempt], |r| r.get(0))?.collect())
            .map_err(|e| e.to_string())
    }
    /// The best score of a song, by its fingerprint, and who sang it first:
    /// same rules, in one part (0 in a solo song) at one difficulty, results
    /// from UltraStar included.
    pub fn record_holder(
        &self,
        song: &str,
        part: u8,
        difficulty: &str,
    ) -> Result<Option<(i64, String)>> {
        self.db
            .query_row(
                &format!(
                    "{} UNION ALL SELECT score,name,ended,'',slot,1 FROM ({IMPORTED})
                     WHERE song=?1 AND part=?4 AND difficulty=?2
                     ORDER BY score DESC,imported,ended,id,slot LIMIT 1",
                    both(
                        "SELECT p.score AS score,p.name,a.ended AS ended,a.id AS id,p.slot AS slot,
                         0 AS imported FROM attempts a JOIN performances p ON p.attempt=a.id
                         WHERE a.song=?1 AND a.version=?3 AND a.status='completed'
                         AND p.hit IS NOT NULL AND p.part=?4 AND p.difficulty=?2"
                    )
                ),
                params![song, difficulty, SCORING_VERSION, part],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(|e| e.to_string())
    }
    /// What the song list tells about every song that was ever sung to the end,
    /// here or in UltraStar.
    pub fn song_history(&self, profile: Option<&str>) -> Result<SongHistory> {
        self.limited(|| self.read_songs(profile).map_err(|e| e.to_string()))
    }
    fn read_songs(&self, profile: Option<&str>) -> rusqlite::Result<SongHistory> {
        let mut history = SongHistory::default();
        let played = both(
            "SELECT 1 FROM performances p WHERE p.attempt=attempts.id AND p.score IS NOT NULL",
        );
        let mut plays = self
            .db
            .prepare(&format!(
                "SELECT song,sum(plays) FROM (
                   SELECT song,count(*) AS plays FROM attempts WHERE status='completed' AND EXISTS({played}) GROUP BY song
                   UNION ALL SELECT song,count(DISTINCT round) FROM ({ROUNDS})
                   WHERE song IS NOT NULL GROUP BY song) GROUP BY song"
            ))?;
        let mut rows = plays.query([])?;
        while let Some(row) = rows.next()? {
            history.0.entry(row.get(0)?).or_default().plays = row.get(1)?;
        }
        // A round with changed difficulties is no opponent for one without, so
        // "mixed" finds no place in the lists.
        let mut best = self.db.prepare(&format!(
            "SELECT song,difficulty,name,score,part FROM (
               SELECT song,part,difficulty,name,score,ROW_NUMBER() OVER(
                 PARTITION BY song,part,difficulty ORDER BY score DESC,imported,ended,id,slot) AS place
               FROM ({} UNION ALL
                 SELECT song,ended,'',slot,part,difficulty,name,score,1 FROM ({IMPORTED})
                 WHERE ?2 IS NULL OR player=?2)) WHERE place=1 AND {HOLDS_RECORD}",
            both(
                "SELECT a.song,a.ended,a.id,p.slot,p.part,p.difficulty,p.name,p.score,0 AS imported
                 FROM attempts a JOIN known_performances p ON p.attempt=a.id
                 WHERE a.status='completed' AND a.version=?1 AND p.hit IS NOT NULL
                 AND (?2 IS NULL OR p.player=?2)"
            ),
        ))?;
        let whose = [None, profile];
        for (own, who) in whose
            .iter()
            .enumerate()
            .filter(|(i, who)| *i == 0 || who.is_some())
        {
            let mut rows = best.query(params![super::SCORING_VERSION, who])?;
            while let Some(row) = rows.next()? {
                let difficulty: String = row.get(1)?;
                let level = crate::DIFFICULTIES.iter().position(|d| *d == difficulty);
                let Some(level) = level else { continue };
                let past = history.0.entry(row.get(0)?).or_default();
                let part: u8 = row.get(4)?;
                [&mut past.best, &mut past.own][own][usize::from(part)][level] = Some(BestResult {
                    name: row.get(2)?,
                    score: row.get(3)?,
                    part,
                });
            }
        }
        Ok(history)
    }
    /// The best singers of one song per entry of `DIFFICULTIES`, at most `count`
    /// each and everybody with their best result.
    /// Results from UltraStar stand here like all others.
    pub fn leaders(&self, song: &str, count: usize) -> Result<Leaders> {
        self.limited(|| self.read_leaders(song, count).map_err(|e| e.to_string()))
    }
    fn read_leaders(&self, song: &str, count: usize) -> rusqlite::Result<Leaders> {
        let mut leaders = Leaders::default();
        self.best_of_singers(song, "difficulty,player", |level, part, best| {
            if leaders[level].len() < count {
                leaders[level].push(BestResult {
                    name: best.name,
                    score: best.score,
                    part,
                });
            }
        })?;
        Ok(leaders)
    }
    /// Everybody who sang a song, with their best result in each part and at each
    /// difficulty.
    pub fn ranking(&self, song: &str) -> Result<Ranking> {
        self.limited(|| {
            let mut ranking = Ranking::default();
            let read = self.best_of_singers(song, "part,difficulty,player", |level, part, best| {
                let list = &mut ranking[usize::from(part.min(2))][level];
                if list.len() < RANKED_MAX {
                    list.push(best);
                }
            });
            read.map(|()| ranking).map_err(|e| e.to_string())
        })
    }
    /// The best result of a song for every group of `each`, best first, with its
    /// difficulty and its part.
    fn best_of_singers(
        &self,
        song: &str,
        each: &str,
        mut found: impl FnMut(usize, u8, Ranked),
    ) -> rusqlite::Result<()> {
        let mut results = self.db.prepare(&format!(
            "SELECT difficulty,name,score,part,coalesce(ended,0) FROM (
               SELECT *,ROW_NUMBER() OVER(
                 PARTITION BY {each}
                 ORDER BY score DESC,imported,ended,id,slot) AS place
               FROM ({} UNION ALL
                 SELECT song,ended,'',slot,part,difficulty,player,name,score,1
                 FROM ({IMPORTED}) WHERE song=?1) WHERE {HOLDS_RECORD}
             ) WHERE place=1 ORDER BY score DESC,imported,ended,id,slot",
            both(
                "SELECT a.song,a.ended,a.id,p.slot,p.part,p.difficulty,p.player,p.name,p.score,0 AS imported
                 FROM attempts a JOIN known_performances p ON p.attempt=a.id
                 WHERE a.song=?1 AND a.status='completed' AND a.version=?2 AND p.hit IS NOT NULL"
            ),
        ))?;
        let mut rows = results.query(params![song, super::SCORING_VERSION])?;
        while let Some(row) = rows.next()? {
            let difficulty: String = row.get(0)?;
            let level = crate::DIFFICULTIES.iter().position(|d| *d == difficulty);
            let Some(level) = level else { continue };
            let best = Ranked {
                name: row.get(1)?,
                score: row.get(2)?,
                sung: row.get(4)?,
            };
            found(level, row.get(3)?, best);
        }
        Ok(())
    }
    /// Run a read whose statements give up after two seconds.
    pub(super) fn limited<T>(&self, read: impl FnOnce() -> Result<T>) -> Result<T> {
        self.next_statement();
        let result = read();
        self.db.progress_handler(0, None::<fn() -> bool>);
        result
    }
    /// A page has many statements, and with many results each of them takes its time.
    fn next_statement(&self) {
        let deadline = Instant::now() + Duration::from_secs(2);
        self.db
            .progress_handler(1000, Some(move || Instant::now() > deadline));
    }
    pub fn query(&self, q: &Query) -> Result<Page> {
        if let Some((_, page)) = self.cache.borrow().iter().find(|(key, _)| key == q) {
            return Ok(page.clone());
        }
        let result = self.limited(|| self.query_inner(q));
        if let Ok(page) = &result {
            let mut cache = self.cache.borrow_mut();
            if cache.len() == 8 {
                cache.pop_front();
            }
            cache.push_back((q.clone(), page.clone()));
        }
        result
    }
    fn query_inner(&self, q: &Query) -> Result<Page> {
        let mut page = Page {
            created: self
                .db
                .query_row("SELECT created FROM meta", [], |r| r.get(0))
                .map_err(|e| e.to_string())?,
            ..Default::default()
        };
        // All filters are bound parameters. Search is literal, not SQL wildcards.
        let base=format!("WITH filtered AS (
          {}
        ), eligible AS (SELECT * FROM filtered WHERE status='completed' AND hit IS NOT NULL),
        records AS (SELECT * FROM eligible WHERE {HOLDS_RECORD}),
        imported AS (SELECT * FROM ({IMPORTED}) WHERE (?5='' OR song=?5) AND ended>=?1 AND ended<?2
          AND ?3='' AND (?4='' OR difficulty=?4) AND (?6='' OR player=?6) AND ?7='' AND ?9 IN (0,1)
          AND (?8='' OR instr(lower(title||' '||artist||' '||name),lower(?8))>0)),
        -- Everything from UltraStar, also what waits for its song.
        elsewhere AS (SELECT * FROM ({ROUNDS}) WHERE ended>=?1 AND ended<?2 AND ?3=''
          AND (?4='' OR difficulty=?4) AND (?5='' OR song=?5) AND (?6='' OR player=?6) AND ?7=''
          AND ?9 IN (0,1)
          AND (?8='' OR instr(lower(title||' '||artist||' '||name),lower(?8))>0)),
        -- What was sung in both games.
        sung AS (SELECT id AS round,song,song AS chart,title,artist,player,name,ended,score,difficulty,0 AS imported FROM eligible
          UNION ALL SELECT round,song,chart,title,artist,player,name,ended,score,difficulty,1 FROM elsewhere),
        -- Every round that came to its end, also one without a result that counts, as in the
        -- list of the songs.
        rounds AS (SELECT id AS round,song AS chart,song,title,artist,ended,hit IS NOT NULL AS counts,0 AS imported
          FROM filtered WHERE status='completed'
          UNION ALL SELECT round,chart,song,title,artist,ended,1,1 FROM elsewhere),
        -- Whoever is the best of all, wherever it was sung.
        best_of_all AS (SELECT song,player,part,title,artist,name,score,difficulty,ended,id,slot,0 AS imported
          FROM records WHERE difficulty!='mixed' OR ?4='mixed'
          UNION ALL SELECT song,player,part,title,artist,name,score,difficulty,ended,'',slot,1 FROM imported),
        -- What the rounds of the contests gave. A medley has neither a song nor rules. The
        -- cross join keeps the order: otherwise all turns get an index first.
        selected_turns AS MATERIALIZED (
          SELECT t.*,c.status FROM every_turn t CROSS JOIN every_contest c ON c.id=t.contest
          LEFT JOIN attempts a ON a.id=t.attempt
          WHERE t.ended>=?1 AND t.ended<?2 AND (?3='' OR ?3={SUNG_AS}) AND (?4='' OR t.difficulty=?4)
          AND (?5='' OR a.song=?5) AND (?6='' OR t.player=?6)
          AND (?7='' OR a.category=?7) AND (?8='' OR instr(lower(t.name),lower(?8))>0)
          AND (?9=0 OR coalesce(a.version,{SCORING_VERSION})=?9) AND (?12='' OR c.status=?12) AND (?13='' OR c.kind=?13)
        ) ", both(RESULTS));
        let (headers,body,order,date_columns,label_columns): (Vec<&'static str>,String,&str,Vec<usize>,Vec<usize>)=match q.view {
            View::Songs => (vec!["Rank","Song","Artist","Played","Performances","Last played"],
                "SELECT json_array(max(song),NULL,NULL,chart) AS key, RANK() OVER(ORDER BY count(DISTINCT round) DESC),coalesce(max(CASE imported WHEN 0 THEN title END),max(title)),coalesce(max(CASE imported WHEN 0 THEN artist END),max(artist)),count(DISTINCT round),sum(counts),nullif(max(ended),0) FROM rounds GROUP BY chart".into(),"4 DESC,2, key",vec![5],vec![]),
            View::Highscores if q.song.is_empty() => (
                vec!["Song","Artist","Player","Points","Difficulty","Date",PART],
                "SELECT json_array(song,player,CASE imported WHEN 0 THEN id||' '||slot ELSE '#'||slot END,song) AS key,title,artist,name,score,difficulty,ended,nullif(part,0) AS part FROM (SELECT *,ROW_NUMBER() OVER(PARTITION BY song,part ORDER BY score DESC,imported,ended,id,slot) AS winner FROM best_of_all) WHERE winner=1".into(),
                "lower(c0),lower(c1),7,key",vec![5],vec![4]),
            View::Highscores => {
                // A separate group for each part/difficulty/rules version. UltraStar has its own rules.
                (vec!["Rank","Player","Points","Difficulty","Rules","Date","Mode",PART],
                "WITH best_scores AS (SELECT player,part,difficulty,version,max(score) AS best FROM records GROUP BY player,part,difficulty,version) SELECT json_array(id,player,id||' '||slot,song) AS key,RANK() OVER(PARTITION BY part,difficulty,version ORDER BY score DESC),name,score,difficulty,version,ended,mode,nullif(part,0) AS part FROM (SELECT e.*,ROW_NUMBER() OVER(PARTITION BY e.player,e.part,e.difficulty,e.version ORDER BY e.ended,e.id) AS first FROM records e JOIN best_scores b ON b.player=e.player AND b.part=e.part AND b.difficulty=e.difficulty AND b.version=e.version AND b.best=e.score) WHERE first=1
                UNION ALL SELECT json_array(NULL,player,'#'||slot,song),RANK() OVER(PARTITION BY part,difficulty ORDER BY score DESC),name,score,difficulty,'UltraStar',ended,NULL,nullif(part,0) FROM (SELECT *,ROW_NUMBER() OVER(PARTITION BY player,part,difficulty ORDER BY score DESC,ended,slot) AS first FROM imported) WHERE first=1".into(),"8,5,4,3 DESC,6,key",vec![5],vec![3,6])
            }
            View::Players => (vec!["Rank","Player","Played","Songs","Last played"],
                "SELECT player AS key,RANK() OVER(ORDER BY count(*) DESC),max(name),count(*),count(DISTINCT chart),nullif(max(ended),0) FROM sung GROUP BY player".into(),"3 DESC,2,key",vec![4],vec![]),
            View::Artists => (vec!["Rank","Artist","Played","Songs","Performances","Last played"],
                "SELECT max(artist) AS key,RANK() OVER(ORDER BY count(DISTINCT round) DESC),coalesce(max(CASE imported WHEN 0 THEN artist END),max(artist)),count(DISTINCT round),count(DISTINCT chart),sum(counts),nullif(max(ended),0) FROM rounds WHERE trim(artist)!='' GROUP BY lower(trim(artist))".into(),"3 DESC,2,key",vec![5],vec![]),
            // Easy points are no match for hard ones, so every difficulty has its own ranks.
            View::Averages => (vec!["Rank","Player","Difficulty","Average","Best","Played","Songs"],
                "SELECT player AS key,RANK() OVER(PARTITION BY difficulty ORDER BY round(avg(score)) DESC),max(name),difficulty,CAST(round(avg(score)) AS INTEGER),max(score),count(*),count(DISTINCT chart) FROM sung WHERE difficulty!='mixed' OR ?4='mixed' GROUP BY player,difficulty".into(),"3,4 DESC,6 DESC,key",vec![],vec![2]),
            View::Imported => (vec!["Song","Artist","Player","Points","Difficulty","Date",PART],
                "SELECT json_array(song,player,'#'||line,chart) AS key,title,artist,name,score,difficulty,ended,nullif(track,0) AS part FROM elsewhere".into(),
                "c0,c1,c4,7,c3 DESC,c5,key",vec![5],vec![4]),
            View::NeverSung => return Err("this page is made from the library".into()),
            View::PlayerScores => (vec!["Difficulty","Rules","Played","Songs","Best","Average"],
                "SELECT '' AS key,difficulty,version,count(*),count(DISTINCT song),max(score),CAST(round(avg(score)) AS INTEGER) FROM eligible WHERE player=?6 AND ?6!='' GROUP BY player,difficulty,version
                UNION ALL SELECT '',difficulty,'UltraStar',count(*),count(DISTINCT chart),max(score),CAST(round(avg(score)) AS INTEGER) FROM elsewhere WHERE player=?6 AND ?6!='' GROUP BY difficulty".into(),"2,1,key",vec![],vec![0]),
            // Everybody who is left behind counts, so a round of three has two duels for each.
            View::Contestants => (vec!["Player","Participations","Finished","Wins","Shared wins","W / D / L","Win rate"],
                "SELECT o.player AS key,max(o.name),count(*),sum(o.status='completed'),count(w.player),coalesce(sum(w.shared),0),sum(o.beaten)||' / '||sum(o.drawn)||' / '||sum(o.lost),printf('%.1f%% (%d)',100.0*sum(o.beaten)/max(sum(o.beaten+o.drawn+o.lost),1),sum(o.beaten+o.drawn+o.lost))
                FROM (SELECT player,contest,max(name) AS name,max(status) AS status,sum(counted*beaten) AS beaten,sum(counted*drawn) AS drawn,sum(counted*lost) AS lost FROM selected_turns GROUP BY player,contest) o
                LEFT JOIN (SELECT contest,player,max(shared) AS shared FROM every_place WHERE rank=1 GROUP BY contest,player) w ON w.contest=o.contest AND w.player=o.player AND o.status='completed'
                GROUP BY o.player".into(),"4 DESC,2 DESC,1,key",vec![],vec![]),
            View::Contests => (vec!["Date","Mode","Status","Rounds","Players"],
                format!("SELECT c.id AS key,COALESCE(c.ended,c.started),c.kind,c.status,
                ((SELECT count(*) FROM contest_rounds r WHERE r.contest=c.id)+(SELECT count(*) FROM tournament_rounds r WHERE r.tournament=c.id))||coalesce(' / '||c.planned,''),
                (SELECT group_concat(name,', ') FROM (SELECT p.name FROM contest_people p WHERE p.contest=c.id AND p.since=(SELECT max(since) FROM contest_people l WHERE l.contest=c.id AND l.place=p.place)
                 UNION ALL SELECT name FROM tournament_players WHERE tournament=c.id))
                FROM every_contest c WHERE COALESCE(c.ended,c.started)>=?1 AND COALESCE(c.ended,c.started)<?2 AND (?3='' OR ?3={SUNG_AS}) AND (?12='' OR c.status=?12) AND (?13='' OR c.kind=?13)
                AND (?6='' OR c.id IN (SELECT contest FROM known_contest_people WHERE player=?6 UNION ALL SELECT tournament FROM known_tournament_players WHERE player=?6))
                AND (?8='' OR c.id IN (SELECT contest FROM contest_people WHERE instr(lower(name),lower(?8))>0 UNION ALL SELECT tournament FROM tournament_players WHERE instr(lower(name),lower(?8))>0))
                AND ((?4='' AND ?5='' AND ?7='' AND ?9 IN (0,1)) OR c.id IN (SELECT contest FROM selected_turns))"),"1 DESC,key",vec![0],vec![1,2]),
            // Only a running table can be ordered by points in the absence of final ranks.
            // A board or a bracket has no such order, nor does a contest without a winner.
            // In a contest of teams everybody has the points of the team, and else the own values.
            View::Standings => {
                let teams: bool = self.db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM contest_teams WHERE contest=?1)",
                    [&q.contest], |row| row.get(0),
                ).map_err(|e| e.to_string())?;
                let mut headers = vec!["Rank","Player","Played","W / D / L","Difference","Points"];
                // Text includes numeric names chosen by the players. Only a fallback is an integer.
                let team = if teams {
                    headers.insert(2, "Team");
                    "coalesce((SELECT nullif(t.name,'') FROM contest_teams t WHERE t.contest=?10 AND t.team=results.team),team+1),"
                } else {
                    ""
                };
                (headers, format!("SELECT player AS key,COALESCE(rank,CASE WHEN EXISTS (SELECT 1 FROM every_contest WHERE id=?10
                    AND kind IN ('single','league','teams') AND status IN ('paused','in_progress'))
                    THEN CASE WHEN team IS NULL THEN RANK() OVER best ELSE DENSE_RANK() OVER best END END),name,{team}played,beaten||' / '||drawn||' / '||lost,own,points
                FROM (SELECT player,name,team,rank,count(number) AS played,coalesce(sum(beaten),0) AS beaten,coalesce(sum(drawn),0) AS drawn,coalesce(sum(lost),0) AS lost,coalesce(sum(difference),0) AS own,
                 sum(coalesce(sum(difference),0)) OVER side AS difference,sum(coalesce(sum(award),0)) OVER side AS points
                 FROM (SELECT p.*,t.number,t.beaten,t.drawn,t.lost,t.difference,t.award FROM every_place p LEFT JOIN every_turn t ON t.contest=?10 AND t.place=p.place WHERE p.contest=?10)
                 GROUP BY place WINDOW side AS (PARTITION BY coalesce(team,-1-place))) results
                WINDOW best AS (ORDER BY points DESC,difference DESC)"),"1,2,key",vec![],vec![])
            },
            // The page about a singer or a song also lists what comes from UltraStar.
            _ => (vec!["Player","Song","Points","Difficulty","Mode","Status","Date",PART],
                "SELECT json_array(id,player,id||' '||slot,song) AS key,name,title,CASE WHEN status='completed' AND hit IS NULL THEN NULL ELSE score END,difficulty,mode,status,COALESCE(ended,started),nullif(part,0) AS part FROM filtered WHERE (?11='' OR id=?11) AND (?10='' OR id IN (SELECT attempt FROM contest_rounds WHERE contest=?10 AND attempt IS NOT NULL UNION ALL SELECT attempt FROM tournament_rounds WHERE tournament=?10))
                UNION ALL SELECT json_array(NULL,player,'#'||line,chart),name,title,score,difficulty,'UltraStar','completed',nullif(ended,0),nullif(track,0) FROM elsewhere WHERE ?10='' AND ?11='' AND (?5!='' OR ?6!='')".into(),"7 DESC,key,1",vec![6],vec![3,4,5]),
        };
        page.headers = headers;
        let args = params![
            q.since,
            q.until,
            q.mode,
            q.difficulty,
            q.song,
            q.player,
            q.category,
            q.search,
            q.version,
            q.contest,
            q.attempt,
            q.status.map_or("", ContestStatus::code),
            q.kind.map_or("", ContestKind::code)
        ];
        // SQLite requires every numbered binding to exist, including unused detail filters.
        let prefix = format!("{base}, bounds AS (SELECT ?10,?11,?12,?13) ");
        let aliases = (0..page.headers.len())
            .map(|i| format!("c{i}"))
            .collect::<Vec<_>>()
            .join(",");
        let parted = page.names_parts();
        let duets = if parted {
            format!("count(c{})>0", page.headers.len() - 1)
        } else {
            "0".into()
        };
        // The bars of all pages have one scale.
        let played = page.headers.iter().position(|h| *h == "Played");
        let most_played = match played {
            Some(i) => format!("coalesce(max(c{i}),0)"),
            None => "0".into(),
        };
        let data = format!("{prefix}, data(key,{aliases}) AS ({body})");
        let count_sql = format!("{data} SELECT count(*),{duets},{most_played} FROM data");
        let count = |page: &mut Page| -> Result<bool> {
            let duets;
            (page.total, duets, page.charts.most_played) = self
                .db
                .query_row(&count_sql, args, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| e.to_string())?;
            Ok(duets)
        };
        // A list that is read as a whole counts itself. That saves half of the time.
        let counted = parted || q.first > 0;
        if counted && !count(&mut page)? && parted {
            // Whoever sings no duets reads no empty column.
            page.headers.pop();
        }
        let order = order
            .split(',')
            .map(|part| {
                let mut parts = part.split_whitespace();
                let first = parts.next().unwrap_or("key");
                let col = first
                    .parse::<usize>()
                    .map(|n| format!("c{}", n - 1))
                    .unwrap_or_else(|_| first.into());
                format!("{} {}", col, parts.next().unwrap_or("ASC"))
            })
            .collect::<Vec<_>>()
            .join(",");
        let order = q
            .sort_column
            .filter(|&i| i < page.headers.len())
            .map(|i| match page.headers[i] {
                // Texts that begin with the number to sort by.
                "W / D / L" | "Win rate" | "Rounds" => format!("c{i}+0,key"),
                "Song" | "Artist" | "Player" | "Players" | "Team" => format!("lower(c{i}),key"),
                _ => format!("c{i},key"),
            })
            .unwrap_or(order);
        let order = if q.reverse {
            order
                .split(',')
                .map(|part| {
                    let mut p = part.split_whitespace();
                    format!(
                        "{} {}",
                        p.next().unwrap(),
                        if p.next() == Some("DESC") {
                            "ASC"
                        } else {
                            "DESC"
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join(",")
        } else {
            order
        };
        // Parts of a list are read one after the other. So equal rows need an order, too.
        let ties = (0..page.headers.len()).map(|i| format!(",c{i}"));
        let ties: String = std::iter::once(",key".into()).chain(ties).collect();
        let data_sql = format!(
            "{data} SELECT * FROM data ORDER BY {order}{ties} LIMIT {ROWS_READ} OFFSET {}",
            q.first.min(i64::MAX as usize)
        );
        page.first = q.first;
        self.next_statement();
        let mut stmt = self.db.prepare(&data_sql).map_err(|e| e.to_string())?;
        let columns = page.headers.len();
        let rows = stmt
            .query_map(args, |r| {
                let key = r.get::<_, Option<String>>(0)?.unwrap_or_default();
                let mut about = Subject::default();
                let (key, profile) = if key.starts_with('[') {
                    // What Enter opens, the singer, the result and the song.
                    let ids: Vec<Option<String>> = serde_json::from_str(&key).unwrap_or_default();
                    let id = |at: usize| ids.get(at).cloned().flatten();
                    about.result = id(2).as_deref().and_then(ResultId::parse);
                    about.song = id(3).unwrap_or_default();
                    (id(0).unwrap_or_default(), id(1))
                } else {
                    let profile = if matches!(
                        q.view,
                        View::Players | View::Averages | View::Contestants | View::Standings
                    ) && !key.is_empty()
                    {
                        Some(key.clone())
                    } else {
                        None
                    };
                    (key, profile)
                };
                about.singer = profile.clone().unwrap_or_default();
                let mut cells = Vec::with_capacity(columns);
                for i in 0..columns {
                    let cell = if date_columns.contains(&i) {
                        match r.get::<_, Option<i64>>(i + 1)? {
                            // An old file of UltraStar knows no dates.
                            None | Some(0) => Cell::Text("—".into()),
                            Some(date) => Cell::Date(date),
                        }
                    } else if page.headers[i] == "Team"
                        && matches!(r.get_ref(i + 1)?, ValueRef::Integer(_))
                    {
                        Cell::TeamNumber(r.get(i + 1)?)
                    } else {
                        let value = match r.get_ref(i + 1)? {
                            ValueRef::Null => "—".into(),
                            ValueRef::Integer(v) => v.to_string(),
                            ValueRef::Real(v) => format!("{v:.1}"),
                            ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                            ValueRef::Blob(_) => "—".into(),
                        };
                        if q.view == View::Contests && page.headers[i] == "Mode" {
                            match ContestKind::from_code(&value) {
                                Some(kind) => Cell::Label(kind.title().into()),
                                None => Cell::Text(value),
                            }
                        } else if label_columns.contains(&i) {
                            Cell::Label(value)
                        } else {
                            Cell::Text(value)
                        }
                    };
                    cells.push(cell);
                }
                Ok((Row { key, cells, about }, profile))
            })
            .map_err(|e| e.to_string())?;
        let identified = rows
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|e| e.to_string())?;
        for (mut row, profile) in identified {
            if let (Some(id), Some(column)) =
                (profile, page.headers.iter().position(|h| *h == "Player"))
            {
                if let Cell::Text(name) = &mut row.cells[column] {
                    self.tell_apart(&id, name)?;
                }
            }
            page.rows.push(row);
        }
        if !counted && page.rows.len() == ROWS_READ {
            self.next_statement();
            count(&mut page)?;
        } else if !counted {
            page.total = page.rows.len();
            let played = page.rows.iter().filter_map(|row| row.cells.get(played?));
            let most = played.filter_map(|cell| cell.text().parse().ok()).max();
            page.charts.most_played = most.unwrap_or(0);
        }
        if q.view == View::Overview {
            self.next_statement();
            let summary_sql=format!("{prefix} SELECT count(DISTINCT round),coalesce(sum(counts),0),(SELECT count(DISTINCT player) FROM sung),count(DISTINCT chart) FROM rounds");
            page.summary = self
                .db
                .query_row(&summary_sql, args, |r| {
                    Ok(vec![
                        ("Song plays", r.get(0)?),
                        ("Performances", r.get(1)?),
                        ("Players", r.get(2)?),
                        ("Songs", r.get(3)?),
                    ])
                })
                .map_err(|e| e.to_string())?;
            self.next_statement();
            let completed_sql=format!("{prefix} SELECT count(*) FROM every_contest c WHERE c.status='completed' AND c.ended>=?1 AND c.ended<?2 AND (?3='' OR ?3={SUNG_AS}) AND ((?4='' AND ?5='' AND ?6='' AND ?7='' AND ?8='' AND ?9 IN (0,1)) OR c.id IN (SELECT contest FROM selected_turns))");
            let completed = self
                .db
                .query_row(&completed_sql, args, |r| r.get(0))
                .map_err(|e| e.to_string())?;
            page.summary.push(("Finished", completed));
            self.next_statement();
            let elsewhere: i64 = self
                .db
                .query_row(
                    &format!("{prefix} SELECT count(*) FROM elsewhere"),
                    args,
                    |r| r.get(0),
                )
                .map_err(|e| e.to_string())?;
            if elsewhere > 0 {
                page.summary.push(("Results from UltraStar", elsewhere));
            }
            self.next_statement();
            self.read_overview(&prefix, args, q, &mut page.charts)
                .map_err(|e| e.to_string())?;
            for (index,body) in [
                "SELECT coalesce(max(CASE imported WHEN 0 THEN title END),max(title)) AS shown,max(artist),count(DISTINCT round) AS plays,NULL,0 FROM rounds GROUP BY chart ORDER BY plays DESC,shown,chart",
                "SELECT max(name),'',count(*) AS plays,player,0 FROM sung GROUP BY player ORDER BY plays DESC,max(name),player",
                "SELECT title,name,score,player,part FROM (SELECT *,ROW_NUMBER() OVER(PARTITION BY song ORDER BY score DESC,imported,ended,id,slot) AS place FROM best_of_all) WHERE place=1 ORDER BY score DESC,imported,ended,id,slot",
            ].iter().enumerate() {
                self.next_statement();
                let sql = format!("{prefix} {body} LIMIT {TOP}");
                let mut statement = self.db.prepare(&sql).map_err(|e| e.to_string())?;
                let mut rows = statement.query(args).map_err(|e| e.to_string())?;
                let mut highlights = Vec::new();
                while let Some(row) = rows.next().map_err(|e| e.to_string())? {
                    let profile: Option<String> = row.get(3).map_err(|e| e.to_string())?;
                    let mut item = Spotlight { name: row.get(0).map_err(|e| e.to_string())?, detail: row.get(1).map_err(|e| e.to_string())?, value: row.get(2).map_err(|e| e.to_string())?, part: row.get(4).map_err(|e| e.to_string())? };
                    if let Some(id) = profile {
                        let name = if index==1 { &mut item.name } else { &mut item.detail };
                        self.tell_apart(&id, name)?;
                    }
                    highlights.push(item);
                }
                page.highlights.push(highlights);
            }
        }
        let of_singer = matches!(q.view, View::History | View::PlayerScores);
        if of_singer && !q.player.is_empty() && q.contest.is_empty() {
            let sql = format!(
                "{prefix} SELECT ended,score FROM sung WHERE ended>0 ORDER BY ended DESC,round DESC LIMIT {PROGRESS}"
            );
            self.next_statement();
            let newest = self.db.prepare(&sql).and_then(|mut newest| {
                newest
                    .query_map(args, |r| Ok((r.get(0)?, r.get(1)?)))?
                    .collect::<rusqlite::Result<Vec<_>>>()
            });
            page.charts.progress = newest.map_err(|e| e.to_string())?;
            page.charts.progress.reverse();
        }
        Ok(page)
    }
    /// Profiles with the same name need more than the name.
    fn tell_apart(&self, singer: &str, name: &mut String) -> Result<()> {
        if !has_profile(singer) {
            return Ok(());
        }
        let sql = "SELECT EXISTS(SELECT 1 FROM players WHERE name=?1 AND id!=?2)";
        let twice = self
            .db
            .query_row(sql, [name.as_str(), singer], |r| r.get(0));
        if twice.map_err(|e| e.to_string())? {
            *name = format!("{} · {}", short_id(singer), name);
        }
        Ok(())
    }
    /// When was sung, and how many points there were.
    fn read_overview(
        &self,
        prefix: &str,
        args: &[&dyn rusqlite::ToSql],
        q: &Query,
        charts: &mut Charts,
    ) -> rusqlite::Result<()> {
        let results = "(SELECT ended,score,0 AS imported FROM eligible
            UNION ALL SELECT ended,score,1 FROM elsewhere)";
        // Old files of UltraStar know no dates, and a clock that was wrong knows the year
        // 2099. One such column would leave no room for the others.
        let tomorrow = now() + 24 * 3600;
        let mut statement = self.db.prepare(&format!(
            "{prefix} SELECT date(ended,'unixepoch','localtime') AS day,imported,count(*)
             FROM {results} WHERE ended>0 AND ended<{tomorrow} GROUP BY day,imported ORDER BY day"
        ))?;
        let mut rows = statement.query(args)?;
        let mut days: Vec<(Date, Share)> = Vec::new();
        while let Some(row) = rows.next()? {
            let day: Option<String> = row.get(0)?;
            let Some(day) = day.as_deref().and_then(Date::parse) else {
                continue;
            };
            if days.last().is_none_or(|(last, _)| *last != day) {
                days.push((day, Share::default()));
            }
            if let Some((_, share)) = days.last_mut() {
                share.add(row.get(1)?, row.get(2)?);
            }
        }
        let range = if q.since > 0 && q.until < i64::MAX {
            let local = |time: i64| -> rusqlite::Result<Option<Date>> {
                let sql = "SELECT date(?1,'unixepoch','localtime')";
                let day: Option<String> = self.db.query_row(sql, [time], |r| r.get(0))?;
                Ok(day.as_deref().and_then(Date::parse))
            };
            local(q.since)?.zip(local(q.until - 1)?)
        } else {
            None
        };
        charts.activity = activity(&days, range);
        self.next_statement();
        let mut statement = self.db.prepare(&format!(
            "{prefix} SELECT max(0,min(score/1000,9)) AS thousand,imported,count(*)
             FROM {results} GROUP BY thousand,imported"
        ))?;
        let mut rows = statement.query(args)?;
        while let Some(row) = rows.next()? {
            let thousand: usize = row.get(0)?;
            charts.points[thousand].add(row.get(1)?, row.get(2)?);
        }
        Ok(())
    }
}
