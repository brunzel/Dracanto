//! Less frequent operations available through View / Share. Keep the actual
//! commands on their screens, including checks before saving or deleting.
use super::*;
use rsing_ui::editor::Command as Edit;
use rsing_ui::list_panel::{Cursor, Line, Press, View};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Run {
    Key(KeyCode, ModifiersState),
    Panel(Press),
    Edit(Edit),
    Queue(usize),
    Standings,
    Letters,
    SearchProfiles,
    Fullscreen,
}

#[derive(Default)]
pub(super) struct Rows(pub(super) Vec<(String, Run)>);

impl Rows {
    fn add(&mut self, label: &'static str, action: Run) {
        self.0.push((tr(label).into(), action));
    }
    fn key(&mut self, label: &'static str, code: KeyCode) {
        self.add(label, Run::Key(code, ModifiersState::empty()));
    }
    fn shift(&mut self, label: &'static str, code: KeyCode) {
        self.add(label, Run::Key(code, ModifiersState::SHIFT));
    }
    fn level(&mut self, label: &'static str, less: KeyCode, more: KeyCode) {
        for (prefix, code) in [("−", less), ("+", more)] {
            self.0.push((
                format!("{prefix}  {}", tr(label)),
                Run::Key(code, ModifiersState::empty()),
            ));
        }
    }
}

pub(super) struct Actions {
    state: AppState,
    list: bool,
    paused: bool,
    rows: Rows,
    cursor: Cursor,
}

impl PadInput {
    pub(crate) fn actions_open(&self) -> bool {
        self.actions.is_some()
    }

    pub(crate) fn action_view(&self) -> Option<View> {
        let actions = self.actions.as_ref()?;
        let rows = &actions.rows.0;
        Some(
            View {
                title: tr("Actions and help").into(),
                note: pad::hint(
                    "Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back",
                )
                .into_owned(),
                ..Default::default()
            }
            .rows(&actions.cursor, rows.len(), |i| Line {
                text: rows[i].0.clone(),
                ..Default::default()
            }),
        )
    }
}

impl App {
    fn song_actions(&self, rows: &mut Rows) {
        use KeyCode::*;
        let list = &self.song_select;
        let selected = list.selected(&self.game.library).is_some();
        rows.key(if selected { "Song menu" } else { "Playlists" }, F8);
        if self.medley.enabled {
            let queue = &self.medley.queue;
            if queue.len() > 1 {
                rows.shift("Sing shuffled", F9);
            }
            if !queue.is_empty() {
                rows.key("Remove last song", Delete);
                rows.add("Clear queue", Run::Queue(1));
            }
            if queue.len() > rsing_ui::medley_queue::QUEUE_ROWS {
                for (arrow, code) in [("↑", PageUp), ("↓", PageDown)] {
                    rows.0.push((
                        format!("{} {arrow}", tr("Page through the queue")),
                        Run::Key(code, ModifiersState::SHIFT),
                    ));
                }
            }
        }
        rows.add("Search", Run::Letters);
        if list.filter.is_empty() && !self.game.library.is_empty() {
            rows.key("Change grouping", F4);
        }
        let several = list.visible_indices().len() > 1;
        if several && list.sortable() && (self.medley.enabled || !self.statistics.asks()) {
            rows.key("Sort songs", F6);
        }
        if selected && !self.statistics.asks() && !self.statistics.suspended {
            rows.shift("Choose playlist", F5);
        }
        if self.game.library.len() > usize::from(selected) {
            rows.shift("Random song from all groups", Tab);
        }
        if several {
            rows.key("First song", Home);
            rows.key("Last song", End);
        }
        if list.can_change_group() {
            for (arrow, key) in [("↑", ArrowUp), ("↓", ArrowDown)] {
                rows.0.push((
                    format!("{} {arrow}", tr("Jump by group initial")),
                    Run::Key(key, ModifiersState::SHIFT),
                ));
            }
        }
        rows.add(
            "Read the songs again",
            Run::Key(KeyR, ModifiersState::CONTROL),
        );
        if !self.medley.enabled {
            rows.add(
                "Song from a MIDI file",
                Run::Key(KeyM, ModifiersState::CONTROL),
            );
        }
    }

