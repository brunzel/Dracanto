//! The two modes in which keys write, and undo.

use super::*;

#[test]
fn typing_appends_to_the_syllable() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 1));
    keys(&mut editor, "F4");
    assert_eq!(editor.mode(), &Mode::Text);
    write(&mut editor, "s Æ");
    keys(&mut editor, "Backspace");
    assert!(file(&editor).contains("\n: 4 2 2  twos \n"));
    // Every syllable is one step, whatever was typed into it.
    keys(&mut editor, "Right");
    write(&mut editor, "!!");
    keys(&mut editor, "Enter");
    assert_eq!(
        (editor.mode(), editor.place()),
        (&Mode::Normal, at(0, 0, 2))
    );
    assert!(file(&editor).contains("\n* 8 4 4  three!!\n"));
    keys(&mut editor, "Ctrl+Z");
    assert!(!file(&editor).contains("three!"));
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
    assert_eq!(editor.place(), at(0, 0, 1));
}

#[test]
fn an_arrow_held_while_typing_separates_the_syllables() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F4 Right");
    write(&mut editor, "a");
    hold(&mut editor, "Right", 1);
    write(&mut editor, "b");
    keys(&mut editor, "Escape");
    assert_eq!(
        file(&editor),
        with(SOLO, &[(": 4 2 2  two", ": 4 2 2  twoa")])
    );
}

#[test]
fn arrows_go_from_syllable_to_syllable() {
    let mut solo = editor(SOLO);
    keys(&mut solo, "F4");
    for (chord, place) in [
        ("Left", at(0, 0, 2)),
        ("Right", at(0, 0, 0)),
        ("Right", at(0, 0, 1)),
        ("Up", at(0, 3, 0)),
        ("Down", at(0, 0, 0)),
        ("Shift+Down", at(0, 0, 0)),
        // The original ignores the arrows with other modifiers, too.
        ("Shift+Right", at(0, 0, 0)),
        ("Ctrl+Right", at(0, 0, 0)),
        ("Alt+Left", at(0, 0, 0)),
    ] {
        assert!(keys(&mut solo, chord).is_empty(), "{chord}");
        assert_eq!((solo.place(), solo.mode()), (place, &Mode::Text), "{chord}");
    }
    assert_eq!(file(&solo), SOLO);
    let mut duet = editor(DUET);
    keys(&mut duet, "F4 Shift+Down Down");
    write(&mut duet, "x");
    assert!(file(&duet).contains("\n: 30 4 3 lx\n"));
    keys(&mut duet, "Shift+Up");
    assert_eq!((duet.place(), duet.mode()), (at(0, 0, 0), &Mode::Text));
}

#[test]
fn escape_gives_up_only_the_current_syllable() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F4");
    write(&mut editor, "a");
    keys(&mut editor, "Right");
    write(&mut editor, "b");
    assert!(keys(&mut editor, "Escape").is_empty());
    assert_eq!(
        (editor.mode(), editor.place()),
        (&Mode::Normal, at(0, 0, 1))
    );
    assert_eq!(
        file(&editor),
        with(SOLO, &[(": 0 4 0 one", ": 0 4 0 onea")])
    );
    // With nothing typed there is nothing to give up.
    keys(&mut editor, "F4 Escape");
    assert!(file(&editor).contains("onea"));
}

#[test]
fn escape_gives_up_the_syllable_after_keys_that_lead_nowhere() {
    // The help does not end the mode, and there is no other voice to go to.
    for chord in ["Tab", "F1", "Shift+Up", "Shift+Down"] {
        let mut editor = editor(SOLO);
        keys(&mut editor, "F4");
        write(&mut editor, "x");
        keys(&mut editor, chord);
        write(&mut editor, "yz");
        assert!(file(&editor).contains(": 0 4 0 onexyz\n"), "{chord}");
        let mut given_up = editor.clone();
        keys(&mut given_up, chord);
        keys(&mut given_up, "Escape");
        assert_eq!(given_up.mode(), &Mode::Normal, "{chord}");
        assert_eq!(file(&given_up), SOLO, "{chord}");
        // What was typed before and after is one step.
        keys(&mut editor, "Enter Ctrl+Z");
        assert_eq!(file(&editor), SOLO, "{chord}");
        keys(&mut editor, "Ctrl+Z");
        assert_eq!(editor.notice(), Some(&Notice::NothingToUndo), "{chord}");
    }
    // In a duet the key goes to a syllable, even if that is the same one.
    let mut duet = editor(DUET);
    keys(&mut duet, "F4");
    write(&mut duet, "x");
    keys(&mut duet, "Shift+Up Escape");
    assert_eq!(file(&duet), with(DUET, &[(": 0 4 0 a", ": 0 4 0 ax")]));
}

