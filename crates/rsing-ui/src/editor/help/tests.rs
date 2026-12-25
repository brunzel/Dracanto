use super::draw::Frame;
use super::*;
use rsing_render::{Rect, TextRenderer};

const START: Duration = Duration::from_secs(100);

fn nothing(_: Key) -> Option<char> {
    None
}

/// Z and Y as on a German keyboard, and the signs right of the 0.
fn german(key: Key) -> Option<char> {
    match key {
        Key::Z => Some('y'),
        Key::Y => Some('z'),
        Key::Minus => Some('ß'),
        Key::Equal => Some('´'),
        _ => key.name().chars().next().filter(|_| key <= Key::Digit9),
    }
}

/// Z is where the slash of a US keyboard is.
fn dvorak(key: Key) -> Option<char> {
    match key {
        Key::Slash => Some('z'),
        Key::Z => Some(';'),
        Key::T => Some('y'),
        Key::Y => Some('f'),
        _ => None,
    }
}

const US: Keyboard = Keyboard {
    labels: &nothing,
    mac: false,
};

/// The help of a player who presses keys.
struct Player {
    help: Help,
    keymap: Keymap,
    keyboard: Keyboard<'static>,
    now: Duration,
}

impl Player {
    fn at(command: Command) -> Self {
        Self {
            help: Help::new(command),
            keymap: Keymap::default(),
            keyboard: US,
            now: START,
        }
    }

    /// Press keys, separated by spaces. Returns what the last one did.
    fn keys(&mut self, chords: &str) -> Outcome {
        let press = |chord: &str| Press::new(chord.parse().unwrap());
        let presses = chords.split(' ').map(press);
        presses.fold(Outcome::Nothing, |_, press| self.press(press))
    }

    fn press(&mut self, press: Press) -> Outcome {
        let press = Press {
            label: (self.keyboard.labels)(press.chord.key),
            ..press
        };
        self.help
            .key(press, self.now, &mut self.keymap, self.keyboard)
    }

    fn click(&mut self, target: Target, double: bool) -> Outcome {
        let keymap = &mut self.keymap;
        self.help
            .click(target, double, self.now, keymap, self.keyboard)
    }

    fn text(&self) -> String {
        let status = self.help.status(self.now, &self.keymap, self.keyboard);
        status.map(|status| status.text).unwrap_or_default()
    }

    fn level(&self) -> Option<Level> {
        let status = self.help.status(self.now, &self.keymap, self.keyboard);
        status.and_then(|status| status.level)
    }

    /// The shortcuts of a command, as the file has them.
    fn shortcuts(&self, command: Command) -> Vec<String> {
        let own = self.keymap.chords(command).iter();
        own.map(Shortcut::to_string).collect()
    }

    fn sees(&self, command: Command) -> bool {
        let line = line_of(command);
        (self.help.top..self.help.top + self.help.rows.get()).contains(&line)
    }
}

// The list

#[test]
fn every_command_is_in_the_list_once_below_its_group() {
    let lines: Vec<Item> = items().collect();
    assert_eq!(lines.len(), line_count());
    let commands = lines.iter().filter_map(|line| match line {
        Item::Command(command) => Some(*command),
        Item::Title(_) => None,
    });
    assert!(commands.eq(Command::ALL.iter().copied()));
    let mut group = None;
    for line in &lines {
        match line {
            Item::Title(title) => group = Some(*title),
            Item::Command(command) => assert_eq!(Some(command.group()), group),
        }
    }
    let titles = lines.iter().filter(|line| matches!(line, Item::Title(_)));
    assert_eq!(titles.count(), Group::ALL.len());
}

