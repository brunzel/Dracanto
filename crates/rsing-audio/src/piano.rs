//! A grand piano for the notes of the editor: recordings of the Salamander
//! Grand Piano by Alexander Holm, CC BY 3.0. `piano.flac` has every third key
//! from A1 to A6, each for five seconds, in tune and equally loud. The keys
//! between them are played a little faster or slower.

use std::sync::OnceLock;

const RECORDING: &[u8] = include_bytes!("../assets/piano.flac");
const SAMPLE_RATE: u32 = 32_000;
/// Frames of one key.
const KEY: usize = 5 * SAMPLE_RATE as usize;
/// The first recorded key, how far it is to the next one, and their number.
const LOWEST: f64 = 33.0;
const STEP: f64 = 3.0;
const KEYS: usize = 21;
/// Loudest sounds of two notes together may bend, see [`bounded`].
const GAIN: f64 = 1.3;

/// After the key is let go, a damper stops the string within this time.
pub const DAMPER_MS: f64 = 110.0;

static KEYBOARD: OnceLock<Vec<f32>> = OnceLock::new();

/// Decode the recordings before they are needed. Nobody waits for it.
pub fn prepare_piano() {
    if KEYBOARD.get().is_none() {
        std::thread::spawn(decode);
    }
}

pub(crate) fn decode() {
    KEYBOARD.get_or_init(|| {
        // Without them the editor keeps its other tone.
        let audio = crate::decode::decode_built_in(RECORDING, "flac").ok();
        let audio = audio.filter(|audio| audio.samples.len() == KEY * KEYS);
        audio.map(|audio| audio.samples).unwrap_or_default()
    });
}

/// One key that is struck.
#[derive(Clone, Copy)]
pub struct Key {
    recording: &'static [f32],
    /// How much faster than recorded.
    speed: f64,
}

impl Key {
    /// `None` until they are decoded, see [`prepare_piano`].
    pub fn new(midi: f64) -> Option<Self> {
        let keyboard = KEYBOARD.get()?;
        let index = ((midi - LOWEST) / STEP)
            .round()
            .clamp(0.0, KEYS as f64 - 1.0);
        let start = index as usize * KEY;
        Some(Self {
            recording: keyboard.get(start..start + KEY)?,
            speed: 2f64.powf((midi - LOWEST - index * STEP) / 12.0),
        })
    }

    pub fn sample(&self, since_ms: f64) -> f64 {
        let place = since_ms * self.speed * f64::from(SAMPLE_RATE) / 1000.0;
        if place < 0.0 {
            return 0.0;
        }
        let (frame, way) = (place as usize, place.fract());
        let at = |i: Option<usize>| {
            let sample = i.and_then(|i| self.recording.get(i));
            sample.map_or(0.0, |sample| f64::from(*sample))
        };
        // A curve through four samples: straight lines would sound dull.
        let [a, b, c, d] = [
            at(frame.checked_sub(1)),
            at(Some(frame)),
            at(Some(frame + 1)),
            at(Some(frame + 2)),
        ];
        let bend = 2.0 * a - 5.0 * b + 4.0 * c - d + way * (3.0 * (b - c) + d - a);
        GAIN * (b + 0.5 * way * (c - a + way * bend))
    }
}

/// How much is left `ms` after the key was let go.
pub fn damped(ms: f64) -> f64 {
    if ms <= 0.0 {
        return 1.0;
    }
    (-ms / 40.0).exp() * crate::effects::swell((DAMPER_MS - ms) / 30.0)
}

/// Up to 1. What is louder, because two notes overlap, bends towards it.
pub fn bounded(sample: f64) -> f64 {
    const KNEE: f64 = 0.8;
    let over = sample.abs() - KNEE;
    if over <= 0.0 {
        return sample;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * (over / room).tanh()).copysign(sample)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn heard(midi: f64, from_ms: f64, ms: f64) -> Vec<f64> {
        decode();
        let key = Key::new(midi).unwrap();
        let frames = (ms * 48.0) as usize;
        (0..frames)
            .map(|i| key.sample(from_ms + i as f64 / 48.0))
            .collect()
    }

    fn loudness(samples: &[f64]) -> f64 {
        (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn every_key_is_about_as_loud_as_the_others_and_begins_at_once() {
        for midi in (28..=100).map(f64::from) {
            let loud = loudness(&heard(midi, 0.0, 400.0));
            assert!((0.18..0.32).contains(&loud), "{midi}: {loud}");
            assert!(heard(midi, 0.0, 1.0)[0].abs() < 0.01, "{midi} clicks");
            // The clicks of the editor and its cursor show the same moment.
            let first = loudness(&heard(midi, 0.0, 20.0));
            assert!(first > 0.05, "{midi} comes late: {first}");
        }
    }

    #[test]
    fn a_key_dies_away_and_is_silent_after_its_recording() {
        for midi in [40.0, 60.0, 80.0] {
            let left = loudness(&heard(midi, 1_500.0, 300.0)) / loudness(&heard(midi, 5.0, 300.0));
            assert!((0.02..0.8).contains(&left), "{midi}: {left}");
        }
        assert!(heard(60.0, 6_000.0, 10.0).iter().all(|s| *s == 0.0));
        assert_eq!(Key::new(60.0).unwrap().sample(-1.0), 0.0);
    }

    #[test]
    fn every_key_has_the_pitch_of_its_note() {
        // How much of a frequency is in the sound. The lowest strings hardly
        // sound at their own one, so their second partial counts as well.
        let strength = |samples: &[f64], hz: f64| {
            let (mut re, mut im) = (0.0, 0.0);
            for (i, sample) in samples.iter().enumerate() {
                let way = i as f64 / samples.len() as f64;
                let fade = 0.5 - 0.5 * (TAU * way).cos();
                let (sin, cos) = (TAU * hz * i as f64 / 48_000.0).sin_cos();
                re += sample * fade * cos;
                im += sample * fade * sin;
            }
            re.hypot(im)
        };
        for midi in (33..=93).map(f64::from) {
            let samples = heard(midi, 50.0, 1_500.0);
            let hz = |midi: f64| 440.0 * 2f64.powf((midi - 69.0) / 12.0);
            let both = |midi| strength(&samples, hz(midi)) + strength(&samples, 2.0 * hz(midi));
            let own = both(midi);
            for other in [-1.0, 1.0] {
                let other = both(midi + other);
                assert!(own > 5.0 * other, "{midi}: {own} {other}");
            }
        }
    }

    #[test]
    fn a_damper_ends_the_sound_completely_and_nothing_is_too_loud() {
        assert_eq!(damped(-1.0), 1.0);
        assert!(damped(40.0) < 0.4);
        assert_eq!(damped(DAMPER_MS), 0.0);
        assert!(bounded(5.0) <= 1.0 && bounded(-5.0) >= -1.0);
        assert_eq!(bounded(-0.5), -0.5);
    }
}
