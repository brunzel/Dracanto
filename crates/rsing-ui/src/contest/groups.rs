//! A tournament with a new draw for every phase. Each group sings one song.
//! Only a tie across the qualifying line needs another song, sung by those tied.

use std::cmp::Reverse;
use std::ops::{Deref, DerefMut};

use rsing_library::saved_contests::SavedEnd;
pub use rsing_library::saved_contests::SavedGroup as Group;
use rsing_library::ContestKind;

use super::{Core, NotRecorded, Round, Seat, Stake, Start};
use crate::rules::{another_mode, Mode, Verdict};

pub struct Groups {
    core: Core,
    at_once: usize,
    /// Appended phase by phase, so the stake of a past song never changes.
    groups: Vec<Group>,
    bag: Vec<Mode>,
}

impl Deref for Groups {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl DerefMut for Groups {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

fn group_of(round: &Round) -> Option<usize> {
    match round.stake {
        Stake::Group(at) => Some(at),
        _ => None,
    }
}

fn song(at: usize, sides: &[usize], mode: Mode) -> Round {
    let seats = sides.iter().map(|&side| Seat {
        side,
        singer: Some(side),
    });
    let mut round = Round::new(mode, seats.collect(), 0);
    round.stake = Stake::Group(at);
    round
}

impl Groups {
    pub fn start(mut start: Start) -> Option<Self> {
        let sides = start.sides()?;
        let at_once = start.at_once;
        if start.kind != ContestKind::Tournament
            || !start.kind.limits().singers.contains(&at_once)
            || !start.kind.jokers()?.0.contains(&start.options.jokers)
        {
            return None;
        }
        start.options.groups = true;
        let mut core = Core::new(start, sides);
        for side in &mut core.sides {
            side.jokers = core.options.jokers;
        }
        let mut tournament = Self {
            core,
            at_once,
            groups: Vec::new(),
            bag: Vec::new(),
        };
        tournament.draw_phase((0..tournament.sides.len()).collect());
        Some(tournament)
    }

    pub fn at_once(&self) -> usize {
        self.at_once
    }

    /// Keep the exact pending order, tie, songs and random stream. In
    /// particular, loading must never be another draw of a phase.
    pub(super) fn with_core(
        core: Core,
        at_once: usize,
        groups: Vec<Group>,
        bag: Vec<Mode>,
    ) -> Option<Self> {
        let tournament = Self {
            core,
            at_once,
            groups,
            bag,
        };
        tournament.valid().then_some(tournament)
    }

    fn valid(&self) -> bool {
        let limits = ContestKind::Tournament.limits();
        let people = self.people.len();
        let single = self.sides.iter().enumerate().all(|(i, s)| s.members == [i]);
        if !limits.people.contains(&people)
            || !limits.singers.contains(&self.at_once)
            || self.sides.len() != people
            || !single
            || self.groups.is_empty()
        {
            return false;
        }
        // A draw partitions the previous qualifiers. Only a singer who has
        // left permanently can be missing from the following phase.
        let mut through: Vec<_> = (0..people).collect();
        let mut finale = false;
        let phases = self.groups.chunk_by(|a, b| a.phase == b.phase);
        for (i, phase) in phases.enumerate() {
            let count = phase.iter().map(|g| g.sides.len()).sum::<usize>();
            let sizes = Self::sizes(count, self.at_once);
            if finale || sizes.len() != phase.len() || count > through.len() {
                return false;
            }
            finale = sizes.len() == 1;
            for (j, (group, size)) in phase.iter().zip(sizes).enumerate() {
                let quota = if finale { 1 } else { Self::quota(size) };
                let mut available = group.sides.clone();
                let mut places = group.qualified.iter().chain(&group.tiebreak);
                if group.phase != i + 1
                    || group.number != j + 1
                    || group.finale != finale
                    || group.sides.len() != size
                    || !(1..=quota).contains(&group.quota)
                    || group.qualified.len() > group.quota
                    || group.done && !group.tiebreak.is_empty()
                    || group.done != (group.qualified.len() == group.quota)
                    || !group.done && group.tiebreak.is_empty() && !group.qualified.is_empty()
                    || !group.sides.iter().all(|s| take(&mut through, s))
                    || !places.all(|s| take(&mut available, s))
                {
                    return false;
                }
            }
            if through.iter().any(|&s| i == 0 || self.active(s)) {
                return false;
            }
            through = phase
                .iter()
                .flat_map(|g| g.qualified.iter().copied())
                .collect();
        }

        // Exactly one pending song per open group of the last phase.
        let last = self.groups.last().unwrap();
        let mut pending = vec![false; self.groups.len()];
        for (number, round) in self.rounds.iter().enumerate() {
            let Some(at) = group_of(round).filter(|&at| at < self.groups.len()) else {
                return false;
            };
            let group = &self.groups[at];
            let mut sides = group.sides.clone();
            if round.seats.len() < 2
                || !round
                    .seats
                    .iter()
                    .all(|seat| seat.singer == Some(seat.side) && take(&mut sides, &seat.side))
            {
                return false;
            }
            if number >= self.completed {
                let expected = if group.tiebreak.is_empty() {
                    &group.sides
                } else {
                    &group.tiebreak
                };
                let active = expected.iter().copied().filter(|&s| self.active(s));
                if pending[at]
                    || group.phase != last.phase
                    || round.seats.len() + group.qualified.len() <= group.quota
                    || !active.eq(round.sides())
                {
                    return false;
                }
                pending[at] = true;
            }
        }
        let consistent = self
            .groups
            .iter()
            .zip(pending)
            .all(|(g, pending)| g.done != pending);
        consistent
            && match self.end {
                Some(SavedEnd::Complete) => {
                    self.completed == self.rounds.len() && self.winner().is_some()
                }
                _ => self.completed < self.rounds.len(),
            }
    }

