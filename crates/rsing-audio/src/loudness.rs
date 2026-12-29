//! Even loudness for all songs.
//!
//! Songs come from many sources, and a quiet one next to a loud one sends
//! somebody to the volume knob. Integrated loudness is measured once per song
//! as ITU-R BS.1770 describes it, and the samples are scaled before anything
//! plays them. The gain therefore never changes during a song, and previews,
//! results and medleys cannot differ from the song itself.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::SystemTime;

use crate::decode::{decode_audio_limited, DecodedAudio};

/// Loudness that every song is brought to, in LUFS.
pub(crate) const TARGET_LUFS: f64 = -16.0;
/// Extreme songs keep some of their character, and noise is not blown up.
const GAIN_DB: std::ops::RangeInclusive<f64> = -12.0..=6.0;
/// The loudest sample may reach this level (dB below full scale).
const PEAK_DB: f64 = -1.0;

/// Blocks quieter than this never count.
const ABSOLUTE_GATE_LUFS: f64 = -70.0;
/// Blocks this much quieter than the song so far do not count either.
const RELATIVE_GATE_LU: f64 = -10.0;
/// A block lasts 400 ms, and a new one starts every 100 ms.
const STEPS_PER_SECOND: u32 = 10;
const STEPS_PER_BLOCK: usize = 4;

/// Songs whose gain is remembered; previews and collage load many repeatedly.
const REMEMBERED: usize = 256;

/// Integrated loudness and sample peak of a song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loudness {
    /// `None` for silence and for sounds shorter than one block.
    pub lufs: Option<f64>,
    pub peak: f32,
}

impl Loudness {
    pub fn measure(audio: &DecodedAudio) -> Self {
        let peak = peak(&audio.samples);
        let steps = weighted_steps(audio);
        let blocks: Vec<f64> = steps
            .windows(STEPS_PER_BLOCK)
            .map(|steps| steps.iter().sum::<f64>() / STEPS_PER_BLOCK as f64)
            .collect();
        let lufs = gated_mean(&blocks, power(ABSOLUTE_GATE_LUFS))
            .and_then(|mean| {
                let relative = power(lufs(mean) + RELATIVE_GATE_LU);
                gated_mean(&blocks, relative.max(power(ABSOLUTE_GATE_LUFS)))
            })
            .map(lufs);
        Self { lufs, peak }
    }

    /// Factor that brings the song to the common loudness without clipping.
    pub fn gain(&self) -> f32 {
        let Some(lufs) = self.lufs else { return 1.0 };
        let wanted = (TARGET_LUFS - lufs).clamp(*GAIN_DB.start(), *GAIN_DB.end());
        self.amplify(wanted, PEAK_DB)
    }

    /// Factor for exactly this loudness, as long as the loudest sample stays
    /// below `peak_db`.
    pub(crate) fn gain_to(&self, target_lufs: f64, peak_db: f64) -> f32 {
        self.lufs
            .map_or(1.0, |lufs| self.amplify(target_lufs - lufs, peak_db))
    }

    fn amplify(&self, wanted_db: f64, peak_db: f64) -> f32 {
        let headroom = peak_db - 20.0 * (self.peak.max(1e-6) as f64).log10();
        10f64.powf(wanted_db.min(headroom) / 20.0) as f32
    }
}

/// Eight lanes, because a plain fold over floats is not vectorized.
fn peak(samples: &[f32]) -> f32 {
    let lanes = samples.chunks_exact(8);
    let rest = lanes.remainder().iter().fold(0.0f32, |m, s| m.max(s.abs()));
    lanes
        .fold([0.0f32; 8], |peak, s| {
            std::array::from_fn(|i| peak[i].max(s[i].abs()))
        })
        .into_iter()
        .fold(rest, f32::max)
}

fn lufs(power: f64) -> f64 {
    -0.691 + 10.0 * power.log10()
}

fn power(lufs: f64) -> f64 {
    10f64.powf((lufs + 0.691) / 10.0)
}

fn gated_mean(blocks: &[f64], gate: f64) -> Option<f64> {
    let (count, sum) = blocks
        .iter()
        .filter(|block| **block > gate)
        .fold((0u32, 0.0), |(count, sum), block| (count + 1, sum + block));
    (count > 0).then(|| sum / count as f64)
}

