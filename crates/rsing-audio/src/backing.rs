//! Append-only song-time blocks. The producer owns all allocation and decoding.
//! Once published, samples are immutable until the last player releases them.

use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Arc, OnceLock,
};

struct Block {
    instrumental: Box<[f32]>,
    vocals: Option<Box<[f32]>>,
}

/// What is available at the current output frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VocalSource {
    #[default]
    Off,
    StereoCenter,
    Preparing,
    Separated,
    Supplied,
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VocalStatus {
    pub source: VocalSource,
    /// The slider target, including the temporary K override.
    pub level: i64,
}

impl Default for VocalStatus {
    fn default() -> Self {
        Self {
            source: VocalSource::Off,
            level: 100,
        }
    }
}

pub struct Backing {
    supplied: AtomicBool,
    failed: AtomicBool,
    blocks: Vec<OnceLock<Block>>,
    channels: usize,
    rate: usize,
    frames: usize,
    ready: AtomicUsize,
}

impl Backing {
    pub fn new(audio: &crate::DecodedAudio) -> Self {
        let rate = audio.sample_rate.max(1) as usize;
        let frames = audio.frames();
        Self {
            frames,
            rate,
            channels: audio.channels,
            ready: AtomicUsize::new(0),
            supplied: AtomicBool::new(false),
            failed: AtomicBool::new(false),
            blocks: (0..frames.div_ceil(rate))
                .map(|_| OnceLock::new())
                .collect(),
        }
    }

    pub(crate) fn matches(&self, audio: &crate::DecodedAudio) -> bool {
        self.channels == audio.channels
            && self.rate == audio.sample_rate as usize
            && self.frames == audio.frames()
    }
    pub fn mark_supplied(&self) {
        self.supplied.store(true, Ordering::Release);
    }

    pub fn mark_failed(&self) {
        self.failed.store(true, Ordering::Release);
    }

    /// Nothing came of it, and nothing will. The song is then treated as one without a backing.
    pub(crate) fn is_lost(&self) -> bool {
        self.failed.load(Ordering::Acquire) && self.ready_frames() == 0
    }

    fn source_at(&self, frame: usize) -> VocalSource {
        if frame < self.ready_frames() {
            if self.supplied.load(Ordering::Acquire) {
                VocalSource::Supplied
            } else {
                VocalSource::Separated
            }
        } else if self.failed.load(Ordering::Acquire) {
            VocalSource::Unavailable
        } else {
            VocalSource::Preparing
        }
    }

    pub fn ready_frames(&self) -> usize {
        self.ready.load(Ordering::Acquire)
    }

    /// The one producer publishes complete seconds, then the short last block.
    pub fn publish(&self, instrumental: Vec<f32>, vocals: Option<Vec<f32>>) -> bool {
        let pos = self.ready_frames();
        let size = self.rate.min(self.frames - pos);
        let valid = |v: &[f32]| v.len() == size * self.channels && v.iter().all(|s| s.is_finite());
        if size == 0 || !valid(&instrumental) || vocals.as_ref().is_some_and(|v| !valid(v)) {
            return false;
        }
        let block = Block {
            instrumental: instrumental.into_boxed_slice(),
            vocals: vocals.map(Vec::into_boxed_slice),
        };
        if self.blocks[pos / self.rate].set(block).is_err() {
            return false;
        }
        self.ready.store(pos + size, Ordering::Release);
        true
    }
}

#[derive(Clone, Default)]
pub(crate) struct Blend {
    pub track: Option<Arc<Backing>>,
    pub reduction: f32,
    mix: f32,
    voice: f32,
}

impl Blend {
    /// Whether the song has a backing, or may still get one.
    pub(crate) fn backed(&self) -> bool {
        self.track.as_ref().is_some_and(|track| !track.is_lost())
    }

    pub(crate) fn mixing(&self) -> bool {
        self.mix > 0.
    }

    pub(crate) fn status(&self, frame: usize, mute: bool) -> VocalStatus {
        let source = match &self.track {
            Some(t) => t.source_at(frame),
            None if mute => VocalSource::StereoCenter,
            None => VocalSource::Off,
        };
        let level = if mute {
            0
        } else {
            ((1. - self.reduction) * 100.).round() as i64
        };
        VocalStatus { source, level }
    }

