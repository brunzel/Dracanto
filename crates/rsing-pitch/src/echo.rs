//! Match the running loudspeaker signal to one microphone. Indices on the
//! reference always count song samples, never network packets or render ticks.
use crate::fft::{Complex, Plan};
use std::collections::VecDeque;

pub const REFERENCE_HZ: usize = 16000;
const PER_MS: f64 = REFERENCE_HZ as f64 / 1000.;
const HISTORY: usize = REFERENCE_HZ * 2;
const FIT: usize = 4096;
const SEARCH: usize = 8000;
const FFT: usize = 16384;
const PERIOD: usize = 6400;
const PATHS: usize = 4;
const WIDTH: usize = 5;
const DIM: usize = PATHS * WIDTH * 2;
/// Reflections are looked for from so many samples before the strongest path
/// to so many behind it.
const BEFORE: usize = 192;
const BEHIND: usize = 1120;
/// A second match of this share of the first may be the true one. The repeats of
/// a loop reach a half or more; real songs lose hardly any measurement.
const RIVAL: f64 = 0.4;

/// Where the loudspeaker sound was found in the microphone.
struct Paths {
    lags: Vec<i64>,
    /// Music that repeats within the search range fits at several places. All
    /// of them predict the same sound, but only one of them is the delay.
    ambiguous: bool,
}

#[derive(Default)]
pub struct Reference {
    frames: VecDeque<[i16; 2]>,
    end: i64,
    epoch: u64,
}

impl Reference {
    pub fn clear(&mut self) {
        self.frames.clear();
        self.epoch = self.epoch.wrapping_add(1);
    }
    /// A gap, a seek or a new track invalidates all earlier filter taps.
    pub fn push(&mut self, first: i64, frames: &[[i16; 2]]) {
        if first != self.end {
            self.clear();
        }
        if frames.is_empty() {
            return;
        }
        self.end = first + frames.len() as i64;
        let new = &frames[frames.len().saturating_sub(HISTORY)..];
        let discard = (self.frames.len() + new.len()).saturating_sub(HISTORY);
        self.frames.drain(..discard);
        self.frames.extend(new);
    }
    fn at(&self, index: i64) -> Option<[f64; 2]> {
        let i = index - (self.end - self.frames.len() as i64);
        self.frames
            .get(i as usize)
            .map(|p| [p[0] as f64 / 32768., p[1] as f64 / 32768.])
    }
}

struct Workspace {
    plan: Plan,
    x: Vec<Complex>,
    y: Vec<Complex>,
}

impl Workspace {
    fn new() -> Self {
        Self {
            plan: Plan::new(FFT),
            x: vec![Complex::default(); FFT],
            y: vec![Complex::default(); FFT],
        }
    }
    /// Phase-weighted cross-correlation. The reference can end slightly
    /// earlier than the microphone on a slow network.
    fn paths(&mut self, reference: &Reference, end: i64, mic: &VecDeque<f64>) -> Option<Paths> {
        let Self { plan, x, y } = self;
        x.fill(Complex::default());
        y.fill(Complex::default());
        let n = FIT + SEARCH;
        for (i, p) in x[..n].iter_mut().enumerate() {
            if let Some([l, r]) = reference.at(end - n as i64 + i as i64) {
                p.re = (l + r) * 0.5;
            }
        }
        for (i, &sample) in mic.iter().enumerate() {
            let w = (i.min(FIT - 1 - i) as f64 / 512.).min(1.);
            y[i + SEARCH].re = sample * w;
        }
        plan.run(x);
        plan.run(y);
        let mut largest = 0.0_f64;
        for (a, b) in x.iter_mut().zip(y.iter()) {
            *a = Complex {
                re: a.re * b.re + a.im * b.im,
                im: a.im * b.re - a.re * b.im,
            };
            largest = largest.max(a.re * a.re + a.im * a.im);
        }
        if largest < 1e-10 {
            return None;
        }
        let floor = largest.sqrt() * 0.004;
        for p in x.iter_mut() {
            let mag = (p.re * p.re + p.im * p.im).sqrt().max(floor);
            p.re /= mag;
            p.im /= mag;
        }
        plan.run(x);
        let peaks = &mut x[..SEARCH];
        let rms = (peaks.iter().map(|p| p.re * p.re).sum::<f64>() / SEARCH as f64).sqrt();
        let mut lags = Vec::with_capacity(PATHS);
        let mut ambiguous = false;
        let (mut lo, mut hi) = (0, SEARCH);
        for i in 0..PATHS {
            let peak = lo
                + peaks[lo..hi]
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| a.re.abs().total_cmp(&b.re.abs()))?
                    .0;
            if peaks[peak].re.abs() < rms * if i == 0 { 9. } else { 5. } {
                break;
            }
            if i == 0 {
                lo = peak.saturating_sub(BEFORE);
                hi = (peak + BEHIND).min(SEARCH);
                let rival = peaks[peak].re.abs() * RIVAL;
                let mut others = peaks[..lo].iter().chain(&peaks[hi..]);
                ambiguous = others.any(|p| p.re.abs() >= rival);
            }
            lags.push(peak as i64);
            peaks[peak.saturating_sub(8)..(peak + 9).min(SEARCH)].fill(Complex::default());
        }
        (!lags.is_empty()).then_some(Paths { lags, ambiguous })
    }
}

