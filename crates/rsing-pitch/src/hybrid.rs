//! Causal pitch detector for one voice between music and other voices.
//!
//! Every window gives a list of possible tones. Each gets a score from the correlation and
//! from its harmonics, and "nobody sings" is one more candidate. The tones of the window
//! before make jumps a little less likely. No lookahead, no chart or note input.
//! Use one instance per microphone.
use crate::echo::Rest;
use crate::fft::{Complex, Plan};

pub const BLOCK: usize = 2048;
const FFT: usize = 2 * BLOCK;

const MAX: usize = 810;

/// What makes a tone likely. Fitted on real singing in simulated rooms, see section 3 of
/// `docs/HYBRID-PITCH-DETECTION.md`.
#[derive(Clone, Copy)]
pub(crate) struct Weights {
    /// Per tone: correlation, share of the power on its harmonics, length of the period in
    /// octaves, share of the harmonics with softened loudness, share of the odd ones.
    pub tone: [f64; 5],
    /// For nobody singing. Higher values report fewer tones, right and wrong ones.
    pub nobody: f64,
    /// Cost of a change per semitone, and the most it can be.
    pub change: [f64; 2],
    /// Cost of beginning and of ending a tone.
    pub begin: f64,
    pub end: f64,
}

pub(crate) const WEIGHTS: Weights = Weights {
    tone: [3.88, 4.65, -1.66, 12.72, 2.45],
    nobody: 8.97,
    change: [0.3, 3.0],
    begin: 1.5,
    end: 1.0,
};

/// A lead over the other tones fades, so that an old mistake is soon forgotten.
const MEMORY: f64 = 0.9;

#[derive(Clone, Copy, Default)]
struct Peak {
    hz: f64,
    power: f64,
    /// Loud and soft partials say nearly the same about the pitch.
    soft: f64,
}

#[derive(Clone, Copy)]
pub(crate) struct Tone {
    pub pitch: f64,
    pub features: [f64; 5],
    score: f64,
}

pub struct Hybrid {
    rate: f64,
    pub silence_threshold: f64,
    pub(crate) weights: Weights,
    bins: Vec<Complex>,
    plan: Plan,
    peaks: Vec<Peak>,
    power: Vec<f64>,
    prefix: Vec<f64>,
    acf: Vec<f64>,
    lags: Vec<f64>,
    pub(crate) tones: Vec<Tone>,
    before: Vec<Tone>,
    /// Score of nobody singing in the window before.
    nobody: f64,
}

impl Default for Hybrid {
    fn default() -> Self {
        Self::new(44100)
    }
}
impl Hybrid {
    pub fn new(rate: u32) -> Self {
        Self {
            rate: rate as f64,
            silence_threshold: crate::DEFAULT_SILENCE,
            weights: WEIGHTS,
            bins: vec![Complex::default(); FFT],
            plan: Plan::new(FFT),
            peaks: Vec::with_capacity(BLOCK),
            power: vec![0.; BLOCK],
            prefix: vec![0.; BLOCK + 1],
            acf: vec![0.; MAX + 1],
            lags: Vec::new(),
            tones: Vec::new(),
            before: Vec::new(),
            nobody: 0.,
        }
    }

    /// Forget the tones before: the next sound does not follow on the last one.
    pub fn reset(&mut self) {
        self.before.clear();
        self.nobody = 0.;
    }
}

fn vertex(a: f64, b: f64, c: f64) -> f64 {
    let curvature = a + c - 2. * b;
    if curvature.abs() < 1e-14 {
        0.
    } else {
        ((a - c) * 0.5 / curvature).clamp(-0.5, 0.5)
    }
}

impl Hybrid {
    /// Return pitch relative to C4. Unusual rates and shorter calibration
    /// windows still have the original time-domain estimator.
    pub fn pitch(&mut self, input: &[f32]) -> Option<f64> {
        self.pitch_beside(input, None)
    }

