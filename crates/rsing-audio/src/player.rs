//! Audio playback driven by the master song clock.
//!
//! Public interface: [`AudioPlayer`] (load/start/stop/seek/position),
//! [`decode_audio`]/[`DecodedAudio`] (see [`crate::decode`]).
//!
//! Playback position is authored only by the audio callback (or by tests
//! driving [`PlayerCore::consume`] directly); everything else reads the
//! clock. The gain ramps per sample (steps per block would crackle), a stop
//! fades out, and a ring buffer feeds the visualizer. Streams live on their
//! own thread ([`crate::output`]).

use std::sync::{Arc, Mutex};

use crate::clock::SongClock;
use crate::decode::DecodedAudio;
use crate::extras::Extras;
use crate::output::{Output, Source, Stream};

mod transition;
use transition::{Edge, Fade};

/// Fade-out applied when a playing stream is stopped, so the output ramps
/// to silence instead of cutting mid-waveform (which would click).
pub const FADE_OUT_MS: f32 = 80.0;

/// How loud an excerpt is where it begins, as in the medley of the UltraStar
/// Deluxe mod.
const SWELL_FLOOR: f64 = 0.1;
/// How loud it goes on after its end, about 9 dB down: music under the applause
/// and the points, until the next excerpt takes over.
const SWELL_REST: f64 = 0.35;

/// An excerpt out of the middle of a song: it rises until `full_ms` and falls
/// from `leave_ms` to `end_ms`, both evenly. Behind that it goes on quietly. The
/// loudness belongs to the place in the song, so a pause or a jump changes
/// nothing about it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swell {
    pub start_ms: f64,
    pub full_ms: f64,
    pub leave_ms: f64,
    pub end_ms: f64,
}

impl Swell {
    /// The gain at this place of the song, never 0.
    pub fn gain(&self, ms: f64) -> f32 {
        let share = |from: f64, to: f64| {
            let reached = if to > from {
                (ms - from) / (to - from)
            } else {
                1.0
            };
            reached.clamp(0.0, 1.0)
        };
        let up = share(self.start_ms, self.full_ms);
        let down = if ms > self.leave_ms {
            1.0 - share(self.leave_ms, self.end_ms)
        } else {
            1.0
        };
        let between = |low: f64, share: f64| low + (1.0 - low) * share;
        between(SWELL_FLOOR, up).min(between(SWELL_REST, down)) as f32
    }
}

/// Visualizer ring length in frames (~93 ms @ 44.1 kHz).
const VIZ_LEN: usize = 4096;

/// Mutable playback state shared between the player and the realtime callback
/// of its stream. A stopped stream keeps its core for the fade-out while the
/// player goes on with a new one, so two streams never move the same position.
pub struct PlayerCore {
    tap: Option<crate::reference::Tap>,
    audio: Option<Arc<DecodedAudio>>,
    frame_pos: usize,
    /// Invalidates callback read-ahead and interpolation phase on load/seek.
    revision: u64,
    done: bool,
    /// Output gain target (0.0..1.0), applied in the callback.
    pub volume: f32,
    /// How the loudness follows the place in the song, for an excerpt.
    swell: Option<Swell>,
    /// Currently applied gain; `consume` ramps this toward `volume` per
    /// sample so volume changes are continuous (no block staircase).
    gain: f32,
    /// Fade-out state (set by a graceful stop, consumed by `consume`).
    fade_start: usize,
    /// 0 = not fading.
    fade_frames: f64,
    /// The callback has played from this core.
    heard: bool,
    /// Paused: the callback plays silence and the clock stands still.
    held: bool,
    /// What is still audible after a jump or pause, outside the clock.
    leaving: Option<Leaving>,
    /// Optional multi-block pause or resume ramp on the device mix.
    transition: Option<Fade>,
    /// Smooth any interrupted tail at the next nonempty device block,
    /// even if the player pauses again before that block arrives.
    smooth_cut: bool,
    /// Without the voice, and with clicks.
    extras: Extras,
    /// This block fades out the place that was left.
    ending: bool,
    /// Visualizer ring buffer (pre-volume samples, interleaved).
    viz: Vec<f32>,
    viz_channels: usize,
    viz_pos: usize,
}

#[derive(Clone, Copy)]
struct Leaving {
    frame_pos: usize,
    revision: u64,
    gain: f32,
}

impl Default for PlayerCore {
    fn default() -> Self {
        PlayerCore {
            audio: None,
            frame_pos: 0,
            revision: 0,
            tap: None,
            done: false,
            volume: 1.0,
            swell: None,
            gain: 0.0,
            fade_start: 0,
            fade_frames: 0.0,
            heard: false,
            held: false,
            leaving: None,
            transition: None,
            smooth_cut: false,
            extras: Extras::default(),
            ending: false,
            viz: vec![0.0; VIZ_LEN],
            viz_channels: 1,
            viz_pos: 0,
        }
    }
}

impl PlayerCore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_loaded(&self) -> bool {
        self.audio.is_some()
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    pub fn frame_pos(&self) -> usize {
        self.frame_pos
    }

    pub fn gain(&self) -> f32 {
        self.gain
    }

    /// Attach audio and reset playback state (gain starts at the target, so
    /// there is no fade-in ramp).
    pub fn load(&mut self, audio: Arc<DecodedAudio>) {
        self.audio = Some(audio);
        self.frame_pos = 0;
        self.revision = self.revision.wrapping_add(1);
        self.done = false;
        self.swell = None;
        // Both belong to the song that was played before.
        self.extras = Extras::default();
        self.gain = self.volume;
        self.fade_start = 0;
        self.fade_frames = 0.0;
        self.heard = false;
        self.held = false;
        self.leaving = None;
        self.transition = None;
        self.smooth_cut = false;
        self.viz = vec![0.0; VIZ_LEN * self.viz_channels.max(1)];
        self.viz_pos = 0;
    }

    /// Arm the fade-out ramp consumed by `consume` (callback thread).
    pub fn begin_fade_out(&mut self, fade_ms: f32) {
        let Some(audio) = &self.audio else {
            self.fade_frames = 0.0;
            return;
        };
        if audio.sample_rate == 0 {
            self.fade_frames = 0.0;
            return;
        }
        self.fade_start = self.frame_pos;
        self.fade_frames = (fade_ms as f64 / 1000.0 * audio.sample_rate as f64).max(1.0);
    }

    /// Whether the callback is playing something that must not end abruptly.
    fn audible(&self) -> bool {
        self.heard && !self.held && !self.done && self.gain > 0.0
    }

    /// Leave the current place: the callback fades out what it was playing, and
    /// what follows starts from silence.
    fn leave(&mut self, timed: bool) {
        // A timed pause fades the complete mix. The clicks can still be
        // audible even when the song volume itself is zero.
        if self.audible() || (timed && self.heard && !self.held && !self.done) {
            self.leaving.get_or_insert(Leaving {
                frame_pos: self.frame_pos,
                revision: self.revision,
                gain: self.gain,
            });
        }
        self.revision = self.revision.wrapping_add(1);
        self.gain = 0.0;
    }

    /// Cancel any part of the old tail the device has not yet taken.
    fn enter(&mut self, ms: f32) {
        self.held = false;
        self.leaving = None;
        self.heard = false;
        self.transition = Some(Fade::new(0.0, 1.0, ms));
        self.smooth_cut = true;
        self.extras = self.extras.renewed();
        // The separate device ramp starts at zero. Starting the ordinary
        // volume ramp at zero as well would change its shape with block size.
        self.gain = self.volume;
        if let Some((swell, audio)) = self.swell.zip(self.audio.as_ref()) {
            self.gain *= swell.gain(self.frame_pos as f64 * 1000.0 / audio.sample_rate as f64);
        }
    }

    /// Fill `out` (interleaved, `channels` wide) with the next samples and
    /// advance the clock. Returns true once the tail of the audio has been
    /// emitted (or a fade-out ramp has reached silence).
    pub fn consume(
        &mut self,
        out: &mut [f32],
        sample_rate: u32,
        channels: usize,
        clock: &SongClock,
    ) -> bool {
        let before = self.frame_pos;
        let done = self.consume_block(out, sample_rate, channels, clock);
        let heard = &out[..(self.frame_pos - before) * channels];
        self.reference(before, sample_rate, channels, heard);
        done
    }

    fn reference(&mut self, first: usize, rate: u32, channels: usize, heard: &[f32]) {
        if self.fade_frames == 0.0 && !heard.is_empty() {
            if let Some(tap) = &mut self.tap {
                tap.push(self.revision, first, rate, channels, heard);
            }
        }
    }

    fn consume_block(
        &mut self,
        out: &mut [f32],
        sample_rate: u32,
        channels: usize,
        clock: &SongClock,
    ) -> bool {
        let before = self.frame_pos;
        let done = self.consume_samples(out, channels);
        if self.fade_frames == 0.0 && self.audio.is_some() {
            let ms = |frames: usize| frames as f64 / sample_rate as f64 * 1000.0;
            clock.publish(ms(self.frame_pos), ms(self.frame_pos - before));
        }
        done
    }

