//! Frequency-band equalizer: log-spaced band energies from a mono sample
//! snapshot with attack/decay smoothing. Pure signal path, headless-testable;
//! a compact radix-2 FFT is enough, because the preview passes snapshots of
//! 2048 samples.

/// Energy of `n_bands` log-spaced frequency bands, normalized to 0..1.
///
/// `samples` is mono f32 in [-1, 1] (None = no audio -> all zeros). Log
/// spacing mirrors how music energy is distributed. Steps: Hann window,
/// |FFT|/n, band edges over the BIN INDEX (geometric, truncated to integers,
/// forced strictly increasing, evenly spread as a fallback).
pub fn compute_bands(samples: Option<&[f32]>, n_bands: usize, sample_rate: u32) -> Vec<f32> {
    let mut levels = vec![0.0f32; n_bands];
    let Some(samples) = samples else {
        return levels;
    };
    let n = samples.len();
    if n_bands == 0 || n < 16 || sample_rate == 0 {
        return levels;
    }
    // Radix-2 FFT requires a power-of-two frame; the preview feeds fixed
    // 2048-sample snapshots. Truncate exotic sizes to the nearest pow2.
    let n_fft = n.next_power_of_two();
    if n_fft != n {
        let truncated = 1usize << (n as f64).log2().floor() as u32;
        if truncated < 16 {
            return levels;
        }
        return compute_bands(Some(&samples[..truncated]), n_bands, sample_rate);
    }

    // Symmetric Hann window (denominator n-1).
    let mut re: Vec<f64> = (0..n)
        .map(|k| {
            let w = 0.5 * (1.0 - (std::f64::consts::TAU * k as f64 / (n as f64 - 1.0)).cos());
            samples[k] as f64 * w
        })
        .collect();
    let mut im = vec![0.0f64; n];
    fft_inplace(&mut re, &mut im);

    // Magnitudes of the real spectrum: bins 0..=n/2.
    let n_bins = n / 2 + 1;
    let spectrum: Vec<f64> = (0..n_bins)
        .map(|k| (re[k].hypot(im[k])) / n as f64)
        .collect();
    if n_bins < n_bands + 2 {
        return levels;
    }

    // Log-spaced band edges over bin index, forced strictly increasing.
    let mut edges = geom_ints(1.0, (n_bins - 1) as f64, n_bands + 1);
    for i in 1..edges.len() {
        if edges[i] <= edges[i - 1] {
            edges[i] = edges[i - 1] + 1;
        }
    }
    if edges[n_bands] >= n_bins {
        // Not enough FFT resolution: spread the spectrum evenly.
        edges = lin_ints(1.0, (n_bins - 1) as f64, n_bands + 1);
        let unique = {
            let mut v = edges.clone();
            v.dedup();
            v.len()
        };
        if unique - 1 < n_bands {
            return levels;
        }
    }
    for k in 0..n_bands {
        let lo = edges[k];
        let hi = edges[k + 1];
        if hi > lo {
            let mean = spectrum[lo..hi].iter().sum::<f64>() / (hi - lo) as f64;
            levels[k] = mean as f32;
        }
    }
    let peak = levels.iter().cloned().fold(0.0f32, f32::max);
    if peak > 0.0 {
        for l in &mut levels {
            *l /= peak;
        }
    }
    levels
}

/// `count` geometrically spaced values from `lo` to `hi`, truncated to integers.
fn geom_ints(lo: f64, hi: f64, count: usize) -> Vec<usize> {
    if count < 2 {
        return vec![lo as usize];
    }
    (0..count)
        .map(|i| {
            let t = i as f64 / (count - 1) as f64;
            (lo * (hi / lo).powf(t)) as usize
        })
        .collect()
}

/// `linspace(lo, hi, count)` truncated to ints.
fn lin_ints(lo: f64, hi: f64, count: usize) -> Vec<usize> {
    (0..count)
        .map(|i| lo + (hi - lo) * i as f64 / (count.max(2) - 1) as f64)
        .map(|v| v as usize)
        .collect()
}

