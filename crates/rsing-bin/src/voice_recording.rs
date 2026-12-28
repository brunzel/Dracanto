//! The voices of a round as WAV files, one per singer, and listening to them
//! with the song on the results page. Files are written, read and mixed by
//! workers. A round that is left or started again keeps nothing.

use super::microphones::SAMPLE_RATE;
use rsing_audio::{resample::resample_into, AudioPlayer, DecodedAudio, SongClock, WavWriter};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Blocks that may wait for a slow disk. What does not fit becomes silence.
const MOST_WAITING: usize = 512;
/// A file follows the song this closely; beyond it silence is added or sound
/// dropped. Smaller differences are only the size of the blocks.
const MOST_DRIFT_MS: f64 = 250.0;
const MOST_BYTES: usize = 256 * 1024 * 1024;
/// The song steps back behind the voices.
const SONG_GAIN: f32 = 0.45;
const VOICE_GAIN: f32 = 0.8;

type Outcome = Result<Vec<PathBuf>, String>;

enum Job {
    /// What one player sang, and the place of the first sample in the song.
    Heard {
        player: usize,
        at_ms: f64,
        samples: Vec<f32>,
    },
    Keep,
}

/// Workers that still write or delete files.
static WRITING: AtomicUsize = AtomicUsize::new(0);

struct Writing;

