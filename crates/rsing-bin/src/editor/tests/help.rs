//! The help through the keys and clicks of the whole program.

use super::*;
use rsing_ui::editor::help::{Step, Target as HelpTarget};
use rsing_ui::editor::Shortcut;

impl Home {
    /// Open the first song and in it the help.
    fn with_help(charts: &[(&str, &str)]) -> Self {
        let mut home = home(charts);
        home.app.editor_setup.shortcuts = Some(home.shortcut_file());
        home.open();
        home.key(KeyCode::Tab);
        assert!(home.helps());
        home
    }

    fn shortcut_file(&self) -> PathBuf {
        self.dir.path().join("data").join("editor.json")
    }

    fn helps(&self) -> bool {
        self.session().help.is_some()
    }

    fn help_click(&mut self, target: HelpTarget) {
        self.app.mouse_action(Action::EditorHelp(target));
    }

    /// The shortcuts of a command as the file has them.
    fn shortcuts(&self, command: Edit) -> Vec<String> {
        let own = self.app.editor_setup.keymap.chords(command).iter();
        own.map(Shortcut::to_string).collect()
    }

    /// The keys that another start of the program finds.
    fn stored(&self) -> Keymap {
        let (stored, problem) = rsing_library::load_shortcuts(&self.shortcut_file());
        assert_eq!(problem, None);
        Keymap::from_stored(stored.iter().map(|(id, chords)| (id.as_str(), chords)))
    }

    /// Mark a command with one click and wait for its new keys.
    fn change(&mut self, command: Edit) {
        self.help_click(HelpTarget::Command(command));
        self.key(KeyCode::F2);
        assert!(self.app.help_listens());
    }
}

#[test]
fn the_help_has_all_keys_for_itself() {
    let mut home = Home::with_help(&[("one", CHART)]);
    let before = file(&home);
    for code in [
        KeyCode::ArrowDown,
        KeyCode::ArrowRight,
        KeyCode::KeyG,
        KeyCode::KeyS,
        KeyCode::F4,
        KeyCode::F5,
        KeyCode::Space,
    ] {
        home.key(code);
    }
    home.ctrl(KeyCode::ArrowUp);
    home.app.editor_wheel(2);
    home.app.editor_text("é".chars());
    assert!(home.helps());
    assert_eq!((home.cursor(), file(&home)), ((0, 0), before));
    assert_eq!(home.editor().mode(), &Mode::Normal);
    assert!(!home.editor().unsaved());
    for code in [
        KeyCode::Tab,
        KeyCode::Escape,
        KeyCode::Enter,
        KeyCode::NumpadEnter,
        KeyCode::Backspace,
    ] {
        home.key(code);
        assert!(!home.helps(), "{code:?} closes it");
        assert_eq!(home.app.game.state, AppState::Editor, "{code:?}");
        home.key(KeyCode::Tab);
        assert!(home.helps());
    }
    // Outside of the help Esc leaves the editor again.
    home.key(KeyCode::Escape);
    home.leave();
}

fn file(home: &Home) -> Vec<u8> {
    let doc = home.editor().doc();
    doc.to_bytes(rsing_format::Layout::Absolute)
}

#[test]
fn a_held_key_walks_through_the_help_and_does_nothing_behind_it() {
    let mut home = Home::with_help(&[("one", CHART)]);
    let selected = |home: &Home| home.session().help.as_ref().unwrap().help.selected();
    let later = |home: &Home, ms| home.app.pointer_epoch.elapsed() + Duration::from_millis(ms);
    home.app.keyboard(KeyCode::ArrowDown, None);
    assert_eq!(selected(&home), Edit::Leave);
    home.app.repeat_editor_key(later(&home, 130));
    assert_eq!(selected(&home), Edit::Undo);
    home.app.key_up(KeyCode::ArrowDown);
    home.app.repeat_editor_key(later(&home, 9000));
    assert_eq!(selected(&home), Edit::Undo);
    // A key that closes the help does not go on in the editor, and the one that
    // opens it does not close it again.
    home.app.keyboard(KeyCode::Tab, None);
    assert!(!home.helps());
    home.app.repeat_editor_key(later(&home, 9000));
    assert!(!home.helps());
    home.app.key_up(KeyCode::Tab);
    home.app.keyboard(KeyCode::Tab, None);
    home.app.repeat_editor_key(later(&home, 9000));
    assert!(home.helps());
    // It opens where it was.
    assert_eq!(selected(&home), Edit::Undo);
    // The new keys do nothing yet, however long they are held.
    home.change(Edit::NextNote);
    home.app.keyboard(KeyCode::Home, None);
    assert_eq!(home.shortcuts(Edit::NextNote), ["Home"]);
    home.app.repeat_editor_key(later(&home, 9000));
    assert_eq!(selected(&home), Edit::NextNote);
    assert_eq!(home.cursor(), (0, 0));
}

