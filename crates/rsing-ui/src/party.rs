//! Team party: two or three teams against each other. In every round one member
//! of each team sings, all of them the same song at the same time.

use std::ops::{Deref, DerefMut};

use crate::contest::{Core, NotRecorded, Options, Round, Seat, Start};
use crate::navigation::{neighbor, Direction};
use crate::rules::{Mode, Verdict};
use crate::PlayerSelectState;
use rsing_library::settings::{
    PARTY_ROUNDS_MAX, PARTY_ROUNDS_MIN, PARTY_TEAMS_MAX, PARTY_TEAMS_MIN, PARTY_TEAM_SIZE_MAX,
};
use rsing_library::stats::Person;
use rsing_library::ContestKind;
use rsing_render::Rect;

const TEAM_SIZE: usize = PARTY_TEAM_SIZE_MAX as usize;
/// Everybody who can take part.
pub const MAX_MEMBERS: usize = PARTY_TEAMS_MAX * TEAM_SIZE;

/// A control of the setup page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Control {
    Teams,
    Rounds,
    Shuffle,
    /// Number of members of a team.
    Size(usize),
    Player(usize),
    Options,
    #[default]
    Start,
    Back,
}

/// Who takes part. The players stand in one row, team after team.
pub struct Setup {
    pub players: PlayerSelectState,
    /// Members of each team.
    pub sizes: Vec<usize>,
    pub rounds: usize,
    focus: Control,
}

impl Setup {
    pub fn new(names: &[String], ids: &[Option<String>], sizes: &[i64], rounds: i64) -> Self {
        let mut players = PlayerSelectState::new(&[]);
        players.max_players = MAX_MEMBERS;
        players.names.resize(MAX_MEMBERS, String::new());
        players.profile_ids.resize(MAX_MEMBERS, None);
        players.numbers = (0..MAX_MEMBERS).collect();
        for (slot, name) in players.names.iter_mut().zip(names) {
            slot.clone_from(name);
        }
        for (slot, id) in players.profile_ids.iter_mut().zip(ids) {
            slot.clone_from(id);
        }
        let mut sizes: Vec<_> = sizes
            .iter()
            .take(PARTY_TEAMS_MAX)
            .map(|size| (*size).clamp(1, PARTY_TEAM_SIZE_MAX) as usize)
            .collect();
        sizes.resize(sizes.len().max(PARTY_TEAMS_MIN), 1);
        let mut setup = Self {
            players,
            sizes,
            rounds: rounds.clamp(PARTY_ROUNDS_MIN, PARTY_ROUNDS_MAX) as usize,
            focus: Control::Start,
        };
        setup.recount(true);
        setup
    }

    /// Whether the guests are still numbered as they stand, because nobody has
    /// mixed them.
    fn in_order(&self) -> bool {
        self.players.numbers[..self.players.num_players].is_sorted()
    }

    /// The teams have other sizes. Guests that were `in_order` before stay it; those
    /// that were mixed keep their numbers, and who joins gets the lowest free one.
    fn recount(&mut self, in_order: bool) {
        self.players.num_players = self.sizes.iter().sum();
        let mixed = if in_order {
            0
        } else {
            self.players.num_players
        };
        self.players.numbers[mixed..].sort_unstable();
        // Nobody who is not there can block a profile for somebody else.
        for slot in self.players.num_players..MAX_MEMBERS {
            self.players.names[slot].clear();
            self.players.profile_ids[slot] = None;
        }
        self.players.editing = self.players.editing.min(self.players.num_players - 1);
    }

    /// The first place in the row that belongs to a team.
    pub fn first(&self, team: usize) -> usize {
        self.sizes[..team].iter().sum()
    }

    /// Take one place of the row to another one; those between them close up.
    fn move_place(&mut self, from: usize, to: usize) {
        fn turn<T>(row: &mut [T], from: usize, to: usize) {
            if to < from {
                row[to..=from].rotate_right(1);
            } else {
                row[from..=to].rotate_left(1);
            }
        }
        turn(&mut self.players.names, from, to);
        turn(&mut self.players.profile_ids, from, to);
        turn(&mut self.players.numbers, from, to);
    }

