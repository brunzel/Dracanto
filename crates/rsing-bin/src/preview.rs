//! Asynchronous song-selection preview ownership.
//!
//! Audio decoding and video open/seek happen on dedicated workers. Epochs
//! discard stale results after rapid browsing; superseded video players are
//! retired on the video worker so their decode-thread join never blocks UI.

use rsing_audio::{AudioPlayer, DecodedAudio, SongClock};
use rsing_library::timed_lyrics::TimedLyrics;
use rsing_library::SongIndexEntry;
use rsing_ui::{compute_preview_window, PreviewTimeline};
use rsing_video::{VideoDecoder, VideoFrame, VideoPlayer, WindowConfig};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

const PREVIEW_BUFFER_BYTES: usize = 256 * 1024 * 1024;

struct AudioJob {
    epoch: u64,
    path: PathBuf,
    chart: PathBuf,
    preview_start: Option<f64>,
}

struct AudioReady {
    epoch: u64,
    result: Result<(Arc<DecodedAudio>, f64, f64), String>,
    words: Option<TimedLyrics>,
}

struct VideoJob {
    epoch: u64,
    path: PathBuf,
    clock: Arc<SongClock>,
    video_gap_ms: f64,
    preview_start: Option<f64>,
    duration_hint_ms: Option<f64>,
    metadata_end_ms: Option<f64>,
}

enum VideoMessage {
    Load(VideoJob),
    Retire(VideoPlayer),
}

struct VideoReady {
    epoch: u64,
    result: Result<(VideoPlayer, f64, f64), String>,
}

/// How a preview shall sound and look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wish {
    /// 0.0 to 1.0.
    pub volume: f32,
    pub fade_ms: f64,
    pub video: bool,
    /// The next song plays from its beginning, not from its best part.
    pub from_start: bool,
}

impl Default for Wish {
    fn default() -> Self {
        Self {
            volume: 1.0,
            fade_ms: rsing_ui::preview::AUDIO_FADE_MS,
            video: true,
            from_start: false,
        }
    }
}

pub struct SongPreview {
    pub wish: Wish,
    /// The selected song was heard already.
    heard: bool,
    epoch: Arc<AtomicU64>,
    key: Option<PathBuf>,
    entry: Option<SongIndexEntry>,
    clock: Arc<SongClock>,
    timeline: PreviewTimeline,
    start_ms: f64,
    end_ms: f64,
    duration_hint_ms: Option<f64>,
    /// The lyrics with their times, read together with the music. The library does not
    /// keep them: for all songs they would need far more memory than everything else.
    words: Option<TimedLyrics>,
    video_start_ms: Option<f64>,
    audio: Option<AudioPlayer>,
    video: Option<VideoPlayer>,
    audio_tx: mpsc::Sender<AudioJob>,
    audio_rx: mpsc::Receiver<AudioReady>,
    video_tx: mpsc::Sender<VideoMessage>,
    video_rx: mpsc::Receiver<VideoReady>,
}

impl SongPreview {
    pub fn new() -> Self {
        let epoch = Arc::new(AtomicU64::new(0));
        let (audio_tx, audio_jobs) = mpsc::channel::<AudioJob>();
        let (audio_ready_tx, audio_rx) = mpsc::channel::<AudioReady>();
        let audio_epoch = Arc::clone(&epoch);
        std::thread::Builder::new()
            .name("rsing-preview-audio".into())
            .spawn(move || audio_worker(audio_jobs, audio_ready_tx, audio_epoch))
            .expect("spawn preview audio worker");

        let (video_tx, video_jobs) = mpsc::channel::<VideoMessage>();
        let (video_ready_tx, video_rx) = mpsc::channel::<VideoReady>();
        let video_epoch = Arc::clone(&epoch);
        std::thread::Builder::new()
            .name("rsing-preview-video".into())
            .spawn(move || video_worker(video_jobs, video_ready_tx, video_epoch))
            .expect("spawn preview video worker");

        SongPreview {
            wish: Wish::default(),
            heard: false,
            epoch,
            key: None,
            entry: None,
            clock: Arc::new(SongClock::new()),
            timeline: PreviewTimeline::default(),
            start_ms: 0.0,
            end_ms: 0.0,
            duration_hint_ms: None,
            words: None,
            video_start_ms: None,
            audio: None,
            video: None,
            audio_tx,
            audio_rx,
            video_tx,
            video_rx,
        }
    }

