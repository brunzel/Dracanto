//! Microphone capture via cpal (up to [`MAX_PLAYERS`] players), device enumeration, and the
//! pure input-planning logic.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, LazyLock};
use std::time::Instant;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SupportedStreamConfig};

use crate::mic_devices::DeviceCache;
pub use crate::mic_devices::InputDevices;
pub use crate::mic_remote::{RemoteInput, RemotePitch};
pub use crate::mic_worker::Block;
use crate::mic_worker::{self, now_ms, Capture, Command, Route};

/// A karaoke mic never needs more than a handful of channels. Some systems
/// enumerate hundreds of phantom devices with absurd channel counts, which
/// would drown the device list in junk. Cap at a generous 8 channels.
pub const MAX_INPUT_CHANNELS: usize = 8;

/// The most people who sing at once. This is the only place that says so: the
/// other crates take the number from here.
pub const MAX_PLAYERS: usize = 6;

/// The input that each player chose: device name and channel. A missing key
/// means automatic selection. An empty name explicitly leaves the seat silent.
pub type Assignments = BTreeMap<i64, (String, i64)>;

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceSpec {
    /// Means the same device name for the whole session.
    pub index: usize,
    pub name: String,
    pub max_input_channels: usize,
    /// It is in the network, see [`RemoteInput`].
    pub remote: bool,
}

/// Gives devices with the same name distinct ones in enumeration order:
/// "USB Mic", "USB Mic (2)", … The first keeps the plain name, so a mapping
/// that was saved with a single device stays valid.
#[derive(Default)]
struct UniqueNames(std::collections::HashSet<String>);

impl UniqueNames {
    fn next(&mut self, name: &str) -> String {
        let mut unique = name.to_string();
        let mut number = 2;
        while !self.0.insert(unique.clone()) {
            unique = format!("{name} ({number})");
            number += 1;
        }
        unique
    }
}

/// The device called `wanted` (a [`UniqueNames`] result) in a fresh
/// enumeration. Positions shift when devices are plugged in or removed. With
/// several devices of one name, their numbers shift, too: if the found one
/// serves somebody else already (`taken`), a free one of that name is meant.
fn find_by_name<D>(
    devices: impl IntoIterator<Item = (String, D)>,
    wanted: &str,
    taken: impl Fn(&D) -> bool,
) -> Option<D> {
    let mut unique = UniqueNames::default();
    let mut devices = devices.into_iter();
    // Querying a device can take tens of milliseconds: stop at the match.
    let mut before = Vec::new();
    let (name, found) = loop {
        let (name, device) = devices.next()?;
        if unique.next(&name) == wanted {
            break (name, device);
        }
        before.push((name, device));
    };
    if !taken(&found) {
        return Some(found);
    }
    let mut twins = before.into_iter().chain(devices);
    twins
        .find(|(other, device)| *other == name && !taken(device))
        .map(|(_, device)| device)
}

/// Whether both mean the same hardware. Elsewhere names have to do.
#[cfg(target_os = "macos")]
fn same_device(a: &cpal::Device, b: &cpal::Device) -> bool {
    use cpal::platform::DeviceInner::CoreAudio;
    let (CoreAudio(a), CoreAudio(b)) = (a.as_inner(), b.as_inner());
    a == b
}

#[cfg(not(target_os = "macos"))]
fn same_device(_: &cpal::Device, _: &cpal::Device) -> bool {
    false
}

fn raw_device_name(device: &cpal::Device, index: usize) -> String {
    device.name().unwrap_or_else(|_| format!("device {index}"))
}

static DEVICES: LazyLock<DeviceCache> = LazyLock::new(DeviceCache::default);

/// The microphones of the last search, `None` while the first one is running.
pub fn input_devices() -> Option<Arc<InputDevices>> {
    DEVICES.known()
}

/// Which microphones are in the network now. They are listed behind the others.
pub fn set_remote_inputs(inputs: Vec<Arc<RemoteInput>>) {
    DEVICES.set_remote(inputs);
}

/// Leave these microphones out of the list, and out of every choice.
pub fn hide_inputs(names: &std::collections::BTreeSet<String>) {
    DEVICES.set_hidden(names.clone());
}

/// The microphone in the network with this name.
pub fn remote_input(name: &str) -> Option<Arc<RemoteInput>> {
    DEVICES.remote(name)
}

/// The steady clock for the times of [`RemotePitch`].
pub fn clock_ms() -> f64 {
    mic_worker::clock_ms()
}

