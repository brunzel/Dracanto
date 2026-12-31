//! Who sings against whom in the Challenge, and how many rounds that makes.
//!
//! Everything here counts *sides*: single people, or the teams of a League. Who of a team sings
//! is decided later, see [`super::singers`].

use std::ops::RangeInclusive;

use rsing_library::ContestKind;

use crate::rng::Lcg;

/// More rounds than this are no evening any more.
pub const MAX_ROUNDS: usize = 99;
/// Up to so many people sing by the fixed plan, in which everybody meets everybody.
const MAX_CIRCLE: usize = 9;
/// So many plans are drawn, and the fairest one counts.
const PLANS: usize = 200;
/// Two songs of one side after each other are fine, three are too many.
const IN_A_ROW: usize = 2;

/// The numbers that a Challenge starts with, for the setup.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lineup {
    pub kind: ContestKind,
    /// People of every team. If everybody sings alone, one for each person.
    pub members: Vec<usize>,
    /// Singers in each round.
    pub at_once: usize,
}

impl Lineup {
    /// How often every side can sing if all of them sing equally often. In the League nobody
    /// is left without a song.
    pub fn songs(&self) -> Vec<usize> {
        let sides = self.members.len();
        let least = self.members.iter().copied().max().unwrap_or(1);
        let fits = |songs: &usize| {
            (songs * sides).is_multiple_of(self.at_once.max(1)) && self.rounds(*songs) <= MAX_ROUNDS
        };
        (least..=MAX_ROUNDS).filter(fits).collect()
    }

    /// What the setup begins with. Up to nine people meet everybody twice. Otherwise there are
    /// about four songs for each person.
    pub fn usual_songs(&self) -> usize {
        let sides = self.members.len();
        if self.kind == ContestKind::Single && self.at_once == 2 && sides <= MAX_CIRCLE {
            return 2 * sides.saturating_sub(1);
        }
        const EACH: usize = 4;
        let people: usize = self.members.iter().sum();
        let away = |songs: &usize| (songs * sides).abs_diff(EACH * people);
        let songs = self.songs().into_iter();
        songs.min_by_key(away).unwrap_or(EACH)
    }

    /// So many rounds make so many songs for every side.
    pub fn rounds(&self, songs: usize) -> usize {
        (songs * self.members.len()).div_ceil(self.at_once.max(1))
    }

    /// The next complete schedule in either direction, including when a hand-set
    /// number of rounds currently falls between two complete schedules.
    pub fn change_songs(&self, rounds: usize, delta: i32) -> usize {
        let offered: Vec<_> = self.songs().into_iter().map(|n| self.rounds(n)).collect();
        if delta < 0 {
            offered
                .iter()
                .rev()
                .find(|&&n| n < rounds)
                .or(offered.first())
        } else {
            offered.iter().find(|&&n| n > rounds).or(offered.last())
        }
        .copied()
        .unwrap_or(rounds)
    }

    /// How often every side sings in so many rounds, for a number that was set by hand.
    pub fn songs_of(&self, rounds: usize) -> RangeInclusive<usize> {
        shared(rounds * self.at_once, self.members.len())
    }

    /// How often every single person sings in so many rounds.
    pub fn songs_each(&self, rounds: usize) -> RangeInclusive<usize> {
        let songs = self.songs_of(rounds);
        let least = self.members.iter().map(|&m| songs.start() / m.max(1)).min();
        let most = self.members.iter().map(|&m| songs.end().div_ceil(m.max(1)));
        least.unwrap_or(0)..=most.max().unwrap_or(0)
    }
}

/// So many songs for so many people: the numbers differ by one at most.
fn shared(songs: usize, people: usize) -> RangeInclusive<usize> {
    let people = people.max(1);
    songs / people..=songs.div_ceil(people)
}

/// How many can sing at the same time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SingerLimit {
    pub most: usize,
    /// So many microphones are missing for one singer more. 0 if they are not the reason.
    pub missing: usize,
}

