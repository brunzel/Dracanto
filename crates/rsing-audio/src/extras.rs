//! What the output adds to a song or takes out of it while it plays: the voice
//! in the middle of a stereo recording, and clicks for the rhythm.
//!
//! Both work on the block that the callback is about to hand out. Neither moves
//! the clock, reaches the visualizer or allocates.

use std::f64::consts::TAU;
use std::sync::Arc;

/// Song plus clicks can go above full scale only for a song that is mastered up
/// to it, for a few milliseconds.
const CLICK_LEVEL: f64 = 0.25;
const CLICK_MS: f64 = 14.0;
const CLICK_HZ: f64 = 1_800.0;

/// Time in which the voice goes and comes back.
const VOICE_FADE_MS: f32 = 60.0;
/// The bass stands in the middle as well. What lies below this stays.
const BASS_HZ: f32 = 120.0;

/// One click, `since_ms` after its start.
fn click(since_ms: f64) -> f64 {
    let fade = 1.0 - since_ms / CLICK_MS;
    CLICK_LEVEL * (TAU * CLICK_HZ * since_ms / 1000.0).sin() * fade * fade
}

#[derive(Clone, Default)]
pub(crate) struct Extras {
    /// The voice is meant to be gone.
    pub without_voice: bool,
    pub blend: crate::backing::Blend,
    /// How far it is gone, 0 to 1.
    removed: f32,
    /// Two filters in a row that keep the bass of the middle.
    bass: [f32; 2],
    /// Places of the clicks in the song in ascending order.
    clicks_ms: Option<Arc<[f64]>>,
    /// Loudness of the clicks at the end of the last block.
    click_gain: f32,
}

impl Extras {
    /// Returns the old clicks, so that the caller frees them after unlocking.
    #[must_use]
    pub fn set_clicks(&mut self, clicks_ms: Option<Arc<[f64]>>) -> Option<Arc<[f64]>> {
        std::mem::replace(&mut self.clicks_ms, clicks_ms)
    }

    fn target(&self) -> f32 {
        if self.without_voice {
            1.0
        } else {
            self.blend.reduction
        }
    }

    /// The status in the pause menu includes the requested level even if a
    /// backing is still loading. The stage shows only an audible reduction.
    pub fn status(&self, frame: usize, stereo: bool, playing: bool) -> crate::VocalStatus {
        use crate::VocalSource::*;
        let mut status = self.blend.status(frame, self.without_voice);
        if stereo && !self.blend.backed() {
            status.source = StereoCenter;
        }
        let applied = match status.source {
            StereoCenter => self.removed > 0.,
            Separated | Supplied => self.blend.mixing(),
            Off | Unavailable | Preparing => false,
        };
        if playing && (status.level == 100 || !applied) {
            return crate::VocalStatus::default();
        }
        status
    }

    /// The same choices for the next song or the next stream.
    pub fn renewed(&self) -> Self {
        Self {
            without_voice: self.without_voice,
            blend: self.blend.clone(),
            removed: self.target(),
            bass: [0.0; 2],
            clicks_ms: self.clicks_ms.clone(),
            click_gain: 0.0,
        }
    }

    /// `out` holds the frames from `first` on. `loud` is the share of the
    /// loudness that the clicks may reach by its end: 0 while a sound ends.
    pub fn apply(
        &mut self,
        out: &mut [f32],
        channels: usize,
        sample_rate: u32,
        first: usize,
        loud: f32,
    ) {
        if channels == 0 || sample_rate == 0 {
            return;
        }
        if self.blend.backed() {
            // If it is lost later, the voice goes slowly.
            self.removed = 0.0;
        } else if channels == 2 && (self.target() > 0.0 || self.removed > 0.0) {
            self.remove_voice(out, sample_rate);
        }
        self.add_clicks(out, channels, sample_rate, first, loud);
    }

