//! Medley orchestration and bounded asynchronous preparation at the app edge.
use super::*;
use rsing_audio::DecodedAudio;
use rsing_format::{medley::Medley, Song};
use rsing_library::{StageView, MEDLEY_PAUSE_MAX};
use rsing_ui::song_list::suits_medley;
use std::{collections::VecDeque, sync::mpsc};

use rsing_ui::medley_queue::{queue_window, QUEUE_LIMIT, QUEUE_ROWS};

pub(super) const BROWSER_FRACTION: f32 = 0.72;

/// The song fades away behind the last note of an excerpt, and people clap. The
/// microphones, however late, have heard that note long before the end. The
/// points of the last line may still be on their way to the score, see
/// [`App::medley_pause_ms`].
const LEAVE_MS: f64 = 2_000.0;
const _: () = assert!(LATEST_PITCH_MS + 300.0 <= LEAVE_MS);
/// The output needs up to a second to wake up for the applause.
const WAKE_MS: f64 = 2_000.0;
/// The applause is gone this long before somebody sings. A short intro leaves
/// it less time than the setting.
const QUIET_MS: f64 = 1_000.0;
/// The song before fades out for so long under the beginning of the next one.
const CROSS_MS: f64 = 3_000.0;
/// Songs that F2 draws in the song selection.
const QUICK_SONGS: usize = 5;

/// Rows of the page below the four ways to start.
const LEAD: usize = 4;
const APPLAUSE: usize = 5;
const PAUSE: usize = 6;
const BACK: usize = 7;

/// The rows that change a setting.
fn setting_of(row: usize) -> Option<rsing_ui::settings_page::Row> {
    use rsing_ui::settings_page::Row;
    match row {
        LEAD => Some(Row::MedleyLead),
        APPLAUSE => Some(Row::Applause),
        PAUSE => Some(Row::MedleyPause),
        _ => None,
    }
}

pub(super) struct Prepared {
    pub(super) song: Song,
    audio: Arc<DecodedAudio>,
    /// Length of the recording. The sound goes on in silence behind it.
    length_ms: f64,
    video: Option<rsing_video::VideoPlayer>,
    /// The video of the song, whether it is shown or not.
    video_file: Option<PathBuf>,
    clock: Arc<SongClock>,
    /// The first note of the excerpt and the end of its last one.
    sung_ms: [f64; 2],
    end_ms: f64,
    pub(super) pictures: Option<song_pictures::Pictures>,
}
impl Prepared {
    pub(super) fn range(&self) -> Range {
        Range {
            start_ms: self.clock.position_ms(),
            end_ms: Some(self.end_ms),
            ..Default::default()
        }
    }
}
/// The song of the excerpt before, which fades out under the next one. Its own
/// clock measures that.
struct Parting {
    audio: AudioPlayer,
    /// Where the song was in the last frame, and where it is silent.
    heard_ms: f64,
    end_ms: f64,
    /// Share of the volume that is left.
    share: f64,
}
impl Parting {
    fn new(audio: AudioPlayer) -> Self {
        let heard_ms = audio.position_ms();
        Self {
            audio,
            heard_ms,
            end_ms: heard_ms + CROSS_MS,
            share: 1.0,
        }
    }
    /// Somebody sings soon: be silent after this time at the latest.
    fn hurry(&mut self, ms: f64) {
        self.end_ms = self.end_ms.min(self.heard_ms + ms.max(0.0));
    }
    /// Follow the song by one frame. Returns whether it is still heard.
    fn fades(&mut self, volume: f64) -> bool {
        let now_ms = self.audio.position_ms();
        if now_ms >= self.end_ms || !self.audio.is_playing() {
            return false;
        }
        self.share *= (self.end_ms - now_ms) / (self.end_ms - self.heard_ms);
        self.heard_ms = now_ms;
        self.audio.set_volume((volume * self.share) as f32);
        true
    }
}
enum Job {
    Prepare {
        epoch: u64,
        entry: Box<rsing_library::SongIndexEntry>,
        /// How long the excerpt plays before its first note.
        lead_ms: f64,
        /// How far the video runs ahead, see [`App::video_gap_ms`]; without a
        /// number the players do not want to see it.
        ahead_ms: Option<f64>,
    },
    Retire(rsing_video::VideoPlayer),
}

pub(super) struct MedleyMode {
    pub enabled: bool,
    pub cursor: usize,
    pub browser_focus: Option<usize>,
    pub queue: Vec<usize>,
    /// The first shown song of a long queue; without it the end is shown.
    pub queue_top: Option<usize>,
    /// The song list was open before, and Esc leads back to it.
    from_songs: bool,
    /// F2 has drawn the songs. The song list is where it ends.
    quick: bool,
    pub remaining: VecDeque<usize>,
    pub total: usize,
    pub played: usize,
    pub(super) totals: Vec<rsing_ui::ResultRow>,
    /// The songs so far, to leaf through at the end.
    songs: Vec<results_pages::SongPage>,
    pub error: Option<&'static str>,
    /// Where the running excerpt is complete. The pause for the points follows.
    pub end_ms: Option<f64>,
    /// The first note of the running excerpt and the end of its last one, where
    /// people clap.
    sung_ms: Option<[f64; 2]>,
    /// They have done so in this excerpt.
    applauded: bool,
    /// They may still be heard, maybe into the next excerpt.
    clapping: bool,
    parting: Option<Parting>,
    epoch: u64,
    pending: bool,
    pub(super) ready: Option<Prepared>,
    tx: mpsc::Sender<Job>,
    rx: mpsc::Receiver<(u64, Result<Prepared, String>)>,
}
impl MedleyMode {
    pub fn new() -> Self {
        let (tx, jobs) = mpsc::channel();
        let (ready, rx) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("rsing-medley".into())
            .spawn(move || {
                let mut quiet = true;
                while let Ok(job) = jobs.recv() {
                    match job {
                        Job::Prepare {
                            epoch,
                            entry,
                            lead_ms,
                            ahead_ms,
                        } => {
                            let excerpt = prepare(&entry, lead_ms, ahead_ms);
                            if ready.send((epoch, excerpt)).is_err() {
                                break;
                            }
                            if std::mem::take(&mut quiet) {
                                rsing_audio::prepare_applause();
                            }
                        }
                        Job::Retire(video) => drop(video),
                    }
                }
            })
            .expect("spawn medley worker");
        Self {
            enabled: false,
            cursor: 0,
            browser_focus: None,
            queue: Vec::new(),
            queue_top: None,
            from_songs: false,
            quick: false,
            remaining: VecDeque::new(),
            total: 0,
            played: 0,
            songs: Vec::new(),
            totals: Vec::new(),
            error: None,
            end_ms: None,
            sung_ms: None,
            applauded: false,
            clapping: false,
            parting: None,
            epoch: 0,
            pending: false,
            ready: None,
            tx,
            rx,
        }
    }
    /// A medley of random songs is over. Returns whether there was one.
    pub fn end_quick(&mut self) -> bool {
        let quick = std::mem::take(&mut self.quick) && self.enabled;
        self.enabled &= !quick;
        quick
    }
    /// Show other rows of a long queue.
    pub fn turn_queue(&mut self, pages: i32) {
        self.browser_focus = None;
        self.queue_top =
            rsing_ui::medley_queue::turn_queue(self.queue.len(), self.queue_top, pages);
    }
    /// Prepare the next excerpt anew: its video would come at the wrong time, or
    /// although nobody wants to see it. A job that runs is answered first.
    pub fn renew_next(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if let Some(mut ready) = self.ready.take() {
            self.retire_video(ready.video.take());
        }
    }

    pub fn cancel(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.remaining.clear();
        self.end_ms = None;
        self.sung_ms = None;
        if let Some(mut ready) = self.ready.take() {
            self.retire_video(ready.video.take());
        }
    }
    /// The last note of the running excerpt is over.
    pub(super) fn is_sung(&self, now_ms: f64) -> bool {
        self.sung_ms.is_some_and(|[_, last_ms]| now_ms >= last_ms)
    }
    /// The running excerpt is over, and so is the pause for its points.
    pub(super) fn is_over(&self, now_ms: f64, pause_ms: f64) -> bool {
        self.end_ms
            .is_some_and(|end_ms| now_ms >= end_ms + pause_ms)
    }
    /// Everything is sung and no other song follows.
    pub(super) fn is_done(&self, now_ms: f64) -> bool {
        self.enabled && self.remaining.is_empty() && self.is_over(now_ms, 0.0)
    }
    /// How long the title of the running excerpt stands at its start: half of the
    /// time to the first note. The first excerpt had a count-in with a title, and
    /// after a pause in the singing nobody needs it again.
    pub(super) fn title_ms(&self, playback: &Playback) -> f64 {
        if !self.enabled || self.played == 0 {
            return 0.0;
        }
        let Some([first_note_ms, _]) = self.sung_ms else {
            return 0.0;
        };
        if !playback.lead_in {
            return 0.0;
        }
        ((first_note_ms - playback.start_ms) / 2.0).clamp(1_800.0, 4_000.0)
    }
    fn retire_video(&self, video: Option<rsing_video::VideoPlayer>) {
        if let Some(video) = video {
            let _ = self.tx.send(Job::Retire(video));
        }
    }
    pub fn poll(&mut self) {
        while let Ok((epoch, result)) = self.rx.try_recv() {
            self.pending = false;
            match result {
                Ok(mut ready) if epoch != self.epoch => self.retire_video(ready.video.take()),
                Ok(ready) => {
                    self.ready = Some(ready);
                    self.error = None;
                }
                Err(error) if epoch == self.epoch => {
                    eprintln!("[rsing] medley preparation failed: {error}");
                    self.error = Some("Medley unavailable. Choose another song or retry.");
                }
                Err(_) => {}
            }
        }
    }
}

