//! What the page of a saved game does, see [`rsing_ui::saved_page`]. A mode that is kept
//! needs an arm in [`App::saved_games`] and in [`App::saved_page_choice`], and its state for
//! the card in [`App::refresh_cards`].

use super::*;
use rsing_ui::navigation::Direction;
use rsing_ui::saved_page::{state_text, Choice, Game, SavedPage};

impl App {
    /// The cards say how far the saved games are, in the language of now.
    pub(super) fn refresh_cards(&mut self) {
        let evening = self
            .evening_summary()
            .map(|summary| state_text(summary.state));
        for card in &mut self.party_menu.cards {
            card.saved = match card.entry {
                Entry::OpenMic => evening.clone(),
                _ => None,
            };
        }
    }

    fn saved_games(&self, entry: Entry) -> Vec<Game> {
        match entry {
            Entry::OpenMic => self.saved_evening().into_iter().collect(),
            _ => Vec::new(),
        }
    }

    /// The small page behind a card, if there is something to go on with.
    pub(super) fn open_saved_page(&mut self, entry: Entry) -> bool {
        let games = self.saved_games(entry);
        if games.is_empty() {
            return false;
        }
        self.saved_page = Some(SavedPage::new(entry, games));
        self.game.state = AppState::SavedGame;
        true
    }

    pub(super) fn saved_page_key(&mut self, key: KeyCode) {
        let back = self.modifiers.shift_key();
        let Some(page) = &mut self.saved_page else {
            return self.leave_saved_page();
        };
        match key {
            KeyCode::ArrowLeft => page.step(Direction::Left),
            KeyCode::ArrowRight => page.step(Direction::Right),
            KeyCode::ArrowUp => page.step(Direction::Up),
            KeyCode::ArrowDown => page.step(Direction::Down),
            KeyCode::Tab => page.turn(back),
            KeyCode::Escape => self.saved_page_choice(Choice::Back),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let focus = page.focus();
                self.saved_page_choice(focus);
            }
            _ => {}
        }
    }

    pub(super) fn saved_page_choice(&mut self, choice: Choice) {
        let reads = self.reads_first_songs();
        let Some(page) = &mut self.saved_page else {
            return;
        };
        let entry = page.entry;
        match page.choose(choice) {
            None => {}
            Some(Choice::Back) => self.leave_saved_page(),
            // Its songs have to be there.
            Some(Choice::Continue(game)) if reads => page.wait(game),
            Some(choice) => {
                self.saved_page = None;
                match (entry, choice) {
                    (Entry::OpenMic, Choice::Continue(_)) => self.continue_evening(),
                    (Entry::OpenMic, _) => self.new_evening(),
                    _ => self.leave_saved_page(),
                }
            }
        }
    }

    /// Once per frame: a game that waits for its songs goes on.
    pub(super) fn follow_saved_page(&mut self) {
        if self.game.state != AppState::SavedGame || self.reads_first_songs() {
            return;
        }
        if let Some(game) = self.saved_page.as_ref().and_then(SavedPage::waits) {
            self.saved_page_choice(Choice::Continue(game));
        }
    }

    fn leave_saved_page(&mut self) {
        self.saved_page = None;
        self.open_cards(AppState::PartyMenu);
    }

    /// The first library is not there yet.
    pub(super) fn reads_first_songs(&self) -> bool {
        self.game.library.is_empty() && self.library_reading.is_some()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rsing_library::saved_contests::{Stage, SummaryState};

    /// The page with invented games for the pictures.
    pub(crate) fn scene(name: &str, canvas: &mut rsing_ui::stats::Canvas) {
        let people = [
            "Alexander",
            "Oma Hildegard",
            "Zoë",
            "Christina",
            "Bob",
            "Lina",
        ];
        let game = |state, people: &[&str], lost: &[&str]| Game {
            state: Some(state_text(state)),
            date: "2026-12-30 21:14".into(),
            people: people.iter().map(|name| name.to_string()).collect(),
            usable: true,
            new: "New evening",
            lost: lost.iter().map(|text| text.to_string()).collect(),
            ..Game::default()
        };
        let lost = [
            rsing_ui::i18n::counted("1 wish", "{n} wishes", 14),
            rsing_ui::i18n::counted("The standings of 1 guest", "The standings of {n} guests", 9),
        ];
        let lost = [lost[0].as_str(), lost[1].as_str()];
        let points = ["8420", "7690", "6960", "6230", "5500"];
        let mut evening = game(SummaryState::Songs(12), &people, &lost);
        for (at, points) in points.iter().enumerate() {
            let who = format!("{}. {}", at + 1, people[at]);
            evening.rows.push([who, points.to_string()]);
        }
        let queue = tr("Queue").to_string();
        evening.rows.push([queue, lost[0].to_string()]);
        let mut page = match name {
            "saved-game-two" => {
                let mut all = game(SummaryState::Round { round: 7, of: 16 }, &people, &[]);
                all.name = "All against all";
                let semifinal = SummaryState::Stage {
                    stage: Stage::Semifinal,
                    consolation: false,
                };
                let mut cup = game(semifinal, &people[..4], &[]);
                cup.name = "Tournament";
                cup.date = "2026-12-28 23:02".into();
                SavedPage::new(Entry::Challenge, vec![all, cup])
            }
            "saved-game-broken" => {
                let broken = Game {
                    usable: false,
                    ..game(SummaryState::Broken, &[], &[])
                };
                let broken = Game {
                    date: String::new(),
                    ..broken
                };
                SavedPage::new(Entry::OpenMic, vec![broken])
            }
            _ => SavedPage::new(Entry::OpenMic, vec![evening]),
        };
        match name {
            "saved-game-new" => assert_eq!(page.choose(Choice::New(0)), None),
            "saved-game-waits" => page.wait(0),
            _ => {}
        }
        rsing_ui::saved_page::draw(&page, canvas);
    }
}