#[test]
fn the_marked_command_is_always_visible() {
    for rows in [2, 7, 17, 40, 500] {
        let mut player = Player::at(Command::Help);
        player.help.rows.set(rows);
        for key in ["Down", "Up"] {
            for _ in Command::ALL {
                assert_eq!(player.keys(key), Outcome::Moved);
                let marked = player.help.selected();
                assert!(player.sees(marked), "{rows} rows: {marked:?}");
                let line = line_of(marked);
                if let Some(Item::Title(_)) = items().nth(line - 1) {
                    assert!(player.help.top < line, "{marked:?} has its title");
                }
            }
        }
        assert_eq!(player.help.selected(), Command::Help);
        for (key, last) in [("PageDown", true), ("PageUp", false)] {
            let mut seen = vec![player.help.selected()];
            for _ in Command::ALL {
                player.keys(key);
                assert!(player.sees(player.help.selected()));
                seen.push(player.help.selected());
            }
            let end = if last {
                Command::PasteInsert5
            } else {
                Command::Help
            };
            assert_eq!(seen.last(), Some(&end), "{rows} rows, {key}");
        }
        player.keys("End");
        assert_eq!(player.help.selected(), Command::PasteInsert5);
        player.keys("Home");
        assert_eq!(
            (player.help.selected(), player.help.top),
            (Command::Help, 0)
        );
    }
}

#[test]
fn a_page_leaves_no_line_out() {
    let mut player = Player::at(Command::Help);
    let rows = player.help.rows.get();
    let mut bottom = rows;
    while player.help.selected() != Command::PasteInsert5 {
        player.keys("PageDown");
        assert!(player.help.top <= bottom, "something was skipped");
        bottom = player.help.top + rows;
    }
    assert_eq!(bottom, line_count());
}

#[test]
fn the_help_opens_at_a_command() {
    for command in Command::ALL.iter().copied() {
        let player = Player::at(command);
        assert_eq!(player.help.selected(), command);
        assert!(player.sees(command));
    }
}

#[test]
fn the_wheel_moves_the_list_and_marks_nothing() {
    let mut player = Player::at(Command::Help);
    player.help.scroll(-1);
    assert_eq!(player.help.top, 0);
    player.help.scroll(3);
    assert_eq!(player.help.top, 6);
    assert_eq!(player.help.selected(), Command::Help);
    player.help.scroll(1000);
    assert_eq!(player.help.top + player.help.rows.get(), line_count());
    // The next arrow comes back to the marked command.
    player.keys("Down");
    assert!(player.sees(Command::Leave));
}

#[test]
fn these_keys_close_the_help() {
    for key in ["Tab", "Escape", "Enter", "Backspace", "Shift+Tab"] {
        let mut player = Player::at(Command::Golden);
        assert_eq!(player.keys(key), Outcome::Closed, "{key}");
        assert_eq!(player.keymap, Keymap::default());
        // The key that opened it may still be down.
        let held = Press {
            repeat: true,
            ..Press::new(key.parse().unwrap())
        };
        assert_eq!(player.press(held), Outcome::Nothing, "{key}");
    }
    let mut player = Player::at(Command::Golden);
    for key in [
        "G",
        "Space",
        "Ctrl+F2",
        "Alt+F9",
        "Shift+Delete",
        "Ctrl+'Z'",
    ] {
        let shortcut: Shortcut = key.parse().unwrap();
        let outcome = player.press(Press::new(shortcut.chord));
        assert_eq!(outcome, Outcome::Nothing, "{key}");
        assert_eq!(player.help.state, State::Looking, "{key}");
    }
    assert_eq!(player.keymap, Keymap::default());
}

#[test]
fn a_held_key_only_walks() {
    let held = |key: &str| Press {
        repeat: true,
        ..Press::new(key.parse().unwrap())
    };
    let mut player = Player::at(Command::Golden);
    assert_eq!(player.press(held("Down")), Outcome::Moved);
    assert_eq!(player.help.selected(), Command::Freestyle);
    for key in ["F2", "Delete", "F9"] {
        assert_eq!(player.press(held(key)), Outcome::Nothing, "{key}");
    }
    // F2 is still down when the new keys are awaited.
    player.keys("F2");
    assert_eq!(player.press(held("F2")), Outcome::Nothing);
    assert!(player.help.listens());
    assert_eq!(player.keymap, Keymap::default());
}