    /// Read source frames without publishing read-ahead as playback time.
    fn consume_samples(&mut self, out: &mut [f32], channels: usize) -> bool {
        out.fill(0.0);
        let Some(audio) = self.audio.clone() else {
            self.done = true;
            return true;
        };
        let n = audio.frames();
        if self.frame_pos >= n {
            self.done = true;
            return true;
        }
        let frames = out.len() / channels.max(1);
        let end = (self.frame_pos + frames).min(n);
        let chunk_frames = end - self.frame_pos;
        let chunk = &audio.samples[self.frame_pos * channels..end * channels];
        // The ramp of a block ends where its last frame ends.
        let volume = self.volume
            * self.swell.map_or(1.0, |swell| {
                swell.gain(end as f64 / audio.sample_rate as f64 * 1000.0)
            });

        self.extras
            .blend
            .render(out, chunk, self.frame_pos, self.extras.without_voice);
        if self.fade_frames > 0.0 {
            // Ramp to silence across the fade window.
            let progress =
                (self.frame_pos + chunk_frames - self.fade_start) as f64 / self.fade_frames;
            let gain = (1.0 - progress).max(0.0);
            apply_gain(
                out,
                chunk_frames,
                channels,
                volume * gain as f32,
                &mut self.gain,
            );
            let heard = &mut out[..chunk_frames * channels];
            self.extras.apply(
                heard,
                channels,
                audio.sample_rate,
                self.frame_pos,
                gain as f32,
            );
            self.viz_push(chunk, chunk_frames, channels);
            // The stream is retired: freeze the clock here (no more clock
            // writes from this dying callback; the caller owns the clock).
            self.frame_pos = end;
            if gain <= 0.0 {
                self.done = true;
                return true;
            }
        } else {
            apply_gain(out, chunk_frames, channels, volume, &mut self.gain);
            // The end of what was left by a jump or a pause is silence.
            let loud = if self.ending { 0.0 } else { 1.0 };
            let heard = &mut out[..chunk_frames * channels];
            self.extras
                .apply(heard, channels, audio.sample_rate, self.frame_pos, loud);
            self.viz_push(chunk, chunk_frames, channels);
            self.frame_pos = end;
        }
        if self.frame_pos >= n {
            self.done = true;
            return true;
        }
        false
    }

    /// Append an interleaved block to the visualizer ring (callback thread).
    /// The buffer is reallocated only when the channel count changes.
    fn viz_push(&mut self, chunk: &[f32], frames: usize, channels: usize) {
        if frames == 0 {
            return;
        }
        if channels != self.viz_channels {
            self.viz = vec![0.0; VIZ_LEN * channels];
            self.viz_channels = channels;
            self.viz_pos = 0;
        }
        let buf_len = self.viz.len();
        if frames >= VIZ_LEN {
            self.viz
                .copy_from_slice(&chunk[(frames - VIZ_LEN) * channels..frames * channels]);
            self.viz_pos = 0;
            return;
        }
        let n = frames * channels;
        let pos = self.viz_pos * channels;
        let end = pos + n;
        if end <= buf_len {
            self.viz[pos..end].copy_from_slice(&chunk[..n]);
        } else {
            let split = buf_len - pos;
            self.viz[pos..].copy_from_slice(&chunk[..split]);
            self.viz[..end - buf_len].copy_from_slice(&chunk[split..n]);
        }
        self.viz_pos = end % buf_len / channels;
    }

    /// The most recent ring-buffer samples as mono f32 in [-1, 1], oldest
    /// first.
    pub fn viz_recent(&self, n_frames: Option<usize>) -> Vec<f32> {
        let total = self.viz.len() / self.viz_channels.max(1);
        let n = n_frames.unwrap_or(total).min(total);
        if n == 0 {
            return Vec::new();
        }
        let ch = self.viz_channels.max(1);
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let idx = (self.viz_pos + total - n + i) % total;
            let frame = &self.viz[idx * ch..idx * ch + ch];
            out.push(frame.iter().sum::<f32>() / ch as f32);
        }
        out
    }
}

/// Callback-owned conversion state. Source read-ahead is bounded by the
/// largest device block plus interpolation lookahead, never elapsed playback.
#[derive(Default)]
struct CallbackState {
    revision: Option<u64>,
    scratch: Vec<f32>,
    frac: f64,
    start_frame: usize,
    output_frames: u64,
    edge: Edge,
}

impl CallbackState {
    fn render(
        &mut self,
        core: &mut PlayerCore,
        data: &mut [f32],
        dev_rate: u32,
        dev_ch: usize,
        clock: &SongClock,
    ) {
        if data.is_empty() {
            return;
        }
        let smooth_cut = std::mem::take(&mut core.smooth_cut);
        let mut reference = None;
        if let Some(old) = core.leaving.take() {
            let timed = core.transition.as_ref().is_some_and(Fade::leaving);
            let place = (core.frame_pos, core.revision, core.volume, core.done);
            (core.frame_pos, core.revision) = (old.frame_pos, old.revision);
            core.done = false;
            if !timed {
                core.volume = 0.0;
            }
            core.gain = old.gain;
            core.ending = !timed;
            self.advance(core, data, dev_rate, dev_ch, None);
            core.ending = false;
            if timed && !core.done {
                core.leaving = Some(Leaving {
                    frame_pos: core.frame_pos,
                    revision: old.revision,
                    gain: core.gain,
                });
            }
            (core.frame_pos, core.revision, core.volume, core.done) = place;
            core.gain = 0.0;
        } else if core.held {
            data.fill(0.0);
        } else {
            core.heard = true;
            let frames = self.advance(core, data, dev_rate, dev_ch, Some(clock));
            if frames != 0 && core.tap.is_some() {
                let rate = core.audio.as_ref().unwrap().sample_rate;
                let start = self.start_frame as u64 * u64::from(dev_rate) / u64::from(rate);
                let first = (start + self.output_frames) as usize - frames;
                reference = Some((first, frames));
            }
        }
        if let Some(fade) = &mut core.transition {
            if fade.apply(data, dev_rate, dev_ch) {
                core.transition = None;
                core.leaving = None;
            }
        }
        self.edge.finish(data, dev_rate, dev_ch, smooth_cut);
        if let Some((first, frames)) = reference {
            // Tap only the samples actually sent to the speakers. Neither
            // interpolation lookahead nor a fading pause belongs to this epoch.
            core.reference(first, dev_rate, dev_ch, &data[..frames * dev_ch]);
        }
    }

    /// Play the next samples; `clock` is told how far they reach.
    fn advance(
        &mut self,
        core: &mut PlayerCore,
        data: &mut [f32],
        dev_rate: u32,
        dev_ch: usize,
        clock: Option<&SongClock>,
    ) -> usize {
        data.fill(0.0);
        let Some(audio) = core.audio.as_ref() else {
            core.done = true;
            return 0;
        };
        let (rate, ch, total) = (audio.sample_rate, audio.channels, audio.frames());
        if self.revision != Some(core.revision) {
            self.revision = Some(core.revision);
            self.scratch.clear();
            self.frac = 0.0;
            self.start_frame = core.frame_pos;
            self.output_frames = 0;
        }
        if rate == dev_rate && ch == dev_ch {
            let before = core.frame_pos;
            match clock {
                Some(clock) => core.consume_block(data, rate, ch, clock),
                None => core.consume_samples(data, ch),
            };
            let frames = core.frame_pos - before;
            self.output_frames += frames as u64;
            return frames;
        }

        let total_output =
            ((total - self.start_frame) as u64 * dev_rate as u64).div_ceil(rate as u64);
        let frames =
            (data.len() / dev_ch).min(total_output.saturating_sub(self.output_frames) as usize);
        if frames == 0 {
            core.done = self.output_frames >= total_output;
            return 0;
        }

        let step = rate as f64 / dev_rate as f64;
        let need = (self.frac + frames as f64 * step).ceil() as usize + 1;
        let buffered = self.scratch.len() / ch;
        let read = need.saturating_sub(buffered).min(total - core.frame_pos);
        let old_len = self.scratch.len();
        self.scratch.resize(old_len + read * ch, 0.0);
        let source_done = core.consume_samples(&mut self.scratch[old_len..], ch);
        let consumed = crate::resample::resample_into(
            &self.scratch,
            rate,
            ch,
            &mut data[..frames * dev_ch],
            dev_rate,
            dev_ch,
            &mut self.frac,
        );
        self.scratch.copy_within(consumed * ch.., 0);
        self.scratch.truncate(self.scratch.len() - consumed * ch);
        self.output_frames += frames as u64;
        // EOF belongs to the output timeline, not the source read cursor.
        core.done = self.output_frames >= total_output || (core.fade_frames > 0.0 && source_done);
        if let Some(clock) = clock.filter(|_| core.fade_frames == 0.0) {
            let ms = self.start_frame as f64 / rate as f64 * 1000.0
                + self.output_frames as f64 / dev_rate as f64 * 1000.0;
            clock.publish(
                ms.min(total as f64 / rate as f64 * 1000.0),
                frames as f64 / dev_rate as f64 * 1000.0,
            );
        }
        if core.done {
            self.scratch.clear();
        }
        frames
    }
}

/// Write `chunk` with a gain that ramps **per sample** from the currently
/// applied gain to `target` across this block. Volume changes arrive per
/// render tick, but a callback block spans up to ~93 ms — one gain per
/// block would jump in audible staircase steps. At the block end the gain
/// equals the target exactly, so consecutive blocks are seamless.
fn apply_gain(out: &mut [f32], frames: usize, channels: usize, target: f32, gain: &mut f32) {
    let g0 = *gain;
    let g1 = target;
    let n = frames * channels;
    if (g1 - g0).abs() < 1e-6 {
        for value in &mut out[..n] {
            *value *= g1;
        }
    } else {
        let denom = if frames > 1 { (frames - 1) as f32 } else { 1.0 };
        for f in 0..frames {
            let g = g0 + (g1 - g0) * (f as f32 / denom);
            for c in 0..channels {
                let i = f * channels + c;
                out[i] *= g;
            }
        }
    }
    *gain = g1;
}

