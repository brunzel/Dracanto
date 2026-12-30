//! Match the running loudspeaker signal to one microphone. Indices on the
//! reference always count song samples, never network packets or render ticks.
//!
//! [`Search`] finds how late the loudspeakers are heard, [`Room`] learns how the room
//! changes their sound, and [`Rest`] tells the pitch detector what is left of it.
use crate::fft::{Complex, Plan};
use std::collections::VecDeque;

pub const REFERENCE_HZ: usize = 16000;
const PER_MS: f64 = REFERENCE_HZ as f64 / 1000.;
const HISTORY: usize = REFERENCE_HZ * 2;
const FIT: usize = 4096;
const SEARCH: usize = 8000;
const FFT: usize = 16384;
const PERIOD: usize = 6400;
/// Reflections are expected from so many samples before the strongest path
/// to so many behind it.
const BEFORE: usize = 400;
const BEHIND: usize = 1600;
/// A second match of this share of the first may be the true one. The repeats of
/// a loop reach a half or more; real songs lose hardly any measurement.
const RIVAL: f64 = 0.5;
/// The match stands out from chance by this factor.
const CLEAR: f64 = 8.;
/// Two searches agree within 3 ms.
const AGREE: i64 = 48;

/// New samples per step of the filter, 32 ms.
const HOP: usize = 512;
const STEP: usize = 2 * HOP;
const BINS: usize = HOP + 1;
/// So many steps long is the sound of the room: 256 ms.
const PARTS: usize = 8;
/// The filter begins so many samples before the match, for sound that came earlier.
const MARGIN: i64 = 96;
/// More than the longest window of the detector.
const KEPT: usize = 2048;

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

fn times(a: Complex, b: Complex) -> Complex {
    Complex {
        re: a.re * b.re - a.im * b.im,
        im: a.re * b.im + a.im * b.re,
    }
}

fn conjugate(a: Complex) -> Complex {
    Complex {
        re: a.re,
        im: -a.im,
    }
}

fn power(a: Complex) -> f64 {
    a.re * a.re + a.im * a.im
}

/// Where the loudspeaker sound was found in the microphone.
#[derive(Clone, Copy)]
struct Match {
    lag: i64,
    /// Music that repeats within the search range fits at several places. All
    /// of them predict the same sound, but only one of them is the delay.
    ambiguous: bool,
}

/// Cross-correlation weighted by coherence. One look is not enough while somebody sings into
/// the microphone and the room answers with hundreds of reflections, so the spectra of the
/// last seconds add up. Whatever has nothing to do with the song averages out.
struct Search {
    plan: Plan,
    x: Vec<Complex>,
    y: Vec<Complex>,
    cross: Vec<Complex>,
    played: Vec<f64>,
    heard: Vec<f64>,
    looks: usize,
}

impl Search {
    /// What a look still counts after the next one, 0.4 s later.
    const KEEP: f64 = 0.9;
    const PRE_EMPHASIS: f64 = 0.9;
    /// A few long tones fit everywhere, so this share of the spectrum has to carry sound.
    /// Songs reach 0.8 and more.
    const WIDTH: f64 = 0.5;

    fn new() -> Self {
        Self {
            plan: Plan::new(FFT),
            x: vec![Complex::default(); FFT],
            y: vec![Complex::default(); FFT],
            cross: vec![Complex::default(); FFT],
            played: vec![0.; FFT],
            heard: vec![0.; FFT],
            looks: 0,
        }
    }