/// In-place iterative radix-2 Cooley-Tukey FFT (`re`/`im` length must be a
/// power of two).
fn fft_inplace(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    if n <= 1 {
        return;
    }
    // Bit-reversal permutation.
    let bits = (n as f64).log2().floor() as u32;
    for i in 0..n {
        let j = ((i as u32).reverse_bits() >> (32 - bits)) as usize;
        if j > i {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= n {
        let step = size / 2;
        let ang = -std::f64::consts::TAU / size as f64;
        for start in (0..n).step_by(size) {
            for k in 0..step {
                let t_ang = ang * k as f64;
                let (wr, wi) = (t_ang.cos(), t_ang.sin());
                let a = start + k;
                let b = a + step;
                let tr = re[b] * wr - im[b] * wi;
                let ti = re[b] * wi + im[b] * wr;
                re[b] = re[a] - tr;
                im[b] = im[a] - ti;
                re[a] += tr;
                im[a] += ti;
            }
        }
        size *= 2;
    }
}

/// Smoothed equalizer levels: fast attack, slower decay.
#[derive(Clone, Debug)]
pub struct EqualizerBars {
    pub n_bands: usize,
    pub attack: f32,
    pub decay: f32,
    pub levels: Vec<f32>,
}

impl Default for EqualizerBars {
    fn default() -> Self {
        EqualizerBars::new(16, 0.55, 0.12)
    }
}

impl EqualizerBars {
    pub fn new(n_bands: usize, attack: f32, decay: f32) -> Self {
        EqualizerBars {
            n_bands,
            attack,
            decay,
            levels: vec![0.0; n_bands],
        }
    }

    /// Smooth one frame of audio into `levels` (0..1 per band).
    pub fn update(&mut self, samples: Option<&[f32]>, sample_rate: u32) {
        let target = compute_bands(samples, self.n_bands, sample_rate);
        for (level, &t) in self.levels.iter_mut().zip(target.iter()) {
            let factor = if t > *level { self.attack } else { self.decay };
            *level += (t - *level) * factor;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    const SR: u32 = 44100;

    fn sine(freq: f32, n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (TAU * freq * i as f32 / SR as f32).sin())
            .collect()
    }

    #[test]
    fn silence_yields_zero_bands() {
        assert!(compute_bands(None, 16, SR).iter().all(|&l| l == 0.0));
        assert!(compute_bands(Some(&[0.0; 2048]), 16, SR)
            .iter()
            .all(|&l| l == 0.0));
        // Degenerate inputs.
        assert!(compute_bands(Some(&[0.0; 8]), 16, SR)
            .iter()
            .all(|&l| l == 0.0));
        assert!(compute_bands(Some(&[0.0; 2048]), 0, SR).is_empty());
    }

    #[test]
    fn normalized_peak_and_low_energy_bias() {
        // A 220 Hz sine lands in one of the low log bands; its peak must
        // normalize to 1.0 and sit well below the top of the spectrum.
        let levels = compute_bands(Some(&sine(220.0, 2048)), 16, SR);
        let peak_idx = levels
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!((levels[peak_idx] - 1.0).abs() < 1e-4, "levels {levels:?}");
        assert!(levels.iter().all(|l| (0.0..=1.0).contains(l)));
        // 220 Hz (bin ~10 of 1025) sits in the lower half of the log bands.
        assert!(
            peak_idx < 8,
            "220Hz peak band {peak_idx}, levels {levels:?}"
        );
    }

    #[test]
    fn tone_in_higher_band_lights_later_bands() {
        // 8 kHz is far above the first band's range.
        let levels = compute_bands(Some(&sine(8000.0, 2048)), 16, SR);
        let peak_idx = levels
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.total_cmp(b.1))
            .unwrap()
            .0;
        assert!(
            peak_idx > 2,
            "peak band {peak_idx} for 8kHz, levels {levels:?}"
        );
    }

    #[test]
    fn smoothing_uses_fast_attack_slow_decay() {
        let mut eq = EqualizerBars::default();
        eq.update(Some(&sine(220.0, 2048)), SR);
        let peak = |eq: &EqualizerBars| eq.levels.iter().cloned().fold(0.0f32, f32::max);
        let after_attack = peak(&eq);
        assert!(after_attack > 0.3, "attack raises quickly: {after_attack}");
        // Silence decays slowly, not instantly.
        for _ in 0..3 {
            eq.update(None, SR);
        }
        let after_decay = peak(&eq);
        assert!(
            after_decay > 0.01,
            "decay retains some level: {after_decay}"
        );
        assert!(after_decay < after_attack, "decay lowers the level");
    }

    #[test]
    fn fft_matches_dft_on_known_input() {
        // Compare the radix-2 FFT against a direct DFT for a small frame.
        let n = 64;
        let x: Vec<f64> = (0..n)
            .map(|i| (std::f64::consts::TAU * 3.0 * i as f64 / n as f64).cos() * 0.5)
            .collect();
        let mut re = x.clone();
        let mut im = vec![0.0; n];
        fft_inplace(&mut re, &mut im);
        for k in 0..n {
            let mut dr = 0.0;
            let mut di = 0.0;
            for (t, &v) in x.iter().enumerate() {
                let ang = -std::f64::consts::TAU * k as f64 * t as f64 / n as f64;
                dr += v * ang.cos();
                di += v * ang.sin();
            }
            assert!(
                (re[k] - dr).abs() < 1e-8 && (im[k] - di).abs() < 1e-8,
                "bin {k}: ({}, {}) vs ({}, {})",
                re[k],
                im[k],
                dr,
                di
            );
        }
    }
}
