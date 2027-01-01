//! Window-edge mouse dispatch. Screen hit regions come from the rendered layout.
use super::*;
use rsing_ui::pointer::{hit_index, hit_test, PointerState};
use rsing_ui::scroll_bar::Grab;
use rsing_ui::ConfirmChoice;
use std::time::Duration;
use winit::window::CursorIcon;

/// Whose scroll bar the mouse holds, and where.
#[derive(Clone, Copy, Debug)]
pub(super) enum Bar {
    Statistics(Grab),
    /// The page of the help.
    Page(Grab),
    /// The commands of the editor.
    Commands(Grab),
}

impl App {
    /// The mouse went down on this. If it is a scroll bar, the bar follows it.
    fn take_bar(&mut self, hit: HitRegion, y: f32) {
        use rsing_ui::{editor::help as commands, help, stats};
        let track = hit.rect;
        self.bar = match hit.action {
            Action::Stats(stats::SCROLL_BAR, 0) => {
                self.statistics.ui.grab(track, y).map(Bar::Statistics)
            }
            Action::Help(help::Target::Bar) => self.grab_page(track, y).map(Bar::Page),
            Action::EditorHelp(commands::Target::Bar) => {
                self.grab_commands(track, y).map(Bar::Commands)
            }
            _ => None,
        };
    }

    fn pull_bar(&mut self, bar: Bar, y: f32) {
        match bar {
            Bar::Statistics(grab) => self.statistics.ui.drag(grab, y),
            Bar::Page(grab) => self.drag_page(grab, y),
            Bar::Commands(grab) => self.drag_commands(grab, y),
        }
    }

    fn pointer_hit(&self) -> Option<HitRegion> {
        if self.hit_screen != Some(self.game.state) {
            return None;
        }
        hit_test(&self.hit_regions, self.pointer.position?)
    }

    pub(super) fn update_pointer_cursor(&self) {
        if let Some(window) = &self.window {
            window.set_cursor_visible(self.pointer.visible(self.pointer_epoch.elapsed()));
            let icon = match self.pointer_hit().map(|hit| hit.action) {
                Some(Action::Search) => CursorIcon::Text,
                Some(_) => CursorIcon::Pointer,
                None => CursorIcon::Default,
            };
            window.set_cursor(self.note_cursor().unwrap_or(icon));
        }
    }

    pub(super) fn mouse_activity(&mut self) {
        self.mascot.activity();
        self.jukebox.wake();
        self.pointer.activity(self.pointer_epoch.elapsed());
        self.update_pointer_cursor();
    }

    pub(super) fn mouse_move(&mut self, position: [f32; 2]) {
        if self.pointer.position != Some(position) {
            self.pointer.enter(self.pointer_epoch.elapsed());
            self.pointer.position = Some(position);
            if self.gamepad.actions_open() {
                self.mouse_activity();
                return;
            }
            self.pull_note(position);
            if let Some(bar) = self.bar {
                self.pull_bar(bar, position[1]);
                self.mouse_activity();
                return;
            }
            self.mouse_activity();
            self.wake_controls();
            // Hover may select a menu row but never steals text or song focus.
            match self.pointer_hit().map(|h| h.action) {
                Some(Action::Menu(i) | Action::Setting(i, _))
                    if self.game.state == AppState::Medley =>
                {
                    self.medley.cursor = i;
                }
                Some(Action::Menu(i)) if self.game.state == AppState::MainMenu => {
                    self.main_menu.focus_row(i)
                }
                Some(Action::Command(Command::Back)) if self.game.state == AppState::MainMenu => {
                    self.main_menu.move_sideways(true);
                }
                Some(Action::Card(i)) => {
                    if let Some(page) = self.card_page() {
                        page.focus(i);
                    }
                }
                Some(Action::Intermission(i)) => self.intermission.page.focus = i,
                Some(Action::Saved(choice)) => {
                    if let Some(page) = &mut self.saved_page {
                        page.point(choice);
                    }
                }
                Some(Action::Command(Command::Back)) if self.card_page().is_some() => {
                    if let Some(page) = self.card_page() {
                        page.focus_back();
                    }
                }
                Some(Action::Menu(i) | Action::Setting(i, _))
                    if self.game.state == AppState::Settings =>
                {
                    self.settings_page.row = i;
                    self.settings_page.inside = true;
                }
                // Value lists already outline the row under the pointer. Only a
                // click takes that value, so pointer drift cannot undo a scroll.
                Some(Action::SettingValue(_)) => {}
                Some(Action::NextStep(step)) => self.results_screen.focus = step,
                Some(Action::PauseSetting(row, _)) => self.pause.row = row,
                Some(Action::Command(command)) if self.dialog_open() => {
                    self.pause.row = Default::default();
                    self.dialog_focus = if matches!(command, Command::Confirm)
                        || (self.game.state == AppState::Gameplay && command == Command::Back)
                    {
                        rsing_ui::ConfirmChoice::Abort
                    } else if command == Command::Restart {
                        rsing_ui::ConfirmChoice::Restart
                    } else if command == Command::NextSong {
                        rsing_ui::ConfirmChoice::NextSong
                    } else if command == Command::Settings {
                        rsing_ui::ConfirmChoice::Settings
                    } else {
                        rsing_ui::ConfirmChoice::Resume
                    };
                }
                _ => {}
            }
        }
    }

    /// Pixels of the display for one of its points.
    fn scale_factor(&self) -> f64 {
        self.window.as_ref().map_or(1.0, |w| w.scale_factor())
    }

    /// The window has another size. Nothing is where it was drawn.
    pub(super) fn window_resized(&mut self) {
        self.hit_screen = None;
        self.pointer.cancel();
        self.forget_note_places();
    }

    /// The pointer left the window. A button that is still down reports its way
    /// outside too, so a drag goes on.
    pub(super) fn pointer_left(&mut self) {
        self.pointer.leave();
        self.update_pointer_cursor();
    }

