//! Asynchronous media ownership for the menu background collage.
//!
//! Slot selection and motion live in `rsing-ui::CollageModel`. This module
//! keeps blocking audio/video preparation on one worker, retains old media
//! until replacements are ready, and owns foreground fades on the app thread.

use std::path::PathBuf;
use std::sync::{mpsc, Arc, Mutex};

use rsing_audio::{AudioPlayer, DecodedAudio, SongClock};
use rsing_library::SongIndexEntry;
use rsing_ui::{CollageAction, CollageModel};
use rsing_video::{VideoDecoder, VideoFrame, VideoPlayer, WindowConfig};

const LOOKAHEAD_MS: f64 = 1_000.0;
const HISTORY_MS: f64 = 400.0;
const MAX_BUFFER_BYTES: usize = 32 * 1024 * 1024;
const AUDIO_FADE_IN_MS: f64 = 1_500.0;
const CROSSFADE_MS: f64 = 2_000.0;
const SLOT_ALPHA: f32 = 170.0 / 255.0;

#[derive(Clone, Debug, PartialEq)]
struct Entry {
    video: PathBuf,
    audio: Option<PathBuf>,
    preview_start: Option<f64>,
}

struct LoadJob {
    slot: usize,
    generation: u64,
    entry: Entry,
    clock: Arc<SongClock>,
}

enum WorkerMessage {
    Load(LoadJob),
    Retire(VideoPlayer),
}

struct Ready {
    slot: usize,
    generation: u64,
    entry: Entry,
    clock: Arc<SongClock>,
    video: Result<VideoPlayer, String>,
    audio: Option<Arc<DecodedAudio>>,
    start_ms: f64,
    end_ms: f64,
}

struct Prepared {
    entry: Entry,
    clock: Arc<SongClock>,
    video: Option<VideoPlayer>,
    audio: Option<Arc<DecodedAudio>>,
    start_ms: f64,
    end_ms: f64,
}

#[derive(Clone, Copy)]
enum Fade {
    In { start_ms: f64 },
    Out { start_ms: f64 },
}

struct MediaSlot {
    generation: u64,
    entry_index: usize,
    clock: Arc<SongClock>,
    video: Option<VideoPlayer>,
    decoded_audio: Option<Arc<DecodedAudio>>,
    audio: Option<AudioPlayer>,
    fade: Option<Fade>,
    resume_audio: bool,
    start_ms: f64,
    end_ms: f64,
    prepared: Option<Prepared>,
}

impl MediaSlot {
    fn empty(entry_index: usize) -> Self {
        Self {
            generation: 0,
            entry_index,
            clock: Arc::new(SongClock::new()),
            video: None,
            decoded_audio: None,
            audio: None,
            fade: None,
            resume_audio: false,
            start_ms: 0.0,
            end_ms: 0.0,
            prepared: None,
        }
    }
}

pub struct CollageFrame {
    pub frame: Arc<VideoFrame>,
    pub rect: [f32; 4],
    pub alpha: f32,
    pub foreground: bool,
}

pub struct Decoration {
    pub rect: [f32; 4],
    pub color_index: usize,
}

pub struct BackgroundCollage {
    entries: Vec<Entry>,
    /// The library that `entries` was made from. Looking for its files again
    /// in every frame would cost a thousand file accesses.
    library: Option<(usize, usize)>,
    count: usize,
    model: Option<CollageModel>,
    slots: Vec<MediaSlot>,
    volume: f32,
    tenure_ms: f64,
    suspended: bool,
    generations: Arc<Mutex<Vec<u64>>>,
    tx: mpsc::Sender<WorkerMessage>,
    rx: mpsc::Receiver<Ready>,
}

