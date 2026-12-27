//! Short sounds for menus, countdown and results.
//!
//! All but the applause are synthesized, so there are no files to load or
//! license. They have an output of their own and never touch the song or its clock.

use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use crate::output::{Output, Source, Stream};

const SAMPLE_RATE: u32 = 48_000;
/// Voices that may sound together. Each peaks below a sixth of full scale, so
/// even all of them at once cannot clip.
const VOICES: usize = 6;
/// The applause peaks at the level of two others and a little.
const APPLAUSE_VOICES: usize = 2;
/// Running along a list ticks at most this often.
const MOVE_EVERY: Duration = Duration::from_millis(60);
/// A sound whose device woke up too late belongs to nothing on the screen.
const STALE: Duration = Duration::from_millis(250);
/// An open output keeps the computer awake, so it rests without sounds.
pub(crate) const REST_AFTER: Duration = Duration::from_secs(30);
/// Without an output device, not every key press looks for one again.
pub(crate) const RETRY_AFTER: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// The focus moved, or a value changed.
    Move,
    /// Something was chosen.
    Select,
    /// Back to where one came from.
    Back,
    /// 3, 2, 1.
    Tick,
    /// The song begins.
    Go,
    /// The score is counting up.
    Count,
    /// The star with this index, each a whole tone higher.
    Star(u8),
    /// A new record.
    Record,
}

const STARS: usize = 5;

/// How long the applause fades when it has to end early.
pub(crate) const HUSH_MS: f32 = 250.0;

/// Ramp from 0 to 1 without corners, for `x` from 0 to 1. Corners click.
pub(crate) fn swell(x: f64) -> f64 {
    if x >= 1.0 {
        return 1.0;
    }
    0.5 - 0.5 * (std::f64::consts::PI * x.max(0.0)).cos()
}

struct Note {
    hz: f64,
    start_ms: f64,
    length_ms: f64,
}

impl Sound {
    /// Loudest sample at full volume, in dB below full scale.
    fn level_db(self) -> f64 {
        match self {
            Self::Move => -26.0,
            Self::Count => -27.0,
            Self::Select => -20.0,
            Self::Back => -21.0,
            Self::Tick | Self::Star(_) => -18.0,
            Self::Go | Self::Record => -16.0,
        }
    }

    fn notes(self) -> Vec<Note> {
        let note = |hz, start_ms, length_ms| Note {
            hz,
            start_ms,
            length_ms,
        };
        match self {
            Self::Move => vec![note(1_200.0, 0.0, 18.0)],
            Self::Count => vec![note(1_568.0, 0.0, 14.0)],
            // A fifth up, and the same down again.
            Self::Select => vec![note(660.0, 0.0, 50.0), note(990.0, 32.0, 58.0)],
            Self::Back => vec![note(990.0, 0.0, 50.0), note(660.0, 32.0, 58.0)],
            Self::Tick => vec![note(880.0, 0.0, 120.0)],
            Self::Go => vec![note(1_318.5, 0.0, 240.0)],
            Self::Star(index) => {
                let step = (index as usize).min(STARS - 1) as f64;
                vec![note(784.0 * 2f64.powf(step / 6.0), 0.0, 180.0)]
            }
            Self::Record => vec![
                note(523.25, 0.0, 260.0),
                note(659.26, 110.0, 260.0),
                note(783.99, 220.0, 260.0),
                note(1_046.5, 330.0, 370.0),
            ],
        }
    }

    fn synthesize(self) -> Vec<f32> {
        let notes = self.notes();
        let ms = SAMPLE_RATE as f64 / 1000.0;
        let end = |n: &Note| ((n.start_ms + n.length_ms) * ms) as usize;
        let mut samples = vec![0.0; notes.iter().map(end).max().unwrap_or(0)];
        for note in &notes {
            let length = note.length_ms * ms;
            // Long tones ring like a bell, very short ones only swell and fade.
            let attack = (3.0 * ms).max(length.min(20.0 * ms) / 2.0);
            let release = (length - attack).min(30.0 * ms);
            for (i, sample) in samples[(note.start_ms * ms) as usize..end(note)]
                .iter_mut()
                .enumerate()
            {
                let t = i as f64;
                let phase = std::f64::consts::TAU * note.hz * t / SAMPLE_RATE as f64;
                let tone = phase.sin() + 0.2 * (2.0 * phase).sin() + 0.05 * (3.0 * phase).sin();
                let ring = (-3.0 * (t - attack).max(0.0) / length).exp();
                *sample += tone * ring * swell(t / attack) * swell((length - 1.0 - t) / release);
            }
        }
        let peak = samples.iter().fold(0.0f64, |peak, s| peak.max(s.abs()));
        let gain = 10f64.powf(self.level_db() / 20.0) / peak;
        samples.into_iter().map(|s| (s * gain) as f32).collect()
    }