/// Look for microphones again, in the background: CoreAudio can block forever
/// on misbehaving virtual devices.
pub fn refresh_input_devices() {
    DEVICES.refresh(search_input_devices);
}

/// Report every input-capable device with at most [`MAX_INPUT_CHANNELS`].
fn search_input_devices(cache: &DeviceCache) {
    // Linux: skip cpal's open-everything enumeration when no card has a real
    // capture device, and keep one entry per capture PCM.
    let filter = crate::mic_filter::detect();
    if filter.as_ref().is_some_and(|cards| cards.is_empty()) {
        return;
    }
    let host = cpal::default_host();
    if let Some(Ok(name)) = host.default_input_device().map(|device| device.name()) {
        cache.found_default(name);
    }
    let mut unique = UniqueNames::default();
    for (i, device) in host.input_devices().into_iter().flatten().enumerate() {
        let name = raw_device_name(&device, i);
        let unique_name = unique.next(&name);
        if filter
            .as_ref()
            .is_some_and(|cards| !crate::mic_filter::keeps(cards, &name))
        {
            continue;
        }
        let Ok(config) = device.default_input_config() else {
            continue;
        };
        let channels = config.channels() as usize;
        if (1..=MAX_INPUT_CHANNELS).contains(&channels) {
            cache.found(unique_name, channels);
        }
    }
}

/// Which (device_index, channel_index) serves each player, `None` without any.
///
/// - A saved choice counts while its device is connected.
/// - Everybody else gets an input nobody has: first one of each device,
///   beginning with the default device, then their further channels.
/// - Without a free input, players may share the first automatic one.
/// - A seat that gave up its channel stays silent until assigned again.
/// - A microphone in the network serves only who chose it: it belongs to a person.
///
/// A player's input does not depend on how many others sing.
pub fn assign_inputs(
    num_players: usize,
    saved: &Assignments,
    devices: &[DeviceSpec],
    default_index: Option<usize>,
) -> Vec<Option<(usize, usize)>> {
    let mut usable: Vec<&DeviceSpec> = devices
        .iter()
        .filter(|d| d.max_input_channels >= 1)
        .collect();
    usable.sort_by_key(|d| default_index != Some(d.index));
    let own = || usable.iter().filter(|d| !d.remote);
    let most = own().map(|d| d.max_input_channels).max();
    let slots: Vec<(usize, usize)> = (0..most.unwrap_or(0))
        .flat_map(|channel| {
            own()
                .filter(move |d| channel < d.max_input_channels)
                .map(move |d| (d.index, channel))
        })
        .collect();
    let chosen: BTreeMap<i64, (usize, usize)> = resolve_channel_map(saved, devices)
        .into_iter()
        .filter_map(|(player, (index, channel))| {
            let device = usable.iter().find(|d| d.index == index)?;
            let last = device.max_input_channels - 1;
            Some((player, (index, (channel.max(0) as usize).min(last))))
        })
        .collect();
    // A manually reserved channel cannot also be a fallback for other seats.
    let first = slots
        .first()
        .copied()
        .filter(|slot| !chosen.values().any(|v| v == slot));
    let mut free = slots
        .into_iter()
        .filter(|slot| !chosen.values().any(|taken| taken == slot));
    (0..num_players.min(MAX_PLAYERS))
        .map(|player| {
            if saved
                .get(&(player as i64))
                .is_some_and(|(name, _)| name.is_empty())
            {
                return None;
            }
            let seat = player as i64;
            if let Some(&slot) = chosen.get(&seat) {
                // Older settings can reserve the same channel more than once.
                // Never score one voice twice or silently choose another input.
                let duplicate = chosen.range(0..seat).any(|(_, &other)| other == slot);
                return (!duplicate).then_some(slot);
            }
            free.next().or(first)
        })
        .collect()
}

/// Replays a preset list of per-player blocks, then emits silence
/// (headless testing).
pub struct FakeMic {
    num_players: usize,
    block_size: usize,
    blocks: Vec<Vec<Vec<f32>>>,
    idx: usize,
}

impl FakeMic {
    /// `blocks[i]` is one block: one mono vec per player.
    pub fn new(num_players: usize, block_size: usize, blocks: Vec<Vec<Vec<f32>>>) -> Self {
        FakeMic {
            num_players,
            block_size,
            blocks,
            idx: 0,
        }
    }