    fn stage_actions(&self, rows: &mut Rows) {
        use KeyCode::*;
        if !self.user_paused() {
            if !self.game.session.karaoke {
                rows.key("Change the view", KeyV);
                if !self.in_contest() {
                    rows.key("Hide or show the lyrics", KeyL);
                }
                rows.key("Change the difficulty", KeyD);
            }
            rows.key("Camera on or off", KeyW);
            rows.key("Picture format", KeyA);
        } else {
            rows.key("Restart", KeyR);
        }
        rows.key("Open settings", KeyE);
        rows.key("Toggle vocals", KeyK);
        rows.level("Original vocals", KeyU, KeyI);
    }

    pub(super) fn actions_here(&self) -> Rows {
        use KeyCode::*;
        let mut rows = Rows::default();
        if self.editor_has_help() {
            rows.0.extend(
                self.editor_actions()
                    .into_iter()
                    .map(|(name, edit)| (name, Run::Edit(edit))),
            );
            if rows.0.is_empty() {
                return rows;
            }
        } else {
            rows.key("Help for this screen", F1);
        }
        if self.panel_open() {
            let around = panels::Surroundings {
                library: &self.game.library,
                root: &self.library_root,
                folders: &self.settings.song_folders,
                reading: self.library_reading.is_some(),
                imported: self.statistics.imported,
            };
            if let Some(view) = self.panels.view(&around) {
                for button in view.buttons {
                    if !matches!(button.press, Press::Enter | Press::Back) {
                        rows.0.push((button.label, Run::Panel(button.press)));
                    }
                }
            }
        } else if !self.setting_list_open() {
            if stats::shows_save_status(self.game.state, self.medley.enabled)
                && (self.statistics.asks()
                    || self.statistics.suspended
                    || self.game.state == AppState::Profiles
                        && self.statistics.profile_error.is_some()
                    || self.game.state == AppState::Stats && self.statistics.ui.error.is_some())
            {
                rows.key("Retry saving", F5);
            }
            match self.game.state {
                AppState::SongSelect if !self.jukebox.on() => self.song_actions(&mut rows),
                AppState::Gameplay => self.stage_actions(&mut rows),
                AppState::OpenMic => {
                    if self.phone_desk.phones().is_some() {
                        rows.key("Print QR code", KeyP);
                    }
                    if self.open_mic.page.table
                        && self.open_mic.page.played > 0
                        && self.checked_players().is_none()
                    {
                        rows.add("New standings", Run::Standings);
                    }
                }
                AppState::Results => {
                    rows.key("Show everything at once", Space);
                    if self.open_mic.page.running {
                        rows.key("Toggle auto-start", KeyA);
                    }
                }
                AppState::Stats if !self.statistics.ui.adjusting => {
                    rows.add("Search", Run::Letters);
                    rows.key("Filter by player", F2);
                    rows.key("Delete results", Delete);
                    if self.statistics.notice
                        == Some("Results are not saved. Retry or press Q to quit without saving.")
                    {
                        rows.key("Quit without saving", KeyQ);
                    }
                }
                AppState::PlayerSelect => rows.key("Choose a profile", F2),
                AppState::ChallengeSetup | AppState::Party
                    if self.game.state == AppState::ChallengeSetup || self.party_setup_open() =>
                {
                    rows.key("Choose a profile", F2);
                    rows.add("Search", Run::SearchProfiles);
                    if self.game.state == AppState::ChallengeSetup {
                        rows.key("Options", KeyO);
                    }
                }
                AppState::Profiles | AppState::ContestBreak if self.typed_text().is_some() => {
                    rows.add("Letters", Run::Letters);
                    if self.game.state == AppState::Profiles
                        && self
                            .statistics
                            .can_remove_profile(self.statistics.profile_cursor)
                    {
                        rows.key("Delete profile", Delete);
                    }
                }
                _ => {}
            }
            if let Some(music) = self.music().filter(|_| self.phone_desk.card().is_none()) {
                use stage_settings::Music;
                let label = match music {
                    Music::Preview => "Preview volume",
                    Music::Collage => "Collage volume",
                    Music::Song => "Song volume",
                };
                rows.level(label, PageDown, PageUp);
            }
        }
        if self.phone_desk.card().is_some() {
            rows.0.push((
                format!("{} · {}", tr("Sing with your phone"), tr("Close")),
                Run::Key(phones::KEY, ModifiersState::empty()),
            ));
        } else {
            rows.key("Sing with your phone", phones::KEY);
        }
        rows.add("Full screen on or off", Run::Fullscreen);
        rows.key("Save a picture of the screen", F12);
        // Keep the main actions easy to reach even with a long queue.
        if self.game.state == AppState::SongSelect && self.medley.enabled && !self.panel_open() {
            for (i, &index) in self.medley.queue.iter().enumerate() {
                if let Some(song) = self.game.library.get(index) {
                    rows.0.push((
                        format!("{} · {}. {}", tr("Remove"), i + 1, song.title),
                        Run::Queue(i + 2),
                    ));
                }
            }
        }
        rows
    }

