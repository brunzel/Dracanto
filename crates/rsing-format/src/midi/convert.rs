//! From the chosen parts of a MIDI file to the lines of a chart.

use super::{MidiFile, MidiText};
use crate::doc::{ChartDoc, EditLine, EditNote};
use crate::model::NoteType;
use crate::timing::{beat_to_ms, ms_per_beat};

/// `#BPM` of the chart is at least this, so that a beat is short enough for the
/// rhythm of a voice: 75 ms or less.
const MIN_BPM: f64 = 200.0;
/// The parser refuses beats beyond it.
const MAX_BEAT: f64 = 1e8;
/// A syllable belongs to a note that starts at most this many quarters away.
const REACH_QUARTERS: f64 = 1.0;
/// Without line marks a line ends at a pause of a whole bar, at one of a quarter
/// once it has some notes, and at last when it is full.
const BAR_QUARTERS: f64 = 4.0;
const LINE_NOTES: usize = 6;
const FULL_LINE: usize = 24;

/// Which parts of a file are used, one entry per part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    pub notes: Vec<bool>,
    pub lyrics: Vec<bool>,
}

/// The chart that a selection makes.
#[derive(Clone, Debug, PartialEq)]
pub struct Conversion {
    pub lines: Vec<EditLine>,
    /// As in `#BPM`.
    pub bpm: f64,
    /// Time of the first note.
    pub gap_ms: f64,
    /// Syllables without a note near them. They are not in the chart.
    pub lost: usize,
    /// Notes without a syllable, if there are lyrics at all.
    pub silent: usize,
}

struct Raw {
    start_ms: f64,
    end_ms: f64,
    key: u8,
}

impl MidiFile {
    /// Make a chart from the chosen parts; `None` without notes,
    /// or if none of them lies where the parser reads it.
    ///
    /// A voice sings one note at a time: of notes that start together the highest
    /// stays, and each note ends where the next one begins. A chart has a single
    /// tempo. The one that lasts longest is taken, and all notes keep their time.
    pub fn convert(&self, selection: &Selection) -> Option<Conversion> {
        let chosen = |marks: &[bool], i: usize| marks.get(i).copied().unwrap_or(false);
        let mut notes: Vec<_> = (0..self.parts.len())
            .filter(|&i| chosen(&selection.notes, i))
            .flat_map(|i| &self.parts[i].notes)
            .collect();
        notes.sort_by_key(|note| (note.start, note.key));
        let (first, last) = (notes.first()?.start, notes.iter().map(|n| n.end).max()?);
        let tempo = self.main_tempo(first, last);
        let mut bpm = tempo;
        while bpm < MIN_BPM {
            bpm *= 2.0;
        }
        // Six decimals are written, so count with what will be read.
        bpm = (bpm * 1e6).round() / 1e6;
        let gap_ms = self.ms(first).round();
        let beat = ms_per_beat(bpm);
        let quarter_ms = 60_000.0 / tempo;

        let mut sung: Vec<EditNote> = Vec::new();
        let mut times: Vec<Raw> = Vec::new();
        for note in notes {
            let raw = Raw {
                start_ms: self.ms(note.start),
                end_ms: self.ms(note.end),
                key: note.key,
            };
            let start = ((raw.start_ms - gap_ms) / beat).round();
            let end = ((raw.end_ms - gap_ms) / beat).round();
            if end > MAX_BEAT {
                break;
            }
            let (start, end) = (start.max(0.0) as i64, end as i64);
            if let (Some(before), Some(time)) = (sung.last_mut(), times.last_mut()) {
                if before.start == start {
                    // Sorted by pitch at the same tick, but not at the same beat.
                    if raw.key >= time.key {
                        before.pitch = pitch(raw.key);
                        before.length = (end - start).max(1);
                        *time = raw;
                    }
                    continue;
                }
                before.length = before.length.min(start - before.start);
            }
            let length = (end - start).max(1);
            sung.push(EditNote::new(
                NoteType::Normal,
                start,
                length,
                pitch(raw.key),
                "",
            ));
            times.push(raw);
        }
        if sung.is_empty() {
            return None;
        }

        let mut words: Vec<&MidiText> = (0..self.parts.len())
            .filter(|&i| chosen(&selection.lyrics, i))
            .flat_map(|i| &self.parts[i].lyrics)
            .collect();
        words.sort_by_key(|word| word.tick);
        let words = syllables(&words);
        let mut starts_line = vec![false; sung.len()];
        let mut lost = 0;
        let mut marked = false;
        let mut pending_line = false;
        for word in &words {
            pending_line |= word.line;
            if word.text.trim().is_empty() {
                continue;
            }
            let ms = self.ms(word.tick);
            let next = times.partition_point(|time| time.start_ms < ms);
            let far = |i: usize| (times[i].start_ms - ms).abs();
            let near = [next.checked_sub(1), Some(next).filter(|&i| i < times.len())];
            // The later one of two equally near notes: singers start late.
            let near = near
                .into_iter()
                .flatten()
                .reduce(|a, b| if far(b) <= far(a) { b } else { a });
            let Some(at) = near.filter(|&i| far(i) <= REACH_QUARTERS * quarter_ms) else {
                lost += 1;
                continue;
            };
            if std::mem::take(&mut pending_line) {
                // The first line needs no mark, and proves nothing.
                marked |= at > 0;
                starts_line[at] = true;
            }
            sung[at].text.push_str(&word.text);
        }
        let mut silent = 0;
        for note in &mut sung {
            if note.text.is_empty() {
                silent += usize::from(!words.is_empty());
                // Behind a syllable it is the same one, held on another pitch.
                note.text = if words.is_empty() { "-" } else { "~" }.to_string();
            }
        }
        if !marked {
            let quarter = quarter_ms / beat;
            let mut held = 0;
            for i in 0..sung.len() {
                let pause = match i.checked_sub(1) {
                    Some(before) => (sung[i].start - sung[before].end()) as f64,
                    None => f64::INFINITY,
                };
                let ends = pause >= BAR_QUARTERS * quarter - 0.5
                    || (held >= LINE_NOTES && pause >= quarter - 0.5)
                    || held >= FULL_LINE;
                starts_line[i] = ends;
                held = if ends { 1 } else { held + 1 };
            }
        }
        Some(Conversion {
            lines: lines(sung, &starts_line),
            bpm,
            gap_ms,
            lost,
            silent,
        })
    }
}

