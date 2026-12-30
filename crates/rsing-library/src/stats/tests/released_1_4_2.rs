//! The statements of the released Dracanto 1.4.2, word for word (tag `v1.4.2`, `store.rs`
//! and `erase.rs`; its tables and its views are beside this file). That release has to go on
//! writing the file of later ones and deleting from it, so these texts never change.
//!
//! It is also the last one that has written Challenges into `tournaments`. Later versions
//! only read them, so the tests of these pages get them from here.
use super::{Person, Score};
use rusqlite::{params, params_from_iter, types::Value, Connection, Params};
use std::path::Path;

const SCHEMA: &str = include_str!("schema_1_4_2.sql");
const PEOPLE: &str = include_str!("people_1_4_2.sql");
const OPEN: &str = "PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA cache_size=-4096; PRAGMA wal_autocheckpoint=256;";
const CONTESTS: &str = "CREATE TABLE IF NOT EXISTS contest_results (
 attempt TEXT NOT NULL REFERENCES attempts(id), slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 3),
 contest TEXT NOT NULL CHECK(contest IN ('challenge','party')), mode TEXT NOT NULL,
 points INTEGER NOT NULL, won INTEGER NOT NULL CHECK(won IN (0,1)), marks INTEGER,
 PRIMARY KEY(attempt,slot)
);";
const IMPORTS: &str = "CREATE TABLE IF NOT EXISTS imported_scores (
 artist TEXT NOT NULL, title TEXT NOT NULL, track INTEGER NOT NULL CHECK(track BETWEEN 0 AND 2),
 difficulty TEXT NOT NULL CHECK(difficulty IN ('easy','medium','hard')), name TEXT NOT NULL,
 score INTEGER NOT NULL CHECK(score BETWEEN 0 AND 10000), clock INTEGER NOT NULL,
 repeat INTEGER NOT NULL, song TEXT, part INTEGER NOT NULL CHECK(part BETWEEN 0 AND 2),
 player TEXT REFERENCES players(id), ended INTEGER NOT NULL, imported INTEGER NOT NULL,
 PRIMARY KEY(artist,title,track,difficulty,name,score,clock,repeat)
);
CREATE INDEX IF NOT EXISTS imported_song ON imported_scores(song);";
const INTERRUPT: &str = "BEGIN IMMEDIATE; UPDATE attempts SET status='interrupted' WHERE status='in_progress'; UPDATE tournaments SET status='interrupted' WHERE status='in_progress'; COMMIT;";
/// What the file must have already, or 1.4.2 changes it.
const COMPLETE: [&str; 2] = [
    "SELECT EXISTS(SELECT 1 FROM pragma_table_info('performances') WHERE name='part')",
    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='more_performances')",
];
const DELETE_PROFILE: &str =
    "INSERT OR IGNORE INTO deleted_profiles(player) SELECT id FROM players WHERE id=?1";
const ADD_PLAYER: &str = "INSERT OR IGNORE INTO players VALUES (?1,?2,?3)";
const ADD_SONG: &str = "INSERT OR IGNORE INTO songs VALUES (?1,?2,?3)";
const ADD_ATTEMPT: &str =
    "INSERT INTO attempts VALUES (?1,?2,?3,?4,?5,?6,?7,NULL,'in_progress',?8,?9,NULL)";
