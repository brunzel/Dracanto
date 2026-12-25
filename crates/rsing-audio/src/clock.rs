//! Master song clock (single source of truth, milliseconds).
//!
//! Everything (video frame selection, lyric highlight, scoring timing)
//! reads from this clock, never from wall-clock independently.
//!
//! The clock is deliberately passive: the audio engine updates it as frames
//! are played (or a test/controller advances it manually), so there is
//! exactly one author of the current position. It is internally atomic, so
//! the realtime audio callback can write it without locking.
//!
//! The position moves in steps of one audio buffer. Scoring wants exactly
//! that; moving pictures would stutter. [`SongClock::display_ms`] spreads each
//! step over the time its buffer takes to play.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Longest time the displayed position may trail the published one, for
/// devices that request several buffers at once.
const MAX_LAG_MS: f64 = 250.0;

#[derive(Debug)]
pub struct SongClock {
    bits: AtomicU64,
    /// Displayed position minus elapsed time while buffers play; NaN when the
    /// position was set directly.
    line: AtomicU64,
    /// Where the position was last set directly. The sound from there on may
    /// have to wait for other sound that the device still holds.
    start: AtomicU64,
    created: Instant,
}

impl Default for SongClock {
    fn default() -> Self {
        Self {
            bits: AtomicU64::new(0),
            line: AtomicU64::new(f64::NAN.to_bits()),
            start: AtomicU64::new(f64::NEG_INFINITY.to_bits()),
            created: Instant::now(),
        }
    }
}

