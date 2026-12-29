use super::draw::{fitting, next_line, Frame};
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
fn the_bar_beside_the_commands_can_be_dragged() {
    let mut player = Player::at(Command::ALL[0]);
    let track = Rect::new(1200.0, 80.0, 6.0, 500.0);
    let grab = player.help.grab(track, 81.0).unwrap();
    assert_eq!(player.help.top, 0, "it does not jump");
    player.help.drag(grab, 9_000.0);
    assert_eq!(player.help.top, player.help.last_top());
    player.help.drag(grab, -9_000.0);
    assert_eq!(player.help.top, 0);
    // A click beside the thumb brings it there.
    player.help.grab(track, 330.0).unwrap();
    assert!(player.help.top.abs_diff(player.help.last_top() / 2) <= 1);
    assert_eq!(player.help.selected(), Command::ALL[0], "it marks nothing");
    // A list that is seen as a whole has no bar.
    player.help.rows.set(line_count());
    assert!(player.help.grab(track, 81.0).is_none());
}

#[test]
fn a_change_brings_back_a_command_that_was_scrolled_away() {
    for key in ["F2", "Shift+F2", "Delete", "F9"] {
        let mut player = Player::at(Command::Leave);
        player.help.scroll(1000);
        assert!(!player.sees(Command::Leave));
        player.keys(key);
        assert!(player.sees(Command::Leave), "{key}");
    }
}