#[test]
fn a_new_shortcut_works_at_once_and_after_the_next_start() {
    let mut home = Home::with_help(&[("one", CHART)]);
    assert!(!home.shortcut_file().exists());
    home.change(Edit::Golden);
    home.ctrl(KeyCode::KeyG);
    assert_eq!(home.shortcuts(Edit::Golden), ["Ctrl+G"]);
    assert_eq!(home.stored(), home.app.editor_setup.keymap);
    home.key(KeyCode::Tab);
    let kind = |home: &Home| home.editor().doc().voices[0].lines[0].notes[0].kind;
    let usual = kind(&home);
    home.key(KeyCode::KeyG);
    assert_eq!(kind(&home), usual, "the old one is free");
    home.ctrl(KeyCode::KeyG);
    assert_ne!(kind(&home), usual);

    // Another one gives its keys away.
    home.key(KeyCode::Tab);
    home.change(Edit::Freestyle);
    home.ctrl(KeyCode::KeyG);
    assert_eq!(home.shortcuts(Edit::Golden), ["Ctrl+G"], "only asked");
    home.key(KeyCode::Enter);
    assert!(home.shortcuts(Edit::Golden).is_empty());
    assert_eq!(home.stored(), home.app.editor_setup.keymap);
    // Resetting all of them leaves nothing in the file.
    home.press(ModifiersState::SHIFT, KeyCode::F9, None);
    assert_ne!(home.stored(), Keymap::default());
    home.key(KeyCode::Enter);
    assert_eq!(home.app.editor_setup.keymap, Keymap::default());
    let (stored, _) = rsing_library::load_shortcuts(&home.shortcut_file());
    assert!(stored.is_empty());
}

#[test]
fn the_new_way_into_the_editor_works_in_the_song_list() {
    let mut home = Home::with_help(&[("one", CHART)]);
    home.change(Edit::Open);
    home.press(ModifiersState::empty(), KeyCode::KeyG, Some('g'));
    assert!(home.app.help_listens(), "the search needs it");
    home.ctrl(KeyCode::KeyG);
    home.key(KeyCode::Escape);
    home.leave();
    home.ctrl(KeyCode::KeyE);
    assert_eq!(home.app.game.state, AppState::SongSelect);
    home.ctrl(KeyCode::KeyG);
    assert_eq!(home.app.game.state, AppState::Editor);
}

#[test]
fn a_shortcut_file_that_cannot_be_written_is_said() {
    let mut home = Home::with_help(&[("one", CHART)]);
    // A file stands where the folder belongs.
    fs::write(home.dir.path().join("data"), "").unwrap();
    home.change(Edit::Golden);
    home.ctrl(KeyCode::KeyG);
    // The keys work all the same.
    assert_eq!(home.shortcuts(Edit::Golden), ["Ctrl+G"]);
    assert!(home.app.editor_setup.store_shortcuts().is_some());
    assert!(home.help_says("The shortcuts could not be saved."));
}

impl Home {
    fn help_says(&self, text: &str) -> bool {
        let setup = &self.app.editor_setup;
        let labels = |key| setup.labels.of(key);
        let keyboard = rsing_ui::editor::help::Keyboard {
            labels: &labels,
            mac: false,
        };
        let now = self.app.pointer_epoch.elapsed();
        let open = self.session().help.as_ref().unwrap();
        let said = open.help.message(now, &setup.keymap, keyboard);
        said.is_some_and(|said| said.contains(text))
    }
}

