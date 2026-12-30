//! How the words of the lyrics follow the song, and names of notes in the place
//! of words. Pure decisions; [`crate::lyrics`] draws them.

use crate::lyrics::NoteHighlight;
use rsing_format::Line;
use rsing_library::{LyricEffect, NoteNames};

/// The choices of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LyricLook {
    pub effect: LyricEffect,
    /// Mark the syllables that count twice.
    pub golden: bool,
    pub names: NoteNames,
    /// A held vowel shows the tilde of its note.
    pub tildes: bool,
}

impl Default for LyricLook {
    fn default() -> Self {
        Self {
            effect: LyricEffect::Slide,
            golden: true,
            names: NoteNames::Off,
            tildes: true,
        }
    }
}

/// How far letters of free singing lean to the right per pixel of height.
pub const SLANT: f32 = 0.21;

/// The name of a pitch, 0 being C. Half tones carry the sign of the tone below.
pub fn note_name(pitch: f64, names: NoteNames) -> Option<String> {
    let [so, si] = match names {
        NoteNames::Off => return None,
        NoteNames::European => ["sol", "si"],
        NoteNames::American => ["sol", "ti"],
        NoteNames::Japanese => ["so", "shi"],
    };
    let scale = [
        "do", "do#", "re", "re#", "mi", "fa", "fa#", so, "", "la", "la#", si,
    ];
    let step = pitch.round().rem_euclid(12.0) as usize % 12;
    Some(match step {
        8 => format!("{so}#"),
        step => scale[step].into(),
    })
}

/// The line with a name in the place of every syllable that has a pitch. Spoken
/// and free words stay, because nobody has to hit a note there. A held vowel
/// gets a name of its own once the voice has to move.
pub fn with_note_names(line: &Line, names: NoteNames) -> Line {
    let mut line = line.clone();
    let mut before = None;
    for note in &mut line.notes {
        let sung = note.note_type.scored() && !note.note_type.rap();
        let held = note.is_melisma() && before == Some(note.pitch);
        before = sung.then_some(note.pitch);
        if !sung || held {
            continue;
        }
        if let Some(name) = note_name(note.pitch as f64, names) {
            note.text = name;
            note.written = None;
            note.space_before = true;
        }
    }
    line
}

/// Right edge of the sung color, and whether a syllable is being sung.
/// `marks` holds the syllable and the stretch of every one in the row.
pub(crate) fn sung_edge(
    effect: LyricEffect,
    marks: &[(usize, f32, f32)],
    highlights: &[NoteHighlight],
    now_ms: f64,
) -> Option<(f32, bool)> {
    let edge = |&(i, x0, x1): &(usize, f32, f32)| {
        let p = highlights.get(i)?.progress_at(now_ms) as f32;
        let covered = match effect {
            LyricEffect::Slide => p,
            _ => 1.0,
        };
        (p > 0.0).then_some((x0 + (x1 - x0) * covered, p < 1.0))
    };
    marks.iter().filter_map(edge).next_back()
}

/// Size of a syllable, 1 for its normal one. It begins large and has shrunk
/// into its place when it ends.
pub(crate) fn zoom(now_ms: f64, h: &NoteHighlight, amplitude: f32) -> f32 {
    const LARGER: f32 = 0.35;
    if now_ms < h.start_ms || now_ms >= h.end_ms {
        return 1.0;
    }
    1.0 + LARGER * amplitude.min(1.0) * (1.0 - h.progress_at(now_ms) as f32)
}

