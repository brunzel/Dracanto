//! The statements of the released Dracanto 1.0.0, word for word (tag `v1.0.0`,
//! `store.rs` and `query.rs`; its `schema.sql` is beside this file). That
//! release has to go on reading and writing the file of later ones, so these
//! texts never change.
use super::released_1_4_2::Tournament;
use super::Person;
use rusqlite::{params, Connection, Params};
use std::path::Path;

const SCHEMA: &str = include_str!("schema_1_0.sql");
const OPEN: &str = "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA cache_size=-4096; PRAGMA wal_autocheckpoint=256;";
const INTERRUPT: &str = "BEGIN IMMEDIATE; UPDATE attempts SET status='interrupted' WHERE status='in_progress'; UPDATE tournaments SET status='interrupted' WHERE status='in_progress'; COMMIT;";
const PROFILES: &str = "SELECT p.id,p.name FROM players p
            WHERE instr(lower(p.name),lower(?1))>0 AND (?4 OR NOT EXISTS(SELECT 1 FROM deleted_profiles d WHERE d.player=p.id))
            ORDER BY max(
                coalesce((SELECT max(a.started) FROM performances f JOIN attempts a ON a.id=f.attempt WHERE f.player=p.id),0),
                coalesce((SELECT max(t.started) FROM tournament_players r JOIN tournaments t ON t.id=r.tournament WHERE r.player=p.id),0)
            ) DESC, p.created DESC, lower(p.name), p.id LIMIT ?3 OFFSET ?2";
const DELETE_PROFILE: &str =
    "INSERT OR IGNORE INTO deleted_profiles(player) SELECT id FROM players WHERE id=?1";
const IS_DELETED: &str = "SELECT EXISTS(SELECT 1 FROM deleted_profiles WHERE player=?1)";
const START_PAYLOAD: &str = "SELECT start_payload FROM attempts WHERE id=?1";
const ADD_SONG: &str = "INSERT OR IGNORE INTO songs VALUES (?1,?2,?3)";
const ADD_ATTEMPT: &str =
    "INSERT INTO attempts VALUES (?1,?2,?3,?4,?5,?6,?7,NULL,'in_progress',?8,?9,NULL)";
const ADD_PERFORMANCE: &str = "INSERT INTO performances(attempt,slot,player,name,initial,final,difficulty) VALUES (?1,?2,?3,?4,?5,?5,?5)";
const FINISH_PAYLOAD: &str = "SELECT finish_payload FROM attempts WHERE id=?1";
const COUNT_PERFORMANCES: &str = "SELECT count(*) FROM performances WHERE attempt=?1";
const FINISH_ATTEMPT: &str = "UPDATE attempts SET status=?2,ended=?3,finish_payload=?4 WHERE id=?1";
const FINISH_PERFORMANCE: &str = "UPDATE performances SET final=?3,changed=?4,difficulty=CASE WHEN ?4 THEN 'mixed' ELSE initial END,score=?5,hit=?6,scored=?7,streak=?8 WHERE attempt=?1 AND slot=?2";
const TOURNAMENT_STATUS: &str = "SELECT planned,status FROM tournaments WHERE id=?1";
const COUNT_ROUNDS: &str = "SELECT count(*) FROM tournament_rounds WHERE tournament=?1";
const ROSTER_MATCHES: &str = "SELECT p.player IS t.player AND p.name=t.name FROM performances p JOIN tournament_players t ON t.tournament=?1 AND t.slot=?2 WHERE p.attempt=?3 AND p.slot=?4";
const ADD_ROUND: &str = "INSERT INTO tournament_rounds VALUES (?1,?2,?3,?4,?5,?6,?7)";
const COUNT_ROSTER: &str = "SELECT count(*) FROM tournament_players WHERE tournament=?1";
const SET_RANK: &str = "UPDATE tournament_players SET rank=?3 WHERE tournament=?1 AND slot=?2";
const FINISH_TOURNAMENT: &str = "UPDATE tournaments SET status='completed',ended=?2 WHERE id=?1";
const TOURNAMENT_PAYLOAD: &str = "SELECT payload FROM tournaments WHERE id=?1";
const ADD_TOURNAMENT: &str = "INSERT INTO tournaments VALUES (?1,?2,NULL,?3,'in_progress',1,?4)";
const ADD_ROSTER: &str = "INSERT INTO tournament_players VALUES (?1,?2,?3,?4,NULL)";
const LEAVE: &str =
    "UPDATE tournaments SET status='aborted',ended=?2 WHERE id=?1 AND status='in_progress'";