    fn samples(self) -> &'static [f32] {
        const PLAIN: [Sound; 7] = [
            Sound::Move,
            Sound::Select,
            Sound::Back,
            Sound::Tick,
            Sound::Go,
            Sound::Count,
            Sound::Record,
        ];
        static BANK: OnceLock<Vec<Vec<f32>>> = OnceLock::new();
        let bank = BANK.get_or_init(|| {
            let stars = (0..STARS as u8).map(Sound::Star);
            PLAIN
                .into_iter()
                .chain(stars)
                .map(Self::synthesize)
                .collect()
        });
        let index = match self {
            Self::Star(index) => PLAIN.len() + (index as usize).min(STARS - 1),
            _ => PLAIN.iter().position(|s| *s == self).expect("plain sound"),
        };
        &bank[index]
    }
}

struct Voice {
    samples: &'static [f32],
    /// 1, or 2 for left and right in turn.
    sides: usize,
    /// Next position in `samples`; the device may use another sample rate.
    position: f64,
    gain: f32,
    /// What is left of the gain, from 1 to 0, while the sound is taken away.
    leaving: Option<f32>,
    /// When it was asked for, until it is first heard.
    waiting_since: Option<Instant>,
}

#[derive(Default)]
struct Mixer {
    voices: Vec<Voice>,
}

impl Mixer {
    fn render(&mut self, out: &mut [f32], sample_rate: u32, channels: usize) {
        out.fill(0.0);
        let step = SAMPLE_RATE as f64 / sample_rate as f64;
        self.voices.retain_mut(|voice| {
            if voice
                .waiting_since
                .take()
                .is_some_and(|t| t.elapsed() > STALE)
            {
                return false;
            }
            for frame in out.chunks_exact_mut(channels) {
                let index = voice.position as usize;
                let sides = voice.sides;
                if index * sides >= voice.samples.len() {
                    return false;
                }
                let mut gain = voice.gain;
                if let Some(left) = &mut voice.leaving {
                    *left -= 1000.0 / (HUSH_MS * sample_rate as f32);
                    if *left <= 0.0 {
                        return false;
                    }
                    gain *= *left;
                }
                let between = (voice.position - index as f64) as f32;
                let value = |side: usize| {
                    let at = |index: usize| voice.samples.get(index * sides + side).copied();
                    let (sample, next) = (at(index).unwrap_or(0.0), at(index + 1).unwrap_or(0.0));
                    (sample + (next - sample) * between) * gain
                };
                // More than two channels are a stereo pair and silence.
                match frame {
                    [only] if sides == 2 => *only += (value(0) + value(1)) / 2.0,
                    _ => {
                        for (side, out) in frame.iter_mut().take(2).enumerate() {
                            *out += value(side % sides);
                        }
                    }
                }
                voice.position += step;
            }
            true
        });
    }
}

/// Plays [`Sound`]s; nothing in here waits for the audio device.
pub struct Effects {
    output: Option<Output>,
    stream: Option<Stream>,
    opened: Option<Instant>,
    resting: bool,
    mixer: Arc<Mutex<Mixer>>,
    volume: f32,
    applause: f32,
    last_sound: Option<Instant>,
    last_move: Option<Instant>,
}

impl Default for Effects {
    fn default() -> Self {
        Self {
            output: None,
            stream: None,
            opened: None,
            resting: false,
            mixer: Default::default(),
            volume: 1.0,
            applause: 1.0,
            last_sound: None,
            last_move: None,
        }
    }
}

impl Effects {
    /// 0 to 1 for the short sounds and for the applause. With both at 0 there is
    /// not even an output.
    pub fn set_volumes(&mut self, sounds: f32, applause: f32) {
        self.volume = sounds.clamp(0.0, 1.0);
        self.applause = applause.clamp(0.0, 1.0);
        if self.silent() {
            self.stream = None;
        }
        // Nothing goes on when it is turned up again.
        let mut mixer = self.mixer.lock().expect("effects");
        mixer.voices.retain(|voice| match voice.sides {
            2 => self.applause > 0.0,
            _ => self.volume > 0.0,
        });
    }

