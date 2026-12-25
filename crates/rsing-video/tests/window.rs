//! Tests for the sliding frame window without decoder or GPU.

use std::sync::Arc;

use rsing_video::{FrameWindow, Reach, VideoFrame, WindowConfig};

fn frame(ts_ms: f64, plane_bytes: usize) -> Arc<VideoFrame> {
    Arc::new(VideoFrame {
        ts_ms,
        width: 32,
        height: 24,
        nv12: false,
        planes: vec![vec![0u8; plane_bytes / 3]; 3],
        ..Default::default()
    })
}

fn small_window() -> FrameWindow {
    FrameWindow::new(WindowConfig {
        lookahead_ms: 5000.0,
        history_ms: 2000.0,
        max_buffer_bytes: 10_000,
        min_buffer_frames: 3,
    })
}

#[test]
fn push_and_nearest_lookup() {
    let mut w = small_window();
    for i in 0..10 {
        w.push(frame(i as f64 * 100.0, 90), 0.0);
    }
    assert_eq!(w.len(), 10);
    // Exact hit.
    assert_eq!(w.frame_for(300.0).unwrap().ts_ms, 300.0);
    // Nearest: 250 is equidistant 200/300 -> lower wins (<=).
    assert_eq!(w.frame_for(250.0).unwrap().ts_ms, 200.0);
    assert_eq!(w.frame_for(260.0).unwrap().ts_ms, 300.0);
    // Before oldest: clamps onto the first (pause/jitter tolerance).
    assert_eq!(w.frame_for(-50.0).unwrap().ts_ms, 0.0);
    // Exact endpoints and targets past the newest frame stay in bounds.
    assert_eq!(w.frame_for(0.0).unwrap().ts_ms, 0.0);
    assert_eq!(w.frame_for(900.0).unwrap().ts_ms, 900.0);
    assert_eq!(w.frame_for(900.1).unwrap().ts_ms, 900.0);
    assert_eq!(w.frame_for(10_000.0).unwrap().ts_ms, 900.0);
}

#[test]
fn empty_and_single_frame_lookup() {
    let mut w = small_window();
    assert!(w.frame_for(0.0).is_none());
    let only = frame(100.0, 90);
    w.push(Arc::clone(&only), 0.0);
    // A time that is no number must not stop the game either.
    for target in [-100.0, 100.0, 100.1, 10_000.0, f64::NAN] {
        assert!(Arc::ptr_eq(&w.frame_for(target).unwrap(), &only));
    }
}

#[test]
fn history_eviction_drops_only_old_frames() {
    let mut w = small_window();
    for i in 0..20 {
        w.push(frame(i as f64 * 100.0, 90), 1500.0);
    }
    // cutoff = 1500 - 2000 = -500 -> nothing older than that, but the
    // min-buffer reserve keeps at least 3 anyway.
    assert_eq!(w.len(), 20);

    // Playhead at 2500: cutoff 500 -> frames 0..400 evicted (500 stays,
    // it is not *below* the cutoff).
    w.evict_old(2500.0);
    assert_eq!(w.oldest_ts_ms(), Some(500.0));
    assert!(w.len() >= 3);

    // Evicting again with the same playhead changes nothing.
    let len = w.len();
    w.evict_old(2500.0);
    assert_eq!(w.len(), len);
}

#[test]
fn history_eviction_keeps_buffer_bounded_with_reserve() {
    let mut w = small_window();
    for i in 0..30 {
        w.push(frame(i as f64 * 100.0, 90), 5000.0);
    }
    // cutoff = 3000 -> frames below 3000 evicted, but never below 3 frames.
    let oldest = w.oldest_ts_ms().unwrap();
    assert!(oldest >= 900.0, "oldest {oldest}"); // never below the reserve
    assert!(w.len() >= 3);
}

#[test]
fn budget_never_evicts_the_frame_being_shown() {
    let mut w = small_window();
    // 1500 bytes/frame against a 10 000 budget: six frames fit.
    let mut next = 0;
    for playhead in (0..5000).step_by(20).map(f64::from) {
        while w.has_room(playhead) {
            assert!(w.push(frame(next as f64 * 100.0, 1500), playhead));
            next += 1;
        }
        let shown = w.frame_for(playhead).unwrap().ts_ms;
        assert!(
            (shown - playhead).abs() <= 50.0,
            "shows {shown} at {playhead}"
        );
        assert!(w.bytes() <= 10_000, "bytes {}", w.bytes());
    }
    assert!(next >= 50, "decoding kept up: {next} frames");
}

