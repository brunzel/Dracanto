//! The lists that lie over the song selection and the settings: the menu of a
//! song, playlists, song folders, skipped songs. Each of them is a pure state
//! in `rsing_ui`; here they get keys, files and the library.

use std::collections::HashSet;
use std::hash::{BuildHasher, Hash};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use rsing_library::folders::Listing;
use rsing_library::playlists::SongFinder;
use rsing_library::stats::ultrastar::{self, Imported, Preview, ReadError, SongNames};
use rsing_library::stats::worker::{Read as Ask, Write};
use rsing_library::stats::{Erasable, Erase, EraseError, Ranking};
use rsing_library::{Playlists, SkipReason, SkippedSong};
use rsing_platform::config::display_path;
use rsing_platform::places::Place;
use rsing_ui::erase_panel::{self, ErasePanel};
use rsing_ui::file_browser::{self, FileBrowser, Wanted};
use rsing_ui::list_panel::{Cursor, Line, Press, Target, View};
use rsing_ui::medley_queue::{add_to_queue, medley_songs};
use rsing_ui::playlist_panel::{self, PlaylistPanel};
use rsing_ui::ranking::RankingPanel;
use rsing_ui::song_menu::{self, Entry, Offers, SongMenu};
use rsing_ui::ultrastar_panel::{self, UltraStarPanel, Work};
use rsing_ui::{song_reports, Group};

use super::*;
mod demucs;
use rsing_ui::demucs_panel::DemucsPanel;

/// A list of UltraStar has a few kilobytes. Nothing larger is one.
const PLAYLIST_FILE_MAX: u64 = 4 * 1024 * 1024;

#[derive(Hash)]
enum Panel {
    Menu(SongMenu),
    TeamName {
        team: usize,
        typed: String,
    },
    Playlists(PlaylistPanel),
    /// Choose a file or a folder; a list goes there if one is exported.
    Files(FileBrowser, Option<usize>),
    /// The song folders, with something that went wrong.
    Folders(Cursor, Option<String>),
    Skipped(Cursor),
    UltraStar(UltraStarPanel),
    Demucs(DemucsPanel),
    Ranking(RankingPanel),
    Erase(ErasePanel),
}

/// What a worker has found out for the uppermost list.
enum Answer {
    Places(Vec<(Place, PathBuf)>),
    Folder(Listing),
    /// The content of a playlist file.
    Read(PathBuf, io::Result<Vec<u8>>),
    Exported(io::Result<PathBuf>),
    UltraStar(Result<Preview, ReadError>),
}

#[derive(Default)]
pub(super) struct Panels {
    /// The last one can be seen, and Esc leads back to the one below.
    open: Vec<Panel>,
    setup: demucs::Setup,
    /// The screen below them.
    screen: Option<AppState>,
    answer: Option<mpsc::Receiver<Answer>>,
    pub lists: Playlists,
    /// Where the playlists are kept. Tests and the model test have no file.
    pub file: Option<PathBuf>,
    pub skipped: Vec<SkippedSong>,
    /// Counts what Enter has changed, for the sounds.
    changes: u64,
    /// The name of the list that got or lost a song last.
    recent: Option<String>,
    /// This song begins after the singers were chosen.
    pub next_song: Option<PathBuf>,
    /// Something went wrong with the file of the playlists. `poll_panels` says so.
    trouble: Option<&'static str>,
    /// The lists could not be written the last time.
    unsaved: bool,
    /// Results of UltraStar, until the profiles are known, too.
    preview: Option<Preview>,
}

impl Panels {
    pub fn load(&mut self, file: PathBuf) {
        let (lists, problem) = rsing_library::playlists::load_playlists(&file);
        if let Some(problem) = problem {
            eprintln!("[rsing] playlists: {problem}");
            self.trouble = Some("The playlists could not be read. The file was kept as a backup.");
        }
        self.lists = lists;
        self.file = Some(file);
    }

    fn save(&mut self) {
        let Some(file) = &self.file else { return };
        let saved = rsing_library::playlists::save_playlists(&self.lists, file);
        // Once, not after every change.
        let known = std::mem::replace(&mut self.unsaved, saved.is_err());
        if let Err(e) = saved {
            eprintln!("[rsing] playlists could not be saved: {e}");
            if !known {
                self.trouble = Some("The playlists could not be saved.");
            }
        }
    }

    /// The chart of a song has changed.
    pub fn move_song(&mut self, old: &str, song: &rsing_library::SongIndexEntry) {
        self.changes += 1;
        if self.lists.move_song(old, song) {
            self.save();
        }
    }

    /// The library is another one. Lists of older versions and from other
    /// programs find their songs in it.
    pub fn library_changed(&mut self, songs: &[rsing_library::SongIndexEntry]) {
        self.changes += 1;
        // A chart that was left out may be the one that a list means.
        let missing = |skipped: &SkippedSong| matches!(skipped.reason, SkipReason::FolderMissing);
        let complete = !self.skipped.iter().any(missing);
        let left_out = self.skipped.iter().filter_map(|song| song.path.parent());
        let left_out: HashSet<&Path> = left_out.collect();
        let certain = |song: &rsing_library::SongIndexEntry| {
            complete && !left_out.contains(song.folder.as_path())
        };
        if self.lists.connect(songs, certain) {
            self.save();
        }
        if self.point_at_songs() {
            self.close();
        }
        for panel in &mut self.open {
            if let Panel::Skipped(cursor) = panel {
                cursor.go(cursor.at, self.skipped.len());
            }
        }
    }

    /// Whether an open list knows songs by their places in the library.
    pub fn point_at_songs(&self) -> bool {
        let settings = |panel: &Panel| {
            matches!(
                panel,
                Panel::TeamName { .. }
                    | Panel::Folders(..)
                    | Panel::Skipped(_)
                    | Panel::Files(..)
                    | Panel::UltraStar(_)
                    | Panel::Demucs(_)
                    | Panel::Erase(_)
            )
        };
        !self.open.iter().all(settings)
    }

    pub fn close(&mut self) {
        self.open.clear();
        self.setup = Default::default();
        self.answer = None;
    }

    /// Whether a file of UltraStar can be read now: nothing else is asked.
    pub fn takes_ultrastar(&self) -> bool {
        matches!(self.open.last(), None | Some(Panel::UltraStar(_)))
    }

    /// Whether a list lies over this screen.
    pub fn over(&self, state: AppState) -> bool {
        !self.open.is_empty() && self.screen == Some(state)
    }

    /// The page of the help about the list over this screen, and its heading.
    pub fn help(&self, state: AppState) -> Option<(&'static str, Option<String>)> {
        use rsing_ui::settings_page::Row;
        let setting = |row| ("settings", Some(rsing_ui::help::heading_of(row)));
        let mut open = self.open.iter().rev().filter(|_| self.over(state));
        open.find_map(|panel| match panel {
            Panel::TeamName { .. } => Some(("party", None)),
            Panel::Menu(_) => Some(("song-selection", Some("SongMenu".into()))),
            Panel::Ranking(_) => Some(("song-selection", Some("Ranking".into()))),
            Panel::Erase(_) => Some(("statistics", Some("DeleteResults".into()))),
            Panel::Playlists(_) => Some(("playlists", None)),
            Panel::Folders(..) => Some(setting(Row::SongFolders)),
            Panel::Skipped(_) => Some(setting(Row::SkippedSongs)),
            Panel::UltraStar(_) => Some(setting(Row::UltraStar)),
            Panel::Demucs(_) => Some(setting(Row::Demucs)),
            // A file is chosen for the list below.
            Panel::Files(..) => None,
        })
    }

    pub fn choosing_file(&self) -> bool {
        matches!(self.open.last(), Some(Panel::Files(..)))
    }

    pub(super) fn active_song_menu(&self) -> Option<&SongMenu> {
        match self.open.last() {
            Some(Panel::Menu(menu)) => Some(menu),
            _ => None,
        }
    }

    /// Editable text in the topmost list.
    pub fn name(&self) -> Option<&str> {
        match self.open.last() {
            Some(Panel::TeamName { typed, .. }) => Some(typed),
            Some(Panel::Playlists(panel)) => panel.name(),
            Some(Panel::Demucs(panel)) => match &panel.page {
                rsing_ui::demucs_panel::Page::Url(url) => Some(url),
                _ => None,
            },
            _ => None,
        }
    }

    /// Length of a text that is being typed, and everything else that a key can
    /// change.
    pub fn seen(&self) -> (usize, u64) {
        let typed = self.name().map_or(0, str::len);
        let hasher = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
        let looks = (self.open.len(), self.open.last(), self.changes);
        (typed, hasher.hash_one(looks))
    }

    /// Ask a worker. Only the last question is answered.
    fn ask(&mut self, work: impl FnOnce() -> Answer + Send + 'static) {
        let (sender, receiver) = mpsc::channel();
        let worker = std::thread::Builder::new().name("rsing-files".into());
        let started = worker.spawn(move || {
            let _ = sender.send(work());
        });
        match started {
            Ok(_) => self.answer = Some(receiver),
            Err(e) => eprintln!("[rsing] no worker for files: {e}"),
        }
    }

    fn browse(&mut self, wanted: Wanted, list: Option<usize>) {
        self.open.push(Panel::Files(FileBrowser::new(wanted), list));
        self.ask(move || {
            let usual = rsing_platform::places::places();
            let ultrastar = matches!(wanted, Wanted::UltraStar | Wanted::UltraStarFolder);
            let first = ultrastar.then(rsing_platform::places::ultrastar).flatten();
            Answer::Places(first.into_iter().chain(usual).collect())
        });
    }

    /// Tell something in the list that is open.
    fn tell(&mut self, text: String) {
        match self.open.last_mut() {
            Some(Panel::Playlists(panel)) => panel.notice = Some(text),
            Some(Panel::Folders(_, notice)) => *notice = Some(text),
            Some(Panel::UltraStar(panel)) => panel.done(Some(text), Imported::default()),
            _ => {}
        }
    }
}

fn place_name(place: Place) -> String {
    let name = match place {
        Place::Disk(name) => return name,
        Place::Home => "Home folder",
        Place::Desktop => "Desktop",
        Place::Documents => "Documents",
        Place::Downloads => "Downloads",
        Place::Music => "Music",
        // A name, the same in every language.
        Place::UltraStar => return "UltraStar Deluxe".into(),
    };
    tr(name).into()
}

fn read_playlist(path: &Path) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let file = std::fs::File::open(path)?.take(PLAYLIST_FILE_MAX);
    { file }.read_to_end(&mut bytes)?;
    Ok(bytes)
}

pub(super) fn press_of(key: KeyCode, alt: bool) -> Option<Press> {
    Some(match key {
        KeyCode::ArrowUp if alt => Press::Earlier,
        KeyCode::ArrowDown if alt => Press::Later,
        KeyCode::ArrowUp => Press::Up,
        KeyCode::ArrowDown => Press::Down,
        KeyCode::ArrowLeft => Press::Out,
        KeyCode::ArrowRight => Press::Into,
        KeyCode::PageUp => Press::PageUp,
        KeyCode::PageDown => Press::PageDown,
        KeyCode::Home => Press::First,
        KeyCode::End => Press::Last,
        KeyCode::Enter | KeyCode::NumpadEnter => Press::Enter,
        // The key that opened the list closes it again.
        KeyCode::Escape | KeyCode::F8 | KeyCode::F5 => Press::Back,
        KeyCode::Delete => Press::Remove,
        KeyCode::Backspace => Press::Erase,
        KeyCode::F2 => Press::Rename,
        KeyCode::F3 => Press::New,
        KeyCode::F4 => Press::Import,
        KeyCode::F7 => Press::Export,
        KeyCode::F9 => Press::Medley,
        _ => return None,
    })
}

impl App {
    pub(super) fn panel_open(&self) -> bool {
        self.panels.over(self.game.state)
    }

    fn open_panel(&mut self, panel: Panel) {
        if !self.panel_open() {
            self.panels.close();
            self.panels.screen = Some(self.game.state);
        }
        self.browsing.held.stop();
        self.panels.open.push(panel);
    }

    pub(super) fn rename_team(&mut self, team: usize) {
        let setup = &self.contest.setup;
        if !self.party_setup_open()
            || team >= setup.sizes.len()
            || setup.kind.limits().teams.is_none()
        {
            return;
        }
        let typed = setup.team_names.get(team).cloned().unwrap_or_default();
        self.open_panel(Panel::TeamName { team, typed });
    }

