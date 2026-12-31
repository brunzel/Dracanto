//! The contest that is running, whichever kind it is.
//!
//! What all kinds have in common is asked here, so that the rest of the game does not need to
//! know them. Only the pages of a kind ask the kind itself.

use rsing_library::stats::Person;
use rsing_library::{ContestKind, SongIndexEntry};

use super::{Board, Bracket, Core, Groups, NotRecorded, Options, Stake};
use crate::challenge::Challenge;
use crate::party::Party;
use crate::rules::{Conditions, Entrant, Mode, Verdict};

pub enum Game {
    /// Everybody against everybody, single people or the teams of a League.
    Challenge(Challenge),
    Teams(Party),
    TicTacToe(Board),
    Tournament(Bracket),
    Groups(Groups),
}

/// All that a contest needs to begin.
#[derive(Clone, Debug)]
pub struct Start {
    pub kind: ContestKind,
    /// Everybody has another name: phones are given to names.
    pub people: Vec<Person>,
    /// The members of every team, as places in `people`. Empty if everybody sings alone.
    pub teams: Vec<Vec<usize>>,
    /// Singers in each round. In Teams all teams sing in every round.
    pub at_once: usize,
    /// Only a Challenge and Teams have a number of rounds.
    pub rounds: usize,
    pub options: Options,
    /// Songs of the source that have a section for a medley.
    pub medley_songs: usize,
    pub seed: u64,
}

impl Start {
    /// The members of every side. None if the kind does not allow so many people or teams, or
    /// if somebody is in no team or in several.
    pub(crate) fn sides(&self) -> Option<Vec<Vec<usize>>> {
        let limits = self.kind.limits();
        let everybody = 0..self.people.len();
        let sides: Vec<_> = match limits.teams {
            Some(_) => self.teams.clone(),
            None => everybody.clone().map(|place| vec![place]).collect(),
        };
        let mut members = sides.concat();
        members.sort_unstable();
        let fits = limits.people.contains(&everybody.len())
            && limits
                .teams
                .is_none_or(|teams| teams.contains(&sides.len()))
            && sides
                .iter()
                .all(|side| limits.members.contains(&side.len()))
            && members.into_iter().eq(everybody);
        fits.then_some(sides)
    }

    /// What decides which modes can be played.
    pub fn conditions(&self) -> Conditions {
        Conditions {
            singers: self.at_once,
            team_size: self.teams.iter().map(Vec::len).max().unwrap_or(1),
            jokers: super::jokers_for_modes(self.kind, &self.options, self.rounds),
            medley_songs: self.medley_songs,
            table: super::has_table(self.kind),
        }
    }

    /// The modes of all rounds, and those that added rounds get first.
    pub(crate) fn deal_modes(&self) -> (Vec<Mode>, Vec<Mode>) {
        self.options
            .deal_modes(self.conditions(), self.rounds, self.seed)
    }
}

/// Who sings what in the round that begins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    /// The number of the round, for its result.
    pub round: usize,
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

impl From<Board> for Game {
    fn from(board: Board) -> Self {
        Self::TicTacToe(board)
    }
}

impl From<Bracket> for Game {
    fn from(bracket: Bracket) -> Self {
        Self::Tournament(bracket)
    }
}

impl From<Groups> for Game {
    fn from(groups: Groups) -> Self {
        Self::Groups(groups)
    }
}

impl Game {
    /// None if the kind does not allow these numbers.
    pub fn start(start: Start) -> Option<Self> {
        match start.kind {
            ContestKind::Single | ContestKind::League => Challenge::start(start).map(Self::from),
            ContestKind::Teams => Party::start(start).map(Self::from),
            ContestKind::TicTacToe => Board::start(start).map(Self::from),
            ContestKind::Tournament if start.options.groups => Groups::start(start).map(Self::from),
            ContestKind::Tournament => Bracket::start(start).map(Self::from),
        }
    }