// New shortcuts

#[test]
fn a_new_shortcut_replaces_the_old_ones() {
    let mut player = Player::at(Command::VoiceUp);
    assert_eq!(player.keys("F2"), Outcome::Nothing);
    assert!(player.help.listens());
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
    assert_eq!(player.keys("Ctrl+Home"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::VoiceUp), ["Ctrl+Home"]);
    assert!(!player.help.listens());
    assert_eq!(player.text(), "New shortcut: Ctrl+Home.");
    assert_eq!(player.level(), Some(Level::Done));
    // The news go with the next key.
    player.keys("Down");
    assert_eq!(player.text(), "");
    player.keys("Up");
    assert_eq!(player.text(), "Original shortcut: Ctrl+Alt+PageUp / Num +");
}

#[test]
fn one_more_shortcut_leaves_the_others() {
    let mut player = Player::at(Command::Golden);
    player.keys("Shift+F2");
    assert_eq!(player.text(), "The other shortcuts stay.");
    assert_eq!(player.keys("Ctrl+G"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Golden), ["G", "Ctrl+G"]);
    // Pressed once more it changes nothing.
    assert_eq!(player.keys("Shift+F2 G"), Outcome::Nothing);
    assert_eq!(player.shortcuts(Command::Golden), ["G", "Ctrl+G"]);
    assert_eq!(player.text(), "New shortcut: G.");
}

#[test]
fn esc_gives_up_and_changes_nothing() {
    let mut player = Player::at(Command::Golden);
    for keys in ["F2 Escape", "Shift+F2 Shift+Escape", "F2 F Escape"] {
        assert_eq!(player.keys(keys), Outcome::Nothing, "{keys}");
        assert_eq!(player.help.state, State::Looking, "{keys}");
        assert_eq!(player.text(), "", "{keys}");
    }
    assert_eq!(player.keymap, Keymap::default());
    assert_eq!(player.keys("Escape"), Outcome::Closed);
}

#[test]
fn the_keys_of_the_help_can_be_assigned_too() {
    let mut player = Player::at(Command::Golden);
    for key in ["F2", "Shift+F9", "Enter", "Down", "PageUp", "Delete"] {
        player.keys("F2");
        player.keys(key);
        if let State::Taken { .. } = player.help.state {
            player.keys("Enter");
        }
        assert_eq!(player.shortcuts(Command::Golden), [key]);
    }
    // On a MacBook this is the only key for it.
    player.keys("F2 Ctrl+Shift+Backspace");
    assert_eq!(player.shortcuts(Command::Golden), ["Ctrl+Shift+Delete"]);
}

#[test]
fn reserved_keys_are_refused_with_the_reason() {
    let mut player = Player::at(Command::Golden);
    player.keys("F2");
    for key in ["Tab", "Ctrl+Tab", "F11"] {
        assert_eq!(player.keys(key), Outcome::Nothing, "{key}");
        assert_eq!(player.text(), "This key always has the same meaning.");
        assert_eq!(player.level(), Some(Level::Warning));
        assert!(player.help.listens(), "the next try counts");
    }
    player.help.unusable(player.now);
    assert_eq!(player.text(), "This key cannot be assigned.");
    assert_eq!(player.keys("Ctrl+G"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Golden), ["Ctrl+G"]);
    // Outside of an assignment such a key says nothing.
    player.help.unusable(player.now);
    assert_eq!(player.text(), "New shortcut: Ctrl+G.");
}

