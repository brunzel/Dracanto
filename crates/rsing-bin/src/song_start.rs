//! Counting a song in, while workers read its chart, pictures, audio and video.
use super::*;
use rsing_format::{Part, Song};
use rsing_library::{SingScreen, SongIndexEntry, StageView};
use rsing_platform::mic::MicState;
use rsing_ui::count_in::{CountIn, Duet, Singer, HANDOVER_MS};
use rsing_ui::show::{Show, SongRecord};
use rsing_ui::SongVoice;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;

use song_pictures::Pictures;

/// A chart that can be sung, or `None`.
type Chart = Option<Box<Song>>;

enum FilePart {
    Chart(Chart),
    Pictures(Pictures),
}

/// Reads the files of the selected song on one thread. A newer request makes
/// the older one stop at its next step, so at most one song stays in memory.
pub(crate) struct SongFiles {
    epoch: Arc<AtomicU64>,
    path: Option<PathBuf>,
    chart: Option<Chart>,
    pictures: Option<Pictures>,
    jobs: mpsc::Sender<(u64, Box<SongIndexEntry>)>,
    parts: mpsc::Receiver<(u64, FilePart)>,
}

impl SongFiles {
    pub(crate) fn new() -> Self {
        Self::with_pictures(song_pictures::load)
    }

