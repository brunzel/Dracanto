//! Bounded tap of the song after mixing. Only the game thread allocates.
use std::sync::atomic::{AtomicU32, Ordering};

const RATE: u64 = 16_000;
const LIMIT: usize = 4096;
static NEXT: AtomicU32 = AtomicU32::new(1);

/// Stereo PCM at 16 kHz, indexed in the song's own time.
pub struct PlaybackReference {
    pub epoch: u32,
    pub first: i64,
    pub frames: Vec<[i16; 2]>,
}

pub(crate) struct Tap {
    epoch: u32,
    revision: Option<u64>,
    expected: usize,
    tick: u64,
    sum: [f32; 2],
    count: usize,
    frames: Vec<[i16; 2]>,
}

impl Default for Tap {
    fn default() -> Self {
        Self {
            epoch: 0,
            revision: None,
            expected: 0,
            tick: 0,
            sum: [0.; 2],
            count: 0,
            frames: Vec::with_capacity(LIMIT),
        }
    }
}

impl Tap {
    /// Start a fresh reference epoch without allocating in the callback.
    pub fn reset(&mut self) {
        self.revision = None;
        self.frames.clear();
        self.epoch = 0;
        self.tick = 0;
    }

    pub fn push(
        &mut self,
        revision: u64,
        first: usize,
        rate: u32,
        channels: usize,
        samples: &[f32],
    ) {
        let rate = u64::from(rate);
        if rate < RATE || channels == 0 {
            return;
        }
        if self.revision != Some(revision) || first != self.expected {
            self.frames.clear();
            self.epoch = NEXT.fetch_add(1, Ordering::Relaxed);
            self.revision = Some(revision);
            self.expected = first;
            self.tick = first as u64 * RATE / rate;
            self.sum = [0.; 2];
            self.count = 0;
        }
        for frame in samples.chunks_exact(channels) {
            self.sum[0] += frame[0];
            self.sum[1] += frame[1.min(channels - 1)];
            self.count += 1;
            self.expected += 1;
            if self.expected as u64 * RATE >= (self.tick + 1) * rate {
                if self.frames.len() == LIMIT {
                    self.frames.clear();
                }
                self.frames
                    .push(self.sum.map(|x| (x * (32767. / self.count as f32)) as i16));
                self.tick += 1;
                self.count = 0;
                self.sum = [0.; 2];
            }
        }
    }

    pub fn take(&mut self) -> PlaybackReference {
        let first = self.tick as i64 - self.frames.len() as i64;
        PlaybackReference {
            epoch: self.epoch,
            first,
            frames: self.frames.drain(..).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tap_keeps_phase_across_callbacks_but_discards_old_audio_on_seek() {
        let mut tap = Tap::default();
        for i in 0..100 {
            tap.push(1, 441 * i, 44100, 1, &[0.5; 441]);
        }
        let a = tap.take();
        assert_eq!(a.first + a.frames.len() as i64, 16000);
        assert!(a.frames.len() <= LIMIT);
        assert_eq!(a.frames[0], [16383; 2]);
        tap.push(1, 44100, 44100, 1, &[0.5; 200]);
        tap.push(2, 48000, 48000, 2, &[1., -1., 1., -1., 1., -1.]);
        let b = tap.take();
        assert_ne!(a.epoch, b.epoch);
        assert_eq!(b.first, 16000);
        assert_eq!(b.frames, [[32767, -32767]]);
    }
}