    /// Load the selected song anew, as the wish is now.
    pub fn begin_again(&mut self) {
        self.begin(None);
    }

    pub fn update(&mut self, entry: Option<&SongIndexEntry>, dt_ms: f64) {
        let key = entry.map(|e| &e.txt_path);
        if key != self.key.as_ref() {
            let mut entry = entry.cloned();
            if let Some(entry) = entry.as_mut().filter(|_| self.wish.from_start) {
                entry.metadata.preview_start = Some(0.0);
            }
            self.begin(entry);
        }
        self.poll_ready();
        if self.key.is_none() {
            return;
        }

        let requests = self.timeline.tick(dt_ms);
        if requests.audio {
            self.request_audio();
        }
        if requests.video && self.wish.video {
            self.request_video();
        }
        self.tick_playback(dt_ms);
    }

    fn begin(&mut self, entry: Option<SongIndexEntry>) {
        let epoch = self.epoch.fetch_add(1, Ordering::AcqRel) + 1;
        self.audio = None;
        self.heard = false;
        self.retire_active_video();
        self.timeline.reset();
        self.clock = Arc::new(SongClock::new());
        self.start_ms = 0.0;
        self.end_ms = 0.0;
        self.duration_hint_ms = None;
        self.words = None;
        self.video_start_ms = None;
        self.key = entry.as_ref().map(|e| e.txt_path.clone());
        self.entry = entry;
        self.epoch.store(epoch, Ordering::Release);
    }

    fn request_audio(&self) {
        let Some(entry) = &self.entry else { return };
        let Some(name) = &entry.audio else { return };
        let path = entry.folder.join(name);
        if !path.is_file() {
            return;
        }
        let _ = self.audio_tx.send(AudioJob {
            epoch: self.epoch.load(Ordering::Acquire),
            path,
            chart: entry.txt_path.clone(),
            preview_start: entry.metadata.preview_start,
        });
    }

    fn request_video(&self) {
        let Some(entry) = &self.entry else { return };
        let Some(name) = &entry.video else { return };
        let path = entry.folder.join(name);
        if !path.is_file() {
            return;
        }
        let _ = self.video_tx.send(VideoMessage::Load(VideoJob {
            epoch: self.epoch.load(Ordering::Acquire),
            path,
            clock: Arc::clone(&self.clock),
            video_gap_ms: entry.metadata.video_gap * 1000.0,
            preview_start: entry.metadata.preview_start,
            duration_hint_ms: self.duration_hint_ms,
            metadata_end_ms: entry.metadata.end_ms.map(|value| value as f64),
        }));
    }

    fn poll_ready(&mut self) {
        while let Ok(ready) = self.audio_rx.try_recv() {
            if ready.epoch != self.epoch.load(Ordering::Acquire) {
                continue;
            }
            match ready.result {
                Ok((decoded, start_ms, end_ms)) => {
                    self.duration_hint_ms = Some(end_ms);
                    self.words = ready.words;
                    self.start_ms = start_ms;
                    self.end_ms = end_ms;
                    let mut audio =
                        prepare_audio_player(decoded, Arc::clone(&self.clock), start_ms);
                    audio.start();
                    if audio.is_playing() {
                        self.audio = Some(audio);
                        self.heard = true;
                        self.timeline.activate_audio();
                    } else {
                        self.timeline.deactivate_audio();
                    }

                    // A video requested before audio duration became known may
                    // have used the video duration. Replace it asynchronously
                    // when that would place the two timelines differently.
                    if self
                        .video_start_ms
                        .is_some_and(|video_start| (video_start - start_ms).abs() > 100.0)
                    {
                        self.request_video();
                    }
                }
                Err(error) => eprintln!("[rsing] preview audio: {error}"),
            }
        }

        while let Ok(ready) = self.video_rx.try_recv() {
            if ready.epoch != self.epoch.load(Ordering::Acquire) {
                if let Ok((video, _, _)) = ready.result {
                    self.retire_video(video);
                }
                continue;
            }
            match ready.result {
                Ok((video, start_ms, end_ms)) => {
                    self.retire_active_video();
                    self.video = Some(video);
                    self.video_start_ms = Some(start_ms);
                    if self.audio.is_none() {
                        self.start_ms = start_ms;
                        self.end_ms = end_ms;
                        self.clock.set_position_ms(start_ms);
                    }
                    self.timeline.activate_video();
                    if self.audio.is_some() && (self.start_ms - start_ms).abs() > 100.0 {
                        // Audio won the duration preference while this video
                        // was already loading. Keep the current frames visible
                        // and enqueue a correctly seeked replacement.
                        self.request_video();
                    }
                }
                Err(error) => eprintln!("[rsing] preview video: {error}"),
            }
        }
    }

