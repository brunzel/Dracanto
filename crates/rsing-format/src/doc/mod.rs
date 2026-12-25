//! A chart as the song editor needs it: every note, phrase end and tag can be
//! changed, and whatever nobody changed is written as it was read.
//!
//! [`Song`] is made for playing. It normalizes on purpose, so a chart written
//! from it would lose unknown tags, spaces, spellings and the encoding.
//! [`ChartDoc`] keeps the lines of the file. Notes, phrase ends and tags know the
//! line they came from, and the writer copies that line as long as it still says
//! the same. So nobody has to keep track of edits, and undoing one brings the
//! old bytes back.
//!
//! What counts as a note, a phrase end, a tag or a marker is what
//! [`parse_song`](crate::parse_song) takes for one. The only charts it reads and
//! this module refuses are those in [`DocError`].
//!
//! "The original" is the editor of the UltraStar Deluxe Challenge, Medley & Duet
//! Mod r9.22. Dracanto follows its behavior, but not where it loses data.

mod check;
mod extras;
mod pieces;
mod read;
mod source;
mod write;

use std::fmt;
use std::sync::Arc;

use crate::model::{NoteType, Part, Song};
use crate::parser::{parse_song_bytes, py_parse_f64};

pub use check::{Problem, ProblemKind};
use extras::Extras;
use source::{Origin, Source};

/// How beats are written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// Beats count from the start of the song.
    Absolute,
    /// `#RELATIVE:yes`: beats count from the start of their line. As in the
    /// original, only for solo songs (a duet is written with absolute beats)
    /// and without the medley tags.
    Relative,
}

/// Why a chart cannot be edited. Lines count from 1, as in a text editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DocError {
    /// There is no note in the file, so it is not a chart.
    NoNotes,
    /// A note or phrase end between two beats. The editor moves whole beats.
    FractionalBeat { line: usize },
    /// Notes or a name for a third voice.
    ThirdVoice { line: usize },
    /// A start or length that is no number. The game puts such a note at beat 0,
    /// which would only hide the damage here.
    BadNumber { line: usize },
}

impl fmt::Display for DocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocError::NoNotes => write!(f, "the file has no notes"),
            DocError::FractionalBeat { line } => write!(f, "line {line}: beat with a fraction"),
            DocError::ThirdVoice { line } => write!(f, "line {line}: more than two voices"),
            DocError::BadNumber { line } => write!(f, "line {line}: unreadable beat"),
        }
    }
}

impl std::error::Error for DocError {}

/// One note. `text` is everything behind the single separator after the pitch,
/// with leading and trailing spaces: they say where words begin.
#[derive(Clone, Debug, PartialEq)]
pub struct EditNote {
    pub kind: NoteType,
    pub start: i64,
    pub length: i64,
    pub pitch: i32,
    pub text: String,
    origin: Origin,
}

impl EditNote {
    pub fn new(
        kind: NoteType,
        start: i64,
        length: i64,
        pitch: i32,
        text: impl Into<String>,
    ) -> Self {
        Self {
            kind,
            start,
            length,
            pitch,
            text: text.into(),
            origin: Origin::default(),
        }
    }

    pub fn end(&self) -> i64 {
        self.start + self.length
    }
}

/// One line of the lyrics.
#[derive(Clone, Debug, PartialEq)]
pub struct EditLine {
    /// The phrase end before this line (`- start`). Nothing is written for the
    /// first line of a voice; it reads as the start of its first note.
    pub start: i64,
    pub notes: Vec<EditNote>,
    /// Its phrase end. If the file had none, because only a player marker ended
    /// the line before, this is the marker.
    origin: Origin,
}

impl EditLine {
    pub fn new(start: i64, notes: Vec<EditNote>) -> Self {
        Self {
            start,
            notes,
            origin: Origin::default(),
        }
    }

    /// The end of the last note.
    pub fn end(&self) -> Option<i64> {
        self.notes.last().map(EditNote::end)
    }
}

/// The lines of one singer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Voice {
    /// Lines without notes are not written: the game would not read them.
    pub lines: Vec<EditLine>,
    /// A phrase end behind the last line, which many charts have. Whoever moves
    /// the last line or adds one behind it has to move this too.
    pub end: Option<i64>,
    end_origin: Origin,
}

