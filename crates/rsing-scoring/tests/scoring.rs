//! Synthetic songs whose expected points are calculated from the scoring
//! formulas: note points per weighted beat, and the bonus curve per line.
use rsing_format::{parse_song, Song};
use rsing_scoring::{line_bonus_factor, pitch_matches, Difficulty, PitchSample, ScoringEngine};

fn song(notes: &str) -> Song {
    parse_song(&format!(
        "#TITLE:Scoring\n#ARTIST:Synthetic\n#BPM:120\n#GAP:0\n{notes}\nE\n"
    ))
}

fn sample(engine: &mut ScoringEngine, beat: f64, pitch: Option<f64>) {
    engine.process_sample(PitchSample {
        time_ms: (beat + 0.5) * 125.0,
        pitch,
    });
}

fn close(actual: f64, expected: f64) {
    assert!((actual - expected).abs() < 1e-8, "{actual} != {expected}");
}

#[test]
fn a_pause_separates_beats_exactly_at_the_cut() {
    let song = song(": 0 4 0 test\n- 4");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    let earned = engine.live_score();
    // The second beat was missed, the third starts counting at its midpoint.
    let cut = 2.5 * 125.0;
    engine.finish_before(cut);
    assert_eq!(engine.live_score(), earned);
    assert_eq!(engine.line_progress(0).unwrap().open, 0.5);
    sample(&mut engine, 2.0, Some(0.0));
    sample(&mut engine, 3.0, Some(0.0));
    assert_eq!(engine.line_coverage(0), Some(0.75));

    // Even a pitch within the normal timing window cannot fix a beat
    // whose midpoint preceded the pause by one millisecond.
    let mut missed = ScoringEngine::new(&song, Difficulty::Easy);
    missed.finish_before(cut + 1.0);
    missed.process_sample(PitchSample {
        time_ms: cut + 2.0,
        pitch: Some(0.0),
    });
    assert_eq!(missed.live_score(), 0);
    assert_eq!(missed.line_progress(0).unwrap().open, 0.25);
}

#[test]
fn duration_weighting_and_live_points_before_note_end() {
    let song = song(": 0 1 0 short\n: 1 9 7 long\n- 10");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.live_score(), 900);
    sample(&mut engine, 1.0, Some(7.0));
    assert_eq!(
        engine.live_score(),
        1800,
        "points arrive per beat, not per note"
    );
    for beat in 2..10 {
        sample(&mut engine, beat as f64, Some(7.0));
    }
    let r = engine.results(&song);
    assert_eq!(r.score, 10000);
    close(r.note_points, 9000.0);
    close(r.line_bonus, 1000.0);
    assert_eq!(r.hit_count, 2);
    assert_eq!(r.longest_streak, 2);
}

#[test]
fn without_the_line_bonus_the_notes_make_all_the_points() {
    let song = song(": 0 2 0 a\n: 2 2 4 b\n- 4\n: 4 4 0 c\n- 8");
    let sing = |bonus: bool, beats: std::ops::Range<usize>| {
        let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
        engine.set_line_bonus(bonus);
        for beat in beats {
            let pitch = if (2..4).contains(&beat) { 4.0 } else { 0.0 };
            sample(&mut engine, beat as f64, Some(pitch));
        }
        engine
    };
    assert_eq!(sing(false, 0..0).attainable_score(), 10000);
    let perfect = sing(false, 0..8);
    let r = perfect.results(&song);
    assert_eq!((r.score, perfect.live_score()), (10000, 10000));
    close(r.note_points, 10000.0);
    close(r.line_bonus, 0.0);
    // Half of the notes: half of the points, and nothing for the whole line.
    assert_eq!(sing(false, 0..4).live_score(), 5000);
    assert_eq!(sing(true, 0..4).live_score(), 5000);
    assert_eq!(sing(false, 0..2).live_score(), 2500);
    assert_eq!(sing(true, 0..2).live_score(), 2250);
}

#[test]
fn golden_beats_double_weight_and_are_a_subset_of_note_points() {
    let song = song(": 0 2 0 normal\n* 2 2 4 golden\n- 4");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    for beat in 0..4 {
        sample(
            &mut engine,
            beat as f64,
            Some(if beat < 2 { 0.0 } else { 4.0 }),
        );
    }
    let r = engine.results(&song);
    assert_eq!(r.score, 10000);
    close(r.note_points, 9000.0);
    close(r.golden_points, 6000.0);
}

