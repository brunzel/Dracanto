//! The editor through the keys and clicks of the whole program, with invented
//! songs in temporary folders.

use super::*;
use rsing_library::stats::{BestResult, SongHistory, SongPast};
use rsing_library::{read_song_entry, Settings};
use rsing_ui::editor::{Cursor, Place};
use rsing_ui::pointer::Action;
use std::fs;
use std::path::Path;
use std::time::Instant;

const CHART: &str = "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:300\n#GAP:0\n\
    #AUDIO:a.wav\n: 0 4 0 Drag\n: 4 4 2 on\n* 8 6 4 light\n- 16\n: 20 4 0 Fills\n\
    : 26 4 2  the\n: 32 8 5  air\n- 44\n: 48 6 7 End\nE\n";
const DUET: &str = "#TITLE:Two\n#ARTIST:Canti & the Embers\n#BPM:300\n#AUDIO:a.wav\n\
    P1\n: 0 4 0 One\nP2\n: 8 4 0 Two\nE\n";

/// A program with a library and a data folder of its own.
struct Home {
    app: App,
    dir: tempfile::TempDir,
}

/// Half a second of silence.
fn wav() -> Vec<u8> {
    let samples = vec![0u8; 8_000];
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(8_000u32.to_le_bytes());
    file.extend(16_000u32.to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    file
}

fn home(charts: &[(&str, &str)]) -> Home {
    let dir = tempfile::tempdir().unwrap();
    let songs = charts.iter().map(|(name, chart)| {
        let folder = dir.path().join("songs").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("a.wav"), wav()).unwrap();
        fs::write(folder.join("a.txt"), chart).unwrap();
        read_song_entry(&folder.join("a.txt"), "Test").unwrap()
    });
    let songs = songs.collect();
    let themes = rsing_render::ThemeCatalog::from_dir(Path::new("/nonexistent-rsing-themes"));
    let mut home = Home {
        app: App::from_library(songs, Settings::default(), themes),
        dir,
    };
    home.app.game.state = AppState::SongSelect;
    home.app.settings_file = Some(home.dir.path().join("settings.toml"));
    home.app.editor_setup.recovery = Some(home.copies());
    home
}

impl Home {
    fn chart(&self, name: &str) -> PathBuf {
        self.dir.path().join("songs").join(name).join("a.txt")
    }

    fn read(&self, name: &str) -> String {
        fs::read_to_string(self.chart(name)).unwrap()
    }

    fn copies(&self) -> PathBuf {
        self.dir.path().join("recovery")
    }

    fn copy_count(&self) -> usize {
        fs::read_dir(self.copies()).map_or(0, |files| files.count())
    }

    /// Press and release a key.
    fn press(&mut self, held: ModifiersState, code: KeyCode, typed: Option<char>) {
        self.app.modifiers = held;
        self.app.keyboard(code, typed);
        self.app.key_up(code);
        self.app.modifiers = ModifiersState::empty();
    }

    fn key(&mut self, code: KeyCode) {
        self.press(ModifiersState::empty(), code, None);
    }

    fn ctrl(&mut self, code: KeyCode) {
        self.press(ModifiersState::CONTROL, code, None);
    }

    fn wait(&mut self, what: &str, done: impl Fn(&App) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(&self.app) {
            assert!(Instant::now() < deadline, "waited in vain: {what}");
            std::thread::sleep(Duration::from_millis(1));
            self.app.update_editor();
        }
    }

    /// Open the selected song and wait until it is there.
    fn open(&mut self) {
        self.ctrl(KeyCode::KeyE);
        assert_eq!(self.app.game.state, AppState::Editor);
        self.wait("open", |app| {
            let session = app.editor.as_ref().unwrap();
            !matches!(session.stage, Stage::Opening)
        });
    }

    fn save(&mut self) {
        self.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
        self.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    }