    pub(super) fn mouse_button(&mut self, button: winit::event::MouseButton, pressed: bool) {
        self.mouse_activity();
        let dismiss = self.gamepad.actions_open();
        self.gamepad.leave();
        if dismiss {
            self.pointer.cancel();
            self.hit_screen = None;
            return;
        }
        if button == winit::event::MouseButton::Right {
            if pressed {
                // The next movement would lead back into the rows, so one click
                // has to leave the settings, unless a list or the help is over them.
                let over = self.help.is_some() || self.panel_open() || self.setting_list_open();
                self.settings_page.inside &= over || self.game.state != AppState::Settings;
                self.key_down(KeyCode::Escape, None);
            }
            return;
        }
        if button != winit::event::MouseButton::Left {
            return;
        }
        let hit = self.pointer_hit();
        let action = hit.map(|h| h.action);
        self.bar = None;
        if pressed {
            if let (Some(hit), Some([_, y])) = (hit, self.pointer.position) {
                self.take_bar(hit, y);
            }
            // Beside the list of values a click closes it and does nothing else.
            if action.is_none() && self.setting_list_open() && self.help.is_none() {
                self.settings_page.list = None;
                self.ui_motion.back = true;
                self.hit_screen = None;
            }
            self.pointer.press(action);
            self.take_note(self.scale_factor());
            return;
        }
        // After a drag no click is left.
        self.drop_note();
        if let Some(action) = self.pointer.release(action) {
            self.mouse_action(action);
        }
    }

    pub(super) fn mouse_action(&mut self, action: Action) {
        if self.mic_transfer_open()
            && !matches!(action, Action::Command(Command::Back | Command::Confirm))
        {
            return;
        }
        self.shuffle.touch();
        self.ui_motion.controls.activate(action);
        self.ui_motion.back = action == Action::Command(Command::Back);
        if matches!(
            self.game.state,
            AppState::PlayerSelect | AppState::ChallengeSetup
        ) {
            self.setup_players().adjusting = false;
        }
        match action {
            Action::MedleyQueue(i) => {
                self.medley.browser_focus = Some(i);
                self.medley_queue_action(i);
            }
            Action::MedleyShuffled => self.sing_shuffled(),
            Action::MedleyPage(pages) => self.medley.turn_queue(pages),
            Action::Ranking => self.open_ranking(),
            Action::Panel(target) => self.click_panel(target),
            Action::SetupAdjust(focus) => {
                let players = self.setup_players();
                players.focus = focus;
                players.adjusting = true;
            }
            Action::NextStep(step) => self.results_step(step),
            Action::ApplyMicDelay => self.results_key(KeyCode::F7),
            Action::ResultPage(pages) => {
                self.open_mic.page.automatic.stay();
                self.turn_results(pages);
            }
            Action::Converter(target) => self.converter_target(target),
            Action::ChartCheck(target) => self.chart_check_target(target),
            Action::Stats(i, d) => self.stats_action(i, d),
            Action::Profile(i) => self.choose_profile(i),
            Action::RemoveProfile(i) => self.ask_remove_profile(i),
            Action::OpenProfiles => self.open_profiles(),
            Action::Command(Command::Restart)
                if matches!(
                    self.game.state,
                    AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit
                ) =>
            {
                self.end_early()
            }
            Action::Command(command) => {
                if self.medley.enabled
                    && self.game.state == AppState::SongSelect
                    && command != Command::Back
                {
                    self.medley.browser_focus = None;
                }
                if self.dialog_open() {
                    if self.game.state == AppState::Gameplay && command == Command::Back {
                        self.ask_or_leave_song();
                        self.hit_screen = None;
                        self.pointer.cancel();
                        return;
                    }
                    if command == Command::Confirm {
                        self.dialog_focus = rsing_ui::ConfirmChoice::Abort;
                    }
                }
                if command == Command::Confirm
                    && matches!(
                        self.game.state,
                        AppState::PlayerSelect | AppState::ChallengeSetup
                    )
                {
                    let players = self.setup_players();
                    players.focus = players.start_focus();
                }
                if self.game.state == AppState::ChallengeRound && command == Command::Confirm {
                    self.set_round_focus(rsing_ui::contest_screen::Focus::Start);
                }
                let key = match command {
                    Command::Back => KeyCode::Escape,
                    Command::Confirm => KeyCode::Enter,
                    Command::Previous => KeyCode::ArrowLeft,
                    Command::Next => KeyCode::ArrowRight,
                    Command::PreviousCategory => KeyCode::ArrowUp,
                    Command::NextCategory => KeyCode::ArrowDown,
                    Command::Random if self.game.state == AppState::ChallengeRound => KeyCode::KeyR,
                    Command::Random => KeyCode::Tab,
                    Command::Pause => KeyCode::KeyP,
                    Command::Skip => KeyCode::KeyS,
                    Command::Restart => KeyCode::KeyR,
                    Command::NextSong => KeyCode::KeyN,
                    Command::Difficulty => KeyCode::KeyD,
                    Command::View => KeyCode::KeyV,
                    Command::ToggleVocals => KeyCode::KeyK,
                    Command::Joker => KeyCode::KeyJ,
                    Command::Favourite => KeyCode::F3,
                    Command::Playlist => return self.toggle_in_playlist(false),
                    Command::Sort => return self.change_song_order(),
                    Command::GroupBy => return self.change_grouping(1),
                    Command::SongMenu => return self.open_song_menu(),
                    Command::ReadSongs => return self.ask_for_songs(),
                    Command::Settings => return self.open_song_settings(),
                };
                self.key_down(key, None);
            }
            Action::Menu(i) => match self.game.state {
                AppState::Medley => {
                    self.medley.cursor = i;
                    self.medley_key(KeyCode::Enter);
                }
                AppState::MainMenu => {
                    self.main_menu.focus_row(i);
                    self.key_down(KeyCode::Enter, None);
                }
                AppState::Settings => {
                    self.settings_page.row = i;
                    self.settings_page.inside = true;
                    self.press_setting();
                }
                _ => {}
            },
            Action::Card(i) => {
                if let Some(page) = self.card_page() {
                    page.focus(i);
                    self.card_key(KeyCode::Enter);
                }
            }
            Action::ModelTest(i) => {
                if self.game.state == AppState::ModelTest {
                    self.model_test.activate(i);
                }
            }
            Action::Setting(i, delta) if self.game.state == AppState::Medley => {
                self.change_medley_option(i, delta);
            }
            Action::Setting(i, delta) => {
                self.settings_page.row = i;
                self.settings_page.inside = true;
                self.change_setting(delta);
            }
            Action::SettingValue(i) => {
                if let Some(list) = &mut self.settings_page.list {
                    list.go(i);
                }
                self.choose_value();
            }
            Action::SettingCategory(i) => {
                self.settings_page.show(i);
                self.settings_page.inside = false;
                self.ui_motion.controls.reset();
            }
            Action::ResetSetting(i) => {
                let row = self.settings_page.row_at(i);
                self.reset_settings(row);
            }
            Action::ResetSettings => {
                self.reset_settings(self.settings_page.category().rows());
            }
            Action::Party(target) => self.party_click(target),
            Action::ChallengeChoice(field, steps) => {
                if !self.contest.challenge().is_some_and(|c| c.chooses()) {
                    return;
                }
                self.set_round_focus(if field == rsing_ui::challenge::RoundFocus::Kind {
                    rsing_ui::contest_screen::Focus::Kind
                } else {
                    rsing_ui::contest_screen::Focus::Shelf
                });
                if let Some(c) = self.contest.challenge_mut() {
                    c.change_choice(field, steps);
                }
            }
            Action::Player(i) => {
                let players = self.setup_players();
                players.editing = i.min(players.num_players - 1);
                players.focus = players.editing;
                players.confirmed = false;
                self.open_profiles();
            }
            Action::PlayerDifficulty(i) => {
                self.player_select.focus = i;
                self.player_select.editing = i;
                self.change_setup_difficulty();
            }
            Action::Part(i) => self.change_parts(Some(i)),
            Action::Category(i) => {
                self.medley.browser_focus = None;
                // A direct category choice leaves cross-category search.
                self.song_select
                    .set_filter(String::new(), &self.game.library);
                let delta = i as i32 - self.song_select.group_index as i32;
                self.song_select.move_category(delta, &self.game.library);
            }
            Action::Song(i) => {
                self.medley.browser_focus = None;
                if i == self.song_select.cursor {
                    self.key_down(KeyCode::Enter, None);
                } else {
                    self.song_select.move_cursor(
                        i as i32 - self.song_select.cursor as i32,
                        &self.game.library,
                    );
                }
            }
            Action::MicPlayer(i) => {
                if let Some(session) = &mut self.pitch_test {
                    session.state.select_player(i);
                    session.show_pitch();
                }
            }
            Action::MicDevice(i) | Action::MicChannel(i, _) => {
                if let Some(session) = &mut self.pitch_test {
                    session.show_pitch();
                    let channel = match action {
                        Action::MicChannel(_, c) => Some(c),
                        _ => None,
                    };
                    if session.state.select_input(i, channel) {
                        self.save_inputs();
                    }
                }
            }
            Action::MicSetting(field, delta) => self.change_mic_setting(field, delta),
            Action::MicForget(i) => self.forget_phone(i),
            Action::MicHide(i) => self.hide_or_show_mic(i),
            Action::MicMeasure => self.measure_mic_delay(),
            Action::Phones => self.toggle_phones(),
            Action::OpenMic(target) => self.open_mic_target(target),
            Action::Intermission(i) => self.intermission_press(i),
            Action::Saved(choice) => self.saved_page_choice(choice),
            Action::PauseSetting(row, delta) => self.change_pause_setting(row, delta),
            Action::Editor(target) => self.editor_click(target),
            Action::EditorHelp(target) => self.help_click(target),
            Action::Help(target) => self.pages_click(target),
            Action::EditorCommand(command) => self.editor_button(command),
            Action::EditorStep(command) => self.editor_step(command),
            Action::Search => self.medley.browser_focus = None,
            Action::SetupCount(delta) | Action::ChallengeCount(delta) => {
                self.change_setup_count(delta)
            }
            Action::ChallengeRounds(delta) => self.change_single(3, delta),
            Action::ClearSearch => {
                self.medley.browser_focus = None;
                self.song_select
                    .set_filter(String::new(), &self.game.library);
            }
        }
        self.hit_screen = None;
        self.pointer.cancel();
    }