#[test]
fn binary_difficulty_matrix_and_octave_folding() {
    let song = song(": 0 1 0 la\n- 1");
    for (difficulty, tolerance) in [
        (Difficulty::Easy, 2),
        (Difficulty::Medium, 1),
        (Difficulty::Hard, 0),
    ] {
        for octave in [-24, -12, 0, 12, 24] {
            for deviation in -3i32..=3 {
                let mut engine = ScoringEngine::new(&song, difficulty);
                sample(&mut engine, 0.0, Some((octave + deviation) as f64));
                assert_eq!(
                    engine.live_score(),
                    if deviation.abs() <= tolerance {
                        10000
                    } else {
                        0
                    },
                    "{difficulty:?}, octave {octave}, deviation {deviation}"
                );
            }
        }
    }
    assert!(pitch_matches(0.49, 0.0, 0.0));
    assert!(pitch_matches(-0.49, 0.0, 0.0));
    assert!(!pitch_matches(0.5, 0.0, 0.0));
    assert!(!pitch_matches(-0.5, 0.0, 0.0));
    assert!(!pitch_matches(f64::NAN, 0.0, 2.0));
}

#[test]
fn bonus_curve_boundaries_and_actual_line_scores() {
    for (ratio, expected) in [
        (0.0, 0.0),
        (0.4, 0.0),
        (0.5, 0.04),
        (0.65, 0.25),
        (0.9, 1.0),
        (1.0, 1.0),
    ] {
        close(line_bonus_factor(ratio), expected);
    }
    let song = song(": 0 20 0 phrase\n- 20");
    for (hits, bonus) in [
        (0, 0.0),
        (8, 0.0),
        (10, 40.0),
        (13, 250.0),
        (18, 1000.0),
        (20, 1000.0),
    ] {
        let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
        for beat in 0..20 {
            sample(
                &mut engine,
                beat as f64,
                if beat < hits { Some(0.0) } else { None },
            );
        }
        engine.settle();
        let r = engine.results(&song);
        close(r.note_points, hits as f64 * 450.0);
        close(r.line_bonus, bonus);
        assert_eq!(r.score, (hits as f64 * 450.0 + bonus) as i64);
    }
}

#[test]
fn line_bonus_uses_weighted_hits_and_equal_budgets_per_scored_line() {
    let song = song(": 0 1 0 short\n- 1\n: 1 1 0 normal\n* 2 2 4 gold\n- 4\nF 4 1 0 ignored\n- 5");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    close(engine.results(&song).line_bonus, 500.0);
    sample(&mut engine, 1.0, None);
    sample(&mut engine, 2.0, Some(4.0));
    sample(&mut engine, 3.0, Some(4.0));
    sample(&mut engine, 4.0, Some(0.0));
    let r = engine.results(&song);
    // Second line: 4/5 weighted beats -> factor .64 -> 320 bonus.
    close(r.line_bonus, 820.0);
    close(r.note_points, 7500.0);
    assert_eq!(r.score, 8320);
}

#[test]
fn bonus_waits_for_last_note_beat_including_unscored_tail() {
    let song = song(": 0 1 0 la\nF 1 2 0 tail\n- 100");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.live_score(), 9000);
    sample(&mut engine, 1.0, None);
    assert_eq!(engine.live_score(), 9000);
    sample(&mut engine, 2.0, None);
    assert_eq!(
        engine.live_score(),
        10000,
        "line marker is not the bonus time"
    );
}

#[test]
fn empty_unscored_and_invalid_charts_earn_nothing() {
    for text in ["", "F 0 4 0 free\n- 8", ": 0 0 0 zero\n- 0"] {
        let song = song(text);
        let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
        sample(&mut engine, 100.0, Some(0.0));
        let r = engine.results(&song);
        assert_eq!(r.score, 0);
        assert_eq!(r.scored_count, 0);
    }
    let mut song = song("G 0 1 0 goldenrap\n- 1");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.live_score(), 10000);
    close(engine.results(&song).golden_points, 9000.0);
    song.metadata.bpm = f64::NAN;
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.live_score(), 0);
}