    /// Whether the selected song can be heard, for going on to the next one.
    pub fn sound(&self) -> rsing_ui::shuffle::Sound {
        use rsing_ui::shuffle::Sound;
        match (&self.audio, &self.entry) {
            (Some(_), _) => Sound::Playing,
            (None, Some(entry)) if !self.heard && entry.audio.is_some() => Sound::Waiting,
            _ => Sound::Over,
        }
    }

    fn tick_playback(&mut self, dt_ms: f64) {
        if let Some(audio) = &mut self.audio {
            let gain = self.timeline.audio_gain(self.wish.fade_ms);
            audio.set_volume(gain * self.wish.volume);
            if (self.end_ms > 0.0 && self.clock.position_ms() >= self.end_ms) || !audio.is_playing()
            {
                self.audio = None;
                self.timeline.deactivate_audio();
            }
        }
        if self.audio.is_none() && self.video.is_some() {
            let next = self.clock.position_ms() + dt_ms.max(0.0);
            self.clock.set_position_ms(if self.end_ms > 0.0 {
                next.min(self.end_ms)
            } else {
                next
            });
        }
    }

    fn retire_video(&self, video: VideoPlayer) {
        let _ = self.video_tx.send(VideoMessage::Retire(video));
    }

    fn retire_active_video(&mut self) {
        if let Some(video) = self.video.take() {
            self.retire_video(video);
        }
    }

    pub fn frame(&self) -> Option<(Arc<VideoFrame>, f32)> {
        let video = self.video.as_ref()?;
        let frame = video.frame_for(self.clock.position_ms())?;
        Some((frame, self.timeline.video_alpha()))
    }

    /// The active audio output clock only; never expose the video fallback clock
    /// or a stale selection to synchronized lyrics.
    pub fn audio_position_ms(&self, txt_path: &std::path::Path) -> Option<f64> {
        if self.key.as_deref() != Some(txt_path) || !self.audio.as_ref()?.is_playing() {
            return None;
        }
        Some(self.clock.position_ms())
    }

    /// Full decoded audio length, retained after EOF even without an output device.
    pub fn audio_duration_ms(&self, txt_path: &std::path::Path) -> Option<f64> {
        if self.key.as_deref() != Some(txt_path) {
            return None;
        }
        self.duration_hint_ms
            .filter(|duration| duration.is_finite() && *duration > 0.0)
    }

    /// The lyrics of this song with their times, once its music is there.
    pub fn words(&self, txt_path: &std::path::Path) -> Option<&TimedLyrics> {
        let words = self.words.as_ref();
        words.filter(|_| self.key.as_deref() == Some(txt_path))
    }

    pub fn visualizer(&self) -> Option<(Vec<f32>, u32)> {
        let audio = self.audio.as_ref()?;
        let samples = audio
            .core()
            .lock()
            .expect("preview audio core")
            .viz_recent(Some(2048));
        Some((samples, audio.sample_rate()))
    }
}

fn prepare_audio_player(
    decoded: Arc<DecodedAudio>,
    clock: Arc<SongClock>,
    start_ms: f64,
) -> AudioPlayer {
    let mut audio = AudioPlayer::new(Some(clock));
    // load_decoded initializes the callback's applied gain from the current
    // target. Set the target first so no full-volume block can escape between
    // stream start and the preview timeline's first fade-in update.
    audio.set_volume(0.0);
    audio.load_decoded(decoded);
    audio.seek(start_ms);
    audio
}

