//! The Challenge: everybody against everybody, single people or the teams of a League.
//!
//! It holds the core of all contests and knows who sings against whom, and how the rounds to
//! come are planned anew when people come and go.
use std::ops::{Deref, DerefMut};

use rsing_library::stats::Person;
use rsing_library::ContestKind;

use crate::contest::plan::{self, Plan};
use crate::contest::{people, Core, NotRecorded, Options, Round, Seat, Start, MAX_ROUNDS};
use crate::rng::Lcg;
use crate::rules::{another_mode, Mode, Verdict, MAX_SINGERS};

/// Places of the setup page.
pub const MAX_PARTICIPANTS: usize = 24;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundFocus {
    /// By what the songs are chosen: genre, year and so on.
    Kind,
    /// Which of them.
    Value,
    Joker,
    #[default]
    Primary,
    Table,
}

pub struct Setup {
    pub players: crate::PlayerSelectState,
    pub rounds: usize,
    pub singers: usize,
}

impl Setup {
    pub fn new(saved: &[String]) -> Self {
        let mut players = crate::PlayerSelectState::new(saved);
        players.max_players = MAX_PARTICIPANTS;
        players.names.resize(MAX_PARTICIPANTS, String::new());
        players.profile_ids.resize(MAX_PARTICIPANTS, None);
        players.numbers = (0..MAX_PARTICIPANTS).collect();
        for (slot, name) in players.names.iter_mut().zip(saved) {
            *slot = name.clone();
        }
        players.num_players = saved.len().clamp(2, MAX_PARTICIPANTS);
        let mut setup = Self {
            players,
            rounds: 0,
            singers: 2,
        };
        setup.reset_rounds();
        setup
    }
    pub fn lineup(&self) -> plan::Lineup {
        plan::Lineup {
            kind: ContestKind::Single,
            members: vec![1; self.players.num_players],
            at_once: self.singers,
        }
    }
    pub fn reset_rounds(&mut self) {
        self.singers = self.singers.min(self.players.num_players);
        let lineup = self.lineup();
        self.rounds = lineup.rounds(lineup.usual_songs());
    }

    /// Only replan if the previous singer count is no longer possible.
    pub fn limit_singers(&mut self, microphones: Option<usize>) {
        let limit =
            plan::SingerLimit::of(ContestKind::Single, self.players.num_players, microphones);
        let count = self.singers.clamp(2, limit.most);
        if self.singers != count {
            self.singers = count;
            self.reset_rounds();
        }
    }

    /// The button for the rules of the Challenge, behind Start and Back.
    pub fn options_focus(&self) -> usize {
        self.players.start_focus() + 2
    }

    pub fn change_count(&mut self, delta: i32) {
        self.players.num_players = (self.players.num_players as i32 + delta - 2)
            .rem_euclid(MAX_PARTICIPANTS as i32 - 1) as usize
            + 2;
        self.players.editing = self.players.editing.min(self.players.num_players - 1);
        self.reset_rounds();
    }

    pub fn change_rounds(&mut self, delta: i32) {
        self.rounds = (self.rounds as i32 + delta).clamp(1, MAX_ROUNDS as i32) as usize;
    }
}

pub struct Challenge {
    core: Core,
    pub focus: RoundFocus,
    /// Smoothed visual snapshot of the preview audio clock; absent while loading.
    pub preview_position_ms: Option<f64>,
    /// Singers of a round, as long as there are enough people or teams.
    at_once: usize,
    /// The modes that added rounds get before one comes a second time.
    bag: Vec<Mode>,
}

impl Deref for Challenge {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl DerefMut for Challenge {
    fn deref_mut(&mut self) -> &mut Core {
        &mut self.core
    }
}

impl Challenge {
    /// Absorb audio callback steps without extrapolating beyond heard audio.
    /// Loading, seeks and song changes reset immediately; normal visual lag is
    /// approximately 45 ms, independent of frame rate.
    pub fn update_preview_position(&mut self, audio_ms: Option<f64>, dt_ms: f64) {
        self.preview_position_ms =
            audio_ms
                .filter(|ms| ms.is_finite())
                .map(|target| match self.preview_position_ms {
                    Some(previous) if target >= previous && target - previous < 250.0 => {
                        let dt = if dt_ms.is_finite() {
                            dt_ms.max(0.0)
                        } else {
                            0.0
                        };
                        previous + (target - previous) * (1.0 - (-dt / 45.0).exp())
                    }
                    _ => target,
                });
    }

