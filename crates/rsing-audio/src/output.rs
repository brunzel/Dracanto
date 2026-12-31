//! The thread that owns every output stream.
//!
//! Opening, pausing and closing a device stream takes between 10 ms and almost
//! a second, and a cpal stream has to stay on the thread that made it. One
//! thread does all of this, so the UI never waits for a device. A [`Stream`] is
//! the handle of one requested output: it exists at once and is heard as soon
//! as the device asks for samples.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{mpsc, Arc, OnceLock};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

use crate::player::FADE_OUT_MS;

/// How long a stream stays open after it was given up or paused: its source
/// fades to silence first, then the blocks already queued in the device drain.
const GRACE: Duration = Duration::from_millis(400);

/// Fills interleaved samples for the given sample rate and channel count.
type Render = Box<dyn FnMut(&mut [f32], u32, usize) + Send>;

/// What a stream plays, and the format in which it prefers to be asked.
pub(crate) struct Source {
    pub sample_rate: u32,
    pub channels: usize,
    pub render: Render,
}

const USABLE: u8 = 0;
/// The device went away while the stream was open.
const LOST: u8 = 1;
/// The device never opened.
const UNAVAILABLE: u8 = 2;

#[derive(Default)]
struct State {
    health: AtomicU8,
    /// Nobody waits for the stream any more; it need not even be opened.
    cancelled: AtomicBool,
}

impl State {
    fn fail(&self, health: u8) {
        self.health.store(health, Ordering::Relaxed);
    }
}

enum Command {
    Open(Source, Arc<State>),
    Pause(Arc<State>, Duration),
    Resume(Arc<State>),
    Close(Arc<State>, Duration),
    Finish(mpsc::Sender<()>),
}

/// Handle of one output stream. Dropping it closes the stream at once.
pub(crate) struct Stream {
    state: Arc<State>,
    commands: mpsc::Sender<Command>,
    grace: Duration,
}

impl Stream {
    /// True while the stream is open or being opened.
    pub fn is_usable(&self) -> bool {
        self.state.health.load(Ordering::Relaxed) == USABLE
    }

    pub fn is_lost(&self) -> bool {
        self.state.health.load(Ordering::Relaxed) == LOST
    }

    /// Let the device rest until [`Self::resume`]. The source has to be silent
    /// by itself: the device stops only after its fade.
    pub fn pause(&self) {
        self.pause_after(Duration::ZERO);
    }

    /// Keep requesting samples throughout a timed fade, then let queued audio
    /// drain before stopping the device. Resume cancels this deadline.
    pub fn pause_after(&self, fade: Duration) {
        let _ = self.commands.send(Command::Pause(self.state.clone(), fade));
    }

    pub fn resume(&self) {
        let _ = self.commands.send(Command::Resume(self.state.clone()));
    }

    /// Close the stream once its source has faded to silence.
    pub fn close_after_fade(mut self) {
        self.grace = GRACE;
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        if self.grace.is_zero() {
            self.state.cancelled.store(true, Ordering::Release);
        }
        let close = Command::Close(self.state.clone(), self.grace);
        let _ = self.commands.send(close);
    }
}

/// Where streams are opened; clones share one thread.
#[derive(Clone)]
pub(crate) struct Output(mpsc::Sender<Command>);

static SYSTEM: OnceLock<Output> = OnceLock::new();

impl Output {
    /// The default output device of the system.
    pub fn system() -> Self {
        SYSTEM.get_or_init(|| Self::spawn(Speakers)).clone()
    }

    pub fn spawn(host: impl Host) -> Self {
        let (commands, requests) = mpsc::channel();
        std::thread::Builder::new()
            .name("rsing-audio-output".into())
            .spawn(move || run(host, requests))
            .expect("spawn audio output thread");
        Self(commands)
    }

