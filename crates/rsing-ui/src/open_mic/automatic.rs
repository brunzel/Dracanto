//! The automatic start of Open Mic: it calls the next group, starts the song once every
//! microphone works, and closes the results. All of it can be stopped at any time, and
//! nothing happens without a countdown before it.

/// How long a group has to be called before its missing microphones are named.
pub const PATIENCE_MS: f64 = 90_000.0;
/// Longer pictures do not count in full: after a standby, nothing starts at once.
const LONGEST_MS: f64 = 250.0;

/// What happens by itself next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The next group comes to the stage.
    Call,
    /// All microphones of the group work, and its song starts.
    Start,
    /// The results close.
    Leave,
}

impl Step {
    fn lasts_ms(self) -> f64 {
        match self {
            Self::Call => 10_000.0,
            Self::Start | Self::Leave => 20_000.0,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Automatic {
    /// Wanted, also on another day.
    pub on: bool,
    /// A group was sent back. It goes on when somebody says so.
    held: bool,
    /// Somebody looks at the results.
    stays: bool,
    step: Option<Step>,
    waited_ms: f64,
}

impl Automatic {
    pub fn new(on: bool) -> Self {
        Self {
            on,
            ..Self::default()
        }
    }

    pub fn runs(&self) -> bool {
        self.on && !self.held && !self.stays
    }

    /// One key for both: what runs stops, and what stands goes on.
    pub fn switch(&mut self) {
        *self = Self::new(!self.runs());
    }

    /// The organizer says it on the phone.
    pub fn set(&mut self, on: bool) {
        if on != self.on || on != self.runs() {
            *self = Self::new(on);
        }
    }

    /// Until somebody goes on.
    pub fn hold(&mut self) {
        (self.held, self.step) = (true, None);
    }

    pub fn go_on(&mut self) {
        (self.held, self.stays) = (false, false);
    }

    /// The results stay open until somebody closes them.
    pub fn stay(&mut self) {
        (self.stays, self.step) = (true, None);
    }

    /// Once per frame. `next` is what could happen now; nothing while something covers the
    /// page. Returns what is due.
    pub fn follow(&mut self, next: Option<Step>, dt_ms: f64) -> Option<Step> {
        if next != Some(Step::Leave) && next.is_some() {
            self.stays = false;
        }
        let next = next.filter(|_| self.runs());
        if next != self.step {
            (self.step, self.waited_ms) = (next, 0.0);
            return None;
        }
        self.waited_ms += dt_ms.clamp(0.0, LONGEST_MS);
        let due = next.filter(|step| self.waited_ms >= step.lasts_ms())?;
        self.step = None;
        Some(due)
    }

    pub fn step(&self) -> Option<Step> {
        self.step
    }

    /// Seconds until the step happens.
    pub fn left_s(&self) -> Option<f64> {
        let step = self.step?;
        Some(((step.lasts_ms() - self.waited_ms) / 1_000.0).max(0.0))
    }

    /// Seconds until the next group is called, also while the results are still open.
    pub fn next_call_s(&self) -> Option<f64> {
        let after = match self.step? {
            Step::Call => 0.0,
            Step::Leave => Step::Call.lasts_ms() / 1_000.0,
            Step::Start => return None,
        };
        Some(self.left_s()? + after)
    }

    /// Half of the time for the results is over: whoever wants the best results of the song
    /// has to see them now.
    pub fn half_over(&self) -> bool {
        self.step == Some(Step::Leave) && self.waited_ms >= Step::Leave.lasts_ms() / 2.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The seconds until `next` happens.
    fn seconds(automatic: &mut Automatic, next: Step) -> Option<usize> {
        let mut frames = 0;
        while automatic.follow(Some(next), 100.0) != Some(next) {
            frames += 1;
            if frames > 1_000 {
                return None;
            }
        }
        Some(frames / 10)
    }

    #[test]
    fn every_step_has_its_time_and_can_be_seen_coming() {
        let mut automatic = Automatic::new(true);
        assert_eq!(seconds(&mut automatic, Step::Call), Some(10));
        assert_eq!(seconds(&mut automatic, Step::Start), Some(20));
        assert_eq!(seconds(&mut automatic, Step::Leave), Some(20));
        automatic.follow(Some(Step::Leave), 0.0);
        assert_eq!(automatic.left_s(), Some(20.0));
        assert_eq!(automatic.next_call_s(), Some(30.0));
        assert!(!automatic.half_over());
        (0..40).for_each(|_| assert_eq!(automatic.follow(Some(Step::Leave), 250.0), None));
        assert!(automatic.half_over());
        automatic.follow(Some(Step::Call), 0.0);
        assert_eq!(automatic.next_call_s(), Some(10.0));
        assert_eq!(seconds(&mut Automatic::default(), Step::Call), None);
    }

    #[test]
    fn a_page_that_was_covered_begins_its_time_again() {
        let mut automatic = Automatic::new(true);
        automatic.follow(Some(Step::Start), 0.0);
        automatic.follow(Some(Step::Start), 200.0);
        assert!(automatic.left_s().unwrap() < 20.0);
        assert_eq!(automatic.follow(None, 60_000.0), None);
        assert_eq!(automatic.left_s(), None);
        automatic.follow(Some(Step::Start), 0.0);
        assert_eq!(automatic.left_s(), Some(20.0));
        // The computer was asleep.
        automatic.follow(Some(Step::Start), 3_600_000.0);
        assert!(automatic.left_s().unwrap() > 19.0);
    }

    #[test]
    fn it_stops_and_goes_on_with_one_key_and_waits_after_a_group_was_sent_back() {
        let mut automatic = Automatic::new(true);
        automatic.follow(Some(Step::Call), 0.0);
        automatic.switch();
        assert!(!automatic.runs() && automatic.left_s().is_none());
        automatic.switch();
        assert!(automatic.runs());
        automatic.hold();
        assert!(automatic.on && !automatic.runs());
        assert_eq!(seconds(&mut automatic, Step::Call), None);
        automatic.switch();
        assert!(automatic.runs(), "the key goes on, it does not switch off");
        automatic.hold();
        automatic.go_on();
        assert_eq!(seconds(&mut automatic, Step::Call), Some(10));
    }

    #[test]
    fn the_organizer_can_stop_the_evening_while_results_stay_open() {
        let mut automatic = Automatic::new(true);
        automatic.stay();
        assert!(!automatic.runs());
        automatic.set(false);
        assert!(!automatic.on);
        assert_eq!(seconds(&mut automatic, Step::Call), None);
        automatic.set(true);
        assert_eq!(seconds(&mut automatic, Step::Call), Some(10));
    }

    #[test]
    fn whoever_looks_at_the_results_keeps_them_open_and_nothing_else() {
        let mut automatic = Automatic::new(true);
        automatic.follow(Some(Step::Leave), 0.0);
        automatic.stay();
        assert_eq!(seconds(&mut automatic, Step::Leave), None);
        // The same key lets them close after all.
        automatic.switch();
        assert_eq!(seconds(&mut automatic, Step::Leave), Some(20));
        automatic.stay();
        assert_eq!(seconds(&mut automatic, Step::Call), Some(10));
        assert_eq!(
            seconds(&mut automatic, Step::Leave),
            Some(20),
            "of the next song"
        );
    }
}