    /// What both sides share is taken away. Both loudspeakers then play the
    /// same, because the difference would cancel itself on a mono output.
    fn remove_voice(&mut self, out: &mut [f32], sample_rate: u32) {
        let step = 1000.0 / (VOICE_FADE_MS * sample_rate as f32);
        let keep = 1.0 - (-std::f32::consts::TAU * BASS_HZ / sample_rate as f32).exp();
        let target = self.target();
        for frame in out.chunks_exact_mut(2) {
            self.removed += (target - self.removed).clamp(-step, step);
            let (left, right) = (frame[0], frame[1]);
            self.bass[0] += keep * ((left + right) * 0.5 - self.bass[0]);
            self.bass[1] += keep * (self.bass[0] - self.bass[1]);
            let without = (left - right) * 0.5 + self.bass[1];
            // This way both sides are exactly the same once the voice is gone.
            let rest = 1.0 - self.removed;
            frame[0] = left * rest + without * self.removed;
            frame[1] = right * rest + without * self.removed;
        }
        if self.removed <= 0.0 {
            self.bass = [0.0; 2];
        }
        // A filter that runs out would end in numbers that compute slowly.
        self.bass = self.bass.map(|b| if b.abs() < 1e-15 { 0.0 } else { b });
    }

    fn add_clicks(
        &mut self,
        out: &mut [f32],
        channels: usize,
        sample_rate: u32,
        first: usize,
        loud: f32,
    ) {
        let from = std::mem::replace(&mut self.click_gain, loud);
        let Some(clicks) = &self.clicks_ms else {
            return;
        };
        let frames = out.len() / channels;
        let per_ms = sample_rate as f64 / 1000.0;
        let ring = (CLICK_MS * per_ms) as usize;
        let frame_of = |ms: f64| (ms * per_ms).round() as usize;
        let end = first + frames;
        let next = clicks.partition_point(|ms| frame_of(*ms) + ring <= first);
        for (i, ms) in clicks.iter().enumerate().skip(next) {
            let start = frame_of(*ms);
            if start >= end {
                break;
            }
            // Of clicks that follow each other closely, the last one rings on.
            let over = clicks.get(i + 1).map_or(usize::MAX, |ms| frame_of(*ms));
            for frame in start.max(first)..end.min(start + ring).min(over) {
                let share = (frame - first + 1) as f32 / frames as f32;
                let gain = from + (loud - from) * share;
                let sample = click((frame - start) as f64 / per_ms) as f32 * gain;
                for out in &mut out[(frame - first) * channels..][..channels] {
                    *out += sample;
                }
            }
        }
    }
}

