use super::*;
use rsing_platform::mic::MAX_PLAYERS;
use rusqlite::{
    params, Connection, OpenFlags, OptionalExtension, Transaction, TransactionBehavior,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

pub struct Store {
    pub(super) db: Connection,
    pub(super) cache: std::cell::RefCell<std::collections::VecDeque<(Query, Page)>>,
    /// The attempts that an edit has moved since the start of the program, and
    /// the chart with which they came. Undo in the editor goes back no further.
    came: HashMap<String, PathBuf>,
    pub(super) path: Option<PathBuf>,
    /// Whether the file was copied before a deletion since the start of the program.
    pub(super) copied: bool,
    /// Why the contest did not get the last round.
    refused: Option<String>,
    // An independent SQLite transaction acts as an OS-backed process lock.
    // It releases on crash; history transactions remain short and atomic.
    _owner: Option<Connection>,
}
pub(super) type Written = std::result::Result<(), WriteError>;

const DELETED_PROFILES: &str = "CREATE TABLE deleted_profiles (player TEXT PRIMARY KEY REFERENCES players(id)); PRAGMA user_version=2;";
/// The voices of duets. The version number stays 2, because Dracanto 1.0
/// refuses a file with a higher one. It can use this file: it writes no part,
/// which means a solo song, and it never looks at a table that it does not know.
/// Other tables must not get a column, because 1.0 inserts into them by position.
///
/// `dissolved_duets` names solo songs that were a duet. The results of their
/// second part are history, not records.
const PARTS: &str = "ALTER TABLE performances ADD COLUMN part INTEGER NOT NULL DEFAULT 0 CHECK(part BETWEEN 0 AND 2); CREATE TABLE dissolved_duets (song TEXT PRIMARY KEY REFERENCES songs(id));";
/// Players from the fifth on, whom `performances` refuses since 1.0. That program
/// and 1.1 read the first four singers of such a round and leave the others alone.
/// Every read of results takes both tables, see `both`.
const MORE_PERFORMANCES: &str = include_str!("more_performances.sql");
/// The singers of all results, see the file.
const PEOPLE: &str = include_str!("people.sql");
/// Contests of all versions, see the file.
const CONTEST_VIEWS: &str = include_str!("contest_views.sql");
/// How the singer of a result begins whom only the name tells.
const BY_NAME: &str = "name ";
/// Whether the singer of a result is known by a profile.
pub(super) fn has_profile(singer: &str) -> bool {
    !singer.is_empty() && !singer.starts_with(BY_NAME)
}
/// The players for whom `performances` has room.
const FIRST_SLOTS: usize = 4;
/// The table with the results of a player.
fn performances(slot: usize) -> &'static str {
    if slot < FIRST_SLOTS {
        "performances"
    } else {
        "more_performances"
    }
}
/// A query of `performances` with the players of the other table behind it.
pub(super) fn both(query: &str) -> String {
    let others = query.replace("performances", "more_performances");
    format!("{query} UNION ALL {others}")
}
/// Rounds with a mode, as Dracanto up to 1.4.2 has written them. 1.0 never looks at this
/// table, so it needed no other version number and no copy of the file.
const CONTESTS: &str = "CREATE TABLE IF NOT EXISTS contest_results (
 attempt TEXT NOT NULL REFERENCES attempts(id), slot INTEGER NOT NULL CHECK(slot BETWEEN 0 AND 3),
 contest TEXT NOT NULL CHECK(contest IN ('challenge','party')), mode TEXT NOT NULL,
 points INTEGER NOT NULL, won INTEGER NOT NULL CHECK(won IN (0,1)), marks INTEGER,
 PRIMARY KEY(attempt,slot)
);";
pub(super) fn sql<T>(r: rusqlite::Result<T>) -> std::result::Result<T, WriteError> {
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
            if let Err(error) = db.execute_batch(&format!(
                "{MORE_PERFORMANCES}{}",
                include_str!("schema.sql")
            )) {
                let _ = db.execute_batch("ROLLBACK");
                return Err(error.to_string());
            }
            sql(db.execute_batch("COMMIT"))?;
        }
        let has = |what: &str| -> std::result::Result<bool, WriteError> {
            sql(
                db.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {what})"), [], |r| {
                    r.get(0)
                }),
            )
        };
        // The copy is named after the oldest thing that is missing.
        let steps = [
            ("before-v2", DELETED_PROFILES, version != 1),
            (
                "before-parts",
                PARTS,
                has("pragma_table_info('performances') WHERE name='part'")?,
            ),
            (
                "before-six-players",
                MORE_PERFORMANCES,
                has("sqlite_master WHERE type='table' AND name='more_performances'")?,
            ),
        ];
        let missing: Vec<_> = steps.iter().filter(|(_, _, there)| !there).collect();
        if let Some((copy, _, _)) = missing.first() {
            let steps: Vec<&str> = missing.iter().map(|(_, step, _)| *step).collect();
            migrate(&db, path, copy, &steps)?;
        }
        sql(db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA journal_mode=WAL; PRAGMA synchronous=FULL; PRAGMA cache_size=-4096; PRAGMA wal_autocheckpoint=256;"))?;
        sql(db.execute_batch(CONTESTS))?;
        // Dracanto 1.0 does not look at this one either.
        sql(db.execute_batch(super::ultrastar::TABLE))?;
        sql(db.execute_batch(contest_store::TABLES))?;
        sql(db.execute_batch(PEOPLE))?;
        sql(db.execute_batch(CONTEST_VIEWS))?;
        let tx = sql(Transaction::new_unchecked(
            &db,
            TransactionBehavior::Immediate,
        ))?;
        sql(tx.execute_batch("UPDATE attempts SET status='interrupted' WHERE status='in_progress'; UPDATE tournaments SET status='interrupted' WHERE status='in_progress';"))?;
        sql(contest_store::open(&tx))?;
        sql(tx.commit())?;
        Ok(Self {
            db,
            cache: Default::default(),
            came: HashMap::new(),
            path: path.map(Path::to_path_buf),
            copied: false,
            refused: None,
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
        self.profiles_with_phones(search, offset, include_deleted, &[])
    }

    /// The phone names are part of the ordering before pagination. A phone
    /// without a matching profile can be selected as a named guest.
    pub(super) fn profiles_with_phones(
        &self,
        search: &str,
        offset: usize,
        include_deleted: bool,
        phones: &[String],
    ) -> Result<Vec<Person>> {
        let deadline = Instant::now() + Duration::from_secs(2);
        self.db
            .progress_handler(1000, Some(move || Instant::now() > deadline));
        let result = self.profiles_inner(search, offset, include_deleted, phones);
        self.db.progress_handler(0, None::<fn() -> bool>);
        result
    }
    fn profiles_inner(
        &self,
        search: &str,
        offset: usize,
        include_deleted: bool,
        phones: &[String],
    ) -> Result<Vec<Person>> {
        // Recent use means entering a song or contest, not merely viewing
        // or selecting a profile. The indexed history tells it without a column.
        let mut stmt = sql(self.db.prepare("WITH phones(name) AS (SELECT DISTINCT value FROM json_each(?5)),
            known AS (SELECT p.id,p.name,p.created FROM players p WHERE instr(lower(p.name),lower(?1))>0 AND
                (?4 OR NOT EXISTS(SELECT 1 FROM deleted_profiles d WHERE d.player=p.id))),
            choices AS (SELECT * FROM known UNION ALL SELECT NULL,name,0 FROM phones
                WHERE instr(lower(name),lower(?1))>0 AND name NOT IN (SELECT name FROM known))
            SELECT p.id,p.name FROM choices p
            ORDER BY p.name IN (SELECT name FROM phones) DESC,max(
                coalesce((SELECT max(a.started) FROM performances f JOIN attempts a ON a.id=f.attempt WHERE f.player=p.id),0),
                coalesce((SELECT max(a.started) FROM more_performances f JOIN attempts a ON a.id=f.attempt WHERE f.player=p.id),0),
                coalesce((SELECT max(t.started) FROM tournament_players r JOIN tournaments t ON t.id=r.tournament WHERE r.player=p.id),0),
                coalesce((SELECT max(c.started) FROM contest_people r JOIN contests c ON c.id=r.contest WHERE r.player=p.id),0)
            ) DESC, p.created DESC, lower(p.name), p.id LIMIT ?3 OFFSET ?2"))?;
        let rows = sql(stmt.query_map(
            params![
                search,
                offset as i64,
                PROFILE_PAGE_SIZE as i64 + 1,
                include_deleted,
                serde_json::json!(phones).to_string()
            ],
            |r| {
                Ok(Person {
                    id: r.get(0)?,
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
    /// Which of these profiles were deleted. The settings and the saved contests may still
    /// name them.
    pub fn deleted_selections(&self, ids: &[String]) -> Result<Vec<String>> {
        let mut deleted = Vec::new();
        for id in ids {
            if is_deleted(&self.db, id)? {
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
        if !(1..=MAX_PLAYERS).contains(&start.players.len()) {
            return Err("Invalid player count".into());
        }
        // Each table refuses this only among its own players.
        let mut profiles: Vec<_> = start.players.iter().filter_map(|p| p.id.as_ref()).collect();
        let count = profiles.len();
        profiles.sort_unstable();
        profiles.dedup();
        if profiles.len() != count {
            return Err("One profile sings twice".into());
        }
        if start.difficulties.len() != start.players.len() {
            return Err("Incomplete difficulties".into());
        }
        // Also refuses one voice of a duet that was cut out as a solo song: its
        // key would be the one of no chart in the library.
        let voices = if start.song.is_duet() { 1..=2 } else { 0..=0 };
        if start.parts.len() != start.players.len()
            || !start.parts.iter().all(|part| voices.contains(part))
        {
            return Err("Invalid parts".into());
        }
        let song = fingerprint(&start.song)?;
        let payload = serde_json::to_string(&(
            &song,
            &start.category,
            &start.players,
            &start.difficulties,
            &start.mode,
            start.started,
            &start.parts,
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
            let table = performances(slot);
            sql(tx.execute(&format!("INSERT INTO {table}(attempt,slot,player,name,initial,final,difficulty,part) VALUES (?1,?2,?3,?4,?5,?5,?5,?6)"), params![start.id,slot as i64,p.id,p.name,start.difficulties[slot],start.parts[slot]]))?;
        }
        sql(tx.commit())
    }
    /// The end of a song, and what its contest got of it.
    pub fn finish(&mut self, finish: &Finish) -> Written {
        self.cache.get_mut().clear();
        if !["completed", "aborted", "failed"].contains(&finish.status.as_str()) {
            return Err("Invalid completion status".into());
        }
        let payload = serde_json::to_string(finish).map_err(|e| e.to_string())?;
        let mut tx = sql(self.db.transaction())?;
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
            "SELECT (SELECT count(*) FROM performances WHERE attempt=?1)+(SELECT count(*) FROM more_performances WHERE attempt=?1)",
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
        // Keep all slots for the contest and for matching previous records to
        // singers. A finished slot without a score is not a song result at all.
        // A score without hits still means "played, but no ranking".
        for (slot, s) in finish.scores.iter().enumerate() {
            if !(0..=10_000).contains(&s.score) {
                return Err("Invalid score".into());
            }
            let table = performances(slot);
            let result = s.score >= MIN_SONG_SCORE;
            sql(tx.execute(
                &format!("UPDATE {table} SET final=?3,changed=?4,difficulty=CASE WHEN ?4 THEN 'mixed' ELSE initial END,
                          score=?5,hit=?6,scored=?7,streak=?8 WHERE attempt=?1 AND slot=?2"),
                params![finish.id,slot as i64,finish.difficulties[slot],finish.changed,
                    result.then_some(s.score), (result && s.counted).then_some(s.hit as i64),
                    result.then_some(s.scored as i64), result.then_some(s.streak as i64)]
            ))?;
        }
        // The contest gets its own scores independently of song statistics.
        self.refused = None;
        if let Some(round) = &finish.contest {
            let part = sql(tx.savepoint())?;
            let added = if finish.status != "completed" || round.singers.len() != count {
                Err("Invalid round of a contest".into())
            } else {
                contest_store::add_round(&part, round, Some(&finish.id))
            };
            match added {
                Ok(()) => sql(part.commit())?,
                Err(WriteError::Rejected(reason)) => {
                    sql(part.finish())?;
                    self.refused = Some(reason);
                }
                Err(error) => return Err(error),
            }
        }
        sql(tx.commit())
    }
    /// Take all results of a chart along to the key that it has after an edit.
    /// `start_payload` keeps the key of the chart that was really sung.
    pub fn move_song(&mut self, song: &SongMove) -> Written {
        self.cache.get_mut().clear();
        let converted = song.conversion != Conversion::Same;
        if song.old.is_empty() || song.new.is_empty() || (converted && song.old == song.new) {
            return Err("Invalid song keys".into());
        }
        let tx = sql(self.db.transaction())?;
        let sung = tx
            .prepare("SELECT id FROM attempts WHERE song=?1")
            .and_then(|mut ids| ids.query_map([&song.old], |r| r.get(0))?.collect());
        let mut moving: Vec<String> = sql(sung)?;
        if song.shared {
            moving.retain(|id| self.came.get(id) == Some(&song.chart));
        }
        if song.old == song.new {
            return Ok(());
        }
        if !song.shared {
            // Imported results of a voice that the song has lost wait for a duet with
            // its names. The others follow.
            sql(tx.execute(
                "UPDATE imported_scores SET song=CASE WHEN ?3 AND part=2 THEN NULL ELSE ?2 END,
                 part=CASE WHEN ?3 THEN CASE part WHEN 1 THEN 0 ELSE part END
                      WHEN ?4 THEN 1 ELSE part END WHERE song=?1",
                params![
                    song.old,
                    song.new,
                    song.conversion == Conversion::DuetToSolo,
                    song.conversion == Conversion::SoloToDuet
                ],
            ))?;
        }
        // Nothing to move, or moved before: writing twice changes nothing.
        if moving.is_empty() {
            return sql(tx.commit());
        }
        let ids = serde_json::to_string(&moving).map_err(|e| e.to_string())?;
        sql(tx.execute(
            "INSERT OR IGNORE INTO songs VALUES (?1,?2,?3)",
            params![song.new, song.title, song.artist],
        ))?;
        let parts = match song.conversion {
            Conversion::Same => None,
            Conversion::SoloToDuet => Some((0, 1)),
            Conversion::DuetToSolo => Some((1, 0)),
        };
        if let Some((from, to)) = parts {
            for table in ["performances", "more_performances"] {
                sql(tx.execute(
                    &format!("UPDATE {table} SET part=?3 WHERE part=?2 AND attempt IN (SELECT value FROM json_each(?1))"),
                    params![ids, from, to],
                ))?;
            }
        }
        // The mark belongs to a solo song for good: its key never names a duet.
        sql(tx.execute(
            "INSERT OR IGNORE INTO dissolved_duets SELECT ?2 WHERE ?3 OR (NOT ?4 AND EXISTS(SELECT 1 FROM dissolved_duets WHERE song=?1))",
            params![
                song.old,
                song.new,
                song.conversion == Conversion::DuetToSolo,
                converted
            ],
        ))?;
        // One song has one name in all tables, whenever it was sung.
        sql(tx.execute(
            "UPDATE attempts SET song=?2,title=?3,artist=?4 WHERE id IN (SELECT value FROM json_each(?1))",
            params![ids, song.new, song.title, song.artist],
        ))?;
        sql(tx.commit())?;
        let chart = |id| (id, song.chart.clone());
        self.came.extend(moving.into_iter().map(chart));
        Ok(())
    }
    /// Each song for itself: one that cannot move does not hold the others.
    pub fn move_songs(&mut self, songs: &[SongMove]) -> Written {
        let mut rejected = Ok(());
        for song in songs {
            match self.move_song(song) {
                // Trying again repeats nothing that is done.
                Err(WriteError::Database(error)) => return Err(WriteError::Database(error)),
                Err(error) => rejected = Err(error),
                Ok(()) => {}
            }
        }
        rejected
    }
    /// Why the contest did not get the round that came with the last song.
    pub fn take_refused(&mut self) -> Option<String> {
        self.refused.take()
    }
    /// Average of the latest `window` results that count, if there are `least`.
    pub fn average(&self, player: &str, window: usize, least: usize) -> Result<Option<f64>> {
        let own = both(
            "SELECT attempt,score FROM known_performances WHERE player=?1 AND hit IS NOT NULL",
        );
        let query = format!(
            "SELECT count(*),avg(score) FROM (
               SELECT p.score FROM ({own}) p JOIN attempts a ON a.id=p.attempt
               WHERE a.status='completed'
               ORDER BY a.ended DESC,a.id DESC LIMIT ?2)"
        );
        let (count, average): (usize, Option<f64>) =
            sql(self
                .db
                .query_row(&query, params![player, window as i64], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                }))?;
        Ok(average.filter(|_| count >= least.max(1)))
    }
    pub fn checkpoint(&self) {
        let _ = self.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE)");
    }
}
/// Change an older file in one step, after a copy beside it.
///
/// Every start and every retry comes here again until it succeeds, so a failure
/// must not leave a copy: the lock comes first, because a file that is read-only
/// or in use needs none, and the copy of a file that stayed unchanged is removed.
fn migrate(db: &Connection, path: Option<&Path>, copy: &str, steps: &[&str]) -> Written {
    sql(db.execute_batch("BEGIN IMMEDIATE"))?;
    let backup = path.map(|path| path.with_extension(format!("{copy}-{}.sqlite3", new_id())));
    let change = || {
        if let (Some(path), Some(backup)) = (path, &backup) {
            copy_file(path, backup)?;
        }
        steps.iter().try_for_each(|step| db.execute_batch(step))?;
        db.execute_batch("COMMIT")
    };
    let changed = change();
    if changed.is_err() {
        let _ = db.execute_batch("ROLLBACK");
        if let Some(backup) = backup {
            // SQLite leaves the journal of a copy that found the disk full.
            let _ = std::fs::remove_file(backup.with_extension("sqlite3-journal"));
            let _ = std::fs::remove_file(backup);
        }
    }
    sql(changed)
}
/// SQLite makes no copy through a connection that holds the write lock. Another
/// one still reads the unchanged file.
pub(super) fn copy_file(path: &Path, copy: &Path) -> rusqlite::Result<()> {
    use rusqlite::{DatabaseName, Error::SqliteFailure};
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?
        .backup(DatabaseName::Main, copy, None)
        // The text of a failed step is "not an error". The code knows better.
        .map_err(|error| match error {
            SqliteFailure(code, _) => SqliteFailure(code, None),
            other => other,
        })
}
pub(super) fn is_deleted(db: &Connection, profile: &str) -> std::result::Result<bool, WriteError> {
    sql(db.query_row(
        "SELECT EXISTS(SELECT 1 FROM deleted_profiles WHERE player=?1)",
        [profile],
        |r| r.get(0),
    ))
}
pub(super) fn ensure_person(tx: &Connection, person: &Person) -> Written {
    if let Some(id) = &person.id {
        if is_deleted(tx, id)? {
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