    fn silent(&self) -> bool {
        self.volume == 0.0 && self.applause == 0.0
    }

    /// Get the output ready before the first sound: devices take up to a second
    /// to start.
    pub fn wake(&mut self) {
        if self.silent() {
            return;
        }
        self.last_sound = Some(Instant::now());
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
        let mixer = self.mixer.clone();
        let output = self.output.get_or_insert_with(Output::system);
        self.stream = Some(output.open(Source {
            sample_rate: SAMPLE_RATE,
            channels: 2,
            render: Box::new(move |out, sample_rate, channels| {
                let mut mixer = mixer.lock().expect("effects");
                mixer.render(out, sample_rate, channels);
            }),
        }));
        self.opened = Some(Instant::now());
        self.resting = false;
    }

    /// Let the device rest when there was no sound for a while. Call it
    /// regularly, for example once per frame.
    pub fn rest(&mut self) {
        if let Some(stream) = self.stream.as_ref().filter(|_| !self.resting) {
            if self.last_sound.is_some_and(|t| t.elapsed() > REST_AFTER) {
                stream.pause();
                self.resting = true;
            }
        }
    }

    pub fn play(&mut self, sound: Sound) {
        let now = Instant::now();
        if self.volume == 0.0 {
            return;
        }
        if sound == Sound::Move {
            if self.last_move.is_some_and(|t| now - t < MOVE_EVERY) {
                return;
            }
            self.last_move = Some(now);
        }
        self.start(sound.samples(), 1, self.volume);
    }

    /// People clap for a few seconds. Whoever may not wait has called
    /// [`crate::prepare_applause`] on another thread before.
    pub fn applaud(&mut self) {
        if self.applause > 0.0 {
            self.start(crate::applause::samples(), 2, self.applause);
        }
    }

    /// The applause fades away quickly, if there is one. Other sounds go on.
    pub fn hush(&mut self) {
        let mut mixer = self.mixer.lock().expect("effects");
        for voice in mixer.voices.iter_mut().filter(|voice| voice.sides == 2) {
            voice.leaving.get_or_insert(1.0);
        }
    }