impl Voice {
    pub fn new(lines: Vec<EditLine>) -> Self {
        Self {
            lines,
            ..Self::default()
        }
    }
}

/// A section of the body: from one player marker to the next.
#[derive(Clone, Debug, PartialEq)]
struct Block {
    /// Line of the marker; nothing before the first one.
    marker: Option<usize>,
    /// The voice that sings here; nothing if that part has no notes at all.
    voice: Option<usize>,
}

/// A chart that can be edited and written without losses.
///
/// `voices` holds one voice for a solo song and two for a duet. A chart with
/// notes in only one part counts as a solo song, as in the game. Adding or
/// removing a voice turns one into the other; the writer sets the markers.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartDoc {
    pub voices: Vec<Voice>,
    extras: Extras,
    /// Sections in the order of the file. Empty if the notes cannot stay where
    /// they were: those of `P3` belong to both voices now, and sections that
    /// were not in time order are sorted, as in the game.
    blocks: Vec<Block>,
    /// The content of a chart that the writer cannot rebuild line by line,
    /// because it had to be sorted or its `#RELATIVE` tags contradict each
    /// other. As long as nothing differs from it, the file is written as it was.
    as_read: Option<Arc<(Vec<Voice>, Extras)>>,
    /// Line of the `E`, which ends the chart, or the number of lines.
    tail: usize,
    /// Shared by all copies, so a long undo history costs little.
    source: Arc<Source>,
}

impl ChartDoc {
    /// Read a chart file.
    pub fn parse(bytes: &[u8]) -> Result<Self, DocError> {
        read::read(bytes)
    }

    /// The file. Without edits these are the bytes that were read, unless the
    /// layout is a different one or the chart uses `P3`. If the text no longer
    /// fits the encoding of the file, it becomes UTF-8 without a byte order
    /// mark, and an `#ENCODING` tag that names another encoding is left out.
    pub fn to_bytes(&self, layout: Layout) -> Vec<u8> {
        write::write(self, layout)
    }

    /// The song as the game reads it from the saved file. The way through the
    /// bytes is on purpose: preview and game cannot disagree.
    pub fn to_song(&self) -> Song {
        parse_song_bytes(&self.to_bytes(Layout::Absolute))
    }

    pub fn is_duet(&self) -> bool {
        self.voices.len() > 1
    }

    /// Whether this layout writes relative beats for this chart.
    fn writes_relative(&self, layout: Layout) -> bool {
        layout == Layout::Relative && !self.is_duet()
    }

    /// The value of a tag. Case does not matter, and the last tag of a name
    /// wins, as in the parser.
    pub fn tag(&self, name: &str) -> Option<&str> {
        self.extras.tag(name)
    }

    /// Replace a tag where it stands, or add it at its usual place in the
    /// header. `None` removes it.
    pub fn set_tag(&mut self, name: &str, value: Option<String>) {
        self.extras.set_tag(name, value.as_deref());
    }

    /// The singer of a part, from `#P1` and `#P2` or, as in the parser, from the
    /// deprecated `#DUETSINGERP1` and `#DUETSINGERP2`.
    pub fn singer(&self, part: Part) -> Option<&str> {
        let names = match part {
            Part::One => ["P1", "DUETSINGERP1"],
            Part::Two => ["P2", "DUETSINGERP2"],
        };
        let mut names = names.into_iter().filter_map(|name| self.tag(name));
        names.find(|name| !name.is_empty())
    }

    /// Beats per minute as the file counts them (a quarter of the real beats),
    /// 0.0 if missing or unreadable.
    pub fn bpm(&self) -> f64 {
        self.number("BPM").unwrap_or(0.0)
    }

    pub fn set_bpm(&mut self, bpm: f64) {
        self.set_number("BPM", bpm, 6);
    }

    /// `#GAP` with its fraction, which the game cuts off.
    pub fn gap_ms(&self) -> f64 {
        self.number("GAP").unwrap_or(0.0)
    }

    /// Zero does not add a tag to a chart that has none.
    pub fn set_gap_ms(&mut self, ms: f64) {
        self.set_offset("GAP", ms);
    }

    /// The file name in `#VIDEO`. An empty tag names none.
    pub fn video(&self) -> Option<&str> {
        self.tag("VIDEO").filter(|name| !name.is_empty())
    }

    /// `#VIDEOGAP` in seconds.
    pub fn video_gap(&self) -> f64 {
        self.number("VIDEOGAP").unwrap_or(0.0)
    }

