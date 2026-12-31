//! Song selection: keys, the remembered place in the list, and drawing.

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use super::*;
use crate::covers::Covers;
use crate::marked::{self, Marked, DOT};
use rsing_format::Part;
use rsing_library::search::{FactKind, FoundFact};
use rsing_library::stats::ultrastar::SongNames;
use rsing_library::stats::worker::Write;
use rsing_library::stats::{BestResult, PartRecords, SongHistory, SongPast};
use rsing_library::{BestList, GroupBy, SongIndexEntry, SongSort};
use rsing_render::{BORDER, GOLD, SURFACE, SURFACE_SOFT, TEXT, TEXT_DIM, TEXT_MUTED};
use rsing_ui::inks::ink;
use rsing_ui::motion::{ease, policy};
use rsing_ui::settings_page::{group_name, sort_name};
use rsing_ui::song_list::{clock, search_text};
use rsing_ui::starlight::{label, part_name_floor, score_label};
use rsing_ui::{duet_sign, Group, HeldBrowse, ListContext, SongSelectState};

/// The facts of a song wait until the selection rests, then fade in.
const FACTS_REST_MS: f64 = 150.0;
const FACTS_FADE_MS: f64 = 160.0;
const HEART_POP_MS: f64 = 200.0;
/// Covers loaded ahead in the direction of travel.
const COVERS_AHEAD: i32 = 6;

/// What the screen remembers between frames, apart from the list itself.
#[derive(Default)]
pub(super) struct Browsing {
    pub held: HeldBrowse,
    /// The screen was shown in the last frame.
    pub open: bool,
    /// The selected song, and for how long.
    selection: Option<usize>,
    pub rested_ms: f64,
    /// The song whose heart was just set, and since when.
    pub heart: Option<(usize, f64)>,
    pub listed: Listed,
}

/// The playlist at hand, for the button on the cover.
#[derive(Default)]
pub(super) struct Listed {
    /// The song, the list and the state of the lists that the rest is true for.
    pub place: (Option<usize>, Option<usize>, u64),
    /// The name of the list. Without one the game asks.
    pub name: Option<String>,
    /// The song is in it.
    pub there: bool,
    /// The names of all lists that have the song.
    pub all: Vec<String>,
}

impl Browsing {
    pub fn rest(&mut self, selection: Option<usize>, dt_ms: f64) {
        if self.selection != selection {
            self.selection = selection;
            self.rested_ms = 0.0;
        } else {
            self.rested_ms += dt_ms;
        }
        if let Some((_, age)) = &mut self.heart {
            *age += dt_ms;
        }
        self.heart.take_if(|(_, age)| *age >= HEART_POP_MS);
    }

    /// The library has changed: fill the list again, as on entering.
    pub fn open_again(&mut self) {
        self.open = false;
    }

    fn facts_alpha(&self) -> f32 {
        let since = self.rested_ms - FACTS_REST_MS;
        if policy().reduced() {
            f32::from(since >= 0.0)
        } else {
            ease(since / FACTS_FADE_MS)
        }
    }

    /// Overshoots once and settles at full size.
    fn heart_scale(&self, song: usize) -> f32 {
        let policy = policy();
        match self.heart {
            Some((index, age)) if index == song && !policy.reduced() => {
                let t = (age / HEART_POP_MS) as f32;
                let bounce = 0.35 * policy.amplitude() * (t * std::f32::consts::PI).sin();
                0.4 + 0.6 * t + bounce
            }
            _ => 1.0,
        }
    }
}

/// Read the library on its own thread: a large one, or one on a slow disk,
/// takes longer than a window may take to appear.
/// What the thread that reads the library sends back.
#[derive(Default)]
pub(super) struct ReadLibrary {
    library: rsing_library::Library,
    /// Unless there is no place for the list, as in tests.
    files: Option<rsing_library::SongFiles>,
    /// Charts that another program has changed since the last time.
    changed: Vec<(usize, rsing_library::stats::SongMove)>,
    /// For results of UltraStar that wait for their song.
    names: Arc<SongNames>,
}

#[cfg(test)]
impl From<rsing_library::Library> for ReadLibrary {
    fn from(library: rsing_library::Library) -> Self {
        Self {
            library,
            ..Default::default()
        }
    }
}

fn read_library(
    roots: Vec<PathBuf>,
    every_version: bool,
    list: Option<PathBuf>,
) -> mpsc::Receiver<ReadLibrary> {
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("rsing-library".into())
        .spawn(move || {
            let library = rsing_library::scanner::scan_folders(&roots, every_version);
            let shown: Vec<_> = roots
                .iter()
                .map(|root| root.display().to_string())
                .collect();
            eprintln!(
                "[rsing] library {}: {} songs, {} errors",
                shown.join(", "),
                library.songs.len(),
                library.errors.len()
            );
            for error in &library.errors {
                eprintln!("[rsing]   {error}");
            }
            let mut files = list.map(|list| rsing_library::SongFiles::load(&list));
            let changed = files.as_mut().map(|files| files.update(&library));
            let _ = sender.send(ReadLibrary {
                names: Arc::new(SongNames::new(&library.songs)),
                library,
                files,
                changed: changed.unwrap_or_default(),
            });
        })
        .expect("spawn library worker");
    receiver
}

/// Everything in the settings that decides which songs there are.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct LibraryWish {
    folders: Vec<String>,
    every_version: bool,
}

impl LibraryWish {
    fn of(settings: &rsing_library::Settings) -> Self {
        Self {
            folders: settings.song_folders.clone(),
            every_version: settings.every_version,
        }
    }
}

/// Which chart every file held, see [`rsing_library::song_files`].
#[derive(Default)]
pub(super) struct ChartFiles {
    /// None in tests: they keep no list.
    pub path: Option<PathBuf>,
    pub list: rsing_library::SongFiles,
    pub unsaved: bool,
}

impl App {
    /// Read all song folders. The songs of now stay until that is done.
    pub(super) fn read_library_again(&mut self) {
        let wish = LibraryWish::of(&self.settings);
        self.library_reading = Some(read_library(
            self.song_roots(),
            wish.every_version,
            self.chart_files.path.clone(),
        ));
        self.library_wish = wish;
    }

    /// The main folder and all others that the scan reads.
    pub(super) fn song_roots(&self) -> Vec<PathBuf> {
        // The command line may name more than one folder.
        let named = command_line::options().folders.iter().skip(1).cloned();
        let more = named.chain(self.settings.song_folders.iter().map(PathBuf::from));
        std::iter::once(self.library_root.clone())
            .chain(more)
            .collect()
    }

    /// Whether another library may take over, whichever page is open. It waits for everything
    /// alive that knows a song by its place in the library of now.
    pub(super) fn library_may_change(&self) -> bool {
        use AppState::{ConfirmExit, Countdown, Gameplay, Results};
        // The results offer the same song again. A medley is always in one of these too.
        let sung = matches!(self.screen, Screen::Gameplay(_))
            || matches!(
                self.game.state,
                Countdown | Gameplay | ConfirmExit | Results
            );
        !sung
            && !self.in_contest()
            && self.karaoke.queue.is_empty()
            // A group is called to the stage of Open Mic.
            && self.open_mic.check.is_none()
            && self.editor.is_none()
            && self.tools.check.is_none()
            // Nothing disappears under the hands of somebody who reads a list.
            && (self.game.library.is_empty() || !self.panels.point_at_songs())
    }

    /// Take over the songs once they are read.
    pub(super) fn poll_library(&mut self) {
        self.save_chart_files();
        let Some(reading) = &self.library_reading else {
            // One reading at a time; the last wish wins. Tests have no folder.
            if !self.library_root.as_os_str().is_empty()
                && self.library_wish != LibraryWish::of(&self.settings)
            {
                self.read_library_again();
            }
            return;
        };
        if !self.library_may_change() {
            return;
        }
        let read = reading.try_recv();
        if matches!(read, Err(mpsc::TryRecvError::Empty)) {
            return self.still_reading();
        }
        self.library_reading = None;
        match read {
            Err(_) => self.songs_unread(),
            Ok(ReadLibrary {
                library,
                files,
                changed,
                names,
            }) => {
                // Somebody may have been faster than the disk.
                let early = self.game.library.is_empty() && self.game.state == AppState::SongSelect;
                let typed = early.then(|| std::mem::take(&mut self.song_select.filter));
                self.exchange_songs(library);
                self.follow_changed_charts(changed);
                self.statistics.write(Write::ConnectImports(names));
                if let Some(files) = files {
                    self.chart_files.list = files;
                    self.chart_files.unsaved = true;
                }
                self.background_collage.refresh();
                self.panels.library_changed(&self.game.library);
                self.renew_contest_source();
                self.offer_songs();
                if let Some(typed) = typed.filter(|typed| !typed.is_empty()) {
                    self.open_song_select();
                    self.song_select.set_filter(typed, &self.game.library);
                    self.browsing.open = true;
                }
            }
        }
        self.refresh_library_page();
    }

    /// Another program has changed these charts. Results, mark and place in the
    /// playlists go along, as after a change in the song editor.
    fn follow_changed_charts(&mut self, changed: Vec<(usize, rsing_library::stats::SongMove)>) {
        if changed.is_empty() {
            return;
        }
        eprintln!("[rsing] results follow {} changed charts", changed.len());
        for (index, change) in &changed {
            self.settings.move_song(&change.old, &change.new);
            self.panels
                .move_song(&change.old, &self.game.library[*index]);
            if let Some(history) = &mut self.statistics.songs {
                history.move_song(change);
            }
        }
        let moves = changed.into_iter().map(|(_, change)| change).collect();
        self.statistics.write(Write::MoveSongs(moves));
        self.save_settings();
    }

    /// Only when the statistics have moved the results. Before that the old list is
    /// right: the next start finds the same changes again.
    fn save_chart_files(&mut self) {
        let worker = self.statistics.worker.as_ref();
        let done = worker.is_none_or(|worker| worker.ready && worker.pending() == 0);
        if !self.chart_files.unsaved || !done {
            return;
        }
        self.chart_files.unsaved = false;
        let (Some(path), list) = (&self.chart_files.path, &self.chart_files.list) else {
            return;
        };
        let (path, list) = (path.clone(), list.clone());
        std::thread::spawn(move || {
            if let Err(error) = list.save(&path) {
                eprintln!("[rsing] list of the song files: {error}");
            }
        });
    }

    /// Called in every frame. Entering the screen fills the groups, returns to
    /// the last place and asks for the history of the singers.
    pub(super) fn update_song_select(&mut self, dt_ms: f64) {
        let open = self.game.state == AppState::SongSelect;
        if open && !self.browsing.open {
            self.open_song_select();
        }
        self.browsing.open = open;
        if !open {
            self.browsing.held.stop();
            self.jukebox = Default::default();
            return;
        }
        let steps = self.browsing.held.advance(dt_ms);
        if steps != 0 && self.browsing.held.groups() {
            self.song_select
                .browse_categories(steps, &self.game.library);
        } else if steps != 0 {
            self.song_select.browse(steps);
        }
        self.update_shuffle(dt_ms);
        self.update_jukebox(dt_ms);
        self.look_up_leaders();
        self.look_up_playlist();
    }

    /// The best results of a song are looked up once the selection rests.
    fn look_up_leaders(&mut self) {
        let count = self.settings.best_list.singers();
        if count == 0 || self.game.session.karaoke {
            return;
        }
        let songs = &self.game.library;
        let song = self.song_select.selected(songs).map(|index| &songs[index]);
        let rested = self.browsing.rested_ms >= FACTS_REST_MS;
        let song = song.filter(|song| rested && !song.facts.duet && !song.facts.key.is_empty());
        if let Some(song) = song {
            self.statistics.request_leaders(&song.facts.key, count);
        }
    }

    /// Without a key press the list goes on to another song. A round is chosen
    /// alone, a medley is not.
    fn update_shuffle(&mut self, dt_ms: f64) {
        if self.medley.enabled || self.browsing.held.flying() {
            return self.shuffle.touch();
        }
        // Whoever reads a list or the help wants to come back to the same song.
        if self.panel_open() || self.help.is_some() {
            return;
        }
        let jukebox = self.jukebox.on();
        let songs = self.song_select.visible_indices().len();
        // Playback goes on with one song, too.
        let songs = if jukebox { songs.max(2) } else { songs };
        let sound = self.song_preview.sound();
        let time = self.jukebox.time(self.settings.shuffle);
        if self.shuffle.advance(time, dt_ms, sound, songs) {
            if jukebox {
                self.next_jukebox_song();
            } else {
                self.random_song();
            }
        }
    }

    pub(super) fn random_song(&mut self) {
        let r = self.next_random();
        self.song_select
            .random_select(&self.game.library, &mut || r);
    }

    pub(super) fn random_song_anywhere(&mut self) {
        let r = self.next_random();
        self.song_select
            .random_anywhere(&self.game.library, &mut || r);
    }

    /// How the settings want the song that plays while somebody chooses.
    pub(super) fn preview_wish(&self) -> preview::Wish {
        let settings = &self.settings;
        let jukebox = self.jukebox.on();
        let volume = if jukebox {
            settings.singing.song_volume
        } else {
            settings.preview_volume
        };
        preview::Wish {
            volume: volume as f32 / 100.0,
            fade_ms: settings.preview_fade_ms as f64,
            video: settings.preview_video || jukebox || self.game.state != AppState::SongSelect,
            from_start: jukebox || self.shuffle.from_start(settings.shuffle),
        }
    }

    /// "Sing together" has asked for the singers of one song.
    pub(super) fn sing_chosen_song(&mut self) {
        let Some(chart) = self.panels.next_song.take() else {
            return;
        };
        let mut songs = self.game.library.iter();
        if let Some(index) = songs.position(|song| song.txt_path == chart) {
            self.game.select_song(index);
            self.game.session.together = true;
        }
    }

    fn open_song_select(&mut self) {
        self.statistics.forget_leaders();
        self.shuffle.touch();
        // The key of the editor is named here.
        self.editor_setup.labels.read_keyboard();
        let profile = self.settings.player_ids.first().cloned().flatten();
        self.statistics.request_songs(profile);
        self.enter_song_list();
        self.browsing.open = true;
    }

