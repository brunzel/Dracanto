//! The scores of UltraStar Deluxe: reading its database, keeping its results beside
//! those of the game, and writing such a database.
//!
//! UltraStar knows a song by artist and title only, and a singer by the name. So a
//! person decides who is who, and which chart is meant if several have the same names.
//! Imported results are in a table of their own: they are no plays, can be taken out
//! again completely, and wait there for songs that the library does not have.
//!
//! What UltraStar stores was read in its source (`UDataBase.pas`): the difficulty is 0
//! to 2, `TrackCount` the number of voices, `TrackMask` one bit for the voice that was
//! sung, and the date the time on the clock of the computer as if it were UTC.

use super::store::both;
use super::*;
use crate::search::fold;
use crate::{SongIndexEntry, DIFFICULTIES};
use rsing_platform::config::{clock_to_utc, utc_to_clock};
use rusqlite::{params, types::ValueRef, Connection, OpenFlags};
use std::collections::{hash_map::Entry, BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};

pub(super) const TABLE: &str = "CREATE TABLE IF NOT EXISTS imported_scores (
 artist TEXT NOT NULL, title TEXT NOT NULL, track INTEGER NOT NULL CHECK(track BETWEEN 0 AND 2),
 difficulty TEXT NOT NULL CHECK(difficulty IN ('easy','medium','hard')), name TEXT NOT NULL,
 score INTEGER NOT NULL CHECK(score BETWEEN 0 AND 10000), clock INTEGER NOT NULL,
 repeat INTEGER NOT NULL, song TEXT, part INTEGER NOT NULL CHECK(part BETWEEN 0 AND 2),
 player TEXT REFERENCES players(id), ended INTEGER NOT NULL, imported INTEGER NOT NULL,
 PRIMARY KEY(artist,title,track,difficulty,name,score,clock,repeat)
);
CREATE INDEX IF NOT EXISTS imported_song ON imported_scores(song);";
/// The results that belong to a song, for the lists of best results.
pub(super) const IMPORTED: &str = "SELECT song,title,artist,part,difficulty,player,
 name,score,ended,line AS slot FROM known_imports WHERE song IS NOT NULL";
/// Every result with its song and its round. A song that is not there is known by
/// its names. Who sang together has the same date; without a date everybody sang
/// alone.
pub(super) const ROUNDS: &str =
    "SELECT *,chart||CASE ended WHEN 0 THEN ' #'||line ELSE ' @'||ended END AS round
 FROM (SELECT *,coalesce(song,lower(artist)||' / '||lower(title)) AS chart FROM known_imports)";
/// The extension of the file `Ultrastar.db`.
pub const EXTENSION: &str = "db";
/// No two clocks on earth are further apart, and all by whole quarters of an hour.
const ZONES_APART: i64 = 26 * 3600;
const QUARTER_HOUR: i64 = 900;
/// More rows than anybody has sung are a damaged or a strange file.
const ROWS_MAX: usize = 500_000;

/// One result as the file has it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Found {
    pub artist: String,
    pub title: String,
    /// 0 for a solo song, 1 or 2 for the voice of a duet.
    pub track: u8,
    /// One of [`DIFFICULTIES`].
    pub difficulty: &'static str,
    pub name: String,
    pub score: i64,
    /// Time on the clock of that computer, 0 if the file has none.
    pub clock: i64,
    /// Counts results that are equal in everything else, so that both stay and a second
    /// import still finds them again.
    pub repeat: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Source {
    pub scores: Vec<Found>,
    /// Rows without a usable score, level, voice or song.
    pub unusable: usize,
}

/// Why a file was not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ReadError {
    /// No database, or one of another program.
    Foreign,
    Unreadable(String),
}

