//! Opens, watches and reopens microphones on a thread of its own: a device
//! may need seconds to start and must never hold up a frame of the game.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use crate::mic::{assign_inputs, resolve_channel_map, Assignments, MicState, MAX_PLAYERS};
use crate::mic_devices::InputDevices;
use crate::mic_remote::{RemoteInput, RemotePitch};

/// Pause between two attempts to bring an input back.
const RETRY_MS: u64 = 3000;
/// An input that opens but stays without a sound is opened again this often,
/// with growing pauses. A running stream notices a returning voice by itself,
/// and macOS never frees a closed one, so this must come to an end.
const FRUITLESS_OPENS: u32 = 6;
/// How often running inputs are checked.
const WATCH_INTERVAL: Duration = Duration::from_millis(100);
/// A worker that has been busy for this long hangs in a device driver.
const STUCK_MS: u64 = 10_000;
/// Limits the threads that broken drivers can hold.
const MAX_WORKERS: usize = 4;

/// Milliseconds on the time base of [`InputHealth`]; never 0.
pub(crate) fn now_ms() -> u64 {
    clock_ms() as u64 + 1
}

pub(crate) fn clock_ms() -> f64 {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    EPOCH.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
}

/// Whether an input still delivers a voice. Backends report a removed device
/// differently or not at all, so the missing callbacks decide.
#[derive(Default)]
pub(crate) struct InputHealth {
    /// When the next callback is due; 0 means that the stream is lost.
    due_ms: AtomicU64,
    /// When a sample other than zero arrived last, or the first callback;
    /// 0 before that.
    signal_ms: AtomicU64,
}

impl InputHealth {
    /// Wireless headsets need a moment to switch on their microphone.
    const START_MS: u64 = 5000;
    /// Callbacks normally arrive every few milliseconds.
    const SILENT_MS: u64 = 2000;
    /// Every real microphone has noise. Only zeros come from a muted wireless
    /// receiver or without the permission of the operating system.
    const ZERO_MS: u64 = 2000;

    /// A new input: it gets time to start before it counts as failed.
    pub fn restart(&self, now_ms: u64) {
        self.signal_ms.store(0, Ordering::Relaxed);
        self.due_ms
            .store(now_ms + Self::START_MS, Ordering::Relaxed);
    }

    pub fn delivered(&self, now_ms: u64, signal: bool) {
        self.due_ms
            .store(now_ms + Self::SILENT_MS, Ordering::Relaxed);
        if signal || self.signal_ms.load(Ordering::Relaxed) == 0 {
            self.signal_ms.store(now_ms, Ordering::Relaxed);
        }
    }

    pub fn lost(&self) {
        self.due_ms.store(0, Ordering::Relaxed);
    }

    /// The stream was never opened or stopped delivering.
    pub fn failed(&self, now_ms: u64) -> bool {
        let due_ms = self.due_ms.load(Ordering::Relaxed);
        due_ms == 0 || now_ms > due_ms
    }

    /// The stream runs, but nothing that sounds comes in.
    pub fn mute(&self, now_ms: u64) -> bool {
        let signal_ms = self.signal_ms.load(Ordering::Relaxed);
        signal_ms != 0 && now_ms > signal_ms + Self::ZERO_MS
    }

    /// Both together. A stream that stopped is no longer only muted.
    pub fn state(&self, now_ms: u64) -> MicState {
        if self.failed(now_ms) {
            MicState::Failed
        } else if self.mute(now_ms) {
            MicState::Muted
        } else {
            MicState::Works
        }
    }
}

/// Sound of one microphone, and how long ago it ended.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Block {
    pub sound: Vec<f32>,
    pub age_ms: f64,
}

/// What the audio callback hands over for one player.
#[derive(Default)]
pub(crate) struct PlayerInput {
    pub health: InputHealth,
    /// Device name and channel, once the devices are known.
    source: Mutex<Option<(String, i64)>>,
    /// How much of the microphone in the network with this name was read.
    known: Mutex<(String, u64)>,
    /// The blocks that were not read yet, and when they ended.
    waiting: Mutex<VecDeque<(Instant, Vec<f32>)>>,
    /// When the newest block ended.
    ended: Mutex<Option<Instant>>,
    /// Amplification in dB, as the bits of an `f32`.
    gain_db: AtomicU32,
    /// Everything since it was read last, while somebody wants that.
    all: Mutex<Option<Vec<f32>>>,
}

/// Samples of one player that wait to be written. A reader that comes that late
/// has lost the rest, and [`PlayerInput::take_all`] goes on with what is there.
const MOST_WAITING: usize = 44_100 * 20;

/// Blocks of one player that wait for the scoring: 1.5 seconds. A picture that hangs for a
/// moment loses none of them.
const MOST_BLOCKS: usize = 32;

