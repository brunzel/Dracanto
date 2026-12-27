//! Presentation-only performance events. The scoring engine remains authoritative.
//! Notes and lines are observed once, after the microphone's delayed scoring
//! window closes, so nothing shown here is ever taken back.

use rsing_library::LinePraise;
use rsing_platform::mic::MAX_PLAYERS;
use rsing_scoring::LineProgress;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Hit,
    Perfect,
    Golden,
    Streak,
    /// A whole line has been decided.
    Line(LineGrade),
    /// A held note swings the way singers mean it.
    Vibrato,
    /// The stored best score of this song is beaten.
    Record,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum LineGrade {
    /// No comment: a weak line must not discourage anybody.
    Quiet,
    Almost,
    Good,
    Great,
    Perfect,
    Flawless,
}

impl LineGrade {
    /// Grade of the earned share of a line. `Perfect` needs what earns the full
    /// line bonus.
    pub fn from_coverage(coverage: f64) -> Self {
        match coverage {
            c if c >= 0.995 => Self::Flawless,
            c if c >= 0.9 => Self::Perfect,
            c if c >= 0.75 => Self::Great,
            c if c >= 0.5 => Self::Good,
            c if c >= 0.3 => Self::Almost,
            _ => Self::Quiet,
        }
    }
}

/// A decided note as the singer performed it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sung {
    pub note: usize,
    pub pitch: f64,
    pub hit: bool,
    pub coverage: f64,
    pub golden: bool,
    /// Held long enough to be worth a word.
    pub long: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct HitEvent {
    pub player: usize,
    pub note: usize,
    pub pitch: f64,
    pub kind: HitKind,
    pub streak: usize,
    /// Share of the note or line that was hit.
    pub coverage: f64,
    pub age_ms: f64,
    pub animated: bool,
}

/// The one message a player sees at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Message {
    pub kind: HitKind,
    pub streak: usize,
    /// Points of a finished line, shown beside the word.
    pub points: i64,
    pub age_ms: f64,
}

impl Message {
    /// How long the word stands before it goes.
    pub const HOLD_MS: f64 = 1_020.0;
    pub const FADE_MS: f64 = 260.0;

    fn rank(&self) -> u8 {
        match self.kind {
            HitKind::Hit => 0,
            HitKind::Vibrato => 1,
            HitKind::Perfect => 2,
            HitKind::Golden => 3,
            HitKind::Line(_) => 4,
            HitKind::Streak => 5,
            HitKind::Record => 6,
        }
    }

    /// Size of the word: it pops up and settles.
    pub fn scale(&self) -> f32 {
        const POP_MS: f64 = 160.0;
        if self.age_ms < POP_MS {
            0.7 + 0.4 * crate::motion::ease(self.age_ms / POP_MS)
        } else {
            1.1 - 0.1 * crate::motion::ease((self.age_ms - POP_MS) / POP_MS)
        }
    }

    pub fn alpha(&self) -> f32 {
        let shown = (self.age_ms / 90.0).min(1.0);
        let gone = (self.age_ms - Self::HOLD_MS) / Self::FADE_MS;
        (shown * (1.0 - gone.clamp(0.0, 1.0))) as f32
    }
}

/// The bonus of a finished line on its way from the message to the score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flight {
    pub player: usize,
    pub bonus: f64,
    /// Negative while it still waits beside the word.
    pub age_ms: f64,
}

impl Flight {
    pub const DURATION_MS: f64 = 450.0;

    /// Way covered so far, accelerating towards the score.
    pub fn progress(&self) -> f32 {
        ((self.age_ms / Self::DURATION_MS).clamp(0.0, 1.0) as f32).powi(2)
    }
}

/// A line of which every note was hit in full: its stars fly apart.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBurst {
    pub player: usize,
    /// Counted in the voice of the player.
    pub line: usize,
    pub age_ms: f64,
}

impl LineBurst {
    pub const DURATION_MS: f64 = 1_900.0;
}

/// A note counts as hit in full from this share of its length on.
pub const FULL_NOTE: f64 = 0.95;
pub const EVENT_LIFETIME_MS: f64 = 1100.0;
pub const MAX_EVENTS: usize = 4 * MAX_PLAYERS;
const MAX_FLIGHTS: usize = 16;