/// Read the results. The file is never changed.
pub fn read(path: &Path) -> std::result::Result<Source, ReadError> {
    std::fs::File::open(path).map_err(|e| ReadError::Unreadable(e.to_string()))?;
    let failed = |error: rusqlite::Error| match error.sqlite_error_code() {
        Some(rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt) => {
            ReadError::Foreign
        }
        _ => ReadError::Unreadable(error.to_string()),
    };
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let db = Connection::open_with_flags(path, flags).map_err(failed)?;
    db.busy_timeout(std::time::Duration::from_secs(1))
        .map_err(failed)?;
    let columns = |table: &str| -> rusqlite::Result<Vec<String>> {
        let mut names = db.prepare("SELECT lower(name) FROM pragma_table_info(?1)")?;
        let names = names.query_map([table], |r| r.get(0))?;
        names.collect()
    };
    let (scores, songs) = (
        columns("us_scores").map_err(failed)?,
        columns("us_songs").map_err(failed)?,
    );
    let has = |columns: &[String], names: &[&str]| {
        names.iter().all(|name| columns.iter().any(|c| c == name))
    };
    if !has(&scores, &["songid", "difficulty", "player", "score"])
        || !has(&songs, &["id", "artist", "title"])
    {
        return Err(ReadError::Foreign);
    }
    // Older versions have neither duets nor dates.
    let or = |name: &'static str, other: &'static str| {
        let there = has(&scores, &[name]);
        if there {
            format!("coalesce(s.{name},{other})")
        } else {
            other.to_string()
        }
    };
    let query = format!(
        "SELECT o.artist,o.title,s.player,s.difficulty,s.score,{},{},{}
         FROM us_scores s JOIN us_songs o ON o.id=s.songid ORDER BY s.rowid LIMIT {ROWS_MAX}",
        or("trackcount", "1"),
        or("trackmask", "1"),
        or("date", "0"),
    );
    let mut source = Source::default();
    let all: usize = db
        .query_row("SELECT count(*) FROM us_scores", [], |r| r.get(0))
        .map_err(failed)?;
    let mut seen: HashMap<Found, u32> = HashMap::new();
    let mut rows = db.prepare(&query).map_err(failed)?;
    let mut rows = rows.query([]).map_err(failed)?;
    while let Some(row) = rows.next().map_err(failed)? {
        if let Some(mut score) = found(row) {
            let known = seen.entry(score.clone()).or_default();
            score.repeat = *known;
            *known += 1;
            source.scores.push(score);
        }
    }
    // Also those whose song is missing in the file.
    source.unusable = all.saturating_sub(source.scores.len());
    Ok(source)
}

fn found(row: &rusqlite::Row) -> Option<Found> {
    // Version 1.01 wrote CP1252, and version 1.1 a zero behind every text.
    let text = |at: usize| {
        let bytes = match row.get_ref(at).ok()? {
            ValueRef::Text(bytes) | ValueRef::Blob(bytes) => bytes,
            _ => return None,
        };
        let text = std::str::from_utf8(bytes)
            .map(str::to_string)
            .unwrap_or_else(|_| rsing_format::cp1252::decode_cp1252(bytes));
        let text = text.trim_end_matches('\0').trim().to_string();
        (!text.is_empty()).then_some(text)
    };
    let number = |at: usize| match row.get_ref(at).ok()? {
        ValueRef::Integer(value) => Some(value),
        ValueRef::Real(value) => Some(value as i64),
        _ => None,
    };
    let track = match (number(5)?, number(6)?) {
        (1, 1) => 0,
        // Both voices at once are the score of nobody here.
        (2, mask @ (1 | 2)) => mask as u8,
        _ => return None,
    };
    Some(Found {
        artist: text(0)?,
        title: text(1)?,
        name: text(2)?,
        difficulty: DIFFICULTIES.get(usize::try_from(number(3)?).ok()?)?,
        score: number(4).filter(|score| (1..=10_000).contains(score))?,
        track,
        clock: number(7).unwrap_or(0).max(0),
        repeat: 0,
    })
}

/// Artist, title, and whether it is a duet: all that UltraStar knows of a song.
type Name = (String, String, bool);

/// The charts of the library by their names.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongNames {
    exact: HashMap<Name, Vec<String>>,
    /// Without upper case and accents.
    folded: HashMap<Name, Vec<String>>,
}

/// The chart that a name means.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Match {
    None,
    One(String),
    /// Different charts have this name.
    Several(Vec<String>),
}