    /// Normal duels of single people.
    pub fn new(names: Vec<String>, count: usize, seed: usize) -> Option<Self> {
        Self::with_options(names, count, seed, Options::default(), 0)
    }

    /// Two single people in each round. `medley_songs` is the number of songs of the source
    /// that have a section for a medley.
    pub fn with_options(
        names: Vec<String>,
        count: usize,
        seed: usize,
        options: Options,
        medley_songs: usize,
    ) -> Option<Self> {
        Self::start(Start {
            kind: ContestKind::Single,
            people: names.into_iter().map(Person::guest).collect(),
            teams: Vec::new(),
            at_once: 2,
            rounds: count,
            options,
            medley_songs,
            seed: seed as u64,
        })
    }

    /// None if so many people, teams, singers or rounds are not possible.
    pub fn start(start: Start) -> Option<Self> {
        let sides = start.sides()?;
        let (count, at_once) = (start.rounds, start.at_once);
        let singers = start.kind.limits().singers;
        if !(1..=MAX_ROUNDS).contains(&count)
            || !singers.contains(&at_once)
            || at_once > sides.len()
        {
            return None;
        }
        let (modes, bag) = start.deal_modes();
        let drawn = start.options.drawn_pairs;
        let planned = plan::rounds(start.kind, sides.len(), at_once, count, drawn, start.seed);
        let mut challenge = Self::with_core(Core::new(start, sides), at_once, bag);
        let rounds = planned.into_iter().zip(modes);
        let rounds = rounds.map(|(sides, mode)| challenge.planned(mode, sides));
        challenge.core.rounds = rounds.collect();
        plan::share_non_medleys(&mut challenge.core, at_once, false);
        challenge.core.settle();
        Some(challenge)
    }

    /// A contest that begins or goes on, with the numbers that only the Challenge has.
    pub(crate) fn with_core(core: Core, at_once: usize, bag: Vec<Mode>) -> Self {
        Self {
            core,
            focus: RoundFocus::Primary,
            preview_position_ms: None,
            at_once,
            bag,
        }
    }

    pub(crate) fn bag(&self) -> &[Mode] {
        &self.bag
    }

    /// Singers in each round to come, as long as there are enough people or teams.
    pub fn at_once(&self) -> usize {
        self.at_once
    }

    /// A round that nobody has touched yet.
    fn planned(&self, mode: Mode, sides: Vec<usize>) -> Round {
        let seats = sides.into_iter().map(|side| self.seat(side));
        Round::new(mode, seats.collect(), self.core.options.jokers)
    }

    /// Whoever sings alone is known at once. In a League the team decides later.
    fn seat(&self, side: usize) -> Seat {
        let alone = self.core.kind() == ContestKind::Single;
        let singer = alone.then(|| self.core.sides[side].members[0]);
        Seat { side, singer }
    }

    /// Fewer or more singers at the same time, from the open round on. Everybody keeps the
    /// number of songs that are still to come.
    pub fn set_at_once(&mut self, singers: usize) {
        let singers = singers.clamp(2, MAX_SINGERS);
        if singers != self.at_once && !self.finished() {
            self.at_once = singers;
            self.plan_anew(None);
            plan::share_non_medleys(&mut self.core, self.at_once, true);
            self.settle();
            self.core.changed();
        }
    }

    /// Plan again if somebody of the rounds to come has left or `joined`.
    pub(crate) fn people_changed(&mut self, joined: Option<usize>) {
        let to_come = self.core.rounds[self.core.completed..].iter();
        let mut sides = to_come.flat_map(Round::sides);
        let replan = joined.is_some() || sides.any(|side| !self.core.active(side));
        if replan {
            self.plan_anew(joined);
        }
        let at_once = self.at_once.min(self.core.active_sides().len());
        let changed = self.core.renew_modes(at_once, &mut self.bag);
        if changed || replan {
            plan::share_non_medleys(&mut self.core, at_once, true);
        }
        self.settle();
    }

    fn settle(&mut self) {
        self.core.settle();
        self.focus = RoundFocus::Primary;
    }

