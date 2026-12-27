//! The sound source of the song editor.
//!
//! A [`Take`] is a stretch of song time with any mix of the song, clicks and
//! tones. One callback plays all three and counts the frames it has given to
//! the device; that counter alone decides what sounds when, where a take ends
//! and what the [`SongClock`] says. A click is therefore exact to the sample,
//! and tones without the song run on the same clock as the song itself.
//!
//! [`crate::AudioPlayer`] cannot do this: its ramps last a whole block, which
//! may be longer than a note, and each of its starts may open a device.

use std::f64::consts::TAU;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

use crate::clock::SongClock;
use crate::decode::DecodedAudio;
use crate::effects::{swell, REST_AFTER, RETRY_AFTER};
use crate::output::{Output, Source, Stream};
use crate::piano::{self, Key};
use crate::resample::add_frame;

/// The song and every tone begin with this ramp. It is short and does not
/// depend on the device's block, so that even a short note is heard fully.
const ATTACK_MS: f64 = 3.0;
/// The ramp before the end of a take or a tone, and after a stop.
const RELEASE_MS: f64 = 5.0;
/// A volume change from 0 to 1.
const VOLUME_MS: f64 = 20.0;

/// Loudest sample of each sound. Together they are exactly full scale: nothing
/// clips however loud the song is, and no limiter has to change the loudness of
/// clicks and tones with it. The price is a song 6 dB quieter than in the game.
const SONG_LEVEL: f32 = 0.5;
const CLICK_LEVEL: f64 = 0.25;
const TONE_LEVEL: f64 = 0.25;

const CLICK_MS: f64 = 14.0;
const CLICK_HZ: f64 = 1_800.0;

/// Strength of the harmonics, more than in the effects: low voices sing notes
/// that small loudspeakers hardly play without them.
const HARMONICS: [f64; 4] = [1.0, 0.3, 0.12, 0.04];
/// Loudest sample of these harmonics, also when the highest ones are missing.
const HARMONICS_PEAK: f64 = 1.14;
/// A tone falls to this level, so that a repeated note is heard as a new one,
/// and then stays: a long note is compared with the song until its end.
const SUSTAIN: f64 = 0.7;
const DECAY_MS: f64 = 120.0;
/// Two tones closer than this are sung in one breath.
const LEGATO_MS: f64 = 1.0;
/// Times computed in different ways differ in their last digits. A click this
/// much before the beginning of its take still belongs to it.
const ROUNDING_MS: f64 = 0.01;

/// Reopened outputs per take; see [`Audition::recover`].
const MAX_RECOVERIES: u8 = 3;

/// One note of a melody; `midi` 60 is C4.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tone {
    pub start_ms: f64,
    pub end_ms: f64,
    pub midi: f64,
}

/// What [`Audition::play`] plays, in song time. The song is silent before 0 and
/// after its end; the clock runs there all the same.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Take {
    pub from_ms: f64,
    pub until_ms: f64,
    /// Play the song itself.
    pub song: bool,
    /// In any order. A click ends the one before it.
    pub clicks_ms: Vec<f64>,
    /// In any order. A melody has one voice: a tone ends the one before it.
    pub tones: Vec<Tone>,
}

/// A [`Tone`] ready for the callback.
struct Voice {
    start_ms: f64,
    end_ms: f64,
    hz: f64,
    /// Phase at the start, in cycles.
    phase: f64,
    /// The next tone follows at once: this one fades out under its attack.
    legato: bool,
    /// Struck like a key of a piano. Its phase then begins at the stroke.
    key: Option<Key>,
}

impl Voice {
    fn melody(mut tones: Vec<Tone>, piano: bool) -> Vec<Voice> {
        tones.retain(|tone| {
            let known = [tone.start_ms, tone.end_ms, tone.midi];
            known.iter().all(|v| v.is_finite()) && tone.start_ms < tone.end_ms
        });
        tones.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        let mut voices: Vec<Voice> = Vec::with_capacity(tones.len());
        for (i, tone) in tones.iter().enumerate() {
            let next = tones.get(i + 1).map(|next| next.start_ms);
            let next = next.filter(|start| start - tone.end_ms < LEGATO_MS);
            let end_ms = next.unwrap_or(tone.end_ms);
            if end_ms <= tone.start_ms {
                continue; // Two begin together: the later one in the list wins.
            }
            // Joined tones share their phase, or two notes of the same pitch
            // could cancel each other out between them.
            let before = voices.last().filter(|v| v.legato);
            let phase = before.map_or(0.0, |v| v.phase_at(v.end_ms).fract());
            let midi = tone.midi.clamp(0.0, 127.0);
            voices.push(Voice {
                start_ms: tone.start_ms,
                end_ms,
                hz: 440.0 * 2f64.powf((midi - 69.0) / 12.0),
                phase,
                legato: next.is_some(),
                key: piano.then(|| Key::new(midi)).flatten(),
            });
        }
        voices
    }

    fn phase_at(&self, ms: f64) -> f64 {
        self.phase + self.hz * (ms - self.start_ms) / 1000.0
    }

    /// When the last trace of it is gone.
    fn silent_ms(&self) -> f64 {
        self.end_ms
            + match (self.key, self.legato) {
                (Some(_), _) => piano::DAMPER_MS,
                (None, true) => ATTACK_MS,
                (None, false) => 0.0,
            }
    }

    /// 1 until it fades out.
    fn release(&self, ms: f64) -> f64 {
        let left = self.end_ms - ms;
        if self.key.is_some() {
            piano::damped(-left)
        } else if self.legato {
            1.0 - swell(-left / ATTACK_MS)
        } else {
            swell(left / RELEASE_MS)
        }
    }

    /// Harmonics that the sample rate cannot carry would come out as wrong notes.
    fn sample(&self, ms: f64, sample_rate: u32) -> f64 {
        let since = ms - self.start_ms;
        if let Some(key) = self.key {
            return TONE_LEVEL * key.sample(since) * self.release(ms);
        }
        let ring = SUSTAIN + (1.0 - SUSTAIN) * (-since / DECAY_MS).exp();
        let phase = TAU * self.phase_at(ms);
        let wave: f64 = (1..)
            .zip(HARMONICS)
            .take_while(|(n, _)| self.hz * *n as f64 <= 0.45 * sample_rate as f64)
            .map(|(n, strength)| strength * (n as f64 * phase).sin())
            .sum();
        TONE_LEVEL / HARMONICS_PEAK * wave * ring * swell(since / ATTACK_MS) * self.release(ms)
    }

    /// What sounds at `at` goes on in `new` if it is still there: the same tone,
    /// however much its beginning and end have moved. Another one begins at `at`.
    /// Returns the tones that break off.
    fn take_over(old: impl Iterator<Item = Voice>, new: &mut Vec<Voice>, at: f64) -> Vec<Voice> {
        let mut old: Vec<Voice> = old
            .filter(|voice| voice.start_ms <= at && voice.silent_ms() > at)
            .collect();
        new.retain(|voice| voice.silent_ms() > at);
        // The tone that has begun, and before it one that dies away.
        let mut begun = 0;
        while let Some(voice) = new.get_mut(begun).filter(|voice| voice.start_ms <= at) {
            let same = |old: &Voice| old.hz == voice.hz && old.release(at) == voice.release(at);
            if let Some(known) = old.iter().position(same) {
                let known = old.remove(known);
                (voice.start_ms, voice.phase) = (known.start_ms, known.phase);
            } else if voice.end_ms <= at {
                new.remove(begun);
                continue;
            } else {
                let before = old.last().unwrap_or(voice);
                voice.phase = before.phase_at(at).fract();
                voice.start_ms = at;
            }
            begun += 1;
        }
        for next in 1..new.len() {
            let before = &new[next - 1];
            if !before.legato {
                break;
            }
            new[next].phase = before.phase_at(before.end_ms).fract();
        }
        old.retain(|voice| voice.start_ms < at);
        old
    }
}

fn click(since_ms: f64) -> f64 {
    let fade = 1.0 - since_ms / CLICK_MS;
    CLICK_LEVEL * (TAU * CLICK_HZ * since_ms / 1000.0).sin() * fade * fade
}

fn in_order(mut clicks_ms: Vec<f64>) -> Vec<f64> {
    clicks_ms.retain(|ms| ms.is_finite());
    clicks_ms.sort_by(f64::total_cmp);
    clicks_ms
}

/// The frame of a take at `ms` after its beginning, 0 before it.
fn frame_at(ms: f64, sample_rate: u32) -> u64 {
    (ms * (sample_rate as f64 / 1000.0)).round() as u64
}

/// A gain on its way to `target`.
#[derive(Clone, Copy)]
struct Volume {
    now: f32,
    target: f32,
}

impl Volume {
    fn after(self, ms: f64) -> f32 {
        let way = (ms / VOLUME_MS) as f32;
        if self.now < self.target {
            (self.now + way).min(self.target)
        } else {
            (self.now - way).max(self.target)
        }
    }
}

/// A take and how far it has been played.
struct Running {
    from_ms: f64,
    until_ms: f64,
    song: bool,
    clicks_ms: Vec<f64>,
    voices: Vec<Voice>,
    /// Frames played since `from_ms`.
    frame: u64,
    /// The first click and the first voice that are not over yet.
    click: usize,
    voice: usize,
    /// Given up at this frame; it is silent [`RELEASE_MS`] later.
    left_at: Option<u64>,
    done: bool,
}

impl Running {
    fn new(take: Take, piano: bool) -> Self {
        let mut running = Self {
            from_ms: take.from_ms,
            until_ms: take.until_ms.max(take.from_ms),
            song: take.song,
            clicks_ms: in_order(take.clicks_ms),
            voices: Voice::melody(take.tones, piano),
            frame: 0,
            click: 0,
            voice: 0,
            left_at: None,
            done: false,
        };
        running.begin_at(take.from_ms);
        running
    }

