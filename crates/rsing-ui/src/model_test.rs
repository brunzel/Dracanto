//! Pure controls and layout for the isolated 3D animation test.
use rsing_render::{
    scene3d::{Asset, Playback},
    Rect,
};
pub const CLIP_LABELS: [&str; 18] = [
    "Idle",
    "Walk",
    "Fly",
    "Fire",
    "Beat bob",
    "Count in",
    "Joy jump",
    "Bow",
    "Encourage",
    "Peek and wave",
    "Stumble",
    "Sneeze",
    "Chase spark",
    "Sleep",
    "Wake up",
    "Air guitar",
    "Victory lap",
    "Sad",
];
pub const PAUSE: usize = CLIP_LABELS.len();
pub const RESTART: usize = PAUSE + 1;
pub const LABELS: [&str; 28] = [
    "Idle",
    "Walk",
    "Fly",
    "Fire",
    "Beat bob",
    "Count in",
    "Joy jump",
    "Bow",
    "Encourage",
    "Peek and wave",
    "Stumble",
    "Sneeze",
    "Chase spark",
    "Sleep",
    "Wake up",
    "Air guitar",
    "Victory lap",
    "Sad",
    "Pause",
    "Restart",
    "0.25x",
    "0.5x",
    "1x",
    "Orbit left",
    "Orbit right",
    "Zoom in",
    "Zoom out",
    "Reset view",
];
pub fn clip_label(name: &str) -> &str {
    rsing_render::scene3d::CLIPS
        .iter()
        .position(|n| *n == name)
        .map_or(name, |i| CLIP_LABELS[i])
}
/// Three-quarter view: he faces left and slightly toward the viewer.
const DEFAULT_YAW: f32 = -0.8;
pub struct ModelTestState {
    pub focus: usize,
    pub yaw: f32,
    pub distance: f32,
    pub playback: Option<Playback>,
}
impl Default for ModelTestState {
    fn default() -> Self {
        Self {
            focus: 0,
            yaw: DEFAULT_YAW,
            distance: 11.8,
            playback: None,
        }
    }
}
impl ModelTestState {
    pub fn activate(&mut self, index: usize, asset: &Asset) {
        if index >= LABELS.len() {
            return;
        }
        self.focus = index;
        if let Some(p) = &mut self.playback {
            if let Some(name) = rsing_render::scene3d::CLIPS.get(index) {
                if let Some(i) = asset.clips.iter().position(|c| c.name == *name) {
                    p.select(asset, i);
                }
                return;
            }
            match index - PAUSE {
                0 => p.paused = !p.paused,
                1 => p.select(asset, p.clip),
                2..=4 => p.speed = [0.25, 0.5, 1.][index - PAUSE - 2],
                5 => self.yaw -= 0.2,
                6 => self.yaw += 0.2,
                7 => self.distance = (self.distance - 0.75).max(6.),
                8 => self.distance = (self.distance + 0.75).min(20.),
                9 => {
                    self.yaw = DEFAULT_YAW;
                    self.distance = 11.8;
                }
                _ => {}
            }
        }
    }
    pub fn navigate(&mut self, delta: i32) {
        self.focus = (self.focus as i32 + delta).rem_euclid(LABELS.len() as i32) as usize;
    }
    pub fn selected(&self, index: usize, asset: &Asset) -> bool {
        self.playback.as_ref().is_some_and(|p| {
            if let Some(name) = rsing_render::scene3d::CLIPS.get(index) {
                return asset.clips[p.clip].name == *name;
            }
            match index.checked_sub(PAUSE) {
                Some(0) => p.paused,
                Some(i @ 2..=4) => p.speed == [0.25, 0.5, 1.][i - 2],
                _ => false,
            }
        })
    }
    pub fn arrow(&mut self, direction: crate::navigation::Direction) {
        self.focus = crate::navigation::neighbor(&buttons(1280., 720.), self.focus, direction);
    }
}
pub fn stage(w: f32, h: f32) -> Rect {
    let s = crate::viewport_scale(w, h);
    Rect::new(490. * s, 104. * s, w - 522. * s, (h - 300. * s).max(1.))
}
pub fn buttons(w: f32, h: f32) -> [Rect; LABELS.len()] {
    let s = crate::viewport_scale(w, h);
    std::array::from_fn(|i| {
        if i < PAUSE {
            Rect::new(
                32. * s + (i % 3) as f32 * 148. * s,
                112. * s + (i / 3) as f32 * 60. * s,
                138. * s,
                48. * s,
            )
        } else {
            let i = i - PAUSE;
            let gap = 10. * s;
            let bw = (w - 64. * s - 4. * gap) / 5.;
            Rect::new(
                32. * s + (i % 5) as f32 * (bw + gap),
                h - 174. * s + (i / 5) as f32 * 58. * s,
                bw,
                46. * s,
            )
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn controls_fit_and_are_reachable() {
        for (w, h) in [(1280., 720.), (1920., 1080.), (2560., 1440.)] {
            let r = stage(w, h);
            for b in buttons(w, h) {
                assert!(
                    b.x >= 0.
                        && b.right() <= w
                        && b.bottom() <= h
                        && (b.y > r.bottom() || b.right() < r.x)
                );
            }
        }
        let mut s = ModelTestState::default();
        for i in 0..LABELS.len() {
            assert_eq!(s.focus, i);
            s.navigate(1);
        }
        assert_eq!(s.focus, 0);
    }
}
