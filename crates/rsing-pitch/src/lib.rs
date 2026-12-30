//! Real-time pitch detection in pure Rust and `f64`. [`Hybrid`] hears the singers of the game,
//! [`echo`] takes the loudspeakers away before. [`PitchDetector`] is plain YIN for other window
//! sizes and for the delay test. A golden fixture checks [`yin_frequency`] against a separate
//! reference implementation.

pub mod echo;
mod fft;
mod hybrid;
pub use hybrid::Hybrid;

/// C4 frequency in Hz (0 on the UltraStar pitch scale = MIDI note 60).
pub const C4_HZ: f64 = 261.6255653005986;

/// Default YIN difference-function threshold (aperiodicity gate).
pub const DEFAULT_THRESHOLD: f64 = 0.15;
/// Second gate for voices with music or noise in the microphone. The strict
/// threshold rejects them although the period is clear; plain noise stays far
/// above this value.
pub const NOISY_THRESHOLD: f64 = 0.30;
/// Default RMS gate below which a block is treated as silence (no pitch).
pub const DEFAULT_SILENCE: f64 = 0.01;
/// Default detection range in Hz (singing range).
pub const DEFAULT_FMIN: f64 = 80.0;
/// The lowest voices sing below that. Such a tone is looked for only when nothing else was
/// found: a longer range from the start would take the music around for a voice.
pub const LOWEST_FMIN: f64 = 62.0;
pub const DEFAULT_FMAX: f64 = 1100.0;

/// Note names for pitch-to-note conversion (C, C#, D, ... B).
const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Convert a frequency to the UltraStar pitch scale (0 = C4).
pub fn hz_to_pitch(hz: f64) -> f64 {
    12.0 * (hz / C4_HZ).log2()
}

/// Convert an UltraStar pitch number (0 = C4) to a frequency in Hz.
pub fn pitch_to_hz(pitch: f64) -> f64 {
    C4_HZ * 2.0f64.powf(pitch / 12.0)
}

/// Nearest semitone, half to even.
fn py_round(pitch: f64) -> f64 {
    pitch.round_ties_even()
}

/// The name of a pitch without its octave, such as `"A"`; 0 is a C.
pub fn note_name(pitch: i64) -> &'static str {
    NOTE_NAMES[pitch.rem_euclid(12) as usize]
}

/// Return the nearest note name with octave (e.g. `"A4"`) for a pitch.
pub fn pitch_to_note(pitch: f64) -> String {
    let pitch = py_round(pitch) as i64;
    let octave = (pitch + 60).div_euclid(12) - 1;
    format!("{}{octave}", note_name(pitch))
}

/// Deviation in cents (`+50` = sharp) from the nearest semitone.
pub fn pitch_to_cents(pitch: f64) -> f64 {
    (pitch - py_round(pitch)) * 100.0
}

/// YIN difference function d(tau) = sum (x[j] - x[j+tau])^2.
///
/// Up to six voices are detected within one frame, and this is nearly all of
/// the work. Independent sums let the compiler use the vector unit, which is
/// several times as fast as one running sum.
fn difference(x: &[f64], tau_max: usize) -> Vec<f64> {
    const LANES: usize = 8;
    let square = |(a, b): (&f64, &f64)| (a - b) * (a - b);
    let mut d = vec![0.0; tau_max + 1];
    for (tau, d) in d.iter_mut().enumerate().skip(1) {
        let now = x[..x.len() - tau].chunks_exact(LANES);
        let later = x[tau..].chunks_exact(LANES);
        let rest: f64 = now
            .remainder()
            .iter()
            .zip(later.remainder())
            .map(square)
            .sum();
        let mut sums = [0.0; LANES];
        for (now, later) in now.zip(later) {
            for (sum, pair) in sums.iter_mut().zip(now.iter().zip(later)) {
                *sum += square(pair);
            }
        }
        *d = sums.iter().sum::<f64>() + rest;
    }
    d
}

/// Cumulative mean normalized difference function.
fn cmnd(d: &[f64]) -> Vec<f64> {
    let mut cmnd = vec![0.0; d.len()];
    cmnd[0] = 1.0;
    let mut running = 0.0;
    for tau in 1..d.len() {
        running += d[tau];
        cmnd[tau] = if running > 0.0 {
            d[tau] * tau as f64 / running
        } else {
            1.0
        };
    }
    cmnd
}

/// Sub-sample refine the lag tau via parabolic interpolation.
fn parabolic_interp(cmnd: &[f64], tau: usize) -> f64 {
    if tau == 0 || tau + 1 >= cmnd.len() {
        return tau as f64;
    }
    let (s0, s1, s2) = (cmnd[tau - 1], cmnd[tau], cmnd[tau + 1]);
    let denom = s0 - 2.0 * s1 + s2;
    if denom == 0.0 {
        return tau as f64;
    }
    tau as f64 + (s0 - s2) / (2.0 * denom)
}

