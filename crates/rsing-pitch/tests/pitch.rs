//! YIN pitch-detection tests: synthetic tones, noise and silence, and the
//! values of a separate reference implementation
//! (`fixtures/golden/pitch_golden.json`).

use std::path::PathBuf;

use serde::Deserialize;

use rsing_pitch::{
    hz_to_pitch, pitch_to_cents, pitch_to_hz, pitch_to_note, yin_frequency, PitchDetector, C4_HZ,
    DEFAULT_FMAX, DEFAULT_FMIN, DEFAULT_SILENCE, DEFAULT_THRESHOLD,
};

fn sine(freq: f64, seconds: f64, sample_rate: u32) -> Vec<f32> {
    let n = (seconds * sample_rate as f64).round() as usize;
    (0..n)
        .map(|i| {
            (0.3 * (2.0 * std::f64::consts::PI * freq * i as f64 / sample_rate as f64).sin()) as f32
        })
        .collect()
}

#[test]
fn hz_pitch_roundtrip() {
    assert!((hz_to_pitch(C4_HZ)).abs() < 1e-12);
    assert!((hz_to_pitch(C4_HZ * 2.0) - 12.0).abs() < 1e-12);
    assert!((hz_to_pitch(440.0) - 9.0).abs() < 1e-9);
    assert!((pitch_to_hz(0.0) - C4_HZ).abs() < 1e-9);
    assert!((pitch_to_hz(12.0) - C4_HZ * 2.0).abs() < 1e-6);
    // Roundtrip.
    for pitch in [-12.0, -1.5, 0.0, 7.0, 19.25] {
        assert!(
            (hz_to_pitch(pitch_to_hz(pitch)) - pitch).abs() < 1e-9,
            "{pitch}"
        );
    }
}

#[test]
fn note_and_cents() {
    assert_eq!(pitch_to_note(0.0), "C4");
    assert_eq!(pitch_to_note(12.0), "C5");
    assert_eq!(pitch_to_note(-12.0), "C3");
    assert_eq!(pitch_to_note(hz_to_pitch(440.0)), "A4");
    assert!((pitch_to_cents(0.5) - 50.0).abs() < 1e-12);
    assert!((pitch_to_cents(-0.25) + 25.0).abs() < 1e-12);
}

#[test]
fn detects_known_sines() {
    let detector = PitchDetector::default();
    for freq in [220.0, 440.0, 880.0, 261.63, 523.25] {
        let block = sine(freq, 0.1, 44100);
        let pitch = detector.detect(&block).expect("voiced");
        let expected = hz_to_pitch(freq);
        assert!(
            (pitch - expected).abs() < 0.3,
            "freq {freq}: pitch {pitch} vs expected {expected}"
        );
    }
}

#[test]
fn silence_and_noise_are_unvoiced() {
    let detector = PitchDetector::default();
    assert_eq!(detector.detect(&[0.0; 2048]), None, "digital silence");
    // Very quiet signal below the RMS gate.
    let quiet: Vec<f32> = sine(440.0, 0.1, 44100)
        .into_iter()
        .map(|s| s * 0.01)
        .collect();
    assert_eq!(detector.detect(&quiet), None, "below silence threshold");
    // White-ish noise (aperiodic): deterministic pseudo-random.
    let mut state = 123456789u64;
    let noise: Vec<f32> = (0..2048)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / f64::from(u32::MAX) - 0.5) as f32
        })
        .collect();
    // Noise must either be unvoiced or wildly far from any sung note —
    // accept both but require no panic and a plausible value.
    if let Some(p) = detector.detect(&noise) {
        assert!(p.is_finite());
    }
}

/// Deterministic noise in -1..1.
fn noise(seed: u64, len: usize) -> Vec<f32> {
    let mut state = seed;
    (0..len)
        .map(|_| {
            state = state
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((state >> 33) as f64 / f64::from(1u32 << 30) - 1.0) as f32
        })
        .collect()
}

/// A voice-like tone with overtones.
fn voice(freq: f64, len: usize) -> Vec<f32> {
    (0..len)
        .map(|i| {
            let phase = 2.0 * std::f64::consts::PI * freq * i as f64 / 44100.0;
            (1..=8)
                .map(|k| (phase * k as f64 + k as f64).sin() / k as f64)
                .sum::<f64>() as f32
                * 0.1
        })
        .collect()
}