#[test]
fn needless_spaces_that_were_typed_disappear() {
    let typed = |chords: &str| {
        let mut editor = editor(SOLO);
        editor.select(at(0, 1, 0));
        keys(&mut editor, "F4 Backspace Backspace Backspace Backspace");
        write(&mut editor, "  four  ");
        // Not while the syllable is typed.
        assert!(file(&editor).contains(": 20 4 5   four  \n"));
        keys(&mut editor, chords);
        editor
    };
    let expected = with(SOLO, &[(": 20 4 5 four", ": 20 4 5 four ")]);
    for chords in [
        "Enter", "F4", "Down", "Up", "Right", "S", "Ctrl+S", "Ctrl+Y",
    ] {
        let mut editor = typed(chords);
        assert_eq!(file(&editor), expected, "{chords}");
        // It belongs to the same step.
        keys(&mut editor, "Ctrl+Z");
        assert_eq!(file(&editor), SOLO, "{chords}");
        keys(&mut editor, "Ctrl+Y");
        assert_eq!(file(&editor), expected, "{chords}");
    }
    assert_eq!(file(&typed("Escape")), SOLO);
    let mut clicked = typed("Tab");
    clicked.select(at(0, 3, 0));
    assert_eq!(file(&clicked), expected);
    // Lines where nothing was typed keep what they have.
    let chart = SOLO.replace(" one\n", "  one  \n");
    let mut untouched = editor(&chart);
    keys(&mut untouched, "F4 Right Down Up Enter F4");
    write(&mut untouched, "x");
    keys(&mut untouched, "Backspace Enter");
    assert_eq!(file(&untouched), chart);
    assert!(!untouched.unsaved());
    // Moving a note is no reason to change texts.
    keys(&mut untouched, "Shift+Right Down");
    assert!(file(&untouched).contains("\n: 1 4 0  one  \n"));
}

#[test]
fn keys_that_write_run_no_commands() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F4");
    write(&mut editor, "gs/ ");
    assert!(file(&editor).contains(": 0 4 0 onegs/ \n"));
    // AltGr is Ctrl with Alt on Windows, and it writes.
    let keymap = Keymap::default();
    let press = |chord: &str, typed| Press {
        typed,
        ..super::press(chord)
    };
    editor.key(&keymap, press("Ctrl+Alt+Q", Some('@')));
    assert!(file(&editor).contains(": 0 4 0 onegs/ @\n"));
    // Ctrl alone does not, whatever the system says it types.
    editor.key(&keymap, press("Ctrl+V", Some('v')));
    editor.key(&keymap, press("Tab", Some('\t')));
    assert!(file(&editor).contains(": 0 4 0 onegs/ @\n"));
    // Saving works from here, and ends the mode.
    let effects = keys(&mut editor, "Ctrl+S");
    assert!(matches!(&effects[..], [Effect::Save(_)]));
    assert_eq!(editor.mode(), &Mode::Normal);
    // What is composed elsewhere means nothing now.
    editor.text('x');
    assert!(!file(&editor).contains("@x"));
}

#[test]
fn undo_works_while_typing() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "G F4");
    write(&mut editor, "abc");
    keys(&mut editor, "Ctrl+Z");
    assert!(file(&editor).contains("* 0 4 0 one\n"));
    assert_eq!(editor.mode(), &Mode::Text);
    write(&mut editor, "d");
    keys(&mut editor, "Enter Ctrl+Z Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
}

#[test]
fn a_typed_bpm_converts_the_notes() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F5");
    assert_eq!(editor.mode(), &Mode::Bpm("120".to_string()));
    keys(&mut editor, "Backspace Backspace Backspace Backspace");
    write(&mut editor, "a18x0,0");
    assert_eq!(editor.mode(), &Mode::Bpm("180,0".to_string()));
    // Arrows and letters of commands do nothing here.
    keys(&mut editor, "Left Down Ctrl+Z");
    assert_eq!(editor.place(), at(0, 0, 0));
    keys(&mut editor, "F5");
    assert_eq!(editor.mode(), &Mode::Normal);
    let file = file(&editor);
    assert!(file.contains("#BPM:180\n"));
    // Half as many beats more: 5 beats at 20 become 7 at 30.
    assert!(file.contains(": 0 6 0 one\n: 6 3 2  two\n* 12 6 4  three\n- 24\n: 30 6 5 four\n"));
    assert!(file.contains("\n: 36 1 7  five\n- 41\nF 42 3 9 six\n"));
}

