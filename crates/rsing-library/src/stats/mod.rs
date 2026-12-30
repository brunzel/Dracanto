//! Local statistics records and SQLite storage. No audio or renderer ownership.
mod best;
pub mod charts;
pub mod contests;
mod erase;
mod library;
mod query;
mod store;
pub mod ultrastar;
pub mod worker;
pub use best::{TopList, TopRow, TOP_ROWS};
pub use contests::{
    ContestPeople, ContestPlace, ContestRound, ContestSinger, ContestStart, ContestState,
    ContestStatus, Holder, PlaceChange,
};
pub use erase::{Erasable, Erase, EraseError, ResultId, Subject};
pub use library::library_page;
pub use query::{
    BestResult, Cell, Leaders, Page, PartRecords, Query, Ranked, Ranking, Row, SongHistory,
    SongPast, Spotlight, View,
};
use rsing_format::Song;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
pub use store::{Store, MAX_SELECTIONS};

pub const SCORING_VERSION: i64 = 1;
/// Version 2 rated the lyrics, too. Such rounds are read but never written.
pub const LATEST_SCORING_VERSION: i64 = 2;
pub const PAGE_SIZE: usize = 10;
/// How many rows of a table are read at once. A list scrolls inside of them, and the
/// next ones are read before it gets to their end.
pub const ROWS_READ: usize = 200;
pub const PROFILE_PAGE_SIZE: usize = 12;
pub type Result<T> = std::result::Result<T, String>;

/// Why a record was not written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The record itself is invalid. Trying again cannot help.
    Rejected(String),
    /// The database is busy, full or unreachable. The same record may succeed.
    Database(String),
}
impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (Self::Rejected(message) | Self::Database(message)) = self;
        f.write_str(message)
    }
}
impl From<String> for WriteError {
    fn from(message: String) -> Self {
        Self::Rejected(message)
    }
}
impl From<&str> for WriteError {
    fn from(message: &str) -> Self {
        Self::Rejected(message.into())
    }
}
impl From<WriteError> for String {
    fn from(error: WriteError) -> Self {
        error.to_string()
    }
}
impl From<rusqlite::Error> for WriteError {
    fn from(error: rusqlite::Error) -> Self {
        use rusqlite::{Error, ErrorCode};
        let message = error.to_string();
        match error {
            // A missing row means that the matching start was rejected.
            Error::QueryReturnedNoRows
            | Error::ToSqlConversionFailure(_)
            | Error::FromSqlConversionFailure(..)
            | Error::IntegralValueOutOfRange(..)
            | Error::InvalidColumnType(..) => Self::Rejected(message),
            Error::SqliteFailure(e, _)
                if matches!(
                    e.code,
                    ErrorCode::ConstraintViolation | ErrorCode::TooBig | ErrorCode::TypeMismatch
                ) =>
            {
                Self::Rejected(message)
            }
            _ => Self::Database(message),
        }
    }
}

pub fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}
/// Short presentation label derived from the complete persistent identity.
pub fn short_id(id: &str) -> String {
    format!("{:x}", Sha256::digest(id.as_bytes()))[..8].to_string()
}