    fn start(&mut self, samples: &'static [f32], sides: usize, gain: f32) {
        self.wake();
        let now = Instant::now();
        let mut mixer = self.mixer.lock().expect("effects");
        // Without a device nobody would ever play what waits.
        mixer
            .voices
            .retain(|v| v.waiting_since.is_none_or(|t| now - t <= STALE));
        let weight = |sides: usize| if sides == 2 { APPLAUSE_VOICES } else { 1 };
        let taken: usize = mixer.voices.iter().map(|v| weight(v.sides)).sum();
        if taken + weight(sides) <= VOICES {
            mixer.voices.push(Voice {
                samples,
                sides,
                position: 0.0,
                gain,
                leaving: None,
                waiting_since: Some(now),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::bench::Bench;

    const ALL: [Sound; 12] = [
        Sound::Move,
        Sound::Select,
        Sound::Back,
        Sound::Tick,
        Sound::Go,
        Sound::Count,
        Sound::Star(0),
        Sound::Star(1),
        Sound::Star(2),
        Sound::Star(3),
        Sound::Star(4),
        Sound::Record,
    ];

    fn peak(samples: &[f32]) -> f32 {
        samples.iter().fold(0.0, |peak, s| peak.max(s.abs()))
    }

    /// Strength of one frequency.
    fn strength(samples: &[f32], hz: f64) -> f64 {
        let angle = std::f64::consts::TAU * hz / SAMPLE_RATE as f64;
        let (re, im) = samples
            .iter()
            .enumerate()
            .map(|(i, s)| (angle * i as f64, *s as f64))
            .fold((0.0, 0.0), |(re, im), (phase, s)| {
                (re + s * phase.cos(), im + s * phase.sin())
            });
        f64::hypot(re, im)
    }

    /// Loudest high frequency next to the tone itself. A click is a jump, and a
    /// jump contains all of them.
    fn click_db(samples: &[f32], sound: Sound) -> f64 {
        let tone = strength(samples, sound.notes()[0].hz);
        (9..24)
            .map(|khz| 20.0 * (strength(samples, khz as f64 * 1000.0) / tone).log10())
            .fold(f64::NEG_INFINITY, f64::max)
    }

    fn effects(bench: &Bench) -> Effects {
        Effects {
            output: Some(bench.output()),
            ..Default::default()
        }
    }

    #[test]
    fn sounds_are_short_quiet_and_free_of_clicks() {
        for sound in ALL {
            let samples = sound.samples();
            let length_ms = samples.len() as f64 / 48.0;
            let expected_ms = match sound {
                Sound::Move => 18.0,
                Sound::Count => 14.0,
                Sound::Select | Sound::Back => 90.0,
                Sound::Tick => 120.0,
                Sound::Star(_) => 180.0,
                Sound::Go => 240.0,
                Sound::Record => 700.0,
            };
            assert!(
                (length_ms - expected_ms).abs() < 0.1,
                "{sound:?} {length_ms}"
            );
            let level = 20.0 * (peak(samples) as f64).log10();
            assert!((level - sound.level_db()).abs() < 0.01, "{sound:?} {level}");
            assert!((-30.0..=-16.0).contains(&level), "{sound:?} {level}");
            // It begins and ends in silence.
            let edge = peak(samples) * 0.002;
            assert!(samples[0].abs() <= edge && samples.last().unwrap().abs() <= edge);
            assert!(click_db(samples, sound) < -90.0, "{sound:?}");
        }
        // The measure itself: a tone that is cut off does click.
        assert!(click_db(&Sound::Go.samples()[..4_800], Sound::Go) > -80.0);
    }

    #[test]
    fn stars_rise_and_select_and_back_mirror_each_other() {
        let hz = |sound: Sound| sound.notes()[0].hz;
        for star in 1..5 {
            let step = hz(Sound::Star(star)) / hz(Sound::Star(star - 1));
            assert!((step - 2f64.powf(2.0 / 12.0)).abs() < 1e-9);
        }
        assert_eq!(hz(Sound::Star(200)), hz(Sound::Star(4)));
        assert_eq!(Sound::Star(200).samples(), Sound::Star(4).samples());
        assert!(hz(Sound::Go) > hz(Sound::Tick));
        assert_eq!(hz(Sound::Select) * 1.5, hz(Sound::Back));
    }

    #[test]
    fn the_loudest_moment_cannot_clip() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        for _ in 0..20 {
            effects.play(Sound::Go);
        }
        bench.await_event("open 0");
        let heard = bench.render(0, 48_000, 48_000, 2);
        let one = peak(Sound::Go.samples());
        assert!(
            (peak(&heard) - 6.0 * one).abs() < 1e-3,
            "six voices at most"
        );
        assert!(peak(&heard) < 1.0);
    }

    #[test]
    fn the_applause_is_wide_and_leaves_room_for_the_results() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        effects.applaud();
        for _ in 0..20 {
            effects.play(Sound::Go);
        }
        effects.applaud();
        assert_eq!(effects.mixer.lock().unwrap().voices.len(), 5);
        bench.await_event("open 0");
        let heard = bench.render(0, 4 * 48_000, 48_000, 2);
        assert!(peak(&heard) < 1.0, "{}", peak(&heard));
        assert!(heard.chunks(2).any(|frame| frame[0] != frame[1]));
        assert!(effects.mixer.lock().unwrap().voices.is_empty());
        // Alone it is exactly what was made, and one loudspeaker gets both sides.
        effects.applaud();
        let own = crate::applause::samples();
        assert_eq!(&bench.render(0, 1_000, 48_000, 2)[..], &own[..2_000]);
        let mono = bench.render(0, 1_000, 48_000, 1);
        assert_eq!(mono[0], (own[2_000] + own[2_001]) / 2.0);
        // It can be taken away early, without a click and without the others.
        effects.play(Sound::Record);
        effects.hush();
        let away = bench.render(0, 12_100, 48_000, 2);
        assert_eq!(effects.mixer.lock().unwrap().voices.len(), 1);
        let steps = away.chunks(2).zip(away.chunks(2).skip(1));
        let step = steps.fold(0.0f32, |step, (a, b)| step.max((a[0] - b[0]).abs()));
        assert!(step < 0.2, "{step}");
        // Turned off, it does not come back with the volume.
        effects.set_volumes(0.0, 0.0);
        effects.set_volumes(1.0, 1.0);
        assert!(effects.mixer.lock().unwrap().voices.is_empty());
        effects.set_volumes(0.0, 0.0);
        effects.applaud();
        assert!(effects.mixer.lock().unwrap().voices.is_empty());
    }

    #[test]
    fn applause_and_short_sounds_have_their_own_volume() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        let voices = |effects: &Effects| {
            let mixer = effects.mixer.lock().unwrap();
            let voices = mixer.voices.iter().map(|v| (v.sides, v.gain));
            voices.collect::<Vec<_>>()
        };
        effects.set_volumes(0.0, 0.4);
        effects.play(Sound::Go);
        effects.applaud();
        assert_eq!(voices(&effects), [(2, 0.4)]);
        // Turning off one of them leaves the other alone.
        effects.set_volumes(0.6, 0.4);
        effects.play(Sound::Go);
        effects.set_volumes(0.6, 0.0);
        effects.applaud();
        assert_eq!(voices(&effects), [(1, 0.6)]);
    }

    #[test]
    fn every_device_format_plays_the_same_sound() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        effects.set_volumes(0.5, 0.5);
        effects.wake();
        bench.await_event("open 0");
        for (rate, channels) in [
            (48_000, 2),
            (44_100, 2),
            (96_000, 2),
            (48_000, 1),
            (48_000, 6),
        ] {
            effects.play(Sound::Tick);
            let mut heard = Vec::new();
            // Real devices ask for small blocks.
            for _ in 0..60 {
                heard.extend(bench.render(0, 256, rate, channels));
            }
            let frames: Vec<&[f32]> = heard.chunks(channels).collect();
            let expected = 0.5 * peak(Sound::Tick.samples());
            assert!((peak(&heard) - expected).abs() < 0.01 * expected);
            let last = frames.iter().rposition(|f| f[0] != 0.0).unwrap();
            assert!((last as f64 / rate as f64 - 0.12).abs() < 0.001);
            assert!(frames
                .iter()
                .all(|f| f[1..].iter().take(1).all(|s| *s == f[0])));
            assert!(frames.iter().all(|f| f.iter().skip(2).all(|s| *s == 0.0)));
        }
    }