    fn leave(&mut self) {
        self.key(KeyCode::Escape);
        assert_eq!(self.app.game.state, AppState::ConfirmEditor);
        self.key(KeyCode::Enter);
        self.wait("leave", |app| app.game.state == AppState::SongSelect);
        assert!(self.app.editor.is_none());
        let closing = self.app.editor_setup.closing.as_ref().unwrap();
        closing.wait(Instant::now() + Duration::from_secs(10));
    }

    fn session(&self) -> &Session {
        self.app.editor.as_deref().unwrap()
    }

    fn editor(&self) -> &Editor {
        self.session().editor().unwrap()
    }

    fn cursor(&self) -> (usize, usize) {
        let Cursor { line, note } = self.editor().place().cursor;
        (line, note)
    }

    fn pitch(&self) -> i32 {
        let (line, note) = self.cursor();
        self.editor().doc().voices[0].lines[line].notes[note].pitch
    }

    fn message(&self) -> String {
        let notice = self.editor().notice();
        notice.map_or_else(String::new, |notice| notice.text())
    }
}

fn at(line: usize, note: usize) -> Place {
    Place {
        voice: 0,
        cursor: Cursor { line, note },
    }
}

// Opening and leaving

#[test]
fn ctrl_e_opens_the_selected_song_and_types_nothing() {
    let mut home = home(&[("one", CHART)]);
    home.press(ModifiersState::empty(), KeyCode::KeyE, Some('e'));
    assert_eq!(home.app.game.state, AppState::SongSelect);
    assert_eq!(home.app.song_select.filter, "e");
    home.press(ModifiersState::CONTROL, KeyCode::KeyE, Some('e'));
    assert_eq!(home.app.game.state, AppState::Editor);
    assert_eq!(home.app.song_select.filter, "e");
    home.wait("open", |app| {
        app.editor.as_ref().unwrap().editor().is_some()
    });
    assert_eq!(home.editor().doc().voices[0].lines.len(), 3);
    home.leave();
    assert_eq!(home.app.song_select.filter, "e");
    assert_eq!(
        home.app.song_select.selected(&home.app.game.library),
        Some(0)
    );
}

#[test]
fn command_e_opens_only_on_a_mac() {
    let mut home = home(&[("one", CHART)]);
    home.press(ModifiersState::SUPER, KeyCode::KeyE, Some('e'));
    let mac = cfg!(target_os = "macos");
    assert_eq!(home.app.game.state == AppState::Editor, mac);
    assert_eq!(home.app.song_select.filter, "");
}

#[test]
fn only_the_plain_song_list_opens_songs() {
    let mut home = home(&[("one", CHART)]);
    home.app.medley.enabled = true;
    home.ctrl(KeyCode::KeyE);
    assert_eq!(home.app.game.state, AppState::SongSelect);
    home.app.medley.enabled = false;
    for state in [AppState::MainMenu, AppState::ChallengeRound] {
        home.app.game.state = state;
        home.ctrl(KeyCode::KeyE);
        assert_eq!(home.app.game.state, state);
    }
    // Nor is there anything to open in an empty list.
    home.app.game.state = AppState::SongSelect;
    home.app
        .song_select
        .set_filter("absent".into(), &home.app.game.library);
    home.ctrl(KeyCode::KeyE);
    assert_eq!(home.app.game.state, AppState::SongSelect);
}

#[test]
fn leaving_is_asked_and_yes_is_chosen() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    // The right mouse button is Esc, and nothing holds it down.
    home.app.key_down(KeyCode::Escape, None);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    assert_eq!(home.app.dialog_focus, ConfirmChoice::Abort);
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::Editor);
    home.key(KeyCode::Escape);
    home.key(KeyCode::KeyN);
    assert_eq!(home.app.game.state, AppState::Editor);
    home.leave();
    assert_eq!(home.copy_count(), 0);
    assert_eq!(home.read("one"), CHART);
}