    /// What all kinds have: people, sides, rounds and standings.
    pub fn core(&self) -> &Core {
        match self {
            Self::Challenge(challenge) => challenge,
            Self::Teams(party) => party,
            Self::TicTacToe(board) => board,
            Self::Tournament(bracket) => bracket,
            Self::Groups(groups) => groups,
        }
    }

    pub fn core_mut(&mut self) -> &mut Core {
        match self {
            Self::Challenge(challenge) => challenge,
            Self::Teams(party) => party,
            Self::TicTacToe(board) => board,
            Self::Tournament(bracket) => bracket,
            Self::Groups(groups) => groups,
        }
    }

    pub fn kind(&self) -> ContestKind {
        self.core().kind()
    }

    pub fn options(&self) -> &Options {
        &self.core().options
    }

    /// The names of everybody who takes part, by their place.
    pub fn names(&self) -> Vec<String> {
        self.core().names()
    }

    /// The places of those who sing the round that comes next, one for each microphone, as far
    /// as they are known.
    pub fn singers(&self) -> Vec<usize> {
        let round = self.core().current();
        round.map(super::Round::singers).unwrap_or_default()
    }

    /// The places of those who sing after them, as far as they are known.
    pub fn next_singers(&self) -> Vec<usize> {
        if let Self::Tournament(bracket) = self {
            // It can be one of the next stage, for which there is no round yet.
            let duel = bracket.next_duel().map(|at| &bracket.duels()[at]);
            return duel.map_or(Vec::new(), |duel| {
                duel.sides.into_iter().flatten().collect()
            });
        }
        let core = self.core();
        let round = core.current().and(core.rounds.get(core.completed + 1));
        round.map(super::Round::singers).unwrap_or_default()
    }

    /// The mode of the round that is sung or comes next. None if somebody has to choose a field
    /// first.
    pub fn mode(&self) -> Option<Mode> {
        let round = self.core().current();
        let round = round.filter(|round| round.stake != Stake::AnyField);
        round.map(|round| round.mode)
    }

    pub fn finished(&self) -> bool {
        self.core().finished()
    }

    /// The rank of every side, from 1 on. On a board and in a bracket nobody has one before
    /// somebody has won.
    pub fn ranks(&self) -> Vec<usize> {
        match self {
            Self::Challenge(_) | Self::Teams(_) => self.core().ranks(),
            Self::TicTacToe(board) => board.ranks(),
            Self::Tournament(bracket) => bracket.ranks(),
            Self::Groups(groups) => groups.ranks(),
        }
    }

    /// The sides that lead; at the end they have won. The crown of the table, the statistics
    /// and Canti ask here. Empty if nobody has won.
    pub fn leaders(&self) -> Vec<usize> {
        match self {
            Self::Challenge(_) | Self::Teams(_) => self.core().leaders(),
            Self::TicTacToe(_) | Self::Tournament(_) | Self::Groups(_) => {
                let ranks = self.ranks().into_iter().enumerate();
                let first = ranks.filter(|(_, rank)| *rank == 1);
                first.map(|(side, _)| side).collect()
            }
        }
    }

    /// How far it has got, from 0 to 1.
    pub fn progress(&self) -> f32 {
        match self {
            Self::Challenge(_) | Self::Teams(_) => self.core().progress(),
            Self::TicTacToe(board) => board.progress(),
            Self::Tournament(bracket) => bracket.progress(),
            Self::Groups(groups) => groups.progress(),
        }
    }

    /// What the rules know of the singers before their round.
    pub fn entrants(&self) -> Vec<Entrant> {
        self.core().entrants()
    }

    /// Chance inside of the round that is sung next.
    pub fn round_seed(&self) -> u64 {
        self.core().round_seed()
    }

    /// The latest results of everybody. An answer for other people changes nothing.
    pub fn set_averages(&mut self, averages: Vec<Option<f64>>) {
        let people = &mut self.core_mut().people;
        if people.len() == averages.len() {
            for (member, average) in people.iter_mut().zip(averages) {
                member.average = average;
            }
        }
    }

    /// The songs of the next draw.
    pub fn pool(&self, library: &[SongIndexEntry]) -> Vec<usize> {
        self.core().pool(library)
    }