    pub fn change_size(&mut self, team: usize, delta: i32) {
        let Some(&size) = self.sizes.get(team) else {
            return;
        };
        let wanted = (size as i32 + delta).clamp(1, TEAM_SIZE as i32) as usize;
        let in_order = self.in_order();
        while self.sizes[team] < wanted {
            // An empty place from behind the last player.
            let count = self.players.num_players;
            self.move_place(count, self.first(team) + self.sizes[team]);
            self.sizes[team] += 1;
            self.players.num_players += 1;
        }
        while self.sizes[team] > wanted {
            let last = self.first(team) + self.sizes[team] - 1;
            self.move_place(last, self.players.num_players - 1);
            self.sizes[team] -= 1;
            self.players.num_players -= 1;
        }
        self.recount(in_order);
        self.set_focus(Control::Size(team));
    }

    pub fn change_teams(&mut self, delta: i32) {
        let span = (PARTY_TEAMS_MAX - PARTY_TEAMS_MIN + 1) as i32;
        let at = self.sizes.len() as i32 - PARTY_TEAMS_MIN as i32;
        let count = (at + delta).rem_euclid(span) as usize + PARTY_TEAMS_MIN;
        let in_order = self.in_order();
        self.sizes.resize(count, self.sizes[0]);
        self.recount(in_order);
        self.set_focus(Control::Teams);
    }

    pub fn change_rounds(&mut self, delta: i32) {
        let rounds = self.rounds as i64 + i64::from(delta);
        self.rounds = rounds.clamp(PARTY_ROUNDS_MIN, PARTY_ROUNDS_MAX) as usize;
        self.set_focus(Control::Rounds);
    }

    /// Mix everybody and deal the teams anew; their sizes stay. There is always
    /// somebody with another team than before.
    pub fn shuffle(&mut self, seed: u64) {
        let mut rng = crate::rules::seeded(seed);
        // Who comes to which place.
        let mut order: Vec<usize> = (0..self.players.num_players).collect();
        for last in (1..order.len()).rev() {
            order.swap(last, rng.below(last + 1));
        }
        let ends: Vec<usize> = (0..self.sizes.len()).map(|t| self.first(t + 1)).collect();
        let team = |place: usize| ends.iter().position(|end| place < *end);
        let same = |(to, from): (usize, &usize)| team(to) == team(*from);
        if order.iter().enumerate().all(same) {
            order.swap(0, self.first(1));
        }
        fn deal<T: Clone>(row: &mut [T], order: &[usize]) {
            let dealt: Vec<T> = order.iter().map(|from| row[*from].clone()).collect();
            row[..order.len()].clone_from_slice(&dealt);
        }
        deal(&mut self.players.names, &order);
        deal(&mut self.players.profile_ids, &order);
        deal(&mut self.players.numbers, &order);
        self.set_focus(Control::Shuffle);
    }

    /// The roster of each team, as places in the row.
    pub fn teams(&self) -> Vec<Vec<usize>> {
        let team = |t| (self.first(t)..self.first(t) + self.sizes[t]).collect();
        (0..self.sizes.len()).map(team).collect()
    }

    /// The control with the focus. Choosing a profile goes on to the next one.
    pub fn focus(&self) -> Control {
        match self.focus {
            Control::Player(_) if self.players.focus < self.players.num_players => {
                Control::Player(self.players.focus)
            }
            Control::Player(_) => Control::Start,
            focus => focus,
        }
    }

    pub fn set_focus(&mut self, focus: Control) {
        if let Control::Player(i) = focus {
            self.players.focus = i.min(self.players.num_players - 1);
            self.players.editing = self.players.focus;
        }
        self.focus = focus;
    }

    /// All controls in Tab order, in the authored 1280x720 coordinates.
    pub fn controls(&self) -> Vec<(Control, Rect)> {
        let mut controls = vec![
            (Control::Teams, Rect::new(80.0, 138.0, 350.0, 46.0)),
            (Control::Rounds, Rect::new(465.0, 138.0, 350.0, 46.0)),
            (Control::Shuffle, Rect::new(850.0, 138.0, 350.0, 46.0)),
        ];
        for team in 0..self.sizes.len() {
            let r = self.column(team);
            let size = Rect::new(r.right() - 192.0, r.y + 14.0, 176.0, 42.0);
            controls.push((Control::Size(team), size));
            for i in 0..self.sizes[team] {
                let y = r.y + 74.0 + i as f32 * 62.0;
                let place = Rect::new(r.x + 16.0, y, r.w - 32.0, 50.0);
                controls.push((Control::Player(self.first(team) + i), place));
            }
        }
        controls.extend([
            (Control::Options, Rect::new(80.0, 612.0, 350.0, 48.0)),
            (Control::Start, Rect::new(465.0, 612.0, 350.0, 48.0)),
            (Control::Back, Rect::new(850.0, 612.0, 350.0, 48.0)),
        ]);
        controls
    }