const ADD_PERFORMANCE: &str = "INSERT INTO {table}(attempt,slot,player,name,initial,final,difficulty,part) VALUES (?1,?2,?3,?4,?5,?5,?5,?6)";
const COUNT_PERFORMANCES: &str = "SELECT (SELECT count(*) FROM performances WHERE attempt=?1)+(SELECT count(*) FROM more_performances WHERE attempt=?1)";
const FINISH_ATTEMPT: &str = "UPDATE attempts SET status=?2,ended=?3,finish_payload=?4 WHERE id=?1";
const FINISH_PERFORMANCE: &str = "UPDATE {table} SET final=?3,changed=?4,difficulty=CASE WHEN ?4 THEN 'mixed' ELSE initial END,score=?5,hit=?6,scored=?7,streak=?8 WHERE attempt=?1 AND slot=?2";
const ADD_CONTEST_RESULT: &str = "INSERT INTO contest_results VALUES (?1,?2,?3,?4,?5,?6,?7)";
const ADD_ROUND: &str = "INSERT INTO tournament_rounds VALUES (?1,?2,?3,?4,?5,?6,?7)";
const SET_RANK: &str = "UPDATE tournament_players SET rank=?3 WHERE tournament=?1 AND slot=?2";
const FINISH_TOURNAMENT: &str = "UPDATE tournaments SET status='completed',ended=?2 WHERE id=?1";
const ADD_TOURNAMENT: &str = "INSERT INTO tournaments VALUES (?1,?2,NULL,?3,'in_progress',1,?4)";
const ADD_ROSTER: &str = "INSERT INTO tournament_players VALUES (?1,?2,?3,?4,NULL)";
const LEAVE: &str =
    "UPDATE tournaments SET status='aborted',ended=?2 WHERE id=?1 AND status='in_progress'";
const SUNG: &str = "SELECT 0 AS imported,f.attempt AS attempt,f.slot AS slot,f.player AS player,
         f.name AS name,a.song AS song,a.title AS title,coalesce(a.ended,a.started) AS sung
         FROM known_performances f JOIN attempts a ON a.id=f.attempt
         WHERE a.status!='in_progress' AND a.id NOT IN (
           SELECT r.attempt FROM tournament_rounds r JOIN tournaments t ON t.id=r.tournament
           WHERE t.status='in_progress')";
const ROUNDS: &str =
    "SELECT *,chart||CASE ended WHEN 0 THEN ' #'||line ELSE ' @'||ended END AS round
 FROM (SELECT *,coalesce(song,lower(artist)||' / '||lower(title)) AS chart FROM known_imports)";
const DOOMED: &str = "CREATE TEMP TABLE IF NOT EXISTS doomed(
              imported INTEGER,attempt TEXT,slot INTEGER,PRIMARY KEY(imported,attempt,slot));
             DELETE FROM doomed;";
const SHARED_ROUNDS: &str =
    "SELECT d.attempt,json_group_array(d.slot),a.start_payload,a.finish_payload
         FROM doomed d JOIN attempts a ON a.id=d.attempt
         WHERE d.imported=0 AND EXISTS(SELECT 1 FROM ({shared}) s WHERE s.attempt=d.attempt
          AND s.slot NOT IN (SELECT slot FROM doomed o WHERE o.imported=0 AND o.attempt=d.attempt))
         GROUP BY d.attempt";
const FORGET: &str = "UPDATE attempts SET start_payload=?2,finish_payload=?3 WHERE id=?1";
const ERASE_RESULTS: &str = "DELETE FROM {table} WHERE (attempt,slot) IN
                 (SELECT attempt,slot FROM doomed WHERE imported=0)";
const ERASE_IMPORTS: &str =
    "DELETE FROM imported_scores WHERE rowid IN (SELECT slot FROM doomed WHERE imported=1)";
const EMPTIED: &str = "CREATE TEMP TABLE IF NOT EXISTS emptied(id TEXT PRIMARY KEY);
         CREATE TEMP TABLE IF NOT EXISTS played(id TEXT PRIMARY KEY);
         DELETE FROM emptied; DELETE FROM played;
         INSERT INTO emptied SELECT DISTINCT attempt FROM doomed WHERE imported=0
          AND attempt NOT IN (SELECT attempt FROM performances)
          AND attempt NOT IN (SELECT attempt FROM more_performances);
         INSERT INTO played SELECT DISTINCT tournament FROM tournament_rounds
          WHERE attempt IN (SELECT id FROM emptied);";
