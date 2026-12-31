//! Who of a team sings: chance or the team decides, and everybody has the same share.

use std::ops::RangeInclusive;

use rsing_library::ContestKind;

use super::core::Core;
use crate::rules::Mode;

/// Somebody who could sing for a team, as the list of the round page shows them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// Place in [`Core::people`].
    pub place: usize,
    /// How often this person has sung.
    pub sung: usize,
    /// How often it will be, "4" or "3–4". None if nobody knows how many rounds there will be.
    pub goal: Option<RangeInclusive<usize>>,
    pub here: bool,
    /// The others of the team have to sing first.
    pub locked: bool,
}

impl Candidate {
    pub fn may_sing(&self) -> bool {
        self.here && !self.locked
    }
}

/// So many songs for everybody, if `songs` more are shared out to people who have sung so
/// often already. Whoever has sung least comes first, and in the end the numbers differ by one
/// at most, as far as they still can.
fn shares(sung: &[usize], songs: usize) -> Vec<RangeInclusive<usize>> {
    let needed = |level: usize| -> usize { sung.iter().map(|s| level.saturating_sub(*s)).sum() };
    // The number that everybody reaches. One more level would need too many songs.
    let mut level = sung.iter().min().copied().unwrap_or(0);
    while !sung.is_empty() && needed(level + 1) <= songs {
        level += 1;
    }
    let more = songs > needed(level);
    let share = |&own: &usize| match own > level {
        true => own..=own,
        false => level..=level + usize::from(more),
    };
    sung.iter().map(share).collect()
}

impl Core {
    /// The members of a side who still take part, with their shares.
    pub fn candidates(&self, side: usize) -> Vec<Candidate> {
        let count = |place: usize| self.people[place].sung + self.people[place].head_start;
        let present = self.present(side);
        let sung: Vec<_> = present.iter().map(|&place| count(place)).collect();
        // On a board nobody knows how many rounds there will be.
        let open_end = self.kind == ContestKind::TicTacToe;
        let songs = if open_end {
            1
        } else {
            self.songs_to_come(side)
        };
        let shares = shares(&sung, songs);
        let members = self.sides[side].members.iter().copied();
        members
            .filter(|&place| self.people[place].takes_part())
            .map(|place| {
                let share = present.iter().position(|&other| other == place);
                let share = share.map(|at| shares[at].clone());
                let head_start = self.people[place].head_start;
                let goal = share.clone().filter(|_| !open_end);
                Candidate {
                    place,
                    sung: self.people[place].sung,
                    goal: goal.map(|goal| goal.start() - head_start..=goal.end() - head_start),
                    here: self.people[place].here(),
                    locked: share.is_some_and(|share| count(place) >= *share.end()),
                }
            })
            .collect()
    }

    /// Rounds from the open one on in which one member of the side sings.
    fn songs_to_come(&self, side: usize) -> usize {
        let rounds = self.rounds.iter().skip(self.completed);
        let one = rounds.filter(|round| round.mode != Mode::TeamSinging);
        one.filter(|round| round.seat_of(side).is_some()).count()
    }

    /// The seats of the open round in the order in which the teams choose: another one begins
    /// in each round.
    fn choosing_order(&self) -> Vec<usize> {
        let seats = self.current().map_or(0, |round| round.seats.len());
        (0..seats).map(|i| (self.completed + i) % seats).collect()
    }

    /// The seat whose team chooses its singer now. None if the song is not drawn yet, or if
    /// all singers are known.
    pub fn chooser(&self) -> Option<usize> {
        let round = self.current().filter(|round| round.ready())?;
        // A paused team with nobody here cannot choose a singer. Keep
        // People accessible on the round page until it has someone again.
        if !self.waits_for().is_empty() {
            return None;
        }
        let mut seats = self.choosing_order().into_iter();
        seats.find(|&seat| round.seats[seat].singer.is_none())
    }

    /// The team whose turn it is takes this person. False if nobody chooses now or the person
    /// cannot sing.
    pub fn choose(&mut self, place: usize) -> bool {
        let seat = self.chooser();
        let Some((seat, round)) = seat.zip(self.rounds.get(self.completed)) else {
            return false;
        };
        let candidates = self.candidates(round.seats[seat].side);
        let suits = |other: &Candidate| other.place == place && other.may_sing();
        if !candidates.iter().any(suits) {
            return false;
        }
        self.rounds[self.completed].seats[seat].singer = Some(place);
        self.changed();
        true
    }