    pub(super) fn enter_song_list(&mut self) {
        self.song_select.playlists = self.listed_songs();
        self.song_select.without_lyrics = !self.settings.search_lyrics;
        let context = ListContext {
            favourites: &self.settings.favourites,
            history: self.statistics.songs.as_ref(),
            level: level(&self.settings),
            now: rsing_library::stats::now(),
        };
        let songs = &self.game.library;
        self.song_select.sort = self.settings.song_sort;
        self.song_select.group_by = self.settings.group_by;
        self.song_select.refresh(songs, &context);
        if !std::mem::replace(&mut self.song_select.placed, true) {
            let (group, song) = (&self.settings.last_category, &self.settings.last_song);
            self.song_select.restore(songs, group, song);
        }
    }

    /// The next order of the list. The key can mean something else while the
    /// statistics cannot be saved; the button on the screen never does.
    pub(super) fn change_song_order(&mut self) {
        if self.game.state != AppState::SongSelect || !self.song_select.sortable() {
            return;
        }
        let sort = self.settings.song_sort.next();
        self.song_select.set_sort(sort, &self.game.library);
        self.settings.song_sort = sort;
        self.save_settings();
    }

    /// Other groups for the same songs. The selected song stays selected.
    pub(super) fn change_grouping(&mut self, delta: i32) {
        if self.game.state != AppState::SongSelect {
            return;
        }
        let grouping = self.settings.group_by.cycle(delta);
        self.song_select.set_grouping(grouping, &self.game.library);
        self.settings.group_by = grouping;
        self.save_settings();
    }

    /// Keep group and song for the next start. A medley picks many songs and
    /// has no place to return to.
    pub(super) fn remember_song(&mut self) {
        if self.song_select.medley_only {
            return;
        }
        let Some((group, song)) = self.song_select.place(&self.game.library) else {
            return;
        };
        if (&self.settings.last_category, &self.settings.last_song) != (&group, &song) {
            (self.settings.last_category, self.settings.last_song) = (group, song);
            self.save_settings();
        }
    }

    pub(super) fn song_select_key(&mut self, key: KeyCode, typed: Option<char>) {
        let songs = &self.game.library;
        match key {
            // The first Esc ends the search, the next one leaves.
            KeyCode::Escape if !self.song_select.filter.is_empty() => {
                self.song_select.set_filter(String::new(), songs);
            }
            KeyCode::Escape if self.medley.enabled => self.leave_medley_browser(),
            KeyCode::Escape if self.game.session.karaoke => {
                self.remember_song();
                self.close_karaoke();
            }
            KeyCode::Escape => {
                self.remember_song();
                self.player_select.reset_entry();
                self.game.state = AppState::PlayerSelect;
            }
            KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                let direction = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                if self.modifiers.shift_key() {
                    self.song_select.jump(direction, songs);
                    self.browsing.held.show_heading(false);
                } else {
                    self.song_select.move_cursor(direction, songs);
                }
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown => {
                let direction = if key == KeyCode::ArrowUp { -1 } else { 1 };
                if self.modifiers.shift_key() {
                    self.song_select.jump_category(direction, songs);
                    self.browsing.held.show_heading(true);
                } else {
                    self.song_select.move_category(direction, songs);
                }
            }
            KeyCode::Home | KeyCode::End => self.song_select.go_to_end(key == KeyCode::End),
            KeyCode::F2 => self.quick_medley(),
            KeyCode::F3 => self.toggle_favourite(),
            KeyCode::F4 => self.change_grouping(1),
            KeyCode::F5 => self.toggle_in_playlist(self.modifiers.shift_key()),
            // Only what the open playlist shows; a search shows other songs, too.
            KeyCode::Delete => {
                let playlist = self.song_select.group().is_some_and(Group::is_playlist);
                if playlist && self.song_select.filter.is_empty() {
                    self.toggle_in_playlist(false);
                }
            }
            KeyCode::F6 => self.change_song_order(),
            KeyCode::F7 => self.start_jukebox(),
            KeyCode::F8 => self.open_song_menu(),
            KeyCode::F9 => self.medley_with_selected(),
            KeyCode::Tab if self.modifiers.shift_key() => self.random_song_anywhere(),
            KeyCode::Tab => self.random_song(),
            KeyCode::Backspace => {
                self.medley.browser_focus = None;
                let mut filter = self.song_select.filter.clone();
                filter.pop();
                self.song_select.set_filter(filter, songs);
            }
            KeyCode::Enter | KeyCode::NumpadEnter => self.choose_song(),
            _ => {
                if let Some(c) = typed.filter(|c| !c.is_control()) {
                    self.medley.browser_focus = None;
                    let mut filter = self.song_select.filter.clone();
                    filter.push(c);
                    self.song_select.set_filter(filter, songs);
                }
            }
        }
    }

    /// A key went down on the keyboard. Clicks run the same commands, but
    /// nothing would end the browsing that they begin.
    pub(super) fn hold_key(&mut self, key: KeyCode) {
        let listed = self.game.state == AppState::SongSelect && !self.jukebox.on();
        if !listed || self.help.is_some() || self.panel_open() {
            return;
        }
        match key {
            // From letter to letter once per press.
            _ if self.modifiers.shift_key() => self.browsing.held.stop(),
            KeyCode::ArrowLeft => self.browsing.held.press(-1, false),
            KeyCode::ArrowRight => self.browsing.held.press(1, false),
            KeyCode::ArrowUp => self.browsing.held.press(-1, true),
            KeyCode::ArrowDown => self.browsing.held.press(1, true),
            // Any other key wants the song that is selected now.
            _ => self.browsing.held.stop(),
        }
    }

    pub(super) fn key_up(&mut self, key: KeyCode) {
        self.editor_key_up(key);
        match key {
            KeyCode::ArrowLeft => self.browsing.held.release(-1, false),
            KeyCode::ArrowRight => self.browsing.held.release(1, false),
            KeyCode::ArrowUp => self.browsing.held.release(-1, true),
            KeyCode::ArrowDown => self.browsing.held.release(1, true),
            _ => {}
        }
    }

    /// Whether a held key acts again: only to delete typed text, and to move
    /// through a long list. Held arrows have their own speed, everything else
    /// happens once per press.
    pub(super) fn repeats(&self, key: KeyCode) -> bool {
        if self.panel_open() || self.setting_list_open() {
            return matches!(
                key,
                KeyCode::Backspace
                    | KeyCode::ArrowUp
                    | KeyCode::ArrowDown
                    | KeyCode::PageUp
                    | KeyCode::PageDown
            );
        }
        let typing = matches!(
            self.game.state,
            AppState::SongSelect | AppState::Stats | AppState::Profiles | AppState::Converter
        );
        // The list of MIDI files can be long.
        let walks = self.game.state == AppState::Converter
            && matches!(key, KeyCode::ArrowUp | KeyCode::ArrowDown);
        (key == KeyCode::Backspace && typing) || walks || self.pages_repeat(key)
    }

    pub(super) fn choose_song(&mut self) {
        if self.game.library.is_empty() {
            return self.ask_for_songs();
        }
        let Some(index) = self.song_select.selected(&self.game.library) else {
            return;
        };
        if !self.medley.enabled {
            self.remember_song();
            if self.game.session.karaoke {
                self.queue_songs();
            }
            self.game.select_song(index);
            return;
        }
        if rsing_ui::medley_queue::add_to_queue(&mut self.medley.queue, &[index]) > 0 {
            self.medley.queue_top = None;
            self.song_select
                .set_queued_songs(&self.game.library, &self.medley.queue);
        }
        self.medley.browser_focus = None;
    }

    /// Marks belong to the chart, so every copy of it in the library has them.
    pub(super) fn toggle_favourite(&mut self) {
        let songs = &self.game.library;
        let Some(selected) = self.song_select.selected(songs) else {
            return;
        };
        let key = &songs[selected].facts.key;
        if key.is_empty() {
            return;
        }
        let marked = !self.settings.favourites.remove(key);
        if marked {
            self.settings.favourites.insert(key.clone());
        }
        for (index, _) in songs
            .iter()
            .enumerate()
            .filter(|(_, s)| s.facts.key == *key)
        {
            self.song_select.mark_favourite(songs, index, marked);
        }
        self.browsing.heart = Some((selected, 0.0));
        self.save_settings();
    }
}

/// The difficulty whose records count: the one of the first singer.
pub(super) fn level(settings: &rsing_library::Settings) -> usize {
    let own = settings.difficulty_of(0);
    rsing_library::DIFFICULTIES
        .iter()
        .position(|d| *d == own)
        .unwrap_or(0)
}

/// Everything the song selection shows.
pub(super) struct SongSelectView<'a> {
    pub library: &'a [SongIndexEntry],
    pub state: &'a SongSelectState,
    pub settings: &'a rsing_library::Settings,
    pub history: Option<&'a SongHistory>,
    pub browsing: &'a Browsing,
    /// Where songs are looked for, and whether that still goes on.
    pub root: &'a Path,
    pub reading: bool,
    /// The keys that open the song editor, and what they do.
    pub edit_hint: Option<String>,
    /// The best results of the selected solo song, if the settings want them.
    pub leaders: &'a [BestResult],
    /// The songs are for Karaoke, where nobody beats a result.
    pub karaoke: bool,
    pub eq_levels: &'a [f32],
    pub motion: Option<(
        &'a ui_motion::CaptionDeck,
        &'a rsing_ui::carousel_motion::CarouselMotion,
    )>,
}

/// One cover card. Layers are drawn from back to front.
pub(super) struct SongSelectCardLayer<'a> {
    pub image: Option<rsing_render::ImageDraw<'a>>,
    pub chrome: DrawList,
}

/// The canvas of one frame, to keep the argument lists short.
pub(super) struct Pen<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    pub list: &'a mut DrawList,
    hits: &'a mut Vec<HitRegion>,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
}

impl<'a> Pen<'a> {
    pub fn new(
        gpu: &'a Gpu,
        text: &'a mut TextRenderer,
        list: &'a mut DrawList,
        hits: &'a mut Vec<HitRegion>,
        w: f32,
        h: f32,
    ) -> Self {
        Self {
            gpu,
            text,
            list,
            hits,
            w,
            h,
            scale: rsing_ui::viewport_scale(w, h),
        }
    }
}

impl Pen<'_> {
    pub fn width(&mut self, content: &str, font: FontSpec) -> f32 {
        self.text.measure(content, font, None).0
    }

    /// Shrink the font to `floor` of its size and then shorten the text until it
    /// fits.
    pub fn fit(
        &mut self,
        content: &str,
        mut font: FontSpec,
        max_w: f32,
        floor: f32,
    ) -> (String, FontSpec) {
        let floor = font.size * floor;
        while self.width(content, font) > max_w && font.size > floor {
            font.size = (font.size - 1.0).max(floor);
        }
        let mut fitted = content.to_string();
        while self.width(&fitted, font) > max_w && fitted.chars().count() > 1 {
            if fitted.ends_with('…') {
                fitted.pop();
            }
            fitted.pop();
            fitted.push('…');
        }
        (fitted, font)
    }

    /// One line whose middle is at `cy`.
    pub fn line(
        &mut self,
        content: &str,
        x: f32,
        cy: f32,
        font: FontSpec,
        color: Color,
        max_w: f32,
    ) {
        let (content, font) = self.fit(content, font, max_w, 0.65);
        let y = cy - self.text.measure(&content, font, None).1 / 2.0;
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.text
            .draw(device, queue, self.list, x, y, &content, font, color, None);
    }

    pub fn pill(&mut self, rect: Rect, fill: Color, border: Option<Color>, action: Action) {
        let radius = rect.h / 2.0;
        self.hits.push(HitRegion::new(rect, action).rounded(radius));
        self.list
            .rrect(rect.x, rect.y, rect.w, rect.h, radius, fill);
        if let Some(border) = border {
            self.list
                .rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, 1.0, border);
        }
    }

    fn icon(&mut self, name: &str, cx: f32, cy: f32, size: f32, color: Color) {
        let rect = Rect::new(cx - size / 2.0, cy - size / 2.0, size, size);
        rsing_render::draw_icon(self.list, name, rect, color);
    }
}

/// Song selection: header and search, groups and order, the selected song,
/// the cover carousel and the keys. The covers are returned as layers, so that
/// the application can draw them between the background and the interface.
///
/// Text colors stay the same over a preview video. Its brightness is adapted
/// in the background pass, otherwise titles would change color mid-selection.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_song_select<'a>(
    view: &SongSelectView<'_>,
    covers: &'a Covers,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Vec<SongSelectCardLayer<'a>> {
    let mut pen = Pen::new(gpu, text, list, hits, w, h);
    let title = match view.karaoke {
        true => "Karaoke",
        false if view.state.medley_only => "Free choice",
        false => "Pick your next song",
    };
    draw_header(&mut pen, view.state, tr(title));
    draw_groups(&mut pen, view.state);
    let Some(selected) = view.state.selected(view.library) else {
        draw_empty(&mut pen, view);
        return Vec::new();
    };
    draw_captions(&mut pen, view, selected);
    draw_equalizer(&mut pen, view.eq_levels, equalizer_place(view, w, h));
    if view.settings.song_counter {
        draw_counter(&mut pen, view.state);
    }
    // A Medley has its own line there, see `SongCaption`.
    if !view.state.medley_only {
        draw_facts(&mut pen, view, &view.library[selected]);
    }
    draw_playlists(&mut pen, &view.browsing.listed.all);
    draw_keys(&mut pen, view);
    let mut layers = draw_cards(&mut pen, view, covers);
    let heading = if view.browsing.held.groups() {
        view.state.category_heading()
    } else {
        view.state.heading(view.library)
    };
    let heading_alpha = view.browsing.held.heading_alpha();
    if heading_alpha > 0.0 && !heading.is_empty() {
        let mut bubble = DrawList::new();
        let mut pen = Pen {
            list: &mut bubble,
            ..pen
        };
        draw_heading(&mut pen, &heading);
        bubble.present_since(0, [0.0; 2], heading_alpha);
        layers.push(SongSelectCardLayer {
            image: None,
            chrome: bubble,
        });
    }
    layers
}

