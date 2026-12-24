//! App-edge Challenge navigation. Media and scoring reuse ordinary gameplay.
use super::*;
use rsing_ui::challenge::RoundFocus;

/// How long the final standings stay at least.
const FINALE_MS: f64 = 800.0;

impl App {
    pub(super) fn challenge_key(&mut self, key: KeyCode) {
        match self.game.state {
            AppState::ChallengeSetup => match key {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if !self.resolve_roster() {
                        return;
                    }
                    self.save_setup_profiles();
                    let tournament = rsing_library::stats::Tournament {
                        id: rsing_library::stats::new_id(),
                        started: rsing_library::stats::now(),
                        rounds: self.challenge_setup.rounds,
                        players: self.statistics.roster.clone(),
                    };
                    if self.statistics.worker.is_some() && !self.statistics.suspended {
                        self.statistics
                            .write(rsing_library::stats::worker::Write::Tournament(
                                tournament.clone(),
                            ));
                        self.statistics.tournament = Some(tournament);
                    }
                    let seed = (self.next_random() * 1_000_000.0) as usize;
                    self.challenge = rsing_ui::challenge::Challenge::new(
                        self.challenge_setup.players.result(),
                        self.challenge_setup.rounds,
                        seed,
                    );
                    self.challenge_error = None;
                    self.game.state = AppState::ChallengeRound;
                }
                _ => {}
            },
            AppState::ChallengeRound => match key {
                KeyCode::Escape => {
                    self.game.state = AppState::ChallengeTable;
                    if let Some(c) = &mut self.challenge {
                        c.presentation_ms = 0.0;
                    }
                }
                KeyCode::Tab => {
                    if let Some(c) = &mut self.challenge {
                        c.navigate(if self.modifiers.shift_key() { -1 } else { 1 });
                    }
                }
                KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight => {
                    use rsing_ui::navigation::Direction;
                    if let Some(c) = &mut self.challenge {
                        if c.focus == RoundFocus::Category
                            && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
                        {
                            c.change_category(
                                if key == KeyCode::ArrowLeft { -1 } else { 1 },
                                self.song_select.categories.len() + 1,
                            );
                        } else {
                            c.navigate_direction(match key {
                                KeyCode::ArrowUp => Direction::Up,
                                KeyCode::ArrowDown => Direction::Down,
                                KeyCode::ArrowLeft => Direction::Left,
                                _ => Direction::Right,
                            });
                        }
                    }
                }
                KeyCode::KeyR | KeyCode::KeyJ => self.draw_challenge_song(),
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    match self.challenge.as_ref().map(|c| c.focus) {
                        Some(RoundFocus::Table) => {
                            self.challenge_key(KeyCode::Escape);
                            return;
                        }
                        Some(RoundFocus::Joker) => {
                            self.draw_challenge_song();
                            return;
                        }
                        Some(RoundFocus::Category) => {
                            if let Some(c) = &mut self.challenge {
                                c.focus = RoundFocus::Primary;
                            }
                            return;
                        }
                        _ => {}
                    }
                    if let Some(c) = &self.challenge {
                        if let Some(round) = c.current() {
                            if let Some(song) = round.song {
                                self.game.confirm_players(
                                    round
                                        .players
                                        .iter()
                                        .map(|&p| c.standings[p].name.clone())
                                        .collect(),
                                );
                                self.game.select_song(song);
                            } else {
                                self.draw_challenge_song();
                            }
                        }
                    }
                }
                _ => {}
            },
            AppState::ChallengeTable => {
                let finished = self.challenge.as_ref().is_none_or(|c| c.finished());
                match key {
                    KeyCode::Enter | KeyCode::NumpadEnter if !finished => {
                        self.challenge_error = None;
                        self.game.state = AppState::ChallengeRound;
                        if let Some(c) = &mut self.challenge {
                            c.focus = RoundFocus::Primary;
                            c.presentation_ms = 0.0;
                        }
                    }
                    KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter if finished => {
                        // A second press after the last song must not close the
                        // final standings before anybody has seen them.
                        if self.ui_motion.shown_ms(self.game.state) >= FINALE_MS {
                            self.leave_challenge()
                        }
                    }
                    KeyCode::Escape => self.open_confirmation(AppState::ConfirmChallengeExit),
                    _ => {}
                }
            }
            AppState::ConfirmChallengeExit => match self.confirm_choice(key) {
                Some(rsing_ui::ConfirmChoice::Abort) => self.leave_challenge(),
                Some(rsing_ui::ConfirmChoice::Resume) => self.game.state = AppState::ChallengeTable,
                Some(rsing_ui::ConfirmChoice::Restart) => {}
                None => {}
            },
            _ => {}
        }
    }

    fn draw_challenge_song(&mut self) {
        let Some(category) = self
            .challenge
            .as_ref()
            .and_then(|c| c.current())
            .map(|r| r.category)
        else {
            return;
        };
        let selected_category = category
            .checked_sub(1)
            .and_then(|i| self.song_select.categories.get(i));
        let pool: Vec<_> = self
            .game
            .library
            .iter()
            .enumerate()
            .filter(|(_, song)| selected_category.is_none_or(|cat| *cat == song.category))
            .map(|(i, _)| i)
            .collect();
        let random = self.next_random();
        if let Some(c) = &mut self.challenge {
            c.draw_song(&pool, random);
        }
        self.challenge_error = if pool.is_empty() {
            Some("No songs available in this category.")
        } else {
            None
        };
    }

    /// The drawn song cannot be played: let the players draw another one.
    pub(super) fn discard_challenge_song(&mut self) {
        if let Some(c) = &mut self.challenge {
            c.discard_song();
        }
        self.challenge_error = Some("This song can't be played. Draw another one without a joker.");
    }

    fn leave_challenge(&mut self) {
        if let Some(t) = self.statistics.tournament.take() {
            self.statistics
                .write(rsing_library::stats::worker::Write::Leave(
                    t.id,
                    rsing_library::stats::now(),
                ));
        }
        self.challenge = None;
        self.challenge_error = None;
        self.game.session = Default::default();
        self.game.players = Default::default();
        self.game.state = AppState::MainMenu;
    }

    pub(super) fn song_selection_state(&self) -> AppState {
        if self.medley.enabled {
            AppState::Medley
        } else if self.challenge.is_some() {
            AppState::ChallengeRound
        } else {
            AppState::SongSelect
        }
    }

    pub(super) fn record_challenge_result(&mut self) {
        if let (Some(c), [a, b]) = (&mut self.challenge, self.results.as_slice()) {
            c.record(c.completed, [a.score, b.score]);
            self.game.state = AppState::ChallengeTable;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn app() -> App {
        let library = (0..64)
            .map(|i| rsing_library::SongIndexEntry {
                medley: None,
                title: format!("Synthetic song {i}"),
                artist: "Synthetic artist".into(),
                txt_path: format!("song{i}.txt").into(),
                folder: ".".into(),
                category: "Synthetic".into(),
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

    fn opening_proposals(app: &mut App) -> Vec<usize> {
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChallengeRound);
        let proposals: Vec<_> = (0..6)
            .map(|i| {
                app.key_down(if i == 0 { KeyCode::KeyR } else { KeyCode::KeyJ }, None);
                app.challenge
                    .as_ref()
                    .unwrap()
                    .current()
                    .unwrap()
                    .song
                    .unwrap()
            })
            .collect();
        assert_eq!(proposals.iter().collect::<HashSet<_>>().len(), 6);
        assert_eq!(app.challenge.as_ref().unwrap().current().unwrap().jokers, 0);
        proposals
    }

    #[test]
    fn fresh_apps_do_not_replay_the_same_challenge_proposals() {
        let sequences: HashSet<_> = (0..8).map(|_| opening_proposals(&mut app())).collect();
        assert!(
            sequences.len() > 1,
            "fresh apps replay the same random stream"
        );
    }

    #[test]
    fn injected_seed_reproduces_challenge_draws_for_regression_tests() {
        let mut first = app();
        let mut second = app();
        first.rng_state = 0x9E3779B97F4A7C15;
        second.rng_state = first.rng_state;
        assert_eq!(
            opening_proposals(&mut first),
            opening_proposals(&mut second)
        );
    }
}