impl SingerLimit {
    /// `microphones` is not known as long as they are looked for. Two can always sing.
    pub fn of(kind: ContestKind, sides: usize, microphones: Option<usize>) -> Self {
        let most = (*kind.limits().singers.end()).min(sides).max(2);
        match microphones {
            Some(found) if found.max(2) < most => Self {
                most: found.max(2),
                missing: found.max(2) + 1 - found,
            },
            _ => Self { most, missing: 0 },
        }
    }
}

/// What the rounds to come are planned from.
pub(crate) struct Plan<'a> {
    /// So many songs are still to come for every side. Without a number it is not drawn.
    pub to_come: &'a [Option<usize>],
    pub at_once: usize,
    pub count: usize,
    /// The sides of the rounds that were sung, whoever chose the song first.
    pub sung: &'a [Vec<usize>],
    /// Sides that stay in the first round.
    pub open: &'a [usize],
}

impl Plan<'_> {
    /// So many rounds are needed for these numbers of songs, if the sides of the open round
    /// keep it.
    pub fn rounds(to_come: &[Option<usize>], at_once: usize, open: &[usize]) -> usize {
        let mut left: Vec<_> = to_come.iter().map(|songs| songs.unwrap_or(0)).collect();
        let mut rounds = 0;
        while left.iter().any(|songs| *songs > 0) {
            let stay = open.iter().take(at_once).filter(|_| rounds == 0);
            let mut round: Vec<_> = stay.copied().collect();
            let mut others: Vec<_> = (0..left.len()).filter(|i| !round.contains(i)).collect();
            others.sort_by_key(|&side| std::cmp::Reverse(left[side]));
            others.truncate(at_once - round.len());
            round.extend(others);
            for side in round {
                left[side] = left[side].saturating_sub(1);
            }
            rounds += 1;
        }
        rounds
    }

    /// The fairest one of many plans.
    pub fn draw(&self, rng: &mut Lcg) -> Vec<Vec<usize>> {
        self.best_of(PLANS, rng)
    }

    fn best_of(&self, plans: usize, rng: &mut Lcg) -> Vec<Vec<usize>> {
        let mut plans = (0..plans).map(|_| self.one(rng));
        let first = plans.next().unwrap_or_default();
        let (_, mut best) = plans.fold((self.unfairness(&first), first), |best, plan| {
            let unfairness = self.unfairness(&plan);
            if unfairness < best.0 {
                (unfairness, plan)
            } else {
                best
            }
        });
        self.share_first(&mut best);
        best
    }

    /// One plan: whoever has most to come sings, then whoever has met those of this round
    /// least, then whoever would not sing for the third time in a row, then chance.
    fn one(&self, rng: &mut Lcg) -> Vec<Vec<usize>> {
        let mut to_come: Vec<_> = self
            .to_come
            .iter()
            .map(|songs| songs.map(|songs| songs as i64))
            .collect();
        let mut met = Meetings::of(self.to_come.len(), self.sung);
        let mut rounds: Vec<Vec<usize>> = Vec::with_capacity(self.count);
        for number in 0..self.count {
            let mut round: Vec<usize> = Vec::with_capacity(self.at_once);
            if number == 0 {
                round.extend(self.open.iter().take(self.at_once));
            }
            while round.len() < self.at_once {
                let cost = |side: usize| {
                    let songs = to_come[side].filter(|_| !round.contains(&side))?;
                    let third = self.in_a_row(&rounds, side) >= IN_A_ROW;
                    let known: usize = round.iter().map(|&other| met.between(side, other)).sum();
                    Some((-songs, known, third))
                };
                let costs = (0..to_come.len()).filter_map(|side| Some((cost(side)?, side)));
                let mut costs: Vec<_> = costs.collect();
                let Some(&(least, _)) = costs.iter().min() else {
                    break;
                };
                costs.retain(|(cost, _)| *cost == least);
                let (_, side) = costs[rng.below(costs.len())];
                round.push(side);
            }
            for &side in &round {
                *to_come[side].get_or_insert(0) -= 1;
            }
            met.add(&round);
            // The places are drawn as well: whoever was picked first is no better singer.
            if number > 0 || self.open.is_empty() {
                rng.shuffle(&mut round);
            }
            rounds.push(round);
        }
        rounds
    }

    /// How many rounds before the next one a side has sung without a break.
    fn in_a_row(&self, planned: &[Vec<usize>], side: usize) -> usize {
        let before = self.sung.iter().chain(planned).rev();
        before.take_while(|round| round.contains(&side)).count()
    }

    /// Less is better: how much more often some have met than others, how often somebody sings
    /// three times in a row, and then all meetings together.
    fn unfairness(&self, planned: &[Vec<usize>]) -> (usize, usize, usize) {
        let mut met = Meetings::of(self.to_come.len(), self.sung);
        planned.iter().for_each(|round| met.add(round));
        let rounds: Vec<_> = self.sung.iter().chain(planned).collect();
        let thirds = rounds.windows(IN_A_ROW + 1).map(|rounds| {
            let again = |side: &&usize| rounds[1..].iter().all(|round| round.contains(side));
            rounds[0].iter().filter(again).count()
        });
        let there: Vec<_> = (0..self.to_come.len())
            .filter(|&side| self.to_come[side].is_some())
            .collect();
        let pairs = there.iter().flat_map(|&a| {
            let others = there.iter().filter(move |&&b| b > a);
            others.map(move |&b| (a, b))
        });
        let pairs: Vec<_> = pairs.map(|(a, b)| met.between(a, b)).collect();
        let most = pairs.iter().max().copied().unwrap_or(0);
        let least = pairs.iter().min().copied().unwrap_or(0);
        let squares = pairs.iter().map(|met| met * met).sum();
        (most - least, thirds.sum(), squares)
    }

    /// Whoever stands first chooses the song. Give everybody one turn before
    /// starting another pass. Within a round prefer whoever has waited longest,
    /// keeping the drawn order for ties. Never change who sings together.
    fn share_first(&self, planned: &mut [Vec<usize>]) {
        let kept = usize::from(!self.open.is_empty()).min(planned.len());
        let (open, planned) = planned.split_at_mut(kept);
        let mut first = vec![0; self.to_come.len()];
        let mut last = vec![0; first.len()];
        for (i, round) in self.sung.iter().chain(open.iter()).enumerate() {
            if let Some(&side) = round.first() {
                first[side] += 1;
                last[side] = i + 1;
            }
        }
        let active = (0..first.len()).filter(|&side| self.to_come[side].is_some());
        let mut start = 0;
        while start < planned.len() {
            let least = active.clone().map(|side| first[side]).min().unwrap_or(0);
            let due = active.clone().filter(|&side| first[side] == least).count();
            let end = (start + due.max(1)).min(planned.len());
            let pass = &mut planned[start..end];
            for round in pass.iter_mut() {
                if let Some(at) = (0..round.len()).min_by_key(|&at| {
                    let side = round[at];
                    (first[side], last[side])
                }) {
                    round.swap(0, at);
                    first[round[0]] += 1;
                }
            }
            // A later pairing may leave no choice. Trade earlier turns within
            // this pass. Keep its first pick if all started level, so the last
            // chooser of the previous pass need not choose again right away.
            let keep = usize::from(due == active.clone().count());
            balance(&mut pass[keep..], &mut first);
            for (i, round) in pass.iter().enumerate() {
                if let Some(&side) = round.first() {
                    last[side] = self.sung.len() + kept + start + i + 1;
                }
            }
            start = end;
        }
        // After someone joins or leaves, uneven appearances can require a
        // trade across passes. The open round and completed rounds stay put.
        balance(planned, &mut first);
    }
}