    /// `now` is the sample of the reference that belongs to the end of `mic`. The reference
    /// can end slightly earlier than the microphone on a slow network.
    fn look(&mut self, reference: &Reference, now: i64, mic: &VecDeque<f64>) -> Option<Match> {
        let (x, y) = (&mut self.x, &mut self.y);
        x.fill(Complex::default());
        y.fill(Complex::default());
        let n = FIT + SEARCH;
        let mut last = 0.;
        for (i, p) in x[..n].iter_mut().enumerate() {
            let [l, r] = reference.at(now - n as i64 + i as i64).unwrap_or_default();
            let sample = (l + r) * 0.5;
            p.re = sample - Self::PRE_EMPHASIS * last;
            last = sample;
        }
        let mut last = mic[0];
        for (i, &sample) in mic.iter().enumerate() {
            let turn = std::f64::consts::TAU * i as f64 / FIT as f64;
            let window = 0.5 - 0.5 * turn.cos();
            y[i + SEARCH].re = (sample - Self::PRE_EMPHASIS * last) * window;
            last = sample;
        }
        self.plan.run(x);
        self.plan.run(y);
        for k in 0..FFT {
            let both = times(x[k], conjugate(y[k]));
            let cross = &mut self.cross[k];
            cross.re = Self::KEEP * cross.re + both.re;
            cross.im = Self::KEEP * cross.im + both.im;
            self.played[k] = Self::KEEP * self.played[k] + power(x[k]);
            self.heard[k] = Self::KEEP * self.heard[k] + power(y[k]);
        }
        self.looks += 1;
        if self.looks < 2 {
            return None;
        }
        // Bins that are nearly silent on one side have no weight.
        let floor = |spectrum: &[f64]| spectrum.iter().sum::<f64>() / FFT as f64 * 1e-3 + 1e-12;
        let (played, heard) = (floor(&self.played), floor(&self.heard));
        let mut width = 0.;
        for (k, p) in x.iter_mut().enumerate() {
            let weight = (self.played[k] + played) * (self.heard[k] + heard);
            width += self.played[k] * self.heard[k] / weight / FFT as f64;
            p.re = self.cross[k].re / weight.sqrt();
            p.im = self.cross[k].im / weight.sqrt();
        }
        if width < Self::WIDTH {
            return None;
        }
        self.plan.run(x);
        let peaks = &mut x[..SEARCH];
        for p in peaks.iter_mut() {
            p.re = p.re.abs();
        }
        let rms = (peaks.iter().map(|p| p.re * p.re).sum::<f64>() / SEARCH as f64).sqrt();
        let (at, top) =
            peaks.iter().enumerate().fold(
                (0, 0.),
                |best, (i, p)| {
                    if p.re > best.1 {
                        (i, p.re)
                    } else {
                        best
                    }
                },
            );
        if top < CLEAR * rms || top == 0. {
            return None;
        }
        // The direct way is not always the loudest one: singers hold the microphone away
        // from the loudspeakers.
        let earliest = at.saturating_sub(320);
        let direct = peaks[earliest..=at].iter().position(|p| p.re > 0.6 * top)?;
        let (lo, hi) = (at.saturating_sub(BEFORE), (at + BEHIND).min(SEARCH));
        let mut others = peaks[..lo].iter().chain(&peaks[hi..]);
        Some(Match {
            lag: (earliest + direct) as i64,
            ambiguous: others.any(|p| p.re >= RIVAL * top),
        })
    }
}

type Stereo<T> = [Vec<T>; 2];

/// How the room changes the sound of both loudspeakers: a partitioned Kalman filter in the
/// frequency domain. In every bin it weighs how little it knows about the room against how
/// loud everything else is, so a voice stops the learning there by itself.
struct Room {
    plan: Plan,
    /// Spectra of the played sound, newest first.
    played: VecDeque<Stereo<Complex>>,
    response: Vec<Stereo<Complex>>,
    /// Expected square of the error of `response`.
    doubt: Vec<Stereo<f64>>,
    /// Power of everything that is not from the loudspeakers.
    near: Vec<f64>,
    /// Power after the filter, and how much of it may still be music.
    after: Vec<f64>,
    left: Vec<f64>,
    turn: usize,
}

impl Room {
    /// A room changes slowly, and hands move the microphone.
    const STAYS: f64 = 0.998;

    /// `gain`: power in the microphone per power of the played sound.
    fn new(gain: f64) -> Self {
        let empty = || [(); 2].map(|_| vec![Complex::default(); BINS]);
        // Reverberation fades, so little is expected of the later parts.
        let doubt = |part: i32| [(); 2].map(|_| vec![gain * 0.65_f64.powi(part); BINS]);
        Self {
            plan: Plan::new(STEP),
            played: (0..PARTS).map(|_| empty()).collect(),
            response: (0..PARTS).map(|_| empty()).collect(),
            doubt: (0..PARTS as i32).map(doubt).collect(),
            near: vec![0.; BINS],
            after: vec![0.; BINS],
            left: vec![0.; BINS],
            turn: 0,
        }
    }

