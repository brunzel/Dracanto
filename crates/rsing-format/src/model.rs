//! Data model for a parsed UltraStar song (v1.1.0).

/// Note kinds; symbols match the .txt line prefixes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteType {
    Normal,
    Golden,
    Freestyle,
    Rap,
    RapGolden,
}

impl NoteType {
    pub fn symbol(self) -> &'static str {
        match self {
            NoteType::Normal => ":",
            NoteType::Golden => "*",
            NoteType::Freestyle => "F",
            NoteType::Rap => "R",
            NoteType::RapGolden => "G",
        }
    }

    pub fn from_symbol(c: char) -> Option<Self> {
        match c {
            ':' => Some(NoteType::Normal),
            '*' => Some(NoteType::Golden),
            'F' => Some(NoteType::Freestyle),
            'R' => Some(NoteType::Rap),
            'G' => Some(NoteType::RapGolden),
            _ => None,
        }
    }

    /// Everything but freestyle is scored.
    pub fn scored(self) -> bool {
        self != NoteType::Freestyle
    }

    /// Spoken notes: any voice at the right time counts, whatever its pitch.
    pub fn rap(self) -> bool {
        matches!(self, NoteType::Rap | NoteType::RapGolden)
    }

    pub fn golden(self) -> bool {
        matches!(self, NoteType::Golden | NoteType::RapGolden)
    }
}

/// Pitch number meaning "no pitch" / irrelevant (used for freestyle).
pub const NO_PITCH: i32 = -1;

/// A single syllable/note.
#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub note_type: NoteType,
    pub start_beat: f64,
    pub length: f64,
    pub pitch: i32,
    pub text: String,
    /// Authored word boundary before this syllable, normalized from leading
    /// lyric whitespace or trailing whitespace on a preceding note.
    pub space_before: bool,
}

impl Note {
    pub fn end_beat(&self) -> f64 {
        self.start_beat + self.length
    }

    /// `~` marks a held/continuation syllable (no new text).
    pub fn is_melisma(&self) -> bool {
        self.text == "~"
    }
}

/// Ordered notes forming one display line/phrase.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Line {
    pub notes: Vec<Note>,
    /// Phrase-end beat from the `-` marker.
    pub end_beat: f64,
}

impl Line {
    pub fn start_beat(&self) -> f64 {
        self.notes.first().map_or(0.0, |n| n.start_beat)
    }

    pub fn lyric(&self) -> String {
        let mut out = String::new();
        for n in &self.notes {
            if n.is_melisma() {
                continue;
            }
            if n.space_before && !out.is_empty() {
                out.push(' ');
            }
            out.push_str(&n.text);
        }
        out
    }
}

/// Header tag fields. Only TITLE, ARTIST, BPM are mandatory.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct SongMetadata {
    pub title: String,
    pub artist: String,
    pub bpm: f64,
    pub gap_ms: i64,
    pub audio: Option<String>,
    pub video: Option<String>,
    /// VIDEOGAP, seconds.
    pub video_gap: f64,
    pub cover: Option<String>,
    pub background: Option<String>,
    pub vocals: Option<String>,
    pub instrumental: Option<String>,
    pub genre: Vec<String>,
    pub tags: Vec<String>,
    pub edition: Vec<String>,
    pub creator: Vec<String>,
    pub language: Vec<String>,
    pub year: Option<i64>,
    /// START, seconds.
    pub start_sec: Option<f64>,
    /// END, milliseconds.
    pub end_ms: Option<i64>,
    /// PREVIEWSTART, seconds.
    pub preview_start: Option<f64>,
    pub medley_start_beat: Option<i64>,
    pub medley_end_beat: Option<i64>,
    pub calc_medley: Option<bool>,
    pub p1: Option<String>,
    pub p2: Option<String>,
    pub providedby: Option<String>,
    pub comment: Option<String>,
    pub version: Option<String>,
    /// Deprecated `#RELATIVE`, but must be honored.
    pub relative: bool,
    /// Title and artist of a CP1250 chart as the CP1252 fallback reads them, if
    /// that is different. Stored scores belong to these names.
    pub recorded_as: Option<(String, String)>,
}

/// Parsed song: metadata + ordered lines (+ P1/P2 split for duets).
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Song {
    pub metadata: SongMetadata,
    pub lines: Vec<Line>,
    pub p1_lines: Vec<Line>,
    pub p2_lines: Vec<Line>,
    pub warnings: Vec<String>,
}

impl Song {
    pub fn is_duet(&self) -> bool {
        !self.p1_lines.is_empty() || !self.p2_lines.is_empty()
    }

    /// Every note in display order, from all sections.
    pub fn all_notes(&self) -> Vec<&Note> {
        self.lines
            .iter()
            .chain(self.p1_lines.iter())
            .chain(self.p2_lines.iter())
            .flat_map(|l| l.notes.iter())
            .collect()
    }
}