    fn with_pictures(load: impl Fn(&SongIndexEntry) -> Pictures + Send + 'static) -> Self {
        let (jobs, requests) = mpsc::channel::<(u64, Box<SongIndexEntry>)>();
        let (done, parts) = mpsc::channel();
        let epoch = Arc::new(AtomicU64::new(0));
        let current = Arc::clone(&epoch);
        std::thread::Builder::new()
            .name("rsing-song-files".into())
            .spawn(move || {
                while let Ok((epoch, entry)) = requests.recv() {
                    let superseded = || current.load(Ordering::Acquire) != epoch;
                    if superseded() {
                        continue;
                    }
                    let chart = read_chart(&entry.txt_path);
                    if done.send((epoch, FilePart::Chart(chart))).is_err() {
                        break;
                    }
                    if superseded() {
                        continue;
                    }
                    let pictures = load(&entry);
                    if done.send((epoch, FilePart::Pictures(pictures))).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn song file worker");
        Self {
            epoch,
            path: None,
            chart: None,
            pictures: None,
            jobs,
            parts,
        }
    }

    /// Read the files of `entry` unless they are the current request already.
    fn request(&mut self, entry: &SongIndexEntry) {
        if self.path.as_deref() == Some(&*entry.txt_path) {
            return;
        }
        self.cancel();
        self.path = Some(entry.txt_path.clone());
        let epoch = self.epoch.load(Ordering::Relaxed);
        if self.jobs.send((epoch, Box::new(entry.clone()))).is_err() {
            self.chart = Some(None);
        }
    }

    /// Use a chart that is read already, for a song that is started again.
    pub(crate) fn provide(&mut self, path: PathBuf, song: Song) {
        self.cancel();
        self.path = Some(path);
        self.chart = Some(Some(Box::new(song)));
    }

    /// Forget the current request.
    fn cancel(&mut self) {
        self.epoch.fetch_add(1, Ordering::Release);
        self.path = None;
        self.chart = None;
        self.pictures = None;
    }

    fn poll(&mut self) {
        loop {
            match self.parts.try_recv() {
                Ok((epoch, _)) if epoch != self.epoch.load(Ordering::Relaxed) => {}
                Ok((_, FilePart::Chart(chart))) => self.chart = Some(chart),
                Ok((_, FilePart::Pictures(pictures))) => self.pictures = Some(pictures),
                Err(mpsc::TryRecvError::Empty) => break,
                // Never leave a countdown waiting for a worker that is gone.
                Err(mpsc::TryRecvError::Disconnected) => {
                    if self.path.is_some() && self.chart.is_none() {
                        self.chart = Some(None);
                    }
                    break;
                }
            }
        }
    }

    /// The chart once it has been read.
    pub(crate) fn chart(&self) -> Option<&Song> {
        self.chart.as_ref()?.as_deref()
    }

    /// The same if it is the one of this file.
    pub(crate) fn chart_of(&self, path: &Path) -> Option<&Song> {
        self.chart().filter(|_| self.path.as_deref() == Some(path))
    }

    /// What is played of that chart for singers of these `parts`.
    /// `audio_ms` is the length of the song's audio, once it is known.
    pub(crate) fn range(
        &self,
        parts: &[Part],
        prefs: &rsing_library::SingingPrefs,
        mic_delay_ms: f64,
        audio_ms: Option<f64>,
    ) -> Option<Range> {
        let range = Range::of(self.chart()?, parts, prefs, mic_delay_ms, audio_ms);
        Some(Range {
            end_ms: range.end_ms.or(audio_ms),
            ..range
        })
    }

    /// The chart of `path`, read here if nobody asked for it before. Its
    /// pictures may still follow.
    pub(crate) fn take_chart(&mut self, path: &Path) -> Option<Song> {
        self.poll();
        let requested = self.path.take().is_some_and(|current| current == path);
        let chart = self.chart.take().filter(|_| requested);
        chart.unwrap_or_else(|| read_chart(path)).map(|song| *song)
    }
}

fn read_chart(path: &Path) -> Chart {
    let song = rsing_format::read_song(path).unwrap_or_default();
    let sung = !song.lines.is_empty() || song.is_duet();
    let playable = sung && rsing_format::validate(&song).is_empty();
    playable.then(|| Box::new(song))
}

/// What the singing screen keeps about a song. It is made as soon as the chart
/// is known, draws the stage of the count-in, and goes on with the song.
pub(crate) struct Stage {
    pub voices: Vec<SongVoice>,
    pub show: Show,
}

impl Stage {
    pub(crate) fn new(song: &Song, view: StageView) -> Self {
        Self {
            voices: SongVoice::all(song),
            show: Show::new(view),
        }
    }

    /// Which voice every singer of these parts has.
    pub(crate) fn voice_of(&self, parts: &[Part]) -> Vec<usize> {
        let voice = |part: &Part| rsing_ui::voice_index(*part, &self.voices);
        parts.iter().map(voice).collect()
    }

    /// What the parts of a duet are called, one name per singer of these parts;
    /// empty for a solo song.
    pub(super) fn part_names(&self, parts: &[Part]) -> Vec<String> {
        if self.voices.len() < 2 {
            return Vec::new();
        }
        let song = &self.voices[0].song;
        let name = |part: &Part| rsing_ui::part_name(song, *part);
        parts.iter().map(name).collect()
    }

    /// The stage to count in. Without notes there would be nothing to see, so
    /// that view comes with the start.
    fn counted(song: &Song, view: StageView) -> Self {
        let counted = match view {
            StageView::Lyrics => StageView::Full,
            view => view,
        };
        let mut stage = Self::new(song, counted);
        stage.show.set_view(view);
        stage
    }
}

/// Everything besides the count-in that its stage needs.
pub(super) struct StageLook<'a> {
    /// Which voice every player sings.
    pub voice_of: &'a [usize],
    pub range: Range,
    pub age_ms: f64,
    pub difficulties: &'a [rsing_scoring::Difficulty],
    pub difficulty: &'static str,
    /// The one of the slowest microphone.
    pub mic_delay_ms: f64,
    pub settings: &'a rsing_library::Settings,
    /// The one of the settings, unless the mode of a round needs another one.
    pub sheet_mode: rsing_library::SheetMode,
}

/// What the countdown knows beyond the time that is left.
#[derive(Default)]
pub(crate) struct Counting {
    age_ms: f64,
    /// Time since the chart is known.
    stage_ms: f64,
    waiting_ms: Option<f64>,
    /// Best score of the song at the chosen difficulty and who sang it: one per
    /// singer, in a duet for their own part.
    pub(crate) records: Vec<Option<SongRecord>>,
    asked_records: bool,
    /// Everybody can beat the same record.
    pub(super) common_record: bool,
    /// The singers of a duet need more time to choose.
    pub(super) paused: bool,
    pub(super) stage: Option<Stage>,
}

/// How the count-in names the song.
pub(super) struct CountedSong<'a> {
    title: &'a str,
    artist: &'a str,
    note: String,
}

/// Which excerpt of a Medley is on, after `played` finished ones, and from which year
/// its song is.
pub(super) fn medley_place(played: usize, total: usize, year: Option<i64>) -> String {
    let place = format!("{} {}/{total}", tr("Medley"), played + 1);
    match year.filter(|&year| year > 0) {
        Some(year) => format!("{place}  ·  {year}"),
        None => place,
    }
}

impl<'a> CountedSong<'a> {
    /// `place`: finished and all excerpts of a Medley.
    pub(super) fn new(entry: Option<&'a SongIndexEntry>, place: Option<(usize, usize)>) -> Self {
        let year = entry.and_then(|e| e.metadata.year);
        let note = match place {
            Some((played, total)) => medley_place(played, total, year),
            None => year.map(|y| y.to_string()).unwrap_or_default(),
        };
        Self {
            title: entry.map_or("", |e| &e.title),
            artist: entry.map_or("", |e| &e.artist),
            note,
        }
    }
}

impl Counting {
    /// The state of an exported picture.
    #[cfg(test)]
    pub(super) fn pose(&mut self, age_ms: f64, waiting_ms: Option<f64>) {
        (self.age_ms, self.stage_ms, self.waiting_ms) = (age_ms, age_ms, waiting_ms);
    }