/// The pairing plan counts every appearance. Medleys have no song picker, so
/// in a mixed contest share just the remaining turns, keeping every pairing
/// and every choice that has already been announced.
pub(crate) fn share_non_medleys(core: &mut super::Core, at_once: usize, keep_open: bool) {
    if !core.rounds.iter().any(|r| r.mode.medley().is_some()) {
        return;
    }
    let active: Vec<_> = (0..core.sides.len())
        .map(|i| core.active(i).then_some(0))
        .collect();
    let keep = core.completed + usize::from(keep_open);
    let mut previous = Vec::new();
    let mut next = Vec::new();
    for (number, round) in core.rounds.iter_mut().enumerate() {
        if round.mode.medley().is_some() {
            continue;
        }
        if number < keep || round.song().is_some() {
            previous.push(round.sides());
        } else {
            next.push(round);
        }
    }
    let mut turns: Vec<_> = next.iter().map(|round| round.sides()).collect();
    let plan = Plan {
        to_come: &active,
        at_once,
        count: turns.len(),
        sung: &previous,
        open: &[],
    };
    plan.share_first(&mut turns);
    for (round, sides) in next.into_iter().zip(turns) {
        if let Some(at) = sides.first().and_then(|&side| round.seat_of(side)) {
            round.seats.swap(0, at);
        }
    }
}