    /// Mix before the player's single volume/swell ramp. If the producer
    /// falls behind, return to the original before reaching the last block.
    pub fn render(&mut self, out: &mut [f32], original: &[f32], first: usize, mute: bool) {
        let out = &mut out[..original.len()];
        out.copy_from_slice(original);
        let Some(track) = &self.track else { return };
        let level = if mute { 0.0 } else { 1.0 - self.reduction };
        if level == 1.0 && self.mix == 0.0 {
            return;
        }
        let ready = track.ready_frames();
        let step = 1.0 / (0.060 * track.rate as f32).max(1.0);
        let channels = track.channels;
        for (i, dst) in out.chunks_exact_mut(channels).enumerate() {
            let at = first + i;
            if at >= ready {
                self.mix = 0.0;
                self.voice = 0.0;
                break;
            }
            let Some(block) = track.blocks[at / track.rate].get() else {
                break;
            };
            let k = (at % track.rate) * channels;
            let availability = if ready == track.frames {
                1.0
            } else {
                ((ready - at - 1) as f32 * step).min(1.0)
            };
            // A standalone instrumental has no independently adjustable voice.
            // Crossfade it with the original. With both files use their own balance.
            let (amount, vocal) = if level == 1.0 {
                (0.0, 0.0)
            } else if block.vocals.is_some() {
                (availability, level * availability)
            } else {
                ((1.0 - level) * availability, 0.0)
            };
            self.mix += (amount - self.mix).clamp(-step, step);
            self.voice += (vocal - self.voice).clamp(-step, step);
            for (c, sample) in dst.iter_mut().enumerate() {
                *sample += self.mix * (block.instrumental[k + c] - *sample);
                if let Some(v) = &block.vocals {
                    *sample += self.voice * v[k + c];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn track() -> Arc<Backing> {
        Arc::new(Backing::new(&crate::DecodedAudio {
            channels: 1,
            sample_rate: 1000,
            samples: vec![1.; 1500],
        }))
    }
    #[test]
    fn vocal_status_tracks_readiness_and_the_current_mix() {
        let t = track();
        let b = Blend {
            track: Some(t.clone()),
            reduction: 0.65,
            ..Default::default()
        };
        assert_eq!(
            b.status(0, false),
            VocalStatus {
                source: VocalSource::Preparing,
                level: 35
            }
        );
        t.mark_supplied();
        assert!(t.publish(vec![0.; 1000], None));
        assert_eq!(b.status(20, false).source, VocalSource::Supplied);
        assert_eq!(b.status(20, true).level, 0);
        assert_eq!(b.status(1000, false).source, VocalSource::Preparing);
        t.mark_failed();
        assert_eq!(b.status(1100, false).source, VocalSource::Unavailable);
        assert_eq!(b.status(20, false).source, VocalSource::Supplied);
    }

    #[test]
    fn late_blocks_fade_to_the_original_and_follow_seeks() {
        let t = track();
        let mut b = Blend {
            track: Some(t.clone()),
            reduction: 1.,
            ..Default::default()
        };
        let mut out = [0.; 100];
        b.render(&mut out, &[1.; 100], 0, false);
        assert_eq!(out, [1.; 100]);
        assert!(!t.publish(vec![f32::NAN; 1000], None));
        assert!(t.publish(vec![0.; 1000], None));
        b.render(&mut out, &[1.; 100], 0, false);
        assert!(out[0] > 0.95 && out[99] < 0.001);
        b.render(&mut out, &[1.; 100], 920, false);
        assert!(out[0] < 0.001 && out[79] > 0.99 && out[99] == 1.);
        assert!(t.publish(vec![0.3; 500], None));
        b.render(&mut out, &[1.; 100], 1200, false);
        assert!((out[99] - 0.3).abs() < 0.001);
        b.render(&mut out, &[1.; 100], 200, false);
        assert!(out[99] < 0.001);
    }
    #[test]
    fn split_tracks_mix_on_the_same_frame_and_restore_master() {
        let t = track();
        assert!(t.publish(vec![0.2; 1000], Some(vec![0.4; 1000])));
        let mut b = Blend {
            track: Some(t),
            reduction: 0.5,
            ..Default::default()
        };
        let mut out = [0.; 100];
        for (mute, expected) in [(false, 0.4), (true, 0.2), (false, 0.4)] {
            b.render(&mut out, &[0.9; 100], 0, mute);
            assert!((out[99] - expected).abs() < 0.001);
        }
        b.reduction = 0.;
        b.render(&mut out, &[0.9; 100], 0, false);
        assert_eq!(out[99], 0.9);
    }
}

#[cfg(test)]
mod preview_tests {
    use super::*;
    #[test]
    fn vocal_footer_needs_available_and_rendered_samples() {
        let mut player = crate::AudioPlayer::new(None);
        player.load_decoded(Arc::new(crate::DecodedAudio {
            sample_rate: 1000,
            channels: 2,
            samples: vec![0.8; 4000],
        }));
        let t = player.attach_backing().unwrap();
        player.set_vocal_level(50);
        let hidden = || assert_eq!(player.active_vocal_status(), VocalStatus::default());
        let feed = || {
            player
                .core()
                .lock()
                .unwrap()
                .consume(&mut [0.; 200], 1000, 2, player.clock());
        };
        hidden();
        feed();
        hidden();
        assert!(t.publish(vec![0.; 2000], None));
        hidden();
        feed();
        assert_eq!(player.active_vocal_status().source, VocalSource::Separated);
        player.set_vocal_level(100);
        hidden();
        player.set_vocal_level(40);
        player.seek(1400.);
        hidden();
        t.mark_failed();
        hidden();
        assert_eq!(player.vocal_status().source, VocalSource::Unavailable);
    }

    /// Without a backing `K` and the level have to work as in a song that never asked for one.
    #[test]
    fn a_lost_backing_gives_the_song_back_to_the_stereo_filter() {
        let mut player = crate::AudioPlayer::new(None);
        // The voice is in the middle, the band on one side.
        let frames = (0..48_000).flat_map(|i| {
            let voice = (i as f32 * 0.13).sin() * 0.4;
            [voice + 0.2, voice - 0.2]
        });
        player.load_decoded(Arc::new(crate::DecodedAudio {
            sample_rate: 48_000,
            channels: 2,
            samples: frames.collect(),
        }));
        let track = player.attach_backing().unwrap();
        assert!(player.set_without_voice(true));
        let voice_left = || {
            let mut out = vec![0.0; 9_600];
            let core = player.core();
            let mut core = core.lock().unwrap();
            core.consume(&mut out, 48_000, 2, player.clock());
            let late = out[7_200..].chunks_exact(2).map(|f| (f[0] - 0.2).abs());
            late.fold(0.0, f32::max)
        };
        assert!(voice_left() > 0.3, "it may still come");
        track.mark_failed();
        assert!(voice_left() < 0.1, "the filter takes over");
        let source = player.active_vocal_status().source;
        assert_eq!(source, VocalSource::StereoCenter);
    }

    #[test]
    fn a_song_in_mono_with_a_lost_backing_has_nothing_to_take_away() {
        let mut player = crate::AudioPlayer::new(None);
        player.load_decoded(Arc::new(crate::DecodedAudio {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.5; 1000],
        }));
        let track = player.attach_backing().unwrap();
        assert!(player.set_without_voice(true));
        track.mark_failed();
        assert!(!player.set_without_voice(true));
        assert_eq!(player.vocal_status().source, VocalSource::Unavailable);
    }

    #[test]
    fn demucs_preview_switches_without_seeking() {
        let audio = Arc::new(crate::DecodedAudio {
            sample_rate: 1000,
            channels: 1,
            samples: vec![0.8; 1000],
        });
        let track = Arc::new(Backing::new(&audio));
        let mut player = crate::AudioPlayer::new(None);
        assert!(!player.load_trial(audio.clone(), track.clone()));
        assert!(track.publish(vec![0.2; 1000], None));
        assert!(player.load_trial(audio, track));
        for (i, (level, value)) in [(100, 0.8), (0, 0.2), (100, 0.8)].into_iter().enumerate() {
            player.set_vocal_level(level);
            let mut out = [0.; 100];
            player
                .core()
                .lock()
                .unwrap()
                .consume(&mut out, 1000, 1, player.clock());
            assert_eq!(player.core().lock().unwrap().frame_pos(), 100 * (i + 1));
            assert!((out[99] - value).abs() < 0.001);
        }
    }
}