#[test]
fn a_bpm_with_many_digits_does_not_move_notes_by_a_beat() {
    // Three times 133.333333 is a little less than 400.
    let chart = "#BPM:133.333333\n: 4 2 0 a\n- 8\n: 10 1 0 b\n- 13\nE\n";
    let mut editor = editor(chart);
    for (typed, expected) in [
        ("400", "#BPM:400\n: 12 6 0 a\n- 24\n: 30 3 0 b\n- 39\nE\n"),
        ("133.333333", chart),
    ] {
        keys(&mut editor, "F5");
        hold(&mut editor, "Backspace", 12);
        write(&mut editor, typed);
        keys(&mut editor, "F5");
        assert_eq!(file(&editor), expected);
    }
}

#[test]
fn a_bpm_can_be_given_up_or_be_wrong() {
    // So far away even the digits that are not shown would move a note.
    let chart = SOLO.replace("#BPM:120", "#BPM:133.33333333");
    let chart = chart
        .replace(": 44 4 3", ": 900000000 4 3")
        .replace("- 50\n", "");
    let mut editor = editor(&chart);
    for chords in ["F5 Escape", "F5 Enter", "F5 F5"] {
        keys(&mut editor, chords);
        assert_eq!(
            (editor.mode(), editor.notice()),
            (&Mode::Normal, None),
            "{chords}"
        );
        assert_eq!(file(&editor), chart, "{chords}");
    }
    for typed in ["", "0", "1,2,3", "9999999"] {
        keys(&mut editor, "F5");
        hold(&mut editor, "Backspace", 12);
        write(&mut editor, typed);
        keys(&mut editor, "Enter");
        assert_eq!(editor.notice(), Some(&Notice::BadBpm), "{typed}");
        assert_eq!(editor.mode(), &Mode::Normal);
        assert_eq!(file(&editor), chart, "{typed}");
    }
}

/// The key that ends a mode is still down when the message appears.
#[test]
fn a_held_key_that_means_nothing_changes_nothing() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F5 0 0 Enter");
    hold(&mut editor, "Backspace", 12);
    keys(&mut editor, "F5");
    hold(&mut editor, "Backspace", 12);
    keys(&mut editor, "Enter");
    assert_eq!(editor.notice(), Some(&Notice::BadBpm));
    hold(&mut editor, "Enter", 9);
    assert_eq!(editor.notice(), Some(&Notice::BadBpm));
    keys(&mut editor, "Enter");
    assert_eq!(editor.notice(), None);
}

/// With fewer digits a small step of the BPM would not show.
#[test]
fn the_screen_shows_the_bpm_that_is_typed() {
    let mut editor = editor(&SOLO.replace("#BPM:120", "#BPM:294.75"));
    for (chord, shown) in [("Shift+D", "147.375"), ("Ctrl+Equal", "147.38")] {
        keys(&mut editor, chord);
        let number = super::state::number(editor.doc().bpm());
        assert_eq!(number, shown);
        keys(&mut editor, "F5");
        assert_eq!(editor.mode(), &Mode::Bpm(number));
        keys(&mut editor, "Escape");
    }
}

#[test]
fn numbers_have_no_needless_zeros() {
    let number = super::state::number;
    for (value, shown) in [
        (300.0, "300"),
        (294.756, "294.756"),
        (12_340.25, "12340.25"),
        (-0.5, "-0.5"),
        (1.0 / 3.0, "0.333333"),
        (-0.000_000_1, "0"),
        (0.0, "0"),
    ] {
        assert_eq!(number(value), shown);
    }
}

#[test]
fn the_mouse_ends_the_modes() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "F4");
    write(&mut editor, "a");
    // Another syllable is typed next, as with the arrows.
    editor.select(at(0, 1, 1));
    assert_eq!((editor.mode(), editor.place()), (&Mode::Text, at(0, 1, 1)));
    write(&mut editor, "b");
    let effects = editor.command(Command::PlayLineSong, false);
    assert!(matches!(&effects[..], [Effect::Play(_)]));
    assert_eq!(editor.mode(), &Mode::Normal);
    assert!(file(&editor).contains(" fiveb\n"));
}

