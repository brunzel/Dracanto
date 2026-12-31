//! What the main menu and the pages of cards behind it open.
use super::*;

impl App {
    /// Open something from the menus. A mode is the first choice of its page
    /// from then on, also after a restart.
    pub(super) fn open_entry(&mut self, entry: Entry) {
        let last = match self.game.state {
            AppState::SingMenu => Some(&mut self.settings.last_sing_mode),
            AppState::PartyMenu => Some(&mut self.settings.last_party_mode),
            _ => None,
        };
        if let Some(last) = last.filter(|last| *last != entry.code()) {
            *last = entry.code().into();
            self.save_settings();
        }
        match entry {
            Entry::Sing => self.open_cards(AppState::SingMenu),
            Entry::Party => self.open_cards(AppState::PartyMenu),
            Entry::Statistics => self.open_stats(),
            Entry::Settings => self.game.state = AppState::Settings,
            Entry::Normal => self.start_sing(),
            Entry::Medley => self.open_medley(),
            Entry::Challenge | Entry::Teams | Entry::TicTacToe | Entry::Tournament => {
                if !self.open_saved_page(entry) {
                    self.open_contest_setup(super::saved_page::kinds(entry)[0]);
                }
            }
            Entry::OpenMic if self.open_saved_page(entry) => {}
            Entry::OpenMic => self.open_open_mic(),
            Entry::Karaoke => self.open_karaoke(),
        }
    }

    /// Nothing of another mode goes on. Every mode begins with this.
    pub(super) fn leave_modes(&mut self) {
        self.medley.enabled = false;
        self.medley.cancel();
        self.contest.end();
        self.open_mic.page.running = false;
        self.panels.next_song = None;
        self.game.session.karaoke = false;
        self.game.session.together = false;
        self.karaoke = Default::default();
    }

    /// The page behind Sing or Party, on one of its cards.
    pub(super) fn open_cards(&mut self, state: AppState) {
        self.game.state = state;
        self.refresh_cards();
        if let Some(page) = self.card_page() {
            page.focus(page.cursor);
        }
    }

    /// The page of cards that is shown.
    pub(super) fn card_page(&mut self) -> Option<&mut CardPage> {
        match self.game.state {
            AppState::SingMenu => Some(&mut self.sing_menu),
            AppState::PartyMenu => Some(&mut self.party_menu),
            _ => None,
        }
    }

