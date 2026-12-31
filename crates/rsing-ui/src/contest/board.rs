//! Tic Tac Toe: two teams take turns in choosing a field, and whoever wins its round gets it.
//!
//! The rounds are not planned. There is the open one and the one behind it, so that everybody
//! can see who sings next, and both get their field only when it is chosen.

use std::ops::{Deref, DerefMut, RangeInclusive};

use rsing_library::saved_contests::SavedEnd;

use super::points::only_winner;
use super::{Core, NotRecorded, Round, Seat, Stake, Start};
use crate::rules::{another_mode, Mode, Verdict};

/// So many fields in a row win, or all of a smaller board.
const ROW: usize = 4;

/// The rules that only a board has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoardRules {
    /// Fields in each direction.
    pub size: usize,
    /// A field shows its mode only after it was chosen.
    pub hidden_modes: bool,
}

impl Default for BoardRules {
    fn default() -> Self {
        Self {
            size: 3,
            hidden_modes: false,
        }
    }
}

impl BoardRules {
    pub const SIZES: RangeInclusive<usize> = 3..=5;

    pub fn fields(self) -> usize {
        self.size * self.size
    }

    /// Whether so many people of one team can hope for a turn. If not, a larger board helps.
    pub fn enough_for(self, members: usize) -> bool {
        2 * members <= self.fields()
    }

    /// Number of fields needed to win with a line.
    pub fn in_a_row(self) -> usize {
        self.size.min(ROW)
    }

    /// Every row of fields that wins: across, down, and both ways aslant.
    fn rows(self) -> Vec<Vec<usize>> {
        let (size, steps) = (self.size as i32, self.in_a_row() as i32 - 1);
        let mut rows = Vec::new();
        for from in 0..size * size {
            let (x, y) = (from % size, from / size);
            for (across, down) in [(1, 0), (0, 1), (1, 1), (-1, 1)] {
                let end = [x + across * steps, y + down * steps];
                if end.iter().all(|at| (0..size).contains(at)) {
                    let place = |step: i32| (from + step * (down * size + across)) as usize;
                    rows.push((0..=steps).map(place).collect());
                }
            }
        }
        rows
    }
}

/// A field of the board.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Field {
    /// What is sung for it. From the first round without a winner on it is a normal duel.
    pub mode: Mode,
    /// The side that has won it.
    pub owner: Option<usize>,
    /// Such a round was sung here.
    pub plain: bool,
}

/// Two teams and the fields between them.
pub struct Board {
    core: Core,
    fields: Vec<Field>,
    turn: usize,
}

impl Deref for Board {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl DerefMut for Board {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

impl Board {
    /// None if so many people, jokers or fields are not possible. Nobody needs a number of
    /// rounds.
    pub fn start(start: Start) -> Option<Self> {
        let sides = start.sides()?;
        let (rules, jokers) = (start.options.board, start.options.jokers);
        let possible = start.kind.jokers()?.0.contains(&jokers)
            && start.kind.limits().singers.contains(&start.at_once)
            && BoardRules::SIZES.contains(&rules.size);
        if !possible {
            return None;
        }
        let with = start.conditions();
        let modes = start.options.deal_modes(with, rules.fields(), start.seed).0;
        let field = |mode| Field {
            mode,
            owner: None,
            plain: false,
        };
        let mut core = Core::new(start, sides);
        for side in &mut core.sides {
            side.jokers = jokers;
        }
        // Chance decides who begins.
        let turn = core.rng.below(core.sides.len());
        Self::with_core(core, modes.into_iter().map(field).collect(), turn)
    }

    /// A contest that begins or goes on. None if this is no board for two teams.
    pub(super) fn with_core(core: Core, fields: Vec<Field>, turn: usize) -> Option<Self> {
        let rules = core.options.board;
        let fits = BoardRules::SIZES.contains(&rules.size)
            && fields.len() == rules.fields()
            && core.sides.len() == 2
            && core
                .rounds
                .iter()
                .all(|round| round.seats.iter().map(|seat| seat.side).eq(0..2));
        let mut board = Self { core, fields, turn };
        fits.then(|| {
            board.settle();
            board
        })
    }

    /// Row after row.
    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The side that chooses a field, or has chosen the one that is sung for now.
    pub fn turn(&self) -> usize {
        self.turn
    }

    /// Whether a field has to be chosen before anything else.
    pub fn chooses(&self) -> bool {
        let stake = self.core.current().map(|round| round.stake);
        stake == Some(Stake::AnyField)
    }

    /// The field that is sung for now.
    pub fn open_field(&self) -> Option<usize> {
        match self.core.current()?.stake {
            Stake::Field(at) => Some(at),
            _ => None,
        }
    }

    /// The mode of a field, as far as everybody may know it.
    pub fn shown_mode(&self, at: usize) -> Option<Mode> {
        let field = self.fields.get(at)?;
        let known = field.owner.is_some() || field.plain || self.open_field() == Some(at);
        (known || !self.core.options.board.hidden_modes).then_some(field.mode)
    }

    /// The side whose turn it is takes this field. False if it is not free, or if nobody has to
    /// choose now.
    pub fn choose_field(&mut self, at: usize) -> bool {
        let free = self.fields.get(at).filter(|field| field.owner.is_none());
        let Some(mode) = free.filter(|_| self.chooses()).map(|field| field.mode) else {
            return false;
        };
        let round = &mut self.core.rounds[self.core.completed];
        (round.mode, round.stake) = (mode, Stake::Field(at));
        // In Team Singing nobody chooses who begins.
        self.core.call_singers();
        self.core.presentation_ms = 0.0;
        self.core.changed();
        true
    }