#[test]
fn a_noisy_voice_keeps_its_pitch() {
    let detector = PitchDetector::default();
    let mut strict_misses = 0;
    for (seed, freq) in [110.0, 155.6, 196.0, 261.6, 330.0, 440.0, 587.3]
        .into_iter()
        .enumerate()
    {
        let block: Vec<f32> = voice(freq, 2048)
            .iter()
            .zip(noise(seed as u64 + 1, 2048))
            .map(|(v, n)| v + n * 0.08)
            .collect();
        let strict = yin_frequency(
            &block,
            44100,
            DEFAULT_FMIN,
            DEFAULT_FMAX,
            DEFAULT_THRESHOLD,
            DEFAULT_SILENCE,
        );
        strict_misses += usize::from(strict.is_none());
        let pitch = detector.detect(&block).expect("a clear voice is heard");
        assert!(
            (pitch - hz_to_pitch(freq)).abs() < 0.5,
            "{freq} Hz was heard as {pitch}"
        );
    }
    assert!(strict_misses > 0, "the second gate is not exercised");
}

#[test]
fn plain_noise_is_never_a_voice() {
    let detector = PitchDetector::default();
    for seed in 1..=50 {
        assert_eq!(detector.detect(&noise(seed, 2048)), None, "seed {seed}");
    }
}

#[test]
fn defaults_use_the_public_constants() {
    let d = PitchDetector::default();
    assert_eq!(d.sample_rate, 44100);
    assert_eq!(d.threshold, DEFAULT_THRESHOLD);
    assert_eq!(d.silence_threshold, DEFAULT_SILENCE);
    assert_eq!(d.fmin, DEFAULT_FMIN);
    assert_eq!(d.fmax, DEFAULT_FMAX);
}

// ------------------------------------------------------- golden values

#[derive(Deserialize)]
struct PitchGolden {
    sample_rate: u32,
    #[allow(dead_code)]
    defaults: Defaults,
    cases: Vec<Case>,
}

#[derive(Deserialize)]
struct Defaults {}

#[derive(Deserialize)]
struct Case {
    #[allow(dead_code)]
    name: String,
    samples: Vec<f32>,
    expected_freq: Option<f64>,
    #[allow(dead_code)]
    expected_pitch: Option<f64>,
    #[allow(dead_code)]
    detector_pitch: Option<f64>,
}

#[test]
fn golden_frequencies_are_reproduced() {
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/golden/pitch_golden.json");
    let golden: PitchGolden =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();

    for case in &golden.cases {
        let freq = yin_frequency(
            &case.samples,
            golden.sample_rate,
            DEFAULT_FMIN,
            DEFAULT_FMAX,
            DEFAULT_THRESHOLD,
            DEFAULT_SILENCE,
        );
        // The golden values come from pairwise summation, the detector sums
        // sequentially: allow a tiny relative tolerance on the frequency.
        match (freq, case.expected_freq) {
            (None, None) => {}
            (Some(a), Some(b)) => {
                let rel = (a - b).abs() / b.abs();
                assert!(rel < 1e-6, "case {}: {a} vs {b}", case.name);
            }
            (a, b) => panic!("case {}: voiced mismatch {a:?} vs {b:?}", case.name),
        }
    }
}

#[test]
fn levels_are_decibels_below_full_scale() {
    use rsing_pitch::{db_to_rms, level_db, LEVEL_FLOOR_DB};
    assert!((level_db(&[1.0, -1.0]) - 0.0).abs() < 1e-9);
    assert!((level_db(&[0.01, -0.01]) + 40.0).abs() < 1e-6);
    assert_eq!(level_db(&[0.0; 8]), LEVEL_FLOOR_DB);
    assert_eq!(level_db(&[]), LEVEL_FLOOR_DB);
    // The default gate of the settings is the detector's default.
    let default = rsing_pitch::PitchDetector::default().silence_threshold;
    assert!((db_to_rms(-40.0) - default).abs() < 1e-12);
}

/// A voice below the usual range was silence once, although the lowest men sing there.
#[test]
fn the_lowest_voices_are_heard() {
    let detector = PitchDetector::default();
    for tenth in 0..60 {
        // From B1 at 62 Hz up to E2, in steps of a tenth of a semitone.
        let pitch = -24.9 + tenth as f64 / 10.0;
        let hz = pitch_to_hz(pitch);
        let block: Vec<f32> = (0..2048)
            .map(|i| {
                let phase = i as f64 / 44_100.0 * hz * std::f64::consts::TAU;
                let voice: f64 = (1..9).map(|h| (phase * h as f64).sin() / h as f64).sum();
                (0.1 * voice) as f32
            })
            .collect();
        let heard = detector.detect(&block).expect("voiced");
        assert!((heard - pitch).abs() < 0.3, "{pitch} is heard as {heard}");
    }
}