fn draw_header(pen: &mut Pen, state: &SongSelectState, title: &str) {
    let (w, h) = (pen.w, pen.h);
    let font = FontSpec::heading(ui_height(w, h, 0.058));
    let (x, y) = (w * 0.05, h * 0.04);
    let title_h = pen.text.measure(title, font, None).1;
    label(
        pen.text,
        pen.gpu,
        pen.list,
        title,
        x,
        y,
        font,
        TEXT,
        w * 0.52,
    );
    let rule_h = (h * 0.006).max(3.0);
    let rule_y = y + title_h + h * 0.012;
    pen.list
        .rrect(x + 2.0, rule_y, w * 0.06, rule_h, rule_h / 2.0, ACCENT);

    // Search field; `mouse::draw_controls` adds the button that empties it.
    let field = Rect::new(w * 0.59, h * 0.048, w * 0.36, h * 0.05);
    pen.pill(field, SURFACE, Some(BORDER), Action::Search);
    let icon_d = field.h * 0.5;
    let pad = field.w * 0.03;
    pen.icon(
        "search",
        field.x + pad + icon_d / 2.0,
        field.centery(),
        icon_d,
        TEXT_DIM,
    );
    let font = FontSpec::body(ui_height(w, h, 0.026));
    let text_x = field.x + pad + icon_d + 8.0;
    let mut max_w = field.right() - field.h - 4.0 - text_x;
    if let Some(hits) = state.search_hits() {
        let hits = rsing_ui::i18n::counted("1 hit", "{n} hits", hits);
        let font = FontSpec::body(font.size * 0.8);
        let hits_w = pen.width(&hits, font);
        max_w -= hits_w + pad;
        let x = text_x + max_w + pad;
        pen.line(&hits, x, field.centery(), font, TEXT_MUTED, hits_w + 0.5);
    }
    let (content, color) = if state.filter.is_empty() {
        // With a controller, a button opens the letters.
        let sign = pad::sign(rsing_render::PadSign::LeftStick);
        let sign = sign.map_or(String::new(), |sign| sign + " ");
        (
            sign + tr("Type title, artist, year, genre, language …"),
            TEXT_MUTED,
        )
    } else {
        let typed = search_text(&state.filter, max_w, |part| {
            pen.text.measure(part, font, None).0
        });
        (typed, TEXT_DIM)
    };
    pen.line(&content, text_x, field.centery(), font, color, max_w);
}

/// Groups as far as they fit around the current one, and the order at the end
/// of the same row.
fn draw_groups(pen: &mut Pen, state: &SongSelectState) {
    let (w, h) = (pen.w, pen.h);
    let (y, tab_h, gap) = (h * 0.145, h * 0.05, h * 0.016);
    let font = FontSpec::body(ui_height(w, h, 0.026));
    let pad = tab_h * 0.65;
    let mut right = w * 0.95;
    let searching = !state.filter.is_empty();
    // Outside a search its place stays free, so that the grouping never moves.
    if state.visible_indices().len() > 1 || !searching {
        right -= draw_order(pen, state, right, y, tab_h, font) + gap;
    }
    if !searching {
        right -= draw_grouping(pen, state, right, y, tab_h, font) + gap;
    }

    let groups: Vec<&Group> = state.groups().collect();
    // Lines separate the groups that the game fills, the playlists and the rest.
    let kind = |i: usize| (groups[i].smart(), groups[i].shares_library());
    let divided = |i: usize| i > 0 && kind(i - 1) != kind(i);
    // A sign tells a playlist from a folder with the same name.
    let sign = tab_h * 0.42;
    let sign_w = |i: usize| {
        if groups[i].is_playlist() {
            sign + tab_h * 0.2
        } else {
            0.0
        }
    };
    let mut x = w * 0.05;
    let (count, selected) = (groups.len(), state.group_index);
    let (window, widths) =
        rsing_ui::measured_category_window(count, selected, right - x, gap, tab_h, |i| {
            let divider = if divided(i) { gap } else { 0.0 };
            pen.width(groups[i].label(), font) + sign_w(i) + pad * 2.0 + divider
        });
    let first = window.start;
    let more = |pen: &mut Pen, x: f32, icon: &str, command: Command, tab: usize| {
        let rect = Rect::new(x, y, tab_h, tab_h);
        // A click on a group can leave the search, unlike Up or Down.
        let target = if searching {
            Action::Category(tab)
        } else {
            Action::Command(command)
        };
        pen.pill(rect, SURFACE_SOFT, Some(BORDER), target);
        pen.icon(
            icon,
            rect.centerx(),
            rect.centery(),
            tab_h * 0.42,
            TEXT_MUTED,
        );
    };
    if window.start > 0 {
        more(
            pen,
            x,
            "arrow_left",
            Command::PreviousCategory,
            window.start - 1,
        );
        x += tab_h + gap;
    }
    let hidden_right = window.end < groups.len();
    let next_group = window.end;
    let room = right - if hidden_right { tab_h + gap } else { 0.0 };
    for i in window {
        if divided(i) {
            pen.list.rrect(
                x,
                y + tab_h * 0.2,
                1.5 * pen.scale,
                tab_h * 0.6,
                0.0,
                TEXT_MUTED,
            );
            x += gap;
        }
        let divider = if divided(i) { gap } else { 0.0 };
        let pill_w = (widths[i - first] - divider).min((room - x).max(1.0));
        let rect = Rect::new(x, y, pill_w, tab_h);
        let (fill, border, color) = if i == state.group_index {
            (ACCENT, None, SCRIM)
        } else {
            (SURFACE_SOFT, Some(BORDER), TEXT_DIM)
        };
        pen.pill(rect, fill, border, Action::Category(i));
        let name = groups[i].label();
        // Only a name that is wider than the row leaves less than the padding.
        let text_w = pen.width(name, font).min(pill_w - pad - sign_w(i)).max(1.0);
        let left = rect.centerx() - (text_w + sign_w(i)) / 2.0;
        if groups[i].is_playlist() {
            pen.icon("playlist", left + sign / 2.0, rect.centery(), sign, color);
        }
        pen.line(
            name,
            left + sign_w(i),
            rect.centery(),
            font,
            color,
            text_w + 0.5,
        );
        x += pill_w + gap;
    }
    if hidden_right {
        more(pen, x, "arrow_right", Command::NextCategory, next_group);
    }
}

/// The order of the songs with its key.
fn draw_order(
    pen: &mut Pen,
    state: &SongSelectState,
    right: f32,
    y: f32,
    tab_h: f32,
    font: FontSpec,
) -> f32 {
    let choice = Choice {
        icon: "sort",
        key: "F6",
        command: Command::Sort,
        names: SongSort::ALL.map(sort_name).to_vec(),
        chosen: sort_name(state.sort),
        visible: state.sortable() && state.visible_indices().len() > 1,
    };
    draw_choice(pen, choice, right, y, tab_h, font)
}

/// What the groups stand for, with its key.
fn draw_grouping(
    pen: &mut Pen,
    state: &SongSelectState,
    right: f32,
    y: f32,
    tab_h: f32,
    font: FontSpec,
) -> f32 {
    let choice = Choice {
        icon: "disc",
        key: "F4",
        command: Command::GroupBy,
        names: GroupBy::ALL.map(group_name).to_vec(),
        chosen: group_name(state.group_by),
        visible: true,
    };
    draw_choice(pen, choice, right, y, tab_h, font)
}

struct Choice {
    icon: &'static str,
    key: &'static str,
    command: Command,
    /// All names that can stand here, in English.
    names: Vec<&'static str>,
    chosen: &'static str,
    visible: bool,
}

/// One choice for the whole list with its key. Returns the width of the
/// control, which is the same for every value, so that the groups stay where
/// they are.
fn draw_choice(
    pen: &mut Pen,
    choice: Choice,
    right: f32,
    y: f32,
    tab_h: f32,
    font: FontSpec,
) -> f32 {
    let key_font = FontSpec::body(font.size * 0.8);
    let (pad, icon) = (tab_h * 0.45, tab_h * 0.5);
    let actions = pad::sign(rsing_render::PadSign::View);
    let key = actions.as_deref().unwrap_or(choice.key);
    let key_w = pen.width(key, key_font);
    let widest = choice
        .names
        .iter()
        .map(|name| pen.width(tr(name), font))
        .fold(0.0, f32::max)
        .min(pen.w * 0.14);
    let width = pad * 3.0 + icon + widest + key_w;
    if choice.visible {
        let rect = Rect::new(right - width, y, width, tab_h);
        pen.pill(rect, SURFACE, Some(BORDER), Action::Command(choice.command));
        let cy = rect.centery();
        pen.icon(choice.icon, rect.x + pad + icon / 2.0, cy, icon, TEXT_DIM);
        let x = rect.x + pad * 1.5 + icon;
        pen.line(tr(choice.chosen), x, cy, font, TEXT_DIM, widest + 0.5);
        let key_x = rect.right() - pad - key_w;
        pen.line(key, key_x, cy, key_font, TEXT_MUTED, key_w + 0.5);
    }
    width
}

fn draw_empty(pen: &mut Pen, view: &SongSelectView) {
    let (w, h) = (pen.w, pen.h);
    let mut centered = |content: &str, y: f32, font: FontSpec, color: Color| {
        let max_w = w * 0.9;
        let width = pen.width(content, font).min(max_w);
        pen.line(content, (w - width) / 2.0, y, font, color, max_w + 0.5);
    };
    let missing = view.library.is_empty() && !view.reading;
    let (title, hint) = if view.reading {
        (tr("Loading songs…"), None)
    } else if missing {
        let path = rsing_platform::config::display_path(view.root);
        let hint = message("Put song folders into {path}", &[("path", path)]);
        (tr("No songs found"), Some(hint))
    } else {
        let hint = pad::hint("Esc clears the search").to_string();
        let searching = !view.state.filter.is_empty();
        (tr("No matches"), searching.then_some(hint))
    };
    centered(
        title,
        h * 0.5,
        FontSpec::heading(ui_height(w, h, 0.05)),
        TEXT_DIM,
    );
    let font = FontSpec::body(ui_height(w, h, 0.028));
    if let Some(hint) = hint {
        centered(&hint, h * 0.57, font, TEXT_DIM);
    }
    if missing {
        // Enter does it here, too: that is a button of a controller.
        let key = if pad::active() { "Enter" } else { "Ctrl+R" };
        let words = pad::caption(key, tr("Read the songs again"));
        let room = w * 0.8;
        let button_h = font.size * 2.2;
        let button_w = (pen.width(&words, font) + button_h).min(room);
        let button = Rect::new((w - button_w) / 2.0, h * 0.63, button_w, button_h);
        let command = Action::Command(Command::ReadSongs);
        pen.pill(button, SURFACE, Some(BORDER), command);
        let text_w = pen.width(&words, font).min(room - button_h);
        let x = (w - text_w) / 2.0;
        pen.line(&words, x, button.centery(), font, TEXT, text_w + 0.5);
    }
}

fn draw_captions(pen: &mut Pen, view: &SongSelectView, selected: usize) {
    let Some((captions, motion)) = view.motion else {
        let song = &view.library[selected];
        let reasons = view.state.reasons(song);
        let caption = ui_motion::SongCaption::new(song, reasons, view.state.medley_only);
        draw_caption(pen, &caption);
        return;
    };
    for (caption, incoming) in [(&captions.previous, false), (&captions.current, true)] {
        let pose = motion.metadata_pose(incoming, policy());
        if let Some(caption) = caption.as_ref().filter(|_| pose.alpha > 0.0) {
            let start = pen.list.items.len();
            draw_caption(pen, caption);
            let offset = pose.offset.map(|v| (v * pen.scale).round());
            pen.list.present_since(start, offset, pose.alpha);
        }
    }
}

fn draw_caption(pen: &mut Pen, caption: &ui_motion::SongCaption) {
    let (w, h, s) = (pen.w, pen.h, pen.scale);
    for (line, y, font, color) in [
        (0, 0.641, FontSpec::body(21.0 * s), TEXT_DIM),
        (1, 0.70, FontSpec::heading(38.0 * s), TEXT),
        (2, 0.773, FontSpec::body(23.0 * s), TEXT_DIM),
        (3, 0.825, FontSpec::body(20.0 * s), TEXT_DIM),
    ] {
        let line = &caption.lines[line];
        if !line.text.is_empty() {
            draw_search_label(pen, line, w / 2.0, h * y, font, color, w * 0.56);
        }
    }
}

/// How far a centered label shrinks before it is cut off.
const SMALLEST_LABEL: f32 = 0.65;

/// Fit a centered label and color the found characters in the same shaped line.
/// Returns its width and height.
fn draw_search_label(
    pen: &mut Pen,
    line: &Marked,
    cx: f32,
    y: f32,
    font: FontSpec,
    color: Color,
    max_w: f32,
) -> (f32, f32) {
    let (fitted, font) = pen.fit(&line.text, font, max_w, SMALLEST_LABEL);
    let ranges = line
        .found
        .iter()
        .filter_map(|r| {
            let end = r.end.min(if fitted == line.text {
                fitted.len()
            } else {
                fitted.len() - '…'.len_utf8()
            });
            (r.start < end).then_some(r.start..end)
        })
        .collect::<Vec<_>>();
    let (width, height) = pen.text.measure(&fitted, font, None);
    pen.text.draw_highlighted(
        &pen.gpu.device,
        &pen.gpu.queue,
        pen.list,
        cx - width / 2.0,
        y,
        &fitted,
        font,
        color,
        &ranges,
        ACCENT2,
        None,
    );
    (width, height)
}

/// Year, language, genres and length, as far as the chart tells them. A duet says
/// first that it is one. If there is no room for all `genres`, a mark stands for the rest.
fn facts_line(song: &SongIndexEntry, genres: usize, found: &[FoundFact]) -> Marked {
    let meta = &song.metadata;
    let mut line = Marked::default();
    if song.facts.duet {
        line.add_text(DOT, duet_sign());
    }
    if let Some(year) = meta.year.filter(|&year| year > 0) {
        let year = [year.to_string()];
        line.add(DOT, &marked::values(&year, FactKind::Year, 1, found));
    }
    let languages = marked::values(&meta.language, FactKind::Language, 2, found);
    line.add(DOT, &languages);
    let mut shown = marked::values(&meta.genre, FactKind::Genre, genres, found);
    if genres < meta.genre.len() {
        shown.add_text(" ", "…");
    }
    line.add(DOT, &shown);
    if song.facts.length_ms > 0.0 {
        line.add_text(DOT, &clock(song.facts.length_ms));
    }
    line
}

