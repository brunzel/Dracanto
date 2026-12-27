//! The camera that films the singers.
//!
//! Every open camera has a thread of its own, which keeps only the newest
//! picture. Nobody waits for that thread: opening can take seconds, and a
//! camera without pictures can block it. Nothing is ever stored.
//!
//! `RSING_CAMERA=test` replaces all devices with a moving test picture.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

pub use crate::camera_format::{Layout, RawFrame};
pub use crate::camera_pattern::TestPattern;

/// A camera that shows nothing for so long is gone: unplugged, covered by a
/// closed lid, or taken over by another program.
const SILENCE: Duration = Duration::from_secs(3);
/// Cameras of a telephone or behind a hub need their time.
const PATIENCE: Duration = Duration::from_secs(12);
/// So many unusable pictures in a row, and there will be no good one.
const BAD_PICTURES: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CameraState {
    Starting,
    /// The system asks the player for the permission.
    Asking,
    Running,
    /// The player or the system does not allow it.
    Refused,
    /// There is no camera, or not the chosen one.
    Missing,
    /// It cannot be used, for example because another program does.
    Failed,
    /// It ran, but sends no more pictures.
    Lost,
    /// The system has no media functions, as Windows N without its media pack.
    Unsupported,
}

impl CameraState {
    /// It runs or may still do so.
    pub fn alive(self) -> bool {
        matches!(self, Self::Starting | Self::Asking | Self::Running)
    }
}

/// What the player wants to see.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CameraRequest {
    /// One of [`names`]; `None` takes the first camera that works.
    pub name: Option<String>,
    /// The nearest size that the camera has is used.
    pub size: (u32, u32),
}

/// Something that delivers pictures. It lives on the thread of its camera, and
/// dropping it releases the device.
pub trait Source {
    /// Wait for the next picture. `None` after a while without one, so that the
    /// thread can look whether it is still needed.
    fn next(&mut self) -> Result<Option<RawFrame>, CameraState>;
}

/// The connection of a source that is being opened to its [`Camera`].
pub struct Opening<'a> {
    stop: &'a AtomicBool,
    report: &'a dyn Fn(CameraState),
}

impl Opening<'_> {
    /// Nobody wants the camera any more.
    pub fn cancelled(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }

    /// `true` while the system waits for an answer of the player.
    pub fn asking(&self, asking: bool) {
        (self.report)(if asking {
            CameraState::Asking
        } else {
            CameraState::Starting
        });
    }
}

struct Progress<T> {
    state: CameraState,
    newest: Option<Arc<T>>,
    /// Of the last picture, or of the last change of the state.
    since: Instant,
}

struct Shared<T> {
    stop: AtomicBool,
    progress: Mutex<Progress<T>>,
}

impl<T> Shared<T> {
    fn progress(&self) -> MutexGuard<'_, Progress<T>> {
        self.progress.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn report(&self, state: CameraState) {
        let mut progress = self.progress();
        progress.state = state;
        progress.since = Instant::now();
        if state != CameraState::Running {
            progress.newest = None;
        }
    }

    fn state_at(&self, now: Instant) -> CameraState {
        let progress = self.progress();
        let waited = now.saturating_duration_since(progress.since);
        match progress.state {
            CameraState::Running if waited > SILENCE => CameraState::Lost,
            CameraState::Starting if waited > PATIENCE => CameraState::Failed,
            state => state,
        }
    }
}

/// A camera in use. Dropping it releases the device soon, without waiting.
/// `T` is what a picture was turned into on the thread of the camera.
pub struct Camera<T> {
    shared: Arc<Shared<T>>,
}

impl<T: Send + Sync + 'static> Camera<T> {
    /// Use a camera of this computer. The first time, macOS asks the player.
    pub fn open(
        request: CameraRequest,
        convert: impl FnMut(RawFrame) -> Option<T> + Send + 'static,
    ) -> Self {
        Self::open_with(
            move |opening| crate::camera_source::open(&request, opening),
            convert,
        )
    }

    /// The same with any source. `open` and `convert` run on the new thread.
    pub fn open_with(
        open: impl FnOnce(&Opening) -> Result<Box<dyn Source>, CameraState> + Send + 'static,
        convert: impl FnMut(RawFrame) -> Option<T> + Send + 'static,
    ) -> Self {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            progress: Mutex::new(Progress {
                state: CameraState::Starting,
                newest: None,
                since: Instant::now(),
            }),
        });
        let mine = shared.clone();
        let thread = std::thread::Builder::new()
            .name("rsing-camera".into())
            .spawn(move || {
                // The bindings turn errors of the system into panics.
                let end = catch_unwind(AssertUnwindSafe(|| film(&mine, open, convert)));
                mine.report(end.unwrap_or(CameraState::Failed));
            });
        if thread.is_err() {
            shared.report(CameraState::Failed);
        }
        Self { shared }
    }

    pub fn state(&self) -> CameraState {
        self.shared.state_at(Instant::now())
    }

    /// The newest picture, while the camera runs.
    pub fn newest(&self) -> Option<Arc<T>> {
        let running = self.state() == CameraState::Running;
        self.shared.progress().newest.clone().filter(|_| running)
    }
}

