//! Solo songs are scored the same on every system and in every version, down to the last
//! bit. The expected values were those of the engine that knew only one voice, until the
//! levels got a tolerance in time. Whoever changes them on purpose moves the scale of all
//! stored scores: see "Scoring and difficulty" in docs/ARCHITECTURE.md.

use rsing_audio::SongClock;
use rsing_format::{beat_to_ms, parse_song, Song};
use rsing_scoring::Difficulty;
use rsing_ui::{playback_range, GameplayEngine, SongVoice};
use std::fmt::Write;
use std::sync::Arc;

const LEVELS: [Difficulty; 3] = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard];

struct Random(u64);

impl Random {
    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 11) as f64 / (1_u64 << 53) as f64
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() * limit as f64) as usize
    }
}

/// Notes of every kind, lines of any length and a few long rests.
fn chart(seed: u64) -> Song {
    let mut random = Random(seed);
    let bpm = [97.5, 240.0, 301.37, 412.0][random.below(4)];
    let mut text = format!(
        "#TITLE:T\n#ARTIST:A\n#BPM:{bpm}\n#GAP:{}\n",
        random.below(9_000)
    );
    if random.below(2) == 0 {
        text += &format!("#START:{}\n#END:{}\n", random.below(8), 400_000);
    }
    let mut beat = random.below(60);
    for _ in 0..8 + random.below(20) {
        for note in 0..1 + random.below(9) {
            let kind = [":", ":", ":", ":", "*", "F", "R", "G"][random.below(8)];
            let (length, pitch) = (1 + random.below(14), random.below(30) as i64 - 8);
            let space = if note == 0 { "" } else { " " };
            let _ = writeln!(text, "{kind} {beat} {length} {pitch} {space}la{note}");
            beat += length + random.below(3);
        }
        let _ = writeln!(text, "- {beat}");
        beat += if random.below(6) == 0 { 220 } else { 4 };
    }
    parse_song(&(text + "E\n"))
}

/// All points and decisions of a round, down to the last bit.
fn round(song: &Song, players: usize, seed: u64) -> (Vec<i64>, String) {
    let mut random = Random(seed);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(song, players, 44_100, 2_048, clock.clone(), LEVELS[0]);
    let levels: Vec<_> = (0..players).map(|p| LEVELS[p % 3]).collect();
    engine.set_player_difficulties(&levels);
    let voices = SongVoice::all(song);
    let range = playback_range(song, 200.0);
    let mut course = format!("{range:?} {:?}", engine.song_end_ms);
    let ms = |beat| beat_to_ms(beat, song.metadata.bpm, song.metadata.gap_ms as f64);
    let notes: Vec<_> = song
        .all_notes()
        .iter()
        .map(|n| (ms(n.start_beat), ms(n.end_beat()), n.pitch as f64))
        .collect();
    while clock.position_ms() < engine.song_end_ms + 1_000.0 {
        let now = clock.position_ms();
        let heard = now - engine.mic_delay_ms();
        let note = notes.iter().rfind(|n| n.0 <= heard && heard < n.1);
        for player in 0..players {
            let skill = 0.95 - 0.2 * player as f64;
            let luck = random.next();
            let sung = note.map(|n| n.2 + if luck < skill { 0.3 * luck } else { 4.4 });
            // Now and then a block is lost, or the voice breaks.
            if random.below(40) > 0 {
                engine.record_pitch(player, sung.filter(|_| random.below(25) > 0));
            }
        }
        for line in engine.update(&voices) {
            let result = line.result;
            let _ = write!(
                course,
                " {} {} {:?} {:?} {:?}",
                line.player, line.line, result.earned, result.points, result.bonus
            );
        }
        let (scores, possible) = (engine.live_scores(), engine.attainable_scores());
        let skip = engine.skip(&voices, now);
        let _ = write!(course, " {scores:?} {possible:?} {skip:?}");
        clock.advance_ms(engine.block_duration_ms());
    }
    let results = engine.results(&voices);
    for r in &results {
        let points = (r.note_points, r.golden_points, r.line_bonus);
        let counts = (r.hit_count, r.scored_count, r.longest_streak);
        let _ = write!(course, " {} {points:?} {counts:?}", r.score);
        for note in &r.note_results {
            let start = note.note.start_beat;
            let _ = write!(course, " {start:?} {:?} {}", note.coverage, note.complete);
        }
    }
    let _ = write!(course, " {:?}", engine.note_hits());
    (results.iter().map(|r| r.score).collect(), course)
}

#[test]
fn solo_rounds_earn_the_same_points_to_the_last_bit() {
    // FNV-1a, because the standard hasher may change with the compiler.
    let mut digest = 0xcbf2_9ce4_8422_2325_u64;
    let mut scores = Vec::new();
    for seed in 0..12 {
        let players = 1 + seed as usize % 4;
        let (own, course) = round(&chart(seed), players, seed + 100);
        for byte in course.bytes() {
            digest = (digest ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
        scores.push(own);
    }
    let expected: [&[i64]; 12] = [
        &[9649],
        &[9582, 8082],
        &[9625, 8289, 6454],
        &[9654, 8511, 6925, 5889],
        &[9546],
        &[9800, 7917],
        &[9788, 8302, 6891],
        &[9525, 8593, 6490, 6344],
        &[9726],
        &[9658, 8299],
        &[9729, 8765, 7212],
        &[9621, 8053, 7310, 6110],
    ];
    assert_eq!(scores, expected);
    assert_eq!(digest, 0x8f4c_3d7c_7950_de10, "{digest:#x}");
}
