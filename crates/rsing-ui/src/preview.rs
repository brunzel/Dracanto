//! Pure timing model for the song-selection audio/video preview.
//!
//! Heavy media work stays at the application edge; this module makes hover
//! debounce and fade behavior deterministic and headless-testable.

pub const PREVIEW_LENGTH_MS: f64 = 20_000.0;
pub const AUDIO_DEBOUNCE_MS: f64 = 250.0;
pub const VIDEO_DEBOUNCE_MS: f64 = 500.0;
pub const VIDEO_BLEND_MS: f64 = 500.0;
pub const AUDIO_FADE_MS: f64 = 750.0;

/// Return `(start_ms, end_ms)` for a preview that continues to EOF.
/// `#PREVIEWSTART` wins over the one-third fallback, but the start is clamped
/// so at least 20 seconds remain when the source is long enough.
pub fn compute_preview_window(preview_start_sec: Option<f64>, duration_ms: f64) -> (f64, f64) {
    if !duration_ms.is_finite() || duration_ms <= 0.0 {
        return (0.0, PREVIEW_LENGTH_MS);
    }
    let requested = preview_start_sec
        .filter(|v| v.is_finite())
        .map_or(duration_ms / 3.0, |seconds| seconds * 1000.0);
    let start = requested
        .max(0.0)
        .min((duration_ms - PREVIEW_LENGTH_MS).max(0.0));
    (start, duration_ms)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PreviewRequests {
    pub audio: bool,
    pub video: bool,
}

/// Hover/debounce/fade state for one selected song.
#[derive(Clone, Debug, Default)]
pub struct PreviewTimeline {
    hover_ms: f64,
    audio_requested: bool,
    video_requested: bool,
    audio_active: bool,
    video_active: bool,
    audio_elapsed_ms: f64,
    video_elapsed_ms: f64,
}

impl PreviewTimeline {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Advance hover/fades and emit each load request exactly once.
    pub fn tick(&mut self, dt_ms: f64) -> PreviewRequests {
        let dt_ms = if dt_ms.is_finite() {
            dt_ms.max(0.0)
        } else {
            0.0
        };
        self.hover_ms += dt_ms;
        if self.audio_active {
            self.audio_elapsed_ms += dt_ms;
        }
        if self.video_active {
            self.video_elapsed_ms = (self.video_elapsed_ms + dt_ms).min(VIDEO_BLEND_MS);
        }

        let audio = !self.audio_requested && self.hover_ms >= AUDIO_DEBOUNCE_MS;
        let video = !self.video_requested && self.hover_ms >= VIDEO_DEBOUNCE_MS;
        self.audio_requested |= audio;
        self.video_requested |= video;
        PreviewRequests { audio, video }
    }

    pub fn activate_audio(&mut self) {
        self.audio_active = true;
        self.audio_elapsed_ms = 0.0;
    }

    pub fn deactivate_audio(&mut self) {
        self.audio_active = false;
        self.audio_elapsed_ms = 0.0;
    }

    pub fn activate_video(&mut self) {
        self.video_active = true;
        self.video_elapsed_ms = 0.0;
    }

    /// The sound swells for `fade_ms`, usually [`AUDIO_FADE_MS`].
    pub fn audio_gain(&self, fade_ms: f64) -> f32 {
        if self.audio_active {
            // The first block is silent in any case, so nothing cracks.
            (self.audio_elapsed_ms / fade_ms.max(1.0)).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }

    pub fn video_alpha(&self) -> f32 {
        if self.video_active {
            (self.video_elapsed_ms / VIDEO_BLEND_MS).clamp(0.0, 1.0) as f32
        } else {
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_window_follows_the_start_tag_and_the_length() {
        assert_eq!(compute_preview_window(None, 90_000.0), (30_000.0, 90_000.0));
        assert_eq!(
            compute_preview_window(Some(12.5), 90_000.0),
            (12_500.0, 90_000.0)
        );
        assert_eq!(
            compute_preview_window(Some(89.0), 90_000.0),
            (70_000.0, 90_000.0)
        );
        assert_eq!(compute_preview_window(None, 8_000.0), (0.0, 8_000.0));
        assert_eq!(compute_preview_window(None, 0.0), (0.0, 20_000.0));
    }

    #[test]
    fn requests_fire_once_at_separate_debounce_times() {
        let mut timeline = PreviewTimeline::default();
        assert_eq!(timeline.tick(249.0), PreviewRequests::default());
        assert_eq!(
            timeline.tick(1.0),
            PreviewRequests {
                audio: true,
                video: false
            }
        );
        assert_eq!(timeline.tick(249.0), PreviewRequests::default());
        assert_eq!(
            timeline.tick(1.0),
            PreviewRequests {
                audio: false,
                video: true
            }
        );
        assert_eq!(timeline.tick(1000.0), PreviewRequests::default());
    }

    #[test]
    fn activation_fades_and_reset_invalidates_timing() {
        let mut timeline = PreviewTimeline::default();
        timeline.tick(500.0);
        timeline.activate_audio();
        timeline.activate_video();
        timeline.tick(250.0);
        assert!((timeline.audio_gain(AUDIO_FADE_MS) - 1.0 / 3.0).abs() < 0.001);
        assert!((timeline.video_alpha() - 0.5).abs() < 0.001);
        timeline.tick(1000.0);
        assert_eq!(timeline.audio_gain(AUDIO_FADE_MS), 1.0);
        assert_eq!(timeline.video_alpha(), 1.0);

        timeline.reset();
        assert_eq!(timeline.audio_gain(AUDIO_FADE_MS), 0.0);
        assert_eq!(timeline.video_alpha(), 0.0);
        assert_eq!(timeline.tick(249.0), PreviewRequests::default());
    }
}
