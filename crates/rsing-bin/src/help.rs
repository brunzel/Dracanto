//! The help over the game: its keys and clicks, the pause of a running song and
//! the pictures. What it shows and does is decided in `rsing_ui::help`.

use super::*;
use rsing_library::Language;
use rsing_render::{ImageData, ImageTexture};
use rsing_ui::help::{self, draw::Placed, pages, Help, Key, Outcome, Target};
use rsing_ui::pointer::hit_test;
use rsing_ui::scroll_bar::Grab;
use std::sync::mpsc;

/// The help while it is open.
pub(super) struct Open {
    help: Help,
    pictures: Pictures,
    /// Controls of the last frame, for the one under the pointer.
    hits: Vec<HitRegion>,
}

/// The pictures of the shown page. Another page drops them.
#[derive(Default)]
struct Pictures {
    of: Option<(&'static str, Language)>,
    reading: Option<mpsc::Receiver<(String, ImageData)>>,
    ready: Vec<(String, ImageTexture)>,
}

impl Pictures {
    /// Collect what is decoded, on its own thread, since the last frame.
    fn update(&mut self, help: &Help, gpu: &Gpu) {
        let language = rsing_ui::i18n::language();
        let of = Some((help.page(), language));
        if self.of != of {
            let names = help.pictures(language);
            *self = Self {
                of,
                // Without a receiver the thread for the page before ends.
                reading: (!names.is_empty()).then(|| read(names, language)),
                ready: Vec::new(),
            };
        }
        let new = self.reading.iter().flat_map(|reading| reading.try_iter());
        self.ready
            .extend(new.map(|(name, data)| (name, ImageTexture::from_rgba8(gpu, &data))));
    }

    fn get(&self, name: &str) -> Option<&ImageTexture> {
        let (_, texture) = self.ready.iter().find(|(own, _)| own == name)?;
        Some(texture)
    }

    fn draws<'a>(&'a self, placed: &'a [Placed]) -> Vec<rsing_render::ImageDraw<'a>> {
        let draws = placed.iter().filter_map(|place| {
            Some(rsing_render::ImageDraw {
                texture: self.get(&place.name)?,
                rect: [place.rect.x, place.rect.y, place.rect.w, place.rect.h],
                radius: place.radius,
                alpha: 1.0,
            })
        });
        draws.collect()
    }
}

fn read(names: Vec<String>, language: Language) -> mpsc::Receiver<(String, ImageData)> {
    let (sender, receiver) = mpsc::channel();
    let work = move || {
        for name in names {
            let bytes = pages::picture(&name, language);
            if let Some(data) = bytes.and_then(rsing_render::decode_image_rgba8) {
                if sender.send((name, data)).is_err() {
                    return;
                }
            }
        }
    };
    let thread = std::thread::Builder::new().name("rsing-help".into());
    if let Err(error) = thread.spawn(work) {
        eprintln!("[rsing] help: {error}");
    }
    receiver
}

impl App {
    /// Open the page about what is shown. A song pauses and waits: it goes on
    /// only when a singer says so.
    pub(super) fn open_pages(&mut self) {
        let state = self.game.state;
        if self.help.is_some() || self.editor_has_help() {
            return;
        }
        if state == AppState::Splash {
            self.splash.skip();
            self.game.state = AppState::MainMenu;
        }
        if state == AppState::Gameplay && !self.user_paused() {
            self.reset_dialog_focus();
            if let Screen::Gameplay(session) = &mut self.screen {
                session.toggle_pause(&self.song_videos);
            }
        }
        self.browsing.held.stop();
        let (page, heading) = self.page_here();
        self.help = Some(Box::new(Open {
            help: Help::new(page, heading.as_deref()),
            pictures: Pictures::default(),
            hits: Vec::new(),
        }));
    }

    /// The page about what is shown, and a heading on it. A list over the screen
    /// comes before the screen.
    fn page_here(&self) -> (&'static str, Option<String>) {
        let state = self.game.state;
        if let Some(about) = self.panels.help(state) {
            return about;
        }
        let (page, heading) = match state {
            AppState::Settings => {
                let heading = match self.settings_page.focused() {
                    Some(row) => help::heading_of(row),
                    None => help::heading_of_category(self.settings_page.category()),
                };
                return ("settings", Some(heading));
            }
            AppState::SongSelect if self.medley.enabled => ("medley", None),
            AppState::SongSelect | AppState::Countdown | AppState::Gameplay
                if self.game.session.karaoke =>
            {
                ("karaoke", None)
            }
            AppState::Party => self.contest.help(),
            _ => help::page_for(state),
        };
        (page, heading.map(String::from))
    }

