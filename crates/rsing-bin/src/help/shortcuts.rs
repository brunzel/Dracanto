//! Capture the keyboard shortcuts and their controller equivalents before F1
//! changes the state. The same key may mean different things in two dialogs.
use super::*;
use rsing_ui::{help::Control, i18n::language, pad};

type Description = [&'static str; pages::WRITTEN.len()];

#[derive(Default)]
pub(super) struct Shortcuts(Vec<(Vec<String>, String)>);

impl Shortcuts {
    pub(super) fn has(&self, key: &str) -> bool {
        self.0.iter().any(|(keys, _)| keys.iter().any(|k| k == key))
    }

    fn row(&mut self, keys: &[&str], label: &str) {
        let keys: Vec<String> = keys.iter().map(|s| s.to_string()).collect();
        if !keys.is_empty() && !self.0.iter().any(|(k, text)| *k == keys && text == label) {
            self.0.push((keys, label.to_owned()));
        }
    }

    pub(super) fn add(&mut self, keys: &[&str], label: &'static str) {
        self.row(keys, tr(label));
    }

    pub(super) const DELETE_LAST: Description = [
        "Delete the last character",
        "Letztes Zeichen löschen",
        "Borrar el último carácter",
        "Effacer le dernier caractère",
    ];
    pub(super) const FIRST_OR_LAST: Description = [
        "First or last entry",
        "Erster oder letzter Eintrag",
        "Primera o última entrada",
        "Première ou dernière entrée",
    ];
    pub(super) const TYPE_TEXT: Description = [
        "Type text",
        "Text eingeben",
        "Escribir texto",
        "Saisir du texte",
    ];

    /// Descriptions specific to the articles follow the help language.
    pub(super) fn describe(&mut self, keys: &[&str], descriptions: Description) {
        self.row(keys, pages::localized(language(), descriptions));
    }

    pub(super) fn navigation(&mut self) {
        self.add(
            &["↑", "↓", "←", "→", "Tab", "Shift+Tab"],
            "Move the selection",
        );
        self.add(&["Enter"], "Choose");
        self.add(&["Esc"], "Back");
    }

    pub(super) fn filtered(&mut self, section: &str, include: impl Fn(&[&str]) -> bool) {
        let (_, rows) = help::keys::SECTIONS
            .iter()
            .find(|(title, _)| *title == section)
            .expect("known shortcut section");
        for (keys, label) in *rows {
            if include(keys) {
                // Ctrl+E and Ctrl+R are displayed with Cmd on a Mac.
                let keys: Vec<_> = keys
                    .iter()
                    .copied()
                    .filter(|k| !matches!(*k, "Cmd+E" | "Cmd+R"))
                    .collect();
                self.add(&keys, label);
            }
        }
    }

    fn panel(&mut self, app: &App) {
        let around = panels::Surroundings {
            library: &app.game.library,
            root: &app.library_root,
            folders: &app.settings.song_folders,
            reading: app.library_reading.is_some(),
            imported: app.statistics.imported,
        };
        let Some(view) = app.panels.view(&around) else {
            return;
        };
        if view.count > 0 {
            self.add(&["↑", "↓"], "Move the selection");
            self.add(&["PageUp", "PageDown"], "Previous or next page");
            self.describe(&["Home", "End"], Shortcuts::FIRST_OR_LAST);
        }
        if view.field.is_some() {
            self.describe(&["A–Z"], Shortcuts::TYPE_TEXT);
            self.describe(&["Backspace"], Shortcuts::DELETE_LAST);
        }
        if app.panels.choosing_file() {
            self.add(&["←", "Backspace"], "One folder up");
            self.describe(
                &["→"],
                [
                    "Open folder",
                    "Ordner öffnen",
                    "Abrir carpeta",
                    "Ouvrir le dossier",
                ],
            );
        }
        for button in view.buttons {
            let code = gamepad::panel_key(button.press);
            if code != "Esc" && !self.has(code) {
                self.row(&[code], &button.label);
            }
        }
        if !self.has("Enter") && view.count > 0 {
            self.add(&["Enter"], "Choose");
        }
        if let Some(menu) = app.panels.active_song_menu() {
            self.filtered("Song selection", |keys| menu.shortcut(keys[0]).is_some());
        }
        self.add(&["Esc", "F8", "F5"], "Back");
    }

    fn for_app(app: &App) -> Self {
        use AppState::*;
        let mut rows = Self::default();
        let invite = app.phone_desk.invitation();
        if app.phone_desk.card().is_some() {
            if let Some(invite) = &invite {
                if invite.can_add() {
                    rows.add(
                        &["↑", "↓", "←", "→", "Tab", "Shift+Tab"],
                        "Move the selection",
                    );
                    rows.add(&["Enter"], "Choose");
                } else {
                    rows.add(&["Enter"], "Close");
                }
            }
            rows.add(&["PageUp", "PageDown"], "Previous or next page");
            rows.add(&["Esc", "F10"], "Close");
        } else if app.panel_open() {
            rows.panel(app);
        } else {
            match app.game.state {
                MainMenu | Splash | SingMenu | PartyMenu | PlayerSelect | Profiles | Stats
                | Settings | PitchTest | ModelTest | ConfirmReset | ConfirmCanti | ConfirmCopy
                | ConfirmQuit => menus::menus(app, &mut rows),
                Medley | SongSelect | Countdown | Gameplay | ConfirmExit | Results => {
                    songs::songs(app, &mut rows)
                }
                ChallengeSetup | ChallengeRound | ChallengeTable | Party | OpenMic | SavedGame
                | ContestBreak | ConfirmPartyExit | ConfirmChallengeExit => {
                    contests::contest(app, &mut rows)
                }
                Editor => rows.add(&["Esc", "Enter", "Backspace"], "Back"),
                ConfirmEditor => {
                    rows.navigation();
                    rows.add(&["Y", "N"], "Answer a question with yes or no");
                }
                ChartCheck => {
                    rows.add(&["↑", "↓"], "Scroll");
                    rows.add(&["PageUp", "PageDown"], "Previous or next page");
                    if app
                        .tools
                        .check
                        .as_ref()
                        .is_some_and(|s| s.ui.offers_editor())
                    {
                        rows.add(&["Enter"], "Edit the song");
                    }
                    rows.add(&["Esc", "Backspace"], "Back");
                }
                Converter => {
                    rows.navigation();
                    rows.add(&["PageUp", "PageDown"], "Previous or next page");
                    rows.describe(&["Home", "End"], Shortcuts::FIRST_OR_LAST);
                    if app.tools.converter.as_ref().is_some_and(|s| s.ui.writes()) {
                        rows.describe(&["A–Z"], Shortcuts::TYPE_TEXT);
                        rows.describe(&["Backspace"], Shortcuts::DELETE_LAST);
                    } else {
                        rows.add(&["Backspace"], "Back");
                    }
                }
            }
            if !app.setting_list_open() && !rows.has("PageUp") {
                if let Some(music) = app.music() {
                    use stage_settings::Music;
                    rows.add(
                        &["PageDown", "PageUp"],
                        match music {
                            Music::Song => "Song volume",
                            Music::Collage => "Collage volume",
                            Music::Preview => "Preview volume",
                        },
                    );
                }
            }
            if stats::shows_save_status(app.game.state, app.medley.enabled)
                && (app.statistics.asks() || app.statistics.suspended)
            {
                if !(rows.has("F5") || app.game.state == Stats && app.statistics.ui.adjusting) {
                    rows.add(&["F5"], "Retry saving");
                }
                if !app.statistics.suspended && !rows.has("F6") {
                    rows.add(&["F6"], "Continue without recording");
                }
            }
        }
        rows.add(&["F1"], "Help for this screen");
        if !rows.has("F10") {
            rows.add(&["F10"], "Sing with your phone");
        }
        if invite.is_none() {
            rows.add(
                &[if cfg!(target_os = "macos") {
                    "Cmd+F"
                } else {
                    "F11"
                }],
                "Full screen on or off",
            );
        }
        let capture: &[&str] = if cfg!(target_os = "macos") {
            &["F12"]
        } else {
            &["F12", "PrintScreen"]
        };
        rows.add(capture, "Save a picture of the screen");
        rows
    }

    fn render(self, app: &App, pad: &gamepad::Bindings) -> Vec<Control> {
        let mut controls = Vec::new();
        // O starts a profile search while a player is selected. The pad
        // menu can still open the options without typing a letter.
        if app.game.state == AppState::ChallengeSetup
            && !self.has("O")
            && !app.panel_open()
            && app.phone_desk.card().is_none()
        {
            controls.push(Control {
                effect: tr("Options").into(),
                keys: Vec::new(),
                buttons: pad.actions(),
            });
        }
        // On a name field the keyboard's M types a name. The microphone
        // trigger still sends the command without entering a character.
        let searching = (app.game.state == AppState::ChallengeSetup || app.party_setup_open())
            && self.has("A–Z");
        for (raw, effect) in self.0 {
            let buttons = pad.for_keys(&raw);
            let keys = if searching && raw == ["M"] {
                Vec::new()
            } else if raw.iter().any(|key| key == "Ctrl+E") {
                app.editor_setup
                    .all_keys_of(rsing_ui::editor::Command::Open)
            } else {
                raw.iter()
                    .map(|key| pad::keyboard_name(key, language(), cfg!(target_os = "macos")))
                    .collect()
            };
            if !keys.is_empty() || !buttons.is_empty() {
                controls.push(Control {
                    effect,
                    keys,
                    buttons,
                });
            }
        }
        for label in &pad.extras {
            controls.push(Control {
                effect: label.clone(),
                keys: Vec::new(),
                buttons: pad.actions(),
            });
        }
        controls
    }
}

impl App {
    pub(super) fn screen_controls(&self) -> (Vec<Control>, String) {
        let bindings = self.help_bindings();
        (
            Shortcuts::for_app(self).render(self, &bindings),
            bindings.title(),
        )
    }
}
