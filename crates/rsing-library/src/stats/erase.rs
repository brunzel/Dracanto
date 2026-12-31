//! Take results out of the statistics for good. A copy of the file comes first.
//!
//! Everybody keeps what they sang: from a round with several singers only the chosen
//! results go. Rounds and contests with nothing left go with their last result. The round
//! that is being sung is never touched, because its result has to fit to what is stored. A
//! contest that is still open stays without the rounds that were deleted: it carries its
//! table along itself.
use super::contest_store;
use super::store::{both, copy_file, Store};
use super::ultrastar::ROUNDS;
use super::*;
use rusqlite::{params, params_from_iter, types::Value as Bound, OptionalExtension, Transaction};
use std::path::Path;

/// One stored result.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResultId {
    /// The singer in this place of a round.
    Sung { attempt: String, slot: usize },
    /// A line of the results from UltraStar.
    Imported(i64),
}

impl ResultId {
    /// As the pages of the statistics write it: the round and the place in it, or the
    /// line behind a `#`.
    pub(super) fn parse(text: &str) -> Option<Self> {
        if let Some(line) = text.strip_prefix('#') {
            return line.parse().ok().map(Self::Imported);
        }
        let (attempt, slot) = text.rsplit_once(' ')?;
        Some(Self::Sung {
            attempt: attempt.into(),
            slot: slot.parse().ok()?,
        })
    }
}

/// Which results go.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Erase {
    Result(ResultId),
    /// Those of one day in local time, like `2026-12-30`.
    Day(String),
    /// Those of a song by its key. One that only UltraStar knows is known by its names.
    Song(String),
    /// Those of a singer, with or without a profile.
    Singer(String),
    All,
}

/// What a row of the statistics is about.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Subject {
    pub result: Option<ResultId>,
    pub song: String,
    pub singer: String,
}

/// What can be deleted from a row, and how many results that is.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Erasable {
    /// The names of the singer and of the song, if the row has them.
    pub singer: String,
    pub song: String,
    /// When the result of the row was sung, in seconds since 1970, or 0.
    pub sung: i64,
    pub choices: Vec<(Erase, usize)>,
}

/// Why nothing was deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EraseError {
    /// The copy could not be written.
    NoCopy(String),
    Failed(String),
}

impl std::fmt::Display for EraseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::NoCopy(cause) | Self::Failed(cause)) = self;
        f.write_str(cause)
    }
}

impl From<rusqlite::Error> for EraseError {
    fn from(error: rusqlite::Error) -> Self {
        Self::Failed(error.to_string())
    }
}

/// Everything that can go, one line per result. `slot` is the line of an import.
/// Keep empty slots for deletion too, but only count actual song and contest
/// results in the dialog. An interrupted attempt still has a history entry.
fn results() -> String {
    let sung = both(
        "SELECT 0 AS imported,f.attempt AS attempt,f.slot AS slot,f.player AS player,
         f.name AS name,a.song AS song,a.title AS title,coalesce(a.ended,a.started) AS sung,
         (f.score IS NOT NULL OR a.status='interrupted' OR
          EXISTS(SELECT 1 FROM contest_rounds r WHERE r.attempt=a.id)) AS visible
         FROM known_performances f JOIN attempts a ON a.id=f.attempt
         WHERE a.status!='in_progress'",
    );
    format!("({sung} UNION ALL SELECT 1,'',line,player,name,chart,title,ended,1 FROM ({ROUNDS}))")
}

/// The day of a result in local time.
const DAY: &str = "date(sung,'unixepoch','localtime')";

impl Erase {
    /// The rows of [`results`] that are meant.
    fn condition(&self) -> (String, Vec<Bound>) {
        let text = |text: &String| vec![Bound::from(text.clone())];
        let (condition, bound) = match self {
            Self::Result(ResultId::Sung { attempt, slot }) => {
                let bound = vec![attempt.clone().into(), (*slot as i64).into()];
                ("imported=0 AND attempt=?1 AND slot=?2", bound)
            }
            Self::Result(ResultId::Imported(line)) => {
                ("imported=1 AND slot=?1", vec![(*line).into()])
            }
            Self::Day(day) => return (format!("sung>0 AND {DAY}=?1"), text(day)),
            Self::Song(song) => ("song=?1", text(song)),
            Self::Singer(singer) => ("player=?1", text(singer)),
            Self::All => ("1", Vec::new()),
        };
        (condition.into(), bound)
    }
}

impl Store {
    /// What can be deleted from a row of the statistics. Only what has results is there.
    pub fn erasable(&self, about: &Subject) -> Result<Erasable> {
        self.limited(|| self.read_erasable(about).map_err(|e| e.to_string()))
    }