    /// Returns whether the key belongs to the help.
    pub(super) fn pages_key(&mut self, code: KeyCode, typed: Option<char>) -> bool {
        let Some(open) = &mut self.help else {
            let opens = code == KeyCode::F1 && !self.editor_has_help();
            if opens {
                self.open_pages();
            }
            return opens;
        };
        let modifiers = self.modifiers;
        // AltGr is Ctrl with Alt on Windows, and it writes signs.
        let writes = !modifiers.control_key() || modifiers.alt_key();
        let key = match code {
            KeyCode::F1 => Key::Help,
            KeyCode::Escape => Key::Esc,
            KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Tab => Key::Tab {
                back: modifiers.shift_key(),
            },
            KeyCode::ArrowUp => Key::Up,
            KeyCode::ArrowDown => Key::Down,
            KeyCode::ArrowLeft => Key::Left,
            KeyCode::ArrowRight => Key::Right,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            _ => match typed.filter(|c| writes && !c.is_control()) {
                Some(c) => Key::Typed(c),
                None => return true,
            },
        };
        let outcome = open.help.key(key, rsing_ui::i18n::language());
        self.pages_outcome(outcome);
        true
    }

    pub(super) fn pages_click(&mut self, target: Target) {
        if target == Target::Open {
            return self.open_pages();
        }
        if let Some(open) = &mut self.help {
            let outcome = open.help.click(target);
            self.pages_outcome(outcome);
        }
    }

    fn pages_outcome(&mut self, outcome: Outcome) {
        if outcome == Outcome::Closed {
            self.help = None;
        }
    }

    /// Returns whether the wheel belongs to the help.
    pub(super) fn pages_wheel(&mut self, steps: i32) -> bool {
        let size = self.view_size();
        let Some(open) = &mut self.help else {
            return false;
        };
        let over = self.pointer.position.zip(size).is_some_and(|(at, size)| {
            help::draw::over_contents(at, size.width as f32, size.height as f32)
        });
        open.help.wheel(steps, over);
        true
    }

    /// The mouse takes the bar beside the page.
    pub(super) fn grab_page(&mut self, track: rsing_render::Rect, y: f32) -> Option<Grab> {
        self.help.as_mut()?.help.grab(track, y)
    }

    pub(super) fn drag_page(&mut self, grab: Grab, y: f32) {
        if let Some(open) = &mut self.help {
            open.help.drag(grab, y);
        }
    }

    /// Keys that go on while they are held.
    pub(super) fn pages_repeat(&self, key: KeyCode) -> bool {
        use KeyCode::*;
        self.help.is_some()
            && matches!(
                key,
                ArrowUp | ArrowDown | ArrowLeft | ArrowRight | PageUp | PageDown | Backspace | Tab
            )
    }
}

impl Open {
    /// What is typed into the search.
    pub(super) fn query(&self) -> &str {
        self.help.query()
    }

    /// Draw the whole window. Returns the controls.
    pub(super) fn draw(
        &mut self,
        pointer: Option<[f32; 2]>,
        renderer: &mut Renderer,
        images: Option<&mut rsing_render::ImageRenderer>,
        text: &mut TextRenderer,
        target: &rsing_render::Target<'_>,
    ) -> Vec<HitRegion> {
        let (w, h) = (target.width as f32, target.height as f32);
        self.pictures.update(&self.help, renderer.gpu());
        let hovered = pointer.and_then(|at| hit_test(&self.hits, at));
        let hovered = hovered.and_then(|hit| match hit.action {
            Action::Help(target) => Some(target),
            _ => None,
        });
        self.hits.clear();
        let pictures = &self.pictures;
        let loaded = |name: &str| pictures.get(name).is_some();
        let (help, hits) = (&mut self.help, &mut self.hits);
        let gpu = renderer.gpu();
        let layers = help::draw::draw(help, hovered, &loaded, gpu, text, w, h, hits);
        let mut images = images;
        for (i, layer) in layers.iter().enumerate() {
            let clear = (i == 0).then_some(BG);
            renderer.render(&mut text.atlas, target, clear, &layer.list);
            let draws = pictures.draws(&layer.pictures);
            if let Some(images) = images.as_mut().filter(|_| !draws.is_empty()) {
                images.draw(target, None, &draws);
            }
        }
        self.hits.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};
    use rsing_ui::settings_page::Row;