/// A key ends the typing on purpose. A click or the wheel would drop the number,
/// and the next digits would change the gap.
#[test]
fn the_mouse_does_not_drop_a_number_that_is_typed() {
    let mut editor = editor(DUET);
    keys(&mut editor, "F5 Backspace Backspace Backspace");
    write(&mut editor, "5");
    let typing = Mode::Bpm("5".to_string());
    for place in [at(0, 1, 1), at(1, 0, 0)] {
        assert_eq!(editor.select(place), []);
        assert_eq!((editor.mode(), editor.place()), (&typing, at(0, 0, 0)));
    }
    assert!(!editor.offers_notes() && !editor.offers(Command::NextLine));
    write(&mut editor, "00");
    keys(&mut editor, "Enter");
    assert_eq!(editor.doc().bpm(), 500.0);
    assert!(editor.offers_notes());
    editor.select(at(1, 0, 0));
    assert_eq!(editor.place(), at(1, 0, 0));
}

#[test]
fn a_held_key_is_one_step() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Shift+Right");
    hold(&mut editor, "Shift+Right", 5);
    keys(&mut editor, "Shift+Right");
    assert!(file(&editor).contains("\n: 7 4 0 one\n"));
    keys(&mut editor, "Ctrl+Z");
    assert!(file(&editor).contains("\n: 6 4 0 one\n"));
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
    keys(&mut editor, "Ctrl+Y");
    assert!(file(&editor).contains("\n: 6 4 0 one\n"));
    // Another key took over without being let go.
    keys(&mut editor, "Ctrl+Z Shift+Right");
    hold(&mut editor, "Shift+Left", 2);
    keys(&mut editor, "Ctrl+Z");
    assert!(file(&editor).contains("\n: 1 4 0 one\n"));
    // Holding a switch does nothing.
    keys(&mut editor, "Ctrl+Z G");
    hold(&mut editor, "G", 3);
    assert!(file(&editor).contains("\n* 0 4 0 one\n"));
}

#[test]
fn undo_goes_back_to_the_place_of_the_edit() {
    let mut editor = editor(DUET);
    keys(&mut editor, "Shift+Down Down G Shift+Up Right");
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(
        (file(&editor).as_str(), editor.place()),
        (DUET, at(1, 1, 0))
    );
    keys(&mut editor, "Ctrl+Y");
    assert_eq!(editor.place(), at(0, 0, 1));
    // An edit after undo forgets the future.
    keys(&mut editor, "Ctrl+Z F Ctrl+Y");
    assert_eq!(editor.notice(), Some(&Notice::NothingToRedo));
}

#[test]
fn a_change_of_nothing_is_no_step() {
    let mut editor = editor(SOLO);
    // Notes of length 1 get no shorter, and the breaks are set twice.
    editor.select(at(0, 1, 1));
    keys(&mut editor, "Alt+Left Ctrl+Right Up T T");
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(editor.notice(), Some(&Notice::NothingToUndo));
}

#[test]
fn a_drag_is_one_step_and_can_be_given_up() {
    use Command::*;
    let mut editor = editor(SOLO);
    keys(&mut editor, "G Ctrl+Z");
    editor.begin_drag();
    for command in [NoteRight, NoteRight, NoteLeft, NoteRight] {
        editor.command(command, false);
    }
    assert!(file(&editor).contains("\n: 2 4 0 one\n"));
    // Other keys wait until the mouse lets go.
    assert!(keys(&mut editor, "Shift+Delete S").is_empty());
    assert!(keys(&mut editor, "Escape").is_empty());
    assert_eq!(file(&editor), SOLO);
    // Not even the future was lost.
    keys(&mut editor, "Ctrl+Y");
    assert!(file(&editor).contains("\n* 0 4 0 one\n"));
    keys(&mut editor, "Ctrl+Z");
    // The mouse came back to where it started.
    editor.begin_drag();
    editor.command(NoteUp, false);
    editor.command(NoteDown, false);
    editor.end_drag();
    keys(&mut editor, "Ctrl+Y");
    assert!(file(&editor).contains("\n* 0 4 0 one\n"));
    editor.begin_drag();
    editor.command(EndRight, false);
    editor.command(EndRight, false);
    editor.end_drag();
    keys(&mut editor, "Ctrl+Z");
    assert!(file(&editor).contains("\n* 0 4 0 one\n"));
}

#[test]
fn only_the_last_steps_are_kept() {
    let mut editor = editor(SOLO);
    for _ in 0..250 {
        keys(&mut editor, "Shift+Right");
    }
    for _ in 0..200 {
        keys(&mut editor, "Ctrl+Z");
        assert_eq!(editor.notice(), None);
    }
    assert!(file(&editor).contains("\n: 50 4 0 one\n"));
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(editor.notice(), Some(&Notice::NothingToUndo));
}