    /// Record how round `number` has ended, once. The turn goes on also if nobody got the
    /// field.
    pub fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        let number = self.core.record(number, verdict)?;
        let round = &self.core.rounds[number];
        if let Stake::Field(at) = round.stake {
            let field = &mut self.fields[at];
            match only_winner(&round.outcomes) {
                Some(seat) => field.owner = Some(round.seats[seat].side),
                None => (field.mode, field.plain) = (Mode::Duel, true),
            }
        }
        self.turn = (self.turn + 1) % self.core.sides.len();
        if self.decided().is_some() {
            self.core.complete();
        }
        self.settle();
        Ok(number)
    }

    /// Somebody has joined or left. The game is won if the other team is gone.
    pub(super) fn people_changed(&mut self) {
        if self.core.active_sides().len() < 2 {
            return self.core.complete();
        }
        // Without a team of two no field can be sung for as a team any more.
        let with = self.core.conditions(self.core.sides.len());
        let modes = self.core.options.playable_modes(with);
        let (open, duels) = (self.open_field(), self.core.options.duel_share);
        let mut bag = Vec::new();
        for (at, field) in self.fields.iter_mut().enumerate() {
            let free = field.owner.is_none() && open != Some(at);
            if free && field.mode != Mode::Duel && !modes.contains(&field.mode) {
                field.mode = another_mode(&modes, duels, &mut bag, None, &mut self.core.rng);
            }
        }
        self.settle();
    }

    /// The open round and the one behind it are there, and it is known who sings.
    fn settle(&mut self) {
        if self.core.finished() {
            return;
        }
        while self.core.rounds.len() < self.core.completed + 2 {
            let sides = 0..self.core.sides.len();
            let seats = sides.map(|side| Seat { side, singer: None }).collect();
            let mut round = Round::new(Mode::Duel, seats, 0);
            round.stake = Stake::AnyField;
            self.core.rounds.push(round);
        }
        let open = &mut self.core.rounds[self.core.completed];
        if open.stake == Stake::AnyField && self.fields.iter().all(|f| f.owner.is_some()) {
            open.stake = Stake::Board;
        }
        self.core.settle();
    }

    /// The fields of the rows that somebody has completed. Two at once are possible, and one
    /// that is longer than it has to be.
    pub fn line(&self) -> Vec<usize> {
        let complete = |row: &Vec<usize>| {
            let owner = self.fields[row[0]].owner;
            owner.is_some() && row.iter().all(|&at| self.fields[at].owner == owner)
        };
        let rows = self.core.options.board.rows().into_iter();
        let mut line: Vec<_> = rows.filter(complete).flatten().collect();
        line.sort_unstable();
        line.dedup();
        line
    }

    /// Which teams could end the game by winning this field? The last
    /// free field can also decide the game by a majority without a line.
    pub(crate) fn wins_on(&self, at: usize) -> [bool; 2] {
        if self.finished() || self.fields.get(at).is_none_or(|f| f.owner.is_some()) {
            return [false; 2];
        }
        let last = self.fields.iter().filter(|f| f.owner.is_none()).count() == 1;
        let rows = self.options.board.rows();
        [0, 1].map(|side| {
            let completes = |row: &Vec<usize>| {
                row.contains(&at)
                    && row
                        .iter()
                        .all(|&i| i == at || self.fields[i].owner == Some(side))
            };
            rows.iter().any(completes) || (last && self.taken(side) + 1 > self.taken(1 - side))
        })
    }

    /// How many fields a side has.
    pub fn taken(&self, side: usize) -> usize {
        let taken = self.fields.iter().filter(|field| field.owner == Some(side));
        taken.count()
    }

    /// The side that has won by its fields, or on a full board by the duel about all of it.
    fn decided(&self) -> Option<usize> {
        if let Some(&at) = self.line().first() {
            return self.fields[at].owner;
        }
        if self.fields.iter().any(|field| field.owner.is_none()) {
            return None;
        }
        match self.taken(0).cmp(&self.taken(1)) {
            std::cmp::Ordering::Less => Some(1),
            std::cmp::Ordering::Greater => Some(0),
            std::cmp::Ordering::Equal => {
                let last = self.core.rounds.get(self.core.completed.checked_sub(1)?)?;
                let seat = only_winner(&last.outcomes).filter(|_| last.stake == Stake::Board)?;
                Some(last.seats[seat].side)
            }
        }
    }

    /// The side that has won. None before the end, or if somebody has ended it early.
    pub fn winner(&self) -> Option<usize> {
        let ended = self.core.end == Some(SavedEnd::Complete);
        let left = || self.core.active_sides().first().copied();
        self.decided().or_else(left).filter(|_| ended)
    }

    /// The rank of both sides. Empty as long as nobody has won.
    pub fn ranks(&self) -> Vec<usize> {
        let sides = 0..self.core.sides.len();
        let rank = |winner| sides.map(|side| 1 + usize::from(side != winner)).collect();
        self.winner().map_or(Vec::new(), rank)
    }

    /// How much of the board is taken, for the bar above the pages.
    pub fn progress(&self) -> f32 {
        let taken = self.fields.iter().filter(|field| field.owner.is_some());
        taken.count() as f32 / self.fields.len() as f32
    }
}

#[cfg(test)]
#[path = "board_tests.rs"]
mod tests;
