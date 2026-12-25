//! Notes in the hand of the mouse. A drag has to end where the same way with the
//! keys ends, and it must leave as few traces.

use super::commands::LINES;
use super::*;
use crate::editor::draw::BUTTONS;
use crate::editor::layout::{EditorLayout, Staff};
use crate::pointer::Axis;
use crate::rng::Lcg;
use rsing_format::EditNote;
use std::time::Duration;

const SIZES: [(f32, f32); 3] = [(640.0, 360.0), (1280.0, 720.0), (2560.0, 1080.0)];
const GRIPS: [Grip; 3] = [Grip::Whole, Grip::Start, Grip::End];
const AXES: [Axis; 2] = [Axis::Horizontal, Axis::Vertical];

fn places(editor: &Editor) -> Vec<Place> {
    let voices = editor.doc().voices.iter().enumerate();
    voices
        .flat_map(|(voice, v)| {
            let lines = v.lines.iter().enumerate();
            lines.flat_map(move |(line, l)| {
                (0..l.notes.len()).map(move |note| at(voice, line, note))
            })
        })
        .collect()
}

/// The keys of the plan for a step of a drag.
fn chord(grip: Grip, axis: Axis, more: bool) -> &'static str {
    let [less, more_] = match (axis, grip) {
        (Axis::Vertical, _) => ["Ctrl+Down", "Ctrl+Up"],
        (_, Grip::Whole) => ["Shift+Left", "Shift+Right"],
        (_, Grip::Start) => ["Ctrl+Left", "Ctrl+Right"],
        (_, Grip::End) => ["Alt+Left", "Alt+Right"],
    };
    if more {
        more_
    } else {
        less
    }
}

fn note(editor: &Editor) -> &EditNote {
    let Place { voice, cursor } = editor.place();
    &editor.doc().voices[voice].lines[cursor.line].notes[cursor.note]
}

fn staff(editor: &Editor, size: (f32, f32), voice: usize) -> Staff {
    let layout = EditorLayout::new(size.0, size.1, editor.doc().is_duet());
    let rect = layout.voices().nth(voice).unwrap().staff;
    let line = editor.cursor(voice).line;
    Staff::new(&editor.doc().voices[voice].lines[line], rect, layout.scale)
}

/// Where the pointer takes this part of the selected note.
fn point(editor: &Editor, size: (f32, f32), grip: Grip) -> [f32; 2] {
    let place = editor.place();
    let staff = staff(editor, size, place.voice);
    let bar = staff.note(note(editor));
    let hits = |x: &f32| {
        let handle = Handle::at(editor, size, [*x, bar.centery()]);
        handle.is_some_and(|handle| (handle.place, handle.grip) == (place, grip))
    };
    let all: Vec<f32> = (0..size.0 as usize)
        .map(|x| x as f32)
        .filter(hits)
        .collect();
    assert!(!all.is_empty(), "{place:?} {grip:?} {size:?}");
    [all[all.len() / 2], bar.centery()]
}

/// The button goes down on a part of the selected note.
fn take(editor: &Editor, size: (f32, f32), grip: Grip) -> (Hold, [f32; 2]) {
    let from = point(editor, size, grip);
    let handle = Handle::at(editor, size, from).unwrap();
    (Hold::new(handle, from, 1.0), from)
}

/// What the program does in a frame.
fn follow(editor: &mut Editor, hold: &mut Hold, now: Duration) {
    if let Some((command, times)) = hold.wanted(now) {
        if !editor.dragging() {
            editor.select(hold.place());
            editor.begin_drag();
        }
        editor.drag(command, times);
    }
}

#[test]
fn a_drag_ends_where_its_keys_end_and_is_one_step() {
    for (chart, size) in [(SOLO, SIZES[0]), (DUET, SIZES[1]), (LINES, SIZES[2])] {
        for place in places(&editor(chart)) {
            for (grip, axis) in GRIPS.iter().flat_map(|grip| AXES.map(|axis| (*grip, axis))) {
                for steps in [-23_i64, -3, -1, 1, 2, 17] {
                    let mut dragged = editor(chart);
                    dragged.select(place);
                    let mut typed = dragged.clone();
                    let (mut hold, [x, y]) = take(&dragged, size, grip);
                    let staff = staff(&dragged, size, place.voice);
                    let way = steps as f32;
                    // The other direction does not count any more.
                    let begin = 5.0 * way.signum();
                    let to = match axis {
                        Axis::Horizontal => {
                            assert!(hold.move_to([x + begin, y]));
                            [x + way * staff.beat(), y - 40.0]
                        }
                        Axis::Vertical => {
                            assert!(hold.move_to([x, y - begin]));
                            [x + 40.0, y - way * staff.semitone()]
                        }
                    };
                    hold.move_to(to);
                    follow(&mut dragged, &mut hold, Duration::ZERO);
                    let story = format!("{place:?} {grip:?} {axis:?} {steps}");
                    assert!(dragged.dragging(), "{story}");
                    dragged.end_drag();

                    let key = chord(grip, axis, steps > 0);
                    for _ in 0..steps.unsigned_abs() {
                        keys(&mut typed, key);
                    }
                    assert_eq!(file(&dragged), file(&typed), "{story}");
                    assert_eq!(dragged.place(), typed.place(), "{story}");
                    assert_eq!(dragged.unsaved(), typed.unsaved(), "{story}");

                    let moved = file(&dragged);
                    keys(&mut dragged, "Ctrl+Z");
                    assert_eq!(file(&dragged), chart, "{story}");
                    if moved != chart {
                        keys(&mut dragged, "Ctrl+Y");
                        assert_eq!(file(&dragged), moved, "{story}");
                    } else {
                        assert_eq!(dragged.notice(), Some(&Notice::NothingToUndo));
                    }
                }
            }
        }
    }
}