#[test]
fn keys_without_a_name_are_refused() {
    let mut home = Home::with_help(&[("one", CHART)]);
    home.change(Edit::Golden);
    for code in [KeyCode::ShiftLeft, KeyCode::ControlRight, KeyCode::CapsLock] {
        home.key(code);
        assert!(!home.help_says("This key cannot be assigned."), "{code:?}");
    }
    home.key(KeyCode::IntlRo);
    assert!(home.help_says("This key cannot be assigned."));
    home.key(KeyCode::F11);
    assert!(home.help_says("This key always has the same meaning."));
    let unnamed = PhysicalKey::Unidentified(winit::keyboard::NativeKeyCode::MacOS(0x5e));
    let sign = winit::keyboard::Key::Character("_".into());
    home.app.key_event(unnamed, &sign, "_", false);
    assert!(home.help_says("This key cannot be assigned."));
    assert!(home.app.help_listens());
    // Command with a key that macOS keeps arrives there while the help waits.
    home.press(ModifiersState::SUPER, KeyCode::KeyG, None);
    let mac = cfg!(target_os = "macos");
    assert_eq!(home.app.help_listens(), !mac);
    if mac {
        assert_eq!(home.shortcuts(Edit::Golden), ["Ctrl+G"]);
        home.key(KeyCode::F2);
        for code in [KeyCode::KeyF, KeyCode::KeyH] {
            home.key(KeyCode::Tab);
            assert!(!home.help_says("This key cannot be assigned."));
            home.press(ModifiersState::SUPER, code, None);
            assert!(home.help_says("This key cannot be assigned."), "{code:?}");
        }
        // The usual keys for the full screen: the real Ctrl does not help here.
        for more in [
            ModifiersState::empty(),
            ModifiersState::SHIFT,
            ModifiersState::ALT,
        ] {
            home.key(KeyCode::Tab);
            let held = ModifiersState::CONTROL | ModifiersState::SUPER | more;
            home.press(held, KeyCode::KeyF, None);
            assert!(home.help_says("This key cannot be assigned."), "{more:?}");
        }
        home.ctrl(KeyCode::KeyF);
        assert_eq!(home.shortcuts(Edit::Golden), ["Ctrl+F"]);
    }
}

/// Every key with every modifier: what the help accepts works in the editor.
#[test]
fn accepted_keys_run_their_command() {
    let mut home = Home::with_help(&[("one", CHART)]);
    home.app.editor_setup.shortcuts = None;
    let kind = |home: &Home| home.editor().doc().voices[0].lines[0].notes[0].kind;
    let all = [
        ModifiersState::SHIFT,
        ModifiersState::CONTROL,
        ModifiersState::ALT,
        ModifiersState::SUPER,
    ];
    let mut accepted = 0;
    for bits in 0..16 {
        let held = (0..4).filter(|bit| bits >> bit & 1 > 0);
        let held = held.fold(ModifiersState::empty(), |held, bit| held | all[bit]);
        for (code, _) in keys::keys() {
            home.app.editor_setup.keymap = Keymap::default();
            home.change(Edit::Golden);
            home.press(held, *code, None);
            // If another command has them.
            home.help_click(HelpTarget::Button(Step::Accept));
            let new = home.app.editor_setup.keymap.changed(Edit::Golden);
            home.help_click(HelpTarget::Button(Step::Close));
            assert!(!home.helps());
            if new {
                accepted += 1;
                let before = kind(&home);
                home.press(held, *code, None);
                assert_ne!(kind(&home), before, "{held:?} {code:?}");
            }
            home.key(KeyCode::Tab);
        }
    }
    // Without the Windows key, which belongs to the system.
    assert!(accepted > 600, "{accepted}");
}

/// The player may have changed the keyboard since the last time.
#[test]
fn opening_the_help_asks_what_is_printed_on_the_keys() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.app.editor_setup.labels.system = |_| Some('x');
    home.key(KeyCode::KeyG);
    assert_eq!(home.app.editor_setup.labels.of(Key::G), None);
    home.key(KeyCode::Tab);
    assert_eq!(home.app.editor_setup.labels.of(Key::G), Some('x'));
    home.key(KeyCode::Tab);
    home.app.editor_setup.labels.system = |_| Some('z');
    home.key(KeyCode::Tab);
    assert_eq!(home.app.editor_setup.labels.of(Key::G), Some('z'));
}