#[test]
fn songs_that_cannot_be_edited_say_why() {
    let fraction = CHART.replace(": 4 4 2", ": 4.5 4 2");
    let mut home = home(&[("duet", DUET), ("fraction", &fraction), ("gone", CHART)]);
    fs::remove_file(home.chart("gone")).unwrap();
    let reasons = [
        "Duets cannot",
        "Line 7 of the file",
        "The file cannot be read",
    ];
    for (index, reason) in reasons.iter().enumerate() {
        let (list, songs) = (&mut home.app.song_select, &home.app.game.library);
        while list.selected(songs) != Some(index) {
            list.move_cursor(1, songs);
        }
        home.open();
        let Stage::Refused(why) = &home.session().stage else {
            panic!("{index} is open");
        };
        assert!(why.starts_with(reason), "{why}");
        home.key(KeyCode::ArrowDown);
        assert_eq!(home.app.game.state, AppState::Editor);
        home.key(KeyCode::Enter);
        assert_eq!(home.app.game.state, AppState::SongSelect);
    }
}

#[test]
fn a_solo_song_does_not_become_a_duet_yet() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let both = ModifiersState::CONTROL | ModifiersState::SHIFT;
    home.press(both, KeyCode::KeyD, None);
    assert!(!home.editor().doc().is_duet());
    assert_eq!(home.message(), "Duets cannot be made here yet.");
}

#[test]
fn the_song_is_decoded_in_the_background() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    let length = home.session().audio.as_ref().unwrap().duration_ms();
    assert!((length - 500.0).abs() < 1.0, "{length}");
    home.leave();
    // Without music everything else still works.
    fs::remove_file(home.chart("one").with_file_name("a.wav")).unwrap();
    home.open();
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    assert!(home.session().audio.is_none());
    home.ctrl(KeyCode::ArrowUp);
    assert_eq!(home.pitch(), 1);
}

// Keys and mouse

#[test]
fn the_keys_of_the_game_are_free() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F5);
    assert!(matches!(home.editor().mode(), Mode::Bpm(_)));
    home.key(KeyCode::Escape);
    home.key(KeyCode::F6);
    home.key(KeyCode::F2);
    assert_eq!(home.app.game.state, AppState::Editor);
}

#[test]
fn a_held_key_repeats_until_it_is_released() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.app.keyboard(KeyCode::ArrowRight, None);
    assert_eq!(home.cursor(), (0, 1));
    let start = home.app.pointer_epoch.elapsed();
    home.app
        .repeat_editor_key(start + Duration::from_millis(60));
    assert_eq!(home.cursor(), (0, 1));
    home.app
        .repeat_editor_key(start + Duration::from_millis(130));
    assert_eq!(home.cursor(), (0, 2));
    // Letting go of another key changes nothing.
    home.app.key_up(KeyCode::ArrowLeft);
    assert!(home.session().held.is_some());
    home.app.key_up(KeyCode::ArrowRight);
    home.app.repeat_editor_key(start + Duration::from_secs(9));
    assert_eq!(home.cursor(), (0, 2));
    // Another window, a question and a click end it too.
    home.app.keyboard(KeyCode::ArrowLeft, None);
    home.app.release_editor_keys();
    assert!(home.session().held.is_none());
    home.app.keyboard(KeyCode::Escape, None);
    assert!(home.session().held.is_none());
    home.app.keyboard(KeyCode::Escape, None);
    assert!(home.session().held.is_none());
    home.app.key_down(KeyCode::ArrowLeft, None);
    assert!(home.session().held.is_none());
    // The window does not add the repeats of the system.
    assert!(!home.app.repeats(KeyCode::ArrowLeft));
    assert!(!home.app.repeats(KeyCode::Backspace));
}