/// Reopened outputs per song; see [`AudioPlayer::recover`].
const MAX_RECOVERIES: u8 = 3;

/// Plays a [`DecodedAudio`] stream and advances a [`SongClock`] in lockstep.
///
/// No method waits for the audio device. A started player counts as playing
/// while its output is still being opened; the clock moves with the first
/// samples that the device takes. Dropping a player fades its sound out.
pub struct AudioPlayer {
    output: Output,
    stream: Option<Stream>,
    /// How often [`Self::recover`] may still reopen the output.
    recoveries: u8,
    core: Arc<Mutex<PlayerCore>>,
    clock: Arc<SongClock>,
    paused: bool,
}

impl AudioPlayer {
    /// Enable the reference tap for gameplay and drain what has played since the last call.
    pub fn take_reference(&self) -> crate::PlaybackReference {
        self.core
            .lock()
            .expect("audio core")
            .tap
            .get_or_insert_with(Default::default)
            .take()
    }

    pub fn new(clock: Option<Arc<SongClock>>) -> Self {
        Self::with_output(clock, Output::system())
    }

    fn with_output(clock: Option<Arc<SongClock>>, output: Output) -> Self {
        AudioPlayer {
            output,
            stream: None,
            recoveries: MAX_RECOVERIES,
            core: Arc::new(Mutex::new(PlayerCore::new())),
            clock: clock.unwrap_or_else(|| Arc::new(SongClock::new())),
            paused: false,
        }
    }

    pub fn clock(&self) -> &Arc<SongClock> {
        &self.clock
    }

    /// The state that the current stream plays from. [`Self::stop`] replaces it.
    pub fn core(&self) -> &Arc<Mutex<PlayerCore>> {
        &self.core
    }

    pub fn is_loaded(&self) -> bool {
        self.core.lock().expect("audio core").is_loaded()
    }

    pub fn is_playing(&self) -> bool {
        !self.paused
            && self.stream.as_ref().is_some_and(Stream::is_usable)
            && !self.core.lock().expect("audio core").is_done()
    }

    /// Continue on the current default device after the output broke, for
    /// example because headphones were unplugged. The position stays. A device
    /// that keeps failing is given up. Returns whether playback goes on.
    pub fn recover(&mut self) -> bool {
        let lost = self.stream.as_ref().is_some_and(Stream::is_lost);
        if !lost || self.paused || self.recoveries == 0 {
            return false;
        }
        self.recoveries -= 1;
        self.start();
        self.is_playing()
    }

    /// The loaded song, for another player that continues with it.
    pub fn decoded(&self) -> Option<Arc<DecodedAudio>> {
        self.core.lock().expect("player core").audio.clone()
    }

    /// True only after all decoded source frames were consumed. Stops and
    /// stream failures before the end must not earn persistent completion.
    pub fn reached_eof(&self) -> bool {
        let core = self.core.lock().expect("audio core");
        self.stream.as_ref().is_none_or(Stream::is_usable)
            && core.is_done()
            && core.audio.as_ref().is_some_and(|a| {
                !a.samples.is_empty() && self.clock.position_ms() + 0.001 >= a.duration_ms()
            })
    }

    pub fn is_paused(&self) -> bool {
        self.paused
    }

    pub fn duration_ms(&self) -> f64 {
        let core = self.core.lock().expect("audio core");
        core.audio.as_ref().map_or(0.0, |a| a.duration_ms())
    }

    pub fn sample_rate(&self) -> u32 {
        self.core
            .lock()
            .expect("audio core")
            .audio
            .as_ref()
            .map_or(0, |a| a.sample_rate)
    }

    pub fn position_ms(&self) -> f64 {
        self.clock.position_ms()
    }

    /// Smooth position for display; see [`SongClock::display_ms`].
    pub fn display_ms(&self) -> f64 {
        self.clock.display_ms()
    }

    pub fn volume(&self) -> f32 {
        self.core.lock().expect("audio core").volume
    }

    pub fn set_volume(&self, volume: f32) {
        self.core.lock().expect("audio core").volume = volume.clamp(0.0, 1.0);
    }

    /// Decode and load a file (stops any previous playback first).
    pub fn load(&mut self, path: impl AsRef<std::path::Path>) -> Result<(), String> {
        let audio = Arc::new(crate::decode::decode_audio(path)?);
        self.load_decoded(audio);
        Ok(())
    }

    pub fn load_decoded(&mut self, audio: Arc<DecodedAudio>) {
        self.stop(Some(FADE_OUT_MS));
        self.core.lock().expect("audio core").load(audio);
        self.recoveries = MAX_RECOVERIES;
        self.clock.reset();
    }

    /// Let the loaded song rise and fall as an excerpt, until another is loaded.
    pub fn set_swell(&self, swell: Swell) {
        self.core.lock().expect("audio core").swell = Some(swell);
    }

    /// Bind one append-only backing to this loaded recording only.
    pub fn attach_backing(&self) -> Option<Arc<crate::Backing>> {
        let audio = self.decoded()?;
        let track = Arc::new(crate::Backing::new(&audio));
        let mut core = self.core.lock().expect("audio core");
        if !core.audio.as_ref().is_some_and(|a| Arc::ptr_eq(a, &audio)) {
            return None;
        }
        core.extras.blend.track = Some(track.clone());
        Some(track)
    }

    /// Replay both versions of a completed benchmark on the same clock.
    pub fn load_trial(&mut self, audio: Arc<DecodedAudio>, track: Arc<crate::Backing>) -> bool {
        if !track.matches(&audio) || track.ready_frames() != audio.frames() {
            return false;
        }
        self.load_decoded(audio);
        self.core.lock().expect("audio core").extras.blend.track = Some(track);
        true
    }

    pub fn set_vocal_level(&self, percent: i64) {
        self.core.lock().expect("audio core").extras.blend.reduction =
            1.0 - percent.clamp(0, 100) as f32 / 100.0;
    }

    /// The selected level, including a temporary override, for the pause menu.
    pub fn vocal_status(&self) -> crate::VocalStatus {
        self.vocal_state(false)
    }

    /// Omit the footer until the output is actually mixing a backing or filtering stereo.
    pub fn active_vocal_status(&self) -> crate::VocalStatus {
        self.vocal_state(true)
    }

    fn vocal_state(&self, only_applied: bool) -> crate::VocalStatus {
        let core = self.core.lock().expect("audio core");
        if only_applied && (core.done || core.held || core.volume == 0.) {
            return crate::VocalStatus::default();
        }
        let stereo = core.audio.as_ref().is_some_and(|a| a.channels == 2);
        core.extras.status(core.frame_pos, stereo, only_applied)
    }

    pub fn has_backing(&self) -> bool {
        self.core
            .lock()
            .expect("audio core")
            .extras
            .blend
            .track
            .is_some()
    }

    /// Temporarily force maximum reduction or return to the slider level.
    /// Returns whether a backing source or a two-channel recording is available.
    pub fn set_without_voice(&self, without: bool) -> bool {
        let mut core = self.core.lock().expect("audio core");
        let stereo =
            core.extras.blend.backed() || core.audio.as_ref().is_some_and(|a| a.channels == 2);
        core.extras.without_voice = without && stereo;
        stereo
    }

    pub fn is_without_voice(&self) -> bool {
        let core = self.core.lock().expect("audio core");
        core.extras.without_voice
    }

    /// Play a click at every one of these places of the loaded song, until
    /// another song is loaded. They exist in the loudspeakers only.
    pub fn set_clicks(&self, clicks_ms: Vec<f64>) {
        let clicks = crate::extras::in_order(clicks_ms);
        let mut core = self.core.lock().expect("audio core");
        let old = core.extras.set_clicks(clicks);
        // The callback must not wait until the old ones are freed.
        drop(core);
        drop(old);
    }

    /// Start playback on the default output device. Without a usable device
    /// the player stops playing again as soon as that is known; the game still
    /// runs, just without sound.
    pub fn start(&mut self) {
        self.start_with(None);
    }

    fn start_with(&mut self, fade_ms: Option<f32>) {
        if let Some(stream) = self.stream.as_ref().filter(|s| s.is_usable()) {
            // Still open: paused, or at the end of a song that is played again.
            // It goes on from the current position by itself.
            let mut core = self.core.lock().expect("audio core");
            if let Some(ms) = fade_ms {
                core.enter(ms);
            } else {
                core.held = false;
            }
            drop(core);
            if std::mem::take(&mut self.paused) {
                stream.resume();
            }
            return;
        }
        // Lets go of a broken stream, and of the core that it may still use.
        let tapped = fade_ms.is_some() && self.core.lock().expect("audio core").tap.is_some();
        self.stop(None);
        let mut core = self.core.lock().expect("audio core");
        if let Some(ms) = fade_ms {
            core.enter(ms);
            if tapped {
                core.tap.get_or_insert_with(Default::default);
            }
        }
        let Some(audio) = core.audio.as_ref().filter(|a| a.frames() > 0) else {
            return;
        };
        let (sample_rate, channels) = (audio.sample_rate, audio.channels);
        drop(core);
        let core = Arc::clone(&self.core);
        let clock = Arc::clone(&self.clock);
        let mut callback = CallbackState {
            edge: Edge::new(channels),
            ..Default::default()
        };
        self.stream = Some(self.output.open(Source {
            sample_rate,
            channels,
            render: Box::new(move |data, dev_rate, dev_ch| {
                let mut core = core.lock().expect("audio core");
                callback.render(&mut core, data, dev_rate, dev_ch, &clock);
            }),
        }));
    }