    pub fn open(&self, source: Source) -> Stream {
        let state = Arc::new(State::default());
        if self.0.send(Command::Open(source, state.clone())).is_err() {
            state.fail(UNAVAILABLE);
        }
        Stream {
            state,
            commands: self.0.clone(),
            grace: Duration::ZERO,
        }
    }
}

/// Before the process ends: let sounds that are fading out reach silence, or
/// quitting would click.
pub fn finish_output() {
    if let Some(output) = SYSTEM.get() {
        let (done, finished) = mpsc::channel();
        if output.0.send(Command::Finish(done)).is_ok() {
            let _ = finished.recv_timeout(Duration::from_millis(500));
        }
    }
}

/// What the output thread needs from an audio system.
pub(crate) trait Host: Send + 'static {
    type Stream;
    /// `lost` is to be called when the device goes away later on.
    fn open(
        &mut self,
        source: Source,
        lost: impl Fn() + Send + 'static,
    ) -> Result<Self::Stream, String>;
    fn set_running(&mut self, stream: &Self::Stream, running: bool) -> Result<(), String>;
}

enum Due {
    Pause,
    Close,
}

struct Entry<S> {
    state: Arc<State>,
    stream: S,
    running: bool,
    due: Option<(Instant, Due)>,
}

fn run<H: Host>(mut host: H, commands: mpsc::Receiver<Command>) {
    let mut streams: Vec<Entry<H::Stream>> = Vec::new();
    loop {
        let next = streams.iter().filter_map(|e| e.due.as_ref()).map(|d| d.0);
        let command = match next.min() {
            None => match commands.recv() {
                Ok(command) => Some(command),
                Err(_) => return,
            },
            Some(due) => {
                let wait = due.saturating_duration_since(Instant::now());
                match commands.recv_timeout(wait) {
                    Ok(command) => Some(command),
                    Err(mpsc::RecvTimeoutError::Timeout) => None,
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        std::thread::sleep(wait);
                        None
                    }
                }
            }
        };
        let now = Instant::now();
        let find = |streams: &mut Vec<Entry<H::Stream>>, state: &Arc<State>| {
            streams.iter().position(|e| Arc::ptr_eq(&e.state, state))
        };
        match command {
            Some(Command::Open(source, state)) => {
                if state.cancelled.load(Ordering::Acquire) {
                    continue;
                }
                let failed = state.clone();
                match host.open(source, move || failed.fail(LOST)) {
                    Ok(stream) => streams.push(Entry {
                        state,
                        stream,
                        running: true,
                        due: None,
                    }),
                    Err(error) => {
                        eprintln!("[audio] output unavailable: {error}");
                        state.fail(UNAVAILABLE);
                    }
                }
            }
            Some(Command::Pause(state, fade)) => {
                if let Some(i) = find(&mut streams, &state) {
                    streams[i].due = Some((now + fade + GRACE, Due::Pause));
                }
            }
            Some(Command::Resume(state)) => {
                if let Some(i) = find(&mut streams, &state) {
                    let entry = &mut streams[i];
                    entry.due = None;
                    if !entry.running {
                        match host.set_running(&entry.stream, true) {
                            Ok(()) => entry.running = true,
                            Err(error) => {
                                eprintln!("[audio] stream resume failed: {error}");
                                entry.state.fail(LOST);
                            }
                        }
                    }
                }
            }
            Some(Command::Close(state, grace)) => {
                if let Some(i) = find(&mut streams, &state) {
                    streams[i].due = Some((now + grace, Due::Close));
                }
            }
            Some(Command::Finish(done)) => {
                let fading = |e: &Entry<_>| matches!(e.due, Some((_, Due::Close)));
                if streams.iter().any(fading) {
                    // The ramp, and the blocks the device has already taken.
                    std::thread::sleep(Duration::from_millis(FADE_OUT_MS as u64 + 60));
                }
                streams.clear();
                let _ = done.send(());
            }
            None => {}
        }
        // Closing may take a while, but nothing else waits for this thread.
        let now = Instant::now();
        streams.retain_mut(|entry| {
            if entry.due.as_ref().is_none_or(|(due, _)| *due > now) {
                return true;
            }
            if let Some((_, Due::Close)) = entry.due.take() {
                return false;
            }
            // A stream that cannot pause goes on in silence.
            entry.running = host.set_running(&entry.stream, false).is_err();
            true
        });
    }
}