/// From this level on, an amplified voice is bent instead of cut off.
const SOFT_FROM: f32 = 0.8;

/// Never louder than full scale, and unchanged below [`SOFT_FROM`].
fn soft_limit(sample: f32) -> f32 {
    let over = sample.abs() - SOFT_FROM;
    if over <= 0.0 {
        return sample;
    }
    let room = 1.0 - SOFT_FROM;
    (SOFT_FROM + room * (over / room).tanh()).copysign(sample)
}

impl PlayerInput {
    pub fn set_gain_db(&self, db: f32) {
        self.gain_db.store(db.to_bits(), Ordering::Relaxed);
    }

    pub fn source(&self) -> Option<(String, i64)> {
        let source = self.source.lock().unwrap_or_else(PoisonError::into_inner);
        source.clone()
    }

    fn set_source(&self, device: &str, channel: usize) {
        let mut source = self.source.lock().unwrap_or_else(PoisonError::into_inner);
        *source = Some((device.to_string(), channel as i64));
    }

    fn clear_source(&self) {
        *self.source.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = Default::default();
        *self.ended.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.take();
        self.health.lost();
    }

    /// The microphone in the network that this player has.
    pub fn remote(&self) -> Option<Arc<RemoteInput>> {
        crate::mic::remote_input(&self.source()?.0)
    }

    pub fn read_remote(&self) -> Vec<RemotePitch> {
        let Some(remote) = self.remote() else {
            return Vec::new();
        };
        let mut known = self.known.lock().unwrap_or_else(PoisonError::into_inner);
        // What another microphone heard before this player got it is not theirs.
        if known.0 != remote.name() {
            *known = (remote.name().to_string(), remote.total());
        }
        let mut pitches = remote.after(&mut known.1);
        let gain_db = f64::from(f32::from_bits(self.gain_db.load(Ordering::Relaxed)));
        for pitch in &mut pitches {
            pitch.level_db += gain_db;
        }
        pitches
    }

    /// Keep every block from now on, or stop doing so.
    pub fn keep_all(&self, on: bool) {
        *self.all.lock().unwrap_or_else(PoisonError::into_inner) = on.then(Vec::new);
    }

    pub fn take_all(&self) -> Vec<f32> {
        let mut all = self.all.lock().unwrap_or_else(PoisonError::into_inner);
        all.as_mut().map(std::mem::take).unwrap_or_default()
    }

    #[cfg(test)]
    pub fn put(&self, block: Vec<f32>, age_ms: f64) {
        self.put_at(block, age_ms, Instant::now());
    }

    /// The block ended `age_ms` before the callback delivered its packet.
    pub fn put_at(&self, mut block: Vec<f32>, age_ms: f64, now: Instant) {
        let db = f32::from_bits(self.gain_db.load(Ordering::Relaxed));
        if db != 0.0 {
            let gain = 10f32.powf(db / 20.0);
            for sample in &mut block {
                *sample = soft_limit(*sample * gain);
            }
        }
        if let Some(all) = &mut *self.all.lock().unwrap_or_else(PoisonError::into_inner) {
            if all.len() + block.len() <= MOST_WAITING {
                all.extend_from_slice(&block);
            }
        }
        let age = Duration::from_secs_f64(age_ms.clamp(0.0, 1_000.0) / 1000.0);
        let ended = now.checked_sub(age).unwrap_or(now);
        *self.ended.lock().unwrap_or_else(PoisonError::into_inner) = Some(ended);
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        if waiting.len() == MOST_BLOCKS {
            waiting.pop_front();
        }
        waiting.push_back((ended, block));
    }

    /// The newest block that was not read yet, empty without one. Older ones are gone.
    pub fn take(&self) -> Vec<f32> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let newest = waiting.pop_back();
        waiting.clear();
        newest.map(|(_, block)| block).unwrap_or_default()
    }

    /// Every block that was not read yet, the oldest first.
    pub fn take_blocks(&self, now: Instant) -> Vec<Block> {
        let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
        let blocks = waiting.drain(..);
        blocks
            .map(|(ended, sound)| Block {
                sound,
                age_ms: now.saturating_duration_since(ended).as_secs_f64() * 1000.0,
            })
            .collect()
    }

    /// How long ago the newest block ended.
    pub fn age_ms(&self) -> f64 {
        let ended = self.ended.lock().unwrap_or_else(PoisonError::into_inner);
        ended.map_or(0.0, |ended| ended.elapsed().as_secs_f64() * 1000.0)
    }
}

/// The inputs of one [`crate::mic::MicCapture`].
pub(crate) struct Capture {
    pub sample_rate: u32,
    pub block_size: usize,
    pub players: Vec<Arc<PlayerInput>>,
}

