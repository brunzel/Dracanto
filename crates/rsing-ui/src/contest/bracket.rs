//! The Tournament: whoever wins a duel goes on, up to the final.
//!
//! All duels stand in one list, in the order in which they are sung. Where the winner goes
//! follows from the place in the list, so nothing can lead into a wrong duel. The rounds to
//! come are the open duels of one stage. If somebody of them pauses, another one of them comes
//! first, but never one of a later stage.

use std::ops::{Deref, DerefMut};

use rsing_library::saved_contests::SavedEnd;
pub use rsing_library::saved_contests::{SavedDuel as Duel, Stage};

use super::points::only_winner;
use super::{Core, NotRecorded, Round, Seat, Stake, Start};
use crate::rng::Lcg;
use crate::rules::{another_mode, Mode, Verdict};

/// The rules that only a bracket has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BracketRules {
    /// The losers of the semifinals sing against each other.
    pub third_place: bool,
    /// The final is won with two songs instead of one.
    pub best_of_three: bool,
    /// Whoever loses the first duel before the semifinals sings on in a small bracket.
    pub consolation: bool,
}

impl Default for BracketRules {
    fn default() -> Self {
        Self {
            third_place: true,
            best_of_three: false,
            consolation: false,
        }
    }
}

impl BracketRules {
    /// With fewer people there is only one semifinal, and whoever loses it is third.
    pub const THIRD_PLACE_FROM: usize = 4;
    /// With fewer people at most one loses before the semifinals.
    pub const CONSOLATION_FROM: usize = 6;

    /// What is left of them with so many people.
    fn with(self, people: usize) -> Self {
        Self {
            third_place: self.third_place && people >= Self::THIRD_PLACE_FROM,
            consolation: self.consolation && people >= Self::CONSOLATION_FROM,
            ..self
        }
    }
}

/// The stages of a bracket with so many places, one after the other.
fn stages(places: usize) -> &'static [Stage] {
    const ALL: [Stage; 4] = [
        Stage::RoundOf16,
        Stage::Quarterfinal,
        Stage::Semifinal,
        Stage::Final,
    ];
    let count = places.checked_ilog2().unwrap_or(0) as usize;
    &ALL[ALL.len() - count..]
}

/// A stage, and whether it is one of the consolation round.
type Block = (Stage, bool);

const SEMIFINALS: Block = (Stage::Semifinal, false);

fn block(duel: &Duel) -> Block {
    (duel.stage, duel.consolation)
}

/// The stage of every duel, in the order in which they are sung. The first stage of the
/// consolation round comes before the semifinals, the second one behind them, and what is left
/// of it before the final.
fn course(places: usize, third_place: bool, consolation: usize) -> Vec<Block> {
    let mut beside = stages(consolation).iter().map(|&stage| (stage, true));
    let mut course = Vec::new();
    for &stage in stages(places) {
        match stage {
            Stage::Semifinal => {
                course.extend(beside.next());
                course.push((stage, false));
                course.extend(beside.next());
                course.extend(third_place.then_some((Stage::ThirdPlace, false)));
            }
            Stage::Final => {
                course.extend(beside.by_ref());
                course.push((stage, false));
            }
            _ => course.push((stage, false)),
        }
    }
    let duels = |block: Block| {
        let count = match block.0 {
            Stage::RoundOf16 => 8,
            Stage::Quarterfinal => 4,
            Stage::Semifinal => 2,
            Stage::ThirdPlace | Stage::Final => 1,
        };
        std::iter::repeat_n(block, count)
    };
    course.into_iter().flat_map(duels).collect()
}

/// A duel that nobody has come to yet.
fn blank((stage, consolation): Block) -> Duel {
    Duel {
        stage,
        consolation,
        sides: [None; 2],
        wins: [0; 2],
        winner: None,
        deserted: false,
    }
}

/// Places for two people or more, drawn at random. The empty ones are spread over the bracket,
/// one at most in each duel, so that nobody waits for a duel of two byes.
fn draw(mut people: Vec<usize>, rng: &mut Lcg) -> Vec<Option<usize>> {
    rng.shuffle(&mut people);
    let duels = people.len().next_power_of_two() / 2;
    let byes = Bracket::byes(people.len());
    let mut people = people.into_iter();
    let mut slots = Vec::with_capacity(2 * duels);
    for duel in 0..duels {
        slots.push(people.next());
        slots.push(if byes.contains(&duel) {
            None
        } else {
            people.next()
        });
    }
    slots
}