#[test]
fn the_way_in_keeps_a_key_that_the_song_list_does_not_need() {
    let mut player = Player::at(Command::Open);
    assert_eq!(player.keys("Delete"), Outcome::Nothing);
    assert_eq!(player.text(), "The editor needs a key to open it.");
    player.keys("F2");
    for key in [
        "G",
        "Shift+G",
        "Ctrl+Alt+G",
        "Down",
        "F5",
        "Ctrl+F",
        "Enter",
    ] {
        assert_eq!(player.keys(key), Outcome::Nothing, "{key}");
        assert_eq!(player.text(), "The song list needs this key.", "{key}");
    }
    // It means something else in the editor only.
    assert_eq!(player.keys("Ctrl+C"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Open), ["Ctrl+C"]);
    assert_eq!(player.shortcuts(Command::CopyLine), ["Ctrl+C"]);
    player.keys("Shift+F2 Ctrl+E");
    assert_eq!(player.keys("Delete"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Open), ["Ctrl+C"]);
}

#[test]
fn help_and_leaving_keep_their_keys() {
    let mut player = Player::at(Command::Help);
    assert_eq!(player.keys("Delete"), Outcome::Nothing);
    assert_eq!(player.text(), "This key always has the same meaning.");
    player.keys("F2 F1");
    assert_eq!(player.shortcuts(Command::Help), ["Tab", "F1"]);
    player.keys("F2 Tab");
    assert_eq!(player.shortcuts(Command::Help), ["Tab"]);
}

#[test]
fn a_taken_shortcut_changes_hands_only_with_enter() {
    let mut player = Player::at(Command::Golden);
    assert_eq!(player.keys("F2 F"), Outcome::Nothing);
    let text = "F already has a command: Freestyle note on or off";
    assert_eq!(player.text(), text);
    assert_eq!(player.level(), Some(Level::Warning));
    assert_eq!(player.keymap, Keymap::default(), "only asked");
    // Nothing else is an answer.
    for key in ["Space", "Tab", "Down", "F2", "Backspace"] {
        assert_eq!(player.keys(key), Outcome::Nothing, "{key}");
        assert_eq!(player.text(), text, "{key}");
    }
    player.keys("Escape");
    assert_eq!(player.keymap, Keymap::default());
    assert_eq!(player.keys("F2 F Enter"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Golden), ["F"]);
    assert_eq!(player.shortcuts(Command::Freestyle), [""; 0]);
    assert_eq!(
        player.text(),
        "New shortcut: F. Taken from: Freestyle note on or off"
    );
    // The other one has nothing to remove any more.
    assert_eq!(player.keys("Down Delete"), Outcome::Nothing);
    assert_eq!(player.text(), "The command has no shortcut.");
    assert_eq!(player.keys("F2 G"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Freestyle), ["G"]);
}

#[test]
fn a_command_with_two_shortcuts_loses_only_one() {
    let mut player = Player::at(Command::Golden);
    player.keys("F2 NumpadAdd Enter");
    assert_eq!(player.shortcuts(Command::VoiceUp), ["Ctrl+Alt+PageUp"]);
}

#[test]
fn delete_removes_the_marked_shortcut() {
    let mut player = Player::at(Command::VoiceUp);
    assert_eq!(player.keys("Right Right Right"), Outcome::Moved);
    assert_eq!(player.keys("Delete"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::VoiceUp), ["Ctrl+Alt+PageUp"]);
    assert_eq!(player.text(), "Shortcut removed: Num +");
    assert_eq!(player.keys("Delete"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::VoiceUp), [""; 0]);
    // The next command begins with its first one.
    player.keys("Down Right Up Down Delete");
    assert_eq!(player.shortcuts(Command::VoiceDown), ["NumpadSubtract"]);
    // A new one is marked at once.
    player.keys("Shift+F2 Ctrl+Home Delete");
    assert_eq!(player.shortcuts(Command::VoiceDown), ["NumpadSubtract"]);
}