/// Mean K-weighted power of both loudspeakers together, for every 100 ms.
fn weighted_steps(audio: &DecodedAudio) -> Vec<f64> {
    let channels = audio.channels;
    if channels == 0 {
        return Vec::new();
    }
    // One channel plays on both loudspeakers; of more than two, a stereo output
    // plays the first two.
    let right = channels.min(2) - 1;
    let step = (audio.sample_rate / STEPS_PER_SECOND).max(1) as usize;
    let (mut shelf, mut high_pass) = k_weighting(audio.sample_rate as f64);
    audio
        .samples
        .chunks_exact(step * channels)
        .map(|frames| {
            // Copies stay in registers during the loop; this halves the time.
            let (mut first, mut second) = (shelf, high_pass);
            let mut sum = [0.0; 2];
            for frame in frames.chunks_exact(channels) {
                let y = second.run(first.run([frame[0] as f64, frame[right] as f64]));
                sum[0] += y[0] * y[0];
                sum[1] += y[1] * y[1];
            }
            (shelf, high_pass) = (first.flushed(), second.flushed());
            (sum[0] + sum[1]) / step as f64
        })
        .collect()
}

/// Second-order filter for two channels (transposed direct form II).
#[derive(Clone, Copy)]
struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    state: [[f64; 2]; 2],
}

impl Biquad {
    #[inline(always)]
    fn run(&mut self, x: [f64; 2]) -> [f64; 2] {
        let ([b0, b1, b2], [a1, a2]) = (self.b, self.a);
        std::array::from_fn(|c| {
            let y = b0 * x[c] + self.state[0][c];
            // In this order the next sample waits for one product only.
            self.state[0][c] = (b1 * x[c] + self.state[1][c]) - a1 * y;
            self.state[1][c] = b2 * x[c] - a2 * y;
            y
        })
    }

    /// Digital silence would leave tiny numbers that some processors handle
    /// very slowly.
    fn flushed(mut self) -> Self {
        for value in self.state.as_flattened_mut() {
            if value.abs() < 1e-20 {
                *value = 0.0;
            }
        }
        self
    }
}

/// The two filters of BS.1770 for any sample rate: a shelf for the effect of
/// the head, and a high pass because low tones sound quieter.
fn k_weighting(sample_rate: f64) -> (Biquad, Biquad) {
    let angle = |hz: f64| (std::f64::consts::PI * hz / sample_rate).tan();

    let (k, q) = (angle(1681.974450955533), 0.7071752369554196);
    let high = 10f64.powf(3.999843853973347 / 20.0);
    let middle = high.powf(0.4996667741545416);
    let norm = 1.0 + k / q + k * k;
    let shelf = Biquad {
        b: [
            (high + middle * k / q + k * k) / norm,
            2.0 * (k * k - high) / norm,
            (high - middle * k / q + k * k) / norm,
        ],
        a: [2.0 * (k * k - 1.0) / norm, (1.0 - k / q + k * k) / norm],
        state: [[0.0; 2]; 2],
    };

    let (k, q) = (angle(38.13547087602444), 0.5003270373238773);
    let norm = 1.0 + k / q + k * k;
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [2.0 * (k * k - 1.0) / norm, (1.0 - k / q + k * k) / norm],
        state: [[0.0; 2]; 2],
    };
    (shelf, high_pass)
}

/// Gains of recently loaded files; a changed file is measured again.
static GAINS: Mutex<VecDeque<(PathBuf, SystemTime, f32)>> = Mutex::new(VecDeque::new());

/// Many workers load songs, and none of them knows the settings.
static MATCHING: AtomicBool = AtomicBool::new(true);

/// Give companion files the gain already measured on the full recording.
pub fn song_gain(path: &Path) -> f32 {
    if !MATCHING.load(Ordering::Relaxed) {
        return 1.0;
    }
    GAINS
        .lock()
        .expect("song gains")
        .iter()
        .find(|(p, _, _)| p == path)
        .map_or(1.0, |x| x.2)
}

/// Bring songs that are loaded from now on to a similar loudness, or leave them
/// as loud as their files are.
pub fn match_loudness(on: bool) {
    MATCHING.store(on, Ordering::Relaxed);
}

/// Decode a song for playback, at the loudness that all songs share.
pub fn decode_song(path: impl AsRef<Path>) -> Result<DecodedAudio, String> {
    decode_song_limited(path, usize::MAX)
}