    pub fn groups(&self) -> &[Group] {
        &self.groups
    }

    pub(super) fn bag(&self) -> &[Mode] {
        &self.bag
    }

    pub fn open_group(&self) -> Option<usize> {
        group_of(self.current()?)
    }

    /// As few groups as possible, with at most one person more in the larger
    /// ones. Only two microphones and an odd number of people need a bye.
    pub fn sizes(people: usize, at_once: usize) -> Vec<usize> {
        if people == 0 || at_once < 2 {
            return Vec::new();
        }
        let count = people.div_ceil(at_once);
        (0..count)
            .map(|i| people / count + usize::from(i < people % count))
            .collect()
    }

    /// Places in the next phase. The final always has a single winner.
    pub fn quota(size: usize) -> usize {
        1 + usize::from(size >= 4)
    }

    /// Reserve the last place for a bye. Draw it among those with the
    /// fewest previous byes, then shuffle the remaining singers independently.
    fn draw_bye(&mut self, sides: &mut [usize]) {
        let mut byes = vec![0; self.sides.len()];
        for group in &self.groups {
            if let [only] = group.sides.as_slice() {
                byes[*only] += 1;
            }
        }
        let fewest = sides.iter().map(|&side| byes[side]).min().unwrap();
        let candidates: Vec<_> = (0..sides.len())
            .filter(|&i| byes[sides[i]] == fewest)
            .collect();
        let chosen = candidates[self.core.rng.below(candidates.len())];
        sides.swap(chosen, sides.len() - 1);
    }

    fn draw_phase(&mut self, mut sides: Vec<usize>) {
        let phase = self.groups.last().map_or(1, |group| group.phase + 1);
        let finale = sides.len() <= self.at_once;
        let sizes = Self::sizes(sides.len(), self.at_once);
        let mut singing = sides.len();
        if !finale && sizes.last() == Some(&1) {
            self.draw_bye(&mut sides);
            singing -= 1;
        }
        self.core.rng.shuffle(&mut sides[..singing]);
        let mut draw = sides.into_iter();
        for (i, size) in sizes.into_iter().enumerate() {
            let sides: Vec<_> = draw.by_ref().take(size).collect();
            let bye = size == 1;
            if !bye {
                let modes = self.options.playable_modes(self.conditions(size));
                let share = self.options.duel_share;
                let last = self.rounds.last().map(|round| round.mode);
                let mode = another_mode(&modes, share, &mut self.bag, last, &mut self.core.rng);
                self.core.rounds.push(song(self.groups.len(), &sides, mode));
            }
            self.groups.push(Group {
                phase,
                number: i + 1,
                quota: if finale { 1 } else { Self::quota(size) },
                qualified: if bye { sides.clone() } else { Vec::new() },
                sides,
                tiebreak: Vec::new(),
                finale,
                done: bye,
            });
        }
    }

