//! What stands beside the game itself: pictures of the screen, the list of what
//! was sung, the check of a chart and songs from MIDI files.

use super::*;
use rsing_render::{DANGER, SURFACE, TEXT};
use rsing_ui::contest;

pub(super) mod chart_check;
pub(super) mod converter;
mod screenshot;
mod session_log;

/// How long a short message stays.
const TOAST_MS: u128 = 3_500;

/// A short message over whatever is shown.
pub(super) struct Toast {
    pub(super) text: String,
    bad: bool,
    since: std::time::Instant,
}

#[derive(Default)]
pub(super) struct Tools {
    camera: screenshot::Camera,
    log: session_log::SessionLog,
    pub(super) toast: Option<Toast>,
    pub converter: Option<converter::Session>,
    pub check: Option<chart_check::Session>,
    /// The language of the settings, if the command line names another one.
    pub own_language: Option<OwnLanguage>,
}

/// A language for one start. The settings keep the other one until the player
/// chooses a language there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct OwnLanguage {
    pub given: rsing_library::Language,
    pub saved: rsing_library::Language,
}

impl OwnLanguage {
    /// What to write into the settings when this language is in use.
    pub fn to_save(self, used: rsing_library::Language) -> rsing_library::Language {
        if used == self.given {
            self.saved
        } else {
            used
        }
    }
}

impl Tools {
    /// Show a text that is translated already.
    pub fn say(&mut self, text: String, bad: bool) {
        self.toast = Some(Toast {
            text,
            bad,
            since: std::time::Instant::now(),
        });
    }

    /// This text stays while it is true, unless something else was said meanwhile.
    pub fn keep_saying(&mut self, text: &str) {
        if let Some(toast) = self.toast.as_mut().filter(|toast| toast.text == text) {
            toast.since = std::time::Instant::now();
        }
    }

    /// What this frame is drawn on, if it becomes a picture instead of being
    /// shown.
    pub fn picture(
        &mut self,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        size: [u32; 2],
    ) -> Option<Canvas> {
        self.camera
            .take(gpu, format, size)
            .map(|(texture, develop)| Canvas::Picture(texture, develop))
    }

    /// The message lies over all screens, and never on a picture of them.
    pub fn draw(
        &mut self,
        frame: &Canvas,
        renderer: &mut Renderer,
        text: &mut TextRenderer,
        target: &Target,
        [w, h]: [f32; 2],
    ) {
        self.toast
            .take_if(|toast| toast.since.elapsed().as_millis() > TOAST_MS);
        let Some(toast) = &self.toast else { return };
        if matches!(frame, Canvas::Picture(..)) {
            return;
        }
        let mut list = DrawList::new();
        draw_toast(toast, renderer.gpu(), text, &mut list, w, h);
        renderer.render(&mut text.atlas, target, None, &list);
    }
}

fn draw_toast(
    toast: &Toast,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let s = rsing_ui::viewport_scale(w, h);
    let font = FontSpec::body(17.0 * s);
    let (value, font) = rsing_ui::starlight::fit(text, &toast.text, font, w * 0.8, 0.7);
    let width = text.measure(&value, font, None).0 + 48.0 * s;
    let place = Rect::new((w - width) / 2.0, 18.0 * s, width, 40.0 * s);
    let radius = place.h / 2.0;
    list.rrect(place.x, place.y, place.w, place.h, radius, SURFACE);
    let border = if toast.bad {
        DANGER
    } else {
        rsing_ui::inks::good()
    };
    list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, border);
    rsing_ui::starlight::button_content(text, gpu, list, &value, place, font, TEXT, None);
}

impl App {
    /// Once per frame: take over what the workers have finished.
    pub(super) fn poll_tools(&mut self) {
        if let Some(saved) = self.tools.camera.poll() {
            match saved {
                Ok(path) => {
                    let args = [("path", path.display().to_string())];
                    self.tools
                        .say(message("Picture saved: {path}", &args), false);
                }
                Err(error) => {
                    eprintln!("[rsing] screenshot: {error}");
                    let text = tr("The picture could not be saved.").to_string();
                    self.tools.say(text, true);
                }
            }
        }
        if let Some(error) = self.tools.log.poll() {
            eprintln!("[rsing] session log: {error}");
            let text = tr("The session log could not be written.").to_string();
            self.tools.say(text, true);
        }
        self.poll_converter();
        self.poll_chart_check();
    }

    /// Keys that mean the same on every screen. The help of the editor hears
    /// them itself while it waits for a new shortcut.
    pub(super) fn tools_key(&mut self, key: KeyCode) -> bool {
        let picture = matches!(key, KeyCode::F12 | KeyCode::PrintScreen);
        if !picture || self.help_listens() {
            return false;
        }
        let folder = rsing_platform::folders::output_dir(&self.settings.output_folder);
        self.tools.camera.want(folder);
        true
    }