/// Loudness of a block in dB below full scale; silence is `LEVEL_FLOOR_DB`.
pub fn level_db(block: &[f32]) -> f64 {
    let square = block.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / block.len().max(1) as f64;
    (10.0 * square.log10()).max(LEVEL_FLOOR_DB)
}

/// The amplitude (RMS) of a level in dB.
pub fn db_to_rms(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

/// Lowest level that [`level_db`] reports.
pub const LEVEL_FLOOR_DB: f64 = -90.0;

/// Normalized difference function of a block and the shortest lag to consider;
/// `None` for silence and unusable ranges.
fn analyze(
    samples: &[f32],
    sample_rate: u32,
    fmin: f64,
    fmax: f64,
    silence_threshold: f64,
) -> Option<(Vec<f64>, usize)> {
    let x: Vec<f64> = samples.iter().map(|s| *s as f64).collect();
    let n = x.len();
    if n == 0 || sample_rate == 0 {
        return None;
    }

    let mean_square = x.iter().map(|v| v * v).sum::<f64>() / n as f64;
    let rms = mean_square.sqrt();
    if rms < silence_threshold {
        return None;
    }

    let tau_min = (sample_rate as f64 / fmax).max(1.0) as usize;
    let tau_max = ((sample_rate as f64 / fmin) as usize).min(n / 2);
    if tau_max <= tau_min {
        return None;
    }
    Some((cmnd(&difference(&x, tau_max)), tau_min))
}

/// Bottom of the first dip that falls below `threshold`.
fn first_dip(cmnd: &[f64], tau_min: usize, threshold: f64) -> Option<usize> {
    let mut tau = (tau_min..cmnd.len()).find(|&tau| cmnd[tau] < threshold)?;
    while tau + 1 < cmnd.len() && cmnd[tau + 1] < cmnd[tau] {
        tau += 1;
    }
    Some(tau)
}

/// Estimate fundamental frequency (Hz) with YIN; `None` if silent/unvoiced.
#[allow(clippy::too_many_arguments)]
pub fn yin_frequency(
    samples: &[f32],
    sample_rate: u32,
    fmin: f64,
    fmax: f64,
    threshold: f64,
    silence_threshold: f64,
) -> Option<f64> {
    let (cmnd, tau_min) = analyze(samples, sample_rate, fmin, fmax, silence_threshold)?;
    // No sufficiently periodic lag -> unvoiced.
    let tau = first_dip(&cmnd, tau_min, threshold)?;
    Some(sample_rate as f64 / parabolic_interp(&cmnd, tau))
}

/// Runs YIN per audio block and returns UltraStar pitch numbers.
#[derive(Clone, Copy, Debug)]
pub struct PitchDetector {
    pub sample_rate: u32,
    pub fmin: f64,
    pub fmax: f64,
    pub threshold: f64,
    pub silence_threshold: f64,
}

impl Default for PitchDetector {
    fn default() -> Self {
        PitchDetector {
            sample_rate: 44100,
            fmin: DEFAULT_FMIN,
            fmax: DEFAULT_FMAX,
            threshold: DEFAULT_THRESHOLD,
            silence_threshold: DEFAULT_SILENCE,
        }
    }
}

impl PitchDetector {
    /// Return pitch number (semitones above C4), or `None` for silence.
    pub fn detect(&self, block: &[f32]) -> Option<f64> {
        let (cmnd, tau_min) = analyze(
            block,
            self.sample_rate,
            self.fmin.min(LOWEST_FMIN),
            self.fmax,
            self.silence_threshold,
        )?;
        let usual = (self.sample_rate as f64 / self.fmin) as usize + 1;
        let usual = &cmnd[..usual.min(cmnd.len())];
        // Where the usual range ends, the way down to a lower tone is no dip.
        let inside = |tau: &usize| tau + 1 < usual.len();
        let tau = first_dip(usual, tau_min, self.threshold)
            .or_else(|| noisy_dip(usual, tau_min, self.threshold))
            .filter(inside)
            .or_else(|| first_dip(&cmnd, tau_min, self.threshold))?;
        Some(hz_to_pitch(
            self.sample_rate as f64 / parabolic_interp(&cmnd, tau),
        ))
    }
}

/// Period of a voice that is covered by music or noise. Its dips are all
/// shallow, so take the first one about as deep as the deepest: later ones are
/// multiples of the period, and a tripled period would be a wrong note.
fn noisy_dip(cmnd: &[f64], tau_min: usize, threshold: f64) -> Option<usize> {
    const MARGIN: f64 = 0.05;
    let deepest = cmnd[tau_min..]
        .iter()
        .copied()
        .fold(f64::INFINITY, f64::min);
    (deepest < NOISY_THRESHOLD.max(threshold))
        .then(|| first_dip(cmnd, tau_min, deepest + MARGIN))
        .flatten()
}
