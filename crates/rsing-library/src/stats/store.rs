use super::*;
use rusqlite::{params, Connection, OptionalExtension, Transaction};
use std::{
    path::Path,
    time::{Duration, Instant},
};

pub struct Store {
    pub(super) db: Connection,
    pub(super) cache: std::cell::RefCell<std::collections::VecDeque<(Query, Page)>>,
    // An independent SQLite transaction acts as an OS-backed process lock.
    // It releases on crash; history transactions remain short and atomic.
    _owner: Option<Connection>,
}
type Written = std::result::Result<(), WriteError>;
fn sql<T>(r: rusqlite::Result<T>) -> std::result::Result<T, WriteError> {
    r.map_err(WriteError::from)
}
impl Store {
    pub fn memory() -> Result<Self> {
        Self::initialize(sql(Connection::open_in_memory())?, None, None)
    }
    pub fn open(path: &Path) -> Result<Self> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        let owner = sql(Connection::open(path.with_extension("owner.sqlite3")))?;
        sql(owner.execute_batch("PRAGMA busy_timeout=50; CREATE TABLE IF NOT EXISTS owner(id INTEGER); BEGIN EXCLUSIVE;"))
            .map_err(|_| "Statistics are open in another Dracanto instance".to_string())?;
        Self::initialize(sql(Connection::open(path))?, Some(owner), Some(path))
    }
    fn initialize(db: Connection, owner: Option<Connection>, path: Option<&Path>) -> Result<Self> {
        sql(db.busy_timeout(Duration::from_millis(250)))?;
        sql(db.create_scalar_function(
            "lower",
            1,
            rusqlite::functions::FunctionFlags::SQLITE_UTF8
                | rusqlite::functions::FunctionFlags::SQLITE_DETERMINISTIC,
            |context| Ok(context.get::<String>(0)?.to_lowercase()),
        ))?;
        let version: i64 = sql(db.query_row("PRAGMA user_version", [], |r| r.get(0)))?;
        if version > 2 {
            return Err("Statistics database was created by a newer Dracanto version".into());
        }
        if version == 0 {
            let tables: i64 = sql(db.query_row(
                "SELECT count(*) FROM sqlite_master WHERE type='table'",
                [],
                |r| r.get(0),
            ))?;
            if tables != 0 {
                return Err("Unrecognized statistics database; original file preserved".into());
            }
            sql(db.execute_batch("BEGIN IMMEDIATE"))?;
            if let Err(error) = db.execute_batch(include_str!("schema.sql")) {
                let _ = db.execute_batch("ROLLBACK");
                return Err(error.to_string());
            }
            sql(db.execute_batch("COMMIT"))?;
        }
        if version == 1 {
            if let Some(path) = path {
                let backup = path.with_extension(format!("before-v2-{}.sqlite3", new_id()));
                sql(db.backup(rusqlite::DatabaseName::Main, &backup, None))?;
            }
            sql(db.execute_batch("BEGIN IMMEDIATE"))?;
            if let Err(error)=db.execute_batch("CREATE TABLE deleted_profiles (player TEXT PRIMARY KEY REFERENCES players(id)); PRAGMA user_version=2;") {
                let _=db.execute_batch("ROLLBACK");
                return Err(error.to_string());
            }
            sql(db.execute_batch("COMMIT"))?;
        }
        sql(db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA cache_size=-4096; PRAGMA wal_autocheckpoint=256;"))?;
        sql(db.execute_batch("BEGIN IMMEDIATE; UPDATE attempts SET status='interrupted' WHERE status='in_progress'; UPDATE tournaments SET status='interrupted' WHERE status='in_progress'; COMMIT;"))?;
        Ok(Self {
            db,
            cache: Default::default(),
            _owner: owner,
        })
    }
    pub fn profiles(&self, search: &str, offset: usize) -> Result<Vec<Person>> {
        self.profiles_including_deleted(search, offset, false)
    }
    pub fn profiles_including_deleted(
        &self,
        search: &str,
        offset: usize,
        include_deleted: bool,
    ) -> Result<Vec<Person>> {
        let deadline = Instant::now() + Duration::from_secs(2);
        self.db
            .progress_handler(1000, Some(move || Instant::now() > deadline));
        let result = self.profiles_inner(search, offset, include_deleted);
        self.db.progress_handler(0, None::<fn() -> bool>);
        result
    }
    fn profiles_inner(
        &self,
        search: &str,
        offset: usize,
        include_deleted: bool,
    ) -> Result<Vec<Person>> {
        // Recent use means entering a song or tournament, not merely viewing
        // or selecting a profile. The indexed history tells it without a column.
        let mut stmt = sql(self.db.prepare("SELECT p.id,p.name FROM players p
            WHERE instr(lower(p.name),lower(?1))>0 AND (?4 OR NOT EXISTS(SELECT 1 FROM deleted_profiles d WHERE d.player=p.id))
            ORDER BY max(
                coalesce((SELECT max(a.started) FROM performances f JOIN attempts a ON a.id=f.attempt WHERE f.player=p.id),0),
                coalesce((SELECT max(t.started) FROM tournament_players r JOIN tournaments t ON t.id=r.tournament WHERE r.player=p.id),0)
            ) DESC, p.created DESC, lower(p.name), p.id LIMIT ?3 OFFSET ?2"))?;
        let rows = sql(stmt.query_map(
            params![
                search,
                offset as i64,
                PROFILE_PAGE_SIZE as i64 + 1,
                include_deleted
            ],
            |r| {
                Ok(Person {
                    id: Some(r.get(0)?),
                    name: r.get(1)?,
                })
            },
        ))?;
        rows.map(|row| sql(row).map_err(String::from)).collect()
    }
    /// Tombstones hide selectable identities while retaining every historical link.
    pub fn delete_profile(&mut self, id: &str) -> Written {
        self.cache.get_mut().clear();
        sql(self.db.execute(
            "INSERT OR IGNORE INTO deleted_profiles(player) SELECT id FROM players WHERE id=?1",
            [id],
        ))?;
        Ok(())
    }
    /// Validate only the bounded saved Sing/Challenge roster on worker startup.
    pub fn deleted_selections(&self, ids: &[String]) -> Result<Vec<String>> {
        if ids.len() > 13 {
            return Err("Too many saved profile selections".into());
        }
        let mut deleted = Vec::new();
        for id in ids {
            let exists: bool = sql(self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM deleted_profiles WHERE player=?1)",
                [id],
                |r| r.get(0),
            ))?;
            if exists {
                deleted.push(id.clone());
            }
        }
        Ok(deleted)
    }
    pub fn profile(&mut self, person: &Person) -> Written {
        self.cache.get_mut().clear();
        let tx = sql(self.db.transaction())?;
        ensure_person(&tx, person)?;
        sql(tx.commit())
    }
    pub fn start(&mut self, start: &Start) -> Written {
        self.cache.get_mut().clear();
        if !(1..=4).contains(&start.players.len()) {
            return Err("Invalid player count".into());
        }
        if start.difficulties.len() != start.players.len() {
            return Err("Incomplete difficulties".into());
        }
        let song = fingerprint(&start.song)?;
        let payload = serde_json::to_string(&(
            &song,
            &start.category,
            &start.players,
            &start.difficulties,
            &start.mode,
            start.started,
        ))
        .map_err(|e| e.to_string())?;
        let tx = sql(self.db.transaction())?;
        let previous: Option<String> = sql(tx
            .query_row(
                "SELECT start_payload FROM attempts WHERE id=?1",
                [&start.id],
                |r| r.get(0),
            )
            .optional())?;
        if let Some(previous) = previous {
            return if previous == payload {
                Ok(())
            } else {
                Err("Conflicting attempt ID".into())
            };
        }
        sql(tx.execute(
            "INSERT OR IGNORE INTO songs VALUES (?1,?2,?3)",
            params![song, start.song.metadata.title, start.song.metadata.artist],
        ))?;
        sql(tx.execute(
            "INSERT INTO attempts VALUES (?1,?2,?3,?4,?5,?6,?7,NULL,'in_progress',?8,?9,NULL)",
            params![
                start.id,
                song,
                start.song.metadata.title,
                start.song.metadata.artist,
                start.category,
                start.mode,
                start.started,
                SCORING_VERSION,
                payload
            ],
        ))?;
        for (slot, p) in start.players.iter().enumerate() {
            ensure_person(&tx, p)?;
            sql(tx.execute("INSERT INTO performances(attempt,slot,player,name,initial,final,difficulty) VALUES (?1,?2,?3,?4,?5,?5,?5)", params![start.id,slot as i64,p.id,p.name,start.difficulties[slot]]))?;
        }
        sql(tx.commit())
    }
    pub fn finish(&mut self, finish: &Finish) -> Written {
        self.cache.get_mut().clear();
        if !["completed", "aborted", "failed"].contains(&finish.status.as_str()) {
            return Err("Invalid completion status".into());
        }
        let payload = serde_json::to_string(finish).map_err(|e| e.to_string())?;
        let tx = sql(self.db.transaction())?;
        let previous: Option<String> = sql(tx.query_row(
            "SELECT finish_payload FROM attempts WHERE id=?1",
            [&finish.id],
            |r| r.get(0),
        ))?;
        if let Some(previous) = previous {
            return if previous == payload {
                Ok(())
            } else {
                Err("Conflicting final result".into())
            };
        }
        let count: usize = sql(tx.query_row(
            "SELECT count(*) FROM performances WHERE attempt=?1",
            [&finish.id],
            |r| r.get(0),
        ))?;
        if finish.scores.len() != count || finish.difficulties.len() != count {
            return Err("Incomplete player results".into());
        }
        sql(tx.execute(
            "UPDATE attempts SET status=?2,ended=?3,finish_payload=?4 WHERE id=?1",
            params![finish.id, finish.status, finish.ended, payload],
        ))?;
        // A completed performance without hits is the mark for "not counted".
        for (slot, s) in finish.scores.iter().enumerate() {
            sql(tx.execute("UPDATE performances SET final=?3,changed=?4,difficulty=CASE WHEN ?4 THEN 'mixed' ELSE initial END,score=?5,hit=?6,scored=?7,streak=?8 WHERE attempt=?1 AND slot=?2",params![finish.id,slot as i64,finish.difficulties[slot],finish.changed,s.score,s.counted.then_some(s.hit as i64),s.scored as i64,s.streak as i64]))?;
        }
        if let Some(round) = &finish.round {
            if finish.status != "completed" || count != 2 {
                return Err("Invalid Challenge result".into());
            }
            let (planned, status): (usize, String) = sql(tx.query_row(
                "SELECT planned,status FROM tournaments WHERE id=?1",
                [&round.tournament],
                |r| Ok((r.get(0)?, r.get(1)?)),
            ))?;
            let completed: usize = sql(tx.query_row(
                "SELECT count(*) FROM tournament_rounds WHERE tournament=?1",
                [&round.tournament],
                |r| r.get(0),
            ))?;
            if status != "in_progress"
                || round.number != completed
                || completed >= planned
                || round.ranks.is_some() != (completed + 1 == planned)
            {
                return Err("Unexpected Challenge round".into());
            }
            for (side, roster) in round.players.iter().enumerate() {
                let matches:bool=sql(tx.query_row("SELECT p.player IS t.player AND p.name=t.name FROM performances p JOIN tournament_players t ON t.tournament=?1 AND t.slot=?2 WHERE p.attempt=?3 AND p.slot=?4",params![round.tournament,*roster as i64,finish.id,side as i64],|r|r.get(0)))?;
                if !matches {
                    return Err("Challenge roster mismatch".into());
                }
            }
            sql(tx.execute(
                "INSERT INTO tournament_rounds VALUES (?1,?2,?3,?4,?5,?6,?7)",
                params![
                    round.tournament,
                    round.number as i64,
                    finish.id,
                    round.players[0] as i64,
                    round.players[1] as i64,
                    round.category,
                    round.jokers as i64
                ],
            ))?;
            if let Some(ranks) = &round.ranks {
                let roster: usize = sql(tx.query_row(
                    "SELECT count(*) FROM tournament_players WHERE tournament=?1",
                    [&round.tournament],
                    |r| r.get(0),
                ))?;
                if ranks.len() != roster {
                    return Err("Incomplete final standings".into());
                }
                for (slot, rank) in ranks.iter().enumerate() {
                    sql(tx.execute(
                        "UPDATE tournament_players SET rank=?3 WHERE tournament=?1 AND slot=?2",
                        params![round.tournament, slot as i64, *rank as i64],
                    ))?;
                }
                sql(tx.execute(
                    "UPDATE tournaments SET status='completed',ended=?2 WHERE id=?1",
                    params![round.tournament, finish.ended],
                ))?;
            }
        }
        sql(tx.commit())
    }
    pub fn tournament(&mut self, t: &Tournament) -> Written {
        self.cache.get_mut().clear();
        if !(2..=9).contains(&t.players.len()) {
            return Err("Invalid tournament roster".into());
        }
        let payload = serde_json::to_string(t).map_err(|e| e.to_string())?;
        let tx = sql(self.db.transaction())?;
        let old: Option<String> = sql(tx
            .query_row(
                "SELECT payload FROM tournaments WHERE id=?1",
                [&t.id],
                |r| r.get(0),
            )
            .optional())?;
        if let Some(old) = old {
            return if old == payload {
                Ok(())
            } else {
                Err("Conflicting tournament ID".into())
            };
        }
        sql(tx.execute(
            "INSERT INTO tournaments VALUES (?1,?2,NULL,?3,'in_progress',1,?4)",
            params![t.id, t.started, t.rounds as i64, payload],
        ))?;
        for (slot, p) in t.players.iter().enumerate() {
            ensure_person(&tx, p)?;
            sql(tx.execute(
                "INSERT INTO tournament_players VALUES (?1,?2,?3,?4,NULL)",
                params![t.id, slot as i64, p.id, p.name],
            ))?;
        }
        sql(tx.commit())
    }
    pub fn leave(&mut self, id: &str, ended: i64) -> Written {
        self.cache.get_mut().clear();
        sql(self.db.execute(
            "UPDATE tournaments SET status='aborted',ended=?2 WHERE id=?1 AND status='in_progress'",
            params![id, ended],
        ))?;
        Ok(())
    }
    pub fn checkpoint(&self) {
        let _ = self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
    }
}
fn ensure_person(tx: &Transaction<'_>, person: &Person) -> Written {
    if let Some(id) = &person.id {
        let deleted: bool = sql(tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM deleted_profiles WHERE player=?1)",
            [id],
            |r| r.get(0),
        ))?;
        if deleted {
            return Err("This profile was deleted. Choose another profile.".into());
        }
        if person.name.trim().is_empty() || person.name.chars().count() > 24 {
            return Err("Invalid profile name".into());
        }
        sql(tx.execute(
            "INSERT OR IGNORE INTO players VALUES (?1,?2,?3)",
            params![id, person.name, now()],
        ))?;
        let old: String =
            sql(tx.query_row("SELECT name FROM players WHERE id=?1", [id], |r| r.get(0)))?;
        if old != person.name {
            return Err("Profile identity changed".into());
        }
    }
    Ok(())
}