    fn read_erasable(&self, about: &Subject) -> rusqlite::Result<Erasable> {
        let results = format!("(SELECT * FROM {} WHERE visible)", results());
        let mut found = Erasable::default();
        let (mut song, mut singer) = (about.song.clone(), about.singer.clone());
        let mut wanted = Vec::new();
        if let Some(result) = &about.result {
            let result = Erase::Result(result.clone());
            let (condition, bound) = result.condition();
            let sql = format!("SELECT song,player,sung,{DAY} FROM {results} WHERE {condition}");
            let row = self
                .db
                .query_row(&sql, params_from_iter(bound), |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .optional()?;
            if let Some(row) = row {
                let day: Option<String>;
                (song, singer, found.sung, day) = row;
                wanted.push(result);
                wanted.extend(day.filter(|_| found.sung > 0).map(Erase::Day));
            }
        }
        // The newest name is the one that people know.
        let name = |column: &str, of: &Erase| {
            let (condition, bound) = of.condition();
            let sql = format!(
                "SELECT {column} FROM {results} WHERE {condition} ORDER BY imported,sung DESC LIMIT 1"
            );
            let name = self
                .db
                .query_row(&sql, params_from_iter(bound), |r| r.get(0));
            name.optional().map(Option::unwrap_or_default)
        };
        if !song.is_empty() {
            let song = Erase::Song(song);
            found.song = name("title", &song)?;
            wanted.push(song);
        }
        if !singer.is_empty() {
            let singer = Erase::Singer(singer);
            found.singer = name("name", &singer)?;
            wanted.push(singer);
        }
        wanted.push(Erase::All);
        for what in wanted {
            let (condition, bound) = what.condition();
            let sql = format!("SELECT count(*) FROM {results} WHERE {condition}");
            let count: usize = self
                .db
                .query_row(&sql, params_from_iter(bound), |r| r.get(0))?;
            if count > 0 {
                found.choices.push((what, count));
            }
        }
        Ok(found)
    }

    /// Delete results and tell how many there were. If anything fails, all of them stay.
    pub fn erase(&mut self, what: &Erase) -> std::result::Result<usize, EraseError> {
        self.cache.get_mut().clear();
        let (condition, bound) = what.condition();
        self.db.execute_batch(
            "CREATE TEMP TABLE IF NOT EXISTS doomed(
              imported INTEGER,attempt TEXT,slot INTEGER,PRIMARY KEY(imported,attempt,slot));
             DELETE FROM doomed;",
        )?;
        let sql = format!(
            "INSERT INTO doomed SELECT imported,attempt,slot FROM {} WHERE {condition}",
            results()
        );
        let slots = self.db.execute(&sql, params_from_iter(&bound))?;
        if slots == 0 && *what != Erase::All {
            return Ok(0);
        }
        let count = self.db.query_row(
            &format!(
                "SELECT count(*) FROM {} WHERE visible AND {condition}",
                results()
            ),
            params_from_iter(bound),
            |r| r.get(0),
        )?;
        self.keep_copy()?;
        let tx = self.db.transaction()?;
        remove(&tx, what)?;
        tx.commit()?;
        Ok(count)
    }

    /// Before the first deletion since the start the file is copied. The copy takes the
    /// place of the last one only when it is complete.
    fn keep_copy(&mut self) -> std::result::Result<(), EraseError> {
        let Some(path) = self.path.as_deref().filter(|_| !self.copied) else {
            return Ok(());
        };
        let new = path.with_extension("before-delete.new.sqlite3");
        discard(&new);
        let copied = copy_file(path, &new)
            .map_err(|e| e.to_string())
            .and_then(|()| {
                let copy = path.with_extension("before-delete.sqlite3");
                std::fs::rename(&new, copy).map_err(|e| e.to_string())
            });
        copied.map_err(|cause| {
            discard(&new);
            EraseError::NoCopy(cause)
        })?;
        self.copied = true;
        Ok(())
    }
}

/// Remove a copy that was not finished, with what SQLite leaves beside it.
fn discard(copy: &Path) {
    for extension in ["sqlite3", "sqlite3-journal", "sqlite3-wal", "sqlite3-shm"] {
        let _ = std::fs::remove_file(copy.with_extension(extension));
    }
}

