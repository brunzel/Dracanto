//! Headless Challenge tournament: rotating two-microphone duels and standings.
use std::collections::HashSet;

pub const MAX_PARTICIPANTS: usize = 9;
pub const MAX_ROUNDS: usize = 99;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RoundFocus {
    Category,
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
    pub category: usize,
    offered: HashSet<usize>,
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
    played_songs: HashSet<usize>,
    broken_songs: HashSet<usize>,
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
        let rounds = (0..count)
            .map(|i| Round {
                players: season[i % season.len()],
                song: None,
                scores: None,
                jokers: 5,
                category: 0,
                offered: HashSet::new(),
            })
            .collect();
        Some(Self {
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
            played_songs: HashSet::new(),
            broken_songs: HashSet::new(),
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
        let mut actions = Vec::with_capacity(4);
        if round.song.is_none() {
            actions.push(RoundFocus::Category);
        } else if round.jokers > 0 {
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
        let controls = self.controls();
        let Some(index) = controls.iter().position(|(focus, _)| *focus == self.focus) else {
            return;
        };
        let rects: Vec<_> = controls.iter().map(|(_, rect)| *rect).collect();
        self.focus = controls[crate::navigation::neighbor(&rects, index, direction)].0;
    }

    pub fn control_bounds(&self, focus: RoundFocus) -> [f32; 4] {
        match focus {
            RoundFocus::Category => [150.0, 306.0, 980.0, 46.0],
            RoundFocus::Joker => [265.0, 602.0, 345.0, 52.0],
            RoundFocus::Table => [962.0, 67.0, 238.0, 46.0],
            RoundFocus::Primary => [
                if self
                    .current()
                    .is_some_and(|r| r.song.is_some() && r.jokers > 0)
                {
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

    /// Category stays locked after the first draw, including retries/aborts.
    pub fn change_category(&mut self, delta: i32, count: usize) {
        if let Some(round) = self.rounds.get_mut(self.completed) {
            if round.song.is_none() && count > 0 {
                round.category =
                    (round.category as i64 + delta as i64).rem_euclid(count as i64) as usize;
            }
        }
    }

    /// First proposal is free; subsequent draws spend a joker. Played songs
    /// and already offered alternatives are exhausted before either repeats.
    pub fn draw_song(&mut self, pool: &[usize], random: f64) -> bool {
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return false;
        };
        if pool.is_empty() || (round.song.is_some() && round.jokers == 0) {
            return false;
        }
        // If nothing else is left, try again: a network folder may be back.
        if pool.iter().all(|i| self.broken_songs.contains(i)) {
            self.broken_songs.retain(|i| !pool.contains(i));
        }
        let pool: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.broken_songs.contains(i))
            .collect();
        if pool.iter().all(|i| self.played_songs.contains(i)) {
            for i in &pool {
                self.played_songs.remove(i);
            }
        }
        let eligible: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.played_songs.contains(i))
            .collect();
        if eligible.len() == 1 && round.song == Some(eligible[0]) {
            return false;
        }
        let mut candidates: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|i| !round.offered.contains(i))
            .collect();
        if candidates.is_empty() {
            round.offered.clear();
            candidates = eligible;
            if candidates.len() > 1 {
                candidates.retain(|i| Some(*i) != round.song);
            }
        }
        if round.song.is_some() {
            round.jokers -= 1;
        }
        let pick =
            ((random.clamp(0.0, 1.0) * candidates.len() as f64) as usize).min(candidates.len() - 1);
        let song = candidates[pick];
        round.song = Some(song);
        round.offered.insert(song);
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
        true
    }

    /// Take back a drawn song that cannot be played. The players are not to
    /// blame: the next draw is free, and they may choose another category.
    pub fn discard_song(&mut self) {
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return;
        };
        self.broken_songs.extend(round.song.take());
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
    }

    /// Record only the expected, completed round. Retries and duplicate EOF
    /// notifications cannot award points twice. Aborts never call this method.
    pub fn record(&mut self, expected_round: usize, scores: [i64; 2]) -> bool {
        if expected_round != self.completed {
            return false;
        }
        let Some(round) = self.rounds.get_mut(self.completed) else {
            return false;
        };
        let Some(song) = round.song else {
            return false;
        };
        let scores = scores.map(|s| s.clamp(0, 10_000));
        round.scores = Some(scores);
        for side in 0..2 {
            let row = &mut self.standings[round.players[side]];
            row.played += 1;
            row.scored += scores[side];
            row.conceded += scores[1 - side];
            match scores[side].cmp(&scores[1 - side]) {
                std::cmp::Ordering::Greater => {
                    row.wins += 1;
                    row.points += 2;
                }
                std::cmp::Ordering::Equal => {
                    row.draws += 1;
                    row.points += 1;
                }
                std::cmp::Ordering::Less => row.losses += 1,
            }
        }
        self.played_songs.insert(song);
        self.completed += 1;
        self.focus = RoundFocus::Primary;
        self.presentation_ms = 0.0;
        self.preview_position_ms = None;
        true
    }

    /// Stable registration order breaks presentation ties only; equal points
    /// and score differences share a rank and can share the tournament win.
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
    fn jokers_pool_exhaustion_and_category_lock() {
        let mut c = game(3, 3);
        assert!(!c.draw_song(&[], 0.0));
        c.change_category(1, 3);
        let mut seen = HashSet::new();
        for _ in 0..6 {
            assert!(c.draw_song(&[0, 1, 2, 3, 4, 5, 6], 0.0));
            assert!(seen.insert(c.current().unwrap().song.unwrap()));
        }
        assert!(!c.draw_song(&[0, 1], 0.0));
        c.change_category(1, 3);
        assert_eq!(c.current().unwrap().category, 1);
        assert_eq!(c.completed, 0); // Browsing/canceling does not score.
        c.record(0, [0, 0]);
        c.draw_song(&[5, 6], 0.0);
        assert_eq!(c.current().unwrap().song, Some(6));
        c.record(1, [0, 0]);
        assert!(c.draw_song(&[5, 6], 0.0)); // Finite exhausted pool resets.
    }
    #[test]
    fn an_unplayable_song_is_replaced_for_free() {
        let mut c = game(2, 2);
        for _ in 0..6 {
            c.draw_song(&[0, 1, 2], 0.0);
        }
        assert_eq!(c.current().unwrap().jokers, 0);
        let broken = c.current().unwrap().song.unwrap();
        c.discard_song();
        assert_eq!(c.completed, 0);
        c.change_category(1, 3);
        assert_eq!(c.current().unwrap().category, 1);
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
    fn bounded_setup_and_long_tournaments() {
        assert!(Challenge::new(vec![], 1, 0).is_none());
        assert!(Challenge::new(vec![String::new(); 10], 1, 0).is_none());
        for n in 2..=9 {
            assert_eq!(game(n, 99).rounds.len(), 99);
        }
        assert!(Challenge::new(vec![String::new(); 2], 100, 0).is_none());
    }

    #[test]
    fn navigation_never_draws_or_spends_jokers_and_skips_unavailable_actions() {
        let mut c = game(2, 2);
        c.navigate(-1);
        assert_eq!(c.focus, RoundFocus::Category);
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
        assert_eq!(c.focus, RoundFocus::Category);
    }
}