#[derive(Debug)]
pub struct PerformanceFeedback {
    seen: std::collections::HashSet<(usize, usize)>,
    seen_lines: std::collections::HashSet<(usize, usize)>,
    pub streaks: [usize; MAX_PLAYERS],
    pub displayed_scores: [f64; MAX_PLAYERS],
    /// Time since the last bonus reached the score.
    landed_ms: [f64; MAX_PLAYERS],
    events: Vec<HitEvent>,
    messages: [Option<Message>; MAX_PLAYERS],
    flights: Vec<Flight>,
    bursts: Vec<LineBurst>,
    /// A note of the running line was not hit in full.
    flawed: [bool; MAX_PLAYERS],
    reduced: bool,
    /// Which finished lines get a word.
    pub praise: LinePraise,
    /// A streak gets a word. Otherwise the note that completes it has its own.
    pub say_streaks: bool,
}

impl Default for PerformanceFeedback {
    fn default() -> Self {
        Self {
            seen: Default::default(),
            seen_lines: Default::default(),
            streaks: [0; MAX_PLAYERS],
            displayed_scores: [0.0; MAX_PLAYERS],
            landed_ms: [f64::INFINITY; MAX_PLAYERS],
            events: Vec::new(),
            messages: [None; MAX_PLAYERS],
            flights: Vec::new(),
            bursts: Vec::new(),
            flawed: [false; MAX_PLAYERS],
            reduced: false,
            praise: LinePraise::Good,
            say_streaks: true,
        }
    }
}

impl PerformanceFeedback {
    /// The caller supplies final coverage after input latency.
    pub fn observe(&mut self, player: usize, sung: Sung) {
        if player >= MAX_PLAYERS || !self.seen.insert((player, sung.note)) {
            return;
        }
        self.flawed[player] |= sung.coverage < FULL_NOTE;
        if !sung.hit {
            self.streaks[player] = 0;
            return;
        }
        self.streaks[player] += 1;
        let plain = if sung.golden {
            HitKind::Golden
        } else if sung.coverage >= FULL_NOTE {
            HitKind::Perfect
        } else {
            HitKind::Hit
        };
        let streak = self.streaks[player].is_multiple_of(10);
        let shown = if streak { HitKind::Streak } else { plain };
        self.push(player, sung.note, sung.pitch, shown, sung.coverage);
        let kind = if self.say_streaks { shown } else { plain };
        // A word for every well sung syllable would be chatter.
        if kind != HitKind::Hit && (kind != HitKind::Perfect || sung.long) {
            self.say(player, kind, 0);
        }
    }

    /// Answer once to a finished line. `pitch` is where its effect appears.
    pub fn observe_line(&mut self, player: usize, line: usize, pitch: f64, result: LineProgress) {
        if player >= MAX_PLAYERS || !self.seen_lines.insert((player, line)) {
            return;
        }
        if !std::mem::take(&mut self.flawed[player]) {
            // The next line may be over before the stars of this one are gone.
            self.bursts.retain(|burst| burst.player != player);
            self.bursts.push(LineBurst {
                player,
                line,
                age_ms: 0.0,
            });
        }
        let grade = LineGrade::from_coverage(result.earned);
        self.push(player, line, pitch, HitKind::Line(grade), result.earned);
        let wanted = match self.praise {
            LinePraise::Off => false,
            LinePraise::Good => grade > LineGrade::Quiet,
            LinePraise::All => true,
        };
        let spoken = wanted && self.say(player, HitKind::Line(grade), result.points.round() as i64);
        if result.bonus >= 0.5 {
            if self.flights.len() == MAX_FLIGHTS {
                self.flights.remove(0);
            }
            self.flights.push(Flight {
                player,
                bonus: result.bonus,
                age_ms: if spoken { -Message::HOLD_MS } else { 0.0 },
            });
        }
    }

    /// Praise without points.
    pub fn observe_vibrato(&mut self, player: usize) {
        if player < MAX_PLAYERS {
            self.say(player, HitKind::Vibrato, 0);
        }
    }

    pub fn observe_record(&mut self, player: usize, pitch: f64) {
        if player < MAX_PLAYERS {
            self.push(player, usize::MAX, pitch, HitKind::Record, 1.0);
            self.say(player, HitKind::Record, 0);
        }
    }