const ALL_PLAYED: &str = "INSERT OR IGNORE INTO played SELECT id FROM tournaments";
const ERASE_ROUNDS: &str =
    "DELETE FROM tournament_rounds WHERE attempt IN (SELECT id FROM emptied);
         DELETE FROM contest_results WHERE attempt IN (SELECT id FROM emptied);
         DELETE FROM attempts WHERE id IN (SELECT id FROM emptied);
         DELETE FROM played WHERE id IN (SELECT tournament FROM tournament_rounds)
          OR id IN (SELECT id FROM tournaments WHERE status='in_progress');
         DELETE FROM tournament_players WHERE tournament IN (SELECT id FROM played);
         DELETE FROM tournaments WHERE id IN (SELECT id FROM played);
         DELETE FROM songs WHERE id NOT IN (SELECT song FROM attempts)
          AND id NOT IN (SELECT song FROM dissolved_duets);
         DELETE FROM doomed; DELETE FROM emptied; DELETE FROM played;";

/// A Challenge as that version has known it.
#[derive(Clone)]
pub struct Tournament {
    pub id: String,
    pub started: i64,
    pub rounds: usize,
    pub players: Vec<Person>,
}
pub struct RoundResult {
    pub tournament: String,
    pub number: usize,
    pub players: [usize; 2],
    pub ranks: Option<Vec<usize>>,
}
/// How a round ended by the rule of its mode.
pub struct ModeResult {
    /// "challenge" or "party".
    pub contest: &'static str,
    pub mode: &'static str,
    pub points: Vec<i64>,
    pub won: Vec<bool>,
}

/// Uses a file the way 1.4.2 does.
pub struct Released<'a>(pub &'a mut Connection);