/// Where the ball is: its place along the row, and how high it jumps, 0 to 1.
/// It touches every syllable exactly when that one begins.
pub(crate) fn ball(
    marks: &[(usize, f32, f32)],
    highlights: &[NoteHighlight],
    now_ms: f64,
) -> Option<(f32, f32)> {
    /// The jump to a syllable is never slower than this; before it the ball waits.
    const JUMP_MS: f64 = 700.0;
    let begun = |&(i, ..): &(usize, f32, f32)| highlights.get(i).map(|h| h.start_ms);
    let at = marks
        .iter()
        .rposition(|mark| begun(mark).is_some_and(|ms| ms <= now_ms))?;
    let (index, x0, x1) = marks[at];
    let own = &highlights[index];
    let middle = |x0: f32, x1: f32| (x0 + x1) / 2.0;
    let Some(next) = marks.get(at + 1) else {
        // The last one of the row carries it to its end.
        let p = own.progress_at(now_ms) as f32;
        let from = middle(x0, x1);
        let height = (p * std::f32::consts::PI).sin();
        return (p < 1.0).then_some((from + (x1 - from) * p, height));
    };
    let lands = begun(next)?;
    let leaves = own.start_ms.max(lands - JUMP_MS);
    let p = if lands > leaves {
        ((now_ms - leaves) / (lands - leaves)).clamp(0.0, 1.0) as f32
    } else {
        1.0
    };
    let (from, to) = (middle(x0, x1), middle(next.1, next.2));
    let height = (p * std::f32::consts::PI).sin().max(0.0);
    Some((from + (to - from) * p, height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::parse_song;

    fn line(body: &str) -> Line {
        parse_song(&format!("#BPM:120\n{body}E")).lines.remove(0)
    }

    /// Three syllables of 10 pixels at 0-1, 1-2 and 5-6 s.
    fn row() -> (Vec<(usize, f32, f32)>, Vec<NoteHighlight>) {
        let syllable = |i: usize, start_ms: f64| NoteHighlight {
            char_start: i,
            char_end: i + 1,
            start_ms,
            end_ms: start_ms + 1_000.0,
            golden: false,
            rap: false,
            free: false,
        };
        (
            vec![(0, 0.0, 10.0), (1, 10.0, 20.0), (2, 20.0, 30.0)],
            vec![syllable(0, 0.0), syllable(1, 1_000.0), syllable(2, 5_000.0)],
        )
    }

    #[test]
    fn notes_are_named_in_every_octave_and_in_three_ways() {
        let name = |pitch, names| note_name(pitch, names).unwrap_or_default();
        for (pitch, european) in [(0.0, "do"), (-1.0, "si"), (12.0, "do"), (8.0, "sol#")] {
            assert_eq!(name(pitch, NoteNames::European), european, "{pitch}");
        }
        assert_eq!(name(11.0, NoteNames::American), "ti");
        assert_eq!(name(11.0, NoteNames::Japanese), "shi");
        assert_eq!(name(7.0, NoteNames::Japanese), "so");
        assert_eq!(name(8.0, NoteNames::Japanese), "so#");
        assert_eq!(note_name(0.0, NoteNames::Off), None);
    }

    #[test]
    fn names_replace_what_is_sung_and_leave_spoken_and_free_words() {
        let line = line(": 0 2 0 Hel\n: 2 2 4 lo\n: 4 2 4 ~\n: 6 2 5 ~\nR 8 2 0  you\nF 10 2 0  hey\n* 12 2 7  now\n");
        let named = with_note_names(&line, NoteNames::European);
        assert_eq!(named.lyric().trim(), "do mi fa you hey sol");
        assert_eq!(named.notes.len(), line.notes.len());
        let (lyric, highlights) = crate::lyrics::build_line_lyric(&named, 120.0, 0.0, false);
        assert_eq!(lyric.trim(), "do mi fa you hey sol");
        // The held vowel belongs to the name before it.
        assert_eq!(highlights.len(), 6);
        assert_eq!(highlights[1].end_ms, highlights[2].start_ms);
        assert!(highlights[4].free && !highlights[3].free);
        // With tildes, only a note that stays on its pitch has one.
        let (lyric, _) = crate::lyrics::build_line_lyric(&named, 120.0, 0.0, true);
        assert_eq!(lyric.trim(), "do mi~ fa you hey sol");
        assert_eq!(with_note_names(&line, NoteNames::Off), line);
    }

    #[test]
    fn the_color_slides_or_takes_whole_syllables() {
        let (marks, highlights) = row();
        let edge = |effect, ms| sung_edge(effect, &marks, &highlights, ms);
        assert_eq!(edge(LyricEffect::Slide, 0.0), None);
        assert_eq!(edge(LyricEffect::Slide, 1_500.0), Some((15.0, true)));
        for effect in [LyricEffect::Simple, LyricEffect::Zoom, LyricEffect::Ball] {
            assert_eq!(edge(effect, 1_500.0), Some((20.0, true)));
            assert_eq!(edge(effect, 3_000.0), Some((20.0, false)));
        }
    }

    #[test]
    fn a_zoomed_syllable_shrinks_into_its_place() {
        let (_, highlights) = row();
        let at = |ms| zoom(ms, &highlights[1], 1.0);
        assert_eq!((at(999.0), at(2_000.0)), (1.0, 1.0));
        assert_eq!(at(1_000.0), 1.35);
        assert!(at(1_200.0) > at(1_800.0) && at(1_800.0) > 1.0);
        assert_eq!(zoom(1_000.0, &highlights[1], 0.0), 1.0, "without motion");
    }

    #[test]
    fn the_ball_lands_when_a_syllable_begins() {
        let (marks, highlights) = row();
        let at = |ms| ball(&marks, &highlights, ms);
        assert_eq!(at(-1.0), None);
        assert_eq!(at(0.0), Some((5.0, 0.0)));
        assert_eq!(at(1_000.0), Some((15.0, 0.0)));
        // It waits through the rest and lands in time.
        assert_eq!(at(3_000.0), Some((15.0, 0.0)));
        let (x, height) = at(4_650.0).unwrap();
        assert!((x - 20.0).abs() < 0.01 && height > 0.99);
        assert_eq!(at(5_000.0), Some((25.0, 0.0)));
        assert!(at(5_999.0).is_some());
        assert_eq!(at(6_000.0), None);
        assert_eq!(ball(&[], &[], 0.0), None);
    }
}