    pub fn read(&mut self) -> Vec<Vec<f32>> {
        if self.idx < self.blocks.len() {
            let block = self.blocks[self.idx].clone();
            self.idx += 1;
            block
        } else {
            vec![vec![0.0; self.block_size]; self.num_players]
        }
    }

    pub fn stop(&mut self) {
        self.blocks.clear();
        self.idx = 0;
    }
}

/// Resolve `(device_name, channel)` pairs to current `(index, channel)`.
///
/// Device indices can change between sessions (reboot, replugging), so the
/// persisted channel map stores names; entries whose device is gone are
/// dropped. Takes the device list for testability.
pub fn resolve_channel_map(
    channel_map: &Assignments,
    devices: &[DeviceSpec],
) -> BTreeMap<i64, (usize, i64)> {
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for d in devices {
        by_name.entry(&d.name).or_insert(d.index);
    }
    channel_map
        .iter()
        .filter_map(|(player, (name, ch))| {
            by_name.get(name.as_str()).map(|idx| (*player, (*idx, *ch)))
        })
        .collect()
}

/// Rank device-advertised formats for a capture route. The actual hardware
/// channel count may be greater than the number of channels the game consumes;
/// CoreAudio commonly exposes a stereo-only stream even for channel 0 use.
fn ranked_input_configs(
    ranges: impl IntoIterator<Item = cpal::SupportedStreamConfigRange>,
    required_channels: u16,
    target_sample_rate: u32,
) -> Vec<SupportedStreamConfig> {
    let target = cpal::SampleRate(target_sample_rate);
    let mut configs: Vec<_> = ranges
        .into_iter()
        .filter(|range| range.channels() >= required_channels)
        .map(|range| {
            let rate =
                target_sample_rate.clamp(range.min_sample_rate().0, range.max_sample_rate().0);
            range.with_sample_rate(cpal::SampleRate(rate))
        })
        .collect();
    configs.sort_by_key(|config| input_config_rank(config, required_channels, target.0));
    configs.dedup_by(|a, b| {
        a.channels() == b.channels()
            && a.sample_rate() == b.sample_rate()
            && a.sample_format() == b.sample_format()
    });
    configs
}

fn input_config_rank(
    config: &SupportedStreamConfig,
    required_channels: u16,
    target_sample_rate: u32,
) -> (u32, u16, u8) {
    (
        config.sample_rate().0.abs_diff(target_sample_rate),
        config.channels().saturating_sub(required_channels),
        sample_format_rank(config.sample_format()),
    )
}

fn sample_format_rank(format: SampleFormat) -> u8 {
    match format {
        SampleFormat::F32 => 0,
        SampleFormat::I16 => 1,
        SampleFormat::U16 => 2,
        SampleFormat::F64 => 3,
        SampleFormat::I32 | SampleFormat::U32 => 4,
        SampleFormat::I8 | SampleFormat::U8 => 5,
        SampleFormat::I64 | SampleFormat::U64 => 6,
        _ => u8::MAX,
    }
}

fn device_input_configs(
    device: &cpal::Device,
    required_channels: u16,
    target_sample_rate: u32,
) -> Vec<SupportedStreamConfig> {
    let ranges = device
        .supported_input_configs()
        .map(|ranges| ranges.collect::<Vec<_>>())
        .unwrap_or_default();
    let mut configs = ranked_input_configs(ranges, required_channels, target_sample_rate);

    // Some backends provide a usable default even when capability enumeration
    // is incomplete. It is also a valuable native-rate fallback when a range
    // claims 44.1 kHz but the device rejects it at stream creation time.
    if let Ok(default) = device.default_input_config() {
        if default.channels() >= required_channels
            && !configs.iter().any(|config| config == &default)
        {
            configs.push(default);
            configs.sort_by_key(|config| {
                input_config_rank(config, required_channels, target_sample_rate)
            });
        }
    }
    configs
}

/// Stateful linear converter used only when a device cannot run at the
/// requested analysis rate. Keeping the fractional source position and the
/// final sample across callbacks avoids pitch-changing discontinuities.
struct StreamResampler {
    source: Vec<f32>,
    position: f64,
    step: f64,
    passthrough: bool,
}

impl StreamResampler {
    fn new(input_rate: u32, output_rate: u32) -> Self {
        StreamResampler {
            source: Vec::new(),
            position: 0.0,
            step: input_rate as f64 / output_rate.max(1) as f64,
            passthrough: input_rate == output_rate,
        }
    }