    /// The same for sound that went through an echo filter. `rest` is what the filter could
    /// not take away.
    pub fn pitch_beside(&mut self, input: &[f32], rest: Option<&Rest>) -> Option<f64> {
        if let Ok(block) = input.try_into() {
            if (32000.0..=48000.0).contains(&self.rate) {
                self.listen(block, rest);
                return self.decide();
            }
        }
        crate::PitchDetector {
            sample_rate: self.rate as u32,
            silence_threshold: self.silence_threshold,
            ..Default::default()
        }
        .detect(input)
    }

    /// Returns Hz for a single mono block, or None for unvoiced input.
    pub fn detect(&mut self, input: &[f32; BLOCK]) -> Option<f64> {
        self.pitch(input).map(crate::pitch_to_hz)
    }

    /// Normalized autocorrelation out of the spectrum.
    fn correlate(&mut self) {
        // The padded transform avoids circular wraparound. Power is real and
        // even, so a second forward transform equals the unscaled inverse.
        for b in &mut self.bins {
            b.re = b.re * b.re + b.im * b.im;
            b.im = 0.;
        }
        self.plan.run(&mut self.bins);
        for k in 1..=MAX {
            let ab = self.bins[k].re / FFT as f64;
            let aa = self.prefix[BLOCK - k];
            let bb = self.prefix[BLOCK] - self.prefix[k];
            self.acf[k] = ab / (aa * bb).sqrt().max(1e-15);
        }
    }

    fn partials(&mut self) {
        // Periodic Hann window via the adjacent +/- 2 bins of the 2x padded FFT.
        self.peaks.clear();
        let end = 9000 * FFT / self.rate as usize;
        let mut max: f64 = 0.;
        for k in 2..=end + 1 {
            let (a, b, c) = (self.bins[k - 2], self.bins[k], self.bins[k + 2]);
            let re = 0.5 * b.re - 0.25 * (a.re + c.re);
            let im = 0.5 * b.im - 0.25 * (a.im + c.im);
            self.power[k] = re * re + im * im;
            max = max.max(self.power[k]);
        }
        for k in 4..=end {
            let (a, b, c) = (self.power[k - 1], self.power[k], self.power[k + 1]);
            if b < max * 0.001 || b <= a || b < c {
                continue;
            }
            let dx = vertex(a.ln(), b.ln(), c.ln());
            let hz = (k as f64 + dx) * self.rate / FFT as f64;
            let soft = (b / max).powf(0.3);
            self.peaks.push(Peak { hz, power: b, soft });
        }
    }

    /// The strongest peaks need to fit one harmonic series. A subharmonic
    /// fits too, but requires higher harmonic indices for the same peaks, and only
    /// its even harmonics are there. Returns the shares and the exact frequency.
    fn spectrum(&self, f: f64) -> ([f64; 3], f64) {
        let mut total = [1e-15; 2];
        let mut matched = [0.; 2];
        let mut odd = 0.;
        let mut num = 0.;
        let mut den = 0.;
        for p in &self.peaks {
            total[0] += p.power;
            total[1] += p.soft;
            let h = (p.hz / f).round();
            if !(1.0..=40.0).contains(&h) {
                continue;
            }
            let delta = p.hz - h * f;
            let width = (7. + 0.008 * p.hz).min(0.26 * f);
            let fit = (1. - (delta / width).powi(2)).max(0.);
            matched[0] += p.power * fit / (1. + 0.08 * (h - 1.));
            matched[1] += p.soft * fit;
            if h % 2. == 1. {
                odd += p.soft * fit;
            }
            let w = p.power * fit * fit;
            num += w * h * p.hz;
            den += w * h * h;
        }
        let shares = [
            matched[0] / total[0],
            matched[1] / total[1],
            odd / matched[1].max(1e-9),
        ];
        (shares, if den > 0. { num / den } else { f })
    }