#[test]
fn these_keys_close_the_help() {
    for key in ["Tab", "F1", "Escape", "Enter", "Backspace", "Shift+Tab"] {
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
fn a_new_shortcut_replaces_the_old_one() {
    let mut player = Player::at(Command::Golden);
    assert_eq!(player.keys("F2"), Outcome::Nothing);
    assert!(player.help.listens());
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
    assert_eq!(player.keys("Ctrl+Home"), Outcome::Changed);
    assert_eq!(player.shortcuts(Command::Golden), ["Ctrl+Home"]);
    assert!(!player.help.listens());
    assert_eq!(player.text(), "New shortcut: Ctrl+Home.");
    assert_eq!(player.level(), Some(Level::Done));
    // The news go with the next key.
    player.keys("Down");
    assert_eq!(player.text(), "");
    player.keys("Up");
    assert_eq!(player.text(), "Original shortcut: G");
}

#[test]
fn of_several_shortcuts_only_the_marked_one_is_replaced() {
    let up = Command::VoiceUp;
    let mut player = Player::at(up);
    player.click(Target::Shortcut(up, 1), false);
    player.click(Target::Shortcut(up, 1), true);
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
    assert_eq!(player.keys("Ctrl+Home"), Outcome::Changed);
    assert_eq!(player.shortcuts(up), ["Ctrl+Alt+PageUp", "Ctrl+Home"]);
    // The new one is marked now.
    player.keys("F2 F Enter");
    assert_eq!(player.shortcuts(up), ["Ctrl+Alt+PageUp", "F"]);
    player.keys("Left F2 Ctrl+End");
    assert_eq!(player.shortcuts(up), ["Ctrl+End", "F"]);
    player.keys("Down Up");
    assert_eq!(player.text(), "Original shortcut: Ctrl+Alt+PageUp / Num +");
    // Pressing the other one leaves only that.
    player.keys("F2 F");
    assert_eq!(player.shortcuts(up), ["F"]);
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
    player.keys("F2 F7");
    assert_eq!(player.shortcuts(Command::Help), ["Tab", "F1", "F7"]);
    player.keys("F2 Tab");
    assert_eq!(player.shortcuts(Command::Help), ["Tab", "F1"]);
}

#[test]
fn the_players_own_key_for_the_help_closes_it_too() {
    let mut player = Player::at(Command::Help);
    player.keys("Shift+F2 Ctrl+G Shift+F2 Down Enter Shift+F2 F9");
    let own = ["Tab", "F1", "Ctrl+G", "Down", "F9"];
    assert_eq!(player.shortcuts(Command::Help), own);
    for key in ["F1", "Ctrl+G"] {
        assert_eq!(player.keys(key), Outcome::Closed, "{key}");
        // It is still down from opening the help.
        let held = Press {
            repeat: true,
            ..Press::new(key.parse().unwrap())
        };
        assert_eq!(player.press(held), Outcome::Nothing, "{key}");
    }
    // These have a meaning here.
    assert_eq!(player.keys("Down"), Outcome::Moved);
    assert_eq!(player.keys("F9"), Outcome::Nothing);
    // While new keys are awaited it is only refused or taken.
    player.keys("F2");
    assert_eq!(player.keys("F1"), Outcome::Nothing);
    assert_eq!(
        player.text(),
        "F1 already has a command: Open or close this help"
    );
    assert_eq!(player.keys("F1"), Outcome::Nothing);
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

/// Dvorak has Z on the key that splits a note.
#[test]
fn a_command_with_its_original_keys_takes_none_from_others() {
    let mut player = Player::at(Command::SplitNote);
    player.keyboard.labels = &dvorak;
    let crossed = "On your keyboard these keys do something else: Undo";
    assert_eq!(player.text(), crossed);
    assert_eq!(player.keys("F9"), Outcome::Nothing);
    assert_eq!(player.keymap, Keymap::default());
    assert_eq!(player.text(), "The command has its original shortcut.");
    // Also after other keys: they are the original ones again.
    assert_eq!(player.keys("F2 Ctrl+Home F9"), Outcome::Changed);
    assert_eq!(player.text(), "The command has its original shortcut.");
    assert_eq!(player.keymap, Keymap::default());
    player.keys("Down Up");
    assert_eq!(player.text(), crossed);
}

#[test]
fn silence_is_explained_after_some_seconds() {
    let mut player = Player::at(Command::Golden);
    player.keys("F2");
    player.now += Duration::from_millis(3_900);
    assert_eq!(player.text(), "The new shortcut replaces the old one.");
    player.now += Duration::from_millis(100);
    assert!(player.text().starts_with("Nothing arrived? "));
    // A key that is refused has arrived. The time begins anew.
    player.keys("Tab");
    player.now += Duration::from_millis(3_900);
    assert_eq!(player.text(), "This key always has the same meaning.");
    assert_eq!(player.level(), Some(Level::Warning));
    player.now += Duration::from_millis(100);
    assert!(player.text().starts_with("Nothing arrived? "));
    assert_eq!(player.level(), None);
    player.help.unusable(player.now);
    assert_eq!(player.text(), "This key cannot be assigned.");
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

/// As on Linux, where a key tells its sign only when it is pressed.
#[test]
fn a_keyboard_that_is_known_in_part_is_no_reason_to_warn() {
    let mut text = TextRenderer::embedded_only();
    let warns = |text: &mut TextRenderer, command, labels: &'static dyn Fn(Key) -> Option<char>| {
        let mut player = Player::at(command);
        player.keyboard.labels = labels;
        let crossed_out = !player.line(text, command).works();
        assert_eq!(crossed_out, !player.text().is_empty(), "{command:?}");
        crossed_out
    };
    // The first undo on a German keyboard, or the first redo.
    assert!(!warns(&mut text, Command::Redo, &|key| (key == Key::Y)
        .then_some('z')));
    assert!(!warns(&mut text, Command::Undo, &|key| (key == Key::Z)
        .then_some('y')));
    // On Dvorak one press tells enough about this one.
    assert!(warns(&mut text, Command::SplitNote, &|key| {
        (key == Key::Slash).then_some('z')
    }));
}

#[test]
fn the_letters_of_a_turkish_keyboard_are_drawn_as_they_are_printed() {
    let mut text = TextRenderer::embedded_only();
    let mut player = Player::at(Command::Golden);
    player.keyboard.labels = &|key| match key {
        Key::G => Some('ı'),
        Key::F => Some('i'),
        _ => None,
    };
    for (command, sign) in [(Command::Golden, "I"), (Command::Freestyle, "İ")] {
        assert_eq!(player.line(&mut text, command).names(), [sign]);
        assert!(text.embeds(sign, rsing_render::FontSpec::body(13.0)));
    }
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

impl Player {
    fn view(&self) -> HelpView<'_> {
        HelpView {
            help: &self.help,
            keymap: &self.keymap,
            keyboard: self.keyboard,
            now: self.now,
        }
    }

    fn line(&self, text: &mut TextRenderer, command: Command) -> std::rc::Rc<super::draw::Line> {
        next_line(&self.view(), text, SIZES[1], command)
    }
}

#[test]
fn a_line_is_measured_once_until_something_changes() {
    let mut text = TextRenderer::embedded_only();
    let golden = Command::Golden;
    let mut player = Player::at(golden);
    let same = |a: &std::rc::Rc<_>, b: &std::rc::Rc<_>| std::rc::Rc::ptr_eq(a, b);
    let first = player.line(&mut text, golden);
    player.keys("Down Up Left F2 Escape");
    assert!(same(&first, &player.line(&mut text, golden)));
    let larger = next_line(&player.view(), &mut text, SIZES[2], golden);
    assert!(!same(&first, &larger));

    let first = player.line(&mut text, golden);
    crate::i18n::set_language(rsing_library::Language::German);
    let german = player.line(&mut text, golden);
    crate::i18n::set_language(rsing_library::Language::English);
    assert!(!same(&first, &german));

    // The help shows new keys at once, also those that another command lost.
    for (keys, own, other) in [
        ("Delete", &[][..], &["F"][..]),
        ("F9", &["G"], &["F"]),
        ("F2 Ctrl+Home", &["Ctrl", "Home"], &["F"]),
        ("F2 F Enter", &["F"], &[]),
        ("Shift+F9 Enter", &["G"], &["F"]),
    ] {
        assert_eq!(player.keys(keys), Outcome::Changed, "{keys}");
        assert_eq!(player.line(&mut text, golden).names(), own, "{keys}");
        let freestyle = player.line(&mut text, Command::Freestyle);
        assert_eq!(freestyle.names(), other, "{keys}");
    }
}

/// On Linux only the presses tell what is on the keys.
#[test]
fn a_press_shows_what_is_printed_on_its_key() {
    let mut text = TextRenderer::embedded_only();
    let pressed = Cell::new(false);
    let labels = |key| (pressed.get() && key == Key::Semicolon).then_some('ö');
    let keyboard = Keyboard {
        labels: &labels,
        mac: false,
    };
    let (mut help, mut keymap) = (Help::new(Command::Golden), Keymap::default());
    let semicolon = Press::new("Semicolon".parse().unwrap());
    let golden = Command::Golden;
    keymap.assign(golden, semicolon, None).unwrap();
    let mut names = |help: &Help, keymap: &Keymap| {
        let view = HelpView {
            help,
            keymap,
            keyboard,
            now: START,
        };
        next_line(&view, &mut text, SIZES[1], golden).names()
    };
    assert_eq!(names(&help, &keymap), ["G", ";"]);
    pressed.set(true);
    help.key(semicolon, START, &mut keymap, keyboard);
    assert_eq!(names(&help, &keymap), ["G", "Ö"]);
}

#[test]
fn the_marked_shortcut_is_always_among_those_that_are_shown() {
    let fit = |widths: &[f32], marked: usize, room: f32| {
        let (scale, shown) = fitting(widths, 10.0, room, marked);
        assert!(shown.contains(&marked), "{marked} of {widths:?} in {room}");
        let gaps = 10.0 * (shown.len() - 1) as f32;
        let width = widths[shown.clone()].iter().sum::<f32>() + gaps;
        assert!(width * scale <= room + 0.01, "{widths:?} in {room}");
        (scale, shown)
    };
    let five = [100.0; 5];
    // Enough room, a little less, and too little for all of them.
    for marked in 0..5 {
        assert_eq!(fit(&five, marked, 540.0), (1.0, 0..5));
        assert_eq!(fit(&five, marked, 432.0), (0.8, 0..5));
    }
    // The smallest size is 0.7, so there is room for three.
    let shown: Vec<_> = (0..5).map(|marked| fit(&five, marked, 224.0).1).collect();
    assert_eq!(shown, [0..3, 0..3, 0..3, 1..4, 2..5]);
    // A single one can be too wide for the smallest size.
    let (scale, shown) = fit(&[100.0, 900.0, 100.0], 1, 300.0);
    assert_eq!(shown, 1..2);
    assert!(scale < 0.7);
}

/// What the picture has in the line of a command.
struct Drawn {
    list: rsing_render::DrawList,
    hits: Vec<crate::pointer::HitRegion>,
}

impl Drawn {
    fn new(player: &Player, gpu: &rsing_render::Gpu, text: &mut TextRenderer) -> Self {
        let (mut list, mut hits) = (rsing_render::DrawList::new(), Vec::new());
        let (w, h) = SIZES[1];
        draw(&player.view(), gpu, text, &mut list, w, h, &mut hits);
        Self { list, hits }
    }

    fn place(&self, target: Target) -> Option<Rect> {
        let action = crate::pointer::Action::EditorHelp(target);
        let hit = self.hits.iter().find(|hit| hit.action == action);
        hit.map(|hit| hit.rect)
    }

    /// Whether the line of the command has a shape like this one in it, with
    /// the same kind, height and color.
    fn has(&self, command: Command, draw: impl Fn(&mut rsing_render::DrawList)) -> bool {
        let line = self.place(Target::Command(command)).expect("visible");
        let mut like = rsing_render::DrawList::new();
        draw(&mut like);
        let like = like.items[0];
        self.list.items.iter().any(|item| {
            let [_, y, _, h] = item.pos_size;
            (line.y..line.bottom()).contains(&(y + h / 2.0))
                && item.params[0] == like.params[0]
                && (h - like.pos_size[3]).abs() < 0.01
                && item.color == like.color
        })
    }

    /// A line through the keys.
    fn crossed_out(&self, command: Command) -> bool {
        self.has(command, |list| {
            list.line(0.0, 0.0, 50.0, 0.0, 2.0, rsing_render::GOLD)
        })
    }

    fn dotted(&self, command: Command) -> bool {
        self.has(command, |list| {
            list.circle(0.0, 0.0, 6.0, rsing_render::ACCENT2)
        })
    }
}

#[test]
fn the_picture_marks_changed_and_useless_keys_and_every_shortcut_can_be_clicked() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::embedded_only();
    // Ctrl+Z is on the key of Ctrl+/ on this keyboard.
    let (split, next) = (
        Command::SplitNote,
        Command::ALL[Command::SplitNote as usize + 1],
    );
    let mut player = Player::at(split);
    let picture = Drawn::new(&player, &gpu, &mut text);
    assert!(!picture.crossed_out(split));
    player = Player::at(split);
    player.keyboard.labels = &dvorak;
    let picture = Drawn::new(&player, &gpu, &mut text);
    assert!(picture.crossed_out(split) && !picture.crossed_out(next));
    assert!(!picture.dotted(split) && !picture.dotted(next));
    player.keys("F2 Ctrl+Home");
    let picture = Drawn::new(&player, &gpu, &mut text);
    assert!(!picture.crossed_out(split));
    assert!(picture.dotted(split) && !picture.dotted(next));

    // Of too many, the marked one is there.
    let mut player = Player::at(Command::Golden);
    for key in ["Down", "Up", "Left", "Right", "Home", "End"] {
        player.keys(&format!("Shift+F2 Ctrl+Alt+Shift+{key} Enter"));
        player.help.mark(Command::Golden);
    }
    let count = player.shortcuts(Command::Golden).len();
    for (key, marked) in [
        ("Left", 0),
        ("Right Right Right Right Right Right", count - 1),
    ] {
        player.keys(key);
        let picture = Drawn::new(&player, &gpu, &mut text);
        let shown = |at| {
            picture
                .place(Target::Shortcut(Command::Golden, at))
                .is_some()
        };
        assert!(shown(marked) && !(0..count).all(shown), "{marked}");
    }

    // One shortcut is clicked with its line, several one by one.
    let mut player = Player::at(Command::VoiceUp);
    for (keys, count) in [("Left", 2), ("Shift+F2 Ctrl+Home", 3), ("Delete Delete", 0)] {
        player.keys(keys);
        let picture = Drawn::new(&player, &gpu, &mut text);
        let place = |at| picture.place(Target::Shortcut(Command::VoiceUp, at));
        let places: Vec<Rect> = (0..5).map_while(place).collect();
        assert_eq!(places.len(), count, "{keys}");
        let line = picture.place(Target::Command(Command::VoiceUp)).unwrap();
        assert!(places
            .iter()
            .all(|place| place.y == line.y && place.x > line.x));
        assert!(places.windows(2).all(|pair| pair[0].right() < pair[1].x));
    }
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