impl Released<'_> {
    /// 1.4.2 makes a new file, or opens one that needs no change.
    pub fn connect(path: &Path) -> Connection {
        let db = Connection::open(path).unwrap();
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .unwrap();
        if version == 0 {
            db.execute_batch(SCHEMA).unwrap();
        } else {
            assert_eq!(version, 2, "1.4.2 refuses a newer file");
        }
        for there in COMPLETE {
            assert!(db.query_row(there, [], |r| r.get::<_, bool>(0)).unwrap());
        }
        for step in [OPEN, CONTESTS, IMPORTS, PEOPLE, INTERRUPT] {
            db.execute_batch(step).unwrap();
        }
        db
    }
    fn write(&self, statement: &str, values: impl Params) {
        if let Err(error) = self.0.execute(statement, values) {
            panic!("{error}: {statement}");
        }
    }
    /// The table with the results of a player.
    fn at(statement: &str, slot: usize) -> String {
        let table = ["performances", "more_performances"][usize::from(slot > 3)];
        statement.replace("{table}", table)
    }
    fn both(query: &str) -> String {
        let others = query.replace("performances", "more_performances");
        format!("{query} UNION ALL {others}")
    }
    fn person(&self, person: &Person) {
        if let Some(id) = &person.id {
            self.write(ADD_PLAYER, params![id, person.name, 1]);
        }
    }
    /// Sing a song to the end, everybody on easy.
    pub fn round(&self, id: &str, song: &str, singers: &[(&Person, i64)], ended: i64) {
        self.write(ADD_SONG, params![song, "Synthetic", "Test"]);
        self.write(
            ADD_ATTEMPT,
            params![
                id,
                song,
                "Synthetic",
                "Test",
                "Pop",
                "sing",
                ended - 10,
                1,
                "{}"
            ],
        );
        for (slot, (person, _)) in singers.iter().enumerate() {
            self.person(person);
            self.write(
                &Self::at(ADD_PERFORMANCE, slot),
                params![id, slot, person.id, person.name, "easy", 0],
            );
        }
        let score = |&(_, score): &(&Person, i64)| Score {
            counted: true,
            score,
            hit: 1,
            scored: 2,
            streak: 1,
        };
        let scores: Vec<_> = singers.iter().map(score).collect();
        self.finish(id, &scores, ended, None, None);
    }
    /// The end of a song that has begun, with what a Challenge or a party adds to it.
    pub fn finish(
        &self,
        id: &str,
        scores: &[Score],
        ended: i64,
        round: Option<RoundResult>,
        contest: Option<ModeResult>,
    ) {
        let count = self.0.query_row(COUNT_PERFORMANCES, [id], |r| r.get(0));
        assert_eq!(count, Ok(scores.len()));
        let payload = serde_json::json!({"id": id, "scores": scores,
            "contest": contest.as_ref().map(|contest| serde_json::json!({
                "contest": contest.contest, "mode": contest.mode, "points": contest.points,
                "won": contest.won, "marks": null}))});
        self.write(
            FINISH_ATTEMPT,
            params![id, "completed", ended, payload.to_string()],
        );
        for (slot, s) in scores.iter().enumerate() {
            let hit = s.counted.then_some(s.hit);
            self.write(
                &Self::at(FINISH_PERFORMANCE, slot),
                params![id, slot, "easy", false, s.score, hit, s.scored, s.streak],
            );
        }
        if let Some(contest) = contest {
            for slot in 0..scores.len() {
                let (points, won) = (contest.points[slot], contest.won[slot]);
                self.write(
                    ADD_CONTEST_RESULT,
                    params![
                        id,
                        slot,
                        contest.contest,
                        contest.mode,
                        points,
                        won,
                        None::<u32>
                    ],
                );
            }
        }
        if let Some(round) = round {
            let (tournament, [first, second]) = (&round.tournament, round.players);
            self.write(
                ADD_ROUND,
                params![tournament, round.number, id, first, second, "Pop", 1],
            );
            if let Some(ranks) = round.ranks {
                self.ranks(tournament, &ranks);
                self.write(FINISH_TOURNAMENT, params![tournament, ended]);
            }
        }
    }
    pub fn tournament(&self, t: &Tournament) {
        self.write(ADD_TOURNAMENT, params![t.id, t.started, t.rounds, "{}"]);
        for (slot, p) in t.players.iter().enumerate() {
            self.person(p);
            self.write(ADD_ROSTER, params![t.id, slot, p.id, p.name]);
        }
    }
    pub fn ranks(&self, tournament: &str, ranks: &[usize]) {
        for (slot, rank) in ranks.iter().enumerate() {
            self.write(SET_RANK, params![tournament, slot, rank]);
        }
    }
    pub fn leave(&self, tournament: &str, ended: i64) {
        self.write(LEAVE, params![tournament, ended]);
    }
    pub fn delete_profile(&self, id: &str) {
        self.write(DELETE_PROFILE, [id]);
    }
    /// Delete the results that `condition` finds, and tell how many there were.
    pub fn erase(&mut self, condition: &str, bound: &[Value]) -> usize {
        self.0.execute_batch(DOOMED).unwrap();
        let sung = Self::both(SUNG);
        let results = format!(
            "({sung} UNION ALL SELECT 1,'',line,player,name,chart,title,ended FROM ({ROUNDS}))"
        );
        let sql = format!(
            "INSERT INTO doomed SELECT imported,attempt,slot FROM {results} WHERE {condition}"
        );
        let count = self.0.execute(&sql, params_from_iter(bound)).unwrap();
        let tx = self.0.transaction().unwrap();
        {
            let shared = Self::both("SELECT attempt,slot FROM performances");
            let shared = SHARED_ROUNDS.replace("{shared}", &shared);
            let mut rounds = tx.prepare(&shared).unwrap();
            let mut rows = rounds.query([]).unwrap();
            while let Some(row) = rows.next().unwrap() {
                let id: String = row.get(0).unwrap();
                tx.execute(FORGET, params![id, "null", "null"]).unwrap();
            }
        }
        for table in ["contest_results", "performances", "more_performances"] {
            let sql = ERASE_RESULTS.replace("{table}", table);
            tx.execute(&sql, []).unwrap();
        }
        tx.execute(ERASE_IMPORTS, []).unwrap();
        tx.execute_batch(EMPTIED).unwrap();
        if condition == "1" {
            tx.execute(ALL_PLAYED, []).unwrap();
        }
        tx.execute_batch(ERASE_ROUNDS).unwrap();
        tx.commit().unwrap();
        count
    }
}
