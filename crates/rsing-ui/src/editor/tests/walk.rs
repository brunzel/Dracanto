//! Any commands in any order: nothing may break the chart, and undo leads back
//! to every single byte.

use super::commands::LINES;
use super::*;
use crate::pointer::Axis;
use crate::rng::Lcg;
use rsing_format::{EditLine, ProblemKind};

const COMMANDS: usize = 6_000;

/// The chart, the cursors and the file fit together.
fn check(editor: &Editor, before: &str) {
    let doc = editor.doc();
    let layout = Layout::Absolute;
    for problem in doc.check(layout) {
        // As in the original, notes may overlap and have no length.
        let allowed = [
            ProblemKind::LineStart,
            ProblemKind::NoteStart,
            ProblemKind::NoteEnd,
            ProblemKind::ZeroLength,
        ];
        assert!(allowed.contains(&problem.kind), "{before}: {problem:?}");
    }
    assert!((1..=2).contains(&doc.voices.len()));
    for (voice, v) in doc.voices.iter().enumerate() {
        assert!(!v.lines.is_empty(), "{before}");
        assert!(
            v.lines.iter().all(|line| !line.notes.is_empty()),
            "{before}"
        );
        assert_eq!(v.lines[0].start, v.lines[0].notes[0].start, "{before}");
        let Cursor { line, note } = editor.cursor(voice);
        assert!(note < v.lines[line].notes.len(), "{before}");
    }
    assert!(editor.voice() < doc.voices.len(), "{before}");
    assert!(editor.heard_beat().is_none_or(f64::is_finite), "{before}");
    if let Some((voice, line)) = editor.marked() {
        assert!(line < doc.voices[voice].lines.len(), "{before}");
    }
    let song = doc.to_song();
    let notes = |lines: &[EditLine]| lines.iter().map(|line| line.notes.len()).sum::<usize>();
    let in_song = |lines: &[rsing_format::Line]| lines.iter().map(|l| l.notes.len()).sum::<usize>();
    let expected: usize = doc.voices.iter().map(|voice| notes(&voice.lines)).sum();
    let read = in_song(&song.lines) + in_song(&song.p1_lines) + in_song(&song.p2_lines);
    assert_eq!(read, expected, "{before}: the game reads other notes");
}

fn walk(chart: &str, seed: u64) {
    let mut random = Lcg(seed);
    let mut editor = editor(chart);
    editor.set_mic_delay(100.0);
    let mut clock = 0.0;
    let mut story: Vec<String> = Vec::new();
    for _ in 0..COMMANDS {
        // The mouse and the file come in between.
        match random.below(60) {
            0 => editor.begin_drag(),
            1 | 2 => editor.end_drag(),
            3 => editor.cancel_drag(),
            4 => drop(editor.select(at(random.below(3), random.below(9), random.below(5)))),
            5 if random.below(20) == 0 => {
                editor.reloaded(ChartDoc::parse(chart.as_bytes()).unwrap());
            }
            6 => editor.silent(),
            8 => editor
                .set_mic([MicState::Works, MicState::Muted, MicState::Failed][random.below(3)]),
            9..=13 if editor.dragging() => {
                let grip = [Grip::Whole, Grip::Start, Grip::End][random.below(3)];
                let axis = [Axis::Horizontal, Axis::Vertical][random.below(2)];
                let command = grip.commands(axis)[random.below(2)];
                let effects = editor.drag(command, random.below(20) as u64);
                assert!(effects.iter().all(|effect| *effect == Effect::Stop));
                check(&editor, "a drag");
            }
            7 if random.below(20) == 0 => {
                let doc = ChartDoc::parse(chart.as_bytes()).unwrap();
                editor.offer(doc, String::new());
            }
            _ => {}
        }
        let command = Command::ALL[random.below(Command::ALL.len())];
        // The chart must stay small enough to be edited for a long time.
        let notes: usize = editor.doc().voices[0]
            .lines
            .iter()
            .map(|l| l.notes.len())
            .sum();
        let grows = matches!(
            command,
            Command::SplitNote | Command::PasteInsert4 | Command::PasteInsert5 | Command::PasteLine
        );
        if (grows && notes > 60) || (editor.doc().bpm() > 5_000.0 && command == Command::DoubleBpm)
        {
            continue;
        }
        story.push(format!("{command:?}"));
        story.drain(..story.len().saturating_sub(12));
        let story = story.join(" ");
        let repeat = random.below(4) == 0;
        let mut heard = editor.playing().is_some();
        let effects = editor.command(command, repeat);
        if command == Command::Preview && !repeat {
            let preview = editor.preview();
            assert!(preview.is_none_or(|preview| preview == editor.place()));
        }
        for effect in effects {
            match effect {
                Effect::Play(plan) => (clock, heard) = (plan.take.from_ms, true),
                Effect::Change(_) => assert!(heard, "{story}"),
                Effect::Stop => heard = false,
                Effect::Save(_) if random.below(3) == 0 => editor.save_failed(),
                Effect::Save(_) => editor.saved(),
                _ => {}
            }
        }
        // The cursor and the loudspeaker never disagree on whether it plays.
        assert_eq!(heard, editor.playing().is_some(), "{story}");
        if editor.mode() != &Mode::Normal {
            editor.text(['a', ' ', '1', 'é'][random.below(4)]);
            keys(
                &mut editor,
                ["Backspace", "Up", "Enter", "Escape"][random.below(4)],
            );
        }
        editor.hear(Some(random.uniform(-30.0, 30.0)), clock);
        // The time also goes back a little: a command counts what is heard.
        editor.tick(clock - random.uniform(0.0, 300.0), false);
        clock += random.uniform(0.0, 900.0);
        let finished = editor.playing().is_some_and(|p| clock > p.take().until_ms);
        editor.tick(clock, finished);
        for voice in 0..editor.doc().voices.len() {
            editor.recorded(voice, editor.cursor(voice).line);
        }
        check(&editor, &story);
    }
}