    pub(super) fn stage_ms(&self) -> f64 {
        self.stage_ms
    }

    pub(super) fn age_ms(&self) -> f64 {
        self.age_ms
    }

    /// The start is due, but something is not loaded yet.
    pub(super) fn waits(&self) -> bool {
        self.waiting_ms.is_some()
    }

    /// The stage for the song that begins now.
    pub(super) fn take_stage(&mut self, song: &Song, view: StageView) -> Stage {
        let mut stage = self.stage.take().unwrap_or_else(|| Stage::new(song, view));
        stage.show.set_records(std::mem::take(&mut self.records));
        stage
    }

    /// What the count-in of a duet can do in addition. `voice_of`: the voice of
    /// every singer.
    pub(super) fn duet(&self, stage: &Stage, voice_of: &[usize]) -> Option<Duet> {
        let one = voice_of.windows(2).all(|pair| pair[0] == pair[1]);
        (stage.voices.len() > 1).then_some(Duet {
            sung: if one { 1 } else { 2 },
            paused: self.paused,
        })
    }

    /// The record of one singer, if they have none in common.
    pub(super) fn own_record(&self, player: usize) -> Option<i64> {
        let own = self.records.get(player).filter(|_| !self.common_record);
        own?.as_ref().map(|record| record.score)
    }

    /// The records of the parts and levels of all singers have to be known
    /// again.
    fn forget_records(&mut self) {
        self.records.clear();
        self.asked_records = false;
    }

    pub(super) fn scene<'a>(
        &'a self,
        song: &'a CountedSong<'_>,
        singers: &'a [Singer<'a>],
        large_lyrics: bool,
        has_cover: bool,
        remaining_ms: f64,
        motion: &rsing_ui::countdown_motion::CountdownMotion,
    ) -> CountIn<'a> {
        // Later excerpts of a Medley follow without a count-in.
        let nothing_counted = remaining_ms <= 0.0;
        CountIn {
            title: song.title,
            artist: song.artist,
            note: &song.note,
            record: self
                .records
                .first()
                .filter(|_| self.common_record)
                .and_then(|record| record.as_ref())
                .map(|r| (r.score, &*r.holder)),
            singers,
            duet: None,
            own_sheets: [0; 2],
            retro: [0; 2],
            large_lyrics,
            has_cover,
            remaining_ms: if nothing_counted {
                f64::INFINITY
            } else {
                remaining_ms
            },
            waiting_ms: self.waiting_ms,
            status: nothing_counted.then(|| tr("Loading medley…")),
            age_ms: self.age_ms,
            wave: motion.wave_age_ms().map(|age| (age, motion.strength())),
        }
    }
}

