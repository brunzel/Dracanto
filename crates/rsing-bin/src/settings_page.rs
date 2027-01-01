//! Keys and mouse of the settings page.

use rsing_library::{CantiPlace, Settings};
use rsing_platform::keyboard::BACKSPACE_IS_DELETE;
use rsing_ui::list_panel::Press;
use rsing_ui::settings_page::Row;
use rsing_ui::{AppState, ConfirmChoice};
use winit::keyboard::KeyCode;

use super::App;

impl App {
    /// Whether all values of a setting are shown to choose from.
    pub(super) fn setting_list_open(&self) -> bool {
        self.game.state == AppState::Settings && self.settings_page.list.is_some()
    }

    /// The keys of the open list. They mean what they mean in every list.
    fn setting_list_key(&mut self, key: KeyCode) {
        let Some(press) = super::panels::press_of(key, false) else {
            return;
        };
        match press {
            Press::Enter => self.choose_value(),
            Press::Back | Press::Out | Press::Erase => self.settings_page.list = None,
            press => {
                if let Some(list) = &mut self.settings_page.list {
                    list.press(press);
                }
            }
        }
    }

    /// Take the selected value of the open list, and close it.
    pub(super) fn choose_value(&mut self) {
        let (list, row) = (self.settings_page.list.take(), self.settings_page.focused());
        let (Some(list), Some(row)) = (list, row) else {
            return;
        };
        let themes = self.theme_catalog.names();
        let choices = row.choices(&self.settings, &themes);
        // A camera can have gone away in the meantime.
        let chosen = choices.iter().find(|c| row.value(c) == list.selected());
        if let Some(chosen) = chosen.filter(|_| list.selected() != row.value(&self.settings)) {
            let before = self.settings.clone();
            row.copy(&mut self.settings, chosen);
            self.setting_changed();
            self.say_when_it_counts(&before);
        }
    }

    pub(super) fn settings_key(&mut self, key: KeyCode) {
        if self.setting_list_open() {
            return self.setting_list_key(key);
        }
        let page = &mut self.settings_page;
        let category = page.category;
        match key {
            KeyCode::Backspace if BACKSPACE_IS_DELETE && page.inside => self.reset_focused(),
            KeyCode::Escape | KeyCode::Backspace => {
                if !page.leave() {
                    self.leave_settings();
                }
            }
            KeyCode::ArrowUp => page.move_cursor(-1),
            KeyCode::ArrowDown => page.move_cursor(1),
            KeyCode::Home | KeyCode::End => {
                let last = key == KeyCode::End;
                if page.inside {
                    page.row = if last {
                        page.category().rows().count().saturating_sub(1)
                    } else {
                        0
                    };
                } else {
                    let categories = rsing_ui::settings_page::Category::ALL;
                    page.show(if last { categories.len() - 1 } else { 0 });
                }
            }
            KeyCode::PageUp => page.change_category(-1),
            KeyCode::PageDown => page.change_category(1),
            KeyCode::Tab => {
                page.change_category(if self.modifiers.shift_key() { -1 } else { 1 });
            }
            KeyCode::ArrowRight | KeyCode::Enter | KeyCode::NumpadEnter if !page.inside => {
                page.inside = true;
            }
            KeyCode::ArrowLeft => self.change_setting(-1),
            KeyCode::ArrowRight => self.change_setting(1),
            KeyCode::Enter | KeyCode::NumpadEnter => self.press_setting(),
            KeyCode::Delete => self.reset_focused(),
            _ => {}
        }
        // The rings of the old rows must not fade over the new ones.
        if self.settings_page.category != category {
            self.ui_motion.controls.reset();
        }
    }

    /// The chosen row, or with the focus on the categories the whole page.
    fn reset_focused(&mut self) {
        match self.settings_page.focused() {
            Some(row) => self.reset_settings([row]),
            None => self.reset_settings(self.settings_page.category().rows()),
        }
    }

    /// Enter on a row, or a click on it.
    pub(super) fn press_setting(&mut self) {
        match self.settings_page.focused() {
            None => {}
            Some(row) if self.waits_for_song_end(row) => self.say_after_the_song(),
            Some(Row::Microphones) => self.start_pitch_test(),
            Some(Row::MeetCanti) => {
                self.model_test.enter();
                self.game.state = AppState::ModelTest;
            }
            Some(row @ (Row::ChallengeModes | Row::PartyModes)) => {
                self.contest.for_party = row == Row::PartyModes;
                self.open_mode_list(true);
            }
            Some(Row::SongFolders) => self.open_song_folders(),
            Some(Row::ReadSongs) => self.ask_for_songs(),
            Some(Row::SkippedSongs) => self.open_skipped_songs(),
            Some(Row::Demucs) => self.open_demucs(),
            Some(Row::UltraStar) => self.open_ultrastar(),
            Some(Row::ResetAll) => self.open_confirmation(AppState::ConfirmReset),
            Some(Row::Canti) => self.change_setting(1),
            Some(_) => {
                let themes = self.theme_catalog.names();
                self.settings_page.open_list(&self.settings, &themes);
            }
        }
    }

