//! Synthetic singers with a known delay error. Nothing here replaces a check
//! with real microphones; it shows that clear evidence is read correctly and
//! that unclear evidence stays without a suggestion.

use rsing_format::{beat_to_ms, parse_song, Song};
use rsing_scoring::delay_fit::{fit_delay, Singer};
use rsing_scoring::{Difficulty, PitchSample, ScoringEngine};

const BLOCK_MS: f64 = 2048.0 / 44.1;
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
    /// Roughly normal, with this standard deviation.
    fn around(&mut self, deviation: f64) -> f64 {
        ((0..12).map(|_| self.next()).sum::<f64>() - 6.0) * deviation
    }
}

/// A melody in 125 ms beats: steps and jumps, short and long notes, breaths.
fn melody(lines: usize, random: &mut Random) -> Song {
    let mut text = String::from("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#GAP:2000\n");
    let (mut beat, mut pitch) = (0, 0.0);
    for _ in 0..lines {
        for _ in 0..6 {
            let length = 2 + (random.next() * 5.0) as i64;
            text += &format!(": {beat} {length} {pitch} la\n");
            beat += length + i64::from(random.next() < 0.2);
            pitch = (pitch + (random.next() * 9.0).floor() - 4.0).clamp(-9.0, 9.0);
        }
        text += &format!("- {beat}\n");
        beat += 6;
    }
    parse_song(&(text + "E\n"))
}

struct Voice {
    /// What the microphone delay is off by: positive arrives late.
    delay_error: f64,
    /// The singer's own timing, always and per note.
    late: f64,
    loose: f64,
    /// Semitones off, per note and all the time.
    off: f64,
    vibrato: f64,
    dropout: f64,
}
const GOOD: Voice = Voice {
    delay_error: 0.0,
    late: 0.0,
    loose: 25.0,
    off: 0.4,
    vibrato: 0.3,
    dropout: 0.08,
};

/// Samples as the game records them: stamped at the end of a block, a bit
/// irregularly because blocks are read once per frame.
fn sing(song: &Song, voice: &Voice, random: &mut Random) -> Vec<PitchSample> {
    let ms = |beat| beat_to_ms(beat, song.metadata.bpm, song.metadata.gap_ms as f64);
    let notes: Vec<_> = song
        .all_notes()
        .iter()
        .map(|n| {
            let shift = voice.late + random.around(voice.loose);
            (
                ms(n.start_beat) + shift,
                ms(n.end_beat()) + shift,
                n.pitch as f64 + random.around(voice.off),
            )
        })
        .collect();
    let end = notes.last().unwrap().1 + 1000.0;
    (0..(end / BLOCK_MS) as usize)
        .map(|block| {
            let heard = block as f64 * BLOCK_MS;
            let note = notes.iter().rfind(|n| n.0 <= heard && heard < n.1);
            let dropped = random.next() < voice.dropout;
            PitchSample {
                time_ms: heard + BLOCK_MS / 2.0 + voice.delay_error + random.next() * 16.0,
                pitch: note
                    .filter(|_| !dropped)
                    .map(|n| n.2 + random.around(voice.vibrato)),
            }
        })
        .collect()
}

fn fit(song: &Song, samples: &[PitchSample], difficulty: Difficulty) -> Option<i64> {
    let singer = Singer {
        song,
        samples,
        difficulty,
        behind_ms: BLOCK_MS / 2.0,
    };
    fit_delay(&[singer])
}

fn score(song: &Song, samples: &[PitchSample], difficulty: Difficulty, change: i64) -> i64 {
    let mut engine = ScoringEngine::new(song, difficulty);
    engine.set_capture_interval(BLOCK_MS);
    for sample in samples {
        engine.process_sample(PitchSample {
            time_ms: sample.time_ms - change as f64,
            ..*sample
        });
    }
    engine.live_score()
}

