//! Game state machine:
//! Splash -> MainMenu -> (Settings/PitchTest) / SingMenu -> PlayerSelect ->
//! SongSelect -> Countdown -> Gameplay -> (ConfirmExit) -> Results. Rendering is provided
//! by the draw functions; this module owns the flow and shared selection
//! state.

use crate::voices::usual_part;
use rsing_format::Part;
use rsing_library::SongIndexEntry;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppState {
    Splash,
    MainMenu,
    /// The ways to sing: Normal, Medley.
    SingMenu,
    /// The modes for an evening with friends.
    PartyMenu,
    /// A mode with a saved game asks whether it goes on, see [`crate::saved_page`].
    SavedGame,
    ContestBreak,
    Medley,
    Stats,
    Profiles,
    ChallengeSetup,
    ChallengeRound,
    ChallengeTable,
    ConfirmChallengeExit,
    /// The mode Teams, and the options that it shares with a Challenge. Its pages
    /// are in [`crate::party_screen::Page`].
    Party,
    ConfirmPartyExit,
    /// The party mode in which guests choose songs on their phones.
    OpenMic,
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
    /// Whether the portable game shall copy the data of this computer, over the main
    /// menu.
    ConfirmCopy,
    /// Canti asks whether he shall really go, on the settings page.
    ConfirmCanti,
    /// Whether all settings shall be reset, on the settings page.
    ConfirmReset,
    Results,
    /// The song editor, opened from the song selection.
    Editor,
    /// A question of the editor over its picture.
    ConfirmEditor,
    /// Makes a chart from a MIDI file.
    Converter,
    /// Shows how good a chart is.
    ChartCheck,
}

impl AppState {
    /// The song editor. Nothing moves or sounds there that does not belong to
    /// the song.
    pub fn is_editor(self) -> bool {
        matches!(self, Self::Editor | Self::ConfirmEditor)
    }

    /// The main menu and the pages of cards behind it.
    pub fn is_menu(self) -> bool {
        matches!(self, Self::MainMenu | Self::SingMenu | Self::PartyMenu)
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
    /// Parts that were chosen for a duet instead of the usual ones, one per
    /// player. Empty without a choice; see [`Session::parts`].
    pub chosen_parts: Vec<Part>,
    /// Everybody sings along and nobody is a player: no microphones, no points, and
    /// both parts of a duet are on the screen.
    pub karaoke: bool,
    /// A shared score for this selection only.
    pub together: bool,
}

impl Session {
    /// The part of every player if the song is a duet. In Karaoke, what is shown of it.
    pub fn parts(&self) -> Vec<Part> {
        if self.karaoke {
            return Part::ALL.to_vec();
        }
        let chosen = |player| self.chosen_parts.get(player).copied();
        (0..self.num_players.max(1))
            .map(|player| chosen(player).unwrap_or_else(|| usual_part(player)))
            .collect()
    }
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

    /// Count a song of the list in. Its parts are the usual ones: a choice
    /// was made for the song before.
    pub fn select_song(&mut self, index: usize) {
        if index < self.library.len() {
            self.session.together = false;
            self.session.chosen_parts.clear();
            self.session.song_index = Some(index);
            self.count_in();
        }
    }

    /// Count the same song in once more. Everybody keeps their part.
    pub fn sing_again(&mut self) {
        if self.selected_song().is_some() {
            self.count_in();
        }
    }

    /// Give one singer the other part of the duet that is counted in, or
    /// without a player all of them. The count begins again, so that nobody has
    /// to choose in a hurry.
    pub fn change_parts(&mut self, player: Option<usize>) {
        let mut parts = self.session.parts();
        for (index, part) in parts.iter_mut().enumerate() {
            if player.is_none_or(|player| player == index) {
                *part = part.other();
            }
        }
        self.session.chosen_parts = parts;
        self.count_in();
    }

    fn count_in(&mut self) {
        self.state = AppState::Countdown;
        self.countdown_ms = if self.session.karaoke {
            crate::karaoke::TITLE_MS
        } else {
            3000.0
        };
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
    fn a_choice_of_parts_lasts_until_the_next_song_of_the_list() {
        use Part::{One, Two};
        let song = SongIndexEntry {
            title: "Synthetic".into(),
            artist: "Test".into(),
            lyrics: Default::default(),
            txt_path: "song.txt".into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: "Test".into(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            medley: None,
            facts: Default::default(),
        };
        let mut g = Game::new(vec![song]);
        assert_eq!(g.session.parts(), [One], "somebody always sings");
        g.sing_again();
        assert_eq!(g.state, AppState::Splash, "no song was sung yet");
        g.confirm_players(["A", "B", "C"].map(String::from).to_vec());
        g.select_song(0);
        assert_eq!(g.session.parts(), [One, Two, One]);
        g.session.chosen_parts = vec![Two, Two, One];
        g.countdown_ms = 0.0;
        g.state = AppState::Results;
        g.sing_again();
        assert_eq!((g.state, g.countdown_ms), (AppState::Countdown, 3000.0));
        assert_eq!(g.session.parts(), [Two, Two, One]);
        g.select_song(0);
        assert_eq!(g.session.parts(), [One, Two, One]);
    }

    #[test]
    fn a_change_of_parts_starts_the_count_again() {
        use Part::{One, Two};
        let mut g = Game::new(Vec::new());
        g.confirm_players(["A", "B", "C"].map(String::from).to_vec());
        g.state = AppState::Countdown;
        for (player, parts) in [
            (None, [Two, One, Two]),
            (Some(1), [Two, Two, Two]),
            (Some(0), [One, Two, Two]),
            (None, [Two, One, One]),
        ] {
            g.countdown_ms = 700.0;
            g.change_parts(player);
            assert_eq!(g.session.parts(), parts);
            assert_eq!((g.state, g.countdown_ms), (AppState::Countdown, 3000.0));
        }
    }

    #[test]
    fn countdown_tick_ignored_outside_state() {
        let mut g = Game::new(Vec::new());
        g.state = AppState::SongSelect;
        g.tick_countdown(10_000.0);
        assert_eq!(g.state, AppState::SongSelect);
    }
}