    pub(super) fn mouse_wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        if self.mic_transfer_open() {
            return;
        }
        if self.gamepad.actions_open() || self.phone_desk.invitation().is_some() {
            return;
        }
        self.mouse_activity();
        if self.pointer.position.is_none() {
            return;
        }
        // One notch of a wheel moves a table by several rows, as in other programs.
        let rows = match delta {
            winit::event::MouseScrollDelta::LineDelta(..) => 3,
            winit::event::MouseScrollDelta::PixelDelta(_) => 1,
        };
        let (x, y) = match delta {
            winit::event::MouseScrollDelta::LineDelta(x, y) => (x as f64, y as f64),
            winit::event::MouseScrollDelta::PixelDelta(p) => {
                let scale = self.scale_factor();
                (p.x / (40.0 * scale), p.y / (40.0 * scale))
            }
        };
        let steps = self
            .pointer
            .scroll(if y.abs() >= x.abs() { -y } else { -x });
        if steps == 0 {
            return;
        }
        self.shuffle.touch();
        if self.pages_wheel(steps) {
            self.hit_screen = None;
            return;
        }
        match self.game.state {
            _ if self.panel_open() => self.scroll_panel(steps),
            _ if self.jukebox.on() => {}
            AppState::Stats => self.statistics.ui.scroll(steps * rows),
            AppState::Profiles if self.statistics.profile_delete_target.is_some() => {}
            AppState::Profiles => {
                for _ in 0..steps.unsigned_abs() {
                    self.move_profile_focus(if steps < 0 {
                        KeyCode::ArrowUp
                    } else {
                        KeyCode::ArrowDown
                    });
                }
            }
            AppState::SongSelect if self.over_queue() => self.medley.turn_queue(steps.signum()),
            AppState::SongSelect => {
                self.medley.browser_focus = None;
                self.song_select.move_cursor(steps, &self.game.library);
            }
            AppState::Medley => {
                for _ in 0..steps.abs() {
                    self.medley_key(if steps > 0 {
                        KeyCode::ArrowDown
                    } else {
                        KeyCode::ArrowUp
                    });
                }
            }
            AppState::MainMenu => self.main_menu.move_cursor(steps),
            AppState::SingMenu | AppState::PartyMenu => {
                let key = if steps > 0 {
                    KeyCode::ArrowRight
                } else {
                    KeyCode::ArrowLeft
                };
                for _ in 0..steps.abs() {
                    self.card_key(key);
                }
            }
            AppState::Settings => self.settings_page.move_cursor(steps),
            AppState::PlayerSelect => self.player_select.navigate_setup(steps, false),
            AppState::ChallengeSetup => self.challenge_setup.players.navigate_setup(steps, false),
            AppState::ChallengeRound => {
                // The field below the pointer, or else the one with the focus.
                let below = match self.pointer_hit().map(|hit| hit.action) {
                    Some(Action::ChallengeChoice(field, _)) => Some(field),
                    _ => None,
                };
                if let Some(c) = self.contest.challenge_mut().filter(|c| c.chooses()) {
                    c.change_choice(below.unwrap_or(c.focus), steps);
                    if let Some(field) = below {
                        use rsing_ui::contest_screen::Focus;
                        self.set_round_focus(if field == rsing_ui::challenge::RoundFocus::Kind {
                            Focus::Kind
                        } else {
                            Focus::Shelf
                        });
                    }
                }
            }
            AppState::Party => self.party_wheel(steps),
            AppState::PitchTest => {
                if let Some(session) = &mut self.pitch_test {
                    if session.state.move_device(steps) {
                        self.save_inputs();
                    }
                }
            }
            AppState::Converter => self.converter_wheel(steps),
            AppState::ChartCheck => {
                self.chart_check_target(rsing_ui::chart_check::Target::Scroll(steps))
            }
            AppState::Editor => {
                self.editor_voice_at(self.pointer_hit().map(|hit| hit.action));
                self.editor_wheel(steps);
            }
            _ => {}
        }
        self.hit_screen = None;
        // A wheel gesture cancels a pending click, retaining fractional scroll.
        self.pointer.press(None);
    }
}