const ADD_PLAYER: &str = "INSERT OR IGNORE INTO players VALUES (?1,?2,?3)";
const PLAYER_NAME: &str = "SELECT name FROM players WHERE id=?1";
const RECORDS_BEFORE: &str =
    "SELECT (SELECT max(p.score) FROM attempts a JOIN performances p ON p.attempt=a.id
                   WHERE a.song=now.song AND a.version=now.version AND a.id!=now.id
                   AND a.status='completed' AND p.hit IS NOT NULL AND p.difficulty=own.initial)
                 FROM performances own JOIN attempts now ON now.id=own.attempt
                 WHERE now.id=?1 ORDER BY own.slot";
const RECORD_HOLDER: &str =
    "SELECT p.score,p.name FROM attempts a JOIN performances p ON p.attempt=a.id
                 WHERE a.song=?1 AND a.version=?3 AND a.status='completed' AND p.hit IS NOT NULL
                 AND p.difficulty=?2 ORDER BY p.score DESC,a.ended,a.id,p.slot LIMIT 1";
const PLAYS: &str = "SELECT song,count(*) FROM attempts WHERE status='completed' GROUP BY song";
const BEST_RESULTS: &str = "SELECT song,difficulty,name,score FROM (
               SELECT a.song,p.difficulty,p.name,p.score,ROW_NUMBER() OVER(
                 PARTITION BY a.song,p.difficulty ORDER BY p.score DESC,a.ended,a.id,p.slot) AS place
               FROM attempts a JOIN performances p ON p.attempt=a.id
               WHERE a.status='completed' AND a.version=?1 AND p.hit IS NOT NULL
               AND (?2 IS NULL OR p.player=?2)) WHERE place=1";
const CREATED: &str = "SELECT created FROM meta";
const BASE: &str = "WITH filtered AS (
          SELECT a.id,a.song,a.title,a.artist,a.category,a.mode,a.started,a.ended,a.status,a.version,p.slot,p.player,p.name,p.difficulty,p.score,p.hit,p.scored,p.streak,p.initial,p.final,p.changed
          FROM attempts a JOIN performances p ON p.attempt=a.id
          WHERE COALESCE(a.ended,a.started)>=?1 AND COALESCE(a.ended,a.started)<?2
          AND (?3='' OR a.mode=?3) AND (?4='' OR p.difficulty=?4)
          AND (?5='' OR a.song=?5) AND (?6='' OR p.player=?6)
          AND (?7='' OR a.category=?7) AND (?8='' OR instr(lower(a.title||' '||a.artist||' '||p.name),lower(?8))>0)
          AND (?9=0 OR a.version=?9)
        ), eligible AS (SELECT * FROM filtered WHERE status='completed' AND hit IS NOT NULL),
        round_scores AS (
          SELECT r.tournament,r.number,r.attempt,t.status AS tournament_status,t.ended AS tournament_ended,
          tp.slot AS roster,tp.player,tp.name,tp.rank, p.score,op.score AS opponent,p.hit IS NOT NULL AS counted,
          a.ended, a.song,a.category,a.version,p.difficulty
          FROM tournament_rounds r JOIN tournaments t ON t.id=r.tournament
          JOIN attempts a ON a.id=r.attempt
          JOIN performances p ON p.attempt=r.attempt
          JOIN performances op ON op.attempt=r.attempt AND op.slot!=p.slot
          JOIN tournament_players tp ON tp.tournament=r.tournament AND tp.slot=CASE p.slot WHEN 0 THEN r.first ELSE r.second END
        ), selected_rounds AS (
          SELECT * FROM round_scores WHERE ended>=?1 AND ended<?2
          AND (?3='' OR ?3='challenge') AND (?4='' OR difficulty=?4)
          AND (?5='' OR song=?5) AND (?6='' OR player=?6)
          AND (?7='' OR category=?7) AND (?8='' OR instr(lower(name),lower(?8))>0)
          AND (?9=0 OR version=?9) AND (?12=0 OR tournament_status='completed')
        ) ";