/// Whoever has lost a duel, if there were two.
fn loser(duel: &Duel) -> Option<usize> {
    let winner = duel.winner?;
    let mut sides = duel.sides.into_iter().flatten();
    sides.find(|&side| side != winner)
}

/// Single people and the duels between them.
pub struct Bracket {
    core: Core,
    /// From top to bottom, with a gap for every bye.
    slots: Vec<Option<usize>>,
    /// The same for the consolation round. Empty until it is drawn.
    consolation_slots: Vec<Option<usize>>,
    duels: Vec<Duel>,
    /// The modes that the next duels get before one comes a second time.
    bag: Vec<Mode>,
}

impl Deref for Bracket {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl DerefMut for Bracket {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

impl Bracket {
    /// Opening duels with a free place, for both the draw and its preview.
    pub(crate) fn byes(people: usize) -> Vec<usize> {
        let duels = people.next_power_of_two() / 2;
        // One in each half of the bracket, then one in each quarter: 3, 1 and 2 of four duels.
        let spread = |i: usize| duels - 1 - (i.reverse_bits() >> (usize::BITS - duels.ilog2()));
        (0..2 * duels - people).map(spread).collect()
    }

    /// None if so many people or jokers are not possible. The number of rounds follows from the
    /// bracket.
    pub fn start(mut start: Start) -> Option<Self> {
        let sides = start.sides()?;
        let jokers = start.options.jokers;
        let possible = start.kind == rsing_library::ContestKind::Tournament
            && sides.len() <= rsing_library::ContestKind::KNOCKOUT_MAX
            && start.kind.jokers()?.0.contains(&jokers)
            && start.at_once == 2
            && !start.options.groups;
        if !possible {
            return None;
        }
        start.options.bracket = start.options.bracket.with(sides.len());
        let mut core = Core::new(start, sides);
        for side in &mut core.sides {
            side.jokers = jokers;
        }
        let slots = draw((0..core.sides.len()).collect(), &mut core.rng);
        let course = course(slots.len(), core.options.bracket.third_place, 0);
        let duels = course.into_iter().map(blank).collect();
        Self::with_core(core, [slots, Vec::new()], duels, Vec::new())
    }

    /// A contest that begins or goes on, with the places of the bracket and of the consolation
    /// round. None if they and the duels do not belong together.
    pub(super) fn with_core(
        core: Core,
        [slots, consolation_slots]: [Vec<Option<usize>>; 2],
        duels: Vec<Duel>,
        bag: Vec<Mode>,
    ) -> Option<Self> {
        let third_place = core.options.bracket.third_place;
        let drawn = consolation_slots.len();
        let mut people: Vec<_> = slots.iter().copied().flatten().collect();
        people.sort_unstable();
        let fits = [4, 8, 16].contains(&slots.len())
            && people.into_iter().eq(0..core.sides.len())
            && core.rounds.iter().all(|round| {
                round.seats.len() == 2 && duel_of(round).is_some_and(|at| at < duels.len())
            })
            && [0, 2, 4, 8].contains(&drawn)
            && course(slots.len(), third_place, drawn)
                .into_iter()
                .eq(duels.iter().map(block));
        let mut bracket = Self {
            core,
            slots,
            consolation_slots,
            duels,
            bag,
        };
        fits.then(|| {
            bracket.settle();
            bracket
        })
    }

    /// The places from top to bottom, with a gap for every bye: 4, 8 or 16.
    pub fn slots(&self) -> &[Option<usize>] {
        &self.slots
    }

    /// The same for the consolation round. Empty until it is drawn.
    pub fn consolation_slots(&self) -> &[Option<usize>] {
        &self.consolation_slots
    }

    /// All duels, stage after stage as they are sung, and each stage from top to bottom.
    pub fn duels(&self) -> &[Duel] {
        &self.duels
    }

    pub(super) fn bag(&self) -> &[Mode] {
        &self.bag
    }

    /// The duel that is sung for now, by its place in the list.
    pub fn open_duel(&self) -> Option<usize> {
        duel_of(self.core.current()?)
    }

