//! The points a result card lists must add up to the score above them.

use rsing_format::parse_song;
use rsing_scoring::{Difficulty, PitchSample, ScoringEngine};

/// Forty four-beat notes in ten lines, every fifth one golden.
fn song() -> rsing_format::Song {
    let mut text = String::from("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n");
    for note in 0..40 {
        let kind = if note % 5 == 0 { '*' } else { ':' };
        text += &format!("{kind} {} 4 0 la\n", note * 4);
        if note % 4 == 3 {
            text += &format!("- {}\n", note * 4 + 4);
        }
    }
    parse_song(&(text + "E\n"))
}

#[test]
fn the_listed_parts_add_up_and_never_invent_points() {
    let song = song();
    let mut random = 7_u64;
    for round in 0..500 {
        // From a hopeless to a nearly perfect round.
        let chance = 0.02 + round as f64 / 520.0;
        let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
        for beat in 0..160 {
            random = random
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            let hit = ((random >> 11) as f64 / (1_u64 << 53) as f64) < chance;
            engine.process_sample(PitchSample {
                time_ms: (beat as f64 + 0.5) * 125.0,
                pitch: hit.then_some(0.0),
            });
        }
        let result = engine.results(&song);
        let parts = result.parts();
        assert_eq!(
            parts.notes + parts.golden + parts.line_bonus,
            result.score,
            "{parts:?}"
        );
        let plain = result.note_points - result.golden_points;
        for (part, points) in [
            (parts.notes, plain),
            (parts.golden, result.golden_points),
            (parts.line_bonus, result.line_bonus),
        ] {
            assert!((part as f64 - points).abs() < 1.0, "{part} for {points}");
            assert!(points > 0.0 || part == 0, "{part} points out of nothing");
        }
    }
}
