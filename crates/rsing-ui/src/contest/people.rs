//! People come and go while a contest is running.
//!
//! The points, the jokers, the counters and the rounds to come belong to a place, and somebody
//! else can take it over. Whether somebody is in the room, and how well they sing, belongs to
//! the person.

use rsing_library::saved_contests::Presence;
use rsing_library::stats::{Holder, Person};
use rsing_library::ContestKind;

use super::core::{Core, Member};
use super::{Game, Round, Side};

/// Why people cannot change like this.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The contest is over.
    Over,
    /// There is no such place or team, or nobody holds the place any more.
    Gone,
    /// This place has the same name. Phones are given to names, so it must not come twice.
    Name(usize),
    /// So many people can take part, or be in one team.
    Full(usize),
    /// The bracket is drawn: nobody joins it, and whoever has left does not come back.
    Drawn,
}

/// What happens if somebody gets the place of somebody else.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exchange {
    /// Somebody new takes it over, with these points. None if a team has them, or nobody.
    TakesOver { points: Option<usize> },
    /// Both take part already: they swap their places. The other one has this place.
    Swaps { with: usize },
    /// It is the person who has the place.
    Same,
}

/// The same name is the same person, with or without a profile.
fn same_name(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// The average, rounded. None without any number.
fn average(numbers: impl Iterator<Item = usize>) -> Option<usize> {
    let numbers: Vec<_> = numbers.collect();
    let (sum, count) = (numbers.iter().sum::<usize>(), numbers.len());
    (count > 0).then(|| (sum + count / 2) / count)
}

impl Core {
    fn open_place(&self, place: usize) -> Result<&Member, Refusal> {
        if self.finished() {
            return Err(Refusal::Over);
        }
        self.people.get(place).ok_or(Refusal::Gone)
    }

    /// The place of somebody who still takes part under this name.
    fn place_of(&self, name: &str) -> Option<usize> {
        let mut people = self.people.iter();
        people.position(|member| member.takes_part() && same_name(member.name(), name))
    }

    /// The place that somebody of this name has left for good.
    fn left_place(&self, name: &str) -> Option<usize> {
        let mut people = self.people.iter();
        people.position(|member| !member.takes_part() && same_name(member.name(), name))
    }

    /// Whether one more can take part, in this side.
    fn room(&self, side: Option<usize>) -> Result<(), Refusal> {
        let limits = self.kind.limits();
        let takes_part = |place: &usize| self.people[*place].takes_part();
        let people = (0..self.people.len()).filter(takes_part).count();
        if people >= *limits.people.end() {
            return Err(Refusal::Full(*limits.people.end()));
        }
        let members = side.map_or(&[][..], |side| &self.sides[side].members);
        let members = members.iter().filter(|place| takes_part(place)).count();
        if members >= *limits.members.end() {
            return Err(Refusal::Full(*limits.members.end()));
        }
        Ok(())
    }

    /// The next rounds belong to `person`.
    fn hand_over(&mut self, place: usize, person: Person) {
        let since = self.completed;
        let holders = &mut self.people[place].holders;
        // Whoever has not sung since then never held the place.
        holders.retain(|holder| holder.since < since);
        if holders.last().is_none_or(|last| last.person != person) {
            holders.push(Holder { since, person });
        }
    }

    /// What `replace` would do, for the question before it.
    pub fn exchange(&self, place: usize, person: &Person) -> Result<Exchange, Refusal> {
        let member = self.open_place(place)?;
        if !member.takes_part() {
            return Err(Refusal::Gone);
        }
        Ok(match self.place_of(&person.name) {
            Some(same) if same == place => Exchange::Same,
            Some(with) => Exchange::Swaps { with },
            None => {
                let alone = self.kind == ContestKind::Single;
                let points = || self.standings()[place].points;
                Exchange::TakesOver {
                    points: alone.then(points),
                }
            }
        })
    }

    fn replace(&mut self, place: usize, person: Person) -> Result<Exchange, Refusal> {
        let exchange = self.exchange(place, &person)?;
        match exchange {
            Exchange::Same => {}
            Exchange::TakesOver { .. } => {
                self.hand_over(place, person);
                self.people[place].presence = Presence::Here;
                self.people[place].average = None;
            }
            Exchange::Swaps { with } => {
                let [a, b] = [place, with].map(|place| {
                    let member = &self.people[place];
                    (member.person().clone(), member.presence, member.average)
                });
                for (place, (person, presence, average)) in [(place, b), (with, a)] {
                    self.hand_over(place, person);
                    self.people[place].presence = presence;
                    self.people[place].average = average;
                }
            }
        }
        Ok(exchange)
    }

    /// Whoever has no profile any more stays as a guest of the same name.
    pub fn make_guests(&mut self, deleted: &[String]) {
        let holders = self
            .people
            .iter_mut()
            .flat_map(|member| &mut member.holders);
        let gone = |id: &mut String| deleted.contains(id);
        let changed = holders.filter_map(|holder| holder.person.id.take_if(gone));
        if changed.count() > 0 {
            self.changed();
        }
    }

    /// Somebody is in the room, or pauses, or has left for good.
    fn set_presence(&mut self, place: usize, presence: Presence) -> Result<(), Refusal> {
        let member = self.open_place(place)?;
        if presence == Presence::Paused && !member.takes_part() {
            return Err(Refusal::Gone);
        }
        self.people[place].presence = presence;
        Ok(())
    }

    /// Whether more people can take part than those of now.
    fn joinable(&self) -> Result<(), Refusal> {
        match self.kind {
            ContestKind::Tournament => Err(Refusal::Drawn),
            _ => Ok(()),
        }
    }

    /// Whoever comes back gets the old place with its points. True if the side was without
    /// people before.
    fn come_back(&mut self, place: usize) -> Result<bool, Refusal> {
        self.joinable()?;
        let name = self.open_place(place)?.name();
        if let Some(same) = self.place_of(name).filter(|&same| same != place) {
            return Err(Refusal::Name(same));
        }
        let side = self.side_of(place).ok_or(Refusal::Gone)?;
        self.room(Some(side))?;
        self.catch_up(place, side);
        let new = !self.active(side);
        self.people[place].presence = Presence::Here;
        Ok(new)
    }

    /// The others of a team are not passed over until somebody who comes later has sung as
    /// often as they have.
    fn catch_up(&mut self, place: usize, side: usize) {
        let members = self.sides[side].members.iter();
        let others = members.filter(|&&other| other != place && self.people[other].takes_part());
        let counts = others.map(|&other| self.people[other].sung + self.people[other].head_start);
        let usual = average(counts).unwrap_or(0);
        let member = &mut self.people[place];
        member.head_start = usual.saturating_sub(member.sung).max(member.head_start);
    }

    /// The names of all who have to come back before the open round can be sung: everybody of
    /// its sides that have nobody in the room. Another round comes first if there is one.
    pub fn waits_for(&self) -> Vec<usize> {
        let sides = self.current().map(Round::sides).unwrap_or_default();
        let empty = sides
            .into_iter()
            .filter(|&side| self.present(side).is_empty());
        let members = empty.flat_map(|side| self.sides[side].members.iter().copied());
        members
            .filter(|&place| self.people[place].presence == Presence::Paused)
            .collect()
    }

    /// Bring a round to the front that the people of now can sing, and the one after it as
    /// well. The others wait behind it, each with its songs and jokers. Then call the singers.
    pub(crate) fn settle(&mut self) {
        for next in [self.completed, self.completed + 1] {
            let can_sing = |round: &Round| {
                let mut seats = round.seats.iter();
                seats.all(|seat| !self.present(seat.side).is_empty())
            };
            let rounds = self.rounds.get(next..).unwrap_or_default();
            if let Some(first) = rounds.iter().position(can_sing) {
                self.rounds[next..=next + first].rotate_right(1);
            }
        }
        self.call_singers();
    }
}

impl Game {
    /// Everybody of a contest that begins, with their profiles.
    pub fn name_people(&mut self, people: &[Person]) {
        let core = self.core_mut();
        for (place, person) in people.iter().enumerate().take(core.people.len()) {
            core.hand_over(place, person.clone());
        }
    }

    /// Somebody leaves the room for a while. The place, its points and jokers wait.
    pub fn pause(&mut self, place: usize) -> Result<(), Refusal> {
        self.core_mut().set_presence(place, Presence::Paused)?;
        self.people_changed(None);
        Ok(())
    }

    /// Somebody leaves for good. The points stay in the table, and the rounds to come are
    /// planned without them.
    pub fn leave(&mut self, place: usize) -> Result<(), Refusal> {
        self.core_mut().set_presence(place, Presence::Out)?;
        self.people_changed(None);
        Ok(())
    }

    /// Somebody is here again, after a pause or after having left.
    pub fn come_back(&mut self, place: usize) -> Result<(), Refusal> {
        let core = self.core_mut();
        if !core.open_place(place)?.takes_part() {
            let side = core.side_of(place);
            let new = core.come_back(place)?;
            self.people_changed(side.filter(|_| new));
        } else {
            core.set_presence(place, Presence::Here)?;
            self.people_changed(None);
        }
        Ok(())
    }

    /// Somebody else gets a place, with everything that belongs to it.
    pub fn replace(&mut self, place: usize, person: Person) -> Result<Exchange, Refusal> {
        let exchange = self.core_mut().replace(place, person)?;
        self.people_changed(None);
        Ok(exchange)
    }

    /// Somebody new takes part, in a contest of teams for `team`. Whoever has left under this
    /// name gets the old place back, also in another team. Returns the place.
    pub fn join(&mut self, person: Person, team: Option<usize>) -> Result<usize, Refusal> {
        let core = self.core_mut();
        if core.finished() {
            return Err(Refusal::Over);
        }
        core.joinable()?;
        if let Some(same) = core.place_of(&person.name) {
            return Err(Refusal::Name(same));
        }
        if let Some(place) = core.left_place(&person.name) {
            self.come_back(place)?;
            // Perhaps with a profile now.
            self.core_mut().hand_over(place, person);
            return Ok(place);
        }
        let teams = core.kind().limits().teams.is_some();
        let team = team.filter(|&team| teams && team < core.sides.len());
        if teams && team.is_none() {
            return Err(Refusal::Gone);
        }
        core.room(team)?;
        let place = core.people.len();
        let side = team.unwrap_or(core.sides.len());
        core.people.push(Member::new(person, core.completed));
        let new = match core.sides.get_mut(side) {
            None => {
                core.sides.push(Side {
                    members: vec![place],
                    jokers: 0,
                });
                true
            }
            Some(_) => {
                core.catch_up(place, side);
                let new = !core.active(side);
                core.sides[side].members.push(place);
                new
            }
        };
        self.people_changed(new.then_some(side));
        Ok(place)
    }

    /// The kind plans anew what it has to. `joined` is a side that has just got its first
    /// person.
    fn people_changed(&mut self, joined: Option<usize>) {
        match self {
            Self::Challenge(challenge) => challenge.people_changed(joined),
            Self::Teams(party) => party.people_changed(),
            Self::TicTacToe(board) => board.people_changed(),
            Self::Tournament(bracket) => bracket.settle(),
        }
        self.core_mut().changed();
    }
}

/// So many songs for somebody who joins: as many as the others have to come on average, and at
/// least one.
pub(crate) fn usual_number(to_come: impl Iterator<Item = usize>) -> usize {
    average(to_come).unwrap_or(1).max(1)
}

#[cfg(test)]
#[path = "people_tests.rs"]
mod tests;