#[test]
fn text_is_typed_with_accents_and_erased() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let text = |home: &Home| {
        let (line, note) = home.cursor();
        home.editor().doc().voices[0].lines[line].notes[note]
            .text
            .clone()
    };
    // Outside the text mode composed letters mean nothing.
    home.app.editor_text("é".chars());
    assert_eq!(text(&home), "Drag");
    home.key(KeyCode::F4);
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.app.editor_text("é".chars());
    home.app.editor_text("´q".chars());
    assert_eq!(text(&home), "Dragsé´q");
    home.key(KeyCode::Backspace);
    home.key(KeyCode::Backspace);
    assert_eq!(text(&home), "Dragsé");
    // A letter waits longer before it repeats.
    home.app.keyboard(KeyCode::KeyA, Some('a'));
    let start = home.app.pointer_epoch.elapsed();
    home.app
        .repeat_editor_key(start + Duration::from_millis(300));
    assert_eq!(text(&home), "Dragséa");
    home.app
        .repeat_editor_key(start + Duration::from_millis(510));
    assert_eq!(text(&home), "Dragséaa");
    home.app.key_up(KeyCode::KeyA);
    home.key(KeyCode::Enter);
    assert_eq!(*home.editor().mode(), Mode::Normal);
    // Backspace stands for the Delete key then.
    home.ctrl(KeyCode::Backspace);
    assert_eq!(home.editor().doc().voices[0].lines[0].notes.len(), 2);
}

#[test]
fn clicks_select_and_the_wheel_turns_lines() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.app
        .mouse_action(Action::Editor(Target::Note(at(0, 2))));
    assert_eq!(home.cursor(), (0, 2));
    home.app
        .mouse_action(Action::Editor(Target::Line { voice: 0, line: 1 }));
    assert_eq!(home.cursor(), (1, 0));
    home.app.editor_wheel(1);
    assert_eq!(home.cursor().0, 2);
    home.app.editor_wheel(-2);
    assert_eq!(home.cursor().0, 0);
    // Two clicks on one syllable open the text, on two different ones not.
    let syllable = |note| Action::Editor(Target::Syllable(at(0, note)));
    home.app.mouse_action(syllable(0));
    home.app.mouse_action(syllable(1));
    assert_eq!(*home.editor().mode(), Mode::Normal);
    home.app.mouse_action(syllable(1));
    assert_eq!((home.cursor(), home.editor().mode()), ((0, 1), &Mode::Text));
    // A third one does not close it.
    home.app.mouse_action(syllable(1));
    assert_eq!(*home.editor().mode(), Mode::Text);
}

#[test]
fn the_editor_makes_no_sounds() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    for code in [KeyCode::ArrowRight, KeyCode::Escape, KeyCode::Escape] {
        let input = sounds::Input::key(code);
        let before = home.app.sounds.count();
        home.app.with_sound(input, |app| app.keyboard(code, None));
        assert_eq!(home.app.sounds.count(), before, "{code:?}");
    }
}

// Saving