#[test]
fn rap_counts_any_voice_but_not_silence() {
    // Rap 1 beat, golden rap 1 beat (double weight), sung note 1 beat.
    let song = song("R 0 1 0 yo\nG 1 1 0 yeah\n: 2 1 0 la\n- 3");
    for difficulty in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
        let mut engine = ScoringEngine::new(&song, difficulty);
        sample(&mut engine, 0.0, Some(6.0));
        sample(&mut engine, 1.0, Some(-5.0));
        sample(&mut engine, 2.0, Some(6.0)); // Wrong pitch on the sung note.
        let r = engine.results(&song);
        close(r.note_points, 6750.0);
        close(r.golden_points, 4500.0);
        assert_eq!((r.hit_count, r.scored_count), (2, 3));
    }
    let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
    for beat in 0..3 {
        sample(&mut engine, beat as f64, None);
    }
    assert_eq!(engine.live_score(), 0);
}

#[test]
fn missing_beats_silence_wrong_pitch_and_first_sample_are_distinct() {
    let song = song(": 0 4 0 la\n- 4");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, None);
    sample(&mut engine, 0.85, Some(0.0)); // Too far from the silent beat.
    sample(&mut engine, 1.0, Some(3.0));
    sample(&mut engine, 3.0, Some(0.0)); // Beat 2 was missing, not backfilled.
    let r = engine.results(&song);
    assert_eq!(r.score, 2250);
    close(r.note_results[0].coverage, 0.25);
    assert!(!r.note_results[0].hit);
    assert!(r.note_results[0].complete);
}

#[test]
fn midpoints_gap_and_negative_beats_use_compensated_song_time() {
    let mut song = song(": -2 2 0 la\n- 0");
    song.metadata.gap_ms = 1000;
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    for (t, expected) in [
        (812.49, 0),
        (812.5, 4500),
        (812.6, 4500),
        (937.49, 4500),
        (937.5, 10000),
    ] {
        engine.process_sample(PitchSample {
            time_ms: t,
            pitch: Some(0.0),
        });
        assert_eq!(engine.live_score(), expected, "at {t}");
    }
}

#[test]
fn duplicate_backward_invalid_input_and_repeated_queries_do_not_change_points() {
    let song = song(": 0 2 0 la\n- 2");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    for t in [62.5, 0.0, f64::NAN, f64::INFINITY] {
        engine.process_sample(PitchSample {
            time_ms: t,
            pitch: Some(0.0),
        });
        assert_eq!(engine.live_score(), 4500);
        assert_eq!(engine.results(&song).score, 4500);
    }
    sample(&mut engine, 1.0, Some(0.0));
    engine.advance_without_input(10000.0);
    sample(&mut engine, 100.0, Some(0.0));
    assert_eq!(engine.live_score(), 10000);
}

#[test]
fn no_capture_expires_beats_without_inventing_silence_before_deadline() {
    let song = song(": 0 2 0 la\n- 2");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    engine.advance_without_input(80.0);
    engine.process_sample(PitchSample {
        time_ms: 90.0,
        pitch: Some(0.0),
    });
    assert_eq!(engine.live_score(), 4500);
    engine.advance_without_input(312.5);
    let r = engine.results(&song);
    assert!(r.note_results[0].complete);
    assert_eq!(r.score, 4540);
}

#[test]
fn early_end_keeps_song_denominator_and_no_unfinished_line_bonus() {
    let song = song(": 0 4 0 la\n- 4\n: 4 4 0 la\n- 8");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.results(&song).score, 1125);
    close(engine.results(&song).line_bonus, 0.0);
}

#[test]
fn changing_difficulty_preserves_earned_points_and_beat_decisions() {
    let song = song(": 0 4 0 la\n- 4");
    let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
    sample(&mut engine, 0.0, Some(2.0));
    engine.set_difficulty(Difficulty::Hard);
    assert_eq!(engine.live_score(), 2250);
    sample(&mut engine, 1.0, Some(2.0));
    engine.set_difficulty(Difficulty::Easy);
    assert_eq!(engine.live_score(), 2250);
    sample(&mut engine, 2.0, Some(2.0));
    sample(&mut engine, 3.0, Some(2.0));
    assert_eq!(engine.live_score(), 7240); // 6750 + (.75-.4)^2 * 4 * 1000
}