    /// Plan the rounds to come for the people of now. Everybody still has to sing as often as
    /// before, and whoever has `joined` as often as the others on average. The open round
    /// keeps its mode, song and jokers, and those of its singers who are still there.
    fn plan_anew(&mut self, joined: Option<usize>) {
        let active = self.core.active_sides();
        if active.len() < 2 {
            return self.core.complete();
        }
        let done = self.core.completed;
        let (sung, to_come) = self.core.rounds.split_at(done);
        let songs = |side: &usize| {
            to_come
                .iter()
                .filter(|r| r.seat_of(*side).is_some())
                .count()
        };
        let others = active.iter().filter(|side| Some(**side) != joined);
        let usual = people::usual_number(others.map(songs));
        let songs = |side: usize| match Some(side) == joined {
            true => usual,
            false => songs(&side),
        };
        let sides = 0..self.core.sides.len();
        let songs: Vec<_> = sides
            .map(|side| active.contains(&side).then(|| songs(side)))
            .collect();
        let at_once = self.at_once.min(active.len());
        let open = to_come.first().map(Round::sides).unwrap_or_default();
        let open: Vec<_> = open
            .into_iter()
            .filter(|side| active.contains(side))
            .collect();
        let sung: Vec<_> = sung.iter().map(Round::sides).collect();
        let planned = Plan {
            to_come: &songs,
            at_once,
            count: Plan::rounds(&songs, at_once, &open).clamp(1, MAX_ROUNDS - done),
            sung: &sung,
            open: &open,
        };
        let planned = planned.draw(&mut self.core.rng);

        // The modes stay in their order, whoever sings now.
        let with = self.core.conditions(at_once);
        let modes = self.core.options.playable_modes(with);
        let mut old = self.core.rounds.split_off(done).into_iter();
        for (number, sides) in planned.into_iter().enumerate() {
            let round = match old.next() {
                Some(mut round) if number == 0 => {
                    let known = |side| round.seats.iter().find(|seat| seat.side == side);
                    let seats = sides.into_iter();
                    let seats = seats.map(|side| known(side).copied().unwrap_or(self.seat(side)));
                    round.seats = seats.collect();
                    round
                }
                Some(round) => self.planned(round.mode, sides),
                None => {
                    let mode = self.another_mode(&modes);
                    self.planned(mode, sides)
                }
            };
            self.core.rounds.push(round);
        }
        // What nobody sings any more comes before a mode comes again.
        for mode in old.map(|round| round.mode) {
            if modes.contains(&mode) && !self.bag.contains(&mode) {
                self.bag.push(mode);
            }
        }
    }

    fn another_mode(&mut self, modes: &[Mode]) -> Mode {
        let last = self.core.rounds.last().map(|round| round.mode);
        let duels = self.core.options.duel_share;
        let rng: &mut Lcg = &mut self.core.rng;
        another_mode(modes, duels, &mut self.bag, last, rng)
    }

    pub fn navigate(&mut self, delta: i32) {
        let controls = self.controls();
        if controls.is_empty() {
            return;
        }
        let index = controls
            .iter()
            .position(|(focus, _)| *focus == self.focus)
            .unwrap_or(0);
        self.focus = controls[(index as i32 + delta).rem_euclid(controls.len() as i32) as usize].0;
    }

    /// Shared round controls, in Tab order. Unavailable actions are omitted.
    pub fn controls(&self) -> Vec<(RoundFocus, rsing_render::Rect)> {
        let Some(round) = self.current() else {
            return Vec::new();
        };
        let mut actions = Vec::with_capacity(5);
        if self.chooses() {
            actions.push(RoundFocus::Kind);
            if self.several_shelves() {
                actions.push(RoundFocus::Value);
            }
        }
        if round.ready() && self.jokers(None) > 0 {
            actions.push(RoundFocus::Joker);
        }
        actions.extend([RoundFocus::Primary, RoundFocus::Table]);
        actions
            .into_iter()
            .map(|focus| {
                let [x, y, w, h] = self.control_bounds(focus);
                (focus, rsing_render::Rect::new(x, y, w, h))
            })
            .collect()
    }

