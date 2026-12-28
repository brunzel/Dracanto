//! When was a sound recorded, in the time of the game?
//!
//! Two steps lead there: from the frames of the audio device to the clock of the
//! page, and from that clock to the one of the computer. Both only see events that
//! arrive too late by an unknown, changing amount. The earliest ones are the truth.

/// Length of one half of the window in which [`FrameClock`] looks for the earliest
/// block. It has to outlast a busy phone, but not the drift between two clocks.
const HALF_WINDOW_MS: f64 = 3000.0;
/// A block this much behind the others means that the recording stood still, for
/// example during a call. Then the old relation is void.
const BREAK_MS: f64 = 400.0;
/// A shorter stop shows only over time: for so long, not one block came as early as the
/// known ones. A page that was busy gets all blocks at once afterwards, so its last one is
/// early again.
const LOOK_MS: f64 = 500.0;
const SHIFT_MS: f64 = 30.0;

/// Relation between the frame counter of the audio device and the page clock.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameClock {
    /// Smallest lag in this half of the window, and in the one before.
    now: Option<f64>,
    before: Option<f64>,
    half_began_ms: f64,
    /// Smallest lag since the last look, and when that was.
    newest: Option<f64>,
    looked_ms: f64,
}

impl FrameClock {
    /// A block that ends at `frame_ms` of the recording has arrived at `page_ms`.
    /// Returns the page time that belongs to `frame_ms`.
    pub fn arrived(&mut self, frame_ms: f64, page_ms: f64) -> f64 {
        let lag = page_ms - frame_ms;
        if self.lag().is_some_and(|known| lag > known + BREAK_MS) {
            *self = Self::default();
        }
        let newest = self.newest.map_or(lag, |known| known.min(lag));
        self.newest = Some(newest);
        if page_ms - self.looked_ms > LOOK_MS {
            if self.lag().is_some_and(|known| newest > known + SHIFT_MS) {
                (self.now, self.before) = (Some(newest), None);
                self.half_began_ms = page_ms;
            }
            self.newest = None;
            self.looked_ms = page_ms;
        }
        if self.now.is_none() || page_ms - self.half_began_ms > HALF_WINDOW_MS {
            self.before = self.now;
            self.now = None;
            self.half_began_ms = page_ms;
        }
        self.now = Some(self.now.map_or(lag, |known| known.min(lag)));
        frame_ms + self.lag().unwrap_or(lag)
    }

    fn lag(&self) -> Option<f64> {
        match (self.now, self.before) {
            (Some(now), Some(before)) => Some(now.min(before)),
            (now, before) => now.or(before),
        }
    }
}

const SAMPLES: usize = 16;

#[derive(Clone, Copy, Debug)]
struct Answer {
    round_trip_ms: f64,
    offset_ms: f64,
}

/// Two answers may disagree by this much more than their round trips allow, because
/// the clocks drift a little.
const DRIFT_MS: f64 = 10.0;

/// Relation between the page clock and the clock of the computer. The answer with
/// the shortest round trip had the least room for an error: at most half of it.
#[derive(Clone, Debug, Default)]
pub struct HostClock {
    answers: [Option<Answer>; SAMPLES],
    next: usize,
}

impl HostClock {
    /// A question left at `sent_ms` and its answer arrived at `now_ms`, both in page
    /// time. The computer had `host_ms` in between.
    pub fn answered(&mut self, sent_ms: f64, host_ms: f64, now_ms: f64) {
        let round_trip_ms = now_ms - sent_ms;
        if !(round_trip_ms >= 0.0 && host_ms.is_finite()) {
            return;
        }
        let new = Answer {
            round_trip_ms,
            offset_ms: host_ms + round_trip_ms / 2.0 - now_ms,
        };
        // In standby, the page clock of some phones stands still. Then all older
        // answers are wrong, no matter how short their way was.
        if self.best().is_some_and(|old| {
            let room = (old.round_trip_ms + new.round_trip_ms) / 2.0 + DRIFT_MS;
            (old.offset_ms - new.offset_ms).abs() > room
        }) {
            *self = Self::default();
        }
        self.answers[self.next] = Some(new);
        self.next = (self.next + 1) % SAMPLES;
    }

    fn best(&self) -> Option<Answer> {
        let answers = self.answers.iter().flatten().copied();
        answers.min_by(|a, b| a.round_trip_ms.total_cmp(&b.round_trip_ms))
    }