#[test]
fn a_saved_song_takes_its_past_along() {
    let mut home = home(&[("one", CHART), ("other", &CHART.replace("Dragon", "Moon"))]);
    let worker = rsing_library::stats::worker::Worker::open(None);
    home.app.statistics.worker = Some(worker);
    let index = home
        .app
        .song_select
        .selected(&home.app.game.library)
        .unwrap();
    let path = home.app.game.library[index].txt_path.clone();
    let old = home.app.game.library[index].facts.key.clone();
    home.app.settings.favourites.insert(old.clone());
    let mut history = SongHistory::default();
    let mut past = SongPast {
        plays: 3,
        ..Default::default()
    };
    past.best[0][0] = Some(BestResult {
        name: "Alex".into(),
        score: 7000,
        part: 0,
    });
    history.insert(old.clone(), past.clone());
    home.app.statistics.songs = Some(history);

    home.open();
    let text = fs::read_to_string(&path).unwrap();
    home.ctrl(KeyCode::ArrowUp);
    assert!(home.editor().unsaved());
    home.save();
    assert!(!home.editor().unsaved());
    assert_eq!(home.message(), "File saved");
    let saved = fs::read_to_string(&path).unwrap();
    assert_eq!(saved, text.replace(": 0 4 0 Drag", ": 0 4 1 Drag"));
    let backup = path.with_file_name("a.txt.bak");
    assert_eq!(fs::read_to_string(&backup).unwrap(), text);

    let app = &home.app;
    let new = app.game.library[index].facts.key.clone();
    assert_ne!(new, old);
    assert_eq!(app.game.library.len(), 2);
    assert_eq!(app.game.library[index].category, "Test");
    assert_eq!(app.song_select.selected(&app.game.library), Some(index));
    let songs = app.statistics.songs.as_ref().unwrap();
    assert_eq!((songs.get(&new), songs.get(&old)), (Some(&past), None));
    let favourites: Vec<_> = app.settings.favourites.iter().cloned().collect();
    assert_eq!(favourites, std::slice::from_ref(&new));
    assert_eq!(app.settings.last_song, new);
    // It is in the file of the settings too.
    let settings = fs::read_to_string(app.settings_file.as_ref().unwrap()).unwrap();
    assert!(settings.contains(&new) && !settings.contains(&old));
    // The database gets it as well.
    let deadline = Instant::now() + Duration::from_secs(10);
    while !home.app.statistics.worker.as_ref().unwrap().saved() {
        home.app.poll_statistics();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
    }

    // Saving again without a change moves nothing.
    home.save();
    assert_eq!(home.app.game.library[index].facts.key, new);
    home.leave();
    assert_eq!(home.copy_count(), 0);
}

#[test]
fn another_copy_of_a_song_keeps_its_past() {
    let mut home = home(&[("one", CHART), ("two", CHART)]);
    let old = home.app.game.library[0].facts.key.clone();
    assert_eq!(home.app.game.library[1].facts.key, old);
    home.app.settings.favourites.insert(old.clone());
    let mut history = SongHistory::default();
    history.insert(old.clone(), SongPast::default());
    home.app.statistics.songs = Some(history);
    let index = home
        .app
        .song_select
        .selected(&home.app.game.library)
        .unwrap();
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    let app = &home.app;
    let new = &app.game.library[index].facts.key;
    assert_eq!(app.game.library[1 - index].facts.key, old);
    let favourites = &app.settings.favourites;
    assert!(favourites.contains(new) && favourites.contains(&old));
    let songs = app.statistics.songs.as_ref().unwrap();
    assert!(songs.get(&old).is_some() && songs.get(new).is_none());
}

/// Two links to one folder are one file with two entries.
#[cfg(unix)]
#[test]
fn all_entries_of_one_file_are_renewed() {
    let mut home = home(&[("one", CHART)]);
    let link = home.dir.path().join("songs/link");
    std::os::unix::fs::symlink(home.dir.path().join("songs/one"), &link).unwrap();
    let twin = read_song_entry(&link.join("a.txt"), "Linked").unwrap();
    home.app.game.library.push(twin);
    let old = home.app.game.library[0].facts.key.clone();
    home.app.settings.favourites.insert(old.clone());
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    let library = &home.app.game.library;
    assert_ne!(library[0].facts.key, old);
    assert_eq!(library[0].facts.key, library[1].facts.key);
    assert_eq!(library[1].category, "Linked");
    // They do not count as a second copy that still has the old content.
    assert!(!home.app.settings.favourites.contains(&old));
}

