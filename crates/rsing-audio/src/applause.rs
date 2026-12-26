//! The applause between the songs of a medley, made in code like every sound.
//!
//! A room full of people, each clapping in a rhythm of their own: every clap is
//! a short burst of noise that rings in the hollow of two hands. Near ones are
//! heard one by one, many far ones melt together in the echo of the room.

use std::f64::consts::{FRAC_PI_2, TAU};
use std::sync::OnceLock;

use crate::effects::swell;

const SAMPLE_RATE: u32 = 48_000;
/// It has to be over before the next song needs the microphones.
pub const APPLAUSE_MS: f64 = 3_700.0;
/// Loudest sample at full volume. As loud as a song,
/// and four other sounds still fit beside it.
const PEAK_DB: f64 = -9.0;

const NEAR: usize = 14;
const PEOPLE: usize = 260;

/// Repeatable random numbers, so that every start of the game sounds the same.
struct Chance(u64);

impl Chance {
    /// Evenly from 0 to 1.
    fn next(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }
}

/// Two poles that ring at one frequency.
struct Hollow {
    feedback: [f64; 2],
    last: [f64; 2],
}

impl Hollow {
    fn new(hz: f64, width_hz: f64) -> Self {
        let radius = (-std::f64::consts::PI * width_hz / SAMPLE_RATE as f64).exp();
        let angle = TAU * hz / SAMPLE_RATE as f64;
        Self {
            feedback: [2.0 * radius * angle.cos(), -radius * radius],
            last: [0.0; 2],
        }
    }

    fn ring(&mut self, input: f64) -> f64 {
        let [one, two] = self.last;
        let out = input + self.feedback[0] * one + self.feedback[1] * two;
        self.last = [out, one];
        out
    }
}

/// One pair of hands.
struct Person {
    hz: f64,
    width_hz: f64,
    decay_ms: f64,
    loud: f64,
    /// How much of the sound arrives on the left and on the right.
    sides: [f64; 2],
    /// Share that is heard only as echo.
    far: f64,
}

impl Person {
    fn new(chance: &mut Chance, near: bool) -> Self {
        let place = chance.between(0.08, 0.92) * FRAC_PI_2;
        Self {
            // Flat hands sound bright, cupped ones dark.
            hz: 750.0 * 2.6f64.powf(chance.next()),
            width_hz: chance.between(350.0, 900.0),
            decay_ms: chance.between(2.5, 6.0),
            loud: if near {
                chance.between(0.35, 0.7)
            } else {
                chance.between(0.15, 0.4)
            },
            sides: [place.cos(), place.sin()],
            far: if near { 0.25 } else { 0.7 },
        }
    }

    fn clap(&self, chance: &mut Chance, at: usize, force: f64, dry: &mut Stereo, wet: &mut Stereo) {
        let ms = SAMPLE_RATE as f64 / 1000.0;
        // No clap is like the one before.
        let hz = self.hz * chance.between(0.9, 1.1);
        let mut hollow = Hollow::new(hz, self.width_hz);
        let mut palm = Hollow::new(hz * 2.6, self.width_hz * 2.5);
        let scale = self.width_hz / SAMPLE_RATE as f64 * self.loud * force;
        let length = (self.decay_ms * 9.0 * ms) as usize;
        for i in 0..length.min(dry[0].len().saturating_sub(at)) {
            let t = i as f64 / ms;
            let burst = swell(t / 0.4) * (-t / self.decay_ms).exp();
            let noise = chance.between(-1.0, 1.0) * burst;
            let sound = (hollow.ring(noise) + 1.6 * palm.ring(noise)) * scale;
            for side in 0..2 {
                dry[side][at + i] += sound * self.sides[side] * (1.0 - self.far);
                wet[side][at + i] += sound * self.sides[side] * self.far;
            }
        }
    }
}

type Stereo = [Vec<f64>; 2];

/// The echo of a hall: combs that darken with every return, then two allpasses
/// that blur them.
fn echo(input: &[f64], spread: usize) -> Vec<f64> {
    const COMBS: [usize; 6] = [1_687, 1_601, 2_053, 2_251, 1_877, 2_389];
    const BLURS: [usize; 2] = [241, 601];
    let mut out = vec![0.0; input.len()];
    for comb in COMBS {
        let mut line = vec![0.0; comb + spread];
        let (mut at, mut dark) = (0, 0.0);
        for (sample, out) in input.iter().zip(&mut out) {
            let back = line[at];
            dark += 0.55 * (back - dark);
            line[at] = sample + 0.8 * dark;
            at = (at + 1) % line.len();
            *out += back / COMBS.len() as f64;
        }
    }
    for blur in BLURS {
        let mut line = vec![0.0; blur + spread];
        let mut at = 0;
        for out in &mut out {
            let back = line[at];
            line[at] = *out + 0.5 * back;
            *out = back - 0.5 * line[at];
            at = (at + 1) % line.len();
        }
    }
    out
}

/// Hands move little air: take away what lies below their sound, twice 6 dB per
/// octave under 500 Hz.
fn thin(samples: &mut [f64]) {
    let keep = (-TAU * 500.0 / SAMPLE_RATE as f64).exp();
    for _ in 0..2 {
        let (mut before, mut out) = (0.0, 0.0);
        for sample in samples.iter_mut() {
            out = keep * (out + *sample - before);
            before = *sample;
            *sample = out;
        }
    }
}