#[allow(clippy::too_many_arguments)]
fn button(
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    hits: &mut Vec<HitRegion>,
    rect: Rect,
    label: &str,
    action: Action,
    scale: f32,
    selected: bool,
) {
    if selected {
        rsing_ui::motion::mark_focus(action, rect, 10.0 * scale);
    }
    list.rrect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        10.0 * scale,
        if selected {
            ACCENT
        } else {
            rsing_render::SURFACE
        },
    );
    list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, 10.0 * scale, scale, ACCENT);
    rsing_ui::starlight::button_content(
        text,
        gpu,
        list,
        label,
        rect,
        FontSpec::body(17.0 * scale),
        if selected {
            SCRIM
        } else {
            rsing_render::TEXT_DIM
        },
        None,
    );
    hits.push(HitRegion::new(rect, action));
}

/// The buttons of a dialog: label, command and the choice that focuses them.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_buttons(
    rects: impl Iterator<Item = Rect>,
    buttons: &[(&str, Command, ConfirmChoice)],
    focus: Option<ConfirmChoice>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let scale = rsing_ui::viewport_scale(w, h);
    for (rect, &(label, command, choice)) in rects.zip(buttons) {
        button(
            gpu,
            text,
            list,
            hits,
            rect,
            label,
            Action::Command(command),
            scale,
            focus == Some(choice),
        );
    }
}

/// Gameplay buttons that come and go while a song runs.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct GameplayControls {
    pub paused: bool,
    pub skip: bool,
    pub view: rsing_library::StageView,
    pub vocals: rsing_audio::VocalStatus,
    /// The other buttons rest while somebody sings.
    pub visible: bool,
    pub restart: bool,
    /// Karaoke has buttons of its own, and one for the next song if there is one.
    pub karaoke: bool,
    pub next: bool,
}

impl GameplayControls {
    /// The buttons over the running song.
    fn hud(
        self,
        text: &mut TextRenderer,
        difficulty: &str,
        w: f32,
        h: f32,
    ) -> Vec<rsing_ui::singing::HudButton> {
        match self.karaoke {
            true => rsing_ui::singing::karaoke_controls(
                text,
                self.skip,
                self.next,
                self.vocals.level,
                w,
                h,
            ),
            false => rsing_ui::gameplay::hud_controls(
                text,
                difficulty,
                self.skip,
                self.view,
                self.vocals.level,
                w,
                h,
            ),
        }
    }
}

/// Controls that a screen has besides its own content, and the hit regions of
/// the gameplay buttons.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_controls(
    state: AppState,
    gameplay: GameplayControls,
    quit_focused: bool,
    dialog_focus: rsing_ui::ConfirmChoice,
    difficulty: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = rsing_ui::viewport_scale(w, h);
    let mut controls: Vec<(&str, Action)> = Vec::new();
    let y = h - 100.0 * s;
    match state {
        AppState::Splash => {
            hits.push(HitRegion::new(
                Rect::new(0.0, 0.0, w, h),
                Action::Command(Command::Confirm),
            ));
            return;
        }
        AppState::MainMenu => controls.push((tr("Quit"), Action::Command(Command::Back))),
        AppState::Medley | AppState::Stats | AppState::Profiles | AppState::ModelTest => return,
        AppState::SingMenu | AppState::PartyMenu | AppState::SavedGame | AppState::ContestBreak => {
            return
        }
        AppState::ChallengeSetup | AppState::PlayerSelect => return,
        AppState::Settings
        | AppState::PitchTest
        | AppState::Countdown
        | AppState::ChallengeRound
        | AppState::ChallengeTable
        | AppState::Party
        | AppState::OpenMic
        | AppState::Results
        | AppState::Converter
        | AppState::ChartCheck => return,
        AppState::SongSelect => {
            // Clear affordance lives inside the always-active search field.
            let rect = Rect::new(w * 0.95 - h * 0.05, h * 0.048, h * 0.05, h * 0.05);
            list.rrect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                rect.h / 2.0,
                rsing_render::SURFACE,
            );
            rsing_render::draw_icon(
                list,
                "cross",
                Rect::new(
                    rect.x + rect.w * 0.3,
                    rect.y + rect.h * 0.3,
                    rect.w * 0.4,
                    rect.h * 0.4,
                ),
                rsing_render::TEXT_DIM,
            );
            hits.push(HitRegion::new(rect, Action::ClearSearch).rounded(rect.h / 2.0));
            return;
        }
        AppState::Gameplay if !gameplay.paused => {
            hits.extend(
                gameplay
                    .hud(text, difficulty, w, h)
                    .into_iter()
                    .filter(|(.., command)| gameplay.visible || *command == Command::Skip)
                    .map(|(rect, _, command)| {
                        HitRegion::new(rect, Action::Command(command)).rounded(12.0 * s)
                    }),
            );
            return;
        }
        // The pause screen and the editor have their own controls.
        AppState::Gameplay | AppState::Editor | AppState::ConfirmEditor => return,
        AppState::ConfirmCanti => {
            hits.clear();
            let buttons = [
                (tr("Stay!"), Command::Back, ConfirmChoice::Resume),
                (
                    tr("Only while singing"),
                    Command::Restart,
                    ConfirmChoice::Restart,
                ),
                (tr("Completely"), Command::Confirm, ConfirmChoice::Abort),
            ];
            let rects = confirmation_layout(text, "", w, h).buttons(buttons.len(), s);
            let focus = Some(dialog_focus);
            draw_buttons(rects, &buttons, focus, gpu, text, list, w, h, hits);
            return;
        }
        AppState::ConfirmCopy => {
            hits.clear();
            let buttons = [
                (tr("Start empty"), Command::Restart, ConfirmChoice::Restart),
                (tr("Copy"), Command::Confirm, ConfirmChoice::Abort),
            ];
            let hint = confirmation_copy(state).1;
            let rects = confirmation_layout(text, hint, w, h).buttons(buttons.len(), s);
            let focus = Some(dialog_focus);
            draw_buttons(rects, &buttons, focus, gpu, text, list, w, h, hits);
            return;
        }
        AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit => {
            hits.clear();
            let buttons = [
                (tr("Continue later"), Command::Confirm, ConfirmChoice::Abort),
                (tr("End now"), Command::Restart, ConfirmChoice::Restart),
                (tr("Back"), Command::Back, ConfirmChoice::Resume),
            ];
            let rects = confirmation_layout(text, confirmation_copy(state).1, w, h)
                .buttons(buttons.len(), s);
            draw_buttons(
                rects,
                &buttons,
                Some(dialog_focus),
                gpu,
                text,
                list,
                w,
                h,
                hits,
            );
            return;
        }
        AppState::ConfirmExit | AppState::ConfirmQuit | AppState::ConfirmReset => {
            hits.clear();
            let confirm = tr(match state {
                AppState::ConfirmQuit => "Quit",
                AppState::ConfirmReset => "Reset",
                _ => "Leave",
            });
            let buttons = [
                (tr("Cancel"), Command::Back, ConfirmChoice::Resume),
                (confirm, Command::Confirm, ConfirmChoice::Abort),
            ];
            let hint = confirmation_copy(state).1;
            let rects = confirmation_layout(text, hint, w, h).buttons(buttons.len(), s);
            let focus = Some(dialog_focus);
            draw_buttons(rects, &buttons, focus, gpu, text, list, w, h, hits);
            return;
        }
    }
    let widths: Vec<f32> = controls
        .iter()
        .map(|(label, _)| {
            (text.measure(label, FontSpec::body(17.0 * s), None).0 + 32.0 * s).max(100.0 * s)
        })
        .collect();
    let total = widths.iter().sum::<f32>() + controls.len().saturating_sub(1) as f32 * 12.0 * s;
    // Below the disco ball, on the edge of the notice under it.
    let mut x = w * 0.93 - total;
    for ((label, action), width) in controls.into_iter().zip(widths) {
        button(
            gpu,
            text,
            list,
            hits,
            Rect::new(x, y, width, 36.0 * s),
            label,
            action,
            s,
            quit_focused,
        );
        x += width + 12.0 * s;
    }
}