#[test]
fn a_file_that_somebody_else_changed_is_asked_about() {
    let mut home = home(&[("one", CHART)]);
    let foreign = CHART.replace("End", "Finale");
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    fs::write(home.chart("one"), &foreign).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    // Enter does not overwrite it.
    home.key(KeyCode::Enter);
    assert_eq!(home.app.game.state, AppState::Editor);
    assert_eq!(home.message(), "The song was not saved.");
    assert_eq!(home.read("one"), foreign);
    assert!(home.editor().unsaved());

    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    let question = home.session().question.clone();
    assert_eq!(
        question,
        Some(Question::Overwrite {
            missing: false,
            backup: None
        })
    );
    home.key(KeyCode::KeyY);
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    assert_eq!(home.message(), "File saved");
    assert!(home.read("one").contains(": 0 4 1 Drag"));
    let backup = home.chart("one").with_file_name("a.txt.bak");
    assert_eq!(fs::read_to_string(&backup).unwrap(), foreign);

    // Now the backup is there, so the question says what gets lost.
    fs::write(home.chart("one"), &foreign).unwrap();
    home.ctrl(KeyCode::ArrowUp);
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    let question = home.session().question.clone().unwrap();
    let (_, text, _) = question_copy(&question, None);
    assert!(
        text.contains("will be lost") && text.contains("a.txt.bak"),
        "{text}"
    );
    home.key(KeyCode::Escape);

    // A file that is gone is written again.
    fs::remove_file(home.chart("one")).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    assert!(matches!(
        home.session().question,
        Some(Question::Overwrite { missing: true, .. })
    ));
    home.key(KeyCode::KeyY);
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    assert!(home.read("one").contains(": 0 4 2 Drag"));
}

/// Leaving right after a save waits for it, and an error keeps the editor open.
#[test]
fn leaving_waits_for_the_file() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.leave();
    assert!(home.read("one").contains(": 0 4 1 Drag"));
    assert_eq!(home.copy_count(), 0);

    home.open();
    home.ctrl(KeyCode::ArrowUp);
    fs::write(home.chart("one"), CHART).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.key(KeyCode::Escape);
    if home.session().question == Some(Question::Leave) {
        home.key(KeyCode::Enter);
    }
    home.wait("question", |app| {
        let question = &app.editor.as_ref().unwrap().question;
        matches!(question, Some(Question::Overwrite { .. }))
    });
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    home.key(KeyCode::Escape);
    assert!(home.editor().unsaved() && !home.session().leaving);
}

#[cfg(unix)]
#[test]
fn a_write_protected_folder_is_named_at_once() {
    use std::os::unix::fs::PermissionsExt;
    let mut home = home(&[("one", CHART)]);
    let folder = home.dir.path().join("songs/one");
    let set = |mode| fs::set_permissions(&folder, fs::Permissions::from_mode(mode)).unwrap();
    set(0o555);
    if fs::write(folder.join("probe"), "").is_ok() {
        set(0o755);
        eprintln!("this user may write everywhere - skipping");
        return;
    }
    home.open();
    assert!(home.session().locked);
    let text = "Changes cannot be saved. The folder of the song is write-protected.";
    assert_eq!(home.message(), text);
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    let text = "Not saved. The folder of the song is write-protected.";
    assert_eq!(home.message(), text);
    assert!(home.editor().unsaved());
    // It works as soon as the folder is open.
    set(0o755);
    home.save();
    assert_eq!(home.message(), "File saved");
    assert!(!home.session().locked);
}

#[test]
fn a_song_that_the_list_cannot_use_any_more_keeps_its_entry() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    fs::remove_file(home.chart("one").with_file_name("a.wav")).unwrap();
    let old = home.app.game.library[0].facts.key.clone();
    home.save();
    let message = home.message();
    let start = "Saved, but the song list cannot use the song any more: ";
    assert!(message.starts_with(start), "{message}");
    let folder = home.dir.path().display().to_string();
    assert!(!message.contains(&folder), "{message}");
    assert_eq!(home.app.game.library[0].facts.key, old);
    assert!(home.read("one").contains(": 0 4 1 Drag"));
}

// Copies of unsaved work