    /// Pause without losing the playback position. The clock stands still at
    /// once; what is heard fades out within the next block.
    pub fn pause(&mut self) {
        let Some(stream) = self.stream.as_ref().filter(|_| !self.paused) else {
            return;
        };
        let mut core = self.core.lock().expect("audio core");
        core.leave(false);
        core.tap = None;
        core.held = true;
        drop(core);
        stream.pause();
        self.paused = true;
    }

    /// Stop both clock readings now. The device alone hears the following
    /// `ms` of the song fade out while the caller can already seek elsewhere.
    pub fn pause_faded(&mut self, ms: f32) {
        if !ms.is_finite() || ms <= 0.0 {
            return self.pause();
        }
        let Some(stream) = self.stream.as_ref().filter(|_| !self.paused) else {
            return;
        };
        let mut core = self.core.lock().expect("audio core");
        let at = self.clock.position_ms();
        let remaining = core.audio.as_ref().map_or(0.0, |a| a.duration_ms() - at);
        let ms = ms.min(remaining.max(0.0) as f32);
        let level = core.transition.as_ref().map_or(1.0, |fade| fade.level);
        core.leave(true);
        core.transition = core.leaving.map(|_| Fade::new(level, 0.0, ms));
        core.held = true;
        // Read-ahead belongs to the fading tail. Resume from the position
        // actually played, even if the caller does not seek during the pause.
        self.clock.set_position_ms(at);
        if let Some(audio) = &core.audio {
            core.frame_pos =
                ((at * audio.sample_rate as f64 / 1000.0).round() as usize).min(audio.frames());
        }
        if let Some(tap) = &mut core.tap {
            tap.reset();
        }
        drop(core);
        self.paused = true;
        stream.pause_after(std::time::Duration::from_secs_f32(ms / 1000.0));
    }

    /// Fade in again at the position where [`Self::pause`] stopped the clock.
    pub fn resume(&mut self) {
        if self.paused {
            self.start();
        }
    }

    /// Resume at the current (possibly newly sought) frame. Clock and
    /// microphone reference follow the first block, including its fade-in.
    pub fn resume_faded(&mut self, ms: f32) {
        if self.paused {
            self.start_with(Some(if ms.is_finite() { ms.max(0.0) } else { 0.0 }));
        }
    }

    /// Jump playback to `ms` (clamped) and move the clock in lockstep.
    pub fn seek(&self, ms: f64) {
        self.seek_with(&mut self.core.lock().expect("audio core"), ms);
    }

    /// [`Self::seek`] out of or into the middle of a song: the old place fades
    /// out within one block and the new one fades in, so that neither edge of
    /// the jump clicks.
    pub fn seek_softly(&self, ms: f64) {
        let mut core = self.core.lock().expect("audio core");
        core.leave(false);
        self.seek_with(&mut core, ms);
    }

    fn seek_with(&self, core: &mut PlayerCore, ms: f64) {
        let Some(audio) = core.audio.clone() else {
            return;
        };
        let sr = audio.sample_rate as f64;
        let n = audio.frames();
        let clamped_ms = ms.clamp(0.0, n as f64 / sr * 1000.0);
        let frame = (clamped_ms / 1000.0 * sr) as usize;
        core.frame_pos = frame.min(n);
        core.revision = core.revision.wrapping_add(1);
        core.done = core.frame_pos >= n;
        self.clock
            .set_position_ms(core.frame_pos as f64 / sr * 1000.0);
    }

    /// Stop playback; the position and the loaded song stay. With a fade time
    /// the sound that is playing ramps to silence, because a cut inside a
    /// waveform clicks. The stream finishes that on its own: this player can
    /// be loaded, started or dropped right away.
    pub fn stop(&mut self, fade_ms: Option<f32>) {
        self.paused = false;
        let Some(stream) = self.stream.take() else {
            let mut core = self.core.lock().expect("audio core");
            (core.done, core.fade_frames) = (false, 0.0);
            return;
        };
        // The callback needs the core lock and closing waits for the callback:
        // the lock must be free again before the stream is closed.
        let next = {
            let mut core = self.core.lock().expect("audio core");
            let next = PlayerCore {
                audio: core.audio.clone(),
                frame_pos: core.frame_pos,
                volume: core.volume,
                swell: core.swell,
                extras: core.extras.renewed(),
                ..PlayerCore::default()
            };
            match fade_ms.filter(|fade| *fade > 0.0) {
                Some(fade) if core.audible() => core.begin_fade_out(fade),
                // A pause may just have been confirmed as the end of a
                // song. Let its existing ramp finish on the detached core.
                Some(_)
                    if core.held
                        && core.leaving.is_some()
                        && core.transition.as_ref().is_some_and(Fade::leaving) => {}
                _ => core.audio = None,
            }
            next
        };
        let old = std::mem::replace(&mut self.core, Arc::new(Mutex::new(next)));
        if old.lock().expect("audio core").audio.is_some() {
            stream.close_after_fade();
        }
    }
}

