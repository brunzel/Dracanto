//! App-edge Challenge navigation. Media and scoring reuse ordinary gameplay.
use super::*;
use rsing_ui::challenge::{Challenge, RoundFocus};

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
                    let options = self.contest_options(false);
                    let library = &self.game.library;
                    let tagged = options.medley_tagged;
                    let medley_songs = options.source.medley_pool(library, None, tagged);
                    let seed = (self.next_random() * 1_000_000.0) as usize;
                    self.contest.party = None;
                    self.challenge = Challenge::with_options(
                        self.challenge_setup.players.result(),
                        self.challenge_setup.rounds,
                        seed,
                        options,
                        medley_songs.len(),
                    );
                    let choices = self.song_choices();
                    if let Some(c) = &mut self.challenge {
                        c.choices = choices;
                    }
                    // A medley leaves no record in the statistics.
                    let songs = self.challenge.iter().flat_map(|c| &c.rounds);
                    let rounds = songs.filter(|r| r.mode.medley().is_none()).count();
                    let tournament = rsing_library::stats::Tournament {
                        id: rsing_library::stats::new_id(),
                        started: rsing_library::stats::now(),
                        rounds,
                        players: self.statistics.roster.clone(),
                    };
                    if self.statistics.worker.is_some() && !self.statistics.suspended && rounds > 0
                    {
                        self.statistics
                            .write(rsing_library::stats::worker::Write::Tournament(
                                tournament.clone(),
                            ));
                        self.statistics.tournament = Some(tournament);
                    }
                    self.request_averages();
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
                        if matches!(c.focus, RoundFocus::Kind | RoundFocus::Value)
                            && matches!(key, KeyCode::ArrowLeft | KeyCode::ArrowRight)
                        {
                            let steps = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                            c.change_choice(c.focus, steps);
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
                        Some(RoundFocus::Kind | RoundFocus::Value) => {
                            if let Some(c) = &mut self.challenge {
                                c.accept_choice();
                            }
                            return;
                        }
                        _ => {}
                    }
                    self.start_challenge_round();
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
                _ => {}
            },
            _ => {}
        }
    }

    /// What the players of a round can choose their song by. Nothing if one source is
    /// chosen for the whole Challenge.
    fn song_choices(&self) -> Vec<rsing_ui::contest::Choice> {
        let source = self.challenge.as_ref().map(|c| &c.options.source);
        match source {
            Some(rsing_ui::contest::Source::All) => {
                rsing_ui::contest::choices(&self.game.library, self.listed_songs())
            }
            _ => Vec::new(),
        }
    }

    fn start_challenge_round(&mut self) {
        let Some(c) = &mut self.challenge else {
            return;
        };
        let Some(round) = c.current().cloned() else {
            return;
        };
        if !round.ready() {
            return self.draw_challenge_song();
        }
        let names = round.players.map(|p| c.standings[p].name.clone());
        let songs = if round.mode.medley().is_some() {
            let pool = c.pool(&self.game.library);
            c.medley_songs(&pool)
        } else {
            round.songs.drawn
        };
        self.start_contest_round(names.to_vec(), songs, round.mode);
    }

    fn draw_challenge_song(&mut self) {
        let Some(c) = &self.challenge else {
            return;
        };
        let pool = c.pool(&self.game.library);
        let random = self.next_random();
        let refused = self
            .challenge
            .as_mut()
            .is_some_and(|c| c.may_draw() && !c.draw_song(&pool, random));
        self.challenge_error = party::draw_notice(&pool, refused);
    }

    /// The drawn song cannot be played: let the players draw another one.
    pub(super) fn discard_challenge_song(&mut self) {
        if let Some(c) = &mut self.challenge {
            c.discard_song();
        }
        self.challenge_error = Some("This song can't be played. Draw another one without a joker.");
    }

    /// Everybody against everybody: who sings and how many rounds.
    pub(super) fn open_challenge(&mut self) {
        self.leave_modes();
        // Medley leaves only its own songs and categories.
        self.song_select = rsing_ui::SongSelectState::for_challenge(&self.game.library);
        if self.settings.challenge_player_names.is_empty() {
            self.challenge_setup = Self::saved_challenge_setup(&self.settings);
        }
        self.game.state = AppState::ChallengeSetup;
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
        self.game.state = AppState::PartyMenu;
    }

    pub(super) fn song_selection_state(&self) -> AppState {
        if self.challenge.is_some() {
            AppState::ChallengeRound
        } else if self.contest.party.is_some() {
            AppState::Party
        } else if self.open_mic.page.running {
            AppState::OpenMic
        } else if self.medley.enabled {
            AppState::Medley
        } else {
            AppState::SongSelect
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
    fn the_last_new_song_says_why_a_joker_does_nothing() {
        let mut app = app();
        app.game.library.truncate(1);
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.challenge_error, None);
        app.key_down(KeyCode::KeyJ, None);
        assert_eq!(app.challenge_error, party::draw_notice(&[0], true));
        assert!(app.challenge_error.is_some());
        let challenge = app.challenge.as_mut().unwrap();
        assert_eq!(challenge.rounds[0].jokers, 5, "nothing was spent");
        // Without a joker there was nothing to ask for.
        challenge.rounds[0].jokers = 0;
        app.key_down(KeyCode::KeyJ, None);
        assert_eq!(app.challenge_error, None);

        // The same in Teams.
        app.challenge = None;
        app.open_party();
        for key in [KeyCode::Enter, KeyCode::KeyR] {
            app.key_down(key, None);
        }
        assert_eq!(app.contest.notice, None);
        app.key_down(KeyCode::Digit1, None);
        assert_eq!(app.contest.notice, party::draw_notice(&[0], true));
        assert_eq!(app.contest.party.as_ref().unwrap().teams[0].jokers, 7);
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