fn prepare(
    entry: &rsing_library::SongIndexEntry,
    lead_ms: f64,
    ahead_ms: Option<f64>,
) -> Result<Prepared, String> {
    let source = rsing_format::read_song(&entry.txt_path).map_err(|e| e.to_string())?;
    if !rsing_format::validate(&source).is_empty() {
        return Err("Invalid chart".into());
    }
    let section: Medley =
        rsing_format::medley::select(&source).ok_or("No usable medley section")?;
    let song = section.excerpt(&source);
    // The tags may stand beside the notes.
    let sung_ms = rsing_ui::note_spans(&song)
        .fold([f64::INFINITY, 0.0], |[first, last], (start, end)| {
            [first.min(start), last.max(end)]
        });
    if sung_ms[0] >= sung_ms[1] {
        return Err("No notes in the medley section".into());
    }
    let start_ms = (sung_ms[0] - lead_ms)
        .max(source.metadata.start_sec.unwrap_or(0.0) * 1000.0)
        .max(0.0);
    let end_ms = sung_ms[1] + LEAVE_MS;
    let mut audio = rsing_audio::decode_song_limited(
        entry.folder.join(
            rsing_library::resolve_name(&entry.folder, source.metadata.audio.as_ref())
                .ok_or("Missing audio")?,
        ),
        256 * 1024 * 1024,
    )?;
    if audio.duration_ms() < sung_ms[1] {
        return Err("Audio ends before medley section".into());
    }
    // A chart ending exactly at physical EOF still needs microphone latency
    // compensation. Silence supplies those final samples on the same clock.
    let tail_frames = (end_ms * audio.sample_rate as f64 / 1000.0).ceil() as usize;
    let tail_samples = tail_frames.saturating_mul(audio.channels);
    if tail_samples > 256 * 1024 * 1024 / std::mem::size_of::<f32>() {
        return Err("Medley exceeds audio memory budget".into());
    }
    let length_ms = audio.duration_ms();
    // The same clock measures the pause, which may still be changed while singing,
    // and the way into the next excerpt.
    audio.extend_to_ms(end_ms + MEDLEY_PAUSE_MAX as f64 * 1000.0 + CROSS_MS)?;
    let audio = Arc::new(audio);
    let clock = Arc::new(SongClock::new());
    clock.set_position_ms(start_ms);
    let video_name = source.metadata.video.as_ref();
    let video_name = rsing_library::resolve_name(&entry.folder, video_name);
    let video_file = video_name.map(|name| entry.folder.join(name));
    let video = video_file
        .clone()
        .zip(ahead_ms)
        .and_then(|(path, ahead_ms)| {
            let gap_ms = source.metadata.video_gap * 1000.0 + ahead_ms;
            rsing_video::VideoPlayer::open_at(
                path,
                clock.clone(),
                gap_ms,
                rsing_video::WindowConfig {
                    max_buffer_bytes: 64 * 1024 * 1024,
                    ..Default::default()
                },
                (start_ms + gap_ms).max(0.0),
            )
            .ok()
        });
    Ok(Prepared {
        song,
        audio,
        length_ms,
        video,
        video_file,
        clock,
        sung_ms,
        end_ms,
        pictures: Some(song_pictures::load(entry)),
    })
}

