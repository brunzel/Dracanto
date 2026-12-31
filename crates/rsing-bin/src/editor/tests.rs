//! The editor through the keys and clicks of the whole program, with invented
//! songs in temporary folders.

mod controller;
mod duets;
mod film;
mod help;
mod mouse;
mod playing;
mod singing;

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
    // The keys of a US keyboard, whatever is connected to this computer.
    let mut labels = keys::Labels::default();
    labels.system = |_| None;
    home.app.editor_setup.labels = labels;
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

    /// Whether the song is in memory after its decoding, if there was one.
    fn keeps_the_sound_of(&mut self, song: &str) -> bool {
        let file = self.chart(song).with_file_name("a.wav");
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.app.song_audio.settled(&file) {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
        self.app.song_audio.duration_ms().is_some()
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
        self.await_open();
    }

    fn await_open(&mut self) {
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

    /// The syllable at the cursor.
    fn text(&self) -> &str {
        let (line, note) = self.cursor();
        &self.editor().doc().voices[0].lines[line].notes[note].text
    }

    /// What the window reports for a press and its release.
    fn event(&mut self, code: KeyCode, meaning: winit::keyboard::Key, text: &str) {
        let key = PhysicalKey::Code(code);
        self.app.key_event(key, &meaning, text, false);
        self.app.key_up(code);
    }

    /// Bring the offered edits back, whatever else is there to redo.
    fn fetch(&mut self) {
        self.ctrl(KeyCode::KeyY);
        assert_eq!(self.editor().notice(), Some(&Notice::Recovered));
        self.app.update_editor();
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
    for held in [ModifiersState::CONTROL, ModifiersState::SUPER] {
        home.press(held, KeyCode::KeyE, Some('e'));
        assert_eq!(home.app.game.state, AppState::SongSelect);
        assert_eq!(home.app.song_select.filter, "", "{held:?}");
    }
    let button = Action::EditorCommand(Edit::Open);
    home.app.mouse_action(button);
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
fn another_library_waits_for_the_end_of_the_editor() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let (sender, receiver) = std::sync::mpsc::channel();
    home.app.library_reading = Some(receiver);
    sender
        .send(rsing_library::Library::default().into())
        .unwrap();
    home.app.poll_library();
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    home.app.poll_library();
    assert_eq!(home.app.game.library.len(), 1);
    home.key(KeyCode::Enter);
    home.wait("leave", |app| app.editor.is_none());
    home.app.poll_library();
    assert!(home.app.game.library.is_empty());
}

#[test]
fn songs_that_cannot_be_edited_say_why() {
    let fraction = CHART.replace(": 4 4 2", ": 4.5 4 2");
    let mut home = home(&[("fraction", &fraction), ("gone", CHART)]);
    fs::remove_file(home.chart("gone")).unwrap();
    let reasons = ["Line 7 of the file", "The file cannot be read"];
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
        assert!(!home.keeps_the_sound_of(["fraction", "gone"][index]));
        home.key(KeyCode::ArrowDown);
        assert_eq!(home.app.game.state, AppState::Editor);
        home.key(KeyCode::Enter);
        assert_eq!(home.app.game.state, AppState::SongSelect);
    }
}

#[test]
fn the_song_is_decoded_in_the_background() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    home.key(KeyCode::KeyP);
    assert!(home.editor().playing().is_some(), "{}", home.message());
    home.leave();
    // Without music everything else still works.
    fs::remove_file(home.chart("one").with_file_name("a.wav")).unwrap();
    home.open();
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    home.key(KeyCode::KeyP);
    assert_eq!(home.message(), "The song cannot be played.");
    assert!(home.editor().playing().is_none());
    home.ctrl(KeyCode::ArrowUp);
    assert_eq!(home.pitch(), 1);
}

#[test]
fn a_song_that_was_left_early_is_not_kept_in_memory() {
    let mut home = home(&[("one", CHART)]);
    home.ctrl(KeyCode::KeyE);
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::SongSelect);
    assert!(!home.keeps_the_sound_of("one"));
}