fn synthesize() -> Vec<f32> {
    let ms = SAMPLE_RATE as f64 / 1000.0;
    let frames = (APPLAUSE_MS * ms) as usize;
    let silence = || [vec![0.0; frames], vec![0.0; frames]];
    let (mut dry, mut wet) = (silence(), silence());
    let mut chance = Chance(0x5EED_CA47_1D7A_60A5);
    for index in 0..PEOPLE {
        let person = Person::new(&mut chance, index < NEAR);
        let every_ms = chance.between(170.0, 290.0);
        // Some are quick, the last ones follow; and they stop one by one.
        let mut at_ms = 700.0 * chance.next().powf(1.5);
        let until_ms = chance.between(2_300.0, 3_300.0);
        while at_ms < until_ms {
            // Everybody gets tired towards the end.
            let tired = 1.0 - 0.5 * (at_ms / until_ms).powi(3);
            let force = chance.between(0.6, 1.0) * tired;
            person.clap(
                &mut chance,
                (at_ms * ms) as usize,
                force,
                &mut dry,
                &mut wet,
            );
            at_ms += every_ms * chance.between(0.86, 1.14);
        }
    }
    let mut wet = [echo(&wet[0], 0), echo(&wet[1], 37)];
    for side in dry.iter_mut().chain(&mut wet) {
        thin(side);
    }
    let mut samples = Vec::with_capacity(2 * frames);
    for i in 0..frames {
        let left_ms = (frames - 1 - i) as f64 / ms;
        for side in 0..2 {
            samples.push((dry[side][i] + 1.5 * wet[side][i]) * swell(left_ms / 700.0));
        }
    }
    // A few claps that meet stand far above the rest. They are rounded off, or
    // the whole applause would have to be quieter for them.
    let mean = (samples.iter().map(|s| s * s).sum::<f64>() / samples.len() as f64).sqrt();
    let round = |s: f64| (s / (4.0 * mean)).tanh();
    let peak = samples.iter().fold(0.0f64, |p, s| p.max(round(*s).abs()));
    let gain = 10f64.powf(PEAK_DB / 20.0) / peak;
    samples.iter().map(|s| (round(*s) * gain) as f32).collect()
}

/// Left and right in turn. The first call takes some time: see
/// [`prepare_applause`].
pub(crate) fn samples() -> &'static [f32] {
    static APPLAUSE: OnceLock<Vec<f32>> = OnceLock::new();
    APPLAUSE.get_or_init(synthesize)
}

/// Make the applause before it is needed, on a thread that may wait for it.
pub fn prepare_applause() {
    samples();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(samples: &[f32]) -> f64 {
        (samples.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn it_swells_quickly_stays_dense_and_ends_in_silence() {
        let samples = samples();
        let ms = |from: usize, to: usize| &samples[from * 96..to * 96];
        assert_eq!(samples.len(), 3_700 * 96);
        let peak = samples.iter().fold(0.0f32, |p, s| p.max(s.abs())) as f64;
        assert!((20.0 * peak.log10() - PEAK_DB).abs() < 0.01);
        assert!(samples[0].abs() < 1e-3 && samples[samples.len() - 1].abs() < 1e-3);
        let full = rms(ms(700, 2_200));
        // In the middle nobody hears a hole.
        for from in (700..2_200).step_by(50) {
            assert!(rms(ms(from, from + 50)) > 0.5 * full, "{from}");
        }
        assert!(rms(ms(0, 50)) < 0.5 * full);
        assert!(rms(ms(3_600, 3_700)) < 0.05 * full);
    }

    #[test]
    fn it_fills_the_room_from_left_to_right() {
        let samples = samples();
        let side = |side: usize| samples.iter().skip(side).step_by(2).map(|s| *s as f64);
        let power = |side_: usize| side(side_).map(|s| s * s).sum::<f64>();
        let both = side(0).zip(side(1)).map(|(l, r)| l * r).sum::<f64>();
        let balance = power(0) / power(1);
        assert!((0.6..1.6).contains(&balance), "{balance}");
        let alike = both / (power(0) * power(1)).sqrt();
        assert!((0.0..0.8).contains(&alike), "{alike}");
    }

    /// Writes the applause as a WAV file, to listen to it.
    #[test]
    #[ignore = "writes a file"]
    fn export_applause() {
        let path = std::env::var("RSING_APPLAUSE_OUTPUT").expect("RSING_APPLAUSE_OUTPUT");
        let data: Vec<u8> = samples()
            .iter()
            .flat_map(|s| ((s * 32_767.0) as i16).to_le_bytes())
            .collect();
        let mut wav = Vec::new();
        wav.extend(b"RIFF");
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        for word in [1u16, 2] {
            wav.extend(word.to_le_bytes());
        }
        wav.extend(SAMPLE_RATE.to_le_bytes());
        wav.extend((SAMPLE_RATE * 4).to_le_bytes());
        for word in [4u16, 16] {
            wav.extend(word.to_le_bytes());
        }
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(path, wav).unwrap();
    }
}
