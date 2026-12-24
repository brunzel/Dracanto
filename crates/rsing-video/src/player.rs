//! Video player: background decode thread feeding a sliding frame window,
//! frame selection driven by the master song clock (+ `VIDEOGAP`).
//!
//! Each player has one decode-ahead thread; a seek opens a new player.
//! Without a frame to show, `frame_for` returns `None` (the UI renders a
//! background image instead).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use rsing_audio::SongClock;

use crate::frame::VideoFrame;
use crate::window::{FrameWindow, WindowConfig};

struct PlayerShared {
    window: FrameWindow,
    /// Set when the decoder has no more frames.
    done: bool,
}

pub struct VideoPlayer {
    shared: Arc<Mutex<PlayerShared>>,
    stop: Arc<AtomicBool>,
    decode_thread: Option<JoinHandle<()>>,
    pub video_gap_ms: f64,
    /// Video dimensions (0x0 when no video loaded).
    pub width: u32,
    pub height: u32,
    pub duration_ms: f64,
}

impl VideoPlayer {
    /// Open a video and start the decode thread. `clock` is the master
    /// song clock; the decode-ahead window is managed against it.
    pub fn open(
        path: impl Into<PathBuf>,
        clock: Arc<SongClock>,
        video_gap_ms: f64,
        window_config: WindowConfig,
    ) -> Result<Self, String> {
        Self::open_at(path, clock, video_gap_ms, window_config, 0.0)
    }

    /// Open a video and begin decoding near `start_offset_ms` in the video
    /// timeline. The decoder seeks backward to a keyframe and decodes forward;
    /// frame selection still follows `clock + video_gap_ms`.
    pub fn open_at(
        path: impl Into<PathBuf>,
        clock: Arc<SongClock>,
        video_gap_ms: f64,
        window_config: WindowConfig,
        start_offset_ms: f64,
    ) -> Result<Self, String> {
        let mut decoder = crate::decoder::VideoDecoder::open(path.into())?;
        if start_offset_ms > 0.0 {
            decoder.seek_to_ms(start_offset_ms)?;
        }
        Self::from_decoder(decoder, clock, video_gap_ms, window_config)
    }

    /// Start playback from an already opened (and optionally seeked) decoder.
    /// This lets background loaders inspect duration and choose a start point
    /// without opening the media container twice.
    pub fn from_decoder(
        decoder: crate::decoder::VideoDecoder,
        clock: Arc<SongClock>,
        video_gap_ms: f64,
        window_config: WindowConfig,
    ) -> Result<Self, String> {
        let (width, height, duration_ms) = (decoder.width, decoder.height, decoder.duration_ms);
        let shared = Arc::new(Mutex::new(PlayerShared {
            window: FrameWindow::new(window_config),
            done: false,
        }));
        let stop = Arc::new(AtomicBool::new(false));

        let decode_shared = Arc::clone(&shared);
        let decode_stop = Arc::clone(&stop);
        let handle = std::thread::Builder::new()
            .name("rsing-video-decode".into())
            .spawn(move || {
                let mut decoder = decoder;
                loop {
                    if decode_stop.load(Ordering::Relaxed) {
                        return;
                    }
                    // Pause decoding while sufficiently ahead of the clock or
                    // while the byte budget is used up by upcoming frames.
                    // NOTE: the guard must be dropped before sleeping — an
                    // `if let` scrutinee temporary would live through the
                    // whole statement (incl. the sleep) and starve readers.
                    let has_room = decode_shared
                        .lock()
                        .expect("video shared")
                        .window
                        .has_room(clock.position_ms() + video_gap_ms);
                    if !has_room {
                        std::thread::sleep(Duration::from_millis(4));
                        continue;
                    }
                    let Some(frame) = decoder.next_frame() else {
                        decode_shared.lock().expect("video shared").done = true;
                        return;
                    };
                    let mut sh = decode_shared.lock().expect("video shared");
                    let frame = Arc::new(frame);
                    sh.window.push(frame, clock.position_ms() + video_gap_ms);
                }
            })
            .map_err(|e| format!("spawn decode thread: {e}"))?;

        Ok(VideoPlayer {
            shared,
            stop,
            decode_thread: Some(handle),
            video_gap_ms,
            width,
            height,
            duration_ms,
        })
    }

    /// The frame closest to `clock_ms + video_gap_ms` within the window,
    /// or `None` while the window is empty.
    pub fn frame_for(&self, clock_ms: f64) -> Option<Arc<VideoFrame>> {
        let sh = self.shared.lock().expect("video shared");
        sh.window.frame_for(clock_ms + self.video_gap_ms)
    }

    /// How long the last picture has been standing still because the video is
    /// over. Zero while there is more to come, and for a file with one picture
    /// only, which was made to stand still.
    pub fn overrun_ms(&self, clock_ms: f64) -> f64 {
        let sh = self.shared.lock().expect("video shared");
        match sh.window.frames.back() {
            Some(last) if sh.done && sh.window.len() > 1 => {
                (clock_ms + self.video_gap_ms - last.ts_ms).max(0.0)
            }
            _ => 0.0,
        }
    }

    pub fn is_playing(&self) -> bool {
        let sh = self.shared.lock().expect("video shared");
        !sh.done || !sh.window.is_empty()
    }

    /// Number of buffered frames (diagnostics/tests).
    pub fn buffered(&self) -> usize {
        self.shared.lock().expect("video shared").window.len()
    }

    pub fn window_bytes(&self) -> usize {
        self.shared.lock().expect("video shared").window.bytes()
    }
}

impl Drop for VideoPlayer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(handle) = self.decode_thread.take() {
            let _ = handle.join();
        }
    }
}