// Keys and mouse

/// macOS uses Ctrl with the arrows itself, so Command is the only way there.
#[cfg(target_os = "macos")]
#[test]
fn command_works_in_the_editor() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let command = ModifiersState::SUPER;
    home.press(command, KeyCode::ArrowUp, None);
    assert_eq!(home.pitch(), 1);
    home.press(command, KeyCode::KeyZ, Some('z'));
    assert_eq!(home.pitch(), 0);
    // This one belongs to the system.
    home.press(command, KeyCode::KeyQ, Some('q'));
    assert_eq!(home.app.game.state, AppState::Editor);
    // It writes nothing while text is typed.
    home.key(KeyCode::F4);
    home.press(command, KeyCode::KeyB, Some('b'));
    home.press(command, KeyCode::IntlYen, Some('|'));
    assert_eq!(home.text(), "Drag");
}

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

/// Who comes back with Alt+Tab, or closes a program with Enter, still has the
/// key down. Windows and X11 report it to this window as well.
#[test]
fn a_key_that_was_down_before_the_window_had_the_focus_does_nothing() {
    let mut home = home(&[("one", CHART)]);
    let report = |home: &mut Home, state, synthetic, code, text: &str| {
        let meaning = winit::keyboard::Key::Character(text.into());
        let key = PhysicalKey::Code(code);
        home.app
            .key_change((state, synthetic), key, &meaning, text, false);
    };
    let (down, up) = (ElementState::Pressed, ElementState::Released);
    let state = home.app.game.state;
    report(&mut home, down, true, KeyCode::Escape, "");
    assert_eq!(home.app.game.state, state);
    home.open();
    for (code, text) in [(KeyCode::KeyG, "g"), (KeyCode::Tab, "")] {
        report(&mut home, down, true, code, text);
        report(&mut home, up, false, code, text);
    }
    assert!(!home.editor().unsaved() && home.session().help.is_none());
    // One that stays down: X11 reports its first repeat as a new press.
    let right = KeyCode::ArrowRight;
    report(&mut home, down, true, right, "");
    report(&mut home, down, false, right, "");
    assert!(home.cursor() == (0, 0) && home.session().held.is_none());
    // The same key counts when it is pressed here. Its release may be one that
    // only the loss of the focus reports.
    report(&mut home, up, false, right, "");
    report(&mut home, down, false, right, "");
    assert!(home.cursor() == (0, 1) && home.session().held.is_some());
    report(&mut home, up, true, right, "");
    assert!(home.session().held.is_none());
    // Without the focus nobody tells when the key comes up.
    report(&mut home, down, true, right, "");
    home.app.keys_leave();
    report(&mut home, down, false, right, "");
    assert_eq!(home.cursor(), (0, 2));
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

/// Windows reports every key although the input method has it.
#[test]
fn an_input_method_has_the_keys_to_itself() {
    use winit::keyboard::{Key, NamedKey};
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F4);
    let preedit = |text: &str| Ime::Preedit(text.to_string(), None);
    for (code, text) in [
        (KeyCode::KeyK, "k"),
        (KeyCode::KeyI, "き"),
        (KeyCode::Backspace, "k"),
        (KeyCode::KeyA, "か"),
        // In the list of candidates the text can stay the same.
        (KeyCode::ArrowRight, "か"),
        (KeyCode::Enter, ""),
    ] {
        (0..2).for_each(|_| home.event(code, Key::Named(NamedKey::Process), ""));
        home.app.editor_ime(preedit(text));
    }
    home.app.editor_ime(Ime::Commit("か".into()));
    assert_eq!((home.text(), home.editor().mode()), ("Dragか", &Mode::Text));
    // Some hand a key back before their text is finished. It is not meant for
    // the editor, but nobody is caught there.
    home.app.editor_ime(preedit("´"));
    home.event(KeyCode::Backspace, Key::Named(NamedKey::Backspace), "");
    assert_eq!(home.text(), "Dragか");
    home.event(KeyCode::Backspace, Key::Named(NamedKey::Backspace), "");
    assert_eq!(home.text(), "Drag");
    home.app.editor_ime(preedit("´"));
    home.app.editor_ime(Ime::Disabled);
    home.event(KeyCode::Enter, Key::Named(NamedKey::Enter), "\r");
    assert_eq!(home.editor().mode(), &Mode::Normal);
}