    /// The same points as a knockout duel, including the selected mode and
    /// its rule for nobody winning. A tied pair can qualify together.
    pub fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        if number == self.completed && !self.core.waits_for().is_empty() {
            return Err(NotRecorded::Singers);
        }
        let number = self.core.record(number, verdict)?;
        let round = &self.core.rounds[number];
        let at = group_of(round).expect("a group round");
        let group = &mut self.groups[at];
        let places = group.quota - group.qualified.len();
        let mut points: Vec<_> = round
            .outcomes
            .iter()
            .map(|outcome| outcome.points)
            .collect();
        points.sort_unstable_by_key(|points| Reverse(*points));
        let cutoff = points[places - 1];
        let tied = points[places] == cutoff;
        group.tiebreak.clear();
        for (seat, result) in round.seats.iter().zip(&round.outcomes) {
            if result.points > cutoff || (!tied && result.points == cutoff) {
                group.qualified.push(seat.side);
            } else if result.points == cutoff {
                group.tiebreak.push(seat.side);
            }
        }
        group.done = !tied;
        if tied {
            let again = song(at, &group.tiebreak, Mode::Duel);
            self.core.rounds.insert(self.core.completed, again);
        }
        self.settle();
        Ok(number)
    }

    /// A pause keeps the group and its song. A permanent departure can give
    /// the remaining singers a bye. Already decided places are never replayed.
    pub(super) fn settle(&mut self) {
        if self.finished() {
            return;
        }
        let pending = self.core.rounds.split_off(self.core.completed);
        for mut round in pending {
            let at = group_of(&round).expect("a group round");
            let group = &mut self.groups[at];
            round.seats.retain(|seat| self.core.active(seat.side));
            if !group.tiebreak.is_empty() {
                group.tiebreak = round.sides();
            } else if !group.finale {
                group.quota = Self::quota(round.seats.len());
            }
            if round.seats.len() + group.qualified.len() <= group.quota {
                group.qualified.extend(round.sides());
                group.tiebreak.clear();
                group.done = true;
            } else {
                self.core.rounds.push(round);
            }
        }
        if self.completed == self.rounds.len() {
            let last = self.groups.last().expect("a group draw");
            if !last.finale {
                let phase = self.groups.iter().filter(|group| group.phase == last.phase);
                let through = phase.flat_map(|g| g.qualified.iter().copied());
                let present = through.filter(|&side| self.core.active(side));
                self.draw_phase(present.collect());
            }
            if self.completed == self.rounds.len() {
                self.core.complete();
                return;
            }
        }
        self.core.settle();
    }

    pub fn winner(&self) -> Option<usize> {
        let finale = self
            .groups
            .last()
            .filter(|group| group.finale && group.done)?;
        finale.qualified.first().copied()
    }

    /// Those eliminated in the same phase share a place. Finalists can be
    /// compared directly, first by the final song and then any tiebreaks.
    pub fn ranks(&self) -> Vec<usize> {
        let Some(winner) = self.winner() else {
            return Vec::new();
        };
        let final_at = self.groups.len() - 1;
        let reached = |side| {
            let phase = self.groups.iter().rfind(|g| g.sides.contains(&side));
            let score = |round: &Round| {
                let seat = round.seat_of(side)?;
                Some(round.outcomes[seat].points)
            };
            let finale = self.rounds.iter().filter(|r| group_of(r) == Some(final_at));
            let points: Vec<_> = finale.filter_map(score).collect();
            (side == winner, phase.map(|g| g.phase), points)
        };
        let results: Vec<_> = (0..self.sides.len()).map(reached).collect();
        results
            .iter()
            .map(|own| 1 + results.iter().filter(|other| *other > own).count())
            .collect()
    }

    /// Every elimination counts once, regardless of ties and byes.
    pub fn progress(&self) -> f32 {
        let phase = self.groups.last().expect("a group draw").phase;
        let mut left = self.rounds[self.completed..]
            .iter()
            .map(|r| r.seats.len())
            .sum::<usize>();
        let current = self.groups.iter().filter(|g| g.phase == phase);
        left += current
            .flat_map(|g| &g.qualified)
            .filter(|&&s| self.active(s))
            .count();
        1.0 - left.saturating_sub(1) as f32 / (self.sides.len() - 1) as f32
    }
}

/// Remove a place once, rejecting duplicates and people outside the draw.
fn take(sides: &mut Vec<usize>, side: &usize) -> bool {
    let Some(at) = sides.iter().position(|s| s == side) else {
        return false;
    };
    sides.swap_remove(at);
    true
}

#[cfg(test)]
#[path = "groups_tests.rs"]
mod tests;