    #[test]
    fn running_along_a_list_ticks_only_now_and_then() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        effects.play(Sound::Move);
        effects.play(Sound::Move);
        assert_eq!(effects.mixer.lock().unwrap().voices.len(), 1);
        effects.last_move = Instant::now().checked_sub(MOVE_EVERY);
        effects.play(Sound::Move);
        effects.play(Sound::Select);
        assert_eq!(effects.mixer.lock().unwrap().voices.len(), 3);
    }

    #[test]
    fn a_sound_that_waited_too_long_is_not_played_late() {
        let bench = Bench::default();
        bench.open_takes(STALE * 2);
        let mut effects = effects(&bench);
        effects.play(Sound::Select);
        bench.await_event("open 0");
        effects.play(Sound::Tick);
        let heard = bench.render(0, 48_000, 48_000, 2);
        assert_eq!(peak(&heard), peak(Sound::Tick.samples()));
    }

    #[test]
    fn the_device_is_open_only_while_sounds_are_wanted() {
        let bench = Bench::default();
        let mut effects = effects(&bench);
        effects.set_volumes(0.0, 0.0);
        effects.wake();
        effects.play(Sound::Go);
        effects.set_volumes(0.6, 0.6);
        effects.play(Sound::Go);
        bench.await_event("open 0");
        effects.rest();
        // Half a minute later.
        effects.last_sound = Instant::now().checked_sub(REST_AFTER * 2);
        effects.rest();
        effects.rest();
        bench.await_event("pause 0");
        effects.play(Sound::Go);
        bench.await_event("resume 0");
        bench.lose(0);
        effects.play(Sound::Go);
        bench.await_event("open 1");
        effects.set_volumes(0.0, 0.0);
        bench.await_event("close 1");
        let mut events = bench.events();
        events.sort();
        let expected = [
            "close 0", "close 1", "open 0", "open 1", "pause 0", "resume 0",
        ];
        assert_eq!(events, expected);
    }

    #[test]
    fn a_missing_device_is_not_searched_with_every_key_press() {
        let bench = Bench::default();
        bench.refuse(true);
        let mut effects = effects(&bench);
        effects.play(Sound::Go);
        let deadline = Instant::now() + Duration::from_secs(5);
        while effects.stream.as_ref().unwrap().is_usable() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        bench.refuse(false);
        effects.play(Sound::Go);
        std::thread::sleep(Duration::from_millis(20));
        assert!(bench.events().is_empty());
        effects.opened = Instant::now().checked_sub(RETRY_AFTER * 2);
        effects.play(Sound::Go);
        bench.await_event("open 0");
    }
}