    /// Begin (again) at `ms`. A tone that is sounding there gets its attack
    /// there; a click that began earlier is over.
    fn begin_at(&mut self, ms: f64) {
        self.from_ms = ms;
        (self.frame, self.click, self.voice) = (0, 0, 0);
        self.clicks_ms.retain(|click| *click >= ms - ROUNDING_MS);
        self.voices.retain(|voice| voice.end_ms > ms);
        if let Some(voice) = self.voices.first_mut().filter(|v| v.start_ms < ms) {
            voice.phase = voice.phase_at(ms);
            voice.start_ms = ms;
        }
    }

    /// Exchange the clicks, in order, and the tones that are still to come.
    /// Returns the tones that break off, to be faded out.
    fn change(
        &mut self,
        mut clicks_ms: Vec<f64>,
        mut voices: Vec<Voice>,
        sample_rate: u32,
    ) -> Option<Running> {
        if self.frame == 0 {
            (self.clicks_ms, self.voices) = (clicks_ms, voices);
            self.begin_at(self.from_ms);
            return None;
        }
        let at = self.position_ms(sample_rate);
        let begun = |ms: &f64| frame_at(ms - self.from_ms, sample_rate) < self.frame;
        // A click that has begun rings out, wherever its note is now.
        let ringing = self.clicks_ms.get(self.click).copied().filter(begun);
        clicks_ms.retain(|ms| !begun(ms));
        clicks_ms.splice(0..0, ringing);
        let old = self.voices.drain(self.voice..);
        let broken = Voice::take_over(old, &mut voices, at);
        (self.clicks_ms, self.voices) = (clicks_ms, voices);
        (self.click, self.voice) = (0, 0);
        (!broken.is_empty()).then(|| Running {
            from_ms: at,
            until_ms: at + 2.0 * RELEASE_MS,
            song: false,
            clicks_ms: Vec::new(),
            voices: broken,
            frame: 0,
            click: 0,
            voice: 0,
            left_at: Some(0),
            done: false,
        })
    }

    /// Add the next frames to `out`. Returns how many belong to the take.
    fn mix(
        &mut self,
        song: &DecodedAudio,
        volume: Volume,
        out: &mut [f32],
        sample_rate: u32,
        channels: usize,
    ) -> usize {
        if self.done {
            return 0;
        }
        let per_ms = sample_rate as f64 / 1000.0;
        let release = (RELEASE_MS * per_ms).round() as u64;
        let frame_of = |ms: f64| frame_at(ms - self.from_ms, sample_rate);
        let ms_of = |frame: u64| self.from_ms + frame as f64 / per_ms;
        let end = frame_of(self.until_ms);
        let silent = self.left_at.map_or(end, |left| end.min(left + release));
        let first = self.frame;
        let last = silent.min(first + (out.len() / channels) as u64);
        // Ramps of the whole take: before its end and after it was given up.
        let level = |frame: u64| {
            let left = self.left_at.map_or(0, |left| frame - left);
            swell((end - frame) as f64 / release as f64)
                * (1.0 - swell(left as f64 / release as f64))
        };
        let offset = |frame: u64| (frame - first) as usize * channels;

        if self.song && song.sample_rate > 0 && song.channels > 0 {
            // From a whole source frame on, or equal rates would interpolate.
            let start = (self.from_ms / 1000.0 * song.sample_rate as f64).round();
            let step = song.sample_rate as f64 / sample_rate as f64;
            for frame in first..last {
                // Given up while it still rose: it does not rise any further.
                let risen = self.left_at.unwrap_or(frame) as f64 / per_ms;
                let gain = level(frame) * swell(risen / ATTACK_MS);
                let gain = gain as f32 * volume.after((frame - first) as f64 / per_ms);
                add_frame(
                    &song.samples,
                    song.channels,
                    start + frame as f64 * step,
                    gain * SONG_LEVEL,
                    &mut out[offset(frame)..][..channels],
                );
            }
        }

        // More than two channels are a stereo pair and silence.
        let mut add = |frame: u64, sample: f64| {
            let sample = (sample * level(frame)) as f32;
            for out in out[offset(frame)..][..channels].iter_mut().take(2) {
                *out += sample;
            }
        };
        let ring = (CLICK_MS * per_ms) as u64;
        while let Some(start) = self.clicks_ms.get(self.click).map(|ms| frame_of(*ms)) {
            let next = self.clicks_ms.get(self.click + 1).map(|ms| frame_of(*ms));
            // A click may lie further away than frames can be counted.
            let rung = start.saturating_add(ring);
            let over = next.map_or(rung, |next| next.min(rung));
            for frame in first.max(start)..last.min(over) {
                add(frame, click((frame - start) as f64 / per_ms));
            }
            if over > last {
                break;
            }
            self.click += 1;
        }
        let sounding = &self.voices[self.voice..];
        // The first frame at or after a time: tones begin between frames.
        let at = |ms: f64| ((ms - self.from_ms) * per_ms).ceil() as u64;
        let begun = sounding.partition_point(|voice| at(voice.start_ms) < last);
        let sounding = &sounding[..begun];
        if sounding.iter().any(|voice| voice.key.is_some()) {
            // A key that is let go sounds under the next one.
            for frame in first..last {
                let ms = ms_of(frame);
                let sum: f64 = sounding
                    .iter()
                    .filter(|voice| voice.start_ms <= ms && ms < voice.silent_ms())
                    .map(|voice| voice.sample(ms, sample_rate))
                    .sum();
                add(frame, TONE_LEVEL * piano::bounded(sum / TONE_LEVEL));
            }
        } else {
            for voice in sounding {
                let (start, over) = (at(voice.start_ms), at(voice.silent_ms()));
                for frame in first.max(start)..last.min(over) {
                    add(frame, voice.sample(ms_of(frame), sample_rate));
                }
            }
        }
        let over = |voice: &Voice| voice.silent_ms() <= ms_of(last);
        while self.voices.get(self.voice).is_some_and(over) {
            self.voice += 1;
        }

        self.frame = last;
        self.done = last == silent;
        (last - first) as usize
    }

    fn position_ms(&self, sample_rate: u32) -> f64 {
        if self.done {
            self.until_ms
        } else {
            self.from_ms + self.frame as f64 * 1000.0 / sample_rate as f64
        }
    }
}

/// How much sound the device holds, silence included.
///
/// The output stays open, so a take begins behind what the device has already
/// taken. That is little on macOS, but 75 ms on ALSA: as much as a short note.
#[derive(Default)]
struct Queue {
    /// Frames of the first request. ALSA and WASAPI fill their whole buffer at
    /// first and then replace what was played, so a smaller request tells what
    /// is left. CoreAudio always asks for the same: nothing is left.
    buffer: Option<usize>,
    /// When all sound so far will have been played.
    empty_ms: f64,
}

impl Queue {
    /// Give `frames` to the device. Returns how long they wait to be heard.
    fn push(&mut self, frames: usize, sample_rate: u32, now_ms: f64) -> f64 {
        let ms = |frames: usize| frames as f64 * 1000.0 / sample_rate as f64;
        let left = self.buffer.get_or_insert(frames).saturating_sub(frames);
        // Devices that take several blocks at once are known by the time only.
        // It has to decay, see `SongClock`, and says nothing after a while.
        let left_ms = ((self.empty_ms - now_ms) * 0.99).max(ms(left));
        self.empty_ms = now_ms + left_ms + ms(frames);
        left_ms
    }
}

/// Everything that one stream plays. The callback only reads and counts; lists
/// are built and freed by the callers of [`Audition`].
struct Desk {
    song: Arc<DecodedAudio>,
    /// Of the device, once it has asked for samples.
    sample_rate: u32,
    queue: Queue,
    volume: Volume,
    take: Option<Running>,
    /// Replaced and stopped takes in their last milliseconds.
    leaving: Vec<Running>,
    /// Some take has been played.
    heard: bool,
}

impl Desk {
    fn new(song: Arc<DecodedAudio>, volume: f32) -> Self {
        Self {
            song,
            sample_rate: 0,
            queue: Queue::default(),
            volume: Volume {
                now: volume,
                target: volume,
            },
            take: None,
            leaving: Vec::new(),
            heard: false,
        }
    }

    /// Fade out what sounds. What was not heard yet just goes.
    fn leave(&mut self) {
        self.leaving.retain(|old| !old.done);
        let sounding = self.take.take().filter(|old| old.frame > 0 && !old.done);
        if let Some(mut old) = sounding {
            old.left_at = Some(old.frame);
            self.leaving.push(old);
        }
    }

    fn begin(&mut self, take: Running) {
        self.leave();
        if self.leaving.is_empty() {
            // Nothing sounds that a jump could disturb.
            self.volume.now = self.volume.target;
        }
        self.take = Some(take);
    }

    fn change(&mut self, clicks_ms: Vec<f64>, voices: Vec<Voice>) {
        let rate = self.sample_rate;
        let take = self.take.as_mut().filter(|take| !take.done);
        let broken = take.and_then(|take| take.change(clicks_ms, voices, rate));
        self.leaving.retain(|old| !old.done);
        self.leaving.extend(broken);
    }