#[test]
fn unsaved_edits_are_offered_the_next_time() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.app.update_editor();
    home.leave();
    assert_eq!(home.read("one"), CHART);
    assert_eq!(home.copy_count(), 1);

    home.open();
    assert!(matches!(
        home.editor().notice(),
        Some(Notice::Recovery { .. })
    ));
    assert_eq!((home.pitch(), home.editor().unsaved()), (0, false));
    // Whoever only looks keeps the offer.
    home.leave();
    assert_eq!(home.copy_count(), 1);

    home.open();
    home.ctrl(KeyCode::KeyY);
    assert_eq!((home.pitch(), home.editor().unsaved()), (1, true));
    home.save();
    assert!(home.read("one").contains(": 0 4 1 Drag"));
    home.leave();
    assert_eq!(home.copy_count(), 0);
}

#[test]
fn an_offer_outlives_edits_that_were_undone() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.open();
    // The new edit takes the place of the copy, and gives it back.
    home.ctrl(KeyCode::ArrowDown);
    home.app.update_editor();
    home.ctrl(KeyCode::KeyZ);
    home.leave();
    home.open();
    home.ctrl(KeyCode::KeyY);
    assert_eq!(home.pitch(), 1);
    // Whoever has seen it and does not want it is rid of it.
    home.ctrl(KeyCode::KeyZ);
    home.leave();
    assert_eq!(home.copy_count(), 0);
}

#[test]
fn a_copy_says_if_the_file_has_changed_since() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    let foreign = CHART.replace("End", "Finale");
    fs::write(home.chart("one"), foreign).unwrap();
    home.open();
    let message = home.message();
    assert!(message.contains("the file has changed"), "{message}");
    home.ctrl(KeyCode::KeyY);
    assert_eq!(home.pitch(), 1);
}

#[test]
fn edits_without_a_copy_are_not_promised() {
    let mut home = home(&[("one", CHART)]);
    // A file is where the folder should be.
    fs::write(home.copies(), "").unwrap();
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.wait("answer", |app| app.editor.as_ref().unwrap().unkept);
    assert!(home.message().starts_with("Your unsaved changes could not"));
    let (_, text, _) = question_copy(&Question::Leave, Some(false));
    assert_eq!(text, "There are unsaved changes. They will be lost.");
    // It is said once.
    home.ctrl(KeyCode::ArrowUp);
    let later = home.app.pointer_epoch.elapsed() + Duration::from_secs(6);
    let session = home.app.editor.as_mut().unwrap();
    if let Stage::Ready(editor) = &session.stage {
        session.copies.follow(editor, later, &session.worker);
    }
    session.worker.wait(Instant::now() + Duration::from_secs(5));
    home.app.update_editor();
    assert_eq!(home.message(), "");
}

#[test]
fn long_file_names_are_shortened_in_a_question() {
    assert_eq!(short_name("a.txt.bak"), "a.txt.bak");
    let short = short_name(&format!("{}.txt.bak", "ä".repeat(200)));
    assert_eq!(short.chars().count(), 61);
    assert!(short.starts_with('ä') && short.ends_with(".txt.bak"));
}

#[test]
fn closing_the_program_keeps_unsaved_edits() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.app.request_statistics_quit();
    assert!(home.app.quit_requested);
    assert_eq!(home.copy_count(), 1);
    // A save that is on its way is finished.
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.app.request_statistics_quit();
    assert!(home.read("one").contains(": 0 4 1 Drag"));
    assert_eq!(home.copy_count(), 0);
}

// The picture