/// macOS does not report the release of a key while an accent waits for its
/// letter.
#[test]
fn a_held_arrow_ends_with_a_dead_key() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F4);
    home.app.keyboard(KeyCode::ArrowRight, None);
    home.app.editor_ime(Ime::Enabled);
    home.app.editor_ime(Ime::Preedit("´".into(), Some((0, 2))));
    let later = home.app.pointer_epoch.elapsed() + Duration::from_secs(2);
    home.app.repeat_editor_key(later);
    home.app.editor_ime(Ime::Preedit(String::new(), None));
    home.app.editor_ime(Ime::Commit("é".into()));
    assert_eq!((home.cursor(), home.text()), ((0, 1), "oné"));
}

/// Brazilian keyboards have the question mark on a key that no US keyboard has,
/// and macOS has no name for it at all.
#[test]
fn every_key_with_a_sign_writes_it() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F4);
    for (code, sign) in [
        (KeyCode::IntlRo, "?"),
        (KeyCode::IntlYen, "|"),
        (KeyCode::NumpadEqual, "="),
        (KeyCode::NumpadComma, ","),
        (KeyCode::ContextMenu, "\u{f735}"),
        (KeyCode::KeyA, "´a"),
    ] {
        home.event(code, winit::keyboard::Key::Character(sign.into()), sign);
    }
    assert_eq!(home.text(), "Drag?|=,´a");
    let unnamed = PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::MacOS(0x5e));
    let sign = winit::keyboard::Key::Character("_".into());
    home.app.key_event(unnamed, &sign, "_", false);
    home.app.modifiers = ModifiersState::CONTROL;
    home.app.key_event(unnamed, &sign, "_", false);
    home.event(KeyCode::IntlRo, sign.clone(), "?");
    assert_eq!(home.text(), "Drag?|=,´a_");
    // Without the text mode they mean nothing.
    home.app.modifiers = ModifiersState::empty();
    home.key(KeyCode::Enter);
    home.app.key_event(unnamed, &sign, "_", false);
    assert_eq!(home.text(), "Drag?|=,´a_");
}

#[test]
fn a_message_outlives_the_key_that_caused_it() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F5);
    (0..8).for_each(|_| home.key(KeyCode::Backspace));
    home.app.keyboard(KeyCode::Enter, Some('\r'));
    let start = home.app.pointer_epoch.elapsed();
    home.app
        .repeat_editor_key(start + Duration::from_millis(130));
    assert_eq!(home.message(), "This BPM value does not work.");
}

