//! Real button events on the editor, including the keyboard for text and
//! shortcuts. As in the keyboard tests, the song exists only for this test.
use super::*;
use crate::gamepad::tests::{press, KeysAgain};
use rsing_platform::gamepad::Button::{self, *};

fn buttons(home: &mut Home, buttons: &[Button]) {
    for &button in buttons {
        press(&mut home.app, button);
    }
}

#[test]
fn the_editor_guide_shows_the_actual_controller_commands() {
    use rsing_render::{PadSign, PadStyle};
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.app.settings.pad_signs = rsing_library::PadSigns::Xbox;
    home.app.settings.pad_swapped = true;
    let labels = home.app.editor_pad_labels();
    for (command, sign) in [
        (Edit::Leave, PadSign::South),
        (Edit::Undo, PadSign::LeftShoulder),
        (Edit::Help, PadSign::North),
        (Edit::NoteUp, PadSign::RightTrigger),
        (Edit::EditBpm, PadSign::View),
    ] {
        assert!(
            labels.contains(&(command, sign.text(PadStyle::Xbox))),
            "{command:?}"
        );
    }
}

#[test]
fn the_controller_checks_edits_and_saves_a_song() {
    let _reset = KeysAgain;
    let mut home = home(&[("one", CHART)]);
    home.app.open_chart_check(0);
    let deadline = Instant::now() + Duration::from_secs(10);
    while home.app.tools.check.as_ref().unwrap().ui.report.is_none() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(1));
        home.app.poll_tools();
    }
    buttons(&mut home, &[RightTrigger, South]);
    home.await_open();
    buttons(&mut home, &[Right, Down]);
    assert_eq!(home.cursor().0, 1);
    let pitch = home.pitch();
    buttons(&mut home, &[RightTrigger]);
    assert_eq!(home.pitch(), pitch + 1);
    buttons(&mut home, &[LeftShoulder]);
    assert_eq!(home.pitch(), pitch);
    buttons(&mut home, &[RightShoulder]);
    assert_eq!(home.pitch(), pitch + 1);
    let before = home.text().to_string();
    buttons(&mut home, &[LeftStick]);
    assert_eq!(home.app.letters_text(), before);
    buttons(&mut home, &[West, South]);
    assert_ne!(home.app.letters_text(), before);
    buttons(&mut home, &[Start]);
    assert_eq!(home.editor().mode(), &Mode::Normal);
    let expected = home.editor().doc().to_bytes(rsing_format::Layout::Absolute);
    buttons(&mut home, &[Start]);
    home.wait("saved", |app| app.editor.as_ref().unwrap().saves.is_empty());
    assert_eq!(std::fs::read(home.chart("one")).unwrap(), expected);
    buttons(&mut home, &[East]);
    assert_eq!(home.app.game.state, AppState::ConfirmEditor);
    buttons(&mut home, &[South]);
    home.wait("closed", |app| app.game.state == AppState::SongSelect);
}

#[test]
fn the_controller_can_change_keyboard_shortcuts_and_run_commands() {
    let _reset = KeysAgain;
    let mut home = home(&[("one", CHART)]);
    home.open();
    // Mark Undo, change its keyboard shortcut to Shift+Ctrl+Z, then reset it.
    buttons(&mut home, &[North, Down, Down, LeftShoulder]);
    assert!(home.app.help_listens());
    buttons(&mut home, &[West, South]);
    assert!(!home.app.help_listens());
    assert!(home.app.editor_setup.keymap.changed(Edit::Undo));
    buttons(&mut home, &[North]);
    assert!(!home.app.editor_setup.keymap.changed(Edit::Undo));
    // The same list can run a command even if no key is assigned.
    buttons(&mut home, &[East, RightTrigger]);
    let changed = home.pitch();
    buttons(&mut home, &[North, West, South]);
    assert_eq!(home.pitch(), changed - 1);
    assert!(home.app.editor_setup.keymap.chords(Edit::Undo).is_empty());
    buttons(&mut home, &[RightTrigger, LeftShoulder]);
    assert_eq!(home.pitch(), changed - 1, "pad bindings stay independent");
    buttons(&mut home, &[North, Start, South, East]);
    assert!(!home.app.editor_setup.keymap.changed(Edit::Undo));
    assert!(home.app.editor_commands().is_none());
}

#[test]
fn the_controller_can_reach_bpm_and_cancel_without_changing_it() {
    let _reset = KeysAgain;
    let mut home = home(&[("one", CHART)]);
    home.open();
    let before = home.editor().doc().bpm();
    buttons(&mut home, &[North]);
    for _ in Edit::ALL {
        if home.app.editor_commands().unwrap().selected() == Edit::EditBpm {
            break;
        }
        buttons(&mut home, &[Down]);
    }
    buttons(&mut home, &[South]);
    assert!(matches!(home.editor().mode(), Mode::Bpm(_)));
    assert!(!home.app.letters_text().is_empty());
    buttons(&mut home, &[West, East]);
    assert!(home.app.letters_text().is_empty());
    buttons(&mut home, &[North, Down]);
    assert!(home.app.editor_commands().unwrap().to_run().is_none());
    buttons(&mut home, &[South]);
    assert!(matches!(home.editor().mode(), Mode::Bpm(_)));
    buttons(&mut home, &[RightTrigger, East]);
    assert_eq!(home.editor().mode(), &Mode::Normal);
    assert_eq!(home.editor().doc().bpm(), before);
    assert!(!home.editor().unsaved());
}

#[test]
fn the_editor_actions_offer_all_commands_and_a_decimal_keypad_with_swapped_buttons() {
    let _reset = KeysAgain;
    let mut home = home(&[("one", CHART)]);
    home.app.settings.pad_swapped = true;
    home.open();
    buttons(&mut home, &[View]);
    let view = home.app.gamepad.action_view().unwrap();
    // Open belongs to song selection. All other commands can run here.
    assert!(view.count >= Edit::ALL.len() - 1);
    assert_eq!(view.lines[0].text, tr("Commands and keys"));
    for _ in 0..view.count {
        let shown = home.app.gamepad.action_view().unwrap();
        if shown.lines[shown.selected - shown.first].text == Edit::EditBpm.help() {
            break;
        }
        buttons(&mut home, &[Down]);
    }
    buttons(&mut home, &[East]);
    assert_eq!(home.app.letters_text(), "300");
    // Leave the whole part in place and add a decimal fraction.
    buttons(&mut home, &[Down, Left, Left, East, Up, East]);
    assert_eq!(home.app.letters_text(), "300.5");
    buttons(&mut home, &[Start]);
    assert_eq!(home.editor().doc().bpm(), 300.5);
    assert_eq!(home.editor().mode(), &Mode::Normal);
    assert!(!home.app.gamepad.actions_open());
}
