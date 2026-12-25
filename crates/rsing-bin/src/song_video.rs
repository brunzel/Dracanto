//! Opens and closes song videos off the UI thread.
//!
//! Opening a container and its hardware decoder takes 50-300 ms, and closing
//! one joins its decode thread. A single worker does both, so rapid song
//! changes cannot pile up threads. A [`Slot`] stands for one requested video:
//! dropping it cancels the opening or hands the open video back for closing,
//! and a result nobody waits for any more is closed right on the worker.

use rsing_audio::SongClock;
use rsing_video::{VideoFrame, VideoPlayer};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};

type Open<T> = Box<dyn FnOnce() -> Option<T> + Send>;

enum Job<T> {
    Open {
        open: Open<T>,
        cancelled: Arc<AtomicBool>,
        reply: mpsc::Sender<T>,
    },
    Close(T),
}

enum State<T> {
    Opening(mpsc::Receiver<T>),
    Ready(T),
    /// No usable video; the scene continues without one.
    Missing,
}

pub(crate) struct Slot<T: Send + 'static = VideoPlayer> {
    state: State<T>,
    cancelled: Arc<AtomicBool>,
    worker: mpsc::Sender<Job<T>>,
}

impl<T: Send + 'static> Slot<T> {
    /// The video once it is open.
    pub(crate) fn ready(&mut self) -> Option<&T> {
        if let State::Opening(result) = &self.state {
            match result.try_recv() {
                Ok(video) => self.state = State::Ready(video),
                Err(mpsc::TryRecvError::Empty) => {}
                Err(mpsc::TryRecvError::Disconnected) => self.state = State::Missing,
            }
        }
        match &self.state {
            State::Ready(video) => Some(video),
            _ => None,
        }
    }

    /// True while the worker has not finished opening the video.
    pub(crate) fn opening(&mut self) -> bool {
        self.ready();
        matches!(self.state, State::Opening(_))
    }
}

impl<T: Send + 'static> Drop for Slot<T> {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        self.ready();
        if let State::Ready(video) = std::mem::replace(&mut self.state, State::Missing) {
            // Without a worker the video is closed here, by the failed send.
            let _ = self.worker.send(Job::Close(video));
        }
    }
}

pub(crate) struct Worker<T: Send + 'static = VideoPlayer> {
    jobs: mpsc::Sender<Job<T>>,
}

impl<T: Send + 'static> Worker<T> {
    pub(crate) fn new() -> Self {
        let (jobs, requests) = mpsc::channel::<Job<T>>();
        std::thread::Builder::new()
            .name("rsing-song-video".into())
            .spawn(move || {
                while let Ok(job) = requests.recv() {
                    match job {
                        Job::Close(video) => drop(video),
                        Job::Open { cancelled, .. } if cancelled.load(Ordering::Acquire) => {}
                        Job::Open {
                            open,
                            cancelled,
                            reply,
                        } => {
                            let video = open();
                            if cancelled.load(Ordering::Acquire) {
                                continue;
                            }
                            if let Some(video) = video {
                                let _ = reply.send(video);
                            }
                        }
                    }
                }
            })
            .expect("spawn song video worker");
        Self { jobs }
    }

    fn slot(&self, state: State<T>, cancelled: Arc<AtomicBool>) -> Slot<T> {
        Slot {
            state,
            cancelled,
            worker: self.jobs.clone(),
        }
    }

    pub(crate) fn open_with(&self, open: Open<T>) -> Slot<T> {
        let (reply, result) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        // A failed send drops `reply`, which reads as a missing video.
        let _ = self.jobs.send(Job::Open {
            open,
            cancelled: cancelled.clone(),
            reply,
        });
        self.slot(State::Opening(result), cancelled)
    }

    /// Wrap a video that another loader has opened already.
    pub(crate) fn adopt(&self, video: T) -> Slot<T> {
        self.slot(State::Ready(video), Default::default())
    }
}

impl Worker {
    /// Open the picture that belongs to the song position `start_ms`.
    pub(crate) fn open(
        &self,
        path: PathBuf,
        clock: Arc<SongClock>,
        gap_ms: f64,
        start_ms: f64,
    ) -> Slot {
        self.open_found(
            move || path.is_file().then_some(path),
            clock,
            gap_ms,
            start_ms,
        )
    }