    pub fn navigate_direction(&mut self, direction: crate::navigation::Direction) {
        use crate::navigation::Direction;
        let controls = self.controls();
        let Some(index) = controls.iter().position(|(focus, _)| *focus == self.focus) else {
            return;
        };
        let rects: Vec<_> = controls.iter().map(|(_, rect)| *rect).collect();
        let next = controls[crate::navigation::neighbor(&rects, index, direction)].0;
        // Left and right change what is chosen, so up and down go through both
        // fields one after the other, although they stand side by side.
        let chooser = |focus: &RoundFocus| matches!(focus, RoundFocus::Kind | RoundFocus::Value);
        let fields = || controls.iter().map(|(focus, _)| *focus).filter(chooser);
        let (first, last) = (fields().next(), fields().next_back());
        self.focus = match (self.focus, direction) {
            (RoundFocus::Kind, Direction::Down) if last == Some(RoundFocus::Value) => {
                RoundFocus::Value
            }
            (RoundFocus::Value, Direction::Up) => RoundFocus::Kind,
            (_, Direction::Up) if chooser(&next) => last.unwrap_or(next),
            (_, Direction::Down) if chooser(&next) => first.unwrap_or(next),
            _ => next,
        };
    }

    pub fn control_bounds(&self, focus: RoundFocus) -> [f32; 4] {
        match focus {
            RoundFocus::Kind if !self.several_shelves() => [394.0, 306.0, 492.0, 46.0],
            RoundFocus::Kind => [80.0, 306.0, 370.0, 46.0],
            RoundFocus::Value => [470.0, 306.0, 730.0, 46.0],
            RoundFocus::Joker => [265.0, 602.0, 345.0, 52.0],
            RoundFocus::Table => [962.0, 67.0, 238.0, 46.0],
            RoundFocus::Primary => [
                if self.ready() && self.jokers(None) > 0 {
                    650.0
                } else {
                    460.0
                },
                602.0,
                360.0,
                52.0,
            ],
        }
    }

    /// A joker replaces a song within the original filter.
    pub fn chooses(&self) -> bool {
        self.core.can_choose_source()
    }

    fn several_shelves(&self) -> bool {
        self.chosen_kind()
            .is_some_and(|kind| kind.shelves.len() > 1)
    }

    /// The next field after this one is chosen: at last the button that draws.
    pub fn accept_choice(&mut self) {
        self.focus = match self.focus {
            RoundFocus::Kind if self.several_shelves() => RoundFocus::Value,
            _ if self.ready() && self.jokers(None) > 0 => RoundFocus::Joker,
            _ => RoundFocus::Primary,
        };
    }

    /// Another kind, or another one of its shelves.
    pub fn change_choice(&mut self, field: RoundFocus, delta: i32) {
        let Some([kind, shelf]) = self.current().map(|round| round.choice) else {
            return;
        };
        if !self.chooses() || delta == 0 {
            return;
        }
        let shelves = self.chosen_kind().map_or(0, |kind| kind.shelves.len());
        let turn = |value: usize, count: usize| {
            (value as i64 + i64::from(delta)).rem_euclid(count.max(1) as i64) as usize
        };
        let choice = match field {
            RoundFocus::Kind => [turn(kind, self.choices.len()), 0],
            RoundFocus::Value => [kind, turn(shelf, shelves)],
            _ => return,
        };
        self.core.set_choice(choice);
    }

    /// The first proposal is free. Another draw costs a joker only when a
    /// different, previously unoffered song can be found.
    pub fn draw_song(&mut self, pool: &[usize], random: f64) -> bool {
        let drawn = self.core.draw(pool, random, None);
        if drawn {
            self.focus = RoundFocus::Primary;
            self.preview_position_ms = None;
        }
        drawn
    }

    /// Take back a drawn song that cannot be played, or the last one. The players
    /// are not to blame: the next draw is free, and they may choose another shelf.
    pub fn discard_song(&mut self, song: Option<usize>) {
        self.core.discard(song);
        self.focus = RoundFocus::Primary;
        self.preview_position_ms = None;
    }

