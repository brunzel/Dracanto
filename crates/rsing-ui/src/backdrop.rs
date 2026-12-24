//! The still picture behind a song that has no video, or none any more: where
//! it lies, how dark it is and how it appears.
use crate::motion::MotionPolicy;
use rsing_render::{DrawList, SCRIM};

/// Fading between background, still picture and video.
pub const FADE_MS: f64 = 600.0;
/// Going there and back.
const DRIFT_MS: f64 = 40_000.0;
const ZOOM: f32 = 0.03;
/// What the singing screen puts over every picture by itself.
pub const SCREEN_SCRIM: f32 = 0.24;

/// Rect that fills the stage with a `picture` of these proportions. It drifts
/// very slowly, and never shows an edge.
pub fn rect(picture: [u32; 2], w: f32, h: f32, time_ms: f64, policy: MotionPolicy) -> [f32; 4] {
    let [pw, ph] = picture.map(|side| side.max(1) as f32);
    let fill = (w / pw).max(h / ph);
    let phase = 0.5 - 0.5 * (time_ms / DRIFT_MS * std::f64::consts::TAU).cos();
    let grown = ZOOM * phase as f32 * policy.amplitude();
    let (width, height) = (pw * fill * (1.0 + grown), ph * fill * (1.0 + grown));
    // Growing leaves room on both sides; most of it goes to one of them.
    let drift = |full: f32, share: f32| full / (1.0 + grown) * grown * share;
    [
        (w - width) / 2.0 + drift(width, 0.35),
        (h - height) / 2.0 + drift(height, 0.2),
        width,
        height,
    ]
}

/// Darken the picture for notes and words, and more at the top, where the title
/// stands on it without a panel. Together with the layer of the singing screen
/// it takes 45 percent of the light, so that even a white picture is bearable.
pub fn shade(list: &mut DrawList, alpha: f32, w: f32, h: f32) {
    let dark = 1.0 - (1.0 - 0.45) / (1.0 - SCREEN_SCRIM);
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(dark * alpha));
    let (top, none) = (SCRIM.with_alpha(0.55 * alpha), SCRIM.with_alpha(0.0));
    list.gradient(0.0, 0.0, w, h * 0.2, 0.0, top, none, false);
}

/// Opacity of a layer that comes and goes softly.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fade(f64);

impl Fade {
    pub fn advance(&mut self, dt_ms: f64, visible: bool) {
        let step = dt_ms.clamp(0.0, 100.0) / FADE_MS;
        self.0 = (self.0 + if visible { step } else { -step }).clamp(0.0, 1.0);
    }

    pub fn alpha(self) -> f32 {
        (self.0 * self.0 * (3.0 - 2.0 * self.0)) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::MotionMode::{Normal, Reduced, Vivid};

    #[test]
    fn the_picture_always_covers_the_stage_and_rests_in_reduced() {
        let sizes = [(1280.0, 720.0), (2560.0, 1440.0), (1080.0, 1920.0)];
        for (w, h) in sizes {
            for picture in [[1920, 1080], [600, 600], [2400, 1000], [384, 307]] {
                for mode in [Reduced, Normal, Vivid] {
                    let policy = MotionPolicy { mode };
                    for time in 0..80 {
                        let [x, y, pw, ph] = rect(picture, w, h, time as f64 * 500.0, policy);
                        assert!(x <= 0.01 && y <= 0.01, "{picture:?} at {time}");
                        assert!(x + pw >= w - 0.01 && y + ph >= h - 0.01);
                        assert!(pw * ph <= w.max(h).powi(2) * 2.6 * 1.1);
                    }
                    let at = |time| rect(picture, w, h, time, policy);
                    assert_eq!(at(0.0) == at(20_000.0), mode == Reduced);
                    // No jump when it starts over.
                    assert!((at(39_999.0)[0] - at(40_001.0)[0]).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn layers_fade_in_and_out_without_a_jump() {
        let mut fade = Fade::default();
        assert_eq!(fade.alpha(), 0.0);
        let mut last = 0.0;
        for _ in 0..38 {
            fade.advance(16.0, true);
            assert!(fade.alpha() >= last && fade.alpha() - last < 0.05);
            last = fade.alpha();
        }
        assert_eq!(fade.alpha(), 1.0);
        fade.advance(5_000.0, false);
        assert!(fade.alpha() > 0.9, "a late frame is no jump");
        for _ in 0..6 {
            fade.advance(100.0, false);
        }
        assert_eq!(fade.alpha(), 0.0);
    }
}