    /// Something was dropped on the window.
    pub(super) fn dropped(&mut self, path: PathBuf) {
        let database = rsing_library::stats::ultrastar::EXTENSION;
        let extension = path.extension().and_then(|own| own.to_str());
        if extension.is_some_and(|own| own.eq_ignore_ascii_case(database)) {
            if self.song_rests() {
                return self.say_after_the_song();
            }
            if self.game.state.is_menu() {
                self.game.state = AppState::Settings;
            }
            // A list that is open there keeps what it was asked.
            let here = matches!(self.game.state, AppState::Settings | AppState::Stats);
            if here && self.panels.takes_ultrastar() {
                self.read_ultrastar(path);
            }
        } else if self.game.state == AppState::Settings && path.is_dir() {
            // The list of song folders wants it for itself.
            if self.panel_open() {
                return self.drop_on_panel(path);
            }
            if let Some(folder) = path.to_str() {
                self.settings.output_folder = folder.to_string();
                self.save_settings();
                self.ui_motion.reflow();
                // The row can be on another page of the settings.
                let row = rsing_ui::settings_page::Row::OutputFolder;
                let folder = rsing_platform::config::display_path(&path);
                self.tools.say(format!("{}: {folder}", row.label()), false);
            }
        } else if rsing_ui::converter::is_midi(&path) {
            self.open_midi_converter(Some(path));
        }
    }

    /// Write down what was just sung, if the player wants a list of it.
    pub(super) fn log_round(&mut self, session: &GameplaySession) {
        if !self.settings.session_log {
            return;
        }
        let mode = match &self.contest.game {
            _ if self.medley.enabled => "Medley",
            Some(contest::Game::Teams(_)) => "Teams",
            Some(contest::Game::Challenge(_)) => "Challenge",
            Some(contest::Game::TicTacToe(_)) => "Tic Tac Toe",
            Some(contest::Game::Tournament(_)) => "Tournament",
            Some(contest::Game::Groups(_)) => "Group tournament",
            None => "Sing",
        };
        let singers = self.logged_singers(session);
        let folder = rsing_platform::folders::output_dir(&self.settings.output_folder);
        let line = session_log::line(tr(mode), &song_label(&self.game), &singers);
        self.tools.log.write(folder, line);
    }

    /// Who has sung, with the points of the table. The rules of a contest can
    /// change those of the engine, and in Team Singing a whole team sings.
    pub(super) fn logged_singers(&self, session: &GameplaySession) -> Vec<session_log::Singer> {
        let referee = self.contest.referee();
        let points = referee.map(|referee| referee.verdict().scores);
        let points = points.unwrap_or_default();
        let team = |index: usize| {
            referee?.turn(index)?;
            let core = self.contest.game.as_ref()?.core();
            let side = core.current()?.seats.get(index)?.side;
            let members = core.present(side).into_iter();
            let names: Vec<_> = members.map(|place| core.name(place)).collect();
            Some(names.join(" & "))
        };
        self.results
            .iter()
            .zip(session.engine.difficulties())
            .zip(&session.engine.uncounted)
            .enumerate()
            .filter(|(_, (_, uncounted))| !**uncounted)
            .map(|(i, ((row, level), _))| session_log::Singer {
                name: team(i).unwrap_or_else(|| row.name.clone()),
                score: points.get(i).copied().unwrap_or(row.score),
                level: tr(level.as_str()).to_string(),
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::Language;

    fn app() -> App {
        App::from_library(Vec::new(), Default::default(), theme_catalog())
    }

    #[test]
    fn a_session_only_evening_warns_throughout_the_party_menu() {
        let mut app = app();
        app.evening_lives();
        app.game.state = AppState::OpenMic;
        app.open_mic.page.record("One", &[("Ada".into(), 5_000)]);
        app.pause_evening();
        assert_eq!(app.game.state, AppState::PartyMenu);
        let toast = app.tools.toast.as_mut().unwrap();
        let duration = std::time::Duration::from_millis(TOAST_MS as u64);
        toast.since -= duration;
        app.follow_saved_page();
        let toast = app.tools.toast.as_ref().unwrap();
        assert!(toast.bad);
        assert_eq!(
            toast.text,
            tr("You can continue this evening until you quit the game.")
        );
        assert!(toast.since.elapsed() < duration);
        app.key_down(KeyCode::Escape, None);
        app.follow_saved_page();
        assert_eq!(app.game.state, AppState::MainMenu);
        assert!(app.tools.toast.is_none());
    }

    #[test]
    fn the_language_of_the_command_line_is_not_saved_until_the_player_chooses_one() {
        let own = OwnLanguage {
            given: Language::French,
            saved: Language::German,
        };
        assert_eq!(own.to_save(Language::French), Language::German);
        assert_eq!(own.to_save(Language::Spanish), Language::Spanish);
    }

    #[test]
    fn the_key_for_a_picture_works_on_every_screen_and_changes_nothing() {
        for state in [
            AppState::MainMenu,
            AppState::SingMenu,
            AppState::PartyMenu,
            AppState::SongSelect,
            AppState::Results,
            AppState::Settings,
            AppState::Stats,
            AppState::ConfirmQuit,
            AppState::Gameplay,
        ] {
            let mut app = app();
            app.game.state = state;
            for key in [KeyCode::F12, KeyCode::PrintScreen] {
                app.key_down(key, None);
                assert!(app.tools.camera.wants(), "{state:?}");
            }
            assert_eq!(app.game.state, state);
        }
    }

    #[test]
    fn a_folder_that_is_dropped_on_the_settings_gets_the_pictures() {
        let folder = std::env::temp_dir();
        let mut app = app();
        app.game.state = AppState::MainMenu;
        app.dropped(folder.clone());
        assert_eq!(app.settings.output_folder, "");
        app.game.state = AppState::Settings;
        app.dropped(folder.join("no such folder"));
        assert_eq!(app.settings.output_folder, "");
        assert!(app.tools.toast.is_none());
        app.dropped(folder.clone());
        assert_eq!(app.settings.output_folder, folder.to_str().unwrap());
        assert!(app.tools.toast.is_some(), "the row may be out of sight");
    }
}