impl App {
    /// Count the song in. Its last moments wait until chart and audio are
    /// there; pictures, video and microphones never delay the start.
    pub(super) fn tick_start(&mut self, dt_ms: f64) {
        if self.game.state != AppState::Countdown {
            // Started, cancelled or failed.
            self.prepared_video = None;
            self.counting = Default::default();
            if matches!(self.game.state, AppState::Gameplay | AppState::ConfirmExit)
                || self.song_rests()
            {
                // Large pictures may take longer than the countdown.
                self.collect_song_files();
            } else {
                self.song_files.cancel();
                self.song_pictures.clear();
            }
            return;
        }
        self.counting.age_ms += dt_ms;
        let ready = if self.medley.enabled {
            self.medley_ready()
        } else {
            self.song_ready()
        };
        if self.game.state != AppState::Countdown {
            return;
        }
        let excerpt = self.medley.ready.as_ref().map(|ready| &ready.song);
        if let Some(song) = excerpt.or(self.song_files.chart()) {
            self.counting.stage_ms += dt_ms;
            let view = self.stage_view();
            let hidden = self.hidden_parts();
            let options = (&self.settings.singing).into();
            let stage = &mut self.counting.stage;
            let stage = stage.get_or_insert_with(|| Stage::counted(song, view));
            stage.show.set_options(options);
            stage.show.start_hidden(hidden);
        }
        let left = self.game.countdown_ms;
        // Files are read on in a pause, only the time stands still.
        let paused = self.counting.paused || self.help.is_some() || self.gamepad.actions_open();
        if !paused && !ready && left - dt_ms <= HANDOVER_MS {
            self.game.countdown_ms = left.min(HANDOVER_MS);
            *self.counting.waiting_ms.get_or_insert(0.0) += dt_ms;
        } else {
            // Another choice of parts can start the count again while it waits.
            self.counting.waiting_ms = None;
            if !paused {
                self.game.tick_countdown(dt_ms);
            }
        }
        if self.game.state == AppState::Gameplay && matches!(self.screen, Screen::None) {
            self.begin_gameplay();
        }
    }

    /// The next excerpt of the Medley is prepared by its own worker.
    fn medley_ready(&mut self) -> bool {
        if let Some(entry) = self.game.selected_song().cloned() {
            self.song_pictures.expect(&entry);
        }
        let Some(ready) = &mut self.medley.ready else {
            return false;
        };
        if let Some(pictures) = ready.pictures.take() {
            self.song_pictures.accept(pictures);
        }
        true
    }

    /// Prepare the selected song; true once nothing is missing for its start.
    fn song_ready(&mut self) -> bool {
        let Some(entry) = self.game.selected_song().cloned() else {
            return true;
        };
        self.song_pictures.expect(&entry);
        self.song_files.request(&entry);
        self.collect_song_files();
        self.prepare_song_video();
        let chart_read = self.song_files.chart.is_some();
        if chart_read && self.song_files.chart().is_none() {
            self.refuse_song("This song can't be played. Choose another song.");
            return false;
        }
        let parts = self.game.session.parts();
        let levels = self.round_difficulties(parts.len());
        // Karaoke has no results that a record could belong to.
        let ranked = self.round_is_ranked(parts.len()) && !self.game.session.karaoke;
        if let Some(song) = self.song_files.chart() {
            if self.in_contest() && song.is_duet() {
                // Two parts are no duel. The list knew another version of the
                // chart, or it would not have been drawn.
                self.refuse_song("This song can't be played. Choose another song.");
                return false;
            }
            if !std::mem::replace(&mut self.counting.asked_records, true) {
                let part = |part: &Part| stats::part_number(song.is_duet().then_some(*part));
                let singers = parts.iter().map(part).zip(&levels);
                let singers = singers.map(|(part, level)| (part, level.as_str().to_string()));
                let mut singers: Vec<_> = singers.collect();
                let common = singers.windows(2).all(|pair| pair[0] == pair[1]);
                self.counting.common_record = common;
                if !common && !song.is_duet() {
                    // The card shows one record, and theirs are not the same.
                    singers.clear();
                }
                // Nobody can beat a record under other rules.
                if ranked {
                    self.statistics.request_holders(song, singers);
                }
            }
        }
        let audio_read = self.selected_audio_path().is_none_or(|path| {
            self.song_audio.request(&path);
            self.song_audio.settled(&path)
        });
        if audio_read && self.song_audio.failed() {
            // Says why, and leaves the countdown, also one that is stopped.
            self.game.countdown_ms = 0.0;
            self.counting.paused = false;
        }
        chart_read && audio_read
    }