    /// Record how round `number` has ended. Retries and duplicate EOF
    /// notifications cannot award points twice. Aborts never call this method,
    /// unless the options say that they count.
    pub fn record(&mut self, number: usize, verdict: Verdict) -> Result<usize, NotRecorded> {
        let number = self.core.record(number, verdict)?;
        if self.core.completed == self.core.rounds.len() {
            self.core.complete();
        }
        self.settle();
        self.preview_position_ms = None;
        Ok(number)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contest::{Choice, Shelf, Source};
    use std::collections::HashSet;

    /// All songs, and three genres.
    fn choices() -> Vec<Choice> {
        use crate::contest::ChooseBy;
        let shelf = |name: &str, songs: &[usize]| Shelf {
            name: name.into(),
            songs: songs.to_vec(),
        };
        vec![
            Choice {
                by: ChooseBy::All,
                shelves: vec![shelf("", &[0, 1, 2, 3, 4, 5, 6])],
            },
            Choice {
                by: ChooseBy::Group(rsing_library::GroupBy::Genre),
                shelves: vec![
                    shelf("Pop", &[0, 1]),
                    shelf("Rock", &[2, 3]),
                    shelf("", &[4]),
                ],
            },
        ]
    }
    fn choosing(n: usize, rounds: usize) -> Challenge {
        let mut c = game(n, rounds);
        c.choices = choices();
        c
    }
    fn game(n: usize, rounds: usize) -> Challenge {
        Challenge::new((0..n).map(|i| format!("Player {i}")).collect(), rounds, 3).unwrap()
    }
    /// Record a normal duel. False if the result does not count.
    fn sing(c: &mut Challenge, round: usize, scores: [i64; 2]) -> bool {
        let verdict = Verdict::of_scores(Mode::Duel, &scores);
        c.record(round, verdict) == Ok(round)
    }
    fn pair(round: &Round) -> [usize; 2] {
        round.sides().try_into().unwrap()
    }
    #[test]
    fn preview_motion_smooths_callback_steps_but_resets_on_seek_or_missing_audio() {
        let mut c = Challenge::new(vec!["A".into(), "B".into()], 2, 0).unwrap();
        c.update_preview_position(Some(1000.0), 16.0);
        c.update_preview_position(Some(1080.0), 16.0);
        assert!((1000.0..1040.0).contains(&c.preview_position_ms.unwrap()));
        for _ in 0..60 {
            c.update_preview_position(Some(1080.0), 16.0);
        }
        assert!((c.preview_position_ms.unwrap() - 1080.0).abs() < 0.001);
        c.update_preview_position(Some(5000.0), 16.0);
        assert_eq!(c.preview_position_ms, Some(5000.0));
        c.update_preview_position(Some(500.0), 16.0);
        assert_eq!(c.preview_position_ms, Some(500.0));
        c.update_preview_position(None, 16.0);
        assert_eq!(c.preview_position_ms, None);
    }

    #[test]
    fn every_pair_gets_both_roles_and_equal_appearances() {
        for n in 2..=9 {
            let c = game(n, n * (n - 1));
            let mut pairs = HashSet::new();
            let mut roles = vec![[0; 2]; n];
            for round in &c.rounds {
                let [a, b] = pair(round);
                assert_ne!(a, b);
                assert!(pairs.insert([a, b]));
                roles[a][0] += 1;
                roles[b][1] += 1;
            }
            assert!(roles.iter().all(|r| *r == [n - 1, n - 1]));
            let half = n * (n - 1) / 2;
            let first: HashSet<_> = c.rounds[..half]
                .iter()
                .map(|r| {
                    let mut p = pair(r);
                    p.sort();
                    p
                })
                .collect();
            assert_eq!(first.len(), half);
        }
    }
    #[test]
    fn points_ties_and_duplicate_completion() {
        let mut c = game(2, 3);
        assert!(!sing(&mut c, 0, [100, 0]));
        c.draw_song(&[0, 1, 2], 0.0);
        let [winner, loser] = pair(c.current().unwrap());
        assert!(sing(&mut c, 0, [8000, 6000]));
        assert!(!sing(&mut c, 0, [8000, 6000]));
        assert_eq!(c.standings()[winner].points, 2);
        assert_eq!(c.standings()[loser].losses, 1);
        c.draw_song(&[0, 1, 2], 0.0);
        assert!(sing(&mut c, 1, [8000, 6000]));
        assert_eq!(c.rank(winner), 1);
        assert_eq!(c.rank(loser), 1);
        c.draw_song(&[0, 1, 2], 0.0);
        sing(&mut c, 2, [5000, 5000]);
        assert!(c.finished());
        assert!(c.standings().iter().all(|s| s.points == 3 && s.draws == 1));
        assert!(!c.draw_song(&[0], 0.0));
    }
    #[test]
    fn jokers_and_pool_exhaustion() {
        let mut c = choosing(3, 3);
        assert!(!c.draw_song(&[], 0.0));
        c.change_choice(RoundFocus::Kind, 1);
        let mut seen = HashSet::new();
        for _ in 0..6 {
            assert!(c.draw_song(&[0, 1, 2, 3, 4, 5, 6], 0.0));
            assert!(seen.insert(c.current().unwrap().song().unwrap()));
        }
        assert!(!c.draw_song(&[0, 1], 0.0));
        // Without a joker nothing can be drawn, so there is nothing to choose.
        assert!(!c.chooses());
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [1, 0]);
        assert_eq!(c.completed, 0); // Browsing/canceling does not score.
        sing(&mut c, 0, [0, 0]);
        c.draw_song(&[5, 6], 0.0);
        assert_eq!(c.current().unwrap().song(), Some(6));
        sing(&mut c, 1, [0, 0]);
        assert!(!c.draw_song(&[5, 6], 0.0), "both songs were sung");
        assert!(c.draw_song(&[0], 0.0), "skipped in an earlier round");
    }
    #[test]
    fn an_unplayable_song_is_replaced_for_free() {
        let mut c = choosing(2, 2);
        let pool = [0, 1, 2, 3, 4, 5, 6];
        for _ in 0..6 {
            assert!(c.draw_song(&pool, 0.0));
        }
        assert_eq!(c.current().unwrap().jokers, 0);
        let broken = c.current().unwrap().song().unwrap();
        c.discard_song(None);
        assert_eq!(c.completed, 0);
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [1, 0]);
        // Neither this round nor a later one offers the song again.
        for round in 0..2 {
            assert!(c.draw_song(&pool, 0.0));
            assert_ne!(c.current().unwrap().song(), Some(broken));
            sing(&mut c, round, [1, 0]);
        }
        // Without an alternative the pool stays empty.
        let mut c = game(2, 2);
        c.draw_song(&[4], 0.0);
        c.discard_song(None);
        assert!(!c.draw_song(&[4], 0.0));
        assert_eq!(c.current().unwrap().jokers, 5);
    }

