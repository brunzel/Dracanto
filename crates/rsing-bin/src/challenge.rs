//! App-edge Challenge navigation. Media and scoring reuse ordinary gameplay.
use super::*;
use rsing_ui::challenge::{Challenge, RoundFocus};
use rsing_ui::contest;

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
                    let choices = self.song_choices(&options.source);
                    let Some(mut challenge) = Challenge::with_options(
                        self.challenge_setup.players.result(),
                        self.challenge_setup.rounds,
                        seed,
                        options,
                        medley_songs.len(),
                    ) else {
                        return;
                    };
                    challenge.choices = choices;
                    // A medley leaves no record in the statistics.
                    let songs = challenge.rounds.iter();
                    let rounds = songs.filter(|r| r.mode.medley().is_none()).count();
                    let people = self.statistics.roster.clone();
                    self.contest.begin(challenge.into(), people.clone());
                    let tournament = rsing_library::stats::Tournament {
                        id: rsing_library::stats::new_id(),
                        started: rsing_library::stats::now(),
                        rounds,
                        players: people,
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
                    self.game.state = AppState::ChallengeRound;
                }
                _ => {}
            },
            AppState::ChallengeRound => match key {
                KeyCode::Escape => {
                    self.game.state = AppState::ChallengeTable;
                    if let Some(c) = self.contest.challenge_mut() {
                        c.presentation_ms = 0.0;
                    }
                }
                KeyCode::Tab => {
                    if let Some(c) = self.contest.challenge_mut() {
                        c.navigate(if self.modifiers.shift_key() { -1 } else { 1 });
                    }
                }
                KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight => {
                    use rsing_ui::navigation::Direction;
                    if let Some(c) = self.contest.challenge_mut() {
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
                KeyCode::KeyR | KeyCode::KeyJ => self.draw_contest_song(None),
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    let Some(c) = self.contest.challenge_mut() else {
                        return;
                    };
                    let ready = c.current().is_some_and(|round| round.ready());
                    match c.focus {
                        RoundFocus::Table => self.challenge_key(KeyCode::Escape),
                        RoundFocus::Kind | RoundFocus::Value => c.accept_choice(),
                        RoundFocus::Primary if ready => self.start_contest_round(),
                        RoundFocus::Joker | RoundFocus::Primary => self.draw_contest_song(None),
                    }
                }
                _ => {}
            },
            AppState::ChallengeTable => {
                let finished = self.contest.challenge().is_none_or(|c| c.finished());
                match key {
                    KeyCode::Enter | KeyCode::NumpadEnter if !finished => {
                        self.contest.notice = None;
                        self.game.state = AppState::ChallengeRound;
                        if let Some(c) = self.contest.challenge_mut() {
                            c.focus = RoundFocus::Primary;
                            c.presentation_ms = 0.0;
                        }
                    }
                    KeyCode::Escape | KeyCode::Enter | KeyCode::NumpadEnter if finished => {
                        // A second press after the last song must not close the
                        // final standings before anybody has seen them.
                        if self.ui_motion.shown_ms(self.game.state) >= FINALE_MS {
                            self.leave_contest()
                        }
                    }
                    KeyCode::Escape => self.open_confirmation(AppState::ConfirmChallengeExit),
                    _ => {}
                }
            }
            AppState::ConfirmChallengeExit => match self.confirm_choice(key) {
                Some(rsing_ui::ConfirmChoice::Abort) => self.leave_contest(),
                Some(rsing_ui::ConfirmChoice::Resume) => self.game.state = AppState::ChallengeTable,
                _ => {}
            },
            _ => {}
        }
    }

    /// What the players of a round can choose their song by. Nothing if one source is
    /// chosen for the whole Challenge.
    fn song_choices(&self, source: &contest::Source) -> Vec<contest::Choice> {
        match source {
            contest::Source::All => contest::choices(&self.game.library, self.listed_songs()),
            _ => Vec::new(),
        }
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

    pub(super) fn song_selection_state(&self) -> AppState {
        match &self.contest.game {
            Some(contest::Game::Challenge(_)) => AppState::ChallengeRound,
            Some(contest::Game::Teams(_)) => AppState::Party,
            None if self.open_mic.page.running => AppState::OpenMic,
            None if self.medley.enabled => AppState::Medley,
            None => AppState::SongSelect,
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
                app.contest
                    .challenge()
                    .unwrap()
                    .current()
                    .unwrap()
                    .song
                    .unwrap()
            })
            .collect();
        assert_eq!(proposals.iter().collect::<HashSet<_>>().len(), 6);
        assert_eq!(
            app.contest.challenge().unwrap().current().unwrap().jokers,
            0
        );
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
        assert_eq!(app.contest.notice, None);
        app.key_down(KeyCode::KeyJ, None);
        assert_eq!(app.contest.notice, party::draw_notice(&[0], true));
        assert!(app.contest.notice.is_some());
        let challenge = app.contest.challenge_mut().unwrap();
        assert_eq!(challenge.rounds[0].jokers, 5, "nothing was spent");
        // Without a joker there was nothing to ask for.
        challenge.rounds[0].jokers = 0;
        app.key_down(KeyCode::KeyJ, None);
        assert_eq!(app.contest.notice, None);

        // The same in Teams.
        app.contest.game = None;
        app.open_party();
        for key in [KeyCode::Enter, KeyCode::KeyR] {
            app.key_down(key, None);
        }
        assert_eq!(app.contest.notice, None);
        app.key_down(KeyCode::Digit1, None);
        assert_eq!(app.contest.notice, party::draw_notice(&[0], true));
        assert_eq!(app.contest.party().unwrap().teams[0].jokers, 7);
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