    /// Fill one block, asked for at `now_ms` of the clock's own time.
    fn render(
        &mut self,
        out: &mut [f32],
        sample_rate: u32,
        channels: usize,
        clock: &SongClock,
        now_ms: f64,
    ) {
        out.fill(0.0);
        self.sample_rate = sample_rate;
        let frames = out.len() / channels;
        let queued_ms = self.queue.push(frames, sample_rate, now_ms);
        for old in &mut self.leaving {
            old.mix(&self.song, self.volume, out, sample_rate, channels);
        }
        let ms = |frames: usize| frames as f64 * 1000.0 / sample_rate as f64;
        if let Some(take) = &mut self.take {
            let played = take.mix(&self.song, self.volume, out, sample_rate, channels);
            if played > 0 {
                self.heard = true;
                let lag_ms = queued_ms + ms(played);
                clock.publish_lagging(take.position_ms(sample_rate), lag_ms, now_ms);
            }
        }
        self.volume.now = self.volume.after(ms(frames));
        // Only a take that fades out under a new one can add up to more than
        // full scale, for a few milliseconds.
        for sample in out {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
}

/// Plays [`Take`]s for the editor; no method waits for the audio device.
///
/// The output stays open between takes, so that a key press is heard with the
/// next block. A take counts as playing while the device is still being opened.
/// Nobody else may move the clock. [`SongClock::position_ms`] stands at the
/// beginning of a take until the device takes its first samples, and
/// [`SongClock::display_ms`] until they are heard: that is behind everything
/// the device still holds.
///
/// Without an output device the clock stays there, and nothing plays or
/// finishes. A later [`Self::play`] looks for a device again.
pub struct Audition {
    output: Output,
    stream: Option<Stream>,
    /// A new stream gets a new desk: the callback of a broken one may still run.
    desk: Arc<Mutex<Desk>>,
    song: Arc<DecodedAudio>,
    clock: Arc<SongClock>,
    opened: Option<Instant>,
    used: Instant,
    resting: bool,
    /// How often [`Self::recover`] may still reopen the output.
    recoveries: u8,
    piano: bool,
}

/// Sample rate and channels to ask the device for. A song that could not be
/// decoded has none; tones still play.
fn output_format(song: &DecodedAudio) -> (u32, usize) {
    if song.sample_rate > 0 && song.channels > 0 {
        (song.sample_rate, song.channels)
    } else {
        (48_000, 2)
    }
}

impl Audition {
    pub fn new(song: Arc<DecodedAudio>, clock: Arc<SongClock>) -> Self {
        Self::with_output(song, clock, Output::system())
    }

    fn with_output(song: Arc<DecodedAudio>, clock: Arc<SongClock>, output: Output) -> Self {
        Self {
            output,
            stream: None,
            desk: Arc::new(Mutex::new(Desk::new(song.clone(), 1.0))),
            song,
            clock,
            opened: None,
            used: Instant::now(),
            resting: false,
            recoveries: MAX_RECOVERIES,
            piano: false,
        }
    }

    /// Whether the tones of the next takes are those of a piano, as soon as its
    /// recordings are decoded. Its notes die away; the usual tone stays until
    /// the end of a note.
    pub fn set_piano(&mut self, piano: bool) {
        self.piano = piano;
        if piano {
            piano::prepare_piano();
        }
    }

    fn desk(&self) -> MutexGuard<'_, Desk> {
        self.desk.lock().expect("audition desk")
    }

    /// Get the output ready before the first take: devices take up to a second
    /// to start. A take that found no device is not made up for.
    pub fn wake(&mut self) {
        self.used = Instant::now();
        if let Some(stream) = self.stream.as_ref().filter(|stream| stream.is_usable()) {
            if std::mem::take(&mut self.resting) {
                stream.resume();
            }
            return;
        }
        let lost = self.stream.as_ref().is_none_or(Stream::is_lost);
        if !lost && self.opened.is_some_and(|t| t.elapsed() < RETRY_AFTER) {
            return;
        }
        let volume = {
            let mut old = self.desk();
            old.take = None;
            old.leaving.clear();
            old.volume.target
        };
        self.desk = Arc::new(Mutex::new(Desk::new(self.song.clone(), volume)));
        let (desk, clock) = (self.desk.clone(), self.clock.clone());
        let (sample_rate, channels) = output_format(&self.song);
        self.stream = Some(self.output.open(Source {
            sample_rate,
            channels,
            render: Box::new(move |out, sample_rate, channels| {
                let mut desk = desk.lock().expect("audition desk");
                desk.render(out, sample_rate, channels, &clock, clock.elapsed_ms());
            }),
        }));
        self.opened = Some(Instant::now());
        self.resting = false;
    }

    /// Play a take from its beginning, instead of the one that is playing. A
    /// take without a finite beginning and end only stops that one.
    pub fn play(&mut self, take: Take) {
        if !take.from_ms.is_finite() || !take.until_ms.is_finite() {
            return self.stop();
        }
        let take = Running::new(take, self.piano);
        self.wake();
        self.recoveries = MAX_RECOVERIES;
        let mut desk = self.desk();
        // Under the lock, or the old take could still move the clock.
        self.clock.set_position_ms(take.from_ms);
        desk.begin(take);
    }

    /// Exchange the clicks and tones of the take that is playing, while it goes
    /// on: the song, the clock and the end stay as they are. A tone that sounds
    /// now sounds on if it is still there, and another one takes its place
    /// without a gap. Between takes this does nothing.
    pub fn change(&mut self, clicks_ms: Vec<f64>, tones: Vec<Tone>) {
        let (clicks_ms, voices) = (in_order(clicks_ms), Voice::melody(tones, self.piano));
        self.desk().change(clicks_ms, voices);
    }

    /// Exchange the song, for example because it is decoded only now. A take
    /// that plays it has to be stopped before; clicks and tones go on.
    pub fn set_song(&mut self, song: Arc<DecodedAudio>) {
        let other = output_format(&song) != output_format(&self.song);
        self.song = song.clone();
        self.desk().song = song;
        // An open output keeps its format, and the song is converted. If nobody
        // hears it, one with the format of the song can take its place.
        if other && self.stream.is_some() && !self.is_playing() {
            self.close();
            self.wake();
        }
    }

    /// Give the output up, after a fade if something was heard.
    fn close(&mut self) {
        self.stop();
        let heard = self.desk().heard;
        if let Some(stream) = self.stream.take().filter(|_| heard) {
            stream.close_after_fade();
        }
    }

    /// Fade out at once. The clock moves no further than the device has taken
    /// the take.
    pub fn stop(&mut self) {
        self.desk().leave();
    }

    /// From [`Self::play`] until the end was heard, the take was stopped or the
    /// output was lost.
    pub fn is_playing(&self) -> bool {
        let usable = self.stream.as_ref().is_some_and(Stream::is_usable);
        usable && self.take_done().is_some() && !self.finished()
    }

    /// The take ran to its end, and the device has played it. False again after
    /// [`Self::stop`] or the next [`Self::play`].
    pub fn finished(&self) -> bool {
        self.finished_at(self.clock.elapsed_ms())
    }

    fn finished_at(&self, now_ms: f64) -> bool {
        // The callback is done long before the loudspeaker is.
        self.take_done() == Some(true) && self.clock.display_at(now_ms) >= self.clock.position_ms()
    }

    /// Whether the callback is done with the current take, if there is one.
    fn take_done(&self) -> Option<bool> {
        self.desk().take.as_ref().map(|take| take.done)
    }

    /// 0 to 1, linear, for the song only. Clicks and tones keep their loudness.
    pub fn set_song_volume(&self, volume: f32) {
        // A volume that is no number would never reach its target.
        if !volume.is_nan() {
            self.desk().volume.target = volume.clamp(0.0, 1.0);
        }
    }

    /// Let the device rest when nothing was played for a while; an open output
    /// keeps the computer awake. Call it regularly, for example once per frame.
    pub fn rest(&mut self) {
        if self.is_playing() {
            self.used = Instant::now();
        } else if let Some(stream) = self.stream.as_ref().filter(|_| !self.resting) {
            if self.used.elapsed() > REST_AFTER {
                stream.pause();
                self.resting = true;
            }
        }
    }

    /// Continue the take on the current default device after the output broke,
    /// for example because headphones were unplugged. A device that keeps
    /// failing is given up until the next take. Returns whether the take goes on.
    pub fn recover(&mut self) -> bool {
        let lost = self.stream.as_ref().is_some_and(Stream::is_lost);
        if !lost || self.recoveries == 0 {
            return false;
        }
        let interrupted = self.desk().take.take_if(|take| !take.done);
        let Some(mut take) = interrupted else {
            return false;
        };
        self.recoveries -= 1;
        self.wake();
        let at = self.clock.position_ms();
        take.begin_at(at);
        // Nobody waits for what the lost device did not play any more.
        self.clock.set_position_ms(at);
        self.desk().begin(take);
        self.is_playing()
    }
}

impl Drop for Audition {
    fn drop(&mut self) {
        self.close();
    }
}

#[cfg(any(test, feature = "bench"))]
impl crate::Bench {
    /// One that plays on this bench.
    pub fn audition(&self, song: Arc<DecodedAudio>, clock: Arc<SongClock>) -> Audition {
        Audition::with_output(song, clock, self.output())
    }
}

#[cfg(any(test, feature = "bench"))]
impl Audition {
    pub fn is_piano(&self) -> bool {
        self.piano
    }

    /// As if nothing had been played for long enough to rest.
    pub fn idle(&mut self) {
        self.used = Instant::now().checked_sub(REST_AFTER * 2).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::bench::Bench;
    use std::time::Duration;

    const RATES: [u32; 3] = [44_100, 48_000, 96_000];

    fn audio(samples: Vec<f32>, channels: usize, sample_rate: u32) -> Arc<DecodedAudio> {
        Arc::new(DecodedAudio {
            samples,
            channels,
            sample_rate,
        })
    }

    /// Ten seconds of the same sample.
    fn constant(level: f32) -> Arc<DecodedAudio> {
        audio(vec![level; 480_000], 1, 48_000)
    }

    /// Nothing but the clock and the sounds of the editor.
    const FULL: Volume = Volume {
        now: 1.0,
        target: 1.0,
    };

    fn no_song() -> Arc<DecodedAudio> {
        Arc::new(DecodedAudio::silent(2, 0))
    }

    fn song(from_ms: f64, until_ms: f64) -> Take {
        Take {
            from_ms,
            until_ms,
            song: true,
            ..Default::default()
        }
    }

    fn melody(from_ms: f64, until_ms: f64, tones: &[(f64, f64, f64)]) -> Take {
        let tone = |&(start_ms, end_ms, midi)| Tone {
            start_ms,
            end_ms,
            midi,
        };
        Take {
            from_ms,
            until_ms,
            tones: tones.iter().map(tone).collect(),
            ..Default::default()
        }
    }

    fn clicks(from_ms: f64, until_ms: f64, clicks_ms: &[f64]) -> Take {
        Take {
            from_ms,
            until_ms,
            clicks_ms: clicks_ms.to_vec(),
            ..Default::default()
        }
    }

    /// An audition whose device is open and asks for samples when told to.
    struct Room {
        audition: Audition,
        clock: Arc<SongClock>,
        bench: Bench,
        stream: usize,
        rate: u32,
        channels: usize,
    }

    impl Room {
        fn new(song: Arc<DecodedAudio>, rate: u32) -> Self {
            let (bench, clock) = (Bench::default(), Arc::new(SongClock::new()));
            let mut audition = Audition::with_output(song, clock.clone(), bench.output());
            audition.wake();
            bench.await_event("open 0");
            Self {
                audition,
                clock,
                bench,
                stream: 0,
                rate,
                channels: 1,
            }
        }

        fn block(&self, frames: usize) -> Vec<f32> {
            let (rate, channels) = (self.rate, self.channels);
            self.bench.render(self.stream, frames, rate, channels)
        }

        fn frames(&self, ms: f64) -> usize {
            (ms * self.rate as f64 / 1000.0).round() as usize
        }

        /// `ms` of sound in blocks of changing size, as some devices ask for it.
        fn hear(&self, ms: f64) -> Vec<f32> {
            let sizes = [512, 64, 1, 1_000, 333];
            let (mut heard, mut left) = (Vec::new(), self.frames(ms));
            for size in sizes.into_iter().cycle() {
                let frames = size.min(left);
                heard.extend(self.block(frames));
                left -= frames;
                if left == 0 {
                    return heard;
                }
            }
            unreachable!()
        }

        fn play(&mut self, take: Take, ms: f64) -> Vec<f32> {
            self.audition.play(take);
            self.hear(ms)
        }

        /// Wait until the device has played what it was given.
        fn await_heard(&self) {
            let deadline = Instant::now() + Duration::from_secs(5);
            while self.clock.display_ms() < self.clock.position_ms() {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(1));
            }
        }
    }

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    /// Largest difference between neighboring samples.
    fn steepest(samples: &[f32]) -> f32 {
        let steps = samples.windows(2).map(|w| (w[1] - w[0]).abs());
        steps.fold(0.0, f32::max)
    }