    /// Whether a duet is counted in, so its singers can choose their parts.
    fn counts_duet(&self) -> bool {
        let stage = self.counting.stage.as_ref();
        self.game.state == AppState::Countdown && stage.is_some_and(|s| s.voices.len() > 1)
    }

    /// Give one singer the other part, or without a player all of them.
    pub(super) fn change_parts(&mut self, player: Option<usize>) {
        if self.counts_duet() && player.is_none_or(|p| p < self.game.session.num_players) {
            self.game.change_parts(player);
            self.counting.forget_records();
        }
    }

    /// The keys that a duet adds to its count-in.
    pub(super) fn duet_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Tab => self.change_parts(None),
            KeyCode::Digit1 | KeyCode::Numpad1 => self.change_parts(Some(0)),
            KeyCode::Digit2 | KeyCode::Numpad2 => self.change_parts(Some(1)),
            KeyCode::Digit3 | KeyCode::Numpad3 => self.change_parts(Some(2)),
            KeyCode::Digit4 | KeyCode::Numpad4 => self.change_parts(Some(3)),
            KeyCode::Digit5 | KeyCode::Numpad5 => self.change_parts(Some(4)),
            KeyCode::Digit6 | KeyCode::Numpad6 => self.change_parts(Some(5)),
            KeyCode::Space if self.counts_duet() => {
                self.counting.paused = !self.counting.paused;
                // Who stops the count at the last moment wants to see the names.
                self.game.countdown_ms = self.game.countdown_ms.max(HANDOVER_MS);
            }
            _ => {}
        }
    }

    fn collect_song_files(&mut self) {
        self.song_files.poll();
        if let Some(pictures) = self.song_files.pictures.take() {
            self.song_pictures.accept(pictures);
        }
    }

    /// The song that is counted in has a chart or audio that does not work.
    pub(super) fn refuse_song(&mut self, notice: &'static str) {
        if self.game.session.karaoke {
            return self.skip_broken_song();
        }
        if self.in_contest() {
            self.discard_contest_song();
        } else if self.open_mic.page.running {
            self.open_mic.page.notice = Some(notice);
        } else {
            self.statistics.notice = Some(notice);
        }
        self.game.state = self.song_selection_state();
    }
}

/// Own note sheets during the count-in, exactly as the song will show them: only
/// voices that somebody sings have a place on the stage.
pub(super) fn own_sheets(mode: rsing_library::SheetMode, voice_of: &[usize]) -> [usize; 2] {
    let singers = |voice| voice_of.iter().filter(|v| **v == voice).count();
    let sung = [singers(0), singers(1)].into_iter().filter(|n| *n > 0);
    rsing_ui::singing::own_sheets(mode, sung)
}

/// How many singers every voice has in the screen "Retro"; zeros in the others.
/// Nobody knows the voices before the chart is read.
pub(super) fn retro(screen: SingScreen, singers: usize, voice_of: &[usize]) -> [usize; 2] {
    match (screen, voice_of) {
        (SingScreen::Retro, []) => [singers, 0],
        (SingScreen::Retro, _) => own_sheets(rsing_library::SheetMode::Own, voice_of),
        _ => [0; 2],
    }
}