impl BackgroundCollage {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::channel();
        let (ready_tx, rx) = mpsc::channel();
        let generations = Arc::new(Mutex::new(Vec::new()));
        let worker_generations = Arc::clone(&generations);
        std::thread::Builder::new()
            .name("rsing-background-collage".into())
            .spawn(move || worker_loop(jobs, ready_tx, worker_generations))
            .expect("spawn collage worker");
        Self {
            entries: Vec::new(),
            library: None,
            count: 0,
            model: None,
            slots: Vec::new(),
            volume: 0.6,
            tenure_ms: 10_000.0,
            suspended: true,
            generations,
            tx,
            rx,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        library: &[SongIndexEntry],
        enabled: bool,
        count: usize,
        volume: f32,
        tenure_ms: f64,
        visible: bool,
        now_ms: f64,
        dt_ms: f64,
        width: f64,
        height: f64,
    ) {
        self.volume = volume.clamp(0.0, 1.0);
        self.tenure_ms = tenure_ms.max(1.0);
        let count = count.clamp(1, 6);
        let source = enabled.then_some((library.as_ptr() as usize, library.len()));
        if source != self.library || count != self.count {
            let entries = if enabled {
                collect_entries(library)
            } else {
                Vec::new()
            };
            self.library = source;
            self.rebuild(entries, count, now_ms);
        }

        let suspended = !enabled || !visible || self.model.is_none();
        self.set_suspended(suspended, now_ms);
        self.poll_ready(now_ms);
        self.tick_audio(now_ms);
        self.install_deferred(now_ms);

        let Some(model) = &mut self.model else { return };
        let actions = model.tick(now_ms, dt_ms, width, height, self.tenure_ms);
        if !model.suspended {
            for slot in &mut self.slots {
                if slot.audio.as_ref().is_none_or(|audio| !audio.is_playing()) {
                    slot.clock.advance_ms(dt_ms.clamp(0.0, 100.0));
                }
            }
        }
        for action in actions {
            self.apply_action(action, now_ms);
        }
        self.poll_ready(now_ms);
    }

    /// A song changed inside the library.
    pub fn refresh(&mut self) {
        self.library = None;
    }

    #[cfg(test)]
    pub fn preview_starts(&self) -> Vec<Option<f64>> {
        self.entries.iter().map(|song| song.preview_start).collect()
    }

    fn rebuild(&mut self, entries: Vec<Entry>, count: usize, now_ms: f64) {
        self.stop_all();
        self.entries = entries;
        self.count = count;
        let model = CollageModel::new(self.entries.len(), count, 0xC011_A6E5, now_ms);
        self.slots = model
            .slots
            .iter()
            .map(|slot| MediaSlot::empty(slot.entry))
            .collect();
        *self.generations.lock().expect("collage generations") = vec![0; self.slots.len()];
        self.model = Some(model);
        for slot in 0..self.slots.len() {
            let entry = self.slots[slot].entry_index;
            self.request_load(slot, entry);
        }
    }

    fn set_suspended(&mut self, suspended: bool, now_ms: f64) {
        if self.suspended == suspended {
            if let Some(model) = &mut self.model {
                model.set_suspended(suspended);
            }
            return;
        }
        self.suspended = suspended;
        if let Some(model) = &mut self.model {
            model.set_suspended(suspended);
        }
        if suspended {
            let foreground = self.model.as_ref().and_then(CollageModel::foreground);
            for (index, slot) in self.slots.iter_mut().enumerate() {
                if let Some(audio) = slot.audio.as_mut().filter(|_| Some(index) == foreground) {
                    audio.stop(Some(rsing_audio::FADE_OUT_MS));
                    slot.resume_audio = true;
                } else {
                    slot.audio = None;
                    slot.resume_audio = false;
                }
                slot.fade = None;
            }
        } else if let Some(foreground) = self.model.as_ref().and_then(CollageModel::foreground) {
            self.start_audio(foreground, now_ms);
        }
    }

    fn apply_action(&mut self, action: CollageAction, now_ms: f64) {
        match action {
            CollageAction::Foreground { old, new } => {
                if let Some(old) = old {
                    self.fade_out(old, now_ms);
                }
                if old != Some(new) {
                    self.start_audio(new, now_ms);
                }
            }
            CollageAction::Replace { slot, entry } => {
                self.fade_out(slot, now_ms);
                self.request_load(slot, entry);
            }
        }
    }

    fn request_load(&mut self, slot: usize, entry_index: usize) {
        let Some(entry) = self.entries.get(entry_index).cloned() else {
            return;
        };
        let Some(media) = self.slots.get_mut(slot) else {
            return;
        };
        media.generation = media.generation.wrapping_add(1);
        media.entry_index = entry_index;
        media.prepared = None;
        let clock = Arc::new(SongClock::new());
        {
            let mut generations = self.generations.lock().expect("collage generations");
            generations[slot] = media.generation;
        }
        let _ = self.tx.send(WorkerMessage::Load(LoadJob {
            slot,
            generation: media.generation,
            entry,
            clock,
        }));
    }