    fn push(&mut self, input: &[f32], output: &mut Vec<f32>) {
        if self.passthrough {
            output.extend_from_slice(input);
            return;
        }
        self.source.extend_from_slice(input);
        while self.position + 1.0 < self.source.len() as f64 {
            let index = self.position.floor() as usize;
            let fraction = (self.position - index as f64) as f32;
            let sample =
                self.source[index] + (self.source[index + 1] - self.source[index]) * fraction;
            output.push(sample);
            self.position += self.step;
        }
        // Above twice the output rate, a step can lead beyond this block.
        let consumed = (self.position.floor() as usize).min(self.source.len());
        if consumed > 0 {
            self.source.drain(..consumed);
            self.position -= consumed as f64;
        }
    }
}

struct InputRoute {
    route: Route,
    resampler: StreamResampler,
    pending: Vec<f32>,
}

struct InputRouter {
    input_channels: usize,
    output_rate: f64,
    block_size: usize,
    routes: Vec<InputRoute>,
}

impl InputRouter {
    fn new(
        input_channels: usize,
        input_rate: u32,
        output_rate: u32,
        block_size: usize,
        routes: &[Route],
    ) -> Self {
        InputRouter {
            input_channels,
            output_rate: f64::from(output_rate),
            block_size: block_size.max(1),
            routes: routes
                .iter()
                .map(|route| InputRoute {
                    route: route.clone(),
                    resampler: StreamResampler::new(input_rate, output_rate),
                    pending: Vec::with_capacity(block_size * 2),
                })
                .collect(),
        }
    }

    fn push<T>(&mut self, data: &[T], now_ms: u64)
    where
        T: Sample,
        f32: FromSample<T>,
    {
        // All channels and blocks in one callback share a timestamp. Resampling
        // or a scheduling delay between blocks must not shift a singer's pitch.
        let delivered = Instant::now();
        for route in &mut self.routes {
            let mono: Vec<f32> = data
                .chunks_exact(self.input_channels)
                .filter_map(|frame| frame.get(route.route.channel).copied())
                .map(|sample| sample.to_sample::<f32>())
                .collect();
            let signal = mono.iter().any(|sample| *sample != 0.0);
            route.route.input.health.delivered(now_ms, signal);
            route.resampler.push(&mono, &mut route.pending);
            while route.pending.len() >= self.block_size {
                let tail = route.pending.split_off(self.block_size);
                let block = std::mem::replace(&mut route.pending, tail);
                // Several blocks can come at once. The rest was recorded after this one.
                let age_ms = route.pending.len() as f64 * 1000.0 / self.output_rate;
                route.route.input.put_at(block, age_ms, delivered);
            }
        }
    }
}

fn push_input_data(router: &mut InputRouter, data: &cpal::Data, format: SampleFormat) {
    let now_ms = now_ms();
    match format {
        SampleFormat::F32 => router.push(data.as_slice::<f32>().unwrap_or_default(), now_ms),
        SampleFormat::F64 => router.push(data.as_slice::<f64>().unwrap_or_default(), now_ms),
        SampleFormat::I8 => router.push(data.as_slice::<i8>().unwrap_or_default(), now_ms),
        SampleFormat::I16 => router.push(data.as_slice::<i16>().unwrap_or_default(), now_ms),
        SampleFormat::I32 => router.push(data.as_slice::<i32>().unwrap_or_default(), now_ms),
        SampleFormat::I64 => router.push(data.as_slice::<i64>().unwrap_or_default(), now_ms),
        SampleFormat::U8 => router.push(data.as_slice::<u8>().unwrap_or_default(), now_ms),
        SampleFormat::U16 => router.push(data.as_slice::<u16>().unwrap_or_default(), now_ms),
        SampleFormat::U32 => router.push(data.as_slice::<u32>().unwrap_or_default(), now_ms),
        SampleFormat::U64 => router.push(data.as_slice::<u64>().unwrap_or_default(), now_ms),
        _ => {}
    }
}

/// The microphones of this computer.
#[derive(Default)]
struct Cpal {
    /// Devices with an open stream and the names they were opened by.
    open: Vec<(String, cpal::Device)>,
}

impl mic_worker::Backend for Cpal {
    type Stream = (String, cpal::Stream);

    fn devices(&self) -> Option<Arc<InputDevices>> {
        input_devices()
    }

    fn refresh(&self) {
        refresh_input_devices();
    }