    /// `None` before the first answer.
    pub fn host_ms(&self, page_ms: f64) -> Option<f64> {
        self.best().map(|answer| page_ms + answer.offset_ms)
    }

    /// The shortest round trip of the last answers.
    pub fn round_trip_ms(&self) -> Option<f64> {
        self.best().map(|answer| answer.round_trip_ms)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_blocks_do_not_move_the_time_of_a_recording() {
        let mut clock = FrameClock::default();
        // The page clock is 5000 ms ahead, and every block needs 8 ms at least.
        for block in 0..600 {
            let frame_ms = f64::from(block) * 10.0;
            let jitter = f64::from(block * 37 % 60);
            let time = clock.arrived(frame_ms, 5000.0 + frame_ms + 8.0 + jitter);
            if block > 60 {
                assert!((time - (5008.0 + frame_ms)).abs() < 1.0, "{block}: {time}");
            }
        }
    }

    #[test]
    fn follows_the_drift_between_the_clocks() {
        // The page clock is slower or faster by 100 millionths.
        for rate in [0.9999, 1.0001] {
            let mut clock = FrameClock::default();
            for block in 0..60_000 {
                let frame_ms = f64::from(block) * 10.0;
                let page_ms = frame_ms * rate;
                let wrong = (clock.arrived(frame_ms, page_ms) - page_ms).abs();
                assert!(wrong < 1.0, "{rate}, {block}: {wrong}");
            }
        }
    }

    #[test]
    fn a_call_in_between_starts_anew() {
        let mut clock = FrameClock::default();
        clock.arrived(1000.0, 1000.0);
        // The recording stood still for ten seconds.
        assert_eq!(clock.arrived(1010.0, 11_010.0), 11_010.0);
        assert_eq!(clock.arrived(1020.0, 11_020.0), 11_020.0);
    }

    #[test]
    fn a_short_stop_of_the_recording_is_noticed_within_a_second() {
        for stop_ms in [50.0, 150.0, 300.0, 390.0] {
            let mut clock = FrameClock::default();
            for block in 0..3000 {
                let frame_ms = f64::from(block) * 10.0;
                let halted = if block >= 1000 { stop_ms } else { 0.0 };
                // Every block needs 8 to 20 ms.
                let page_ms = frame_ms + halted + 8.0 + f64::from(block * 7 % 13);
                let wrong = clock.arrived(frame_ms, page_ms) - (frame_ms + halted + 8.0);
                if !(1000..1110).contains(&block) {
                    assert!(wrong.abs() < 15.0, "{stop_ms}, {block}: {wrong}");
                }
            }
        }
    }

    #[test]
    fn a_busy_page_does_not_move_the_time_of_a_recording() {
        let mut clock = FrameClock::default();
        for block in 0..3000 {
            let frame_ms = f64::from(block) * 10.0;
            // For 350 ms of every second, nothing gets through. Then all comes at once.
            let within = frame_ms % 1000.0;
            let page_ms = frame_ms.max(frame_ms - within + 350.0) + 8.0;
            let time = clock.arrived(frame_ms, page_ms);
            if block > 40 {
                assert!((time - frame_ms - 8.0).abs() < 1.0, "{block}: {time}");
            }
        }
    }

    #[test]
    fn the_shortest_round_trip_sets_the_host_clock() {
        let mut clock = HostClock::default();
        assert_eq!(clock.host_ms(0.0), None);
        // The computer is 700 ms ahead. This answer waited 80 ms on its way back.
        clock.answered(100.0, 802.0, 184.0);
        assert_eq!(clock.host_ms(200.0), Some(860.0));
        clock.answered(300.0, 1002.0, 304.0);
        assert_eq!(clock.host_ms(400.0), Some(1100.0));
        assert_eq!(clock.round_trip_ms(), Some(4.0));
        // Old answers are forgotten, because the clocks drift.
        for _ in 0..SAMPLES {
            clock.answered(500.0, 1210.0, 510.0);
        }
        assert_eq!(clock.round_trip_ms(), Some(10.0));
    }

    #[test]
    fn a_page_clock_that_stood_still_in_standby_starts_anew() {
        let mut clock = HostClock::default();
        clock.answered(100.0, 802.0, 104.0);
        // A minute passed at the computer only. This answer took a longer way.
        clock.answered(200.0, 60_915.0, 230.0);
        assert_eq!(clock.host_ms(230.0), Some(60_930.0));
        assert_eq!(clock.round_trip_ms(), Some(30.0));
    }
}
