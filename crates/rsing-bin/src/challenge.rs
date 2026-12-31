//! App-edge Challenge navigation. Media and scoring reuse ordinary gameplay.
use super::*;
use rsing_ui::contest;

impl App {
    pub(super) fn challenge_key(&mut self, key: KeyCode) {
        match self.game.state {
            AppState::ChallengeSetup => match key {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    self.limit_setup_singers();
                    if !self.resolve_roster() {
                        return;
                    }
                    self.save_setup_profiles();
                    let options = self.contest_options(false);
                    let rounds = self.challenge_setup.rounds;
                    let single = rsing_library::ContestKind::Single;
                    if self.start_contest(
                        single,
                        Vec::new(),
                        self.challenge_setup.singers,
                        rounds,
                        options,
                    ) {
                        self.show_contest(rsing_ui::party_screen::Page::Round);
                    }
                }
                _ => {}
            },
            AppState::ChallengeRound | AppState::ChallengeTable => self.round_key(key),
            _ => {}
        }
    }

    pub(super) fn song_selection_state(&self) -> AppState {
        match &self.contest.game {
            Some(contest::Game::Challenge(_)) => AppState::ChallengeRound,
            Some(_) => AppState::Party,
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
                    .song()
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
        assert_eq!(app.contest.party().unwrap().sides[0].jokers, 7);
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