#[test]
fn keys_that_were_lost_are_said_after_more_important_news() {
    let text = "Your changed keys could not be read. The usual ones work.";
    let mut home = home(&[("one", CHART)]);
    home.app.editor_setup.keys_lost = true;
    home.open();
    assert_eq!(home.message(), text);
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.app.editor_setup.keys_lost = true;
    home.open();
    assert!(home.message().starts_with("There are unsaved changes"));
    home.key(KeyCode::ArrowRight);
    home.app.update_editor();
    assert_eq!(home.message(), text);
    home.key(KeyCode::ArrowRight);
    home.app.update_editor();
    assert_eq!(home.message(), "");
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
    // It never changes a value, whatever is held or typed.
    home.app.modifiers = ModifiersState::SHIFT | ModifiersState::CONTROL;
    home.key(KeyCode::F5);
    home.app.editor_wheel(3);
    home.app.modifiers = ModifiersState::empty();
    assert!(!home.editor().unsaved());
    home.key(KeyCode::Escape);
    home.app
        .mouse_action(Action::Editor(Target::Note(at(0, 0))));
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

/// Everything that can be clicked in the editor at 1280x720.
fn targets(
    app: &App,
    now: Duration,
    gpu: &rsing_render::Gpu,
    text: &mut TextRenderer,
) -> Vec<rsing_ui::pointer::HitRegion> {
    text.atlas.begin_frame(&gpu.device, &gpu.queue);
    let (mut list, mut hits) = (DrawList::new(), Vec::new());
    let session = app.editor.as_deref().unwrap();
    let (setup, focus, w, h) = (&app.editor_setup, app.dialog_focus, 1280.0, 720.0);
    draw(
        session, setup, focus, now, gpu, text, &mut list, w, h, &mut hits,
    );
    hits
}

/// One wrong number in a file, or one syllable with the pitch of another program.
#[test]
fn a_pitch_far_away_does_not_fill_the_memory() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    let mut items = |pitch: i32| {
        let mut home = home(&[(
            "one",
            &CHART.replace(": 4 4 2 ", &format!(": 4 4 {pitch} ")),
        )]);
        home.open();
        home.key(KeyCode::ArrowRight);
        assert_eq!(home.editor().place(), at(0, 1));
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let (mut list, mut hits) = (DrawList::new(), Vec::new());
        let (session, setup) = (home.session(), &home.app.editor_setup);
        let (focus, now) = (home.app.dialog_focus, Duration::ZERO);
        draw(
            session, setup, focus, now, &gpu, &mut text, &mut list, 1280.0, 720.0, &mut hits,
        );
        list.items.len()
    };
    let usual = items(2);
    for pitch in [i32::MAX, i32::MIN] {
        let far = items(pitch);
        assert!(far < 2 * usual, "{pitch}: {far} instead of {usual}");
    }
}

/// The first click of two on a syllable, and when it was. The second one comes
/// in time however long the picture between them takes: a busy computer must not
/// turn them into two single clicks.
fn first_click(home: &mut Home, syllable: Action) -> Duration {
    home.app.mouse_action(syllable);
    let now = home.app.pointer_epoch.elapsed();
    let later = now + Duration::from_secs(3_600);
    let session = home.app.editor.as_mut().unwrap();
    session.clicks.forget();
    session.clicks.click(syllable, later);
    session.still.as_mut().unwrap().1 = later;
    now
}

/// A row that is too long for its field follows the cursor, but not between
/// two clicks at the same point.
#[test]
fn a_double_click_works_in_a_line_that_is_too_long() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let notes: String = (0..40)
        .map(|i| format!(": {} 3 0  syllable{i}\n", 4 * i))
        .collect();
    let chart = CHART.split(": 0 4").next().unwrap().to_string() + &notes + "E\n";
    let mut home = home(&[("long", &chart)]);
    home.open();
    let mut text = TextRenderer::new();
    let mut syllables = |app: &App, now| {
        let mut hits = targets(app, now, &gpu, &mut text);
        hits.retain(|hit| matches!(hit.action, Action::Editor(Target::Syllable(_))));
        hits
    };
    let long_ago = Duration::from_secs(9);
    let mut clicked = 0;
    for start in [0, 20, 39] {
        let place = Action::Editor(Target::Note(at(0, start)));
        home.app.mouse_action(place);
        let now = home.app.pointer_epoch.elapsed();
        let row = syllables(&home.app, now);
        assert!(row.len() < 40, "it fits");
        for hit in row {
            home.app.mouse_action(place);
            let point = [hit.rect.centerx(), hit.rect.centery()];
            let now = first_click(&mut home, hit.action);
            assert_eq!(*home.editor().mode(), Mode::Normal);
            let row = syllables(&home.app, now);
            let second = rsing_ui::pointer::hit_test(&row, point).unwrap();
            assert_eq!(second.action, hit.action);
            home.app.mouse_action(second.action);
            assert_eq!(*home.editor().mode(), Mode::Text);
            assert_eq!(
                Action::Editor(Target::Syllable(home.editor().place())),
                hit.action
            );
            home.key(KeyCode::Enter);
            clicked += 1;
        }
        // Then the selected one goes to the middle.
        let after = syllables(&home.app, long_ago);
        let place = Action::Editor(Target::Syllable(home.editor().place()));
        assert!(after.iter().any(|hit| hit.action == place));
    }
    assert!(clicked > 12, "{clicked}");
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
fn the_search_finds_what_was_saved_in_the_editor() {
    let mut home = home(&[("one", CHART), ("two", &CHART.replace("Dragon", "Moon"))]);
    home.app.update_song_select(16.0);
    let search = |home: &mut Home, words: &str| {
        let songs = &home.app.game.library;
        home.app.song_select.set_filter(words.into(), songs);
        let found = home.app.song_select.visible_indices().len();
        home.app.song_select.set_filter(String::new(), songs);
        found
    };
    assert_eq!(
        [search(&mut home, "xylo"), search(&mut home, "zebra")],
        [0, 0]
    );
    home.open();
    // The title comes from another program.
    let title = CHART.replace("#TITLE:", "#TITLE:Zebra ");
    fs::write(home.chart("one"), title).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyR, Some('r'));
    home.wait("reload", |app| !app.editor.as_ref().unwrap().reloading);
    home.key(KeyCode::F4);
    for sign in "xylo".chars() {
        home.press(ModifiersState::empty(), KeyCode::KeyX, Some(sign));
    }
    home.key(KeyCode::Enter);
    home.save();
    home.leave();
    home.app.update_song_select(16.0);
    assert_eq!(
        [search(&mut home, "xylo"), search(&mut home, "zebra")],
        [1, 1]
    );
}