/// One channel of a device and the player who sings into it.
#[derive(Clone)]
pub(crate) struct Route {
    pub channel: usize,
    pub input: Arc<PlayerInput>,
}

/// The audio system, simulated in tests.
pub(crate) trait Backend {
    type Stream;
    /// The known devices, or `None` while the first search is running.
    fn devices(&self) -> Option<Arc<InputDevices>>;
    /// Search again, without waiting for the result.
    fn refresh(&self);
    /// Open the device with this name. Only the first attempt is worth a
    /// message.
    fn open(
        &mut self,
        device: &str,
        capture: &Capture,
        routes: &[Route],
        first: bool,
    ) -> Option<Self::Stream>;
    fn close(&mut self, stream: Self::Stream);
}

pub(crate) enum Command {
    /// Record the given number of players, or change a running recording.
    Start(Arc<Capture>, usize, Assignments),
    Stop(Arc<Capture>),
}

/// One device of a capture.
struct Input<S> {
    device: String,
    /// `(player, channel)`
    players: Vec<(usize, usize)>,
    /// Devices to try as well until the first one opened.
    alternatives: Vec<String>,
    stream: Option<S>,
    tried_ms: Option<u64>,
    /// Audio arrived since the last attempt, or may still arrive.
    worked: bool,
    /// Streams in a row that opened without ever delivering a sound.
    fruitless: u32,
}

struct Job<S> {
    capture: Arc<Capture>,
    players: usize,
    saved: Assignments,
    /// Whether `inputs` belongs to `players` and `saved`.
    planned: bool,
    inputs: Vec<Input<S>>,
    /// Next search for a device while there is none at all.
    search_ms: u64,
}

pub(crate) struct Supervisor<B: Backend> {
    backend: B,
    jobs: Vec<Job<B::Stream>>,
}

impl<B: Backend> Supervisor<B> {
    pub fn new(backend: B) -> Self {
        Supervisor {
            backend,
            jobs: Vec::new(),
        }
    }

    pub fn idle(&self) -> bool {
        self.jobs.is_empty()
    }

    pub fn handle(&mut self, command: Command) {
        match command {
            Command::Start(capture, players, saved) => {
                let known = self
                    .jobs
                    .iter()
                    .position(|job| Arc::ptr_eq(&job.capture, &capture));
                let job = known.unwrap_or_else(|| {
                    self.jobs.push(Job {
                        capture,
                        players: 0,
                        saved: BTreeMap::new(),
                        planned: false,
                        inputs: Vec::new(),
                        search_ms: 0,
                    });
                    self.jobs.len() - 1
                });
                let job = &mut self.jobs[job];
                (job.players, job.saved, job.planned) = (players, saved, false);
            }
            // Closed at once: some systems open a device only once.
            Command::Stop(capture) => {
                let backend = &mut self.backend;
                self.jobs.retain_mut(|job| {
                    let stop = Arc::ptr_eq(&job.capture, &capture);
                    if stop {
                        let streams = job.inputs.drain(..).filter_map(|input| input.stream);
                        streams.for_each(|stream| backend.close(stream));
                    }
                    !stop
                });
            }
        }
    }

    /// Open what is missing and reopen what stopped working.
    pub fn tick(&mut self, now_ms: u64) {
        for job in &mut self.jobs {
            if !job.planned {
                match self.backend.devices() {
                    Some(devices) => job.plan(&devices, &mut self.backend, now_ms),
                    None => continue,
                }
            }
            for input in &mut job.inputs {
                input.attend(&job.capture, &mut self.backend, now_ms);
            }
        }
    }
}