    #[test]
    fn a_joker_keeps_the_filter_until_the_next_round() {
        let mut c = choosing(2, 2);
        assert_eq!(c.pool(&[]), [0, 1, 2, 3, 4, 5, 6]);
        // The first choice is free.
        c.change_choice(RoundFocus::Kind, 1);
        c.change_choice(RoundFocus::Value, -1);
        assert_eq!(c.pool(&[]), [4]);
        c.change_choice(RoundFocus::Value, -1);
        assert!(c.draw_song(&c.pool(&[]), 0.0));
        assert_eq!(c.current().unwrap().song(), Some(2));
        assert_eq!(c.current().unwrap().jokers, 5);
        assert_eq!(c.chosen_name(0), "Rock");
        assert!(!c.chooses());
        // Even a stale click cannot change the filter after the draw.
        c.change_choice(RoundFocus::Value, -1);
        assert_eq!(c.current().unwrap().song(), Some(2));
        assert_eq!(c.current().unwrap().jokers, 5);
        assert_eq!(c.chosen_name(0), "Rock", "the song is still from there");
        assert!(c.draw_song(&c.pool(&[]), 0.0));
        assert_eq!(c.current().unwrap().song(), Some(3));
        assert_eq!(c.current().unwrap().jokers, 4);
        assert_eq!(c.chosen_name(0), "Rock");
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [1, 1]);
        sing(&mut c, 0, [1, 0]);
        assert!(c.chooses());
        assert_eq!(c.current().unwrap().choice, [0, 0]);
        assert_eq!(c.chosen_name(1), "");
    }

    #[test]
    fn both_fields_of_the_choice_are_reached_one_after_the_other() {
        use crate::navigation::Direction::{Down, Up};
        let mut c = choosing(2, 2);
        c.navigate_direction(Up);
        assert_eq!(c.focus, RoundFocus::Kind, "all songs have no second field");
        c.accept_choice();
        assert_eq!(c.focus, RoundFocus::Primary);
        c.navigate_direction(Up);
        c.change_choice(c.focus, 1);
        c.navigate_direction(Up);
        assert_eq!(c.focus, RoundFocus::Table);
        for expected in [RoundFocus::Kind, RoundFocus::Value, RoundFocus::Primary] {
            c.navigate_direction(Down);
            assert_eq!(c.focus, expected);
        }
        for expected in [RoundFocus::Value, RoundFocus::Kind, RoundFocus::Table] {
            c.navigate_direction(Up);
            assert_eq!(c.focus, expected);
        }
        c.focus = RoundFocus::Kind;
        c.accept_choice();
        assert_eq!(c.focus, RoundFocus::Value);
        c.accept_choice();
        assert_eq!(c.focus, RoundFocus::Primary);
        c.draw_song(&[0, 1, 2], 0.0);
        assert!(c
            .controls()
            .iter()
            .all(|(f, _)| !matches!(f, RoundFocus::Kind | RoundFocus::Value)));
    }

    #[test]
    fn bounded_setup_and_long_challenges() {
        assert!(Challenge::new(vec![], 1, 0).is_none());
        assert!(Challenge::new(vec![String::new(); 25], 1, 0).is_none());
        for n in [2, 5, 9] {
            assert_eq!(game(n, 99).rounds.len(), 99);
        }
        assert!(Challenge::new(vec![String::new(); 2], 100, 0).is_none());
    }

    #[test]
    fn navigation_never_draws_or_spends_jokers_and_skips_unavailable_actions() {
        let mut c = choosing(2, 2);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Kind);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Table);
        assert_eq!(c.current().unwrap().song(), None);
        assert_eq!(c.current().unwrap().jokers, 5);
        c.draw_song(&[0, 1, 2], 0.0);
        assert_eq!(c.focus, RoundFocus::Primary);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Joker);
        for _ in 0..5 {
            assert!(c.draw_song(&[0, 1, 2, 3, 4, 5], 0.0));
        }
        let song = c.current().unwrap().song();
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Table);
        c.navigate(1);
        assert_eq!(c.focus, RoundFocus::Primary);
        assert_eq!(c.current().unwrap().song(), song);
        assert_eq!(c.current().unwrap().jokers, 0);
        c.presentation_ms = 400.0;
        c.preview_position_ms = Some(8000.0);
        assert!(!c.draw_song(&[0, 1, 2], 0.0));
        assert_eq!(c.presentation_ms, 400.0);
        sing(&mut c, 0, [100, 200]);
        assert_eq!(c.presentation_ms, 0.0);
        assert_eq!(c.preview_position_ms, None);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Kind);
    }

    fn with(n: usize, rounds: usize, options: Options) -> Challenge {
        let names = (0..n).map(|i| format!("Player {i}")).collect();
        Challenge::with_options(names, rounds, 7, options, 20).unwrap()
    }

    #[test]
    fn without_modes_every_round_is_a_normal_duel() {
        let c = game(4, 12);
        assert!(c
            .rounds
            .iter()
            .all(|r| r.mode == Mode::Duel && r.jokers == 5));
        let entrants = c.entrants();
        assert!(entrants.iter().all(|e| e.handicap == 1.0 && !e.last));
    }

    #[test]
    fn a_whole_challenge_with_every_mode() {
        let options = Options {
            modes: Mode::ALL.to_vec(),
            jokers: 4,
            ..Default::default()
        };
        let mut c = with(4, 68, options);
        // Team Singing needs teams.
        let modes: HashSet<_> = c.rounds[..34].iter().map(|r| r.mode).collect();
        assert_eq!(modes.len(), 34);
        assert!(!modes.contains(&Mode::TeamSinging));
        let pool: Vec<_> = (0..128).collect();
        let mut points = 0;
        while !c.finished() {
            let round = c.completed;
            while !c.current().unwrap().ready() {
                assert!(c.draw_song(&pool, 0.3));
            }
            let mode = c.current().unwrap().mode;
            let expected = if mode.medley().is_some() { 0 } else { 4 };
            assert_eq!(c.current().unwrap().jokers, expected, "drawing is free");
            if let Some(plan) = mode.medley() {
                let songs = c.round_songs(&pool);
                assert_eq!(songs.iter().collect::<HashSet<_>>().len(), plan.songs);
                assert_eq!(songs, c.round_songs(&pool), "they do not change");
            }
            let mut referee = crate::rules::Referee::new(mode, &c.entrants(), 20, c.round_seed());
            referee.update(crate::rules::Progress {
                now_ms: 0.0,
                scores: &[6_000 - round as i64, 2_000],
                lines: &[(0, 1.0), (1, 0.2)],
            });
            let verdict = referee.verdict();
            points += match verdict.nobody_won() {
                true => 0,
                false => 2,
            };
            assert_eq!(c.record(round, verdict), Ok(round));
        }
        let standings = c.standings();
        assert_eq!(standings.iter().map(|s| s.points).sum::<usize>(), points);
        for s in &standings {
            assert_eq!(s.played, 34);
            assert_eq!(s.wins + s.draws + s.losses, s.played);
        }
        assert!(c.rounds.iter().all(|r| r.verdict.is_some()));
    }

    #[test]
    fn nobody_gets_points_if_nobody_wins() {
        let mut c = game(2, 2);
        c.draw_song(&[0, 1], 0.0);
        let verdict = Verdict::of_scores(Mode::AtLeast5000, &[4_000, 3_000]);
        assert_eq!(c.record(0, verdict), Ok(0));
        let standings = c.standings();
        assert!(standings.iter().all(|s| s.points == 0 && s.losses == 1));
        // The scores still decide between equal points.
        let [first, second] = pair(&c.rounds[0]);
        assert_eq!((c.rank(first), c.rank(second)), (1, 2));
    }

    #[test]
    fn points_can_follow_the_score_instead_of_the_mode() {
        for (by_score, wins) in [(false, [0, 1]), (true, [1, 0])] {
            let options = Options {
                points_by_score: by_score,
                ..Default::default()
            };
            let mut c = with(2, 2, options);
            c.draw_song(&[0, 1], 0.0);
            let verdict = Verdict::of_scores(Mode::AtMost3000, &[4_000, 2_000]);
            assert_eq!(c.record(0, verdict), Ok(0));
            let standings = c.standings();
            assert_eq!(pair(&c.rounds[0]).map(|p| standings[p].wins), wins);
        }
    }

    #[test]
    fn hits_count_a_thousand_each_in_the_table() {
        let mut c = game(2, 2);
        c.draw_song(&[0, 1], 0.0);
        let verdict = Verdict {
            mode: Mode::PitchPerfect,
            winners: vec![true, false],
            ranks: vec![1, 2],
            scores: vec![10_000, 3_000],
            marks: Some(vec![12, 3]),
            strengths: vec![Some(12), Some(3)],
            unchanged: true,
        };
        assert_eq!(c.record(0, verdict), Ok(0));
        let [first, _] = pair(&c.rounds[0]);
        assert_eq!(c.standings()[first].scored, 10_000);
        assert_eq!(
            c.rounds[0].verdict.as_ref().unwrap().marks,
            Some(vec![12, 3])
        );
    }

    #[test]
    fn the_handicap_and_the_table_reach_the_next_round() {
        let options = Options {
            handicap: true,
            ..Default::default()
        };
        let mut c = with(2, 4, options);
        assert!(c.entrants().iter().all(|e| e.handicap == 1.0 && !e.last));
        c.people[0].average = Some(8_000.0);
        c.people[1].average = Some(4_500.0);
        c.draw_song(&[0, 1], 0.0);
        let winner = pair(&c.rounds[0])[0];
        sing(&mut c, 0, [6_000, 5_000]);
        let players = pair(c.current().unwrap());
        for (side, entrant) in c.entrants().iter().enumerate() {
            let better = players[side] == 0;
            assert!((entrant.handicap - if better { 0.8 } else { 1.0 }).abs() < 1e-9);
            assert_eq!(entrant.last, players[side] != winner);
            assert_eq!(entrant.jokers, if side == 0 { 5 } else { 0 });
        }
    }

    #[test]
    fn a_chosen_source_leaves_no_folder_to_choose() {
        let options = Options {
            source: Source::Folder("Pop".into()),
            jokers: 0,
            ..Default::default()
        };
        let mut c = with(2, 2, options);
        assert!(!c.chooses());
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [0, 0]);
        c.navigate(1);
        assert_eq!(c.focus, RoundFocus::Table);
        // Without jokers the first song is the only one.
        assert!(c.draw_song(&[0, 1, 2], 0.0));
        assert!(!c.draw_song(&[0, 1, 2], 0.0));
    }
}