    /// The last choice that Back can undo. Use this for the hint as well as the action.
    pub fn previous_choice(&self) -> Option<usize> {
        let round = self.current().filter(|_| self.options.choose_singers)?;
        let several = |seat: &usize| {
            let seat = round.seats[*seat];
            let candidates = self.candidates(seat.side).into_iter();
            let possible = candidates.filter(Candidate::may_sing).count();
            seat.singer.is_some() && possible > 1 && round.mode != Mode::TeamSinging
        };
        self.choosing_order().into_iter().rev().find(several)
    }

    /// Back to the last team that has chosen: it chooses again. False if there is none.
    pub fn choose_again(&mut self) -> bool {
        let Some(seat) = self.previous_choice() else {
            return false;
        };
        self.rounds[self.completed].seats[seat].singer = None;
        self.changed();
        true
    }

    /// Fill the seats of the open round, and of the one behind it, so that everybody knows who
    /// comes next. Keep an announced singer if still eligible. Choosing a field for
    /// Team Singing or a teammate returning from a pause can change who is due.
    pub(super) fn call_singers(&mut self) {
        if self.kind.limits().teams.is_none() {
            return;
        }
        let next = self.completed + 1;
        for number in self.completed..self.rounds.len() {
            for seat in 0..self.rounds[number].seats.len() {
                let side = self.rounds[number].seats[seat].side;
                let singer = self.rounds[number].seats[seat].singer;
                self.rounds[number].seats[seat].singer = if number <= next {
                    self.call(number, side, singer)
                } else {
                    None
                };
            }
        }
    }

    /// Who sings for a side in a round, if nobody chooses. The team does it itself where the
    /// options say so, unless there is no choice.
    fn call(&mut self, number: usize, side: usize, announced: Option<usize>) -> Option<usize> {
        let present = self.present(side);
        let announced = announced.filter(|place| present.contains(place));
        // Once the first song has been offered the singers stay, even if a
        // broken file had to be discarded and the round is awaiting a redraw.
        if !self.rounds[number].songs.offered.is_empty() && announced.is_some() {
            return announced;
        }
        let everybody = self.rounds[number].mode == Mode::TeamSinging;
        if self.options.choose_singers && !everybody {
            let possible = if number == self.completed {
                let candidates = self.candidates(side).into_iter();
                let possible = candidates.filter(Candidate::may_sing);
                possible.map(|candidate| candidate.place).collect()
            } else {
                present
            };
            return match possible[..] {
                [only] => Some(only),
                _ => announced.filter(|place| possible.contains(place)),
            };
        }
        // Whoever has sung least sings, with the rounds that are called already.
        let called = |place: usize| {
            let rounds = self.rounds[self.completed..number].iter();
            let counting = rounds.filter(|round| round.mode != Mode::TeamSinging);
            let calls = counting.filter(|round| round.singers().contains(&place));
            self.people[place].sung + self.people[place].head_start + calls.count()
        };
        let least = present.iter().map(|&place| called(place)).min()?;
        let next = present.iter().copied().filter(|&p| called(p) == least);
        let next: Vec<_> = next.collect();
        Some(
            announced
                .filter(|p| next.contains(p))
                .unwrap_or_else(|| next[self.rng.below(next.len())]),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn songs_are_shared_among_those_who_have_sung_least() {
        for (sung, songs, expected) in [
            (&[0, 0, 0][..], 12, vec![4..=4; 3]),
            (&[0, 0, 0], 4, vec![1..=2; 3]),
            (&[2, 0, 0], 2, vec![2..=2, 1..=1, 1..=1]),
            (&[2, 1, 0], 1, vec![2..=2, 1..=1, 1..=1]),
            (&[1, 1, 0], 2, vec![1..=2; 3]),
            (&[5, 0], 0, vec![5..=5, 0..=0]),
            (&[3], 4, vec![7..=7]),
            (&[], 3, vec![]),
        ] {
            assert_eq!(shares(sung, songs), expected, "{sung:?} and {songs}");
        }
    }

    /// Whoever may sing is chosen without any plan, and still the numbers come out right.
    #[test]
    fn no_choice_leads_into_a_dead_end() {
        let mut rng = crate::rules::seeded(2);
        for _ in 0..500 {
            let mut sung: Vec<_> = (0..1 + rng.below(6)).map(|_| rng.below(3)).collect();
            let songs = rng.below(20);
            let goals = shares(&sung, songs);
            for left in (1..=songs).rev() {
                let shares = shares(&sung, left);
                let open = (0..sung.len()).filter(|&i| sung[i] < *shares[i].end());
                let open: Vec<_> = open.collect();
                assert!(!open.is_empty(), "{sung:?} with {left} songs");
                sung[open[rng.below(open.len())]] += 1;
            }
            let reached = sung.iter().zip(&goals);
            assert!(reached.clone().all(|(sung, goal)| goal.contains(sung)));
        }
    }
}
