//! Headless Challenge: rotating two-microphone duels and standings.
use crate::contest::{Choice, Deck, Options, Shelf, Songs};
use crate::rules::{Conditions, Entrant, Mode, Verdict};

pub const MAX_PARTICIPANTS: usize = 9;
pub const MAX_ROUNDS: usize = 99;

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
}

impl Setup {
    pub fn new(saved: &[String]) -> Self {
        let mut players = crate::PlayerSelectState::new(saved);
        players.max_players = MAX_PARTICIPANTS;
        players.names.resize(MAX_PARTICIPANTS, String::new());
        for (slot, name) in players.names.iter_mut().zip(saved) {
            *slot = name.clone();
        }
        players.num_players = saved.len().clamp(2, MAX_PARTICIPANTS);
        let rounds = players.num_players * (players.num_players - 1);
        Self { players, rounds }
    }

    /// The button for the rules of the Challenge, behind Start and Back.
    pub fn options_focus(&self) -> usize {
        self.players.start_focus() + 2
    }

    pub fn change_count(&mut self, delta: i32) {
        self.players.num_players =
            (self.players.num_players as i32 + delta - 2).rem_euclid(8) as usize + 2;
        self.players.editing = self.players.editing.min(self.players.num_players - 1);
        self.rounds = self.players.num_players * (self.players.num_players - 1);
    }