    /// F8 in the song selection.
    pub(super) fn open_song_menu(&mut self) {
        if self.game.state != AppState::SongSelect || self.panel_open() {
            return;
        }
        if let Some(menu) = self.song_menu() {
            self.open_panel(Panel::Menu(menu));
        } else {
            self.choose_playlist();
        }
    }

    pub(super) fn song_menu(&self) -> Option<SongMenu> {
        let library = &self.game.library;
        let index = self.song_select.selected(library)?;
        let song = &library[index];
        let tagged = self.settings.medley_tagged;
        let group = self.song_select.visible_indices().iter().copied();
        let offers = Offers {
            song: format!("{} – {}", song.artist, song.title),
            favourite: self.settings.favourites.contains(&song.facts.key),
            medley: rsing_ui::song_list::suits_medley(song, tagged),
            queueing: self.medley.enabled,
            karaoke: self.game.session.karaoke,
            group_songs: medley_songs(group, library, tagged).len(),
            editor_keys: self
                .editor_setup
                .all_keys_of(rsing_ui::editor::Command::Open),
        };
        Some(SongMenu::new(offers))
    }

    /// Everybody who sang the selected song, at first at the own difficulty.
    pub(super) fn open_ranking(&mut self) {
        if self.game.state != AppState::SongSelect || self.panel_open() {
            return;
        }
        let library = &self.game.library;
        let Some(index) = self.song_select.selected(library) else {
            return;
        };
        let song = &library[index];
        let part = |part| rsing_ui::listed_part_name(&song.metadata, part);
        let parts = match song.facts.duet {
            true => rsing_format::Part::ALL.map(part).to_vec(),
            false => Vec::new(),
        };
        let name = format!("{} – {}", song.artist, song.title);
        let level = song_select::level(&self.settings);
        self.statistics.request_ranking(&song.facts.key);
        self.open_panel(Panel::Ranking(RankingPanel::new(name, parts, level)));
    }

    pub(super) fn show_ranking(&mut self, answer: Result<Box<Ranking>, String>) {
        if let Err(e) = &answer {
            eprintln!("[rsing] ranking: {e}");
        }
        if let Some(Panel::Ranking(panel)) = self.panels.open.last_mut() {
            panel.answer(answer);
        }
    }

    pub(super) fn open_song_folders(&mut self) {
        self.open_panel(Panel::Folders(Cursor::default(), None));
    }

    pub(super) fn open_skipped_songs(&mut self) {
        self.open_panel(Panel::Skipped(Cursor::default()));
    }

    /// Use the same entry as a click, even for shortcuts that would do
    /// something else on the screen behind the menu.
    fn song_menu_shortcut(&self, key: KeyCode, typed: Option<char>) -> Option<Entry> {
        let menu = self.panels.active_song_menu()?;
        let held = self.modifiers;
        let name = match key {
            _ if self.editor_setup.opens(key, held, typed) => "Ctrl+E",
            _ if self.reads_songs(key) => "Ctrl+R",
            KeyCode::KeyM if held == ModifiersState::CONTROL => "Ctrl+M",
            KeyCode::Tab if held == ModifiersState::SHIFT => "Shift+Tab",
            KeyCode::F5 if held == ModifiersState::SHIFT => "Shift+F5",
            KeyCode::F2 if held.is_empty() => "F2",
            KeyCode::F3 if held.is_empty() => "F3",
            KeyCode::F7 if held.is_empty() => "F7",
            KeyCode::F9 if held.is_empty() => "F9",
            _ => return None,
        };
        menu.shortcut(name)
    }

    /// Keys belong to the open list alone.
    pub(super) fn panel_key(&mut self, key: KeyCode, typed: Option<char>) -> bool {
        if !self.panel_open() {
            return false;
        }
        if let Some(entry) = self.song_menu_shortcut(key, typed) {
            self.choose_entry(entry);
        } else if let Some(press) = press_of(key, self.modifiers.alt_key()) {
            self.press_panel(press);
        } else if let (Some(Panel::TeamName { typed: name, .. }), Some(c)) =
            (self.panels.open.last_mut(), typed)
        {
            if !c.is_control() && name.chars().count() < 24 {
                name.push(c);
            }
        } else if let (Some(Panel::Demucs(panel)), Some(c)) = (self.panels.open.last_mut(), typed) {
            panel.edit(c.encode_utf8(&mut [0; 4]));
        } else if let (Some(Panel::Playlists(panel)), Some(c)) =
            (self.panels.open.last_mut(), typed)
        {
            panel.type_char(c);
        }
        true
    }

    /// A click on a row selects it, a second one is Enter. In the menu of a song
    /// one click is enough, as in every menu.
    pub(super) fn click_panel(&mut self, target: Target) {
        if !self.panel_open() {
            return;
        }
        let row = match target {
            Target::Press(press) => return self.press_panel(press),
            Target::Row(row) => row,
        };
        let folders = self.folder_rows();
        let imported = self.statistics.imported;
        let again = |cursor: &mut Cursor, count: usize| {
            let same = cursor.at == row;
            cursor.go(row, count);
            same
        };
        let panels = &mut self.panels;
        let enter = match panels.open.last_mut() {
            Some(Panel::Menu(menu)) => {
                menu.cursor.go(row, menu.entries().len());
                true
            }
            Some(Panel::Playlists(panel)) => panel.go(row, &panels.lists),
            Some(Panel::Files(browser, _)) => browser.go(row),
            Some(Panel::Folders(cursor, _)) => again(cursor, folders),
            Some(Panel::Skipped(cursor)) => again(cursor, panels.skipped.len()),
            Some(Panel::UltraStar(panel)) => panel.go(row, imported),
            Some(Panel::Demucs(panel)) => panel.go(row),
            Some(Panel::Erase(panel)) => panel.go(row),
            Some(Panel::Ranking(panel)) => {
                panel.cursor.go(row, panel.rows().len());
                false
            }
            Some(Panel::TeamName { .. }) | None => false,
        };
        if enter {
            self.press_panel(Press::Enter);
        }
    }

    pub(super) fn scroll_panel(&mut self, steps: i32) {
        let press = if steps < 0 { Press::Up } else { Press::Down };
        for _ in 0..steps.unsigned_abs().min(20) {
            self.press_panel(press);
        }
    }

    /// The main folder, those of the player, and the row that adds one.
    fn folder_rows(&self) -> usize {
        self.settings.song_folders.len() + 2
    }

    fn press_panel(&mut self, press: Press) {
        let folders = self.folder_rows();
        let panels = &mut self.panels;
        match panels.open.last_mut() {
            Some(Panel::TeamName { team, typed }) => match press {
                Press::Back => panels.close(),
                Press::Erase => {
                    typed.pop();
                }
                Press::Enter => {
                    let setup = &mut self.contest.setup;
                    if let Some(name) = setup.team_names.get_mut(*team) {
                        *name = typed.trim().to_owned();
                        let prefs = self
                            .settings
                            .contest_setups
                            .kinds
                            .entry(setup.kind.code().into())
                            .or_default();
                        prefs.team_names.clone_from(&setup.team_names);
                    }
                    panels.close();
                    self.save_settings();
                }
                _ => {}
            },
            Some(Panel::Menu(menu)) => match menu.press(press) {
                song_menu::Outcome::Stay => {}
                song_menu::Outcome::Close => panels.close(),
                song_menu::Outcome::Chosen(entry) => self.choose_entry(entry),
            },
            Some(Panel::Playlists(panel)) => {
                let outcome = panel.press(press, &mut panels.lists, &self.game.library);
                self.playlist_outcome(outcome);
            }
            Some(Panel::Files(browser, list)) => {
                let (outcome, list) = (browser.press(press), *list);
                let extension = browser.wanted.extension();
                match outcome {
                    file_browser::Outcome::Stay => {}
                    file_browser::Outcome::Close => {
                        panels.open.pop();
                        panels.answer = None;
                    }
                    file_browser::Outcome::Read(folder) => panels.ask(move || {
                        Answer::Folder(rsing_library::folders::read_folder(&folder, extension))
                    }),
                    file_browser::Outcome::Chosen(path) => {
                        let wanted = browser.wanted;
                        self.file_chosen(wanted, list, path);
                    }
                }
            }
            Some(Panel::Folders(cursor, notice)) => {
                *notice = None;
                if cursor.press(press, folders) {
                    return;
                }
                let extra = cursor.at.checked_sub(1);
                match (press, extra) {
                    (Press::Back, _) => panels.back(),
                    (Press::New, _) => panels.browse(Wanted::SongFolder, None),
                    (Press::Enter, _) if cursor.at + 1 == folders => {
                        panels.browse(Wanted::SongFolder, None)
                    }
                    (Press::Remove, Some(extra)) if extra < self.settings.song_folders.len() => {
                        cursor.go(cursor.at, folders - 1);
                        self.settings.song_folders.remove(extra);
                        self.save_settings();
                    }
                    _ => {}
                }
            }
            Some(Panel::Skipped(cursor)) => {
                if !cursor.press(press, panels.skipped.len()) && press == Press::Back {
                    panels.back();
                }
            }
            Some(Panel::Demucs(panel)) => {
                let outcome = panel.press(press);
                self.demucs_outcome(outcome);
            }
            Some(Panel::Ranking(panel)) => {
                if panel.press(press) {
                    panels.back();
                }
            }
            Some(Panel::Erase(panel)) => match panel.press(press) {
                erase_panel::Outcome::Stay => {}
                erase_panel::Outcome::Close => panels.back(),
                erase_panel::Outcome::Erase(what) => self.erase_results(what),
            },
            Some(Panel::UltraStar(panel)) => {
                let outcome = panel.press(press, self.statistics.imported);
                self.ultrastar_outcome(outcome);
            }
            None => {}
        }
    }

    fn choose_entry(&mut self, entry: Entry) {
        let songs = &self.game.library;
        let Some(index) = self.song_select.selected(songs) else {
            return self.panels.close();
        };
        match entry {
            Entry::Playlist => {
                self.panels.close();
                return self.choose_playlist();
            }
            _ => self.panels.close(),
        }
        match entry {
            Entry::Playlist => {}
            Entry::Ranking => self.open_ranking(),
            Entry::CheckFile => self.open_chart_check(index),
            Entry::Sing | Entry::Queue => self.choose_song(),
            Entry::Together => {
                self.panels.next_song = Some(self.game.library[index].txt_path.clone());
                self.remember_song();
                self.player_select.reset_entry();
                if self.player_select.num_players < 2 && self.player_select.max_players > 1 {
                    self.player_select.num_players = 2;
                }
                self.game.state = AppState::PlayerSelect;
            }
            Entry::Medley => self.medley_with(vec![index]),
            Entry::QuickMedley => self.quick_medley(),
            Entry::GroupMedley => {
                let mut group = self.song_select.visible_indices().to_vec();
                // A playlist has an order on purpose.
                let ordered = matches!(self.song_select.group(), Some(Group::Playlist { .. }));
                if !ordered {
                    self.shuffle_songs(&mut group);
                }
                self.fill_medley(group);
            }
            Entry::Favourite => self.toggle_favourite(),
            Entry::RandomSong => self.random_song_anywhere(),
            Entry::Playback => self.start_jukebox(),
            Entry::ReadSongs => self.ask_for_songs(),
            Entry::Midi => self.open_midi_converter(None),
            Entry::Editor => self.editor_button(rsing_ui::editor::Command::Open),
        }
    }

    pub(super) fn shuffle_songs(&mut self, songs: &mut [usize]) {
        for at in (1..songs.len()).rev() {
            let other = (self.next_random() * (at + 1) as f64) as usize;
            songs.swap(at, other.min(at));
        }
    }

    /// Put songs into the queue, or begin a medley with them. Returns whether
    /// any of them suits it.
    fn fill_medley(&mut self, songs: Vec<usize>) -> bool {
        let songs = medley_songs(songs, &self.game.library, self.settings.medley_tagged);
        if songs.is_empty() {
            return false;
        }
        if self.medley.enabled {
            add_to_queue(&mut self.medley.queue, &songs);
            self.medley.queue_top = None;
            self.song_select
                .set_queued_songs(&self.game.library, &self.medley.queue);
        } else {
            self.medley_with(songs);
        }
        true
    }