impl SongNames {
    pub fn new(songs: &[SongIndexEntry]) -> Self {
        let mut names = Self::default();
        for song in songs.iter().filter(|song| !song.facts.key.is_empty()) {
            let (artist, title) = (song.artist.trim(), song.title.trim());
            let duet = song.facts.duet;
            for (list, name) in [
                (&mut names.exact, (artist.into(), title.into(), duet)),
                (&mut names.folded, (fold(artist), fold(title), duet)),
            ] {
                let charts: &mut Vec<String> = list.entry(name).or_default();
                if !charts.contains(&song.facts.key) {
                    charts.push(song.facts.key.clone());
                }
            }
        }
        names
    }

    pub fn find(&self, artist: &str, title: &str, duet: bool) -> Match {
        let exact = self.exact.get(&(artist.into(), title.into(), duet));
        let folded = || self.folded.get(&(fold(artist), fold(title), duet));
        match exact.or_else(folded).map(Vec::as_slice) {
            None | Some([]) => Match::None,
            Some([one]) => Match::One(one.clone()),
            Some(several) => Match::Several(several.to_vec()),
        }
    }
}

/// A song of the file that could be several charts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unclear {
    pub name: Name,
    pub scores: usize,
    /// Keys of the charts.
    pub charts: Vec<String>,
}

/// What an import would do, before anything is stored.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Preview {
    pub source: Source,
    /// Singers and how many results they have, the most active one first.
    pub singers: Vec<(String, usize)>,
    pub fitting: usize,
    pub missing: usize,
    pub unclear: Vec<Unclear>,
    songs: HashMap<Name, String>,
}

impl Preview {
    pub fn new(source: Source, names: &SongNames) -> Self {
        let mut preview = Self::default();
        let mut singers: BTreeMap<&str, usize> = BTreeMap::new();
        let mut songs: BTreeMap<Name, usize> = BTreeMap::new();
        for score in &source.scores {
            *singers.entry(&score.name).or_default() += 1;
            *songs.entry(score.song()).or_default() += 1;
        }
        let mut singers: Vec<_> = singers
            .into_iter()
            .map(|(name, count)| (name.to_string(), count))
            .collect();
        singers.sort_by_key(|(_, count)| std::cmp::Reverse(*count));
        preview.singers = singers;
        for (name, scores) in songs {
            match names.find(&name.0, &name.1, name.2) {
                Match::None => preview.missing += scores,
                Match::One(chart) => {
                    preview.fitting += scores;
                    preview.songs.insert(name, chart);
                }
                Match::Several(charts) => preview.unclear.push(Unclear {
                    name,
                    scores,
                    charts,
                }),
            }
        }
        preview.source = source;
        preview
    }

    /// The answers of the person: who a name is, and which chart an unclear song. A
    /// name without an answer stays as it is, a song without one is stored for later.
    pub fn import(
        self,
        people: HashMap<String, Person>,
        charts: impl IntoIterator<Item = (Name, String)>,
    ) -> Import {
        let mut songs = self.songs;
        songs.extend(charts);
        Import {
            scores: self.source.scores,
            songs,
            people,
            time: now(),
        }
    }
}