    pub fn change_rounds(&mut self, delta: i32) {
        self.rounds = (self.rounds as i32 + delta).clamp(1, MAX_ROUNDS as i32) as usize;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Standing {
    pub name: String,
    pub played: usize,
    pub wins: usize,
    pub draws: usize,
    pub losses: usize,
    pub points: usize,
    pub scored: i64,
    pub conceded: i64,
}

#[derive(Clone, Debug)]
pub struct Round {
    /// Roster indices; the first participant chooses the song and uses mic 1.
    pub players: [usize; 2],
    pub song: Option<usize>,
    pub scores: Option<[i64; 2]>,
    pub jokers: usize,
    /// Places in [`Challenge::choices`] and in its shelves. At first all songs.
    pub choice: [usize; 2],
    /// The ones that the last song was drawn from.
    pub drawn_from: [usize; 2],
    pub mode: Mode,
    /// How the round ended, with the hits of a mode that counts them.
    pub verdict: Option<Verdict>,
    /// All drawn songs. `song` is the last one; only a medley has more.
    pub songs: Songs,
}

impl Round {
    /// Every song is drawn that the round needs to start.
    pub fn ready(&self) -> bool {
        self.song.is_some() && self.songs.complete(self.mode)
    }
}

pub struct Challenge {
    pub standings: Vec<Standing>,
    pub rounds: Vec<Round>,
    pub completed: usize,
    pub focus: RoundFocus,
    /// Presentation only; never used by scheduling, media or scoring.
    pub presentation_ms: f64,
    /// Smoothed visual snapshot of the preview audio clock; absent while loading.
    pub preview_position_ms: Option<f64>,
    pub options: Options,
    /// What the songs of a round can be chosen by. Empty if the source is chosen for
    /// the whole Challenge.
    pub choices: Vec<Choice>,
    /// Average of the latest results of every participant, if there are enough.
    pub averages: Vec<Option<f64>>,
    seed: u64,
    deck: Deck,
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

    pub fn new(names: Vec<String>, count: usize, seed: usize) -> Option<Self> {
        Self::with_options(names, count, seed, Options::default(), 0)
    }

    /// `medley_songs` is the number of songs of the source that have a section
    /// for a medley.
    pub fn with_options(
        names: Vec<String>,
        count: usize,
        seed: usize,
        options: Options,
        medley_songs: usize,
    ) -> Option<Self> {
        let n = names.len();
        if !(2..=MAX_PARTICIPANTS).contains(&n) || !(1..=MAX_ROUNDS).contains(&count) {
            return None;
        }
        // Circle schedule: every unordered pairing once per leg, with byes for
        // odd rosters. The return leg reverses microphone/song-choice roles.
        let mut ring: Vec<_> = (0..n).map(Some).collect();
        ring.rotate_left(seed % n);
        if n % 2 == 1 {
            ring.push(None);
        }
        let mut leg = Vec::new();
        for day in 0..ring.len() - 1 {
            for slot in 0..ring.len() / 2 {
                if let (Some(a), Some(b)) = (ring[slot], ring[ring.len() - 1 - slot]) {
                    leg.push(if (day + slot) % 2 == 0 {
                        [a, b]
                    } else {
                        [b, a]
                    });
                }
            }
            ring[1..].rotate_right(1);
        }
        let season: Vec<_> = leg
            .iter()
            .copied()
            .chain(leg.iter().map(|p| [p[1], p[0]]))
            .collect();
        let pairs = if options.drawn_pairs {
            crate::contest::draw_pairs(n, count, seed as u64)
        } else {
            (0..count).map(|i| season[i % season.len()]).collect()
        };
        let with = Conditions {
            singers: 2,
            team_size: 1,
            jokers: options.jokers,
            medley_songs,
        };
        let modes = options.draw_modes(with, count, seed as u64);
        let rounds = pairs
            .into_iter()
            .zip(modes)
            .map(|(players, mode)| Round {
                players,
                song: None,
                scores: None,
                jokers: options.jokers,
                choice: [0; 2],
                drawn_from: [0; 2],
                mode,
                verdict: None,
                songs: Songs::default(),
            })
            .collect();
        Some(Self {
            averages: vec![None; n],
            seed: seed as u64,
            options,
            choices: Vec::new(),
            deck: Deck::default(),
            standings: names
                .into_iter()
                .map(|name| Standing {
                    name,
                    ..Default::default()
                })
                .collect(),
            rounds,
            completed: 0,
            focus: RoundFocus::Primary,
            presentation_ms: 0.0,
            preview_position_ms: None,
        })
    }

    pub fn current(&self) -> Option<&Round> {
        self.rounds.get(self.completed)
    }
    pub fn finished(&self) -> bool {
        self.completed == self.rounds.len()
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
            if self.kind().is_some_and(|kind| kind.shelves.len() > 1) {
                actions.push(RoundFocus::Value);
            }
        }
        if round.ready() && round.jokers > 0 {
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
            RoundFocus::Kind => [80.0, 306.0, 370.0, 46.0],
            RoundFocus::Value => [470.0, 306.0, 730.0, 46.0],
            RoundFocus::Joker => [265.0, 602.0, 345.0, 52.0],
            RoundFocus::Table => [962.0, 67.0, 238.0, 46.0],
            RoundFocus::Primary => [
                if self.current().is_some_and(|r| r.ready() && r.jokers > 0) {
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

    /// The players choose where the song of their round comes from, unless that is
    /// decided for the whole Challenge or a medley needs many songs. After the first
    /// draw it is worth something only with a joker: whoever wants a song from
    /// somewhere else has to draw again.
    pub fn chooses(&self) -> bool {
        let open = |r: &Round| r.mode.medley().is_none() && (r.song.is_none() || r.jokers > 0);
        self.choices.len() > 1 && self.current().is_some_and(open)
    }

    /// By what the songs of this round are chosen.
    pub fn kind(&self) -> Option<&Choice> {
        self.choices.get(self.current()?.choice[0])
    }

    /// The songs that this round is drawn from; none if the source decides it.
    pub fn shelf(&self) -> Option<&Shelf> {
        let round = self.current().filter(|r| r.mode.medley().is_none())?;
        self.kind()?.shelves.get(round.choice[1])
    }

    /// The next field after this one is chosen: at last the button that draws.
    pub fn accept_choice(&mut self) {
        let several = self.kind().is_some_and(|kind| kind.shelves.len() > 1);
        self.focus = match self.focus {
            RoundFocus::Kind if several => RoundFocus::Value,
            _ if self.current().is_some_and(Round::ready) => RoundFocus::Joker,
            _ => RoundFocus::Primary,
        };
    }

    /// What the song of this round was chosen by; empty without a choice.
    pub fn chosen_name(&self, round: usize) -> &str {
        let name = self.rounds.get(round).and_then(|round| {
            let [kind, shelf] = round.drawn_from;
            Some(self.choices.get(kind)?.shelves.get(shelf)?.name.as_str())
        });
        name.unwrap_or_default()
    }

    /// Another kind, or another one of its shelves.
    pub fn change_choice(&mut self, field: RoundFocus, delta: i32) {
        if !self.chooses() || delta == 0 {
            return;
        }
        let shelves = self.kind().map_or(0, |kind| kind.shelves.len());
        let kinds = self.choices.len();
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return;
        };
        let turn = |value: usize, count: usize| {
            (value as i64 + i64::from(delta)).rem_euclid(count.max(1) as i64) as usize
        };
        round.choice = match field {
            RoundFocus::Kind => [turn(round.choice[0], kinds), 0],
            RoundFocus::Value => [round.choice[0], turn(round.choice[1], shelves)],
            _ => return,
        };
    }

    /// The songs of the next draw.
    pub fn pool(&self, library: &[rsing_library::SongIndexEntry]) -> Vec<usize> {
        let source = &self.options.source;
        if self.current().is_some_and(|r| r.mode.medley().is_some()) {
            return source.medley_pool(library, None, self.options.medley_tagged);
        }
        match self.shelf() {
            Some(shelf) => shelf.songs.clone(),
            None => source.pool(library, None),
        }
    }

    /// Whether a song can be asked for: the first one is free, and another one
    /// needs a joker of this round.
    pub fn may_draw(&self) -> bool {
        self.current()
            .is_some_and(|round| !round.ready() || round.jokers > 0)
    }

    /// First proposal is free; subsequent draws spend a joker. Played songs
    /// and already offered alternatives are exhausted before either repeats.
    pub fn draw_song(&mut self, pool: &[usize], random: f64) -> bool {
        if !self.may_draw() {
            return false;
        }
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return false;
        };
        let spends = round.ready();
        if !round.songs.draw(round.mode, &mut self.deck, pool, random) {
            return false;
        }
        if spends {
            round.jokers -= 1;
        }
        round.song = round.songs.drawn.last().copied();
        round.drawn_from = round.choice;
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
        true
    }

    /// Take back a drawn song that cannot be played. The players are not to
    /// blame: the next draw is free, and they may choose another shelf.
    pub fn discard_song(&mut self) {
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return;
        };
        let last = round.songs.drawn.last().copied();
        self.deck.discard(last);
        round.songs.remove(last);
        round.song = round.songs.drawn.last().copied();
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
    }

    /// All songs of a medley round, with its surprises.
    pub fn medley_songs(&mut self, pool: &[usize]) -> Vec<usize> {
        let mut rng = crate::rules::seeded(self.round_seed());
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return Vec::new();
        };
        round.songs.medley(round.mode, pool, &self.deck, &mut rng)
    }

    /// Chance inside of the round that is sung next.
    pub fn round_seed(&self) -> u64 {
        self.seed
            .wrapping_mul(1_000)
            .wrapping_add(self.completed as u64)
    }

    /// What the rules know of the two singers before their round.
    pub fn entrants(&self) -> Vec<Entrant> {
        let Some(round) = self.current() else {
            return Vec::new();
        };
        let averages = round
            .players
            .map(|p| self.averages.get(p).copied().flatten());
        let handicap = if self.options.handicap {
            crate::rules::handicap(&averages)
        } else {
            vec![1.0; 2]
        };
        let entrant = |side: usize| Entrant {
            // They belong to the one who chooses the song.
            jokers: if side == 0 { round.jokers } else { 0 },
            last: self.alone_last(round.players[side]),
            handicap: handicap[side],
            members: 1,
        };
        vec![entrant(0), entrant(1)]
    }

    fn alone_last(&self, index: usize) -> bool {
        // Two who share the last place have a better rank than that.
        self.completed > 0 && self.rank(index) == self.standings.len()
    }

    /// Take back one song of a medley that cannot be played.
    pub fn discard_excerpt(&mut self, song: Option<usize>) {
        if let Some(round) = self.rounds.get_mut(self.completed) {
            self.deck.discard(song);
            round.songs.remove(song);
            round.song = round.songs.drawn.last().copied();
        }
        self.focus = RoundFocus::Primary;
    }

    /// Record the scores of a normal duel.
    pub fn record(&mut self, expected_round: usize, scores: [i64; 2]) -> bool {
        self.record_verdict(expected_round, Verdict::of_scores(Mode::Duel, &scores))
    }

    /// Record only the expected, completed round. Retries and duplicate EOF
    /// notifications cannot award points twice. Aborts never call this method,
    /// unless the options say that they count.
    pub fn record_verdict(&mut self, expected_round: usize, verdict: Verdict) -> bool {
        if expected_round != self.completed {
            return false;
        }
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return false;
        };
        let (Some(_), &[first, second]) = (round.song, &verdict.scores[..]) else {
            return false;
        };
        let scores = [first, second];
        round.scores = Some(scores);
        let won = if self.options.points_by_score {
            let best = first.max(second);
            scores.map(|score| score == best)
        } else {
            [0, 1].map(|side| verdict.winners.get(side) == Some(&true))
        };
        for side in 0..2 {
            let row = &mut self.standings[round.players[side]];
            row.played += 1;
            row.scored += scores[side];
            row.conceded += scores[1 - side];
            match (won[side], won[1 - side]) {
                (true, false) => {
                    row.wins += 1;
                    row.points += 2;
                }
                (true, true) => {
                    row.draws += 1;
                    row.points += 1;
                }
                // Nobody has reached the goal of the mode: nobody gets points.
                (false, _) => row.losses += 1,
            }
        }
        self.deck.play(round.songs.all());
        round.verdict = Some(verdict);
        self.completed += 1;
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
        true
    }