impl App {
    pub(super) fn open_medley(&mut self) {
        self.start_sing();
        self.medley.enabled = true;
        self.medley.cancel();
        self.medley.queue.clear();
        self.medley.from_songs = false;
        self.medley.error = None;
        self.medley.cursor = 0;
    }
    /// Begin a medley from the song list. The singers are known already.
    pub(super) fn medley_with(&mut self, songs: Vec<usize>) {
        self.remember_song();
        self.medley.enabled = true;
        self.medley.cancel();
        self.medley.queue = songs;
        self.medley.from_songs = true;
        self.medley.error = None;
        self.medley.cursor = 0;
        self.open_medley_browser();
    }
    /// F2 in the song selection: sing five random songs of those that are shown,
    /// or all if there are fewer. The selected one has no advantage.
    pub(super) fn quick_medley(&mut self) {
        if !self.may_begin_medley() {
            return;
        }
        let mut shown = self.song_select.visible_indices().to_vec();
        self.shuffle_songs(&mut shown);
        let tagged = self.settings.medley_tagged;
        let mut songs = rsing_ui::medley_queue::medley_songs(shown, &self.game.library, tagged);
        songs.truncate(QUICK_SONGS);
        if songs.is_empty() {
            return self.no_medley_songs();
        }
        self.remember_song();
        self.medley.enabled = true;
        self.start_medley_round(songs);
        self.medley.quick = true;
    }
    /// F9 in the song selection: begin a list with the selected
    /// song. There the key sings the list.
    pub(super) fn medley_with_selected(&mut self) {
        if !self.may_begin_medley() {
            return;
        }
        let library = &self.game.library;
        let song = self.song_select.selected(library);
        let tagged = self.settings.medley_tagged;
        match song.filter(|&song| rsing_ui::song_list::suits_medley(&library[song], tagged)) {
            Some(song) => self.medley_with(vec![song]),
            None => self.no_medley_songs(),
        }
    }
    fn may_begin_medley(&self) -> bool {
        self.game.state == AppState::SongSelect
            && !self.medley.enabled
            && !self.in_contest()
            && !self.game.session.karaoke
            && !self.song_select.challenge_only
    }
    fn no_medley_songs(&mut self) {
        let text = tr("No suitable medley songs found");
        self.tools.say(text.into(), true);
    }
    fn open_medley_browser(&mut self) {
        self.medley.browser_focus = None;
        self.medley.queue_top = None;
        self.song_select = rsing_ui::SongSelectState::for_medley_of(
            &self.game.library,
            self.settings.medley_tagged,
        );
        self.song_select
            .set_queued_songs(&self.game.library, &self.medley.queue);
        self.game.state = AppState::SongSelect;
        // The next frame fills the groups, also if a song list was open before.
        self.browsing.open = false;
    }
    /// Esc in the song list of a medley.
    pub(super) fn leave_medley_browser(&mut self) {
        if !self.medley.from_songs {
            self.game.state = AppState::Medley;
            return;
        }
        self.medley.enabled = false;
        self.medley.from_songs = false;
        self.medley.cancel();
        self.medley.queue.clear();
        self.song_select = rsing_ui::SongSelectState::new(&self.game.library);
        self.browsing.open = false;
    }
    /// Whether the pointer is over the queue beside the song list.
    pub(super) fn over_queue(&self) -> bool {
        let width = self.view_size().map_or(0.0, |size| size.width as f32);
        let x = self.pointer.position.map_or(0.0, |[x, _]| x);
        self.medley.enabled && width > 0.0 && x > width * BROWSER_FRACTION
    }
    /// Another value for one of the rows below the ways to start.
    pub(super) fn change_medley_option(&mut self, row: usize, delta: i32) {
        self.medley.cursor = row;
        let Some(setting) = setting_of(row) else {
            return;
        };
        setting.change(&mut self.settings, delta, &[]);
        self.save_settings();
    }
    pub(super) fn medley_key(&mut self, key: KeyCode) {
        let count = BACK + 1;
        match key {
            KeyCode::Escape => {
                self.medley.cancel();
                self.game.state = AppState::PlayerSelect;
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight
                if setting_of(self.medley.cursor).is_some() =>
            {
                let delta = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                self.change_medley_option(self.medley.cursor, delta);
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                use rsing_ui::navigation::{neighbor, Direction};
                let direction = match key {
                    KeyCode::ArrowUp => Direction::Up,
                    KeyCode::ArrowDown => Direction::Down,
                    KeyCode::ArrowLeft => Direction::Left,
                    _ => Direction::Right,
                };
                let targets: Vec<_> = (0..count)
                    .map(|i| {
                        let [x, y, w, h] = bounds(i);
                        Rect::new(x, y, w, h)
                    })
                    .collect();
                self.medley.cursor = neighbor(&targets, self.medley.cursor, direction);
            }
            KeyCode::Tab => {
                self.medley.cursor = (self.medley.cursor
                    + if self.modifiers.shift_key() {
                        count - 1
                    } else {
                        1
                    })
                    % count
            }
            KeyCode::Enter | KeyCode::NumpadEnter => match self.medley.cursor {
                0 => self.open_medley_browser(),
                1..=3 => {
                    let count = [5, 10, 20][self.medley.cursor - 1];
                    let pool: Vec<_> = self
                        .game
                        .library
                        .iter()
                        .enumerate()
                        .filter(|(_, song)| suits_medley(song, self.settings.medley_tagged))
                        .map(|(i, _)| i)
                        .collect();
                    let mut bag = Vec::new();
                    let mut songs = Vec::new();
                    for _ in 0..count {
                        if pool.is_empty() {
                            break;
                        }
                        if bag.is_empty() {
                            bag = pool.clone();
                        }
                        // `next_random` is uniform in [0, 1); scale it to the bag.
                        let mut position =
                            ((self.next_random() * bag.len() as f64) as usize).min(bag.len() - 1);
                        if bag.len() > 1 && songs.last() == bag.get(position) {
                            position = (position + 1) % bag.len();
                        }
                        songs.push(bag.swap_remove(position));
                    }
                    if !songs.is_empty() {
                        self.start_medley_round(songs);
                    }
                }
                BACK => self.game.state = AppState::PlayerSelect,
                APPLAUSE => {
                    let volume = &mut self.settings.applause_volume;
                    let loud = rsing_library::Settings::default().applause_volume;
                    *volume = if *volume > 0 { 0 } else { loud };
                    self.save_settings();
                }
                row => self.change_medley_option(row, 1),
            },
            _ => {}
        }
    }
    pub(super) fn medley_queue_action(&mut self, action: usize) {
        if !self.medley.enabled || self.game.state != AppState::SongSelect {
            return;
        }
        match action {
            0 if !self.medley.queue.is_empty() => {
                self.start_medley_round(self.medley.queue.clone())
            }
            1 => self.medley.queue.clear(),
            i if i >= 2 && i - 2 < self.medley.queue.len() => {
                self.medley.queue.remove(i - 2);
            }
            _ => {}
        }
        self.song_select
            .set_queued_songs(&self.game.library, &self.medley.queue);
        if let Some(focus) = self.medley.browser_focus.as_mut() {
            *focus = (*focus).min(self.medley.queue.len() + 1);
        }
    }
    /// Sing the queue in a mixed order. The visible list stays as it is.
    pub(super) fn sing_shuffled(&mut self) {
        let choosing = self.medley.enabled && self.game.state == AppState::SongSelect;
        if !choosing || self.medley.queue.is_empty() {
            return;
        }
        let mut songs = self.medley.queue.clone();
        self.shuffle_songs(&mut songs);
        let songs = rsing_ui::medley_queue::artists_apart(songs, &self.game.library);
        self.start_medley_round(songs);
    }
    pub(super) fn medley_browser_key(&mut self, key: KeyCode) -> bool {
        if !self.medley.enabled || self.game.state != AppState::SongSelect {
            return false;
        }
        self.medley.browser_focus = None;
        let pages = match key {
            KeyCode::F9 => {
                match self.modifiers.shift_key() {
                    true => self.sing_shuffled(),
                    false => self.medley_queue_action(0),
                }
                return true;
            }
            KeyCode::Delete => {
                if !self.medley.queue.is_empty() {
                    // Action 1 clears the queue, and the entries follow it.
                    self.medley_queue_action(self.medley.queue.len() + 1);
                    // Show the end, where it was taken from.
                    self.medley.queue_top = None;
                }
                return true;
            }
            KeyCode::PageUp => -1,
            KeyCode::PageDown => 1,
            _ => return false,
        };
        if self.modifiers.shift_key() {
            self.medley.turn_queue(pages);
            return true;
        }
        // Keep navigation and random selection on the normal song-browser path.
        false
    }

    pub(super) fn start_medley_round(&mut self, songs: Vec<usize>) {
        self.medley.cancel();
        self.medley.error = None;
        self.medley.from_songs = false;
        self.medley.quick = false;
        self.medley.total = songs.len();
        self.medley.played = 0;
        self.medley.totals.clear();
        self.medley.songs.clear();
        self.medley.remaining = songs.into();
        self.next_medley();
    }
    fn next_medley(&mut self) {
        self.medley.end_ms = None;
        self.medley.sung_ms = None;
        if let Some(index) = self.medley.remaining.pop_front() {
            self.game.select_song(index);
            if self.medley.played > 0 {
                // Only the first excerpt is counted in; later excerpts follow
                // immediately, normally from the excerpt prefetched during play.
                self.game.countdown_ms = 0.0;
            }
        } else {
            if self.in_contest() {
                self.finish_contest_medley();
            } else {
                self.game.state = AppState::Results;
                self.record_open_round();
                self.open_results();
            }
            if self.game.state == AppState::Results {
                self.results_screen.pages.songs = std::mem::take(&mut self.medley.songs);
            }
        }
    }
    pub(super) fn prepare_medley(&mut self) {
        self.medley.poll();
        if !self.medley.enabled {
            return;
        }
        let entry = match self.game.state {
            AppState::Countdown => {
                if self.medley.error.is_some() {
                    self.leave_medley(self.game.session.song_index, true);
                    return;
                }
                self.game.selected_song()
            }
            // The song before is still in memory, and two are enough.
            AppState::Gameplay if self.medley.parting.is_some() => return,
            // Prefetch the next excerpt while the current one plays, so it can
            // start without a count-in. Its failure surfaces when it is due and
            // is not worth another attempt in every frame until then.
            AppState::Gameplay | AppState::ConfirmExit if self.medley.error.is_none() => self
                .medley
                .remaining
                .front()
                .and_then(|&index| self.game.library.get(index)),
            _ => return,
        };
        if !self.medley.pending && self.medley.ready.is_none() {
            if let Some(entry) = entry {
                let lead_ms = self.settings.medley_lead as f64 * 1000.0;
                let shown = self.settings.singing.video.while_singing();
                let ahead_ms = self.settings.picture_offset_ms as f64;
                self.medley.pending = self
                    .medley
                    .tx
                    .send(Job::Prepare {
                        epoch: self.medley.epoch,
                        entry: Box::new(entry.clone()),
                        lead_ms,
                        ahead_ms: shown.then_some(ahead_ms),
                    })
                    .is_ok();
                if !self.medley.pending {
                    self.medley.error = Some("Medley unavailable. Choose another song or retry.");
                }
            }
        }
    }
    pub(super) fn begin_medley(&mut self) {
        let Some(mut ready) = self.medley.ready.take() else {
            self.game.state = AppState::Countdown;
            return;
        };
        let mut audio = AudioPlayer::new(Some(ready.clock.clone()));
        let start = ready.clock.position_ms();
        audio.load_decoded(ready.audio);
        if let Some(entry) = self
            .game
            .session
            .song_index
            .and_then(|i| self.game.library.get(i))
        {
            self.accompaniment
                .attach(&audio, entry, Some(ready.length_ms), self.settings.demucs);
        }
        let [first_note_ms, last_note_ms] = ready.sung_ms;
        audio.set_swell(rsing_audio::Swell {
            start_ms: start,
            full_ms: first_note_ms,
            leave_ms: last_note_ms,
            end_ms: ready.end_ms,
        });
        audio.seek_softly(start);
        if let Some(parting) = &mut self.medley.parting {
            parting.hurry(first_note_ms - QUIET_MS - start);
        }
        let num_players = self.game.session.num_players.max(1);
        let mut mic = self.take_mic(num_players);
        // Excerpts are not recorded.
        mic.keep_all(false);
        let difficulties = self.round_difficulties(num_players);
        let mut engine = rsing_ui::GameplayEngine::new(
            &ready.song,
            num_players,
            44100,
            2048,
            ready.clock,
            difficulties[0],
        );
        self.configure_engine(&mut engine);
        let song_start::Stage { voices, mut show } = {
            let view = self.stage_view();
            self.counting.take_stage(&ready.song, view)
        };
        show.start_hidden(self.hidden_parts());
        self.appoint_referee(&engine, &voices[0].model, &mut show);
        self.stage_extras.reset_vocal_hint();
        self.set_the_stage(&audio, &engine, &voices, &mut show, ready.end_ms);
        audio.start();
        if !audio.is_playing() {
            mic.stop();
            self.medley.retire_video(ready.video.take());
            self.medley.error = Some("Medley unavailable. Choose another song or retry.");
            self.leave_medley(None, true);
            return;
        }
        let video_gap_ms = self.video_gap_ms(&ready.song.metadata);
        let shown = self.settings.singing.video.while_singing();
        self.ui_motion.start_revision = self.ui_motion.start_revision.wrapping_add(1);
        self.medley.end_ms = Some(ready.end_ms.min(audio.duration_ms()));
        self.medley.sung_ms = Some([first_note_ms, last_note_ms]);
        self.medley.applauded = false;
        self.screen = Screen::Gameplay(Box::new(GameplaySession {
            song: ready.song,
            voices,
            engine,
            audio,
            video: ready.video.map(|video| self.song_videos.adopt(video)),
            mic,
            num_players,
            names: self.game.players.names.clone(),
            recording: None,
            show,
            audio_duration_ms: Some(ready.end_ms),
            audio_started: true,
            paused: false,
            playback: Playback {
                start_ms: start,
                // The seconds before the first note are counted down.
                continues_at_ms: Some(first_note_ms),
                lead_in: true,
                video_path: ready.video_file.clone().filter(|_| shown),
                video_file: ready.video_file,
                video_gap_ms,
                ..Default::default()
            },
        }));
    }
    /// How long the points stay when an excerpt is complete, so that everybody
    /// sees who has won. Where no points are shown there is nothing to wait for.
    pub(super) fn medley_pause_ms(&self) -> f64 {
        let shown = !self.hidden_parts().scores && self.stage_view() != StageView::Lyrics;
        match shown {
            true => self.settings.medley_pause as f64 * 1000.0,
            false => 0.0,
        }
    }
    /// People clap where the last note ends, but never into a pause, into the
    /// next singing or for somebody who leaves. The same holds for the song that
    /// fades out under the next one. Called once per frame.
    pub(super) fn applaud_medley(&mut self) {
        let sounding = match &self.screen {
            Screen::Gameplay(session) if session.runs() => Some(session.audio.position_ms()),
            _ => None,
        };
        let mut may_go_on = match self.game.state {
            AppState::Gameplay => sounding.is_some() || matches!(self.screen, Screen::None),
            AppState::Countdown | AppState::Results => true,
            // The same in a contest.
            AppState::ChallengeTable | AppState::Party => true,
            _ => false,
        };
        let medley = &mut self.medley;
        if let (AppState::Gameplay, Some(now_ms), Some([first_ms, last_ms])) =
            (self.game.state, sounding, medley.sung_ms)
        {
            let wanted = self.settings.applause_volume > 0;
            if now_ms < last_ms {
                // After a pause the end may be sung once more.
                medley.applauded = false;
                may_go_on &= now_ms < first_ms - QUIET_MS;
                if wanted && now_ms >= last_ms - WAKE_MS {
                    self.sounds.wake();
                }
            } else if wanted && !medley.applauded {
                medley.applauded = true;
                medley.clapping = true;
                self.sounds.applaud();
            }
        }
        if medley.clapping && !may_go_on {
            medley.clapping = false;
            self.sounds.hush();
        }
        // The song before goes the same way. Letting go of it is a short fade.
        let volume = self.settings.singing.song_volume as f64 / 100.0;
        let fades = |parting: &mut Parting| may_go_on && parting.fades(volume);
        if !medley.parting.as_mut().is_some_and(fades) {
            medley.parting = None;
        }
    }
    pub(super) fn finish_medley(&mut self, mut session: Box<GameplaySession>) {
        let completed = self
            .medley
            .end_ms
            .is_some_and(|end| session.audio.position_ms() + 1.0 >= end);
        self.results = session.result_rows();
        session.mic.stop();
        if !completed {
            self.medley.error = Some("Medley unavailable. Choose another song or retry.");
            self.leave_medley(None, true);
            return;
        }
        self.log_round(&session);
        let label = song_label(&self.game);
        let page = results_pages::SongPage::new(label, self.results.clone());
        self.medley.songs.push(page);
        for (i, result) in self.results.iter().enumerate() {
            if let Some(total) = self.medley.totals.get_mut(i) {
                total.score += result.score;
                total.mic_failed |= result.mic_failed;
                total.mic_muted |= result.mic_muted;
                if let (Some(total), Some(part)) = (&mut total.parts, &result.parts) {
                    total.notes += part.notes;
                    total.golden += part.golden;
                    total.line_bonus += part.line_bonus;
                }
                total.hit_count += result.hit_count;
                total.scored_count += result.scored_count;
                total.longest_streak = total.longest_streak.max(result.longest_streak);
                total.performance.append(result.performance.clone());
            } else {
                self.medley.totals.push(result.clone());
            }
        }
        self.medley.played += 1;
        self.medley.parting = Some(Parting::new(session.audio));
        if self.medley.remaining.is_empty() {
            self.results = std::mem::take(&mut self.medley.totals);
            for row in &mut self.results {
                row.score = (row.score + self.medley.played as i64 / 2) / self.medley.played as i64;
                row.parts = row.parts.map(|sum| {
                    let average = |points: i64| points as f64 / self.medley.played as f64;
                    let sums = [sum.notes, sum.golden, sum.line_bonus];
                    rsing_scoring::ScoreParts::split(row.score, sums.map(average))
                });
                row.performance.average_over(self.medley.played);
                row.percent = if row.scored_count == 0 {
                    0.0
                } else {
                    100.0 * row.hit_count as f64 / row.scored_count as f64
                };
            }
        }
        self.next_medley();
    }
}

fn bounds(index: usize) -> [f32; 4] {
    match index {
        0 => [80.0, 162.0, 1120.0, 146.0],
        1..=3 => [80.0 + (index - 1) as f32 * 384.0, 324.0, 352.0, 188.0],
        LEAD => [80.0, 528.0, 544.0, 44.0],
        APPLAUSE => [656.0, 528.0, 544.0, 44.0],
        PAUSE => [80.0, 582.0, 544.0, 44.0],
        _ => [80.0, 640.0, 180.0, 44.0],
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    mode: &MedleyMode,
    settings: &rsing_library::Settings,
    library: &[rsing_library::SongIndexEntry],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    use rsing_ui::starlight::{label, panel};
    let scale = rsing_ui::viewport_scale(w, h);
    let left = (w - 1280.0 * scale) / 2.0;
    label(
        text,
        gpu,
        list,
        tr("Medley"),
        left + 80.0 * scale,
        46.0 * scale,
        FontSpec::heading(52.0 * scale),
        rsing_render::TEXT,
        1120.0 * scale,
    );
    label(
        text,
        gpu,
        list,
        tr("Build a medley"),
        left + 80.0 * scale,
        116.0 * scale,
        FontSpec::body(24.0 * scale),
        rsing_render::TEXT_DIM,
        1120.0 * scale,
    );
    for i in 0..4 {
        let [x, y, cw, ch] = bounds(i);
        let r = Rect::new(left + x * scale, y * scale, cw * scale, ch * scale);
        let accent = [ACCENT2, ACCENT, ACCENT_HOT, rsing_render::GOLD][i];
        panel(list, r, scale, accent);
        if mode.cursor == i {
            list.gradient(
                r.x,
                r.y,
                r.w,
                r.h,
                20.0 * scale,
                rsing_render::PANEL.lerp(accent, 0.25),
                rsing_render::PANEL,
                true,
            );
            list.rrect_stroke(r.x, r.y, r.w, r.h, 20.0 * scale, 2.0 * scale, accent);
        }
        hits.push(HitRegion::new(r, Action::Menu(i)).rounded(20.0 * scale));
        if i == mode.cursor {
            rsing_ui::motion::mark_focus(Action::Menu(i), r, 20.0 * scale);
        }
        if i == 0 {
            list.rrect(
                r.x + 28.0 * scale,
                r.y + 26.0 * scale,
                94.0 * scale,
                94.0 * scale,
                24.0 * scale,
                accent.with_alpha(0.15),
            );
            rsing_render::draw_icon(
                list,
                "mic",
                Rect::new(
                    r.x + 52.0 * scale,
                    r.y + 50.0 * scale,
                    46.0 * scale,
                    46.0 * scale,
                ),
                accent,
            );
            label(
                text,
                gpu,
                list,
                tr("Free choice"),
                r.x + 150.0 * scale,
                r.y + 25.0 * scale,
                FontSpec::heading(35.0 * scale),
                rsing_render::TEXT,
                800.0 * scale,
            );
            label(
                text,
                gpu,
                list,
                tr("Build your own queue · up to 90 songs"),
                r.x + 150.0 * scale,
                r.y + 85.0 * scale,
                FontSpec::body(23.0 * scale),
                rsing_render::TEXT_DIM,
                840.0 * scale,
            );
            rsing_render::draw_icon(
                list,
                "arrow_right",
                Rect::new(
                    r.right() - 66.0 * scale,
                    r.y + 55.0 * scale,
                    36.0 * scale,
                    36.0 * scale,
                ),
                accent,
            );
        } else {
            label(
                text,
                gpu,
                list,
                ["", "5", "10", "20"][i],
                r.x + 28.0 * scale,
                r.y + 8.0 * scale,
                FontSpec::heading(76.0 * scale),
                rsing_ui::inks::ink(accent, 3.0),
                r.w - 56.0 * scale,
            );
            label(
                text,
                gpu,
                list,
                tr("Random medleys"),
                r.x + 28.0 * scale,
                r.y + 116.0 * scale,
                FontSpec::body(25.0 * scale),
                rsing_render::TEXT,
                r.w - 56.0 * scale,
            );
            label(
                text,
                gpu,
                list,
                tr("Draw songs at random"),
                r.x + 28.0 * scale,
                r.y + 155.0 * scale,
                FontSpec::body(18.0 * scale),
                rsing_render::TEXT_DIM,
                r.w - 56.0 * scale,
            );
        }
    }
    let mut c = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left,
    };
    for (row, name) in [
        (LEAD, "Time to the first note"),
        (APPLAUSE, "Applause between songs"),
        (PAUSE, "Pause after each song"),
    ] {
        let value = setting_of(row).map_or(String::new(), |setting| setting.value(settings));
        let [x, y, w, h] = bounds(row);
        let color = rsing_render::TEXT;
        c.label(tr(name), x, y + 10.0, 20.0, w - 224.0, color);
        c.stepper(
            &value,
            [x + w - 212.0, y, 212.0, h],
            [
                Action::Setting(row, -1),
                Action::Menu(row),
                Action::Setting(row, 1),
            ],
            mode.cursor == row,
            false,
        );
    }
    c.button(
        tr("Back"),
        bounds(BACK),
        Action::Menu(BACK),
        mode.cursor == BACK,
    );
    let hint = mode.error.unwrap_or(
        if library
            .iter()
            .any(|song| suits_medley(song, settings.medley_tagged))
        {
            "Medley scores are shown for this round only"
        } else {
            "No suitable medley songs found"
        },
    );
    c.label(tr(hint), 290.0, 653.0, 19.0, 910.0, rsing_render::TEXT_DIM);
}

/// Opaque sidebar is emitted after all carousel layers. Its actions are separate
/// from Enter-to-enqueue, and remain reachable without leaving song browsing.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_queue(
    mode: &MedleyMode,
    library: &[rsing_library::SongIndexEntry],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let scale = rsing_ui::viewport_scale(w, h);
    let x = w * BROWSER_FRACTION;
    list.rrect(x, 0.0, w - x, h, 0.0, rsing_render::PANEL);
    list.rrect(x, 0.0, scale, h, 0.0, rsing_render::PANEL_BORDER);
    let width = (w - x) / scale;
    let mut c = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left: x,
    };
    c.label(
        &numbered("Your queue · {n}/90", mode.queue.len()),
        22.0,
        35.0,
        25.0,
        width - 44.0,
        rsing_render::TEXT,
    );
    c.label(
        &pad::hint("Enter adds the selected song"),
        22.0,
        78.0,
        17.0,
        width - 44.0,
        rsing_render::TEXT_DIM,
    );
    let window = queue_window(mode.queue.len(), mode.queue_top);
    let row_y = |row: usize| 119.0 + row as f32 * 42.0;
    if window.len() < mode.queue.len() {
        // The last row turns the pages.
        let y = row_y(QUEUE_ROWS - 1);
        for (icon, bx, pages) in [("arrow_left", 22.0, -1), ("arrow_right", width - 67.0, 1)] {
            let rect = Rect::new(x + bx * scale, y * scale, 45.0 * scale, 35.0 * scale);
            let radius = 10.0 * scale;
            let size = 18.0 * scale;
            c.list.rrect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                radius,
                rsing_render::SURFACE,
            );
            let place = Rect::new(
                rect.centerx() - size / 2.0,
                rect.centery() - size / 2.0,
                size,
                size,
            );
            rsing_render::draw_icon(c.list, icon, place, rsing_render::TEXT_DIM);
            let action = Action::MedleyPage(pages);
            c.hits.push(HitRegion::new(rect, action).rounded(radius));
        }
        let shown = format!("{}–{}", window.start + 1, window.end);
        let room = width - 160.0;
        c.label(&shown, 80.0, y + 7.0, 17.0, room, rsing_render::TEXT_DIM);
    }
    for (row, i) in window.enumerate() {
        if let Some(song) = mode.queue.get(i).and_then(|&index| library.get(index)) {
            c.button(
                &format!("{}. {}", i + 1, song.title),
                [22.0, row_y(row), width - 44.0, 35.0],
                Action::MedleyQueue(i + 2),
                mode.browser_focus == Some(i + 2),
            );
        }
    }
    if mode.queue.is_empty() {
        c.label(
            tr("Choose songs for your medley"),
            22.0,
            170.0,
            20.0,
            width - 44.0,
            rsing_render::TEXT_DIM,
        );
    }
    let status = if mode.queue.len() == QUEUE_LIMIT {
        "Queue full · select an entry to remove"
    } else {
        "Select an entry to remove it"
    };
    c.label(
        tr(status),
        22.0,
        552.0,
        17.0,
        width - 44.0,
        rsing_render::TEXT_DIM,
    );
    let start = Rect::new(
        x + 22.0 * scale,
        588.0 * scale,
        (width - 44.0) * scale,
        48.0 * scale,
    );
    let available = !mode.queue.is_empty();
    c.list.rrect(
        start.x,
        start.y,
        start.w,
        start.h,
        12.0 * scale,
        if available {
            ACCENT2
        } else {
            rsing_render::SURFACE
        },
    );
    if mode.browser_focus == Some(0) {
        c.list.rrect_stroke(
            start.x - 3.0 * scale,
            start.y - 3.0 * scale,
            start.w + 6.0 * scale,
            start.h + 6.0 * scale,
            15.0 * scale,
            2.0 * scale,
            rsing_render::TEXT,
        );
    }
    rsing_ui::starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        tr("Sing now"),
        start,
        FontSpec::body(21.0 * scale),
        if available {
            BG
        } else {
            rsing_render::TEXT_DIM
        },
        Some("mic"),
    );
    if available {
        c.hits
            .push(HitRegion::new(start, Action::MedleyQueue(0)).rounded(12.0 * scale));
    }
    let half = (width - 54.0) / 2.0;
    let several = mode.queue.len() > 1;
    let clear = match several {
        true => [32.0 + half, 646.0, half, 34.0],
        false => [22.0, 646.0, width - 44.0, 34.0],
    };
    if several {
        let mixed = [22.0, 646.0, half, 34.0];
        c.button(tr("Sing shuffled"), mixed, Action::MedleyShuffled, false);
    }
    c.button(
        tr("Clear queue"),
        clear,
        Action::MedleyQueue(1),
        mode.browser_focus == Some(1),
    );
    c.label(
        &pad::with_actions(&pad::hint(if several {
            "F9: sing now · Shift+F9: shuffled"
        } else {
            "F9: sing now"
        })),
        22.0,
        694.0,
        14.0,
        width - 44.0,
        rsing_render::TEXT_DIM,
    );
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use std::time::Instant;
    const LEAD_MS: f64 = 2_000.0;

    pub(crate) fn entry(index: usize) -> rsing_library::SongIndexEntry {
        rsing_library::SongIndexEntry {
            title: format!("Synthetic {index}"),
            artist: "Test".into(),
            lyrics: Default::default(),
            txt_path: format!("/missing-medley/{index}.txt").into(),
            folder: "/missing-medley".into(),
            category: "Test".into(),
            metadata: Default::default(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
            medley: (index < 7).then_some(Medley {
                start_beat: 16.0,
                end_beat: 48.0,
                automatic: false,
            }),
        }
    }
    pub(crate) fn app() -> App {
        App::from_library(
            (0..9).map(entry).collect(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        )
    }
    #[test]
    fn queue_is_bounded_editable_and_sing_remains_unfiltered() {
        let mut app = app();
        app.game.library = (0..QUEUE_LIMIT + 2)
            .map(|i| {
                let mut song = entry(i);
                song.medley = entry(0).medley;
                song
            })
            .collect();
        app.open_medley();
        app.game.confirm_players(vec!["Guest".into()]);
        app.game.state = AppState::Medley;
        app.medley_key(KeyCode::Enter);
        app.song_select
            .set_filter("Synthetic 33".into(), &app.game.library);
        for _ in 0..12 {
            app.key_down(KeyCode::Enter, None);
        }
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(app.medley.queue, vec![33]);
        assert_eq!(app.song_select.filter, "Synthetic 33");
        for i in (0..QUEUE_LIMIT + 2).rev() {
            app.song_select
                .set_filter(format!("Synthetic {i}"), &app.game.library);
            app.key_down(KeyCode::Enter, None);
        }
        assert_eq!(app.medley.queue.len(), QUEUE_LIMIT);
        assert_eq!(
            app.medley
                .queue
                .iter()
                .collect::<std::collections::HashSet<_>>()
                .len(),
            QUEUE_LIMIT
        );
        app.medley_queue_action(QUEUE_LIMIT + 1);
        assert_eq!(app.medley.queue.len(), QUEUE_LIMIT - 1);
        // The first Esc ends the search.
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Medley);
        app.medley.cursor = 0;
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.medley.queue.len(), QUEUE_LIMIT - 1);
        app.key_down(KeyCode::F9, None);
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.medley.remaining.len(), QUEUE_LIMIT - 2);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Medley);
        assert!(app.medley.remaining.is_empty());
        app.start_sing();
        assert!(!app.song_select.medley_only);
        assert!(!app.medley.enabled);
    }
    #[test]
    fn a_queue_is_sung_in_a_mixed_order_and_stays_as_it_is() {
        let mut app = app();
        app.open_medley();
        app.game.state = AppState::Medley;
        app.medley_key(KeyCode::Enter);
        app.sing_shuffled();
        assert_eq!(app.game.state, AppState::SongSelect, "nothing to sing yet");
        let mut orders = std::collections::HashSet::new();
        for index in 0..7 {
            app.game.library[index].artist = if index < 4 { "Ann" } else { "Ben" }.into();
        }
        for round in 0..12 {
            app.medley.queue = (0..7).collect();
            if round % 2 == 0 {
                app.modifiers = ModifiersState::SHIFT;
                app.key_down(KeyCode::F9, None);
                app.modifiers = ModifiersState::empty();
            } else {
                app.mouse_action(Action::MedleyShuffled);
            }
            assert_eq!(app.game.state, AppState::Countdown);
            assert_eq!(app.medley.queue, (0..7).collect::<Vec<_>>());
            let first = app.game.session.song_index.unwrap();
            let songs: Vec<_> = std::iter::once(first)
                .chain(app.medley.remaining.iter().copied())
                .collect();
            // Four songs of Ann and three of Ben leave only one order of names.
            let of_ann: Vec<_> = songs.iter().map(|&song| song < 4).collect();
            assert_eq!(of_ann, [true, false, true, false, true, false, true]);
            assert_eq!(app.medley.total, 7);
            orders.insert(songs);
            app.game.state = AppState::SongSelect;
        }
        assert!(orders.len() > 1);
    }
    #[test]
    fn queued_songs_disappear_and_return_when_removed() {
        let mut app = app();
        app.open_medley();
        app.game.state = AppState::Medley;
        app.medley_key(KeyCode::Enter);
        for expected in 0..7 {
            assert_eq!(app.song_select.selected(&app.game.library), Some(expected));
            app.key_down(KeyCode::Enter, None);
            assert_eq!(
                app.song_select.visible(&app.game.library).len(),
                6 - expected
            );
        }
        assert_eq!(app.song_select.selected(&app.game.library), None);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.medley.queue.len(), 7);
        app.key_down(KeyCode::Tab, None);
        assert_eq!(app.song_select.selected(&app.game.library), None);
        app.medley_queue_action(5);
        assert_eq!(app.song_select.selected(&app.game.library), Some(3));
        app.song_select
            .set_filter("Synthetic 3".into(), &app.game.library);
        app.key_down(KeyCode::Enter, None);
        assert!(app.song_select.visible(&app.game.library).is_empty());
        assert_eq!(app.song_select.filter, "Synthetic 3");
        app.medley_queue_action(1);
        assert_eq!(app.song_select.selected(&app.game.library), Some(3));
        app.song_select.set_filter(String::new(), &app.game.library);
        assert_eq!(app.song_select.visible(&app.game.library).len(), 7);
        assert_eq!(app.song_select.selected(&app.game.library), Some(3));
        app.key_down(KeyCode::Enter, None);
        app.key_down(KeyCode::Escape, None);
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.song_select.visible(&app.game.library).len(), 6);
        assert_eq!(app.song_select.selected(&app.game.library), Some(0));
    }

    #[test]
    fn random_rounds_exclude_ineligible_and_refill_without_adjacent_repeats() {
        let mut app = app();
        app.open_medley();
        for (cursor, count) in [(1, 5), (2, 10), (3, 20)] {
            app.medley.cursor = cursor;
            app.medley_key(KeyCode::Enter);
            let songs: Vec<_> = std::iter::once(app.game.session.song_index.unwrap())
                .chain(app.medley.remaining.iter().copied())
                .collect();
            assert_eq!(songs.len(), count);
            assert!(songs.iter().all(|&i| i < 7));
            assert!(songs.windows(2).all(|w| w[0] != w[1]));
            for chunk in songs.chunks(7) {
                assert_eq!(
                    chunk.iter().collect::<std::collections::HashSet<_>>().len(),
                    chunk.len()
                );
            }
        }
        app.game.library.clear();
        app.game.state = AppState::Medley;
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.game.state, AppState::Medley);
    }
    #[test]
    fn random_rounds_differ_between_sessions() {
        let mut firsts = std::collections::HashSet::new();
        let mut orders = std::collections::HashSet::new();
        for seed in 1..=40u64 {
            let mut app = app();
            app.rng_state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
            app.open_medley();
            app.medley.cursor = 1;
            app.medley_key(KeyCode::Enter);
            let first = app.game.session.song_index.unwrap();
            firsts.insert(first);
            orders.insert(
                std::iter::once(first)
                    .chain(app.medley.remaining.iter().copied())
                    .collect::<Vec<_>>(),
            );
        }
        assert_eq!(firsts.len(), 7, "every eligible song can open a round");
        assert!(orders.len() > 30, "round orders vary: {}", orders.len());
    }
    #[test]
    fn search_and_categories_never_expose_ineligible_songs() {
        let mut lib: Vec<_> = (0..9).map(entry).collect();
        lib[8].category = "Excluded".into();
        let mut state = rsing_ui::SongSelectState::for_medley(&lib);
        assert_eq!(state.categories, ["Test"]);
        assert_eq!(state.visible(&lib).len(), 7);
        state.set_filter("Synthetic".into(), &lib);
        assert_eq!(state.visible(&lib).len(), 7);
        state.set_filter("Synthetic 8".into(), &lib);
        assert!(state.visible(&lib).is_empty());
    }
    fn session(score: bool) -> Box<GameplaySession> {
        let source = rsing_format::parse_song("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#MEDLEYSTARTBEAT:16\n#MEDLEYENDBEAT:48\n: 0 16 0 Intro\n- 16\n* 16 32 0 Chorus\n- 48\n: 48 32 0 Outro\nE\n");
        let section = rsing_format::medley::select(&source).unwrap();
        let song = section.excerpt(&source);
        let clock = Arc::new(SongClock::new());
        let mut audio = AudioPlayer::new(Some(clock.clone()));
        audio.load_decoded(Arc::new(DecodedAudio {
            samples: vec![0.0; 8000],
            channels: 1,
            sample_rate: 1000,
        }));
        let mut engine = rsing_ui::GameplayEngine::new(
            &song,
            1,
            44100,
            2048,
            clock.clone(),
            rsing_scoring::Difficulty::Hard,
        );
        for beat in 16..48 {
            clock.set_position_ms((beat as f64 + 0.5) * 125.0 + engine.mic_delay_ms());
            engine.record_pitch(0, score.then_some(0.0));
        }
        audio.seek(6500.0);
        Box::new(GameplaySession {
            voices: rsing_ui::SongVoice::all(&song),
            song,
            engine,
            audio,
            video: None,
            mic: rsing_platform::mic::MicCapture::new(44100, 2048, 1),
            num_players: 1,
            names: vec!["Guest".into()],
            recording: None,
            show: Default::default(),
            audio_duration_ms: Some(6500.0),
            audio_started: true,
            paused: false,
            playback: Default::default(),
        })
    }
    /// Whether a song can be heard here. A missing device shows only after the start.
    fn has_sound() -> bool {
        let mut audio = session(true).audio;
        let from_ms = audio.position_ms();
        audio.start();
        let deadline = Instant::now() + std::time::Duration::from_secs(3);
        while audio.is_playing() && Instant::now() < deadline {
            if audio.position_ms() > from_ms {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        eprintln!("skipped: no audio device");
        false
    }
    #[test]
    fn excerpts_normalize_and_rounds_advance_then_average() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.medley.end_ms = Some(6500.0);
        app.game.state = AppState::Gameplay;
        app.finish_medley(session(true));
        assert_eq!(app.results[0].score, 10000);
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.session.song_index, Some(1));
        assert!(
            app.game.countdown_ms <= 0.0,
            "later excerpts start without a count-in"
        );
        app.game.tick_countdown(0.0);
        assert_eq!(app.game.state, AppState::Gameplay);
        app.medley.end_ms = Some(6500.0);
        app.game.state = AppState::Gameplay;
        app.finish_medley(session(false));
        assert_eq!(app.game.state, AppState::Results);
        assert_eq!(app.results[0].score, 5000);
        assert_eq!(app.medley.played, 2);
        // The parts, the map and the show belong to both excerpts.
        let parts = app.results[0].parts.unwrap();
        assert_eq!(parts.notes + parts.golden + parts.line_bonus, 5000);
        let strip = &app.results_screen.review.strips[0];
        let lines = session(true).song.lines.len();
        assert_eq!(strip.blocks.len(), 2 * lines);
        assert_eq!(strip.blocks[0].coverage, 1.0);
        assert_eq!(strip.blocks[lines].coverage, 0.0);
        // Only one way leads on, and the medley song is not sung again.
        app.show_for(5000.0);
        for key in [KeyCode::KeyR, KeyCode::ArrowLeft, KeyCode::F7] {
            app.key_down(key, None);
            assert_eq!(app.game.state, AppState::Results);
        }
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Medley);
    }
    #[test]
    fn the_points_stay_for_a_while_where_points_are_shown() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.game.state = AppState::Gameplay;
        assert_eq!(app.medley_pause_ms(), 3_000.0, "out of the box");
        app.medley.sung_ms = Some([2_000.0, 4_500.0]);
        assert!(!app.medley.is_sung(4_499.0) && app.medley.is_sung(4_500.0));
        app.medley.end_ms = Some(6_500.0);
        for (now_ms, pause_ms, over) in [
            (6_499.0, 0.0, false),
            (6_500.0, 0.0, true),
            (9_499.0, 3_000.0, false),
            (9_500.0, 3_000.0, true),
        ] {
            assert_eq!(app.medley.is_over(now_ms, pause_ms), over, "{now_ms}");
        }
        app.settings.medley_pause = 0;
        assert_eq!(app.medley_pause_ms(), 0.0);
        app.settings.medley_pause = MEDLEY_PAUSE_MAX;
        assert_eq!(app.medley_pause_ms(), 10_000.0);
        // Nobody waits for points that are not there.
        app.hidden.scores = true;
        assert_eq!(app.medley_pause_ms(), 0.0);
        app.hidden.scores = false;
        app.settings.stage_view = StageView::Focus;
        assert_eq!(app.medley_pause_ms(), 10_000.0);
        app.settings.stage_view = StageView::Lyrics;
        assert_eq!(app.medley_pause_ms(), 0.0);
        app.medley.cancel();
        assert!(!app.medley.is_over(60_000.0, 0.0), "no excerpt, no end");
        assert!(!app.medley.is_sung(60_000.0));
    }
    #[test]
    fn the_next_song_begins_after_the_pause() {
        if !has_sound() {
            return;
        }
        for (pause_s, over_ms) in [(0, 6_600.0), (1, 7_600.0)] {
            let mut app = app();
            app.settings.medley_pause = pause_s;
            app.open_medley();
            app.start_medley_round(vec![0, 1]);
            let mut playing = session(true);
            playing.audio.start();
            let clock = playing.audio.clock().clone();
            app.medley.end_ms = Some(6_600.0);
            app.screen = Screen::Gameplay(playing);
            app.game.state = AppState::Gameplay;
            let deadline = Instant::now() + std::time::Duration::from_secs(10);
            while matches!(app.screen, Screen::Gameplay(_)) {
                assert!(Instant::now() < deadline, "the excerpt does not end");
                std::thread::sleep(std::time::Duration::from_millis(5));
                app.draw();
            }
            // The sound would last until 8,000.
            let now_ms = clock.position_ms();
            assert!((over_ms..over_ms + 300.0).contains(&now_ms), "{now_ms}");
            assert_eq!(app.medley.played, 1);
            assert_eq!(app.game.session.song_index, Some(1));
        }
    }
    #[test]
    fn the_song_before_is_silent_when_somebody_sings() {
        let mut parting = Parting::new(session(true).audio);
        assert_eq!((parting.heard_ms, parting.end_ms), (6_500.0, 9_500.0));
        parting.hurry(8_000.0);
        assert_eq!(parting.end_ms, 9_500.0, "a long intro changes nothing");
        parting.hurry(1_200.0);
        assert_eq!(parting.end_ms, 7_700.0);
        // The next song begins with its first note.
        parting.hurry(-1_000.0);
        assert_eq!(parting.end_ms, 6_500.0);
        assert!(!parting.fades(1.0));
    }
    #[test]
    fn one_song_plays_on_until_the_next_has_taken_over() {
        if !has_sound() {
            return;
        }
        let folder =
            std::env::temp_dir().join(format!("rsing-medley-cross-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let chart = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#AUDIO:audio.wav\n#MEDLEYSTARTBEAT:32\n#MEDLEYENDBEAT:48\n: 32 16 0 Chorus\nE\n";
        std::fs::write(folder.join("song.txt"), chart).unwrap();
        std::fs::write(folder.join("audio.wav"), crate::tests::silent_wav(30_000)).unwrap();
        let mut app = app();
        for song in &mut app.game.library {
            song.folder = folder.clone();
            song.txt_path = folder.join("song.txt");
        }
        (app.settings.medley_lead, app.settings.medley_pause) = (2, 1);
        app.open_medley();
        app.start_medley_round(vec![0, 1, 2]);
        app.game.countdown_ms = 1.0;
        let deadline = Instant::now() + std::time::Duration::from_secs(20);
        let frame = |app: &mut App| {
            assert!(Instant::now() < deadline, "{:?}", app.game.state);
            std::thread::sleep(std::time::Duration::from_millis(5));
            app.draw();
            match &app.screen {
                Screen::Gameplay(session) => Some(session.audio.position_ms()),
                Screen::None => None,
            }
        };
        while frame(&mut app).is_none() {}
        // The first song: sung from 4 to 6 seconds, complete at 8.
        if let Screen::Gameplay(session) = &app.screen {
            session.audio.seek(7_800.0);
        }
        let mut last_ms = 0.0;
        while app.medley.played == 0 {
            last_ms = frame(&mut app).unwrap_or(last_ms);
        }
        assert!((8_900.0..9_300.0).contains(&last_ms), "{last_ms}");
        // It goes on under the next one, which is ready already, and gets quieter.
        let mut shares = Vec::new();
        let mut now_ms = 0.0;
        while let Some(parting) = &app.medley.parting {
            assert!(parting.audio.is_playing());
            shares.push(parting.share);
            assert!(!app.medley.pending, "never three songs in memory");
            now_ms = frame(&mut app).unwrap_or(now_ms);
        }
        assert!(shares.len() > 20, "{shares:?}");
        assert!(shares.windows(2).all(|pair| pair[1] <= pair[0]));
        assert!(*shares.last().unwrap() < 0.2, "{shares:?}");
        // It has gone a second before the first note at 4,000, and not much earlier.
        assert!((2_700.0..3_200.0).contains(&now_ms), "{now_ms}");
        assert_eq!((app.game.state, app.medley.played), (AppState::Gameplay, 1));
        frame(&mut app);
        assert!(app.medley.pending || app.medley.ready.is_some());
        // Whoever leaves hears nothing of it any more.
        app.medley.parting = Some(Parting::new(session(true).audio));
        app.abort_song();
        app.applaud_medley();
        assert!(app.medley.parting.is_none());
        drop(app);
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn an_excerpt_counts_when_the_sound_dies_in_the_pause_for_the_points() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.medley.end_ms = Some(6_400.0);
        // It has stopped at 6,500, long before the pause is over.
        app.screen = Screen::Gameplay(session(true));
        app.game.state = AppState::Gameplay;
        app.draw();
        assert_eq!((app.medley.played, app.medley.error), (1, None));
        assert_eq!(app.results[0].score, 10_000);
    }
    #[test]
    fn only_the_first_excerpt_is_counted_in_and_the_next_is_prefetched_during_play() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.countdown_ms, 3000.0);
        app.prepare_medley();
        assert!(
            app.medley.pending,
            "the first excerpt loads during its count-in"
        );
        let deadline = Instant::now() + std::time::Duration::from_secs(3);
        while app.medley.pending && Instant::now() < deadline {
            app.medley.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        // The synthetic first entry has no media; clear that outcome and
        // continue as if it had started.
        app.medley.error = None;
        app.game.state = AppState::Gameplay;
        app.prepare_medley();
        assert!(app.medley.pending, "the next excerpt loads while singing");
        while app.medley.pending && Instant::now() < deadline {
            app.medley.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!app.medley.pending);
        // A failed prefetch does not interrupt the current excerpt ...
        app.prepare_medley();
        assert_eq!(app.game.state, AppState::Gameplay);
        // ... but stops the round once the next excerpt is due.
        app.medley.end_ms = Some(6500.0);
        app.finish_medley(session(true));
        assert_eq!(app.game.state, AppState::Countdown);
        app.prepare_medley();
        assert_eq!(app.game.state, AppState::Medley);
        assert!(app.medley.error.is_some());
        assert!(app.medley.remaining.is_empty());
    }
    #[test]
    fn a_failed_prefetch_is_not_repeated_in_every_frame_of_the_song() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.game.state = AppState::Gameplay;
        app.medley.error = Some("failed");
        for _ in 0..3 {
            app.prepare_medley();
            assert!(!app.medley.pending);
        }
    }
    #[test]
    fn the_next_excerpt_follows_a_video_that_was_changed_in_the_settings() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.screen = Screen::Gameplay(session(true));
        app.game.state = AppState::Gameplay;
        let (tx, jobs) = mpsc::channel();
        app.medley.tx = tx;
        let (results, rx) = mpsc::sync_channel(2);
        app.medley.rx = rx;
        app.medley.remaining = [1].into();
        (app.medley.pending, app.medley.ready) = (false, None);
        let asked = |jobs: &mpsc::Receiver<Job>| {
            let jobs = jobs.try_iter().filter_map(|job| match job {
                Job::Prepare {
                    epoch, ahead_ms, ..
                } => Some((epoch, ahead_ms)),
                Job::Retire(_) => None,
            });
            jobs.collect::<Vec<_>>()
        };
        app.prepare_medley();
        let first = asked(&jobs);
        assert_eq!(first.len(), 1);
        app.open_song_settings();
        app.settings.picture_offset_ms += 40;
        app.leave_settings();
        app.prepare_medley();
        assert!(asked(&jobs).is_empty(), "one job at a time");
        // The answer to the first question comes late and is not used.
        results.send((first[0].0, Err("late".into()))).unwrap();
        app.prepare_medley();
        assert!(app.medley.pending && app.medley.error.is_none());
        let second = asked(&jobs);
        assert_eq!(second.len(), 1);
        assert_eq!(second[0].1, first[0].1.map(|ahead_ms| ahead_ms + 40.0));
        // Nobody has changed the video: what is ready stays.
        app.open_song_settings();
        app.leave_settings();
        app.prepare_medley();
        assert!(asked(&jobs).is_empty());
    }
    #[test]
    fn a_prepared_excerpt_clears_an_earlier_failure() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        let (results, rx) = mpsc::sync_channel(2);
        app.medley.rx = rx;
        let prepared = |song: &Song| Prepared {
            song: song.clone(),
            audio: Arc::new(DecodedAudio {
                samples: vec![0.0; 10],
                channels: 1,
                sample_rate: 1000,
            }),
            length_ms: 10.0,
            video: None,
            video_file: None,
            clock: Arc::new(SongClock::new()),
            sung_ms: [2.0, 8.0],
            end_ms: 10.0,
            pictures: Some(Default::default()),
        };
        let song = session(true).song;
        app.medley.error = Some("failed");
        // A leftover of an earlier round says nothing about this one.
        let old = app.medley.epoch.wrapping_sub(1);
        results.send((old, Ok(prepared(&song)))).unwrap();
        app.medley.poll();
        assert!(app.medley.error.is_some() && app.medley.ready.is_none());
        results
            .send((app.medley.epoch, Ok(prepared(&song))))
            .unwrap();
        app.prepare_medley();
        assert!(app.medley.ready.is_some());
        assert_eq!(app.game.state, AppState::Countdown);
        // The count-in takes over its pictures and shows its stage.
        app.tick_start(16.0);
        let ready = app.medley.ready.as_ref().unwrap();
        assert!(ready.pictures.is_none());
        assert_eq!(ready.range().end_ms, Some(10.0));
    }
    #[test]
    fn an_excerpt_is_counted_down_to_its_first_note_and_applauded_after_its_last() {
        let mut app = app();
        app.settings.medley_lead = 6;
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.medley.played = 1;
        app.medley.sung_ms = Some([2000.0, 6000.0]);
        app.game.state = AppState::Gameplay;
        let mut playing = session(true);
        playing.playback.start_ms = 0.0;
        playing.playback.continues_at_ms = Some(2000.0);
        playing.playback.lead_in = true;
        assert_eq!(app.medley.title_ms(&playing.playback), 1_800.0);
        // After a pause another number counts, and nobody needs the title again.
        playing.playback.lead_in = false;
        assert_eq!(app.medley.title_ms(&playing.playback), 0.0);
        playing.playback.lead_in = true;
        app.medley.sung_ms = Some([6000.0, 8000.0]);
        playing.playback.continues_at_ms = Some(6000.0);
        assert_eq!(app.medley.title_ms(&playing.playback), 3_000.0);
        playing.audio.seek(5_990.0);
        assert_eq!(playing.run_up(), Some(6000.0));
        app.medley.sung_ms = Some([2000.0, 6000.0]);
        app.screen = Screen::Gameplay(playing);
        // How often people began to clap, and how often they had to stop.
        let heard = |app: &mut App, ms: f64, paused: bool| {
            if let Screen::Gameplay(session) = &mut app.screen {
                session.audio.seek(ms);
                session.paused = paused;
            }
            app.applaud_medley();
            (app.sounds.applauded(), app.sounds.hushed())
        };
        assert_eq!(heard(&mut app, 5_990.0, false), (0, 0));
        assert_eq!(heard(&mut app, 6_010.0, true), (0, 0), "not into a pause");
        assert_eq!(heard(&mut app, 6_010.0, false), (1, 0));
        assert_eq!(heard(&mut app, 6_030.0, false), (1, 0), "only once");
        assert_eq!(heard(&mut app, 6_050.0, true), (1, 1), "a pause ends it");
        assert_eq!(heard(&mut app, 6_050.0, true), (1, 1));
        // The song went back a little, and its end was sung again.
        assert_eq!(heard(&mut app, 4_000.0, false), (1, 1));
        assert_eq!(heard(&mut app, 6_010.0, false), (2, 1));
        // Between two excerpts people go on, until somebody has to sing.
        let screen = std::mem::replace(&mut app.screen, Screen::None);
        assert_eq!(heard(&mut app, 0.0, false), (2, 1));
        app.screen = screen;
        app.medley.sung_ms = Some([2000.0, 6000.0]);
        assert_eq!(heard(&mut app, 990.0, false), (2, 1));
        assert_eq!(heard(&mut app, 1_010.0, false), (2, 2));
        // The question whether to leave ends it, and so does leaving.
        assert_eq!(heard(&mut app, 6_010.0, false), (3, 2));
        app.game.state = AppState::ConfirmExit;
        assert_eq!(heard(&mut app, 6_020.0, false), (3, 3));
        app.game.state = AppState::Gameplay;
        assert_eq!(heard(&mut app, 5_000.0, false), (3, 3));
        assert_eq!(heard(&mut app, 6_010.0, false), (4, 3));
        app.abort_song();
        app.applaud_medley();
        assert_eq!((app.sounds.applauded(), app.sounds.hushed()), (4, 4));
        // Nobody claps where it is switched off.
        app.settings.applause_volume = 0;
        app.game.state = AppState::Gameplay;
        app.screen = Screen::Gameplay(session(true));
        app.medley.sung_ms = Some([2000.0, 6000.0]);
        app.medley.applauded = false;
        assert_eq!(heard(&mut app, 6_010.0, false), (4, 4));
        // With the shortest setting it normally ends by itself.
        let rest_ms = LEAVE_MS + rsing_library::MEDLEY_LEAD_MIN as f64 * 1000.0;
        assert!(rsing_audio::APPLAUSE_MS + QUIET_MS <= rest_ms);
    }
    #[test]
    fn canti_never_stands_on_a_control_of_the_page() {
        use rsing_render::scene3d::MASCOT_FLOOR;
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1080.0)] {
            let s = rsing_ui::viewport_scale(w, h);
            let left = (w - 1280.0 * s) / 2.0;
            let mut canti = rsing_ui::mascot::Mascot::new(11);
            let mut seen = 0;
            for _ in 0..18_000 {
                canti.activity();
                canti.tick(AppState::Medley, 1.0 / 30.0, false);
                let Some(frame) = canti.frame(w, h) else {
                    continue;
                };
                seen += 1;
                // The figure without the free space around it.
                let size = frame.rect.h;
                let floor = frame.rect.y + size * MASCOT_FLOOR;
                let x = frame.rect.centerx() - size * 0.5;
                for [bx, by, bw, bh] in (0..=BACK).map(bounds) {
                    let apart = x >= left + (bx + bw) * s
                        || x + size <= left + bx * s
                        || floor - size * 0.75 >= (by + bh) * s
                        || floor <= by * s;
                    assert!(apart, "{} at {x}, {floor}", frame.clip);
                }
            }
            assert!(seen > 1_000);
        }
    }
    #[test]
    fn keys_and_arrows_change_lead_time_applause_and_pause() {
        let mut app = app();
        app.open_medley();
        app.medley.cursor = LEAD;
        app.medley_key(KeyCode::ArrowRight);
        assert_eq!((app.settings.medley_lead, app.medley.cursor), (9, LEAD));
        app.medley_key(KeyCode::ArrowLeft);
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.settings.medley_lead, 9);
        app.settings.medley_lead = 15;
        app.medley_key(KeyCode::ArrowRight);
        assert_eq!(app.settings.medley_lead, 3);
        app.medley_key(KeyCode::ArrowLeft);
        assert_eq!(app.settings.medley_lead, 15);
        app.medley.cursor = APPLAUSE;
        app.medley_key(KeyCode::ArrowLeft);
        assert_eq!(app.settings.applause_volume, 35);
        // Enter turns it off, and on again as it is out of the box.
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.settings.applause_volume, 0);
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.settings.applause_volume, 40);
        app.medley_key(KeyCode::ArrowDown);
        assert_eq!((app.medley.cursor, app.settings.medley_pause), (PAUSE, 3));
        app.medley_key(KeyCode::ArrowRight);
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.settings.medley_pause, 5);
        app.settings.medley_pause = 0;
        app.medley_key(KeyCode::ArrowLeft);
        assert_eq!(app.settings.medley_pause, 10);
        app.medley_key(KeyCode::ArrowDown);
        assert_eq!(app.medley.cursor, BACK);
        app.medley_key(KeyCode::Enter);
        assert_eq!(app.game.state, AppState::PlayerSelect);
    }
    #[test]
    fn nothing_is_prefetched_during_the_last_excerpt() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0]);
        app.game.state = AppState::Gameplay;
        app.prepare_medley();
        assert!(!app.medley.pending);
    }
    #[test]
    fn early_audio_failure_stops_round_and_abort_clears_pending_songs() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0, 1]);
        app.medley.end_ms = Some(7500.0);
        app.finish_medley(session(false));
        assert_eq!(app.game.state, AppState::Medley);
        assert!(app.medley.error.is_some());
        assert!(app.medley.remaining.is_empty());
        app.start_medley_round(vec![0, 1]);
        app.screen = Screen::Gameplay(session(false));
        app.abort_song();
        assert_eq!(app.game.state, AppState::Medley);
        assert!(app.medley.remaining.is_empty());
        assert!(matches!(app.screen, Screen::None));
    }
    #[test]
    fn leaving_the_pause_after_the_last_song_keeps_the_results() {
        for (songs, at_ms, left) in [
            (vec![0], 6_500.0, AppState::Results),
            (vec![0], 6_000.0, AppState::Medley),
            (vec![0, 1], 6_500.0, AppState::Medley),
        ] {
            let mut app = app();
            app.open_medley();
            app.start_medley_round(songs.clone());
            app.medley.end_ms = Some(6_500.0);
            let playing = session(true);
            playing.audio.clock().set_position_ms(at_ms);
            app.screen = Screen::Gameplay(playing);
            app.game.state = AppState::ConfirmExit;
            app.leave_song();
            assert_eq!(app.game.state, left, "{songs:?} at {at_ms} ms");
        }
    }
    #[test]
    fn cancelled_worker_errors_cannot_contaminate_a_new_round() {
        let mut app = app();
        app.open_medley();
        app.start_medley_round(vec![0]);
        app.prepare_medley();
        assert!(app.medley.pending);
        app.key_down(KeyCode::Escape, None);
        let deadline = Instant::now() + std::time::Duration::from_secs(3);
        while app.medley.pending && Instant::now() < deadline {
            app.medley.poll();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(!app.medley.pending);
        assert!(app.medley.error.is_none());
        app.start_medley_round(vec![1]);
        app.prepare_medley();
        while app.medley.pending && Instant::now() < deadline {
            app.prepare_medley();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        app.prepare_medley();
        assert_eq!(app.game.state, AppState::Medley);
        assert!(app.medley.error.is_some());
    }
    #[test]
    fn preparation_handles_eof_missing_corrupt_media_and_preserves_source_clock() {
        let folder =
            std::env::temp_dir().join(format!("rsing-medley-media-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let mut e = entry(0);
        e.folder = folder.clone();
        e.txt_path = folder.join("song.txt");
        e.audio = Some("audio.wav".into());
        std::fs::write(&e.txt_path, "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#AUDIO:audio.wav\n#MEDLEYSTARTBEAT:32\n#MEDLEYENDBEAT:48\n: 0 16 0 Intro\n- 16\n: 32 16 0 Chorus\nE\n").unwrap();
        let path = folder.join("audio.wav");
        let _ = std::fs::remove_file(&path);
        assert!(prepare(&e, LEAD_MS, Some(0.0)).is_err());
        std::fs::write(&path, b"corrupt audio").unwrap();
        assert!(prepare(&e, LEAD_MS, Some(0.0)).is_err());
        let write_audio = |frames: u32| {
            std::fs::write(&path, crate::tests::silent_wav(frames)).unwrap();
        };
        write_audio(5000);
        assert!(
            prepare(&e, LEAD_MS, Some(0.0)).is_err(),
            "truncated media must not count as completed"
        );
        write_audio(6000);
        e.audio = Some("stale-index.wav".into());
        let ready = prepare(&e, LEAD_MS, Some(0.0)).unwrap();
        assert_eq!(ready.clock.position_ms(), 2000.0);
        assert_eq!((ready.sung_ms, ready.end_ms), ([4000.0, 6000.0], 8000.0));
        assert_eq!(
            ready.audio.duration_ms(),
            21_000.0,
            "EOF has an audio-clock-driven tail, also for the longest pause"
        );
        // More time than the song has before that note: from the beginning.
        let early = prepare(&e, 9_000.0, Some(0.0)).unwrap();
        assert_eq!((early.clock.position_ms(), early.sung_ms[0]), (0.0, 4000.0));
        assert_eq!(ready.song.lines[0].start_beat(), 32.0);
        assert_eq!(ready.song.lines.len(), 1);
        // Tags beside the notes: the notes count.
        std::fs::write(&e.txt_path, "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#AUDIO:audio.wav\n#MEDLEYSTARTBEAT:24\n#MEDLEYENDBEAT:60\n: 0 16 0 Intro\n- 16\n: 32 16 0 Chorus\n- 48\n: 80 16 0 Outro\nE\n").unwrap();
        let loose = prepare(&e, LEAD_MS, Some(0.0)).unwrap();
        assert_eq!((loose.sung_ms, loose.end_ms), ([4000.0, 6000.0], 8000.0));
        std::fs::remove_dir_all(folder).unwrap();
    }
    #[test]
    fn delete_takes_the_last_song_out_of_the_queue() {
        let mut app = app();
        app.medley_with(vec![0, 1, 2]);
        app.medley.queue_top = Some(0);
        app.key_down(KeyCode::Delete, None);
        assert_eq!(
            (&app.medley.queue[..], app.medley.queue_top),
            (&[0, 1][..], None)
        );
        for _ in 0..3 {
            app.key_down(KeyCode::Delete, None);
        }
        assert!(app.medley.queue.is_empty());
        assert_eq!(app.game.state, AppState::SongSelect);
    }
    #[test]
    fn arrows_follow_cards_and_browser_tab_keeps_random_selection() {
        let mut app = app();
        app.open_medley();
        app.medley_key(KeyCode::ArrowDown);
        assert_eq!(app.medley.cursor, 2);
        app.medley_key(KeyCode::ArrowRight);
        assert_eq!(app.medley.cursor, 3);
        app.medley_key(KeyCode::ArrowUp);
        assert_eq!(app.medley.cursor, 0);
        let mut seen = std::collections::HashSet::new();
        for _ in 0..7 {
            seen.insert(app.medley.cursor);
            app.medley_key(KeyCode::Tab);
        }
        assert_eq!(seen.len(), 7);
        app.game.state = AppState::Medley;
        app.medley.cursor = 0;
        app.medley_key(KeyCode::Enter);
        app.key_down(KeyCode::F9, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.medley.queue.clear();
        let mut seen = std::collections::HashSet::new();
        seen.insert(app.song_select.selected(&app.game.library).unwrap());
        for _ in 0..6 {
            app.medley.browser_focus = Some(0);
            app.key_down(KeyCode::Tab, None);
            seen.insert(app.song_select.selected(&app.game.library).unwrap());
            assert_eq!(app.medley.browser_focus, None);
            assert!(app.medley.queue.is_empty());
            assert_eq!(app.game.state, AppState::SongSelect);
        }
        assert_eq!(seen.len(), 7, "Tab traverses the eligible shuffle bag");
        app.medley.browser_focus = Some(1);
        let selected = app.song_select.selected(&app.game.library).unwrap();
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.medley.queue, vec![selected]);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.medley.browser_focus = Some(2);
        app.key_down(KeyCode::ArrowRight, None);
        assert_ne!(app.song_select.selected(&app.game.library), Some(selected));
        app.key_down(KeyCode::F9, None);
        assert_eq!(app.game.state, AppState::Countdown);
    }
}