impl Writing {
    fn start() -> Self {
        WRITING.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Writing {
    fn drop(&mut self) {
        WRITING.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Before the program ends: wait for the files, but not forever.
pub(super) fn wait_for_files(longest: Duration) {
    let started = Instant::now();
    while WRITING.load(Ordering::SeqCst) > 0 && started.elapsed() < longest {
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// A running recording. Dropping it deletes its files.
pub(super) struct Recording {
    jobs: SyncSender<Job>,
    outcome: Receiver<Outcome>,
}

impl Recording {
    /// Files of the singers `names` go into a new folder below `base`.
    pub(super) fn start(base: PathBuf, title: String, names: Vec<String>) -> Self {
        let (jobs, requests) = mpsc::sync_channel(MOST_WAITING);
        let (done, outcome) = mpsc::channel();
        let worker = std::thread::Builder::new().name("rsing-voices".into());
        let writing = Writing::start();
        let spawned = worker.spawn(move || {
            let _writing = writing;
            if let Some(outcome) = record(&base, &title, &names, &requests) {
                let _ = done.send(outcome);
            }
        });
        if let Err(error) = spawned {
            eprintln!("[rsing] voice recording: {error}");
        }
        Self { jobs, outcome }
    }

    /// Take over what everybody sang; `sung_ms` tells up to which place of the
    /// song, because every microphone has its own delay. False once the
    /// files cannot be written any more.
    pub(super) fn hear(&self, voices: Vec<Vec<f32>>, sung_ms: impl Fn(usize) -> f64) -> bool {
        for (player, samples) in voices.into_iter().enumerate() {
            if samples.is_empty() {
                continue;
            }
            let length_ms = samples.len() as f64 * 1000.0 / f64::from(SAMPLE_RATE);
            let job = Job::Heard {
                player,
                at_ms: sung_ms(player) - length_ms,
                samples,
            };
            if let Err(TrySendError::Disconnected(_)) = self.jobs.try_send(job) {
                return false;
            }
        }
        true
    }

    /// The round is over: keep the files. The answer comes from the worker.
    pub(super) fn keep(self) -> Receiver<Outcome> {
        // A full queue must not cost the recording, and nobody waits for it.
        if let Err(TrySendError::Full(job)) = self.jobs.try_send(Job::Keep) {
            let jobs = self.jobs.clone();
            std::thread::spawn(move || jobs.send(job));
        }
        self.outcome
    }
}

/// `None` if nobody wants the files any more.
fn record(base: &Path, title: &str, names: &[String], requests: &Receiver<Job>) -> Option<Outcome> {
    let mut take = match Take::create(base, title, names) {
        Ok(take) => take,
        Err(error) => return Some(Err(error.to_string())),
    };
    loop {
        let written = match requests.recv() {
            Ok(Job::Heard {
                player,
                at_ms,
                samples,
            }) => match take.tracks.get_mut(player) {
                Some(track) => track.write(at_ms, &samples),
                None => Ok(()),
            },
            Ok(Job::Keep) => return Some(take.keep().map_err(|e| e.to_string())),
            Err(_) => {
                take.discard();
                return None;
            }
        };
        if let Err(error) = written {
            take.discard();
            return Some(Err(error.to_string()));
        }
    }
}

/// The files of one round.
struct Take {
    folder: PathBuf,
    tracks: Vec<Track>,
}

struct Track {
    path: PathBuf,
    file: WavWriter,
    /// The file is where the song is.
    aligned: bool,
}

impl Take {
    fn create(base: &Path, title: &str, names: &[String]) -> std::io::Result<Self> {
        std::fs::create_dir_all(base)?;
        let title = file_name(title);
        let mut folder = base.join(&title);
        let mut count = 1;
        while let Err(error) = std::fs::create_dir(&folder) {
            if error.kind() != std::io::ErrorKind::AlreadyExists || count > 999 {
                return Err(error);
            }
            count += 1;
            folder = base.join(format!("{title} ({count})"));
        }
        let mut take = Self {
            folder,
            tracks: Vec::new(),
        };
        for (player, name) in names.iter().enumerate() {
            let name = file_name(&format!("{} {name}", player + 1));
            let path = take.folder.join(format!("{name}.wav"));
            match WavWriter::create(&path, SAMPLE_RATE) {
                Ok(file) => take.tracks.push(Track {
                    path,
                    file,
                    aligned: false,
                }),
                Err(error) => {
                    take.discard();
                    return Err(error);
                }
            }
        }
        Ok(take)
    }

    /// Finish the files of everybody who was heard. One that a full disk spoils
    /// is deleted and does not cost the others.
    fn keep(mut self) -> std::io::Result<Vec<PathBuf>> {
        let mut kept = Vec::new();
        let mut failed = None;
        for Track { path, file, .. } in std::mem::take(&mut self.tracks) {
            let heard = file.frames() > 0;
            match file.finish() {
                Ok(()) if heard => {
                    kept.push(path);
                    continue;
                }
                Ok(()) => {}
                Err(error) => {
                    eprintln!("[rsing] voice recording: {}: {error}", path.display());
                    failed = Some(error);
                }
            }
            let _ = std::fs::remove_file(path);
        }
        if !kept.is_empty() {
            return Ok(kept);
        }
        self.discard();
        failed.map_or(Ok(kept), Err)
    }

    /// Delete the own files, and the folder if nothing else is in it.
    fn discard(self) {
        for Track { path, file, .. } in self.tracks {
            drop(file);
            let _ = std::fs::remove_file(path);
        }
        let _ = std::fs::remove_dir(self.folder);
    }
}

impl Track {
    /// Put samples where they belong in the song: silence fills what was
    /// skipped, and what is sung a second time after a pause is dropped until
    /// the song is back at the end of the file.
    fn write(&mut self, at_ms: f64, samples: &[f32]) -> std::io::Result<()> {
        let rate = f64::from(SAMPLE_RATE);
        let ahead = (at_ms / 1000.0 * rate).round() as i64 - self.file.frames() as i64;
        if ahead.unsigned_abs() as f64 > MOST_DRIFT_MS / 1000.0 * rate {
            self.aligned = false;
        }
        if self.aligned {
            return self.file.write(samples);
        }
        if ahead >= 0 {
            self.file.silence(ahead as u64)?;
        }
        let known = ahead.min(0).unsigned_abs() as usize;
        if known < samples.len() {
            self.aligned = true;
            self.file.write(&samples[known..])?;
        }
        Ok(())
    }
}

/// A name that every file system takes.
fn file_name(text: &str) -> String {
    const LONGEST: usize = 100;
    // Linux counts bytes, at most 255; a number and `.wav` may follow.
    const MOST_BYTES: usize = 200;
    let allowed = |c: char| {
        if c.is_control() || r#"/\:*?"<>|"#.contains(c) {
            '-'
        } else {
            c
        }
    };
    let mut bytes = 0;
    let short = |c: &char| {
        bytes += c.len_utf8();
        bytes <= MOST_BYTES
    };
    let name = text.chars().map(allowed).take(LONGEST).take_while(short);
    let name: String = name.collect();
    let name = name.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if name.is_empty() { "-" } else { name }.to_string()
}

/// What became of the recording, on the results page.
#[derive(Default)]
pub(super) enum Voices {
    #[default]
    None,
    Saving(Receiver<Outcome>),
    Saved(Vec<PathBuf>, Listening),
    Failed,
}

#[derive(Default)]
pub(super) enum Listening {
    #[default]
    No,
    Mixing(Receiver<Option<DecodedAudio>>, f64),
    Playing(AudioPlayer),
    /// The files are gone or cannot be read.
    Failed,
}

impl Voices {
    /// Follow the workers and the sound, once per frame.
    pub(super) fn poll(&mut self, volume: f32) {
        match self {
            Self::Saving(outcome) => match outcome.try_recv() {
                Ok(Ok(files)) if files.is_empty() => *self = Self::None,
                Ok(Ok(files)) => *self = Self::Saved(files, Listening::No),
                Ok(Err(error)) => {
                    eprintln!("[rsing] voice recording: {error}");
                    *self = Self::Failed;
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => *self = Self::Failed,
            },
            Self::Saved(_, listening) => match listening {
                Listening::Mixing(mixed, start_ms) => match mixed.try_recv() {
                    Ok(Some(audio)) => {
                        let mut player = AudioPlayer::new(Some(Arc::new(SongClock::new())));
                        player.load_decoded(Arc::new(audio));
                        player.set_volume(volume);
                        player.seek_softly(*start_ms);
                        if !cfg!(test) {
                            player.start();
                        }
                        *listening = Listening::Playing(player);
                    }
                    Ok(None) | Err(TryRecvError::Disconnected) => {
                        *listening = Listening::Failed;
                    }
                    Err(TryRecvError::Empty) => {}
                },
                Listening::Playing(player) => {
                    player.set_volume(volume);
                    if player.reached_eof() || (!player.is_playing() && !player.recover()) {
                        *listening = Listening::No;
                    }
                }
                Listening::No | Listening::Failed => {}
            },
            Self::None | Self::Failed => {}
        }
    }

    /// Start or stop listening. `song` plays behind the voices from `start_ms`.
    pub(super) fn listen(&mut self, song: Option<Arc<DecodedAudio>>, start_ms: f64) {
        let Self::Saved(files, listening) = self else {
            return;
        };
        if !matches!(listening, Listening::No) {
            *listening = Listening::No;
            return;
        }
        let files = files.clone();
        let (done, mixed) = mpsc::channel();
        let worker = std::thread::Builder::new().name("rsing-voices-mix".into());
        let spawned = worker.spawn(move || {
            let read = |path: &PathBuf| rsing_audio::decode_song_limited(path, MOST_BYTES);
            let voices: Vec<_> = files.iter().filter_map(|path| read(path).ok()).collect();
            let mixed = (!voices.is_empty()).then(|| mix(song.as_deref(), &voices));
            let _ = done.send(mixed);
        });
        if spawned.is_ok() {
            *listening = Listening::Mixing(mixed, start_ms);
        }
    }

    /// Something other than the replay of the song is heard, or will be soon.
    pub(super) fn listening(&self) -> bool {
        matches!(
            self,
            Self::Saved(_, Listening::Mixing(..) | Listening::Playing(_))
        )
    }
}

/// Song and voices as one stereo sound that begins with the song.
fn mix(song: Option<&DecodedAudio>, voices: &[DecodedAudio]) -> DecodedAudio {
    let rate = song.map_or(SAMPLE_RATE, |song| song.sample_rate);
    let frames = |audio: &DecodedAudio| {
        let seconds = audio.frames() as f64 / f64::from(audio.sample_rate.max(1));
        (seconds * f64::from(rate)).ceil() as usize
    };
    let length = voices.iter().chain(song).map(frames).max().unwrap_or(0);
    let mut samples = vec![0.0; length * 2];
    if let Some(song) = song {
        let channels = song.channels.max(1);
        let places = samples.chunks_exact_mut(2);
        for (out, frame) in places.zip(song.samples.chunks_exact(channels)) {
            out[0] = frame[0] * SONG_GAIN;
            out[1] = frame[1 % channels] * SONG_GAIN;
        }
    }
    let gain = VOICE_GAIN / (voices.len().max(1) as f32).sqrt();
    for voice in voices {
        let mut heard = vec![0.0; frames(voice) * 2];
        let (from, channels) = (voice.sample_rate, voice.channels);
        resample_into(
            &voice.samples,
            from,
            channels,
            &mut heard,
            rate,
            2,
            &mut 0.0,
        );
        for (out, sample) in samples.iter_mut().zip(heard) {
            *out += sample * gain;
        }
    }
    for sample in &mut samples {
        *sample = sample.clamp(-1.0, 1.0);
    }
    DecodedAudio {
        samples,
        channels: 2,
        sample_rate: rate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("rsing-voices-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    fn seconds(seconds: f64, value: f32) -> Vec<f32> {
        vec![value; (seconds * f64::from(SAMPLE_RATE)) as usize]
    }

    fn wait<T>(answer: &Receiver<T>) -> Option<T> {
        answer.recv_timeout(Duration::from_secs(5)).ok()
    }

    #[test]
    fn every_singer_gets_a_file_that_follows_the_song() {
        let base = folder("files");
        let names = vec!["Ann".into(), "B/o:".into(), "Silent".into()];
        let recording = Recording::start(base.clone(), "2026 A/B - C?".into(), names);
        // One second is skipped at the beginning, then everything is sung twice.
        assert!(recording.hear(vec![seconds(0.5, 0.5), seconds(0.5, 0.25)], |_| 1_500.0));
        assert!(recording.hear(vec![seconds(0.5, 0.5)], |_| 2_000.0));
        assert!(recording.hear(vec![seconds(0.5, 0.9)], |_| 1_600.0));
        assert!(recording.hear(vec![seconds(1.0, 0.7)], |_| 2_600.0));
        let files = wait(&recording.keep()).unwrap().unwrap();
        let names: Vec<_> = files.iter().map(|f| f.file_name().unwrap()).collect();
        assert_eq!(names, ["1 Ann.wav", "2 B-o-.wav"], "nobody heard the third");
        let ann = rsing_audio::decode_audio(&files[0]).unwrap();
        assert!((ann.duration_ms() - 2_600.0).abs() < 1.0);
        let at = |ms: f64| ann.samples[(ms / 1000.0 * f64::from(SAMPLE_RATE)) as usize];
        for (ms, value) in [(500.0, 0.0), (1_100.0, 0.5), (1_700.0, 0.5), (2_300.0, 0.7)] {
            assert!((at(ms) - value).abs() < 0.001, "{ms}: {}", at(ms));
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn blocks_of_uneven_length_leave_no_gaps() {
        let base = folder("even");
        let mut take = Take::create(&base, "song", &["A".into()]).unwrap();
        let track = &mut take.tracks[0];
        for block in 0..50 {
            // The clock moves in steps, the microphone in others.
            let jitter = f64::from(block % 7) * 20.0;
            let at_ms = f64::from(block) * 100.0 + jitter;
            track.write(at_ms, &seconds(0.1, 0.5)).unwrap();
        }
        assert_eq!(track.file.frames(), 50 * 4_410);
        take.discard();
        std::fs::remove_dir(base).unwrap();
    }

    #[test]
    fn a_round_that_is_left_keeps_nothing_and_other_files_stay() {
        let base = folder("left");
        std::fs::create_dir_all(base.join("song")).unwrap();
        std::fs::write(base.join("song/1 A.wav"), b"mine").unwrap();
        let recording = Recording::start(base.clone(), "song".into(), vec!["A".into()]);
        assert!(recording.hear(vec![seconds(0.1, 0.5)], |_| 100.0));
        let deadline = Instant::now() + Duration::from_secs(5);
        let own = base.join("song (2)");
        while !own.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(recording);
        while own.exists() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!own.exists());
        assert_eq!(std::fs::read(base.join("song/1 A.wav")).unwrap(), b"mine");
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_folder_that_cannot_be_used_is_an_error_and_not_a_crash() {
        let base = folder("file");
        std::fs::write(&base, b"a file").unwrap();
        let recording = Recording::start(base.clone(), "song".into(), vec!["A".into()]);
        let mut voices = Voices::Saving(recording.keep());
        let deadline = Instant::now() + Duration::from_secs(5);
        while matches!(voices, Voices::Saving(_)) && Instant::now() < deadline {
            voices.poll(1.0);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(matches!(voices, Voices::Failed));
        std::fs::remove_file(base).unwrap();
    }

    #[test]
    fn voices_that_are_gone_are_not_called_unsaved() {
        let gone = folder("gone").join("1 Ann.wav");
        let mut voices = Voices::Saved(vec![gone], Listening::No);
        voices.listen(None, 0.0);
        assert!(voices.listening());
        let started = Instant::now();
        while voices.listening() && started.elapsed() < Duration::from_secs(5) {
            voices.poll(1.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(voices, Voices::Saved(_, Listening::Failed)));
    }

    #[test]
    fn a_program_that_ends_waits_for_the_files() {
        let base = folder("ends");
        let recording = Recording::start(base.clone(), "song".into(), vec!["Ann".into()]);
        assert!(recording.hear(vec![seconds(20.0, 0.5)], |_| 20_000.0));
        let outcome = recording.keep();
        wait_for_files(Duration::from_secs(5));
        let files = outcome.try_recv().unwrap().unwrap();
        assert!(rsing_audio::decode_audio(&files[0]).unwrap().duration_ms() > 19_000.0);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn names_are_made_safe_for_every_system() {
        assert_eq!(file_name("AC/DC: \"Live\"?"), "AC-DC- -Live--");
        assert_eq!(file_name(" .. "), "-");
        assert_eq!(file_name("Zoë"), "Zoë");
        assert_eq!(file_name(&"x".repeat(500)).len(), 100);
        assert_eq!(file_name(&"語".repeat(100)), "語".repeat(66));
    }

    #[test]
    fn voices_stand_before_the_song_and_never_clip() {
        let song = DecodedAudio {
            samples: vec![1.0; 48_000 * 2],
            channels: 2,
            sample_rate: 48_000,
        };
        let voice = DecodedAudio {
            samples: seconds(2.0, 1.0),
            channels: 1,
            sample_rate: SAMPLE_RATE,
        };
        let mixed = mix(Some(&song), std::slice::from_ref(&voice));
        assert_eq!((mixed.channels, mixed.sample_rate), (2, 48_000));
        assert_eq!(mixed.frames(), 96_000, "the longer one decides");
        assert!(mixed.samples.iter().all(|s| s.abs() <= 1.0));
        assert!((mixed.samples[2 * 90_000] - VOICE_GAIN).abs() < 0.01);
        assert_eq!(mix(None, &[voice]).sample_rate, SAMPLE_RATE);
    }
}