#[test]
fn a_long_walk_never_breaks_a_solo_song() {
    for seed in 0..4 {
        walk(SOLO, seed);
    }
}

#[test]
fn a_long_walk_never_breaks_a_duet() {
    for seed in 0..4 {
        walk(DUET, seed);
    }
}

#[test]
fn undo_leads_back_through_every_file() {
    for (seed, chart) in (0..60).flat_map(|seed| [(seed, SOLO), (seed, DUET), (seed, LINES)]) {
        let mut random = Lcg(seed);
        let mut editor = editor(chart);
        let bytes = |editor: &Editor| editor.doc().to_bytes(Layout::Absolute);
        let mut files = vec![bytes(&editor)];
        for _ in 0..120 {
            let command = Command::ALL[random.below(Command::ALL.len())];
            if matches!(command, Command::Undo | Command::Redo) {
                continue;
            }
            let before = editor.doc().clone();
            editor.command(command, false);
            if editor.mode() == &Mode::Text {
                editor.text('x');
                editor.command(Command::EditText, false);
            }
            if *editor.doc() != before {
                files.push(bytes(&editor));
            }
        }
        assert!(files.len() > 20, "the walk did nothing");
        for file in files.iter().rev().skip(1) {
            editor.command(Command::Undo, false);
            assert_eq!(&bytes(&editor), file, "seed {seed}");
        }
        assert_eq!(bytes(&editor), chart.as_bytes());
        editor.command(Command::Undo, false);
        assert_eq!(editor.notice(), Some(&Notice::NothingToUndo));
        for file in files.iter().skip(1) {
            editor.command(Command::Redo, false);
            assert_eq!(&bytes(&editor), file, "seed {seed}");
        }
    }
}

/// Edits of one note or line leave all other breaks alone. Only `T` and a new
/// BPM move them all.
#[test]
fn breaks_move_only_beside_an_edit() {
    use Command::*;
    // No break is where the editor would put it.
    let chart = LINES.replace("- 6\n", "- 5\n").replace("- 16\n", "- 15\n");
    let numbers = [
        (28, 27),
        (42, 41),
        (58, 57),
        (76, 75),
        (96, 95),
        (118, 117),
        (142, 141),
    ];
    let chart = numbers.iter().fold(chart, |chart, (old, new)| {
        chart.replace(&format!("- {old}\n"), &format!("- {new}\n"))
    });
    let breaks = |editor: &Editor| -> Vec<i64> {
        let lines = &editor.doc().voices[0].lines[1..];
        lines.iter().map(|line| line.start).collect()
    };
    let before = breaks(&editor(&chart));
    for command in Command::ALL.iter().copied() {
        if matches!(
            command,
            FixBreaks | DoubleBpm | HalveBpm | RestLeft | RestRight
        ) {
            continue;
        }
        let mut editor = editor(&chart);
        keys(&mut editor, "Ctrl+C");
        editor.select(at(0, 5, 0));
        editor.command(command, false);
        let after = breaks(&editor);
        // Lines 0 to 4 are before the edit, line 5 is edited.
        assert_eq!(after[..4], before[..4], "{command:?}");
        let many = matches!(
            command,
            PasteOver4 | PasteOver5 | PasteInsert4 | PasteInsert5
        );
        if !many {
            assert_eq!(after[after.len() - 3..], before[6..], "{command:?}");
        }
    }
    // Pasted lines of the same length do not even move the breaks beside them.
    let mut editor = editor(&chart);
    keys(&mut editor, "Ctrl+C");
    editor.select(at(0, 5, 0));
    keys(&mut editor, "Ctrl+Shift+4");
    assert_eq!(breaks(&editor), before);
}
