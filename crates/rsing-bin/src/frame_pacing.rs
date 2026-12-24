use std::time::{Duration, Instant};

/// Bound UI work even when a driver or virtual display does not throttle present.
/// This schedules presentation only; song time remains owned by audio output.
pub(crate) struct FramePacer {
    next_frame: Instant,
}

impl FramePacer {
    const INTERVAL: Duration = Duration::from_nanos(1_000_000_000 / 60);

    pub(crate) fn new(now: Instant) -> Self {
        Self { next_frame: now }
    }

    pub(crate) fn deadline(&self) -> Instant {
        self.next_frame
    }

    pub(crate) fn begin_frame(&mut self, now: Instant) -> bool {
        if now < self.next_frame {
            return false;
        }
        // Keep the rhythm: counting from `now` would add every late wake-up to
        // the interval and settle below 60 frames per second. Do not queue
        // missed frames when rendering or the system stalls.
        let next = self.next_frame + Self::INTERVAL;
        self.next_frame = if next > now {
            next
        } else {
            now + Self::INTERVAL
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn early_redraws_cannot_bypass_the_frame_budget() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(start);
        assert!(pacer.begin_frame(start));
        for ms in 0..16 {
            assert!(!pacer.begin_frame(start + Duration::from_millis(ms)));
        }
        assert_eq!(pacer.deadline(), start + FramePacer::INTERVAL);
        assert!(pacer.begin_frame(pacer.deadline()));
    }

    #[test]
    fn late_wake_ups_do_not_slow_the_rhythm() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(start);
        let mut frames = 0;
        let mut now = start;
        while now < start + Duration::from_secs(1) {
            assert!(pacer.begin_frame(now));
            frames += 1;
            now = pacer.deadline() + Duration::from_millis(1);
        }
        assert!((59..=61).contains(&frames), "{frames} frames");
    }

    #[test]
    fn a_stall_does_not_queue_catch_up_frames() {
        let start = Instant::now();
        let mut pacer = FramePacer::new(start);
        assert!(pacer.begin_frame(start));
        let resumed = start + Duration::from_secs(5);
        assert!(pacer.begin_frame(resumed));
        assert!(!pacer.begin_frame(resumed));
        assert_eq!(pacer.deadline(), resumed + FramePacer::INTERVAL);
    }
}