    /// Show a message unless a more important one is still being read.
    fn say(&mut self, player: usize, kind: HitKind, points: i64) -> bool {
        const READ_MS: f64 = 700.0;
        let new = Message {
            kind,
            streak: self.streaks[player],
            points,
            age_ms: 0.0,
        };
        if self.messages[player].is_some_and(|m| m.rank() > new.rank() && m.age_ms < READ_MS) {
            return false;
        }
        self.messages[player] = Some(new);
        // Points that waited beside the replaced word set off at once.
        for flight in self.flights.iter_mut().filter(|f| f.player == player) {
            flight.age_ms = flight.age_ms.max(0.0);
        }
        true
    }

    fn push(&mut self, player: usize, note: usize, pitch: f64, kind: HitKind, coverage: f64) {
        if self.events.len() == MAX_EVENTS {
            // A plain hit says the least. Among the others the player with the
            // most events gives way, so nobody loses out to the others.
            let of =
                |events: &[HitEvent], player| events.iter().filter(|e| e.player == player).count();
            let busiest = (0..MAX_PLAYERS).max_by_key(|&p| of(&self.events, p));
            let victim = self
                .events
                .iter()
                .position(|e| e.kind == HitKind::Hit)
                .or_else(|| self.events.iter().position(|e| Some(e.player) == busiest));
            self.events.remove(victim.unwrap_or(0));
        }
        self.events.push(HitEvent {
            player,
            note,
            pitch,
            kind,
            streak: self.streaks[player],
            coverage,
            age_ms: 0.0,
            animated: true,
        });
    }

    pub fn message(&self, player: usize) -> Option<&Message> {
        self.messages.get(player)?.as_ref()
    }

    /// Bonuses that are visibly on their way.
    pub fn flights(&self) -> impl Iterator<Item = &Flight> {
        self.flights.iter().filter(|f| f.age_ms >= 0.0)
    }

    /// Short swell of the score when a bonus arrives.
    pub fn score_scale(&self, player: usize) -> f32 {
        const PUNCH_MS: f64 = 200.0;
        let t = self.landed_ms[player] / PUNCH_MS;
        if self.reduced || t >= 1.0 {
            1.0
        } else {
            1.0 + 0.05 * (t * std::f64::consts::PI).sin() as f32
        }
    }

    /// What the card counts to: a bonus counts once it has arrived.
    fn target(&self, player: usize, score: i64) -> f64 {
        let waiting: f64 = self
            .flights
            .iter()
            .filter(|f| f.player == player)
            .map(|f| f.bonus)
            .sum();
        (score.clamp(0, 10000) as f64 - waiting).max(0.0)
    }

    /// Advance visual time only while gameplay is running; no song-clock writes.
    pub fn advance(&mut self, dt_ms: f64, scores: &[i64]) {
        self.reduced = false;
        let dt = dt_ms.max(0.0);
        self.age(dt);
        let a = 1.0 - (-dt / 110.0).exp();
        for (i, score) in scores.iter().take(MAX_PLAYERS).enumerate() {
            self.displayed_scores[i] += (self.target(i, *score) - self.displayed_scores[i]) * a;
        }
    }

    fn age(&mut self, dt: f64) {
        for event in &mut self.events {
            event.age_ms += dt;
        }
        self.events.retain(|event| event.age_ms < EVENT_LIFETIME_MS);
        for burst in &mut self.bursts {
            burst.age_ms += dt;
        }
        self.bursts
            .retain(|burst| burst.age_ms < LineBurst::DURATION_MS);
        for message in &mut self.messages {
            if let Some(shown) = message {
                shown.age_ms += dt;
                if shown.age_ms >= Message::HOLD_MS + Message::FADE_MS {
                    *message = None;
                }
            }
        }
        for landed in &mut self.landed_ms {
            *landed += dt;
        }
        for flight in &mut self.flights {
            flight.age_ms += dt;
            if flight.age_ms >= Flight::DURATION_MS {
                self.landed_ms[flight.player] = 0.0;
            }
        }
        self.flights.retain(|f| f.age_ms < Flight::DURATION_MS);
    }

    /// Suppress stale decorative events while keeping finalized observations and scores.
    pub fn settle(&mut self, scores: &[i64]) {
        self.events.clear();
        self.bursts.clear();
        self.messages = [None; MAX_PLAYERS];
        self.land(scores);
    }

    /// Keep the factual message but consume every movement.
    pub fn reduce_motion(&mut self, scores: &[i64]) {
        self.reduced = true;
        for event in &mut self.events {
            event.animated = false;
        }
        self.bursts.clear();
        self.land(scores);
    }