    fn poll_ready(&mut self, now_ms: f64) {
        while let Ok(ready) = self.rx.try_recv() {
            let current = self
                .slots
                .get(ready.slot)
                .is_some_and(|slot| slot.generation == ready.generation);
            if !current {
                if let Ok(video) = ready.video {
                    let _ = self.tx.send(WorkerMessage::Retire(video));
                }
                continue;
            }
            let prepared = Prepared {
                entry: ready.entry,
                clock: ready.clock,
                video: ready
                    .video
                    .map_err(|error| eprintln!("[rsing] collage video: {error}"))
                    .ok(),
                audio: ready.audio,
                start_ms: ready.start_ms,
                end_ms: ready.end_ms,
            };
            let slot = &mut self.slots[ready.slot];
            if slot.audio.is_some() {
                slot.prepared = Some(prepared);
            } else {
                self.install(ready.slot, prepared, now_ms);
            }
        }
    }

    fn install(&mut self, slot_index: usize, prepared: Prepared, now_ms: f64) {
        let foreground = self.model.as_ref().and_then(CollageModel::foreground) == Some(slot_index);
        let slot = &mut self.slots[slot_index];
        if let Some(old) = slot.video.take() {
            let _ = self.tx.send(WorkerMessage::Retire(old));
        }
        slot.entry_index = self
            .entries
            .iter()
            .position(|entry| entry == &prepared.entry)
            .unwrap_or(slot.entry_index);
        slot.clock = prepared.clock;
        slot.video = prepared.video;
        slot.decoded_audio = prepared.audio;
        slot.start_ms = prepared.start_ms;
        slot.end_ms = prepared.end_ms;
        slot.prepared = None;
        if foreground && !self.suspended {
            self.start_audio(slot_index, now_ms);
        }
    }

    fn install_deferred(&mut self, now_ms: f64) {
        for index in 0..self.slots.len() {
            if self.slots[index].audio.is_none() {
                if let Some(prepared) = self.slots[index].prepared.take() {
                    self.install(index, prepared, now_ms);
                }
            }
        }
    }

    fn start_audio(&mut self, slot_index: usize, now_ms: f64) {
        if self.suspended {
            return;
        }
        let Some(slot) = self.slots.get_mut(slot_index) else {
            return;
        };
        if let Some(audio) = &mut slot.audio {
            if slot.resume_audio || !audio.is_playing() {
                slot.resume_audio = false;
                audio.set_volume(0.0);
                audio.start();
                slot.fade = Some(Fade::In { start_ms: now_ms });
            }
            return;
        }
        let Some(decoded) = slot.decoded_audio.clone() else {
            return;
        };
        let position = slot
            .clock
            .position_ms()
            .clamp(slot.start_ms, slot.end_ms.max(slot.start_ms));
        let mut audio = AudioPlayer::new(Some(Arc::clone(&slot.clock)));
        audio.set_volume(0.0);
        audio.load_decoded(decoded);
        audio.seek(position);
        audio.start();
        if audio.is_playing() {
            slot.audio = Some(audio);
            slot.fade = Some(Fade::In { start_ms: now_ms });
        }
    }

    fn fade_out(&mut self, slot_index: usize, now_ms: f64) {
        if let Some(slot) = self.slots.get_mut(slot_index) {
            if slot.audio.is_some() {
                slot.fade = Some(Fade::Out { start_ms: now_ms });
            }
        }
    }

    fn tick_audio(&mut self, now_ms: f64) {
        for slot in &mut self.slots {
            let Some(audio) = &slot.audio else {
                continue;
            };
            match slot.fade {
                Some(Fade::In { start_ms }) => {
                    let fraction = ((now_ms - start_ms) / AUDIO_FADE_IN_MS).clamp(0.0, 1.0);
                    audio.set_volume(self.volume * fraction as f32);
                    if fraction >= 1.0 {
                        slot.fade = None;
                    }
                }
                Some(Fade::Out { start_ms }) => {
                    let fraction = (1.0 - (now_ms - start_ms) / CROSSFADE_MS).clamp(0.0, 1.0);
                    audio.set_volume(self.volume * fraction as f32);
                    if fraction <= 0.0 {
                        slot.audio = None;
                        slot.fade = None;
                    }
                }
                None => audio.set_volume(self.volume),
            }
        }
    }

