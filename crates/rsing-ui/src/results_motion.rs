//! The show on the results screen: cards enter, the points are counted part by
//! part, a moment of suspense, then who won. One bounded timeline drives it, and
//! the first key or click completes it.
use crate::motion::{ease, MotionPolicy, MotionPose};
use rsing_scoring::ScoreParts;

/// Presses that were still meant for the song never reach the results.
const DEAF_MS: f64 = 300.;
/// Without a reveal there is no first press to complete it: wait a bit longer.
const DEAF_REDUCED_MS: f64 = 600.;
const ENTER_MS: f64 = 500.;
const COUNT_MS: f64 = 2500.;
/// Shares of the count for plain notes, golden notes and line bonus.
const COUNT_SHARES: [f64; 3] = [0.5, 0.28, 0.22];
const SUSPENSE_MS: f64 = 700.;
/// From the verdict to the buttons.
const VERDICT_MS: f64 = 500.;
const BURST_MS: f64 = 700.;
const WAVE_MS: f64 = 900.;
pub const POP_MS: f64 = 330.;
const END_MS: f64 = 10_000.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Plan {
    /// Start and length of each part's count.
    count: [(f64, f64); 3],
    counted: f64,
    decided: f64,
    complete: f64,
}

impl Plan {
    /// A part in which nobody earned anything takes no time.
    fn new(rows: &[ScoreParts]) -> Self {
        let earned = |part: usize| rows.iter().any(|r| points(r)[part] > 0);
        let total: f64 = (0..3).filter(|&p| earned(p)).map(|p| COUNT_SHARES[p]).sum();
        if total == 0. {
            return Self {
                count: [(ENTER_MS, 0.); 3],
                counted: ENTER_MS,
                decided: 700.,
                complete: 1000.,
            };
        }
        let mut start = ENTER_MS;
        let count = std::array::from_fn(|part| {
            let length = if earned(part) {
                COUNT_MS * COUNT_SHARES[part] / total
            } else {
                0.
            };
            start += length;
            (start - length, length)
        });
        let decided = ENTER_MS + COUNT_MS + SUSPENSE_MS;
        Self {
            count,
            counted: ENTER_MS + COUNT_MS,
            decided,
            complete: decided + VERDICT_MS,
        }
    }
}

fn points(parts: &ScoreParts) -> [i64; 3] {
    [parts.notes, parts.golden, parts.line_bonus]
}

#[derive(Debug)]
pub struct ResultsMotion {
    plan: Plan,
    age: f64,
    /// How long the screen has been visible, whatever the reveal does.
    shown: f64,
    settled: bool,
}

impl Default for ResultsMotion {
    fn default() -> Self {
        Self::open(&[])
    }
}