#[test]
fn the_collage_gets_the_new_start_of_the_preview() {
    let chart = CHART.replace("#AUDIO", "#VIDEO:v.mp4\n#AUDIO");
    let mut home = home(&[("one", &chart)]);
    let video = home.chart("one").with_file_name("v.mp4");
    fs::write(&video, "no video").unwrap();
    home.app.game.library[0].video = Some("v.mp4".into());
    let starts = |home: &mut Home| {
        let songs = &home.app.game.library;
        let collage = &mut home.app.background_collage;
        collage.update(songs, true, 1, 0.0, 1e4, false, 0.0, 16.0, 640.0, 360.0);
        collage.preview_starts()
    };
    assert_eq!(starts(&mut home), [None]);
    home.open();
    home.key(KeyCode::ArrowRight);
    home.key(KeyCode::KeyK);
    home.save();
    let new = home.app.game.library[0].metadata.preview_start;
    assert!(new.is_some());
    assert_eq!(starts(&mut home), [new]);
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

/// The question comes some time after the save. Who works on has not seen it.
#[test]
fn only_an_answer_overwrites_the_file() {
    let mut home = home(&[("one", CHART)]);
    let foreign = CHART.replace("End", "Finale");
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    fs::write(home.chart("one"), &foreign).unwrap();
    let asks = |app: &App| app.game.state == AppState::ConfirmEditor;
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("question", asks);
    // Redo, or undo on a German keyboard.
    for held in [
        ModifiersState::CONTROL,
        ModifiersState::SUPER,
        ModifiersState::ALT,
    ] {
        home.press(held, KeyCode::KeyY, Some('y'));
        assert_eq!(home.app.game.state, AppState::ConfirmEditor, "{held:?}");
    }
    assert_eq!(home.session().saves.len(), 1);
    home.press(ModifiersState::empty(), KeyCode::KeyN, Some('n'));
    assert_eq!(home.read("one"), foreign);
}

#[test]
fn the_file_is_read_again_after_all_saves() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    let save = |home: &mut Home| {
        home.ctrl(KeyCode::ArrowUp);
        home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    };
    save(&mut home);
    save(&mut home);
    home.press(ModifiersState::empty(), KeyCode::KeyR, Some('r'));
    // What comes now would be gone a moment later, or in the wrong file.
    save(&mut home);
    let place = Action::Editor(Target::Note(at(0, 1)));
    home.app.mouse_action(place);
    assert_eq!((home.pitch(), home.session().saves.len()), (2, 2));
    home.wait("reload", |app| !app.editor.as_ref().unwrap().reloading);
    assert_eq!(home.message(), "Song loaded again");
    assert_eq!((home.pitch(), home.editor().unsaved()), (2, false));
    assert!(home.read("one").contains(": 0 4 2 Drag"));

    // It also comes after a save that the player gave up.
    fs::write(home.chart("one"), CHART.replace("End", "Finale")).unwrap();
    save(&mut home);
    home.press(ModifiersState::empty(), KeyCode::KeyR, Some('r'));
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    home.key(KeyCode::Escape);
    home.wait("reload", |app| !app.editor.as_ref().unwrap().reloading);
    assert_eq!((home.pitch(), home.editor().unsaved()), (0, false));

    // Nobody has to wait for it to leave.
    home.app.editor.as_mut().unwrap().reloading = true;
    home.leave();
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

/// A file with relative beats has no place for a medley, but the chart in the
/// editor can have one.
#[test]
fn unsaved_edits_keep_the_medley_that_the_file_cannot_have() {
    let tags = "#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:8\n";
    let medley = format!("{tags}{CHART}");
    let mut home = home(&[("one", &medley)]);
    let has_tags = |text: &str| tags.lines().all(|tag| text.contains(tag));
    home.open();
    home.press(ModifiersState::SHIFT, KeyCode::KeyS, Some('S'));
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    let relative = home.read("one");
    assert!(relative.contains("#RELATIVE:yes") && !relative.contains("MEDLEY"));
    // Undo brings the medley back, and nothing else has to be unsaved.
    home.ctrl(KeyCode::KeyZ);
    assert!(home.editor().unsaved());
    home.leave();
    home.open();
    home.fetch();
    home.save();
    let saved = home.read("one");
    assert!(has_tags(&saved) && !saved.contains("RELATIVE"), "{saved}");
    home.leave();

    // Another program wrote both into the file.
    fs::write(home.chart("one"), format!("{tags}{relative}")).unwrap();
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.open();
    home.fetch();
    assert_eq!(home.pitch(), 1);
    home.save();
    assert!(has_tags(&home.read("one")));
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
fn an_offer_that_is_fetched_after_an_edit_is_kept() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    (0..5).for_each(|_| home.ctrl(KeyCode::ArrowUp));
    home.leave();
    home.open();
    // This edit takes the place of the copy, so the offer has to be written.
    home.ctrl(KeyCode::ArrowDown);
    home.app.update_editor();
    home.fetch();
    // At once: until then these edits are nowhere else.
    let deadline = Instant::now() + Duration::from_secs(10);
    home.session().worker.wait(deadline);
    let copies = fs::read_dir(home.copies()).unwrap();
    let copies: Vec<_> = copies.map(|file| file.unwrap().path()).collect();
    assert_eq!(copies.len(), 1);
    assert!(fs::read_to_string(&copies[0])
        .unwrap()
        .contains(": 0 4 5 Drag"));
    home.leave();
    home.open();
    home.fetch();
    assert_eq!(home.pitch(), 5);
}

/// The copy can be written after the save, but before the editor knows of it.
#[test]
fn an_edit_that_was_undone_during_a_save_is_not_offered() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.ctrl(KeyCode::ArrowUp);
    let now = home.app.pointer_epoch.elapsed();
    home.app.editor.as_mut().unwrap().keep_unsaved(now);
    home.ctrl(KeyCode::KeyZ);
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    assert_eq!((home.pitch(), home.editor().unsaved()), (1, false));
    home.leave();
    home.open();
    assert_eq!(home.editor().notice(), None);
}

