use super::charts::{activity, Charts, Date, Share, PROGRESS, TOP};
use super::store::{both, has_profile};
use super::ultrastar::{IMPORTED, ROUNDS};
use super::*;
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
    Party,
    Tournaments,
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
    pub tournament: String,
    pub attempt: String,
    pub search: String,
    pub category: String,
    pub difficulty: String,
    pub mode: String,
    pub since: i64,
    pub until: i64,
    pub version: i64,
    pub completed_only: bool,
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
            tournament: String::new(),
            attempt: String::new(),
            search: String::new(),
            category: String::new(),
            difficulty: String::new(),
            mode: String::new(),
            since: 0,
            until: i64::MAX,
            version: SCORING_VERSION,
            completed_only: false,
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
    Date(i64),
}
impl Cell {
    pub fn text(&self) -> String {
        match self {
            Self::Text(s) | Self::Label(s) => s.clone(),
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
    AND (?3='' OR a.mode=?3) AND (?4='' OR p.difficulty=?4)
    AND (?5='' OR a.song=?5) AND (?6='' OR p.player=?6)
    AND (?7='' OR a.category=?7) AND (?8='' OR instr(lower(a.title||' '||a.artist||' '||p.name),lower(?8))>0)
    AND (?9=0 OR a.version=?9)";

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
        let mut plays = self
            .db
            .prepare(&format!(
                "SELECT song,sum(plays) FROM (
                   SELECT song,count(*) AS plays FROM attempts WHERE status='completed' GROUP BY song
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
        -- A duel has two players, so the first table knows both.
        round_scores AS (
          SELECT r.tournament,r.number,r.attempt,t.status AS tournament_status,t.ended AS tournament_ended,
          tp.slot AS roster,tp.player,tp.name,tp.rank, p.score,op.score AS opponent,(p.hit IS NOT NULL OR own.won IS NOT NULL) AS counted,
          COALESCE(own.won,p.score>=op.score) AS won,COALESCE(rival.won,op.score>=p.score) AS rival,
          a.ended, a.song,a.category,a.version,p.difficulty
          FROM tournament_rounds r JOIN tournaments t ON t.id=r.tournament
          JOIN attempts a ON a.id=r.attempt
          JOIN performances p ON p.attempt=r.attempt
          JOIN performances op ON op.attempt=r.attempt AND op.slot!=p.slot
          JOIN known_tournament_players tp ON tp.tournament=r.tournament AND tp.slot=CASE p.slot WHEN 0 THEN r.first ELSE r.second END
          LEFT JOIN contest_results own ON own.attempt=p.attempt AND own.slot=p.slot
          LEFT JOIN contest_results rival ON rival.attempt=op.attempt AND rival.slot=op.slot
        ), selected_rounds AS (
          SELECT * FROM round_scores WHERE ended>=?1 AND ended<?2
          AND (?3='' OR ?3='challenge') AND (?4='' OR difficulty=?4)
          AND (?5='' OR song=?5) AND (?6='' OR player=?6)
          AND (?7='' OR category=?7) AND (?8='' OR instr(lower(name),lower(?8))>0)
          AND (?9=0 OR version=?9) AND (?12=0 OR tournament_status='completed')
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
            View::Party => (vec!["Player","Participations","Finished","Wins","Shared wins","W / D / L","Win rate"],
                "SELECT player AS key,max(name),count(DISTINCT tournament),count(DISTINCT CASE WHEN tournament_status='completed' THEN tournament END), count(DISTINCT CASE WHEN tournament_status='completed' AND rank=1 THEN tournament END), count(DISTINCT CASE WHEN tournament_status='completed' AND rank=1 AND (SELECT count(*) FROM tournament_players tp WHERE tp.tournament=s.tournament AND tp.rank=1)>1 THEN tournament END),sum(counted AND won AND NOT rival)||' / '||sum(counted AND won AND rival)||' / '||sum(counted AND NOT won),printf('%.1f%% (%d)',100.0*sum(counted AND won AND NOT rival)/max(sum(counted),1),sum(counted)) FROM selected_rounds s GROUP BY player".into(),"4 DESC,2 DESC,1,key",vec![],vec![]),
            View::Tournaments => (vec!["Date","Status","Rounds","Players"],
                "SELECT t.id AS key,COALESCE(t.ended,t.started),t.status,(SELECT count(*) FROM tournament_rounds r WHERE r.tournament=t.id)||' / '||t.planned,(SELECT group_concat(name,', ') FROM tournament_players tp WHERE tp.tournament=t.id) FROM tournaments t WHERE COALESCE(t.ended,t.started)>=?1 AND COALESCE(t.ended,t.started)<?2 AND (?3='' OR ?3='challenge') AND (?12=0 OR t.status='completed') AND (?6='' OR EXISTS(SELECT 1 FROM known_tournament_players p WHERE p.tournament=t.id AND p.player=?6)) AND (?8='' OR EXISTS(SELECT 1 FROM tournament_players p WHERE p.tournament=t.id AND instr(lower(p.name),lower(?8))>0)) AND ((?4='' AND ?5='' AND ?7='' AND ?9 IN (0,1)) OR EXISTS(SELECT 1 FROM selected_rounds r WHERE r.tournament=t.id))".into(),"1 DESC,key",vec![0],vec![1]),
            View::Standings => (vec!["Rank","Player","Played","W / D / L","Difference","Points"],
                "SELECT p.player AS key,COALESCE(p.rank,RANK() OVER(ORDER BY COALESCE(sum(2*(r.won AND NOT r.rival)+(r.won AND r.rival)),0) DESC,COALESCE(sum(r.score-r.opponent),0) DESC)),p.name,count(r.number),COALESCE(sum(r.won AND NOT r.rival),0)||' / '||COALESCE(sum(r.won AND r.rival),0)||' / '||COALESCE(sum(NOT r.won),0),COALESCE(sum(r.score-r.opponent),0),COALESCE(sum(2*(r.won AND NOT r.rival)+(r.won AND r.rival)),0) FROM known_tournament_players p LEFT JOIN round_scores r ON r.tournament=p.tournament AND r.roster=p.slot WHERE p.tournament=?10 GROUP BY p.slot".into(),"1,2,key",vec![],vec![]),
            // The page about a singer or a song also lists what comes from UltraStar.
            _ => (vec!["Player","Song","Points","Difficulty","Mode","Status","Date",PART],
                "SELECT json_array(id,player,id||' '||slot,song) AS key,name,title,CASE WHEN status='completed' AND hit IS NULL THEN NULL ELSE score END,difficulty,mode,status,COALESCE(ended,started),nullif(part,0) AS part FROM filtered WHERE (?11='' OR id=?11) AND (?10='' OR id IN (SELECT attempt FROM tournament_rounds WHERE tournament=?10))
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
            q.tournament,
            q.attempt,
            q.completed_only
        ];
        // SQLite requires every numbered binding to exist, including unused detail filters.
        let prefix = format!("{base}, bounds AS (SELECT ?10,?11,?12) ");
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
        let most_played = match page.headers.iter().position(|h| *h == "Played") {
            Some(i) => format!("coalesce(max(c{i}),0)"),
            None => "0".into(),
        };
        let data = format!("{prefix}, data(key,{aliases}) AS ({body})");
        let count_sql = format!("{data} SELECT count(*),{duets},{most_played} FROM data");
        let (total, duets): (usize, bool);
        (total, duets, page.charts.most_played) = self
            .db
            .query_row(&count_sql, args, |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?;
        page.total = total;
        if parted && !duets {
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
                "Song" | "Artist" | "Player" | "Players" => format!("lower(c{i}),key"),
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
                        View::Players | View::Averages | View::Party | View::Standings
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
                    } else {
                        let value = match r.get_ref(i + 1)? {
                            ValueRef::Null => "—".into(),
                            ValueRef::Integer(v) => v.to_string(),
                            ValueRef::Real(v) => format!("{v:.1}"),
                            ValueRef::Text(t) => String::from_utf8_lossy(t).into_owned(),
                            ValueRef::Blob(_) => "—".into(),
                        };
                        if label_columns.contains(&i) {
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
            let completed_sql=format!("{prefix} SELECT count(DISTINCT t.id) FROM tournaments t WHERE t.status='completed' AND t.ended>=?1 AND t.ended<?2 AND (?3='' OR ?3='challenge') AND ((?4='' AND ?5='' AND ?6='' AND ?7='' AND ?8='' AND ?9 IN (0,1)) OR EXISTS(SELECT 1 FROM selected_rounds r WHERE r.tournament=t.id))");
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
        if of_singer && !q.player.is_empty() && q.tournament.is_empty() {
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