impl ResultsMotion {
    /// Start the show for these results.
    pub fn open(rows: &[ScoreParts]) -> Self {
        Self {
            plan: Plan::new(rows),
            age: 0.,
            shown: 0.,
            settled: false,
        }
    }
    pub fn advance(&mut self, dt: f64) {
        if dt.is_finite() {
            self.age = (self.age + dt.max(0.)).min(END_MS);
            self.shown = (self.shown + dt.max(0.)).min(END_MS);
        }
    }
    /// Show everything at once.
    pub fn settle(&mut self) {
        self.age = END_MS;
        self.settled = true;
    }
    /// A key or click. True if it may act: the first one during the reveal
    /// only completes it.
    pub fn press(&mut self, policy: MotionPolicy) -> bool {
        let deaf = if policy.reduced() {
            DEAF_REDUCED_MS
        } else {
            DEAF_MS
        };
        if self.shown < deaf {
            return false;
        }
        if self.reveal_complete(policy) {
            return true;
        }
        self.settle();
        false
    }
    fn still(&self, policy: MotionPolicy) -> bool {
        policy.reduced() || self.settled
    }
    /// Time since `start` while the show runs.
    fn since(&self, start: f64, policy: MotionPolicy) -> Option<f64> {
        (!self.still(policy) && self.age >= start).then_some(self.age - start)
    }
    pub fn card_pose(&self, player: usize, policy: MotionPolicy) -> MotionPose {
        if self.still(policy) {
            return MotionPose::default();
        }
        let t = ease((self.age - 80. * player as f64) / 240.);
        MotionPose {
            offset: [0., 24. * (1. - t) * policy.amplitude()],
            alpha: t,
        }
    }
    /// Counted share of plain notes, golden notes and line bonus.
    pub fn counted(&self, policy: MotionPolicy) -> [f64; 3] {
        if self.still(policy) || self.age >= self.plan.counted {
            return [1.; 3];
        }
        self.plan.count.map(|(start, length)| {
            if length > 0. {
                ease((self.age - start) / length) as f64
            } else {
                0.
            }
        })
    }
    pub fn score(&self, parts: &ScoreParts, policy: MotionPolicy) -> i64 {
        let shares = self.counted(policy);
        let shown = points(parts).into_iter().zip(shares);
        shown.map(|(p, s)| p as f64 * s).sum::<f64>().round() as i64
    }
    /// How long ago the count passed `threshold` points; `None` before, and for
    /// a score that never gets there. A completed show has no moment to mark.
    pub fn passed_ms(
        &self,
        parts: &ScoreParts,
        threshold: i64,
        policy: MotionPolicy,
    ) -> Option<f64> {
        let parts = points(parts);
        if parts.iter().sum::<i64>() < threshold {
            return None;
        }
        if self.still(policy) {
            return Some(f64::INFINITY);
        }
        // The shown score is rounded.
        let mut missing = threshold as f64 - 0.5;
        for ((start, length), points) in self.plan.count.into_iter().zip(parts) {
            if missing <= points as f64 {
                // Inverse of the ease-out that drives the count.
                let share = 1. - (1. - missing.max(0.) / points as f64).cbrt();
                let age = self.age - start - length * share;
                return (age >= 0.).then_some(age);
            }
            missing -= points as f64;
        }
        None
    }
    /// Progress from the first to the last line, for everything that is drawn
    /// while the points are counted.
    pub fn course(&self, policy: MotionPolicy) -> f32 {
        if self.still(policy) || self.age >= self.plan.counted {
            return 1.;
        }
        let length = self.plan.counted - ENTER_MS;
        if length <= 0. {
            return 0.;
        }
        ((self.age - ENTER_MS) / length).clamp(0., 1.) as f32
    }
    /// What sums the round up comes in once everything is counted.
    pub fn facts(&self, policy: MotionPolicy) -> f32 {
        if self.still(policy) {
            return 1.;
        }
        ease((self.age - self.plan.counted) / 250.)
    }
    /// The lights go down a little before the verdict, from 0 to 1.
    pub fn suspense(&self, policy: MotionPolicy) -> f32 {
        let length = self.plan.decided - self.plan.counted;
        if length < SUSPENSE_MS {
            return 0.;
        }
        let Some(age) = self.since(self.plan.counted, policy) else {
            return 0.;
        };
        ease(age / 250.) * (1. - ease((age - length) / 250.))
    }
    /// Whether winner, record and headline are out.
    pub fn decided(&self, policy: MotionPolicy) -> bool {
        self.still(policy) || self.age >= self.plan.decided
    }
    /// How far the verdict has come in, from 0 to 1.
    pub fn verdict(&self, policy: MotionPolicy) -> f32 {
        if self.still(policy) {
            return 1.;
        }
        ease((self.age - self.plan.decided) / 240.)
    }
    /// Size of something that has just appeared: it jumps out and settles.
    pub fn pop(age_ms: f64, policy: MotionPolicy) -> f32 {
        1. + 0.4 * (1. - ease(age_ms / POP_MS)) * policy.amplitude()
    }
    /// Time since the verdict while the show runs.
    pub fn verdict_ms(&self, policy: MotionPolicy) -> Option<f64> {
        self.since(self.plan.decided, policy)
    }
    pub fn celebration_age_ms(&self, policy: MotionPolicy) -> Option<f64> {
        self.verdict_ms(policy).filter(|age| *age < BURST_MS)
    }
    /// Progress of the golden wave for a perfect score.
    pub fn wave(&self, policy: MotionPolicy) -> Option<f32> {
        let age = self.verdict_ms(policy)?;
        (age < WAVE_MS).then_some((age / WAVE_MS) as f32)
    }
    /// The buttons come in with the end of the reveal.
    pub fn buttons(&self, policy: MotionPolicy) -> f32 {
        if self.still(policy) {
            return 1.;
        }
        ease((self.age - self.plan.complete + 200.) / 200.)
    }
    pub fn reveal_complete(&self, policy: MotionPolicy) -> bool {
        self.still(policy) || self.age >= self.plan.complete
    }
}