    pub fn frames(&self, width: f32, height: f32) -> Vec<CollageFrame> {
        if self.suspended {
            return Vec::new();
        }
        let Some(model) = &self.model else {
            return Vec::new();
        };
        let mut order: Vec<usize> = (0..model.slots.len()).collect();
        order.sort_by_key(|index| model.slots[*index].is_foreground);
        order
            .into_iter()
            .filter_map(|index| {
                let visual = &model.slots[index];
                let media = self.slots.get(index)?;
                let frame = media.video.as_ref()?.frame_for(media.clock.position_ms())?;
                let diameter = (2.0 * visual.bubble.r_frac as f32 * height).max(4.0);
                Some(CollageFrame {
                    frame,
                    rect: [
                        visual.bubble.x as f32 * width - diameter / 2.0,
                        visual.bubble.y as f32 * height - diameter / 2.0,
                        diameter,
                        diameter,
                    ],
                    alpha: if visual.is_foreground {
                        1.0
                    } else {
                        SLOT_ALPHA
                    },
                    foreground: visual.is_foreground,
                })
            })
            .collect()
    }

    pub fn decorations(&self, width: f32, height: f32) -> Vec<Decoration> {
        self.model
            .as_ref()
            .map(|model| {
                model
                    .decorative
                    .iter()
                    .enumerate()
                    .map(|(index, bubble)| {
                        let diameter = (2.0 * bubble.r_frac as f32 * height).max(4.0);
                        Decoration {
                            rect: [
                                bubble.x as f32 * width - diameter / 2.0,
                                bubble.y as f32 * height - diameter / 2.0,
                                diameter,
                                diameter,
                            ],
                            color_index: index % 3,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    fn stop_all(&mut self) {
        for slot in &mut self.slots {
            if let Some(video) = slot.video.take() {
                let _ = self.tx.send(WorkerMessage::Retire(video));
            }
        }
        self.slots.clear();
        self.model = None;
    }
}

impl Default for BackgroundCollage {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for BackgroundCollage {
    fn drop(&mut self) {
        self.stop_all();
    }
}

/// The videos of the library, one per folder: a duet beside its solo song would
/// show the same one twice.
fn collect_entries(library: &[SongIndexEntry]) -> Vec<Entry> {
    // The songs of one folder follow each other.
    library
        .chunk_by(|a, b| a.folder == b.folder)
        .filter_map(|songs| songs.iter().find_map(entry))
        .collect()
}

fn entry(song: &SongIndexEntry) -> Option<Entry> {
    let file = |name: &Option<String>| {
        let path = song.folder.join(name.as_ref()?);
        path.is_file().then_some(path)
    };
    Some(Entry {
        video: file(&song.video)?,
        audio: file(&song.audio),
        preview_start: song.metadata.preview_start,
    })
}

fn worker_loop(
    jobs: mpsc::Receiver<WorkerMessage>,
    ready: mpsc::Sender<Ready>,
    generations: Arc<Mutex<Vec<u64>>>,
) {
    while let Ok(message) = jobs.recv() {
        let job = match message {
            WorkerMessage::Retire(video) => {
                drop(video);
                continue;
            }
            WorkerMessage::Load(job) => job,
        };
        if !is_current(&generations, job.slot, job.generation) {
            continue;
        }
        let audio = job
            .entry
            .audio
            .as_ref()
            .and_then(|path| rsing_audio::decode_song(path).ok())
            .map(Arc::new);
        if !is_current(&generations, job.slot, job.generation) {
            continue;
        }
        let mut decoder = match VideoDecoder::open(&job.entry.video) {
            Ok(decoder) => decoder,
            Err(error) => {
                let _ = ready.send(Ready {
                    slot: job.slot,
                    generation: job.generation,
                    entry: job.entry,
                    clock: job.clock,
                    video: Err(error),
                    audio,
                    start_ms: 0.0,
                    end_ms: 0.0,
                });
                continue;
            }
        };
        let duration_ms = audio
            .as_ref()
            .map(|decoded| decoded.duration_ms())
            .filter(|duration| *duration > 0.0)
            .unwrap_or(decoder.duration_ms);
        let (start_ms, end_ms) =
            rsing_ui::compute_preview_window(job.entry.preview_start, duration_ms);
        job.clock.set_position_ms(start_ms);
        let video = if start_ms > 0.0 {
            decoder
                .seek_to_ms(start_ms)
                .and_then(|()| make_player(decoder, Arc::clone(&job.clock)))
        } else {
            make_player(decoder, Arc::clone(&job.clock))
        };
        if !is_current(&generations, job.slot, job.generation) {
            if let Ok(video) = video {
                drop(video);
            }
            continue;
        }
        if ready
            .send(Ready {
                slot: job.slot,
                generation: job.generation,
                entry: job.entry,
                clock: job.clock,
                video,
                audio,
                start_ms,
                end_ms,
            })
            .is_err()
        {
            return;
        }
    }
}

fn is_current(generations: &Mutex<Vec<u64>>, slot: usize, generation: u64) -> bool {
    generations
        .lock()
        .expect("collage generations")
        .get(slot)
        .is_some_and(|current| *current == generation)
}

fn make_player(decoder: VideoDecoder, clock: Arc<SongClock>) -> Result<VideoPlayer, String> {
    VideoPlayer::from_decoder(
        decoder,
        clock,
        0.0,
        WindowConfig {
            lookahead_ms: LOOKAHEAD_MS,
            history_ms: HISTORY_MS,
            max_buffer_bytes: MAX_BUFFER_BYTES,
            min_buffer_frames: 2,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn video_only_entry(folder: PathBuf, video: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: video.to_string(),
            lyrics: Default::default(),
            artist: "Synthetic".into(),
            txt_path: folder.join(format!("{video}.txt")),
            folder,
            metadata: rsing_format::SongMetadata::default(),
            category: "Test".into(),
            audio: None,
            video: Some(video.to_string()),
            cover: None,
            background: None,
            facts: Default::default(),
        }
    }

    #[test]
    fn empty_library_falls_back_without_workers() {
        let mut collage = BackgroundCollage::new();
        collage.update(&[], true, 4, 0.6, 10_000.0, true, 0.0, 16.0, 1280.0, 720.0);
        assert_eq!(collage.decorations(1280.0, 720.0).len(), 4);
        assert!(collage.frames(1280.0, 720.0).is_empty());
    }

    #[test]
    fn the_songs_of_one_folder_show_one_video() {
        let root = std::env::temp_dir().join(format!("rsing-collage-{}", std::process::id()));
        for file in ["Both/clip.mp4", "Other/clip.mp4", "Duet/duet.mp4"] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
        let entry = |folder: &str, video: &str| video_only_entry(root.join(folder), video);
        let library = [
            // A solo song and a duet.
            entry("Both", "clip.mp4"),
            entry("Both", "clip.mp4"),
            entry("Other", "clip.mp4"),
            entry("None", "gone.mp4"),
            // The video of the solo song is missing, the one of the duet is not.
            entry("Duet", "gone.mp4"),
            entry("Duet", "duet.mp4"),
        ];
        let videos: Vec<_> = collect_entries(&library)
            .into_iter()
            .map(|entry| entry.video.strip_prefix(&root).unwrap().to_owned())
            .collect();
        std::fs::remove_dir_all(&root).unwrap();
        let expected = ["Both/clip.mp4", "Other/clip.mp4", "Duet/duet.mp4"];
        assert_eq!(videos, expected.map(PathBuf::from));
    }

    #[test]
    fn six_real_video_slots_load_with_bounded_windows() {
        let root = std::env::temp_dir().join(format!(
            "rsing-collage-media-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        // Songs of one folder would share a video.
        let folder = |index| root.join(format!("song-{index}"));
        std::fs::create_dir_all(folder(0)).expect("create collage fixture");
        let source = folder(0).join("slot.mp4");
        let status = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "color=c=orange:size=64x48:rate=5:duration=0.6",
                "-pix_fmt",
                "yuv420p",
                "-vcodec",
                "mpeg4",
            ])
            .arg(&source)
            .status();
        if !status.is_ok_and(|status| status.success()) {
            eprintln!("ffmpeg CLI not available - skipping collage media test");
            let _ = std::fs::remove_dir_all(root);
            return;
        }
        let mut library = vec![video_only_entry(folder(0), "slot.mp4")];
        for index in 1..6 {
            std::fs::create_dir_all(folder(index)).expect("create collage fixture");
            std::fs::copy(&source, folder(index).join("slot.mp4")).expect("copy collage fixture");
            library.push(video_only_entry(folder(index), "slot.mp4"));
        }

        let mut collage = BackgroundCollage::new();
        let mut loaded = 0;
        for tick in 0..400 {
            collage.update(
                &library,
                true,
                6,
                0.0,
                10_000.0,
                true,
                tick as f64 * 10.0,
                10.0,
                1280.0,
                720.0,
            );
            loaded = collage.frames(1280.0, 720.0).len();
            if loaded == 6 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(loaded, 6, "all collage slots become visible");
        assert!(collage.slots.iter().all(|slot| {
            slot.video
                .as_ref()
                .is_none_or(|video| video.window_bytes() <= MAX_BUFFER_BYTES)
        }));

        drop(collage);
        let _ = std::fs::remove_dir_all(root);
    }
}