    fn forward(&self, sound: impl Iterator<Item = f64>) -> Vec<Complex> {
        let mut bins: Vec<_> = sound.map(|re| Complex { re, im: 0. }).collect();
        self.plan.run(&mut bins);
        bins.truncate(BINS);
        bins
    }

    fn inverse(&self, half: &[Complex]) -> Vec<f64> {
        let mirrored = (BINS..STEP).map(|k| half[STEP - k]);
        let mut bins: Vec<_> = half.iter().copied().map(conjugate).collect();
        bins.extend(mirrored);
        self.plan.run(&mut bins);
        bins.iter().map(|b| b.re / STEP as f64).collect()
    }

    /// The echo of the next [`HOP`] samples. `now` are the spectra of the sound that is played
    /// from one step before them to their end.
    fn predict(&self, now: &Stereo<Complex>) -> Vec<f64> {
        let mut sum = vec![Complex::default(); BINS];
        let played = std::iter::once(now).chain(&self.played);
        for (played, response) in played.zip(&self.response) {
            for (played, response) in played.iter().zip(response) {
                for ((sum, x), w) in sum.iter_mut().zip(played).zip(response) {
                    let part = times(*x, *w);
                    sum.re += part.re;
                    sum.im += part.im;
                }
            }
        }
        self.inverse(&sum).split_off(HOP)
    }

    /// `error` is what the microphone heard beside the prediction.
    fn learn(&mut self, now: Stereo<Complex>, error: impl Iterator<Item = f64>) {
        self.played.pop_back();
        self.played.push_front(now);
        let error = self.forward(std::iter::repeat_n(0., HOP).chain(error));
        let mut left = vec![0.; BINS];
        for (played, doubt) in self.played.iter().zip(&self.doubt) {
            for (played, doubt) in played.iter().zip(doubt) {
                for ((left, x), p) in left.iter_mut().zip(played).zip(doubt) {
                    // Half of the window is empty.
                    *left += 0.5 * p * power(*x);
                }
            }
        }
        for k in 0..BINS {
            let heard = power(error[k]);
            self.near[k] = 0.6 * self.near[k] + 0.4 * heard;
            self.after[k] = 0.5 * self.after[k] + 0.5 * heard;
            self.left[k] = 0.5 * self.left[k] + 0.5 * left[k];
        }
        let stays = Self::STAYS;
        for part in 0..PARTS {
            for side in 0..2 {
                let played = &self.played[part][side];
                let response = &mut self.response[part][side];
                let doubt = &mut self.doubt[part][side];
                for k in 0..BINS {
                    let gain = doubt[k] / (left[k] + self.near[k] + 1e-12);
                    let step = times(conjugate(played[k]), error[k]);
                    let w = &mut response[k];
                    w.re = stays * (w.re + gain * step.re);
                    w.im = stays * (w.im + gain * step.im);
                    let known = (1. - 0.5 * gain * power(played[k])).max(0.);
                    doubt[k] = stays * stays * known * doubt[k] + (1. - stays * stays) * power(*w);
                }
            }
        }
        // Every part is one step long; more is an artefact of the circular transform.
        for _ in 0..2 {
            for side in 0..2 {
                let mut sound = self.inverse(&self.response[self.turn][side]);
                sound[HOP..].fill(0.);
                self.response[self.turn][side] = self.forward(sound.into_iter());
            }
            self.turn = (self.turn + 1) % PARTS;
        }
    }
}

/// What the echo filter could not take away from a block. The pitch detector gives less
/// weight to the frequencies where it is loud.
#[derive(Default)]
pub struct Rest {
    /// Which share of the amplitude is kept, from 0 Hz to half of [`REFERENCE_HZ`].
    keep: Vec<f64>,
}

impl Rest {
    /// The filter underestimates what it leaves, so take away some more.
    const MORE: f64 = 2.;