    fn open(
        &mut self,
        name: &str,
        capture: &Capture,
        routes: &[Route],
        first: bool,
    ) -> Option<Self::Stream> {
        let log = |message: String| {
            if first {
                eprintln!("[mic] {message}");
            }
        };
        let devices = cpal::default_host().input_devices();
        let devices = devices.into_iter().flatten().enumerate();
        let named = devices.map(|(i, d)| (raw_device_name(&d, i), d));
        // Another capture may still hold the same input for a moment.
        let taken = |device: &cpal::Device| {
            let mut others = self.open.iter().filter(|(other, _)| other != name);
            others.any(|(_, other)| same_device(other, device))
        };
        let Some(device) = find_by_name(named, name, taken) else {
            log(format!("input device {name} is no longer connected"));
            return None;
        };
        let channels = routes.iter().map(|route| route.channel + 1).max()?;
        // A fresh router goes into every format attempt because failed stream
        // creation consumes its callback.
        for supported in device_input_configs(&device, channels as u16, capture.sample_rate) {
            let config = supported.config(); // hardware chooses a valid buffer size
            let input_rate = config.sample_rate.0;
            let format = supported.sample_format();
            if sample_format_rank(format) == u8::MAX {
                continue;
            }
            let mut router = InputRouter::new(
                config.channels as usize,
                input_rate,
                capture.sample_rate,
                capture.block_size,
                routes,
            );
            let failing: Vec<Route> = routes.to_vec();
            let failing_name = name.to_string();
            let reported = AtomicBool::new(false);
            let stream = device.build_input_stream_raw(
                &config,
                format,
                move |data, _| push_input_data(&mut router, data, format),
                move |error| {
                    if matches!(error, cpal::StreamError::DeviceNotAvailable) {
                        failing.iter().for_each(|route| route.input.health.lost());
                    }
                    // ALSA repeats the error of a removed device without end.
                    if !reported.swap(true, Ordering::Relaxed) {
                        eprintln!("[mic] input device {failing_name} stream error: {error}")
                    }
                },
                None,
            );
            let stream = stream
                .map_err(|error| error.to_string())
                .and_then(|stream| match stream.play() {
                    Ok(()) => Ok(stream),
                    Err(error) => Err(error.to_string()),
                });
            match stream {
                Ok(stream) => {
                    log(format!(
                        "opened input device {name}, {} ch @ {input_rate} Hz {format} -> {} Hz / {} samples",
                        config.channels, capture.sample_rate, capture.block_size
                    ));
                    DEVICES.hold(name);
                    self.open.push((name.to_string(), device));
                    return Some((name.to_string(), stream));
                }
                Err(error) => log(format!(
                    "rejected input device {name}, {} ch @ {input_rate} Hz {format}: {error}",
                    config.channels
                )),
            }
        }
        log(format!(
            "failed to open {channels} channel(s) of input device {name}"
        ));
        None
    }

    fn close(&mut self, (name, stream): Self::Stream) {
        // On macOS a stream of a chosen device keeps itself alive, so
        // dropping it would leave the microphone switched on.
        let _ = stream.pause();
        if let Some(i) = self.open.iter().position(|(open, _)| *open == name) {
            self.open.remove(i);
        }
        DEVICES.release(&name);
    }
}

impl Drop for MicCapture {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Real microphone capture: one input stream per distinct device. Opening,
/// watching and reopening them happens in the background, so no call waits
/// for a device.
pub struct MicCapture {
    capture: Arc<Capture>,
    worker: Option<Sender<Command>>,
    started: Option<Request>,
}

/// How the microphone of one player does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MicState {
    /// It delivers sound, or still has time to start.
    #[default]
    Works,
    /// It runs but delivers only zeros: it is muted, its input volume is zero,
    /// or the operating system does not let the game listen.
    Muted,
    /// It could not be opened or delivers nothing any more.
    Failed,
    /// The microphone of a phone is turned off; its page is still there.
    Off,
    /// A phone is not connected.
    Away,
}

impl MicState {
    /// The voice of a phone is missing. It belongs to its person all the same, so the
    /// song waits instead of taking another microphone.
    pub fn phone_missing(self) -> bool {
        matches!(self, Self::Off | Self::Away)
    }
}

/// What a capture was started with.
struct Request {
    players: usize,
    saved: Assignments,
    /// The known devices at that time.
    devices: Option<Arc<InputDevices>>,
}

impl MicCapture {
    pub fn new(sample_rate: u32, block_size: usize, num_players: usize) -> Self {
        MicCapture {
            capture: mic_worker::capture(sample_rate, block_size, num_players),
            worker: None,
            started: None,
        }
    }