/// `#BPM` pitch 0 is C4, the MIDI key 60.
fn pitch(key: u8) -> i32 {
    i32::from(key) - 60
}

struct Syllable {
    tick: u64,
    text: String,
    /// It starts a line.
    line: bool,
}

/// Take the marks out of the texts. A slash or a line break starts a line. Spaces
/// separate words; where nobody wrote any, a hyphen at the end joins syllables.
fn syllables(words: &[&MidiText]) -> Vec<Syllable> {
    let spaced = words.iter().any(|word| {
        let text = word.text.trim_matches(|c: char| c.is_control());
        text.contains(' ')
    });
    let mut out = Vec::new();
    let mut line = false;
    for word in words {
        let mut text = word.text.as_str();
        line |= text.starts_with(['/', '\\', '\n', '\r']);
        text = text.trim_start_matches(['/', '\\', '\n', '\r', '\t']);
        let after = text.ends_with(['\n', '\r']);
        let mut clean: String = text
            .trim_end_matches(['\n', '\r', '\t'])
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        if !spaced && !clean.is_empty() {
            match clean.strip_suffix('-').filter(|start| !start.is_empty()) {
                Some(start) => clean = start.to_string(),
                None => clean.push(' '),
            }
        }
        out.push(Syllable {
            tick: word.tick,
            text: clean,
            line: std::mem::take(&mut line),
        });
        line = after;
    }
    out
}

fn lines(notes: Vec<EditNote>, starts: &[bool]) -> Vec<EditLine> {
    let mut lines: Vec<EditLine> = Vec::new();
    for (i, note) in notes.into_iter().enumerate() {
        match lines.last_mut() {
            Some(line) if !starts[i] => line.notes.push(note),
            last => {
                let start = last.and_then(|line| line.end()).map_or(note.start, |end| {
                    // Soon after the last word, so that the next line is seen early.
                    match note.start - end {
                        ..=1 => note.start,
                        2 => end + 1,
                        _ => end + 2,
                    }
                });
                lines.push(EditLine::new(start, vec![note]));
            }
        }
    }
    lines
}

impl Conversion {
    pub fn notes(&self) -> impl Iterator<Item = &EditNote> {
        self.lines.iter().flat_map(|line| &line.notes)
    }

    /// Time of a beat in the song.
    pub fn ms(&self, beat: i64) -> f64 {
        beat_to_ms(beat as f64, self.bpm, self.gap_ms)
    }

    /// The chart file for this song. `audio` is a file name.
    pub fn chart(&self, title: &str, artist: &str, audio: &str) -> Vec<u8> {
        // The document writes what the parser reads, so it also makes new charts.
        let mut doc = ChartDoc::parse(b": 0 1 0 -\nE\n").expect("a chart with a note");
        for (tag, value) in [("TITLE", title), ("ARTIST", artist), ("MP3", audio)] {
            let value = value.replace(char::is_control, " ");
            doc.set_tag(tag, Some(value.trim().to_string()));
        }
        doc.set_bpm(self.bpm);
        doc.set_gap_ms(self.gap_ms);
        doc.voices[0].lines = self.lines.clone();
        doc.to_bytes(crate::doc::Layout::Absolute)
    }
}