#[test]
fn independent_sessions_and_new_song_reset_everything() {
    let song = song(": 0 1 0 la\n- 1");
    let mut a = ScoringEngine::new(&song, Difficulty::Hard);
    let mut b = a.clone();
    sample(&mut a, 0.0, Some(0.0));
    sample(&mut b, 0.0, None);
    assert_eq!(a.live_score(), 10000);
    assert_eq!(b.live_score(), 0);
    assert_eq!(ScoringEngine::new(&song, Difficulty::Hard).live_score(), 0);
}

#[test]
fn fractional_note_duration_is_not_truncated_and_large_gaps_are_bounded() {
    let mut song = song(": 0 1 0 la\n- 1");
    song.lines[0].notes[0].length = 1.5;
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    sample(&mut engine, 0.0, Some(0.0));
    assert_eq!(engine.live_score(), 6000);
    engine.process_sample(PitchSample {
        time_ms: 156.25,
        pitch: Some(0.0),
    });
    assert_eq!(engine.live_score(), 10000);
    song.lines[0].notes[0].length = 1e12;
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    engine.advance_without_input(2e14);
    assert_eq!(engine.live_score(), 0);
    assert!(engine.results(&song).note_results[0].complete);
}

#[test]
fn dense_and_normal_capture_cadences_give_identical_scores() {
    let song = song(": 0 8 0 la\n- 8");
    for step in [1, 16, 46] {
        let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
        for t in (0..1100).step_by(step) {
            engine.process_sample(PitchSample {
                time_ms: t as f64,
                pitch: Some(0.1),
            });
        }
        assert_eq!(engine.live_score(), 10000);
    }
}

/// Blocks of 2048 samples at 44.1 kHz, read by a 60 fps loop against a clock
/// that steps in 512-sample output buffers. `lost` drops captured blocks.
fn play_blocks(bpm: f64, phase_ms: f64, lost: impl Fn(usize) -> bool) -> i64 {
    let mut song = song(": 0 200 0 la\n- 200\n: 200 201 0 la\n- 401");
    song.metadata.bpm = bpm;
    let block_ms = 2048.0 / 44.1;
    let step_ms = 512.0 / 44.1;
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    engine.set_capture_interval(block_ms);
    let end_ms = 402.0 * 15000.0 / bpm + 200.0;
    let mut read = 0;
    for frame in 0.. {
        let now = frame as f64 * 1000.0 / 60.0;
        if now > end_ms {
            break;
        }
        let time_ms = (now / step_ms).floor() * step_ms;
        let captured = ((now - phase_ms) / block_ms).floor().max(0.0) as usize;
        if captured > read && !lost(captured) {
            engine.process_sample(PitchSample {
                time_ms,
                pitch: Some(0.0),
            });
        } else {
            engine.advance_without_input(time_ms);
        }
        read = captured;
    }
    engine.live_score()
}

#[test]
fn full_score_is_independent_of_the_tempo() {
    for bpm in [60.0, 120.0, 280.0, 300.0, 323.0, 400.0, 600.0, 900.0] {
        for phase in [0.0, 9.0, 17.0, 31.0, 44.0] {
            let score = play_blocks(bpm, phase, |_| false);
            assert_eq!(score, 10000, "BPM {bpm}, capture phase {phase} ms");
        }
    }
}

#[test]
fn lost_capture_still_costs_points_on_fast_songs() {
    // One of every five one-second stretches of input is missing.
    for bpm in [120.0, 400.0, 600.0] {
        let score = play_blocks(bpm, 0.0, |block| block / 20 % 5 == 1);
        assert!((5000..9500).contains(&score), "BPM {bpm}: {score}");
        assert_eq!(play_blocks(bpm, 0.0, |_| true), 0);
    }
}

