//! Where did the song stand at a moment of another clock?
//!
//! An input that stamps its sound itself, such as a phone, speaks of its own time or of
//! that of the computer. The song clock knows only the present, and it moves in steps
//! of a device buffer. The timeline looks at both clocks again and again, and the middle
//! of these looks relates them: the same reference that the measured delay has.

use std::collections::VecDeque;

/// About a second of frames: longer than any buffer, shorter than a noticeable drift.
const LOOKS: usize = 64;
/// More than any buffer. So much apart, the sound was interrupted.
const BREAK_MS: f64 = 400.0;

/// Relation between a steady clock and the song clock while the song plays.
#[derive(Clone, Debug, Default)]
pub struct SongTimeline {
    /// Steady time minus song time.
    offsets: VecDeque<f64>,
    began_ms: f64,
}

impl SongTimeline {
    /// The song stands at `position_ms` now. Call this in every frame while it plays.
    pub fn look(&mut self, now_ms: f64, position_ms: f64) {
        let offset = now_ms - position_ms;
        if !offset.is_finite() {
            return;
        }
        if self.offset().is_some_and(|o| (o - offset).abs() > BREAK_MS) {
            self.restart();
        }
        if self.offsets.is_empty() {
            self.began_ms = now_ms;
        }
        if self.offsets.len() == LOOKS {
            self.offsets.pop_front();
        }
        self.offsets.push_back(offset);
    }

    /// The song pauses or jumps. What was recorded until the next look belongs nowhere.
    pub fn restart(&mut self) {
        self.offsets.clear();
    }

    /// Song time of something that was recorded at `time_ms`; `None` if the song did
    /// not play then, or stood somewhere else.
    pub fn song_ms(&self, time_ms: f64) -> Option<f64> {
        let offset = self.offset()?;
        (time_ms >= self.began_ms).then_some(time_ms - offset)
    }

    fn offset(&self) -> Option<f64> {
        let mut offsets: Vec<_> = self.offsets.iter().copied().collect();
        offsets.sort_by(f64::total_cmp);
        offsets.get(offsets.len() / 2).copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 60 frames a second, while the song clock moves in steps of `buffer_ms`.
    fn play(timeline: &mut SongTimeline, from_ms: f64, to_ms: f64, offset: f64, buffer_ms: f64) {
        let mut now = from_ms;
        while now < to_ms {
            let position = ((now - offset) / buffer_ms).floor() * buffer_ms;
            timeline.look(now, position);
            now += 1000.0 / 60.0;
        }
    }

    #[test]
    fn the_steps_of_the_song_clock_do_not_reach_the_stamps() {
        for buffer_ms in [5.0, 11.6, 23.2, 93.0] {
            let mut timeline = SongTimeline::default();
            play(&mut timeline, 7_000.0, 9_000.0, 6_000.0, buffer_ms);
            // On average, the clock lags by half a step.
            let expected = 8_500.0 - 6_000.0 - buffer_ms / 2.0;
            let found = timeline.song_ms(8_500.0).unwrap();
            assert!((found - expected).abs() < 0.1 * buffer_ms + 1.0, "{found}");
        }
    }

    #[test]
    fn nothing_from_a_pause_or_from_before_a_jump_counts() {
        let mut timeline = SongTimeline::default();
        assert_eq!(timeline.song_ms(0.0), None);
        play(&mut timeline, 1_000.0, 3_000.0, 1_000.0, 10.0);
        timeline.restart();
        assert_eq!(timeline.song_ms(2_900.0), None);
        play(&mut timeline, 5_000.0, 5_200.0, 4_000.0, 10.0);
        for late in [2_900.0, 4_900.0] {
            assert_eq!(timeline.song_ms(late), None, "{late}");
        }
        let found = timeline.song_ms(5_100.0).unwrap();
        assert!((found - 1_095.0).abs() < 6.0, "{found}");
    }

    #[test]
    fn a_jump_that_nobody_announced_is_noticed() {
        let mut timeline = SongTimeline::default();
        play(&mut timeline, 0.0, 2_000.0, 0.0, 10.0);
        play(&mut timeline, 2_000.0, 2_100.0, -30_000.0, 10.0);
        assert_eq!(timeline.song_ms(1_990.0), None);
        let found = timeline.song_ms(2_050.0).unwrap();
        assert!((found - 32_045.0).abs() < 6.0, "{found}");
        // A clock that says nothing useful changes nothing.
        timeline.look(f64::NAN, 0.0);
        assert_eq!(timeline.song_ms(2_050.0), Some(found));
    }
}