impl Found {
    fn song(&self) -> Name {
        (self.artist.clone(), self.title.clone(), self.track != 0)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Import {
    scores: Vec<Found>,
    songs: HashMap<Name, String>,
    people: HashMap<String, Person>,
    time: i64,
}

/// How many imported results there are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub all: usize,
    /// Those that wait for their song.
    pub without_song: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Singers {
    pub profiles: Vec<Person>,
    /// Names of UltraStar that were imported before, and the profile that they got then.
    pub known: HashMap<String, Option<Person>>,
    /// The charts that imported songs belong to.
    pub songs: HashMap<Name, String>,
}

/// A result of this game, to know it again in a file that this game has written.
struct Own {
    clock: i64,
    song: String,
    artist: String,
    title: String,
    player: String,
    name: String,
}

impl Own {
    /// Points and difficulty are equal already. The voice says nothing: a chart may have
    /// become a duet since the export.
    fn is(&self, found: &Found, chart: Option<&String>, person: Option<&Person>) -> bool {
        let apart = (self.clock - found.clock).abs();
        if apart == 0 {
            return true;
        }
        // The file has the time of a clock on the wall, perhaps in another country.
        if apart > ZONES_APART || apart % QUARTER_HOUR != 0 {
            return false;
        }
        let profile = person.and_then(|person| person.id.as_ref());
        let singer = profile == Some(&self.player) || fold(&self.name) == fold(&found.name);
        let names =
            || fold(&self.artist) == fold(&found.artist) && fold(&self.title) == fold(&found.title);
        singer && (chart == Some(&self.song) || names())
    }
}

impl Store {
    /// Take over results. Those that are there already get the answers of this time.
    pub fn import(&mut self, import: &Import) -> std::result::Result<(), WriteError> {
        self.cache.get_mut().clear();
        let tx = self.db.transaction()?;
        for person in import.people.values() {
            super::store::ensure_person(&tx, person)?;
        }
        {
            // A database that this game has written brings the own results back.
            let mut results = tx.prepare(&both(
                "SELECT p.score,p.difficulty,a.ended,a.song,a.artist,a.title,p.player,p.name
                 FROM attempts a JOIN known_performances p ON p.attempt=a.id
                 WHERE a.status='completed' AND p.score IS NOT NULL",
            ))?;
            let mut results = results.query([])?;
            let mut own: HashMap<(i64, String), Vec<Own>> = HashMap::new();
            while let Some(r) = results.next()? {
                own.entry((r.get(0)?, r.get(1)?)).or_default().push(Own {
                    clock: utc_to_clock(r.get(2)?),
                    song: r.get(3)?,
                    artist: r.get(4)?,
                    title: r.get(5)?,
                    player: r.get(6)?,
                    name: r.get(7)?,
                });
            }
            let mut insert = tx.prepare(
                "INSERT INTO imported_scores
                 (artist,title,track,difficulty,name,score,clock,repeat,song,part,player,ended,imported)
                 VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?3,?10,?11,?12)
                 ON CONFLICT DO UPDATE SET player=excluded.player,
                 part=CASE WHEN excluded.song IS NULL THEN part ELSE excluded.part END,
                 song=coalesce(excluded.song,song)",
            )?;
            for score in &import.scores {
                let ended = if score.clock == 0 {
                    0
                } else {
                    clock_to_utc(score.clock)
                };
                let person = import.people.get(&score.name);
                let chart = import.songs.get(&score.song());
                let alike = own.get(&(score.score, score.difficulty.to_string()));
                if alike.is_some_and(|own| own.iter().any(|own| own.is(score, chart, person))) {
                    continue;
                }
                insert.execute(params![
                    score.artist,
                    score.title,
                    score.track,
                    score.difficulty,
                    score.name,
                    score.score,
                    score.clock,
                    score.repeat,
                    chart,
                    person.and_then(|person| person.id.as_ref()),
                    ended,
                    import.time,
                ])?;
            }
        }
        tx.commit()?;
        Ok(())
    }

    /// The library has these songs. Stored results may belong to one of them: those that
    /// wait for a song, and those of a chart that is gone.
    pub fn connect_imports(&mut self, names: &SongNames) -> std::result::Result<(), WriteError> {
        let there: HashSet<&String> = names.exact.values().flatten().collect();
        let songs: Vec<(Name, Option<String>)> = self
            .db
            .prepare("SELECT DISTINCT artist,title,track!=0,song FROM imported_scores")?
            .query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let found: Vec<_> = songs
            .into_iter()
            .filter(|(_, song)| song.as_ref().is_none_or(|song| !there.contains(song)))
            .filter_map(|(name, song)| match names.find(&name.0, &name.1, name.2) {
                Match::One(chart) => Some((name, song, chart)),
                _ => None,
            })
            .collect();
        if found.is_empty() {
            return Ok(());
        }
        self.cache.get_mut().clear();
        let tx = self.db.transaction()?;
        for ((artist, title, duet), song, chart) in found {
            tx.execute(
                "UPDATE imported_scores SET song=?4,part=track
                 WHERE song IS ?5 AND artist=?1 AND title=?2 AND (track!=0)=?3",
                params![artist, title, duet, chart, song],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Take all imported results out again.
    pub fn remove_imports(&mut self) -> std::result::Result<(), WriteError> {
        self.cache.get_mut().clear();
        self.db.execute("DELETE FROM imported_scores", [])?;
        Ok(())
    }

    pub fn imported(&self) -> Result<Imported> {
        self.db
            .query_row(
                "SELECT count(*),count(*)-count(song) FROM imported_scores",
                [],
                |r| {
                    Ok(Imported {
                        all: r.get(0)?,
                        without_song: r.get(1)?,
                    })
                },
            )
            .map_err(|e| e.to_string())
    }

    /// Everybody whom an imported name can be, and the answers of the imports before.
    pub fn singers(&self) -> Result<Singers> {
        let read = || {
            let there = "p.id NOT IN (SELECT player FROM deleted_profiles)";
            let person = |r: &rusqlite::Row, at: usize| {
                Ok::<_, rusqlite::Error>(Person {
                    id: Some(r.get(at)?),
                    name: r.get(at + 1)?,
                })
            };
            let mut profiles = self.db.prepare(&format!(
                "SELECT p.id,p.name FROM players p WHERE {there} ORDER BY lower(p.name),p.id"
            ))?;
            let profiles = profiles.query_map([], |r| person(r, 0))?;
            // Of several answers for one name the last row counts: a profile, if there is one.
            let mut known = self.db.prepare(&format!(
                "SELECT DISTINCT i.name,p.id,p.name FROM imported_scores i
                 LEFT JOIN players p ON p.id=i.player AND {there} ORDER BY p.id"
            ))?;
            let known = known.query_map([], |r| {
                let profile = r.get::<_, Option<String>>(1)?.map(|_| person(r, 1));
                Ok((r.get(0)?, profile.transpose()?))
            })?;
            let mut songs = self.db.prepare(
                "SELECT DISTINCT artist,title,track!=0,song FROM imported_scores
                 WHERE song IS NOT NULL",
            )?;
            let songs =
                songs.query_map([], |r| Ok(((r.get(0)?, r.get(1)?, r.get(2)?), r.get(3)?)))?;
            Ok::<_, rusqlite::Error>(Singers {
                profiles: profiles.collect::<rusqlite::Result<_>>()?,
                known: known.collect::<rusqlite::Result<_>>()?,
                songs: songs.collect::<rusqlite::Result<_>>()?,
            })
        };
        read().map_err(|e| e.to_string())
    }

    /// Write all results into a new file `Ultrastar.db` in this folder, or with a number
    /// if there is one. The file of UltraStar itself is never touched.
    /// Returns it, and how many results are in it.
    pub fn export_into(&self, folder: &Path) -> Result<(PathBuf, usize)> {
        let path = rsing_platform::folders::free_path(folder, "Ultrastar", EXTENSION);
        let results = self.export(&path)?;
        Ok((path, results))
    }

    /// Write all results into a new database of UltraStar. Returns how many there are.
    ///
    /// A singer and a song that were imported get the names again that they had there.
    /// Without the same names UltraStar would not find them.
    pub fn export(&self, path: &Path) -> Result<usize> {
        if path.exists() {
            return Err("The file exists already".into());
        }
        // Whoever finds the file finds a complete one.
        let unfinished = crate::files::sibling(path, ".tmp");
        let _ = std::fs::remove_file(&unfinished);
        let written = self.write_ultrastar(&unfinished).map_err(|e| e.to_string());
        let written = written.and_then(|count| {
            std::fs::rename(&unfinished, path).map_err(|e| e.to_string())?;
            Ok(count)
        });
        if written.is_err() {
            let _ = std::fs::remove_file(&unfinished);
        }
        written
    }

    fn write_ultrastar(&self, path: &Path) -> rusqlite::Result<usize> {
        let mut db = Connection::open(path)?;
        db.execute_batch("PRAGMA journal_mode=MEMORY; PRAGMA encoding='UTF-8';")?;
        let tx = db.transaction()?;
        tx.execute_batch(include_str!("ultrastar.sql"))?;
        tx.execute(
            "INSERT INTO us_statistics_info VALUES (?1)",
            [utc_to_clock(now())],
        )?;
        let mut writer = Writer {
            add_song: tx
                .prepare("INSERT INTO us_songs(Artist,Title,TimesPlayed) VALUES (?1,?2,0)")?,
            add: tx.prepare("INSERT INTO us_scores VALUES (?1,?2,?3,?4,?5,?6,?7)")?,
            songs: HashMap::new(),
            count: 0,
        };
        // How UltraStar calls the songs and the singers that came from there.
        let mut names: HashMap<String, (String, String)> = HashMap::new();
        let mut singers: HashMap<String, String> = HashMap::new();
        let mut rows = self.db.prepare(
            "SELECT DISTINCT song,artist,title FROM imported_scores WHERE song IS NOT NULL",
        )?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            names.insert(row.get(0)?, (row.get(1)?, row.get(2)?));
        }
        let mut rows = self.db.prepare(
            "SELECT player,name FROM imported_scores WHERE player IS NOT NULL
             GROUP BY player,name ORDER BY count(*),name DESC",
        )?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            // The name with the most results comes last.
            singers.insert(row.get(0)?, row.get(1)?);
        }
        let mut rows = self.db.prepare(&both(
            "SELECT a.song,a.artist,a.title,p.player,p.name,p.difficulty,p.score,a.ended,p.part
             FROM attempts a JOIN known_performances p ON p.attempt=a.id
             WHERE a.status='completed' AND p.hit IS NOT NULL AND p.score>0 AND p.difficulty!='mixed'
             AND NOT (p.part=2 AND a.song IN (SELECT song FROM dissolved_duets))",
        ))?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            let song = names.get(&row.get::<_, String>(0)?).cloned();
            let song =
                song.map_or_else(|| Ok((row.get(1)?, row.get(2)?)), Ok::<_, rusqlite::Error>)?;
            let player: Option<String> = row.get(3)?;
            let known = player.and_then(|player| singers.get(&player).cloned());
            let name = known.map_or_else(|| row.get(4), Ok)?;
            let clock = Some(utc_to_clock(row.get(7)?));
            writer.write(
                &tx,
                song,
                &name,
                row.get(5)?,
                row.get(6)?,
                clock,
                row.get(8)?,
            )?;
        }
        // These go back exactly as they came.
        let mut rows = self.db.prepare(
            "SELECT artist,title,name,difficulty,score,nullif(clock,0),track FROM imported_scores
             ORDER BY rowid",
        )?;
        let mut rows = rows.query([])?;
        while let Some(row) = rows.next()? {
            let (song, name) = ((row.get(0)?, row.get(1)?), row.get::<_, String>(2)?);
            let (level, score) = (row.get(3)?, row.get(4)?);
            writer.write(&tx, song, &name, level, score, row.get(5)?, row.get(6)?)?;
        }
        let count = writer.count;
        let songs = std::mem::take(&mut writer.songs);
        drop(writer);
        let mut plays = tx.prepare("UPDATE us_songs SET TimesPlayed=?2 WHERE ID=?1")?;
        for song in songs.values() {
            plays.execute([song.id, song.dates.len() as i64 + song.undated])?;
        }
        drop(plays);
        tx.commit()?;
        Ok(count)
    }
}

/// Fills the tables of UltraStar. Every text gets the zero that `ultrastar.sql` speaks of.
struct Writer<'a> {
    add_song: rusqlite::Statement<'a>,
    add: rusqlite::Statement<'a>,
    songs: HashMap<(String, String), Written>,
    count: usize,
}

/// A song in the new file. Whoever sang in one round has the same date.
#[derive(Default)]
struct Written {
    id: i64,
    dates: HashSet<i64>,
    undated: i64,
}

impl Writer<'_> {
    #[allow(clippy::too_many_arguments)]
    fn write(
        &mut self,
        db: &Connection,
        song: (String, String),
        name: &str,
        level: String,
        score: i64,
        clock: Option<i64>,
        track: i64,
    ) -> rusqlite::Result<()> {
        let song = match self.songs.entry(song) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(new) => {
                let (artist, title) = new.key();
                let names = [format!("{artist}\0"), format!("{title}\0")];
                self.add_song.execute(names)?;
                new.insert(Written {
                    id: db.last_insert_rowid(),
                    ..Default::default()
                })
            }
        };
        match clock {
            Some(clock) => drop(song.dates.insert(clock)),
            None => song.undated += 1,
        }
        let level = DIFFICULTIES.iter().position(|known| *known == level);
        let level = level.map(|level| level as i64);
        let (tracks, mask) = if track == 0 { (1, 1) } else { (2, track) };
        let name = format!("{name}\0");
        self.add
            .execute(params![song.id, level, tracks, mask, name, score, clock])?;
        self.count += 1;
        Ok(())
    }
}