#[test]
fn a_known_delay_error_is_found_and_the_correction_earns_points() {
    let mut random = Random(1);
    let mut found = 0;
    let mut tried = 0;
    for round in 0..60 {
        let song = melody(25, &mut random);
        let difficulty = LEVELS[round % 3];
        for error in [-200, -140, -90, 90, 140, 200, 260] {
            let voice = Voice {
                delay_error: error as f64,
                ..GOOD
            };
            let samples = sing(&song, &voice, &mut random);
            tried += 1;
            let Some(change) = fit(&song, &samples, difficulty) else {
                continue;
            };
            found += 1;
            assert!(
                (change - error).abs() <= 30,
                "{difficulty:?}: {change} instead of {error}"
            );
            let before = score(&song, &samples, difficulty, 0);
            let after = score(&song, &samples, difficulty, change);
            assert!(after > before, "{before} -> {after}");
        }
    }
    println!("{found} of {tried}");
    assert!(found * 10 >= tried * 8, "{found} of {tried}");
}

#[test]
fn a_fitting_delay_is_left_alone() {
    let mut random = Random(2);
    for round in 0..200 {
        let song = melody(20, &mut random);
        let voice = Voice {
            // One step of the setting, or a singer who drags a little.
            delay_error: [0.0, 10.0, -10.0, 0.0][round % 4],
            late: [0.0, 10.0, 0.0, 20.0][round % 4],
            loose: 40.0,
            off: 0.8,
            ..GOOD
        };
        let samples = sing(&song, &voice, &mut random);
        assert_eq!(fit(&song, &samples, LEVELS[round % 3]), None);
    }
}

#[test]
fn unclear_singing_gives_no_suggestion() {
    let mut random = Random(3);
    for round in 0..200 {
        let song = melody(20, &mut random);
        let difficulty = LEVELS[round % 3];
        let late = Voice {
            delay_error: 150.0,
            ..GOOD
        };
        let right = sing(&song, &late, &mut random);
        // Any tone but the right one.
        let mut wild = right.clone();
        for sample in &mut wild {
            sample.pitch = sample.pitch.map(|_| random.next() * 24.0 - 12.0);
        }
        assert_eq!(fit(&song, &wild, difficulty), None);
        // Always the same tone.
        let mut drone = right.clone();
        for sample in &mut drone {
            sample.pitch = sample.pitch.map(|_| 2.0 + random.around(0.3));
        }
        assert_eq!(fit(&song, &drone, difficulty), None);
        // Far too little, and nothing at all.
        assert_eq!(fit(&song, &right[..180], difficulty), None);
        assert_eq!(fit(&song, &[], difficulty), None);
    }
    assert_eq!(fit_delay(&[]), None);
}

#[test]
fn a_melody_on_one_tone_or_without_tones_proves_nothing() {
    let mut random = Random(4);
    let mut flat = String::from("#BPM:120\n#GAP:2000\n");
    let mut rap = flat.clone();
    for note in 0..200 {
        flat += &format!(": {} 4 5 la\n", note * 4);
        rap += &format!("R {} 4 0 la\n", note * 4);
    }
    for text in [flat, rap] {
        let song = parse_song(&(text + "E\n"));
        let voice = Voice {
            delay_error: 150.0,
            ..GOOD
        };
        let samples = sing(&song, &voice, &mut random);
        assert_eq!(fit(&song, &samples, Difficulty::Easy), None);
    }
}

