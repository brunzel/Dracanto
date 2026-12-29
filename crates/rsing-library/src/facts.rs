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

/// Between these values of a chart lies the way from easy to hard. They are about
/// the fifth and the ninety-fifth of a hundred usual songs.
const RANGE: [f64; 2] = [7.0, 20.0];
const TONES: [f64; 2] = [4.0, 9.0];
const STEP: [f64; 2] = [1.0, 2.5];
const SPEED: [f64; 2] = [2.3, 5.0];
/// A hard chart has more than this of the way for its next mark.
const LIMITS: [f64; 4] = [0.33, 0.43, 0.53, 0.63];
/// This share of the singing time above and below does not count for the range,
/// so that a single high note makes no song hard.
const OUTLIERS: f64 = 0.03;
/// A tone that is sung for a smaller share of the time does not count.
const RARE: f64 = 0.02;
/// Wider steps are no harder than an octave.
const WIDEST: f64 = 12.0;

/// Four things make a chart hard: a wide range, many different tones, wide steps
/// and quick words. Together they lie somewhere between easy and hard. The quick
/// words weigh a little more, and for rap they are all there is, because it has no
/// pitch. The weights follow what singers have reached in some hundred songs. Long
/// notes do not count: those songs were not harder.
fn part_marks(lines: &[Line], bpm: f64) -> u8 {
    let seconds = |beats: f64| beats.max(0.0) * rsing_format::ms_per_beat(bpm) / 1e3;
    // Pitches and speeds, each with the seconds that it is sung.
    let (mut pitches, mut speeds) = (Vec::new(), Vec::new());
    let (mut sung, mut rap) = (0.0, 0.0);
    let (mut steps, mut step_sum) = (0.0, 0.0);
    for line in lines {
        let mut previous = None;
        let mut syllables = 0.0;
        for note in &line.notes {
            if !note.note_type.scored() {
                previous = None;
                continue;
            }
            let length = seconds(note.length);
            sung += length;
            syllables += f64::from(!note.is_melisma());
            if note.note_type.rap() {
                rap += length;
                previous = None;
                continue;
            }
            pitches.push((f64::from(note.pitch), length));
            if let Some(previous) = previous.replace(note.pitch) {
                steps += 1.0;
                step_sum += f64::from(note.pitch.abs_diff(previous)).min(WIDEST);
            }
        }
        let mut scored = line.notes.iter().filter(|note| note.note_type.scored());
        if let Some(first) = scored.next() {
            let last = scored.next_back().unwrap_or(first);
            // A shout of half a second says nothing about the speed.
            let length = seconds(last.end_beat() - first.start_beat).max(1.0);
            speeds.push((syllables / length, length));
        }
    }
    if sung <= 0.0 {
        return 0;
    }
    let mut octave = [0.0; 12];
    for (pitch, length) in &pitches {
        octave[pitch.rem_euclid(12.0) as usize] += length;
    }
    let tones = octave
        .iter()
        .filter(|length| **length >= RARE * (sung - rap));
    let tones = tones.filter(|length| **length > 0.0).count();
    let range = share(&mut pitches, 1.0 - OUTLIERS) - share(&mut pitches, OUTLIERS);
    let way = |value: f64, [easy, hard]: [f64; 2]| ((value - easy) / (hard - easy)).clamp(0.0, 1.0);
    // Quick lines are what one stumbles over, not the average.
    let speed = way(share(&mut speeds, 0.8), SPEED);
    let melody = 2.0 * (way(range, RANGE) + way(tones as f64, TONES))
        + 2.0 * way(step_sum / f64::max(steps, 1.0), STEP)
        + 3.0 * speed;
    let rap = rap / sung;
    let hard = melody / 9.0 * (1.0 - rap) + speed * rap;
    1 + LIMITS.iter().filter(|limit| hard >= **limit).count() as u8
}