    /// The same for the `name` that a chart in `folder` has for its video.
    pub(crate) fn open_named(
        &self,
        folder: PathBuf,
        name: String,
        clock: Arc<SongClock>,
        gap_ms: f64,
        start_ms: f64,
    ) -> Slot {
        let find = move || {
            let name = rsing_library::resolve_name(&folder, Some(&name))?;
            Some(folder.join(name))
        };
        self.open_found(find, clock, gap_ms, start_ms)
    }

    /// The worker looks for the file as well, since a disk can be slow.
    fn open_found(
        &self,
        find: impl FnOnce() -> Option<PathBuf> + Send + 'static,
        clock: Arc<SongClock>,
        gap_ms: f64,
        start_ms: f64,
    ) -> Slot {
        self.open_with(Box::new(move || {
            let path = find()?;
            let offset = (start_ms + gap_ms).max(0.0);
            VideoPlayer::open_at(path, clock, gap_ms, Default::default(), offset)
                .map_err(|e| eprintln!("[rsing] video open failed: {e}"))
                .ok()
        }))
    }
}

/// The selected song's video, opened while the countdown runs. It decodes its
/// first frames against `clock`, which becomes the song's clock.
pub(crate) struct Prepared {
    path: PathBuf,
    gap_ms: f64,
    start_ms: f64,
    pub(crate) clock: Arc<SongClock>,
    pub(crate) slot: Slot,
}

impl Prepared {
    pub(crate) fn new(worker: &Worker, path: PathBuf, gap_ms: f64, start_ms: f64) -> Self {
        let clock = Arc::new(SongClock::new());
        // Decoding begins around the position where the song will start.
        clock.set_position_ms(start_ms);
        let slot = worker.open(path.clone(), clock.clone(), gap_ms, start_ms);
        Self {
            path,
            gap_ms,
            start_ms,
            clock,
            slot,
        }
    }

    pub(crate) fn is_for(&self, path: &Path, gap_ms: f64, start_ms: f64) -> bool {
        self.path == path && self.gap_ms == gap_ms && self.start_ms == start_ms
    }
}

/// What the video has for one position of the song.
struct Sample {
    frame: Arc<VideoFrame>,
    target_ms: f64,
    /// Time since the last picture of a video that is over.
    overrun_ms: f64,
}

/// The video layer of one drawn frame, over the normal background.
#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) frame: Arc<VideoFrame>,
    pub(crate) alpha: f32,
}

/// Turns the video of a song into a calm picture: it stays while a skip opens
/// the video at the new position, and gives way to the normal background when
/// the video ends before the song. All times are song times, so a pause holds
/// them as well.
#[derive(Default)]
pub(crate) struct Picture {
    shown: Option<Arc<VideoFrame>>,
    /// Until this position a new video may take to reach the song.
    catching_up_until_ms: Option<f64>,
    /// The video ended before the song; only the background is left.
    ended: bool,
}

impl Picture {
    /// The song continues at `to_ms`, where its video is still being opened.
    pub(crate) fn skip(&mut self, to_ms: f64) {
        const PATIENCE_MS: f64 = 1_000.0;
        self.catching_up_until_ms = Some(to_ms + PATIENCE_MS);
    }

    /// The picture that was shown last, while the video has none for the position.
    pub(crate) fn last(&self) -> Option<Layer> {
        let frame = self.shown.clone()?;
        Some(Layer { frame, alpha: 1.0 })
    }

    /// The layer to draw at `clock_ms`, if there is one.
    pub(crate) fn layer(&mut self, video: &mut Option<Slot>, clock_ms: f64) -> Option<Layer> {
        let opening = video.as_mut().is_some_and(Slot::opening);
        let sample = video.as_mut().and_then(Slot::ready).and_then(|video| {
            Some(Sample {
                frame: video.frame_for(clock_ms)?,
                target_ms: clock_ms + video.video_gap_ms(),
                overrun_ms: video.overrun_ms(clock_ms),
            })
        });
        let layer = self.advance(sample, opening, clock_ms);
        if self.ended && self.catching_up_until_ms.is_none() {
            // Its last pictures take up to a gigabyte that nobody sees again.
            *video = None;
        }
        layer
    }