impl<S> Job<S> {
    /// Decide which devices are needed. Whatever stays the same keeps running.
    fn plan(
        &mut self,
        devices: &InputDevices,
        backend: &mut impl Backend<Stream = S>,
        now_ms: u64,
    ) {
        let name = |index| {
            let device = devices.list.iter().find(|d| d.index == index);
            device.map_or_else(String::new, |d| d.name.clone())
        };
        let assigned = assign_inputs(
            self.players,
            &self.saved,
            &devices.list,
            devices.default_index,
        );
        let mut wanted: BTreeMap<String, Vec<(usize, usize)>> = BTreeMap::new();
        let remote = |index| devices.list.iter().any(|d| d.index == index && d.remote);
        let mut served = false;
        for (player, &assigned) in assigned.iter().enumerate() {
            let Some((index, channel)) = assigned else {
                continue;
            };
            served = true;
            let device = name(index);
            if let Some(input) = self.capture.players.get(player) {
                input.set_source(&device, channel);
            }
            // It comes by itself, there is nothing to open.
            if remote(index) {
                continue;
            }
            wanted.entry(device).or_default().push((player, channel));
        }
        // A single singer without a connected choice takes any device that
        // opens, beginning with the default one.
        let any = self.players == 1 && resolve_channel_map(&self.saved, &devices.list).is_empty();
        let mut old = std::mem::take(&mut self.inputs);
        for (device, players) in wanted {
            let same = |input: &Input<S>| input.device == device && input.players == players;
            if let Some(kept) = old.iter().position(same) {
                self.inputs.push(old.swap_remove(kept));
                continue;
            }
            for (player, _) in &players {
                self.capture.players[*player].health.restart(now_ms);
            }
            let others = devices.list.iter().filter(|d| !d.remote).map(|d| &d.name);
            self.inputs.push(Input {
                alternatives: others
                    .filter(|name| any && **name != device)
                    .cloned()
                    .collect(),
                device,
                players,
                stream: None,
                tried_ms: None,
                worked: false,
                fruitless: 0,
            });
        }
        let unused = old.into_iter().filter_map(|input| input.stream);
        unused.for_each(|stream| backend.close(stream));

        // Close old streams before discarding their last buffered samples.
        for (input, assignment) in self.capture.players.iter().zip(&assigned) {
            if assignment.is_none() {
                input.clear_source();
            }
        }
        self.planned = served
            || (0..self.players).all(|p| {
                self.saved
                    .get(&(p as i64))
                    .is_some_and(|(name, _)| name.is_empty())
            });
        if !self.planned {
            let players = self.capture.players.iter().take(self.players);
            players.for_each(|player| player.health.lost());
            if now_ms >= self.search_ms {
                self.search_ms = now_ms + RETRY_MS;
                backend.refresh();
            }
        }
    }
}

impl<S> Input<S> {
    fn attend(&mut self, capture: &Capture, backend: &mut impl Backend<Stream = S>, now_ms: u64) {
        let routes: Vec<Route> = self
            .players
            .iter()
            .map(|&(player, channel)| Route {
                channel,
                input: capture.players[player].clone(),
            })
            .collect();
        let healths = || routes.iter().map(|route| &route.input.health);
        let stopped = self.stream.is_none() || healths().any(|health| health.failed(now_ms));
        // Reopening interrupts everybody at this device, so a single muted
        // microphone of a receiver has to wait for its owner.
        let mute = healths().all(|health| health.mute(now_ms));
        self.worked |= !stopped;
        let since_ms = self.tried_ms.map(|tried| now_ms.saturating_sub(tried));
        if !(stopped || mute) {
            // Zeros would have been noticed by now.
            if since_ms.is_some_and(|since| since >= InputHealth::START_MS) {
                self.fruitless = 0;
            }
            return;
        }
        let pause = if self.stream.is_some() && !self.worked {
            InputHealth::START_MS
        } else {
            RETRY_MS
        };
        let pause = pause << self.fruitless.saturating_sub(1);
        if self.fruitless > FRUITLESS_OPENS || since_ms.is_some_and(|since| since < pause) {
            return;
        }
        if let Some(stream) = self.stream.take() {
            backend.close(stream);
        }
        let first = self.tried_ms.replace(now_ms).is_none();
        self.worked = false;
        let candidates = std::iter::once(&self.device).chain(&self.alternatives);
        let opened = candidates
            .cloned()
            .find_map(|name| Some((backend.open(&name, capture, &routes, first)?, name)));
        // An open stream has to deliver before its players count as working.
        if let Some((stream, device)) = opened {
            self.stream = Some(stream);
            self.fruitless += 1;
            for route in &routes {
                route.input.set_source(&device, route.channel);
            }
            self.device = device;
            self.alternatives.clear();
        } else {
            healths().for_each(InputHealth::lost);
        }
    }
}

struct Worker {
    commands: Sender<Command>,
    /// Since when the worker is in the audio system, 0 while it waits.
    busy_ms: Arc<AtomicU64>,
}

impl Worker {
    fn spawn<B: Backend + 'static>(backend: impl FnOnce() -> B + Send + 'static) -> Self {
        let (commands, received) = std::sync::mpsc::channel();
        let busy_ms = Arc::new(AtomicU64::new(0));
        let busy = busy_ms.clone();
        let thread = std::thread::Builder::new()
            .name("rsing-mic".into())
            .spawn(move || run(received, Supervisor::new(backend()), &busy));
        if let Err(error) = thread {
            eprintln!("[mic] no thread for the microphones: {error}");
        }
        Worker { commands, busy_ms }
    }

    fn stuck(&self, now_ms: u64) -> bool {
        let busy_ms = self.busy_ms.load(Ordering::Relaxed);
        busy_ms != 0 && now_ms > busy_ms + STUCK_MS
    }
}