/// The default output device through cpal.
struct Speakers;

impl Host for Speakers {
    type Stream = cpal::Stream;

    fn open(
        &mut self,
        mut source: Source,
        lost: impl Fn() + Send + 'static,
    ) -> Result<cpal::Stream, String> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or("no output device")?;
        // Prefer the exact source format; otherwise the source converts to the
        // device default. A large buffer relaxes the real-time deadline; the
        // clock follows the callback, so its latency is constant.
        let (rate, channels) = (source.sample_rate, source.channels as u16);
        let exact = device.supported_output_configs().is_ok_and(|mut configs| {
            configs.any(|c| {
                c.channels() == channels
                    && c.min_sample_rate().0 <= rate
                    && c.max_sample_rate().0 >= rate
            })
        });
        let mut config = cpal::StreamConfig {
            channels,
            sample_rate: cpal::SampleRate(rate),
            buffer_size: cpal::BufferSize::Default,
        };
        if !exact {
            let default = device.default_output_config().map_err(|e| e.to_string())?;
            config.channels = default.channels();
            config.sample_rate = default.sample_rate();
        }
        let (rate, channels) = (config.sample_rate.0, config.channels as usize);
        let stream = device
            .build_output_stream(
                &config,
                move |data: &mut [f32], _| (source.render)(data, rate, channels),
                move |error| {
                    eprintln!("[audio] stream error: {error}");
                    lost();
                },
                None,
            )
            .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(stream)
    }

    fn set_running(&mut self, stream: &cpal::Stream, running: bool) -> Result<(), String> {
        if running {
            stream.play().map_err(|e| e.to_string())
        } else {
            stream.pause().map_err(|e| e.to_string())
        }
    }
}

/// An output without a device: tests ask its streams for samples themselves.
#[cfg(any(test, feature = "bench"))]
pub(crate) mod bench {
    use super::*;
    use std::sync::Mutex;

    /// The source, and what the device calls when it goes away.
    type Open = (Source, Box<dyn Fn() + Send>);

    #[derive(Default)]
    struct Shared {
        /// `None` once the stream is closed.
        streams: Vec<Option<Open>>,
        events: Vec<String>,
        refuse: bool,
        open_time: Duration,
    }

    /// Stands for the audio system of the computer. Clones are the same one.
    #[derive(Clone, Default)]
    pub struct Bench(Arc<Mutex<Shared>>);

    pub(crate) struct BenchStream(usize, Bench);

    impl Drop for BenchStream {
        fn drop(&mut self) {
            let mut shared = self.1 .0.lock().unwrap();
            shared.streams[self.0] = None;
            shared.events.push(format!("close {}", self.0));
        }
    }

    impl Host for Bench {
        type Stream = BenchStream;

        fn open(
            &mut self,
            source: Source,
            lost: impl Fn() + Send + 'static,
        ) -> Result<BenchStream, String> {
            let name = std::thread::current().name().map(str::to_string);
            assert_eq!(name.as_deref(), Some("rsing-audio-output"));
            let wait = self.0.lock().unwrap().open_time;
            if !wait.is_zero() {
                self.0.lock().unwrap().events.push("opening".into());
                std::thread::sleep(wait);
            }
            let mut shared = self.0.lock().unwrap();
            if shared.refuse {
                return Err("refused by the test".into());
            }
            let index = shared.streams.len();
            shared.streams.push(Some((source, Box::new(lost))));
            shared.events.push(format!("open {index}"));
            Ok(BenchStream(index, self.clone()))
        }

