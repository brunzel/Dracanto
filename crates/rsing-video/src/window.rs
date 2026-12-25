//! Sliding frame window: bounded decode-ahead buffer (by default lookahead
//! 5 s, history 2 s, byte budget 1 GB, minimum reserve 10 frames). The byte
//! budget limits how far decoding runs ahead; it never evicts a frame that is
//! still to be shown.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::frame::VideoFrame;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowConfig {
    /// Decode at most this far ahead of the playhead.
    pub lookahead_ms: f64,
    /// Frames older than playhead - history are evicted.
    pub history_ms: f64,
    /// Byte limit. Frames already shown are evicted first; then decoding
    /// waits. Only the `min_buffer_frames` reserve may exceed it.
    pub max_buffer_bytes: usize,
    /// Frames kept as history, and frames decoded ahead even over budget.
    pub min_buffer_frames: usize,
}

impl Default for WindowConfig {
    fn default() -> Self {
        WindowConfig {
            lookahead_ms: 5000.0,
            history_ms: 2000.0,
            max_buffer_bytes: 1024 * 1024 * 1024,
            min_buffer_frames: 10,
        }
    }
}

/// Whether the picture of a position is there after a jump.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    /// It is in the window. Beyond an end of the video that is its first or its
    /// last picture.
    Here,
    /// It comes there by going on.
    Soon,
    /// The decoder has a long way ahead. It gets there by going on, but if it was
    /// not on the way there already, opening the video again is faster.
    Far,
    /// Only opening the video again leads there.
    Gone,
}

/// If the oldest picture is no further ahead than this, the song reaches it before
/// the video could be opened again. Large pictures fill the budget, so none are
/// kept behind the playhead.
const SHORT_WAY_MS: f64 = 500.0;

/// Frame window guarded by the owner (decode thread + render thread share
/// it via a mutex; all mutation happens while holding it).
pub struct FrameWindow {
    pub frames: VecDeque<Arc<VideoFrame>>,
    pub config: WindowConfig,
    bytes: usize,
}

impl FrameWindow {
    pub fn new(config: WindowConfig) -> Self {
        FrameWindow {
            frames: VecDeque::new(),
            config,
            bytes: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn newest_ts_ms(&self) -> Option<f64> {
        self.frames.back().map(|f| f.ts_ms)
    }

    pub fn oldest_ts_ms(&self) -> Option<f64> {
        self.frames.front().map(|f| f.ts_ms)
    }

    /// Push a frame, applying history + budget eviction afterwards.
    /// Returns false if the frame is beyond the lookahead (caller should
    /// pause decoding until the playhead advances).
    pub fn push(&mut self, frame: Arc<VideoFrame>, playhead_ms: f64) -> bool {
        if let Some(newest) = self.newest_ts_ms() {
            if frame.ts_ms - newest > self.config.lookahead_ms
                && frame.ts_ms - playhead_ms > self.config.lookahead_ms
            {
                return false;
            }
        }
        self.bytes += frame.byte_size();
        self.frames.push_back(frame);
        self.evict_old(playhead_ms);
        self.evict_over_budget(playhead_ms, 0);
        true
    }

    /// Evict what is no longer needed and report whether another frame may be
    /// decoded now: neither the lookahead nor the byte budget is exhausted.
    pub fn has_room(&mut self, playhead_ms: f64) -> bool {
        let Some(newest) = self.frames.back() else {
            return true;
        };
        if newest.ts_ms - playhead_ms > self.config.lookahead_ms {
            return false;
        }
        let next = newest.byte_size();
        self.evict_old(playhead_ms);
        self.evict_over_budget(playhead_ms, next);
        if self.bytes + next <= self.config.max_buffer_bytes {
            return true;
        }
        // Always keep a few frames ahead, or playback would stall.
        let upcoming = self
            .frames
            .iter()
            .rev()
            .take_while(|f| f.ts_ms > playhead_ms)
            .count();
        upcoming < self.config.min_buffer_frames
    }

    /// Drop frames older than `playhead - history`, keeping the reserve.
    pub fn evict_old(&mut self, playhead_ms: f64) {
        let cutoff = playhead_ms - self.config.history_ms;
        while self.frames.len() > self.config.min_buffer_frames
            && self.frames.front().is_some_and(|f| f.ts_ms < cutoff)
        {
            let dropped = self.frames.pop_front().expect("checked non-empty");
            self.bytes -= dropped.byte_size();
        }
    }

    /// Drop already shown frames, oldest first, until `incoming` more bytes
    /// fit the budget. The frame at the playhead and later ones always stay.
    fn evict_over_budget(&mut self, playhead_ms: f64, incoming: usize) {
        while self.bytes + incoming > self.config.max_buffer_bytes
            && self.frames.get(1).is_some_and(|f| f.ts_ms <= playhead_ms)
        {
            let dropped = self.frames.pop_front().expect("checked non-empty");
            self.bytes -= dropped.byte_size();
        }
    }

    /// Whether [`frame_for`](Self::frame_for) has the picture of `target_ms`, and
    /// if not, what helps. `done`: the decoder has no more frames.
    pub fn reach(&self, target_ms: f64, done: bool) -> Reach {
        let (Some(oldest), Some(newest)) = (self.oldest_ts_ms(), self.newest_ts_ms()) else {
            return if done { Reach::Gone } else { Reach::Soon };
        };
        // Before its beginning a video shows its first picture.
        let target_ms = target_ms.max(0.0);
        if target_ms < oldest - SHORT_WAY_MS {
            Reach::Gone
        } else if target_ms < oldest {
            Reach::Soon
        } else if target_ms <= newest || done {
            Reach::Here
        } else if target_ms - newest <= self.config.lookahead_ms {
            Reach::Soon
        } else {
            Reach::Far
        }
    }

    /// Nearest frame to `target_ms` within the window; targets outside the
    /// window clamp onto the first or last frame.
    pub fn frame_for(&self, target_ms: f64) -> Option<Arc<VideoFrame>> {
        if self.frames.is_empty() {
            return None;
        }
        // Binary search: frames are ordered by ts_ms.
        let idx = match self
            .frames
            .binary_search_by(|f| f.ts_ms.total_cmp(&target_ms))
        {
            Ok(i) => i,
            Err(0) => 0,
            Err(i) if i == self.frames.len() => i - 1,
            Err(i) => {
                let before = &self.frames[i - 1];
                let after = &self.frames[i];
                if (before.ts_ms - target_ms).abs() <= (after.ts_ms - target_ms).abs() {
                    i - 1
                } else {
                    i
                }
            }
        };
        self.frames.get(idx).cloned()
    }
}