    /// Strength of one frequency.
    fn strength(samples: &[f32], hz: f64, rate: u32) -> f64 {
        let (mut re, mut im) = (0.0, 0.0);
        for (i, sample) in samples.iter().enumerate() {
            let phase = TAU * hz * i as f64 / rate as f64;
            re += *sample as f64 * phase.cos();
            im += *sample as f64 * phase.sin();
        }
        f64::hypot(re, im)
    }

    #[test]
    fn clicks_sit_on_their_frame_at_every_rate_and_block_size() {
        for rate in RATES {
            let mut room = Room::new(no_song(), rate);
            let times = [350.3, 50.0, 120.0];
            let heard = room.play(clicks(50.0, 500.0, &times), 450.0);
            let per_ms = rate as f64 / 1000.0;
            for ms in [50.0, 120.0, 350.3] {
                let at = ((ms - 50.0) * per_ms).round() as usize;
                // It begins with the zero of its sine, on that very frame.
                assert!(heard[at.saturating_sub(100)..=at].iter().all(|s| *s == 0.0));
                for i in 0..(CLICK_MS * per_ms) as usize {
                    let expected = click(i as f64 / per_ms) as f32;
                    assert_eq!(heard[at + i], expected, "{rate} Hz, {ms} ms, frame {i}");
                }
                assert!(heard[at + room.frames(CLICK_MS)..][..100]
                    .iter()
                    .all(|s| *s == 0.0));
            }
            // The same take in one block.
            room.audition.play(clicks(50.0, 500.0, &times));
            assert!(room.block(heard.len()) == heard, "{rate} Hz");
        }
    }

    #[test]
    fn clicks_close_together_restart_and_those_outside_stay_away() {
        let mut room = Room::new(no_song(), 48_000);
        let take = clicks(100.0, 200.0, &[99.0, 104.0, 104.0, 110.0, 200.0, 250.0]);
        let heard = room.play(take, 200.0);
        assert!(heard[..=4 * 48].iter().all(|s| *s == 0.0));
        assert_eq!(heard[4 * 48 + 5], click(5.0 / 48.0) as f32);
        assert_eq!(heard[10 * 48 + 5], click(5.0 / 48.0) as f32);
        assert!(heard[24 * 48..].iter().all(|s| *s == 0.0));
        assert!(peak(&heard) <= CLICK_LEVEL as f32);
        // The same moment, computed in another way.
        let heard = room.play(clicks(0.1 + 0.2, 100.0, &[0.3]), 20.0);
        assert_eq!(heard[5], click(5.0 / 48.0) as f32);
    }

    #[test]
    fn a_short_note_is_full_after_3_ms_and_ends_on_its_frame() {
        for rate in RATES {
            for block in [64, 1_024, 4_096, 20_000] {
                let mut room = Room::new(constant(0.8), rate);
                room.audition.play(song(1_000.0, 1_100.0));
                let mut heard = Vec::new();
                while heard.len() < 20_000 {
                    heard.extend(room.block(block));
                }
                let (attack, end) = (room.frames(3.0), room.frames(100.0));
                assert_eq!(heard[0], 0.0);
                let full = &heard[attack + 1..=end - room.frames(5.0)];
                assert!(full.iter().all(|s| *s == 0.8 * SONG_LEVEL));
                assert!(heard[end - 1] > 0.0 && heard[end - 1] < 1e-4);
                assert!(heard[end..].iter().all(|s| *s == 0.0));
                assert!(steepest(&heard) < 0.005, "{}", steepest(&heard));
                assert_eq!(room.clock.position_ms(), 1_100.0);
            }
        }
    }