/// The line about the song with as many genres as fit, so that the length and the version
/// behind them are not cut off.
fn fitting_facts(
    pen: &mut Pen,
    song: &SongIndexEntry,
    version: Option<&str>,
    found: &[FoundFact],
    font: FontSpec,
    max_w: f32,
) -> Marked {
    let mut genres = song.metadata.genre.len();
    loop {
        let mut line = facts_line(song, genres, found);
        line.add_text(DOT, version.unwrap_or_default());
        if genres < 2 || pen.fit(&line.text, font, max_w, SMALLEST_LABEL).0 == line.text {
            return line;
        }
        genres -= 1;
    }
}

/// The record of a solo song at the current difficulty, and the best result of
/// the first singer unless that is the record.
fn scores_to_beat(past: Option<&SongPast>, level: usize) -> [Option<&BestResult>; 2] {
    let find = |list: fn(&SongPast) -> &PartRecords| {
        past.and_then(|past| list(past)[0].get(level)?.as_ref())
    };
    let (best, own) = (find(|p| &p.best), find(|p| &p.own));
    [best, own.filter(|own| Some(*own) != best)]
}

/// The records of the two parts of a duet at the current difficulty.
fn part_records(past: Option<&SongPast>, level: usize) -> [Option<&BestResult>; 2] {
    [1, 2].map(|part: usize| past.and_then(|past| past.best[part].get(level)?.as_ref()))
}

/// What helps to decide: one line under the artist, and beside the title how
/// hard the song is and which score has to be beaten.
fn draw_facts(pen: &mut Pen, view: &SongSelectView, song: &SongIndexEntry) {
    let alpha = view.browsing.facts_alpha();
    if alpha <= 0.0 {
        return;
    }
    let (w, h, s) = (pen.w, pen.h, pen.scale);
    let start = pen.list.items.len();
    let font = FontSpec::body(20.0 * s);
    // Only these settings bring the same song into the list more than once.
    let every = view.settings.every_version || !view.settings.song_folders.is_empty();
    let selected = every.then(|| view.state.selected(view.library)).flatten();
    let version = selected.and_then(|at| rsing_library::version_name(view.library, at));
    let y = h * 0.825;
    // The icon of a duet belongs to the line and moves its middle.
    let sign_w = if song.facts.duet { 28.0 * s } else { 0.0 };
    let middle = (w + sign_w) / 2.0;
    let max_w = w * 0.56 - sign_w;
    let found = view.state.reasons(song).facts;
    let line = fitting_facts(pen, song, version.as_deref(), &found, font, max_w);
    let (width, height) = draw_search_label(pen, &line, middle, y, font, TEXT_DIM, max_w);
    if song.facts.duet {
        let left = middle - width / 2.0 - sign_w;
        let (x, y, size) = (left + 10.0 * s, y + height / 2.0, 20.0 * s);
        pen.icon("users", x, y, size, TEXT_DIM);
    }

    // The same column as the equalizer below.
    let (x, right) = (w * 0.80, w * 0.95);
    let mut y = h * 0.75 - 98.0 * s;
    if song.facts.marks > 0 && view.settings.song_difficulty {
        let (mark, step) = (10.0 * s, 15.0 * s);
        let marks_w = step * 4.0 + mark;
        let max_w = right - x - marks_w - 10.0 * s;
        let font = FontSpec::body(16.0 * s);
        pen.line(tr("Difficulty"), x, y, font, TEXT_DIM, max_w);
        for i in 0..5u8 {
            let mark_x = right - marks_w + f32::from(i) * step;
            let top = y - mark / 2.0;
            let color = if i < song.facts.marks {
                ACCENT
            } else {
                TEXT_MUTED.with_alpha(0.35)
            };
            pen.list.circle(mark_x, top, mark, color);
        }
    }
    let past = view.history.and_then(|h| h.get(&song.facts.key));
    let level = level(view.settings);
    let top = y;
    let end = match view.settings.best_list {
        _ if view.karaoke => y,
        BestList::Off => y,
        _ if song.facts.duet => draw_part_records(pen, song, past, level, [x, right], y),
        BestList::Record => draw_scores_to_beat(pen, past, level, [x, right], y),
        BestList::Top3 | BestList::Top5 => {
            let count = view.settings.best_list.singers();
            for (i, result) in view.leaders.iter().take(count).enumerate() {
                y += 26.0 * s;
                let font = FontSpec::body(17.0 * s);
                let color = if i == 0 { ink(GOLD, 4.5) } else { TEXT_DIM };
                pen.line(&format!("{}.", i + 1), x, y, font, color, 20.0 * s);
                draw_result(pen, result, [x + 23.0 * s, right], y, i == 0);
            }
            y
        }
    };
    if end > top {
        // All of them open the whole ranking.
        let (more, above) = (8.0 * s, top + 13.0 * s);
        let area = Rect::new(
            x - more,
            above,
            right - x + 2.0 * more,
            end - above + 13.0 * s,
        );
        pen.hits.push(HitRegion::new(area, Action::Ranking));
    }
    pen.list.present_since(start, [0.0; 2], alpha);
}

/// Every playlist that has the song: the button on the cover speaks of one only.
fn draw_playlists(pen: &mut Pen, lists: &[String]) {
    if lists.is_empty() {
        return;
    }
    let (w, h, s) = (pen.w, pen.h, pen.scale);
    let (icon, gap) = (17.0 * s, 9.0 * s);
    let room = w * 0.56 - icon - gap;
    let (line, font) = pen.fit(&lists.join("  ·  "), FontSpec::body(18.0 * s), room, 0.8);
    let width = pen.width(&line, font);
    let (x, y) = ((w - width - icon - gap) / 2.0, h * 0.884);
    pen.icon("playlist", x + icon / 2.0, y, icon, TEXT_MUTED);
    pen.line(&line, x + icon + gap, y, font, TEXT_MUTED, width + 0.5);
}

/// The record of a solo song, and the best result of the first singer. Returns
/// where they end.
fn draw_scores_to_beat(
    pen: &mut Pen,
    past: Option<&SongPast>,
    level: usize,
    [x, right]: [f32; 2],
    top: f32,
) -> f32 {
    let (s, mut y, mut end) = (pen.scale, top, top);
    let name_x = x + 23.0 * s;
    let results = scores_to_beat(past, level);
    for (result, record) in [(results[0], true), (results[1], false)] {
        y += 26.0 * s;
        let Some(result) = result else { continue };
        end = y;
        draw_result(pen, result, [name_x, right], y, record);
        if !record {
            // The first singer has this color on the other screens, too.
            let d = 9.0 * s;
            let left = x + 8.0 * s - d / 2.0;
            pen.list.circle(left, y - d / 2.0, d, PLAYER_COLORS[0]);
            continue;
        }
        pen.icon("trophy", x + 8.0 * s, y, 17.0 * s, GOLD);
        y += 18.0 * s;
        end = y;
        draw_small_stars(pen, result.score, name_x, y);
    }
    end
}

/// Who sang it on the left, and the points on the right.
fn draw_result(pen: &mut Pen, result: &BestResult, [x, right]: [f32; 2], y: f32, record: bool) {
    let font = FontSpec::body(17.0 * pen.scale);
    let color = if record { TEXT } else { TEXT_DIM };
    let score = score_label(result.score);
    let score_w = pen.width(&score, font);
    let name = match result.name.as_str() {
        "" => tr("Guest"),
        name => name,
    };
    let max_w = right - score_w - 8.0 * pen.scale - x;
    pen.line(name, x, y, font, color, max_w);
    pen.line(&score, right - score_w, y, font, color, score_w + 0.5);
}

/// Width of the stars below a record at a scale of 1.
const SMALL_STARS_W: f32 = 72.0;

fn draw_small_stars(pen: &mut Pen, score: i64, x: f32, y: f32) {
    let s = pen.scale;
    let stars = rsing_ui::star_count(score);
    for i in 0..5 {
        let (icon, color) = if i < stars {
            ("star", GOLD)
        } else {
            ("star_outline", TEXT_MUTED)
        };
        let cx = x + (6.0 + 15.0 * i as f32) * s;
        pen.icon(icon, cx, y, 12.0 * s, color);
    }
}

/// The records of both parts of a duet, each with the name of the part. They take
/// the room in which a solo song shows the best result of the first singer.
fn draw_part_records(
    pen: &mut Pen,
    song: &SongIndexEntry,
    past: Option<&SongPast>,
    level: usize,
    [x, right]: [f32; 2],
    mut y: f32,
) -> f32 {
    let s = pen.scale;
    let name_x = x + 23.0 * s;
    for (part, result) in Part::ALL.into_iter().zip(part_records(past, level)) {
        let Some(result) = result else { continue };
        y += 24.0 * s;
        pen.icon("trophy", x + 8.0 * s, y, 17.0 * s, GOLD);
        draw_result(pen, result, [name_x, right], y, true);
        y += 17.0 * s;
        let stars_x = right - SMALL_STARS_W * s;
        draw_small_stars(pen, result.score, stars_x, y);
        let label = rsing_ui::listed_part_name(&song.metadata, part);
        let max_w = stars_x - 8.0 * s - name_x;
        let floor = part_name_floor(&label);
        let (label, font) = pen.fit(&label, FontSpec::body(14.0 * s), max_w, floor);
        pen.line(&label, name_x, y, font, TEXT_DIM, max_w);
    }
    y
}

/// The bars stand below the results beside the song. Five of them need that
/// place for themselves; then the bars are on the other side, under Canti.
fn equalizer_place(view: &SongSelectView, w: f32, h: f32) -> Rect {
    let five = view.settings.best_list == BestList::Top5 && !view.state.medley_only;
    let (x, y) = if five { (0.05, 0.835) } else { (0.80, 0.75) };
    Rect::new(w * x, h * y, w * 0.15, h * 0.06)
}

/// Bars of the preview; without sound they rest at the bottom.
fn draw_equalizer(pen: &mut Pen, levels: &[f32], card: Rect) {
    let s = pen.scale;
    pen.list
        .rrect(card.x, card.y, card.w, card.h, 12.0, SURFACE);
    pen.list
        .rrect_stroke(card.x, card.y, card.w, card.h, 12.0, 1.0, BORDER);
    let gap = 3.0 * s;
    let count = levels.len().max(1) as f32;
    let bar_w = ((card.w - gap * (count - 1.0)) / count).max(4.0);
    let inner_h = card.h - 12.0 * s;
    let baseline = card.bottom() - 6.0;
    for (i, level) in levels.iter().enumerate() {
        let bar_h = inner_h.max(4.0) * level.clamp(0.0, 1.0);
        let color = if i % 2 == 0 { ACCENT } else { ACCENT2 };
        let x = card.x + i as f32 * (bar_w + gap);
        if bar_h >= 1.0 {
            let radius = (bar_w / 2.0).max(2.0);
            pen.list
                .rrect(x, baseline - bar_h, bar_w, bar_h, radius, color);
        }
    }
}

/// The place of the song in the list, below the equalizer.
fn draw_counter(pen: &mut Pen, state: &SongSelectState) {
    let text = format!("{} / {}", state.cursor + 1, state.visible_indices().len());
    let font = FontSpec::body(17.0 * pen.scale);
    let width = pen.width(&text, font);
    let x = pen.w * 0.95 - width;
    pen.line(&text, x, pen.h * 0.84, font, TEXT_DIM, width + 0.5);
}

/// Letters of the keys, as a part of the height.
const KEY_SIZE: f32 = 0.024;
const OPEN_EDITOR: Action = Action::EditorCommand(rsing_ui::editor::Command::Open);