    fn update(&mut self, room: &Room) {
        let share = |(left, after): (&f64, &f64)| 1. - Self::MORE * left / (after + 1e-12);
        let keep = room.left.iter().zip(&room.after).map(share);
        self.keep.clear();
        self.keep.extend(keep.map(|share| share.max(0.01).sqrt()));
    }

    /// `bins` are the whole spectrum of a block at `rate`.
    pub(crate) fn suppress(&self, bins: &mut [Complex], rate: f64) {
        let size = bins.len();
        let per_bin = rate / size as f64 / (REFERENCE_HZ as f64 / STEP as f64);
        for k in 0..=size / 2 {
            // Nothing is known about higher frequencies, and little of a voice is there.
            let known = self.keep.get((k as f64 * per_bin).round() as usize);
            let keep = known.copied().unwrap_or(0.5);
            let mirrored = (k > 0 && k < size / 2).then(|| size - k);
            for k in std::iter::once(k).chain(mirrored) {
                bins[k].re *= keep;
                bins[k].im *= keep;
            }
        }
    }
}

/// A filter that fits to the way of the sound.
struct Aligned {
    room: Room,
    /// The filter was made for this match.
    lag: i64,
    /// Sample of the microphone from which on the room has not been learned.
    done: i64,
    /// The echo up to `done`, as it was predicted.
    echo: VecDeque<f64>,
    /// The echo from `done` on. The song is known before the microphone hears it.
    ahead: Vec<f64>,
}