    #[test]
    fn the_song_plays_its_own_place_at_its_own_speed_on_every_device() {
        // The sample tells the time: 0 at the beginning, 1 after ten seconds.
        for (song_rate, song_ch) in [(44_100, 2), (48_000, 1), (22_050, 2)] {
            let frames = song_rate as usize * 10;
            let samples = (0..frames * song_ch)
                .map(|i| (i / song_ch) as f32 / frames as f32)
                .collect();
            let source = audio(samples, song_ch, song_rate);
            for (rate, channels) in [(44_100, 2), (48_000, 1), (96_000, 6)] {
                let mut room = Room::new(source.clone(), rate);
                room.channels = channels;
                let heard = room.play(song(6_000.0, 7_000.0), 1_000.0);
                for (i, frame) in heard.chunks(channels).enumerate() {
                    let ms = i as f64 * 1000.0 / rate as f64;
                    if !(4.0..=994.0).contains(&ms) {
                        continue;
                    }
                    let expected = (6_000.0 + ms) / 10_000.0 * SONG_LEVEL as f64;
                    for (c, sample) in frame.iter().enumerate() {
                        let expected = if c < 2 { expected } else { 0.0 };
                        assert!((*sample as f64 - expected).abs() < 3e-6, "{ms} ms, {c}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_device_with_the_songs_format_gets_its_very_samples() {
        let samples: Vec<f32> = (0..96_000).map(|i| (i as f32 * 0.7).sin()).collect();
        let mut room = Room::new(audio(samples.clone(), 1, 48_000), 48_000);
        // A beginning between two frames must not blur the song.
        let heard = room.play(song(500.007, 600.0), 90.0);
        for i in 200..90 * 48 {
            assert_eq!(heard[i], samples[24_000 + i] * SONG_LEVEL);
        }
    }

    #[test]
    fn the_clock_counts_before_and_after_the_song_and_without_it() {
        for source in [constant(0.8), no_song()] {
            for rate in RATES {
                let mut room = Room::new(source.clone(), rate);
                for from in [-500.0, 9_800.0, 60_000.0] {
                    for with_song in [true, false] {
                        let mut take = melody(from, from + 400.0, &[(from, from + 400.0, 60.0)]);
                        take.song = with_song;
                        room.audition.play(take);
                        assert_eq!(room.clock.position_ms(), from);
                        for block in 1..=3 {
                            room.block(441);
                            let ms = (block * 441) as f64 * 1000.0 / rate as f64;
                            assert!((room.clock.position_ms() - from - ms).abs() < 1e-6);
                        }
                        assert!(room.audition.is_playing() && !room.audition.finished());
                        room.hear(400.0);
                        assert_eq!(room.clock.position_ms(), from + 400.0);
                    }
                }
            }
        }
    }

    #[test]
    fn the_song_begins_at_zero_and_is_silent_after_its_end() {
        for rate in RATES {
            let mut room = Room::new(constant(0.8), rate);
            let heard = room.play(song(-20.0, 30.0), 40.0);
            let zero = room.frames(20.0);
            assert!(heard[..zero].iter().all(|s| *s == 0.0));
            assert_eq!(heard[zero], 0.8 * SONG_LEVEL);
            let heard = room.play(song(9_990.0, 10_050.0), 60.0);
            let end = room.frames(10.0);
            assert_eq!(heard[end - 1], 0.8 * SONG_LEVEL);
            assert!(heard[end..].iter().all(|s| *s == 0.0));
        }
    }

    #[test]
    fn a_new_take_replaces_the_old_one_within_one_block() {
        for rate in RATES {
            let mut room = Room::new(constant(0.8), rate);
            let mut heard = room.play(song(2_000.0, 4_000.0), 100.0);
            room.audition.play(song(3_000.0, 3_500.0)); // Never heard.
            room.audition.play(song(5_000.0, 6_000.0));
            assert_eq!(room.clock.position_ms(), 5_000.0);
            let block = room.block(1_024);
            let expected = 5_000.0 + 1_024_000.0 / rate as f64;
            assert!((room.clock.position_ms() - expected).abs() < 1e-6);
            let gone = room.frames(RELEASE_MS) + 1;
            assert!(block[gone..].iter().all(|s| *s == 0.8 * SONG_LEVEL));
            heard.extend(block);
            assert!(steepest(&heard) < 0.005, "{}", steepest(&heard));
            // The two ramps overlap; a gap between them would be heard.
            let crossing = &heard[room.frames(100.0)..];
            assert!(crossing.iter().all(|s| (0.2..0.7).contains(s)));
            assert_eq!(room.bench.events(), ["open 0"], "no device was touched");
        }
    }

    #[test]
    fn what_fades_out_does_not_dull_the_first_click_of_a_new_take() {
        let mut room = Room::new(constant(0.8), 48_000);
        room.play(song(2_000.0, 4_000.0), 100.0);
        let heard = room.play(clicks(0.0, 100.0, &[0.0]), 10.0);
        let mut left = 0.8 * SONG_LEVEL + 1e-6;
        for (i, sample) in heard.iter().enumerate() {
            let fading = sample - click(i as f64 / 48.0) as f32;
            assert!((-1e-6..=left).contains(&fading), "frame {i}: {fading}");
            left = fading + 1e-6;
        }
        assert!(left < 1e-5);
    }

    #[test]
    fn many_restarts_between_tiny_blocks_neither_click_nor_pile_up() {
        let mut room = Room::new(constant(0.8), 48_000);
        let mut heard = Vec::new();
        for _ in 0..200 {
            heard.extend(room.play(song(1_000.0, 2_000.0), 0.5));
        }
        assert!(steepest(&heard) < 0.006, "{}", steepest(&heard));
        assert!(room.audition.desk().leaving.len() <= 11);
        heard = room.hear(20.0);
        room.audition.stop();
        assert!(room.audition.desk().leaving.len() <= 1);
        assert_eq!(*heard.last().unwrap(), 0.8 * SONG_LEVEL);
    }

    #[test]
    fn a_tone_that_is_cut_short_fades_out() {
        for rate in RATES {
            // A steeper step than the tone's own is a click.
            let whole = melody(0.0, 100.0, &[(0.0, 100.0, 57.0)]);
            let mut room = Room::new(no_song(), rate);
            let own = steepest(&room.play(whole, 100.0));
            // Cut in every phase: at its zeros nothing would be heard anyway.
            for i in 0..8 {
                let cut_ms = 60.0 + i as f64 * 0.6;
                let tones = [(0.0, 5_000.0, 57.0)];
                let mut heard = room.play(melody(0.0, cut_ms, &tones), 80.0);
                assert!(heard[room.frames(cut_ms)..].iter().all(|s| *s == 0.0));
                heard.extend(room.play(melody(0.0, 5_000.0, &tones), cut_ms));
                let stopped = heard.len();
                room.audition.stop();
                heard.extend(room.hear(20.0));
                assert!(peak(&heard[stopped..][..room.frames(1.0)]) > 0.05);
                let silent = stopped + room.frames(RELEASE_MS) + 1;
                assert!(heard[silent..].iter().all(|s| *s == 0.0));
                // Replaced by a take without a sound of its own.
                heard.extend(room.play(melody(0.0, 5_000.0, &tones), cut_ms));
                let replaced = heard.len();
                heard.extend(room.play(melody(0.0, 100.0, &[]), 20.0));
                let silent = replaced + room.frames(RELEASE_MS) + 1;
                assert!(heard[silent..].iter().all(|s| *s == 0.0));
                let step = steepest(&heard);
                assert!(step < 1.1 * own, "{rate} Hz, {cut_ms} ms: {step} of {own}");
            }
        }
    }

    #[test]
    fn a_take_replaced_before_it_was_heard_leaves_nothing_behind() {
        let mut room = Room::new(no_song(), 48_000);
        room.audition.play(clicks(0.0, 100.0, &[0.0]));
        let heard = room.play(clicks(0.0, 100.0, &[0.0]), 10.0);
        for (i, sample) in heard.iter().enumerate() {
            assert_eq!(*sample, click(i as f64 / 48.0) as f32, "frame {i}");
        }
    }

    #[test]
    fn clicks_and_tones_come_from_the_two_front_speakers_only() {
        for channels in [1, 2, 6] {
            let mut room = Room::new(no_song(), 48_000);
            room.channels = channels;
            for take in [
                clicks(0.0, 100.0, &[0.0]),
                melody(0.0, 100.0, &[(0.0, 100.0, 60.0)]),
            ] {
                let heard = room.play(take, 50.0);
                assert!(peak(&heard) > 0.15);
                for frame in heard.chunks(channels) {
                    let (front, others) = frame.split_at(channels.min(2));
                    assert!(front.iter().all(|s| *s == front[0]));
                    assert!(others.iter().all(|s| *s == 0.0));
                }
            }
        }
    }

    #[test]
    fn a_stop_fades_quickly_and_leaves_the_clock_alone() {
        for rate in RATES {
            let mut room = Room::new(constant(0.8), rate);
            let mut heard = room.play(song(1_000.0, 5_000.0), 50.0);
            let stopped = room.clock.position_ms();
            room.audition.stop();
            assert!(!room.audition.is_playing() && !room.audition.finished());
            let rest = room.hear(50.0);
            assert!(rest[room.frames(RELEASE_MS) - 2] > 0.0);
            assert!(rest[room.frames(RELEASE_MS) + 1..]
                .iter()
                .all(|s| *s == 0.0));
            heard.extend(rest);
            assert!(steepest(&heard) < 0.005, "{}", steepest(&heard));
            assert_eq!(room.clock.position_ms(), stopped);
        }
    }

    #[test]
    fn a_take_is_finished_when_its_end_was_heard() {
        let mut room = Room::new(constant(0.8), 48_000);
        assert!(!room.audition.is_playing() && !room.audition.finished());
        room.audition.play(song(0.0, 200.0));
        assert!(room.audition.is_playing());
        // The device takes everything at once and needs 200 ms to play it.
        room.block(48_000);
        assert_eq!(room.clock.position_ms(), 200.0);
        assert!(room.audition.is_playing() && !room.audition.finished());
        room.await_heard();
        assert!(room.audition.finished() && !room.audition.is_playing());
        room.block(480);
        assert_eq!(room.clock.position_ms(), 200.0);
        room.audition.play(song(0.0, 200.0));
        assert!(room.audition.is_playing() && !room.audition.finished());
        room.block(48_000);
        room.await_heard();
        assert!(room.audition.finished());
        room.audition.stop();
        assert!(!room.audition.finished() && !room.audition.is_playing());
    }

    /// A device in its own time: it takes `buffer_ms` at first, and whenever it
    /// has played `period_ms` it takes as much again.
    struct Device {
        room: Room,
        buffer_ms: usize,
        period_ms: usize,
        now_ms: usize,
        /// Frames taken so far.
        taken: usize,
    }

    impl Device {
        fn new(rate: u32, buffer_ms: usize, period_ms: usize) -> Self {
            Self {
                room: Room::new(constant(0.8), rate),
                buffer_ms,
                period_ms,
                now_ms: 0,
                taken: 0,
            }
        }

        /// One millisecond passes.
        fn tick(&mut self) {
            if self.now_ms.is_multiple_of(self.period_ms) {
                let frames = self.room.frames((self.now_ms + self.buffer_ms) as f64) - self.taken;
                let (rate, now_ms) = (self.room.rate, self.now_ms as f64);
                let mut out = vec![0.0; frames];
                let mut desk = self.room.audition.desk();
                desk.render(&mut out, rate, 1, &self.room.clock, now_ms);
                self.taken += frames;
            }
            self.now_ms += 1;
        }

        /// Follow a take from [`Audition::play`] until its end: at every moment
        /// the clock has to show what the loudspeaker plays.
        fn follow(&mut self, take: Take, ticks: usize) {
            let (from, until) = (take.from_ms, take.until_ms);
            self.room.audition.play(take);
            // The next request is the first with the new take.
            let heard_from = (0..)
                .map(|ms| self.now_ms + ms)
                .find(|ms| ms.is_multiple_of(self.period_ms))
                .unwrap();
            let heard_from = match heard_from {
                0 => 0,
                ms => ms + self.buffer_ms - self.period_ms,
            };
            for _ in 0..ticks {
                self.tick();
                let now_ms = self.now_ms as f64;
                let heard = (from + now_ms - heard_from as f64).clamp(from, until);
                let shown = self.room.clock.display_at(now_ms);
                assert!((shown - heard).abs() < 0.1, "{shown} ms instead of {heard}");
                let finished = self.room.audition.finished_at(now_ms);
                if (heard - until).abs() > 0.1 {
                    assert!(!finished, "at {heard} ms");
                } else if heard == until && now_ms > heard_from as f64 + until - from {
                    assert!(finished, "at {now_ms} ms");
                }
            }
        }
    }

    #[test]
    fn the_clock_shows_what_is_heard_behind_a_full_device() {
        for rate in RATES {
            // As ALSA, WASAPI and CoreAudio ask for their samples.
            for (buffer_ms, period_ms) in [(100, 25), (20, 10), (10, 10)] {
                let mut device = Device::new(rate, buffer_ms, period_ms);
                // On a device that was just opened, up to the end.
                device.follow(song(1_000.0, 1_300.0), 450);
                // After a long silence, and longer than any estimate lasts.
                for _ in 0..60_003 {
                    device.tick();
                }
                device.follow(song(1_000.0, 4_000.0), 3_200);
                // In the middle of another take.
                device.follow(song(2_000.0, 4_000.0), 500);
                device.follow(song(500.0, 800.0), 450);
            }
        }
    }

    #[test]
    fn a_rest_of_the_device_does_not_empty_it() {
        let mut device = Device::new(48_000, 100, 25);
        device.follow(song(0.0, 100.0), 300);
        // It holds its 75 ms all the while, and nobody asks for samples.
        device.now_ms += 60_000;
        device.taken += device.room.frames(60_000.0);
        device.follow(song(1_000.0, 1_300.0), 450);
    }

    #[test]
    fn a_device_that_takes_several_blocks_at_once_holds_them_too() {
        let mut queue = Queue::default();
        let mut push = |now_ms| queue.push(480, 48_000, now_ms);
        assert_eq!(push(5.0), 0.0);
        assert!((push(5.0) - 10.0).abs() < 0.2);
        assert!((push(5.0) - 20.0).abs() < 0.5);
        assert!((push(25.0) - 10.0).abs() < 0.5);
        assert_eq!(push(100.0), 0.0);
    }

    #[test]
    fn a_take_ends_when_its_last_frame_was_heard_not_the_whole_block() {
        let mut device = Device::new(48_000, 1_000, 1_000);
        device.follow(song(0.0, 200.0), 300);
    }

    #[test]
    fn the_volume_ramps_and_changes_nothing_but_the_song() {
        let mut take = melody(0.0, 1_000.0, &[(0.0, 1_000.0, 57.0)]);
        take.clicks_ms = vec![0.0, 300.0, 600.0];
        let mut alone = Room::new(constant(0.8), 48_000);
        let sounds = alone.play(take.clone(), 1_000.0);
        take.song = true;
        let mut room = Room::new(constant(0.8), 48_000);
        room.audition.set_song_volume(0.5);
        let mut heard = room.play(take.clone(), 290.0);
        room.audition.set_song_volume(0.0);
        heard.extend(room.hear(300.0));
        room.audition.set_song_volume(7.0);
        heard.extend(room.hear(410.0));
        let song: Vec<f32> = heard.iter().zip(&sounds).map(|(a, b)| a - b).collect();
        let level = |ms: f64| song[room.frames(ms)] / (0.8 * SONG_LEVEL);
        for (ms, volume) in [
            (4.0, 0.5),
            (289.0, 0.5),
            (295.0, 0.25),
            (301.0, 0.0),
            (589.0, 0.0),
            (600.0, 0.5),
            (611.0, 1.0),
            (990.0, 1.0),
        ] {
            assert!((level(ms) - volume).abs() < 1e-4, "{ms} ms: {}", level(ms));
        }
        assert!(steepest(&song) < 0.004, "{}", steepest(&song));
        // A volume set between takes counts from the first sample on.
        room.audition.stop();
        room.hear(10.0);
        room.audition.set_song_volume(0.1);
        take = self::song(0.0, 100.0);
        assert!(peak(&room.play(take, 100.0)) <= 0.1 * 0.8 * SONG_LEVEL);
    }

    #[test]
    fn nothing_clips_at_full_volume() {
        assert_eq!(SONG_LEVEL as f64 + CLICK_LEVEL + TONE_LEVEL, 1.0);
        // A square wave at full scale is louder than any song.
        let square = (0..96_000).map(|i| if i % 200 < 100 { 1.0 } else { -1.0 });
        let square = audio(square.collect(), 1, 48_000);
        for midi in [36.0, 60.0, 84.0, 120.0] {
            let mut room = Room::new(square.clone(), 48_000);
            let mut take = melody(
                0.0,
                1_000.0,
                &[(0.0, 500.0, midi), (500.0, 1e3, midi + 7.0)],
            );
            take.clicks_ms = (0..100).map(|i| i as f64 * 10.0).collect();
            let sounds = peak(&room.play(take.clone(), 1_000.0)) as f64;
            assert!(sounds <= CLICK_LEVEL + TONE_LEVEL && sounds > 0.35);
            take.song = true;
            let heard = room.play(take.clone(), 500.0);
            assert!(peak(&heard) < 1.0, "midi {midi}: {}", peak(&heard));
            // Under a new take the old one still fades.
            assert!(peak(&room.play(take, 500.0)) <= 1.0);
        }
    }

    #[test]
    fn a_tone_has_its_pitch_and_harmonics_and_ends_at_its_end() {
        for rate in RATES {
            let mut room = Room::new(no_song(), rate);
            for (midi, hz) in [(57.0, 220.0), (60.0, 261.63), (69.0, 440.0), (81.0, 880.0)] {
                let heard = room.play(melody(0.0, 900.0, &[(100.0, 600.0, midi)]), 900.0);
                let (start, end) = (room.frames(100.0), room.frames(600.0));
                assert!(heard[..=start].iter().all(|s| *s == 0.0));
                assert!(heard[end..].iter().all(|s| *s == 0.0));
                assert!(peak(&heard[end - room.frames(1.0)..]) > 0.0);
                let full = peak(&heard[start..][..room.frames(20.0)]);
                assert!((0.2..=TONE_LEVEL as f32).contains(&full), "{full}");
                let late = peak(&heard[end - room.frames(30.0)..]);
                assert!(late > 0.6 * full, "{late} of {full}");
                let tone = &heard[start..end];
                let own = strength(tone, hz, rate);
                for semitones in [-1.0, 1.0] {
                    let near = strength(tone, hz * 2f64.powf(semitones / 12.0), rate);
                    assert!(near < 0.1 * own, "midi {midi}: {near} next to {own}");
                }
                let second = strength(tone, 2.0 * hz, rate) / own;
                assert!((second - HARMONICS[1]).abs() < 0.03, "{second}");
                for khz in [9.1, 13.3, 19.7] {
                    let click = strength(tone, khz * 1000.0, rate) / own;
                    assert!(click < 1e-4, "midi {midi}: {click} at {khz} kHz");
                }
            }
        }
    }

    #[test]
    fn a_piano_rings_into_the_next_note_and_never_clips() {
        piano::decode();
        let notes = [
            (0.0, 100.0, 60.0),
            (100.0, 130.0, 60.0),
            (130.0, 160.0, 72.0),
            (160.0, 400.0, 48.0),
            (600.0, 700.0, 90.0),
        ];
        let take = melody(0.0, 1_000.0, &notes);
        let mut running = Running::new(take.clone(), true);
        let mut whole = vec![0.0; 48_000];
        assert_eq!(running.mix(&no_song(), FULL, &mut whole, 48_000, 1), 48_000);
        assert!(peak(&whole) > 0.1 && peak(&whole) <= TONE_LEVEL as f32);
        // Let go, a string is damped and not cut off.
        assert!(peak(&whole[410 * 48..420 * 48]) > 0.01);
        assert_eq!(peak(&whole[520 * 48..600 * 48]), 0.0);
        // The size of the blocks changes nothing.
        let mut running = Running::new(take, true);
        let mut blocks = vec![0.0; 48_000];
        for block in blocks.chunks_mut(441) {
            running.mix(&no_song(), FULL, block, 48_000, 1);
        }
        assert_eq!(whole, blocks);
    }

    #[test]
    fn harmonics_above_the_sample_rate_do_not_come_back_as_wrong_notes() {
        for (midi, rate) in [(127.0, 44_100), (120.0, 44_100), (127.0, 48_000)] {
            let mut room = Room::new(no_song(), rate);
            let heard = room.play(melody(0.0, 500.0, &[(0.0, 500.0, midi)]), 500.0);
            let hz = 440.0 * 2f64.powf((midi - 69.0) / 12.0);
            for harmonic in 2..=HARMONICS.len() {
                let above = harmonic as f64 * hz;
                if above > rate as f64 / 2.0 {
                    let mirrored = (above - rate as f64 * (above / rate as f64).round()).abs();
                    let wrong = strength(&heard, mirrored, rate) / strength(&heard, hz, rate);
                    assert!(wrong < 0.003, "midi {midi}: {wrong} at {mirrored} Hz");
                }
            }
        }
    }

    /// Loudest sample in every window of 5 ms.
    fn loudness(samples: &[f32], rate: u32) -> Vec<f32> {
        samples.chunks(rate as usize / 200).map(peak).collect()
    }

    #[test]
    fn notes_sung_in_one_breath_have_neither_gaps_nor_clicks() {
        for rate in RATES {
            let mut room = Room::new(no_song(), rate);
            // A repeated note, a step, a jump, and overlapping notes. The last
            // number of the third is what beats and milliseconds make of it.
            let tones = [
                (0.0, 150.0, 57.0),
                (150.0, 290.0, 57.0),
                (290.0 + 1e-9, 401.0, 59.0),
                (400.0, 700.0, 71.0),
                (550.0, 800.0, 64.0),
            ];
            let heard = room.play(melody(0.0, 800.0, &tones), 800.0);
            let levels = loudness(&heard, rate);
            for (i, level) in levels[1..levels.len() - 1].iter().enumerate() {
                assert!(*level > 0.1, "{rate} Hz: {level} at {} ms", 5 * i + 5);
            }
            assert!(steepest(&heard) < 0.06 * 44_100.0 / rate as f32);
            // The repeated note begins anew.
            assert!(levels[31] > 1.2 * levels[28], "{levels:?}");
            // One voice: the note that was cut short does not come back.
            let last = &heard[room.frames(560.0)..room.frames(790.0)];
            let hz = |midi: f64| 440.0 * 2f64.powf((midi - 69.0) / 12.0);
            assert!(strength(last, hz(71.0), rate) < 0.05 * strength(last, hz(64.0), rate));
        }
    }

    #[test]
    fn a_repeated_note_never_cancels_itself_at_the_joint() {
        let mut room = Room::new(no_song(), 48_000);
        // One period of this note is 1.14 ms, so these lengths meet it anywhere.
        for i in 0..12 {
            let joint = 100.0 + i as f64 * 0.1;
            let tones = [(0.0, joint, 81.0), (joint, 250.0, 81.0)];
            let heard = room.play(melody(0.0, 250.0, &tones), 250.0);
            let across = &heard[room.frames(joint + 0.9)..room.frames(joint + 2.1)];
            assert!(peak(across) > 0.17, "{joint} ms: {}", peak(across));
        }
    }

    #[test]
    fn a_take_that_begins_inside_a_note_fades_it_in() {
        let mut room = Room::new(no_song(), 48_000);
        let heard = room.play(melody(500.0, 900.0, &[(0.0, 700.0, 57.0)]), 400.0);
        assert_eq!(heard[0], 0.0);
        assert!(peak(&heard[..240]) > 0.15);
        assert!(steepest(&heard) < 0.02);
        assert!(heard[200 * 48..].iter().all(|s| *s == 0.0));
    }

    /// Play for `before_ms`, exchange the clicks and tones, and hear on.
    fn changed(room: &mut Room, take: &Take, before_ms: f64, other: &Take) -> Vec<f32> {
        let mut heard = room.play(take.clone(), before_ms);
        let (clicks_ms, tones) = (other.clicks_ms.clone(), other.tones.clone());
        room.audition.change(clicks_ms, tones);
        let whole_ms = take.until_ms - take.from_ms;
        heard.extend(room.hear(whole_ms - before_ms));
        heard.truncate(room.frames(whole_ms));
        heard
    }

    #[test]
    fn exchanging_clicks_and_tones_for_the_same_ones_changes_no_sample() {
        for rate in RATES {
            let mut room = Room::new(constant(0.5), rate);
            let tones = [
                (20.0, 60.0, 57.0),
                (60.0, 90.0, 57.0),
                (90.0, 120.3, 64.0),
                (130.0, 180.0, 60.0),
            ];
            let mut take = melody(10.0, 200.0, &tones);
            (take.song, take.clicks_ms) = (true, vec![10.0, 60.0, 68.0, 130.0]);
            let whole = room.play(take.clone(), 190.0);
            // Before the first block, in attacks, joints, fades and pauses.
            for before_ms in [
                0.0, 0.02, 11.0, 30.0, 50.1, 51.2, 61.0, 82.0, 113.0, 125.0, 180.0,
            ] {
                let heard = changed(&mut room, &take, before_ms, &take);
                let apart = heard.iter().zip(&whole).map(|(a, b)| (a - b).abs());
                let apart = apart.fold(0.0, f32::max);
                assert!(apart < 1e-6, "{rate} Hz, {before_ms} ms: {apart}");
            }
        }
    }

    #[test]
    fn a_tone_that_gets_another_pitch_goes_over_into_it_without_a_gap() {
        for rate in RATES {
            let mut room = Room::new(no_song(), rate);
            let (low, high) = (57.0, 64.0);
            let take = |midi| melody(0.0, 400.0, &[(0.0, 400.0, midi)]);
            let own = steepest(&room.play(take(high), 400.0));
            for i in 0..8 {
                let before_ms = 100.0 + i as f64 * 0.6;
                let heard = changed(&mut room, &take(low), before_ms, &take(high));
                assert!(steepest(&heard) < 1.5 * own, "{rate} Hz, {before_ms} ms");
                let levels = loudness(&heard, rate);
                assert!(levels[1..79].iter().all(|level| *level > 0.1), "{levels:?}");
                let after = &heard[room.frames(before_ms + RELEASE_MS) + 1..room.frames(390.0)];
                let hz = |midi: f64| 440.0 * 2f64.powf((midi - 69.0) / 12.0);
                let (old, new) = (hz(low), hz(high));
                assert!(strength(after, old, rate) < 0.05 * strength(after, new, rate));
            }
            assert!(room.audition.desk().leaving.len() <= 1);
        }
    }

    #[test]
    fn a_sounding_tone_keeps_its_beginning_and_gets_its_new_end() {
        let mut room = Room::new(no_song(), 48_000);
        let take = |end_ms| melody(0.0, 300.0, &[(0.0, end_ms, 57.0)]);
        for (old, new) in [(200.0, 150.0), (200.0, 260.0), (101.0, 260.0)] {
            let whole = room.play(take(new), 300.0);
            let heard = changed(&mut room, &take(old), 90.0, &take(new));
            for (i, (a, b)) in heard.iter().zip(&whole).enumerate() {
                assert!((a - b).abs() < 1e-6, "{old} to {new}, frame {i}");
            }
        }
        // Cut off or taken away: it fades out where it is.
        for other in [take(40.0), melody(0.0, 300.0, &[])] {
            let whole = room.play(take(200.0), 300.0);
            let heard = changed(&mut room, &take(200.0), 91.1, &other);
            assert!(steepest(&heard) < 1.1 * steepest(&whole));
            assert!(heard[room.frames(91.1 + RELEASE_MS) + 1..]
                .iter()
                .all(|s| *s == 0.0));
        }
        // A tone that is put under the place begins there.
        let heard = changed(&mut room, &melody(0.0, 300.0, &[]), 90.0, &take(200.0));
        assert!(heard[..room.frames(90.0)].iter().all(|s| *s == 0.0));
        assert!(peak(&heard[room.frames(93.0)..room.frames(98.0)]) > 0.15);
        assert!(steepest(&heard) < 0.03);
    }

    #[test]
    fn exchanged_clicks_are_heard_once_each_and_a_begun_one_rings_out() {
        for rate in RATES {
            let mut room = Room::new(no_song(), rate);
            let take = |times: &[f64]| clicks(0.0, 200.0, times);
            // The click at 50 ms rings. The one at 100 moves to 120, one behind
            // the place and one long over come too late.
            let heard = changed(
                &mut room,
                &take(&[10.0, 50.0, 100.0]),
                55.0,
                &take(&[5.0, 45.0, 120.0]),
            );
            assert!(heard == room.play(take(&[10.0, 50.0, 120.0]), 200.0));
            // Whoever comes next ends it, as always.
            let heard = changed(&mut room, &take(&[50.0]), 55.0, &take(&[58.0]));
            assert!(heard == room.play(take(&[50.0, 58.0]), 200.0));
        }
    }

    #[test]
    fn an_exchange_leaves_the_song_the_clock_and_the_end_alone() {
        let mut room = Room::new(constant(0.8), 48_000);
        let whole = room.play(song(100.0, 300.0), 200.0);
        room.await_heard();
        room.audition.play(song(100.0, 300.0));
        let mut heard = Vec::new();
        for _ in 0..40 {
            room.audition.change(vec![1.0, 900.0], Vec::new());
            heard.extend(room.block(240));
            let at = 100.0 + heard.len() as f64 / 48.0;
            assert!((room.clock.position_ms() - at).abs() < 1e-6);
        }
        assert!(heard == whole);
        room.await_heard();
        assert!(room.audition.finished());
        // Whether it ran out or was stopped: nothing begins again.
        for stop in [false, true] {
            if stop {
                room.audition.stop();
            }
            room.audition
                .change(vec![301.0], melody(0.0, 0.0, &[(0.0, 900.0, 60.0)]).tones);
            assert!(!room.audition.is_playing());
            assert!(room.block(4_800).iter().all(|s| *s == 0.0));
        }
        assert_eq!(room.clock.position_ms(), 300.0);
    }

    #[test]
    fn many_exchanges_neither_click_nor_pile_up() {
        let mut room = Room::new(no_song(), 48_000);
        let take = |midi| melody(0.0, 5_000.0, &[(0.0, 5_000.0, midi)]);
        let own = steepest(&room.play(take(69.0), 100.0));
        let mut heard = room.play(take(57.0), 10.0);
        for i in 0..200 {
            let tones = take(57.0 + f64::from(i % 13)).tones;
            room.audition.change(Vec::new(), tones);
            heard.extend(room.hear(0.5));
        }
        // Some of them sound together, and still there is no step.
        let step = steepest(&heard);
        assert!(step < 3.0 * own, "{step} of {own}");
        assert!(room.audition.desk().leaving.len() <= 11);
    }

    #[test]
    fn an_exchange_reaches_a_device_that_took_over() {
        let mut room = Room::new(no_song(), 48_000);
        let take = |midi| melody(0.0, 500.0, &[(0.0, 500.0, midi)]);
        room.play(take(57.0), 100.0);
        room.bench.lose(0);
        assert!(room.audition.recover());
        room.bench.await_event("open 1");
        (room.stream, room.rate) = (1, 96_000);
        room.audition.change(vec![50.0, 110.0], take(69.0).tones);
        let heard = room.hear(400.0);
        let hz = |midi: f64| 440.0 * 2f64.powf((midi - 69.0) / 12.0);
        assert!(strength(&heard, hz(57.0), 96_000) < 0.05 * strength(&heard, hz(69.0), 96_000));
        room.await_heard();
        assert_eq!(room.clock.position_ms(), 500.0);
        assert!(room.audition.finished());
    }

    #[test]
    fn a_song_that_comes_later_gets_an_output_of_its_own_format() {
        let mut room = Room::new(no_song(), 44_100);
        room.audition.set_song_volume(0.5);
        // The tone that sounds goes on, on the output that is there.
        room.play(melody(0.0, 300.0, &[(0.0, 300.0, 57.0)]), 100.0);
        room.audition.set_song(audio(vec![0.8; 44_100], 1, 44_100));
        assert!(room.audition.is_playing());
        assert!(peak(&room.hear(100.0)) > 0.15);
        let heard = room.play(song(0.0, 200.0), 100.0);
        assert_eq!(*heard.last().unwrap(), 0.5 * 0.8 * SONG_LEVEL);
        room.audition.stop();
        room.hear(10.0);
        // Between takes the output is exchanged as well.
        room.audition.set_song(audio(vec![0.6; 96_000], 1, 96_000));
        room.bench.await_event("open 1");
        room.stream = 1;
        let heard = room.play(song(0.0, 200.0), 100.0);
        assert_eq!(*heard.last().unwrap(), 0.5 * 0.6 * SONG_LEVEL);
        // The same format needs no other one, and most songs have the one that
        // is opened without a song.
        let mut other = Room::new(no_song(), 48_000);
        for (room, rate, channels, streams) in
            [(&mut room, 96_000, 1, 2), (&mut other, 48_000, 2, 1)]
        {
            room.audition.stop();
            room.audition
                .set_song(audio(vec![0.6; 96_000], channels, rate));
            room.audition.play(song(0.0, 200.0));
            assert!(peak(&room.hear(100.0)) > 0.1);
            let opened = |event: &String| event.starts_with("open");
            let events = room.bench.events();
            assert_eq!(events.into_iter().filter(opened).count(), streams);
        }
    }

    #[test]
    fn broken_times_and_pitches_do_no_harm() {
        let mut room = Room::new(constant(0.5), 48_000);
        let nan = f64::NAN;
        for (from, until) in [(nan, 1.0), (0.0, nan), (0.0, f64::INFINITY)] {
            room.audition.play(song(0.0, 100.0));
            room.audition.play(song(from, until));
            assert!(!room.audition.is_playing() && !room.audition.finished());
        }
        // A note of no length: over at once, and it counts as played.
        for until in [700.0, 200.0] {
            room.audition.play(song(700.0, until));
            assert!(room.block(480).iter().all(|s| *s == 0.0));
            assert_eq!(room.clock.position_ms(), 700.0);
            assert!(room.audition.finished());
        }
        let tones = [
            (0.0, 100.0, nan),
            (nan, 50.0, 60.0),
            (0.0, f64::INFINITY, 60.0),
            (50.0, 50.0, 60.0),
            (50.0, 20.0, 60.0),
            (0.0, 40.0, -1e300),
            (40.0, 60.0, 1e300),
            (60.0, 100.0, 60.0),
            (60.0, 100.0, 72.0),
        ];
        let mut take = melody(0.0, 100.0, &tones);
        take.clicks_ms = vec![nan, f64::NEG_INFINITY, 10.0, 1e18, f64::INFINITY];
        let heard = room.play(take, 100.0);
        assert!(heard.iter().all(|s| s.is_finite()));
        assert!(peak(&heard[65 * 48..]) > 0.1);
        assert!(peak(&heard) <= 0.5);
        // Even in a take that reaches so far.
        let heard = room.play(clicks(0.0, 1e300, &[10.0, 1e18, 1e299]), 100.0);
        assert_eq!(heard[485], click(5.0 / 48.0) as f32);
        assert!(heard[24 * 48..].iter().all(|s| *s == 0.0));
        // A volume that is no number changes nothing.
        room.audition.set_song_volume(0.5);
        room.play(song(0.0, 1_000.0), 100.0);
        room.audition.set_song_volume(f32::NAN);
        assert!(room.hear(100.0).iter().all(|s| *s == 0.25 * SONG_LEVEL));
    }

    // --- the device ----------------------------------------------------------------

    #[test]
    fn a_slow_device_holds_up_nobody_and_the_clock_waits_for_it() {
        let bench = Bench::default();
        bench.open_takes(Duration::from_millis(200));
        let clock = Arc::new(SongClock::new());
        let mut audition = Audition::with_output(constant(0.5), clock.clone(), bench.output());
        let started = Instant::now();
        audition.play(song(100.0, 200.0));
        audition.play(song(2_000.0, 3_000.0));
        assert!(audition.is_playing());
        assert_eq!(clock.position_ms(), 2_000.0);
        assert!(started.elapsed() < Duration::from_millis(100));
        bench.await_event("open 0");
        assert_eq!(clock.position_ms(), 2_000.0);
        let block = bench.render(0, 480, 48_000, 1);
        assert_eq!((block[0], block[479]), (0.0, 0.5 * SONG_LEVEL));
        assert_eq!(clock.position_ms(), 2_010.0);
        let started = Instant::now();
        audition.stop();
        drop(audition);
        assert!(started.elapsed() < Duration::from_millis(100));
    }

    #[test]
    fn without_a_device_the_clock_stands_and_a_later_take_tries_again() {
        let bench = Bench::default();
        bench.refuse(true);
        let clock = Arc::new(SongClock::new());
        let mut audition = Audition::with_output(constant(0.5), clock.clone(), bench.output());
        audition.play(song(1_000.0, 1_100.0));
        let deadline = Instant::now() + Duration::from_secs(5);
        while audition.is_playing() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(!audition.finished() && !audition.recover());
        bench.refuse(false);
        // Not with every key press.
        audition.play(song(2_000.0, 2_100.0));
        std::thread::sleep(Duration::from_millis(20));
        assert!(!audition.is_playing() && bench.events().is_empty());
        assert_eq!(clock.position_ms(), 2_000.0);
        audition.opened = Instant::now().checked_sub(RETRY_AFTER * 2);
        // Waking up does not make up for what nobody heard.
        audition.wake();
        bench.await_event("open 0");
        assert!(!audition.is_playing());
        assert!(bench.render(0, 480, 48_000, 1).iter().all(|s| *s == 0.0));
        assert_eq!(clock.position_ms(), 2_000.0);
        audition.play(song(3_000.0, 3_100.0));
        assert!(audition.is_playing());
        assert!(peak(&bench.render(0, 480, 48_000, 1)) > 0.2);
        assert_eq!(clock.position_ms(), 3_010.0);
    }

    #[test]
    fn a_lost_device_is_replaced_and_the_take_goes_on_at_its_place() {
        let mut room = Room::new(constant(0.8), 48_000);
        room.audition.set_song_volume(0.5);
        let mut take = melody(0.0, 1_000.0, &[(0.0, 400.0, 57.0), (400.0, 1_000.0, 64.0)]);
        (take.song, take.clicks_ms) = (true, vec![0.0, 500.0]);
        room.play(take, 100.0);
        assert!(!room.audition.recover());
        assert_eq!(RATES.len(), MAX_RECOVERIES as usize);
        for (lost, rate) in RATES.into_iter().enumerate() {
            room.bench.lose(lost);
            assert!(!room.audition.is_playing());
            assert!(room.audition.recover() && room.audition.is_playing());
            room.bench.await_event(&format!("open {}", lost + 1));
            room.stream += 1;
            // Another device may have another rate.
            room.rate = rate;
            let at = 100.0 * (lost + 1) as f64;
            assert!((room.clock.position_ms() - at).abs() < 1e-6);
            assert_eq!(room.clock.display_ms(), room.clock.position_ms());
            let heard = room.hear(100.0);
            assert_eq!(heard[0], 0.0);
            assert!(steepest(&heard) < 0.03, "{}", steepest(&heard));
            let mean = heard.iter().sum::<f32>() / heard.len() as f32;
            assert!((mean - 0.5 * 0.8 * SONG_LEVEL).abs() < 0.01, "{mean}");
        }
        // The click at 500 ms is still to come, the one at 0 is not repeated.
        room.hear(100.0);
        let heard = room.hear(20.0);
        assert!(steepest(&heard) > 0.02);
        room.bench.lose(room.stream);
        assert!(!room.audition.recover() && !room.audition.is_playing());
        assert!(!room.audition.finished());
        // A key press may look for a device again, at once.
        room.audition.play(song(0.0, 100.0));
        room.bench.await_event("open 4");
        assert!(room.audition.is_playing());
        assert_eq!(room.audition.recoveries, MAX_RECOVERIES);
    }

    #[test]
    fn a_take_that_was_played_does_not_begin_again_on_another_device() {
        let mut room = Room::new(constant(0.8), 48_000);
        room.play(song(0.0, 50.0), 100.0);
        room.bench.lose(0);
        assert!(!room.audition.recover() && !room.audition.is_playing());
        assert_eq!(room.audition.recoveries, MAX_RECOVERIES, "nothing to open");
        room.audition.play(song(0.0, 50.0));
        room.bench.await_event("open 1");
        room.stream = 1;
        room.hear(20.0);
        room.audition.stop();
        room.bench.lose(1);
        assert!(!room.audition.recover());
    }

    #[test]
    fn a_broken_stream_that_still_runs_moves_nothing() {
        /// Keeps the callback of a stream after the stream is gone.
        struct Zombie(Arc<Mutex<Vec<Source>>>);
        impl crate::output::Host for Zombie {
            type Stream = ();
            fn open(&mut self, source: Source, lost: impl Fn() + Send) -> Result<(), String> {
                let mut sources = self.0.lock().unwrap();
                sources.push(source);
                if sources.len() == 1 {
                    lost();
                }
                Ok(())
            }
            fn set_running(&mut self, _: &(), _: bool) -> Result<(), String> {
                Ok(())
            }
        }
        let sources = Arc::new(Mutex::new(Vec::new()));
        let output = Output::spawn(Zombie(sources.clone()));
        let clock = Arc::new(SongClock::new());
        let mut audition = Audition::with_output(constant(0.5), clock.clone(), output);
        audition.play(song(1_000.0, 2_000.0));
        let deadline = Instant::now() + Duration::from_secs(5);
        let mut recovered = false;
        while sources.lock().unwrap().len() < 2 {
            assert!(Instant::now() < deadline);
            recovered |= audition.recover();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(recovered && audition.is_playing());
        let render = |index: usize| {
            let mut out = vec![f32::NAN; 480];
            (sources.lock().unwrap()[index].render)(&mut out, 48_000, 1);
            peak(&out)
        };
        assert_eq!(render(0), 0.0);
        assert_eq!(clock.position_ms(), 1_000.0);
        assert!(render(1) > 0.2);
        assert_eq!(clock.position_ms(), 1_010.0);
    }

    #[test]
    fn the_device_rests_only_when_nothing_was_played_for_a_while() {
        let mut room = Room::new(constant(0.5), 48_000);
        room.play(song(0.0, 1_000.0), 100.0);
        room.audition.idle();
        room.audition.rest(); // A long take is no rest.
        room.audition.stop();
        room.audition.rest();
        assert!(!room.audition.resting);
        room.audition.idle();
        room.audition.rest();
        room.audition.rest();
        room.bench.await_event("pause 0");
        room.audition.play(song(0.0, 100.0));
        room.bench.await_event("resume 0");
        assert!(room.audition.is_playing());
        assert_eq!(room.bench.events(), ["open 0", "pause 0", "resume 0"]);
    }

    #[test]
    fn a_dropped_audition_still_fades_to_silence() {
        let mut room = Room::new(constant(0.8), 48_000);
        let mut heard = room.play(song(0.0, 5_000.0), 50.0);
        let left = Instant::now();
        drop(room.audition);
        assert!(left.elapsed() < Duration::from_millis(100));
        for _ in 0..4 {
            heard.extend(room.bench.render(0, 512, 48_000, 1));
        }
        assert!(steepest(&heard) < 0.005, "{}", steepest(&heard));
        assert!(heard[heard.len() - 512..].iter().all(|s| *s == 0.0));
        assert_eq!(room.clock.position_ms(), 50.0);
        room.bench.await_event("close 0");
        assert!(left.elapsed() >= Duration::from_millis(300));

        // So does a tone.
        let mut room = Room::new(no_song(), 48_000);
        let tone = melody(0.0, 5_000.0, &[(0.0, 5_000.0, 57.0)]);
        let mut heard = room.play(tone, 51.0);
        let own = steepest(&heard);
        drop(room.audition);
        heard.extend(room.bench.render(0, 512, 48_000, 1));
        assert!(steepest(&heard) < 1.1 * own, "{}", steepest(&heard));
        assert!(heard[heard.len() - 200..].iter().all(|s| *s == 0.0));

        // An output that nobody heard closes at once.
        let room = Room::new(constant(0.8), 48_000);
        let left = Instant::now();
        drop(room.audition);
        room.bench.await_event("close 0");
        assert!(left.elapsed() < Duration::from_millis(300));
    }
}
