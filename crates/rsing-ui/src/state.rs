//! Game state machine:
//! Splash -> MainMenu -> (Settings/PitchTest) / PlayerSelect -> SongSelect ->
//! Countdown -> Gameplay -> (ConfirmExit) -> Results. Rendering is provided
//! by the draw functions; this module owns the flow and shared selection
//! state.

use rsing_library::SongIndexEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppState {
    Splash,
    MainMenu,
    Medley,
    Stats,
    Profiles,
    ChallengeSetup,
    ChallengeRound,
    ChallengeTable,
    ConfirmChallengeExit,
    Settings,
    PitchTest,
    ModelTest,
    PlayerSelect,
    SongSelect,
    Countdown,
    Gameplay,
    /// Leave-song confirmation over frozen gameplay.
    ConfirmExit,
    /// Quit confirmation over the main menu.
    ConfirmQuit,
    Results,
    /// The song editor, opened from the song selection.
    Editor,
    /// A question of the editor over its picture.
    ConfirmEditor,
}

impl AppState {
    /// The song editor. Nothing moves or sounds there that does not belong to
    /// the song.
    pub fn is_editor(self) -> bool {
        matches!(self, Self::Editor | Self::ConfirmEditor)
    }
}

/// Player names entered on the player-select screen.
#[derive(Clone, Debug, Default)]
pub struct PlayerSetup {
    pub names: Vec<String>,
}

/// Selected song (index into the library) + chosen players.
#[derive(Clone, Debug, Default)]
pub struct Session {
    pub song_index: Option<usize>,
    pub num_players: usize,
}

/// Top-level game state: screens plus the shared selection state.
pub struct Game {
    pub state: AppState,
    pub library: Vec<SongIndexEntry>,
    pub players: PlayerSetup,
    pub session: Session,
    /// Countdown remaining ms (Countdown state only).
    pub countdown_ms: f64,
}

impl Game {
    pub fn new(library: Vec<SongIndexEntry>) -> Self {
        Game {
            state: AppState::Splash,
            library,
            players: PlayerSetup::default(),
            session: Session::default(),
            countdown_ms: 3000.0,
        }
    }

    pub fn confirm_players(&mut self, names: Vec<String>) {
        self.players.names = names;
        self.session.num_players = self.players.names.len().max(1);
        self.state = AppState::SongSelect;
    }

    pub fn select_song(&mut self, index: usize) {
        if index < self.library.len() {
            self.session.song_index = Some(index);
            self.state = AppState::Countdown;
            self.countdown_ms = 3000.0;
        }
    }

    /// Advance the countdown; starts gameplay when it reaches zero.
    pub fn tick_countdown(&mut self, delta_ms: f64) {
        if self.state != AppState::Countdown {
            return;
        }
        self.countdown_ms -= delta_ms;
        if self.countdown_ms <= 0.0 {
            self.state = AppState::Gameplay;
        }
    }

    pub fn finish_song(&mut self) {
        if self.state == AppState::Gameplay {
            self.state = AppState::Results;
        }
    }

    /// From results (or song select) back to song select.
    pub fn back_to_song_select(&mut self) {
        if self.state == AppState::Results || self.state == AppState::SongSelect {
            self.state = AppState::SongSelect;
        }
    }

    pub fn selected_song(&self) -> Option<&SongIndexEntry> {
        self.session.song_index.and_then(|i| self.library.get(i))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_starts_on_splash() {
        let g = Game::new(Vec::new());
        assert_eq!(g.state, AppState::Splash);
    }

    #[test]
    fn countdown_takes_real_elapsed_time() {
        let mut g = Game::new(Vec::new());
        g.state = AppState::Countdown;
        g.countdown_ms = 3000.0;
        // Irregular frame intervals still sum to the same duration.
        g.tick_countdown(500.0);
        g.tick_countdown(2000.0);
        assert_eq!(g.state, AppState::Countdown);
        g.tick_countdown(499.0);
        assert_eq!(g.state, AppState::Countdown);
        g.tick_countdown(2.0);
        assert_eq!(g.state, AppState::Gameplay);
    }

    #[test]
    fn countdown_tick_ignored_outside_state() {
        let mut g = Game::new(Vec::new());
        g.state = AppState::SongSelect;
        g.tick_countdown(10_000.0);
        assert_eq!(g.state, AppState::SongSelect);
    }
}