struct Filter {
    // At microphone sample t, the stereo reference taps start at t + offset.
    offsets: Vec<i64>,
    weights: [f64; DIM],
    measured: i64,
}

impl Filter {
    fn fit(
        reference: &Reference,
        end: i64,
        mic: &VecDeque<f64>,
        tick: i64,
        paths: &[i64],
    ) -> Option<Self> {
        let offsets: Vec<_> = paths.iter().map(|lag| end - tick - lag - 2).collect();
        let size = offsets.len() * WIDTH * 2;
        let mut matrix = [[0.; DIM + 1]; DIM];
        let mut v = [0.; DIM];
        let mut energy = 0.;
        let mut used = 0;
        // Pre-emphasis reduces the contribution of low-frequency crowd noise.
        for i in (1..FIT).step_by(4) {
            let t = tick - FIT as i64 + i as i64;
            if t + offsets.iter().max()? + WIDTH as i64 > reference.end {
                break;
            }
            for (p, offset) in offsets.iter().enumerate() {
                let mut last = reference.at(t + offset - 1)?;
                for j in 0..WIDTH {
                    let pair = reference.at(t + offset + j as i64)?;
                    for ch in 0..2 {
                        v[(p * WIDTH + j) * 2 + ch] = pair[ch] - 0.93 * last[ch];
                    }
                    last = pair;
                }
            }
            let target = mic[i] - 0.93 * mic[i - 1];
            energy += target * target;
            used += 1;
            for k in 0..size {
                for (dest, &value) in matrix[k][..=k].iter_mut().zip(&v) {
                    *dest += v[k] * value;
                }
                matrix[k][size] += v[k] * target;
            }
        }
        if used < 600 || energy < 1e-8 {
            return None;
        }
        let ridge = (0..size).map(|i| matrix[i][i]).sum::<f64>() * 0.008 / size as f64 + 1e-10;
        let mut rhs = [0.; DIM];
        for i in 0..size {
            rhs[i] = matrix[i][size];
            matrix[i][i] += ridge;
            let (before, current) = matrix.split_at_mut(i);
            for (row, value) in before.iter_mut().zip(&current[0]) {
                row[i] = *value;
            }
        }
        // Regularized normal equations are positive definite.
        for i in 0..size {
            let (done, todo) = matrix.split_at_mut(i + 1);
            let pivot = &done[i];
            if pivot[i] <= 0. {
                return None;
            }
            for row in &mut todo[..size - i - 1] {
                let factor = row[i] / pivot[i];
                for j in i + 1..=size {
                    row[j] -= factor * pivot[j];
                }
            }
        }
        let mut weights = [0.; DIM];
        for i in (0..size).rev() {
            let mut x = matrix[i][size];
            for j in i + 1..size {
                x -= matrix[i][j] * weights[j];
            }
            weights[i] = x / matrix[i][i];
        }
        let explained = weights.iter().zip(rhs).map(|(w, r)| w * r).sum::<f64>();
        if !explained.is_finite() || explained < 0.035 * energy {
            return None;
        }
        Some(Self {
            offsets,
            weights,
            measured: tick,
        })
    }
    fn predict(&self, reference: &Reference, t: i64) -> Option<f32> {
        let mut total = 0.;
        for (p, offset) in self.offsets.iter().enumerate() {
            for j in 0..WIDTH {
                let [l, r] = reference.at(t + offset + j as i64)?;
                let k = (p * WIDTH + j) * 2;
                total += l * self.weights[k] + r * self.weights[k + 1];
            }
        }
        Some(total as f32)
    }
}