const SONGS: &str = "SELECT song AS key, RANK() OVER(ORDER BY count(DISTINCT id) DESC),max(title),max(artist),count(DISTINCT id),count(*),max(ended) FROM eligible GROUP BY song";
const RECORDS: &str = "SELECT json_array(song,player) AS key,title,artist,name,score,difficulty,ended FROM (SELECT e.*,ROW_NUMBER() OVER(PARTITION BY song ORDER BY score DESC,ended,id,slot) AS winner FROM eligible e WHERE difficulty!='mixed' OR ?4='mixed') WHERE winner=1";
const RECORDS_OF_SONG: &str = "WITH best_scores AS (SELECT player,difficulty,version,max(score) AS best FROM eligible WHERE player IS NOT NULL GROUP BY player,difficulty,version) SELECT json_array(id,player) AS key,RANK() OVER(PARTITION BY difficulty,version ORDER BY score DESC),name,score,difficulty,version,ended,mode FROM (SELECT e.*,ROW_NUMBER() OVER(PARTITION BY e.player,e.difficulty,e.version ORDER BY e.ended,e.id) AS first FROM eligible e JOIN best_scores b ON b.player=e.player AND b.difficulty=e.difficulty AND b.version=e.version AND b.best=e.score) WHERE first=1";
const PLAYERS: &str = "SELECT player AS key,RANK() OVER(ORDER BY count(*) DESC),max(name),count(*),count(DISTINCT song),max(ended) FROM eligible WHERE player IS NOT NULL GROUP BY player";
const PLAYER_SCORES: &str = "SELECT '' AS key,difficulty,version,count(*),count(DISTINCT song),max(score),CAST(round(avg(score)) AS INTEGER) FROM eligible WHERE player=?6 AND ?6!='' GROUP BY player,difficulty,version";
const PARTY: &str = "SELECT player AS key,max(name),count(DISTINCT tournament),count(DISTINCT CASE WHEN tournament_status='completed' THEN tournament END), count(DISTINCT CASE WHEN tournament_status='completed' AND rank=1 THEN tournament END), count(DISTINCT CASE WHEN tournament_status='completed' AND rank=1 AND (SELECT count(*) FROM tournament_players tp WHERE tp.tournament=s.tournament AND tp.rank=1)>1 THEN tournament END),sum(counted AND score>opponent)||' / '||sum(counted AND score=opponent)||' / '||sum(counted AND score<opponent),printf('%.1f%% (%d)',100.0*sum(counted AND score>opponent)/max(sum(counted),1),sum(counted)) FROM selected_rounds s WHERE player IS NOT NULL GROUP BY player";
const TOURNAMENTS: &str = "SELECT t.id AS key,COALESCE(t.ended,t.started),t.status,(SELECT count(*) FROM tournament_rounds r WHERE r.tournament=t.id)||' / '||t.planned,(SELECT group_concat(name,', ') FROM tournament_players tp WHERE tp.tournament=t.id) FROM tournaments t WHERE COALESCE(t.ended,t.started)>=?1 AND COALESCE(t.ended,t.started)<?2 AND (?3='' OR ?3='challenge') AND (?12=0 OR t.status='completed') AND (?6='' OR EXISTS(SELECT 1 FROM tournament_players p WHERE p.tournament=t.id AND p.player=?6)) AND (?8='' OR EXISTS(SELECT 1 FROM tournament_players p WHERE p.tournament=t.id AND instr(lower(p.name),lower(?8))>0)) AND ((?4='' AND ?5='' AND ?7='' AND ?9 IN (0,1)) OR EXISTS(SELECT 1 FROM selected_rounds r WHERE r.tournament=t.id))";
const STANDINGS: &str = "SELECT p.player AS key,COALESCE(p.rank,RANK() OVER(ORDER BY COALESCE(sum(2*(r.score>r.opponent)+(r.score=r.opponent)),0) DESC,COALESCE(sum(r.score-r.opponent),0) DESC)),p.name,count(r.number),COALESCE(sum(r.score>r.opponent),0)||' / '||COALESCE(sum(r.score=r.opponent),0)||' / '||COALESCE(sum(r.score<r.opponent),0),COALESCE(sum(r.score-r.opponent),0),COALESCE(sum(2*(r.score>r.opponent)+(r.score=r.opponent)),0) FROM tournament_players p LEFT JOIN round_scores r ON r.tournament=p.tournament AND r.roster=p.slot WHERE p.tournament=?10 GROUP BY p.slot";
const HISTORY: &str = "SELECT json_array(id,player) AS key,name,title,CASE WHEN status='completed' AND hit IS NULL THEN NULL ELSE score END,difficulty,mode,status,COALESCE(ended,started) FROM filtered WHERE (?11='' OR id=?11) AND (?10='' OR id IN (SELECT attempt FROM tournament_rounds WHERE tournament=?10))";
const SAME_NAME: &str = "SELECT EXISTS(SELECT 1 FROM players WHERE name=?1 AND id!=?2)";
const SUMMARY: &str =
    "SELECT count(DISTINCT id),count(*),count(DISTINCT player),count(DISTINCT song) FROM eligible";