#[test]
fn everything_can_be_clicked_in_every_language() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    for language in rsing_library::Language::ALL {
        rsing_ui::i18n::set_language(language);
        text.atlas = rsing_render::text::GlyphAtlas::new();
        let english = language == rsing_library::Language::English;
        // The proportions decide, not the size.
        let sizes = [(640.0, 360.0), (1280.0, 1024.0), (2560.0, 1080.0)];
        for (w, h) in sizes.into_iter().take(if english { 3 } else { 1 }) {
            for name in editor_scenes::SCENES {
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                let (mut list, mut hits) = (DrawList::new(), Vec::new());
                editor_scenes::draw(name, &gpu, &mut text, &mut list, (w, h), &mut hits);
                assert!(!hits.is_empty(), "{name}");
                for hit in &hits {
                    let Rect { x, y, .. } = hit.rect;
                    let inside = x >= 0.0 && y >= 0.0;
                    let inside = inside && hit.rect.right() <= w && hit.rect.bottom() <= h;
                    assert!(inside, "{language:?} {name}: {hit:?}");
                }
                let buttons = |command| {
                    let action = Action::Command(command);
                    hits.iter().filter(|hit| hit.action == action).count()
                };
                let asks = ["leave", "overwrite", "missing"];
                let asks = asks.iter().any(|part| name.contains(part));
                let waits = name.contains("opening") || name.contains("refused");
                assert_eq!(buttons(Command::Back), usize::from(asks || waits), "{name}");
                assert_eq!(buttons(Command::Confirm), usize::from(asks), "{name}");
                if asks {
                    assert_eq!(hits.len(), 2, "{name}: only the buttons");
                }
            }
        }
    }
    rsing_ui::i18n::set_language(rsing_library::Language::English);
}

/// From the song list into the editor and back, drawn by the whole program and
/// used with the mouse alone where that is possible.
#[test]
fn the_program_shows_the_editor() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    rsing_ui::i18n::set_language(rsing_library::Language::English);
    let mut home = home(&[("one", CHART)]);
    let (gpu, canvas) = promo_film::offscreen(&mut home.app, gpu);
    // Draw until something can be clicked: the change of a screen takes a moment.
    let hit = |app: &mut App, action: Action| {
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            app.draw();
            // Wait for the picture, as a window does.
            rsing_render::readback_rgba8(&gpu, &canvas, 1, 1);
            if let Some(hit) = app.hit_regions.iter().find(|hit| hit.action == action) {
                break [hit.rect.centerx(), hit.rect.centery()];
            }
            assert!(Instant::now() < deadline, "no {action:?}");
        }
    };
    let click = |app: &mut App, action: Action, button| {
        let position = hit(app, action);
        app.mouse_move(position);
        app.mouse_button(button, true);
        app.mouse_button(button, false);
    };
    let (left, right) = (
        winit::event::MouseButton::Left,
        winit::event::MouseButton::Right,
    );
    hit(&mut home.app, Action::Command(Command::Confirm));
    home.open();
    let note = Action::Editor(Target::Note(at(0, 1)));
    click(&mut home.app, note, left);
    assert_eq!(home.cursor(), (0, 1));
    let line = Action::Editor(Target::Line { voice: 0, line: 1 });
    click(&mut home.app, line, left);
    assert_eq!(home.cursor(), (1, 0));
    home.ctrl(KeyCode::ArrowUp);
    click(&mut home.app, line, right);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    click(&mut home.app, Action::Command(Command::Back), left);
    assert_eq!(home.app.game.state, AppState::Editor);
    click(&mut home.app, line, right);
    click(&mut home.app, Action::Command(Command::Confirm), left);
    assert_eq!(home.app.game.state, AppState::SongSelect);
    hit(&mut home.app, Action::Command(Command::Confirm));
    assert_eq!(home.read("one"), CHART);
}

#[test]
fn the_hints_name_the_printed_keys() {
    let setup = Setup::default();
    let hint = setup.hint(&Mode::Normal);
    let undo = if cfg!(target_os = "macos") {
        "Cmd+Z = undo"
    } else {
        "Ctrl+Z = undo"
    };
    assert!(hint.contains(undo), "{hint}");
    assert!(
        hint.contains("F4 = text") && hint.contains("Esc = back"),
        "{hint}"
    );
}