/// Delete what stands in `doomed`, and what else belongs to it.
fn remove(tx: &Transaction<'_>, what: &Erase) -> rusqlite::Result<()> {
    forget_in_payloads(tx)?;
    tx.execute(
        "DELETE FROM contest_singers WHERE (contest,number,slot) IN (
          SELECT r.contest,r.number,d.slot FROM doomed d JOIN contest_rounds r ON r.attempt=d.attempt
          WHERE d.imported=0)",
        [],
    )?;
    remove_from_medleys(tx, what)?;
    for table in ["contest_results", "performances", "more_performances"] {
        tx.execute(
            &format!(
                "DELETE FROM {table} WHERE (attempt,slot) IN
                 (SELECT attempt,slot FROM doomed WHERE imported=0)"
            ),
            [],
        )?;
    }
    tx.execute(
        "DELETE FROM imported_scores WHERE rowid IN (SELECT slot FROM doomed WHERE imported=1)",
        [],
    )?;
    tx.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS emptied(id TEXT PRIMARY KEY);
         CREATE TEMP TABLE IF NOT EXISTS played(id TEXT PRIMARY KEY);
         DELETE FROM emptied; DELETE FROM played;
         INSERT INTO emptied SELECT DISTINCT attempt FROM doomed WHERE imported=0
          AND attempt NOT IN (SELECT attempt FROM performances)
          AND attempt NOT IN (SELECT attempt FROM more_performances);
         INSERT INTO played SELECT DISTINCT tournament FROM tournament_rounds
          WHERE attempt IN (SELECT id FROM emptied);",
    )?;
    if *what == Erase::All {
        // Tournaments that nobody has sung in go with the others.
        tx.execute(
            "INSERT OR IGNORE INTO played SELECT id FROM tournaments",
            [],
        )?;
    }
    tx.execute_batch(
        "DELETE FROM tournament_rounds WHERE attempt IN (SELECT id FROM emptied);
         DELETE FROM contest_results WHERE attempt IN (SELECT id FROM emptied);
         DELETE FROM attempts WHERE id IN (SELECT id FROM emptied);
         DELETE FROM played WHERE id IN (SELECT tournament FROM tournament_rounds);
         DELETE FROM tournament_players WHERE tournament IN (SELECT id FROM played);
         DELETE FROM tournaments WHERE id IN (SELECT id FROM played);
         DELETE FROM songs WHERE id NOT IN (SELECT song FROM attempts)
          AND id NOT IN (SELECT song FROM dissolved_duets);
         DELETE FROM doomed; DELETE FROM emptied; DELETE FROM played;",
    )?;
    contest_store::tidy(tx)
}

/// A medley leaves no results, so nothing of it is in `doomed`. What a contest got of it
/// goes along with everything of a day or of a singer.
fn remove_from_medleys(tx: &Transaction<'_>, what: &Erase) -> rusqlite::Result<()> {
    let turns = "DELETE FROM contest_singers WHERE (contest,number,slot) IN (
        SELECT contest,number,slot FROM every_turn WHERE attempt IS NULL AND";
    match what {
        Erase::Day(day) => {
            let day_of = DAY.replace("sung", "ended");
            tx.execute(&format!("{turns} {day_of}=?1)"), [day])?;
        }
        Erase::Singer(singer) => {
            tx.execute(&format!("{turns} player=?1)"), [singer])?;
        }
        Erase::All => {
            tx.execute(&format!("{turns} 1)"), [])?;
        }
        Erase::Result(_) | Erase::Song(_) => {}
    }
    Ok(())
}

/// A round that others sang, too, stays. What it keeps of its start and its end must
/// not tell of the deleted singers any more.
fn forget_in_payloads(tx: &Transaction<'_>) -> rusqlite::Result<()> {
    let shared = both("SELECT attempt,slot FROM performances");
    let mut rounds = tx.prepare(&format!(
        "SELECT d.attempt,json_group_array(d.slot),a.start_payload,a.finish_payload
         FROM doomed d JOIN attempts a ON a.id=d.attempt
         WHERE d.imported=0 AND EXISTS(SELECT 1 FROM ({shared}) s WHERE s.attempt=d.attempt
          AND s.slot NOT IN (SELECT slot FROM doomed o WHERE o.imported=0 AND o.attempt=d.attempt))
         GROUP BY d.attempt"
    ))?;
    let mut write =
        tx.prepare("UPDATE attempts SET start_payload=?2,finish_payload=?3 WHERE id=?1")?;
    let mut rows = rounds.query([])?;
    while let Some(row) = rows.next()? {
        let (id, slots): (String, String) = (row.get(0)?, row.get(1)?);
        let slots: Vec<usize> = serde_json::from_str(&slots).unwrap_or_default();
        let (start, finish): (String, Option<String>) = (row.get(2)?, row.get(3)?);
        let start = without(&start, &slots, forget_start);
        let finish = finish.map(|finish| without(&finish, &slots, forget_finish));
        write.execute(params![id, start, finish])?;
    }
    Ok(())
}

/// The payload after `forget` has cleared every one of these places.
fn without(
    payload: &str,
    slots: &[usize],
    forget: impl Fn(&mut serde_json::Value, usize),
) -> String {
    // What cannot be read is not kept.
    let mut payload = serde_json::from_str(payload).unwrap_or_default();
    for &slot in slots {
        forget(&mut payload, slot);
    }
    payload.to_string()
}

fn forget_start(start: &mut serde_json::Value, slot: usize) {
    if let Some(singer) = start.pointer_mut(&format!("/2/{slot}")) {
        *singer = serde_json::json!(Person::guest(String::new()));
    }
}

fn forget_finish(finish: &mut serde_json::Value, slot: usize) {
    let nothing = Score {
        counted: false,
        score: 0,
        hit: 0,
        scored: 0,
        streak: 0,
    };
    let empty = [
        ("scores", serde_json::json!(nothing)),
        (
            "contest_round/singers",
            serde_json::json!(ContestSinger::default()),
        ),
        // The payloads of Dracanto up to 1.4.2.
        ("contest/points", 0.into()),
        ("contest/won", false.into()),
        ("contest/marks", 0.into()),
    ];
    for (of, empty) in empty {
        if let Some(value) = finish.pointer_mut(&format!("/{of}/{slot}")) {
            *value = empty;
        }
    }
}