/// Clicks in the order that the callback needs, without those that can never be
/// heard. Of several at the same place one stays.
pub(crate) fn in_order(mut clicks_ms: Vec<f64>) -> Option<Arc<[f64]>> {
    clicks_ms.retain(|ms| ms.is_finite() && *ms >= 0.0);
    clicks_ms.sort_by(f64::total_cmp);
    clicks_ms.dedup_by(|later, earlier| (*later - *earlier).abs() < 1.0);
    (!clicks_ms.is_empty()).then(|| clicks_ms.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(frames: usize, hz: f32) -> impl Iterator<Item = f32> {
        (0..frames).map(move |i| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin() * 0.5)
    }

    fn peak(samples: impl IntoIterator<Item = f32>) -> f32 {
        samples.into_iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    fn removed(mut stereo: Vec<f32>) -> Vec<f32> {
        let mut extras = Extras {
            without_voice: true,
            ..Extras::default()
        };
        for (i, block) in stereo.chunks_mut(2 * 500).enumerate() {
            extras.apply(block, 2, RATE, i * 500, 1.0);
        }
        // After the fade and the attack of the filter.
        stereo.split_off(2 * 9_600)
    }

    #[test]
    fn a_voice_in_the_middle_goes_and_the_sides_and_the_bass_stay() {
        let middle = |hz: f32| sine(24_000, hz).flat_map(|s| [s, s]).collect();
        assert!(peak(removed(middle(1_000.0))) < 0.02);
        assert!(peak(removed(middle(440.0))) < 0.05);
        assert!(peak(removed(middle(50.0))) > 0.35);
        let side = sine(24_000, 1_000.0).flat_map(|s| [s, 0.0]).collect();
        let heard = removed(side);
        assert!((peak(heard.iter().copied()) - 0.25).abs() < 0.01);
        // On a mono output the two loudspeakers must not cancel each other.
        assert!(heard.chunks(2).all(|frame| frame[0] == frame[1]));
    }

    #[test]
    fn stereo_slider_reduces_the_center_in_steps_and_restores_the_original() {
        let mut extras = Extras::default();
        let original: Vec<_> = sine(12000, 1000.).flat_map(|x| [x, x]).collect();
        for level in [100, 75, 50, 25, 0, 50, 100] {
            extras.blend.reduction = 1. - level as f32 / 100.;
            let mut heard = original.clone();
            extras.apply(&mut heard, 2, RATE, 0, 1.);
            let ratio = peak(heard[12000..].iter().copied()) / 0.5;
            assert!(
                (ratio - level as f32 / 100.).abs() < 0.02,
                "{level}: {ratio}"
            );
            let status = extras.status(100, true, true);
            assert_eq!(status.level, level);
            assert_eq!(
                status.source == crate::VocalSource::StereoCenter,
                level < 100
            );
            if level == 100 {
                assert_eq!(heard[12000..], original[12000..]);
            }
        }
        extras.blend.reduction = 0.25;
        assert_eq!(extras.renewed().removed, 0.25);
        assert_eq!(extras.status(0, false, true), crate::VocalStatus::default());
    }

    #[test]
    fn the_voice_fades_out_and_in_and_then_leaves_the_song_alone() {
        let mut extras = Extras::default();
        let mut block = vec![0.4; 200];
        extras.apply(&mut block, 2, RATE, 0, 1.0);
        assert_eq!(block, [0.4; 200]);
        extras.without_voice = true;
        let mut heard: Vec<f32> = Vec::new();
        for round in 0..200 {
            extras.without_voice = round < 100;
            let mut block = [0.4, -0.1].repeat(100);
            extras.apply(&mut block, 2, RATE, 0, 1.0);
            heard.extend(block.iter().step_by(2));
        }
        let step = heard.windows(2).map(|pair| (pair[1] - pair[0]).abs());
        assert!(step.fold(0.0, f32::max) < 0.002);
        let mut block = vec![0.4; 200];
        extras.apply(&mut block, 2, RATE, 0, 1.0);
        assert_eq!(block, [0.4; 200]);
        assert_eq!(extras.bass, [0.0; 2]);
        // One channel holds nothing that could be told apart.
        let mut mono = vec![0.4; 200];
        extras.without_voice = true;
        extras.apply(&mut mono, 1, RATE, 0, 1.0);
        assert_eq!(mono, [0.4; 200]);
    }

    #[test]
    fn clicks_ring_at_their_places_whatever_the_blocks_are() {
        let clicks = in_order(vec![30.0, 10.0, f64::NAN, -4.0, 10.2]);
        assert_eq!(clicks.as_deref(), Some(&[10.0, 30.0][..]));
        let ring = |sizes: &[usize]| {
            let mut extras = Extras::default();
            assert!(extras.set_clicks(clicks.clone()).is_none());
            extras.click_gain = 1.0;
            let mut out = vec![0.0; 2 * 4_800];
            let (mut first, mut block) = (0, 0);
            while first < 4_800 {
                let frames = sizes[block % sizes.len()].min(4_800 - first);
                let part = &mut out[2 * first..][..2 * frames];
                extras.apply(part, 2, RATE, first, 1.0);
                (first, block) = (first + frames, block + 1);
            }
            out
        };
        let whole = ring(&[4_800]);
        assert_eq!(ring(&[1, 256, 480, 77]), whole);
        assert!(whole[..=2 * 480].iter().all(|s| *s == 0.0));
        assert_eq!(whole[2 * 490], click(10.0 / 48.0) as f32);
        assert_eq!(whole[2 * 490], whole[2 * 490 + 1]);
        assert!(whole[2 * 1_440 + 2] != 0.0);
        assert!(whole[2 * 2_200..].iter().all(|s| *s == 0.0));
    }

    #[test]
    fn a_sound_that_ends_takes_its_click_along() {
        let mut extras = Extras::default();
        drop(extras.set_clicks(in_order(vec![0.0])));
        extras.click_gain = 1.0;
        let mut out = vec![0.0; 400];
        extras.apply(&mut out, 1, RATE, 0, 0.0);
        let rest = out[390..].iter().map(|s| s.abs()).fold(0.0, f32::max);
        assert!(rest < 0.01, "{rest}");
        // Nothing may be left over for the next block.
        let mut out = vec![0.0; 400];
        extras.apply(&mut out, 1, RATE, 400, 0.0);
        assert_eq!(out, [0.0; 400]);
    }

    #[test]
    fn a_new_stream_keeps_the_choices_and_starts_the_clicks_softly() {
        let mut extras = Extras {
            without_voice: true,
            click_gain: 1.0,
            ..Extras::default()
        };
        drop(extras.set_clicks(in_order(vec![5.0])));
        let next = extras.renewed();
        assert!(next.without_voice && next.removed == 1.0);
        assert!(next.clicks_ms.is_some() && next.click_gain == 0.0);
    }
}