    fn playlist_outcome(&mut self, outcome: playlist_panel::Outcome) {
        use playlist_panel::Outcome;
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => self.panels.back(),
            Outcome::Changed => self.playlists_changed(None),
            Outcome::Renamed(list) => {
                self.panels.recent = self.name_of_list(list);
                self.playlists_changed(Some(list));
            }
            Outcome::Done(list) => {
                self.panels.close();
                self.song_listed(list);
            }
            Outcome::Import => self.panels.browse(Wanted::Playlist, None),
            Outcome::Export(list) => self.panels.browse(Wanted::ExportFolder, Some(list)),
            Outcome::Medley(list) => {
                let songs = self.panels.lists.all().get(list);
                let songs = songs
                    .map(|list| rsing_library::playlists::playlist_songs(list, &self.game.library));
                if self.fill_medley(songs.unwrap_or_default()) {
                    self.panels.close();
                } else {
                    let text = tr("No suitable medley songs found");
                    self.panels.tell(text.into());
                }
            }
            Outcome::Show(list, song) => {
                let list = self.panels.lists.all().get(list);
                let empty = list.is_none_or(|list| list.songs.is_empty());
                let code = list.map(|list| Group::playlist(&list.name).code().to_string());
                let songs = &self.game.library;
                let Some(code) = code.filter(|code| self.song_select.show_group(songs, code))
                else {
                    let text = if empty {
                        "This playlist is empty."
                    } else if self.song_select.medley_only {
                        "No suitable medley songs found"
                    } else {
                        "None of these songs is in your library."
                    };
                    return self.panels.tell(tr(text).into());
                };
                if let Some(song) = song {
                    self.song_select
                        .restore(songs, &code, &songs[song].facts.key);
                }
                self.panels.close();
            }
        }
    }

    fn name_of_list(&self, list: usize) -> Option<String> {
        self.panels.lists.all().get(list).map(|l| l.name.clone())
    }

    /// The playlist that F5 means: the one on the screen, otherwise the one that
    /// was used last, otherwise the only one.
    fn playlist_at_hand(&self) -> Option<usize> {
        let lists = &self.panels.lists;
        let shown = match self.song_select.group() {
            Some(Group::Playlist { name, .. }) => lists.position(name),
            _ => None,
        };
        let recent = || self.panels.recent.as_ref().and_then(|l| lists.position(l));
        let only = || (lists.all().len() == 1).then_some(0);
        shown.or_else(recent).or_else(only)
    }

    fn is_listed(&self, list: usize, song: usize) -> bool {
        let lists = self.panels.lists.all();
        let (Some(list), Some(entry)) = (lists.get(list), self.game.library.get(song)) else {
            return false;
        };
        // A changed chart is still shown by its name.
        list.position(entry).is_some() || self.song_select.playlist_has(&list.name, song)
    }

    /// Put the selected song into the playlist at hand, or take it out. If no
    /// list is at hand, or `choose` wants another one, ask for it.
    pub(super) fn toggle_in_playlist(&mut self, choose: bool) {
        if self.game.state != AppState::SongSelect || self.panel_open() {
            return;
        }
        let Some(song) = self.song_select.selected(&self.game.library) else {
            return;
        };
        if choose {
            return self.choose_playlist();
        }
        let Some(list) = self.playlist_at_hand() else {
            if self.panels.lists.is_empty() {
                let (lists, library) = (&self.panels.lists, &self.game.library);
                let panel = PlaylistPanel::first(song, lists, library);
                return self.open_panel(Panel::Playlists(panel));
            }
            return self.choose_playlist();
        };
        let library = &self.game.library;
        if self.is_listed(list, song) {
            self.panels.lists.take_out(list, song, library);
        } else {
            self.panels.lists.add(list, &library[song]);
        }
        self.song_listed(list);
    }

    /// All playlists, to choose the one for the selected song.
    fn choose_playlist(&mut self) {
        let (lists, library) = (&self.panels.lists, &self.game.library);
        let song = self.song_select.selected(library);
        let mut panel = PlaylistPanel::new(song, lists, library);
        panel.no_medley = self.game.session.karaoke;
        if let Some(list) = self.playlist_at_hand() {
            panel.select(list, lists, library);
        }
        self.open_panel(Panel::Playlists(panel));
    }

    /// The selected song is in this list now, or no longer: keep that and say it.
    fn song_listed(&mut self, list: usize) {
        let Some(name) = self.name_of_list(list) else {
            return;
        };
        let song = self.song_select.selected(&self.game.library);
        let listed = song.is_some_and(|song| {
            let song = &self.game.library[song];
            self.panels.lists.all()[list].position(song).is_some()
        });
        let text = match listed {
            true => "Added to the playlist {name}",
            false => "Taken out of the playlist {name}",
        };
        self.tools
            .say(message(text, &[("name", name.clone())]), false);
        self.panels.recent = Some(name);
        self.playlists_changed(None);
    }

    /// The playlist at hand and whether the selected song is in it, for the button.
    /// Long lists are searched only after something has changed.
    pub(super) fn look_up_playlist(&mut self) {
        let song = self.song_select.selected(&self.game.library);
        let place = (song, self.playlist_at_hand(), self.panels.changes);
        if self.browsing.listed.place != place {
            let (song, list, _) = place;
            let there = song
                .zip(list)
                .is_some_and(|(song, list)| self.is_listed(list, song));
            let name = list.and_then(|list| self.name_of_list(list));
            let lists = self.panels.lists.all().iter().enumerate();
            let has = |list: usize| song.is_some_and(|song| self.is_listed(list, song));
            let all = lists.filter(|(at, _)| has(*at));
            let all = all.map(|(_, list)| list.name.clone()).collect();
            self.browsing.listed = song_select::Listed {
                place,
                name,
                there,
                all,
            };
        }
    }

    /// Keep the lists and show them as groups. A renamed list stays open.
    fn playlists_changed(&mut self, renamed: Option<usize>) {
        self.panels.changes += 1;
        self.panels.save();
        if self.game.state != AppState::SongSelect {
            return;
        }
        let lists = &self.panels.lists;
        let shown = match self.song_select.group() {
            // Another spelling is another group, too.
            Some(Group::Playlist { name, .. }) => !lists.all().iter().any(|l| l.name == *name),
            _ => false,
        };
        let renamed = renamed.filter(|_| shown).and_then(|at| lists.all().get(at));
        let code = renamed.map(|list| Group::playlist(&list.name).code().to_string());
        let lists = self.listed_songs();
        self.song_select.set_playlists(lists, &self.game.library);
        if let Some(code) = code {
            self.song_select.show_group(&self.game.library, &code);
        }
    }

    /// The playlists as the song selection wants them.
    pub(super) fn listed_songs(&self) -> Vec<(String, Vec<usize>)> {
        let lists = self.panels.lists.all();
        if lists.is_empty() {
            return Vec::new();
        }
        let finder = SongFinder::new(&self.game.library);
        let lists = lists.iter();
        lists
            .map(|list| (list.name.clone(), finder.songs(list)))
            .collect()
    }

    fn file_chosen(&mut self, wanted: Wanted, list: Option<usize>, path: PathBuf) {
        let panels = &mut self.panels;
        panels.open.pop();
        match wanted {
            Wanted::Playlist => panels.ask(move || {
                let bytes = read_playlist(&path);
                Answer::Read(path, bytes)
            }),
            Wanted::ExportFolder => {
                let list = list.and_then(|list| panels.lists.all().get(list));
                if let Some(list) = list.cloned() {
                    panels.ask(move || {
                        let export = rsing_library::playlists::export_playlist;
                        Answer::Exported(export(&list, &path))
                    });
                }
            }
            Wanted::SongFolder => self.add_song_folder(path),
            Wanted::UltraStar => self.read_ultrastar(path),
            Wanted::UltraStarFolder => {
                if let Some(Panel::UltraStar(panel)) = panels.open.last_mut() {
                    panel.work(Work::Export);
                }
                self.statistics.ask_ultrastar(Ask::Export(path));
            }
        }
    }

    /// What can be deleted from the selected row of the statistics.
    pub(super) fn open_erase(&mut self) {
        if self.panel_open() {
            return;
        }
        let about = self.statistics.ui.about();
        self.open_panel(Panel::Erase(ErasePanel::default()));
        if !self.statistics.request_erasable(about) {
            self.show_erasable(Err("no database".into()));
        }
    }

    pub(super) fn show_erasable(&mut self, found: Result<Erasable, String>) {
        if let Err(e) = &found {
            eprintln!("[rsing] results to delete: {e}");
        }
        if let Some(Panel::Erase(panel)) = self.panels.open.last_mut() {
            panel.answer(found);
            self.pointer.cancel();
            self.hit_screen = None;
        }
    }

    fn erase_results(&mut self, what: Erase) {
        // Behind a record that cannot be saved it would come much later.
        let worker = self.statistics.worker.as_ref();
        if worker.is_none_or(|worker| worker.error.is_some()) {
            return self.results_erased(Err(EraseError::Failed("not saved yet".into())));
        }
        self.statistics.write(Write::Erase(what));
    }

    pub(super) fn results_erased(&mut self, erased: Result<usize, EraseError>) {
        let open = match self.panels.open.last_mut() {
            Some(Panel::Erase(panel)) => Some(panel),
            _ => None,
        };
        match (erased, open) {
            (Ok(count), open) => {
                if open.is_some() {
                    self.panels.back();
                }
                let (one, many) = ("1 result was deleted.", "{n} results were deleted.");
                let text = rsing_ui::i18n::counted(one, many, count);
                self.tools.say(text, false);
            }
            (Err(e), open) => {
                eprintln!("[rsing] deleting results: {e}");
                match open {
                    Some(panel) => panel.failed(&e),
                    None => self.tools.say(tr(erase_panel::trouble(&e)).into(), true),
                }
            }
        }
        self.pointer.cancel();
        self.hit_screen = None;
    }

    pub(super) fn open_ultrastar(&mut self) {
        self.open_panel(Panel::UltraStar(UltraStarPanel::default()));
    }

    fn ultrastar_outcome(&mut self, outcome: ultrastar_panel::Outcome) {
        use ultrastar_panel::Outcome;
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => {
                self.panels.answer = None;
                self.panels.back();
            }
            Outcome::Open => self.panels.browse(Wanted::UltraStar, None),
            Outcome::Export => self.panels.browse(Wanted::UltraStarFolder, None),
            Outcome::Import(import) => {
                self.store_ultrastar(Write::Import((*import).into()));
                // The library may have come after the file was read.
                self.connect_imports();
            }
            Outcome::Remove => self.store_ultrastar(Write::RemoveImports),
            Outcome::Show => {
                self.panels.close();
                self.statistics.ui.show_imported();
                self.open_stats();
            }
        }
    }

    fn store_ultrastar(&mut self, write: Write) {
        self.statistics.write(write);
        // Behind a record that cannot be saved, this one waits, too.
        let worker = self.statistics.worker.as_ref();
        if worker.is_none_or(|worker| worker.error.is_some()) {
            self.ultrastar_failed();
        }
    }

    /// Nobody waits for an answer that will not come.
    pub(super) fn ultrastar_failed(&mut self) {
        self.ultrastar_done(Some(tr("The results could not be saved.").into()));
    }

    /// Songs have come, and results of UltraStar may wait for them.
    pub(super) fn connect_imports(&mut self) {
        let names = SongNames::new(&self.game.library);
        self.statistics.write(Write::ConnectImports(names.into()));
    }

    /// A database of UltraStar was chosen in the list, or dropped on the window.
    pub(super) fn read_ultrastar(&mut self, path: PathBuf) {
        if !matches!(self.panels.open.last(), Some(Panel::UltraStar(_))) {
            self.open_ultrastar();
        }
        if let Some(Panel::UltraStar(panel)) = self.panels.open.last_mut() {
            panel.work(Work::Read);
        }
        let names = SongNames::new(&self.game.library);
        self.panels.preview = None;
        self.panels.ask(move || {
            let source = ultrastar::read(&path);
            Answer::UltraStar(source.map(|source| Preview::new(source, &names)))
        });
        self.statistics.ask_ultrastar(Ask::Singers);
    }

    /// The file and the profiles come from two workers; both are needed.
    fn ultrastar_read(&mut self, preview: Result<Preview, ReadError>) {
        let text = match preview {
            Ok(preview) if !preview.source.scores.is_empty() => {
                self.panels.preview = Some(preview);
                return self.show_ultrastar();
            }
            Ok(_) => tr("No results were found in this file.").into(),
            Err(ReadError::Foreign) => tr("This is no file with results from UltraStar.").into(),
            Err(ReadError::Unreadable(reason)) => {
                message("The file cannot be read: {reason}", &[("reason", reason)])
            }
        };
        self.panels.tell(text);
    }

    pub(super) fn show_ultrastar(&mut self) {
        let Some(Panel::UltraStar(panel)) = self.panels.open.last_mut() else {
            return;
        };
        if !panel.works() || self.statistics.singers.is_none() {
            return;
        }
        let Some(preview) = self.panels.preview.take() else {
            return;
        };
        let singers = self.statistics.singers.take().unwrap_or_default();
        let library = &self.game.library;
        let chart = |key: &str| {
            let song = library.iter().find(|song| song.facts.key == key);
            song.map_or_else(String::new, |song| short_path(&song.txt_path))
        };
        panel.show(preview, singers, chart);
        self.pointer.cancel();
        self.hit_screen = None;
    }

    /// What was asked of the statistics is done, perhaps with something to say.
    pub(super) fn ultrastar_done(&mut self, text: Option<String>) {
        // A file is still being read.
        if self.panels.answer.is_some() || self.panels.preview.is_some() {
            return;
        }
        let Some(Panel::UltraStar(panel)) = self.panels.open.last_mut() else {
            return;
        };
        if panel.works() {
            panel.done(text, self.statistics.imported);
            self.pointer.cancel();
            self.hit_screen = None;
        }
    }

    /// The new file for UltraStar is there.
    pub(super) fn ultrastar_exported(&mut self, path: &Path, results: usize) {
        if let Some(Panel::UltraStar(panel)) = self.panels.open.last_mut() {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            panel.exported(ultrastar_panel::NewFile {
                name: name.into(),
                folder: display_path(path.parent().unwrap_or(path)),
                results,
            });
            self.pointer.cancel();
            self.hit_screen = None;
        }
    }

    fn add_song_folder(&mut self, path: PathBuf) {
        let extra = &self.settings.song_folders;
        if path == self.library_root || extra.iter().any(|f| path == Path::new(f)) {
            let text = tr("This folder is in the list already.");
            return self.panels.tell(text.into());
        }
        let Some(path) = path.to_str() else {
            // The settings are text.
            let text = tr("This folder cannot be read.");
            return self.panels.tell(text.into());
        };
        self.settings.song_folders.push(path.into());
        self.panels.changes += 1;
        self.save_settings();
    }

    /// A folder was dropped on the window while a list lies over the settings.
    pub(super) fn drop_on_panel(&mut self, path: PathBuf) {
        // Rows move, so a click must not hit what was there before.
        self.pointer.cancel();
        self.hit_screen = None;
        match self.panels.open.last_mut() {
            Some(Panel::Folders(_, notice)) => {
                *notice = None;
                self.add_song_folder(path);
            }
            Some(Panel::Files(browser, _)) if browser.wanted == Wanted::SongFolder => {
                self.file_chosen(Wanted::SongFolder, None, path);
            }
            _ => {}
        }
    }

    /// Called in every frame: close lists whose screen is gone, and take over
    /// what the worker has found.
    pub(super) fn poll_panels(&mut self) {
        // Nobody reads it over the first page of the game.
        if self.game.state != AppState::Splash {
            if let Some(trouble) = self.panels.trouble.take() {
                self.tools.say(tr(trouble).into(), true);
            }
        }
        if !self.panels.open.is_empty() && !self.panel_open() {
            self.panels.close();
        }
        let answer = self.panels.answer.as_ref().map(mpsc::Receiver::try_recv);
        let answer = match answer {
            None | Some(Err(mpsc::TryRecvError::Empty)) => return,
            Some(answer) => answer,
        };
        self.panels.answer = None;
        let Ok(answer) = answer else { return };
        // Rows move, so a click must not hit what was there before.
        self.pointer.cancel();
        self.hit_screen = None;
        match (answer, self.panels.open.last_mut()) {
            (Answer::Places(places), Some(Panel::Files(browser, _))) => {
                let places = places.into_iter();
                let named = places.map(|(place, path)| (place_name(place), path));
                browser.places = named.collect();
            }
            (Answer::Folder(listing), Some(Panel::Files(browser, _))) => browser.show(listing),
            (Answer::Read(path, bytes), _) => self.playlist_read(&path, bytes),
            (Answer::UltraStar(preview), _) => self.ultrastar_read(preview),
            (Answer::Exported(result), _) => {
                let text = match result {
                    Ok(path) => message("Exported to {path}", &[("path", display_path(&path))]),
                    Err(e) => {
                        eprintln!("[rsing] playlist export: {e}");
                        tr("The playlist could not be written.").into()
                    }
                };
                self.panels.tell(text);
            }
            _ => {}
        }
    }

    fn playlist_read(&mut self, path: &Path, bytes: io::Result<Vec<u8>>) {
        let bytes = bytes.unwrap_or_else(|e| {
            eprintln!("[rsing] playlist import: {e}");
            Vec::new()
        });
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let imported = rsing_library::playlists::read_upl(&bytes, &name, &self.game.library);
        let count = imported.list.songs.len();
        if count == 0 {
            let text = tr("No songs were found in this file.");
            return self.panels.tell(text.into());
        }
        let at = self.panels.lists.insert(imported.list);
        self.playlists_changed(None);
        let panels = &mut self.panels;
        if let Some(Panel::Playlists(panel)) = panels.open.last_mut() {
            panel.select(at, &panels.lists, &self.game.library);
        }
        let numbers = [
            ("n", count.to_string()),
            ("missing", imported.missing.to_string()),
        ];
        let text = message(
            "Imported songs: {n}, not in your library: {missing}",
            &numbers,
        );
        self.panels.tell(text);
    }
}