#[test]
fn f1_helps_wherever_the_editor_is() {
    let mut home = home(&[("one", CHART)]);
    let page = |home: &Home| home.app.help.is_some();
    // Nothing can be edited yet, so there are no keys to show.
    home.ctrl(KeyCode::KeyE);
    home.key(KeyCode::F1);
    assert!(page(&home));
    home.key(KeyCode::F1);
    home.await_open();
    assert!(!page(&home) && !home.helps());
    // Notes, a text that is typed, and a number that is typed.
    for mode in [None, Some(KeyCode::F4), Some(KeyCode::F5)] {
        if let Some(mode) = mode {
            home.key(mode);
        }
        home.key(KeyCode::F1);
        assert!(home.helps() && !page(&home), "{mode:?}");
        home.key(KeyCode::F1);
        assert!(!home.helps(), "{mode:?}");
        if mode.is_some() {
            home.key(KeyCode::Escape);
        }
    }
    // A question waits behind the help.
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    home.key(KeyCode::F1);
    assert!(page(&home) && !home.helps());
    home.key(KeyCode::Enter);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    home.key(KeyCode::F1);
    assert!(!page(&home));
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
}

#[test]
fn an_own_key_opens_and_closes_the_help() {
    let mut home = Home::with_help(&[("one", CHART)]);
    home.change(Edit::Help);
    home.key(KeyCode::F7);
    home.key(KeyCode::Tab);
    assert!(!home.helps());
    let later = |home: &Home| home.app.pointer_epoch.elapsed() + Duration::from_secs(9);
    for open in [true, false, true] {
        home.app.keyboard(KeyCode::F7, None);
        assert_eq!(home.helps(), open);
        // Held down it does only one of the two.
        home.app.repeat_editor_key(later(&home));
        assert_eq!(home.helps(), open);
        home.app.key_up(KeyCode::F7);
    }
}

#[test]
fn the_text_mode_waits_behind_the_help() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.key(KeyCode::F4);
    home.app.update_editor();
    assert!(home.session().ime_allowed);
    home.key(KeyCode::Tab);
    assert!(home.helps());
    home.app.update_editor();
    assert!(
        !home.session().ime_allowed,
        "accents are keys like all others"
    );
    home.press(ModifiersState::empty(), KeyCode::KeyX, Some('x'));
    home.app.editor_ime(Ime::Commit("é".into()));
    home.key(KeyCode::Tab);
    home.app.update_editor();
    assert!(home.session().ime_allowed);
    assert_eq!((home.text(), home.editor().mode()), ("Drag", &Mode::Text));
    home.press(ModifiersState::empty(), KeyCode::KeyX, Some('x'));
    assert_eq!(home.text(), "Dragx");
}

#[test]
fn clicks_mark_and_assign() {
    let mut home = Home::with_help(&[("one", CHART)]);
    let golden = HelpTarget::Command(Edit::Golden);
    home.help_click(golden);
    home.help_click(HelpTarget::Command(Edit::Freestyle));
    assert!(!home.app.help_listens(), "two clicks on two commands");
    home.help_click(golden);
    home.app.editor_wheel(1);
    home.help_click(golden);
    assert!(!home.app.help_listens(), "the list has moved in between");
    home.help_click(golden);
    assert!(home.app.help_listens());
    // The right button is Esc, as everywhere.
    home.app.key_down(KeyCode::Escape, None);
    assert!(!home.app.help_listens() && home.helps());
    home.help_click(HelpTarget::Button(Step::Remove));
    assert!(home.shortcuts(Edit::Golden).is_empty());
    home.help_click(HelpTarget::Button(Step::Close));
    assert!(!home.helps());
    // A click that comes too late finds no help.
    home.help_click(golden);
    assert!(!home.helps());
}

#[test]
fn a_question_about_the_file_stands_before_the_help() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.ctrl(KeyCode::ArrowUp);
    fs::write(home.chart("one"), CHART.replace("End", "Finale")).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyS, Some('s'));
    home.key(KeyCode::Tab);
    home.wait("question", |app| app.game.state == AppState::ConfirmEditor);
    assert!(!home.app.help_listens());
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::Editor);
    assert!(home.helps());
    home.key(KeyCode::Escape);
    assert!(!home.helps());
}