    /// The duel after it. None as long as nobody knows who sings in it.
    pub fn next_duel(&self) -> Option<usize> {
        let open = self.open_duel()?;
        let next = self.core.rounds.get(self.core.completed + 1);
        if let Some(next) = next.and_then(duel_of) {
            return Some(next);
        }
        let next = (open + 1..self.duels.len()).find(|&at| self.duels[at].open())?;
        // The consolation round comes in between as soon as it is drawn.
        let semifinal = block(&self.duels[next]) == SEMIFINALS;
        let drawn = !self.core.options.bracket.consolation || !self.consolation_slots.is_empty();
        let known = self.duels[next].sides.iter().all(Option::is_some);
        (known && (drawn || !semifinal)).then_some(next)
    }

    /// So many songs win a duel.
    pub fn songs_to_win(&self, at: usize) -> usize {
        let last = at + 1 == self.duels.len();
        1 + usize::from(last && self.core.options.bracket.best_of_three)
    }

    /// Record how round `number` has ended, once. A duel without exactly one winner is sung
    /// again at once, as a normal duel.
    pub fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        let number = self.core.record(number, verdict)?;
        let round = &self.core.rounds[number];
        if let Some(at) = duel_of(round) {
            let (won, needed) = (only_winner(&round.outcomes), self.songs_to_win(at));
            let duel = &mut self.duels[at];
            if let Some(seat) = won {
                duel.wins[seat] += 1;
                duel.winner = duel.sides[seat].filter(|_| duel.wins[seat] >= needed);
            }
            if duel.winner.is_none() {
                let mode = match won {
                    Some(_) => self.another_mode(),
                    None => Mode::Duel,
                };
                let again = self.round(at, mode);
                self.core.rounds.insert(self.core.completed, again);
            }
        }
        self.settle();
        Ok(number)
    }

    fn round(&self, at: usize, mode: Mode) -> Round {
        // Everybody is a side of their own, with the number of their place.
        let seat = |side| Seat {
            side,
            singer: Some(side),
        };
        let seats = self.duels[at].sides.into_iter().flatten().map(seat);
        let mut round = Round::new(mode, seats.collect(), 0);
        round.stake = Stake::Duel(at);
        round
    }

    fn another_mode(&mut self) -> Mode {
        let options = &self.core.options;
        let modes = options.playable_modes(self.core.conditions(2));
        let last = self.core.rounds.last().map(|round| round.mode);
        let duels = options.duel_share;
        another_mode(&modes, duels, &mut self.bag, last, &mut self.core.rng)
    }

    /// Bring everything up to date after a result, or if somebody pauses or has left: who goes
    /// on, and which duels come next.
    pub(super) fn settle(&mut self) {
        if self.core.finished() {
            return;
        }
        self.advance();
        self.draw_consolation();
        let Some(next) = self.duels.iter().position(Duel::open) else {
            return self.core.complete();
        };
        // The rounds that wait keep their songs. Those of people who have left are gone.
        let waiting = self.core.rounds.split_off(self.core.completed).into_iter();
        let open = |round: &Round| duel_of(round).is_some_and(|at| self.duels[at].open());
        self.core.rounds.extend(waiting.filter(open));
        for at in next..self.duels.len() {
            let now = block(&self.duels[at]) == block(&self.duels[next]);
            let mut planned = self.core.rounds[self.core.completed..].iter();
            let new = planned.all(|round| duel_of(round) != Some(at));
            if now && new && self.duels[at].open() {
                let mode = self.another_mode();
                self.core.rounds.push(self.round(at, mode));
            }
        }
        self.core.settle();
    }

    /// Everybody goes to the next duel, from the first one to the last. Whoever meets nobody,
    /// or somebody who has left, wins without a song.
    fn advance(&mut self) {
        for at in 0..self.duels.len() {
            if !self.duels[at].open() {
                continue;
            }
            let arrivals = [0, 1].map(|seat| self.arrival(at, seat));
            let here = |side: &usize| self.core.active(*side);
            let [first, second] = arrivals.map(|side| side.flatten().filter(here));
            let duel = &mut self.duels[at];
            duel.sides = arrivals.map(Option::flatten);
            if !arrivals.contains(&None) && (first.is_none() || second.is_none()) {
                duel.winner = first.or(second);
                duel.deserted = duel.winner.is_none();
            }
        }
    }