    pub(super) fn card_key(&mut self, key: KeyCode) {
        use rsing_ui::navigation::Direction;
        let back = self.modifiers.shift_key();
        let Some(page) = self.card_page() else { return };
        match key {
            KeyCode::ArrowLeft => page.step(Direction::Left),
            KeyCode::ArrowRight => page.step(Direction::Right),
            KeyCode::ArrowUp => page.step(Direction::Up),
            KeyCode::ArrowDown => page.step(Direction::Down),
            KeyCode::Tab => page.turn(back),
            KeyCode::Escape => self.game.state = AppState::MainMenu,
            KeyCode::Enter | KeyCode::NumpadEnter => match page.selected() {
                Some(entry) => self.open_entry(entry),
                None => self.game.state = AppState::MainMenu,
            },
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(settings: rsing_library::Settings) -> App {
        let themes =
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-themes"));
        let mut app = App::from_library(Vec::new(), settings, themes);
        app.game.state = AppState::MainMenu;
        app
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        for key in keys {
            app.key_down(*key, None);
        }
    }

    /// The card that is selected on the page behind an entry of the main menu.
    fn card_of(app: &mut App, parent: Entry) -> Option<Entry> {
        app.game.state = AppState::MainMenu;
        app.open_entry(parent);
        app.card_page().and_then(|page| page.selected())
    }

    #[test]
    fn every_card_opens_its_mode_and_esc_leads_back_one_level() {
        for parent in [Entry::Sing, Entry::Party] {
            let mut app = app(Default::default());
            app.open_entry(parent);
            let page = app.game.state;
            let cards = app.card_page().unwrap().cards.clone();
            for (at, card) in cards.iter().enumerate() {
                app.game.state = page;
                app.card_page().unwrap().focus(at);
                press(&mut app, &[KeyCode::Enter]);
                let opened = match card.entry {
                    Entry::Normal | Entry::Medley => AppState::PlayerSelect,
                    Entry::Challenge => AppState::ChallengeSetup,
                    Entry::Teams | Entry::TicTacToe | Entry::Tournament => AppState::Party,
                    Entry::OpenMic => AppState::OpenMic,
                    Entry::Karaoke => AppState::SongSelect,
                    entry => panic!("{entry:?} has a card and opens nothing"),
                };
                assert_eq!(app.game.state, opened, "{:?}", card.entry);
                assert_eq!(app.medley.enabled, card.entry == Entry::Medley);
                press(&mut app, &[KeyCode::Escape]);
                assert_eq!(app.game.state, page, "{:?}", card.entry);
                let selected = app.card_page().unwrap().selected();
                assert_eq!(selected, Some(card.entry), "the card of before");
            }
            press(&mut app, &[KeyCode::Escape]);
            assert_eq!(app.game.state, AppState::MainMenu);
            assert_eq!(app.main_menu.selected(), Some(Entry::Sing));
        }
    }

    #[test]
    fn the_last_card_of_each_page_is_there_after_a_restart() {
        let file = std::env::temp_dir().join(format!("rsing-cards-{}.json", std::process::id()));
        let mut app = app(Default::default());
        app.settings_file = Some(file.clone());
        assert_eq!(card_of(&mut app, Entry::Sing), Some(Entry::Normal));
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::Enter]);
        assert_eq!(card_of(&mut app, Entry::Party), Some(Entry::Challenge));
        press(&mut app, &[KeyCode::ArrowLeft, KeyCode::Enter]);
        assert_eq!(app.game.state, AppState::OpenMic);
        // A card that was only looked at is not remembered.
        card_of(&mut app, Entry::Party);
        press(&mut app, &[KeyCode::ArrowLeft, KeyCode::Escape]);

        let mut app = self::app(rsing_library::load_settings(Some(&file)));
        std::fs::remove_file(file).unwrap();
        assert_eq!(card_of(&mut app, Entry::Sing), Some(Entry::Medley));
        assert_eq!(card_of(&mut app, Entry::Party), Some(Entry::OpenMic));
    }

    #[test]
    fn the_button_leads_back_without_a_mouse_too() {
        let mut app = app(Default::default());
        press(&mut app, &[KeyCode::Enter, KeyCode::ArrowDown]);
        assert!(app.card_page().unwrap().on_back());
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.game.state, AppState::MainMenu);
        // The page begins with a card again.
        press(&mut app, &[KeyCode::Enter]);
        assert!(!app.card_page().unwrap().on_back());
        // Tab goes over all cards to the button, and around.
        press(&mut app, &[KeyCode::Tab; 3]);
        assert!(app.card_page().unwrap().on_back());
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, &[KeyCode::Tab]);
        let selected = app.card_page().unwrap().selected();
        assert_eq!(selected, Some(Entry::Karaoke));
    }

    #[test]
    fn the_mouse_works_the_cards_like_the_keys() {
        use rsing_ui::pointer::{Action, Command, HitRegion};
        use winit::event::MouseButton;
        let mut app = app(Default::default());
        app.open_entry(Entry::Party);
        let point = |app: &mut App, action: Action| {
            app.hit_screen = Some(app.game.state);
            let place = rsing_render::Rect::new(0.0, 0.0, 100.0, 40.0);
            app.hit_regions = vec![HitRegion::new(place, action)];
            app.mouse_move([10.0, 10.0]);
            app.mouse_move([20.0, 20.0]);
        };
        point(&mut app, Action::Card(1));
        let selected = |app: &mut App| app.card_page().unwrap().selected();
        assert_eq!(selected(&mut app), Some(Entry::Teams));
        point(&mut app, Action::Command(Command::Back));
        assert_eq!(selected(&mut app), None);
        point(&mut app, Action::Card(4));
        app.mouse_button(MouseButton::Left, true);
        app.mouse_button(MouseButton::Left, false);
        assert_eq!(app.game.state, AppState::OpenMic);

        app.game.state = AppState::PartyMenu;
        point(&mut app, Action::Command(Command::Back));
        app.mouse_button(MouseButton::Left, true);
        app.mouse_button(MouseButton::Left, false);
        assert_eq!(app.game.state, AppState::MainMenu);
    }
}