impl<T> Drop for Camera<T> {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
    }
}

/// Deliver pictures until nobody wants them or the camera fails. The source is
/// gone when this returns.
fn film<T>(
    shared: &Shared<T>,
    open: impl FnOnce(&Opening) -> Result<Box<dyn Source>, CameraState>,
    mut convert: impl FnMut(RawFrame) -> Option<T>,
) -> CameraState {
    let opening = Opening {
        stop: &shared.stop,
        report: &|state| shared.report(state),
    };
    let mut source = match open(&opening) {
        Ok(source) => source,
        Err(state) => return state,
    };
    let mut bad = 0;
    while !opening.cancelled() {
        let frame = match source.next() {
            Ok(Some(frame)) => frame,
            Ok(None) => continue,
            Err(state) => return state,
        };
        match convert(frame) {
            Some(picture) => {
                bad = 0;
                let mut progress = shared.progress();
                progress.state = CameraState::Running;
                progress.newest = Some(Arc::new(picture));
                progress.since = Instant::now();
            }
            None => bad += 1,
        }
        if bad >= BAD_PICTURES {
            eprintln!("[camera] its pictures cannot be decoded");
            return CameraState::Failed;
        }
    }
    // The state of a camera that nobody holds.
    CameraState::Lost
}

/// The names of all cameras from the last search, in the order of the system.
/// Equal names are numbered.
pub fn names() -> Vec<String> {
    LIST.get().map(|list| list.names()).unwrap_or_default()
}

/// Look for cameras in the background, unless the last search is younger than
/// `age`. It opens no camera and asks for no permission.
pub fn refresh(age: Duration) {
    LIST.get_or_init(Default::default)
        .refresh(age, crate::camera_source::names);
}

static LIST: std::sync::OnceLock<List> = std::sync::OnceLock::new();

#[derive(Default)]
struct Found {
    names: Vec<String>,
    searched: Option<Instant>,
    /// A search that never ends stays the only one.
    searching: bool,
}

#[derive(Clone, Default)]
struct List(Arc<Mutex<Found>>);

