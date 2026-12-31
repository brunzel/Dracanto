//! Headless pointer hit testing, click capture, dragging and inactivity policy.
use std::time::Duration;

use rsing_render::Rect;

pub const HIDE_AFTER: Duration = Duration::from_secs(3);
/// Two clicks on the same thing within this time are a double click.
pub const DOUBLE_CLICK: Duration = Duration::from_millis(400);
/// So far a hand may slip during a click, at the usual size of the display.
const SLIP: f64 = 4.0;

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
    /// The next song of Karaoke.
    NextSong,
    Difficulty,
    View,
    ToggleVocals,
    Joker,
    Favourite,
    /// Put the song into the playlist, or take it out.
    Playlist,
    Sort,
    GroupBy,
    SongMenu,
    /// Read all song folders again.
    ReadSongs,
    /// The settings, while a song waits.
    Settings,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Command(Command),
    Menu(usize),
    /// A mode on the page behind Sing or Party.
    Card(usize),
    Setting(usize, i32),
    SettingCategory(usize),
    /// One value of the open list of a setting.
    SettingValue(usize),
    /// Take back one row, or all rows of the shown category.
    ResetSetting(usize),
    ResetSettings,
    /// A control of the party or of the options of a contest.
    Party(crate::party_screen::Target),
    Player(usize),
    PlayerDifficulty(usize),
    /// Give this singer the other part of a duet, while it is counted in.
    Part(usize),
    Category(usize),
    Song(usize),
    MicPlayer(usize),
    MicDevice(usize),
    MicChannel(usize, usize),
    /// Remove a phone from the list.
    MicForget(usize),
    /// Hide the microphone in this row of the page, or show it again.
    MicHide(usize),
    MicSetting(crate::MicField, i32),
    /// Start or stop the measurement of the microphone delay.
    MicMeasure,
    OpenMic(crate::open_mic::Target),
    /// On the page of a saved game.
    Saved(crate::saved_page::Choice),
    Intermission(crate::people::Target),
    /// Show or hide the picture that phones scan.
    Phones,
    Search,
    ClearSearch,
    SetupCount(i32),
    SetupAdjust(usize),
    ChallengeCount(i32),
    ChallengeRounds(i32),
    /// Choose where the song of a round comes from. Without steps it only gets the focus.
    ChallengeChoice(crate::challenge::RoundFocus, i32),
    Stats(usize, i32),
    Profile(usize),
    RemoveProfile(usize),
    OpenProfiles,
    ModelTest(usize),
    MedleyQueue(usize),
    /// Sing the queue in a mixed order.
    MedleyShuffled,
    /// Other rows of a long queue.
    MedleyPage(i32),
    /// Everybody who sang the selected song.
    Ranking,
    /// A row or a button of the list that lies over the screen.
    Panel(crate::list_panel::Target),
    NextStep(crate::results::NextStep),
    ApplyMicDelay,
    /// The page of the results so many pages on.
    ResultPage(i32),
    /// Something on the page that makes a chart from a MIDI file.
    Converter(crate::converter::Target),
    /// Something on the page that checks a chart.
    ChartCheck(crate::chart_check::Target),
    /// Quick setting of the pause screen; 0 only selects it.
    PauseSetting(crate::pause::PauseRow, i32),
    /// A note, a syllable or a line of the song editor.
    Editor(crate::editor::Target),
    /// The pages of the help and the button that opens them.
    Help(crate::help::Target),
    /// A command, its keys or a button of the editor's help.
    EditorHelp(crate::editor::help::Target),
    /// A button of the song editor. It does what a key does.
    EditorCommand(crate::editor::Command),
    /// The − or + beside a number of the song editor. Keys that are held down
    /// change the step, as they do on the keyboard.
    EditorStep(crate::editor::Command),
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

/// Tells the second click of a double click from a single one.
#[derive(Clone, Copy, Debug)]
pub struct Clicks<T>(Option<(T, Duration)>);