        fn set_running(&mut self, stream: &BenchStream, running: bool) -> Result<(), String> {
            let event = if running { "resume" } else { "pause" };
            let mut shared = self.0.lock().unwrap();
            shared.events.push(format!("{event} {}", stream.0));
            Ok(())
        }
    }

    impl Bench {
        pub(crate) fn output(&self) -> Output {
            Output::spawn(self.clone())
        }

        /// Behave as if there was no device.
        pub fn refuse(&self, refuse: bool) {
            self.0.lock().unwrap().refuse = refuse;
        }

        /// Every device needs so long to open.
        pub fn open_takes(&self, time: Duration) {
            self.0.lock().unwrap().open_time = time;
        }

        /// What happened to the streams, such as "open 0" and "pause 0".
        pub fn events(&self) -> Vec<String> {
            self.0.lock().unwrap().events.clone()
        }

        /// Wait until the output thread has done `event`.
        pub fn await_event(&self, event: &str) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !self.events().iter().any(|e| e == event) {
                assert!(Instant::now() < deadline, "{event}: {:?}", self.events());
                std::thread::sleep(Duration::from_millis(1));
            }
        }

        /// One device callback of an open stream.
        pub fn render(&self, index: usize, frames: usize, rate: u32, channels: usize) -> Vec<f32> {
            let mut shared = self.0.lock().unwrap();
            let (source, _) = shared.streams[index].as_mut().expect("open stream");
            let mut data = vec![f32::NAN; frames * channels];
            (source.render)(&mut data, rate, channels);
            data
        }

        /// The device of a stream goes away.
        pub fn lose(&self, index: usize) {
            let shared = self.0.lock().unwrap();
            (shared.streams[index].as_ref().expect("open stream").1)();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::bench::Bench;
    use super::*;

    fn silence() -> Source {
        Source {
            sample_rate: 48_000,
            channels: 2,
            render: Box::new(|data, _, _| data.fill(0.0)),
        }
    }

    #[test]
    fn a_slow_device_never_holds_up_the_caller() {
        let bench = Bench::default();
        bench.open_takes(Duration::from_millis(300));
        let output = bench.output();
        let first = output.open(silence());
        bench.await_event("opening");
        let started = Instant::now();
        drop(first);
        // Rapid changes: what was given up before its turn is never opened.
        for _ in 0..20 {
            drop(output.open(silence()));
        }
        let last = output.open(silence());
        last.pause();
        last.resume();
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(last.is_usable());
        bench.await_event("open 1");
        assert!(last.is_usable() && !last.is_lost());
        let expected = ["opening", "open 0", "close 0", "opening", "open 1"];
        assert_eq!(bench.events(), expected);
    }

    #[test]
    fn a_missing_device_is_reported_and_a_lost_one_can_be_told_apart() {
        let bench = Bench::default();
        let output = bench.output();
        bench.refuse(true);
        let refused = output.open(silence());
        let deadline = Instant::now() + Duration::from_secs(5);
        while refused.is_usable() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!refused.is_lost());
        bench.refuse(false);
        let stream = output.open(silence());
        bench.await_event("open 0");
        bench.lose(0);
        assert!(stream.is_lost() && !stream.is_usable());
    }

    #[test]
    fn a_fading_stream_outlives_its_handle_and_a_short_pause_leaves_the_device_alone() {
        let bench = Bench::default();
        let output = bench.output();
        let fading = output.open(silence());
        bench.await_event("open 0");
        let released = Instant::now();
        fading.close_after_fade();
        bench.render(0, 16, 48_000, 2); // Still asked for its fade.
        bench.await_event("close 0");
        assert!(released.elapsed() >= GRACE);

        let paused = output.open(silence());
        bench.await_event("open 1");
        paused.pause();
        paused.resume();
        paused.pause();
        bench.await_event("pause 1");
        paused.resume();
        bench.await_event("resume 1");
        let expected = ["open 0", "close 0", "open 1", "pause 1", "resume 1"];
        assert_eq!(bench.events(), expected);
    }
}