impl Panels {
    fn back(&mut self) {
        self.open.pop();
    }
}

/// What the lists need to know about the rest of the game.
pub(super) struct Surroundings<'a> {
    pub library: &'a [rsing_library::SongIndexEntry],
    pub root: &'a Path,
    pub folders: &'a [String],
    /// The library is being read.
    pub reading: bool,
    /// Results from UltraStar.
    pub imported: Imported,
}

impl Panels {
    /// The list on top, for drawing.
    pub fn view(&self, around: &Surroundings) -> Option<View> {
        Some(match self.open.last()? {
            Panel::TeamName { typed, .. } => View {
                title: tr("Team name").into(),
                note: tr("Leave the name empty to use the team number.").into(),
                field: Some(typed.clone()),
                ..Default::default()
            }
            .button("Enter", tr("Save"), Press::Enter)
            .button("Esc", tr("Cancel"), Press::Back),
            Panel::Menu(menu) => menu.view(),
            Panel::Playlists(panel) => panel.view(&self.lists, around.library),
            Panel::Files(browser, _) => browser.view(display_path),
            Panel::Folders(cursor, notice) => folders_view(cursor, notice.as_deref(), around),
            Panel::Skipped(cursor) => self.skipped_view(cursor, around.reading),
            Panel::UltraStar(panel) => panel.view(around.imported),
            Panel::Demucs(panel) => panel.view(),
            Panel::Ranking(panel) => panel.view(),
            Panel::Erase(panel) => panel.view(),
        })
    }

    fn skipped_view(&self, cursor: &Cursor, reading: bool) -> View {
        let all = &self.skipped;
        let selected = all.get(cursor.at);
        let note = match selected {
            _ if reading => tr("Loading songs…").into(),
            Some(song) => format!(
                "{}\n{}",
                display_path(&song.path),
                song_reports::skip_reason(&song.reason)
            ),
            None => String::new(),
        };
        View {
            title: tr("Skipped songs").into(),
            note,
            empty: tr("Every song file is in the list.").into(),
            ..Default::default()
        }
        .rows(cursor, all.len(), |i| {
            let path = &all[i].path;
            Line::new("music_note", short_path(path))
                .detail(song_reports::skip_reason(&all[i].reason))
        })
        .button("Esc", tr("Back"), Press::Back)
    }
}

/// The folder tells more than a file name like "song.txt".
fn short_path(path: &Path) -> String {
    let folder = path.parent().and_then(Path::file_name);
    let name = path.file_name().unwrap_or(path.as_os_str());
    match folder {
        Some(folder) => format!("{} / {}", folder.to_string_lossy(), name.to_string_lossy()),
        None => name.to_string_lossy().into_owned(),
    }
}

