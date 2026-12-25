//! Mistakes that make a chart hard or impossible to sing.

use super::{ChartDoc, Layout};
use crate::model::NoteType;

/// Where the first line of a voice starts for the original, whatever its notes
/// say. A chart has no place for this beat, but a note before it is refused.
const FIRST_LINE: i64 = -100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProblemKind {
    /// The voice has no lines.
    NoLines,
    /// The line has no notes.
    EmptyLine,
    /// The line starts before the last note before it.
    LineStart,
    /// The note starts before its line or before the note before it. The first
    /// line of a voice starts at beat -100.
    NoteStart,
    NegativeLength,
    /// Only freestyle notes may have no length.
    ZeroLength,
    /// The note lasts longer than the next note or line allows.
    NoteEnd,
    /// No note starts at `#MEDLEYSTARTBEAT`.
    MedleyStart,
    /// No note ends at `#MEDLEYENDBEAT`.
    MedleyEnd,
}

/// A mistake and its place, all counted from 0. For the medley tags this is the
/// first note behind their beat, or the last one of the voice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Problem {
    pub kind: ProblemKind,
    pub voice: usize,
    pub line: usize,
    pub note: Option<usize>,
}

impl ChartDoc {
    /// The rules of the original editor for the file that this layout writes,
    /// voice by voice. The game itself is more tolerant, so a problem never
    /// prevents saving.
    pub fn check(&self, layout: Layout) -> Vec<Problem> {
        let mut problems = Vec::new();
        for voice in 0..self.voices.len() {
            self.check_voice(voice, &mut problems);
        }
        // Relative beats are written without the medley tags.
        if !self.writes_relative(layout) {
            self.check_medley(&mut problems);
        }
        problems
    }

    fn check_voice(&self, voice: usize, problems: &mut Vec<Problem>) {
        let mut report = |kind, line, note| {
            problems.push(Problem {
                kind,
                voice,
                line,
                note,
            });
        };
        let lines = &self.voices[voice].lines[..];
        // An empty line at the end is only a phrase end too many.
        let lines = match lines {
            [lines @ .., last] if last.notes.is_empty() => lines,
            lines => lines,
        };
        if lines.is_empty() {
            report(ProblemKind::NoLines, 0, None);
        }
        let mut beat = i64::MIN;
        for (at, line) in lines.iter().enumerate() {
            if line.notes.is_empty() {
                report(ProblemKind::EmptyLine, at, None);
            }
            let start = if at > 0 { line.start } else { FIRST_LINE };
            if start < beat {
                report(ProblemKind::LineStart, at, None);
            }
            beat = start;
            for (n, note) in line.notes.iter().enumerate() {
                if note.start < beat {
                    report(ProblemKind::NoteStart, at, Some(n));
                }
                beat = note.start;
                if note.length < 0 {
                    report(ProblemKind::NegativeLength, at, Some(n));
                }
                if note.length == 0 && note.kind != NoteType::Freestyle {
                    report(ProblemKind::ZeroLength, at, Some(n));
                }
                let next_note = line.notes.get(n + 1).map(|next| next.start);
                let next = next_note.or_else(|| lines.get(at + 1).map(|next| next.start));
                if next.is_some_and(|next| note.end() > next) {
                    report(ProblemKind::NoteEnd, at, Some(n));
                }
            }
        }
    }

    /// Both tags have to name a note of any voice. Without a valid pair the
    /// original ignores them.
    fn check_medley(&self, problems: &mut Vec<Problem>) {
        let (Some(start), Some(end)) = (self.medley_start_beat(), self.medley_end_beat()) else {
            return;
        };
        if start >= end {
            return;
        }
        // Every note with its place: voice, line and note.
        let mut notes = Vec::new();
        for (v, voice) in self.voices.iter().enumerate() {
            for (l, line) in voice.lines.iter().enumerate() {
                let line = line.notes.iter().enumerate();
                notes.extend(line.map(|(n, note)| (note, v, l, n)));
            }
        }
        for (kind, beat, found) in [
            (
                ProblemKind::MedleyStart,
                start,
                notes.iter().any(|(note, ..)| note.start == start),
            ),
            (
                ProblemKind::MedleyEnd,
                end,
                notes.iter().any(|(note, ..)| note.end() == end),
            ),
        ] {
            let mut first = notes.iter().filter(|(_, voice, ..)| *voice == 0);
            let near = first.clone().find(|(note, ..)| note.end() >= beat);
            if let (false, Some(&(_, voice, line, note))) = (found, near.or(first.next_back())) {
                problems.push(Problem {
                    kind,
                    voice,
                    line,
                    note: Some(note),
                });
            }
        }
    }
}
