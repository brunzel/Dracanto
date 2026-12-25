//! The editor from the outside: keys go in, charts and effects come out.

mod commands;
mod dragging;
mod playing;
mod singing;
mod typing;
mod walk;

use super::*;
use rsing_format::{ChartDoc, Layout};
use rsing_platform::mic::MicState;

/// 125 ms per beat, beat 0 at 1000 ms. The breaks at 16 and 27 are not where
/// the editor would put them, so it shows when one of them moves.
const SOLO: &str = "\
#TITLE:Synthetic
#ARTIST:Nobody
#BPM:120
#GAP:1000
: 0 4 0 one
: 4 2 2  two
* 8 4 4  three
- 16
: 20 4 5 four
: 24 1 7  five
- 27
F 28 2 9 six
: 32 6 11  sev
: 40 2 12 en
- 43
: 44 4 3 eight
- 50
E
";

const DUET: &str = "\
#TITLE:Synthetic
#ARTIST:Nobody
#BPM:120
#GAP:1000
P1
: 0 4 0 a
: 4 4 0  b
- 12
: 20 4 2 c
- 28
: 40 4 4 d
- 46
P2
: 0 8 1 k
- 11
: 30 4 3 l
- 38
: 60 4 5 m
- 70
E
";

fn editor(chart: &str) -> Editor {
    let mut editor = Editor::new(ChartDoc::parse(chart.as_bytes()).unwrap());
    editor.set_song(SongState::Ready {
        length_ms: 60_000.0,
    });
    editor.set_video(true);
    editor
}

fn at(voice: usize, line: usize, note: usize) -> Place {
    Place {
        voice,
        cursor: Cursor { line, note },
    }
}

fn press(chord: &str) -> Press {
    Press::new(chord.parse().unwrap())
}

/// Press keys, separated by spaces. Returns what the last one caused.
fn keys(editor: &mut Editor, chords: &str) -> Vec<Effect> {
    let keymap = Keymap::default();
    let presses = chords.split(' ').map(press);
    presses.fold(Vec::new(), |_, press| editor.key(&keymap, press))
}

/// Keep a key down after the first press.
fn hold(editor: &mut Editor, chord: &str, repeats: usize) -> Vec<Effect> {
    let held = Press {
        repeat: true,
        ..press(chord)
    };
    let keymap = Keymap::default();
    (0..repeats).fold(Vec::new(), |_, _| editor.key(&keymap, held))
}

/// Type text as the keyboard reports it.
fn write(editor: &mut Editor, text: &str) {
    for typed in text.chars() {
        let press = Press {
            typed: Some(typed),
            ..press("A")
        };
        editor.key(&Keymap::default(), press);
    }
}

fn file(editor: &Editor) -> String {
    String::from_utf8(editor.doc().to_bytes(Layout::Absolute)).unwrap()
}

/// A chart after replacing lines in it.
fn with(chart: &str, changes: &[(&str, &str)]) -> String {
    let mut chart = chart.to_string();
    for (old, new) in changes {
        let lines = format!("\n{chart}");
        assert_eq!(lines.matches(&format!("\n{old}\n")).count(), 1, "{old}");
        let new = if new.is_empty() {
            "\n".to_string()
        } else {
            format!("\n{new}\n")
        };
        chart = lines.replacen(&format!("\n{old}\n"), &new, 1)[1..].to_string();
    }
    chart
}