/// The value that is not exceeded for this share of the time.
fn share(values: &mut [(f64, f64)], share: f64) -> f64 {
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut left = share * values.iter().map(|(_, time)| time).sum::<f64>();
    for (value, time) in values.iter() {
        left -= time;
        if left <= 0.0 {
            return *value;
        }
    }
    values.last().map_or(0.0, |(value, _)| *value)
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

    fn marks(notes: &str) -> u8 {
        SongFacts::new(&chart(notes), 0).marks
    }

    /// Lines of eight notes with this many beats from one to the next.
    fn melody(pitches: &[i32], beats: usize) -> String {
        let mut notes = String::new();
        for i in 0..64 {
            let (start, pitch) = (i * beats, pitches[i % pitches.len()]);
            if i > 0 && i % 8 == 0 {
                notes += &format!("- {start}\n");
            }
            notes += &format!(": {start} {} {pitch} la\n", beats - 1);
        }
        notes
    }

    const EASY: [i32; 4] = [0, 1, 2, 1];
    const WIDE: [i32; 8] = [0, 3, 7, 2, 9, 14, 17, 11];

    #[test]
    fn range_tones_steps_and_speed_make_a_song_hard() {
        assert_eq!(marks(&melody(&EASY, 20)), 1);
        assert_eq!(marks(&melody(&WIDE, 4)), 5);
        // Each of them alone takes a song a part of the way.
        let quick = marks(&melody(&EASY, 4));
        let slow = marks(&melody(&WIDE, 20));
        assert!((2..5).contains(&quick), "{quick}");
        assert!((2..5).contains(&slow), "{slow}");
        // Held tones are no words.
        let held = melody(&EASY, 4).replace("la", "~");
        assert_eq!(marks(&held), 1);
        assert_eq!(marks(""), 0);
        assert_eq!(marks("F 0 4 0 hey\n"), 0);
    }

    #[test]
    fn one_note_makes_no_song_hard() {
        for song in [melody(&EASY, 20), melody(&[0, 4, 7, 5, 2, 9], 8)] {
            let before = marks(&song);
            // A shout two octaves above, and a last note of ten seconds.
            let shout = format!("{song}- 1300\n: 1300 4 26 hey\n");
            let long = format!("{song}- 1300\n: 1300 200 0 end\n");
            assert!(marks(&shout).abs_diff(before) <= 1);
            assert!(marks(&long) <= before);
        }
    }

    #[test]
    fn rap_is_as_hard_as_it_is_quick() {
        let rap = |beats| melody(&WIDE, beats).replace(": ", "R ");
        assert_eq!((marks(&rap(20)), marks(&rap(4))), (1, 5));
        let middle = marks(&rap(6));
        assert!((2..5).contains(&middle), "{middle}");
        assert_eq!(marks(&rap(6)), marks(&melody(&[0], 6).replace(": ", "R ")));
    }

    #[test]
    fn a_duet_is_as_hard_and_as_long_as_its_harder_and_longer_part() {
        let (easy, wide) = (melody(&EASY, 20), melody(&WIDE, 4));
        let duet = |p1: &str, p2: &str| SongFacts::new(&chart(&format!("P1\n{p1}P2\n{p2}")), 0);
        // The parts are no range and no speed together: each counts alone.
        assert_eq!(duet(&easy, &easy).marks, 1);
        assert_eq!((duet(&easy, &wide).marks, duet(&wide, &easy).marks), (5, 5));
        assert_eq!(duet(&easy, &wide).length_ms, 64_950.0);
        assert!(duet(&easy, &wide).duet && !SongFacts::new(&chart(&easy), 0).duet);
    }

    #[test]
    fn length_ends_with_the_last_note() {
        let facts = SongFacts::new(&chart(": 0 10 0 la\n- 11\n: 100 20 0 la\n"), 7);
        assert_eq!(facts.length_ms, 7000.0);
        assert_eq!(facts.changed, 7);
        assert_eq!(SongFacts::new(&chart(""), 0).length_ms, 0.0);
    }
}
