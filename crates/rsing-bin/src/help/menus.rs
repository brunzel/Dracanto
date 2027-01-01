//! Shortcuts for menus, player selection, statistics and settings.

use super::*;

pub(super) fn menus(app: &App, rows: &mut Shortcuts) {
    use AppState::*;
    match app.game.state {
        Splash => rows.add(&["Enter", "Space", "Esc"], "Skip"),
        MainMenu => {
            rows.add(&["↑", "↓", "←", "→"], "Move the selection");
            rows.add(&["Enter"], "Choose");
            rows.add(&["Esc"], "Quit");
        }
        SingMenu | PartyMenu => rows.navigation(),
        PlayerSelect => {
            if app.player_select.adjusting {
                rows.add(&["←", "→"], "Change the value");
                rows.add(&["Enter", "Esc"], "Done");
                rows.add(&["↑", "↓", "Tab", "Shift+Tab"], "Move the selection");
                rows.add(&["D"], "Change the difficulty");
                rows.add(&["F2"], "Choose a profile");
            } else {
                rows.navigation();
                rows.filtered("Players", |keys| matches!(keys[0], "←" | "D" | "F2"));
            }
        }
        Profiles => profiles(app, rows),
        Stats => statistics(app, rows),
        Settings => settings(app, rows),
        PitchTest => microphones(app, rows),
        ModelTest => {
            rows.navigation();
            rows.add(&["Backspace"], "Back");
            rows.add(&["Space", "P"], "Pause or continue");
            rows.add(&["R"], "Restart");
        }
        ConfirmReset | ConfirmCanti | ConfirmCopy | ConfirmQuit => {
            rows.add(&["↑", "↓", "←", "→", "Tab"], "Move the selection");
            rows.add(&["Enter"], "Choose");
            match app.game.state {
                ConfirmCopy => {
                    // This question needs a decision. Escape does not close it.
                    rows.add(&["Y"], "Copy");
                    rows.add(&["R"], "Start empty");
                }
                ConfirmCanti => {
                    rows.add(&["Esc", "N"], "Stay!");
                    rows.add(&["R"], "Only while singing");
                    rows.add(&["Y"], "Completely");
                }
                _ => {
                    rows.add(&["Esc", "N"], "Back");
                    if app.game.state == ConfirmQuit {
                        rows.add(&["Y"], "Quit");
                    } else {
                        rows.add(&["Y"], "Reset all settings");
                    }
                }
            }
        }
        _ => {}
    }
}

fn profiles(app: &App, rows: &mut Shortcuts) {
    let stats = &app.statistics;
    rows.navigation();
    if stats.profile_delete_target.is_none() {
        if stats.profile_creating {
            rows.describe(
                &["A–Z"],
                [
                    "Enter the profile name",
                    "Profilnamen eingeben",
                    "Escribir el nombre del perfil",
                    "Saisir le nom du profil",
                ],
            );
        } else {
            rows.add(&["A–Z"], "Search");
            rows.add(&["PageUp", "PageDown"], "Previous or next page");
            if stats.profile_target == Some(rsing_ui::ProfileTarget::Filter) {
                rows.add(&["F4"], "All players");
            } else {
                rows.add(&["F3"], "Create profile");
                if matches!(
                    stats.profile_target,
                    Some(rsing_ui::ProfileTarget::Guest(_))
                ) {
                    rows.add(&["F4"], rsing_ui::ultrastar_panel::KEEP_NAME);
                } else {
                    rows.add(&["F4"], "Play as a guest");
                }
                if stats.can_remove_profile(stats.profile_cursor) {
                    rows.add(&["Delete"], "Delete profile");
                }
            }
        }
        rows.describe(&["Backspace"], Shortcuts::DELETE_LAST);
    }
    rows.add(&["F5"], "Retry saving");
}

fn statistics(app: &App, rows: &mut Shortcuts) {
    let stats = &app.statistics;
    if stats.notice == Some("Results are not saved. Retry or press Q to quit without saving.") {
        rows.add(&["Q"], "Quit without saving");
    }
    if stats.ui.adjusting {
        rows.add(&["←", "→"], "Change the value");
        rows.add(&["Enter", "Esc"], "Done");
        rows.add(&["F2"], "Filter by player");
    } else {
        rows.add(
            &["↑", "↓", "←", "→", "Tab", "Shift+Tab"],
            "Move the selection",
        );
        rows.filtered("Statistics", |keys| !keys.contains(&"F6"));
        rows.describe(&["Backspace"], Shortcuts::DELETE_LAST);
        rows.add(&["Esc"], "Back");
    }
}