#[test]
fn only_the_place_of_the_pointer_counts_and_not_its_way() {
    let mut random = Lcg(7);
    for chart in [SOLO, LINES] {
        for place in places(&editor(chart)) {
            for grip in GRIPS {
                let axis = AXES[random.below(2)];
                let commands = grip.commands(axis);
                let mut wandering = editor(chart);
                wandering.select(place);
                let mut straight = wandering.clone();
                wandering.begin_drag();
                let mut last = (commands[0], 0);
                for _ in 0..12 {
                    last = (commands[random.below(2)], random.below(30) as u64);
                    wandering.drag(last.0, last.1);
                }
                straight.begin_drag();
                straight.drag(last.0, last.1);
                assert_eq!(file(&wandering), file(&straight), "{place:?} {last:?}");
                // Back at the beginning not even a line break remembers it.
                wandering.drag(commands[0], 0);
                assert_eq!(file(&wandering), chart);
                wandering.end_drag();
                assert!(!wandering.unsaved());
                keys(&mut wandering, "Ctrl+Z");
                assert_eq!(wandering.notice(), Some(&Notice::NothingToUndo));
            }
        }
    }
}

#[test]
fn giving_up_a_drag_leaves_no_trace() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "G Down Right G Ctrl+Z");
    let (before, place) = (file(&editor), editor.place());
    editor.begin_drag();
    editor.drag(Command::EndRight, 9);
    assert_ne!(file(&editor), before);
    // The keyboard waits, whether it writes or not.
    let keymap = Keymap::default();
    for chord in ["Delete", "S", "F4", "Ctrl+Z", "Up", "G"] {
        assert!(editor.key(&keymap, press(chord)).is_empty(), "{chord}");
    }
    assert!(editor.dragging() && note(&editor).length == 10);
    keys(&mut editor, "Escape F4");
    // Nor can anybody write into the syllable that hangs in the air.
    editor.begin_drag();
    editor.text('x');
    assert_eq!(file(&editor), before);
    editor.end_drag();
    keys(&mut editor, "F4");
    assert!(!editor.dragging());
    assert_eq!((file(&editor), editor.place()), (before.clone(), place));
    // The next key is a step of its own, and what was undone comes back.
    let redone = {
        let mut other = editor.clone();
        keys(&mut other, "Ctrl+Y");
        file(&other)
    };
    assert_ne!(redone, before);
    keys(&mut editor, "Alt+Right Ctrl+Z");
    assert_eq!(file(&editor), before);
    // Without a note in the hand there is nothing to drag or to give up.
    assert!(editor.drag(Command::NoteUp, 3).is_empty());
    editor.cancel_drag();
    assert_eq!(file(&editor), before);
}

/// As with the arrows, which stop first, so that the picture and the sound do
/// not fight over the cursor.
#[test]
fn a_drag_stops_what_is_heard() {
    for command in [Command::PlayLineSong, Command::SingLine] {
        let mut editor = editor(SOLO);
        editor.command(command, false);
        assert!(editor.playing().is_some());
        let effects = editor.select(at(0, 0, 1));
        assert_eq!(effects, [Effect::Stop]);
        editor.begin_drag();
        assert!(editor.drag(Command::NoteUp, 2).is_empty());
        editor.end_drag();
        assert!(editor.playing().is_none() && !editor.records());
        assert!(file(&editor).contains("\n: 4 2 4  two\n"));
    }
}