    /// Draw a song, or another one for a joker of `side`. True if somebody was allowed to ask
    /// for one and there was none.
    pub fn draw(&mut self, pool: &[usize], random: f64, side: Option<usize>) -> bool {
        self.core().may_draw(side)
            && !match self {
                Self::Challenge(challenge) => challenge.draw_song(pool, random),
                Self::Teams(party) => party.draw_song(pool, random, side),
                Self::TicTacToe(_) | Self::Tournament(_) | Self::Groups(_) => {
                    self.core_mut().draw(pool, random, side)
                }
            }
    }

    /// Take back a song that cannot be played. The next draw is free.
    pub fn discard(&mut self, song: Option<usize>) {
        match self {
            Self::Challenge(challenge) => challenge.discard_song(song),
            Self::Teams(party) => party.discard_song(song),
            Self::TicTacToe(_) | Self::Tournament(_) | Self::Groups(_) => {
                self.core_mut().discard(song)
            }
        }
    }

    /// Everything that the round needs to start, with the surprises of a medley. None if a
    /// singer is not known or not here.
    pub fn call(&mut self, library: &[SongIndexEntry]) -> Option<Call> {
        let mode = self.mode().filter(|_| self.core().can_start())?;
        let pool = match mode.medley() {
            Some(_) => self.pool(library),
            None => Vec::new(),
        };
        let singers = self.singers().into_iter();
        let names = singers.map(|place| self.core().name(place).to_string());
        Some(Call {
            round: self.core().completed,
            names: names.collect(),
            songs: self.core_mut().round_songs(&pool),
            mode,
        })
    }

    /// Record how the round that was called has ended. Returns its number.
    pub fn record(&mut self, round: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        match self {
            Self::Challenge(challenge) => challenge.record(round, verdict),
            Self::Teams(party) => party.record(round, verdict),
            Self::TicTacToe(board) => board.record(round, verdict),
            Self::Tournament(bracket) => bracket.record(round, verdict),
            Self::Groups(groups) => groups.record(round, verdict),
        }
    }

    /// How long the page has been open, for what moves on it.
    pub fn presentation_ms(&mut self) -> &mut f64 {
        &mut self.core_mut().presentation_ms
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
            assert_eq!((call.round, call.mode), (0, Mode::Blind));
            assert_eq!(call.songs, [4]);
            let sung = game.singers().into_iter().map(|i| format!("Player {i}"));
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
            assert_eq!(game.record(0, short), Err(NotRecorded::Singers));
            assert_eq!(game.record(1, verdict.clone()), Err(NotRecorded::Round));
            assert_eq!(game.record(0, verdict.clone()), Ok(0));
            assert_ne!(game.round_seed(), seed);
            assert_eq!(*game.presentation_ms(), 0.0);
            assert_eq!(game.record(0, verdict.clone()), Err(NotRecorded::Round));
            assert_eq!(game.record(1, verdict.clone()), Err(NotRecorded::Songs));
            assert!(!game.draw(&[8], 0.0, None));
            assert_eq!(game.record(1, verdict.clone()), Ok(1));
            assert_eq!(game.record(2, verdict), Err(NotRecorded::Over));
            assert!(game.finished());
            assert_eq!((game.mode(), game.singers()), (None, vec![]));
            assert_eq!(game.call(&[]), None);
        }
    }

    #[test]
    fn a_broken_excerpt_leaves_the_others_of_its_medley() {
        for mut game in games(Mode::Medley) {
            for _ in 0..5 {
                assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
            }
            assert_eq!(game.call(&[]).unwrap().songs, [0, 1, 2, 3, 4]);
            game.discard(Some(2));
            assert_eq!(game.core().rounds[0].songs.drawn, [0, 1, 3, 4]);
            assert_eq!(game.call(&[]), None, "one song is missing");
            assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
            assert_eq!(game.call(&[]).unwrap().songs, [0, 1, 3, 4, 5]);
        }
    }
}