impl<T> Default for Clicks<T> {
    fn default() -> Self {
        Self(None)
    }
}

impl<T: PartialEq> Clicks<T> {
    /// A click at `now`. Returns whether it is the second one on the same thing.
    /// A third one begins anew.
    pub fn click(&mut self, on: T, now: Duration) -> bool {
        let double = self
            .0
            .take()
            .is_some_and(|(before, at)| before == on && now.saturating_sub(at) <= DOUBLE_CLICK);
        self.0 = (!double).then_some((on, now));
        double
    }

    /// Something else happened in between.
    pub fn forget(&mut self) {
        self.0 = None;
    }
}

/// The first direction of a drag. It counts until the button comes up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis {
    Horizontal,
    Vertical,
}

/// The pointer while a button is down. Whoever wants to know more than clicks
/// keeps one from the press to the release, and drops it to give up.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    from: [f32; 2],
    at: [f32; 2],
    slip: f32,
    axis: Option<Axis>,
}

impl Drag {
    /// The button went down here. Positions are pixels, and there are more of
    /// them in the same slip of the hand if the display has a scale factor.
    pub fn new(from: [f32; 2], scale_factor: f64) -> Self {
        Self {
            from,
            at: from,
            slip: (SLIP * scale_factor.max(1.0)) as f32,
            axis: None,
        }
    }

    /// The pointer moved. Returns whether the click has become a drag now.
    pub fn move_to(&mut self, at: [f32; 2]) -> bool {
        self.at = at;
        let [x, y] = self.way().map(f32::abs);
        let begins = self.axis.is_none() && x.hypot(y) > self.slip;
        if begins {
            let wide = x >= y;
            self.axis = Some(if wide {
                Axis::Horizontal
            } else {
                Axis::Vertical
            });
        }
        begins
    }

    /// Its direction. `None` while it is still a click.
    pub fn axis(&self) -> Option<Axis> {
        self.axis
    }

    /// Where the pointer is now.
    pub fn at(&self) -> [f32; 2] {
        self.at
    }