#[test]
fn a_drag_ends_the_typing_like_its_keys() {
    for mode in ["F4", "F5"] {
        let mut dragged = editor(SOLO);
        keys(&mut dragged, mode);
        let mut typed = dragged.clone();
        dragged.select(at(0, 0, 0));
        dragged.begin_drag();
        dragged.drag(Command::NoteRight, 1);
        dragged.end_drag();
        typed.select(at(0, 0, 0));
        typed.command(Command::NoteRight, false);
        assert_eq!(dragged.mode(), &Mode::Normal, "{mode}");
        assert_eq!(dragged.mode(), typed.mode());
        assert_eq!(file(&dragged), file(&typed));
    }
}

#[test]
fn at_the_edge_of_the_screen_the_drag_goes_on_in_the_time_of_a_key() {
    let ms = Duration::from_millis;
    for size in SIZES {
        for (grip, side, goes) in [
            (Grip::Whole, 1, true),
            (Grip::Whole, -1, true),
            (Grip::End, 1, true),
            (Grip::Start, -1, true),
            // Their note is still in the picture.
            (Grip::End, -1, false),
            (Grip::Start, 1, false),
        ] {
            let mut editor = editor(LINES);
            editor.select(at(0, 3, 0));
            let (mut hold, [_, y]) = take(&editor, size, grip);
            let edge = if side > 0 { size.0 - 1.0 } else { 0.0 };
            assert!(hold.move_to([edge, y]));
            let count = |hold: &mut Hold, now| {
                let (command, times) = hold.wanted(ms(now)).unwrap();
                let [less, more] = grip.commands(Axis::Horizontal);
                assert!(times == 0 || command == if side > 0 { more } else { less });
                times
            };
            let first = count(&mut hold, 1_000);
            assert_eq!(count(&mut hold, 1_100), first);
            let step = u64::from(goes);
            assert_eq!(count(&mut hold, 1_125), first + step);
            // Many frames do not make it faster, and a long one does not jump.
            assert_eq!(count(&mut hold, 1_126), first + step);
            assert_eq!(count(&mut hold, 1_250), first + 2 * step);
            assert_eq!(count(&mut hold, 9_000), first + 3 * step);
            // Away from the edge the pointer leads again, from there on.
            let inside = edge - 30.0 * side as f32;
            hold.move_to([inside, y]);
            let less = count(&mut hold, 9_100);
            assert!(less <= first + 3 * step);
            assert_eq!(count(&mut hold, 9_900), less);
            hold.move_to([edge, y]);
            assert_eq!(count(&mut hold, 9_901), first + 3 * step);
        }
        // Up and down there is no edge: every pitch fits on the screen.
        let editor = editor(SOLO);
        let (mut hold, [x, y]) = take(&editor, size, Grip::Whole);
        hold.move_to([x, y - 20.0]);
        hold.move_to([0.0, 0.0]);
        let first = hold.wanted(ms(1_000));
        assert_eq!(hold.wanted(ms(5_000)), first);
    }
}

/// The part of the selected note that a drag holds, on the screen.
fn held(editor: &Editor, hold: &Hold, grip: Grip) -> f32 {
    let note = note(editor);
    let beat = if grip == Grip::End {
        note.end()
    } else {
        note.start
    };
    hold.staff(editor).unwrap().x(beat)
}

#[test]
fn after_a_run_at_the_edge_the_note_is_still_in_the_hand() {
    let ms = Duration::from_millis;
    for size in SIZES {
        for (grip, side) in [
            (Grip::Whole, 1),
            (Grip::Whole, -1),
            (Grip::End, 1),
            (Grip::Start, -1),
        ] {
            for runs in [0, 1, 7, 60] {
                let mut editor = editor(SOLO);
                editor.select(at(0, 0, 2));
                let before = staff(&editor, size, 0);
                let (mut hold, [x, y]) = take(&editor, size, grip);
                let seen = match grip {
                    Grip::End => before.x(note(&editor).end()),
                    _ => before.x(note(&editor).start),
                };
                let off = seen - x;
                let edge = if side > 0 { size.0 - 1.0 } else { 0.0 };
                hold.move_to([edge, y]);
                for step in 0..=runs {
                    follow(&mut editor, &mut hold, ms(125 * step));
                }
                let story = format!("{size:?} {grip:?} {side} {runs}");
                let far = note(&editor).clone();
                assert!((far.end() - 12).abs().max((far.start - 8).abs()) >= runs as i64);
                // Back over the whole field, wherever the note fits into it.
                let rect = before.rect;
                for part in [0.8, 0.7, 0.5, 0.3, 0.6] {
                    let to = rect.x + rect.w * if side > 0 { part } else { 1.0 - part };
                    hold.move_to([to, y]);
                    follow(&mut editor, &mut hold, ms(60_000));
                    // At the end there is one that cannot get any shorter.
                    let note = note(&editor);
                    if grip == Grip::Whole || note.length > 1 {
                        let from_hand = held(&editor, &hold, grip) - (to + off);
                        assert!(from_hand.abs() <= 0.51 * before.beat(), "{story} {part}");
                    }
                }
                // Where it was taken, everything is as before, if it did not run.
                hold.move_to([x, y]);
                follow(&mut editor, &mut hold, ms(60_000));
                let left = match grip {
                    Grip::End => note(&editor).end() - 12,
                    _ => note(&editor).start - 8,
                };
                assert_eq!(left, side * runs as i64, "{story}");
            }
        }
    }
}