/// Process-local sequence plus process/time namespace, retained across retries.
pub fn new_id() -> String {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    format!(
        "{ns:032x}-{:08x}-{:016x}",
        std::process::id(),
        SEQUENCE.fetch_add(1, Ordering::Relaxed)
    )
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Person {
    pub id: Option<String>,
    pub name: String,
}
impl Person {
    pub fn named(name: String) -> Self {
        Self {
            id: Some(new_id()),
            name,
        }
    }
    pub fn guest(name: String) -> Self {
        Self { id: None, name }
    }
}
#[derive(Clone, Debug)]
pub struct Start {
    pub id: String,
    pub song: Song,
    pub category: String,
    pub players: Vec<Person>,
    /// One per player.
    pub difficulties: Vec<String>,
    /// The voice of every player: 0 in a solo song, 1 or 2 in a duet. `song` is
    /// the whole chart in both cases, because its key belongs to all parts.
    pub parts: Vec<u8>,
    pub mode: String,
    pub started: i64,
}
fn counted() -> bool {
    true
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Score {
    /// False when the microphone failed: kept in the attempt, but left out of
    /// highscores and player statistics.
    #[serde(default = "counted", skip_serializing_if = "Clone::clone")]
    pub counted: bool,
    pub score: i64,
    pub hit: usize,
    pub scored: usize,
    pub streak: usize,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Finish {
    pub id: String,
    pub ended: i64,
    pub status: String,
    /// The final one of every player.
    pub difficulties: Vec<String>,
    pub changed: bool,
    pub scores: Vec<Score>,
    pub round: Option<RoundResult>,
    /// Only for a round whose mode decides who wins. The files know it as `contest`.
    #[serde(default, rename = "contest", skip_serializing_if = "Option::is_none")]
    pub by_mode: Option<ModeResult>,
    /// The round of the contest that the song was sung in. So far only the payload of the
    /// attempt keeps it.
    #[serde(
        default,
        rename = "contest_round",
        skip_serializing_if = "Option::is_none"
    )]
    pub contest: Option<ContestRound>,
}
/// How a round of a Challenge or of Teams ended by the rule of its mode. The
/// scores of the attempt itself stay what was sung.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModeResult {
    /// "challenge" or "party".
    pub contest: String,
    /// Code of the mode.
    pub mode: String,
    /// One per player: the points that counted, and who won.
    pub points: Vec<i64>,
    pub won: Vec<bool>,
    /// Hits or marks, if the mode counts them.
    pub marks: Option<Vec<u32>>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tournament {
    pub id: String,
    pub started: i64,
    pub rounds: usize,
    pub players: Vec<Person>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoundResult {
    pub tournament: String,
    pub number: usize,
    pub players: [usize; 2],
    pub category: String,
    pub jokers: usize,
    /// Final ranks from the authoritative pure Challenge state.
    pub ranks: Option<Vec<usize>>,
}

/// What an edit made of a chart, as far as its stored results are concerned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversion {
    /// Solo song stays solo song, duet stays duet.
    Same,
    /// The results of the solo song become those of part 1.
    SoloToDuet,
    /// The results of part 1 become those of the solo song. Those of part 2
    /// keep their part: they stay in the history but hold no record.
    DuetToSolo,
}

impl Conversion {
    fn convert(self, records: &mut PartRecords) {
        let (from, to) = match self {
            Self::Same => return,
            Self::SoloToDuet => (0, 1),
            Self::DuetToSolo => (1, 0),
        };
        let mut kept = std::mem::take(&mut records[from]);
        for best in kept.iter_mut().flatten() {
            best.part = to as u8;
        }
        *records = PartRecords::default();
        records[to] = kept;
    }
}

/// Results that follow their chart after an edit gave it another key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SongMove {
    pub old: String,
    pub new: String,
    /// The names of the edited chart.
    pub title: String,
    pub artist: String,
    pub conversion: Conversion,
    /// The file of the edited chart.
    pub chart: PathBuf,
    /// Another file still has the old content, and the results stay with it.
    /// Only those go on that came there with this chart: a duet that was
    /// dissolved into a song of the library has brought its own.
    pub shared: bool,
}

impl SongMove {
    /// From a chart as the library knew it to the same chart after an edit.
    /// None if the results already belong to it, or if one has no key.
    pub fn between(old: &crate::SongFacts, new: &crate::SongIndexEntry) -> Option<Self> {
        let keys = (&old.key, &new.facts.key);
        if keys.0 == keys.1 || keys.0.is_empty() || keys.1.is_empty() {
            return None;
        }
        Some(Self {
            old: keys.0.clone(),
            new: keys.1.clone(),
            title: new.title.clone(),
            artist: new.artist.clone(),
            conversion: match (old.duet, new.facts.duet) {
                (false, true) => Conversion::SoloToDuet,
                (true, false) => Conversion::DuetToSolo,
                _ => Conversion::Same,
            },
            chart: new.txt_path.clone(),
            shared: false,
        })
    }
}

/// v1 canonical chart: length-prefixed UTF-8 identity labels, big-endian finite
/// IEEE-754 numbers (negative zero normalized), line boundaries and note kinds.
/// Media names, paths, category and display lyrics deliberately do not participate.
/// The names in `recorded_as` come first, because stored scores belong to them.
pub fn fingerprint(song: &Song) -> Result<String> {
    fn number(hash: &mut Sha256, value: f64) -> Result<()> {
        if !value.is_finite() {
            return Err("Non-finite chart timing".into());
        }
        hash.update(
            if value == 0.0 { 0.0f64 } else { value }
                .to_bits()
                .to_be_bytes(),
        );
        Ok(())
    }
    let mut hash = Sha256::new();
    hash.update(b"rsing-chart-v1");
    let names = (&song.metadata.title, &song.metadata.artist);
    let recorded = song.metadata.recorded_as.as_ref();
    let (title, artist) = recorded.map_or(names, |(title, artist)| (title, artist));
    for label in [title, artist] {
        let label = label.trim();
        hash.update((label.len() as u64).to_be_bytes());
        hash.update(label.as_bytes());
    }
    number(&mut hash, song.metadata.bpm)?;
    hash.update(song.metadata.gap_ms.to_be_bytes());
    for section in [&song.lines, &song.p1_lines, &song.p2_lines] {
        hash.update((section.len() as u64).to_be_bytes());
        for line in section {
            number(&mut hash, line.end_beat)?;
            hash.update((line.notes.len() as u64).to_be_bytes());
            for n in &line.notes {
                hash.update(n.note_type.symbol().as_bytes());
                number(&mut hash, n.start_beat)?;
                number(&mut hash, n.length)?;
                hash.update(n.pitch.to_be_bytes());
            }
        }
    }
    Ok(format!("v1:{:x}", hash.finalize()))
}

#[cfg(test)]
mod tests;