impl Aligned {
    /// Echo in the microphone at a sample; 0 where nothing is known.
    fn at(&self, tick: i64) -> f64 {
        let known = if tick >= self.done {
            self.ahead.get((tick - self.done) as usize)
        } else {
            let back = usize::try_from(self.done - tick).ok();
            back.and_then(|back| self.echo.get(self.echo.len().checked_sub(back)?))
        };
        known.copied().unwrap_or(0.)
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
    /// Sample of the song at the first sample of the microphone. Time stamps jitter, the
    /// samples do not, so it stays and `skew` follows the mean of the stamps.
    base: Option<i64>,
    skew: f64,
    previous: Option<i64>,
    delay: Option<f64>,
    search: Option<Box<Search>>,
    model: Option<Box<Aligned>>,
    rest: Rest,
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

    /// What is left of the loudspeakers in the block that was processed last. `None` while
    /// they have not been found, and when the song does not arrive any more.
    pub fn rest(&self) -> Option<&Rest> {
        let model = self.model.as_ref()?;
        (self.tick - model.done <= STEP as i64).then_some(&self.rest)
    }

    pub fn reset(&mut self) {
        *self = Self {
            phase: self.phase,
            next: FIT as i64 + self.phase,
            ..Self::default()
        };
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
        let stamp = end_ms * PER_MS - self.tick as f64;
        let base = *self.base.get_or_insert(stamp.round() as i64);
        self.skew += (stamp - base as f64 - self.skew) * (step / 1000.).min(1.);

        self.follow(reference, base);
        self.subtract(block);
        if self.mic.len() == FIT && self.tick >= self.next {
            self.next = self.tick + PERIOD as i64;
            self.find(reference, base);
        }
    }

    /// Look for the loudspeakers in the microphone.
    fn find(&mut self, reference: &Reference, base: i64) {
        let search = self.search.get_or_insert_with(|| Box::new(Search::new()));
        let found = search.look(reference, base + self.tick, &self.mic);
        let previous = std::mem::replace(&mut self.previous, found.map(|m| m.lag));
        // Reject isolated peaks. Two in the same place are no accident.
        let Some(found) = found.filter(|m| previous.is_some_and(|p| (m.lag - p).abs() < AGREE))
        else {
            return;
        };
        // Every place where a loop fits is good enough for the filter.
        let near = |lag: i64| found.ambiguous || (lag - found.lag).abs() < MARGIN - 16;
        if !self.model.as_ref().is_some_and(|model| near(model.lag)) {
            self.align(reference, base, found.lag);
        }
        if !found.ambiguous {
            let measured = (found.lag as f64 + self.skew) / PER_MS;
            self.delay = Some(
                self.delay
                    .map_or(measured, |old| old + (measured - old) * 0.25),
            );
        }
    }

    /// Begin to learn the room, right away with the sound of the last quarter of a second.
    fn align(&mut self, reference: &Reference, base: i64, lag: i64) {
        let first = self.tick - FIT as i64;
        let played = (0..FIT as i64).filter_map(|i| reference.at(base + first - lag + i));
        let played: f64 = played.map(|[l, r]| l * l + r * r).sum();
        let heard: f64 = self.mic.iter().map(|x| x * x).sum();
        self.model = Some(Box::new(Aligned {
            room: Room::new((heard / played.max(1e-9)).clamp(1e-4, 1e2)),
            lag,
            done: first,
            echo: VecDeque::new(),
            ahead: Vec::new(),
        }));
        self.follow(reference, base);
    }

    /// Learn from what was heard, and predict up to the newest sample.
    fn follow(&mut self, reference: &Reference, base: i64) {
        let Some(model) = self.model.as_deref_mut() else {
            return;
        };
        let oldest = self.tick - self.mic.len() as i64;
        if model.done < oldest {
            // The reference did not arrive for a while.
            model.done = oldest;
            model.echo.clear();
        }
        loop {
            let from = base + model.done - model.lag + MARGIN - HOP as i64;
            let waiting = (self.tick - model.done).min(HOP as i64);
            // On a slow network the microphone can be ahead of the song.
            model.ahead.clear();
            if from + HOP as i64 + waiting - MARGIN > reference.end {
                return;
            }
            let now = [0, 1].map(|side| {
                let sample = |i| reference.at(from + i).unwrap_or_default()[side];
                model.room.forward((0..STEP as i64).map(sample))
            });
            let echo = model.room.predict(&now);
            if waiting < HOP as i64 || from + STEP as i64 > reference.end {
                model.ahead = echo;
                return;
            }
            let heard = (model.done - oldest) as usize;
            let mic = self.mic.iter().skip(heard).take(HOP).copied();
            model
                .room
                .learn(now, mic.zip(&echo).map(|(mic, echo)| mic - echo));
            model.echo.extend(echo);
            let surplus = model.echo.len().saturating_sub(KEPT);
            model.echo.drain(..surplus);
            model.done += HOP as i64;
            self.rest.update(&model.room);
        }
    }

    /// Take the predicted echo out of the block that ends now.
    fn subtract(&mut self, block: &mut [f32]) {
        let raw = block.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>();
        let Some(model) = &self.model else {
            return;
        };
        let ratio = REFERENCE_HZ as f64 / f64::from(self.rate);
        // Middle of the first sample, counted in samples of the reference.
        let start = (self.elapsed as f64 - block.len() as f64 + 0.5) * ratio - 0.5;
        let first = start.floor() as i64 - 1;
        let size = (block.len() as f64 * ratio) as i64 + 5;
        let echo: Vec<_> = (first..first + size).map(|t| model.at(t)).collect();
        let cleaned = block.iter().enumerate().map(|(i, x)| {
            let at = start + i as f64 * ratio - first as f64;
            let k = at as usize;
            let t = at - k as f64;
            // Catmull-Rom spline. A straight line would leave the higher tones.
            let [a, b, c, d] = [echo[k - 1], echo[k], echo[k + 1], echo[k + 2]];
            let bend = 2. * a - 5. * b + 4. * c - d + t * (3. * (b - c) + d - a);
            x - (b + 0.5 * t * (c - a + t * bend)) as f32
        });
        let cleaned: Vec<f32> = cleaned.collect();
        if cleaned.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() < raw {
            block.copy_from_slice(&cleaned);
        }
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
        let data = stimulus(80000);
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        let mut error = 0.;
        let mut power = 0.;
        for start in (0..80000).step_by(512).take(156) {
            reference.push(start as i64, &data[start..start + 512]);
            let voice = |i: usize| {
                if i > 48000 {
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
            if start > 48000 {
                for (j, &x) in mic.iter().enumerate() {
                    error += (x - voice(start + j)).powi(2);
                    power += voice(start + j).powi(2);
                }
            }
        }
        assert!((echo.delay_ms().unwrap() - 120.).abs() < 1.);
        assert!(error < power * 0.05, "{error} {power}");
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
        // A sudden beginning would tell the delay.
        let loudness = |i: usize| 12000. * (i as f64 / 24000.).min(1.);
        let data: Vec<_> = (0..48000)
            .map(|i| [(loudness(i) * (i as f64 * 0.137).sin()) as i16; 2])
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
                assert!(echo.rest().is_none());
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

    /// The answer of a living room: noise that fades within 0.4 s and holds ten times the
    /// energy of the direct sound, because the singer holds the microphone away.
    fn living_room(seed: u32) -> Vec<f64> {
        let mut state = seed;
        (0..REFERENCE_HZ * 2 / 5)
            .map(|i| {
                state = state.wrapping_mul(1664525).wrapping_add(1013904223);
                let noise = f64::from(state >> 16) / 32768. - 1.;
                let direct = if i == 0 { 0.1 } else { 0. };
                direct + 0.03 * noise * (-6.9 * i as f64 / (0.4 * REFERENCE_HZ as f64)).exp()
            })
            .collect()
    }

    fn convolved(sound: Vec<f64>, response: Vec<f64>) -> Vec<f64> {
        let size = (sound.len() + response.len()).next_power_of_two();
        let plan = Plan::new(size);
        let [a, b] = [sound, response].map(|x| {
            let mut bins: Vec<_> = x.into_iter().map(|re| Complex { re, im: 0. }).collect();
            bins.resize(size, Complex::default());
            plan.run(&mut bins);
            bins
        });
        let product = a.into_iter().zip(b).map(|(a, b)| conjugate(times(a, b)));
        let mut bins: Vec<_> = product.collect();
        plan.run(&mut bins);
        bins.iter().map(|b| b.re / size as f64).collect()
    }

    /// Version 1.4 knew four reflections. That is a fifth of the sound in a real room, so it
    /// neither found the delay there nor took anything away.
    #[test]
    fn a_room_full_of_reflections_is_learned_while_somebody_sings() {
        let seconds = 12;
        let data = stimulus(REFERENCE_HZ * seconds);
        let delay = 1600;
        let mut heard = vec![0.; data.len()];
        for (side, seed) in [5, 77].into_iter().enumerate() {
            let sound = data.iter().map(|frame| f64::from(frame[side]) / 32768.);
            let echo = convolved(sound.collect(), living_room(seed));
            for (heard, echo) in heard[delay..].iter_mut().zip(echo) {
                *heard += echo;
            }
        }
        let voice = |i: usize| {
            let t = i as f64 / REFERENCE_HZ as f64;
            let sings = t % 2. < 1.4;
            let phase = std::f64::consts::TAU * (196. * t + 0.6 * (5. * t).sin());
            let partials = (1..9).map(|h| (phase * f64::from(h)).sin() / f64::from(h));
            if sings {
                0.05 * partials.sum::<f64>()
            } else {
                0.
            }
        };
        let mut reference = Reference::default();
        let mut echo = Echo::default();
        let (mut before, mut after) = (0., 0.);
        for start in (0..data.len() - HOP).step_by(HOP) {
            reference.push(start as i64, &data[start..start + HOP]);
            let sound = start..start + HOP;
            let mut mic: Vec<_> = sound
                .clone()
                .map(|i| (heard[i] + voice(i)) as f32)
                .collect();
            let end_ms = (start + HOP) as f64 / PER_MS;
            echo.process(&reference, REFERENCE_HZ as u32, end_ms, HOP, &mut mic);
            if start > REFERENCE_HZ * 6 {
                before += heard[sound.clone()].iter().map(|x| x * x).sum::<f64>();
                let rest = mic.iter().zip(sound).map(|(x, i)| f64::from(*x) - voice(i));
                after += rest.map(|x| x * x).sum::<f64>();
            }
        }
        let found = echo.delay_ms().expect("the loudspeakers are found");
        assert!((found - 100.).abs() < 15., "{found} ms");
        assert!(
            after < before * 0.1,
            "{:.1} dB",
            10. * f64::log10(before / after)
        );
        assert!(echo.rest().is_some());
    }
}