#[test]
fn budget_smaller_than_the_reserve_still_plays_and_stays_bounded() {
    let mut w = small_window();
    let mut next = 0;
    for playhead in (0..3000).step_by(20).map(f64::from) {
        while w.has_room(playhead) {
            w.push(frame(next as f64 * 100.0, 9000), playhead);
            next += 1;
        }
        let shown = w.frame_for(playhead).unwrap().ts_ms;
        assert!(
            (shown - playhead).abs() <= 50.0,
            "shows {shown} at {playhead}"
        );
        // One shown frame plus the reserve of three upcoming ones.
        assert!(w.len() <= 4, "{} frames", w.len());
    }
}

#[test]
fn window_behind_a_jumped_playhead_catches_up() {
    let mut w = small_window();
    for i in 0..6 {
        w.push(frame(i as f64 * 100.0, 1500), 0.0);
    }
    assert!(!w.has_room(0.0), "budget is used up by upcoming frames");
    let mut next = 6;
    while w.has_room(4000.0) {
        w.push(frame(next as f64 * 100.0, 1500), 4000.0);
        next += 1;
    }
    assert_eq!(w.frame_for(4000.0).unwrap().ts_ms, 4000.0);
}

#[test]
fn a_jump_knows_whether_the_window_the_decoder_or_only_opening_helps() {
    let mut w = small_window();
    assert_eq!(w.reach(0.0, false), Reach::Soon);
    // Nothing comes any more, for example because it was opened at its end.
    assert_eq!(w.reach(0.0, true), Reach::Gone);
    for i in 0..10 {
        w.push(frame(i as f64 * 100.0, 90), 0.0);
    }
    for target in [-7_000.0, 0.0, 450.0, 900.0] {
        assert_eq!(w.reach(target, false), Reach::Here, "{target}");
    }
    // The decoder reads on for as long as it usually runs ahead.
    assert_eq!(w.reach(900.1, false), Reach::Soon);
    assert_eq!(w.reach(5_900.0, false), Reach::Soon);
    assert_eq!(w.reach(5_900.1, false), Reach::Far);
    // At the end of the video the last picture stands still.
    assert_eq!(w.reach(5_900.1, true), Reach::Here);
    // Pictures that were dropped do not come back, not even the first one.
    w.evict_old(2_500.0);
    assert_eq!(w.oldest_ts_ms(), Some(500.0));
    assert_eq!(w.reach(500.0, false), Reach::Here);
    w.evict_old(2_600.0);
    assert_eq!(w.oldest_ts_ms(), Some(600.0));
    for done in [false, true] {
        for target in [99.0, 0.0, -7_000.0] {
            assert_eq!(w.reach(target, done), Reach::Gone, "{target}");
        }
        // The song gets there sooner than a video that is opened again.
        for target in [100.0, 599.0] {
            assert_eq!(w.reach(target, done), Reach::Soon, "{target}");
        }
    }
}

/// The pictures of a 4K video fill the budget, so none are kept for a step back.
#[test]
fn a_small_step_back_is_near_even_without_history() {
    let mut w = FrameWindow::new(WindowConfig {
        max_buffer_bytes: 1_000,
        min_buffer_frames: 3,
        ..Default::default()
    });
    for i in 0..40 {
        let ts_ms = i as f64 * 40.0;
        w.push(frame(ts_ms, 100), ts_ms - 200.0);
    }
    let playhead_ms = 1_240.0;
    assert!(w.has_room(playhead_ms));
    assert_eq!(w.oldest_ts_ms(), Some(playhead_ms));
    assert_eq!(w.reach(playhead_ms, false), Reach::Here);
    for step in [10.0, 100.0] {
        assert_eq!(w.reach(playhead_ms - step, false), Reach::Soon, "{step}");
        assert_eq!(w.frame_for(playhead_ms - step).unwrap().ts_ms, playhead_ms);
    }
    assert_eq!(w.reach(playhead_ms - 1_000.0, false), Reach::Gone);
}

#[test]
fn lookahead_blocks_far_future_frames() {
    let mut w = small_window();
    w.push(frame(0.0, 900), 0.0);
    w.push(frame(100.0, 900), 0.0);
    // 6 s in the future, window lookahead 5 s: rejected.
    assert!(!w.push(frame(6100.0, 900), 0.0));
    assert_eq!(w.len(), 2);
}

#[test]
fn default_window_is_generous() {
    let c = WindowConfig::default();
    assert_eq!(c.lookahead_ms, 5000.0);
    assert_eq!(c.history_ms, 2000.0);
    assert_eq!(c.max_buffer_bytes, 1024 * 1024 * 1024);
    assert_eq!(c.min_buffer_frames, 10);
}