    pub(crate) fn open_pad_actions(&mut self) -> bool {
        let rows = self.actions_here();
        if rows.0.is_empty() {
            return false;
        }
        self.browsing.held.stop();
        self.pointer.cancel();
        self.shuffle.touch();
        self.gamepad.actions = Some(Actions {
            state: self.game.state,
            list: self.panel_open(),
            paused: self.user_paused(),
            rows,
            cursor: Cursor::default(),
        });
        self.gamepad.held_on = None;
        true
    }

    pub(super) fn dismiss_stale_actions(&mut self) {
        if self.gamepad.actions.as_ref().is_some_and(|a| {
            a.state != self.game.state
                || a.list != self.panel_open()
                || a.paused != self.user_paused()
                || self.help.is_some()
        }) {
            self.gamepad.actions = None;
        }
    }

    pub(super) fn action_button(&mut self, button: Button, repeat: bool) {
        self.dismiss_stale_actions();
        let Some(actions) = &mut self.gamepad.actions else {
            return;
        };
        use Button::*;
        let press = match button {
            Up | LeftShoulder => Press::Up,
            Down | RightShoulder => Press::Down,
            Left | LeftTrigger => Press::PageUp,
            Right | RightTrigger => Press::PageDown,
            _ if repeat => return,
            East | Button::View => Press::Back,
            Start | South => Press::Enter,
            _ => return,
        };
        if actions.cursor.press(press, actions.rows.0.len()) {
            return;
        }
        let actions = self.gamepad.actions.take().unwrap();
        self.gamepad.held_on = None;
        if press == Press::Back {
            return;
        }
        let selected = &actions.rows.0[actions.cursor.at];
        // Libraries, guests and open files may have changed in the meantime.
        if !self.actions_here().0.contains(selected) {
            return;
        }
        let naming = self.names_something();
        match selected.1 {
            Run::Key(key, mods) => self.pad_key(key, None, mods),
            Run::Panel(press) => self.click_panel(rsing_ui::list_panel::Target::Press(press)),
            Run::Edit(command) => self.run_editor_action(command),
            Run::Standings => self.open_mic_target(rsing_ui::open_mic::Target::StartOver),
            Run::Queue(index) => self.medley_queue_action(index),
            Run::Letters => self.open_letters(),
            Run::SearchProfiles => {
                self.open_profiles();
                self.open_letters();
            }
            Run::Fullscreen => self.toggle_fullscreen(),
        }
        if !naming && self.names_something() && self.gamepad.keyboard.is_none() {
            self.open_letters();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gamepad::tests::{press, KeysAgain};

    fn highlight(app: &mut App, command: Run) {
        press(app, Button::View);
        let menu = app.gamepad.actions.as_ref().unwrap();
        let index = menu.rows.0.iter().position(|row| row.1 == command).unwrap();
        for _ in 0..index {
            press(app, Button::Down);
        }
        assert_eq!(app.gamepad.actions.as_ref().unwrap().cursor.at, index);
    }

    #[test]
    fn deleting_a_profile_with_a_controller_starts_on_cancel() {
        let _reset = KeysAgain;
        let mut app = crate::medley::tests::app();
        app.game.state = AppState::Profiles;
        app.statistics.profile_target = Some(rsing_ui::ProfileTarget::Sing(0));
        app.statistics.profiles = vec![rsing_library::stats::Person::named("Sam".into())];
        highlight(&mut app, Run::Key(KeyCode::Delete, ModifiersState::empty()));
        press(&mut app, Button::South);
        assert_eq!(app.statistics.profile_cursor, 59);
        assert_eq!(
            app.statistics.profile_delete_target.as_ref().unwrap().name,
            "Sam"
        );
        press(&mut app, Button::East);
        assert_eq!(app.statistics.profile_cursor, 0);
        assert!(app.statistics.profile_delete_target.is_none());
        assert_eq!(app.statistics.profiles.len(), 1);
    }

    #[test]
    fn search_in_setup_opens_the_profile_list_and_the_keyboard() {
        let _reset = KeysAgain;
        for kind in [
            rsing_library::ContestKind::Teams,
            rsing_library::ContestKind::Single,
        ] {
            let mut app = crate::medley::tests::app();
            app.open_contest_setup(kind);
            highlight(&mut app, Run::SearchProfiles);
            press(&mut app, Button::South);
            assert_eq!(app.game.state, AppState::Profiles);
            assert!(app.gamepad.letters().is_some());
        }
    }

    #[test]
    fn song_actions_match_the_current_group_and_search() {
        let mut app = crate::medley::tests::app();
        app.game.state = AppState::SongSelect;
        app.song_select
            .set_playlists(vec![("Queue".to_owned(), vec![2, 1, 0])], &app.game.library);
        assert!(app
            .song_select
            .show_group(&app.game.library, "/playlist/Queue"));
        let offered = |app: &App, key: KeyCode, held: ModifiersState| {
            app.actions_here()
                .0
                .iter()
                .any(|row| row.1 == Run::Key(key, held))
        };
        let sort = |app: &App| offered(app, KeyCode::F6, ModifiersState::empty());
        let jump = |app: &App| offered(app, KeyCode::ArrowDown, ModifiersState::SHIFT);
        assert!(!sort(&app) && jump(&app));
        app.song_select
            .set_filter("Synthetic".into(), &app.game.library);
        assert!(sort(&app) && !jump(&app));
        assert!(!offered(&app, KeyCode::ArrowUp, ModifiersState::SHIFT));
        assert!(!offered(&app, KeyCode::F4, ModifiersState::empty()));
        for filter in ["Synthetic 1", "No such title"] {
            app.song_select.set_filter(filter.into(), &app.game.library);
            assert!(!sort(&app) && !jump(&app));
            for key in [KeyCode::Home, KeyCode::End] {
                assert!(!offered(&app, key, ModifiersState::empty()));
            }
        }
        app.song_select.set_filter(String::new(), &app.game.library);
        assert!(jump(&app));
        assert!(offered(&app, KeyCode::F4, ModifiersState::empty()));
    }

    #[test]
    fn the_controller_can_remove_one_song_and_cancel_or_clear_the_queue() {
        let _reset = KeysAgain;
        let mut app = crate::medley::tests::app();
        app.game.state = AppState::SongSelect;
        app.medley.enabled = true;
        app.medley.queue = vec![0, 1, 2];
        highlight(&mut app, Run::Queue(3));
        press(&mut app, Button::South);
        assert_eq!(app.medley.queue, [0, 2]);
        highlight(&mut app, Run::Queue(1));
        press(&mut app, Button::East);
        assert_eq!(app.medley.queue, [0, 2]);
        highlight(&mut app, Run::Queue(1));
        press(&mut app, Button::South);
        assert!(app.medley.queue.is_empty());
    }

    #[test]
    fn only_a_played_open_mic_table_offers_new_standings() {
        let _reset = KeysAgain;
        let mut app = crate::medley::tests::app();
        app.game.state = AppState::OpenMic;
        let offers_reset = |app: &App| {
            app.actions_here()
                .0
                .iter()
                .any(|row| row.1 == Run::Standings)
        };
        app.open_mic.page.table = true;
        assert!(!offers_reset(&app));
        app.open_mic.page.played = 1;
        assert!(offers_reset(&app));
        app.open_mic.page.table = false;
        assert!(!offers_reset(&app));
    }

    #[test]
    fn stale_commands_do_not_act_on_the_next_screen() {
        let _reset = KeysAgain;
        let mut app = crate::medley::tests::app();
        app.game.state = AppState::SongSelect;
        highlight(&mut app, Run::Letters);
        app.game.state = AppState::MainMenu;
        app.action_button(Button::South, false);
        assert!(!app.gamepad.actions_open());
        assert!(app.gamepad.letters().is_none());
        highlight(&mut app, Run::Key(KeyCode::F1, ModifiersState::empty()));
        press(&mut app, Button::South);
        assert!(app.help.is_some());
    }
}