/// The keys of the screen, each of them clickable.
fn draw_keys(pen: &mut Pen, view: &SongSelectView) {
    let state = view.state;
    enum Run<'a> {
        Icon(&'a str),
        Text(&'a str),
        /// Its icon follows.
        Key(&'a str),
    }
    let enter = pad::hint(if state.medley_only {
        "Enter add to queue"
    } else {
        "Enter play"
    });
    let escape = pad::hint(if state.filter.is_empty() {
        "Esc back"
    } else {
        "Esc clears the search"
    });
    // The editor works on one song, not on a medley or a Challenge.
    let single = !state.medley_only && !state.challenge_only;
    let edit = if pad::active() {
        Some(tr("Edit song"))
    } else {
        view.edit_hint.as_deref()
    };
    let edit = edit.filter(|_| single);
    let menu = pad::hint("F8 menu");
    let playlist = pad::hint_with(
        "F5 playlist",
        &[("F5", &[rsing_render::PadSign::RightStick])],
    );
    let (random, favourite) = (pad::hint("Tab random"), pad::key("F3").unwrap_or_default());
    let command = |command| Some(Action::Command(command));
    let mut runs = Vec::new();
    let several = state.visible_indices().len() > 1;
    if several {
        runs.extend([
            (Run::Icon("arrow_left"), command(Command::Previous)),
            (Run::Icon("arrow_right"), command(Command::Next)),
            (Run::Text(tr("browse")), None),
        ]);
    }
    if state.can_change_group() {
        runs.extend([
            (Run::Icon("arrow_up"), command(Command::PreviousCategory)),
            (Run::Icon("arrow_down"), command(Command::NextCategory)),
            (Run::Text(tr("category")), None),
        ]);
    }
    if several {
        runs.push((Run::Text(&random), command(Command::Random)));
    }
    runs.extend([
        (Run::Key(&favourite), command(Command::Favourite)),
        (Run::Icon("heart"), command(Command::Favourite)),
        (Run::Text(&playlist), command(Command::Playlist)),
        (Run::Text(&menu), command(Command::SongMenu)),
        (Run::Text(&enter), command(Command::Confirm)),
        (Run::Text(&escape), command(Command::Back)),
    ]);
    if state.medley_only && pad::active() {
        // That button starts the medley, as the queue says.
        runs.retain(|(_, action)| *action != command(Command::SongMenu));
    }
    if let Some(edit) = edit {
        runs.insert(runs.len() - 1, (Run::Text(edit), Some(OPEN_EDITOR)));
    }
    let actions = pad::active().then(pad::actions_hint);
    if let Some(actions) = &actions {
        runs.push((Run::Text(actions), None));
    }
    let (w, h) = (pen.w, pen.h);
    let layout = |pen: &mut Pen, size: f32| {
        let font = FontSpec::body(size);
        let widths: Vec<f32> = runs
            .iter()
            .map(|(run, _)| match run {
                Run::Icon("arrow_left" | "arrow_right") => size * 1.7,
                Run::Icon(_) => size * 1.1,
                Run::Text(content) | Run::Key(content) => pen.width(content, font),
            })
            .collect();
        // A key stands close to its word, and away from the next key.
        let gaps: Vec<f32> = runs
            .iter()
            .map(|(run, _)| match run {
                Run::Icon("heart") | Run::Text(_) => size * 1.55,
                Run::Icon(_) | Run::Key(_) => size * 0.6,
            })
            .collect();
        let total = widths.iter().sum::<f32>() + gaps[..gaps.len() - 1].iter().sum::<f32>();
        (widths, gaps, total)
    };
    let mut size = ui_height(w, h, KEY_SIZE);
    let (_, _, total) = layout(pen, size);
    size *= (w * 0.94 / total).min(1.0);
    let (widths, gaps, total) = layout(pen, size);
    let mut x = (w - total) / 2.0;
    let y = h * 0.94;
    for (i, (run, action)) in runs.iter().enumerate() {
        if let Some(action) = action {
            let rect = Rect::new(x, y - size * 0.85, widths[i], size * 1.7);
            pen.hits.push(HitRegion::new(rect, *action));
        }
        match run {
            Run::Icon(name) => {
                let icon = size * if *name == "heart" { 1.2 } else { 1.7 };
                pen.icon(name, x + widths[i] / 2.0, y, icon, TEXT_MUTED);
            }
            Run::Text(content) | Run::Key(content) => {
                let font = FontSpec::body(size);
                pen.line(content, x, y, font, TEXT_MUTED, widths[i] + 0.5);
            }
        }
        x += widths[i] + gaps[i];
    }
}

/// Cover cards from the outermost to the selected one.
fn draw_cards<'a>(
    pen: &mut Pen,
    view: &SongSelectView,
    covers: &'a Covers,
) -> Vec<SongSelectCardLayer<'a>> {
    let (w, h, s) = (pen.w, pen.h, pen.scale);
    let state = view.state;
    let visible = state.visible_indices();
    let n = visible.len();
    let picture = |at: usize| {
        let song = &view.library[visible[at]];
        song.cover.as_deref().or(song.background.as_deref())
    };
    let (big, step, _, _) = rsing_ui::carousel_metrics(w, h);
    let wraps = rsing_ui::carousel_wraps(n, w, h);
    let items = rsing_ui::carousel_items(state.carousel.scroll, state.cursor, n, wraps, w, h);

    // The nearest cards first, then the ones that will come next.
    let ahead = (1..=COVERS_AHEAD).filter_map(|i| {
        let at = state.cursor as i64 + i64::from(i * state.travel);
        if wraps {
            Some(at.rem_euclid(n as i64) as usize)
        } else {
            usize::try_from(at).ok().filter(|at| *at < n)
        }
    });
    covers.want(
        items
            .iter()
            .rev()
            .map(|item| item.index)
            .chain(ahead)
            .filter_map(picture),
    );

    let mut layers = Vec::with_capacity(items.len() * 2);
    let (mut heart_button, mut list_button) = (None, None);
    for item in items {
        let index = visible[item.index];
        let song = &view.library[index];
        let distance = item.d.abs() as f32;
        let size = (big * (1.0 - distance.min(3.0) * 0.16)).max(big * 0.4);
        let card = Rect::new(
            w / 2.0 + item.d as f32 * step - size / 2.0,
            h * 0.445 - size / 2.0,
            size,
            size,
        );
        let radius = if item.is_cursor { 20.0 } else { 16.0 } * s;
        pen.hits
            .push(HitRegion::new(card, Action::Song(item.index)).rounded(radius));

        let picture = picture(item.index).and_then(|path| covers.get(path));
        // The card without its picture stays below it while it fades in.
        if picture.is_none_or(|(_, alpha)| alpha < 1.0) {
            let mut chrome = DrawList::new();
            let mut pen = Pen {
                gpu: pen.gpu,
                text: &mut *pen.text,
                list: &mut chrome,
                hits: &mut *pen.hits,
                ..*pen
            };
            draw_record_card(&mut pen, card, radius, song, state.reasons(song).title);
            layers.push(SongSelectCardLayer {
                image: None,
                chrome,
            });
        }

        let mut chrome = DrawList::new();
        let favourite = view.settings.favourites.contains(&song.facts.key);
        if item.is_cursor {
            draw_selection(&mut chrome, card, radius, view, s);
        } else {
            chrome.rrect_stroke(card.x, card.y, size, size, radius, 1.0, BORDER);
        }
        if (item.is_cursor || favourite) && !song.facts.key.is_empty() {
            let button = draw_heart(
                &mut chrome,
                card,
                item,
                favourite,
                view.browsing.heart_scale(index),
                s,
            );
            heart_button = item.is_cursor.then_some(button);
        }
        if item.is_cursor {
            let mut pen = Pen {
                gpu: pen.gpu,
                text: &mut *pen.text,
                list: &mut chrome,
                hits: &mut *pen.hits,
                ..*pen
            };
            list_button = Some(draw_playlist_sign(&mut pen, card, &view.browsing.listed));
        }
        if song.facts.duet {
            let mut pen = Pen {
                gpu: pen.gpu,
                text: &mut *pen.text,
                list: &mut chrome,
                hits: &mut *pen.hits,
                ..*pen
            };
            draw_duet_badge(&mut pen, card, item);
        }
        if !item.is_cursor {
            let shade = 1.0 - (1.0 - distance * 0.25).clamp(0.12, 1.0);
            let shade = SCRIM.with_alpha(150.0 / 255.0 * shade);
            chrome.rrect(card.x, card.y, size, size, radius, shade);
        }
        layers.push(SongSelectCardLayer {
            image: picture.map(|(texture, alpha)| rsing_render::ImageDraw {
                texture,
                rect: [card.x, card.y, size, size],
                radius,
                alpha,
            }),
            chrome,
        });
    }
    // On top of the cover, which starts the song.
    if let Some(button) = heart_button {
        let favourite = Action::Command(Command::Favourite);
        pen.hits
            .push(HitRegion::new(button, favourite).rounded(button.h / 2.0));
    }
    if let Some(button) = list_button {
        let playlist = Action::Command(Command::Playlist);
        pen.hits
            .push(HitRegion::new(button, playlist).rounded(button.h / 2.0));
    }
    layers
}

fn draw_selection(list: &mut DrawList, card: Rect, radius: f32, view: &SongSelectView, s: f32) {
    let arrival = view
        .motion
        .and_then(|(_, m)| m.arrival_age_ms())
        .map_or(0.0, |age| (1.0 - age as f32 / 220.0).max(0.0));
    let around = |by: f32| {
        let by = by * s;
        (
            card.x - by,
            card.y - by,
            card.w + 2.0 * by,
            card.h + 2.0 * by,
            radius + by,
        )
    };
    let (x, y, w, h, r) = around(6.0);
    let glow = 0.16 + 0.25 * arrival;
    list.glow_rrect(x, y, w, h, r, ACCENT, glow);
    let (x, y, w, h, r) = around(5.0);
    list.rrect_stroke(x, y, w, h, r, 2.0 * s, ACCENT);
    let (x, y, w, h, r) = around(8.0);
    list.rrect_stroke(x, y, w, h, r, 2.0 * s, ACCENT.with_alpha(0.18));
}

/// Where a sign of this width stands on a card. The next card covers the inner
/// side of the cards to the left.
fn sign_x(card: Rect, item: rsing_ui::CarouselItem, width: f32, inset: f32) -> f32 {
    if item.is_cursor || item.d >= 0.0 {
        card.right() - width - inset
    } else {
        card.x + inset
    }
}

/// The sign of a duet in the lower corner, below the title that a card without a
/// picture shows. The selected card has room for the word, too.
fn draw_duet_badge(pen: &mut Pen, card: Rect, item: rsing_ui::CarouselItem) {
    let s = pen.scale;
    let height = (30.0 * s).min(card.h * 0.13);
    let inset = (10.0 * s).min(card.h * 0.035);
    let (icon, pad) = (height * 0.6, height * 0.2);
    let word = item.is_cursor.then(|| {
        let room = card.w - 2.0 * inset - icon - 4.0 * pad;
        let (word, font) = pen.fit(duet_sign(), FontSpec::body(16.0 * s), room, 0.65);
        let width = pen.width(&word, font);
        (word, font, width)
    });
    let word_w = word.as_ref().map_or(0.0, |(.., width)| width + 2.0 * pad);
    let width = icon + 2.0 * pad + word_w;
    let x = sign_x(card, item, width, inset);
    let y = card.bottom() - height - inset;
    // Darker than below the heart: a word needs more contrast.
    let fill = SCRIM.with_alpha(0.8);
    pen.list.rrect(x, y, width, height, height / 2.0, fill);
    let cy = y + height / 2.0;
    let color = rsing_render::ON_SCRIM;
    pen.icon("users", x + pad + icon / 2.0, cy, icon, color);
    if let Some((word, font, width)) = word {
        pen.line(&word, x + icon + 2.0 * pad, cy, font, color, width + 0.5);
    }
}

/// A heart on a dark disc, which keeps it readable on every picture.
fn draw_heart(
    list: &mut DrawList,
    card: Rect,
    item: rsing_ui::CarouselItem,
    favourite: bool,
    scale: f32,
    s: f32,
) -> Rect {
    let (disc, icon) = if item.is_cursor {
        (38.0, 24.0)
    } else {
        (30.0, 18.0)
    };
    let (disc, icon) = (disc * s, icon * s * scale);
    let rect = Rect::new(
        sign_x(card, item, disc, 10.0 * s),
        card.y + 10.0 * s,
        disc,
        disc,
    );
    list.circle(rect.x, rect.y, disc, SCRIM.with_alpha(0.62));
    let place = Rect::new(
        rect.centerx() - icon / 2.0,
        rect.centery() - icon / 2.0,
        icon,
        icon,
    );
    if favourite {
        rsing_render::draw_icon(list, "heart", place, ACCENT);
    } else {
        rsing_render::draw_icon(list, "heart_outline", place, rsing_render::ON_SCRIM);
    }
    rect
}

/// Beside the heart: a click puts the song into the playlist whose name stands
/// there. A check mark says that it is in it. Without a name the game will ask.
fn draw_playlist_sign(pen: &mut Pen, card: Rect, listed: &Listed) -> Rect {
    let s = pen.scale;
    let (height, icon, pad) = (38.0 * s, 22.0 * s, 8.0 * s);
    // The heart has the corner.
    let right = card.right() - height - 18.0 * s;
    let word = listed.name.as_deref().map(|name| {
        let room = right - card.x - 10.0 * s - icon - 3.5 * pad;
        let (name, font) = pen.fit(name, FontSpec::body(17.0 * s), room, 0.8);
        let width = pen.width(&name, font);
        (name, font, width)
    });
    let width = word
        .as_ref()
        .map_or(height, |(.., width)| icon + width + 3.5 * pad);
    let rect = Rect::new(right - width, card.y + 10.0 * s, width, height);
    // A word needs more contrast than a sign.
    let fill = SCRIM.with_alpha(if word.is_some() { 0.8 } else { 0.62 });
    pen.list
        .rrect(rect.x, rect.y, width, height, height / 2.0, fill);
    let (name, color) = if listed.there {
        ("playlist_check", ACCENT)
    } else {
        ("playlist_add", rsing_render::ON_SCRIM)
    };
    let cy = rect.centery();
    pen.icon(name, rect.x + pad + icon / 2.0, cy, icon, color);
    if let Some((word, font, width)) = word {
        let x = rect.x + icon + 2.0 * pad;
        let color = rsing_render::ON_SCRIM;
        pen.line(&word, x, cy, font, color, width + 0.5);
    }
    rect
}

/// Stands for a cover that is missing or still loading.
fn draw_record_card(
    pen: &mut Pen,
    card: Rect,
    radius: f32,
    song: &SongIndexEntry,
    found: Vec<std::ops::Range<usize>>,
) {
    let Rect { x, y, w, h } = card;
    let top = ACCENT.lerp(SURFACE, 0.15);
    pen.list.gradient(x, y, w, h, radius, top, SURFACE, false);
    for j in 0..5 {
        let inset = w * (0.10 + j as f32 * 0.055);
        let ring = ACCENT_HOT.with_alpha(0.25);
        pen.list
            .circle_stroke(x + inset, y + inset, w - inset * 2.0, w * 0.012, ring);
    }
    pen.icon("music_note", x + w * 0.5, y + h * 0.33, w * 0.26, TEXT);
    let font = FontSpec::heading(w * 0.10);
    draw_search_label(
        pen,
        &Marked::new(&song.title, found),
        x + w * 0.5,
        y + h * 0.70,
        font,
        TEXT,
        w * 0.8,
    );
}

/// The letter or value under which the selected song is found, large enough to
/// read while the covers fly past.
fn draw_heading(pen: &mut Pen, heading: &str) {
    let d = 96.0 * pen.scale;
    let (cx, cy) = (pen.w / 2.0, pen.h * 0.445);
    let (x, y) = (cx - d / 2.0, cy - d / 2.0);
    pen.list.circle(x, y, d, SURFACE.with_alpha(0.94));
    pen.list.circle_stroke(x, y, d, 3.0 * pen.scale, ACCENT);
    let mut font = FontSpec::heading(46.0 * pen.scale);
    let width = pen.width(heading, font);
    font.size *= (d * 0.78 / width.max(1.0)).min(1.0);
    let width = pen.width(heading, font);
    pen.line(heading, cx - width / 2.0, cy, font, TEXT, width + 1.0);
}