impl List {
    fn found(&self) -> MutexGuard<'_, Found> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn names(&self) -> Vec<String> {
        self.found().names.clone()
    }

    fn refresh(&self, age: Duration, search: impl FnOnce() -> Vec<String> + Send + 'static) {
        {
            let mut found = self.found();
            let fresh = found.searched.is_some_and(|at| at.elapsed() < age);
            if found.searching || fresh {
                return;
            }
            found.searching = true;
        }
        let list = self.clone();
        let thread = std::thread::Builder::new()
            .name("rsing-camera-enum".into())
            .spawn(move || {
                let names = catch_unwind(AssertUnwindSafe(search)).unwrap_or_default();
                list.finish(names);
            });
        if thread.is_err() {
            self.finish(Vec::new());
        }
    }

    fn finish(&self, names: Vec<String>) {
        *self.found() = Found {
            names,
            searched: Some(Instant::now()),
            searching: false,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn wait(mut done: impl FnMut() -> bool) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while !done() {
            assert!(Instant::now() < deadline, "timed out");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Delivers what the test sends, and says when it is released.
    struct Script {
        steps: mpsc::Receiver<Result<Option<RawFrame>, CameraState>>,
        released: mpsc::Sender<()>,
    }

    impl Source for Script {
        fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
            match self.steps.recv_timeout(Duration::from_millis(1)) {
                Ok(step) => step,
                Err(_) => Ok(None),
            }
        }
    }

    impl Drop for Script {
        fn drop(&mut self) {
            let _ = self.released.send(());
        }
    }

    type Steps = mpsc::Sender<Result<Option<RawFrame>, CameraState>>;

    /// A camera whose pictures are only their width; odd ones are unusable.
    fn scripted() -> (Camera<u32>, Steps, mpsc::Receiver<()>) {
        let (send, steps) = mpsc::channel();
        let (released, wait_released) = mpsc::channel();
        let camera = Camera::open_with(
            move |_| Ok(Box::new(Script { steps, released }) as Box<dyn Source>),
            |frame| (frame.width % 4 == 0).then_some(frame.width),
        );
        (camera, send, wait_released)
    }

    fn picture(width: u32) -> Result<Option<RawFrame>, CameraState> {
        Ok(Some(TestPattern::new(width, 2, Layout::Yuyv).picture(0)))
    }

    #[test]
    fn only_the_newest_picture_is_kept_and_dropping_releases_the_device() {
        let (camera, steps, released) = scripted();
        assert_eq!(camera.state(), CameraState::Starting);
        assert!(camera.newest().is_none());
        for width in [4, 8, 12] {
            steps.send(picture(width)).unwrap();
        }
        wait(|| camera.newest().as_deref() == Some(&12));
        assert_eq!(camera.state(), CameraState::Running);
        assert!(released.try_recv().is_err());
        drop(camera);
        released.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn a_lost_camera_shows_no_old_picture_and_is_released() {
        let (camera, steps, released) = scripted();
        steps.send(picture(4)).unwrap();
        wait(|| camera.newest().is_some());
        steps.send(Err(CameraState::Lost)).unwrap();
        wait(|| camera.state() == CameraState::Lost);
        assert!(camera.newest().is_none());
        released.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn a_silent_camera_counts_as_lost_and_a_slow_start_as_failed() {
        let (camera, steps, _released) = scripted();
        let later = |by: Duration| camera.shared.state_at(Instant::now() + by);
        assert_eq!(later(SILENCE * 2), CameraState::Starting);
        assert_eq!(later(PATIENCE * 2), CameraState::Failed);
        steps.send(picture(4)).unwrap();
        wait(|| camera.state() == CameraState::Running);
        assert_eq!(later(SILENCE * 2), CameraState::Lost);
        // The player may take any time for the question of the system.
        camera.shared.report(CameraState::Asking);
        assert_eq!(later(PATIENCE * 100), CameraState::Asking);
    }

    #[test]
    fn single_bad_pictures_are_skipped_and_only_bad_ones_are_a_failure() {
        let (camera, steps, _released) = scripted();
        for _ in 0..3 {
            for _ in 0..BAD_PICTURES - 1 {
                steps.send(picture(2)).unwrap();
            }
            steps.send(picture(4)).unwrap();
        }
        wait(|| camera.state() == CameraState::Running);
        for _ in 0..BAD_PICTURES {
            steps.send(picture(2)).unwrap();
        }
        wait(|| camera.state() == CameraState::Failed);
    }

    #[test]
    fn refusals_and_panics_end_as_a_state() {
        for end in [
            CameraState::Refused,
            CameraState::Missing,
            CameraState::Unsupported,
        ] {
            let camera = Camera::<u32>::open_with(move |_| Err(end), |_| None);
            wait(|| camera.state() == end);
            assert!(!end.alive());
        }
        let camera = Camera::<u32>::open_with(|_| panic!("expected by this test"), |_| None);
        wait(|| camera.state() == CameraState::Failed);
    }

    #[test]
    fn a_camera_that_is_still_being_opened_can_be_cancelled() {
        let (asked, wait_asked) = mpsc::channel();
        let (ended, wait_ended) = mpsc::channel();
        let camera = Camera::<u32>::open_with(
            move |opening| {
                opening.asking(true);
                asked.send(()).unwrap();
                while !opening.cancelled() {
                    std::thread::sleep(Duration::from_millis(1));
                }
                ended.send(()).unwrap();
                Err(CameraState::Failed)
            },
            |_| None,
        );
        wait_asked.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(camera.state(), CameraState::Asking);
        drop(camera);
        wait_ended.recv_timeout(Duration::from_secs(5)).unwrap();
    }

    #[test]
    fn one_search_at_a_time_and_not_more_often_than_asked() {
        let list = List::default();
        let (release, gate) = mpsc::channel::<()>();
        list.refresh(Duration::ZERO, move || {
            gate.recv().unwrap();
            vec!["Desk".into()]
        });
        list.refresh(Duration::ZERO, || panic!("a second search"));
        assert!(list.names().is_empty());
        release.send(()).unwrap();
        wait(|| list.names() == ["Desk"]);
        list.refresh(Duration::from_secs(60), || panic!("too early"));
        list.refresh(Duration::ZERO, Vec::new);
        wait(|| list.names().is_empty());
    }
}