    /// Record the first `num_players` players with the inputs that
    /// [`assign_inputs`] gives them. Calling it again applies new choices and
    /// newly found devices; everything that stays the same keeps running. An
    /// input that fails or delivers nothing but zeros is opened again until it
    /// works.
    pub fn start(&mut self, num_players: usize, saved: &Assignments) {
        let players = num_players.min(self.capture.players.len());
        let devices = input_devices();
        if let Some(old) = &self.started {
            let same_devices =
                old.devices.as_ref().map(Arc::as_ptr) == devices.as_ref().map(Arc::as_ptr);
            if old.players == players && old.saved == *saved && same_devices {
                return;
            }
        }
        for (player, input) in self.capture.players.iter().enumerate().take(players) {
            let id = player as i64;
            let known = self
                .started
                .as_ref()
                .is_some_and(|old| player < old.players && old.saved.get(&id) == saved.get(&id));
            if !known {
                input.health.restart(now_ms());
            }
        }
        let worker = self
            .worker
            .get_or_insert_with(|| mic_worker::commands(Cpal::default));
        let capture = self.capture.clone();
        let _ = worker.send(Command::Start(capture, players, saved.clone()));
        self.started = Some(Request {
            players,
            saved: saved.clone(),
            devices,
        });
    }

    /// One mono block per player: the latest captured block, or silence.
    pub fn read(&self) -> Vec<Vec<f32>> {
        self.read_available()
            .into_iter()
            .map(|block| {
                if block.is_empty() {
                    vec![0.0; self.capture.block_size]
                } else {
                    block
                }
            })
            .collect()
    }

    /// Latest fresh block per player; an empty block means no callback data.
    /// Gameplay must distinguish capture cadence from a real silent block.
    pub fn read_available(&self) -> Vec<Vec<f32>> {
        let players = self.capture.players.iter();
        players.map(|input| input.take()).collect()
    }

    /// Per player every block since the last look, the oldest first. The scoring takes this:
    /// a picture that hangs for a moment, or a device that delivers much at once, loses
    /// nothing.
    pub fn read_blocks(&self) -> Vec<Vec<Block>> {
        let players = self.capture.players.iter();
        let now = Instant::now();
        players.map(|input| input.take_blocks(now)).collect()
    }

    /// Per player how long ago the sound of [`Self::take_all`] ended.
    pub fn ages_ms(&self) -> Vec<f64> {
        let players = self.capture.players.iter();
        players.map(|input| input.age_ms()).collect()
    }

    /// Amplify all microphones before anybody hears them: levels, pitch and
    /// recordings agree.
    pub fn set_gain_db(&self, db: f64) {
        for input in &self.capture.players {
            input.set_gain_db(db as f32);
        }
    }

    /// Keep everything that the microphones hear from now on for
    /// [`Self::take_all`], or stop doing so.
    pub fn keep_all(&self, on: bool) {
        self.capture.players.iter().for_each(|p| p.keep_all(on));
    }

    /// Per player every sample since the last call.
    pub fn take_all(&self) -> Vec<Vec<f32>> {
        let players = self.capture.players.iter();
        players.map(|input| input.take_all()).collect()
    }

    /// Per player what a microphone in the network has heard since the last call, as
    /// loud as [`Self::set_gain_db`] makes it. It never delivers sound.
    pub fn read_remote(&self) -> Vec<Vec<RemotePitch>> {
        let players = self.capture.players.iter();
        players.map(|input| input.read_remote()).collect()
    }

    /// Whose microphone is in the network.
    pub fn remote(&self) -> Vec<bool> {
        let players = self.capture.players.iter();
        players.map(|input| input.remote().is_some()).collect()
    }

    /// The microphone (device name and channel) of every recorded player. It
    /// is `None` until the devices are known.
    pub fn inputs(&self) -> Vec<Option<(String, i64)>> {
        let recorded = self.started.as_ref().map_or(0, |started| started.players);
        let players = self.capture.players.iter().take(recorded);
        players.map(|input| input.source()).collect()
    }

    /// How the microphone of every player does. Nobody is reported before
    /// capture was started.
    pub fn states(&self) -> Vec<MicState> {
        let recorded = self.started.as_ref().map_or(0, |started| started.players);
        let players = self.capture.players.iter().enumerate();
        players
            .map(|(player, input)| match player < recorded {
                true => match input.remote() {
                    Some(remote) => remote.state(),
                    None => input.health.state(now_ms()),
                },
                false => MicState::Works,
            })
            .collect()
    }

