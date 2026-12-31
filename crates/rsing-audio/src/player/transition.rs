//! A pause changes the final speaker mix, including the clicks and backing.
//! Count device frames so callback size and conversion lookahead do not
//! change either end of the fade.

pub(super) struct Fade {
    from: f32,
    to: f32,
    ms: f32,
    elapsed: usize,
    pub level: f32,
}

impl Fade {
    pub fn new(from: f32, to: f32, ms: f32) -> Self {
        Self {
            from,
            to,
            ms,
            elapsed: 0,
            level: from,
        }
    }

    pub fn leaving(&self) -> bool {
        self.to == 0.0
    }

    /// Return true when the target has been reached, including mid-block.
    pub fn apply(&mut self, data: &mut [f32], rate: u32, channels: usize) -> bool {
        let total = ((self.ms as f64 * rate as f64 / 1000.0).round() as usize).max(2);
        let left = total
            .saturating_sub(self.elapsed)
            .min(data.len() / channels);
        let (ramp, rest) = data.split_at_mut(left * channels);
        for frame in ramp.chunks_exact_mut(channels) {
            let t = self.elapsed as f32 / (total - 1) as f32;
            self.level = self.from + (self.to - self.from) * (t * t * (3.0 - 2.0 * t));
            for sample in frame {
                *sample *= self.level;
            }
            self.elapsed += 1;
        }
        if self.leaving() {
            rest.fill(0.0);
        }
        self.elapsed >= total
    }
}

/// A quick resume can cut a fade-out in the middle of a waveform. Let its
/// last value decay for 2 ms over the new sound. No old song frames are read
/// and the new clock starts on the very first frame.
#[derive(Default)]
pub(super) struct Edge {
    // Per output channel: last sample and the value at the cut.
    samples: Vec<(f32, f32)>,
    remaining: usize,
}

impl Edge {
    pub fn new(channels: usize) -> Self {
        // A mono source can also fill both front speakers. Additional
        // channels beyond the source are silent in the channel adapter.
        Self {
            samples: vec![(0.0, 0.0); channels.max(2)],
            remaining: 0,
        }
    }

    pub fn finish(&mut self, data: &mut [f32], rate: u32, channels: usize, entering: bool) {
        let length = (rate as usize / 500).max(1);
        if entering {
            self.remaining = length;
            for (last, cut) in &mut self.samples {
                *cut = *last;
            }
        }
        for frame in data.chunks_exact_mut(channels).take(self.remaining) {
            let share = self.remaining as f32 / length as f32;
            for (sample, (_, cut)) in frame.iter_mut().zip(&self.samples) {
                *sample += cut * share;
            }
            self.remaining -= 1;
        }
        if let Some(frame) = data.chunks_exact(channels).next_back() {
            for (sample, (last, _)) in frame.iter().zip(&mut self.samples) {
                *last = *sample;
            }
        }
    }
}