/// The next time the player has to know it too, whatever happened meanwhile.
#[test]
fn an_old_copy_keeps_the_mark_that_the_file_has_changed() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    fs::write(home.chart("one"), CHART.replace("End", "Finale")).unwrap();
    let open = |home: &mut Home| {
        home.open();
        let message = home.message();
        assert!(message.contains("the file has changed"), "{message}");
    };
    // An edit that was undone.
    open(&mut home);
    home.ctrl(KeyCode::ArrowDown);
    home.app.update_editor();
    home.ctrl(KeyCode::KeyZ);
    home.app.update_editor();
    home.leave();
    // The old edits were fetched after another one, and then edited further.
    open(&mut home);
    home.ctrl(KeyCode::ArrowDown);
    home.app.update_editor();
    home.fetch();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    // They were taken back and brought again.
    open(&mut home);
    home.fetch();
    assert_eq!(home.pitch(), 2);
    home.ctrl(KeyCode::KeyZ);
    home.app.update_editor();
    assert_eq!(
        home.editor().doc().voices[0].lines[2].notes[0].text,
        "Finale"
    );
    home.ctrl(KeyCode::KeyY);
    home.leave();
    open(&mut home);
    home.fetch();
    assert_eq!(home.pitch(), 2);
    // Once they are saved, what comes next belongs to the new file.
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.wait("save", |app| app.editor.as_ref().unwrap().saves.is_empty());
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.open();
    assert!(matches!(
        home.editor().notice(),
        Some(Notice::Recovery { .. })
    ));
}