impl SongClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn position_ms(&self) -> f64 {
        f64::from_bits(self.bits.load(Ordering::Relaxed))
    }

    pub fn reset(&self) {
        self.set_position_ms(0.0);
    }

    pub fn set_position_ms(&self, ms: f64) {
        self.line.store(f64::NAN.to_bits(), Ordering::Relaxed);
        self.start.store(ms.to_bits(), Ordering::Relaxed);
        self.bits.store(ms.to_bits(), Ordering::Relaxed);
    }

    pub fn advance_ms(&self, delta_ms: f64) {
        self.set_position_ms(self.position_ms() + delta_ms);
    }

    /// Position after a buffer of `buffer_ms` was handed to the device.
    pub fn publish(&self, ms: f64, buffer_ms: f64) {
        self.publish_at(ms, buffer_ms, self.elapsed_ms());
    }

    /// Smooth position for pictures and lyrics. It never runs ahead of
    /// [`Self::position_ms`] and stops with it.
    pub fn display_ms(&self) -> f64 {
        self.display_at(self.elapsed_ms())
    }

    pub(crate) fn elapsed_ms(&self) -> f64 {
        self.created.elapsed().as_secs_f64() * 1000.0
    }

    fn publish_at(&self, ms: f64, buffer_ms: f64, now_ms: f64) {
        let line = f64::from_bits(self.line.load(Ordering::Relaxed));
        // Playing time still left in earlier buffers. The slight decay follows
        // a device clock that is faster than the system clock.
        let queued = if line.is_nan() {
            0.0
        } else {
            (self.position_ms() - line - now_ms).max(0.0) * 0.99
        };
        self.publish_lagging(ms, queued + buffer_ms.max(0.0), now_ms);
    }

    /// Position `ms` was handed to the device and is heard in `lag_ms`, for a
    /// source that knows what the device still holds.
    pub(crate) fn publish_lagging(&self, ms: f64, lag_ms: f64, now_ms: f64) {
        let line = ms - lag_ms.min(MAX_LAG_MS) - now_ms;
        self.line.store(line.to_bits(), Ordering::Relaxed);
        self.bits.store(ms.to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn display_at(&self, now_ms: f64) -> f64 {
        let position = self.position_ms();
        let line = f64::from_bits(self.line.load(Ordering::Relaxed));
        if line.is_nan() {
            return position;
        }
        let start = f64::from_bits(self.start.load(Ordering::Relaxed));
        (line + now_ms).max(start).min(position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Largest difference between a displayed 60 Hz step and real time.
    fn worst_step(publications: &[(f64, f64)], buffer_ms: f64, skip_ms: f64) -> f64 {
        let clock = SongClock::new();
        let mut pending = publications.iter().peekable();
        let (mut last, mut worst): (Option<f64>, f64) = (None, 0.0);
        let end = publications.last().unwrap().0;
        let mut now = 0.0;
        while now < end {
            while let Some((at, ms)) = pending.next_if(|(at, _)| *at <= now) {
                clock.publish_at(*ms, buffer_ms, *at);
            }
            let shown = clock.display_at(now);
            assert!(shown <= clock.position_ms());
            if let Some(last) = last.filter(|_| now > skip_ms) {
                worst = worst.max((shown - last - 1000.0 / 60.0).abs());
            }
            last = Some(shown);
            now += 1000.0 / 60.0;
        }
        worst
    }

    #[test]
    fn display_moves_evenly_between_regular_buffers() {
        // 1024 frames at 44.1 kHz; the raw position would step by 23.2 ms.
        let buffer = 1024.0 / 44.1;
        let even: Vec<_> = (0..200)
            .map(|i| (i as f64 * buffer, (i + 1) as f64 * buffer))
            .collect();
        assert!(worst_step(&even, buffer, 100.0) < 0.4);
    }

    #[test]
    fn display_stays_even_with_jitter_bursts_and_a_fast_device() {
        let buffer = 1024.0 / 44.1;
        let late: Vec<_> = (0..400)
            .map(|i| {
                let jitter = if i % 3 == 0 { 3.0 } else { 0.0 };
                (i as f64 * buffer + jitter, (i + 1) as f64 * buffer)
            })
            .collect();
        assert!(worst_step(&late, buffer, 1000.0) < 4.0);
        // Three buffers at a time, then nothing for three buffers.
        let bursts: Vec<_> = (0..400)
            .map(|i| ((i / 3 * 3) as f64 * buffer, (i + 1) as f64 * buffer))
            .collect();
        assert!(worst_step(&bursts, buffer, 1000.0) < 4.0);
        // 0.1 % faster than the system clock, for ten minutes.
        let clock = SongClock::new();
        for i in 0..26_000 {
            let now = i as f64 * buffer * 0.999;
            clock.publish_at((i + 1) as f64 * buffer, buffer, now);
            assert!(clock.position_ms() - clock.display_at(now) < buffer + 3.0);
        }
    }

    #[test]
    fn display_stops_with_the_audio_and_follows_a_seek() {
        let clock = SongClock::new();
        assert_eq!(clock.display_at(5.0), 0.0);
        clock.publish_at(20.0, 20.0, 100.0);
        assert_eq!(clock.display_at(100.0), 0.0);
        assert_eq!(clock.display_at(110.0), 10.0);
        // Paused: no further buffer arrives.
        assert_eq!(clock.display_at(9_000.0), 20.0);
        clock.publish_at(40.0, 20.0, 9_000.0);
        assert_eq!(clock.display_at(9_000.0), 20.0);
        clock.set_position_ms(60_000.0);
        assert_eq!(clock.display_at(9_001.0), 60_000.0);
        clock.publish_at(60_020.0, 20.0, 9_010.0);
        assert_eq!(clock.display_at(9_010.0), 60_000.0);
    }

    #[test]
    fn display_waits_at_a_new_position_until_it_is_heard() {
        let clock = SongClock::new();
        clock.publish_at(9_000.0, 20.0, 0.0);
        clock.set_position_ms(500.0);
        // The device plays 75 ms of something else before this block.
        clock.publish_lagging(525.0, 100.0, 10.0);
        assert_eq!(clock.position_ms(), 525.0);
        for (now, shown) in [(10.0, 500.0), (85.0, 500.0), (95.0, 510.0), (200.0, 525.0)] {
            assert_eq!(clock.display_at(now), shown, "{now} ms");
        }
    }
}