    /// The panel of a team.
    pub fn column(&self, team: usize) -> Rect {
        const GAP: f32 = 24.0;
        let count = self.sizes.len() as f32;
        let w = (1120.0 - GAP * (count - 1.0)) / count;
        Rect::new(80.0 + team as f32 * (w + GAP), 204.0, w, 328.0)
    }

    pub fn navigate(&mut self, delta: i32) {
        let controls = self.controls();
        let at = controls.iter().position(|(c, _)| *c == self.focus());
        let next = at.unwrap_or(0) as i32 + delta;
        self.set_focus(controls[next.rem_euclid(controls.len() as i32) as usize].0);
    }

    pub fn navigate_direction(&mut self, direction: Direction) {
        let controls = self.controls();
        let Some(at) = controls.iter().position(|(c, _)| *c == self.focus()) else {
            return;
        };
        let rects: Vec<_> = controls.iter().map(|(_, rect)| *rect).collect();
        self.set_focus(controls[neighbor(&rects, at, direction)].0);
    }
}

/// A control of the round page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RoundFocus {
    /// Another song for the joker of this team.
    Joker(usize),
    #[default]
    Primary,
    Table,
}

/// Every team sings in each round, and all rounds are planned.
pub struct Party {
    core: Core,
    pub focus: RoundFocus,
}

impl Deref for Party {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl DerefMut for Party {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

/// Jokers of a team: 70% of the rounds, and one for every medley.
pub fn jokers(modes: &[Mode]) -> usize {
    let medleys = modes.iter().filter(|mode| mode.medley().is_some()).count();
    jokers_for(modes.len()) + medleys
}

/// What every team has at least, before the modes are drawn.
pub(crate) fn jokers_for(rounds: usize) -> usize {
    (rounds * 7 + 5) / 10
}

impl Party {
    /// `teams` holds the places of the members in `names`.
    pub fn new(
        names: Vec<String>,
        teams: Vec<Vec<usize>>,
        count: usize,
        seed: u64,
        options: Options,
        medley_songs: usize,
    ) -> Option<Self> {
        Self::start(Start {
            kind: ContestKind::Teams,
            people: names.into_iter().map(Person::guest).collect(),
            at_once: teams.len(),
            teams,
            rounds: count,
            options,
            medley_songs,
            seed,
        })
    }

    /// None if so many people, teams or rounds are not possible.
    pub fn start(start: Start) -> Option<Self> {
        let sides = start.sides()?;
        if !(PARTY_ROUNDS_MIN..=PARTY_ROUNDS_MAX).contains(&(start.rounds as i64)) {
            return None;
        }
        let (modes, _) = start.deal_modes();
        let jokers = jokers(&modes);
        let mut party = Self::with_core(Core::new(start, sides));
        for side in &mut party.core.sides {
            side.jokers = jokers;
        }
        let round = |mode| Round::new(mode, party.seats(None), 0);
        party.core.rounds = modes.into_iter().map(round).collect();
        party.core.settle();
        Some(party)
    }

    pub(crate) fn with_core(core: Core) -> Self {
        Self {
            core,
            focus: RoundFocus::Primary,
        }
    }

    /// All rounds were sung, somebody has ended it, or only one team is left.
    pub fn finished(&self) -> bool {
        self.core.end.is_some()
    }

    /// A seat for every team that still takes part. Singers who are known stay.
    fn seats(&self, round: Option<&Round>) -> Vec<Seat> {
        let known = |side| round?.seats.iter().find(|seat| seat.side == side).copied();
        let nobody = |side| Seat { side, singer: None };
        let sides = self.core.active_sides().into_iter();
        sides
            .map(|side| known(side).unwrap_or(nobody(side)))
            .collect()
    }

    /// Somebody has joined or left. A team without people sings no more.
    pub(crate) fn people_changed(&mut self) {
        if self.core.active_sides().len() < 2 {
            self.core.complete();
        }
        for number in self.core.completed..self.core.rounds.len() {
            let seats = self.seats(self.core.rounds.get(number));
            self.core.rounds[number].seats = seats;
        }
        let teams = self.core.active_sides().len();
        self.core.renew_modes(teams, &mut Vec::new());
        self.settle();
    }