    /// Keep the words and drop everything that flies or sparks.
    pub fn drop_effects(&mut self) {
        for event in &mut self.events {
            event.animated = false;
        }
        self.bursts.clear();
        self.flights.clear();
        self.landed_ms = [f64::INFINITY; MAX_PLAYERS];
    }

    fn land(&mut self, scores: &[i64]) {
        self.flights.clear();
        self.landed_ms = [f64::INFINITY; MAX_PLAYERS];
        for (i, score) in scores.iter().take(MAX_PLAYERS).enumerate() {
            self.displayed_scores[i] = (*score).clamp(0, 10000) as f64;
        }
    }

    pub fn events(&self) -> &[HitEvent] {
        &self.events
    }

    /// At most one per player.
    pub fn bursts(&self) -> &[LineBurst] {
        &self.bursts
    }
}

/// Particle geometry is independent of score finalization.
#[derive(Clone, Copy, Debug)]
pub struct EffectStyle {
    pub duration_ms: f64,
    pub particles: usize,
    pub travel: f32,
    pub ring: bool,
}
pub fn effect_style(event: &HitEvent, policy: crate::motion::MotionPolicy) -> EffectStyle {
    let (duration_ms, particles, travel, ring) = match event.kind {
        HitKind::Hit => (240., 6, 0.35, false),
        // Notes hit in full and golden notes have stars of their own, see
        // `star_effects`.
        HitKind::Perfect | HitKind::Golden => (420., 0, 0., false),
        HitKind::Line(LineGrade::Flawless) => (900., 32, 1.25, true),
        HitKind::Line(LineGrade::Perfect) => (750., 24, 1.1, true),
        HitKind::Line(_) => (420., 0, 0., false),
        HitKind::Vibrato => (420., 0, 0., false),
        HitKind::Record => (1000., 40, 1.3, true),
        HitKind::Streak if event.streak >= 50 => (1000., 40, 1.2, true),
        HitKind::Streak if event.streak >= 30 => (900., 32, 1.1, true),
        HitKind::Streak => (750., 24, 1., true),
    };
    EffectStyle {
        duration_ms,
        particles: if policy.reduced() || !event.animated {
            0
        } else {
            particles
        },
        travel: travel * policy.amplitude(),
        ring: ring && !policy.reduced() && event.animated,
    }
}
/// Fair round-robin player allocation, highest tier and newest event first.
/// Finalized event effects receive the 192 slots first; other sparks use the remainder.
pub fn particle_quotas(events: &[HitEvent], policy: crate::motion::MotionPolicy) -> Vec<usize> {
    let mut quotas = vec![0; events.len()];
    let mut remaining = 192usize;
    let mut order: [Vec<usize>; MAX_PLAYERS] = std::array::from_fn(|player| {
        let mut indices: Vec<_> = events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.player == player && e.age_ms < effect_style(e, policy).duration_ms)
            .map(|(i, _)| i)
            .collect();
        indices
            .sort_by_key(|&i| std::cmp::Reverse((effect_style(&events[i], policy).particles, i)));
        indices
    });
    while remaining > 0 {
        let mut allocated = false;
        for indices in &mut order {
            if let Some(&i) = indices
                .iter()
                .find(|&&i| quotas[i] < effect_style(&events[i], policy).particles)
            {
                quotas[i] += 1;
                remaining -= 1;
                allocated = true;
                if remaining == 0 {
                    break;
                }
            }
        }
        if !allocated {
            break;
        }
    }
    quotas
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sung(note: usize, coverage: f64) -> Sung {
        Sung {
            note,
            pitch: 0.0,
            hit: coverage >= 0.5,
            coverage,
            golden: false,
            long: false,
        }
    }

    fn line(earned: f64, points: f64, bonus: f64) -> LineProgress {
        LineProgress {
            earned,
            open: 0.0,
            points,
            bonus,
            finished: true,
        }
    }

    fn kind(feedback: &PerformanceFeedback, player: usize) -> Option<HitKind> {
        feedback.message(player).map(|m| m.kind)
    }

    #[test]
    fn grades_follow_the_line_bonus() {
        for (coverage, grade) in [
            (1.0, LineGrade::Flawless),
            (0.99, LineGrade::Perfect),
            (0.9, LineGrade::Perfect),
            (0.75, LineGrade::Great),
            (0.5, LineGrade::Good),
            (0.3, LineGrade::Almost),
            (0.29, LineGrade::Quiet),
            (0.0, LineGrade::Quiet),
        ] {
            assert_eq!(LineGrade::from_coverage(coverage), grade, "{coverage}");
        }
        assert!(LineGrade::Flawless > LineGrade::Perfect && LineGrade::Almost > LineGrade::Quiet);
    }

    #[test]
    fn a_hidden_streak_leaves_its_place_to_other_words() {
        for (say_streaks, word) in [(true, HitKind::Streak), (false, HitKind::Golden)] {
            let mut f = PerformanceFeedback {
                say_streaks,
                ..Default::default()
            };
            for note in 0..10 {
                f.observe(
                    0,
                    Sung {
                        note,
                        pitch: 60.0,
                        hit: true,
                        golden: note == 9,
                        coverage: 0.9,
                        long: false,
                    },
                );
            }
            assert_eq!(f.message(0).map(|m| m.kind), Some(word));
            // Canti and the sparks still learn about it.
            assert!(f.events().iter().any(|e| e.kind == HitKind::Streak));
        }
    }

    #[test]
    fn players_choose_which_lines_get_a_word() {
        let spoken = |praise, earned| {
            let mut f = PerformanceFeedback {
                praise,
                ..Default::default()
            };
            f.observe_line(0, 0, 0.0, line(earned, 100.0, 10.0));
            // Without a word the bonus sets off at once.
            assert_eq!(f.flights().count(), usize::from(f.message(0).is_none()));
            f.message(0).is_some()
        };
        for (praise, good, weak) in [
            (LinePraise::Good, true, false),
            (LinePraise::All, true, true),
            (LinePraise::Off, false, false),
        ] {
            assert_eq!(spoken(praise, 0.8), good, "{praise:?}");
            assert_eq!(spoken(praise, 0.1), weak, "{praise:?}");
        }
    }

    #[test]
    fn without_effects_the_words_stay_and_nothing_flies() {
        let mut f = PerformanceFeedback::default();
        f.observe_line(0, 0, 0.0, line(1.0, 100.0, 10.0));
        f.drop_effects();
        assert!(f.message(0).is_some());
        assert!(f.events().iter().all(|event| !event.animated));
        f.advance(Message::HOLD_MS + 50.0, &[100]);
        assert_eq!(f.flights().count(), 0);
        assert_eq!(f.score_scale(0), 1.0);
    }

    #[test]
    fn one_message_at_a_time_and_the_important_one_wins() {
        let mut f = PerformanceFeedback::default();
        f.observe(0, sung(0, 1.0));
        assert_eq!(kind(&f, 0), None, "a short perfect note needs no word");
        f.observe(
            0,
            Sung {
                long: true,
                ..sung(1, 1.0)
            },
        );
        assert_eq!(kind(&f, 0), Some(HitKind::Perfect));
        f.observe_line(0, 0, 0.0, line(0.8, 120.0, 10.0));
        assert_eq!(kind(&f, 0), Some(HitKind::Line(LineGrade::Great)));
        // Less important words are dropped while this one is read.
        f.observe_vibrato(0);
        assert_eq!(kind(&f, 0), Some(HitKind::Line(LineGrade::Great)));
        f.observe_record(0, 0.0);
        assert_eq!(kind(&f, 0), Some(HitKind::Record));
        f.advance(800.0, &[0]);
        f.observe_vibrato(0);
        assert_eq!(kind(&f, 0), Some(HitKind::Vibrato));
        // Other players are not affected, and a weak line stays silent.
        f.observe_line(1, 0, 0.0, line(0.1, 5.0, 0.0));
        assert_eq!(kind(&f, 1), None);
        f.advance(2_000.0, &[0]);
        assert_eq!(kind(&f, 0), None);
    }

    #[test]
    fn a_line_bonus_counts_when_it_arrives_and_the_score_never_drops() {
        let mut f = PerformanceFeedback::default();
        for _ in 0..200 {
            f.advance(16.0, &[500]);
        }
        assert!((f.displayed_scores[0] - 500.0).abs() < 0.1);
        // The scoring has added the bonus of 25 points already.
        f.observe_line(0, 0, 0.0, line(1.0, 225.0, 25.0));
        assert_eq!(f.message(0).unwrap().points, 225);
        let mut last = f.displayed_scores[0];
        let mut landed = None;
        for frame in 0..120 {
            f.advance(16.0, &[525]);
            assert!(f.displayed_scores[0] >= last - 0.001);
            last = f.displayed_scores[0];
            if landed.is_none() && last > 501.0 {
                landed = Some(frame as f64 * 16.0);
            }
        }
        let expected = Message::HOLD_MS + Flight::DURATION_MS;
        assert!((landed.unwrap() - expected).abs() < 60.0, "{landed:?}");
        assert!((last - 525.0).abs() < 1.0);
    }

    #[test]
    fn reduced_motion_and_hidden_windows_show_the_real_score_at_once() {
        let mut f = PerformanceFeedback::default();
        f.observe_line(0, 0, 0.0, line(1.0, 225.0, 25.0));
        f.reduce_motion(&[225]);
        assert_eq!(f.displayed_scores[0], 225.0);
        assert_eq!(f.flights().count(), 0);
        assert!(f.message(0).is_some());
        assert_eq!(f.score_scale(0), 1.0);
        f.observe_line(0, 1, 0.0, line(1.0, 225.0, 25.0));
        f.settle(&[450]);
        assert!(f.message(0).is_none() && f.events().is_empty());
        assert_eq!(f.displayed_scores[0], 450.0);
    }

    #[test]
    fn messages_of_six_singers_last_equally_long() {
        // A note every 250 ms for everybody, never perfect, a line every eight.
        let mut f = PerformanceFeedback::default();
        let mut shown = [0.0_f64; MAX_PLAYERS];
        for note in 0..80 {
            for player in 0..MAX_PLAYERS {
                f.observe(player, sung(note, 0.7));
                if note % 8 == 7 {
                    f.observe_line(player, note / 8, 0.0, line(0.6, 50.0, 2.0));
                }
            }
            assert!(f.events().len() <= MAX_EVENTS);
            for _ in 0..15 {
                f.advance(250.0 / 15.0, &[0; MAX_PLAYERS]);
                for (player, shown) in shown.iter_mut().enumerate() {
                    let streak = |m: &Message| m.kind == HitKind::Streak;
                    *shown += f64::from(u8::from(f.message(player).is_some_and(streak)));
                }
            }
        }
        assert!(shown[0] > 0.0);
        assert!(shown.iter().all(|s| *s == shown[0]), "{shown:?}");
    }

    #[test]
    fn the_stars_fly_only_after_a_line_of_full_notes() {
        let mut f = PerformanceFeedback::default();
        for (line_index, coverages, flies) in [
            (0, [1.0, 0.95], true),
            // One weak note is enough, however good the line is as a whole.
            (1, [0.94, 1.0], false),
            (2, [1.0, 1.0], true),
        ] {
            for (i, coverage) in coverages.into_iter().enumerate() {
                f.observe(1, sung(line_index * 2 + i, coverage));
            }
            f.observe_line(1, line_index, 0.0, line(0.99, 100.0, 10.0));
            let mut burst = f.bursts().iter().map(|b| (b.player, b.line));
            let expected = flies.then_some((1, line_index));
            assert_eq!(burst.next_back(), expected, "line {line_index}");
            f.advance(LineBurst::DURATION_MS, &[0]);
            assert!(f.bursts().is_empty());
        }
        for drop in [PerformanceFeedback::drop_effects, |f: &mut _| {
            PerformanceFeedback::reduce_motion(f, &[0])
        }] {
            let mut f = PerformanceFeedback::default();
            f.observe_line(0, 0, 0.0, line(1.0, 100.0, 10.0));
            assert_eq!(f.bursts().len(), 1);
            drop(&mut f);
            assert!(f.bursts().is_empty());
        }
    }

    #[test]
    fn a_full_list_drops_plain_hits_first() {
        let mut f = PerformanceFeedback::default();
        f.observe(
            3,
            Sung {
                golden: true,
                ..sung(0, 1.0)
            },
        );
        for note in 0..60 {
            f.observe(0, sung(note, 0.7));
        }
        assert_eq!(f.events().len(), MAX_EVENTS);
        assert!(f.events().iter().any(|e| e.player == 3));
        let streaks = f.events().iter().filter(|e| e.kind == HitKind::Streak);
        assert_eq!(streaks.count(), 6);
    }
}