    /// Left or right on a row: change the value, apply it live and keep it.
    pub(super) fn change_setting(&mut self, delta: i32) {
        let Some(row) = self.settings_page.focused().filter(|row| !row.opens()) else {
            return;
        };
        if row == Row::Canti {
            if self.settings.canti == CantiPlace::Everywhere {
                self.pointer.cancel();
                return self.open_confirmation(AppState::ConfirmCanti);
            }
            self.mascot.rejoice();
        }
        let before = self.settings.clone();
        let themes = self.theme_catalog.names();
        row.change(&mut self.settings, delta, &themes);
        self.setting_changed();
        self.say_when_it_counts(&before);
    }

    pub(super) fn reset_settings(&mut self, rows: impl IntoIterator<Item = Row>) {
        let (before, standard) = (self.settings.clone(), Settings::default());
        let away = self.settings.canti != CantiPlace::Everywhere;
        for row in rows {
            row.reset(&mut self.settings, &standard);
        }
        if away && self.settings.canti == CantiPlace::Everywhere {
            self.mascot.rejoice();
        }
        self.setting_changed();
        self.say_when_it_counts(&before);
    }

    fn setting_changed(&mut self) {
        rsing_ui::i18n::set_language(self.settings.language);
        rsing_audio::match_loudness(self.settings.singing.match_loudness);
        rsing_platform::hwaccel::set_enabled(self.settings.hardware_decoding);
        self.ui_motion.reflow();
        self.pointer.cancel();
        self.save_settings();
    }