const FINISHED_TOURNAMENTS: &str = "SELECT count(DISTINCT t.id) FROM tournaments t WHERE t.status='completed' AND t.ended>=?1 AND t.ended<?2 AND (?3='' OR ?3='challenge') AND ((?4='' AND ?5='' AND ?6='' AND ?7='' AND ?8='' AND ?9 IN (0,1)) OR EXISTS(SELECT 1 FROM selected_rounds r WHERE r.tournament=t.id))";
const TOP_SONG: &str = "SELECT max(title),max(artist),count(DISTINCT id) AS plays,NULL FROM eligible GROUP BY song ORDER BY plays DESC,max(title),song LIMIT 1";
const TOP_PLAYER: &str = "SELECT max(name),'',count(*) AS plays,player FROM eligible WHERE player IS NOT NULL GROUP BY player ORDER BY plays DESC,max(name),player LIMIT 1";
const TOP_SCORE: &str = "SELECT title,name,score,player FROM eligible WHERE difficulty!='mixed' OR ?4='mixed' ORDER BY score DESC,ended,id,slot LIMIT 1";

const STATEMENTS: [&str; 30] = [
    PROFILES,
    DELETE_PROFILE,
    IS_DELETED,
    START_PAYLOAD,
    ADD_SONG,
    ADD_ATTEMPT,
    ADD_PERFORMANCE,
    FINISH_PAYLOAD,
    COUNT_PERFORMANCES,
    FINISH_ATTEMPT,
    FINISH_PERFORMANCE,
    TOURNAMENT_STATUS,
    COUNT_ROUNDS,
    ROSTER_MATCHES,
    ADD_ROUND,
    COUNT_ROSTER,
    SET_RANK,
    FINISH_TOURNAMENT,
    TOURNAMENT_PAYLOAD,
    ADD_TOURNAMENT,
    ADD_ROSTER,
    LEAVE,
    ADD_PLAYER,
    PLAYER_NAME,
    RECORDS_BEFORE,
    RECORD_HOLDER,
    PLAYS,
    BEST_RESULTS,
    CREATED,
    SAME_NAME,
];
/// These begin with `BASE`.
const VIEWS: [&str; 14] = [
    SONGS,
    RECORDS,
    RECORDS_OF_SONG,
    PLAYERS,
    PLAYER_SCORES,
    PARTY,
    TOURNAMENTS,
    STANDINGS,
    HISTORY,
    SUMMARY,
    FINISHED_TOURNAMENTS,
    TOP_SONG,
    TOP_PLAYER,
    TOP_SCORE,
];

/// Uses a file the way 1.0.0 does.
pub struct Released(Connection);

