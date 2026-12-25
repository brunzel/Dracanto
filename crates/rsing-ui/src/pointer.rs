//! Headless pointer hit testing, click capture and inactivity policy.
use std::time::Duration;

use rsing_render::Rect;

pub const HIDE_AFTER: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Back,
    Confirm,
    Previous,
    Next,
    PreviousCategory,
    NextCategory,
    Random,
    Pause,
    Skip,
    Restart,
    Difficulty,
    View,
    Joker,
    Favourite,
    Sort,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Command(Command),
    Menu(usize),
    Setting(usize, i32),
    Player(usize),
    PlayerDifficulty(usize),
    Category(usize),
    Song(usize),
    MicPlayer(usize),
    MicDevice(usize),
    MicChannel(usize, usize),
    MicSetting(crate::MicField, i32),
    Search,
    ClearSearch,
    SetupCount(i32),
    SetupAdjust(usize),
    ChallengeCount(i32),
    ChallengeRounds(i32),
    Stats(usize, i32),
    Profile(usize),
    OpenProfiles,
    ModelTest(usize),
    MedleyQueue(usize),
    NextStep(crate::results::NextStep),
    ApplyMicDelay,
    /// Quick setting of the pause screen; 0 only selects it.
    PauseSetting(crate::pause::PauseRow, i32),
    /// A note, a syllable or a line of the song editor.
    Editor(crate::editor::Target),
    /// A command, its keys or a button of the editor's help.
    EditorHelp(crate::editor::help::Target),
    /// A button of the song editor. It does what a key does.
    EditorCommand(crate::editor::Command),
}

#[derive(Clone, Copy, Debug)]
pub struct HitRegion {
    pub rect: Rect,
    pub action: Action,
    /// Corner radius of the drawn control, if not the usual small button's.
    pub radius: Option<f32>,
}

impl HitRegion {
    pub fn new(rect: Rect, action: Action) -> Self {
        Self {
            rect,
            action,
            radius: None,
        }
    }

    /// Hover and press feedback follow the control's own corners.
    pub fn rounded(self, radius: f32) -> Self {
        Self {
            radius: Some(radius),
            ..self
        }
    }

    pub fn contains(&self, [x, y]: [f32; 2]) -> bool {
        x >= self.rect.x && x < self.rect.right() && y >= self.rect.y && y < self.rect.bottom()
    }
}

/// Later regions are on top, matching the draw order of overlapping cards.
pub fn hit_test(regions: &[HitRegion], position: [f32; 2]) -> Option<HitRegion> {
    hit_index(regions, position).map(|i| regions[i])
}

pub fn hit_index(regions: &[HitRegion], position: [f32; 2]) -> Option<usize> {
    regions.iter().rposition(|r| r.contains(position))
}

#[derive(Default)]
pub struct PointerState {
    pub position: Option<[f32; 2]>,
    last_activity: Duration,
    outside: bool,
    pressed: Option<Action>,
    wheel: f64,
}

impl PointerState {
    pub fn activity(&mut self, now: Duration) {
        self.last_activity = now;
    }

    pub fn visible(&self, now: Duration) -> bool {
        self.outside || now.saturating_sub(self.last_activity) < HIDE_AFTER
    }

    pub fn enter(&mut self, now: Duration) {
        self.outside = false;
        self.activity(now);
    }

    pub fn leave(&mut self) {
        self.outside = true;
        self.position = None;
        self.cancel();
    }

    pub fn cancel(&mut self) {
        self.pressed = None;
        self.wheel = 0.0;
    }

    pub fn press(&mut self, action: Option<Action>) {
        self.pressed = action;
    }

    /// The control a held button went down on.
    pub fn pressed(&self) -> Option<Action> {
        self.pressed
    }

    pub fn release(&mut self, action: Option<Action>) -> Option<Action> {
        self.pressed
            .take()
            .filter(|pressed| Some(*pressed) == action)
    }

    /// Accumulate small trackpad deltas; bound a single event's work.
    pub fn scroll(&mut self, lines: f64) -> i32 {
        if !lines.is_finite() {
            return 0;
        }
        self.wheel = (self.wheel + lines).clamp(-5.0, 5.0);
        let steps = self.wheel.trunc() as i32;
        self.wheel -= steps as f64;
        steps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gameplay_controls_clear_titles_and_player_cards_at_all_scales() {
        let mut text = rsing_render::TextRenderer::new();
        for language in rsing_library::Language::ALL {
            crate::i18n::set_language(language);
            for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
                let s = crate::viewport_scale(w, h);
                for difficulty in ["easy", "medium", "hard"] {
                    let short = crate::gameplay::hud_controls(&mut text, difficulty, false, w, h);
                    assert_eq!(short.len(), 4);
                    let controls = crate::gameplay::hud_controls(&mut text, difficulty, true, w, h);
                    assert_eq!(controls.len(), 5);
                    assert_eq!(controls[0].2, Command::Skip);
                    // The other buttons stay in place when "Skip" appears.
                    assert!((controls[1].0.x - short[0].0.x).abs() < 0.01);
                    // The title of the song still has a third of the width.
                    assert!(controls[0].0.x >= 60.0 * s + w / 3.0, "{language:?}");
                    for (rect, _, _) in &controls {
                        assert!(rect.right() <= w - 39.0 * s);
                        assert!(rect.bottom() < 78.0 * s);
                    }
                    assert!(controls
                        .windows(2)
                        .all(|pair| pair[0].0.right() < pair[1].0.x));
                }
            }
        }
    }

    #[test]
    fn inactivity_and_return_to_window() {
        assert!(!PointerState::default().visible(HIDE_AFTER));
        let mut p = PointerState {
            position: Some([2.0, 3.0]),
            ..Default::default()
        };
        assert!(p.visible(Duration::from_millis(2999)));
        assert!(!p.visible(HIDE_AFTER));
        p.activity(Duration::from_secs(4));
        assert!(p.visible(Duration::from_secs(4)));
        p.leave();
        assert!(p.visible(Duration::from_secs(20)));
    }

    #[test]
    fn topmost_hit_and_release_capture() {
        let a = Action::Song(0);
        let b = Action::Song(1);
        let regions = [
            HitRegion::new(Rect::new(0.0, 0.0, 100.0, 100.0), a),
            HitRegion::new(Rect::new(50.0, 0.0, 100.0, 100.0), b),
        ];
        assert_eq!(hit_test(&regions, [60.0, 10.0]).unwrap().action, b);
        assert!(hit_test(&regions, [150.0, 10.0]).is_none());
        let mut p = PointerState::default();
        p.press(Some(a));
        assert_eq!(p.release(Some(b)), None);
        p.press(Some(a));
        assert_eq!(p.release(Some(a)), Some(a));
        assert_eq!(p.release(Some(a)), None);
        p.press(Some(a));
        p.leave();
        assert_eq!(p.release(Some(a)), None);
    }

    #[test]
    fn trackpad_accumulates_and_bounds_work() {
        let mut p = PointerState::default();
        assert_eq!(p.scroll(0.4), 0);
        assert_eq!(p.scroll(0.4), 0);
        assert_eq!(p.scroll(0.4), 1);
        assert_eq!(p.scroll(100.0), 5);
        assert_eq!(p.scroll(f64::NAN), 0);
        p.cancel();
        assert_eq!(p.scroll(-1.0), -1);
    }
}