/// [`decode_song`] with a hard PCM byte budget.
pub fn decode_song_limited(
    path: impl AsRef<Path>,
    max_bytes: usize,
) -> Result<DecodedAudio, String> {
    let path = path.as_ref();
    if !MATCHING.load(Ordering::Relaxed) {
        return decode_audio_limited(path, max_bytes);
    }
    let modified = std::fs::metadata(path).and_then(|m| m.modified()).ok();
    let mut audio = decode_audio_limited(path, max_bytes)?;
    let known = modified.and_then(|time| {
        let gains = GAINS.lock().expect("song gains");
        let found = gains.iter().find(|(p, t, _)| p == path && *t == time);
        found.map(|(_, _, gain)| *gain)
    });
    let gain = known.unwrap_or_else(|| {
        let gain = Loudness::measure(&audio).gain();
        if let Some(time) = modified {
            let mut gains = GAINS.lock().expect("song gains");
            gains.retain(|(p, _, _)| p != path);
            gains.truncate(REMEMBERED - 1);
            gains.push_front((path.to_path_buf(), time, gain));
        }
        gain
    });
    for sample in &mut audio.samples {
        *sample *= gain;
    }
    Ok(audio)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Consecutive 1 kHz stereo tones of the given level (dBFS) and length (s).
    fn tones(parts: &[(f64, f64)], sample_rate: u32, channels: usize) -> DecodedAudio {
        let mut samples = Vec::new();
        for (level, seconds) in parts {
            let amplitude = 10f64.powf(level / 20.0);
            for i in 0..(seconds * sample_rate as f64) as usize {
                let phase = std::f64::consts::TAU * 1000.0 * i as f64 / sample_rate as f64;
                let sample = (amplitude * phase.sin()) as f32;
                samples.extend(std::iter::repeat_n(sample, channels));
            }
        }
        DecodedAudio {
            samples,
            channels,
            sample_rate,
        }
    }

    fn assert_lufs(audio: &DecodedAudio, expected: f64) {
        let measured = Loudness::measure(audio).lufs.expect("audible");
        assert!((measured - expected).abs() < 0.1, "{measured} {expected}");
    }

    /// The signals and results of EBU Tech 3341, with shorter tones.
    #[test]
    fn reference_signals_measure_as_the_standard_says() {
        for rate in [44_100, 48_000, 22_050] {
            assert_lufs(&tones(&[(-23.0, 5.0)], rate, 2), -23.0);
            assert_lufs(&tones(&[(-33.0, 5.0)], rate, 2), -33.0);
        }
        let quiet_ends = [(-36.0, 5.0), (-23.0, 30.0), (-36.0, 5.0)];
        assert_lufs(&tones(&quiet_ends, 48_000, 2), -23.0);
        let silent_ends = [
            (-72.0, 5.0),
            (-36.0, 5.0),
            (-23.0, 30.0),
            (-36.0, 5.0),
            (-72.0, 5.0),
        ];
        assert_lufs(&tones(&silent_ends, 48_000, 2), -23.0);
        let varying = [(-26.0, 20.0), (-20.0, 20.1), (-26.0, 20.0)];
        assert_lufs(&tones(&varying, 48_000, 2), -23.0);
    }

    #[test]
    fn filters_weigh_low_and_high_tones_like_the_standard() {
        let level = |hz: f64| {
            let samples = (0..48_000 * 3)
                .map(|i| (std::f64::consts::TAU * hz * i as f64 / 48_000.0).sin() as f32 * 0.1)
                .flat_map(|s| [s, s])
                .collect();
            let audio = DecodedAudio {
                samples,
                channels: 2,
                sample_rate: 48_000,
            };
            Loudness::measure(&audio).lufs.unwrap()
        };
        let reference = level(1_000.0);
        // Response of the published 48 kHz coefficients relative to 1 kHz.
        for (hz, db) in [(38.0, -6.7), (100.0, -1.8), (4_000.0, 3.3), (10_000.0, 3.3)] {
            let relative = level(hz) - reference;
            assert!((relative - db).abs() < 0.3, "{hz} Hz: {relative} dB");
        }
    }

    #[test]
    fn mono_and_surround_count_as_what_the_loudspeakers_play() {
        assert_lufs(&tones(&[(-23.0, 5.0)], 48_000, 1), -23.0);
        assert_lufs(&tones(&[(-23.0, 5.0)], 48_000, 6), -23.0);
        // The same tone from one loudspeaker only is 3 dB quieter.
        let mut left = tones(&[(-23.0, 5.0)], 48_000, 2);
        left.samples
            .iter_mut()
            .skip(1)
            .step_by(2)
            .for_each(|s| *s = 0.0);
        assert_lufs(&left, -26.0);
    }

    #[test]
    fn the_gain_is_limited_and_never_clips() {
        let gain_db = |lufs, peak: f32| {
            let lufs = Some(lufs);
            20.0 * (Loudness { lufs, peak }.gain() as f64).log10()
        };
        let near = |a: f64, b: f64| assert!((a - b).abs() < 0.01, "{a} {b}");
        near(gain_db(-16.0, 0.5), 0.0);
        near(gain_db(-8.0, 1.0), -8.0);
        near(gain_db(-1.0, 1.0), -12.0);
        near(gain_db(-20.0, 0.3), 4.0);
        near(gain_db(-40.0, 0.01), 6.0);
        // A quiet song with one loud hit is raised only up to that hit.
        near(gain_db(-20.0, 0.794_328), 1.0);
        // Decoded MP3 may exceed full scale.
        near(gain_db(-16.0, 1.2), -1.0 - 1.583_6);
        for audio in [
            tones(&[(-23.0, 0.2)], 48_000, 2),
            tones(&[(-200.0, 5.0)], 48_000, 2),
            DecodedAudio::silent(2, 48_000),
            DecodedAudio::silent(0, 0),
        ] {
            assert_eq!(Loudness::measure(&audio).gain(), 1.0);
        }
    }

    #[test]
    fn songs_are_scaled_when_they_are_loaded_and_measured_again_after_a_change() {
        let path = std::env::temp_dir().join(format!("rsing-loud-{}.wav", std::process::id()));
        let write = |level: f64, seconds: f64| {
            let audio = tones(&[(level, seconds)], 8_000, 1);
            let data: Vec<u8> = audio
                .samples
                .iter()
                .flat_map(|s| ((s * 32_767.0) as i16).to_le_bytes())
                .collect();
            let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
            wav[4..8].copy_from_slice(&(36 + data.len() as u32).to_le_bytes());
            wav.extend(8_000u32.to_le_bytes());
            wav.extend(16_000u32.to_le_bytes());
            wav.extend(*b"\x02\0\x10\0data");
            wav.extend((data.len() as u32).to_le_bytes());
            wav.extend(data);
            std::fs::write(&path, wav).unwrap();
        };
        let peak = || Loudness::measure(&decode_song(&path).unwrap()).peak;
        let quiet = 10f32.powf(-16.0 / 20.0);
        write(-20.0, 2.0);
        assert!((peak() - quiet).abs() < 0.005, "{}", peak());
        assert!((peak() - quiet).abs() < 0.005, "remembered");
        write(-6.0, 2.0);
        let later = SystemTime::now() + std::time::Duration::from_secs(5);
        let file = std::fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(later).unwrap();
        assert!((peak() - quiet).abs() < 0.005, "{}", peak());
        assert_eq!(decode_song(&path).unwrap().frames(), 16_000);
        assert!(decode_song_limited(&path, 1_000).is_err());
        // Nobody else loads songs in the tests of this crate.
        match_loudness(false);
        let own = peak();
        match_loudness(true);
        assert!((own - 10f32.powf(-6.0 / 20.0)).abs() < 0.005, "{own}");
        assert!((peak() - quiet).abs() < 0.005, "again");
        std::fs::remove_file(&path).unwrap();
    }

    /// `cargo test --release -p rsing-audio -- --ignored loudness_cost --nocapture`
    #[test]
    #[ignore = "measures time; meaningful in release builds only"]
    fn loudness_cost_of_a_four_minute_song() {
        let mut noise = 1u32;
        let samples = (0..48_000 * 240 * 2)
            .map(|_| {
                noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                noise as i32 as f32 / i32::MAX as f32 * 0.3
            })
            .collect();
        let audio = DecodedAudio {
            samples,
            channels: 2,
            sample_rate: 48_000,
        };
        let best = (0..5)
            .map(|_| {
                let started = std::time::Instant::now();
                std::hint::black_box(Loudness::measure(&audio));
                started.elapsed()
            })
            .min()
            .unwrap();
        println!("loudness of 4 minutes: {best:?}");
        assert!(best < std::time::Duration::from_millis(60), "{best:?}");
    }
}