/// Otherwise a long run could be taken back only with Esc.
#[test]
fn an_end_goes_back_as_far_as_it_went_on() {
    let ms = Duration::from_millis;
    for size in SIZES {
        for (grip, side) in [(Grip::End, 1), (Grip::Start, -1)] {
            let mut editor = editor(SOLO);
            editor.select(at(0, 0, 2));
            let before = staff(&editor, size, 0);
            let (mut hold, [x, y]) = take(&editor, size, grip);
            let edges = [size.0 - 1.0, 0.0];
            let (out, back) = if side > 0 { (0, 1) } else { (1, 0) };
            hold.move_to([edges[out], y]);
            for step in 0..=60 {
                follow(&mut editor, &mut hold, ms(125 * step));
            }
            assert!(note(&editor).length > 60);
            hold.move_to([edges[back], y]);
            follow(&mut editor, &mut hold, ms(10_000));
            let long = note(&editor).length;
            assert!(long > 40, "{long}");
            follow(&mut editor, &mut hold, ms(10_125));
            assert_eq!(note(&editor).length, long - 1);
            for step in 2..=90 {
                follow(&mut editor, &mut hold, ms(10_000 + 125 * step));
            }
            assert_eq!(note(&editor).length, 1);
            assert_eq!(hold.staff(&editor), Some(before));
            hold.move_to([x, y]);
            follow(&mut editor, &mut hold, ms(60_000));
            assert_eq!(file(&editor), SOLO, "{size:?} {grip:?}");
        }
    }
}

/// Otherwise the note would run away from the pointer that holds it.
#[test]
fn the_picture_stands_still_while_a_note_is_dragged() {
    for size in SIZES {
        // The last note alone gives the line its length, and so its picture.
        let mut editor = editor(SOLO);
        editor.select(at(0, 0, 2));
        let before = staff(&editor, size, 0);
        let (mut hold, [x, y]) = take(&editor, size, Grip::Whole);
        assert_eq!(hold.staff(&editor), None, "still a click");
        for beats in [-1, -2, -3, 0] {
            let way = beats as f32 * before.beat();
            hold.move_to([x + way, y]);
            follow(&mut editor, &mut hold, Duration::ZERO);
            let start = before.x(8) + way;
            assert!((before.x(note(&editor).start) - start).abs() < 0.01);
            assert_eq!(hold.staff(&editor), Some(before));
        }
        // Pulled out of the picture, it takes the picture along.
        hold.move_to([x + 5.0 * before.beat(), y]);
        follow(&mut editor, &mut hold, Duration::ZERO);
        let picture = hold.staff(&editor).unwrap();
        let bar = picture.note(note(&editor));
        assert!((bar.right() - before.note(&note_at(SOLO, 0, 2)).right()).abs() < 0.01);
        assert_ne!(picture, before);
    }
}

fn note_at(chart: &str, line: usize, note: usize) -> EditNote {
    editor(chart).doc().voices[0].lines[line].notes[note].clone()
}

/// Nothing in the editor is only for the mouse.
#[test]
fn everything_that_the_mouse_does_has_a_key() {
    use Command::*;
    let mut commands = vec![
        EditBpm,
        EditText,
        PlayNoteSong,
        PreviousLine,
        NextLine,
        PreviousNote,
        NextNote,
        GoToVoice1,
        GoToVoice2,
        Leave,
        BpmUp,
        BpmDown,
        GapUp,
        GapDown,
        VideoGapUp,
        VideoGapDown,
    ];
    commands.extend(BUTTONS.map(|(command, _)| command));
    commands.extend(
        GRIPS
            .iter()
            .flat_map(|grip| AXES.map(|axis| grip.commands(axis)))
            .flatten(),
    );
    for command in commands {
        assert!(!command.default_keys().is_empty(), "{command:?}");
    }
    for (grip, axis) in GRIPS.iter().flat_map(|grip| AXES.map(|axis| (*grip, axis))) {
        for (command, more) in grip.commands(axis).into_iter().zip([false, true]) {
            let key = press(chord(grip, axis, more));
            assert_eq!(Keymap::default().command(key), Some(command));
        }
    }
}