impl Default for SongPreview {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for SongPreview {
    fn drop(&mut self) {
        // Video teardown can join a decoder thread; hand that join to the
        // existing worker.
        self.retire_active_video();
    }
}

fn audio_worker(
    jobs: mpsc::Receiver<AudioJob>,
    ready: mpsc::Sender<AudioReady>,
    current_epoch: Arc<AtomicU64>,
) {
    while let Ok(mut job) = jobs.recv() {
        while let Ok(newer) = jobs.try_recv() {
            job = newer;
        }
        let result = rsing_audio::decode_song(&job.path).map(|decoded| {
            let (start_ms, end_ms) =
                compute_preview_window(job.preview_start, decoded.duration_ms());
            (Arc::new(decoded), start_ms, end_ms)
        });
        if job.epoch == current_epoch.load(Ordering::Acquire) {
            let song = rsing_format::read_song(&job.chart).ok();
            let _ = ready.send(AudioReady {
                epoch: job.epoch,
                result,
                words: song.map(|song| TimedLyrics::from_song(&song)),
            });
        }
    }
}

fn video_worker(
    jobs: mpsc::Receiver<VideoMessage>,
    ready: mpsc::Sender<VideoReady>,
    current_epoch: Arc<AtomicU64>,
) {
    while let Ok(message) = jobs.recv() {
        let mut job = match message {
            VideoMessage::Retire(video) => {
                drop(video);
                continue;
            }
            VideoMessage::Load(job) => job,
        };
        while let Ok(newer) = jobs.try_recv() {
            match newer {
                VideoMessage::Load(newer) => job = newer,
                VideoMessage::Retire(video) => drop(video),
            }
        }

        let epoch = job.epoch;
        let result = load_video(job);
        if epoch == current_epoch.load(Ordering::Acquire) {
            let _ = ready.send(VideoReady { epoch, result });
        } else if let Ok((video, _, _)) = result {
            drop(video);
        }
    }
}

fn load_video(job: VideoJob) -> Result<(VideoPlayer, f64, f64), String> {
    let mut decoder = VideoDecoder::open(&job.path)?;
    let duration_ms = job
        .duration_hint_ms
        .filter(|d| *d > 0.0)
        .or_else(|| (decoder.duration_ms > 0.0).then_some(decoder.duration_ms))
        .or(job.metadata_end_ms)
        .unwrap_or(0.0);
    let (start_ms, end_ms) = compute_preview_window(job.preview_start, duration_ms);
    let video_start_ms = (start_ms + job.video_gap_ms).max(0.0);
    if video_start_ms > 0.0 {
        decoder.seek_to_ms(video_start_ms)?;
    }
    let player = VideoPlayer::from_decoder(
        decoder,
        job.clock,
        job.video_gap_ms,
        WindowConfig {
            max_buffer_bytes: PREVIEW_BUFFER_BYTES,
            ..WindowConfig::default()
        },
    )?;
    Ok((player, start_ms, end_ms))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn opening_the_standings_keeps_the_collage_or_the_same_preview_clock() {
        use crate::stage_settings::Music;
        use rsing_library::{stats::Person, ContestKind};
        use rsing_ui::{
            contest::Options,
            contest_screen::Focus,
            party_screen::{Page, Target},
            pointer::Action,
            AppState,
        };
        use winit::keyboard::KeyCode;

        for kind in [ContestKind::Single, ContestKind::League, ContestKind::Teams] {
            let themes =
                rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-themes"));
            let mut app = crate::App::from_library(
                crate::party::tests::library(12),
                Default::default(),
                themes,
            );
            app.settings.background_mode = "collage".into();
            app.statistics.roster = (0..4)
                .map(|p| Person::guest(format!("Guest {p}")))
                .collect();
            let teams = if kind == ContestKind::Single {
                vec![]
            } else {
                vec![vec![0, 1], vec![2, 3]]
            };
            assert!(app.start_contest(kind, teams, 2, 3, Options::default()));
            app.show_contest(Page::Round);
            let table = |app: &mut crate::App| {
                app.mouse_action(Action::Party(Target::Action(Focus::Table)));
                assert!(
                    app.game.state == AppState::ChallengeTable
                        || (app.game.state == AppState::Party && app.contest.page == Page::Table)
                );
            };
            for mode in ["collage", "off"] {
                app.settings.background_mode = mode.into();
                let expected = (mode == "collage").then_some(Music::Collage);
                assert_eq!(app.music(), expected);
                table(&mut app);
                assert_eq!(app.music(), expected);
                app.key_down(KeyCode::Enter, None);
                assert_eq!(app.music(), expected);
            }
            app.settings.background_mode = "collage".into();
            app.key_down(KeyCode::KeyR, None);
            let tick = |app: &mut crate::App| {
                assert_eq!(app.music(), Some(Music::Preview));
                assert!(!app.shows_collage());
                let song = app.contest_preview().cloned();
                app.song_preview.update(song.as_ref(), 1.0);
            };
            tick(&mut app);
            let clock = Arc::clone(&app.song_preview.clock);
            table(&mut app);
            tick(&mut app);
            assert!(Arc::ptr_eq(&clock, &app.song_preview.clock));
            app.key_down(KeyCode::Enter, None);
            tick(&mut app);
            assert!(Arc::ptr_eq(&clock, &app.song_preview.clock));
            app.key_down(KeyCode::Enter, None);
            assert_eq!(app.game.state, AppState::Countdown);
            assert_eq!(app.music(), Some(Music::Song));
            assert!(app.contest_preview().is_none() && !app.shows_collage());
        }
    }

    #[test]
    fn a_wish_decides_where_the_next_song_begins() {
        let mut entry = rsing_library::SongIndexEntry {
            medley: None,
            title: "T".into(),
            lyrics: Default::default(),
            artist: "A".into(),
            txt_path: "a.txt".into(),
            folder: "nowhere".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: Some("a.mp3".into()),
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        };
        entry.metadata.preview_start = Some(40.0);
        let mut preview = SongPreview::new();
        let start = |preview: &SongPreview| {
            let entry = preview.entry.as_ref().unwrap();
            entry.metadata.preview_start
        };
        use rsing_ui::shuffle::Sound;
        assert_eq!(preview.sound(), Sound::Over, "no song");
        preview.update(Some(&entry), 1.0);
        let now = (start(&preview), preview.sound());
        assert_eq!(now, (Some(40.0), Sound::Waiting));
        // The song that plays already stays where it is.
        preview.wish.from_start = true;
        preview.update(Some(&entry), 1.0);
        assert_eq!(start(&preview), Some(40.0));
        entry.txt_path = "b.txt".into();
        entry.audio = None;
        preview.update(Some(&entry), 1.0);
        let now = (start(&preview), preview.sound());
        assert_eq!(now, (Some(0.0), Sound::Over));
    }

    #[test]
    fn prepared_preview_audio_starts_at_exact_silence() {
        let clock = Arc::new(SongClock::new());
        let decoded = Arc::new(DecodedAudio {
            samples: vec![0.75; 256],
            channels: 1,
            sample_rate: 8_000,
        });
        let audio = prepare_audio_player(decoded, Arc::clone(&clock), 0.0);

        assert_eq!(audio.volume(), 0.0);
        assert_eq!(audio.core().lock().expect("preview core").gain(), 0.0);
        let mut output = [1.0; 64];
        audio
            .core()
            .lock()
            .expect("preview core")
            .consume(&mut output, 8_000, 1, &clock);
        assert_eq!(output, [0.0; 64]);
    }

    #[test]
    fn a_duet_without_a_tag_is_heard_from_its_first_third_on() {
        let root = std::env::temp_dir().join(format!("rsing-preview-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Both")).unwrap();
        let chart = "#ARTIST:B\n#BPM:240\n#AUDIO:a.wav\nP1\n: 0 4 0 la\nP2\n: 8 4 0 lu\nE\n";
        for (file, tags) in [
            ("a", "#TITLE:Plain\n"),
            ("b", "#TITLE:Tag\n#PREVIEWSTART:12.5\n"),
        ] {
            let folder = root.join("Both").join(file);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("a.wav"), crate::tests::silent_wav(60_000)).unwrap();
            std::fs::write(folder.join("a.txt"), format!("{tags}{chart}")).unwrap();
        }
        let songs = rsing_library::scan_library(&root).songs;
        assert_eq!(songs.len(), 2);
        for (song, expected) in songs.into_iter().zip([20_000.0, 12_500.0]) {
            assert!(song.facts.duet && song.medley.is_none());
            let mut preview = SongPreview::new();
            preview.begin(Some(song));
            preview.request_audio();
            let ready = preview.audio_rx.recv_timeout(Duration::from_secs(10));
            let ready = ready.unwrap();
            // The first voice, which begins at 0 and lasts four beats of 62.5 ms.
            let words = ready.words.unwrap();
            assert_eq!(words.window(125.0), Some(("la", "l", "la", 0.0)));
            let (_, start_ms, end_ms) = ready.result.unwrap();
            assert_eq!((start_ms, end_ms), (expected, 60_000.0));
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