#[test]
fn one_command_or_all_get_their_original_keys_back() {
    let mut player = Player::at(Command::Golden);
    assert_eq!(player.keys("F9"), Outcome::Nothing);
    assert_eq!(player.text(), "The command has its original shortcut.");
    player.keys("F2 F Enter Down F2 G");
    assert_eq!(player.keys("F9"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Freestyle), ["F"]);
    assert_eq!(player.shortcuts(Command::Golden), [""; 0]);
    assert_eq!(
        player.text(),
        "The command has its original shortcut. Taken from: Golden note on or off"
    );

    // All only after a question.
    assert_eq!(player.keys("Shift+F9"), Outcome::Nothing);
    let text = "Give all commands their original shortcuts again?";
    assert_eq!(player.text(), text);
    assert_eq!(player.keys("Shift+F9 Down"), Outcome::Nothing);
    assert_eq!(player.text(), text);
    player.keys("Escape");
    assert_ne!(player.keymap, Keymap::default());
    assert_eq!(player.keys("Shift+F9 Enter"), Outcome::Changed);
    assert_eq!(player.keymap, Keymap::default());
    // With nothing to change there is nothing to ask.
    assert_eq!(player.keys("Shift+F9"), Outcome::Nothing);
    assert_eq!(player.help.state, State::Looking);
    assert_eq!(player.text(), "All commands have their original shortcuts.");
}

#[test]
fn silence_is_explained_after_some_seconds() {
    let mut player = Player::at(Command::Golden);
    player.keys("F2");
    player.now += Duration::from_millis(3_900);
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
    player.now += Duration::from_millis(100);
    assert!(player.text().starts_with("Nothing arrived? "));
    // A key that is refused has arrived.
    player.keys("Tab");
    player.now += Duration::from_secs(60);
    assert_eq!(player.text(), "This key always has the same meaning.");
    player.keys("Escape F2");
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
}

#[test]
fn a_failed_save_is_an_error() {
    let mut player = Player::at(Command::Golden);
    player.keys("F2 Ctrl+G");
    player.help.not_saved("The disk is full.".into());
    assert_eq!(player.level(), Some(Level::Error));
    assert_eq!(
        player.text(),
        "The shortcuts could not be saved. The disk is full."
    );
}

// The mouse

#[test]
fn a_click_marks_and_a_second_one_assigns() {
    let mut player = Player::at(Command::Help);
    // The first command of a group whose title is above the list.
    player.help.top = line_of(Command::Golden);
    let golden = Target::Command(Command::Golden);
    let top = player.help.top;
    assert_eq!(player.click(golden, false), Outcome::Moved);
    assert_eq!(player.help.selected(), Command::Golden);
    assert_eq!(player.help.top, top, "nothing moves under the pointer");
    assert_eq!(player.click(golden, true), Outcome::Nothing);
    assert!(player.help.listens());
    // A click elsewhere gives up.
    player.click(Target::Command(Command::Freestyle), false);
    assert_eq!(player.help.state, State::Looking);
    assert_eq!(player.help.selected(), Command::Freestyle);
    assert_eq!(player.keymap, Keymap::default());
}

#[test]
fn a_click_chooses_one_of_several_shortcuts() {
    let mut player = Player::at(Command::Help);
    player.click(Target::Shortcut(Command::VoiceUp, 1), false);
    player.click(Target::Button(Step::Remove), false);
    assert_eq!(player.shortcuts(Command::VoiceUp), ["Ctrl+Alt+PageUp"]);
}

#[test]
fn the_buttons_do_what_their_keys_do() {
    let keys = |keys: &str| {
        let mut player = Player::at(Command::VoiceUp);
        player.keys("F2 F Enter");
        let outcome = player.keys(keys);
        (outcome, player)
    };
    let states = ["Left", "F2", "F2 G", "Shift+F9"];
    let mut steps = Vec::new();
    for before in states {
        for (step, key, _) in keys(before).1.help.buttons() {
            let (outcome, pressed) = keys(&format!("{before} {key}"));
            let mut clicked = keys(before).1;
            assert_eq!(
                clicked.click(Target::Button(*step), false),
                outcome,
                "{step:?}"
            );
            assert_eq!(clicked.keymap, pressed.keymap, "{step:?}");
            assert_eq!(clicked.help.state, pressed.help.state, "{step:?}");
            assert_eq!(clicked.text(), pressed.text(), "{step:?}");
            steps.push(*step);
        }
    }
    use Step::*;
    let all = [
        Replace, Add, Remove, Reset, ResetAll, Close, Cancel, Accept, Cancel, Accept, Cancel,
    ];
    assert_eq!(steps, all);
}