fn run<B: Backend>(commands: Receiver<Command>, mut supervisor: Supervisor<B>, busy: &AtomicU64) {
    loop {
        let first = if supervisor.idle() {
            commands.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            commands.recv_timeout(WATCH_INTERVAL)
        };
        if let Err(RecvTimeoutError::Disconnected) = first {
            return;
        }
        busy.store(now_ms(), Ordering::Relaxed);
        // Several quick changes are applied before any device is opened.
        for command in first.ok().into_iter().chain(commands.try_iter()) {
            supervisor.handle(command);
        }
        supervisor.tick(now_ms());
        busy.store(0, Ordering::Relaxed);
    }
}

/// Commands for the microphone thread of this process. One thread serves all
/// captures, so that a device is closed before the next song opens it.
pub(crate) fn commands<B: Backend + 'static>(
    backend: impl FnOnce() -> B + Send + 'static,
) -> Sender<Command> {
    static WORKERS: Mutex<(Option<Worker>, usize)> = Mutex::new((None, 0));
    let mut workers = WORKERS.lock().unwrap_or_else(PoisonError::into_inner);
    let (current, started) = &mut *workers;
    let usable = current
        .as_ref()
        .is_some_and(|worker| !worker.stuck(now_ms()));
    if !usable && *started < MAX_WORKERS {
        *current = Some(Worker::spawn(backend));
        *started += 1;
    }
    let worker = current.as_ref().expect("a first worker");
    worker.commands.clone()
}

