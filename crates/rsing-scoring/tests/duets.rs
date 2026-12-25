//! Every voice of a duet is scored like a solo song of its own.

use rsing_format::{beat_to_ms, parse_song, Part, Song};
use rsing_scoring::{Difficulty, PitchSample, ScoringEngine};

/// 125 ms per beat, from 0 ms on.
fn duet(one: &str, two: &str) -> Song {
    let song = parse_song(&format!("#BPM:120\nP1\n{one}\nP2\n{two}\nE\n"));
    assert!(song.is_duet());
    song
}

/// The voice sung perfectly: every beat at its midpoint.
fn perfect(voice: &Song) -> ScoringEngine {
    let mut engine = ScoringEngine::new(voice, Difficulty::Hard);
    let ms = |beat| beat_to_ms(beat, voice.metadata.bpm, voice.metadata.gap_ms as f64);
    let mut beats: Vec<_> = voice
        .all_notes()
        .iter()
        .flat_map(|note| {
            (0..note.length as usize)
                .map(|beat| (ms(note.start_beat + beat as f64 + 0.5), note.pitch as f64))
        })
        .collect();
    beats.sort_by(|a, b| a.0.total_cmp(&b.0));
    for (time_ms, pitch) in beats {
        engine.process_sample(PitchSample {
            time_ms,
            pitch: Some(pitch),
        });
    }
    engine
}

#[test]
fn unequal_voices_are_both_worth_ten_thousand_points() {
    // Part 1: three lines, five notes, two of them golden. Part 2: one line.
    let song = duet(
        "* 0 3 0 a\n: 4 2 5 b\n- 6\n: 8 7 2 c\n- 15\n* 16 1 9 d\nF 18 2 0 e\n- 20",
        ": 2 5 -3 x\nR 8 4 0 y\n- 12",
    );
    for part in Part::ALL {
        let voice = song.voice(part);
        let engine = perfect(&voice);
        assert!(engine.finished());
        let result = engine.results(&voice);
        assert_eq!(result.score, 10_000, "{part:?}");
        assert!((result.line_bonus - 1_000.0).abs() < 1e-8);
        assert_eq!(result.hit_count, result.scored_count);
    }
    let golden = |part| {
        perfect(&song.voice(part))
            .results(&song.voice(part))
            .golden_points
    };
    assert!(golden(Part::One) > 0.0);
    assert_eq!(golden(Part::Two), 0.0);
}

#[test]
fn a_voice_earns_nothing_for_the_notes_of_the_other_one() {
    let song = duet(": 0 8 0 low\n- 8", ": 0 8 6 high\n- 8");
    let [one, two] = Part::ALL.map(|part| song.voice(part));
    let mut engine = ScoringEngine::new(&two, Difficulty::Easy);
    for beat in 0..8 {
        engine.process_sample(PitchSample {
            time_ms: (beat as f64 + 0.5) * 125.0,
            pitch: Some(one.lines[0].notes[0].pitch as f64),
        });
    }
    assert_eq!(engine.results(&two).score, 0);
}

#[test]
fn notes_that_both_sing_together_count_for_each_of_them() {
    // The same line in both parts, and one more line for the first.
    let both = ": 0 4 2 to\n: 4 4 4 ge\n: 8 4 5 ther\n- 12";
    let song = duet(&format!("{both}\n: 16 4 0 alone\n- 20"), both);
    for part in Part::ALL {
        let voice = song.voice(part);
        assert_eq!(perfect(&voice).results(&voice).score, 10_000, "{part:?}");
    }
}

#[test]
fn a_voice_without_scored_notes_ends_at_once_without_points() {
    let song = duet(
        ": 0 4 0 sung\n- 4",
        "F 0 4 0 spoken\n- 4\nF 8 4 0 freely\n- 12",
    );
    let voice = song.voice(Part::Two);
    let engine = perfect(&voice);
    let result = engine.results(&voice);
    assert_eq!((result.score, result.scored_count), (0, 0));
    assert_eq!(result.percent_notes_hit(), 0.0);
    assert_eq!(engine.attainable_score(), 0);
    assert!(engine.finished());
}
