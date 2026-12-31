//! The songs are read again while the game runs. What refers to a song goes along to its
//! new place, and the songs of a folder that cannot be read stay.

use std::collections::HashSet;

use rsing_library::scanner::{SkipReason, SkippedSong};
use rsing_library::{Library, NewPlaces, SongIndexEntry};

use super::*;

const READING: &str = "Loading songs…";

impl App {
    /// Ctrl+R in the song selection, on a Mac also Cmd+R.
    pub(super) fn reads_songs(&self, key: KeyCode) -> bool {
        let held =
            self.modifiers.control_key() || cfg!(target_os = "macos") && self.modifiers.super_key();
        let listed = self.game.state == AppState::SongSelect && !self.jukebox.on();
        key == KeyCode::KeyR
            && held
            && listed
            && (!self.panel_open() || self.panels.active_song_menu().is_some())
            && self.help.is_none()
    }

    /// Somebody wants the songs of now. A reading that runs already is as good.
    pub(super) fn ask_for_songs(&mut self) {
        if self.library_reading.is_none() {
            self.read_library_again();
        }
        self.library_asked = true;
        self.tools.say(tr(READING).into(), false);
    }

    /// The reading goes on: so does the message.
    pub(super) fn still_reading(&mut self) {
        if self.library_asked {
            self.tools.keep_saying(tr(READING));
        }
    }

    /// The thread is gone without an answer. Everything stays as it is.
    pub(super) fn songs_unread(&mut self) {
        eprintln!("[rsing] the library could not be read");
        self.library_asked = false;
        let text = tr("The songs could not be read. The list stays as it is.");
        self.tools.say(text.into(), true);
    }

    /// Exchange the songs. Whatever knows one by its place in the library follows it.
    pub(super) fn exchange_songs(&mut self, mut library: Library) {
        let asked = std::mem::take(&mut self.library_asked);
        let lost = keep_lost_songs(&self.game.library, &mut library);
        let before = std::mem::replace(&mut self.game.library, library.songs);
        self.panels.skipped = library.skipped;
        let (songs, folder) = (&self.game.library, lost.first());
        let added = if before.is_empty() {
            self.song_select = self.song_select.for_library(songs);
            self.medley.queue.clear();
            songs.len()
        } else {
            let places = NewPlaces::new(&before, songs);
            self.song_select.follow(songs, |song| places.of(song));
            let queue = std::mem::take(&mut self.medley.queue);
            let queue: Vec<_> = queue.into_iter().filter_map(|i| places.of(i)).collect();
            rsing_ui::medley_queue::add_to_queue(&mut self.medley.queue, &queue);
            places.added
        };
        if let Some((folder, songs)) = folder.filter(|(_, songs)| asked || *songs > 0) {
            let path = rsing_platform::config::display_path(folder);
            let mut text = message("The folder {path} cannot be read.", &[("path", path)]);
            if *songs > 0 {
                text = format!("{text} {}", tr("Its songs stay in the list."));
            }
            self.tools.say(text, true);
        } else if asked || !before.is_empty() && folder.is_none() {
            let args = [("n", songs.len().to_string()), ("new", added.to_string())];
            let text = message("Songs read: {n}, new ones: {new}", &args);
            self.tools.say(text, false);
        }
        self.browsing.open_again();
    }
}