    fn app(state: AppState) -> App {
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            super::super::theme_catalog(),
        );
        app.game.state = state;
        app
    }

    fn page(app: &App) -> Option<&'static str> {
        app.help.as_ref().map(|open| open.help.page())
    }

    #[test]
    fn f1_opens_the_page_of_the_screen_and_closes_it() {
        for (state, expected) in [
            (AppState::MainMenu, "getting-started"),
            (AppState::SingMenu, "getting-started"),
            (AppState::PartyMenu, "getting-started"),
            (AppState::PlayerSelect, "players"),
            (AppState::SongSelect, "song-selection"),
            (AppState::Settings, "settings"),
            (AppState::Results, "scoring"),
            (AppState::ConfirmQuit, "getting-started"),
        ] {
            let mut app = app(state);
            app.key_down(KeyCode::F1, None);
            assert_eq!(page(&app), Some(expected));
            // Keys do not reach the screen below.
            app.key_down(KeyCode::ArrowDown, None);
            app.key_down(KeyCode::KeyD, Some('d'));
            assert_eq!(app.game.state, state);
            assert_eq!(app.main_menu.cursor, 0);
            app.key_down(KeyCode::F1, None);
            assert_eq!((page(&app), app.game.state), (None, state));
        }
        let mut app = app(AppState::SongSelect);
        app.medley.enabled = true;
        app.open_pages();
        assert_eq!(page(&app), Some("medley"));
    }

    #[test]
    fn escape_goes_back_through_the_pages_and_then_to_the_screen() {
        let mut app = app(AppState::MainMenu);
        app.key_down(KeyCode::F1, None);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(page(&app), Some("songs"));
        app.pages_click(Target::Page(5));
        assert_ne!(page(&app), Some("songs"));
        app.key_down(KeyCode::Escape, None);
        assert_eq!(page(&app), Some("songs"));
        // Into the text and back to the list.
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(page(&app), Some("songs"));
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert_eq!((page(&app), app.game.state), (None, AppState::MainMenu));
        // The next one belongs to the menu again.
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
    }

    #[test]
    fn the_bar_beside_a_page_follows_the_mouse() {
        use winit::event::MouseButton::Left;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut app = app(AppState::SongSelect);
        app.key_down(KeyCode::F1, None);
        let mut text = TextRenderer::new();
        let mut draw = |app: &mut App| {
            let help = &mut app.help.as_mut().unwrap().help;
            let mut hits = Vec::new();
            help::draw::draw(
                help,
                None,
                &|_| true,
                &gpu,
                &mut text,
                1280.0,
                720.0,
                &mut hits,
            );
            app.hit_regions = hits;
            app.hit_screen = Some(AppState::SongSelect);
            // The first thing on the page tells how far it is scrolled.
            let item = |hit: &&HitRegion| matches!(hit.action, Action::Help(Target::Item(_)));
            let items = app.hit_regions.iter().filter(item);
            items.map(|hit| hit.action).collect::<Vec<_>>()
        };
        let above = draw(&mut app);
        let bar = |hit: &&HitRegion| hit.action == Action::Help(Target::Bar);
        let track = app.hit_regions.iter().find(bar).unwrap().rect;
        // Take it at its upper end and pull it down, also beside the bar.
        app.mouse_move([track.centerx(), track.y + 4.0]);
        app.mouse_button(Left, true);
        assert_eq!(draw(&mut app), above, "it does not jump");
        app.mouse_move([300.0, 9_000.0]);
        let below = draw(&mut app);
        assert_ne!(below, above);
        app.mouse_button(Left, false);
        app.mouse_move([300.0, 0.0]);
        assert_eq!(draw(&mut app), below, "nothing holds it any more");
        assert_eq!(page(&app), Some("song-selection"));
    }

    #[test]
    fn a_song_waits_until_a_singer_goes_on() {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        app.key_down(KeyCode::F1, None);
        assert!(app.user_paused());
        assert_eq!(page(&app), Some("singing"));
        // P is a letter of the search here.
        app.key_down(KeyCode::KeyP, Some('p'));
        assert!(app.user_paused());
        app.key_down(KeyCode::F1, None);
        assert!(
            app.user_paused(),
            "the song goes on only when somebody says so"
        );
        // A pause from before stays one.
        app.key_down(KeyCode::F1, None);
        assert!(app.user_paused());
        app.key_down(KeyCode::Escape, None);
        assert_eq!((page(&app), app.game.state), (None, AppState::Gameplay));
        assert!(app.user_paused());
    }

    #[test]
    fn the_countdown_stands_still() {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.game.state = AppState::Countdown;
        // The song of the test has no file that could be opened.
        app.game.session.song_index = None;
        app.game.countdown_ms = 3000.0;
        app.key_down(KeyCode::F1, None);
        app.tick_start(500.0);
        assert_eq!(app.game.countdown_ms, 3000.0);
        app.key_down(KeyCode::F1, None);
        app.tick_start(500.0);
        assert!(app.game.countdown_ms < 3000.0);
    }

    #[test]
    fn every_screen_has_a_page() {
        use AppState::*;
        for state in [
            Splash,
            MainMenu,
            SingMenu,
            PartyMenu,
            SavedGame,
            Medley,
            Stats,
            Profiles,
            ChallengeSetup,
            ChallengeRound,
            ChallengeTable,
            ConfirmChallengeExit,
            Party,
            ConfirmPartyExit,
            Settings,
            PitchTest,
            ModelTest,
            PlayerSelect,
            SongSelect,
            Countdown,
            ConfirmExit,
            ConfirmQuit,
            ConfirmCopy,
            ConfirmCanti,
            ConfirmReset,
            Results,
            ConfirmEditor,
            Converter,
            ChartCheck,
        ] {
            let mut app = app(state);
            app.key_down(KeyCode::F1, None);
            assert!(app.help.is_some(), "{state:?}");
            app.key_down(KeyCode::F1, None);
            assert!(app.help.is_none(), "{state:?}");
            let after = if state == Splash { MainMenu } else { state };
            assert_eq!(app.game.state, after);
        }
    }

    #[test]
    fn a_list_over_the_screen_has_its_own_page() {
        let mut app = app(AppState::SongSelect);
        app.open_song_menu();
        // Without a song the menu is the list of playlists.
        assert!(app.panel_open());
        assert_eq!(app.page_here(), ("playlists", None));
        app.key_down(KeyCode::F1, None);
        assert_eq!(page(&app), Some("playlists"));
        app.key_down(KeyCode::F1, None);
        assert!(app.panel_open(), "the list is still there");
        // Also while a file is chosen for it.
        app.key_down(KeyCode::F4, None);
        assert_eq!(app.page_here(), ("playlists", None));

        let mut app = self::app(AppState::Settings);
        for (row, name) in [
            (Row::SongFolders, "SongFolders"),
            (Row::SkippedSongs, "SkippedSongs"),
        ] {
            app.settings_page.focus(row);
            app.key_down(KeyCode::Enter, None);
            assert!(app.panel_open(), "{name}");
            assert_eq!(app.page_here(), ("settings", Some(name.into())));
            app.key_down(KeyCode::Escape, None);
        }
    }

    #[test]
    fn the_pages_of_a_contest_lead_to_what_they_are_about() {
        let mut app = app(AppState::ChallengeSetup);
        app.open_contest_options(false);
        let options = Some("ContestOptions".to_string());
        assert_eq!(app.page_here(), ("challenge", options.clone()));
        app.open_contest_options(true);
        assert_eq!(app.page_here(), ("party", options));
        app.open_mode_list(true);
        assert_eq!(app.page_here(), ("modes", None));
        app.open_party();
        assert_eq!(app.page_here(), ("party", None));
        app.open_karaoke();
        assert_eq!(app.page_here(), ("karaoke", None));
    }

    #[test]
    fn a_setting_leads_to_its_own_text() {
        let mut app = app(AppState::Settings);
        app.settings_page.focus(Row::MicGate);
        app.mouse_action(Action::Help(Target::Open));
        assert_eq!(page(&app), Some("settings"));
        assert!(app.pages_repeat(KeyCode::ArrowDown));
        assert!(!app.pages_repeat(KeyCode::F1));
        app.mouse_action(Action::Help(Target::Close));
        assert_eq!((page(&app), app.game.state), (None, AppState::Settings));
        assert_eq!(app.settings_page.focused(), Some(Row::MicGate));
    }

    #[test]
    fn pictures_are_decoded_on_their_own_thread() {
        let names = vec!["singing".to_string(), "missing".into(), "results".into()];
        let found: Vec<String> = read(names, Language::German)
            .iter()
            .map(|(name, data)| {
                assert!(data.width > 100 && data.height > 100);
                name
            })
            .collect();
        assert_eq!(found, ["singing", "results"]);
    }
}