// Keyboards

#[test]
fn a_shortcut_that_another_command_has_on_this_keyboard_is_marked() {
    let mut player = Player::at(Command::SplitNote);
    assert_eq!(player.text(), "");
    player.keyboard.labels = &dvorak;
    let reach = |command: Command, keymap: &Keymap| {
        let own = keymap.chords(command)[0];
        keymap.reach(command, own, dvorak)
    };
    // Ctrl+Z is on the key of Ctrl+/.
    let split = reach(Command::SplitNote, &player.keymap);
    assert_eq!(split, Reach::Taken(Command::Undo));
    assert_eq!(reach(Command::Undo, &player.keymap), Reach::Works);
    let text = "On your keyboard these keys do something else: Undo";
    assert_eq!(player.text(), text);
    assert_eq!(player.level(), Some(Level::Warning));
    player.keys("F2 Ctrl+Home");
    player.keys("Down Up");
    assert_eq!(player.text(), "Original shortcut: Ctrl+Z");

    // No key has the letter Z, but others are known.
    player = Player::at(Command::Undo);
    player.keyboard.labels = &|key| Some(if key == Key::Z { 'q' } else { 'x' });
    assert_eq!(player.text(), "Your keyboard has no key for Ctrl+Z.");
}

#[test]
fn everything_works_on_the_usual_keyboards() {
    for labels in [nothing, german] {
        let keymap = Keymap::default();
        for command in Command::ALL.iter().copied() {
            for own in keymap.chords(command) {
                let reach = keymap.reach(command, *own, labels);
                assert_eq!(reach, Reach::Works, "{command:?}");
            }
        }
    }
}

#[test]
fn keys_of_an_unknown_keyboard_are_pointed_out() {
    let keymap = Keymap::default();
    let all = |key: Key| key.has_sign().then_some('x');
    let guess = |labels: &dyn Fn(Key) -> Option<char>| {
        let keyboard = Keyboard { labels, mac: false };
        guessed(&keymap, keyboard)
    };
    assert!(guess(&nothing));
    assert!(!guess(&all));
    // One key that no command has does not matter, one that has does.
    assert!(!guess(&|key| all(key).filter(|_| key != Key::Q)));
    assert!(guess(&|key| all(key).filter(|_| key != Key::Slash)));
}

// The picture

fn text_of(status: Option<Status>) -> String {
    status.map(|status| status.text).unwrap_or_default()
}

const SIZES: [(f32, f32); 5] = [
    (640.0, 360.0),
    (1280.0, 720.0),
    (1280.0, 1024.0),
    (2560.0, 1080.0),
    (3840.0, 2160.0),
];

#[test]
fn the_parts_of_the_help_lie_side_by_side() {
    for (w, h) in SIZES {
        let frame = Frame::new(w, h);
        let screen = Rect::new(0.0, 0.0, w, h);
        let inside = |a: Rect, b: Rect| {
            a.x >= b.x && a.y >= b.y && a.right() <= b.right() && a.bottom() <= b.bottom()
        };
        assert!(inside(frame.panel, screen));
        let parts = [frame.title, frame.list, frame.status, frame.buttons];
        for part in parts {
            assert!(inside(part, frame.panel), "{w}x{h}: {part:?}");
        }
        for pair in parts.windows(2) {
            assert!(pair[0].bottom() <= pair[1].y, "{w}x{h}: {pair:?}");
        }
        assert!(frame.rows() >= 16, "{w}x{h}: {}", frame.rows());
    }
}

