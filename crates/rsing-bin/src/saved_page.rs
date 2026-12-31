//! What the page of a saved game does, see [`rsing_ui::saved_page`]. A mode that is kept
//! needs an arm in [`App::saved_games`] and in [`App::saved_page_choice`], and its state for
//! the card in [`App::refresh_cards`].

use super::*;
use rsing_ui::mode_cards::can_continue;
use rsing_ui::navigation::Direction;
use rsing_ui::saved_page::{state_text, Choice, Game, SavedPage};

use rsing_library::{saved_contests::Summary, ContestKind};

pub(super) fn kinds(entry: Entry) -> &'static [ContestKind] {
    use ContestKind::*;
    match entry {
        Entry::Challenge => &[Single, League],
        Entry::Teams => &[Teams],
        Entry::TicTacToe => &[TicTacToe],
        Entry::Tournament => &[Tournament],
        _ => &[],
    }
}

fn saved_row(kind: ContestKind, summary: Option<&Summary>) -> Game {
    let usable = summary.is_some_and(|s| can_continue(s.state));
    Game {
        name: kind.title(),
        state: summary.map(|s| state_text(s.state)),
        date: summary
            .filter(|_| usable)
            .map(|s| rsing_platform::config::format_local_date(s.saved_at))
            .unwrap_or_default(),
        people: summary.map(|s| s.people.clone()).unwrap_or_default(),
        usable,
        new: "New",
        ..Default::default()
    }
}

impl App {
    /// The cards say how far the saved games are, in the language of now.
    pub(super) fn refresh_cards(&mut self) {
        let evening = self.evening_summary().map(|summary| summary.state);
        for card in &mut self.party_menu.cards {
            card.challenge = None;
            if card.entry == Entry::OpenMic {
                card.show_saved(evening, false);
                continue;
            }
            let saved = self
                .saved_states
                .summaries
                .iter()
                .filter(|s| s.kind.is_some_and(|kind| kinds(card.entry).contains(&kind)));
            let both = saved.clone().count() > 1;
            // Prefer a playable Challenge even when the file dates are tied.
            let latest = saved.max_by_key(|s| (can_continue(s.state), s.saved_at));
            if card.entry == Entry::Challenge {
                card.challenge = latest.and_then(|s| s.kind);
            }
            card.show_saved(latest.map(|s| s.state), both);
        }
    }

    fn saved_games(&self, entry: Entry) -> Vec<Game> {
        match entry {
            Entry::OpenMic => self.saved_evening().into_iter().collect(),
            _ => {
                let rows: Vec<_> = kinds(entry)
                    .iter()
                    .map(|&kind| {
                        let summary = self
                            .saved_states
                            .summaries
                            .iter()
                            .find(|s| s.kind == Some(kind));
                        saved_row(kind, summary)
                    })
                    .collect();
                if rows.iter().any(|row| row.state.is_some()) {
                    rows
                } else {
                    Vec::new()
                }
            }
        }
    }

    /// The small page behind a card, if there is something to go on with.
    pub(super) fn open_saved_page(&mut self, entry: Entry) -> bool {
        let games = self.saved_games(entry);
        if games.is_empty() {
            return false;
        }
        let mut page = SavedPage::new(entry, games);
        // Continue the same game the card names, even if it is in the second row.
        if entry == Entry::Challenge {
            let recent = self
                .saved_states
                .summaries
                .iter()
                .filter_map(|s| {
                    let i = kinds(entry).iter().position(|k| Some(*k) == s.kind)?;
                    page.games[i].usable.then_some((s.saved_at, i))
                })
                .max_by_key(|&(date, _)| date);
            if let Some((_, i)) = recent {
                page.point(Choice::Continue(i));
            }
        }
        self.saved_page = Some(page);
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
                    (_, Choice::Continue(i)) => self.continue_contest(kinds(entry)[i]),
                    (_, Choice::New(i)) => self.open_contest_setup(kinds(entry)[i]),
                    _ => self.leave_saved_page(),
                }
            }
        }
    }

    /// Once per frame: a game that waits for its songs goes on.
    pub(super) fn follow_saved_page(&mut self) {
        self.follow_party_return();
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
    use rsing_library::saved_contests::SummaryState;

    #[test]
    fn a_readable_challenge_and_the_button_agree_even_when_the_dates_are_tied() {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        for (kind, state) in [
            (ContestKind::Single, SummaryState::Round { round: 2, of: 6 }),
            (ContestKind::League, SummaryState::Newer),
        ] {
            app.saved_states.summaries.push(Summary {
                kind: Some(kind),
                saved_at: 0,
                people: vec![],
                state,
            });
        }
        app.refresh_cards();
        let card = app
            .party_menu
            .cards
            .iter()
            .find(|c| c.entry == Entry::Challenge)
            .unwrap();
        assert_eq!(card.challenge, Some(ContestKind::Single));
        assert!(card.saved.as_deref().unwrap().ends_with(" +1"));
        assert!(app.open_saved_page(Entry::Challenge));
        assert_eq!(app.saved_page.unwrap().focus(), Choice::Continue(0));
    }

    #[test]
    fn the_newer_challenge_is_named_and_selected_on_both_pages() {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        for (i, kind) in [ContestKind::Single, ContestKind::League]
            .into_iter()
            .enumerate()
        {
            app.saved_states.summaries.push(Summary {
                kind: Some(kind),
                saved_at: i as i64 + 1,
                people: vec![],
                state: SummaryState::Round {
                    round: i + 1,
                    of: 6,
                },
            });
        }
        app.refresh_cards();
        let card = app
            .party_menu
            .cards
            .iter()
            .find(|c| c.entry == Entry::Challenge)
            .unwrap();
        assert_eq!(card.challenge, Some(ContestKind::League));
        assert!(card.saved.as_deref().unwrap().ends_with(" +1"));
        assert!(app.open_saved_page(Entry::Challenge));
        assert_eq!(app.saved_page.unwrap().focus(), Choice::Continue(1));
    }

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
                all.name = ContestKind::Single.title();
                all.new = "New";
                let mut cup = game(SummaryState::Round { round: 4, of: 12 }, &people[..4], &[]);
                cup.name = ContestKind::League.title();
                cup.new = "New";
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