    /// Stable registration order breaks presentation ties only; equal points
    /// and score differences share a rank and can share the win.
    pub fn order(&self) -> Vec<usize> {
        let mut order: Vec<_> = (0..self.standings.len()).collect();
        order.sort_by_key(|&i| {
            let p = &self.standings[i];
            (
                std::cmp::Reverse(p.points),
                std::cmp::Reverse(p.scored - p.conceded),
            )
        });
        order
    }

    pub fn rank(&self, index: usize) -> usize {
        let p = &self.standings[index];
        1 + self
            .standings
            .iter()
            .filter(|q| (q.points, q.scored - q.conceded) > (p.points, p.scored - p.conceded))
            .count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contest::Source;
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
                let [a, b] = round.players;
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
                    let mut p = r.players;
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
        assert!(!c.record(0, [100, 0]));
        c.draw_song(&[0, 1, 2], 0.0);
        let [winner, loser] = c.current().unwrap().players;
        assert!(c.record(0, [8000, 6000]));
        assert!(!c.record(0, [8000, 6000]));
        assert_eq!(c.standings[winner].points, 2);
        assert_eq!(c.standings[loser].losses, 1);
        c.draw_song(&[0, 1, 2], 0.0);
        assert!(c.record(1, [8000, 6000]));
        assert_eq!(c.rank(winner), 1);
        assert_eq!(c.rank(loser), 1);
        c.draw_song(&[0, 1, 2], 0.0);
        c.record(2, [5000, 5000]);
        assert!(c.finished());
        assert!(c.standings.iter().all(|s| s.points == 3 && s.draws == 1));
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
            assert!(seen.insert(c.current().unwrap().song.unwrap()));
        }
        assert!(!c.draw_song(&[0, 1], 0.0));
        // Without a joker nothing can be drawn, so there is nothing to choose.
        assert!(!c.chooses());
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [1, 0]);
        assert_eq!(c.completed, 0); // Browsing/canceling does not score.
        c.record(0, [0, 0]);
        c.draw_song(&[5, 6], 0.0);
        assert_eq!(c.current().unwrap().song, Some(6));
        c.record(1, [0, 0]);
        assert!(c.draw_song(&[5, 6], 0.0)); // Finite exhausted pool resets.
    }
    #[test]
    fn an_unplayable_song_is_replaced_for_free() {
        let mut c = choosing(2, 2);
        for _ in 0..6 {
            c.draw_song(&[0, 1, 2], 0.0);
        }
        assert_eq!(c.current().unwrap().jokers, 0);
        let broken = c.current().unwrap().song.unwrap();
        c.discard_song();
        assert_eq!(c.completed, 0);
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [1, 0]);
        // Neither this round nor a later one offers the song again.
        for round in 0..2 {
            assert!(c.draw_song(&[0, 1, 2], 0.0));
            assert_ne!(c.current().unwrap().song, Some(broken));
            c.record(round, [1, 0]);
        }
        // Without an alternative it gets another chance instead of no song.
        let mut c = game(2, 2);
        c.draw_song(&[4], 0.0);
        c.discard_song();
        assert!(c.draw_song(&[4], 0.0));
        assert_eq!(c.current().unwrap().jokers, 5);
    }

    #[test]
    fn a_joker_pays_for_a_song_from_somewhere_else() {
        let mut c = choosing(2, 2);
        assert_eq!(c.pool(&[]), [0, 1, 2, 3, 4, 5, 6]);
        // The first choice is free.
        c.change_choice(RoundFocus::Kind, 1);
        c.change_choice(RoundFocus::Value, -1);
        assert_eq!(c.pool(&[]), [4]);
        c.change_choice(RoundFocus::Value, -1);
        assert!(c.draw_song(&c.pool(&[]), 0.0));
        assert_eq!(c.current().unwrap().song, Some(2));
        assert_eq!(c.current().unwrap().jokers, 5);
        assert_eq!(c.chosen_name(0), "Rock");
        // Looking around costs nothing and leaves the song.
        c.change_choice(RoundFocus::Value, -1);
        assert_eq!(c.current().unwrap().song, Some(2));
        assert_eq!(c.current().unwrap().jokers, 5);
        assert_eq!(c.chosen_name(0), "Rock", "the song is still from there");
        // The draw costs a joker, from the same shelf or from another one.
        assert!(c.draw_song(&c.pool(&[]), 0.0));
        assert!([0, 1].contains(&c.current().unwrap().song.unwrap()));
        assert_eq!(c.current().unwrap().jokers, 4);
        assert_eq!(c.chosen_name(0), "Pop");
        // Another kind begins with its first shelf, and the next round with all songs.
        c.change_choice(RoundFocus::Kind, 1);
        assert_eq!(c.current().unwrap().choice, [0, 0]);
        c.record(0, [1, 0]);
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
        // With a song, a new choice is there to draw again.
        c.draw_song(&[0, 1, 2], 0.0);
        c.focus = RoundFocus::Value;
        c.accept_choice();
        assert_eq!(c.focus, RoundFocus::Joker);
    }

    #[test]
    fn bounded_setup_and_long_challenges() {
        assert!(Challenge::new(vec![], 1, 0).is_none());
        assert!(Challenge::new(vec![String::new(); 10], 1, 0).is_none());
        for n in 2..=9 {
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
        assert_eq!(c.current().unwrap().song, None);
        assert_eq!(c.current().unwrap().jokers, 5);
        c.draw_song(&[0, 1, 2], 0.0);
        assert_eq!(c.focus, RoundFocus::Primary);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Joker);
        for _ in 0..5 {
            c.draw_song(&[0, 1, 2], 0.0);
        }
        let song = c.current().unwrap().song;
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Table);
        c.navigate(1);
        assert_eq!(c.focus, RoundFocus::Primary);
        assert_eq!(c.current().unwrap().song, song);
        assert_eq!(c.current().unwrap().jokers, 0);
        c.presentation_ms = 400.0;
        c.preview_position_ms = Some(8000.0);
        assert!(!c.draw_song(&[0, 1, 2], 0.0));
        assert_eq!(c.presentation_ms, 400.0);
        c.record(0, [100, 200]);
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
        let pool: Vec<_> = (0..40).collect();
        let mut points = 0;
        while !c.finished() {
            let round = c.completed;
            while !c.current().unwrap().ready() {
                assert!(c.draw_song(&pool, 0.3));
            }
            let mode = c.current().unwrap().mode;
            assert_eq!(c.current().unwrap().jokers, 4, "drawing is free");
            if let Some(plan) = mode.medley() {
                let songs = c.medley_songs(&pool);
                assert_eq!(songs.iter().collect::<HashSet<_>>().len(), plan.songs);
                assert_eq!(songs, c.medley_songs(&pool), "they do not change");
            }
            let mut referee = crate::rules::Referee::new(mode, &c.entrants(), 20, c.round_seed());
            referee.update(crate::rules::Progress {
                now_ms: 0.0,
                scores: &[6_000 - round as i64, 2_000],
                lines: &[(0, 1.0), (1, 0.2)],
            });
            let verdict = referee.verdict();
            points += match verdict.winners.iter().filter(|won| **won).count() {
                0 => 0,
                _ => 2,
            };
            assert!(c.record_verdict(round, verdict));
        }
        assert_eq!(c.standings.iter().map(|s| s.points).sum::<usize>(), points);
        for s in &c.standings {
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
        assert!(c.record_verdict(0, verdict));
        assert!(c.standings.iter().all(|s| s.points == 0 && s.losses == 1));
        // The scores still decide between equal points.
        let [first, second] = c.rounds[0].players;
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
            c.record_verdict(0, verdict);
            let players = c.rounds[0].players;
            assert_eq!(players.map(|p| c.standings[p].wins), wins);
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
        c.record_verdict(0, verdict);
        let [first, _] = c.rounds[0].players;
        assert_eq!(c.standings[first].scored, 10_000);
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
        c.averages = vec![Some(8_000.0), Some(4_500.0)];
        c.draw_song(&[0, 1], 0.0);
        let winner = c.rounds[0].players[0];
        c.record(0, [6_000, 5_000]);
        let players = c.current().unwrap().players;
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