fn settings(app: &App, rows: &mut Shortcuts) {
    rows.add(&["↑", "↓"], "Move the selection");
    if app.setting_list_open() {
        rows.add(&["PageUp", "PageDown"], "Previous or next page");
        rows.describe(
            &["Home", "End"],
            [
                "First or last value",
                "Erster oder letzter Wert",
                "Primer o último valor",
                "Première ou dernière valeur",
            ],
        );
        rows.add(&["Enter"], "Choose");
        rows.add(&["Esc", "←", "Backspace", "F8"], "Back");
        return;
    }
    // The volume handler takes these keys first while the collage is playing.
    if app.music().is_none() {
        rows.add(&["PageUp", "PageDown"], "Previous or next category");
    }
    rows.add(&["Tab", "Shift+Tab"], "Previous or next category");
    if let Some(row) = app.settings_page.focused() {
        rows.describe(
            &["Home", "End"],
            [
                "First or last setting",
                "Erste oder letzte Einstellung",
                "Primer o último ajuste",
                "Premier ou dernier réglage",
            ],
        );
        if !row.opens() {
            rows.add(&["←", "→"], "Change the value");
        }
        rows.add(&["Enter"], "Choose");
        if rsing_platform::keyboard::BACKSPACE_IS_DELETE {
            rows.add(&["Delete", "Backspace"], "Take the change back");
            rows.add(&["Esc"], "Back");
        } else {
            rows.add(&["Delete"], "Take the change back");
            rows.add(&["Esc", "Backspace"], "Back");
        }
    } else {
        rows.describe(
            &["Home", "End"],
            [
                "First or last category",
                "Erste oder letzte Kategorie",
                "Primera o última categoría",
                "Première ou dernière catégorie",
            ],
        );
        rows.add(&["→", "Enter"], "Choose");
        rows.describe(
            &["Delete"],
            [
                "Reset this category",
                "Diese Kategorie zurücksetzen",
                "Restablecer esta categoría",
                "Réinitialiser cette catégorie",
            ],
        );
        rows.add(&["Esc", "Backspace"], "Back");
    }
}

fn microphones(app: &App, rows: &mut Shortcuts) {
    rows.filtered("Microphones", |keys| !keys.contains(&"Delete"));
    let hideable = app.pitch_test.as_ref().and_then(|session| {
        let row = session.state.focused_row()?;
        Some(session.state.hideable(row).is_some())
    });
    if let Some(hideable) = hideable {
        let label = if hideable {
            "Hide or show a microphone"
        } else {
            "Remove a phone from the list"
        };
        rows.add(&["Delete", "Backspace"], label);
    }
    rows.add(&["Esc"], "Back");
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(state: AppState) -> App {
        let themes = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/no-themes"));
        let mut app = App::from_library(Vec::new(), Default::default(), themes);
        app.game.state = state;
        app
    }

    fn keys(app: &App) -> Shortcuts {
        let mut rows = Shortcuts::default();
        menus(app, &mut rows);
        rows
    }

    #[test]
    fn dialogs_only_offer_answers_they_act_on() {
        let mut app = app(AppState::ConfirmCopy);
        let copy = keys(&app);
        assert!(copy.has("Y") && copy.has("R"));
        assert!(!copy.has("Esc") && !copy.has("N"));
        app.game.state = AppState::ConfirmCanti;
        let canti = keys(&app);
        assert!(canti.has("Y") && canti.has("R") && canti.has("N") && canti.has("Esc"));
        for state in [AppState::ConfirmQuit, AppState::ConfirmReset] {
            app.game.state = state;
            let answer = keys(&app);
            assert!(answer.has("Y") && answer.has("N") && !answer.has("R"));
        }
    }

    #[test]
    fn player_selection_and_the_profile_filter_have_different_shortcuts() {
        let mut app = app(AppState::PlayerSelect);
        let players = keys(&app);
        assert!(players.has("D") && players.has("F2") && !players.has("F3"));
        app.game.state = AppState::Profiles;
        assert!(keys(&app).has("F3"));
        app.statistics.profile_target = Some(rsing_ui::ProfileTarget::Filter);
        let filter = keys(&app);
        assert!(filter.has("F4") && !filter.has("F3"));
        app.statistics.profile_creating = true;
        let creating = keys(&app);
        assert!(creating.has("Backspace") && !creating.has("PageUp") && !creating.has("F4"));
    }

    #[test]
    fn editing_statistics_does_not_offer_delete_or_page_changes() {
        let mut app = app(AppState::Stats);
        let list = keys(&app);
        assert!(list.has("Delete") && list.has("PageDown") && !list.has("F6"));
        app.statistics.ui.adjusting = true;
        let edit = keys(&app);
        assert!(edit.has("F2") && !edit.has("Delete") && !edit.has("PageDown") && !edit.has("F5"));
    }

    #[test]
    fn settings_distinguish_categories_controls_and_open_lists() {
        use rsing_ui::settings_page::Row;
        let mut app = app(AppState::Settings);
        let categories = keys(&app);
        assert!(categories.has("→") && !categories.has("←") && categories.has("Shift+Tab"));
        app.settings_page.focus(Row::Microphones);
        assert!(!keys(&app).has("→"));
        app.settings_page.focus(Row::MicGate);
        let control = keys(&app);
        assert!(control.has("←") && control.has("→") && control.has("Delete"));
        app.settings_page.open_list(&app.settings, &[]);
        let list = keys(&app);
        assert!(list.has("Home") && list.has("End") && list.has("PageUp"));
        assert!(!list.has("→") && !list.has("Tab") && !list.has("Delete"));
    }

    #[test]
    fn the_model_has_playback_keys_and_the_mic_test_needs_a_device_to_hide() {
        let mut app = app(AppState::ModelTest);
        let model = keys(&app);
        assert!(model.has("R") && model.has("P") && model.has("Space") && model.has("Backspace"));
        app.game.state = AppState::PitchTest;
        let mics = keys(&app);
        assert!(mics.has("1–6") && mics.has("Tab") && !mics.has("Delete") && !mics.has("P"));
    }

    #[test]
    fn only_the_card_menus_support_tab() {
        let mut app = app(AppState::MainMenu);
        assert!(!keys(&app).has("Tab"));
        for state in [AppState::SingMenu, AppState::PartyMenu] {
            app.game.state = state;
            assert!(keys(&app).has("Tab"));
        }
    }
}