    /// From the press to where the pointer is now.
    pub fn way(&self) -> [f32; 2] {
        [self.at[0] - self.from[0], self.at[1] - self.from[1]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_double_click_is_two_quick_ones_on_the_same_thing() {
        let ms = Duration::from_millis;
        let mut clicks = Clicks::default();
        assert!(!clicks.click('a', ms(1_000)));
        assert!(clicks.click('a', ms(1_400)));
        // The third one begins anew, and the fourth one is its second.
        assert!(!clicks.click('a', ms(1_500)));
        assert!(clicks.click('a', ms(1_600)));
        assert!(!clicks.click('a', ms(3_000)));
        assert!(!clicks.click('a', ms(3_401)), "too late");
        assert!(!clicks.click('b', ms(3_450)), "on something else");
        assert!(!clicks.click('a', ms(3_500)));
        clicks.forget();
        assert!(!clicks.click('a', ms(3_550)));
    }

    #[test]
    fn a_slip_of_the_hand_is_no_drag_on_any_display() {
        for scale in [1.0, 1.5, 2.0, 3.0] {
            let slip = 4.0 * scale as f32;
            for [x, y] in [[1.0, 0.0], [0.0, -1.0], [-0.7, 0.7]] {
                let mut drag = Drag::new([100.0, 50.0], scale);
                let near = 0.99 * slip;
                assert!(!drag.move_to([100.0 + near * x, 50.0 + near * y]));
                assert!(!drag.move_to([100.0, 50.0]));
                assert_eq!(drag.axis(), None);
                let far = 1.05 * slip;
                assert!(drag.move_to([100.0 + far * x, 50.0 + far * y]), "{scale}");
                assert!(drag.axis().is_some());
            }
        }
        // A system that says something strange does not make it more nervous.
        let mut drag = Drag::new([0.0, 0.0], 0.0);
        assert!(!drag.move_to([3.9, 0.0]));
    }

    #[test]
    fn the_first_direction_of_a_drag_counts() {
        let mut drag = Drag::new([10.0, 10.0], 1.0);
        assert!(drag.move_to([15.0, 12.0]));
        // It begins once.
        assert!(!drag.move_to([16.0, 90.0]));
        assert_eq!(drag.axis(), Some(Axis::Horizontal));
        assert_eq!((drag.way(), drag.at()), ([6.0, 80.0], [16.0, 90.0]));
        // Also when the pointer comes back.
        assert!(!drag.move_to([10.0, 10.0]));
        assert_eq!(
            (drag.axis(), drag.way()),
            (Some(Axis::Horizontal), [0.0; 2])
        );
        let mut drag = Drag::new([10.0, 10.0], 1.0);
        assert!(drag.move_to([12.0, 4.0]));
        assert_eq!(drag.axis(), Some(Axis::Vertical));
    }

    #[test]
    fn stage_hints_name_the_direct_buttons_for_each_controller() {
        use crate::pad::{set_look, Look};
        use rsing_render::{PadSign, PadStyle};
        let mut text = rsing_render::TextRenderer::new();
        for style in [PadStyle::PlayStation, PadStyle::Xbox, PadStyle::Plain] {
            let look = Look {
                style,
                swapped: true,
            };
            set_look(Some(look));
            let buttons = crate::gameplay::hud_controls(
                &mut text,
                "hard",
                true,
                Default::default(),
                0,
                1280.,
                720.,
            );
            for (command, sign) in [
                (Command::Pause, PadSign::Start),
                (Command::Back, PadSign::East),
                (Command::View, PadSign::LeftShoulder),
                (Command::ToggleVocals, PadSign::RightShoulder),
                (Command::Skip, PadSign::West),
            ] {
                let (_, label, _) = buttons.iter().find(|(_, _, c)| *c == command).unwrap();
                assert!(
                    label.starts_with(&format!("{} ", look.sign(sign))),
                    "{label}"
                );
                assert!(!label.contains(['=', ':']));
            }
            assert!(buttons
                .iter()
                .all(|(_, label, _)| !label.contains(&look.sign(PadSign::View))));
            let karaoke = crate::singing::karaoke_controls(&mut text, false, true, 35, 1280., 720.);
            assert!(!karaoke.iter().any(|(_, _, c)| *c == Command::View));
            assert!(karaoke
                .iter()
                .any(|(_, label, c)| *c == Command::ToggleVocals
                    && label.starts_with(&look.sign(PadSign::RightShoulder))
                    && label.ends_with("35 %")));
        }
        set_look(None);
        let buttons = crate::gameplay::hud_controls(
            &mut text,
            "easy",
            false,
            Default::default(),
            100,
            1280.,
            720.,
        );
        assert!(buttons
            .iter()
            .any(|(_, label, c)| *c == Command::ToggleVocals && label.starts_with("K · ")));
    }

    #[test]
    fn gameplay_controls_clear_titles_and_player_cards_at_all_scales() {
        let mut text = rsing_render::TextRenderer::new();
        for language in rsing_library::Language::ALL {
            crate::i18n::set_language(language);
            for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
                let s = crate::viewport_scale(w, h);
                for difficulty in ["easy", "medium", "hard"] {
                    let short = crate::gameplay::hud_controls(
                        &mut text,
                        difficulty,
                        false,
                        rsing_library::StageView::Focus,
                        0,
                        w,
                        h,
                    );
                    assert_eq!(short.len(), 5);
                    let controls = crate::gameplay::hud_controls(
                        &mut text,
                        difficulty,
                        true,
                        rsing_library::StageView::Full,
                        100,
                        w,
                        h,
                    );
                    assert_eq!(controls.len(), 6);
                    assert_eq!(controls[0].2, Command::Skip);
                    // Skip, a change of view and toggling vocals leave the targets in place.
                    for (left, right) in controls[1..].iter().zip(&short) {
                        assert_eq!(left.0, right.0);
                    }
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
