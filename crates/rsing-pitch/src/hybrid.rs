//! Causal YIN / normalized autocorrelation pitch detector.
//! Reuse one instance per microphone. No lookahead, no chart or note input.
use crate::fft::{Complex, Plan};

pub const BLOCK: usize = 2048;
const FFT: usize = 2 * BLOCK;

const MAX: usize = 810;

#[derive(Clone, Copy, Default)]
struct Peak {
    hz: f64,
    power: f64,
}

pub struct Hybrid {
    rate: f64,
    pub silence_threshold: f64,
    bins: Vec<Complex>,
    plan: Plan,
    peaks: Vec<Peak>,
    power: Vec<f64>,
    prefix: Vec<f64>,
    yin: Vec<f64>,
    acf: Vec<f64>,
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
            bins: vec![Complex::default(); FFT],
            plan: Plan::new(FFT),
            peaks: Vec::with_capacity(BLOCK),
            power: vec![0.; BLOCK],
            prefix: vec![0.; BLOCK + 1],
            yin: vec![1.; MAX + 1],
            acf: vec![0.; MAX + 1],
        }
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
        if let Ok(block) = input.try_into() {
            if (32000.0..=48000.0).contains(&self.rate) {
                return self.detect(block).map(crate::hz_to_pitch);
            }
        }
        crate::PitchDetector {
            sample_rate: self.rate as u32,
            silence_threshold: self.silence_threshold,
            ..Default::default()
        }
        .detect(input)
    }

    fn curves(&mut self) {
        // The padded transform avoids circular wraparound. Power is real and
        // even, so a second forward transform equals the unscaled inverse.
        for b in &mut self.bins {
            b.re = b.re * b.re + b.im * b.im;
            b.im = 0.;
        }
        self.plan.run(&mut self.bins);
        let mut sum = 0.;
        for k in 1..=MAX {
            let ab = self.bins[k].re / FFT as f64;
            let aa = self.prefix[BLOCK - k];
            let bb = self.prefix[BLOCK] - self.prefix[k];
            self.acf[k] = ab / (aa * bb).sqrt().max(1e-15);
            let d = (aa + bb - 2. * ab).max(0.);
            sum += d;
            self.yin[k] = d * k as f64 / sum.max(1e-15);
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
            if b < max * 0.003 || b <= a || b < c {
                continue;
            }
            let dx = vertex(a.ln(), b.ln(), c.ln());
            let hz = (k as f64 + dx) * self.rate / FFT as f64;
            self.peaks.push(Peak { hz, power: b });
        }
    }

    /// The strongest peaks need to fit one harmonic series. A subharmonic
    /// fits too, but requires higher harmonic indices for the same peaks.
    fn spectrum(&self, f: f64) -> (f64, f64) {
        let mut total = 0.;
        let mut matched = 0.;
        let mut num = 0.;
        let mut den = 0.;
        for p in &self.peaks {
            total += p.power;
            let h = (p.hz / f).round();
            if !(1.0..=40.0).contains(&h) {
                continue;
            }
            let delta = p.hz - h * f;
            let width = (7. + 0.008 * p.hz).min(0.26 * f);
            let fit = (1. - (delta / width).powi(2)).max(0.);
            matched += p.power * fit / (1. + 0.08 * (h - 1.));
            let w = p.power * fit * fit;
            num += w * h * p.hz;
            den += w * h * h;
        }
        (
            matched / total.max(1e-15),
            if den > 0. { num / den } else { f },
        )
    }

    /// Returns Hz for a single mono block, or None for unvoiced input.
    pub fn detect(&mut self, input: &[f32; BLOCK]) -> Option<f64> {
        if !(32000.0..=48000.0).contains(&self.rate) {
            return None;
        }
        let mean = input.iter().map(|&x| x as f64).sum::<f64>() / BLOCK as f64;
        for (i, &v) in input.iter().enumerate() {
            let x = v as f64 - mean;
            self.prefix[i + 1] = self.prefix[i] + x * x;
            self.bins[i] = Complex { re: x, im: 0. };
        }
        if !self.prefix[BLOCK].is_finite()
            || self.prefix[BLOCK] < self.silence_threshold.powi(2) * BLOCK as f64
        {
            return None;
        }
        self.bins[BLOCK..].fill(Complex::default());
        self.plan.run(&mut self.bins);
        self.partials();
        self.curves();
        let mut best = -1.;
        let mut result = None;
        for k in (self.rate / 1100.) as usize..(self.rate / 59.6) as usize {
            let a = &self.acf;
            let y = &self.yin;
            if a[k] < 0.48 || y[k] > 0.54 {
                continue;
            }
            if !(a[k] >= a[k - 1] && a[k] > a[k + 1] || y[k] <= y[k - 1] && y[k] < y[k + 1]) {
                continue;
            }
            let da = vertex(a[k - 1], a[k], a[k + 1]);
            let dy = vertex(y[k - 1], y[k], y[k + 1]);
            let f = self.rate / (k as f64 + 0.5 * (da + dy));
            let (_, refined) = self.spectrum(f);
            let (support, precise) = self.spectrum(refined);
            // Prefer a nearly periodic solution over an octave alias.
            let min_y = (y[k] + 0.25 * dy * (y[k + 1] - y[k - 1])).max(0.);
            let periodic = (1. - (min_y / 0.015).min(1.)) * 0.23;
            let score = 0.20 * a[k] + 0.15 * (1. - y[k]) + 0.65 * support
                - 0.14 * (k as f64).log2()
                + periodic;
            if a[k] < 0.60 && support < 0.38 {
                continue;
            }
            if score > best {
                best = score;
                result = Some(0.15 * f + 0.85 * precise);
            }
        }
        result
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
    fn tracks_tones_without_history() {
        let mut h = Hybrid::default();
        for f in [89., 220., 436.7, 613., 975., 110., 65.4] {
            let x = std::array::from_fn(|i| (0.3 * tone(f, i) + 0.04) as f32);
            let cents = 1200. * (h.detect(&x).unwrap() / f).log2();
            assert!(cents.abs() < 12., "{f} Hz: {cents} cents");
            assert_eq!(h.detect(&x), Hybrid::default().detect(&x));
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
    fn fft_curves_match_direct_sums_at_every_lag() {
        let mut h = Hybrid::default();
        let x = std::array::from_fn(|i| {
            (0.4 * tone(210.7, i) + 0.2 * tone(435., i) + 0.0001 * i as f64) as f32
        });
        h.detect(&x);
        let mean = x.iter().map(|&x| x as f64).sum::<f64>() / BLOCK as f64;
        let mut cumulative = 0.;
        for k in 1..=MAX {
            let (mut aa, mut bb, mut ab, mut d) = (0., 0., 0., 0.);
            for i in k..BLOCK {
                let (a, b) = (x[i] as f64 - mean, x[i - k] as f64 - mean);
                aa += a * a;
                bb += b * b;
                ab += a * b;
                d += (a - b).powi(2);
            }
            cumulative += d;
            assert!((h.acf[k] - ab / (aa * bb).sqrt()).abs() < 1e-10);
            assert!((h.yin[k] - d * k as f64 / cumulative).abs() < 1e-10);
        }
    }
}
