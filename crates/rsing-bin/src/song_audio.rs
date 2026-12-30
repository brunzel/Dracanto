//! Decodes the selected song's audio during the countdown, off the UI thread.
//!
//! The whole song is decoded up front, because the player seeks and the clock
//! counts in output samples. That can take more than half a second on a slow
//! computer and would freeze the screen inside `begin_gameplay`. One worker
//! thread decodes the latest request; superseded or cancelled results are
//! dropped as soon as they arrive, so at most the current song stays in memory.

use rsing_audio::DecodedAudio;
use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc};

pub(crate) type Decoded = Result<Arc<DecodedAudio>, String>;

pub(crate) struct SongAudio {
    epoch: u64,
    path: Option<PathBuf>,
    result: Option<Decoded>,
    jobs: mpsc::Sender<(u64, PathBuf)>,
    results: mpsc::Receiver<(u64, Decoded)>,
}

impl SongAudio {
    pub(crate) fn new() -> Self {
        Self::with_decoder(|path| rsing_audio::decode_song(path).map(Arc::new))
    }

    pub(crate) fn with_decoder(decode: impl Fn(&Path) -> Decoded + Send + 'static) -> Self {
        let (jobs, requests) = mpsc::channel::<(u64, PathBuf)>();
        let (done, results) = mpsc::channel();
        std::thread::Builder::new()
            .name("rsing-song-audio".into())
            .spawn(move || {
                while let Ok((epoch, path)) = requests.recv() {
                    if done.send((epoch, decode(&path))).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn song audio worker");
        Self {
            epoch: 0,
            path: None,
            result: None,
            jobs,
            results,
        }
    }

    /// Start decoding `path` unless it is the current request already.
    pub(crate) fn request(&mut self, path: &Path) {
        if self.path.as_deref() == Some(path) {
            return;
        }
        self.epoch += 1;
        self.path = Some(path.to_path_buf());
        self.result = None;
        if self.jobs.send((self.epoch, path.to_path_buf())).is_err() {
            self.result = Some(Err("audio worker stopped".into()));
        }
    }

    /// Reuse audio that is decoded already, for a restarted song.
    pub(crate) fn provide(&mut self, path: PathBuf, decoded: Arc<DecodedAudio>) {
        self.epoch += 1;
        self.path = Some(path);
        self.result = Some(Ok(decoded));
    }

    /// Forget the current request (song start cancelled).
    pub(crate) fn cancel(&mut self) {
        self.epoch += 1;
        self.path = None;
        self.result = None;
    }

    /// Collect finished work; results of superseded requests are dropped.
    pub(crate) fn poll(&mut self) {
        loop {
            match self.results.try_recv() {
                Ok((epoch, result)) if epoch == self.epoch => self.result = Some(result),
                Ok(_) => {}
                Err(mpsc::TryRecvError::Empty) => break,
                // Never leave a countdown waiting for a worker that is gone.
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.path.is_some() && self.result.is_none() {
                        self.result = Some(Err("audio worker stopped".into()));
                    }
                    break;
                }
            }
        }
    }

    /// False only while a decode of `path` is still running.
    pub(crate) fn settled(&mut self, path: &Path) -> bool {
        self.poll();
        self.path.as_deref() != Some(path) || self.result.is_some()
    }

    /// Something is there to be played.
    pub(crate) fn is_ready(&self) -> bool {
        matches!(self.result, Some(Ok(_)))
    }

    /// The current request is finished, but there is nothing to play.
    pub(crate) fn failed(&self) -> bool {
        matches!(self.result, Some(Err(_)))
    }

    /// Length of the song once it is decoded.
    pub(crate) fn duration_ms(&self) -> Option<f64> {
        let decoded = self.result.as_ref()?.as_ref().ok()?;
        Some(decoded.duration_ms())
    }

    /// The decoded audio of `path`, waiting for a running decode. `None` when
    /// `path` was not requested (the caller decodes it itself).
    pub(crate) fn take(&mut self, path: &Path) -> Option<Decoded> {
        if self.path.as_deref() != Some(path) {
            return None;
        }
        self.poll();
        while self.result.is_none() {
            match self.results.recv() {
                Ok((epoch, result)) if epoch == self.epoch => self.result = Some(result),
                Ok(_) => {}
                Err(_) => self.result = Some(Err("audio worker stopped".into())),
            }
        }
        self.path = None;
        self.result.take()
    }
}

/// Let a song whose last note ends close to the end of its file go on in
/// silence. The microphones deliver that note `mic_delay_ms` later, and without
/// audio the clock would stop before it is scored.
pub(crate) fn sing_out(audio: &mut Arc<DecodedAudio>, last_note_ms: f64, mic_delay_ms: f64) {
    const SETTLE_MS: f64 = 300.0;
    // Charts that run far beyond their audio cannot be sung to the end anyway.
    let singable = last_note_ms <= audio.duration_ms() + SETTLE_MS;
    let end_ms = last_note_ms + mic_delay_ms + SETTLE_MS;
    if !singable || end_ms <= audio.duration_ms() {
        return;
    }
    // Nobody else holds a freshly decoded song, so this rarely copies it.
    if let Err(error) = Arc::make_mut(audio).extend_to_ms(end_ms) {
        eprintln!("[rsing] {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::time::Duration;

    /// Decoder stand-in: reports the path it decoded as the error text, after
    /// waiting for the test to release it.
    fn gated() -> (SongAudio, mpsc::Sender<()>, Arc<Mutex<Vec<PathBuf>>>) {
        let (release, gate) = mpsc::channel::<()>();
        let gate = Mutex::new(gate);
        let calls = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&calls);
        let audio = SongAudio::with_decoder(move |path| {
            gate.lock().unwrap().recv().ok();
            seen.lock().unwrap().push(path.to_path_buf());
            Err(path.display().to_string())
        });
        (audio, release, calls)
    }

    #[test]
    fn only_a_song_that_ends_with_its_last_note_gets_a_silent_tail() {
        let song = Arc::new(DecodedAudio {
            samples: vec![0.5; 20_000],
            channels: 2,
            sample_rate: 1_000,
        });
        let duration = |last_note_ms: f64| {
            let mut audio = song.clone();
            sing_out(&mut audio, last_note_ms, 200.0);
            assert_eq!(audio.samples[..20_000], song.samples);
            assert!(audio.samples[20_000..].iter().all(|s| *s == 0.0));
            // Starting again with the extended song adds nothing more.
            let extended = audio.clone();
            sing_out(&mut audio, last_note_ms, 200.0);
            assert!(Arc::ptr_eq(&audio, &extended));
            (audio.duration_ms(), Arc::ptr_eq(&audio, &song))
        };
        assert_eq!(duration(9_000.0), (10_000.0, true));
        assert_eq!(duration(9_500.0), (10_000.0, true));
        assert_eq!(duration(9_900.0), (10_400.0, false));
        assert_eq!(duration(10_200.0), (10_700.0, false));
        assert_eq!(duration(30_000.0), (10_000.0, true));
    }

    #[test]
    fn a_perfect_singer_reaches_the_full_score_at_the_very_end_of_the_file() {
        // The last note ends at 6,000 ms, together with the audio.
        let song = rsing_format::parse_song(
            "#TITLE:End\n#ARTIST:Synthetic\n#BPM:120\n: 0 16 0 la\n- 16\n: 32 16 0 lo\nE\n",
        );
        let score = |audio: Arc<DecodedAudio>| {
            let clock = Arc::new(rsing_audio::SongClock::new());
            let mut engine = rsing_ui::GameplayEngine::new(
                &song,
                1,
                44_100,
                2_048,
                clock.clone(),
                rsing_scoring::Difficulty::Hard,
            );
            engine.set_mic_delays(&[200.0]);
            engine.set_mic_gate(-45.0);
            let mut core = rsing_audio::PlayerCore::new();
            core.load(audio);
            // One microphone block per 46 ms, for as long as the clock runs.
            while !core.consume(&mut [0.0; 46], 1_000, 1, &clock) {
                engine.record_pitch(0, Some(0.0));
            }
            engine.results(&rsing_ui::SongVoice::all(&song))[0].score
        };
        let mut audio = Arc::new(DecodedAudio {
            samples: vec![0.1; 6_000],
            channels: 1,
            sample_rate: 1_000,
        });
        assert!(score(audio.clone()) < 10_000);
        sing_out(&mut audio, 6_000.0, 200.0);
        assert_eq!(score(audio), 10_000);
    }

    #[test]
    fn a_restarted_song_is_not_decoded_again() {
        let (mut audio, _release, calls) = gated();
        let song = Path::new("a.mp3");
        let decoded = Arc::new(DecodedAudio {
            samples: vec![0.0; 10],
            channels: 1,
            sample_rate: 1000,
        });
        audio.provide(song.into(), decoded.clone());
        audio.request(song);
        assert!(audio.settled(song));
        assert!(Arc::ptr_eq(&audio.take(song).unwrap().unwrap(), &decoded));
        assert!(calls.lock().unwrap().is_empty());
    }

    #[test]
    fn decodes_during_countdown_and_hands_over_once() {
        let (mut audio, release, calls) = gated();
        let song = Path::new("a.mp3");
        audio.request(song);
        audio.request(song); // every countdown tick asks again
        assert!(!audio.settled(song));
        release.send(()).unwrap();
        assert_eq!(audio.take(song), Some(Err("a.mp3".into())));
        assert_eq!(*calls.lock().unwrap(), vec![PathBuf::from("a.mp3")]);
        // Handed over: a second take decodes nothing and returns nothing.
        assert_eq!(audio.take(song), None);
    }

    #[test]
    fn superseded_and_cancelled_results_are_dropped() {
        let (mut audio, release, _) = gated();
        audio.request(Path::new("old.mp3"));
        audio.request(Path::new("new.mp3"));
        release.send(()).unwrap();
        release.send(()).unwrap();
        assert_eq!(
            audio.take(Path::new("new.mp3")),
            Some(Err("new.mp3".into()))
        );

        audio.request(Path::new("gone.mp3"));
        audio.cancel();
        release.send(()).unwrap();
        std::thread::sleep(Duration::from_millis(50));
        audio.poll();
        assert!(audio.result.is_none());
        assert_eq!(audio.take(Path::new("gone.mp3")), None);
        assert!(audio.settled(Path::new("gone.mp3")));
    }

    #[test]
    fn stopped_worker_settles_with_an_error() {
        let mut audio = SongAudio::with_decoder(|_| panic!("decoder bug (expected in this test)"));
        let song = Path::new("a.mp3");
        audio.request(song);
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !audio.settled(song) {
            assert!(std::time::Instant::now() < deadline, "countdown would hang");
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(matches!(audio.take(song), Some(Err(_))));
    }
}