/// The folders that cannot be read now, and how many of their songs were there before.
/// These go behind the others: everything else that was read knows them by their places.
fn keep_lost_songs(before: &[SongIndexEntry], library: &mut Library) -> Vec<(PathBuf, usize)> {
    let missing = |skipped: &&SkippedSong| skipped.reason == SkipReason::FolderMissing;
    let missing = library.skipped.iter().filter(missing);
    let mut folders: Vec<_> = missing.map(|folder| (folder.path.clone(), 0)).collect();
    if folders.is_empty() {
        return folders;
    }
    let read = library.songs.iter().map(|song| song.txt_path.clone());
    let read: HashSet<PathBuf> = read.collect();
    for song in before {
        let mut from = folders.iter_mut();
        let from = from.find(|(folder, _)| song.txt_path.starts_with(folder));
        if let Some((_, songs)) = from.filter(|_| !read.contains(&song.txt_path)) {
            library.songs.push(song.clone());
            *songs += 1;
        }
    }
    // The first one is told, so begin with one that matters.
    folders.sort_by_key(|(_, songs)| *songs == 0);
    folders
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::Settings;
    use std::path::Path;

    /// A folder that the scanner takes as a song.
    fn song(root: &Path, group: &str, title: &str) {
        let folder = root.join(group).join(title);
        std::fs::create_dir_all(&folder).unwrap();
        let chart = format!("#TITLE:{title}\n#ARTIST:{title}\n#MP3:a.wav\n#BPM:200\n: 0 4 0 {title}\n: 8 4 2 la\nE\n");
        std::fs::write(folder.join("song.txt"), chart).unwrap();
        std::fs::write(folder.join("a.wav"), "sound").unwrap();
    }

    /// The game with these folders, and with the songs in them.
    fn app(root: &Path, more: &[&Path]) -> App {
        let themes = Path::new("/nonexistent-rsing-test-themes");
        let themes = rsing_render::ThemeCatalog::from_dir(themes);
        let settings = Settings {
            song_folders: more.iter().map(|root| root.display().to_string()).collect(),
            ..Default::default()
        };
        let mut app = App::from_library(Vec::new(), settings, themes);
        app.library_root = root.to_path_buf();
        app.game.state = AppState::SongSelect;
        app.read_library_again();
        read(&mut app);
        assert!(app.tools.toast.is_none(), "nobody has asked");
        app
    }

    /// Wait for the songs.
    fn read(app: &mut App) {
        for _ in 0..2000 {
            app.poll_library();
            app.update_song_select(16.0);
            if app.library_reading.is_none() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the songs do not arrive");
    }

    fn select(app: &mut App, title: &str) {
        let songs = &app.game.library;
        let wanted = songs.iter().position(|song| song.title == title);
        while app.song_select.selected(songs) != wanted {
            app.song_select.move_cursor(1, songs);
        }
    }

    fn selected(app: &App) -> &str {
        let index = app.song_select.selected(&app.game.library).unwrap();
        &app.game.library[index].title
    }

    fn said(app: &App) -> &str {
        app.tools.toast.as_ref().map_or("", |toast| &toast.text)
    }

    fn ctrl_r(app: &mut App) {
        app.modifiers = ModifiersState::CONTROL;
        app.key_down(KeyCode::KeyR, Some('r'));
        app.modifiers = ModifiersState::empty();
    }

    #[test]
    fn new_songs_arrive_and_selection_and_medley_stay() {
        let root = tempfile::tempdir().unwrap();
        for title in ["Bees", "Cats", "Dogs", "Emus"] {
            song(root.path(), "Pop", title);
        }
        song(root.path(), "Rock", "Fish");
        let mut app = app(root.path(), &[]);
        assert_eq!(app.game.library.len(), 5);
        select(&mut app, "Dogs");
        let place = |app: &App, title: &str| {
            let mut songs = app.game.library.iter();
            songs.position(|song| song.title == title).unwrap()
        };
        app.medley.queue = vec![
            place(&app, "Emus"),
            place(&app, "Bees"),
            place(&app, "Cats"),
        ];

        // One in front, one that moves, and one that goes.
        song(root.path(), "Pop", "Ants");
        let pop = root.path().join("Pop");
        std::fs::rename(pop.join("Emus"), root.path().join("Rock").join("Emus")).unwrap();
        std::fs::remove_dir_all(pop.join("Bees")).unwrap();
        ctrl_r(&mut app);
        assert_eq!(app.song_select.filter, "", "it is no letter for the search");
        assert_eq!(said(&app), "Loading songs…");
        assert!(app.library_reading.is_some());
        assert_eq!(selected(&app), "Dogs", "the songs of now stay meanwhile");
        // Impatience does no harm.
        ctrl_r(&mut app);
        read(&mut app);
        assert_eq!(said(&app), "Songs read: 5, new ones: 1");
        assert_eq!(selected(&app), "Dogs");
        let queue = app.medley.queue.iter();
        let queue: Vec<_> = queue.map(|&i| &*app.game.library[i].title).collect();
        assert_eq!(queue, ["Emus", "Cats"]);

        // A search goes on, and a song that is gone makes room for the next one.
        app.key_down(KeyCode::KeyC, Some('s'));
        select(&mut app, "Dogs");
        std::fs::remove_dir_all(pop.join("Dogs")).unwrap();
        ctrl_r(&mut app);
        read(&mut app);
        assert_eq!(app.song_select.filter, "s");
        assert_eq!(said(&app), "Songs read: 4, new ones: 0");
        assert_ne!(selected(&app), "Dogs");
    }

    /// Its queue knows the songs by their places, so new ones wait for its end.
    #[test]
    fn karaoke_gets_new_songs_between_two_queues() {
        let root = tempfile::tempdir().unwrap();
        for title in ["Bees", "Cats"] {
            song(root.path(), "Pop", title);
        }
        let mut app = app(root.path(), &[]);
        app.open_cards(AppState::SingMenu);
        app.update_song_select(16.0);
        app.open_karaoke();
        app.update_song_select(16.0);
        select(&mut app, "Cats");
        song(root.path(), "Pop", "Ants");
        ctrl_r(&mut app);
        assert!(app.library_reading.is_some());
        app.karaoke.queue = rsing_ui::karaoke::Queue::new(&[1], 0, true);
        for _ in 0..20 {
            app.poll_library();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.game.library.len(), 2, "a song is being sung");
        app.karaoke.queue = Default::default();
        read(&mut app);
        assert_eq!(app.game.library.len(), 3);
        assert_eq!(selected(&app), "Cats");
        assert!(app.game.session.karaoke, "the mode goes on");
        app.leave_modes();
        assert!(!app.game.session.karaoke && app.library_may_change());
    }

    #[test]
    fn the_songs_of_a_folder_that_cannot_be_read_stay() {
        let (root, disk) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        song(root.path(), "Pop", "Ants");
        let away = disk.path().join("Songs");
        song(&away, "Pop", "Bees");
        song(&away, "Pop", "Cats");
        let mut app = app(root.path(), &[&away]);
        select(&mut app, "Cats");
        std::fs::rename(&away, disk.path().join("away")).unwrap();
        song(root.path(), "Pop", "Zebra");
        ctrl_r(&mut app);
        read(&mut app);
        // What can be read is read all the same.
        let titles: Vec<_> = app.game.library.iter().map(|song| &*song.title).collect();
        assert_eq!(titles, ["Ants", "Zebra", "Bees", "Cats"]);
        assert_eq!(selected(&app), "Cats");
        let path = rsing_platform::config::display_path(&away);
        assert_eq!(
            said(&app),
            format!("The folder {path} cannot be read. Its songs stay in the list.")
        );
        // Taken out of the settings, the folder does not count any more.
        app.settings.song_folders.clear();
        app.poll_library();
        read(&mut app);
        assert_eq!(app.game.library.len(), 2);
        assert_eq!(said(&app), "Songs read: 2, new ones: 0");
    }

    #[test]
    fn without_any_song_the_reason_is_told_and_one_key_is_enough() {
        let home = tempfile::tempdir().unwrap();
        let root = home.path().join("Songs");
        let mut app = app(&root, &[]);
        app.key_down(KeyCode::Enter, None);
        read(&mut app);
        let path = rsing_platform::config::display_path(&root);
        assert_eq!(said(&app), format!("The folder {path} cannot be read."));
        song(&root, "Pop", "Ants");
        app.mouse_action(Action::Command(Command::ReadSongs));
        read(&mut app);
        assert_eq!(
            (selected(&app), said(&app)),
            ("Ants", "Songs read: 1, new ones: 1")
        );
    }

    #[test]
    fn a_reading_that_breaks_off_changes_nothing() {
        let root = tempfile::tempdir().unwrap();
        song(root.path(), "Pop", "Ants");
        let mut app = app(root.path(), &[]);
        let (sender, receiver) = std::sync::mpsc::channel();
        app.library_reading = Some(receiver);
        app.ask_for_songs();
        app.medley.queue = vec![0];
        drop(sender);
        app.poll_library();
        assert_eq!(
            said(&app),
            "The songs could not be read. The list stays as it is."
        );
        assert_eq!((selected(&app), app.medley.queue.len()), ("Ants", 1));
        assert!(app.library_reading.is_none() && !app.library_asked);
    }

    #[test]
    fn an_open_list_and_a_song_are_waited_for() {
        let root = tempfile::tempdir().unwrap();
        song(root.path(), "Pop", "Ants");
        let mut app = app(root.path(), &[]);
        song(root.path(), "Pop", "Bees");
        app.ask_for_songs();
        app.open_song_menu();
        let wait = |app: &mut App| {
            for _ in 0..40 {
                app.poll_library();
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            assert_eq!(app.game.library.len(), 1);
        };
        wait(&mut app);
        assert!(app.panel_open());
        // The menu offers the normal shortcut. It closes the menu and
        // reuses the already running scan.
        app.modifiers = if cfg!(target_os = "macos") {
            ModifiersState::SUPER
        } else {
            ModifiersState::CONTROL
        };
        app.keyboard(KeyCode::KeyR, None);
        app.modifiers = ModifiersState::empty();
        assert!(!app.panel_open() && app.library_asked);
        // Other lists still consume their keys.
        app.open_skipped_songs();
        ctrl_r(&mut app);
        assert!(app.panel_open());
        app.key_down(KeyCode::Escape, None);
        app.game.state = AppState::Countdown;
        wait(&mut app);
        ctrl_r(&mut app);
        app.game.state = AppState::SongSelect;
        read(&mut app);
        assert_eq!(said(&app), "Songs read: 2, new ones: 1");
        // Without Ctrl it is a letter.
        app.key_down(KeyCode::KeyR, Some('r'));
        assert_eq!(app.song_select.filter, "r");
        assert!(app.library_reading.is_none());
    }

    #[test]
    fn the_settings_read_the_songs_but_not_while_one_waits() {
        use rsing_ui::settings_page::{Category, Row};
        let root = tempfile::tempdir().unwrap();
        song(root.path(), "Pop", "Ants");
        let mut app = app(root.path(), &[]);
        app.game.state = AppState::Settings;
        let categories = Category::ALL.iter();
        let songs = categories.into_iter().position(|c| *c == Category::Songs);
        app.settings_page.show(songs.unwrap());
        app.settings_page.inside = true;
        let row = Category::Songs.rows().position(|row| row == Row::ReadSongs);
        app.settings_page.row = row.unwrap();
        song(root.path(), "Pop", "Bees");
        app.press_setting();
        read(&mut app);
        assert_eq!(said(&app), "Songs read: 2, new ones: 1");
        assert_eq!(app.game.state, AppState::Settings);
    }
}