    pub fn stop(&mut self) {
        if self.started.take().is_some() {
            if let Some(worker) = &self.worker {
                let _ = worker.send(Command::Stop(self.capture.clone()));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpal::{BufferSize, SampleRate, SupportedBufferSize, SupportedStreamConfigRange};

    fn config_range(
        channels: u16,
        min_rate: u32,
        max_rate: u32,
        format: SampleFormat,
    ) -> SupportedStreamConfigRange {
        SupportedStreamConfigRange::new(
            channels,
            SampleRate(min_rate),
            SampleRate(max_rate),
            SupportedBufferSize::Range { min: 64, max: 512 },
            format,
        )
    }

    #[test]
    fn high_input_rates_are_resampled_across_block_borders() {
        for rate in [88_200, 96_000, 176_400, 192_000] {
            let mut resampler = StreamResampler::new(rate, 44_100);
            let mut output = Vec::new();
            let mut sent = 0;
            for frames in [10, 1, 7, 512, 3, 1_000] {
                let block: Vec<f32> = (sent..sent + frames).map(|i| i as f32).collect();
                sent += frames;
                resampler.push(&block, &mut output);
            }
            let step = rate as f32 / 44_100.0;
            assert!((output.len() as f32 - sent as f32 / step).abs() < 2.0);
            for (i, sample) in output.iter().enumerate() {
                assert!((sample - i as f32 * step).abs() < 0.01, "{rate} Hz, {i}");
            }
        }
    }

    #[test]
    fn identical_devices_stay_apart_and_survive_reordering() {
        let listed = |raw: &[&str]| {
            let mut unique = UniqueNames::default();
            raw.iter().map(|n| unique.next(n)).collect::<Vec<_>>()
        };
        assert_eq!(
            listed(&["USB Mic", "Built-in", "USB Mic", "USB Mic (2)", "USB Mic"]),
            [
                "USB Mic",
                "Built-in",
                "USB Mic (2)",
                "USB Mic (2) (2)",
                "USB Mic (3)"
            ]
        );
        let find = |raw: &[&str], wanted| {
            let named = raw.iter().enumerate().map(|(i, n)| (n.to_string(), i));
            find_by_name(named, wanted, |_| false)
        };
        let twins = ["USB Mic", "USB Mic"];
        assert_eq!(find(&twins, "USB Mic"), Some(0));
        assert_eq!(find(&twins, "USB Mic (2)"), Some(1));
        // Another device appears in front, or one of the listed ones is gone.
        let shifted = ["Headset", "USB Mic", "USB Mic"];
        assert_eq!(find(&shifted, "USB Mic"), Some(1));
        assert_eq!(find(&shifted, "USB Mic (2)"), Some(2));
        assert_eq!(find(&["Headset"], "USB Mic"), None);
        assert_eq!(find(&["USB Mic"], "USB Mic (2)"), None);
        // The first of two equal microphones is unplugged while the second one
        // records: nobody may take it over. Back again, it is found anywhere.
        let beside = |raw: &[(&str, char)], used: char| {
            let named = raw.iter().map(|&(name, id)| (name.to_string(), id));
            find_by_name(named, "USB Mic", |&id| id == used)
        };
        assert_eq!(beside(&[("USB Mic", 'b')], 'b'), None);
        let back = [("Headset", 'h'), ("USB Mic", 'b'), ("USB Mic", 'a')];
        assert_eq!(beside(&back, 'b'), Some('a'));
    }

    #[test]
    fn fresh_capture_distinguishes_absence_silence_and_player_routes() {
        let capture = MicCapture::new(44100, 4, 2);
        assert_eq!(capture.states(), [MicState::Works; 2], "not started");
        assert_eq!(capture.read_available(), vec![Vec::<f32>::new(); 2]);
        let [first, second] = &capture.capture.players[..] else {
            panic!("two players");
        };
        first.put(vec![0.0; 4], 0.0);
        second.put(vec![0.1; 4], 0.0);
        second.put(vec![0.2; 4], 0.0);
        assert_eq!(capture.read_available(), vec![vec![0.0; 4], vec![0.2; 4]]);
        assert_eq!(capture.read_available(), vec![Vec::<f32>::new(); 2]);
        assert_eq!(capture.read(), vec![vec![0.0; 4]; 2]);
    }

    #[test]
    fn channels_of_one_packet_have_the_same_clock_even_with_several_blocks() {
        let capture = MicCapture::new(1_000, 4, 2);
        let routes = [0, 1].map(|channel| Route {
            channel,
            input: capture.capture.players[channel].clone(),
        });
        let mut router = InputRouter::new(2, 1_000, 1_000, 4, &routes);
        router.push(&[0.2_f32; 24], 1);
        let blocks = capture.read_blocks();
        assert_eq!(blocks[0].len(), 3);
        assert_eq!(blocks[0], blocks[1]);
        for pair in blocks[0].windows(2) {
            assert!((pair[0].age_ms - pair[1].age_ms - 4.0).abs() < 1e-8);
        }
    }

    #[test]
    fn a_device_that_delivers_much_at_once_loses_no_block() {
        let capture = MicCapture::new(1_000, 4, 1);
        let input = capture.capture.players[0].clone();
        let mut router = InputRouter::new(1, 1_000, 1_000, 4, &[Route { channel: 0, input }]);
        // Ten samples: two whole blocks, and the last two belong to the third one.
        let packet: Vec<f32> = (1..=10).map(|i| i as f32 / 10.0).collect();
        router.push(&packet, 1);
        let blocks = capture.read_blocks().remove(0);
        let sound: Vec<_> = blocks.iter().map(|block| block.sound.clone()).collect();
        assert_eq!(sound, [&packet[..4], &packet[4..8]]);
        // The first one ended four samples before the second one, at one per millisecond.
        let apart = blocks[0].age_ms - blocks[1].age_ms;
        assert!((3.9..4.1).contains(&apart), "{apart}");
        assert!((2.0..1_000.0).contains(&blocks[1].age_ms));
        assert!(capture.read_blocks()[0].is_empty());
        assert!(capture.ages_ms()[0] >= 2.0);
        // Nobody reads for a long time: the newest blocks stay.
        for _ in 0..200 {
            router.push(&packet[..4], 1);
        }
        assert_eq!(capture.read_blocks()[0].len(), 32);
    }

    #[test]
    fn input_config_uses_supported_hardware_channels_and_native_rate() {
        let configs = ranked_input_configs(
            [config_range(2, 48_000, 48_000, SampleFormat::F32)],
            1,
            44_100,
        );
        assert_eq!(configs.len(), 1);
        assert_eq!(configs[0].channels(), 2);
        assert_eq!(configs[0].sample_rate(), SampleRate(48_000));
        assert_eq!(configs[0].config().buffer_size, BufferSize::Default);
    }

    #[test]
    fn input_config_prefers_analysis_rate_then_float_format() {
        let configs = ranked_input_configs(
            [
                config_range(1, 48_000, 48_000, SampleFormat::F32),
                config_range(2, 44_100, 44_100, SampleFormat::I16),
                config_range(2, 44_100, 44_100, SampleFormat::F32),
            ],
            1,
            44_100,
        );
        assert_eq!(configs[0].sample_rate(), SampleRate(44_100));
        assert_eq!(configs[0].sample_format(), SampleFormat::F32);
    }

    #[test]
    fn router_extracts_channel_resamples_and_emits_fixed_blocks() {
        let capture = mic_worker::capture(44_100, 4, 2);
        let route = |player: usize| Route {
            channel: player,
            input: capture.players[player].clone(),
        };
        let mut router = InputRouter::new(2, 48_000, 44_100, 4, &[route(0), route(1)]);
        let stereo: Vec<f32> = (0..12).flat_map(|_| [0.0, 0.5]).collect();
        router.push(&stereo[..6], 1);
        assert!(capture.players[1].take().is_empty(), "no full block yet");
        router.push(&stereo[6..], 3000);

        let block = capture.players[1].take();
        assert_eq!(block.len(), 4);
        assert!(block.iter().all(|sample| (*sample - 0.5).abs() < 1e-6));
        // The other channel of the same stream brings nothing but zeros.
        assert!(capture.players[0].health.mute(3000));
        assert!(!capture.players[1].health.mute(3000));
    }

    #[test]
    #[ignore = "requires a live input device and microphone permission"]
    fn live_default_input_opens() {
        refresh_input_devices();
        let mut capture = MicCapture::new(44_100, 2048, 1);
        capture.start(1, &Assignments::new());
        std::thread::sleep(std::time::Duration::from_millis(5500));
        eprintln!("[mic-test] devices: {:?}", input_devices());
        assert_eq!(capture.states(), [MicState::Works]);
        capture.stop();
    }
}