#[test]
fn progress_and_attainable_points_follow_the_decided_beats() {
    // Two lines of four beats; the second one is golden.
    let song = song(": 0 4 0 a\n- 4\n* 8 4 0 b\n- 12\nF 14 2 0 c\n- 16");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    assert_eq!(engine.attainable_score(), 10000);
    assert_eq!(engine.current_line(), Some(0));
    assert_eq!(engine.line_progress(2), None, "freestyle has no progress");
    for (beat, pitch) in [(0.0, Some(0.0)), (1.0, Some(0.0)), (2.0, Some(5.0))] {
        sample(&mut engine, beat, pitch);
    }
    let line = engine.line_progress(0).unwrap();
    close(line.earned, 0.5);
    close(line.open, 0.25);
    close(line.points, 1500.0);
    assert!(!line.finished && line.bonus == 0.0);
    assert_eq!(engine.decided_notes(), 0);
    assert_eq!(engine.decided_note(0), None);
    // One of twelve beat weights is lost, and part of the line bonus with it.
    let lost = 750.0 + 500.0 * (1.0 - line_bonus_factor(0.75));
    assert_eq!(
        engine.attainable_score(),
        (10000.0_f64 - lost).round() as i64
    );

    sample(&mut engine, 3.0, Some(0.0));
    let line = engine.line_progress(0).unwrap();
    assert!(line.finished);
    close(line.open, 0.0);
    close(line.bonus, 500.0 * line_bonus_factor(0.75));
    close(line.points, 2250.0 + line.bonus);
    let note = engine.decided_note(0).unwrap();
    assert_eq!(
        (note.index, note.line, note.scored, note.hit),
        (0, 0, true, true)
    );
    close(note.coverage, 0.75);

    // Beats without input are decided, too.
    engine.advance_without_input(1.0e6);
    assert_eq!(engine.decided_notes(), 3);
    assert!(!engine.decided_note(2).unwrap().scored);
    assert_eq!(engine.current_line(), None);
    assert_eq!(engine.attainable_score(), engine.live_score());
}

#[test]
fn an_unsung_and_a_perfect_song_bound_the_attainable_score() {
    let song = song(": 0 3 0 a\n: 3 5 2 b\n- 8\n* 9 7 4 c\n- 16");
    let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
    for beat in 0..16 {
        let pitch = match beat {
            0..3 => Some(0.0),
            3..8 => Some(2.0),
            _ => Some(4.0),
        };
        sample(&mut engine, beat as f64, pitch);
        assert_eq!(engine.attainable_score(), 10000);
    }
    assert_eq!(engine.live_score(), 10000);
}

/// Sixteen notes of a scale, 200 ms each, sung as `voice` says: the pitch at a time of the
/// song, or nothing. Blocks as the game reads them.
fn sing_a_scale(difficulty: Difficulty, voice: impl Fn(f64) -> Option<f64>) -> i64 {
    let notes: String = (0..16)
        .map(|n| format!(": {} 4 {} la\n", n * 4, scale(n)))
        .collect();
    let mut song = song(&format!("{notes}- 64"));
    song.metadata.bpm = 300.0;
    song.metadata.gap_ms = 1000;
    let block_ms = 2048.0 / 44.1;
    let mut engine = ScoringEngine::new(&song, difficulty);
    engine.set_capture_interval(block_ms);
    for block in 0..120 {
        let time_ms = block as f64 * block_ms;
        let pitch = voice(time_ms - block_ms / 2.0 - 1000.0);
        engine.process_sample(PitchSample { time_ms, pitch });
    }
    engine.live_score()
}

/// Neighbors are more than two semitones apart, also across octaves.
fn scale(note: usize) -> f64 {
    [0.0, 4.0, 8.0][note % 3]
}

fn scale_at(ms: f64) -> Option<f64> {
    (0.0..3200.0)
        .contains(&ms)
        .then(|| scale((ms / 200.0) as usize))
}

#[test]
fn easier_levels_forgive_a_voice_that_is_early_or_late() {
    use Difficulty::{Easy, Hard, Medium};
    let shifted = |level, late: f64| sing_a_scale(level, |ms| scale_at(ms - late));
    for level in [Easy, Medium, Hard] {
        assert_eq!(shifted(level, 0.0), 10_000, "{level:?}");
    }
    for late in [-90.0, 90.0] {
        assert_eq!(shifted(Easy, late), 10_000, "{late} ms");
        assert!(shifted(Medium, late) < 8_500, "{late} ms");
        assert!(shifted(Hard, late) < 7_000, "{late} ms");
    }
    assert_eq!(shifted(Medium, 40.0), 10_000);
    assert_eq!(shifted(Medium, -40.0), 10_000);
    // Whoever is a whole note late has missed the song on every level.
    assert!(shifted(Easy, 200.0) < 6_000);
}