    /// Periods of all tones that are worth a look, in samples.
    fn periods(&mut self, shortest: usize, longest: usize) {
        self.lags.clear();
        let a = &self.acf;
        for k in shortest..longest {
            if a[k] >= 0.3 && a[k] >= a[k - 1] && a[k] > a[k + 1] {
                self.lags.push(k as f64 + vertex(a[k - 1], a[k], a[k + 1]));
            }
        }
        // Loud music hides a voice in the correlation. One of its first five partials is
        // still among the strongest of the spectrum.
        self.peaks.sort_by(|a, b| b.soft.total_cmp(&a.soft));
        let strong = self.peaks.iter().filter(|p| p.hz < 3000.).take(8);
        for hz in strong.flat_map(|p| (1..=5).map(|h| p.hz / f64::from(h))) {
            let lag = self.rate / hz;
            let known = |other: &f64| (other / lag).log2().abs() < 0.4 / 12.;
            let inside = lag >= shortest as f64 && lag < longest as f64;
            if inside && !self.lags.iter().any(known) {
                self.lags.push(lag);
            }
        }
    }

    /// Take the block apart: which tones are possible, and what speaks for each.
    fn listen(&mut self, input: &[f32; BLOCK], rest: Option<&Rest>) {
        self.tones.clear();
        let mean = input.iter().map(|&x| x as f64).sum::<f64>() / BLOCK as f64;
        for (bin, &x) in self.bins.iter_mut().zip(input) {
            *bin = Complex {
                re: x as f64 - mean,
                im: 0.,
            };
        }
        if let Some(rest) = rest {
            self.bins[BLOCK..].fill(Complex::default());
            self.plan.run(&mut self.bins);
            rest.suppress(&mut self.bins, self.rate);
            // Forward transform of the conjugate: the inverse of a real signal.
            for b in &mut self.bins {
                b.im = -b.im;
            }
            self.plan.run(&mut self.bins);
            for b in &mut self.bins {
                *b = Complex {
                    re: b.re / FFT as f64,
                    im: 0.,
                };
            }
        }
        for i in 0..BLOCK {
            self.prefix[i + 1] = self.prefix[i] + self.bins[i].re.powi(2);
        }
        let power = self.prefix[BLOCK] / BLOCK as f64;
        if !power.is_finite() || power < self.silence_threshold.powi(2) {
            return;
        }
        self.bins[BLOCK..].fill(Complex::default());
        self.plan.run(&mut self.bins);
        self.partials();
        self.correlate();
        self.periods((self.rate / 1100.) as usize, (self.rate / 59.6) as usize);
        for &lag in &self.lags {
            let f = self.rate / lag;
            let (_, refined) = self.spectrum(f);
            let (shares, precise) = self.spectrum(refined);
            let k = lag as usize;
            let between = lag - k as f64;
            let correlation = self.acf[k] * (1. - between) + self.acf[k + 1] * between;
            self.tones.push(Tone {
                pitch: crate::hz_to_pitch(0.15 * f + 0.85 * precise),
                features: [
                    correlation.max(0.),
                    shares[0],
                    (lag * 44100. / self.rate / 200.).log2(),
                    shares[1],
                    shares[2],
                ],
                score: 0.,
            });
        }
    }