impl Drop for AudioPlayer {
    fn drop(&mut self) {
        self.stop(Some(FADE_OUT_MS));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::decode::DecodedAudio;
    use crate::output::bench::Bench;
    use std::time::{Duration, Instant};

    fn ramp_audio(frames: usize, channels: usize, sample_rate: u32) -> Arc<DecodedAudio> {
        let samples = (0..frames * channels).map(|i| i as f32 / 10.0).collect();
        Arc::new(DecodedAudio {
            samples,
            channels,
            sample_rate,
        })
    }

    #[test]
    fn an_excerpt_rises_to_its_first_note_and_goes_on_quietly_after_its_last() {
        let swell = Swell {
            start_ms: 1_000.0,
            full_ms: 9_000.0,
            leave_ms: 20_000.0,
            end_ms: 22_000.0,
        };
        for (ms, gain) in [
            (0.0, 0.1),
            (1_000.0, 0.1),
            (5_000.0, 0.55),
            (9_000.0, 1.0),
            (20_000.0, 1.0),
            (21_000.0, 0.675),
            (22_000.0, 0.35),
            (30_000.0, 0.35),
        ] {
            assert!((swell.gain(ms) - gain).abs() < 1e-6, "{ms}");
        }
        // A song that begins with its first note has no time to rise.
        let sudden = Swell {
            full_ms: 1_000.0,
            ..swell
        };
        assert_eq!(sudden.gain(1_000.0), 1.0);
    }

    #[test]
    fn a_swell_is_heard_without_steps_and_leaves_the_clock_alone() {
        let player = AudioPlayer::new(None);
        let audio = DecodedAudio {
            samples: vec![1.0; 4_000],
            channels: 1,
            sample_rate: 1000,
        };
        let core = player.core();
        core.lock().unwrap().load(Arc::new(audio));
        player.set_swell(Swell {
            start_ms: 0.0,
            full_ms: 1_000.0,
            leave_ms: 3_000.0,
            end_ms: 4_000.0,
        });
        player.seek_softly(0.0);
        let mut heard = Vec::new();
        let mut callback = CallbackState::default();
        for block in 1..=40 {
            let mut data = [0.0; 100];
            let clock = player.clock();
            callback.render(&mut core.lock().unwrap(), &mut data, 1000, 1, clock);
            assert_eq!(clock.position_ms(), block as f64 * 100.0);
            heard.extend(data);
        }
        // The first block comes out of silence, as after every jump.
        assert!(heard[0] < 0.01);
        for ms in [500, 999, 1_500, 2_900, 3_500, 3_999] {
            let wanted = player.core.lock().unwrap().swell.unwrap().gain(ms as f64);
            assert!((heard[ms] - wanted).abs() < 0.01, "{ms}: {}", heard[ms]);
        }
        let step = |pair: &[f32]| (pair[1] - pair[0]).abs();
        assert!(heard.windows(2).map(step).fold(0.0, f32::max) < 0.003);
        // Another song starts without it.
        core.lock().unwrap().load(ramp_audio(10, 1, 1000));
        assert!(core.lock().unwrap().swell.is_none());
    }

    #[test]
    fn clicks_and_the_removed_voice_are_heard_without_touching_clock_and_picture() {
        for (rate, dev_rate, dev_ch) in [
            (48_000, 48_000, 2),
            (44_100, 48_000, 2),
            (48_000, 44_100, 1),
        ] {
            let player = AudioPlayer::new(None);
            // The same on both sides, as a voice.
            let samples = (0..rate as usize)
                .flat_map(|i| [(i as f32 * 0.13).sin() * 0.5; 2])
                .collect();
            let audio = DecodedAudio {
                samples,
                channels: 2,
                sample_rate: rate,
            };
            let core = player.core();
            core.lock().unwrap().load(Arc::new(audio));
            assert!(player.set_without_voice(true) && player.is_without_voice());
            player.set_clicks(vec![500.0]);
            let mut callback = CallbackState::default();
            let mut heard = Vec::new();
            for block in 1..=9 {
                let mut data = vec![0.0; dev_rate as usize / 10 * dev_ch];
                let clock = player.clock();
                callback.render(
                    &mut core.lock().unwrap(),
                    &mut data,
                    dev_rate,
                    dev_ch,
                    clock,
                );
                assert!((clock.position_ms() - block as f64 * 100.0).abs() < 1.0);
                heard.extend(data);
            }
            let peak = |from: f64, to: f64| {
                let at = |ms: f64| (ms / 1000.0 * dev_rate as f64) as usize * dev_ch;
                let part = heard[at(from)..at(to)].iter();
                part.fold(0.0f32, |peak, s| peak.max(s.abs()))
            };
            assert!(peak(0.0, 20.0) > 0.3, "the voice fades out");
            assert!(peak(200.0, 499.0) < 0.05, "{}", peak(200.0, 499.0));
            assert!(peak(499.0, 514.0) > 0.12, "the click");
            assert!(peak(520.0, 900.0) < 0.05);
            // The visualizer shows the song itself.
            let shown = core.lock().unwrap().viz_recent(None);
            assert!(shown.iter().fold(0.0f32, |peak, s| peak.max(s.abs())) > 0.45);
            // The next song starts as it is.
            core.lock().unwrap().load(ramp_audio(10, 1, 1000));
            assert!(!player.is_without_voice());
            assert!(!player.set_without_voice(true), "one channel");
            assert!(!player.is_without_voice());
        }
    }

    #[test]
    fn statistics_eof_requires_output_completion() {
        let mut player = AudioPlayer::new(None);
        player.load_decoded(ramp_audio(100, 1, 1000));
        assert!(!player.reached_eof());
        let mut callback = CallbackState::default();
        callback.render(
            &mut player.core.lock().unwrap(),
            &mut vec![0.0; 100],
            1000,
            1,
            &player.clock,
        );
        assert!(player.reached_eof());
        player.load_decoded(ramp_audio(100, 1, 1000));
        callback.render(
            &mut player.core.lock().unwrap(),
            &mut vec![0.0; 99],
            1000,
            1,
            &player.clock,
        );
        assert!(!player.reached_eof());
    }

    fn assert_callback_samples(
        audio: &DecodedAudio,
        start: usize,
        emitted: usize,
        out: &[f32],
        dev_rate: u32,
        dev_ch: usize,
    ) {
        let total_output = ((audio.frames() - start) as u64 * dev_rate as u64)
            .div_ceil(audio.sample_rate as u64) as usize;
        for (f, frame) in out.chunks_exact(dev_ch).enumerate() {
            let p =
                start as f64 + (emitted + f) as f64 * audio.sample_rate as f64 / dev_rate as f64;
            for (c, &sample) in frame.iter().enumerate() {
                let expected = if emitted + f >= total_output {
                    0.0
                } else {
                    let i = (p.floor() as usize).min(audio.frames() - 1);
                    let at = |i: usize| {
                        let frame = &audio.samples[i * audio.channels..][..audio.channels];
                        match (audio.channels, dev_ch) {
                            (_, 1) => frame.iter().sum::<f32>() / audio.channels as f32,
                            (1, _) => frame[0],
                            _ => frame[c],
                        }
                    };
                    let (a, b) = (at(i), at((i + 1).min(audio.frames() - 1)));
                    a + (b - a) * (p - p.floor()) as f32
                };
                assert!(
                    (sample - expected).abs() < 0.0002,
                    "frame {}, channel {c}: {sample} != {expected} ({}/{dev_rate})",
                    emitted + f,
                    audio.sample_rate,
                );
            }
        }
    }

    #[test]
    fn callback_continuity_clock_and_bounded_buffering() {
        for (rate, dev_rate, ch, dev_ch) in [
            (44100, 44100, 1, 2), // Force fallback without a rate change.
            (48000, 48000, 2, 1),
            (44100, 48000, 1, 2),
            (48000, 44100, 2, 1),
            (44100, 48000, 2, 2),
            (48000, 44100, 1, 1),
            (44100, 44100, 2, 2), // Exact-format callback remains correct.
        ] {
            let frames = rate as usize * 8 + 17;
            let audio = Arc::new(DecodedAudio {
                samples: (0..frames * ch)
                    .map(|i| (i as f64 * 0.071).sin() as f32 * 0.7 + 0.1)
                    .collect(),
                channels: ch,
                sample_rate: rate,
            });
            for blocks in [&[256][..], &[1, 127, 0, 8193, 31, 511, 2, 1024, 93][..]] {
                let clock = SongClock::new();
                let mut core = PlayerCore::new();
                core.load(audio.clone());
                let mut callback = CallbackState::default();
                let total_output = (frames as u64 * dev_rate as u64).div_ceil(rate as u64) as usize;
                let mut emitted = 0;
                let mut block = 0;
                while emitted < total_output {
                    let count = blocks[block % blocks.len()];
                    let mut out = vec![f32::NAN; count * dev_ch];
                    callback.render(&mut core, &mut out, dev_rate, dev_ch, &clock);
                    assert_callback_samples(&audio, 0, emitted, &out, dev_rate, dev_ch);
                    emitted = (emitted + count).min(total_output);
                    let expected_ms =
                        (emitted as f64 / dev_rate as f64 * 1000.0).min(audio.duration_ms());
                    assert!((clock.position_ms() - expected_ms).abs() <= 1.0);
                    assert_eq!(core.is_done(), emitted == total_output);
                    assert!(callback.scratch.len() <= 3 * ch);
                    let max_need = (*blocks.iter().max().unwrap() as f64 * rate as f64
                        / dev_rate as f64)
                        .ceil() as usize
                        + 3;
                    assert!(callback.scratch.capacity() <= 2 * max_need * ch);
                    block += 1;
                }
                let mut out = [f32::NAN; 32];
                callback.render(&mut core, &mut out, dev_rate, dev_ch, &clock);
                assert_eq!(out, [0.0; 32]);
                assert!(core.is_done());
                assert!((clock.position_ms() - audio.duration_ms()).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn callback_drains_read_ahead_before_done() {
        for (rate, dev_rate) in [(44100, 48000), (48000, 44100), (44100, 44100)] {
            for frames in [0, 1, 2, 17] {
                let audio = ramp_audio(frames, 1, rate);
                let clock = SongClock::new();
                let mut core = PlayerCore::new();
                core.load(audio.clone());
                let mut callback = CallbackState::default();
                let count = (frames as u64 * dev_rate as u64).div_ceil(rate as u64) as usize;
                for emitted in 0..count + 3 {
                    let mut out = [f32::NAN; 2];
                    callback.render(&mut core, &mut out, dev_rate, 2, &clock);
                    assert_callback_samples(&audio, 0, emitted, &out, dev_rate, 2);
                    assert_eq!(core.is_done(), emitted + 1 >= count);
                    let expected_ms =
                        ((emitted + 1) as f64 / dev_rate as f64 * 1000.0).min(audio.duration_ms());
                    assert!((clock.position_ms() - expected_ms).abs() < 1e-9);
                }
            }
        }
    }

    #[test]
    fn callback_seek_discards_buffer_and_phase_including_after_eof() {
        for (rate, dev_rate) in [(44100, 48000), (48000, 44100), (44100, 44100)] {
            let audio = ramp_audio(rate as usize * 2, 1, rate);
            let mut player = AudioPlayer::new(None);
            player.load_decoded(audio.clone());
            let mut callback = CallbackState::default();
            // Include a seek to the read cursor itself: cursor comparison
            // alone cannot detect that buffered samples must be discarded.
            for ms in [0.0, 1000.0, 250.0, 2000.0, 0.0] {
                player.seek(ms);
                let start = player.core.lock().unwrap().frame_pos;
                let mut emitted = 0;
                for count in [1, 17, 127] {
                    let mut out = vec![f32::NAN; count * 2];
                    callback.render(
                        &mut player.core.lock().unwrap(),
                        &mut out,
                        dev_rate,
                        2,
                        player.clock(),
                    );
                    assert_callback_samples(&audio, start, emitted, &out, dev_rate, 2);
                    emitted += count;
                    let expected_ms = (start as f64 / rate as f64 * 1000.0
                        + emitted as f64 / dev_rate as f64 * 1000.0)
                        .min(audio.duration_ms());
                    assert!((player.position_ms() - expected_ms).abs() <= 1.0);
                }
            }
            let cursor = player.core.lock().unwrap().frame_pos;
            player.seek((cursor as f64 + 0.25) / rate as f64 * 1000.0);
            assert_eq!(player.core.lock().unwrap().frame_pos, cursor);
            let mut out = [f32::NAN; 10];
            callback.render(
                &mut player.core.lock().unwrap(),
                &mut out,
                dev_rate,
                2,
                player.clock(),
            );
            assert_callback_samples(&audio, cursor, 0, &out, dev_rate, 2);
        }
    }

    #[test]
    fn callback_load_resets_buffer_phase_and_output_clock() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        let mut callback = CallbackState::default();
        core.load(ramp_audio(1000, 1, 44100));
        callback.render(&mut core, &mut [0.0; 34], 48000, 2, &clock);
        assert!(!callback.scratch.is_empty());
        let audio = ramp_audio(1000, 2, 44100);
        core.load(audio.clone());
        let mut out = [f32::NAN; 14];
        callback.render(&mut core, &mut out, 48000, 2, &clock);
        assert_callback_samples(&audio, 0, 0, &out, 48000, 2);
        assert!((clock.position_ms() - 7.0 / 48000.0 * 1000.0).abs() < 1e-9);
    }

    #[test]
    fn callback_fade_freezes_clock_and_settles_to_silence() {
        for (rate, dev_rate) in [(44100, 48000), (48000, 44100), (44100, 44100)] {
            let clock = SongClock::new();
            let mut core = PlayerCore::new();
            core.load(Arc::new(DecodedAudio {
                samples: vec![1.0; rate as usize],
                channels: 1,
                sample_rate: rate,
            }));
            let mut callback = CallbackState::default();
            let mut out = [0.0; 256];
            callback.render(&mut core, &mut out, dev_rate, 2, &clock);
            let frozen = clock.position_ms();
            core.begin_fade_out(10.0);
            for _ in 0..10 {
                callback.render(&mut core, &mut out, dev_rate, 2, &clock);
                assert_eq!(clock.position_ms(), frozen);
            }
            assert!(core.is_done());
            assert_eq!(out, [0.0; 256]);
        }
    }

    // --- basic state --------------------------------------------------------

    #[test]
    fn unloaded_defaults() {
        let p = AudioPlayer::new(None);
        assert!(!p.is_loaded());
        assert!(!p.is_playing());
        assert_eq!(p.duration_ms(), 0.0);
        assert_eq!(p.sample_rate(), 0);
        assert_eq!(p.position_ms(), 0.0);
    }

    #[test]
    fn load_state() {
        let mut p = AudioPlayer::new(None);
        p.load_decoded(ramp_audio(1000, 1, 8000));
        assert!(p.is_loaded());
        assert_eq!(p.sample_rate(), 8000);
        assert!((p.duration_ms() - 125.0).abs() < 1e-9);
        assert_eq!(p.volume(), 1.0);
        // gain starts at the target (no fade-in ramp)
        assert_eq!(p.core().lock().unwrap().gain(), 1.0);
    }

    #[test]
    fn uses_injected_clock() {
        let clock = Arc::new(SongClock::new());
        let mut p = AudioPlayer::new(Some(Arc::clone(&clock)));
        p.load_decoded(ramp_audio(100, 1, 1000));
        p.core()
            .lock()
            .unwrap()
            .consume(&mut [0.0; 10], 1000, 1, &clock);
        assert_eq!(clock.position_ms(), 10.0);
        assert_eq!(p.position_ms(), 10.0);
    }

    // --- seek ----------------------------------------------------------------

    #[test]
    fn seek_moves_frame_pos_and_clock() {
        let mut p = AudioPlayer::new(None);
        p.load_decoded(ramp_audio(44100 * 2, 1, 44100));
        p.seek(1000.0);
        assert_eq!(p.core().lock().unwrap().frame_pos(), 44100);
        assert_eq!(p.position_ms(), 1000.0);
    }

    #[test]
    fn seek_clamps_to_bounds() {
        let mut p = AudioPlayer::new(None);
        p.load_decoded(ramp_audio(44100 * 2, 1, 44100));
        p.seek(-5.0);
        assert_eq!(p.position_ms(), 0.0);
        p.seek(999_999.0);
        assert_eq!(p.position_ms(), 2000.0);
        let core = p.core().lock().unwrap();
        assert!(core.is_done());
    }

    // --- consume -------------------------------------------------------------

    #[test]
    fn consume_advances_clock() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(100, 1, 1000));
        assert!(!core.consume(&mut [0.0; 25], 1000, 1, &clock));
        assert_eq!(clock.position_ms(), 25.0);
        assert!(!core.consume(&mut [0.0; 25], 1000, 1, &clock));
        assert_eq!(clock.position_ms(), 50.0);
    }

    #[test]
    fn consume_reaches_end_and_flags_done() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(100, 1, 1000));
        assert!(!core.consume(&mut vec![0.0; 60], 1000, 1, &clock));
        assert!(core.consume(&mut vec![0.0; 60], 1000, 1, &clock));
        assert_eq!(clock.position_ms(), 100.0);
        assert!(core.is_done());
    }