    fn settle(&mut self) {
        self.core.settle();
        self.focus = RoundFocus::Primary;
    }

    /// The first song is free. Another one costs a joker of `team`. False also
    /// if there is no other song.
    pub fn draw_song(&mut self, pool: &[usize], random: f64, team: Option<usize>) -> bool {
        let drawn = self.core.draw(pool, random, team);
        if drawn {
            self.focus = RoundFocus::Primary;
        }
        drawn
    }

    /// Take back a song that cannot be played.
    pub fn discard_song(&mut self, song: Option<usize>) {
        self.core.discard(song);
        self.focus = RoundFocus::Primary;
    }

    /// Record how round `number` has ended, once.
    pub fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        let number = self.core.record(number, verdict)?;
        if self.core.completed == self.core.rounds.len() {
            self.core.complete();
        }
        self.settle();
        Ok(number)
    }

    /// Controls of the round page in Tab order.
    pub fn controls(&self) -> Vec<(RoundFocus, Rect)> {
        if self.finished() {
            return Vec::new();
        }
        let mut controls = Vec::new();
        if self.ready() {
            for team in (0..self.sides.len()).filter(|&team| self.jokers(Some(team)) > 0) {
                let r = self.panel(team);
                let place = Rect::new(r.x + 16.0, r.bottom() - 54.0, r.w - 32.0, 42.0);
                controls.push((RoundFocus::Joker(team), place));
            }
        }
        controls.push((RoundFocus::Primary, Rect::new(460.0, 602.0, 360.0, 52.0)));
        controls.push((RoundFocus::Table, Rect::new(962.0, 602.0, 238.0, 52.0)));
        controls
    }

    /// The panel of a team on the round page.
    pub fn panel(&self, team: usize) -> Rect {
        const GAP: f32 = 24.0;
        let count = self.sides.len() as f32;
        let w = (1120.0 - GAP * (count - 1.0)) / count;
        Rect::new(80.0 + team as f32 * (w + GAP), 190.0, w, 190.0)
    }

    pub fn navigate(&mut self, delta: i32) {
        let controls = self.controls();
        if controls.is_empty() {
            return;
        }
        let at = controls.iter().position(|(c, _)| *c == self.focus);
        let next = at.unwrap_or(0) as i32 + delta;
        self.focus = controls[next.rem_euclid(controls.len() as i32) as usize].0;
    }

