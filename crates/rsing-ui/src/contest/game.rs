//! The contest that is running, whichever kind it is.
//!
//! What all kinds have in common is asked here, so that the rest of the game does not need to
//! know them. Only the pages of a kind ask the kind itself.

use rsing_library::{ContestKind, SongIndexEntry};

use super::Options;
use crate::challenge::Challenge;
use crate::party::Party;
use crate::rules::{Entrant, Mode, Verdict};

pub enum Game {
    /// Everybody against everybody.
    Challenge(Challenge),
    Teams(Party),
}

/// Who sings what in the round that begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// Names, one for each microphone.
    pub names: Vec<String>,
    /// Places in the library: one song, or the excerpts of a medley.
    pub songs: Vec<usize>,
    pub mode: Mode,
}

impl From<Challenge> for Game {
    fn from(challenge: Challenge) -> Self {
        Self::Challenge(challenge)
    }
}

impl From<Party> for Game {
    fn from(party: Party) -> Self {
        Self::Teams(party)
    }
}

impl Game {
    pub fn kind(&self) -> ContestKind {
        match self {
            Self::Challenge(_) => ContestKind::Single,
            Self::Teams(_) => ContestKind::Teams,
        }
    }

    pub fn options(&self) -> &Options {
        match self {
            Self::Challenge(challenge) => &challenge.options,
            Self::Teams(party) => &party.options,
        }
    }

    /// The names of everybody who takes part, by their place.
    pub fn names(&self) -> Vec<String> {
        match self {
            Self::Challenge(challenge) => {
                let standings = challenge.standings.iter();
                standings.map(|standing| standing.name.clone()).collect()
            }
            Self::Teams(party) => party.names.clone(),
        }
    }

    /// The places of those who sing the round that comes next, one for each microphone.
    pub fn singers(&self) -> &[usize] {
        let singers = match self {
            Self::Challenge(challenge) => challenge.current().map(|round| &round.players[..]),
            Self::Teams(party) => party.current().map(|round| &round.singers[..]),
        };
        singers.unwrap_or_default()
    }

    /// The mode of the round that is sung or comes next.
    pub fn mode(&self) -> Option<Mode> {
        match self {
            Self::Challenge(challenge) => challenge.current().map(|round| round.mode),
            Self::Teams(party) => party.current().map(|round| round.mode),
        }
    }

    pub fn finished(&self) -> bool {
        match self {
            Self::Challenge(challenge) => challenge.finished(),
            Self::Teams(party) => party.finished(),
        }
    }

    /// What the rules know of the singers before their round.
    pub fn entrants(&self) -> Vec<Entrant> {
        match self {
            Self::Challenge(challenge) => challenge.entrants(),
            Self::Teams(party) => party.entrants(),
        }
    }

    /// Chance inside of the round that is sung next.
    pub fn round_seed(&self) -> u64 {
        match self {
            Self::Challenge(challenge) => challenge.round_seed(),
            Self::Teams(party) => party.round_seed(),
        }
    }

    /// The latest results of everybody. An answer for other people changes nothing.
    pub fn set_averages(&mut self, averages: Vec<Option<f64>>) {
        let kept = match self {
            Self::Challenge(challenge) => &mut challenge.averages,
            Self::Teams(party) => &mut party.averages,
        };
        if kept.len() == averages.len() {
            *kept = averages;
        }
    }

    /// The songs of the next draw.
    pub fn pool(&self, library: &[SongIndexEntry]) -> Vec<usize> {
        match self {
            Self::Challenge(challenge) => challenge.pool(library),
            Self::Teams(party) => party.pool(library),
        }
    }

    /// Draw a song, or another one for a joker of `side`. True if somebody was allowed to ask
    /// for one and there was none.
    pub fn draw(&mut self, pool: &[usize], random: f64, side: Option<usize>) -> bool {
        match self {
            Self::Challenge(challenge) => {
                challenge.may_draw() && !challenge.draw_song(pool, random)
            }
            Self::Teams(party) => party.may_draw(side) && !party.draw_song(pool, random, side),
        }
    }

    /// Take back a song that cannot be played. The next draw is free.
    pub fn discard(&mut self, song: Option<usize>) {
        let medley = self.mode().is_some_and(|mode| mode.medley().is_some());
        match self {
            Self::Challenge(challenge) if medley => challenge.discard_excerpt(song),
            Self::Challenge(challenge) => challenge.discard_song(),
            Self::Teams(party) => party.discard_song(song),
        }
    }