/// One instance per active input. Keep the saved delay as a separate fallback.
#[derive(Default)]
pub struct Echo {
    epoch: u64,
    rate: u32,
    elapsed: u64,
    tick: i64,
    mic: VecDeque<f64>,
    sum: f64,
    count: usize,
    last_end: Option<f64>,
    phase: i64,
    next: i64,
    previous: Option<f64>,
    delay: Option<f64>,
    model: Option<Filter>,
    work: Option<Workspace>,
    prediction: Vec<f32>,
}
impl Echo {
    /// Spread expensive correlation updates across frames when several
    /// inputs share the game thread. Audio and scoring still run every block.
    pub fn staggered(index: usize, inputs: usize) -> Self {
        let phase = (PERIOD * index / inputs.max(1)) as i64;
        Self {
            phase,
            next: FIT as i64 + phase,
            ..Self::default()
        }
    }

    pub fn delay_ms(&self) -> Option<f64> {
        self.delay
    }
    pub fn reset(&mut self) {
        self.mic.clear();
        self.elapsed = 0;
        self.tick = 0;
        self.sum = 0.;
        self.count = 0;
        self.last_end = None;
        self.next = FIT as i64 + self.phase;
        self.previous = None;
        self.delay = None;
        self.model = None;
    }
    /// Supply only *new* samples to the estimator, even for overlapping windows.
    /// The timestamp is the end of the block before applying any saved delay.
    pub fn process(
        &mut self,
        reference: &Reference,
        rate: u32,
        end_ms: f64,
        fresh: usize,
        block: &mut [f32],
    ) {
        if reference.frames.is_empty()
            || !end_ms.is_finite()
            || rate < 16000
            || fresh == 0
            || fresh > block.len()
            || block.iter().any(|x| !x.is_finite())
        {
            self.reset();
            return;
        }
        let step = fresh as f64 * 1000. / rate as f64;
        if self.epoch != reference.epoch
            || self.rate != rate
            || self
                .last_end
                .is_some_and(|last| (end_ms - last - step).abs() > 125.)
        {
            self.reset();
            self.epoch = reference.epoch;
            self.rate = rate;
        }
        self.last_end = Some(end_ms);
        let ratio = REFERENCE_HZ as f64 / rate as f64;
        let start = (self.elapsed + fresh as u64) as f64 * ratio - block.len() as f64 * ratio
            + 0.5 * (ratio - 1.);
        let end = (end_ms * PER_MS).round() as i64;
        // Use the previous fit on new sound. Never train a model on the voice
        // and subtract it from the very same interval.
        if let Some(model) = &self.model {
            if self.tick - model.measured > REFERENCE_HZ as i64 * 2 {
                // A loud voice hides the music for a while. The way of the
                // sound stays the same, so the measured delay does too.
                self.model = None;
                self.previous = None;
            }
        }
        let prediction = self.model.as_ref().and_then(|model| {
            let first = start.floor() as i64;
            let size = (block.len() as f64 * ratio).ceil() as usize + 3;
            self.prediction.clear();
            for j in 0..size {
                self.prediction
                    .push(model.predict(reference, first + j as i64)?);
            }
            Some(start - first as f64)
        });
        for &x in &block[block.len() - fresh..] {
            self.sum += x as f64;
            self.count += 1;
            self.elapsed += 1;
            if self.elapsed * REFERENCE_HZ as u64 >= (self.tick as u64 + 1) * rate as u64 {
                if self.mic.len() == FIT {
                    self.mic.pop_front();
                }
                self.mic.push_back(self.sum / self.count as f64);
                self.tick += 1;
                self.sum = 0.;
                self.count = 0;
            }
        }
        if let Some(phase) = prediction {
            let at = |i: usize| {
                let x = phase + ratio * i as f64;
                let k = x as usize;
                self.prediction[k]
                    + (self.prediction[k + 1] - self.prediction[k]) * ((x - k as f64) as f32)
            };
            let (mut raw, mut residual) = (0., 0.);
            for (i, &x) in block.iter().enumerate() {
                raw += x * x;
                residual += (x - at(i)).powi(2);
            }
            if residual < raw * 0.17 * 0.17 {
                block.fill(0.);
            } else if residual < raw {
                for (i, x) in block.iter_mut().enumerate() {
                    *x -= at(i);
                }
            }
        }
        if self.mic.len() < FIT || self.tick < self.next {
            return;
        }
        self.next = self.tick + PERIOD as i64;
        let Some(paths) = self
            .work
            .get_or_insert_with(Workspace::new)
            .paths(reference, end, &self.mic)
        else {
            return;
        };
        let Some(model) = Filter::fit(reference, end, &self.mic, self.tick, &paths.lags) else {
            return;
        };
        self.model = Some(model);
        if paths.ambiguous {
            self.previous = None;
            return;
        }
        let lag = paths.lags[0] as f64 / PER_MS;
        // Reject isolated peaks for scoring. Keep the estimate transient.
        if let Some(p) = self.previous.filter(|p| (lag - p).abs() < 32.) {
            let measured = (lag + p) * 0.5;
            self.delay = Some(
                self.delay
                    .map_or(measured, |old| old + (measured - old) * 0.25),
            );
        }
        self.previous = Some(lag);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stimulus(n: usize) -> Vec<[i16; 2]> {
        let mut seed = 123456u32;
        let mut prev = [0i32; 2];
        (0..n)
            .map(|_| {
                for x in &mut prev {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    *x = (*x * 3 + ((seed >> 16) as i16) as i32) / 4;
                }
                prev.map(|x| x as i16)
            })
            .collect()
    }

    #[test]
    fn stereo_delay_reflection_and_near_voice() {
        let data = stimulus(48000);
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        let mut error = 0.;
        let mut power = 0.;
        for start in (0..48000).step_by(512).take(93) {
            reference.push(start as i64, &data[start..start + 512]);
            let voice = |i: usize| {
                if i > 36000 {
                    0.09 * (i as f32 * 0.117).sin()
                } else {
                    0.
                }
            };
            let mut mic: Vec<_> = (start..start + 512)
                .map(|i| {
                    let x = |d, c| {
                        if i >= d {
                            data[i - d][c] as f32 / 32768.
                        } else {
                            0.
                        }
                    };
                    voice(i) + 0.75 * x(1920, 0) + 0.4 * x(1920, 1) - 0.25 * x(2210, 1)
                })
                .collect();
            echo.process(&reference, 16000, (start + 512) as f64 / 16., 512, &mut mic);
            if start > 25000 {
                for (j, &x) in mic.iter().enumerate() {
                    error += (x - voice(start + j)).powi(2);
                    power += voice(start + j).powi(2);
                }
            }
        }
        assert!((echo.delay_ms().unwrap() - 120.).abs() < 1.);
        assert!(error < power * 0.03, "{error} {power}");
        reference.push(0, &data[..512]);
        echo.process(&reference, 16000, 32., 512, &mut [0.; 512]);
        assert_eq!(echo.delay_ms(), None);
    }

    #[test]
    fn unrelated_sound_does_not_replace_calibration() {
        let data = stimulus(64000);
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        for i in (0..32000).step_by(512).take(62) {
            reference.push(i as i64, &data[i..i + 512]);
            let mut block: Vec<_> = data[i + 32000..i + 32512]
                .iter()
                .map(|x| x[0] as f32 / 32768.)
                .collect();
            let raw = block.clone();
            echo.process(&reference, 16000, (i + 512) as f64 / 16., 512, &mut block);
            assert_eq!(block, raw);
            assert_eq!(echo.delay_ms(), None);
        }
    }
    #[test]
    fn one_steady_tone_does_not_identify_a_delay() {
        let data: Vec<_> = (0..48000)
            .map(|i| [(12000. * (i as f64 * 0.137).sin()) as i16; 2])
            .collect();
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        for start in (0..48000).step_by(512).take(93) {
            reference.push(start as i64, &data[start..start + 512]);
            let mut mic: Vec<_> = (start..start + 512)
                .map(|i| {
                    if i >= 1600 {
                        data[i - 1600][0] as f32 / 32768.
                    } else {
                        0.
                    }
                })
                .collect();
            let raw = mic.clone();
            echo.process(&reference, 16000, (start + 512) as f64 / 16., 512, &mut mic);
            assert_eq!(echo.delay_ms(), None);
            assert!(mic == raw);
        }
    }

    #[test]
    fn a_lost_reference_neither_mutes_the_microphone_nor_forgets_the_delay() {
        let data = stimulus(64000);
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        for start in (0..64000).step_by(512) {
            if start < 24000 {
                reference.push(start as i64, &data[start..start + 512]);
            }
            let mut mic: Vec<_> = (start..start + 512)
                .map(|i| {
                    if i >= 1280 {
                        data[i - 1280][0] as f32 / 32768.
                    } else {
                        0.
                    }
                })
                .collect();
            let raw = mic.clone();
            echo.process(&reference, 16000, (start + 512) as f64 / 16., 512, &mut mic);
            if start == 22528 {
                assert!((echo.delay_ms().unwrap() - 80.).abs() < 1.);
            }
            if start > 28000 {
                assert_eq!(mic, raw);
            }
        }
        assert!((echo.delay_ms().unwrap() - 80.).abs() < 1.);
        echo.reset();
        assert_eq!(echo.delay_ms(), None);
    }

    #[test]
    fn a_loop_that_fits_at_several_places_gives_no_delay() {
        // The same beat again and again, as in music from a computer.
        let hit = stimulus(8000);
        for (bpm, per_beat, delay) in [(120, 4, 120), (120, 2, 120), (128, 2, 120), (150, 1, 60)] {
            let period = REFERENCE_HZ * 60 / bpm / per_beat;
            let sound = |i: usize| {
                let fade = (-((i % period) as f32) / 530.).exp();
                hit[i % period].map(|x| (x as f32 * fade) as i16)
            };
            let data: Vec<_> = (0..160_000).map(sound).collect();
            let mut reference = Reference::default();
            let mut echo = Echo::default();
            for start in (0..data.len() - 512).step_by(512) {
                reference.push(start as i64, &data[start..start + 512]);
                let heard = |i: usize| i.checked_sub(delay * 16).map_or(0, |i| data[i][0]);
                let mut mic: Vec<_> = (start..start + 512)
                    .map(|i| heard(i) as f32 / 32768. * 0.6)
                    .collect();
                echo.process(&reference, 16000, (start + 512) as f64 / 16., 512, &mut mic);
                if let Some(found) = echo.delay_ms() {
                    let loops = format!("{per_beat} at {bpm}");
                    assert!((found - delay as f64).abs() < 5., "{loops}: {found} ms");
                }
            }
        }
    }

    #[test]
    fn a_loud_voice_that_hides_the_music_keeps_the_measured_delay() {
        let data = stimulus(REFERENCE_HZ * 8);
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        for start in (0..data.len() - 512).step_by(512) {
            reference.push(start as i64, &data[start..start + 512]);
            let mut mic: Vec<_> = (start..start + 512)
                .map(|i| {
                    let music = i.checked_sub(960).map_or(0, |i| data[i][0]) as f32 / 32768.;
                    // Somebody close to the microphone sings from second 2 on.
                    let harmonics = (1..9).map(|k| (i as f32 * 0.0864 * k as f32).sin());
                    let voice: f32 = harmonics.sum();
                    music * 0.05 + if i > 32_000 { voice * 0.2 } else { 0. }
                })
                .collect();
            echo.process(&reference, 16000, (start + 512) as f64 / 16., 512, &mut mic);
            if start > 32_000 {
                assert!((echo.delay_ms().unwrap() - 60.).abs() < 5.);
            }
        }
        assert!(echo.model.is_none(), "the voice hid the music");
    }
    #[test]
    fn simultaneous_microphones_schedule_their_fits_on_separate_blocks() {
        let mut reference = Reference::default();
        let mut mics: Vec<_> = (0..6).map(|p| Echo::staggered(p, 6)).collect();
        let mut fits = 0;
        for i in 0..27 {
            let start = i * 2048 * 16000 / 44100;
            let end = (i + 1) * 2048 * 16000 / 44100;
            reference.push(start as i64, &vec![[0, 0]; end - start]);
            let mut active = 0;
            for mic in &mut mics {
                let next = mic.next;
                mic.process(&reference, 44100, end as f64 / 16., 2048, &mut [0.; 2048]);
                active += usize::from(next != mic.next);
            }
            assert!(active <= 1);
            fits += active;
        }
        assert!(fits >= 12);
    }
}