/// Draw the count-in: the stage as it will stand at the start, and over it
/// what is sung and by whom.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    scene: &CountIn<'_>,
    stage: Option<(&mut Stage, StageLook<'_>)>,
    over_picture: bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    // The singing screen darkens the picture; it does from the first moment,
    // while its sheet fades in.
    const SCRIM_ALPHA: f32 = rsing_ui::backdrop::SCREEN_SCRIM;
    let shown = stage.as_ref().map_or(0.0, |(_, look)| {
        rsing_ui::motion::ease(look.age_ms / 200.0).clamp(0.0, 1.0)
    });
    if over_picture && shown < 1.0 {
        let rest = 1.0 - (1.0 - SCRIM_ALPHA) / (1.0 - SCRIM_ALPHA * shown);
        list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(rest));
    }
    if let Some((stage, look)) = stage {
        let names: Vec<String> = scene.singers.iter().map(|s| s.name.to_string()).collect();
        let mics: Vec<MicState> = scene.singers.iter().map(|s| s.mic).collect();
        let players = names.len();
        let view = rsing_ui::gameplay::GameplayView {
            voice_of: look.voice_of,
            names: &names,
            mics: &mics,
            scores: &vec![0; players],
            attainable: &vec![10_000; players],
            samples: &vec![Vec::new(); players],
            note_hits: &vec![Vec::new(); players],
            difficulty: look.difficulty,
            difficulties: look.difficulties,
            mic_delay_ms: look.mic_delay_ms,
            audio_duration_ms: look.range.end_ms,
            playback_start_ms: Some(look.range.start_ms),
            has_video: over_picture,
            large_lyrics: look.settings.lyrics_large,
            sheet_mode: look.sheet_mode,
            note_size: look.settings.note_size,
            pitch_letters: look.settings.singing.pitch_letters,
            count_in_ms: Some(scene.remaining_ms),
            ..rsing_ui::gameplay::GameplayView::new(&stage.voices)
        };
        let clock_ms = rsing_ui::mic_test::picture_time_ms(
            look.range.start_ms - scene.remaining_ms.min(3_000.0),
            look.settings.picture_offset_ms,
        );
        let start = list.items.len();
        rsing_ui::gameplay::draw_gameplay(text, gpu, list, clock_ms, &view, &mut stage.show, w, h);
        list.present_since(start, [0.0; 2], shown);
    }
    hits.extend(rsing_ui::count_in::draw(scene, text, gpu, list, w, h));
}