    #[test]
    fn consume_fills_correct_samples() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(10, 1, 1000));
        let mut out = vec![0.0f32; 4];
        assert!(!core.consume(&mut out, 1000, 1, &clock));
        assert_eq!(out, [0.0, 0.1, 0.2, 0.3]);
        assert!(!core.consume(&mut out, 1000, 1, &clock));
        assert_eq!(out, [0.4, 0.5, 0.6, 0.7]);
        assert!(core.consume(&mut out, 1000, 1, &clock));
        assert_eq!(out, [0.8, 0.9, 0.0, 0.0]);
    }

    #[test]
    fn consume_applies_volume() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.volume = 0.5;
        core.load(ramp_audio(10, 1, 1000));
        let mut out = vec![0.0f32; 4];
        core.consume(&mut out, 1000, 1, &clock);
        assert_eq!(out, [0.0, 0.05, 0.1, 0.15]);
    }

    #[test]
    fn consume_ramps_volume_without_discontinuity() {
        // A volume change must be a continuous per-sample ramp: no staircase
        // steps between blocks (audible crackle), and the gain ends exactly
        // at the target so consecutive blocks are seamless.
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.volume = 0.0; // starts at zero gain
        core.load(Arc::new(DecodedAudio {
            samples: vec![1.0; 8192],
            channels: 1,
            sample_rate: 8000,
        }));
        let block = 1024;
        let mut out = vec![0.0f32; block];
        core.consume(&mut out, 8000, 1, &clock); // stays silent
        assert!(out.iter().all(|s| s.abs() < 1e-6));

        core.volume = 0.5;
        let mut first = vec![0.0f32; block];
        core.consume(&mut first, 8000, 1, &clock); // ramps 0 -> 0.5
        assert!(first[0].abs() < 1e-6);
        assert!((first[block - 1] - 0.5).abs() < 1e-5);

        let mut second = vec![0.0f32; block];
        core.consume(&mut second, 8000, 1, &clock);
        assert!((second[0] - 0.5).abs() < 1e-5);
        // No discontinuity at the block boundary.
        assert!((first[block - 1] - second[0]).abs() < 1e-3);
        assert!((core.gain() - 0.5).abs() < 1e-6);
    }

    #[test]
    fn consume_past_end_zero_pads() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(4000, 1, 1000));
        let mut out = vec![0.0f32; 3000];
        assert!(!core.consume(&mut out, 1000, 1, &clock)); // frames 0..3000
        let audio = core.audio.clone().unwrap();
        assert!(core.consume(&mut out, 1000, 1, &clock)); // 3000..4000, only 1000 remain
        assert_eq!(&out[..1000], &audio.samples[3000..]);
        assert!(out[1000..].iter().all(|s| *s == 0.0)); // padded tail
    }

    #[test]
    fn consume_after_done_keeps_returning_true() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(10, 1, 1000));
        let mut out = vec![0.0f32; 4];
        assert!(!core.consume(&mut out, 1000, 1, &clock));
        assert!(!core.consume(&mut out, 1000, 1, &clock));
        assert!(core.consume(&mut out, 1000, 1, &clock));
        assert!(core.consume(&mut out, 1000, 1, &clock));
        assert!(out.iter().all(|s| *s == 0.0));
    }

    // --- graceful fade-out -----------------------------------------------------

    #[test]
    fn consume_fades_out_to_zero_and_freezes_clock() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(Arc::new(DecodedAudio {
            samples: sine_like(44100 * 2),
            channels: 1,
            sample_rate: 44100,
        }));
        core.frame_pos = 44100; // seek(1000.0)
        core.begin_fade_out(100.0);
        let block = 1024;
        let mut out = vec![0.0f32; block];
        let mut peaks = Vec::new();
        let mut done = false;
        let mut guard = 0;
        while !done && guard < 20 {
            let pos_before = clock.position_ms();
            done = core.consume(&mut out, 44100, 1, &clock);
            peaks.push(out.iter().fold(0.0f32, |m, s| m.max(s.abs())));
            assert_eq!(clock.position_ms(), pos_before); // clock frozen while fading
            guard += 1;
        }
        assert!(done);
        // The fade settles to exact silence: once done, further blocks are zero.
        assert!(core.consume(&mut out, 44100, 1, &clock));
        assert!(out.iter().all(|s| *s == 0.0)); // silence, not a cut
        assert!(peaks[0] > peaks[1] && peaks[1] > 0.0); // ramping down
        assert!(core.is_done());
    }

    #[test]
    fn consume_fade_then_hard_stop_resets_fade() {
        let mut p = AudioPlayer::new(None);
        p.load_decoded(ramp_audio(2400, 1, 8000));
        p.core().lock().unwrap().begin_fade_out(50.0);
        assert!(p.core().lock().unwrap().fade_frames > 0.0);
        // Hard stop with no stream: just resets the fade state.
        p.stop(Some(0.0));
        assert_eq!(p.core().lock().unwrap().fade_frames, 0.0);
        let mut core = PlayerCore::new();
        core.load(ramp_audio(2400, 1, 8000));
        let mut out = vec![0.0f32; 1000];
        let clock = SongClock::new();
        assert!(!core.consume(&mut out, 8000, 1, &clock)); // full volume again
        let expected = &core.audio.clone().unwrap().samples[..1000];
        assert_eq!(&out, expected);
    }

    fn sine_like(n: usize) -> Vec<f32> {
        (0..n)
            .map(|i| (2.0 * std::f64::consts::PI * 440.0 * i as f64 / 44100.0).sin() as f32)
            .collect()
    }

    // --- visualizer ring --------------------------------------------------------

    #[test]
    fn viz_recent_empty_player() {
        // The ring is pre-filled with silence; a snapshot is the whole ring.
        let core = PlayerCore::new();
        let recent = core.viz_recent(None);
        assert_eq!(recent.len(), 4096);
        assert!(recent.iter().all(|s| *s == 0.0));
        assert_eq!(core.viz_recent(Some(10)).len(), 10);
    }

    #[test]
    fn viz_ring_records_played_samples_mono() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(100, 1, 1000));
        let mut out = vec![0.0f32; 50];
        core.consume(&mut out, 1000, 1, &clock);
        let recent = core.viz_recent(None);
        assert_eq!(recent.len(), 4096); // whole ring, zeros before the played part
        assert!(recent[..4046].iter().all(|s| *s == 0.0));
        assert_eq!(recent[4095], out[49]); // pre-volume samples
    }

    #[test]
    fn viz_ring_wraps_and_keeps_latest() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(9000, 1, 1000));
        let mut out = vec![0.0f32; 1000];
        for _ in 0..9 {
            core.consume(&mut out, 1000, 1, &clock);
        }
        let recent = core.viz_recent(None);
        assert_eq!(recent.len(), 4096);
        // The latest samples are kept: last value equals the last played one.
        assert_eq!(recent[4095], 899.9);
    }

    #[test]
    fn viz_ring_accepts_blocks_larger_than_ring() {
        for channels in [1, 2] {
            let clock = SongClock::new();
            let mut core = PlayerCore::new();
            let audio = ramp_audio(20000, channels, 48000);
            core.load(audio.clone());
            let mut played = 0;
            for frames in [17, VIZ_LEN * 3 + 7, 93] {
                core.consume(&mut vec![0.0; frames * channels], 48000, channels, &clock);
                played += frames;
                let n = played.min(VIZ_LEN);
                let expected: Vec<f32> = audio.samples[(played - n) * channels..played * channels]
                    .chunks_exact(channels)
                    .map(|frame| frame.iter().sum::<f32>() / channels as f32)
                    .collect();
                assert_eq!(core.viz_recent(Some(n)), expected);
            }
        }
    }

    #[test]
    fn viz_ring_partial_and_clamp() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(10, 1, 1000));
        let mut out = vec![0.0f32; 4];
        core.consume(&mut out, 1000, 1, &clock);
        let recent = core.viz_recent(Some(2));
        assert_eq!(recent.len(), 2);
        assert_eq!(recent, [0.2, 0.3]);
        assert_eq!(core.viz_recent(Some(999)).len(), 999);
    }

    #[test]
    fn viz_ring_channel_change_reallocates() {
        let clock = SongClock::new();
        let mut core = PlayerCore::new();
        core.load(ramp_audio(10, 1, 1000));
        let mut out = vec![0.0f32; 4];
        core.consume(&mut out, 1000, 1, &clock);
        core.load(ramp_audio(10, 2, 1000)); // stereo track switches the ring
        let mut out2 = vec![0.0f32; 8];
        core.consume(&mut out2, 1000, 2, &clock);
        let recent = core.viz_recent(Some(2));
        assert_eq!(recent.len(), 2);
        // Stereo frames are downmixed to mono (ramp interleaves pairs).
        assert_eq!(recent, [0.45, 0.65]);
    }

    // --- start() clears stale fade ------------------------------------------------

    #[test]
    fn start_clears_stale_fade_state() {
        // Empty audio: start() returns before touching any device, but the
        // stale fade must already be cleared (no silent resurrection).
        let mut p = AudioPlayer::new(None);
        p.load_decoded(Arc::new(DecodedAudio::silent(1, 44100)));
        p.core().lock().unwrap().fade_frames = 123.0;
        p.start();
        assert_eq!(p.core().lock().unwrap().fade_frames, 0.0);
    }

    // --- streams on the output thread ----------------------------------------------

    /// A started player with a test device that has opened its first stream.
    fn playing(audio: Arc<DecodedAudio>) -> (AudioPlayer, Bench) {
        let bench = Bench::default();
        let mut player = AudioPlayer::with_output(None, bench.output());
        player.load_decoded(audio);
        player.start();
        bench.await_event("open 0");
        (player, bench)
    }

    fn constant(level: f32, sample_rate: u32) -> Arc<DecodedAudio> {
        Arc::new(DecodedAudio {
            samples: vec![level; sample_rate as usize * 10],
            channels: 1,
            sample_rate,
        })
    }

    /// Largest difference between neighboring samples.
    fn steepest(blocks: &[Vec<f32>]) -> f32 {
        let samples: Vec<f32> = blocks.concat();
        samples
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn starting_never_waits_and_the_clock_waits_for_the_device() {
        let bench = Bench::default();
        bench.open_takes(Duration::from_millis(200));
        let mut player = AudioPlayer::with_output(None, bench.output());
        player.load_decoded(constant(0.5, 48_000));
        player.seek_softly(2_000.0);
        let started = Instant::now();
        player.start();
        assert!(started.elapsed() < Duration::from_millis(100));
        assert!(player.is_playing());
        assert_eq!(player.position_ms(), 2_000.0);
        bench.await_event("open 0");
        assert_eq!(player.position_ms(), 2_000.0);
        let block = bench.render(0, 480, 48_000, 1);
        assert!((player.position_ms() - 2_010.0).abs() < 1e-6);
        assert_eq!((block[0], block[479]), (0.0, 0.5));
        // Dropping and pausing do not wait either.
        let started = Instant::now();
        player.pause();
        player.resume();
        drop(player);
        assert!(started.elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn without_a_device_the_player_stops_playing_and_is_not_reopened() {
        let bench = Bench::default();
        bench.refuse(true);
        let mut player = AudioPlayer::with_output(None, bench.output());
        player.load_decoded(constant(0.5, 48_000));
        player.start();
        let deadline = Instant::now() + Duration::from_secs(5);
        while player.is_playing() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!player.recover());
        assert!(!player.reached_eof());
        assert_eq!(player.position_ms(), 0.0);
    }

    #[test]
    fn a_pause_fades_and_continues_exactly_where_the_clock_stopped() {
        // The second device converts the rate, with read-ahead in the callback.
        for (dev_rate, dev_ch) in [(48_000, 1), (44_100, 2)] {
            let audio = Arc::new(DecodedAudio {
                samples: (0..480_000).map(|i| (i as f32 * 0.01).sin()).collect(),
                channels: 1,
                sample_rate: 48_000,
            });
            let (mut player, bench) = playing(audio.clone());
            let block = |frames| -> Vec<f32> {
                let data = bench.render(0, frames, dev_rate, dev_ch);
                data.chunks_exact(dev_ch).map(|frame| frame[0]).collect()
            };
            let mut heard = vec![block(441), block(441)];
            player.pause();
            let frozen = player.position_ms();
            assert!(player.is_paused() && !player.is_playing());
            heard.push(block(441));
            // Interpolation still sees the last steps of the ramp.
            assert!(heard[2][440].abs() < 0.005);
            heard.push(block(441));
            assert!(heard[3].iter().all(|s| *s == 0.0));
            assert_eq!(player.position_ms(), frozen);

            player.resume();
            assert!(player.is_playing());
            assert_eq!(player.position_ms(), frozen);
            heard.push(block(441));
            let expected = frozen + 441_000.0 / dev_rate as f64;
            assert!((player.position_ms() - expected).abs() < 0.1);
            heard.push(block(441));
            assert!(steepest(&heard) < 0.02, "{}", steepest(&heard));
            // Full level again, and the sound that belongs to the clock.
            let at = (expected / 1000.0 * 48_000.0).round() as usize;
            assert!((heard[5][0] - audio.samples[at]).abs() < 0.03);
            assert_eq!(bench.events(), ["open 0"], "the device was not touched");
        }
    }

    #[test]
    fn timed_pause_and_resume_follow_device_frames_across_block_sizes() {
        for (rate, device, channels) in [
            (48_000, 48_000, 1),
            (44_100, 48_000, 2),
            (48_000, 44_100, 2),
        ] {
            let (mut player, bench) = playing(constant(0.75, rate));
            let block = |frames| {
                let output = bench.render(0, frames, device, channels);
                output
                    .chunks_exact(channels)
                    .map(|f| f[0])
                    .collect::<Vec<_>>()
            };
            let collect = |count: usize| {
                let mut samples = Vec::new();
                for size in [1, 37, 512, 0, 4096, 127, 1024].into_iter().cycle() {
                    samples.extend(block(size.min(count - samples.len())));
                    if samples.len() == count {
                        break;
                    }
                }
                samples
            };
            player.take_reference();
            block(256);
            let epoch = player.take_reference().epoch;
            let at = player.position_ms();
            player.pause_faded(160.0);
            assert!(player.is_paused() && !player.is_playing());
            assert_eq!(player.display_ms(), at);
            let duration = device as usize * 160 / 1000;
            let out = collect(duration + 333);
            assert_eq!(out[0], 0.75);
            assert!((out[duration / 2] - 0.375).abs() < 0.001);
            assert!(out.windows(2).all(|s| s[0] >= s[1]));
            assert!(out[duration - 1..].iter().all(|&s| s == 0.0));
            assert_eq!(player.position_ms(), at);
            assert_eq!(player.display_ms(), at);
            assert!(player.take_reference().frames.is_empty());

            player.seek(1_000.0);
            player.resume_faded(300.0);
            assert!(player.is_playing());
            let duration = device as usize * 300 / 1000;
            let mut up = block(441);
            let packet = player.take_reference();
            assert_ne!(packet.epoch, epoch);
            assert_eq!(packet.first, 16_000);
            assert_eq!(packet.frames.len(), 441 * 16_000 / device as usize);
            assert!(packet.frames[0][0] <= 1);
            assert!((player.position_ms() - 1_000.0 - 441_000.0 / device as f64).abs() < 1e-6);
            up.extend(collect(duration + 50 - up.len()));
            assert_eq!(up[0], 0.0);
            assert!((up[duration / 2] - 0.375).abs() < 0.001);
            assert!(up.windows(2).all(|s| s[0] <= s[1]));
            assert!(up[duration - 1..].iter().all(|&s| s == 0.75));
        }
    }

    #[test]
    fn a_quick_resume_cancels_the_old_sound_without_a_click_or_clock_delay() {
        for (rate, channels) in [(48_000, 1), (44_100, 2)] {
            let mut audio = constant(0.8, 48_000);
            Arc::make_mut(&mut audio).samples[48_000..].fill(-0.4);
            let (mut player, bench) = playing(audio);
            let block = |n| bench.render(0, n, rate, channels);
            let mut heard = vec![block(256)];
            player.pause_faded(160.0);
            player.seek(1_000.0);
            heard.push(block(37));
            assert_eq!(player.position_ms(), 1_000.0);
            player.resume_faded(300.0);
            heard.push(block(1));
            assert!((player.position_ms() - 1_000.0 - 1_000.0 / rate as f64).abs() < 1e-6);
            heard.push(block(128));
            let current = block(4096);
            assert!(current.iter().all(|&s| s < 0.0));
            heard.push(current);
            player.pause_faded(160.0);
            let out = block(512);
            assert!(out.iter().all(|&s| s < 0.0));
            assert!(out[511] > out[0]);
            heard.push(out);
            player.seek(0.0);
            player.resume_faded(300.0);
            heard.push(block(128));
            assert!(steepest(&heard) < 0.01);
            assert!(block(512).iter().all(|&s| s > 0.0));
        }
    }

    #[test]
    fn a_resume_cancelled_before_the_device_asks_never_plays_the_new_place() {
        let (mut player, bench) = playing(constant(0.7, 48_000));
        let block = |n| bench.render(0, n, 48_000, 1);
        let previous = block(128);
        player.pause_faded(160.0);
        player.seek(2_000.0);
        player.resume_faded(300.0);
        block(0);
        player.pause_faded(160.0);
        let next = block(256);
        assert!(next[96..].iter().all(|&s| s == 0.0));
        assert!(steepest(&[previous, next]) < 0.01);
        assert_eq!(player.position_ms(), 2_000.0);
        assert!(block(512).iter().all(|&s| s == 0.0));
    }

    #[test]
    fn a_timed_pause_near_the_end_reaches_silence_before_the_song_runs_out() {
        let (mut player, bench) = playing(constant(0.75, 48_000));
        player.seek(9_980.0);
        bench.render(0, 480, 48_000, 1);
        player.pause_faded(160.0);
        let tail = bench.render(0, 512, 48_000, 1);
        assert_eq!(tail[0], 0.75);
        assert!(tail[479..].iter().all(|&s| s == 0.0));
        assert_eq!(player.position_ms(), 9_990.0);
        assert!(!player.reached_eof());
    }

    #[test]
    fn a_device_lost_while_paused_resumes_faded_with_a_fresh_reference() {
        let (mut player, bench) = playing(constant(0.5, 48_000));
        player.take_reference();
        bench.render(0, 480, 48_000, 1);
        let previous = player.take_reference().epoch;
        player.pause_faded(160.0);
        bench.lose(0);
        player.seek(2_000.0);
        player.resume_faded(300.0);
        bench.await_event("open 1");
        let data = bench.render(1, 441, 44_100, 2);
        assert_eq!(data[0], 0.0);
        assert!((0.0..0.01).contains(data.last().unwrap()));
        assert_eq!(player.position_ms(), 2_010.0);
        let reference = player.take_reference();
        assert_ne!(reference.epoch, previous);
        assert_eq!(reference.first, 32_000);
        assert_eq!(reference.frames.len(), 160);
    }

    #[test]
    fn ending_a_paused_song_does_not_cut_off_its_fade_or_move_the_clock() {
        let (mut player, bench) = playing(constant(0.75, 48_000));
        bench.render(0, 480, 48_000, 1);
        player.pause_faded(160.0);
        player.stop(Some(FADE_OUT_MS));
        let tail = bench.render(0, 7_680, 48_000, 1);
        assert_eq!(tail[0], 0.75);
        assert_eq!(tail[7_679], 0.0);
        assert_eq!(player.position_ms(), 10.0);
    }

    #[test]
    fn a_skip_fades_out_the_old_place_before_the_new_one_fades_in() {
        for (dev_rate, dev_ch) in [(48_000, 1), (44_100, 2)] {
            let (player, bench) = playing(constant(0.8, 48_000));
            let mut heard = vec![bench.render(0, 441, dev_rate, dev_ch)];
            player.seek_softly(5_000.0);
            assert_eq!(player.position_ms(), 5_000.0);
            heard.push(bench.render(0, 441, dev_rate, dev_ch));
            // What fades out belongs to the old place and is not counted.
            assert_eq!(player.position_ms(), 5_000.0);
            assert!(*heard[1].last().unwrap() < 0.005);
            heard.push(bench.render(0, 441, dev_rate, dev_ch));
            let expected = 5_000.0 + 441_000.0 / dev_rate as f64;
            assert!((player.position_ms() - expected).abs() < 0.1);
            heard.push(bench.render(0, 441, dev_rate, dev_ch));
            assert!(steepest(&heard) < 0.01, "{}", steepest(&heard));
            assert!((heard[3][0] - 0.8).abs() < 0.01);
            assert!(player.is_playing());
        }
    }

    #[test]
    fn a_stopped_or_dropped_player_still_fades_to_silence() {
        for dropped in [false, true] {
            let clock = Arc::new(SongClock::new());
            let bench = Bench::default();
            let mut player = AudioPlayer::with_output(Some(clock.clone()), bench.output());
            player.load_decoded(constant(0.8, 48_000));
            player.start();
            bench.await_event("open 0");
            let mut heard = vec![bench.render(0, 512, 48_000, 1)];
            let frozen = clock.position_ms();
            let kept = if dropped {
                drop(player);
                None
            } else {
                player.stop(Some(FADE_OUT_MS));
                Some(player)
            };
            for _ in 0..10 {
                heard.push(bench.render(0, 512, 48_000, 1));
            }
            assert!(steepest(&heard) < 0.01, "{}", steepest(&heard));
            assert!(heard[5][511] > 0.0 && heard[10].iter().all(|s| *s == 0.0));
            assert_eq!(clock.position_ms(), frozen);
            bench.await_event("close 0");
            // The position is kept for a later start.
            assert!(kept.is_none_or(|p| p.position_ms() == frozen && p.is_loaded()));
        }
    }

    #[test]
    fn a_restarted_player_shares_nothing_with_its_fading_stream() {
        let (mut player, bench) = playing(constant(0.8, 48_000));
        bench.render(0, 480, 48_000, 1);
        player.stop(Some(FADE_OUT_MS));
        player.start();
        bench.await_event("open 1");
        for _ in 0..4 {
            bench.render(0, 480, 48_000, 1);
        }
        assert_eq!(player.position_ms(), 10.0);
        assert_eq!(bench.render(1, 480, 48_000, 1)[0], 0.0);
        assert_eq!(player.position_ms(), 20.0);
    }

    #[test]
    fn what_was_never_heard_is_closed_without_a_fade() {
        let (mut player, bench) = playing(constant(0.8, 48_000));
        let replaced = Instant::now();
        player.load_decoded(constant(0.5, 48_000));
        bench.await_event("close 0");
        assert!(replaced.elapsed() < Duration::from_millis(300));
        assert!(!player.is_playing());
    }

    #[test]
    fn a_song_that_ended_plays_again_on_the_same_stream() {
        let (mut player, bench) = playing(Arc::new(DecodedAudio {
            samples: vec![0.5; 480],
            channels: 1,
            sample_rate: 48_000,
        }));
        bench.render(0, 480, 48_000, 1);
        assert!(player.reached_eof() && !player.is_playing());
        player.seek_softly(5.0);
        player.start();
        assert!(player.is_playing());
        let block = bench.render(0, 240, 48_000, 1);
        assert_eq!((block[0], block[239]), (0.0, 0.5));
        assert!(player.reached_eof());
        assert_eq!(bench.events(), ["open 0"]);
    }

    #[test]
    fn a_broken_output_is_reopened_a_few_times_only() {
        let (mut player, bench) = playing(constant(0.5, 48_000));
        player.set_swell(Swell {
            start_ms: 0.0,
            full_ms: 1.0,
            leave_ms: 900.0,
            end_ms: 1_000.0,
        });
        assert!(!player.recover());
        for lost in 0..MAX_RECOVERIES as usize {
            bench.render(lost, 480, 48_000, 1);
            bench.lose(lost);
            assert!(!player.is_playing());
            assert!(player.recover());
            assert!(player.is_playing());
            bench.await_event(&format!("open {}", lost + 1));
            // It goes on where it was, from silence.
            assert!((player.position_ms() - 10.0 * (lost + 1) as f64).abs() < 1e-6);
            assert_eq!(player.core().lock().unwrap().gain(), 0.0);
            // A medley still fades at its end.
            assert!(player.core().lock().unwrap().swell.is_some());
        }
        bench.lose(MAX_RECOVERIES as usize);
        assert!(!player.recover() && !player.is_playing() && !player.reached_eof());
        player.load_decoded(constant(0.5, 48_000));
        assert_eq!(player.recoveries, MAX_RECOVERIES);
    }

    #[test]
    fn resume_without_a_live_stream_is_safe_and_clears_pause() {
        let mut player = AudioPlayer::new(None);
        player.paused = true;
        player.resume();
        assert!(!player.is_paused());
        assert!(!player.is_playing());
    }
}