/// Who undoes a part of rescued edits that are in the file by now has changed
/// that file, and no older one.
#[test]
fn undoing_after_a_save_makes_no_copy_of_an_older_file() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.open();
    home.fetch();
    home.key(KeyCode::ArrowRight);
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    let saved = home.read("one");
    assert!(saved.contains(": 0 4 1 Drag") && saved.contains(": 4 4 3 on"));
    home.ctrl(KeyCode::KeyZ);
    home.leave();
    home.open();
    assert!(matches!(
        home.editor().notice(),
        Some(Notice::Recovery { .. })
    ));
    home.fetch();
    let undone = saved.replace(": 4 4 3 on", ": 4 4 2 on");
    assert_eq!(home.editor().bytes(), undone.into_bytes());
}

#[test]
fn an_old_copy_is_back_right_after_a_save_and_is_older_than_it() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    home.open();
    home.key(KeyCode::ArrowRight);
    home.ctrl(KeyCode::ArrowDown);
    home.save();
    assert!(home.read("one").contains(": 4 4 1 on"));
    // It does not wait until the editor closes: the program may crash.
    home.app.update_editor();
    let worker = &home.session().worker;
    worker.wait(Instant::now() + Duration::from_secs(10));
    assert_eq!(home.copy_count(), 1);
    home.leave();
    home.open();
    let message = home.message();
    assert!(message.contains("the file has changed"), "{message}");
    home.fetch();
    assert_eq!(home.pitch(), 1);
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
                // While a note is dragged, the pointer means nothing else.
                let drags = name.starts_with("editor-drag");
                assert_eq!(hits.is_empty(), drags, "{name}");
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
                // The help lies over the buttons of the editor.
                let covered = name.starts_with("editor-help") || drags;
                let mut buttons = vec![Action::EditorCommand(Edit::EditBpm)];
                buttons.extend(draw::BUTTONS.map(|(command, _)| Action::EditorCommand(command)));
                buttons.extend(mouse::STEPS.map(|(command, _)| Action::EditorStep(command)));
                for action in buttons {
                    let there: Vec<_> = hits.iter().filter(|hit| hit.action == action).collect();
                    // Whoever types a number can only finish it.
                    let offered = [Edit::EditBpm, Edit::Help].map(Action::EditorCommand);
                    let offered = name != "editor-bpm" || offered.contains(&action);
                    let expected = usize::from(!asks && !waits && !covered && offered);
                    assert_eq!(there.len(), expected, "{name} {action:?}");
                    for hit in there {
                        let Rect { w, h, .. } = hit.rect;
                        assert!(w >= 16.0 && h >= 22.0, "{language:?} {name} {hit:?}");
                    }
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
    // The keys below the songs name the one of the editor.
    click(&mut home.app, Action::EditorCommand(Edit::Open), left);
    home.await_open();
    let note = Action::Editor(Target::Note(at(0, 1)));
    click(&mut home.app, note, left);
    assert_eq!(home.cursor(), (0, 1));
    // A drag through several pictures, one step for the button that undoes it.
    let [x, y] = hit(&mut home.app, note);
    home.app.mouse_move([x, y]);
    home.app.mouse_button(left, true);
    for way in 1..=6 {
        home.app.mouse_move([x + 20.0 * way as f32, y]);
        home.app.draw();
        rsing_render::readback_rgba8(&gpu, &canvas, 1, 1);
        assert!(home.app.hit_regions.is_empty(), "it means nothing else now");
    }
    let start = home.editor().doc().voices[0].lines[0].notes[1].start;
    assert!(start > 4, "{start}");
    home.app.mouse_button(left, false);
    assert!(home.editor().unsaved());
    click(&mut home.app, Action::EditorCommand(Edit::Undo), left);
    assert!(!home.editor().unsaved());
    click(&mut home.app, Action::EditorStep(Edit::GapUp), left);
    assert_eq!(home.editor().doc().gap_ms(), 10.0);
    click(&mut home.app, Action::EditorCommand(Edit::Undo), left);
    home.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    let play = Action::EditorCommand(Edit::PlayLineSong);
    click(&mut home.app, play, left);
    assert_eq!(home.cursor(), (0, 0), "it plays from the first note");
    hit(&mut home.app, play);
    assert!(home.session().plays());
    // The player only listens now; the display stays on.
    assert!(home.app.display_awake.wanted());
    let line = Action::Editor(Target::Line { voice: 0, line: 1 });
    click(&mut home.app, line, left);
    assert!(!home.session().plays());
    assert_eq!(home.cursor(), (1, 0));
    hit(&mut home.app, play);
    assert!(!home.app.display_awake.wanted());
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
    let hint = setup.hint(&Mode::Normal, false);
    assert_eq!(hint, "F4 = text   F5 = BPM   Esc = back");
    // While something plays, only one thing matters.
    assert_eq!(setup.hint(&Mode::Normal, true), "←/→ stop");
    assert_eq!(setup.video_hint(), "7/8 = VideoGap   ←/→ stop");
    let recorded = "Your voice is being recorded   ←/→ stop";
    assert_eq!(setup.recording_hint(), recorded);
}