    fn advance(&mut self, sample: Option<Sample>, opening: bool, clock_ms: f64) -> Option<Layer> {
        /// Pictures further behind belong to the run-up from a keyframe.
        const IN_PLACE_MS: f64 = 60.0;
        /// A video that ends together with the song just stops.
        const STILL_MS: f64 = 500.0;
        const FADE_MS: f64 = 1_000.0;

        if self.ended && self.catching_up_until_ms.is_none() {
            return None;
        }
        if let Some(until_ms) = self.catching_up_until_ms {
            let in_place = match &sample {
                Some(s) => {
                    s.frame.ts_ms >= s.target_ms - IN_PLACE_MS
                        || s.overrun_ms > 0.0
                        || clock_ms >= until_ms
                }
                None => !opening && clock_ms >= until_ms,
            };
            if !in_place {
                return self.last();
            }
            self.catching_up_until_ms = None;
            self.shown = None;
            self.ended = false;
        }
        let Sample {
            frame, overrun_ms, ..
        } = sample?;
        let alpha = 1.0 - ((overrun_ms - STILL_MS) / FADE_MS).clamp(0.0, 1.0);
        if alpha == 0.0 {
            *self = Self {
                ended: true,
                ..Self::default()
            };
            return None;
        }
        self.shown = Some(frame.clone());
        Some(Layer {
            frame,
            alpha: alpha as f32,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::{Duration, Instant};

    /// Stand-in for a player: notes the thread that closed it.
    struct Video(&'static str, Arc<Mutex<Vec<(&'static str, String)>>>);
    impl Drop for Video {
        fn drop(&mut self) {
            let thread = std::thread::current().name().unwrap_or("?").to_string();
            self.1.lock().unwrap().push((self.0, thread));
        }
    }

    fn wait(mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn cancelled_and_replaced_videos_are_closed_on_the_worker() {
        let worker = Worker::<Video>::new();
        let closed = Arc::new(Mutex::new(Vec::new()));
        let (release, gate) = mpsc::channel::<()>();
        let (entered_tx, entered) = mpsc::channel::<()>();
        let log = closed.clone();
        let running = worker.open_with(Box::new(move || {
            entered_tx.send(()).unwrap();
            gate.recv().unwrap();
            Some(Video("running", log))
        }));
        entered.recv().unwrap();
        // Rapid changes: none of the queued ones may even be opened.
        for _ in 0..20 {
            drop(worker.open_with(Box::new(|| panic!("cancelled video was opened"))));
        }
        let log = closed.clone();
        let mut last = worker.open_with(Box::new(move || Some(Video("last", log))));
        assert!(last.opening());
        drop(running); // Must not wait for the opening that still runs.
        release.send(()).unwrap();
        wait(|| last.ready().is_some());
        assert_eq!(last.ready().unwrap().0, "last");
        assert!(!last.opening());
        drop(last);
        drop(worker.adopt(Video("adopted", closed.clone())));
        wait(|| closed.lock().unwrap().len() == 3);
        let on_worker = |name| (name, "rsing-song-video".to_string());
        assert_eq!(
            *closed.lock().unwrap(),
            [
                on_worker("running"),
                on_worker("last"),
                on_worker("adopted")
            ]
        );
    }

    /// The video has the picture of `ts_ms` for `clock_ms`, without a gap.
    fn sample(ts_ms: f64, clock_ms: f64, overrun_ms: f64) -> Option<Sample> {
        let mut frame = VideoFrame::default();
        frame.ts_ms = ts_ms;
        Some(Sample {
            frame: Arc::new(frame),
            target_ms: clock_ms,
            overrun_ms,
        })
    }

    fn seen(layer: Option<Layer>) -> Option<(f64, f32)> {
        layer.map(|layer| (layer.frame.ts_ms, layer.alpha))
    }

    #[test]
    fn a_skip_keeps_the_last_picture_until_the_video_is_in_place() {
        let mut picture = Picture::default();
        let shown = picture.advance(sample(6_000.0, 6_010.0, 0.0), false, 6_010.0);
        assert_eq!(seen(shown), Some((6_000.0, 1.0)));

        picture.skip(48_400.0);
        // Opening, still without a picture, then racing from a keyframe.
        let steps = [
            (None, true, 48_400.0),
            (None, false, 48_420.0),
            (sample(40_000.0, 48_440.0, 0.0), false, 48_440.0),
            (sample(45_000.0, 48_460.0, 0.0), false, 48_460.0),
        ];
        for (sample, opening, clock) in steps {
            let layer = picture.advance(sample, opening, clock);
            assert_eq!(seen(layer), Some((6_000.0, 1.0)), "at {clock}");
        }
        let layer = picture.advance(sample(48_450.0, 48_480.0, 0.0), false, 48_480.0);
        assert_eq!(seen(layer), Some((48_450.0, 1.0)));
        // From now on a late picture is only a late picture.
        let layer = picture.advance(sample(48_500.0, 48_700.0, 0.0), false, 48_700.0);
        assert_eq!(seen(layer), Some((48_500.0, 1.0)));
    }

    #[test]
    fn a_slow_or_missing_video_does_not_keep_the_old_picture_forever() {
        for (after, expected) in [
            (sample(40_000.0, 49_400.0, 0.0), Some((40_000.0, 1.0))),
            (None, None),
        ] {
            let mut picture = Picture::default();
            picture.advance(sample(6_000.0, 6_000.0, 0.0), false, 6_000.0);
            picture.skip(48_400.0);
            assert!(picture.advance(None, false, 49_399.0).is_some());
            assert_eq!(seen(picture.advance(after, false, 49_400.0)), expected);
        }
        // While the file is still being opened, the old one is better than none.
        let mut picture = Picture::default();
        picture.advance(sample(6_000.0, 6_000.0, 0.0), false, 6_000.0);
        picture.skip(48_400.0);
        assert!(picture.advance(None, true, 55_000.0).is_some());
    }

    #[test]
    fn a_video_that_ends_early_gives_way_to_the_background() {
        let mut picture = Picture::default();
        let mut alpha = |clock: f64| {
            let layer = picture.advance(sample(9_960.0, clock, clock - 9_960.0), false, clock);
            seen(layer).map(|(_, alpha)| alpha)
        };
        assert_eq!(alpha(10_000.0), Some(1.0));
        assert_eq!(alpha(10_460.0), Some(1.0));
        assert_eq!(alpha(10_960.0), Some(0.5));
        assert_eq!(alpha(11_460.0), None);
        assert_eq!(alpha(11_500.0), None);
        assert!(picture.ended);

        // A skip to a position after the end shows none of its pictures.
        picture.skip(20_000.0);
        assert!(picture.advance(None, true, 20_000.0).is_none());
        let racing = sample(9_000.0, 20_020.0, 0.0);
        assert!(picture.advance(racing, false, 20_020.0).is_none());
        let over = sample(9_960.0, 20_040.0, 10_080.0);
        assert!(picture.advance(over, false, 20_040.0).is_none());
        assert!(picture.ended);
    }

    #[test]
    fn only_a_video_that_is_over_is_closed() {
        let worker = Worker::new();
        let (release, gate) = mpsc::channel::<()>();
        let mut video = Some(worker.open_with(Box::new(move || {
            gate.recv().unwrap();
            None
        })));
        let mut picture = Picture {
            ended: true,
            ..Default::default()
        };
        // The new position may have a picture again.
        picture.skip(5_000.0);
        assert!(picture.layer(&mut video, 5_000.0).is_none());
        assert!(picture.ended && video.is_some());
        release.send(()).unwrap();
        wait(|| !video.as_mut().unwrap().opening());
        assert!(picture.layer(&mut video, 6_000.0).is_none());
        assert!(!picture.ended);

        picture.ended = true;
        assert!(picture.layer(&mut video, 6_020.0).is_none());
        assert!(video.is_none());
    }

    #[test]
    fn missing_and_damaged_videos_settle_without_a_player() {
        let worker = Worker::new();
        let dir = tempfile::tempdir().unwrap();
        let damaged = dir.path().join("damaged.mp4");
        std::fs::write(&damaged, b"not a video").unwrap();
        for path in [dir.path().join("missing.mp4"), damaged] {
            let mut slot = worker.open(path, Arc::new(SongClock::new()), 0.0, 0.0);
            wait(|| !slot.opening());
            assert!(slot.ready().is_none());
        }
    }
}