fn balance(planned: &mut [Vec<usize>], first: &mut [usize]) {
    while let Some(way) = way_to_fewer(planned, first) {
        for (round, side) in way {
            let at = planned[round].iter().position(|&s| s == side).unwrap_or(0);
            first[planned[round][0]] -= 1;
            first[side] += 1;
            planned[round].swap(0, at);
        }
    }
}

/// Rounds that change their first side, each to the one that is named. At the end somebody is
/// first once less often, and somebody with at least two fewer once more. None if there is no
/// such way.
fn way_to_fewer(rounds: &[Vec<usize>], first: &[usize]) -> Option<Vec<(usize, usize)>> {
    let least = first.iter().min().copied().unwrap_or(0);
    let mut starts: Vec<usize> = (0..first.len()).collect();
    starts.retain(|&side| first[side] >= least + 2);
    starts.sort_by_key(|&side| std::cmp::Reverse(first[side]));
    for start in starts {
        // From whom, and in which round, a side takes over the first place.
        let mut from: Vec<Option<(usize, usize)>> = vec![None; first.len()];
        let mut open = std::collections::VecDeque::from([start]);
        while let Some(side) = open.pop_front() {
            if first[side] + 2 <= first[start] {
                let mut way = Vec::new();
                let mut at = side;
                while let Some((before, round)) = from[at] {
                    way.push((round, at));
                    at = before;
                }
                return Some(way);
            }
            for (number, round) in rounds.iter().enumerate() {
                if round.first() != Some(&side) {
                    continue;
                }
                for &next in &round[1..] {
                    if next != start && from[next].is_none() {
                        from[next] = Some((side, number));
                        open.push_back(next);
                    }
                }
            }
        }
    }
    None
}

/// How often two sides have sung in the same round.
struct Meetings {
    sides: usize,
    counts: Vec<usize>,
}

impl Meetings {
    fn of(sides: usize, rounds: &[Vec<usize>]) -> Self {
        let mut meetings = Self {
            sides,
            counts: vec![0; sides * sides],
        };
        rounds.iter().for_each(|round| meetings.add(round));
        meetings
    }

    fn add(&mut self, round: &[usize]) {
        for &a in round {
            for &b in round {
                self.counts[a * self.sides + b] += usize::from(a != b);
            }
        }
    }

    fn between(&self, a: usize, b: usize) -> usize {
        self.counts[a * self.sides + b]
    }
}

/// The plan of a Challenge that begins.
pub(crate) fn rounds(
    kind: ContestKind,
    sides: usize,
    at_once: usize,
    count: usize,
    drawn: bool,
    seed: u64,
) -> Vec<Vec<usize>> {
    let fixed = kind == ContestKind::Single && at_once == 2 && sides <= MAX_CIRCLE && !drawn;
    if let Some(plan) = fixed.then(|| circle(sides, count, seed)).flatten() {
        return plan;
    }
    // Everybody sings equally often, and a rest is shared.
    let songs = vec![Some(count * at_once / sides); sides];
    let plan = Plan {
        to_come: &songs,
        at_once,
        count,
        sung: &[],
        open: &[],
    };
    plan.draw(&mut crate::rules::seeded(seed))
}