/// Everything that the help can say fits, on every system and in every
/// language. The smallest size is the worst one, because letters have whole
/// sizes when they shrink.
#[test]
fn every_text_fits_in_every_language() {
    let mut text = TextRenderer::embedded_only();
    let before = crate::i18n::language();
    for language in rsing_library::Language::ALL {
        crate::i18n::set_language(language);
        let english = language == rsing_library::Language::English;
        for (w, h) in &SIZES[..if english { SIZES.len() } else { 1 }] {
            for mac in [false, true] {
                let mut player = Player::at(Command::Help);
                player.keyboard = Keyboard {
                    labels: &german,
                    mac,
                };
                let texts = (0..=6).map(|at| {
                    // Each of these ends in another text.
                    let keys = [
                        "End Shift+F2 Ctrl+Alt+Shift+PageDown",
                        "Enter",
                        "F2",
                        "Tab",
                        "Escape Shift+F9",
                        "Escape F9",
                        "Shift+F9 Enter",
                    ][at];
                    player.keys(keys);
                    player.text()
                });
                let texts: Vec<String> = texts.collect();
                super::draw::check(&mut text, &player.keymap, player.keyboard, *w, *h, &texts)
                    .unwrap_or_else(|what| panic!("{language:?} {w}x{h} mac {mac}: {what}"));
            }
        }
    }
    crate::i18n::set_language(before);
}

#[test]
fn a_sign_that_the_fonts_lack_gives_way_to_the_us_name() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    let hebrew = |key| match key {
        Key::G => Some('ע'),
        Key::F => Some('Ж'),
        _ => None,
    };
    let help = Help::new(Command::Golden);
    let view = HelpView {
        help: &help,
        keymap: &Keymap::default(),
        keyboard: Keyboard {
            labels: &hebrew,
            mac: false,
        },
        now: START,
        blink: true,
    };
    let mut picture = |view: &HelpView| {
        let (mut list, mut hits) = (rsing_render::DrawList::new(), Vec::new());
        draw(view, &gpu, &mut text, &mut list, 1280.0, 720.0, &mut hits);
        hits
    };
    let hits = picture(&view);
    let laid = help.laid.borrow();
    assert_eq!(laid.names(Command::Golden), ["G"]);
    assert_eq!(laid.names(Command::Freestyle), ["Ж"]);
    drop(laid);

    // Every line that is seen can be clicked, and so can the buttons.
    let frame = Frame::new(1280.0, 720.0);
    let shown = items().skip(help.top).take(frame.rows());
    let commands: Vec<Target> = shown
        .filter_map(|item| match item {
            Item::Command(command) => Some(Target::Command(command)),
            Item::Title(_) => None,
        })
        .collect();
    let clicks = |target: Target| {
        let action = crate::pointer::Action::EditorHelp(target);
        hits.iter().filter(|hit| hit.action == action).count()
    };
    assert!(commands.iter().all(|target| clicks(*target) == 1));
    let buttons = help.buttons();
    assert!(buttons
        .iter()
        .all(|(step, ..)| clicks(Target::Button(*step)) == 1));

    // The same picture again measures nothing again.
    let before = help.laid.borrow().line_of(Command::Golden);
    picture(&view);
    let after = help.laid.borrow().line_of(Command::Golden);
    assert!(std::rc::Rc::ptr_eq(&before, &after));
}

#[test]
fn news_and_questions_are_said_in_the_language_of_the_player() {
    // A text that is kept would stay English when the language changes.
    let mut player = Player::at(Command::Golden);
    player.keys("F2 F");
    let before = crate::i18n::language();
    crate::i18n::set_language(rsing_library::Language::German);
    let status = player.help.status(START, &player.keymap, US);
    let help = Command::Freestyle.help();
    crate::i18n::set_language(before);
    assert!(text_of(status).ends_with(&help));
}