    /// The most likely course up to now: a Viterbi step without a way back.
    fn decide(&mut self) -> Option<f64> {
        if self.tones.is_empty() {
            self.before.clear();
            self.nobody = 0.;
            return None;
        }
        let w = self.weights;
        let sum = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
        let ended = self.before.iter().map(|t| t.score - w.end);
        let nobody = w.nobody + ended.fold(self.nobody, f64::max);
        for tone in &mut self.tones {
            let came = self.before.iter().map(|old| {
                let change = w.change[0] * (tone.pitch - old.pitch).abs();
                old.score - change.min(w.change[1])
            });
            tone.score = sum(&w.tone, &tone.features) + came.fold(self.nobody - w.begin, f64::max);
        }
        let best = self.tones.iter().max_by(|a, b| a.score.total_cmp(&b.score));
        let best = best.filter(|t| t.score > nobody).copied();
        let top = best.map_or(nobody, |t| t.score);
        self.nobody = (nobody - top) * MEMORY;
        for tone in &mut self.tones {
            tone.score = (tone.score - top) * MEMORY;
        }
        std::mem::swap(&mut self.before, &mut self.tones);
        best.map(|t| t.pitch)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;
    const RATE: f64 = 44100.;
    fn tone(f: f64, i: usize) -> f64 {
        (TAU * f * i as f64 / RATE).sin()
    }
    #[test]
    fn rejects_silence_dc_and_bad_input() {
        let mut h = Hybrid::default();
        for x in [0., 0.4, f32::NAN, f32::INFINITY] {
            assert_eq!(h.detect(&[x; BLOCK]), None);
        }
        assert_eq!(
            h.detect(&std::array::from_fn(|i| (0.008 * tone(220., i)) as f32)),
            None
        );
    }
    #[test]
    fn follows_tones_wherever_they_jump() {
        let mut h = Hybrid::default();
        for f in [89., 220., 436.7, 613., 975., 110., 65.4, 130.8, 261.6] {
            let x = std::array::from_fn(|i| (0.3 * tone(f, i) + 0.04) as f32);
            let cents = 1200. * (h.detect(&x).unwrap() / f).log2();
            assert!(cents.abs() < 12., "{f} Hz: {cents} cents");
        }
        h.reset();
        assert!(h.before.is_empty());
    }

    /// Vowels such as a low "oh" have a second partial far louder than the first. Version
    /// 1.4 heard many of them an octave too high.
    #[test]
    fn a_loud_second_partial_is_no_octave() {
        for semitone in 0..30 {
            let f = 98. * 2_f64.powf(f64::from(semitone) / 12.);
            let loudness = [0.05, 0.3, 0.04, 0.06, 0.02, 0.02];
            let x = std::array::from_fn(|i| {
                let partials = loudness.iter().zip(1..);
                let voice = partials.map(|(a, h)| a * (tone(f * f64::from(h), i + 7 * h as usize)));
                voice.sum::<f64>() as f32
            });
            let heard = Hybrid::default().detect(&x).expect("voiced");
            assert!(
                (heard / f).log2().abs() < 0.02,
                "{f} Hz is heard as {heard}"
            );
        }
    }

    #[test]
    fn the_gain_of_the_microphone_does_not_matter() {
        let mut noise = 1_u32;
        let x: [f32; BLOCK] = std::array::from_fn(|i| {
            noise = noise.wrapping_mul(1664525).wrapping_add(1013904223);
            let hiss = f64::from(noise >> 16) / 65536. - 0.5;
            (0.06 * tone(196., i) + 0.04 * tone(392., i) + 0.05 * hiss) as f32
        });
        let quiet = Hybrid::default().detect(&x).unwrap();
        let loud = Hybrid::default().detect(&x.map(|x| x * 8.)).unwrap();
        assert!((quiet - loud).abs() < 1e-3, "{quiet} {loud}");
    }

    #[test]
    fn noise_is_nobody() {
        let mut state = 99_u32;
        let mut h = Hybrid::default();
        for _ in 0..200 {
            let x = std::array::from_fn(|_| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                ((state >> 16) as f32 / 65536. - 0.5) * 0.4
            });
            assert_eq!(h.detect(&x), None);
        }
    }

    #[test]
    fn missing_fundamental() {
        let x = std::array::from_fn(|i| {
            (0.35 * tone(390., i) + 0.24 * tone(585., i) + 0.15 * tone(780., i)) as f32
        });
        assert!((Hybrid::default().detect(&x).unwrap() - 195.).abs() < 1.);
    }
    #[test]
    fn the_correlation_matches_direct_sums_at_every_lag() {
        let mut h = Hybrid::default();
        let x = std::array::from_fn(|i| {
            (0.4 * tone(210.7, i) + 0.2 * tone(435., i) + 0.0001 * i as f64) as f32
        });
        h.detect(&x);
        let mean = x.iter().map(|&x| x as f64).sum::<f64>() / BLOCK as f64;
        for k in 1..=MAX {
            let (mut aa, mut bb, mut ab) = (0., 0., 0.);
            for i in k..BLOCK {
                let (a, b) = (x[i] as f64 - mean, x[i - k] as f64 - mean);
                aa += a * a;
                bb += b * b;
                ab += a * b;
            }
            assert!((h.acf[k] - ab / (aa * bb).sqrt()).abs() < 1e-10);
        }
    }
}