/// An idle capture for this many players, at most [`MAX_PLAYERS`].
pub(crate) fn capture(sample_rate: u32, block_size: usize, players: usize) -> Arc<Capture> {
    Arc::new(Capture {
        sample_rate: sample_rate.max(1),
        block_size: block_size.max(1),
        players: (0..players.min(MAX_PLAYERS))
            .map(|_| Arc::default())
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mic::DeviceSpec;
    use std::collections::BTreeSet;

    /// Microphones that can be plugged in, removed and muted.
    #[derive(Default)]
    struct World {
        /// `None` while the first search is running.
        devices: Option<Vec<(&'static str, usize)>>,
        /// Listed, but cannot be opened.
        broken: BTreeSet<String>,
        open: BTreeMap<u32, (String, Vec<Route>)>,
        opened: u32,
        /// Devices in the order of all attempts to open one.
        attempts: Vec<String>,
        searches: usize,
    }

    #[derive(Clone, Default)]
    struct Simulated(Arc<Mutex<World>>);

    impl Simulated {
        fn world(&self) -> std::sync::MutexGuard<'_, World> {
            self.0.lock().unwrap()
        }

        fn plug(&self, devices: &[(&'static str, usize)]) {
            self.world().devices = Some(devices.to_vec());
        }

        fn open_devices(&self) -> Vec<String> {
            let world = self.world();
            world.open.values().map(|(name, _)| name.clone()).collect()
        }

        /// One callback of every open stream; `sound` is the sample value of a
        /// device and channel, or `None` when it delivers nothing.
        fn run(&self, now_ms: u64, sound: impl Fn(&str, usize) -> Option<f32>) {
            for (name, routes) in self.world().open.values() {
                for route in routes {
                    if let Some(sample) = sound(name, route.channel) {
                        route.input.health.delivered(now_ms, sample != 0.0);
                        route.input.put(vec![sample; 4], 0.0);
                    }
                }
            }
        }
    }

    impl Backend for Simulated {
        type Stream = u32;

        fn devices(&self) -> Option<Arc<InputDevices>> {
            let world = self.world();
            let list = world.devices.as_ref()?.iter().enumerate();
            Some(Arc::new(InputDevices {
                list: list
                    .map(|(index, &(name, channels))| DeviceSpec {
                        index,
                        name: name.to_string(),
                        max_input_channels: channels,
                        remote: name.starts_with("phone"),
                    })
                    .collect(),
                default_index: Some(0),
                hidden: Vec::new(),
            }))
        }

        fn refresh(&self) {
            self.world().searches += 1;
        }

        fn open(
            &mut self,
            device: &str,
            _capture: &Capture,
            routes: &[Route],
            _first: bool,
        ) -> Option<u32> {
            let mut world = self.world();
            world.attempts.push(device.to_string());
            let listed = world.devices.iter().flatten().any(|(n, _)| *n == device);
            if !listed || world.broken.contains(device) {
                return None;
            }
            world.opened += 1;
            let id = world.opened;
            world.open.insert(id, (device.to_string(), routes.to_vec()));
            Some(id)
        }

        fn close(&mut self, stream: u32) {
            self.world().open.remove(&stream).expect("an open stream");
        }
    }

    struct Stage {
        world: Simulated,
        supervisor: Supervisor<Simulated>,
        capture: Arc<Capture>,
        now_ms: u64,
    }

    impl Stage {
        fn new(devices: &[(&'static str, usize)]) -> Self {
            let world = Simulated::default();
            world.plug(devices);
            Stage {
                supervisor: Supervisor::new(world.clone()),
                world,
                capture: capture(44_100, 4, 4),
                now_ms: 1,
            }
        }

        fn start(&mut self, players: usize, saved: &[(i64, &str, i64)]) {
            let saved = saved
                .iter()
                .map(|&(player, name, channel)| (player, (name.to_string(), channel)))
                .collect();
            let command = Command::Start(self.capture.clone(), players, saved);
            self.supervisor.handle(command);
            self.supervisor.tick(self.now_ms);
        }

        /// Let time pass in steps of the worker.
        fn run(&mut self, ms: u64, sound: impl Fn(&str, usize) -> Option<f32>) {
            let end = self.now_ms + ms;
            while self.now_ms < end {
                self.now_ms += 100;
                self.world.run(self.now_ms, &sound);
                self.supervisor.tick(self.now_ms);
            }
        }

        fn failed(&self, player: usize) -> bool {
            self.capture.players[player].health.failed(self.now_ms)
        }

        fn mute(&self, player: usize) -> bool {
            self.capture.players[player].health.mute(self.now_ms)
        }
    }

    #[test]
    fn giving_up_a_channel_clears_its_source_and_queued_sound() {
        let mut stage = Stage::new(&[("Stereo", 2)]);
        stage.start(2, &[]);
        stage.run(300, |_, _| Some(0.5));
        stage.start(2, &[(0, "", 0), (1, "Stereo", 0)]);
        stage.run(300, |_, _| Some(0.5));
        let inputs = &stage.capture.players;
        assert_eq!(inputs[0].source(), None);
        assert!(inputs[0].take().is_empty());
        assert!(stage.failed(0));
        assert_eq!(inputs[1].source(), Some(("Stereo".into(), 0)));
        assert!(!inputs[1].take().is_empty());
        stage.start(1, &[(0, "", 0)]);
        assert!(stage.world.open_devices().is_empty());
    }

    #[test]
    fn a_microphone_in_the_network_is_never_opened_and_nobody_gets_it_unasked() {
        let mut stage = Stage::new(&[("phone 1", 1)]);
        stage.start(2, &[(1, "phone 1", 0)]);
        assert!(stage.world.world().attempts.is_empty());
        assert!(stage.failed(0), "there is nothing else");
        let source = |stage: &Stage, player: usize| stage.capture.players[player].source();
        assert_eq!(source(&stage, 1), Some(("phone 1".into(), 0)));

        stage.world.plug(&[("a", 1), ("phone 1", 1)]);
        stage.start(2, &[(1, "phone 1", 0)]);
        assert_eq!(stage.world.open_devices(), ["a"]);
        assert_eq!(source(&stage, 0), Some(("a".into(), 0)));
        // Without the choice, both share the only other one.
        stage.start(2, &[]);
        assert_eq!(source(&stage, 1), Some(("a".into(), 0)));
    }

    #[test]
    fn a_player_hears_a_phone_from_the_moment_it_is_theirs() {
        let phone = |name: &str| Arc::new(RemoteInput::new(name.into(), String::new()));
        let pitch = |recorded_ms| RemotePitch {
            recorded_ms,
            pitch: Some(0.0),
            level_db: -30.0,
        };
        let phones = ["worker test 1", "worker test 2"].map(phone);
        crate::mic::set_remote_inputs(phones.to_vec());
        let input = PlayerInput::default();
        input.set_gain_db(6.0);
        assert!(input.remote().is_none() && input.read_remote().is_empty());
        for phone in &phones {
            input.set_source(phone.name(), 0);
            phone.hear([pitch(1.0)]);
            assert!(input.read_remote().is_empty(), "sung before");
            phone.hear([pitch(2.0), pitch(3.0)]);
            let heard = input.read_remote();
            assert_eq!(heard.len(), 2);
            assert_eq!((heard[0].recorded_ms, heard[0].level_db), (2.0, -24.0));
            assert!(input.read_remote().is_empty());
        }
        crate::mic::set_remote_inputs(Vec::new());
        assert!(input.remote().is_none());
    }

    const VOICE: Option<f32> = Some(0.2);
    const ZERO: Option<f32> = Some(0.0);

    #[test]
    fn a_quiet_voice_is_amplified_and_never_leaves_full_scale() {
        let input = PlayerInput::default();
        let voice = vec![0.05, -0.1, 0.3, -0.9];
        input.put(voice.clone(), 0.0);
        assert_eq!(input.take(), voice, "0 dB change nothing");
        input.set_gain_db(12.0);
        input.put(voice, 0.0);
        let louder = input.take();
        assert!((louder[0] - 0.199).abs() < 0.001 && (louder[1] + 0.398).abs() < 0.001);
        assert!(louder[2] > 0.95 && louder[2] <= 1.0);
        assert!(louder[3] < -0.99 && louder[3] >= -1.0);
        // Louder stays louder on the way to the limit.
        let bent: Vec<f32> = (0..200).map(|i| soft_limit(i as f32 * 0.01)).collect();
        assert!(bent.windows(2).all(|pair| pair[1] >= pair[0]));
    }

    #[test]
    fn a_recording_gets_every_block_and_the_pitch_only_the_newest() {
        let input = PlayerInput::default();
        input.put(vec![0.1; 4], 0.0);
        assert!(input.take_all().is_empty(), "nobody records");
        input.keep_all(true);
        input.put(vec![0.2; 4], 0.0);
        input.put(vec![0.3; 4], 0.0);
        assert_eq!(input.take(), [0.3; 4]);
        assert_eq!(input.take_all(), [[0.2; 4], [0.3; 4]].concat());
        assert!(input.take_all().is_empty());
        input.keep_all(false);
        input.put(vec![0.4; 4], 0.0);
        assert!(input.take_all().is_empty());
        // Nobody reads: the memory stays bounded.
        input.keep_all(true);
        for _ in 0..30 {
            input.put(vec![0.0; 44_100], 0.0);
        }
        assert_eq!(input.take_all().len(), MOST_WAITING);
    }

    #[test]
    fn missing_callbacks_and_exact_zeros_are_told_apart() {
        let health = InputHealth::default();
        health.restart(1000);
        assert!(!health.failed(5900), "the device may start slowly");
        assert!(health.failed(6100));
        assert!(!health.mute(6100), "nothing arrived at all");
        assert_eq!(health.state(5900), MicState::Works);
        assert_eq!(health.state(6100), MicState::Failed);
        health.delivered(7000, true);
        assert!(!health.failed(8900));
        assert!(health.failed(9100), "callbacks stopped");
        health.lost();
        assert!(health.failed(7000));
        health.delivered(10_000, false);
        assert!(!health.failed(10_100), "the device recovered");

        health.restart(20_000);
        health.delivered(20_100, false);
        assert!(!health.mute(22_000));
        health.delivered(22_200, false);
        assert!(health.mute(22_200));
        assert!(!health.failed(22_200), "a muted receiver still delivers");
        assert_eq!(health.state(22_200), MicState::Muted);
        assert_eq!(health.state(24_300), MicState::Failed, "unplugged");
        health.delivered(22_300, true);
        assert!(!health.mute(22_300), "gone with the first block");
    }

    #[test]
    fn a_muted_microphone_is_reopened_and_comes_back_by_itself() {
        let mut stage = Stage::new(&[("Receiver", 1)]);
        stage.start(1, &[]);
        stage.run(1900, |_, _| ZERO);
        assert!(!stage.mute(0));
        stage.run(300, |_, _| ZERO);
        assert!(stage.mute(0));
        let attempts = stage.world.world().attempts.len();
        // After 3, 6, 12, ... seconds, but not for the whole evening.
        stage.run(10_000, |_, _| ZERO);
        assert_eq!(stage.world.world().attempts.len(), attempts + 2);
        stage.run(3_600_000, |_, _| ZERO);
        assert_eq!(
            stage.world.world().attempts.len(),
            attempts + FRUITLESS_OPENS as usize
        );
        assert!(stage.mute(0) && !stage.failed(0));
        assert_eq!(stage.world.open_devices(), ["Receiver"], "never twice");
        stage.run(100, |_, _| VOICE);
        assert!(!stage.mute(0));
        assert_eq!(stage.capture.players[0].take(), vec![0.2; 4]);
        let attempts = stage.world.world().attempts.len();
        stage.run(9000, |_, _| VOICE);
        assert_eq!(stage.world.world().attempts.len(), attempts);
        // It worked, so the next silence is looked after again.
        stage.run(10_000, |_, _| ZERO);
        assert!(stage.world.world().attempts.len() > attempts);
    }

    #[test]
    fn one_muted_singer_does_not_interrupt_the_other_at_the_same_receiver() {
        let mut stage = Stage::new(&[("Receiver", 2)]);
        stage.start(2, &[]);
        stage.run(9000, |_, channel| if channel == 0 { ZERO } else { VOICE });
        assert!(stage.mute(0) && !stage.mute(1));
        assert_eq!(stage.world.world().attempts, ["Receiver"]);
    }

    #[test]
    fn a_removed_microphone_is_looked_for_until_it_is_back() {
        let mut stage = Stage::new(&[("Built-in", 1), ("USB", 1)]);
        stage.start(2, &[(1, "USB", 0)]);
        stage.run(500, |_, _| VOICE);
        assert_eq!(stage.world.open_devices(), ["Built-in", "USB"]);
        stage.world.plug(&[("Built-in", 1)]);
        stage.run(2500, |name, _| VOICE.filter(|_| name != "USB"));
        assert!(stage.failed(1) && !stage.failed(0));
        stage.run(9000, |_, _| VOICE);
        assert!(stage.failed(1));
        assert_eq!(stage.world.open_devices(), ["Built-in"]);
        let attempts = stage.world.world().attempts.clone();
        let usb = attempts.iter().filter(|name| *name == "USB").count();
        assert!((4..=5).contains(&usb), "every three seconds: {attempts:?}");
        // It returns, needs its time to start and is not disturbed meanwhile.
        stage
            .world
            .plug(&[("Headset", 1), ("Built-in", 1), ("USB", 1)]);
        stage.run(3000, |name, _| VOICE.filter(|_| name != "USB"));
        let attempts = stage.world.world().attempts.len();
        stage.run(1500, |name, _| VOICE.filter(|_| name != "USB"));
        assert!(stage.failed(1), "open, but still without a sound");
        assert_eq!(stage.world.world().attempts.len(), attempts);
        stage.run(100, |_, _| VOICE);
        assert!(!stage.failed(1));
    }

    #[test]
    fn a_single_singer_gets_any_microphone_that_opens() {
        let mut stage = Stage::new(&[("Virtual", 1), ("USB", 1)]);
        stage.world.world().broken.insert("Virtual".to_string());
        stage.start(1, &[]);
        assert_eq!(stage.world.open_devices(), ["USB"]);
        let source = |stage: &Stage| stage.capture.players[0].source();
        assert_eq!(source(&stage), Some(("USB".into(), 0)));
        // An explicit choice is not replaced by something else.
        stage.start(1, &[(0, "Virtual", 0)]);
        assert!(stage.world.open_devices().is_empty());
        assert!(stage.failed(0));
        assert_eq!(source(&stage), Some(("Virtual".into(), 0)));
    }

    #[test]
    fn everybody_can_be_told_which_microphone_is_theirs() {
        let mut stage = Stage::new(&[("Built-in", 1), ("USB", 2)]);
        assert_eq!(stage.capture.players[0].source(), None);
        stage.start(2, &[(1, "USB", 1)]);
        let source = |player: usize| stage.capture.players[player].source();
        assert_eq!(source(0), Some(("Built-in".into(), 0)));
        assert_eq!(source(1), Some(("USB".into(), 1)));
    }

    #[test]
    fn changes_leave_other_inputs_running() {
        let mut stage = Stage::new(&[("Built-in", 1), ("USB", 2)]);
        stage.start(1, &[]);
        stage.start(2, &[]);
        assert_eq!(stage.world.world().attempts, ["Built-in", "USB"]);
        stage.start(2, &[(1, "USB", 1)]);
        assert_eq!(stage.world.world().attempts, ["Built-in", "USB", "USB"]);
        assert_eq!(stage.world.open_devices(), ["Built-in", "USB"]);
        stage.start(1, &[(1, "USB", 1)]);
        assert_eq!(stage.world.open_devices(), ["Built-in"]);
        stage
            .supervisor
            .handle(Command::Stop(stage.capture.clone()));
        assert!(stage.world.open_devices().is_empty() && stage.supervisor.idle());
    }

    #[test]
    fn a_capture_waits_for_the_search_and_for_the_first_microphone() {
        let mut stage = Stage::new(&[]);
        stage.world.world().devices = None;
        stage.capture.players[0].health.restart(stage.now_ms);
        stage.start(1, &[]);
        assert!(!stage.failed(0), "nobody knows yet");
        stage.world.plug(&[]);
        stage.run(100, |_, _| VOICE);
        assert!(stage.failed(0));
        stage.run(9000, |_, _| VOICE);
        assert_eq!(stage.world.world().searches, 4);
        stage.world.plug(&[("USB", 1)]);
        stage.run(200, |_, _| VOICE);
        assert!(!stage.failed(0));
    }

    #[test]
    fn the_worker_ends_with_its_captures_and_is_replaced_when_it_hangs() {
        let world = Simulated::default();
        world.plug(&[("USB", 1)]);
        let backend = world.clone();
        let worker = Worker::spawn(move || backend);
        let capture = capture(44_100, 4, 1);
        let start = Command::Start(capture.clone(), 1, Assignments::new());
        worker.commands.send(start).unwrap();
        while world.open_devices().is_empty() {
            std::thread::yield_now();
        }
        worker.commands.send(Command::Stop(capture)).unwrap();
        while !world.open_devices().is_empty() {
            std::thread::yield_now();
        }
        worker.busy_ms.store(5, Ordering::Relaxed);
        assert!(!worker.stuck(STUCK_MS));
        assert!(worker.stuck(STUCK_MS + 6));
    }
}