/// The song goes on when an arrow makes a note golden, so the hint must not
/// name it.
#[test]
fn the_hint_names_only_arrows_that_stop() {
    let mut setup = Setup::default();
    let mut assign = |command, chord: &str| {
        let press = Press::new(chord.parse().unwrap());
        setup.keymap.assign(command, press, None).unwrap();
        let hints = [setup.hint(&Mode::Normal, true), setup.recording_hint()];
        (hints, setup.video_hint())
    };
    let ([playing, recording], video) = assign(Edit::Golden, "Right");
    assert_eq!(playing, "← stop");
    assert_eq!(recording, "Your voice is being recorded   ← stop");
    assert_eq!(video, "7/8 = VideoGap   ← stop");
    let ([playing, recording], _) = assign(Edit::NextNote, "F2");
    assert_eq!(playing, "←/F2 = stop");
    assert_eq!(recording, "Your voice is being recorded   ←/F2 = stop");
    for (command, chord) in [
        (Edit::Golden, "Left"),
        (Edit::Freestyle, "F2"),
        (Edit::Golden, "Up"),
    ] {
        assign(command, chord);
    }
    assert_eq!(setup.hint(&Mode::Normal, true), "↓ stop");
    // Only the mouse is left.
    setup
        .keymap
        .assign(Edit::Golden, Press::new("Down".parse().unwrap()), None)
        .unwrap();
    assert_eq!(setup.hint(&Mode::Normal, true), "");
    assert_eq!(setup.recording_hint(), "Your voice is being recorded");
}

/// A translation keeps the arrows, or the right keys cannot take their place.
#[test]
fn every_language_names_the_arrows_in_the_hints() {
    for language in rsing_library::Language::ALL {
        for text in ["←/→ = stop", "Your voice is being recorded   ←/→ = stop"] {
            let text = rsing_ui::i18n::translate(language, text);
            assert_eq!(text.matches("←/→").count(), 1, "{language:?}: {text}");
        }
    }
}