/// Index of the control under a visible pointer; a screen-wide region such as
/// the splash is no control to point out.
pub(super) fn hovered(
    pointer: &PointerState,
    now: Duration,
    hits: &[HitRegion],
    w: f32,
    h: f32,
) -> Option<usize> {
    let index = hit_index(hits, pointer.position.filter(|_| pointer.visible(now))?)?;
    let r = hits[index].rect;
    (r.w < w || r.h < h).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let library = (0..3)
            .map(|i| rsing_library::SongIndexEntry {
                medley: None,
                title: format!("Synthetic song {i}"),
                artist: "Synthetic artist".into(),
                txt_path: format!("song{i}.txt").into(),
                folder: ".".into(),
                category: if i < 2 { "A" } else { "B" }.into(),
                metadata: Default::default(),
                lyrics: Default::default(),
                audio: None,
                video: None,
                cover: None,
                background: None,
                facts: Default::default(),
            })
            .collect();
        App::from_library(
            library,
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        )
    }

    #[test]
    fn only_the_right_arrow_reaches_the_button_that_quits() {
        let mut app = app();
        app.game.state = AppState::MainMenu;
        for _ in 0..5 {
            app.key_down(KeyCode::ArrowDown, None);
            assert!(!app.main_menu.quits());
        }
        assert_eq!(app.main_menu.cursor, 1, "around the rows");
        app.key_down(KeyCode::ArrowRight, None);
        assert!(app.main_menu.quits() && app.main_menu.selected().is_none());
        app.key_down(KeyCode::ArrowRight, None);
        assert!(app.main_menu.quits());
        for key in [KeyCode::ArrowUp, KeyCode::ArrowDown, KeyCode::ArrowLeft] {
            app.key_down(key, None);
            assert_eq!(app.main_menu.selected(), Some(Entry::Party), "{key:?}");
            app.key_down(KeyCode::ArrowRight, None);
        }
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::MainMenu);
        app.key_down(KeyCode::ArrowLeft, None);
        assert_eq!(app.main_menu.selected(), Some(Entry::Party), "as before");
        // The pointer marks it, too, and then a row again.
        target(&mut app, Action::Command(Command::Back));
        assert!(app.main_menu.quits());
        app.hit_regions[0].action = Action::Menu(2);
        app.mouse_move([21.0, 20.0]);
        assert_eq!(app.main_menu.selected(), Some(Entry::Statistics));
    }

    fn target(app: &mut App, action: Action) {
        app.hit_screen = Some(app.game.state);
        app.hit_regions = vec![HitRegion::new(Rect::new(0.0, 0.0, 100.0, 40.0), action)];
        app.mouse_move([20.0, 20.0]);
    }

    fn click(app: &mut App) {
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.mouse_button(winit::event::MouseButton::Left, false);
    }

    #[test]
    fn confirmations_reset_focus_and_escape_cancels_either_selection() {
        use rsing_ui::ConfirmChoice::{Abort, Resume};
        for (parent, dialog) in [
            (AppState::MainMenu, AppState::ConfirmQuit),
            (AppState::Gameplay, AppState::ConfirmExit),
        ] {
            let mut app = app();
            app.contest.game =
                rsing_ui::challenge::Challenge::new(vec!["A".into(), "B".into()], 2, 0)
                    .map(Into::into);
            app.game.state = parent;
            for cancel in [KeyCode::Enter, KeyCode::NumpadEnter, KeyCode::Escape] {
                app.dialog_focus = Abort;
                app.key_down(KeyCode::Escape, None);
                assert_eq!(app.game.state, dialog);
                assert_eq!(app.dialog_focus, Resume);
                app.key_down(cancel, None);
                assert_eq!(app.game.state, parent);
                assert!(!app.quit_requested);
            }
            app.key_down(KeyCode::Escape, None);
            app.key_down(KeyCode::ArrowRight, None);
            assert_eq!(app.dialog_focus, Abort);
            assert_eq!(app.game.state, dialog);
            app.key_down(KeyCode::Escape, None);
            assert_eq!(app.game.state, parent);
            app.key_down(KeyCode::Escape, None);
            app.key_down(KeyCode::Tab, None);
            app.modifiers = ModifiersState::SHIFT;
            app.key_down(KeyCode::Tab, None);
            assert_eq!(app.dialog_focus, Resume);
            app.key_down(KeyCode::ArrowRight, None);
            app.key_down(KeyCode::Enter, None);
            match dialog {
                AppState::ConfirmQuit => assert!(app.quit_requested),
                AppState::ConfirmExit => assert_eq!(app.game.state, AppState::ChallengeRound),
                _ => assert_eq!(app.game.state, AppState::PartyMenu),
            }
        }
    }

    #[test]
    fn canti_asks_before_he_goes_and_comes_back_without_a_question() {
        use rsing_library::CantiPlace::{Everywhere, NotSinging, Nowhere};
        use rsing_ui::settings_page::Row;
        let place = Row::Canti.category().rows().position(|r| r == Row::Canti);
        let place_of_canti = place.unwrap();
        let ask = |app: &mut App| {
            app.game.state = AppState::Settings;
            app.settings.canti = Everywhere;
            app.settings_page.focus(Row::Canti);
        };
        let mut app = app();
        for (keys, place) in [
            (&[KeyCode::Enter][..], Everywhere),
            (&[KeyCode::Escape], Everywhere),
            (&[KeyCode::ArrowRight, KeyCode::Enter], NotSinging),
            (
                &[KeyCode::ArrowRight, KeyCode::Tab, KeyCode::Enter],
                Nowhere,
            ),
        ] {
            for open in [KeyCode::ArrowLeft, KeyCode::ArrowRight, KeyCode::Enter] {
                ask(&mut app);
                app.key_down(open, None);
                assert_eq!(app.game.state, AppState::ConfirmCanti);
                assert_eq!(app.settings.canti, Everywhere, "nothing before the answer");
                for key in keys {
                    app.key_down(*key, None);
                }
                assert_eq!(app.game.state, AppState::Settings);
                assert_eq!(app.settings.canti, place, "{keys:?}");
            }
            if place != Everywhere {
                app.key_down(KeyCode::ArrowLeft, None);
                assert_eq!(app.game.state, AppState::Settings, "no question");
                assert_eq!(app.settings.canti, Everywhere);
            }
        }
        for (command, place) in [
            (Command::Back, Everywhere),
            (Command::Restart, NotSinging),
            (Command::Confirm, Nowhere),
        ] {
            for open in [
                Action::Menu(place_of_canti),
                Action::Setting(place_of_canti, 1),
            ] {
                ask(&mut app);
                app.mouse_action(open);
                app.mouse_action(Action::Command(command));
                assert_eq!(app.game.state, AppState::Settings);
                assert_eq!(app.settings.canti, place);
            }
        }
    }

    #[test]
    fn confirmation_mouse_and_keyboard_follow_the_same_action() {
        use rsing_ui::ConfirmChoice::{Abort, Resume};
        let mut app = app();
        app.open_confirmation(AppState::ConfirmQuit);
        target(&mut app, Action::Command(Command::Confirm));
        assert_eq!(app.dialog_focus, Abort);
        app.key_down(KeyCode::Enter, None);
        assert!(app.quit_requested);

        app.quit_requested = false;
        app.open_confirmation(AppState::ConfirmQuit);
        target(&mut app, Action::Command(Command::Confirm));
        // Clicking a label remains direct even after keyboard navigation.
        app.key_down(KeyCode::ArrowLeft, None);
        assert_eq!(app.dialog_focus, Resume);
        target(&mut app, Action::Command(Command::Confirm));
        click(&mut app);
        assert!(app.quit_requested);

        app.quit_requested = false;
        app.open_confirmation(AppState::ConfirmQuit);
        app.dialog_focus = Abort;
        app.mouse_action(Action::Command(Command::Back));
        assert_eq!(app.game.state, AppState::MainMenu);
        assert!(!app.quit_requested);
    }

    #[test]
    fn challenge_round_arrows_reach_the_choice_and_standings_without_drawing() {
        use rsing_ui::challenge::RoundFocus;
        let mut app = app();
        app.game.state = AppState::ChallengeRound;
        app.contest.game =
            rsing_ui::challenge::Challenge::new(vec!["A".into(), "B".into()], 2, 0).map(Into::into);
        app.contest.challenge_mut().unwrap().choices =
            rsing_ui::contest::choices(&app.game.library, Vec::new());
        use rsing_ui::contest_screen::Focus;
        let filters = |app: &App| {
            app.contest
                .controls
                .targets(app.contest.game.as_ref().unwrap(), false, None)
                .into_iter()
                .filter(|(focus, _)| matches!(focus, Focus::Kind | Focus::Shelf))
                .collect::<Vec<_>>()
        };
        let fields = filters(&app);
        assert_eq!(fields.len(), 1);
        assert_eq!(fields[0].1.x + fields[0].1.w / 2.0, 640.0);
        app.key_down(KeyCode::ArrowUp, None);
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Kind);
        app.key_down(KeyCode::ArrowRight, None);
        let choice = |app: &App| app.contest.challenge().unwrap().current().unwrap().choice;
        assert_eq!(choice(&app), [1, 0]);
        assert_eq!(filters(&app).len(), 2);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Value);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(choice(&app), [1, 1]);
        // The wheel turns the field below the pointer, or else the one with the focus.
        target(&mut app, Action::Command(Command::Random));
        app.mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(choice(&app), [1, 0]);
        target(&mut app, Action::ChallengeChoice(RoundFocus::Kind, 1));
        app.mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, 1.0));
        assert_eq!(choice(&app), [0, 0]);
        app.contest.challenge_mut().unwrap().focus = RoundFocus::Kind;
        app.key_down(KeyCode::ArrowUp, None);
        assert!(matches!(app.contest.controls.focus, Focus::Person(_)));
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.contest.controls.focus, Focus::Kind);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Primary);
        assert_eq!(
            app.contest.challenge().unwrap().current().unwrap().song(),
            None
        );
        app.key_down(KeyCode::Enter, None);
        assert!(app.contest.controls.filter_confirmed);
        assert!(app
            .contest
            .challenge()
            .unwrap()
            .current()
            .unwrap()
            .song()
            .is_none());
        app.key_down(KeyCode::Enter, None);
        assert!(filters(&app).is_empty());
        app.key_down(KeyCode::ArrowUp, None);
        assert_eq!(app.contest.controls.focus, Focus::Microphones);
        app.key_down(KeyCode::ArrowDown, None);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Table);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeTable);
        assert_eq!(
            app.contest.challenge().unwrap().current().unwrap().jokers,
            5
        );
    }

    #[test]
    fn challenge_offers_all_categories_after_a_medley() {
        let mut app = app();
        let categories = app.song_select.categories.clone();
        app.song_select = rsing_ui::SongSelectState::for_medley(&app.game.library);
        assert!(app.song_select.categories.len() < categories.len());
        app.game.state = AppState::PartyMenu;
        target(&mut app, Action::Card(0));
        click(&mut app);
        assert_eq!(app.game.state, AppState::ChallengeSetup);
        assert_eq!(app.song_select.categories, categories);
        assert!(!app.song_select.medley_only);
    }

    #[test]
    fn challenge_mouse_keyboard_retry_and_confirmed_exit() {
        let mut app = app();
        app.game.state = AppState::PartyMenu;
        target(&mut app, Action::Card(0));
        click(&mut app);
        assert_eq!(app.game.state, AppState::ChallengeSetup);
        app.mouse_action(Action::ChallengeCount(1));
        assert_eq!(app.challenge_setup.players.num_players, 3);
        assert_eq!(app.challenge_setup.rounds, 6);
        app.mouse_action(Action::Player(2));
        assert_eq!(app.game.state, AppState::Profiles);
        app.mouse_action(Action::Profile(50));
        app.key_down(KeyCode::KeyX, Some('X'));
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.challenge_setup.players.result()[2], "X");
        app.mouse_action(Action::Command(Command::Confirm));
        assert_eq!(app.game.state, AppState::ChallengeRound);
        use rsing_ui::challenge::RoundFocus;
        // By folders, and of these the first one.
        app.mouse_action(Action::ChallengeChoice(RoundFocus::Kind, 1));
        app.mouse_action(Action::Command(Command::Random));
        let round = app.contest.challenge().unwrap().current().unwrap();
        let first = round.singers()[0];
        let selected = round.song().unwrap();
        assert_eq!(app.game.library[selected].category, "A");
        assert_eq!(round.jokers, 5);
        // Tab selects the table; it must never silently spend a joker.
        app.key_down(KeyCode::Tab, None);
        assert_eq!(
            app.contest.challenge().unwrap().current().unwrap().jokers,
            5
        );
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeTable);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        // Left selects the joker, but a direct Sing click still means Sing.
        app.key_down(KeyCode::ArrowLeft, None);
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Joker);
        // A stale click cannot change the filter or steal focus.
        app.mouse_action(Action::ChallengeChoice(RoundFocus::Value, 1));
        let round = app.contest.challenge().unwrap().current().unwrap();
        assert_eq!((round.choice, round.jokers), ([1, 0], 5));
        assert_eq!(app.contest.challenge().unwrap().focus, RoundFocus::Joker);
        assert_eq!(round.song(), Some(selected));
        app.mouse_action(Action::Command(Command::Confirm));
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.session.num_players, 2);
        assert_eq!(
            app.game.players.names[0],
            app.contest.challenge().unwrap().name(first)
        );
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        app.key_down(KeyCode::Enter, None);
        app.begin_gameplay(); // Missing synthetic chart must not award a draw.
        assert_eq!(app.game.state, AppState::ChallengeRound);
        assert!(app.contest.notice.is_some());
        assert_eq!(app.contest.challenge().unwrap().completed, 0);
        let jokers = |app: &App| app.contest.challenge().unwrap().current().unwrap().jokers;
        let before = jokers(&app);
        assert_eq!(
            app.contest.challenge().unwrap().current().unwrap().song(),
            None
        );
        app.mouse_action(Action::Command(Command::Random));
        let redrawn = app.contest.challenge().unwrap().current().unwrap().song();
        assert!(redrawn.is_some_and(|song| song != selected));
        assert_eq!(jokers(&app), before);
        assert!(app.contest.notice.is_none());
        app.game.state = AppState::ConfirmExit;
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        let standings = Action::Party(rsing_ui::party_screen::Target::Action(
            rsing_ui::contest_screen::Focus::Table,
        ));
        app.mouse_action(standings);
        assert_eq!(app.game.state, AppState::ChallengeTable);
        app.mouse_button(winit::event::MouseButton::Right, true);
        app.mouse_button(winit::event::MouseButton::Right, false);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        let round = app.contest.challenge().unwrap().current().unwrap();
        assert_eq!((round.song(), round.jokers), (redrawn, before));
        app.mouse_action(standings);
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ConfirmChallengeExit);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::ChallengeTable);
        assert!(app.contest.game.is_some());
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PartyMenu);
        assert!(app.contest.game.is_none());
        app.start_sing();
        assert_eq!(app.game.state, AppState::PlayerSelect);
    }

    #[test]
    fn challenge_completes_two_rounds_once_with_two_mic_roles() {
        let mut app = app();
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup = rsing_ui::challenge::Setup::new(&["Alex".into(), "Sam".into()]);
        app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        app.key_down(KeyCode::Enter, None);
        for completed in 0..2 {
            app.key_down(KeyCode::KeyR, None);
            app.key_down(KeyCode::Enter, None);
            assert_eq!(app.game.state, AppState::Countdown);
            app.game.tick_countdown(3000.0);
            let song = rsing_format::parse_song(
                "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 Test\nE\n",
            );
            let clock = Arc::new(SongClock::new());
            app.screen = Screen::Gameplay(Box::new(GameplaySession {
                voices: rsing_ui::SongVoice::all(&song),
                engine: rsing_ui::GameplayEngine::new(
                    &song,
                    2,
                    44100,
                    2048,
                    clock.clone(),
                    rsing_scoring::Difficulty::Easy,
                ),
                song,
                audio: AudioPlayer::new(Some(clock)),
                video: None,
                mic: rsing_platform::mic::MicCapture::new(44100, 2048, 2),
                num_players: 2,
                names: app.game.players.names.clone(),
                recording: None,
                show: Default::default(),
                audio_duration_ms: None,
                audio_started: false,
                paused: false,
                playback: Default::default(),
            }));
            app.finish_song();
            assert_eq!(app.game.state, AppState::Results);
            assert_eq!(app.results.len(), 2);
            assert_eq!(app.results_destination(), Some("Standings"));
            assert_eq!(app.contest.challenge().unwrap().completed, completed + 1);
            assert!(matches!(app.screen, Screen::None));
            assert!(app.results_media.is_some());
            app.finish_song(); // Duplicate completion has no session to consume.
            assert_eq!(app.game.state, AppState::Results);
            app.show_for(6000.0);
            app.mouse_button(winit::event::MouseButton::Right, true);
            app.mouse_button(winit::event::MouseButton::Right, false);
            assert_eq!(app.game.state, AppState::ChallengeTable);
            assert!(app.results_media.is_none());
            assert_eq!(app.contest.challenge().unwrap().completed, completed + 1);
            if completed == 1 {
                // A second press that waited while the song closed, and one
                // right after the first frame, leave the final standings.
                app.key_down(KeyCode::Enter, None);
                app.show_for(300.0);
                app.key_down(KeyCode::Escape, None);
                assert_eq!(app.game.state, AppState::ChallengeTable);
                app.show_for(1000.0);
            }
            app.key_down(KeyCode::Enter, None);
        }
        assert_eq!(app.game.state, AppState::PartyMenu);
        assert!(app.contest.game.is_none());
    }

    #[test]
    fn right_button_is_escape_once_per_click_on_every_screen() {
        let mut app = app();
        for (from, to) in [
            (AppState::Splash, AppState::MainMenu),
            (AppState::MainMenu, AppState::ConfirmQuit),
            (AppState::Settings, AppState::MainMenu),
            (AppState::SingMenu, AppState::MainMenu),
            (AppState::PartyMenu, AppState::MainMenu),
            (AppState::PlayerSelect, AppState::SingMenu),
            (AppState::ChallengeSetup, AppState::PartyMenu),
            (AppState::Party, AppState::PartyMenu),
            (AppState::OpenMic, AppState::PartyMenu),
            (AppState::SavedGame, AppState::PartyMenu),
            (AppState::SongSelect, AppState::PlayerSelect),
            (AppState::Countdown, AppState::SongSelect),
            (AppState::Gameplay, AppState::ConfirmExit),
            (AppState::ConfirmExit, AppState::Gameplay),
            (AppState::ConfirmQuit, AppState::MainMenu),
            (AppState::PitchTest, AppState::Settings),
            (AppState::Results, AppState::SongSelect),
        ] {
            app.game.state = from;
            app.show_for(1000.0);
            // Back works anywhere, including without a rendered click target.
            app.hit_screen = None;
            app.mouse_button(winit::event::MouseButton::Right, true);
            assert_eq!(app.game.state, to, "right press from {from:?}");
            app.mouse_button(winit::event::MouseButton::Right, false);
            assert_eq!(app.game.state, to, "right release from {from:?}");
        }
    }

    #[test]
    fn right_button_cancels_a_pending_left_click() {
        let mut app = app();
        app.game.state = AppState::MainMenu;
        target(&mut app, Action::Menu(0));
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
        target(&mut app, Action::Command(Command::Confirm));
        app.mouse_button(winit::event::MouseButton::Left, false);
        assert!(!app.quit_requested);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
    }

    #[test]
    fn click_navigates_and_keyboard_invalidates_pending_click() {
        let mut app = app();
        app.game.state = AppState::MainMenu;
        target(&mut app, Action::Menu(3));
        click(&mut app);
        assert_eq!(app.game.state, AppState::Settings);
        target(&mut app, Action::Menu(0));
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.key_down(KeyCode::Escape, None);
        app.mouse_button(winit::event::MouseButton::Left, false);
        assert_eq!(app.game.state, AppState::MainMenu);
        assert!(app.pitch_test.is_none());
        target(&mut app, Action::Menu(0));
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.pointer.leave();
        app.mouse_button(winit::event::MouseButton::Left, false);
        assert_eq!(app.game.state, AppState::MainMenu);
    }

    #[test]
    fn song_click_selects_then_starts_and_category_leaves_search() {
        let mut app = app();
        app.game.state = AppState::SongSelect;
        app.update_song_select(16.0);
        target(&mut app, Action::Song(1));
        click(&mut app);
        assert_eq!(app.song_select.cursor, 1);
        assert_eq!(app.game.state, AppState::SongSelect);
        // A second click before a fresh frame cannot start stale content.
        click(&mut app);
        assert_eq!(app.game.state, AppState::SongSelect);
        target(&mut app, Action::Song(1));
        click(&mut app);
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.session.song_index, Some(1));
        app.mouse_action(Action::Command(Command::Back));
        app.song_select
            .set_filter("Synthetic".into(), &app.game.library);
        // "All songs" comes before the folders "A" and "B".
        app.mouse_action(Action::Category(2));
        assert!(app.song_select.filter.is_empty());
        assert_eq!(app.song_select.group().map(|g| g.code()), Some("B"));
        assert_eq!(app.song_select.selected(&app.game.library), Some(2));
    }

    #[test]
    fn scrolling_cannot_arm_profile_deletion() {
        let mut app = app();
        app.game.state = AppState::Profiles;
        app.statistics.profiles = vec![rsing_library::stats::Person::named("Alex".into())];
        target(&mut app, Action::RemoveProfile(0));
        click(&mut app);
        assert!(app.statistics.profile_delete_target.is_some());
        app.mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -1.0));
        assert_eq!(app.statistics.profile_cursor, 59);
    }

    #[test]
    fn modal_and_wheel_do_not_activate_underlying_menu() {
        let mut app = app();
        app.game.state = AppState::MainMenu;
        target(&mut app, Action::Menu(0));
        app.game.state = AppState::ConfirmQuit;
        click(&mut app);
        app.mouse_wheel(winit::event::MouseScrollDelta::LineDelta(0.0, -2.0));
        assert_eq!(app.game.state, AppState::ConfirmQuit);
        target(&mut app, Action::Command(Command::Back));
        click(&mut app);
        assert_eq!(app.game.state, AppState::MainMenu);
        app.game.state = AppState::ConfirmQuit;
        target(&mut app, Action::Command(Command::Confirm));
        click(&mut app);
        assert!(app.quit_requested);
    }
    #[test]
    fn medley_clicks_add_remove_clear_and_start_without_leaving_browser() {
        let mut app = app();
        for song in &mut app.game.library {
            song.medley = Some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 100.0,
                automatic: true,
            });
        }
        app.open_medley();
        app.game.state = AppState::Medley;
        app.mouse_action(Action::Menu(0));
        assert_eq!(app.game.state, AppState::SongSelect);
        app.mouse_action(Action::MedleyQueue(0));
        assert_eq!(app.game.state, AppState::SongSelect);
        let count = app.song_select.visible(&app.game.library).len();
        for _ in 0..count {
            app.mouse_action(Action::Song(0));
        }
        assert_eq!(app.medley.queue.len(), count);
        assert!(app.song_select.visible(&app.game.library).is_empty());
        assert_eq!(app.game.state, AppState::SongSelect);
        app.mouse_action(Action::Command(Command::Confirm));
        assert_eq!(app.medley.queue.len(), count);
        app.mouse_action(Action::MedleyQueue(2));
        assert_eq!(app.song_select.visible(&app.game.library).len(), 1);
        app.mouse_action(Action::Command(Command::Confirm));
        assert_eq!(app.medley.queue.len(), count);
        app.mouse_action(Action::MedleyQueue(1));
        assert!(app.medley.queue.is_empty());
        app.mouse_action(Action::Song(app.song_select.cursor));
        assert_eq!(app.medley.queue.len(), 1);
        app.mouse_action(Action::MedleyQueue(0));
        assert_eq!(app.game.state, AppState::Countdown);
    }
}