fn folders_view(cursor: &Cursor, notice: Option<&str>, around: &Surroundings) -> View {
    let count = around.folders.len() + 2;
    let line = |i: usize| match i {
        0 => Line::new("disc", display_path(around.root)).detail(tr("Main folder")),
        i if i + 1 == count => Line::new("sparkle", tr("Add a song folder")),
        i => Line::new("disc", display_path(Path::new(&around.folders[i - 1]))),
    };
    let note = match notice {
        Some(notice) => notice.into(),
        None if around.reading => tr("Loading songs…").into(),
        None => rsing_ui::i18n::counted("1 song", "{n} songs", around.library.len()),
    };
    let view = View {
        title: tr("Song folders").into(),
        note,
        alert: notice.is_some(),
        ..Default::default()
    }
    .rows(cursor, count, line)
    .button("F3", tr("Add a song folder"), Press::New);
    let view = match cursor.at {
        0 => view,
        at if at + 1 == count => view,
        _ => view.button("Del", tr("Remove from the list"), Press::Remove),
    };
    view.button("Esc", tr("Back"), Press::Back)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use rsing_library::playlists::Playlist;
    use rsing_library::stats::{Person, Ranked};
    use rsing_library::{Settings, SongIndexEntry};
    use rsing_ui::pointer::{Action, Command};

    impl Panels {
        /// The entries of the open menu of a song.
        pub(in super::super) fn menu_entries(&self) -> &[Entry] {
            match self.open.last() {
                Some(Panel::Menu(menu)) => menu.entries(),
                _ => panic!("no menu"),
            }
        }
    }

    /// The invented playlists of the pictures and their songs.
    pub(in super::super) fn playlists() -> [(&'static str, std::ops::Range<usize>); 2] {
        match rsing_ui::i18n::language() {
            rsing_library::Language::German => [("Geburtstag", 0..14), ("Ruhiger Abend", 20..23)],
            _ => [("Birthday", 0..14), ("Slow evening", 20..23)],
        }
    }

    /// Invented results of UltraStar, one of them without a song.
    fn ultrastar_scores(library: &[SongIndexEntry]) -> ultrastar::Source {
        let songs = library.iter().filter(|song| !song.facts.duet).take(40);
        let names = songs.map(|song| (song.artist.clone(), song.title.clone()));
        let names = names.chain([("Nobody".into(), "A Song that is not there".into())]);
        let score = |(i, (artist, title)): (usize, (String, String))| ultrastar::Found {
            artist,
            title,
            track: 0,
            difficulty: "easy",
            name: ["KIM", "Alexandra", "Party guest", "Robin"][i * i % 4].into(),
            score: 4_000 + 137 * i as i64,
            clock: 1_600_000_000,
            repeat: 0,
        };
        ultrastar::Source {
            scores: names.enumerate().map(score).collect(),
            unusable: 0,
        }
    }

    /// A list for the pictures of the song selection.
    pub(in super::super) fn scene(name: &str, library: &[SongIndexEntry]) -> View {
        let mut panels = Panels::default();
        for (name, songs) in playlists() {
            let list = panels.lists.create(name).unwrap();
            for song in &library[songs] {
                panels.lists.add(list, song);
            }
        }
        let skip = |file: &str, reason| SkippedSong {
            path: Path::new("/srv/karaoke/Songs").join(file),
            reason,
        };
        panels.skipped = vec![
            skip(
                "Pop/Lost Tune/song.txt",
                SkipReason::AudioMissing("lost.mp3".into()),
            ),
            skip("Rock/Half a Song/notes.txt", SkipReason::Unreadable),
            skip(
                "Pop/Twice/twice [old].txt",
                SkipReason::OtherChart("twice.txt".into()),
            ),
        ];
        let mut lists = PlaylistPanel::new(Some(0), &panels.lists, library);
        let panel = match name {
            "menu" | "menu-end" => {
                let mut menu = SongMenu::new(Offers {
                    song: "Canti & the Embers – Dragonlight".into(),
                    medley: true,
                    group_songs: 42,
                    editor_keys: vec![rsing_ui::pad::key_name("Ctrl+E")],
                    ..Default::default()
                });
                if name == "menu-end" {
                    menu.press(Press::Up);
                }
                Panel::Menu(menu)
            }
            "playlist" => {
                lists.press(Press::Into, &mut panels.lists, library);
                Panel::Playlists(lists)
            }
            "name" => {
                lists.press(Press::New, &mut panels.lists, library);
                "Summer 2026".chars().for_each(|c| lists.type_char(c));
                Panel::Playlists(lists)
            }
            "ranking" | "ranking-duet" | "ranking-empty" => {
                let singers = "Kim Alexandra Robin Charlotte Sam Nele Alex Jo Finn Marie Ben Lea";
                let list = singers.split(' ').enumerate().map(|(i, name)| Ranked {
                    name: name.into(),
                    score: 9_120 - 613 * i as i64,
                    sung: 1_790_000_000 - 1_234_567 * i as i64,
                });
                let mut lists = Ranking::default();
                let duet = name == "ranking-duet";
                if name != "ranking-empty" {
                    lists[usize::from(duet)][0] = list.collect();
                }
                let parts = ["Canti", "The Embers"].map(String::from);
                let parts = if duet { parts.to_vec() } else { Vec::new() };
                let song = "Canti & the Embers – Dragonlight".into();
                let mut panel = RankingPanel::new(song, parts, 0);
                panel.answer(Ok::<_, ()>(Box::new(lists)));
                Panel::Ranking(panel)
            }
            "erase" | "erase-question" => {
                let mut panel = ErasePanel::default();
                panel.answer(Ok::<_, ()>(Erasable {
                    singer: "Alexandra".into(),
                    song: "Dragonlight".into(),
                    sung: 1_790_000_000,
                    choices: vec![
                        (
                            Erase::Result(rsing_library::stats::ResultId::Imported(1)),
                            1,
                        ),
                        (Erase::Day("2026-09-21".into()), 14),
                        (Erase::Song("song".into()), 23),
                        (Erase::Singer("singer".into()), 112),
                        (Erase::All, 408),
                    ],
                }));
                if name == "erase-question" {
                    panel.go(3);
                    panel.press(Press::Enter);
                }
                Panel::Erase(panel)
            }
            "folders" => Panel::Folders(Cursor::default(), None),
            "skipped" => Panel::Skipped(Cursor::default()),
            "ultrastar" => Panel::UltraStar(UltraStarPanel::default()),
            "ultrastar-plan" => {
                let mut panel = UltraStarPanel::default();
                let singers = ultrastar::Singers {
                    profiles: vec![
                        Person::named("Kim".into()),
                        Person::named("Alexandra".into()),
                    ],
                    ..Default::default()
                };
                let preview = Preview::new(ultrastar_scores(library), &SongNames::new(library));
                panel.show(preview, singers, |key| key.into());
                Panel::UltraStar(panel)
            }
            "ultrastar-exported" => {
                let mut panel = UltraStarPanel::default();
                panel.work(Work::Export);
                panel.exported(ultrastar_panel::NewFile {
                    name: "Ultrastar (2).db".into(),
                    folder: "~/Library/Application Support/UltraStarDeluxe1.3".into(),
                    results: 2391,
                });
                Panel::UltraStar(panel)
            }
            "files" | "save" => {
                let wanted = match name {
                    "save" => Wanted::UltraStarFolder,
                    _ => Wanted::SongFolder,
                };
                let mut browser = FileBrowser::new(wanted);
                let place = |place, path: &str| (place_name(place), PathBuf::from(path));
                browser.places = vec![
                    place(Place::Home, "/home/kim"),
                    place(Place::Music, "/home/kim/Music"),
                    place(Place::Disk("Karaoke".into()), "/media/karaoke"),
                ];
                Panel::Files(browser, None)
            }
            _ => Panel::Playlists(lists),
        };
        panels.open.push(panel);
        let around = Surroundings {
            library,
            root: Path::new("/srv/karaoke/Songs"),
            folders: &["/media/karaoke/Party".into()],
            reading: false,
            imported: Default::default(),
        };
        panels.view(&around).unwrap()
    }

    /// The window of the vocal separation in one of its states.
    pub(in super::super) fn separation(state: &str) -> View {
        use rsing_ui::demucs_panel::Page;
        let mut panel = DemucsPanel {
            installed: !matches!(state, "" | "download" | "loading"),
            url: rsing_stems::model::DEFAULT_URL.into(),
            song: "Canti & the Embers – Dragonlight".into(),
            ..Default::default()
        };
        panel.show(match state {
            "download" => Page::Confirm,
            "loading" => Page::Download(42),
            "address" => Page::Url(panel.url.clone()),
            "measuring" => Page::Benchmark {
                percent: 67,
                seconds: 11,
            },
            _ => Page::Menu,
        });
        match state {
            "measured" => {
                panel.enabled = true;
                panel.finished(3.4, 1.2);
                panel.playing = Some(true);
            }
            "slow" => {
                panel.finished(0.6, 4.8);
            }
            _ => {}
        }
        panel.view()
    }

    /// Ten songs in two folders; every song but the first suits a medley, and
    /// the odd ones have their own tags.
    fn library() -> Vec<SongIndexEntry> {
        let song = |i: usize| SongIndexEntry {
            medley: (i > 0).then_some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 32.0,
                automatic: i.is_multiple_of(2),
            }),
            title: format!("Song {i}"),
            lyrics: Default::default(),
            artist: "Band".into(),
            txt_path: format!("song{i}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: ["Pop", "Rock"][i % 2].into(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: format!("key {i}"),
                ..Default::default()
            },
        };
        (0..10).map(song).collect()
    }

    fn app() -> App {
        let mut app = App::from_library(library(), Settings::default(), theme_catalog());
        app.game.confirm_players(vec!["Ann".into()]);
        app.update_song_select(16.0);
        app
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        for &key in keys {
            app.keyboard(key, None);
            app.hold_key(key);
            app.key_up(key);
        }
    }

    fn write(app: &mut App, text: &str) {
        for c in text.chars() {
            app.key_down(KeyCode::KeyA, Some(c));
        }
    }

    fn view(app: &App) -> View {
        let around = Surroundings {
            library: &app.game.library,
            root: &app.library_root,
            folders: &app.settings.song_folders,
            reading: false,
            imported: Default::default(),
        };
        app.panels.view(&around).expect("a list is open")
    }

    fn choose(app: &mut App, wanted: Entry) {
        press(app, &[KeyCode::F8]);
        let Some(Panel::Menu(menu)) = app.panels.open.last() else {
            panic!("no menu");
        };
        let at = menu.entries().iter().position(|entry| *entry == wanted);
        app.mouse_action(Action::Panel(Target::Row(at.expect("the menu offers it"))));
    }

    #[test]
    fn the_song_menu_opens_the_midi_converter() {
        let mut app = app();
        app.game.state = AppState::SongSelect;
        choose(&mut app, Entry::Midi);
        assert!(!app.panel_open());
        assert_eq!(app.game.state, AppState::Converter);
    }

    #[test]
    fn the_song_menu_reads_the_songs_again_and_medleys_offer_it_too() {
        for medley in [false, true] {
            let mut app = app();
            app.game.state = AppState::SongSelect;
            app.medley.enabled = medley;
            choose(&mut app, Entry::ReadSongs);
            assert!(!app.panel_open() && app.library_reading.is_some());
        }
    }

    fn group(app: &App) -> &str {
        app.song_select.group().map_or("", Group::code)
    }

    fn selected(app: &App) -> Option<usize> {
        app.song_select.selected(&app.game.library)
    }

    /// Wait for the worker.
    fn settle(app: &mut App) {
        let since = std::time::Instant::now();
        while app.panels.answer.is_some() && since.elapsed().as_secs() < 10 {
            app.poll_panels();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn song_menu_shortcuts_follow_the_offered_actions_and_the_editors_own_key() {
        let mut app = app();
        app.song_select
            .set_filter("Song 1".into(), &app.game.library);
        press(&mut app, &[KeyCode::F8]);
        let plain = ModifiersState::empty();
        for (held, key, expected) in [
            (plain, KeyCode::F3, Entry::Favourite),
            (plain, KeyCode::F7, Entry::Playback),
            (plain, KeyCode::F9, Entry::Medley),
            (ModifiersState::SHIFT, KeyCode::F5, Entry::Playlist),
            (ModifiersState::SHIFT, KeyCode::Tab, Entry::RandomSong),
            (ModifiersState::CONTROL, KeyCode::KeyR, Entry::ReadSongs),
            (ModifiersState::CONTROL, KeyCode::KeyM, Entry::Midi),
            (ModifiersState::CONTROL, KeyCode::KeyE, Entry::Editor),
        ] {
            app.modifiers = held;
            assert_eq!(app.song_menu_shortcut(key, None), Some(expected), "{key:?}");
        }
        app.modifiers = plain;
        // Only one song in this search: there is no quick medley.
        press(&mut app, &[KeyCode::F2]);
        assert!(app.panel_open() && !app.medley.enabled);
        press(&mut app, &[KeyCode::F3]);
        assert!(!app.panel_open());
        assert!(app.settings.favourites.contains("key 1"));
        assert_eq!(app.song_select.filter, "Song 1");

        app.song_select.set_filter(String::new(), &app.game.library);
        app.editor_setup.keymap =
            rsing_ui::editor::Keymap::from_stored([("open", ["Ctrl+G", "F7"])]);
        press(&mut app, &[KeyCode::F8]);
        assert_eq!(
            app.song_menu_shortcut(KeyCode::F2, None),
            Some(Entry::QuickMedley)
        );
        assert_eq!(
            app.song_menu_shortcut(KeyCode::F7, None),
            Some(Entry::Editor)
        );
        app.modifiers = ModifiersState::CONTROL;
        assert_eq!(app.song_menu_shortcut(KeyCode::KeyE, None), None);
        assert_eq!(
            app.song_menu_shortcut(KeyCode::KeyG, None),
            Some(Entry::Editor)
        );
        assert!(app
            .panels
            .active_song_menu()
            .unwrap()
            .shortcut("F7")
            .is_none());
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, &[KeyCode::F5]);
        assert!(matches!(app.panels.open.last(), Some(Panel::Playlists(_))));
    }

    #[test]
    fn the_song_menu_rejects_hidden_shortcuts_in_karaoke() {
        let mut app = app();
        app.game.session.karaoke = true;
        press(&mut app, &[KeyCode::F8, KeyCode::F2, KeyCode::F9]);
        assert!(app.panel_open() && !app.medley.enabled);
        app.modifiers = ModifiersState::CONTROL;
        press(&mut app, &[KeyCode::KeyM]);
        assert_eq!(app.game.state, AppState::Converter);
    }

    #[test]
    fn the_song_menu_uses_shoulders_to_move_and_start_to_confirm() {
        use crate::gamepad::tests::{press as button, KeysAgain};
        use rsing_platform::gamepad::Button;
        let _reset = KeysAgain;
        let mut app = app();
        button(&mut app, Button::Start);
        button(&mut app, Button::RightShoulder);
        assert_eq!(view(&app).selected, 1);
        button(&mut app, Button::LeftShoulder);
        button(&mut app, Button::North);
        assert!(app.settings.favourites.is_empty());
        assert_eq!(view(&app).selected, 0);
        let entries = app.panels.menu_entries();
        let playlist = entries.iter().position(|&e| e == Entry::Playlist).unwrap();
        for _ in 0..playlist {
            button(&mut app, Button::Down);
        }
        button(&mut app, Button::Start);
        assert!(matches!(app.panels.open.last(), Some(Panel::Playlists(_))));
        assert!(!app.medley.enabled);
    }

    #[test]
    fn keys_belong_to_the_menu_while_it_is_open() {
        let mut app = app();
        let before = selected(&app);
        app.mouse_action(Action::Command(Command::SongMenu));
        assert!(app.panel_open() && app.repeats(KeyCode::ArrowDown));
        write(&mut app, "xyz");
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::ArrowLeft]);
        assert!(app.panel_open());
        press(&mut app, &[KeyCode::F8]);
        assert!(!app.panel_open() && !app.repeats(KeyCode::ArrowDown));
        assert!(app.song_select.filter.is_empty());
        assert_eq!(selected(&app), before);
        assert_eq!(app.game.state, AppState::SongSelect);
        // It never lies over another screen.
        press(&mut app, &[KeyCode::F8]);
        app.game.state = AppState::MainMenu;
        app.poll_panels();
        app.game.state = AppState::SongSelect;
        assert!(!app.panel_open());
    }

    #[test]
    fn a_playlist_becomes_a_group_and_keeps_it_with_another_name() {
        let mut app = app();
        let song = selected(&app).unwrap();
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::Enter]);
        write(&mut app, "Party");
        press(&mut app, &[KeyCode::Enter]);
        assert!(!app.panel_open());
        assert_eq!(app.panels.lists.all()[0].songs.len(), 1);
        assert!(app.song_select.groups().any(|g| g.label() == "Party"));
        // Into the list, and to its song.
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::Enter]);
        assert!(!app.panel_open());
        assert_eq!(group(&app), "/playlist/Party");
        assert_eq!(selected(&app), Some(song));
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::F2]);
        write(&mut app, " 2");
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(group(&app), "/playlist/Party 2");
        // Only another spelling.
        press(&mut app, &[KeyCode::F2]);
        press(&mut app, &[KeyCode::Backspace; 7]);
        write(&mut app, "party 2");
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(app.panels.lists.all()[0].name, "party 2");
        assert_eq!(group(&app), "/playlist/party 2");
        // Without songs there is no group.
        press(&mut app, &[KeyCode::Enter]);
        assert!(!group(&app).starts_with("/playlist"));
        assert!(!app.panel_open());
        assert_eq!(app.game.state, AppState::SongSelect);
    }

    /// The names of the songs in a list.
    fn listed(app: &App, list: usize) -> Vec<&str> {
        let songs = app.panels.lists.all()[list].songs.iter();
        songs.map(|song| song.title.as_str()).collect()
    }

    fn told(app: &mut App) -> String {
        app.tools.toast.take().expect("a message").text
    }

    #[test]
    fn one_key_puts_song_after_song_into_the_list_and_takes_them_out() {
        let mut app = app();
        press(&mut app, &[KeyCode::F5]);
        // The first time it asks for a name, and nothing else.
        write(&mut app, "Party");
        press(&mut app, &[KeyCode::Enter]);
        assert!(!app.panel_open() && told(&mut app).contains("Party"));
        for _ in 0..2 {
            press(&mut app, &[KeyCode::ArrowRight, KeyCode::F5]);
            assert!(!app.panel_open() && told(&mut app).contains("Added"));
        }
        assert_eq!(listed(&app, 0).len(), 3);
        app.update_song_select(16.0);
        assert!(app.browsing.listed.there);
        // The button does the same.
        app.mouse_action(Action::Command(Command::Playlist));
        assert!(told(&mut app).contains("Taken out"));
        app.update_song_select(16.0);
        assert!(!app.browsing.listed.there);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("Party"));
        assert_eq!(listed(&app, 0).len(), 2);
        // The other key wants another list, and the first one means it from then on.
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, &[KeyCode::F5]);
        app.modifiers = ModifiersState::empty();
        assert!(app.panel_open());
        press(&mut app, &[KeyCode::ArrowDown, KeyCode::Enter]);
        write(&mut app, "Quiet");
        press(&mut app, &[KeyCode::Enter]);
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::F5]);
        assert_eq!((listed(&app, 0).len(), listed(&app, 1).len()), (2, 2));
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("Quiet"));
        // The key that opens the window closes it.
        app.modifiers = ModifiersState::SHIFT;
        press(&mut app, &[KeyCode::F5]);
        app.modifiers = ModifiersState::empty();
        press(&mut app, &[KeyCode::F5]);
        assert!(!app.panel_open());
        assert_eq!((listed(&app, 0).len(), listed(&app, 1).len()), (2, 2));
    }

    #[test]
    fn with_several_lists_and_none_used_the_key_asks_and_the_button_has_no_name() {
        let mut app = app();
        for name in ["A", "B"] {
            app.panels.lists.create(name).unwrap();
        }
        app.playlists_changed(None);
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.name, None);
        press(&mut app, &[KeyCode::F5]);
        assert!(app.panel_open());
        press(&mut app, &[KeyCode::ArrowDown, KeyCode::Enter]);
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("B"));
        assert!(app.browsing.listed.there);
    }

    #[test]
    fn a_song_in_several_playlists_names_them_all_and_leaves_only_one() {
        let mut app = app();
        for name in ["A", "B", "C"] {
            app.panels.lists.create(name).unwrap();
        }
        let song = app.song_select.selected(&app.game.library).unwrap();
        for list in [0, 2] {
            app.panels.lists.add(list, &app.game.library[song]);
        }
        app.playlists_changed(None);
        app.panels.recent = Some("C".into());
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.all, ["A", "C"]);
        press(&mut app, &[KeyCode::F5]);
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.all, ["A"]);
        assert!(!app.browsing.listed.there);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("C"));
        // Another song is in none of them.
        press(&mut app, &[KeyCode::ArrowRight]);
        app.update_song_select(16.0);
        assert!(app.browsing.listed.all.is_empty());
    }

    #[test]
    fn an_open_playlist_is_the_one_that_changes() {
        let mut app = app();
        for (name, songs) in [("A", 0..3), ("B", 5..6)] {
            let list = app.panels.lists.create(name).unwrap();
            for song in songs {
                app.panels.lists.add(list, &app.game.library[song]);
            }
        }
        app.playlists_changed(None);
        app.panels.recent = Some("B".into());
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("B"));
        // Outside of a playlist, Delete does nothing.
        press(&mut app, &[KeyCode::Delete]);
        assert!(app.tools.toast.is_none() && !app.panel_open());
        assert!(app.song_select.show_group(&app.game.library, "/playlist/A"));
        press(&mut app, &[KeyCode::Home, KeyCode::ArrowRight]);
        app.update_song_select(16.0);
        assert!(app.browsing.listed.there);
        press(&mut app, &[KeyCode::Delete]);
        app.update_song_select(16.0);
        assert_eq!(app.browsing.listed.name.as_deref(), Some("A"));
        assert_eq!(listed(&app, 0), ["Song 0", "Song 2"]);
        // The next song has its place.
        assert_eq!((group(&app), selected(&app)), ("/playlist/A", Some(2)));
        press(&mut app, &[KeyCode::F5]);
        assert_eq!(listed(&app, 0), ["Song 0"]);
        assert_eq!(listed(&app, 1), ["Song 5"]);
        // A search in it finds songs for it. There Delete is no danger.
        write(&mut app, "song 7");
        assert_eq!(selected(&app), Some(7));
        press(&mut app, &[KeyCode::Delete]);
        assert_eq!(listed(&app, 0), ["Song 0"]);
        press(&mut app, &[KeyCode::F5]);
        assert_eq!(listed(&app, 0), ["Song 0", "Song 7"]);
        assert_eq!(app.song_select.filter, "song 7");
        // The last song takes the group along.
        press(&mut app, &[KeyCode::F5, KeyCode::Escape]);
        app.song_select.show_group(&app.game.library, "/playlist/A");
        press(&mut app, &[KeyCode::Delete]);
        assert!(listed(&app, 0).is_empty() && !group(&app).starts_with("/playlist"));
        assert_eq!(app.game.state, AppState::SongSelect);
    }

    #[test]
    fn a_song_whose_chart_has_changed_leaves_the_playlist_at_once() {
        let mut app = app();
        let list = app.panels.lists.create("A").unwrap();
        for song in &app.game.library[..2] {
            app.panels.lists.add(list, song);
        }
        app.game.library[1].facts.key = "changed".into();
        app.playlists_changed(None);
        app.song_select.show_group(&app.game.library, "/playlist/A");
        press(&mut app, &[KeyCode::End, KeyCode::F5]);
        assert_eq!(listed(&app, 0), ["Song 0"]);
    }

    #[test]
    fn playlists_survive_a_restart() {
        let file = std::env::temp_dir().join(format!("rsing-lists-{}.json", std::process::id()));
        let mut app = app();
        app.panels.load(file.clone());
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::F3]);
        write(&mut app, "A");
        press(&mut app, &[KeyCode::Enter]);
        let mut again = Panels::default();
        again.load(file.clone());
        assert_eq!(again.lists.all(), app.panels.lists.all());
        assert_eq!(again.lists.all().len(), 1);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_playlist_file_that_cannot_be_read_or_written_is_told_once() {
        let dir = std::env::temp_dir().join(format!("rsing-trouble-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("playlists.json");
        let mut app = app();
        app.panels.load(file.clone());
        app.poll_panels();
        assert!(app.tools.toast.is_none(), "no file is no trouble");
        std::fs::write(&file, "{ damaged").unwrap();
        app.panels.load(file.clone());
        app.game.state = AppState::Splash;
        app.poll_panels();
        assert!(app.tools.toast.is_none(), "it waits for the menu");
        app.game.state = AppState::SongSelect;
        app.poll_panels();
        assert!(app.tools.toast.take().is_some());

        // Nothing can be written below a file.
        std::fs::write(&file, "").unwrap();
        for (path, told) in [
            (file.join("playlists.json"), true),
            (file.join("playlists.json"), false),
            (dir.join("good.json"), false),
            (file.join("playlists.json"), true),
        ] {
            app.panels.file = Some(path);
            app.playlists_changed(None);
            app.poll_panels();
            assert_eq!(app.tools.toast.take().is_some(), told);
        }
        for (path, told) in [
            (file.join("settings.json"), true),
            (file.join("settings.json"), false),
            (dir.join("settings.json"), false),
            (file.join("settings.json"), true),
        ] {
            app.settings_file = Some(path);
            app.save_settings();
            assert_eq!(app.tools.toast.take().is_some(), told);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_playlist_that_cannot_be_shown_says_why() {
        let mut app = app();
        let list = app.panels.lists.create("Old").unwrap();
        app.playlists_changed(None);
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::Enter]);
        assert!(app.panel_open() && view(&app).alert, "nothing in it");
        let elsewhere = b"Nobody : Nothing\n";
        let imported = rsing_library::playlists::read_upl(elsewhere, "Far", &app.game.library);
        app.panels.lists.delete(list);
        app.panels.lists.insert(imported.list);
        app.playlists_changed(None);
        app.panels.close();
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(!view(&app).alert);
        press(&mut app, &[KeyCode::Enter]);
        assert!(
            app.panel_open() && view(&app).alert,
            "nothing in the library"
        );
    }

    #[test]
    fn a_group_fills_a_medley_and_escape_leads_back() {
        let mut app = app();
        while group(&app) != "Rock" {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        choose(&mut app, Entry::GroupMedley);
        assert!(app.medley.enabled && app.song_select.medley_only);
        assert_eq!(app.game.state, AppState::SongSelect);
        let mut queue = app.medley.queue.clone();
        queue.sort();
        assert_eq!(queue, [1, 3, 5, 7, 9]);
        app.update_song_select(16.0);
        // Another song follows from the menu, without a round of its own.
        let next = selected(&app).unwrap();
        choose(&mut app, Entry::Queue);
        assert_eq!(app.medley.queue.last(), Some(&next));
        press(&mut app, &[KeyCode::Escape]);
        app.update_song_select(16.0);
        assert!(!app.medley.enabled && !app.song_select.medley_only);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(group(&app), "Rock", "where the medley began");
    }

    #[test]
    fn f2_sings_five_random_songs_of_those_that_are_shown() {
        let mut first = std::collections::HashSet::new();
        let mut app = app();
        while group(&app) != "Rock" {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        let selected_song = selected(&app);
        for _ in 0..40 {
            press(&mut app, &[KeyCode::F2]);
            assert_eq!(app.game.state, AppState::Countdown);
            assert_eq!(app.medley.total, 5);
            let song = app.game.session.song_index.unwrap();
            let mut songs = vec![song];
            songs.extend(&app.medley.remaining);
            songs.sort();
            assert_eq!(songs, [1, 3, 5, 7, 9], "each of them once");
            first.insert(song);
            // Leaving it leads back to the same place in the list.
            press(&mut app, &[KeyCode::Escape]);
            assert_eq!(app.game.state, AppState::SongSelect);
            app.update_song_select(16.0);
            assert!(!app.medley.enabled && !app.song_select.medley_only);
            assert_eq!((group(&app), selected(&app)), ("Rock", selected_song));
        }
        assert_eq!(first.len(), 5, "the selected song has no advantage");
    }

    #[test]
    fn a_quick_medley_follows_the_search_and_the_wish_for_tags() {
        let mut app = app();
        while app.song_select.visible_indices().len() < 10 {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        let mut drawn = std::collections::HashSet::new();
        for _ in 0..30 {
            press(&mut app, &[KeyCode::F2]);
            assert_eq!(app.medley.total, 5, "of nine songs that suit it");
            drawn.insert(app.game.session.song_index.unwrap());
            drawn.extend(&app.medley.remaining);
            press(&mut app, &[KeyCode::Escape]);
        }
        assert_eq!(drawn.len(), 9, "never the one without an excerpt");
        write(&mut app, "Song 7");
        press(&mut app, &[KeyCode::F2]);
        assert_eq!(
            (app.medley.total, app.game.session.song_index),
            (1, Some(7))
        );
        press(&mut app, &[KeyCode::Escape]);
        app.update_song_select(16.0);
        assert_eq!(app.song_select.filter, "Song 7", "for another five");
        // The excerpt of this song was found by the game.
        press(&mut app, &[KeyCode::Escape]);
        write(&mut app, "Song 4");
        app.settings.medley_tagged = true;
        for key in [KeyCode::F2, KeyCode::F9] {
            press(&mut app, &[key]);
            assert!(app.tools.toast.take().is_some() && !app.medley.enabled);
            assert_eq!(app.game.state, AppState::SongSelect);
        }
    }

    #[test]
    fn a_quick_medley_that_ends_or_fails_leads_back_to_the_songs() {
        let mut app = app();
        choose(&mut app, Entry::QuickMedley);
        assert!(app.medley.enabled);
        app.medley.error = Some("Medley unavailable. Choose another song or retry.");
        app.prepare_medley();
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(!app.medley.enabled && app.medley.error.is_none());
        assert!(app.tools.toast.take().is_some(), "it says why");
        press(&mut app, &[KeyCode::F2]);
        app.leave_medley(None, false);
        assert!(app.tools.toast.is_none(), "nobody asks who leaves");
        press(&mut app, &[KeyCode::F2]);
        app.game.state = AppState::Results;
        app.leave_results(rsing_ui::results::NextStep::Songs);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(!app.medley.enabled);
        // A medley of the medley page still ends there.
        app.open_medley();
        app.start_medley_round(vec![1, 3]);
        app.game.state = AppState::Results;
        app.leave_results(rsing_ui::results::NextStep::Songs);
        assert_eq!(app.game.state, AppState::Medley);
    }

    #[test]
    fn f9_begins_a_list_and_then_sings_it() {
        let mut app = app();
        while group(&app) != "Rock" {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        let song = selected(&app).unwrap();
        press(&mut app, &[KeyCode::F9]);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(app.medley.queue, [song]);
        app.update_song_select(16.0);
        let next = selected(&app).unwrap();
        press(&mut app, &[KeyCode::Enter, KeyCode::F2]);
        assert_eq!(app.medley.queue, [song, next], "nothing is drawn here");
        press(&mut app, &[KeyCode::F9]);
        assert_eq!(app.game.state, AppState::Countdown);
    }

    #[test]
    fn a_medley_from_a_playlist_keeps_its_order_and_the_wish_for_tags() {
        for (tagged, expected) in [(false, vec![7, 2, 5]), (true, vec![7, 5])] {
            let mut app = app();
            app.settings.medley_tagged = tagged;
            let list = app.panels.lists.create("Mix").unwrap();
            for song in [7, 2, 0, 5] {
                app.panels.lists.add(list, &app.game.library[song]);
            }
            choose(&mut app, Entry::Playlist);
            press(&mut app, &[KeyCode::F9]);
            assert_eq!(app.medley.queue, expected);
            assert!(!app.panel_open());
        }
        let mut app = app();
        let list = app.panels.lists.create("Nothing").unwrap();
        app.panels.lists.add(list, &app.game.library[0]);
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::F9]);
        assert!(app.panel_open() && view(&app).alert && !app.medley.enabled);
    }

    #[test]
    fn singing_together_asks_for_the_singers_and_then_counts_in() {
        let mut app = app();
        press(&mut app, &[KeyCode::ArrowRight]);
        let song = selected(&app).unwrap();
        choose(&mut app, Entry::Together);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        assert!(app.player_select.num_players > 1);
        app.player_select.num_players = 2;
        app.change_setup_count(-1);
        assert_eq!(app.player_select.num_players, app.player_select.max_players);
        app.change_setup_count(1);
        assert_eq!(app.player_select.num_players, 2);
        app.game.confirm_players(vec!["Ann".into(), "Bob".into()]);
        app.sing_chosen_song();
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.session.song_index, Some(song));
        assert!(app.sings_together());
        assert!(!app.settings.singing.sing_together);
        app.game.select_song(song);
        assert!(!app.sings_together());
        // The next round is chosen in the list again.
        app.game.confirm_players(vec!["Ann".into()]);
        app.sing_chosen_song();
        assert_eq!(app.game.state, AppState::SongSelect);
        choose(&mut app, Entry::Together);
        app.start_sing();
        assert!(app.panels.next_song.is_none());
    }

    #[test]
    fn whoever_does_not_sing_together_is_back_at_the_song() {
        let mut app = app();
        while group(&app) != "Rock" {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        press(&mut app, &[KeyCode::ArrowRight]);
        app.update_song_select(16.0);
        let song = selected(&app);
        for button in [false, true] {
            choose(&mut app, Entry::Together);
            app.update_song_select(16.0);
            if button {
                app.player_select.focus = app.player_select.start_focus() + 1;
                press(&mut app, &[KeyCode::Enter]);
            } else {
                press(&mut app, &[KeyCode::Escape]);
            }
            assert_eq!(app.game.state, AppState::SongSelect);
            assert!(app.panels.next_song.is_none());
            app.update_song_select(16.0);
            assert_eq!((group(&app), selected(&app)), ("Rock", song));
        }
        // From there it goes on as always.
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::SingMenu);
    }

    #[test]
    fn a_playlist_file_is_read_and_written() {
        let folder = std::env::temp_dir().join(format!("rsing-upl-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("import.upl");
        std::fs::write(&file, "#Name: Old\nBand : Song 3\nNobody : Nothing\n").unwrap();
        let mut app = app();
        choose(&mut app, Entry::Playlist);
        press(&mut app, &[KeyCode::F4]);
        settle(&mut app);
        app.file_chosen(Wanted::Playlist, None, file);
        settle(&mut app);
        let list: &Playlist = &app.panels.lists.all()[0];
        assert_eq!((list.name.as_str(), list.songs.len()), ("Old", 2));
        assert!(view(&app).alert);
        assert!(app.song_select.groups().any(|g| g.label() == "Old"));

        press(&mut app, &[KeyCode::F7]);
        app.file_chosen(Wanted::ExportFolder, Some(0), folder.clone());
        settle(&mut app);
        let written = std::fs::read_to_string(folder.join("Old.upl")).unwrap();
        assert!(written.contains("Band : Song 3") && written.contains("Nobody : Nothing"));
        // A file without songs changes nothing.
        let empty = folder.join("empty.upl");
        std::fs::write(&empty, "no list").unwrap();
        press(&mut app, &[KeyCode::F4]);
        app.file_chosen(Wanted::Playlist, None, empty);
        settle(&mut app);
        assert_eq!(app.panels.lists.all().len(), 1);
        std::fs::remove_dir_all(folder).unwrap();
    }

    /// Poll until something is true.
    fn wait(app: &mut App, what: &str, done: impl Fn(&App) -> bool) {
        for _ in 0..1000 {
            app.poll_statistics();
            app.poll_panels();
            if done(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("{what}");
    }

    #[test]
    fn a_file_of_ultrastar_that_is_dropped_is_imported_and_written_again() {
        use rsing_library::stats::{worker::Worker, Finish, Score, Start, Store, View};
        let folder = tempfile::tempdir().unwrap();
        // This game writes such files itself.
        let mut store = Store::memory().unwrap();
        let chart = "#TITLE:Song 1\n#ARTIST:Band\n#BPM:120\n: 0 4 0 One\nE\n";
        let start = Start {
            id: "round".into(),
            song: rsing_format::parse_song(chart),
            category: String::new(),
            players: vec![Person::guest("Ada".into())],
            difficulties: vec!["easy".into()],
            parts: vec![0],
            mode: "sing".into(),
            started: 100,
        };
        store.start(&start).unwrap();
        let finish = Finish {
            id: "round".into(),
            ended: 200,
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
        let (file, _) = store.export_into(folder.path()).unwrap();

        let mut app = App::from_library(library(), Settings::default(), theme_catalog());
        app.statistics.worker = Some(Worker::open(None));
        wait(&mut app, "ready", |app| {
            app.statistics.worker.as_ref().unwrap().saved()
        });
        // In the song selection it could only disturb.
        app.game.state = AppState::SongSelect;
        app.dropped(file.clone());
        assert!(!app.panel_open());
        // The main menu takes it, and so do its pages.
        for state in [AppState::MainMenu, AppState::SingMenu, AppState::PartyMenu] {
            app.panels.open.clear();
            app.game.state = state;
            app.dropped(file.clone());
            assert_eq!(app.game.state, AppState::Settings, "{state:?}");
            assert!(app.panel_open(), "{state:?}");
        }
        let plan = |app: &App| match app.panels.open.last() {
            Some(Panel::UltraStar(panel)) => panel.view(app.statistics.imported).count,
            _ => 0,
        };
        // The import itself and one singer.
        wait(&mut app, "the preview", |app| plan(app) == 2);
        app.key_down(KeyCode::Enter, None);
        wait(&mut app, "the import", |app| {
            app.statistics.imported.all == 1
        });
        assert_eq!(app.statistics.imported.without_song, 0);
        assert!(app.statistics.ui.imported);
        // The end of it leads to the results.
        wait(&mut app, "the last page", |app| plan(app) == 2);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Stats);
        assert!(!app.panel_open());
        wait(&mut app, "the results", |app| {
            app.statistics.ui.page.total == 1
        });
        assert_eq!(app.statistics.ui.query.view, View::Imported);
        // The statistics open the same dialog.
        app.statistics.ui.focus = rsing_ui::stats::ULTRASTAR;
        app.key_down(KeyCode::Enter, None);
        assert_eq!((app.game.state, plan(&app)), (AppState::Stats, 3));

        app.key_down(KeyCode::ArrowDown, None);
        app.key_down(KeyCode::Enter, None);
        let to = folder.path().to_path_buf();
        app.file_chosen(Wanted::UltraStarFolder, None, to.clone());
        // It ends with a page of its own that names the file.
        wait(&mut app, "the export", |app| plan(app) == 1);
        assert!(to.join("Ultrastar (2).db").exists());
        let Some(Panel::UltraStar(panel)) = app.panels.open.last() else {
            panic!("the dialog is gone");
        };
        let view = panel.view(app.statistics.imported);
        assert!(!view.alert && view.note.contains("Ultrastar (2).db"));
        app.key_down(KeyCode::Enter, None);
        assert_eq!((app.game.state, app.panel_open()), (AppState::Stats, false));

        let strange = to.join("strange.DB");
        std::fs::write(&strange, "no database").unwrap();
        app.dropped(strange);
        wait(&mut app, "the refusal", |app| plan(app) == 3);
        let around = Surroundings {
            library: &[],
            root: Path::new(""),
            folders: &[],
            reading: false,
            imported: app.statistics.imported,
        };
        let view = app.panels.view(&around).unwrap();
        assert!(view.alert, "{}", view.note);
        app.key_down(KeyCode::Escape, None);
        assert!(!app.panel_open());
    }

    #[test]
    fn song_folders_are_added_once_and_taken_away() {
        let mut app = app();
        app.game.state = AppState::Settings;
        app.settings_page
            .focus(rsing_ui::settings_page::Row::SongFolders);
        press(&mut app, &[KeyCode::Enter]);
        assert_eq!(view(&app).count, 2);
        for _ in 0..2 {
            press(&mut app, &[KeyCode::F3]);
            app.file_chosen(Wanted::SongFolder, None, "/srv/more".into());
        }
        assert_eq!(app.settings.song_folders, ["/srv/more"]);
        assert!(view(&app).alert, "it is there already");
        // The main folder stays.
        press(&mut app, &[KeyCode::Home, KeyCode::Delete]);
        assert_eq!(app.settings.song_folders.len(), 1);
        press(&mut app, &[KeyCode::ArrowDown, KeyCode::Delete]);
        assert!(app.settings.song_folders.is_empty());
        press(&mut app, &[KeyCode::Escape]);
        assert!(!app.panel_open());
        assert_eq!(app.game.state, AppState::Settings);
    }

    #[test]
    fn every_song_folder_is_still_there_after_a_restart() {
        let file = std::env::temp_dir().join(format!("rsing-folders-{}.json", std::process::id()));
        let mut app = app();
        app.settings_file = Some(file.clone());
        for n in 0..40 {
            app.add_song_folder(format!("/srv/{n}").into());
        }
        let restarted = rsing_library::load_settings(Some(&file));
        assert_eq!(restarted.song_folders.len(), 40);
        assert_eq!(restarted.song_folders, app.settings.song_folders);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn a_folder_dropped_on_the_song_folders_is_added_there() {
        let folder = std::env::temp_dir().join(format!("rsing-drop-{}", std::process::id()));
        let (one, two) = (folder.join("one"), folder.join("two"));
        for folder in [&one, &two] {
            std::fs::create_dir_all(folder).unwrap();
        }
        let mut app = app();
        app.game.state = AppState::Settings;
        app.open_song_folders();
        app.dropped(one.clone());
        // Also while a folder is being chosen for the list.
        press(&mut app, &[KeyCode::F3]);
        app.dropped(two.clone());
        let expected = [&one, &two].map(|folder| folder.to_str().unwrap());
        assert_eq!(app.settings.song_folders, expected);
        assert!(!view(&app).alert);
        assert_eq!(view(&app).count, 4);
        app.dropped(one);
        assert!(view(&app).alert, "it is there already");
        // The other lists have no use for a folder.
        press(&mut app, &[KeyCode::Escape]);
        app.open_skipped_songs();
        app.dropped(two);
        assert_eq!(app.settings.song_folders.len(), 2);
        assert_eq!(app.settings.output_folder, "");
        std::fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn a_changed_chart_keeps_its_place_in_a_list() {
        let mut app = app();
        for i in 1..3 {
            app.game.library[i].folder = format!("folder {i}").into();
        }
        let list = app.panels.lists.create("Mix").unwrap();
        for song in 1..3 {
            app.panels.lists.add(list, &app.game.library[song]);
            app.game.library[song].facts.key = format!("new {song}");
        }
        let skipped = |path: &str, reason| SkippedSong {
            path: path.into(),
            reason,
        };
        let listed = |app: &App| {
            let list = &app.panels.lists.all()[0];
            [1, 2].map(|song| list.position(&app.game.library[song]))
        };
        // The old chart may be on a disk that is not connected.
        app.panels.skipped = vec![skipped("/disk", SkipReason::FolderMissing)];
        app.panels.library_changed(&app.game.library);
        assert_eq!(listed(&app), [None, None]);
        // Or it is the one that was left out of its folder.
        let other = SkipReason::OtherChart("song.txt".into());
        app.panels.skipped = vec![skipped("folder 1/old.txt", other)];
        app.panels.library_changed(&app.game.library);
        assert_eq!(listed(&app), [None, Some(1)]);
        app.panels.skipped.clear();
        app.panels.library_changed(&app.game.library);
        assert_eq!(listed(&app), [Some(0), Some(1)]);
        assert_eq!(app.panels.lists.all()[0].songs.len(), 2);
    }

    #[test]
    fn another_library_closes_only_what_points_into_the_old_one() {
        let mut app = app();
        choose(&mut app, Entry::Playlist);
        app.panels.library_changed(&app.game.library);
        assert!(!app.panel_open());

        app.game.state = AppState::Settings;
        app.panels.skipped = vec![SkippedSong {
            path: "Pop/song.txt".into(),
            reason: SkipReason::Unreadable,
        }];
        app.open_skipped_songs();
        assert_eq!(view(&app).lines[0].text, "Pop / song.txt");
        app.panels.skipped.clear();
        app.panels.library_changed(&app.game.library);
        assert!(app.panel_open());
        assert_eq!(view(&app).count, 0);
    }

    #[test]
    fn the_ranking_opens_from_the_results_and_from_the_menu() {
        let mut app = app();
        app.mouse_action(Action::Ranking);
        assert_eq!(view(&app).empty, tr("Loading…"));
        let mut lists = Ranking::default();
        lists[0][2] = ["Kim", "Sam"]
            .map(|name| Ranked {
                name: name.into(),
                ..Default::default()
            })
            .to_vec();
        app.show_ranking(Ok(Box::new(lists)));
        // A click on a row only selects it.
        press(&mut app, &[KeyCode::ArrowLeft]);
        app.mouse_action(Action::Panel(Target::Row(1)));
        assert_eq!((view(&app).count, view(&app).selected), (2, 1));
        press(&mut app, &[KeyCode::Escape]);
        assert!(!app.panel_open());
        assert_eq!(app.game.state, AppState::SongSelect);
        // An answer that comes too late opens nothing.
        app.show_ranking(Err("late".into()));
        assert!(!app.panel_open());

        // It begins at the difficulty of the first singer.
        app.settings.difficulty = "hard".into();
        choose(&mut app, Entry::Ranking);
        assert!(view(&app).note.ends_with(tr("hard")), "{}", view(&app).note);
        app.show_ranking(Err("damaged".into()));
        assert_eq!(view(&app).count, 0);
        // There is nothing about a song where there is none.
        press(&mut app, &[KeyCode::Escape]);
        app.game.state = AppState::MainMenu;
        app.mouse_action(Action::Ranking);
        assert!(!app.panel_open());
    }

    /// Wait until the statistics have written and answered everything.
    fn answered(app: &mut App) {
        for _ in 0..500 {
            app.poll_statistics();
            let written = app.statistics.worker.as_ref().is_some_and(|w| w.saved());
            let waits =
                app.statistics.ui.loading || app.panel_open() && view(app).empty == tr("Loading…");
            if written && !waits {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("the statistics do not answer");
    }

    #[test]
    fn results_are_deleted_from_the_statistics_after_a_question() {
        use rsing_library::stats::{Finish, Person, Score, Start, View as Page};
        let mut app = app();
        app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(None));
        for (id, points) in [("a", [5000, 6000]), ("b", [7000, 8000])] {
            let start = Start {
                id: id.into(),
                song: rsing_format::parse_song(
                    "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 One\nE\n",
                ),
                category: "Pop".into(),
                difficulties: vec!["easy".into(); 2],
                parts: vec![0; 2],
                players: ["Kim", "Sam"]
                    .map(|name| Person::guest(name.into()))
                    .to_vec(),
                mode: "sing".into(),
                started: 100,
            };
            let score = |score| Score {
                counted: true,
                score,
                hit: 1,
                scored: 1,
                streak: 1,
            };
            let finish = Finish {
                id: id.into(),
                ended: 1_700_000_000,
                status: "completed".into(),
                difficulties: vec!["easy".into(); 2],
                changed: false,
                scores: points.map(score).to_vec(),
                contest: None,
            };
            app.statistics.write(Write::Start(Box::new(start)));
            app.statistics.write(Write::Finish(Box::new(finish)));
        }
        app.open_stats();
        app.statistics.ui.show(Page::History);
        answered(&mut app);
        app.refresh_stats();
        answered(&mut app);
        assert_eq!(app.statistics.ui.page.total, 4);

        // Into one round, and there with the mouse to the second singer.
        app.mouse_action(Action::Stats(7, 0));
        answered(&mut app);
        assert_eq!(app.statistics.ui.query.view, Page::Attempt);
        app.mouse_action(Action::Stats(7, 1));
        let name = app.statistics.ui.page.rows[1].cells[0].text();
        app.mouse_action(Action::Stats(rsing_ui::stats::ERASE, 0));
        answered(&mut app);
        assert!(view(&app).note.starts_with(&name), "{}", view(&app).note);
        assert_eq!(view(&app).count, 5);
        assert_eq!(app.panels.help(AppState::Stats).unwrap().0, "statistics");
        // Two clicks select and open the question, two more delete.
        for row in [0, 1, 1] {
            app.mouse_action(Action::Panel(Target::Row(row)));
        }
        assert!(app.panel_open());
        answered(&mut app);
        assert!(!app.panel_open());
        assert_eq!(
            app.tools.toast.take().unwrap().text,
            tr("1 result was deleted.")
        );
        assert_eq!(app.statistics.ui.page.total, 1);

        // The last singer of the round: its page has nothing left and closes.
        let confirmed = [KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Enter];
        app.stats_key(KeyCode::Delete, None);
        answered(&mut app);
        press(&mut app, &confirmed);
        answered(&mut app);
        app.poll_statistics();
        answered(&mut app);
        assert_eq!(app.statistics.ui.query.view, Page::History);
        assert_eq!(app.statistics.ui.page.total, 2);

        // All that is left. Cancel is chosen first, and Escape leaves everything.
        app.stats_key(KeyCode::Delete, None);
        answered(&mut app);
        press(&mut app, &[KeyCode::End, KeyCode::Enter, KeyCode::Enter]);
        assert_eq!(view(&app).count, 5);
        press(&mut app, &confirmed);
        answered(&mut app);
        assert_eq!(app.statistics.ui.page.total, 0);
        app.stats_key(KeyCode::Delete, None);
        answered(&mut app);
        assert_eq!(view(&app).count, 0);
        press(&mut app, &[KeyCode::Escape]);
        assert!(!app.panel_open() && app.game.state == AppState::Stats);
    }

    #[test]
    fn results_stay_while_the_statistics_cannot_be_written() {
        let mut app = app();
        app.statistics.worker = None;
        app.open_stats();
        app.stats_key(KeyCode::Delete, None);
        assert_eq!(
            view(&app).empty,
            tr("Statistics unavailable. Retry saving.")
        );
        app.show_erasable(Ok(Erasable {
            choices: vec![(Erase::All, 3)],
            ..Default::default()
        }));
        press(
            &mut app,
            &[KeyCode::Enter, KeyCode::ArrowDown, KeyCode::Enter],
        );
        assert!(view(&app).alert);
        assert_eq!(view(&app).note, tr("The results could not be deleted."));
        // Somebody has left the dialog before the answer came.
        press(&mut app, &[KeyCode::Escape]);
        app.results_erased(Err(EraseError::NoCopy("full".into())));
        let said = app.tools.toast.take().unwrap().text;
        assert!(said.starts_with(tr(
            "Nothing was deleted, because the copy of the statistics could not be written."
        )));
    }

    #[test]
    fn the_page_about_a_song_file_leads_back_to_the_list() {
        let mut app = app();
        choose(&mut app, Entry::CheckFile);
        assert_eq!(app.game.state, AppState::ChartCheck);
        assert!(!app.panel_open());
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(!app.panel_open());
    }

    /// A file of UltraStar with one result for a song of [`library`].
    fn one_result(folder: &Path) -> PathBuf {
        use rsing_library::stats::{ultrastar::Source, Store};
        let found = ultrastar::Found {
            artist: "Band".into(),
            title: "Song 1".into(),
            track: 0,
            difficulty: "easy",
            name: "Ada".into(),
            score: 5000,
            clock: 1_768_478_400,
            repeat: 0,
        };
        let source = Source {
            scores: vec![found],
            unusable: 0,
        };
        let mut store = Store::memory().unwrap();
        let import = Preview::new(source, &SongNames::default());
        store
            .import(&import.import(Default::default(), []))
            .unwrap();
        store.export_into(folder).unwrap().0
    }

    fn rows_of_dialog(app: &App) -> usize {
        match app.panels.open.last() {
            Some(Panel::UltraStar(panel)) => panel.view(app.statistics.imported).count,
            _ => 0,
        }
    }

    #[test]
    fn a_library_that_comes_during_an_import_gets_its_results() {
        use rsing_library::stats::worker::Worker;
        let folder = tempfile::tempdir().unwrap();
        let file = one_result(folder.path());
        let mut app = App::from_library(Vec::new(), Settings::default(), theme_catalog());
        app.statistics.worker = Some(Worker::open(None));
        app.game.state = AppState::MainMenu;
        app.dropped(file);
        wait(&mut app, "the preview", |app| rows_of_dialog(app) == 2);
        // The answers are still being given, and now the songs are there.
        app.game.library = library();
        app.connect_imports();
        app.key_down(KeyCode::Enter, None);
        wait(&mut app, "the import", |app| {
            app.statistics.imported.all == 1 && rows_of_dialog(app) == 2
        });
        // The song is found right after the import, and the numbers follow.
        wait(&mut app, "its song", |app| {
            app.statistics.imported.without_song == 0
        });
    }

    #[test]
    fn a_database_that_fails_does_not_let_the_dialog_wait() {
        use rsing_library::stats::worker::Worker;
        let folder = tempfile::tempdir().unwrap();
        let file = one_result(folder.path());
        let mut app = App::from_library(library(), Settings::default(), theme_catalog());
        app.statistics.worker = Some(Worker::open(None));
        app.game.state = AppState::MainMenu;
        app.dropped(file);
        wait(&mut app, "the preview", |app| rows_of_dialog(app) == 2);
        app.statistics.worker.as_mut().unwrap().error = Some("disk I/O error".into());
        app.key_down(KeyCode::Enter, None);
        let Some(Panel::UltraStar(panel)) = app.panels.open.last() else {
            panic!("the dialog is gone");
        };
        let view = panel.view(app.statistics.imported);
        assert!(view.alert && view.note == tr("The results could not be saved."));
    }
}