impl Released {
    /// 1.0.0 makes a new file.
    pub fn create(path: &Path) -> Self {
        Connection::open(path)
            .unwrap()
            .execute_batch(SCHEMA)
            .unwrap();
        Self::open(path)
    }
    pub fn open(path: &Path) -> Self {
        let db = Connection::open(path).unwrap();
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        assert_eq!(
            version, 2,
            "1.0.0 refuses a newer file and changes an older one"
        );
        db.execute_batch(OPEN).unwrap();
        db.execute_batch(INTERRUPT).unwrap();
        Self(db)
    }
    /// Every statement fits the tables, also the inserts without column names.
    pub fn assert_all_statements_fit(&self) {
        let views = VIEWS.map(|view| self.view(view));
        for statement in STATEMENTS.iter().copied().chain(views.iter().map(|v| &**v)) {
            if let Err(error) = self.0.prepare(statement) {
                panic!("{error}: {statement}");
            }
        }
    }
    fn view(&self, body: &str) -> String {
        format!("{BASE}, bounds AS (SELECT ?10,?11,?12) SELECT * FROM ({body})")
    }
    fn write(&self, statement: &str, values: impl Params) {
        self.0.execute(statement, values).unwrap();
    }
    fn number(&self, statement: &str, values: impl Params) -> i64 {
        self.0.query_row(statement, values, |r| r.get(0)).unwrap()
    }
    fn person(&self, person: &Person) {
        if let Some(id) = &person.id {
            assert_eq!(self.number(IS_DELETED, [id]), 0);
            self.write(ADD_PLAYER, params![id, person.name, 1]);
            let name: String = self.0.query_row(PLAYER_NAME, [id], |r| r.get(0)).unwrap();
            assert_eq!(name, person.name);
        }
    }
    /// Sing a song to the end, everybody on easy.
    pub fn round(&self, id: &str, song: &str, mode: &str, singers: &[(&Person, i64)]) {
        assert!(!self.0.prepare(START_PAYLOAD).unwrap().exists([id]).unwrap());
        self.write(ADD_SONG, params![song, "Synthetic", "Test"]);
        self.write(
            ADD_ATTEMPT,
            params![id, song, "Synthetic", "Test", "Pop", mode, 100, 1, "{}"],
        );
        for (slot, (person, _)) in singers.iter().enumerate() {
            self.person(person);
            self.write(
                ADD_PERFORMANCE,
                params![id, slot, person.id, person.name, "easy"],
            );
        }
        let open: Option<String> = self
            .0
            .query_row(FINISH_PAYLOAD, [id], |r| r.get(0))
            .unwrap();
        assert_eq!(open, None);
        assert_eq!(self.number(COUNT_PERFORMANCES, [id]), singers.len() as i64);
        self.write(FINISH_ATTEMPT, params![id, "completed", 110, "{}"]);
        for (slot, (_, score)) in singers.iter().enumerate() {
            self.write(
                FINISH_PERFORMANCE,
                params![id, slot, "easy", false, score, 1, 2, 1],
            );
        }
    }
    /// A tournament of one round, sung by the first two of the roster, and one
    /// that was left at once.
    pub fn tournament(&self, t: &Tournament, song: &str) {
        for id in [&t.id, "left"] {
            assert!(!self
                .0
                .prepare(TOURNAMENT_PAYLOAD)
                .unwrap()
                .exists([id])
                .unwrap());
            self.write(ADD_TOURNAMENT, params![id, t.started, 1, "{}"]);
            for (slot, person) in t.players.iter().enumerate() {
                self.person(person);
                self.write(ADD_ROSTER, params![id, slot, person.id, person.name]);
            }
        }
        self.write(LEAVE, params!["left", 120]);
        self.round(
            "duel",
            song,
            "challenge",
            &[(&t.players[0], 5000), (&t.players[1], 4000)],
        );
        assert_eq!(self.number(TOURNAMENT_STATUS, [&t.id]), 1);
        assert_eq!(self.number(COUNT_ROUNDS, [&t.id]), 0);
        for slot in 0..2 {
            assert_eq!(
                self.number(ROSTER_MATCHES, params![t.id, slot, "duel", slot]),
                1
            );
        }
        self.write(ADD_ROUND, params![t.id, 0, "duel", 0, 1, "Pop", 0]);
        for slot in 0..self.number(COUNT_ROSTER, [&t.id]) {
            self.write(SET_RANK, params![t.id, slot, slot + 1]);
        }
        self.write(FINISH_TOURNAMENT, params![t.id, 130]);
    }
    pub fn delete_profile(&self, id: &str) {
        self.write(DELETE_PROFILE, [id]);
    }
    pub fn profiles(&self) -> usize {
        let mut statement = self.0.prepare(PROFILES).unwrap();
        let rows = statement.query_map(params!["", 0, 13, false], |_| Ok(()));
        rows.unwrap().count()
    }
    pub fn record_holder(&self, song: &str) -> (i64, String) {
        self.0
            .query_row(RECORD_HOLDER, params![song, "easy", 1], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap()
    }
    pub fn records_before(&self, attempt: &str) -> Vec<Option<i64>> {
        let mut statement = self.0.prepare(RECORDS_BEFORE).unwrap();
        let rows = statement.query_map([attempt], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    }
    /// Rows of the song list and of every page of the statistics.
    pub fn rows(&self) -> (usize, [usize; 14]) {
        let count = |statement: &str, values: &[&dyn rusqlite::ToSql]| {
            let mut statement = self.0.prepare(statement).unwrap();
            let mut rows = statement.query(values).unwrap();
            let mut n = 0;
            while rows.next().unwrap().is_some() {
                n += 1;
            }
            n
        };
        let views = VIEWS.map(|view| {
            let values = params![0, i64::MAX, "", "", "", "", "", "", 1, "", "", false];
            count(&self.view(view), values)
        });
        let nobody = None::<String>;
        (count(BEST_RESULTS, params![1, nobody]), views)
    }
}