#[test]
fn several_singers_have_to_agree() {
    let mut random = Random(5);
    let song = melody(30, &mut random);
    let mut voice = |delay_error| {
        sing(
            &song,
            &Voice {
                delay_error,
                ..GOOD
            },
            &mut random,
        )
    };
    let (a, b, early) = (voice(150.0), voice(130.0), voice(-20.0));
    let short = b[..100].to_vec();
    let mut talker = b.clone();
    for (i, sample) in talker.iter_mut().enumerate() {
        sample.pitch = sample.pitch.map(|_| (i * 7 % 12) as f64);
    }
    let fit = |singers: &[&Vec<PitchSample>]| {
        let singers: Vec<_> = singers
            .iter()
            .map(|samples| Singer {
                song: &song,
                samples,
                difficulty: Difficulty::Medium,
                behind_ms: BLOCK_MS / 2.0,
            })
            .collect();
        fit_delay(&singers)
    };
    let change = fit(&[&a, &b]).unwrap();
    assert!((130..=150).contains(&change), "{change}");
    assert_eq!(fit(&[&a, &early]), None);
    // Whoever hardly sang or did not hit the melody has no say.
    assert!(fit(&[&a, &short]).is_some());
    assert!(fit(&[&a, &talker]).is_some());
}

#[test]
fn everybody_in_a_duet_is_measured_on_the_own_voice() {
    let mut random = Random(7);
    let (one, two) = (melody(30, &mut random), melody(30, &mut random));
    let late = Voice {
        delay_error: 150.0,
        ..GOOD
    };
    let sung = [&one, &two].map(|song| sing(song, &late, &mut random));
    let fit = |songs: [&Song; 2]| {
        let singer = |player: usize| Singer {
            song: songs[player],
            samples: &sung[player],
            difficulty: Difficulty::Medium,
            behind_ms: BLOCK_MS / 2.0,
        };
        fit_delay(&[singer(0), singer(1)])
    };
    let change = fit([&one, &two]).expect("both sang clearly");
    assert!((130..=170).contains(&change), "{change}");
    // On the melody of the partner it proves nothing.
    assert_eq!(fit([&two, &one]), None);
}

/// The same singers on real melodies. Prints counts only.
#[test]
#[ignore = "needs RSING_TEST_SONGS=<library>"]
fn real_melodies_keep_the_same_promises() {
    fn charts(dir: &std::path::Path, found: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                charts(&path, found);
            } else if path.extension().is_some_and(|e| e == "txt") {
                found.push(path);
            }
        }
    }
    let root = std::env::var_os("RSING_TEST_SONGS").expect("RSING_TEST_SONGS");
    let mut paths = Vec::new();
    charts(root.as_ref(), &mut paths);
    paths.sort();
    let mut random = Random(6);
    let (mut songs, mut small, mut wrong) = (0, 0, 0);
    let (mut tried, mut found, mut far) = (0, 0, 0);
    let mut slow = std::time::Duration::ZERO;
    for path in paths {
        let Some(text) = rsing_format::read_song_file(&path).ok() else {
            continue;
        };
        let song = parse_song(&text);
        if song.is_duet() || !rsing_format::validate(&song).is_empty() {
            continue;
        }
        let difficulty = LEVELS[songs % 3];
        songs += 1;
        let sloppy = Voice {
            late: (random.next() - 0.3) * 50.0,
            loose: 40.0,
            off: 0.8,
            ..GOOD
        };
        let samples = sing(&song, &sloppy, &mut random);
        // A singer who drags cannot be told from a late microphone, so a small
        // correction is right for him; anything else is made up.
        if let Some(change) = fit(&song, &samples, difficulty) {
            small += 1;
            wrong += usize::from((change as f64 - sloppy.late).abs() > 30.0);
        }
        for error in [-150, 100, 200] {
            let voice = Voice {
                delay_error: error as f64,
                loose: 30.0,
                off: 0.5,
                ..GOOD
            };
            let samples = sing(&song, &voice, &mut random);
            tried += 1;
            let started = std::time::Instant::now();
            let change = fit(&song, &samples, difficulty);
            slow = slow.max(started.elapsed());
            if let Some(change) = change {
                found += 1;
                far += usize::from((change - error).abs() > 40);
            }
        }
    }
    println!("{songs} songs: {small} hints without a delay error, {wrong} of them wrong");
    println!("{found} of {tried} errors found, {far} off by more than 40 ms; at most {slow:?}");
    assert!(songs > 0);
    assert_eq!((wrong, far), (0, 0));
}