    pub fn navigate_direction(&mut self, direction: Direction) {
        let controls = self.controls();
        let Some(at) = controls.iter().position(|(c, _)| *c == self.focus) else {
            return;
        };
        let rects: Vec<_> = controls.iter().map(|(_, rect)| *rect).collect();
        self.focus = controls[neighbor(&rects, at, direction)].0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    fn options() -> Options {
        Options {
            modes: Mode::standard_selection(),
            ..Default::default()
        }
    }

    fn party(sizes: &[usize], rounds: usize, options: Options, seed: u64) -> Party {
        let mut next = 0;
        let mut teams = Vec::new();
        for &size in sizes {
            teams.push((next..next + size).collect());
            next += size;
        }
        let names = (0..next).map(|i| format!("Player {i}")).collect();
        Party::new(names, teams, rounds, seed, options, 20).unwrap()
    }

    fn sing(party: &mut Party, scores: &[i64]) {
        while !party.ready() {
            assert!(party.draw_song(&(0..40).collect::<Vec<_>>(), 0.4, None));
        }
        let mode = party.current().unwrap().mode;
        let round = party.completed;
        assert_eq!(
            party.record(round, Verdict::of_scores(mode, scores)),
            Ok(round)
        );
    }

    impl Party {
        fn singer(&self, round: usize, team: usize) -> usize {
            self.rounds[round].seats[team].singer.unwrap()
        }
    }

    fn sung(party: &Party) -> Vec<usize> {
        party.people.iter().map(|member| member.sung).collect()
    }

    fn points(party: &Party, round: usize) -> Vec<usize> {
        let outcomes = party.rounds[round].outcomes.iter();
        outcomes.map(|outcome| outcome.points).collect()
    }

    /// Points of the teams, and rounds that they have won.
    fn table(party: &Party) -> Vec<[usize; 2]> {
        let rows = party.standings().into_iter();
        rows.map(|row| [row.points, row.rounds_won]).collect()
    }

    #[test]
    fn whoever_has_sung_least_sings() {
        for seed in 0..20 {
            let mut p = party(&[3, 4, 1], 24, Options::default(), seed);
            while !p.finished() {
                let round = p.current().unwrap().clone();
                for (team, singer) in p.sides.iter().zip(round.singers()) {
                    assert!(team.members.contains(&singer));
                    let least = team.members.iter().map(|&m| p.people[m].sung).min();
                    assert_eq!(Some(p.people[singer].sung), least);
                }
                sing(&mut p, &[3, 2, 1]);
            }
            assert_eq!(sung(&p), [8, 8, 8, 6, 6, 6, 6, 24]);
        }
        // Among equals chance decides.
        let first: HashSet<_> = (0..20)
            .map(|seed| party(&[4, 4], 2, Options::default(), seed).singer(0, 0))
            .collect();
        assert_eq!(first.len(), 4);
    }

    #[test]
    fn two_teams_get_one_point_and_three_get_two_and_one() {
        let mut p = party(&[1, 1], 4, Options::default(), 1);
        sing(&mut p, &[5_000, 4_000]);
        assert_eq!(points(&p, 0), [1, 0]);
        sing(&mut p, &[4_000, 4_000]);
        assert_eq!(points(&p, 1), [1, 1], "a tie gives both the point");
        assert_eq!(table(&p), [[2, 2], [1, 1]]);
        assert_eq!((p.rank(0), p.rank(1)), (1, 2));
        sing(&mut p, &[1_000, 9_000]);
        assert_eq!((p.rank(0), p.rank(1)), (1, 1), "equal points share a rank");
        assert_eq!(p.order(), [1, 0], "but more points of the songs come first");

        let mut p = party(&[1, 1, 1], 4, Options::default(), 1);
        sing(&mut p, &[1_000, 3_000, 2_000]);
        assert_eq!(points(&p, 0), [0, 2, 1]);
        sing(&mut p, &[3_000, 3_000, 2_000]);
        assert_eq!(points(&p, 1), [2, 2, 0]);
        sing(&mut p, &[3_000, 2_000, 2_000]);
        assert_eq!(points(&p, 2), [2, 1, 1]);
        assert_eq!(table(&p), [[4, 2], [5, 2], [2, 0]]);
    }

    #[test]
    fn nobody_gets_points_if_the_goal_is_not_reached() {
        for (by_score, expected) in [(false, [0, 0]), (true, [1, 0])] {
            let only = Options {
                modes: vec![Mode::AtLeast7500],
                points_by_score: by_score,
                ..options()
            };
            let mut p = party(&[2, 2], 2, only, 3);
            sing(&mut p, &[5_000, 4_000]);
            assert_eq!(points(&p, 0), expected);
            assert_eq!(table(&p)[1], [0, 0]);
        }
    }

    #[test]
    fn jokers_follow_the_rounds_and_belong_to_a_team() {
        assert_eq!(jokers(&[Mode::Duel; 10]), 7);
        assert_eq!(jokers(&[Mode::Duel; 2]), 1);
        assert_eq!(jokers(&[Mode::Duel; 5]), 4);
        assert_eq!(jokers(&[Mode::Duel, Mode::Medley, Mode::MedleyBlind]), 4);
        let mut p = party(&[1, 1], 2, Options::default(), 1);
        let pool: Vec<_> = (0..9).collect();
        assert!(p.draw_song(&pool, 0.0, None));
        let first = p.current().unwrap().songs.drawn.clone();
        assert!(!p.draw_song(&pool, 0.0, None), "another song costs a joker");
        p.navigate(1);
        assert_eq!(p.focus, RoundFocus::Table);
        p.navigate(1);
        assert_eq!(p.focus, RoundFocus::Joker(0));
        assert!(p.draw_song(&pool, 0.0, Some(1)));
        assert_ne!(p.current().unwrap().songs.drawn, first);
        assert_eq!((p.sides[0].jokers, p.sides[1].jokers), (1, 0));
        assert!(!p.draw_song(&pool, 0.0, Some(1)));
        assert_eq!(p.controls().len(), 3);
        let may = [None, Some(0), Some(1), Some(2)].map(|team| p.may_draw(team));
        assert_eq!(may, [false, true, false, false]);
    }

    #[test]
    fn joker_bonus_comes_as_soon_as_there_are_enough_jokers() {
        let only = Options {
            modes: vec![Mode::Joker],
            ..options()
        };
        for (rounds, jokers, mode) in [(4, 3, Mode::Duel), (5, 4, Mode::Joker)] {
            let p = party(&[1, 1], rounds, only.clone(), 1);
            assert_eq!((p.sides[0].jokers, p.rounds[0].mode), (jokers, mode));
        }
    }

    #[test]
    fn a_whole_party_with_every_mode() {
        let all = Options {
            modes: Mode::ALL.to_vec(),
            ..options()
        };
        for sizes in [&[4, 2][..], &[1, 2, 3]] {
            let mut p = party(sizes, 32, all.clone(), 9);
            let modes: HashSet<_> = p.rounds.iter().map(|r| r.mode).collect();
            assert_eq!(modes.len(), 32);
            while !p.finished() {
                let scores = [6_100, 5_200, 900];
                sing(&mut p, &scores[..sizes.len()]);
            }
            let given: usize = (0..32).flat_map(|round| points(&p, round)).sum();
            assert_eq!(table(&p).iter().map(|row| row[0]).sum::<usize>(), given);
            let late = p.record(32, Verdict::of_scores(Mode::Duel, &[1, 0]));
            assert_eq!(late, Err(NotRecorded::Over));
        }
    }

    #[test]
    fn the_microphone_goes_round_from_the_one_who_begins() {
        let p = party(&[3, 1], 2, Options::default(), 4);
        let first = p.singer(0, 0);
        assert_eq!(p.member_at(0, 0), Some(first));
        let turns: HashSet<_> = (0..3).map(|turn| p.member_at(0, turn)).collect();
        assert_eq!(turns.len(), 3);
        assert_eq!(p.member_at(0, 3), Some(first));
        assert_eq!(p.member_at(1, 5), Some(3));
    }

    #[test]
    fn wrong_teams_are_refused() {
        let new = |people, teams, rounds| {
            let names = vec![String::new(); people];
            Party::new(names, teams, rounds, 1, options(), 0)
        };
        assert!(new(2, vec![vec![0], vec![1]], 2).is_some());
        assert!(new(5, vec![vec![0], vec![4, 3, 2, 1]], 32).is_some());
        assert!(new(2, vec![vec![0, 1]], 2).is_none());
        assert!(new(1, vec![vec![0], vec![]], 2).is_none());
        assert!(new(2, vec![vec![0], vec![7]], 2).is_none());
        assert!(new(2, vec![vec![0], vec![1]], 1).is_none());
        assert!(new(2, vec![vec![0], vec![1]], 33).is_none());
        assert!(new(6, vec![vec![0], vec![1, 2, 3, 4, 5]], 9).is_none());
        assert!(
            new(3, vec![vec![0], vec![1]], 9).is_none(),
            "somebody is left"
        );
        assert!(
            new(2, vec![vec![0, 1], vec![1]], 9).is_none(),
            "in two teams"
        );
    }

    fn names(setup: &Setup) -> Vec<&str> {
        let count = setup.players.num_players;
        setup.players.names[..count]
            .iter()
            .map(String::as_str)
            .collect()
    }

    fn setup() -> Setup {
        let names = ["A", "B", "C", "D"].map(String::from);
        let ids = [Some("a".to_string()), None, Some("c".to_string()), None];
        Setup::new(&names, &ids, &[2, 2], 10)
    }

    #[test]
    fn teams_grow_and_shrink_without_moving_anybody_else() {
        let mut s = setup();
        s.change_size(0, 1);
        assert_eq!(names(&s), ["A", "B", "", "C", "D"]);
        assert_eq!(s.players.profile_ids[3].as_deref(), Some("c"));
        assert_eq!(s.teams(), [vec![0, 1, 2], vec![3, 4]]);
        s.change_size(0, -1);
        s.change_size(0, -1);
        assert_eq!(names(&s), ["A", "C", "D"]);
        assert_eq!(s.players.profile_ids[1].as_deref(), Some("c"));
        s.change_size(0, -1);
        assert_eq!(s.sizes, [1, 2], "a team has at least one member");
        s.change_teams(1);
        assert_eq!((s.sizes.len(), s.players.num_players), (3, 4));
        s.change_teams(1);
        assert_eq!(s.sizes, [1, 2]);
        for _ in 0..9 {
            s.change_size(1, 1);
            s.change_rounds(20);
        }
        assert_eq!((s.sizes[1], s.rounds), (4, 32));
        s.change_rounds(-99);
        assert_eq!(s.rounds, 2);
    }

    #[test]
    fn shuffling_keeps_everybody_with_their_profile() {
        let mut s = setup();
        let mut orders = HashSet::new();
        for seed in 0..20 {
            s.shuffle(seed);
            let mut all = names(&s);
            orders.insert(all.concat());
            all.sort();
            assert_eq!(all, ["A", "B", "C", "D"]);
            let a = names(&s).iter().position(|n| *n == "A").unwrap();
            assert_eq!(s.players.profile_ids[a].as_deref(), Some("a"));
        }
        assert!(orders.len() > 5);
    }

    /// The names of each team, in any order.
    fn rosters(setup: &Setup) -> Vec<Vec<String>> {
        let names = setup.players.result();
        let team = |places: Vec<usize>| {
            let mut team: Vec<_> = places.iter().map(|i| names[*i].clone()).collect();
            team.sort();
            team
        };
        setup.teams().into_iter().map(team).collect()
    }

    #[test]
    fn shuffling_always_deals_other_teams_also_without_names() {
        for sizes in [&[1, 1][..], &[2, 2], &[3, 4, 3], &[1, 1, 1]] {
            let mut s = Setup::new(&[], &[], sizes, 10);
            let mut everybody = s.players.result();
            for seed in 0..50 {
                let before = rosters(&s);
                s.shuffle(seed);
                assert_ne!(rosters(&s), before, "{sizes:?}");
            }
            let mut after = s.players.result();
            everybody.sort();
            after.sort();
            assert_eq!(after, everybody, "nobody is lost or there twice");
        }
    }

    #[test]
    fn a_mixed_guest_keeps_the_number_when_somebody_joins_or_leaves() {
        let mut s = Setup::new(&[], &[], &[2, 2], 10);
        // Before the first mix the numbers follow the places.
        s.change_size(0, 1);
        assert_eq!(s.players.numbers[..5], [0, 1, 2, 3, 4]);
        s.change_size(0, -1);
        assert_eq!(s.players.numbers[..4], [0, 1, 2, 3]);
        let mut seed = 0;
        while s.in_order() {
            s.shuffle(seed);
            seed += 1;
        }
        let mixed = s.players.numbers[..4].to_vec();
        s.change_size(0, 1);
        let [a, b, c, d] = mixed[..] else { panic!() };
        assert_eq!(s.players.numbers[..5], [a, b, 4, c, d]);
        s.change_size(0, -1);
        s.change_size(0, -1);
        assert_eq!(s.players.numbers[..3], [a, c, d]);
        // Whoever comes next takes the number that is free.
        s.change_size(1, 1);
        assert_eq!(s.players.numbers[..4], [a, c, d, b]);
    }

    #[test]
    fn every_control_of_the_setup_is_reachable_with_arrows() {
        for sizes in [&[1, 1][..], &[4, 1], &[4, 4, 4], &[1, 4, 2]] {
            let mut s = Setup::new(&[], &[], sizes, 10);
            let all: HashSet<_> = s.controls().iter().map(|(c, _)| *c).collect();
            assert_eq!(all.len(), s.controls().len());
            let mut seen = HashSet::from([s.focus()]);
            let mut open = vec![s.focus()];
            while let Some(from) = open.pop() {
                use Direction::*;
                for direction in [Up, Down, Left, Right] {
                    s.set_focus(from);
                    s.navigate_direction(direction);
                    if seen.insert(s.focus()) {
                        open.push(s.focus());
                    }
                }
            }
            assert_eq!(seen, all);
            let rects: Vec<_> = s.controls().into_iter().map(|(_, r)| r).collect();
            for (i, a) in rects.iter().enumerate() {
                for b in &rects[i + 1..] {
                    let apart = a.right() <= b.x
                        || b.right() <= a.x
                        || a.bottom() <= b.y
                        || b.bottom() <= a.y;
                    assert!(apart, "{a:?} {b:?}");
                }
            }
        }
    }

    #[test]
    fn a_chosen_profile_leads_to_the_next_player() {
        let mut s = setup();
        s.set_focus(Control::Player(2));
        s.players.selected_profile();
        assert_eq!(s.focus(), Control::Player(3));
        s.players.selected_profile();
        assert_eq!(s.focus(), Control::Start);
    }
}