/// Circle schedule: every pair meets once in each half, with byes for an odd number. In the
/// second half they change places, so that the other one chooses the song. None if somebody
/// would sing more than once more than somebody else.
fn circle(sides: usize, count: usize, seed: u64) -> Option<Vec<Vec<usize>>> {
    let mut ring: Vec<_> = (0..sides).map(Some).collect();
    ring.rotate_left((seed % sides as u64) as usize);
    if sides % 2 == 1 {
        ring.push(None);
    }
    let mut half = Vec::new();
    for day in 0..ring.len() - 1 {
        for slot in 0..ring.len() / 2 {
            if let (Some(a), Some(b)) = (ring[slot], ring[ring.len() - 1 - slot]) {
                half.push(if (day + slot) % 2 == 0 {
                    vec![a, b]
                } else {
                    vec![b, a]
                });
            }
        }
        ring[1..].rotate_right(1);
    }
    // With five, seven and nine, the bye of the circle can put somebody two
    // songs behind. Each block below pairs the least busy people first. Each
    // digit is a place, and every two digits are one duel.
    let pairs = match sides {
        5 => "01230412340213240314",
        7 => "012345061234560213460514253604152603162435",
        9 => "012345670812345678021346571803254768041526372805173648061435273807162458",
        _ => "",
    };
    let pair = |digits: &[u8]| {
        digits
            .iter()
            .map(|d| ring[(d - b'0') as usize].unwrap())
            .collect()
    };
    if !pairs.is_empty() {
        half = pairs.as_bytes().chunks_exact(2).map(pair).collect();
    }
    // With five the last duel and the first would share a person. Permute
    // the second half, preserving both the pairings and their reverse order.
    let second = if sides == 5 {
        let map = [2, 3, 0, 1, 4];
        pairs
            .as_bytes()
            .chunks_exact(2)
            .map(|p| {
                let mut indices = [map[(p[0] - b'0') as usize], map[(p[1] - b'0') as usize]];
                indices.sort();
                indices.map(|i| ring[i].unwrap()).to_vec()
            })
            .collect()
    } else {
        half.clone()
    };
    let songs = vec![Some(0); sides];
    let turns = Plan {
        to_come: &songs,
        at_once: 2,
        count,
        sung: &[],
        open: &[],
    };
    // Choose the order of the first meetings before reversing the roles in
    // their return matches, including the permuted second half for five.
    turns.share_first(&mut half);
    // With four, adjacent matches can share the second singer. Switch roles
    // there so that singer won't pick twice in a row in the return matches.
    for i in sides..half.len() {
        if half[i - 1][1] == half[i][1] {
            half[i].swap(0, 1);
        }
    }
    // With three, one of the two ways around the triangle repeats a chooser
    // at half time. The other way gives everyone the same number of turns.
    if half.last().is_some_and(|last| last[0] == half[0][1]) {
        for pair in &mut half {
            pair.swap(0, 1);
        }
    }
    let returned = second.into_iter().map(|mut pair| {
        if half.contains(&pair) {
            pair.swap(0, 1);
        }
        pair
    });
    let season: Vec<_> = half.iter().cloned().chain(returned).collect();
    let mut plan: Vec<_> = season.into_iter().cycle().take(count).collect();
    let partial = count % (sides * (sides - 1));
    if partial != 0 {
        // Only the shortened last season can lack return matches. Earlier
        // seasons already give every pair one turn in each order.
        let (sung, rest) = plan.split_at_mut(count - partial);
        Plan { sung, ..turns }.share_first(rest);
    }
    let songs = |side| plan.iter().filter(|round| round.contains(&side)).count();
    let songs: Vec<_> = (0..sides).map(songs).collect();
    let spread = songs.iter().max()? - songs.iter().min()?;
    (spread <= 1).then_some(plan)
}

#[cfg(test)]
#[path = "plan_tests.rs"]
mod tests;
