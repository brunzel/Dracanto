//! Optional frame-time report (`RSING_FRAME_STATS=1`).
//!
//! Once per second it prints the presented frames, the time spent acquiring
//! the swapchain image and the whole draw (acquire, encode, submit, present).
//! Surface acquire failures are always reported, rate-limited to one line per
//! second, because they would otherwise leave the screen frozen silently.

use std::time::{Duration, Instant};

const REPORT_EVERY: Duration = Duration::from_secs(1);

#[derive(Default)]
struct Window {
    frames: u32,
    acquire_failures: u32,
    last_failure: Option<String>,
    acquire_total: Duration,
    acquire_max: Duration,
    draw_total: Duration,
    draw_max: Duration,
}

pub(crate) struct FrameStats {
    enabled: bool,
    started: Instant,
    window: Window,
}

pub(crate) fn enabled_by_env() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| {
        std::env::var("RSING_FRAME_STATS")
            .map(|v| matches!(v.trim(), "1" | "true" | "on"))
            .unwrap_or(false)
    })
}

/// Durations of the steps of one blocking UI-thread operation (screen
/// transitions), printed as one line when `RSING_FRAME_STATS=1`.
pub(crate) struct Phases {
    label: &'static str,
    started: Instant,
    last: Instant,
    parts: Vec<(&'static str, Duration)>,
}

impl Phases {
    pub(crate) fn start(label: &'static str) -> Self {
        let now = Instant::now();
        Self {
            label,
            started: now,
            last: now,
            parts: Vec::new(),
        }
    }

    /// Close the step that ended now.
    pub(crate) fn mark(&mut self, step: &'static str) {
        let now = Instant::now();
        self.parts.push((step, now - self.last));
        self.last = now;
    }

    fn line(&self, total: Duration) -> String {
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let steps: Vec<String> = self
            .parts
            .iter()
            .map(|(step, d)| format!("{step} {:.0} ms", ms(*d)))
            .collect();
        format!(
            "[phases] {} {:.0} ms: {}",
            self.label,
            ms(total),
            steps.join(", ")
        )
    }
}

impl Drop for Phases {
    fn drop(&mut self) {
        if enabled_by_env() {
            eprintln!("{}", self.line(self.started.elapsed()));
        }
    }
}

impl FrameStats {
    pub(crate) fn from_env() -> Self {
        Self::new(enabled_by_env(), Instant::now())
    }

    fn new(enabled: bool, now: Instant) -> Self {
        Self {
            enabled,
            started: now,
            window: Window::default(),
        }
    }

    pub(crate) fn acquired(&mut self, took: Duration) {
        self.window.acquire_total += took;
        self.window.acquire_max = self.window.acquire_max.max(took);
    }

    pub(crate) fn acquire_failed(&mut self, took: Duration, error: &dyn std::fmt::Display) {
        self.acquired(took);
        self.window.acquire_failures += 1;
        self.window.last_failure = Some(error.to_string());
    }

    /// One `draw()` call finished; returns the report line when one is due.
    pub(crate) fn drawn(&mut self, took: Duration, now: Instant) -> Option<String> {
        self.window.frames += 1;
        self.window.draw_total += took;
        self.window.draw_max = self.window.draw_max.max(took);
        let elapsed = now.duration_since(self.started);
        if elapsed < REPORT_EVERY {
            return None;
        }
        let w = std::mem::take(&mut self.window);
        self.started = now;
        if !self.enabled && w.acquire_failures == 0 {
            return None;
        }
        let ms = |d: Duration| d.as_secs_f64() * 1000.0;
        let avg = |total: Duration| ms(total) / f64::from(w.frames.max(1));
        let mut line = String::new();
        if self.enabled {
            line = format!(
                "[frame] {:.1} fps | draw avg {:.1} ms max {:.1} ms | acquire avg {:.1} ms max {:.1} ms",
                f64::from(w.frames) / elapsed.as_secs_f64(),
                avg(w.draw_total),
                ms(w.draw_max),
                avg(w.acquire_total),
                ms(w.acquire_max),
            );
        }
        if w.acquire_failures > 0 {
            if !line.is_empty() {
                line.push_str(" | ");
            }
            line.push_str(&format!(
                "[surface] {} acquire failure(s), last: {}",
                w.acquire_failures,
                w.last_failure.unwrap_or_default()
            ));
        }
        Some(line)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_once_per_second_when_enabled() {
        let start = Instant::now();
        let mut stats = FrameStats::new(true, start);
        stats.acquired(Duration::from_millis(2));
        assert!(stats
            .drawn(
                Duration::from_millis(10),
                start + Duration::from_millis(500)
            )
            .is_none());
        stats.acquired(Duration::from_millis(4));
        let line = stats
            .drawn(Duration::from_millis(30), start + Duration::from_secs(1))
            .expect("report");
        assert!(line.contains("2.0 fps"), "{line}");
        assert!(line.contains("draw avg 20.0 ms max 30.0 ms"), "{line}");
        assert!(line.contains("acquire avg 3.0 ms max 4.0 ms"), "{line}");
    }

    #[test]
    fn phases_report_each_step_in_order() {
        let mut phases = Phases::start("begin_gameplay");
        phases.mark("audio");
        phases.mark("mic");
        let line = phases.line(Duration::from_millis(1234));
        assert!(
            line.starts_with("[phases] begin_gameplay 1234 ms: audio "),
            "{line}"
        );
        assert!(line.contains(" ms, mic "), "{line}");
    }

    #[test]
    fn silent_when_disabled_unless_acquire_fails() {
        let start = Instant::now();
        let mut stats = FrameStats::new(false, start);
        assert!(stats
            .drawn(Duration::from_millis(5), start + Duration::from_secs(1))
            .is_none());
        stats.acquire_failed(Duration::from_millis(1000), &"Timeout");
        let line = stats
            .drawn(Duration::from_millis(1000), start + Duration::from_secs(2))
            .expect("failure report");
        assert_eq!(line, "[surface] 1 acquire failure(s), last: Timeout");
    }
}