/// The cover in a round of the Challenge.
pub(super) fn challenge_cover<'a>(
    song: &SongIndexEntry,
    age_ms: f64,
    covers: &'a Covers,
    w: f32,
    h: f32,
) -> Option<rsing_render::ImageDraw<'a>> {
    let path = song.cover.as_deref()?;
    covers.want([path]);
    let (texture, alpha) = covers.get(path)?;
    let rect = rsing_ui::challenge_screen::song_cover_bounds(w, h, age_ms);
    Some(rsing_render::ImageDraw {
        texture,
        rect: [rect.x, rect.y, rect.w, rect.h],
        radius: 8.0 * rsing_ui::viewport_scale(w, h),
        alpha,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::{Settings, SongFacts};

    fn library() -> Vec<SongIndexEntry> {
        (0..40)
            .map(|i| SongIndexEntry {
                medley: None,
                title: format!("Song {i:02}"),
                // Two songs per letter.
                artist: format!("{} Band", (b'A' + i / 2) as char),
                txt_path: format!("song{i}.txt").into(),
                folder: ".".into(),
                category: ["Pop", "Rock"][usize::from(i % 2)].into(),
                metadata: Default::default(),
                lyrics: Default::default(),
                audio: None,
                video: None,
                cover: None,
                background: None,
                facts: SongFacts {
                    key: format!("key {i}"),
                    ..Default::default()
                },
            })
            .collect()
    }

    fn app_with(settings: Settings) -> App {
        let themes = Path::new("/nonexistent-rsing-test-themes");
        let themes = rsing_render::ThemeCatalog::from_dir(themes);
        let mut app = App::from_library(library(), settings, themes);
        app.game.state = AppState::SongSelect;
        app.update_song_select(16.0);
        app
    }

    fn press(app: &mut App, key: KeyCode) {
        app.key_down(key, None);
        app.hold_key(key);
        app.key_up(key);
    }

    fn write(app: &mut App, text: &str) {
        for c in text.chars() {
            app.key_down(KeyCode::KeyA, Some(c));
        }
    }

    fn selected(app: &App) -> &str {
        let index = app.song_select.selected(&app.game.library).unwrap();
        &app.game.library[index].title
    }

    fn group(app: &App) -> &str {
        app.song_select.group().map_or("", Group::code)
    }

    #[test]
    fn the_first_escape_ends_the_search_and_the_second_leaves() {
        let mut app = app_with(Settings::default());
        for _ in 0..5 {
            press(&mut app, KeyCode::ArrowRight);
        }
        let before = selected(&app).to_string();
        write(&mut app, "song 3");
        // Songs 30 to 39, and then those with a 3 somewhere else.
        assert_eq!(app.song_select.visible_indices().len(), 13);
        press(&mut app, KeyCode::Backspace);
        assert_eq!(app.song_select.filter, "song ");
        press(&mut app, KeyCode::Escape);
        assert!(app.song_select.filter.is_empty());
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(selected(&app), before);
        // Without a search, Backspace has nothing to do.
        press(&mut app, KeyCode::Backspace);
        assert_eq!(selected(&app), before);
        press(&mut app, KeyCode::Escape);
        assert_eq!(app.game.state, AppState::PlayerSelect);
    }

    #[test]
    fn only_backspace_in_a_text_repeats() {
        let mut app = app_with(Settings::default());
        for (state, repeats) in [
            (AppState::SongSelect, true),
            (AppState::Stats, true),
            (AppState::Profiles, true),
            // Backspace leaves this screen, which must not happen twice.
            (AppState::Settings, false),
        ] {
            app.game.state = state;
            assert_eq!(app.repeats(KeyCode::Backspace), repeats, "{state:?}");
            assert!(!app.repeats(KeyCode::Enter) && !app.repeats(KeyCode::ArrowRight));
        }
    }

    #[test]
    fn a_held_arrow_moves_on_until_it_is_released() {
        let mut app = app_with(Settings::default());
        let seconds = |app: &mut App, seconds: f64| {
            for _ in 0..(seconds * 100.0) as usize {
                app.update_song_select(10.0);
            }
            app.song_select.cursor
        };
        app.key_down(KeyCode::ArrowRight, None);
        app.hold_key(KeyCode::ArrowRight);
        assert_eq!(app.song_select.cursor, 1);
        assert_eq!(seconds(&mut app, 0.25), 1);
        assert!(!app.browsing.held.flying());
        let cursor = seconds(&mut app, 0.75);
        assert!((7..=9).contains(&cursor), "{cursor}");
        assert!(app.browsing.held.flying());
        app.key_up(KeyCode::ArrowRight);
        assert!(!app.browsing.held.flying());
        assert_eq!(seconds(&mut app, 1.0), cursor);

        // A click has no release and moves by one song.
        app.mouse_action(Action::Command(Command::Next));
        assert_eq!(seconds(&mut app, 1.0), cursor + 1);
        // Another key takes over, also when the release got lost.
        app.key_down(KeyCode::ArrowLeft, None);
        app.hold_key(KeyCode::ArrowLeft);
        press(&mut app, KeyCode::ArrowDown);
        let cursor = app.song_select.cursor;
        assert_eq!(seconds(&mut app, 1.0), cursor);
    }

    #[test]
    fn shift_and_the_arrows_go_from_letter_to_letter() {
        let mut app = app_with(Settings::default());
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, KeyCode::ArrowRight);
        app.hold_key(KeyCode::ArrowRight);
        assert!(!app.browsing.held.flying());
        assert_eq!(selected(&app), "Song 02");
        assert!(app.browsing.held.heading_alpha() > 0.0);
        assert_eq!(app.song_select.heading(&app.game.library), "B");
        press(&mut app, KeyCode::End);
        assert_eq!(selected(&app), "Song 39");
        press(&mut app, KeyCode::ArrowLeft);
        assert_eq!(selected(&app), "Song 38");
        press(&mut app, KeyCode::Home);
        assert_eq!(selected(&app), "Song 00");
    }

    #[test]
    fn up_and_down_lead_through_the_groups_like_the_other_arrows_through_the_songs() {
        let mut app = app_with(Settings::default());
        for (i, song) in app.game.library.iter_mut().enumerate() {
            let letter = (b'A' + (i / 4) as u8) as char;
            song.artist = format!("{letter}{}", i % 4);
        }
        app.settings.group_by = GroupBy::Artist;
        app.browsing.open_again();
        app.update_song_select(16.0);
        let songs = &app.game.library;
        assert!(app.song_select.show_group(songs, "/artist/a0"));
        press(&mut app, KeyCode::ArrowDown);
        assert_eq!(group(&app), "/artist/a1");
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, KeyCode::ArrowDown);
        assert_eq!(group(&app), "/artist/b0");
        assert_eq!(app.song_select.category_heading(), "B");
        assert!(app.browsing.held.heading_alpha() > 0.0);
        press(&mut app, KeyCode::ArrowUp);
        assert_eq!(group(&app), "/artist/a0");

        app.modifiers = ModifiersState::empty();
        app.key_down(KeyCode::ArrowDown, None);
        app.hold_key(KeyCode::ArrowDown);
        // The release of a key that was pressed before means nothing.
        app.key_up(KeyCode::ArrowRight);
        for _ in 0..1000 {
            app.update_song_select(10.0);
        }
        assert_eq!(group(&app), "/artist/j3", "the last one");
        app.key_up(KeyCode::ArrowDown);
        assert!(!app.browsing.held.flying());
    }

    #[test]
    fn favourites_are_kept_by_chart_and_get_their_own_group() {
        let mut app = app_with(Settings::default());
        press(&mut app, KeyCode::ArrowRight);
        press(&mut app, KeyCode::F3);
        assert_eq!(app.settings.favourites, ["key 1".to_string()].into());
        assert!(app.browsing.heart.is_some());
        app.mouse_action(Action::Command(Command::Favourite));
        assert!(app.settings.favourites.is_empty());
        press(&mut app, KeyCode::F3);

        // The new group appears at once, but the list stays where it was.
        assert_eq!(app.song_select.groups().next(), Some(&Group::Favourites));
        assert_eq!((group(&app), selected(&app)), ("/all", "Song 01"));
        app.mouse_action(Action::Category(0));
        assert_eq!(app.song_select.visible_indices(), [1]);
    }

    #[test]
    fn group_order_and_song_survive_a_restart() {
        let mut app = app_with(Settings::default());
        press(&mut app, KeyCode::ArrowDown); // the folder "Pop"
        press(&mut app, KeyCode::F6);
        for _ in 0..3 {
            press(&mut app, KeyCode::ArrowRight);
        }
        assert_eq!((group(&app), selected(&app)), ("Pop", "Song 06"));
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.game.state, AppState::Countdown);

        let app = app_with(app.settings.clone());
        assert_eq!((group(&app), selected(&app)), ("Pop", "Song 06"));
        assert_eq!(app.song_select.sort, SongSort::Title);

        // Songs come and go; a lost one leaves the group in place.
        let mut settings = app.settings.clone();
        settings.last_song = "gone".into();
        let app = app_with(settings);
        assert_eq!((group(&app), selected(&app)), ("Pop", "Song 00"));
    }

    #[test]
    fn a_medley_does_not_move_the_remembered_place() {
        let mut app = app_with(Settings::default());
        app.medley.enabled = true;
        app.song_select = SongSelectState::for_medley(&app.game.library);
        app.remember_song();
        assert_eq!(app.settings, Settings::default());
    }

    #[test]
    fn the_order_key_is_free_once_recording_is_off() {
        let mut app = app_with(Settings::default());
        app.statistics.suspended = true;
        press(&mut app, KeyCode::F6);
        assert_eq!(app.settings.song_sort, SongSort::Title);
        app.mouse_action(Action::Command(Command::Sort));
        assert_eq!(app.settings.song_sort, SongSort::Year);
        // The button sorts even while the key belongs to a failed save.
        app.statistics.suspended = false;
        let mut worker = rsing_library::stats::worker::Worker::open(None);
        worker.error = Some("disk full".into());
        app.statistics.worker = Some(worker);
        app.mouse_action(Action::Command(Command::Sort));
        assert_eq!(app.settings.song_sort, SongSort::Year.next());
        assert!(!app.statistics.suspended);
        press(&mut app, KeyCode::F6);
        assert!(app.statistics.suspended);
        assert_eq!(app.settings.song_sort, SongSort::Year.next());
    }

    #[test]
    fn songs_may_arrive_while_the_screen_is_open() {
        let mut app = app_with(Settings {
            last_category: "Rock".into(),
            last_song: "key 7".into(),
            ..Default::default()
        });
        let songs = std::mem::take(&mut app.game.library);
        app.song_select = SongSelectState::new(&[]);
        let (sender, receiver) = mpsc::channel();
        app.library_reading = Some(receiver);
        app.browsing = Browsing::default();
        app.poll_library();
        app.update_song_select(16.0);
        for key in [
            KeyCode::ArrowRight,
            KeyCode::ArrowDown,
            KeyCode::PageDown,
            KeyCode::End,
            KeyCode::Tab,
            KeyCode::F3,
            KeyCode::F6,
            KeyCode::Enter,
        ] {
            press(&mut app, key);
            assert_eq!(app.game.state, AppState::SongSelect, "{key:?}");
        }
        write(&mut app, "song");
        assert!(app.library_reading.is_some());

        let library = rsing_library::Library {
            songs,
            ..Default::default()
        };
        sender.send(library.into()).unwrap();
        app.poll_library();
        app.update_song_select(16.0);
        assert!(app.library_reading.is_none());
        assert_eq!(app.song_select.filter, "song", "typed in the meantime");
        press(&mut app, KeyCode::Escape);
        assert_eq!((group(&app), selected(&app)), ("Rock", "Song 07"));
        assert!(app.settings.favourites.is_empty());
    }

    #[test]
    fn another_library_waits_until_nobody_sings_from_the_old_one() {
        let mut app = app_with(Settings::default());
        app.medley.queue = vec![3, 4];
        arrive(&mut app);
        for state in [
            AppState::Countdown,
            AppState::Gameplay,
            AppState::ConfirmExit,
            AppState::Results,
        ] {
            app.game.state = state;
            app.poll_library();
            assert_eq!(app.game.library.len(), 40, "{state:?}");
        }
        app.game.state = AppState::Settings;
        app.poll_library();
        assert_eq!(app.game.library.len(), 2);
        assert!(app.medley.queue.is_empty());
        app.game.state = AppState::SongSelect;
        app.update_song_select(16.0);
        assert_eq!(selected(&app), "Song 38");
    }

    /// Another library with the last two songs has just been read.
    fn arrive(app: &mut App) {
        let (sender, receiver) = mpsc::channel();
        app.library_reading = Some(receiver);
        let library = rsing_library::Library {
            songs: library().split_off(38),
            ..Default::default()
        };
        sender.send(library.into()).unwrap();
    }

    #[test]
    fn another_library_arrives_on_every_page_that_holds_no_song() {
        use rsing_ui::menu::Entry;
        type Open = fn(&mut App);
        let pages: [(&str, Open); 12] = [
            ("menu", |app| app.game.state = AppState::MainMenu),
            ("sing", |app| app.game.state = AppState::SingMenu),
            ("party", |app| app.game.state = AppState::PartyMenu),
            ("normal", |app| app.open_entry(Entry::Normal)),
            ("medley", |app| app.open_entry(Entry::Medley)),
            ("challenge", |app| app.open_entry(Entry::Challenge)),
            ("teams", |app| app.open_entry(Entry::Teams)),
            ("options", |app| app.open_contest_options(true)),
            ("modes", |app| app.open_mode_list(false)),
            ("open mic", |app| app.open_entry(Entry::OpenMic)),
            ("profiles", |app| app.open_profiles()),
            ("statistics", |app| app.open_entry(Entry::Statistics)),
        ];
        for (page, open) in pages {
            let mut app = app_with(Settings::default());
            open(&mut app);
            let state = app.game.state;
            arrive(&mut app);
            app.poll_library();
            assert_eq!(app.game.library.len(), 2, "{page}");
            assert_eq!(app.game.state, state, "{page}");
            assert!(app.library_reading.is_none());
        }
    }

    #[test]
    fn a_running_contest_keeps_its_songs_whichever_page_is_open() {
        use rsing_ui::menu::Entry;
        for entry in [Entry::Challenge, Entry::Teams] {
            let mut app = app_with(Settings::default());
            app.open_entry(entry);
            app.challenge_setup.players.focus = app.challenge_setup.players.start_focus();
            app.key_down(KeyCode::Enter, None);
            assert!(app.in_contest(), "{entry:?}");
            app.draw_contest_song(None);
            let round = app.game.state;
            arrive(&mut app);
            let pages: [fn(&mut App); 4] = [
                |_| (),
                App::open_profiles,
                |app| app.game.state = AppState::Settings,
                App::open_stats,
            ];
            for (at, open) in pages.iter().enumerate() {
                open(&mut app);
                app.poll_library();
                assert!(app.in_contest(), "{entry:?} {at}");
                assert_eq!(app.game.library.len(), 40, "{entry:?} {at}");
            }
            // Nothing has to be read again when the contest is over.
            app.game.state = round;
            app.leave_contest();
            app.poll_library();
            assert_eq!(app.game.library.len(), 2, "{entry:?}");
        }
    }

    #[test]
    fn other_song_folders_are_read_as_soon_as_the_settings_name_them() {
        let root = std::env::temp_dir().join(format!("rsing-folders-{}", std::process::id()));
        let chart = "#TITLE:A\n#ARTIST:B\n#BPM:120\n#MP3:a.mp3\n: 0 4 0 La\nE\n";
        for (name, title) in [("one", "One"), ("two", "Two")] {
            let folder = root.join(name).join("Song");
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("a.mp3"), b"").unwrap();
            let chart = chart.replace("#TITLE:A", &format!("#TITLE:{title}"));
            std::fs::write(folder.join("a.txt"), chart).unwrap();
        }
        let mut app = app_with(Settings::default());
        app.game.state = AppState::Settings;
        app.library_root = root.join("one");
        let read = |app: &mut App| {
            let since = std::time::Instant::now();
            while app.library_reading.is_some() && since.elapsed().as_secs() < 10 {
                app.poll_library();
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            let songs = app.game.library.iter();
            songs.map(|song| song.title.clone()).collect::<Vec<_>>()
        };
        app.read_library_again();
        assert_eq!(read(&mut app), ["One"]);
        app.poll_library();
        assert!(app.library_reading.is_none(), "nothing has changed");
        let second = root.join("two").display().to_string();
        app.settings.song_folders.push(second);
        app.poll_library();
        assert_eq!(read(&mut app), ["One", "Two"]);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_chart_that_another_program_has_changed_keeps_what_belongs_to_it() {
        use rsing_library::stats::{worker::Worker, Finish, Person, Score, Start, Store};
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path().join("songs");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("a.mp3"), b"").unwrap();
        let chart = |note: i32| {
            let text = format!("#TITLE:A\n#ARTIST:B\n#BPM:120\n#MP3:a.mp3\n: 0 4 {note} La\nE\n");
            std::fs::write(root.join("a.txt"), text).unwrap();
        };
        let read = |app: &mut App| {
            app.read_library_again();
            while app.library_reading.is_some() {
                app.poll_library();
            }
            // The list of the files is written when the results have moved.
            let started = std::time::Instant::now();
            while app.chart_files.unsaved || !folder.path().join("files.json").exists() {
                app.poll_statistics();
                app.poll_library();
                assert!(started.elapsed().as_secs() < 10);
                std::thread::yield_now();
            }
            app.game.library[0].facts.key.clone()
        };
        chart(0);
        let song = rsing_format::read_song(root.join("a.txt")).unwrap();
        let statistics = folder.path().join("statistics.sqlite3");
        let mut store = Store::open(&statistics).unwrap();
        let start = Start {
            id: "round".into(),
            song,
            category: String::new(),
            players: vec![Person::guest("Ada".into())],
            difficulties: vec!["easy".into()],
            parts: vec![0],
            mode: "sing".into(),
            started: 1,
        };
        store.start(&start).unwrap();
        let finish = Finish {
            id: "round".into(),
            ended: 2,
            status: "completed".into(),
            difficulties: vec!["easy".into()],
            changed: false,
            scores: vec![Score {
                counted: true,
                score: 5000,
                hit: 1,
                scored: 1,
                streak: 1,
            }],
            contest: None,
        };
        store.finish(&finish).unwrap();
        drop(store);

        let mut app = app_with(Settings::default());
        app.game.state = AppState::MainMenu;
        app.library_root = root.clone();
        app.chart_files.path = Some(folder.path().join("files.json"));
        app.statistics.worker = Some(Worker::open(Some(statistics.clone())));
        let old = read(&mut app);
        app.settings.favourites.insert(old.clone());
        chart(7);
        let new = read(&mut app);
        assert_ne!(old, new);
        assert!(app.settings.favourites.contains(&new));
        assert!(!app.settings.favourites.contains(&old));
        app.statistics.worker = None;
        let store = Store::open(&statistics).unwrap();
        let holder = store.record_holder(&new, 0, "easy").unwrap();
        assert_eq!(holder, Some((5000, "Ada".to_string())));
    }

    #[test]
    fn the_list_goes_on_by_itself_until_somebody_presses_a_key() {
        let mut app = app_with(Settings {
            shuffle: rsing_library::ShuffleTime::Seconds(15),
            ..Default::default()
        });
        // Nothing can be heard here, so every song is left after 8 seconds.
        let wait = |app: &mut App, seconds: usize| {
            for _ in 0..seconds * 10 {
                app.update_song_select(100.0);
            }
        };
        let first = selected(&app).to_string();
        wait(&mut app, 7);
        assert_eq!(selected(&app), first);
        press(&mut app, KeyCode::Home);
        wait(&mut app, 7);
        assert_eq!(selected(&app), first, "the key began the time anew");
        wait(&mut app, 2);
        assert_ne!(selected(&app), first);
        // A list over the screen stops the time.
        let now = selected(&app).to_string();
        press(&mut app, KeyCode::F8);
        wait(&mut app, 20);
        assert_eq!(selected(&app), now);
        // So does the help.
        press(&mut app, KeyCode::F8);
        app.open_pages();
        assert!(app.help.is_some() && !app.panel_open());
        wait(&mut app, 20);
        assert_eq!(selected(&app), now);
    }

    #[test]
    fn shift_and_tab_draw_from_all_groups() {
        let mut app = app_with(Settings::default());
        while group(&app) != "Rock" {
            press(&mut app, KeyCode::ArrowDown);
        }
        app.modifiers = ModifiersState::SHIFT;
        let mut others = 0;
        for _ in 0..20 {
            press(&mut app, KeyCode::Tab);
            others += usize::from(group(&app) != "Rock");
        }
        assert!(others > 0);
    }

    #[test]
    fn the_library_is_read_on_its_own_thread() {
        let root = std::env::temp_dir().join(format!("rsing-read-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Song")).unwrap();
        let chart = "#TITLE:A\n#ARTIST:B\n#BPM:120\n#MP3:a.mp3\n: 0 4 0 La\nE\n";
        std::fs::write(root.join("Song/a.txt"), chart).unwrap();
        std::fs::write(root.join("Song/a.mp3"), b"").unwrap();
        let library = read_library(vec![root.clone()], false, None)
            .recv()
            .unwrap();
        assert_eq!(library.library.songs.len(), 1);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn every_text_of_the_screen_is_translated() {
        let source = include_str!("song_select.rs");
        let source = &source[..source.find("mod tests").unwrap()];
        let strings = source.split("tr(\"").skip(1).chain(
            source
                .split("message(")
                .skip(1)
                .map(|s| s.trim_start().trim_start_matches('"')),
        );
        for key in strings.map(|rest| rest.split('"').next().unwrap()) {
            let hindi = rsing_ui::i18n::translate(rsing_library::Language::Hindi, key);
            assert_ne!(hindi, key, "no translation");
        }
    }

    #[test]
    fn facts_name_what_the_chart_tells() {
        let mut song = library().remove(0);
        assert_eq!(facts_line(&song, 9, &[]).text, "");
        song.metadata.year = Some(1984);
        song.metadata.language = ["English", "French", "German"].map(String::from).into();
        song.metadata.genre = ["Pop", "Rock"].map(String::from).into();
        song.facts.length_ms = 222_000.0;
        assert_eq!(
            facts_line(&song, 9, &[]).text,
            "1984  ·  English / French  ·  Pop / Rock  ·  3:42"
        );
        song.metadata.year = None;
        song.metadata.genre.clear();
        assert_eq!(facts_line(&song, 9, &[]).text, "English / French  ·  3:42");
        song.facts.duet = true;
        let expected = format!("{}  ·  English / French  ·  3:42", duet_sign());
        assert_eq!(facts_line(&song, 9, &[]).text, expected);
    }

    /// The groups name every genre of a song, so the line about it does, too. A very long list
    /// must not push the length of the song out of the line.
    #[test]
    fn the_facts_name_as_many_genres_as_fit() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut song = library().remove(0);
        song.facts.length_ms = 222_000.0;
        let mut line = |genres: Vec<String>, version: Option<&str>| {
            song.metadata.genre = genres;
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut pen = Pen::new(&gpu, &mut text, &mut list, &mut hits, 1280.0, 720.0);
            let (font, room) = (FontSpec::body(20.0 * pen.scale), 1280.0 * 0.56);
            let line = fitting_facts(&mut pen, &song, version, &[], font, room).text;
            let whole = pen.fit(&line, font, room, SMALLEST_LABEL).0 == line;
            (line, whole)
        };
        let named = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
        let three = named(&["Pop", "Rock", "Musical"]);
        let expected = "Pop / Rock / Musical  ·  3:42".to_owned();
        assert_eq!(line(three, None), (expected, true));

        let many = (0..40).map(|i| format!("Genre {i}")).collect();
        let (long, whole) = line(many, Some("Live"));
        assert!(whole, "{long}");
        assert!(long.starts_with("Genre 0 / Genre 1 / Genre 2"), "{long}");
        assert!(long.ends_with(" …  ·  3:42  ·  Live"), "{long}");

        // A single one is never left out: it shrinks and is cut off as before.
        let (single, _) = line(vec!["Folk ".repeat(60)], None);
        assert!(single.contains("Folk") && !single.contains('…'));
    }

    /// Side cards show the icon alone, and the sign keeps clear of the heart, of
    /// the title on a card without a picture and of the edges.
    #[test]
    fn the_sign_of_a_duet_stands_in_the_free_corner_of_its_card() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        for (w, h) in [(1280.0, 720.0), (640.0, 360.0), (800.0, 1000.0)] {
            let scale = rsing_ui::viewport_scale(w, h);
            let (big, ..) = rsing_ui::carousel_metrics(w, h);
            for (d, size) in [(0.0, big), (1.0, big * 0.84), (-3.0, big * 0.52)] {
                let card = Rect::new(100.0, 100.0, size, size);
                let item = rsing_ui::CarouselItem {
                    index: 0,
                    d,
                    is_cursor: d == 0.0,
                };
                let (mut list, mut hits) = (DrawList::new(), Vec::new());
                let mut pen = Pen {
                    gpu: &gpu,
                    text: &mut text,
                    list: &mut list,
                    hits: &mut hits,
                    w,
                    h,
                    scale,
                };
                draw_duet_badge(&mut pen, card, item);
                assert!(hits.is_empty(), "a click still means the song");
                let letters = duet_sign().chars().count();
                // The icon has five shapes.
                let expected = 6 + if d == 0.0 { letters } else { 0 };
                assert_eq!(list.items.len(), expected);
                let [x, y, sign_w, sign_h] = list.items[0].pos_size;
                let sign = Rect::new(x, y, sign_w, sign_h);
                assert!(sign.x >= card.x && sign.right() <= card.right());
                assert!(sign.bottom() <= card.bottom());
                // The title of a card without a picture ends above it.
                assert!(sign.y >= card.y + size * 0.825, "{w}x{h} at {d}");
                assert_eq!(sign.centerx() < card.centerx(), d < 0.0);
                for item in &list.items[1..] {
                    let [x, y, w, h] = item.pos_size;
                    assert!(x >= sign.x && x + w <= sign.right());
                    assert!(y >= sign.y && y + h <= sign.bottom());
                }
            }
        }
    }

    #[test]
    fn only_duets_have_the_sign() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut fixture = song_scenes::Fixture::new(&gpu, 7);
        let mut state = SongSelectState::new(&fixture.library);
        fixture.refresh(&mut state);
        let selected = state.selected(&fixture.library).unwrap();
        let mut signs = |fixture: &song_scenes::Fixture| {
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut pen = Pen {
                gpu: &gpu,
                text: &mut text,
                list: &mut list,
                hits: &mut hits,
                w: 1280.0,
                h: 720.0,
                scale: 1.0,
            };
            let browsing = Browsing::default();
            let view = fixture.view(&state, &browsing);
            let layers = draw_cards(&mut pen, &view, &fixture.covers);
            let cards = layers.iter().map(|layer| layer.chrome.items.len());
            cards.sum::<usize>()
        };
        let solo = signs(&fixture);
        fixture.library[selected].facts.duet = true;
        assert_eq!(signs(&fixture), solo + 6 + duet_sign().chars().count());
    }

    /// Whoever clicks it again and again must not hit the order of the songs.
    #[test]
    fn the_grouping_stays_in_its_place_beside_a_single_song() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut fixture = song_scenes::Fixture::new(&gpu, 7);
        fixture.library[3].metadata.edition = vec!["Alone".into()];
        let mut state = SongSelectState::new(&fixture.library);
        fixture.refresh(&mut state);
        state.set_grouping(GroupBy::Edition, &fixture.library);
        let mut places = |state: &SongSelectState| {
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut pen = Pen {
                gpu: &gpu,
                text: &mut text,
                list: &mut list,
                hits: &mut hits,
                w: 1280.0,
                h: 720.0,
                scale: 1.0,
            };
            draw_groups(&mut pen, state);
            [Command::GroupBy, Command::Sort].map(|command| {
                let hit = hits.iter().find(|h| h.action == Action::Command(command));
                hit.map(|hit| hit.rect.x)
            })
        };
        assert!(state.show_group(&fixture.library, "/edition/"));
        let many = places(&state);
        assert!(many.iter().all(Option::is_some));
        assert!(state.show_group(&fixture.library, "/edition/alone"));
        assert_eq!(state.visible_indices().len(), 1);
        assert_eq!(places(&state), [many[0], None]);
    }

    #[test]
    fn own_best_is_shown_only_beside_a_record_of_somebody_else() {
        let result = |name: &str, score| {
            Some(BestResult {
                name: name.into(),
                score,
                part: 0,
            })
        };
        let mut past = SongPast::default();
        assert_eq!(scores_to_beat(None, 0), [None, None]);
        assert_eq!(scores_to_beat(Some(&past), 0), [None, None]);
        past.best[0][1] = result("Kim", 8000);
        past.own[0][1] = result("Alex", 7000);
        let shown = scores_to_beat(Some(&past), 1).map(|r| r.unwrap().score);
        assert_eq!(shown, [8000, 7000]);
        // Other difficulties have their own records.
        assert_eq!(scores_to_beat(Some(&past), 0), [None, None]);
        past.best[0][1] = past.own[0][1].clone();
        assert_eq!(scores_to_beat(Some(&past), 1)[1], None);
    }

    #[test]
    fn a_duet_shows_the_record_of_each_part() {
        let result = |name: &str, part| {
            Some(BestResult {
                name: name.into(),
                score: 1000 * i64::from(part),
                part,
            })
        };
        let mut past = SongPast::default();
        let names = |past: Option<&SongPast>, level| {
            part_records(past, level).map(|best| best.map(|best| best.name.clone()))
        };
        assert_eq!(names(None, 0), [None, None]);
        past.best[2][1] = result("Kim", 2);
        assert_eq!(names(Some(&past), 1), [None, Some("Kim".into())]);
        past.best[1][1] = result("Alex", 1);
        assert_eq!(
            names(Some(&past), 1),
            ["Alex", "Kim"].map(|name| Some(name.into()))
        );
        // Other difficulties have their own records.
        assert_eq!(names(Some(&past), 0), [None, None]);
    }

    #[test]
    fn the_records_of_a_duet_are_drawn_with_the_name_of_their_part() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut fixture = song_scenes::Fixture::new(&gpu, 7);
        // Who holds a record in part 1 and part 2.
        let mut drawn = |parts: [&str; 2], holders: [Option<&str>; 2]| {
            let records = holders.map(|name| Some((name?, 8_450)));
            song_scenes::make_duet(&mut fixture, parts.map(Some), records);
            let mut lists = [DrawList::new(), DrawList::new()];
            let [list, overlay] = &mut lists;
            let (w, h) = (1280.0, 720.0);
            song_scenes::draw(
                "songs",
                &mut fixture,
                &gpu,
                &mut text,
                list,
                overlay,
                w,
                h,
                &mut Vec::new(),
            );
            let [list, _] = lists;
            list.items
        };
        let parts = ["Lead", "Echo"];
        let none = drawn(parts, [None; 2]).len();
        let both = drawn(parts, [Some("Kim"); 2]).len();
        for part in 0..2 {
            let mut holders = [None; 2];
            holders[part] = Some("Kim");
            let one = drawn(parts, holders);
            assert!(none < one.len() && one.len() < both, "part {}", part + 1);
            // A record without one of the other part stands under its own name.
            for renamed in 0..2 {
                let mut parts = parts;
                parts[renamed] = "Solo";
                let changed = format!("{:?}", drawn(parts, holders)) != format!("{one:?}");
                assert_eq!(changed, renamed == part, "{parts:?}, {holders:?}");
            }
        }
    }

    #[test]
    fn every_control_can_be_clicked_in_every_language() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let fixture = song_scenes::Fixture::new(&gpu, 60);
        let mut state = SongSelectState::new(&fixture.library);
        fixture.refresh(&mut state);
        let mut text = TextRenderer::new();
        let (w, h) = (1280.0, 720.0);
        for language in rsing_library::Language::ALL {
            rsing_ui::i18n::set_language(language);
            text.atlas = rsing_render::text::GlyphAtlas::new();
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut browsing = Browsing::default();
            browsing.listed.name = Some("W".repeat(rsing_library::playlists::NAME_MAX));
            draw_song_select(
                &fixture.view(&state, &browsing),
                &fixture.covers,
                &gpu,
                &mut text,
                &mut list,
                w,
                h,
                &mut hits,
            );
            for command in [
                Command::Favourite,
                Command::Playlist,
                Command::Sort,
                Command::NextCategory,
                Command::Random,
                Command::Confirm,
                Command::Back,
            ] {
                let action = Action::Command(command);
                assert!(hits.iter().any(|hit| hit.action == action), "{command:?}");
            }
            for hit in &hits {
                let Rect { x, y, .. } = hit.rect;
                if !matches!(hit.action, Action::Song(_)) {
                    let inside = x >= 0.0 && y >= 0.0 && hit.rect.right() <= w;
                    assert!(inside && hit.rect.bottom() <= h, "{language:?}: {hit:?}");
                    let center = [hit.rect.centerx(), hit.rect.centery()];
                    let at = rsing_ui::pointer::hit_index(&hits, center).unwrap();
                    assert_eq!(hits[at].action, hit.action, "{language:?}");
                }
            }
        }
        rsing_ui::i18n::set_language(rsing_library::Language::English);
    }

    #[test]
    fn results_beside_a_song_open_its_ranking_and_never_touch_the_bars() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut fixture = song_scenes::Fixture::new(&gpu, 7);
        let mut state = SongSelectState::new(&fixture.library);
        fixture.refresh(&mut state);
        let mut text = TextRenderer::new();
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let leaders: Vec<BestResult> = (0..9).map(|_| BestResult::default()).collect();
        let browsing = Browsing {
            rested_ms: 10_000.0,
            ..Default::default()
        };
        for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (2560.0, 1080.0)] {
            // The rows that are drawn: the record with its stars and the own best.
            for (list, rows) in [
                (BestList::Off, 0.0),
                (BestList::Record, 3.0),
                (BestList::Top3, 3.0),
                (BestList::Top5, 5.0),
            ] {
                fixture.settings.best_list = list;
                let mut view = fixture.view(&state, &browsing);
                view.leaders = &leaders;
                let (mut drawn, mut hits) = (DrawList::new(), Vec::new());
                let mut pen = Pen::new(&gpu, &mut text, &mut drawn, &mut hits, w, h);
                draw_facts(&mut pen, &view, &fixture.library[0]);
                let area = hits.iter().find(|hit| hit.action == Action::Ranking);
                assert_eq!(area.is_some(), rows > 0.0, "{list:?}");
                let bars = equalizer_place(&view, w, h);
                assert!(bars.x >= 0.0 && bars.bottom() < h * 0.92);
                // The line about the song takes this part of the width.
                assert!(bars.right() <= w * 0.22 || bars.x >= w * 0.78);
                let Some(Rect { x, y, h: high, .. }) = area.map(|hit| hit.rect) else {
                    continue;
                };
                let s = rsing_ui::viewport_scale(w, h);
                assert!(high >= (rows - 0.5) * 24.0 * s, "{list:?}: {high}");
                // The number of the song stands at 0.84.
                assert!(y + high <= h * 0.83 && x + 1.0 > w * 0.75);
                let beside = bars.right() <= x;
                assert!(beside || y + high <= bars.y + 6.0 * s, "{list:?} {w}x{h}");
            }
        }
    }

    /// The more it has to shrink, the harder it is to read.
    #[test]
    fn the_line_of_keys_has_room_for_all_of_them_in_every_language() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let fixture = song_scenes::Fixture::new(&gpu, 7);
        let list = SongSelectState::new(&fixture.library);
        let mut searching = SongSelectState::new(&fixture.library);
        searching.set_filter("a".into(), &fixture.library);
        let mut text = TextRenderer::new();
        let browsing = Browsing::default();
        for language in rsing_library::Language::ALL {
            rsing_ui::i18n::set_language(language);
            text.atlas = rsing_render::text::GlyphAtlas::new();
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            for (w, h) in [(1280.0, 720.0), (640.0, 360.0)] {
                // What ends the search is longer than what leads back.
                for (state, least) in [(&list, 1.0), (&searching, 0.9)] {
                    let (mut list, mut hits) = (DrawList::new(), Vec::new());
                    let mut pen = Pen {
                        gpu: &gpu,
                        text: &mut text,
                        list: &mut list,
                        hits: &mut hits,
                        w,
                        h,
                        scale: rsing_ui::viewport_scale(w, h),
                    };
                    draw_keys(&mut pen, &fixture.view(state, &browsing));
                    for command in [Command::PreviousCategory, Command::NextCategory] {
                        assert_eq!(
                            hits.iter()
                                .any(|hit| hit.action == Action::Command(command)),
                            state.can_change_group(),
                            "{language:?} {command:?}"
                        );
                    }
                    let edit = hits.iter().find(|hit| hit.action == OPEN_EDITOR).unwrap();
                    let size = edit.rect.h / (1.7 * ui_height(w, h, KEY_SIZE));
                    assert!(size > least - 0.001, "{language:?} {w}x{h}: {size}");
                }
            }
        }
        rsing_ui::i18n::set_language(rsing_library::Language::English);
    }

    #[test]
    fn only_the_list_of_single_songs_names_the_key_of_the_editor() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut fixture = song_scenes::Fixture::new(&gpu, 7);
        for song in &mut fixture.library {
            song.audio = Some("a.mp3".into());
        }
        let mut text = TextRenderer::new();
        let mut keys = |state: &SongSelectState, keys: Option<&str>| {
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut pen = Pen {
                gpu: &gpu,
                text: &mut text,
                list: &mut list,
                hits: &mut hits,
                w: 1280.0,
                h: 720.0,
                scale: 1.0,
            };
            let browsing = Browsing::default();
            let mut view = fixture.view(state, &browsing);
            view.edit_hint = keys.map(str::to_string);
            draw_keys(&mut pen, &view);
            let edit = hits.iter().find(|hit| hit.action == OPEN_EDITOR);
            edit.map(|hit| hit.rect.w)
        };
        let list = SongSelectState::new(&fixture.library);
        let usual = keys(&list, Some("Ctrl+E edit")).unwrap();
        assert!(keys(&list, Some("Ctrl+Shift+F2 edit")).unwrap() > usual);
        assert_eq!(keys(&list, None), None, "no key opens it");
        let medley = SongSelectState::for_medley(&fixture.library);
        assert_eq!(keys(&medley, Some("Ctrl+E edit")), None);
        let challenge = SongSelectState::for_challenge(&fixture.library);
        assert_eq!(keys(&challenge, Some("Ctrl+E edit")), None);
        pad::set_look(Some(pad::Look {
            style: rsing_render::PadStyle::Xbox,
            swapped: false,
        }));
        let with_pad = [
            keys(&list, None),
            keys(&medley, None),
            keys(&challenge, None),
        ];
        pad::set_look(None);
        assert!(with_pad[0].is_some());
        assert_eq!(with_pad[1..], [None, None]);
    }

    #[test]
    fn the_button_that_starts_a_medley_is_not_called_the_menu() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let fixture = song_scenes::Fixture::new(&gpu, 7);
        let mut text = TextRenderer::new();
        let mut menu = |state: &SongSelectState| {
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            let mut pen = Pen {
                gpu: &gpu,
                text: &mut text,
                list: &mut list,
                hits: &mut hits,
                w: 1280.0,
                h: 720.0,
                scale: 1.0,
            };
            draw_keys(&mut pen, &fixture.view(state, &Browsing::default()));
            let menu = Action::Command(Command::SongMenu);
            hits.iter().any(|hit| hit.action == menu)
        };
        let list = SongSelectState::new(&fixture.library);
        let medley = SongSelectState::for_medley(&fixture.library);
        assert!(menu(&list) && menu(&medley));
        pad::set_look(Some(pad::Look {
            style: rsing_render::PadStyle::Xbox,
            swapped: false,
        }));
        let shown = [menu(&list), menu(&medley)];
        pad::set_look(None);
        assert_eq!(shown, [true, false]);
    }

    #[test]
    fn facts_wait_for_the_selection_to_rest() {
        let mut browsing = Browsing::default();
        browsing.rest(Some(3), 16.0);
        browsing.rest(Some(3), FACTS_REST_MS);
        assert_eq!(browsing.facts_alpha(), 0.0);
        browsing.rest(Some(3), FACTS_FADE_MS / 2.0);
        assert!((0.1..1.0).contains(&browsing.facts_alpha()));
        browsing.rest(Some(3), FACTS_FADE_MS);
        assert_eq!(browsing.facts_alpha(), 1.0);
        browsing.rest(Some(4), 16.0);
        assert_eq!(browsing.facts_alpha(), 0.0);
    }
    /// `cargo test --release -p rsing-bin measure_song_select -- --ignored --nocapture`
    #[test]
    #[ignore = "manual measurement"]
    fn measure_song_select_with_a_large_library() {
        let gpu = rsing_render::create_gpu().expect("GPU required");
        let mut fixture = song_scenes::Fixture::new(&gpu, 5000);
        let mut text = TextRenderer::new();
        for (i, song) in fixture.library.iter_mut().enumerate() {
            song.metadata.edition = vec![format!("Edition {:03}", i / 5)];
            song.artist = format!("{} {}", song.artist, i / 2);
        }
        for (name, search) in [
            ("folder", ""),
            ("search", "la"),
            ("no hits", "qqq"),
            ("1000 groups", ""),
            ("artists", ""),
        ] {
            let mut state = SongSelectState::new(&fixture.library);
            fixture.refresh(&mut state);
            if name == "1000 groups" {
                state.set_grouping(GroupBy::Edition, &fixture.library);
                assert!(state.show_group(&fixture.library, "/edition/edition 999"));
            }
            if name == "artists" {
                state.set_grouping(GroupBy::Artist, &fixture.library);
            }
            state.set_filter(search.into(), &fixture.library);
            let browsing = Browsing {
                rested_ms: 1000.0,
                ..Default::default()
            };
            let mut times = Vec::new();
            for frame in 0..400 {
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                fixture.covers.begin_frame(&gpu, 16.0);
                let start = std::time::Instant::now();
                // Every tenth frame shows a new song.
                if name == "artists" {
                    // As fast as a held key ever goes.
                    state.browse_categories(i32::from(frame % 3 == 0), &fixture.library);
                } else {
                    state.browse(i32::from(frame % 10 == 0));
                }
                state.carousel.scroll = state.cursor as f64;
                let (mut list, mut hits) = (DrawList::new(), Vec::new());
                let view = fixture.view(&state, &browsing);
                draw_song_select(
                    &view,
                    &fixture.covers,
                    &gpu,
                    &mut text,
                    &mut list,
                    1920.0,
                    1080.0,
                    &mut hits,
                );
                times.push(start.elapsed().as_secs_f64() * 1000.0);
            }
            times.sort_by(f64::total_cmp);
            println!(
                "{name}: {} songs, median {:.3} ms, 99 % {:.3} ms, longest {:.3} ms",
                state.visible_indices().len(),
                times[200],
                times[396],
                times[399]
            );
        }
    }
}