    /// Who comes to a duel. None as long as nobody knows, and nobody inside of it for a bye, or
    /// if both of the duel before have left.
    fn arrival(&self, at: usize, seat: usize) -> Option<Option<usize>> {
        let (stage, consolation) = block(&self.duels[at]);
        if stage == Stage::ThirdPlace {
            let duel = &self.duels[self.first_of(SEMIFINALS) + seat];
            return (!duel.open()).then(|| loser(duel));
        }
        let slots = match consolation {
            true => &self.consolation_slots,
            false => &self.slots,
        };
        let place = 2 * (at - self.first_of((stage, consolation))) + seat;
        let before = stages(slots.len()).iter().take_while(|s| **s != stage);
        let Some(&before) = before.last() else {
            return Some(slots[place]);
        };
        let duel = &self.duels[self.first_of((before, consolation)) + place];
        (!duel.open()).then_some(duel.winner)
    }

    /// The place of the first duel of a stage.
    fn first_of(&self, stage: Block) -> usize {
        let mut duels = self.duels.iter();
        duels.position(|duel| block(duel) == stage).unwrap_or(0)
    }

    /// Draw the consolation round when it is known who sings in it: after the last stage before
    /// the semifinals, or after the first one if all have sung there.
    ///
    /// Whoever has won a song is not drawn. Somebody who came to the second stage by a bye, or
    /// because the other one had left, has the first duel there.
    fn draw_consolation(&mut self) {
        let rules = self.core.options.bracket;
        if !rules.consolation || !self.consolation_slots.is_empty() {
            return;
        }
        let early = &self.duels[..self.first_of(SEMIFINALS)];
        let sung = |duel: &Duel| !duel.open() && duel.wins != [0, 0];
        let known =
            early.iter().all(|duel| !duel.open()) || early[..self.slots.len() / 2].iter().all(sung);
        if !known {
            return;
        }
        let has_won = |side: usize| {
            let mut wins = early
                .iter()
                .flat_map(|duel| duel.sides.iter().zip(duel.wins));
            wins.any(|(other, wins)| *other == Some(side) && wins > 0)
        };
        let losers = early.iter().filter_map(loser);
        let losers = losers.filter(|&side| self.core.active(side) && !has_won(side));
        let losers: Vec<_> = losers.collect();
        if losers.len() < 2 {
            return;
        }
        self.consolation_slots = draw(losers, &mut self.core.rng);
        let drawn = self.consolation_slots.len();
        let mut others = std::mem::take(&mut self.duels).into_iter();
        let duels = course(self.slots.len(), rules.third_place, drawn).into_iter();
        self.duels = duels
            .map(|at| match at {
                (_, true) => blank(at),
                (_, false) => others.next().unwrap_or(blank(at)),
            })
            .collect();
        self.advance();
    }

    /// Who has won the final. Known perhaps before its turn, because somebody has left.
    ///
    /// Somebody always wins it: whoever goes on is still here at that moment, and wins the next
    /// duel at once if the other one has left.
    pub fn winner(&self) -> Option<usize> {
        self.duels.last()?.winner
    }

    /// Who has won the consolation round, if there was one.
    pub fn consolation_winner(&self) -> Option<usize> {
        let last = self.duels.iter().rfind(|duel| duel.consolation);
        last?.winner
    }

    /// The final rank of everybody. Whoever lost in the same stage shares one, and the
    /// consolation round does not count. Empty as long as nobody has won.
    pub fn ranks(&self) -> Vec<usize> {
        if self.core.end != Some(SavedEnd::Complete) {
            return Vec::new();
        }
        let main = self.duels.iter().filter(|duel| !duel.consolation);
        let reached = |side: usize| {
            let last = main.clone().rfind(|duel| duel.sides.contains(&Some(side)));
            last.map(|duel| (duel.stage as usize, duel.winner == Some(side)))
        };
        let reached: Vec<_> = (0..self.core.sides.len()).map(reached).collect();
        let better = |own| reached.iter().filter(|other| *other > own).count();
        reached.iter().map(|own| 1 + better(own)).collect()
    }

    /// How much of the bracket is decided, for the bar above the pages.
    pub fn progress(&self) -> f32 {
        let open = self.duels.iter().filter(|duel| duel.open()).count();
        1.0 - open as f32 / self.duels.len() as f32
    }
}

fn duel_of(round: &Round) -> Option<usize> {
    match round.stake {
        Stake::Duel(at) => Some(at),
        _ => None,
    }
}

#[cfg(test)]
#[path = "bracket_tests.rs"]
mod tests;
