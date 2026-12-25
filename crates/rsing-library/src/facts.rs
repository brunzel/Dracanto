//! What the song selection tells about a chart, found out once per scan.

use rsing_format::{beat_to_ms, Line, Song};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongFacts {
    /// The identity of the chart in the singing history. Paths take no part in
    /// it, so it outlives a moved library. Empty for a chart without one.
    pub key: String,
    /// End of the last note. The length of the recording is unknown until it
    /// has been opened.
    pub length_ms: f64,
    /// One (easy) to five (hard) marks, in a duet those of the harder part;
    /// zero without notes.
    pub marks: u8,
    /// Last change of the chart file, in seconds since 1970.
    pub changed: i64,
    /// Two parts for two groups of singers.
    pub duet: bool,
}

impl SongFacts {
    pub fn new(song: &Song, changed: i64) -> Self {
        Self {
            key: crate::stats::fingerprint(song).unwrap_or_default(),
            length_ms: length_ms(song),
            marks: marks(song),
            changed,
            duet: song.is_duet(),
        }
    }
}

fn length_ms(song: &Song) -> f64 {
    let meta = &song.metadata;
    song.all_notes()
        .iter()
        .map(|note| beat_to_ms(note.end_beat(), meta.bpm, meta.gap_ms as f64))
        .filter(|end| end.is_finite())
        .fold(0.0, f64::max)
}

/// How hard a chart is to sing. A duet is as hard as its harder part, because
/// somebody has to sing that one.
fn marks(song: &Song) -> u8 {
    let parts = [&song.lines, &song.p1_lines, &song.p2_lines];
    let marks = parts.map(|lines| part_marks(lines, song.metadata.bpm));
    marks.into_iter().max().unwrap_or(0)
}

/// Range, steps, words and breath give up to two points each, much rap gives
/// two; every point is one mark, from one to five. The limits divide a usual
/// library into five groups of a useful size.
fn part_marks(lines: &[Line], bpm: f64) -> u8 {
    let seconds = |beats: f64| beats.max(0.0) * rsing_format::ms_per_beat(bpm) / 1e3;
    let (mut notes, mut rap, mut syllables) = (0.0, 0.0, 0.0);
    let (mut longest, mut singing) = (0.0f64, 0.0);
    let (mut low, mut high) = (i32::MAX, i32::MIN);
    let (mut steps, mut step_sum) = (0.0, 0.0);
    for line in lines {
        let mut previous = None;
        for note in &line.notes {
            notes += 1.0;
            syllables += f64::from(!note.is_melisma());
            if note.note_type.rap() {
                rap += 1.0;
                previous = None;
            } else if note.note_type.scored() {
                longest = longest.max(seconds(note.length));
                low = low.min(note.pitch);
                high = high.max(note.pitch);
                if let Some(previous) = previous.replace(note.pitch) {
                    steps += 1.0;
                    step_sum += f64::from(note.pitch.abs_diff(previous));
                }
            }
        }
        if let Some(last) = line.notes.last() {
            singing += seconds(last.end_beat() - line.start_beat());
        }
    }
    if notes == 0.0 {
        return 0;
    }
    let range = if low <= high { high.abs_diff(low) } else { 0 };
    let points = |value: f64, [one, two]: [f64; 2]| u8::from(value > one) + u8::from(value > two);
    let sum = points(range.into(), [14.0, 19.0])
        + points(step_sum / f64::max(steps, 1.0), [1.6, 2.2])
        + points(syllables / f64::max(singing, 0.1), [2.6, 3.4])
        + points(longest, [1.5, 3.0])
        + 2 * u8::from(rap > notes * 0.3);
    sum.clamp(1, 5)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 300 BPM are 50 ms per beat.
    fn chart(notes: &str) -> Song {
        rsing_format::parse_song(&format!(
            "#TITLE:T\n#ARTIST:A\n#BPM:300\n#GAP:1000\n{notes}E\n"
        ))
    }

    #[test]
    fn marks_follow_range_steps_words_breath_and_rap() {
        let marks = |notes: &str| SongFacts::new(&chart(notes), 0).marks;
        // One tone per second with small steps.
        let easy = ": 0 10 0 la\n: 20 10 1 la\n: 40 10 2 la\n- 55\n: 60 10 3 la\n";
        assert_eq!(marks(easy), 1);
        // The same with one breath of 3.05 seconds, which alone gives two points.
        assert_eq!(marks(&format!("{easy}- 71\n: 80 61 2 long\n")), 2);
        // Two octaves in wide steps, five syllables a second.
        let wide: String = (0..12)
            .map(|i| format!(": {} 3 {} la\n", i * 4, i % 2 * 24))
            .collect();
        assert_eq!(marks(&wide), 5);
        // Held tones are no words: the same tones with one syllable are easier.
        assert_eq!(marks(&wide.replace("la", "~").replacen('~', "la", 1)), 4);
        // Rap has neither range nor steps.
        let rap: String = (0..12).map(|i| format!("R {} 3 0 la\n", i * 4)).collect();
        assert_eq!(marks(&rap), 4);
        assert_eq!(marks("F 0 4 0 hey\n"), 2);
        assert_eq!(marks(""), 0);
    }

    #[test]
    fn a_duet_is_as_hard_and_as_long_as_its_harder_and_longer_part() {
        let easy = ": 0 10 0 la\n: 20 10 1 la\n: 40 10 2 la\n- 55\n";
        let wide: String = (0..12)
            .map(|i| format!(": {} 3 {} la\n", i * 4, i % 2 * 24))
            .collect();
        let duet = |p1: &str, p2: &str| SongFacts::new(&chart(&format!("P1\n{p1}P2\n{p2}")), 0);
        // The parts are no range and no speed together: each counts alone.
        assert_eq!(duet(easy, easy).marks, 1);
        assert_eq!((duet(easy, &wide).marks, duet(&wide, easy).marks), (5, 5));
        assert_eq!(duet(easy, &wide).length_ms, 3500.0);
        assert!(duet(easy, &wide).duet && !SongFacts::new(&chart(easy), 0).duet);
    }

    #[test]
    fn length_ends_with_the_last_note() {
        let facts = SongFacts::new(&chart(": 0 10 0 la\n- 11\n: 100 20 0 la\n"), 7);
        assert_eq!(facts.length_ms, 7000.0);
        assert_eq!(facts.changed, 7);
        assert_eq!(SongFacts::new(&chart(""), 0).length_ms, 0.0);
    }
}