#[test]
fn consonants_cost_nothing_and_real_gaps_do() {
    use Difficulty::{Easy, Hard, Medium};
    // Every syllable begins with a sound that has no pitch.
    let after = |level, consonant_ms: f64| {
        sing_a_scale(level, |ms| {
            scale_at(ms).filter(|_| ms.rem_euclid(200.0) >= consonant_ms)
        })
    };
    for level in [Easy, Medium, Hard] {
        assert_eq!(after(level, 60.0), 10_000, "{level:?}");
        assert!(after(level, 190.0) < 7_000, "{level:?}");
        // Nobody sings every second note: half of the points are gone.
        let half = sing_a_scale(level, |ms| scale_at(ms).filter(|_| ms % 400.0 < 200.0));
        assert!(half < 7_000, "{level:?}: {half}");
        assert_eq!(sing_a_scale(level, |_| None), 0);
    }
}

#[test]
fn tolerance_in_time_makes_no_wrong_tone_right() {
    use Difficulty::{Easy, Hard, Medium};
    for level in [Easy, Medium, Hard] {
        // Half an octave away from both notes, so not on the way between them either.
        let song = song(": 0 8 0 la\n: 8 8 1 la\n- 16");
        let mut engine = ScoringEngine::new(&song, level);
        for beat in 0..16 {
            sample(&mut engine, beat as f64, Some(6.0));
        }
        assert_eq!(engine.live_score(), 0, "{level:?}");
    }
}

#[test]
fn a_beat_waits_for_the_tone_after_a_gap_but_not_beyond_the_song() {
    let song = song(": 0 2 0 la\n- 2");
    let at = |time_ms, pitch| PitchSample { time_ms, pitch };
    let new = || {
        let mut engine = ScoringEngine::new(&song, Difficulty::Hard);
        engine.process_sample(at(70.0, None));
        engine
    };
    let mut engine = new();
    assert_eq!(engine.decided_notes(), 0);
    engine.process_sample(at(160.0, Some(0.0)));
    assert_eq!(engine.live_score(), 4500, "heard in time");
    let mut engine = new();
    engine.process_sample(at(165.0, Some(0.0)));
    engine.process_sample(at(190.0, Some(0.0)));
    assert_eq!(engine.live_score(), 4540, "too late for the first beat");
    // At the end of the song a silent beat is missed at once, and the line ends.
    let mut engine = new();
    engine.process_sample(at(188.0, None));
    assert!(!engine.finished());
    engine.settle();
    assert!(engine.finished());
    assert_eq!(engine.live_score(), 0);
    // What nobody has heard stays open.
    let mut engine = new();
    engine.settle();
    assert!(!engine.finished());
}

#[test]
fn the_picture_shows_what_the_points_count() {
    let song = song(": 0 4 0 la\n: 4 4 5 la\n- 8");
    let at = |time_ms, pitch| PitchSample { time_ms, pitch };
    let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
    engine.process_sample(at(300.0, Some(0.2)));
    // The first note ends at 500 ms.
    for (time_ms, sung, shown) in [
        (350.0, None, Some(0.2)),
        (450.0, Some(8.0), Some(8.0)),
        (560.0, Some(0.0), Some(5.0)),
        (620.0, Some(0.0), Some(0.0)),
    ] {
        let sample = at(time_ms, sung);
        engine.process_sample(sample);
        assert_eq!(engine.judged(sample).pitch, shown, "at {time_ms}");
    }
}

#[test]
fn a_glide_between_two_notes_is_no_wrong_tone_on_easier_levels() {
    let song = song(": 0 1 0 la\n: 1 1 6 la\n- 2");
    let score = |level, sung| {
        let mut engine = ScoringEngine::new(&song, level);
        // The second note begins at 125 ms, and its beat is decided at 187.5 ms.
        engine.process_sample(PitchSample {
            time_ms: 188.0,
            pitch: Some(sung),
        });
        engine.process_sample(PitchSample {
            time_ms: 400.0,
            pitch: Some(sung),
        });
        engine.live_score()
    };
    assert!(score(Difficulty::Easy, 3.0) > 4_000, "on the way");
    assert!(score(Difficulty::Easy, -9.0) > 4_000, "an octave lower");
    assert_eq!(score(Difficulty::Easy, 9.0), 0, "beyond the note");
    // More than 50 ms after the change, only Easy forgives it.
    assert_eq!(score(Difficulty::Medium, 3.0), 0);
    assert_eq!(score(Difficulty::Hard, 3.0), 0);
}