    /// The answer to "Reset all settings?".
    pub(super) fn confirm_reset_key(&mut self, key: KeyCode) {
        if let Some(choice) = self.confirm_choice(key) {
            self.game.state = AppState::Settings;
            if choice == ConfirmChoice::Abort {
                self.reset_settings(Row::ALL);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_ui::pointer::Action;

    fn app() -> App {
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            super::super::theme_catalog(),
        );
        app.game.state = AppState::Settings;
        app
    }

    #[test]
    fn arrows_walk_into_a_category_and_escape_walks_out() {
        let mut app = app();
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.settings_page.category, 1);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.settings_page.focused(), Some(Row::GroupBy));
        app.key_down(KeyCode::ArrowRight, None);
        assert_ne!(app.settings.group_by, Settings::default().group_by);
        app.key_down(KeyCode::Delete, None);
        assert_eq!(app.settings, Settings::default());
        // The key "delete" of a MacBook is Backspace.
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::ArrowRight, None);
        assert_ne!(app.settings, Settings::default());
        app.key_down(KeyCode::Backspace, None);
        assert_eq!(app.settings_page.inside, BACKSPACE_IS_DELETE);
        assert_eq!(app.settings == Settings::default(), BACKSPACE_IS_DELETE);
        app.settings_page.inside = true;
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Settings);
        // From the categories the whole page is reset.
        app.settings.group_by = rsing_library::GroupBy::Genre;
        app.settings.show_streaks = false;
        app.key_down(KeyCode::Delete, None);
        assert_eq!(app.settings.group_by, Settings::default().group_by);
        assert!(!app.settings.show_streaks, "it is on another page");
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::MainMenu);
    }

    #[test]
    fn one_right_click_leaves_the_page_from_a_row() {
        let mut app = app();
        app.settings_page.inside = true;
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert_eq!(app.game.state, AppState::MainMenu);
    }

    #[test]
    fn a_right_click_that_closes_a_list_or_the_help_stays_in_the_row() {
        let mut app = app();
        for key in [KeyCode::Enter, KeyCode::F1] {
            app.settings_page.focus(Row::SongFolders);
            app.key_down(key, None);
            assert!(app.panel_open() || app.help.is_some());
            app.mouse_button(winit::event::MouseButton::Right, true);
            assert!(!app.panel_open() && app.help.is_none());
            assert_eq!(app.game.state, AppState::Settings);
            assert_eq!(app.settings_page.focused(), Some(Row::SongFolders));
        }
    }

    #[test]
    fn the_mouse_changes_and_resets_what_it_points_at() {
        let mut app = app();
        app.mouse_action(Action::SettingCategory(Row::Applause.category() as usize));
        let place = |row: Row| row.category().rows().position(|r| r == row).unwrap();
        app.mouse_action(Action::Setting(place(Row::Applause), 1));
        app.mouse_action(Action::Setting(place(Row::Sounds), -1));
        assert_eq!(
            (app.settings.applause_volume, app.settings.sound_volume),
            (45, 55)
        );
        app.mouse_action(Action::ResetSetting(place(Row::Sounds)));
        assert_eq!(
            (app.settings.applause_volume, app.settings.sound_volume),
            (45, 60)
        );
        app.mouse_action(Action::ResetSettings);
        assert_eq!(app.settings, Settings::default());
    }

    #[test]
    fn enter_and_a_click_open_a_list_of_the_values() {
        use rsing_library::GroupBy;
        let mut app = app();
        app.settings_page.focus(Row::GroupBy);
        let press = |app: &mut App, keys: &[KeyCode]| {
            for key in keys {
                app.key_down(*key, None);
            }
        };
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.setting_list_open());
        press(&mut app, &[KeyCode::ArrowDown, KeyCode::ArrowDown]);
        assert_eq!(app.settings, Settings::default(), "only Enter takes it");
        // Out of the list, and not out of the row.
        press(&mut app, &[KeyCode::Escape]);
        assert!(!app.setting_list_open());
        assert_eq!(app.settings_page.focused(), Some(Row::GroupBy));
        assert_eq!(app.settings, Settings::default());
        press(
            &mut app,
            &[KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Enter],
        );
        assert!(!app.setting_list_open());
        assert_eq!(app.settings.group_by, GroupBy::Genre);

        // The mouse: beside the arrows, then a value, or anywhere else.
        app.mouse_action(Action::Menu(app.settings_page.row));
        assert!(app.setting_list_open());
        app.mouse_action(Action::SettingValue(0));
        assert_eq!(app.settings.group_by, GroupBy::Folder);
        app.mouse_action(Action::Menu(app.settings_page.row));
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.mouse_button(winit::event::MouseButton::Left, false);
        assert!(!app.setting_list_open());
        app.mouse_action(Action::Menu(app.settings_page.row));
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert!(!app.setting_list_open());
        assert_eq!(app.settings_page.focused(), Some(Row::GroupBy));
        assert_eq!(app.settings, Settings::default());
    }

    #[test]
    fn pointer_drift_does_not_take_over_a_scrolling_dropdown() {
        use rsing_render::Rect;
        use rsing_ui::pointer::HitRegion;
        use winit::event::{MouseButton, MouseScrollDelta};
        for row in [Row::Language, Row::Applause, Row::Difficulty] {
            let mut app = app();
            app.settings_page.focus(row);
            app.key_down(KeyCode::Enter, None);
            let before = app.settings.clone();
            app.mouse_move([20., 15.]);
            app.mouse_wheel(MouseScrollDelta::LineDelta(0., -1.));
            let list = app.settings_page.list.clone().unwrap();
            let choices = row.choices(&before, &[]);
            let at = choices
                .iter()
                .position(|v| row.value(v) == list.selected())
                .unwrap();
            let other = if at + 1 < choices.len() {
                at + 1
            } else {
                at - 1
            };
            app.hit_screen = Some(AppState::Settings);
            app.hit_regions = vec![HitRegion::new(
                Rect::new(0., 0., 100., 30.),
                Action::SettingValue(other),
            )];
            app.mouse_move([20.5, 15.]);
            assert_eq!(app.settings_page.list.as_ref(), Some(&list), "{row:?}");
            assert_eq!(app.settings, before);
            app.mouse_button(MouseButton::Left, true);
            app.mouse_button(MouseButton::Left, false);
            assert_eq!(row.value(&app.settings), row.value(&choices[other]));
            assert!(!app.setting_list_open());
        }
    }

    #[test]
    fn a_volume_can_be_switched_off_in_its_list() {
        let mut app = app();
        app.settings_page.focus(Row::Applause);
        for key in [KeyCode::Enter, KeyCode::Home, KeyCode::Enter] {
            app.key_down(key, None);
        }
        assert_eq!(app.settings.applause_volume, 0);
    }

    #[test]
    fn everything_is_reset_only_after_a_yes_and_players_stay() {
        let mut app = app();
        app.settings.show_streaks = false;
        app.settings.player_names = vec!["Ann".into()];
        app.settings.favourites.insert("song".into());
        app.settings.language = rsing_library::Language::German;
        let before = app.settings.clone();
        for (keys, reset) in [
            (&[KeyCode::Enter][..], false),
            (&[KeyCode::ArrowRight, KeyCode::Enter], true),
        ] {
            app.settings_page.focus(Row::ResetAll);
            app.key_down(KeyCode::Enter, None);
            assert_eq!(app.game.state, AppState::ConfirmReset);
            for key in keys {
                app.key_down(*key, None);
            }
            assert_eq!(app.game.state, AppState::Settings);
            assert_eq!(app.settings != before, reset);
        }
        let expected = Settings {
            show_streaks: true,
            ..before
        };
        assert_eq!(app.settings, expected);
    }
}