/// Drawn by the whole program and used with the mouse alone, but for the new
/// keys themselves.
#[test]
fn the_program_shows_the_help() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    rsing_ui::i18n::set_language(rsing_library::Language::English);
    let mut home = Home::with_help(&[("one", CHART)]);
    let (gpu, canvas) = promo_film::offscreen(&mut home.app, gpu);
    let draw = |app: &mut App| {
        app.draw();
        rsing_render::readback_rgba8(&gpu, &canvas, 1, 1);
    };
    let click = |app: &mut App, target, button| {
        let action = Action::EditorHelp(target);
        let deadline = Instant::now() + Duration::from_secs(20);
        let position = loop {
            draw(app);
            if let Some(hit) = app.hit_regions.iter().find(|hit| hit.action == action) {
                // On the text; the keys left of it can be targets of their own.
                break [hit.rect.x + hit.rect.w * 0.6, hit.rect.centery()];
            }
            assert!(Instant::now() < deadline, "no {action:?}");
        };
        app.mouse_move(position);
        app.mouse_button(button, true);
        app.mouse_button(button, false);
    };
    let (left, right) = (
        winit::event::MouseButton::Left,
        winit::event::MouseButton::Right,
    );
    // Nothing of the editor can be clicked through the help.
    draw(&mut home.app);
    let hits = &home.app.hit_regions;
    assert!(!hits.is_empty());
    let own = |hit: &HitRegion| matches!(hit.action, Action::EditorHelp(_));
    assert!(hits.iter().all(own), "{hits:?}");

    // The bar beside the list follows the mouse, also when it leaves the bar.
    let sees = |app: &App, command| {
        let action = Action::EditorHelp(HelpTarget::Command(command));
        app.hit_regions.iter().any(|hit| hit.action == action)
    };
    let (first, last) = (Edit::ALL[0], *Edit::ALL.last().unwrap());
    let bar = Action::EditorHelp(HelpTarget::Bar);
    let mut bars = home.app.hit_regions.iter().filter(|hit| hit.action == bar);
    let track = bars
        .next()
        .expect("the list is longer than the window")
        .rect;
    for (y, seen, hidden) in [(9_000.0, last, first), (0.0, first, last)] {
        let app = &mut home.app;
        app.mouse_move([track.centerx(), track.centery()]);
        app.mouse_button(left, true);
        app.mouse_move([5.0, y]);
        app.mouse_button(left, false);
        // Nothing holds it any more.
        app.mouse_move([5.0, track.centery()]);
        draw(app);
        assert!(sees(app, seen) && !sees(app, hidden), "{y}");
    }

    let undo = HelpTarget::Command(Edit::Undo);
    click(&mut home.app, undo, left);
    click(&mut home.app, undo, left);
    assert!(home.app.help_listens());
    home.ctrl(KeyCode::Home);
    assert_eq!(home.shortcuts(Edit::Undo), ["Ctrl+Home"]);
    // The wheel brings a command from further below.
    for _ in 0..6 {
        let wheel = winit::event::MouseScrollDelta::LineDelta(0.0, -1.0);
        home.app.mouse_wheel(wheel);
    }
    let volume = HelpTarget::Command(Edit::VolumeUp);
    click(&mut home.app, volume, left);
    click(&mut home.app, HelpTarget::Button(Step::Replace), left);
    home.key(KeyCode::Home);
    assert_eq!(home.shortcuts(Edit::VolumeUp), ["Home"]);
    click(&mut home.app, HelpTarget::Button(Step::ResetAll), left);
    click(&mut home.app, HelpTarget::Button(Step::Accept), left);
    assert_eq!(home.app.editor_setup.keymap, Keymap::default());
    assert_eq!(home.stored(), Keymap::default());
    click(&mut home.app, volume, right);
    assert!(!home.helps());
    draw(&mut home.app);
    let hits = &home.app.hit_regions;
    assert!(hits
        .iter()
        .any(|hit| matches!(hit.action, Action::Editor(_))));
}