    /// Zero does not add a tag to a chart that has none.
    pub fn set_video_gap(&mut self, seconds: f64) {
        self.set_offset("VIDEOGAP", seconds);
    }

    /// `#PREVIEWSTART` in seconds.
    pub fn preview_start(&self) -> Option<f64> {
        self.number("PREVIEWSTART")
    }

    pub fn set_preview_start(&mut self, seconds: Option<f64>) {
        match seconds {
            Some(seconds) => self.set_number("PREVIEWSTART", seconds, 3),
            None => self.set_tag("PREVIEWSTART", None),
        }
    }

    pub fn medley_start_beat(&self) -> Option<i64> {
        self.number("MEDLEYSTARTBEAT").map(|beat| beat as i64)
    }

    pub fn set_medley_start_beat(&mut self, beat: Option<i64>) {
        self.set_beat("MEDLEYSTARTBEAT", beat);
    }

    pub fn medley_end_beat(&self) -> Option<i64> {
        self.number("MEDLEYENDBEAT").map(|beat| beat as i64)
    }

    pub fn set_medley_end_beat(&mut self, beat: Option<i64>) {
        self.set_beat("MEDLEYENDBEAT", beat);
    }

    /// The header says `#RELATIVE:yes`. The beats in here are absolute anyway,
    /// and the layout decides how they are written.
    pub fn relative(&self) -> bool {
        self.tag("RELATIVE").is_some_and(extras::says_yes)
    }

    pub fn set_relative(&mut self, relative: bool) {
        if relative != self.relative() {
            self.set_tag("RELATIVE", relative.then(|| "yes".to_string()));
        }
    }

    /// A finite number, with a dot or a comma.
    fn number(&self, name: &str) -> Option<f64> {
        py_parse_f64(self.tag(name)?).filter(|value| value.is_finite())
    }

    fn set_number(&mut self, name: &str, value: f64, decimals: usize) {
        if !value.is_finite() {
            return;
        }
        let written = decimal(value, decimals);
        // Digits that are never written make no difference, so that a step and
        // its reversal restore the file. But the game cuts off the fraction of
        // `#GAP`: for it 1499.9999 is not 1500.
        let whole = written.parse().map_or(value, f64::trunc);
        self.replace_number(name, &written, |old| {
            old == value || (decimal(old, decimals) == written && old.trunc() == whole)
        });
    }

    /// Write a number unless the tag already says the same. A value that the
    /// file had comes back in its spelling (`120.50`). Others get the decimal
    /// separator of the old value, or the one of the file if the old value is a
    /// whole number: steps often pass through one.
    fn replace_number(&mut self, name: &str, written: &str, same: impl Fn(f64) -> bool) {
        let same = |old: &&str| {
            let old = py_parse_f64(old).filter(|old| old.is_finite());
            old.is_some_and(&same)
        };
        let old = self.tag(name);
        if old.as_ref().is_some_and(same) {
            return;
        }
        let in_file = self.extras.in_file(name, &self.source);
        let separator = |text: &str| text.chars().find(|c| matches!(c, '.' | ','));
        let comma = old.and_then(separator).or(in_file.and_then(separator)) == Some(',');
        let written = match in_file.filter(same) {
            Some(old) => old.to_string(),
            None if comma => written.replace('.', ","),
            None => written.to_string(),
        };
        self.set_tag(name, Some(written));
    }

    fn set_offset(&mut self, name: &str, value: f64) {
        if decimal(value, 3) == "0" && self.extras.in_file(name, &self.source).is_none() {
            self.set_tag(name, None);
        } else {
            self.set_number(name, value, 3);
        }
    }

    fn set_beat(&mut self, name: &str, beat: Option<i64>) {
        match beat {
            Some(beat) => self.replace_number(name, &beat.to_string(), |old| old as i64 == beat),
            None => self.set_tag(name, None),
        }
    }
}

/// A number without needless digits.
fn decimal(value: f64, decimals: usize) -> String {
    let mut text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.truncate(text.trim_end_matches('0').trim_end_matches('.').len());
    }
    if text == "-0" {
        text.remove(0);
    }
    text
}

/// A line break inside a text would end the line in the file.
fn one_line(text: &str) -> String {
    text.replace(['\n', '\r'], " ")
}