    /// Everything that the round needs to start, with the surprises of a medley.
    pub fn call(&mut self, library: &[SongIndexEntry]) -> Option<Call> {
        let mode = self.mode()?;
        let pool = match mode.medley() {
            Some(_) => self.pool(library),
            None => Vec::new(),
        };
        let everybody = self.names();
        let names = self.singers().iter().map(|&place| everybody[place].clone());
        let names = names.collect();
        let songs = match self {
            Self::Challenge(challenge) => challenge.medley_songs(&pool),
            Self::Teams(party) => party.medley_songs(&pool),
        };
        Some(Call { names, songs, mode })
    }

    /// Record how the open round has ended. False if it cannot have ended like this.
    pub fn record(&mut self, verdict: Verdict) -> bool {
        match self {
            Self::Challenge(challenge) => challenge.record_verdict(challenge.completed, verdict),
            Self::Teams(party) => party.record(party.completed, verdict),
        }
    }

    /// How long the page has been open, for what moves on it.
    pub fn presentation_ms(&mut self) -> &mut f64 {
        match self {
            Self::Challenge(challenge) => &mut challenge.presentation_ms,
            Self::Teams(party) => &mut party.presentation_ms,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contest::Source;

    fn names(count: usize) -> Vec<String> {
        (0..count).map(|i| format!("Player {i}")).collect()
    }

    /// Every kind with one round of this mode.
    fn games(mode: Mode) -> Vec<Game> {
        let options = Options {
            modes: vec![mode],
            handicap: true,
            source: Source::Playlist {
                name: "Mix".into(),
                songs: Vec::new(),
            },
            ..Default::default()
        };
        let challenge = Challenge::with_options(names(3), 2, 5, options.clone(), 9).unwrap();
        let teams = vec![vec![0, 1], vec![2]];
        let party = Party::new(names(3), teams, 2, 5, options, 9).unwrap();
        vec![challenge.into(), party.into()]
    }

    #[test]
    fn every_kind_answers_for_its_open_round() {
        let games = games(Mode::Blind);
        let kinds: Vec<_> = games.iter().map(Game::kind).collect();
        assert_eq!(kinds, [ContestKind::Single, ContestKind::Teams]);
        for mut game in games {
            assert_eq!(game.names(), names(3));
            assert_eq!(game.options().source.name(), "Mix");
            assert_eq!(game.singers().len(), 2);
            assert_eq!(game.mode(), Some(Mode::Blind));

            // The first song is free. A second one costs something, and a broken one nothing.
            assert!(game.draw(&[], 0.0, None), "nothing to draw from");
            assert!(!game.draw(&[4, 7], 0.0, None));
            let call = game.call(&[]).unwrap();
            assert_eq!((call.songs, call.mode), (vec![4], Mode::Blind));
            let sung = game.singers().iter().map(|i| format!("Player {i}"));
            assert_eq!(call.names, sung.collect::<Vec<_>>());
            game.discard(Some(4));
            assert!(!game.draw(&[4, 7], 0.0, None));
            assert_eq!(game.call(&[]).unwrap().songs, [7]);

            game.set_averages(vec![Some(9_000.0)]);
            assert!(game.entrants().iter().all(|e| e.handicap == 1.0));
            game.set_averages(vec![Some(9_000.0), Some(5_000.0), Some(1_000.0)]);
            assert!(game.entrants().iter().any(|e| e.handicap < 1.0));

            let (seed, verdict) = (game.round_seed(), Verdict::of_scores(Mode::Blind, &[9, 8]));
            *game.presentation_ms() = 700.0;
            let short = Verdict::of_scores(Mode::Blind, &[9]);
            assert!(!game.record(short), "somebody is missing");
            assert!(game.record(verdict.clone()));
            assert_ne!(game.round_seed(), seed);
            assert_eq!(*game.presentation_ms(), 0.0);
            assert!(!game.record(verdict.clone()), "no song was drawn");
            assert!(!game.draw(&[8], 0.0, None) && game.record(verdict));
            assert!(game.finished());
            assert_eq!((game.mode(), game.singers()), (None, &[][..]));
            assert_eq!(game.call(&[]), None);
        }
    }

    #[test]
    fn a_broken_excerpt_leaves_the_others_of_its_medley() {
        for mut game in games(Mode::Medley) {
            for _ in 0..5 {
                assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
            }
            let songs = |game: &mut Game| game.call(&[]).unwrap().songs;
            assert_eq!(songs(&mut game), [0, 1, 2, 3, 4]);
            game.discard(Some(2));
            assert_eq!(songs(&mut game), [0, 1, 3, 4]);
            assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
            assert_eq!(songs(&mut game), [0, 1, 3, 4, 5]);
        }
    }
}