/// The singers of the count-in and what their microphones hear. `parts`: the
/// names of their parts in a duet.
pub(super) fn singers<'a>(
    names: &'a [String],
    mic: Option<&microphones::SetupMic>,
    parts: &'a [String],
    counting: &Counting,
) -> Vec<Singer<'a>> {
    let heard = |player: usize| {
        let mic = mic?;
        Some((*mic.levels.get(player)?, *mic.states.get(player)?))
    };
    names
        .iter()
        .enumerate()
        .map(|(player, name)| {
            let (level, mic) = heard(player).unwrap_or_default();
            Singer {
                name,
                level,
                mic,
                part: parts.get(player).map(String::as_str),
                record: counting.own_record(player),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::app_with;
    use std::time::{Duration, Instant};

    #[test]
    fn a_medley_names_its_place_and_the_year_of_the_song() {
        assert_eq!(medley_place(0, 5, Some(1984)), "Medley 1/5  ·  1984");
        assert_eq!(medley_place(4, 5, None), "Medley 5/5");
        assert_eq!(medley_place(1, 5, Some(0)), "Medley 2/5");
    }

    const CHART: &str =
        "#TITLE:Start\n#ARTIST:Synthetic\n#BPM:120\n#AUDIO:a.wav\n: 0 4 0 la\n- 4\nE\n";

    /// An application that counts in a song whose chart is `text`, or whose
    /// chart does not exist. It has no sound, so nothing else is waited for.
    fn counting(name: &str, text: Option<&str>) -> App {
        let path = std::env::temp_dir().join(format!("rsing-{name}-{}.txt", std::process::id()));
        let _ = std::fs::remove_file(&path);
        if let Some(text) = text {
            std::fs::write(&path, text).unwrap();
        }
        let mut app = app_with(&rsing_format::parse_song(CHART));
        app.game.library[0].txt_path = path;
        app.game.library[0].audio = None;
        app.game.state = AppState::SongSelect;
        app.game.select_song(0);
        assert_eq!(app.game.state, AppState::Countdown);
        app
    }

    /// The numbers of the countdown must stand where the notes will begin.
    #[test]
    fn the_count_in_knows_the_own_sheets_of_the_sung_voices() {
        use rsing_library::SheetMode::{Own, Shared};
        assert_eq!(own_sheets(Own, &[0, 0, 0]), [3, 0]);
        assert_eq!(own_sheets(Own, &[0, 1, 0, 1, 0]), [3, 2]);
        // Nobody sings the first voice, so the second one has the whole stage.
        assert_eq!(own_sheets(Own, &[1, 1]), [2, 0]);
        assert_eq!(own_sheets(Shared, &[0, 1, 0, 1]), [0, 0]);
        assert_eq!(own_sheets(Own, &[]), [0, 0]);
    }

    fn wait_for_chart(app: &mut App) {
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.song_files.chart.is_none() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(2));
            app.song_files.poll();
        }
    }

    #[test]
    fn the_last_moment_waits_for_the_song_and_the_ring_goes_on() {
        let mut app = counting("wait", Some(CHART));
        // Stands for a chart that takes longer than the countdown.
        app.song_files.path = Some(app.game.library[0].txt_path.clone());
        for _ in 0..40 {
            app.tick_start(100.0);
        }
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.countdown_ms, HANDOVER_MS);
        let waited = app.counting.waiting_ms.unwrap();
        assert!((1_200.0..1_500.0).contains(&waited), "{waited}");

        app.song_files.chart = Some(Some(Box::new(rsing_format::parse_song(CHART))));
        app.settings.stage_view = StageView::Lyrics;
        app.tick_start(100.0);
        assert_eq!(app.counting.waiting_ms, None);
        let stage = app.counting.stage.as_ref().unwrap();
        assert_eq!(stage.show.view(StageView::Full), 1.0, "with notes at first");
        app.counting.records = vec![Some(SongRecord {
            score: 8_000,
            holder: "Kim".into(),
        })];
        assert_eq!(app.game.countdown_ms, HANDOVER_MS - 100.0);
        app.tick_start(100.0);
        app.tick_start(100.0);
        assert_eq!(app.game.state, AppState::Gameplay);
        let Screen::Gameplay(session) = &app.screen else {
            panic!("no song");
        };
        assert_eq!(session.song.lines.len(), 1);
        // The stage of the count-in goes on, and knows the score to beat.
        assert_eq!(session.show.view(StageView::Full), 1.0);
        assert_eq!(session.show.record(0).map(|r| r.score), Some(8_000));
    }

    #[test]
    fn a_chart_that_cannot_be_sung_ends_the_countdown_at_once() {
        let trio = CHART.replace(": 0 4 0 la", ": 0 4 0 la\nP4\n: 0 4 0 la");
        for (name, text) in [
            ("missing", None),
            ("empty", Some("")),
            ("third voice", Some(&*trio)),
        ] {
            let mut app = counting(name, text);
            app.tick_start(10.0);
            wait_for_chart(&mut app);
            app.tick_start(10.0);
            assert_eq!(app.game.state, AppState::SongSelect, "{name}");
            assert!(app.statistics.notice.is_some());
            assert!(matches!(app.screen, Screen::None));
        }
    }

    #[test]
    fn sound_that_cannot_be_played_ends_the_countdown_early() {
        let mut app = counting("sound", Some(CHART));
        app.game.library[0].audio = Some("missing.wav".into());
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.game.state == AppState::Countdown {
            assert!(Instant::now() < deadline);
            app.tick_start(1.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(
            app.statistics.notice,
            Some("This song's audio can't be played. Choose another song.")
        );
    }

    /// A duet that is counted in, and the end of whose decoding is up to the test.
    fn counting_duet(name: &str) -> (App, mpsc::Sender<song_audio::Decoded>) {
        let chart = CHART.replace(": 0 4 0 la", "P1\n: 0 4 0 la\nP2\n: 0 4 0 li");
        let mut app = counting(name, Some(&chart));
        let (decoded, gate) = mpsc::channel();
        let decode = move |_: &Path| gate.recv().unwrap_or_else(|_| Err("no test".into()));
        app.song_audio = song_audio::SongAudio::with_decoder(decode);
        app.game.library[0].audio = Some("a.wav".into());
        app.tick_start(10.0);
        wait_for_chart(&mut app);
        app.tick_start(10.0);
        assert!(app.counts_duet());
        (app, decoded)
    }

    #[test]
    fn a_stopped_count_ends_too_when_the_sound_cannot_be_played() {
        let (mut app, decoded) = counting_duet("stopped-sound");
        app.key_down(KeyCode::Space, None);
        app.tick_start(5_000.0);
        assert!(app.counting.paused && app.game.state == AppState::Countdown);
        decoded.send(Err("not a sound".into())).unwrap();
        let deadline = Instant::now() + Duration::from_secs(5);
        while app.game.state == AppState::Countdown {
            assert!(Instant::now() < deadline, "nobody can sing this song");
            app.tick_start(1.0);
            std::thread::sleep(Duration::from_millis(1));
        }
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(
            app.statistics.notice,
            Some("This song's audio can't be played. Choose another song.")
        );
    }

    #[test]
    fn a_choice_while_the_song_is_loaded_ends_the_waiting() {
        let (mut app, decoded) = counting_duet("waiting-choice");
        app.tick_start(2_900.0);
        app.tick_start(700.0);
        assert_eq!(app.game.countdown_ms, HANDOVER_MS);
        assert_eq!(app.counting.waiting_ms, Some(3_600.0));
        // The count begins again, and its ring starts with a full second.
        app.key_down(KeyCode::Tab, None);
        app.tick_start(100.0);
        assert_eq!(app.game.countdown_ms, 2_900.0);
        assert_eq!(app.counting.waiting_ms, None);
        // The next waiting is counted from its own beginning.
        app.tick_start(2_800.0);
        assert_eq!(app.counting.waiting_ms, Some(2_800.0));
        app.key_down(KeyCode::Space, None);
        app.tick_start(100.0);
        assert_eq!(app.counting.waiting_ms, None);
        drop(decoded);
    }

    #[test]
    fn leaving_the_countdown_closes_microphones_and_forgets_the_song() {
        let mut app = counting("leave", Some(CHART));
        app.tick_start(10.0);
        app.update_microphones(10.0);
        assert!(app.setup_mic.is_some());
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.tick_start(10.0);
        app.update_microphones(10.0);
        assert!(app.setup_mic.is_none());
        assert!(app.song_files.path.is_none() && app.song_files.chart.is_none());

        // The song takes the open microphones over.
        app.game.select_song(0);
        app.tick_start(10.0);
        app.update_microphones(10.0);
        wait_for_chart(&mut app);
        app.game.countdown_ms = 1.0;
        app.tick_start(10.0);
        assert_eq!(app.game.state, AppState::Gameplay);
        assert!(app.setup_mic.is_none());
    }

    #[test]
    fn only_the_latest_song_is_read_completely() {
        let (release, gate) = mpsc::channel::<()>();
        let mut files = SongFiles::with_pictures(move |_| {
            gate.recv().unwrap();
            Pictures::default()
        });
        let app = counting("latest", Some(CHART));
        let mut entry = app.game.library[0].clone();
        files.request(&entry);
        // The worker is busy with the pictures of the first song.
        let until = |files: &mut SongFiles, done: fn(&SongFiles) -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !done(files) {
                assert!(Instant::now() < deadline);
                std::thread::sleep(Duration::from_millis(2));
                files.poll();
            }
        };
        until(&mut files, |f| f.chart().is_some());
        for name in ["second", "third"] {
            entry.txt_path = name.into();
            files.request(&entry);
        }
        release.send(()).unwrap();
        until(&mut files, |f| f.chart.is_some());
        assert!(files.chart().is_none(), "the third chart does not exist");
        assert!(files.pictures.is_none(), "those of the first are dropped");
        // One release is enough, because the second song was never begun.
        release.send(()).unwrap();
        until(&mut files, |f| f.pictures.is_some());
    }
}
