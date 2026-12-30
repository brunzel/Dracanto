//! Every row of the key table in the plan. The expected charts and cursors are
//! worked out by hand from the source of the original, not from this editor.

use super::*;
use std::collections::BTreeSet;

/// Keys, the note where they are pressed, what changes in the file, and the
/// note that is selected afterwards.
type Row = (
    &'static str,
    (usize, usize),
    &'static [(&'static str, &'static str)],
    (usize, usize),
);

/// Commands on notes and lines of the solo song.
const EDITS: &[Row] = &[
    // Around the line and around the song.
    ("Up", (0, 1), &[], (3, 0)),
    ("Up", (2, 1), &[], (1, 0)),
    ("Down", (0, 1), &[], (1, 0)),
    ("Down", (3, 0), &[], (0, 0)),
    ("Left", (0, 0), &[], (0, 2)),
    ("Left", (0, 2), &[], (0, 1)),
    ("Right", (0, 2), &[], (0, 0)),
    ("Right", (2, 0), &[], (2, 1)),
    // Kinds of notes.
    ("G", (0, 0), &[(": 0 4 0 one", "* 0 4 0 one")], (0, 0)),
    ("G", (0, 2), &[("* 8 4 4  three", ": 8 4 4  three")], (0, 2)),
    ("G", (2, 0), &[("F 28 2 9 six", "* 28 2 9 six")], (2, 0)),
    ("F", (0, 0), &[(": 0 4 0 one", "F 0 4 0 one")], (0, 0)),
    ("F", (0, 2), &[("* 8 4 4  three", "F 8 4 4  three")], (0, 2)),
    ("F", (2, 0), &[("F 28 2 9 six", ": 28 2 9 six")], (2, 0)),
    // Moving: only the breaks beside the note follow.
    (
        "Shift+Right",
        (0, 1),
        &[(": 4 2 2  two", ": 5 2 2  two")],
        (0, 1),
    ),
    (
        "Shift+Left",
        (0, 0),
        &[(": 0 4 0 one", ": -1 4 0 one")],
        (0, 0),
    ),
    (
        "Shift+Left",
        (1, 0),
        &[("- 16", "- 14"), (": 20 4 5 four", ": 19 4 5 four")],
        (1, 0),
    ),
    (
        "Shift+Right",
        (3, 0),
        &[(": 44 4 3 eight", ": 45 4 3 eight"), ("- 50", "- 51")],
        (3, 0),
    ),
    (
        "Ctrl+Left",
        (0, 1),
        &[(": 4 2 2  two", ": 3 3 2  two")],
        (0, 1),
    ),
    (
        "Ctrl+Right",
        (0, 1),
        &[(": 4 2 2  two", ": 5 1 2  two")],
        (0, 1),
    ),
    ("Ctrl+Right", (1, 1), &[], (1, 1)),
    (
        "Ctrl+Left",
        (1, 0),
        &[("- 16", "- 14"), (": 20 4 5 four", ": 19 5 5 four")],
        (1, 0),
    ),
    (
        "Alt+Right",
        (0, 2),
        &[("* 8 4 4  three", "* 8 5 4  three"), ("- 16", "- 15")],
        (0, 2),
    ),
    (
        "Alt+Left",
        (0, 2),
        &[("* 8 4 4  three", "* 8 3 4  three"), ("- 16", "- 13")],
        (0, 2),
    ),
    ("Alt+Left", (1, 1), &[], (1, 1)),
    (
        "Backquote",
        (0, 0),
        &[(": 0 4 0 one", ": 0 5 0 one")],
        (0, 0),
    ),
    (
        "Ctrl+Alt+Shift+Right",
        (1, 1),
        &[
            (": 24 1 7  five", ": 25 1 7  five"),
            ("- 27", "- 28"),
            ("F 28 2 9 six", "F 29 2 9 six"),
            (": 32 6 11  sev", ": 33 6 11  sev"),
            (": 40 2 12 en", ": 41 2 12 en"),
            ("- 43", "- 44"),
            (": 44 4 3 eight", ": 45 4 3 eight"),
            ("- 50", "- 51"),
        ],
        (1, 1),
    ),
    (
        "Ctrl+Alt+Shift+Left",
        (2, 0),
        &[
            // One beat less between the lines: 2 is left, so one before.
            ("- 27", "- 26"),
            ("F 28 2 9 six", "F 27 2 9 six"),
            (": 32 6 11  sev", ": 31 6 11  sev"),
            (": 40 2 12 en", ": 39 2 12 en"),
            ("- 43", "- 42"),
            (": 44 4 3 eight", ": 43 4 3 eight"),
            ("- 50", "- 49"),
        ],
        (2, 0),
    ),
    // Splitting a note.
    (
        "Ctrl+Slash",
        (0, 0),
        &[(": 0 4 0 one", ": 0 2 0 one\n: 2 2 0 ~")],
        (0, 0),
    ),
    (
        "Backquote Ctrl+Slash",
        (0, 0),
        &[(": 0 4 0 one", ": 0 3 0 one\n: 3 2 0 ~")],
        (0, 0),
    ),
    (
        "Ctrl+Slash",
        (1, 1),
        &[(": 24 1 7  five", ": 24 1 7  five\n: 25 0 7  ")],
        (1, 2),
    ),
    (
        "Ctrl+Slash Alt+Right",
        (1, 1),
        // The line ends at 26 now, two beats before the next one.
        &[(": 24 1 7  five", ": 24 1 7  five\n: 25 1 7  ")],
        (1, 2),
    ),
    // Deleting. The first note of a line has no space before it.
    (
        "Ctrl+Delete",
        (0, 0),
        &[(": 0 4 0 one", ""), (": 4 2 2  two", ": 4 2 2 two")],
        (0, 0),
    ),
    ("Ctrl+Delete", (0, 1), &[(": 4 2 2  two", "")], (0, 1)),
    (
        "Ctrl+Delete",
        (0, 2),
        &[("* 8 4 4  three", ""), ("- 16", "- 8")],
        (0, 1),
    ),
    (
        "Ctrl+Delete",
        (3, 0),
        &[("- 43", ""), (": 44 4 3 eight", ""), ("- 50", "- 44")],
        (2, 0),
    ),
    (
        "Shift+Delete",
        (1, 1),
        &[
            ("- 16", ""),
            (": 20 4 5 four", ""),
            (": 24 1 7  five", ""),
            ("- 27", "- 14"),
        ],
        (0, 0),
    ),
    (
        "Shift+Delete",
        (0, 2),
        &[
            (": 0 4 0 one", ""),
            (": 4 2 2  two", ""),
            ("* 8 4 4  three", ""),
            ("- 16", ""),
        ],
        (0, 0),
    ),
    // Without a Delete key.
    ("Ctrl+Backspace", (0, 1), &[(": 4 2 2  two", "")], (0, 1)),
    // Pitch.
    (
        "Ctrl+Up",
        (0, 1),
        &[(": 4 2 2  two", ": 4 2 3  two")],
        (0, 1),
    ),
    (
        "Ctrl+Down",
        (0, 0),
        &[(": 0 4 0 one", ": 0 4 -1 one")],
        (0, 0),
    ),
    (
        "Ctrl+PageUp",
        (1, 0),
        &[
            (": 20 4 5 four", ": 20 4 6 four"),
            (": 24 1 7  five", ": 24 1 8  five"),
        ],
        (1, 0),
    ),
    (
        "Ctrl+PageDown",
        (1, 1),
        &[
            (": 20 4 5 four", ": 20 4 4 four"),
            (": 24 1 7  five", ": 24 1 6  five"),
        ],
        (1, 1),
    ),
    (
        "Ctrl+Shift+PageUp",
        (1, 0),
        &[
            (": 20 4 5 four", ": 20 4 17 four"),
            (": 24 1 7  five", ": 24 1 19  five"),
        ],
        (1, 0),
    ),
    (
        "Ctrl+Shift+PageDown",
        (1, 0),
        &[
            (": 20 4 5 four", ": 20 4 -7 four"),
            (": 24 1 7  five", ": 24 1 -5  five"),
        ],
        (1, 0),
    ),
    // Text.
    (
        "Period",
        (0, 0),
        &[
            (": 0 4 0 one", ": 0 4 0 - "),
            (": 4 2 2  two", ": 4 2 2 one"),
            ("* 8 4 4  three", "* 8 4 4  two three"),
        ],
        (0, 0),
    ),
    (
        "Period",
        (2, 1),
        &[
            (": 32 6 11  sev", ": 32 6 11 - "),
            (": 40 2 12 en", ": 40 2 12  seven"),
        ],
        (2, 1),
    ),
    // The last note has nowhere to give its text to.
    (
        "Period",
        (1, 1),
        &[(": 24 1 7  five", ": 24 1 7 - ")],
        (1, 1),
    ),
    (
        "C",
        (0, 1),
        &[
            (": 0 4 0 one", ": 0 4 0 One"),
            (": 20 4 5 four", ": 20 4 5 Four"),
            ("F 28 2 9 six", "F 28 2 9 Six"),
            (": 44 4 3 eight", ": 44 4 3 Eight"),
        ],
        (0, 1),
    ),
    ("T", (2, 1), &[("- 16", "- 14"), ("- 27", "- 26")], (2, 1)),
    // Lines.
    (
        "Slash",
        (0, 1),
        &[(": 4 2 2  two", "- 4\n: 4 2 2 two")],
        (1, 0),
    ),
    (
        "Slash",
        (2, 2),
        &[(": 40 2 12 en", "- 39\n: 40 2 12 en")],
        (3, 0),
    ),
    ("Slash", (1, 0), &[], (1, 0)),
    (
        "Shift+Slash",
        (0, 1),
        &[("- 16", ""), (": 20 4 5 four", ": 20 4 5  four")],
        (0, 1),
    ),
    ("Shift+Slash", (3, 0), &[], (3, 0)),
    // Copying lines.
    ("Ctrl+C", (1, 1), &[], (1, 1)),
    (
        "Ctrl+C Down Ctrl+V",
        (1, 1),
        &[
            ("F 28 2 9 six", "F 28 2 9 four"),
            (": 32 6 11  sev", ": 32 6 11  five"),
        ],
        (2, 0),
    ),
    // The line has fewer notes than the marked one.
    ("Ctrl+C Down Ctrl+V", (0, 0), &[], (1, 0)),
    (
        "Ctrl+C Down Right Ctrl+Shift+V",
        (1, 0),
        &[
            ("F 28 2 9 six", ": 28 4 5 four"),
            (": 32 6 11  sev", ": 32 1 7  five"),
            (": 40 2 12 en", ""),
            ("- 43", "- 35"),
        ],
        (2, 1),
    ),
    (
        "Ctrl+C Down Ctrl+Alt+V",
        (1, 0),
        &[
            ("F 28 2 9 six", ": 28 4 5 six"),
            (": 32 6 11  sev", ": 32 1 7  sev"),
            (": 40 2 12 en", ""),
            ("- 43", "- 35"),
        ],
        (2, 0),
    ),
    (
        "Ctrl+C Down Ctrl+Alt+V",
        (0, 0),
        &[
            (": 20 4 5 four", ": 20 4 0 four"),
            (": 24 1 7  five", ": 24 2 2  five\n* 28 4 4 "),
            // The pasted notes reach into the next line, as in the original.
            ("- 27", "- 34"),
        ],
        (1, 0),
    ),
];

/// Lines at growing distances, for the commands that copy several.
pub(super) const LINES: &str = "\
#TITLE:Synthetic
#ARTIST:Nobody
#BPM:120
: 0 4 0 a
- 6
: 10 4 1 b
- 16
: 22 4 2 c
- 28
: 36 4 3 d
- 42
: 52 4 4 e
- 58
: 70 4 5 f
- 76
: 90 4 6 g
- 96
: 112 4 7 h
- 118
: 136 4 8 i
- 142
: 162 4 9 j
E
";

const PASTES: &[Row] = &[
    (
        "Ctrl+C Down Down Down Down Down Ctrl+Shift+4",
        (0, 0),
        &[
            (": 70 4 5 f", ": 70 4 0 a"),
            (": 90 4 6 g", ": 90 4 1 b"),
            (": 112 4 7 h", ": 112 4 2 c"),
            (": 136 4 8 i", ": 136 4 3 d"),
        ],
        (5, 0),
    ),
    (
        "Ctrl+C Up Up Up Up Up Ctrl+Shift+5",
        (0, 0),
        &[
            (": 70 4 5 f", ": 70 4 0 a"),
            (": 90 4 6 g", ": 90 4 1 b"),
            (": 112 4 7 h", ": 112 4 2 c"),
            (": 136 4 8 i", ": 136 4 3 d"),
            (": 162 4 9 j", ": 162 4 4 e"),
        ],
        (5, 0),
    ),
    // The new lines keep the distances 10, 12 and 14 of their sources. What
    // stood behind the line does not move, so here it overlaps.
    (
        "Ctrl+C Up Up Up Up Ctrl+Alt+Shift+4",
        (0, 0),
        &[
            // Behind the pasted lines; the break before `a` stays.
            ("- 96", "- 132"),
            (
                ": 90 4 6 g",
                ": 90 4 0 a\n- 96\n: 100 4 1 b\n- 106\n: 112 4 2 c\n- 118\n: 126 4 3 d",
            ),
        ],
        (6, 0),
    ),
    (
        "Ctrl+C Up Ctrl+Alt+Shift+5",
        (0, 0),
        &[(
            ": 162 4 9 j",
            ": 162 4 0 a\n- 168\n: 172 4 1 b\n- 178\n: 184 4 2 c\n- 190\n: 198 4 3 d\n- 204\n: 214 4 4 e",
        )],
        (9, 0),
    ),
];

/// Keys at the first note of the solo song, and the tag that they write.
const TAGS: &[(&str, &str, Option<&str>)] = &[
    ("0", "GAP", Some("1010")),
    ("9", "GAP", Some("990")),
    ("Shift+0", "GAP", Some("2000")),
    ("Shift+9 Shift+9", "GAP", Some("-1000")),
    ("8", "VIDEOGAP", Some("0.01")),
    ("7", "VIDEOGAP", Some("-0.01")),
    ("Shift+8", "VIDEOGAP", Some("0.1")),
    ("Shift+7", "VIDEOGAP", Some("-0.1")),
    ("Ctrl+8", "VIDEOGAP", Some("1")),
    ("Ctrl+7 7", "VIDEOGAP", Some("-1.01")),
    ("Equal", "BPM", Some("120.05")),
    ("Minus", "BPM", Some("119.95")),
    ("Shift+Equal", "BPM", Some("121")),
    ("Shift+Minus", "BPM", Some("119")),
    ("Ctrl+Equal", "BPM", Some("120.01")),
    ("Ctrl+Minus", "BPM", Some("119.99")),
    // A small step goes to a multiple of itself.
    ("Ctrl+Equal Equal", "BPM", Some("120.05")),
    (
        "Ctrl+Equal Ctrl+Equal Ctrl+Equal Ctrl+Equal Equal",
        "BPM",
        Some("120.1"),
    ),
    ("Ctrl+Equal Shift+Equal", "BPM", Some("121.01")),
    ("K", "PREVIEWSTART", Some("1")),
    ("Down K", "PREVIEWSTART", Some("3.5")),
    ("Down K K", "PREVIEWSTART", None),
    ("Down K Up K", "PREVIEWSTART", Some("1")),
    ("Down A", "MEDLEYSTARTBEAT", Some("20")),
    ("Down A A", "MEDLEYSTARTBEAT", None),
    ("Down A Right A", "MEDLEYSTARTBEAT", Some("24")),
    ("Down Shift+A", "MEDLEYENDBEAT", Some("24")),
    ("Down Shift+A Shift+A", "MEDLEYENDBEAT", None),
];

/// Keys at the first note of the solo song, and what the live part has to do.
/// The takes have their own tests.
const EFFECTS: &[(&str, &str)] = &[
    ("Tab", "OpenHelp"),
    ("F1", "OpenHelp"),
    ("Escape", "AskToLeave { unsaved: false }"),
    ("G Escape", "AskToLeave { unsaved: true }"),
    ("G G Escape", "AskToLeave { unsaved: false }"),
    ("S", "Save"),
    ("Shift+S", "Save"),
    ("R", "Reload"),
    ("PageUp", "SongVolume(0.55)"),
    ("PageDown", "SongVolume(0.45)"),
    ("Space", "Play"),
    ("Shift+Space", "Play"),
    ("Ctrl+Shift+Space", "Play"),
    ("P", "Play"),
    ("Shift+P", "Play"),
    ("Ctrl+Shift+P", "Play"),
    ("Alt+P", "Play"),
    ("Alt+Shift+P", "Play"),
    ("Ctrl+Alt+Shift+P", "Play"),
    ("V", "Play"),
    ("Shift+V", "Play"),
    ("Shift+N", "Play"),
    ("Alt+N", "Play"),
    ("A Down Shift+A Alt+J", "Play"),
];

/// Keys in the duet, what changes, and where the active voice and the other one
/// stand.
type DuetRow = (
    &'static str,
    &'static [(&'static str, &'static str)],
    (usize, usize, usize),
    (usize, usize),
);

const DUETS: &[DuetRow] = &[
    ("Right Shift+Down Down Shift+Up", &[], (0, 0, 1), (1, 0)),
    ("Right Shift+Down", &[], (1, 0, 0), (0, 1)),
    // A line that covers the same beats is replaced.
    (
        "Ctrl+Shift+Down",
        &[(": 0 8 1 k", ": 0 4 0 a\n: 4 4 0  b")],
        (0, 0, 0),
        (0, 0),
    ),
    // Otherwise the line goes into a gap.
    (
        "Down Ctrl+Shift+Down",
        &[("- 11", "- 10\n: 20 4 2 c\n- 26")],
        (0, 1, 0),
        (0, 0),
    ),
    (
        "Shift+Down Down Ctrl+Shift+Up",
        &[("- 28", "- 26\n: 30 4 3 l\n- 36")],
        (1, 1, 0),
        (0, 0),
    ),
    // The other voice shows the first note of its line then.
    (
        "Right Shift+Down Down Ctrl+Shift+Up",
        &[("- 28", "- 26\n: 30 4 3 l\n- 36")],
        (1, 1, 0),
        (0, 0),
    ),
    // Behind the last line, where the original does nothing.
    (
        "Shift+Down Up Ctrl+Shift+Up",
        &[("- 46", "- 46\n: 60 4 5 m\n- 66")],
        (1, 2, 0),
        (0, 0),
    ),
    (
        "Down Ctrl+Alt+Shift+Down",
        &[
            // `d` follows the end at 8 now.
            ("- 12", "- 10"),
            (": 20 4 2 c", ""),
            ("- 28", ""),
            ("- 11", "- 10\n: 20 4 2 c\n- 26"),
        ],
        (0, 0, 0),
        (0, 0),
    ),
    (
        "Shift+Down Down Ctrl+Alt+Shift+Up",
        &[
            ("- 11", "- 10"),
            (": 30 4 3 l", ""),
            ("- 38", ""),
            ("- 28", "- 26\n: 30 4 3 l\n- 36"),
        ],
        (1, 0, 0),
        (0, 0),
    ),
    // The whole voice is only the active one.
    (
        "NumpadAdd",
        &[
            (": 0 4 0 a", ": 0 4 1 a"),
            (": 4 4 0  b", ": 4 4 1  b"),
            (": 20 4 2 c", ": 20 4 3 c"),
            (": 40 4 4 d", ": 40 4 5 d"),
        ],
        (0, 0, 0),
        (0, 0),
    ),
    (
        "Shift+Down Ctrl+Alt+PageUp",
        &[
            (": 0 8 1 k", ": 0 8 2 k"),
            (": 30 4 3 l", ": 30 4 4 l"),
            (": 60 4 5 m", ": 60 4 6 m"),
        ],
        (1, 0, 0),
        (0, 0),
    ),
    (
        "Shift+Down NumpadSubtract Ctrl+Alt+PageDown",
        &[
            (": 0 8 1 k", ": 0 8 -1 k"),
            (": 30 4 3 l", ": 30 4 1 l"),
            (": 60 4 5 m", ": 60 4 3 m"),
        ],
        (1, 0, 0),
        (0, 0),
    ),
    (
        "Shift+Down Shift+NumpadAdd Ctrl+Alt+Shift+PageUp",
        &[
            (": 0 8 1 k", ": 0 8 25 k"),
            (": 30 4 3 l", ": 30 4 27 l"),
            (": 60 4 5 m", ": 60 4 29 m"),
        ],
        (1, 0, 0),
        (0, 0),
    ),
    (
        "Shift+Down Shift+NumpadSubtract Ctrl+Alt+Shift+PageDown",
        &[
            (": 0 8 1 k", ": 0 8 -23 k"),
            (": 30 4 3 l", ": 30 4 -21 l"),
            (": 60 4 5 m", ": 60 4 -19 m"),
        ],
        (1, 0, 0),
        (0, 0),
    ),
];

/// Keys that have tests of their own below, or in the other files.
const OTHERS: &[&str] = &[
    "Ctrl+Z",
    "Ctrl+Y",
    "Ctrl+E",
    "N",
    "F4",
    "F5",
    "Shift+C",
    "Shift+K",
    "J",
    "Shift+J",
    "Shift+M",
    "Shift+D",
    "Ctrl+Shift+D",
];

#[test]
fn every_shortcut_of_every_command_is_in_a_table() {
    let rows = EDITS.iter().chain(PASTES).map(|row| row.0);
    let rows = rows.chain(TAGS.iter().map(|row| row.0));
    let rows = rows.chain(EFFECTS.iter().map(|row| row.0));
    let rows = rows.chain(DUETS.iter().map(|row| row.0));
    let rows = rows.chain(OTHERS.iter().copied());
    let tested: BTreeSet<String> = rows
        .flat_map(|row| row.split(' '))
        .map(String::from)
        .collect();
    let keymap = Keymap::default();
    for command in Command::ALL.iter().copied() {
        for chord in keymap.chords(command) {
            let chord = chord.chord.to_string();
            assert!(tested.contains(&chord), "{command:?} {chord}");
        }
    }
}

#[test]
fn notes_and_lines() {
    for (chart, rows) in [(SOLO, EDITS), (LINES, PASTES)] {
        for (chords, start, changes, end) in rows {
            let mut editor = editor(chart);
            editor.select(at(0, start.0, start.1));
            keys(&mut editor, chords);
            assert_eq!(file(&editor), with(chart, changes), "{chords} at {start:?}");
            assert_eq!(editor.place(), at(0, end.0, end.1), "{chords} at {start:?}");
        }
    }
}

#[test]
fn tags_and_times() {
    for (chords, name, value) in TAGS {
        let mut editor = editor(SOLO);
        keys(&mut editor, chords);
        assert_eq!(editor.doc().tag(name), *value, "{chords}");
        let notes = |doc: &ChartDoc| doc.voices.clone();
        let before = ChartDoc::parse(SOLO.as_bytes()).unwrap();
        assert_eq!(notes(editor.doc()), notes(&before), "{chords}");
    }
}

#[test]
fn effects_for_the_live_part() {
    for (chords, expected) in EFFECTS {
        let mut editor = editor(SOLO);
        let effects = keys(&mut editor, chords);
        let shown = effects.first().map(|effect| format!("{effect:?}"));
        let shown = shown.unwrap_or_default();
        assert!(shown.starts_with(expected), "{chords}: {shown}");
        assert_eq!(effects.len(), 1, "{chords}");
    }
}

#[test]
fn lines_of_a_duet() {
    for (chords, changes, active, other) in DUETS {
        let mut editor = editor(DUET);
        keys(&mut editor, chords);
        assert_eq!(file(&editor), with(DUET, changes), "{chords}");
        assert_eq!(editor.place(), at(active.0, active.1, active.2), "{chords}");
        let (line, note) = *other;
        assert_eq!(
            editor.cursor(1 - active.0),
            Cursor { line, note },
            "{chords}"
        );
    }
}

#[test]
fn double_and_half_bpm_keep_the_times() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Shift+M");
    let doubled = file(&editor);
    assert!(doubled.contains("#BPM:240\n#GAP:1000\n: 0 8 0 one\n: 8 4 2  two\n"));
    assert!(doubled.contains("\n- 32\n: 40 8 5 four\n: 48 2 7  five\n- 54\n"));
    assert!(doubled.ends_with("\n: 88 8 3 eight\n- 100\nE\n"));
    keys(&mut editor, "Shift+D");
    assert_eq!(file(&editor), SOLO);
    // Starts are rounded up and lengths down, but a note keeps a length.
    keys(&mut editor, "Shift+D Shift+D Shift+D");
    let eighth = file(&editor);
    assert!(eighth.contains("#BPM:15\n"));
    assert!(eighth.contains(": 0 1 0 one\n: 1 1 2  two\n* 1 1 4  three\n- 2\n: 3 1 5 four\n"));
}

#[test]
fn needless_spaces_disappear_from_the_whole_song() {
    let chart = SOLO
        .replace(" one\n", "   one \n")
        .replace(" sev\n", " sev   \n");
    let mut editor = editor(&chart);
    keys(&mut editor, "Shift+C");
    // The one space behind `one` separates words.
    let expected = with(
        SOLO,
        &[
            (": 0 4 0 one", ": 0 4 0 one "),
            (": 32 6 11  sev", ": 32 6 11  sev "),
        ],
    );
    assert_eq!(file(&editor), expected);
}

#[test]
fn a_capital_letter_needs_a_letter() {
    let chart = SOLO
        .replace(" one\n", "  über\n")
        .replace(" four\n", " ßa\n")
        .replace(" six\n", " \n");
    let mut editor = editor(&chart);
    keys(&mut editor, "C");
    let file = file(&editor);
    assert!(file.contains(": 0 4 0  Über\n"), "{file}");
    assert!(file.contains(": 20 4 5 ßa\n") && file.contains("F 28 2 9 \n"));
    assert!(file.contains(" Eight\n"));
}

#[test]
fn jumping_to_preview_and_medley() {
    let mut editor = editor(SOLO);
    for (chords, notice) in [
        ("Shift+K", Notice::NoPreview),
        ("J", Notice::NoMedleyStart),
        ("Shift+J", Notice::NoMedleyEnd),
        ("Alt+J", Notice::NoMedleyStart),
    ] {
        assert!(keys(&mut editor, chords).is_empty());
        assert_eq!(editor.notice(), Some(&notice), "{chords}");
    }
    keys(&mut editor, "Down Right K A");
    assert_eq!(editor.notice(), Some(&Notice::NoMedleyEnd));
    // Without an end the start is the best that there is.
    keys(&mut editor, "Down Shift+J");
    assert_eq!(editor.place(), at(0, 1, 1));
    assert_eq!(editor.notice(), Some(&Notice::NoMedleyEnd));
    keys(&mut editor, "Down Right Shift+A");
    // From beat 24 to 38.
    assert_eq!(editor.notice(), Some(&Notice::MedleyLength(1.75)));
    keys(&mut editor, "Down Shift+K");
    assert_eq!(editor.place(), at(0, 1, 1));
    keys(&mut editor, "Shift+J");
    assert_eq!(editor.place(), at(0, 2, 1));
    keys(&mut editor, "J");
    assert_eq!(editor.place(), at(0, 1, 1));
    assert_eq!(editor.preview(), Some(at(0, 1, 1)));
    assert_eq!(editor.medley(), (Some(at(0, 1, 1)), Some(at(0, 2, 1))));
    // The end before the start.
    keys(&mut editor, "Up Shift+A");
    assert_eq!(editor.notice(), Some(&Notice::MedleyReversed));
}

#[test]
fn a_preview_between_the_notes_means_the_nearest_one() {
    // Beat 16 is nearer to 20 than to 8, but beat 13 lies nowhere.
    for (seconds, place) in [
        ("3", at(0, 1, 0)),
        ("1.3", at(0, 0, 0)),
        ("9999", at(0, 3, 0)),
    ] {
        let tag = format!("#GAP:1000\n#PREVIEWSTART:{seconds}\n");
        let editor = editor(&SOLO.replace("#GAP:1000\n", &tag));
        assert_eq!(editor.preview(), Some(place), "{seconds}");
        // Nothing is written that the author did not write.
        assert!(file(&editor).contains(&tag));
    }
    let zero = SOLO.replace("#GAP:1000\n", "#GAP:1000\n#PREVIEWSTART:0\n");
    assert_eq!(editor(&zero).preview(), None);
}

#[test]
fn the_preview_belongs_to_the_note_where_the_key_was_pressed() {
    // Both voices begin at beat 0, and at beat 40 there is only one note.
    let mut duet = editor(DUET);
    keys(&mut duet, "K");
    assert_eq!(duet.preview(), Some(at(0, 0, 0)));
    let marked = file(&duet);
    keys(&mut duet, "Shift+Down K");
    assert_eq!((file(&duet), duet.preview()), (marked, Some(at(1, 0, 0))));
    keys(&mut duet, "Shift+Up K Shift+Down Shift+K");
    assert_eq!(duet.place(), at(0, 0, 0));
    keys(&mut duet, "K");
    assert_eq!((file(&duet).as_str(), duet.preview()), (DUET, None));
    keys(&mut duet, "Shift+Down K K");
    assert_eq!((file(&duet).as_str(), duet.preview()), (DUET, None));
    // It stays in its voice when the lines before it change.
    let mut twins = editor(SOLO);
    keys(&mut twins, "Ctrl+Shift+D Shift+Down Down Down K");
    assert_eq!(twins.preview(), Some(at(1, 2, 0)));
    keys(&mut twins, "Up Up Right Slash");
    assert_eq!(twins.preview(), Some(at(1, 3, 0)));
}

#[test]
fn the_preview_can_start_with_the_song() {
    let early = |gap| SOLO.replace("#GAP:1000\n", gap);
    for (chart, place) in [
        (early(""), at(0, 0, 0)),
        (early("#GAP:0.4\n"), at(0, 0, 0)),
        // The song begins at beat 5, in the middle of the second note.
        (early("#GAP:-625\n"), at(0, 0, 0)),
        (early("#GAP:-625\n"), at(0, 0, 1)),
        (early("#GAP:-9000\n"), at(0, 1, 1)),
    ] {
        let mut editor = editor(&chart);
        editor.select(place);
        keys(&mut editor, "K");
        // A 0 would mean that there is no preview.
        assert_eq!(editor.doc().tag("PREVIEWSTART"), Some("0.001"));
        assert_eq!(editor.preview(), Some(place));
        keys(&mut editor, "Down Shift+K");
        assert_eq!(editor.place(), place);
        keys(&mut editor, "K");
        assert_eq!((file(&editor), editor.preview()), (chart, None));
    }
}

#[test]
fn medley_tags_stay_with_their_notes() {
    let tagged = |editor: &Editor| {
        let doc = editor.doc();
        (doc.medley_start_beat(), doc.medley_end_beat())
    };
    // From " five" (24) to "en" (42).
    let start = || {
        let mut editor = editor(SOLO);
        keys(&mut editor, "Down Right A Down Left Shift+A");
        assert_eq!(tagged(&editor), (Some(24), Some(42)));
        editor.select(at(0, 1, 1));
        editor
    };
    for (chords, expected) in [
        ("Shift+Right", (Some(25), Some(42))),
        ("Ctrl+Alt+Shift+Left", (Some(23), Some(41))),
        ("Shift+M", (Some(48), Some(84))),
        // Notes that stay where they are keep the tag.
        ("Up Slash", (Some(24), Some(42))),
        ("Shift+Slash", (Some(24), Some(42))),
        ("Ctrl+Slash", (Some(24), Some(42))),
        ("Left Shift+Delete", (None, Some(42))),
        ("Ctrl+Delete", (None, Some(42))),
        ("Down Left Alt+Right", (Some(24), Some(43))),
        ("Down Left Ctrl+Delete", (Some(24), None)),
        ("Ctrl+Shift+D", (None, None)),
    ] {
        let mut editor = start();
        keys(&mut editor, chords);
        assert_eq!(tagged(&editor), expected, "{chords}");
    }
    // A tag that never named a note is not touched, except by a new BPM.
    let stray = SOLO.replace("#GAP:1000\n", "#GAP:1000\n#MEDLEYSTARTBEAT:17\n");
    let mut editor = editor(&stray);
    keys(&mut editor, "Shift+Right");
    assert_eq!(tagged(&editor), (Some(17), None));
    keys(&mut editor, "Shift+M");
    assert_eq!(tagged(&editor), (Some(34), None));
}

/// The timeline shows what the file says, also between the notes and one alone.
#[test]
fn the_marks_of_the_timeline_need_no_note() {
    use crate::editor::Marks;
    // 60 BPM: four beats are a second, and the song begins after two seconds.
    let song = |tags: &str| {
        editor(&format!(
            "#BPM:60\n#GAP:2000\n{tags}: 0 4 0 a\n: 40 4 0 b\nE\n"
        ))
    };
    assert_eq!(song("").marks(), Marks::default());
    let marks = song("#MEDLEYSTARTBEAT:17\n").marks();
    assert_eq!((marks.preview, marks.medley), (None, [Some(17.0), None]));
    let both = song("#PREVIEWSTART:4.5\n#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:22\n");
    assert_eq!(
        both.medley(),
        (Some(at(0, 0, 0)), None),
        "no note ends there"
    );
    let marks = both.marks();
    assert_eq!(marks.preview, Some(10.0));
    assert_eq!(marks.medley, [Some(0.0), Some(22.0)]);
    // A preview at 0 is none, as everywhere.
    assert_eq!(song("#PREVIEWSTART:0\n").marks(), Marks::default());
    // The tags of a medley mean nothing in a duet.
    let duet = "#BPM:60\n#MEDLEYSTARTBEAT:0\n#PREVIEWSTART:1\nP1\n: 0 4 0 a\nP2\n: 4 4 0 b\nE\n";
    let marks = editor(duet).marks();
    assert_eq!((marks.preview, marks.medley), (Some(4.0), [None, None]));
}

#[test]
fn no_medley_in_duets_and_relative_songs() {
    let relative = SOLO.replace("#GAP:1000\n", "#GAP:1000\n#RELATIVE:yes\n");
    for (chart, notice) in [
        (DUET, Notice::MedleyInDuet),
        (relative.as_str(), Notice::MedleyWithRelative),
    ] {
        for chords in ["A", "Shift+A", "J", "Shift+J", "Alt+J"] {
            let mut editor = editor(chart);
            assert!(keys(&mut editor, chords).is_empty(), "{chords}");
            assert_eq!(editor.notice(), Some(&notice), "{chords}");
            assert!(!editor.unsaved());
        }
    }
    // Saved with absolute beats, the song may have a medley.
    let mut editor = editor(&relative);
    keys(&mut editor, "S");
    editor.saved();
    keys(&mut editor, "A");
    assert_eq!(editor.doc().medley_start_beat(), Some(0));
}

#[test]
fn a_second_voice_is_made_and_dissolved() {
    let mut solo = editor(&SOLO.replace("#GAP:1000\n", "#GAP:1000\n#MEDLEYSTARTBEAT:0\n"));
    solo.select(at(0, 1, 1));
    keys(&mut solo, "Ctrl+Shift+D");
    assert_eq!(solo.notice(), Some(&Notice::DuetMade));
    assert_eq!(solo.doc().voices[0], solo.doc().voices[1]);
    assert_eq!(solo.doc().medley_start_beat(), None);
    assert_eq!(
        (solo.place(), solo.cursor(1)),
        (at(0, 1, 1), at(1, 0, 0).cursor)
    );
    // Voice 1 stays, even if the cursor is in the other one.
    keys(&mut solo, "Shift+Down Shift+Delete Ctrl+Shift+D");
    assert_eq!(solo.notice(), Some(&Notice::DuetDissolved));
    assert_eq!(solo.place(), at(0, 1, 0));
    assert_eq!(file(&solo), SOLO);
    // A new second voice begins at its first line, whatever the last one did.
    keys(
        &mut solo,
        "Ctrl+Shift+D Shift+Down Down Ctrl+Shift+D Ctrl+Shift+D",
    );
    assert_eq!(solo.cursor(1), Cursor::default());
}

#[test]
fn commands_that_cannot_work_say_why() {
    let one = "#BPM:120\n: 0 4 0 a\nE\n";
    let two = "#BPM:120\nP1\n: 0 4 0 a\nP2\n: 2 4 0 b\nE\n";
    for (chart, chords, notice) in [
        (SOLO, "Shift+Up", Notice::OnlyInDuet),
        (SOLO, "Shift+Down", Notice::OnlyInDuet),
        (SOLO, "Ctrl+Shift+Down", Notice::OnlyInDuet),
        (SOLO, "Ctrl+Alt+Shift+Up", Notice::OnlyInDuet),
        (DUET, "Ctrl+Shift+Up", Notice::WrongVoice(1)),
        (
            DUET,
            "Shift+Down Ctrl+Alt+Shift+Down",
            Notice::WrongVoice(0),
        ),
        (DUET, "Ctrl+C Ctrl+Shift+4", Notice::NotInDuet),
        (DUET, "Ctrl+C Ctrl+Alt+Shift+5", Notice::NotInDuet),
        (DUET, "Shift+S", Notice::RelativeInDuet),
        (two, "Ctrl+Shift+Down", Notice::PartlyCovered),
        (two, "Ctrl+Alt+Shift+Down", Notice::PartlyCovered),
        (one, "Ctrl+Delete", Notice::OnlyNote),
        (one, "Shift+Delete", Notice::OnlyLine),
        (one, "Slash", Notice::AlreadyFirst),
        (one, "Shift+Slash", Notice::NoNextLine),
        (one, "Period", Notice::NoNextNote),
        (one, "Ctrl+V", Notice::NothingMarked),
        (one, "Ctrl+Shift+V", Notice::NothingMarked),
        (one, "Ctrl+Alt+V", Notice::NothingMarked),
        (one, "Ctrl+Shift+4", Notice::NothingMarked),
        (one, "Ctrl+Z", Notice::NothingToUndo),
        (one, "Ctrl+Y", Notice::NothingToRedo),
        (one, "N", Notice::NothingSung),
        // Too few lines at the mark, and at the cursor.
        (SOLO, "Down Ctrl+C Ctrl+Shift+4", Notice::TooFewLines),
        (SOLO, "Ctrl+C Down Ctrl+Shift+4", Notice::TooFewLines),
        (SOLO, "Ctrl+C Ctrl+Alt+Shift+5", Notice::TooFewLines),
        (SOLO, "Ctrl+C Down Ctrl+V", Notice::TooFewNotes),
        ("#BPM:0.5\n: 0 4 0 a\nE\n", "Shift+Minus", Notice::BadBpm),
        ("#BPM:90000\n: 0 4 0 a\nE\n", "Shift+M", Notice::BadBpm),
        (
            "#BPM:120\n: 1000000000 4 0 a\nE\n",
            "Shift+Right",
            Notice::TooFar,
        ),
        (
            "#BPM:120\n: 600000000 4 0 a\nE\n",
            "Shift+M",
            Notice::TooFar,
        ),
    ] {
        let mut editor = editor(chart);
        assert!(keys(&mut editor, chords).is_empty(), "{chords}");
        assert_eq!(editor.notice(), Some(&notice), "{chords}");
        assert!(!editor.unsaved(), "{chords}");
        assert_eq!(file(&editor), chart, "{chords}");
    }
}

#[test]
fn a_line_is_copied_before_the_first_and_moved_only_if_others_stay() {
    let chart = "#BPM:120\nP1\n: 0 4 0 a\nP2\n: 4 4 0 b\nE\n";
    let mut both = editor(chart);
    keys(&mut both, "Ctrl+Shift+Down");
    let copied = "#BPM:120\nP1\n: 0 4 0 a\nP2\n: 0 4 0 a\n- 4\n: 4 4 0 b\nE\n";
    assert_eq!(file(&both), copied);
    let mut moved = editor(chart);
    keys(&mut moved, "Ctrl+Alt+Shift+Down");
    assert_eq!(moved.notice(), Some(&Notice::OnlyLine));
    assert_eq!(file(&moved), chart);
}

#[test]
fn the_mark_follows_its_line() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Down Ctrl+C");
    assert_eq!(editor.marked(), Some((0, 1)));
    // A line more before it, then two less.
    keys(&mut editor, "Up Right Slash");
    assert_eq!(editor.marked(), Some((0, 2)));
    keys(&mut editor, "Shift+Delete Shift+Delete");
    assert_eq!(editor.marked(), Some((0, 0)));
    // The line itself was edited: it is still the same one.
    keys(&mut editor, "Shift+Right Slash");
    assert_eq!(editor.marked(), Some((0, 0)));
    keys(&mut editor, "Shift+Delete");
    assert_eq!(editor.marked(), None);
    // Joined with the line before it, which has its notes now.
    let mut joined = super::editor(SOLO);
    keys(&mut joined, "Down Ctrl+C Up Shift+Slash");
    assert_eq!(joined.marked(), Some((0, 0)));
    // Two lines that are the same are still two.
    let mut twins = super::editor("#BPM:120\n: 0 4 0 a\n- 4\n: 0 4 0 a\nE\n");
    keys(&mut twins, "Down Ctrl+C Shift+Delete");
    assert_eq!(twins.marked(), None);
}

#[test]
fn undo_does_not_turn_back_the_mark() {
    for (chords, marked) in [
        // An older edit is undone, and done again.
        ("G Down Ctrl+C Ctrl+Z", (0, 1)),
        ("Ctrl+C G Down Ctrl+C Ctrl+Z", (0, 1)),
        ("Ctrl+C G Ctrl+Z Down Ctrl+C Ctrl+Y", (0, 1)),
        // Lines come and go before the marked one.
        ("Right Slash Down Ctrl+C Ctrl+Z", (0, 1)),
        ("Right Slash Ctrl+Z Down Ctrl+C Ctrl+Y", (0, 2)),
        ("Shift+Delete Down Ctrl+C Ctrl+Z", (0, 2)),
        // The marked line is a part of the one before it again.
        ("Right Slash Ctrl+C Ctrl+Z", (0, 0)),
        // The marked line was deleted and is back.
        ("Down Ctrl+C Shift+Delete Ctrl+Z", (0, 1)),
        ("Down G Ctrl+C Shift+Delete Ctrl+Z Ctrl+Z", (0, 1)),
    ] {
        let mut editor = editor(SOLO);
        keys(&mut editor, chords);
        assert_eq!(editor.marked(), Some(marked), "{chords}");
    }
    // Only what is gone with its line is forgotten, and no older mark returns.
    for (chart, chords, marked) in [
        (
            LINES,
            "Ctrl+C G Up Ctrl+Alt+Shift+4 Down Down Down Up Ctrl+C",
            (0, 11),
        ),
        (
            DUET,
            "Ctrl+C G Down Ctrl+Shift+Down Shift+Down Down Ctrl+C",
            (1, 1),
        ),
    ] {
        let mut editor = editor(chart);
        keys(&mut editor, chords);
        assert_eq!(editor.marked(), Some(marked), "{chords}");
        keys(&mut editor, "Ctrl+Z");
        assert_eq!(editor.marked(), None, "{chords}");
        keys(&mut editor, "Ctrl+Z");
        assert_eq!((file(&editor).as_str(), editor.marked()), (chart, None));
    }
}

#[test]
fn the_right_line_is_pasted_after_undo_and_reload() {
    let mut undone = editor(SOLO);
    keys(&mut undone, "Ctrl+C G Down Ctrl+C Ctrl+Z Up Ctrl+Shift+V");
    let pasted = (": 44 4 3 eight", ": 44 4 5 four\n: 48 1 7  five");
    assert_eq!(file(&undone), with(SOLO, &[pasted, ("- 50", "- 51")]));
    let mut again = editor(SOLO);
    keys(&mut again, "Down Ctrl+C R");
    again.reloaded(ChartDoc::parse(SOLO.as_bytes()).unwrap());
    assert_eq!(again.marked(), Some((0, 1)));
    keys(&mut again, "Up Ctrl+Shift+V");
    assert_eq!(file(&again), with(SOLO, &[pasted, ("- 50", "- 51")]));
}

#[test]
fn pasting_copies_what_the_marked_line_holds_now() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Down Ctrl+C G Down Ctrl+Shift+V");
    assert!(file(&editor).contains("* 28 4 5 four\n: 32 1 7  five\n"));
    // Also from one voice to the other.
    let mut duet = super::editor(DUET);
    keys(&mut duet, "Ctrl+C Shift+Down Down Ctrl+Shift+V");
    assert!(file(&duet).contains("- 11\n: 30 4 0 a\n: 34 4 0  b\n- 40\n: 60 4 5 m\n- 70\n"));
}

#[test]
fn rap_notes_stay_rap_notes() {
    let mut editor = editor("#BPM:120\nR 0 4 0 a\nE\n");
    for (chords, kind) in [("G", "G"), ("G", "R"), ("F", "F"), ("F", ":")] {
        keys(&mut editor, chords);
        assert_eq!(file(&editor), format!("#BPM:120\n{kind} 0 4 0 a\nE\n"));
    }
}

#[test]
fn the_octave_of_the_note_counts_when_it_is_sung() {
    let mut editor = editor(SOLO);
    editor.hear(Some(-4.8), 0.0);
    editor.hear(None, 0.0);
    assert_eq!(editor.pitch(), Some(-4.8));
    keys(&mut editor, "Right N");
    assert!(file(&editor).contains("\n: 4 2 7  two\n"));
}

#[test]
fn reloading_is_a_step_that_can_be_undone() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Down G R");
    let edited = file(&editor);
    keys(&mut editor, "Alt+N");
    editor.hear(Some(0.0), 3_600.0);
    assert!(!editor.recorded(0, 1).is_empty());
    // Another program has changed the file as well.
    let elsewhere = SOLO.replace("eight", "nine");
    editor.reloaded(ChartDoc::parse(elsewhere.as_bytes()).unwrap());
    assert_eq!((file(&editor), editor.place()), (elsewhere, at(0, 0, 0)));
    assert!(editor.playing().is_none() && editor.recorded(0, 1).is_empty());
    assert_eq!(editor.notice(), Some(&Notice::Reloaded));
    assert!(!editor.unsaved());
    keys(&mut editor, "Ctrl+Z");
    assert_eq!((file(&editor), editor.place()), (edited, at(0, 1, 0)));
    assert!(editor.unsaved());
}

#[test]
fn saving_is_answered_later() {
    let mut editor = editor(SOLO);
    let effects = keys(&mut editor, "G S");
    let bytes = SOLO.replace(": 0 4", "* 0 4").into_bytes();
    assert_eq!(effects, [Effect::Save(bytes)]);
    // Edited again before the disk was ready.
    keys(&mut editor, "Right G S");
    assert!(editor.unsaved());
    editor.saved();
    assert_eq!(editor.notice(), Some(&Notice::Saved));
    assert!(editor.unsaved(), "the first save lacks the second edit");
    editor.save_failed();
    assert!(editor.unsaved());
    keys(&mut editor, "S");
    editor.saved();
    assert!(!editor.unsaved());
    keys(&mut editor, "Ctrl+Z");
    assert!(editor.unsaved(), "older than the file");
    keys(&mut editor, "Ctrl+Y");
    assert!(!editor.unsaved());
}

#[test]
fn saving_names_the_first_mistake_and_leaves_the_cursor() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Down Down Ctrl+Slash Right Ctrl+Slash Down");
    keys(&mut editor, "Up Up Right Ctrl+Slash S");
    editor.saved();
    let Some(Notice::SavedWithMistakes {
        first, count, duet, ..
    }) = editor.notice()
    else {
        panic!("{:?}", editor.notice());
    };
    // The note of length 0 that the last split made.
    assert_eq!(
        (first.line, first.note, *count, *duet),
        (1, Some(2), 1, false)
    );
    assert_eq!(editor.place(), at(0, 1, 2));
}

#[test]
fn a_save_tells_once_that_the_song_is_a_duet_now_or_no_longer() {
    let mut editor = editor(SOLO);
    let mut saved = |chords: &str| {
        keys(&mut editor, chords);
        editor.saved();
        editor.notice().cloned().unwrap()
    };
    assert_eq!(saved("Ctrl+Shift+D S"), Notice::SavedAsDuet);
    assert_eq!(saved("Down G S"), Notice::Saved);
    let solo = Notice::SavedAsSolo {
        without_medley: false,
    };
    assert_eq!(saved("Ctrl+Shift+D S"), solo);
    assert_eq!(saved("G S"), Notice::Saved);
    // Made and dissolved before the file knew of it.
    assert_eq!(saved("Ctrl+Shift+D Ctrl+Shift+D S"), Notice::Saved);
    // Mistakes in the notes do not hide it. Voice 2 has one of its own.
    let both = saved("Ctrl+Shift+D Shift+Down Alt+Right S");
    let text = both.text();
    assert!(text.contains("no longer appears in Challenge"), "{text}");
    assert!(text.contains(" 2, line 1, note 1: "), "{text}");
    let text = saved("Down S").text();
    assert!(
        text.starts_with("Saved. Mistakes in the notes: 1."),
        "{text}"
    );
    // Not the other way round either, with a mistake in the voice that stays.
    let text = saved("Shift+Up Alt+Right Ctrl+Shift+D S").text();
    assert!(text.contains(" Line 2, note 1: "), "{text}");
    assert!(text.contains("The song is no longer a duet."), "{text}");
    let text = saved("G S").text();
    assert!(!text.contains("duet"), "{text}");
}

/// The tags of a medley mean nothing in a duet, but the file may have them.
#[test]
fn a_dissolved_duet_that_loses_its_medley_says_both() {
    let tags = "#GAP:1000\n#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:44";
    let chart = DUET.replace("#GAP:1000", tags);
    let saved = |chords: &str| {
        let mut editor = editor(&chart);
        keys(&mut editor, chords);
        editor.saved();
        let notice = editor.notice().unwrap();
        assert_eq!(notice.level(), Level::Warning);
        notice.text()
    };
    let lost = "File saved, but without the medley: it does not work with #RELATIVE.";
    let gone = Notice::DuetDissolved.text();
    assert_eq!(saved("Ctrl+Shift+D Shift+S"), format!("{lost} {gone}"));
    let text = saved("Ctrl+Shift+D Alt+Right Shift+S");
    assert!(
        text.starts_with("Saved without the medley. Mistakes in the notes: 1. Line 1, note 1: "),
        "{text}"
    );
    assert!(text.ends_with(&gone), "{text}");
}

#[test]
fn relative_beats_have_no_medley() {
    let mut editor = editor(SOLO);
    let effects = keys(&mut editor, "A Down Shift+A Shift+S");
    let [Effect::Save(bytes)] = &effects[..] else {
        panic!("{effects:?}");
    };
    let saved = String::from_utf8(bytes.clone()).unwrap();
    assert!(saved.contains("#RELATIVE:yes\n") && !saved.contains("MEDLEY"));
    editor.saved();
    assert_eq!(editor.notice(), Some(&Notice::SavedWithoutMedley));
    assert!(!editor.unsaved());
    keys(&mut editor, "A");
    assert_eq!(editor.notice(), Some(&Notice::MedleyWithRelative));
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(editor.doc().medley_end_beat(), Some(24));
    // Mistakes in the notes are named as well.
    keys(&mut editor, "Up Alt+Right Shift+S");
    editor.saved();
    let text = editor.notice().unwrap().text();
    assert!(text.contains("without the medley"), "{text}");
    assert!(text.contains("Line 1, note 1: "), "{text}");
}

#[test]
fn edits_of_an_earlier_session_are_one_key_away() {
    let mut editor = editor(SOLO);
    let rescued = SOLO.replace("one", "won");
    editor.offer(
        ChartDoc::parse(rescued.as_bytes()).unwrap(),
        "Ctrl+Y".to_string(),
    );
    let text = editor.notice().unwrap().text();
    assert!(text.contains("Ctrl+Y"), "{text}");
    assert_eq!(file(&editor), SOLO);
    keys(&mut editor, "Ctrl+Y");
    assert_eq!(file(&editor), rescued);
    assert!(editor.unsaved());
    keys(&mut editor, "Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
}

#[test]
fn edits_of_an_earlier_session_wait_until_they_are_fetched() {
    let rescued = SOLO.replace("one", "won");
    let start = || {
        let mut editor = editor(SOLO);
        let doc = ChartDoc::parse(rescued.as_bytes()).unwrap();
        editor.offer(doc, "Ctrl+Y".to_string());
        editor
    };
    // The hint was overlooked.
    let mut overlooked = start();
    keys(&mut overlooked, "Shift+Right Ctrl+Z");
    assert_eq!(file(&overlooked), SOLO);
    // First comes what was undone just now.
    keys(&mut overlooked, "Ctrl+Y");
    let shifted = file(&overlooked);
    assert!(shifted.contains("\n: 1 4 0 one\n"));
    // Holding the key too long is not enough.
    assert!(hold(&mut overlooked, "Ctrl+Y", 3).is_empty());
    assert_eq!(file(&overlooked), shifted);
    keys(&mut overlooked, "Ctrl+Y");
    assert_eq!(file(&overlooked), rescued);
    assert_eq!(overlooked.notice(), Some(&Notice::Recovered));
    keys(&mut overlooked, "Ctrl+Z");
    assert_eq!(file(&overlooked), shifted);
    // It was seen now, so an edit forgets it like everything else.
    keys(&mut overlooked, "Ctrl+Y Ctrl+Z G Ctrl+Y");
    assert_eq!(overlooked.notice(), Some(&Notice::NothingToRedo));
    // A held key does all that was undone, and says nothing about it.
    let mut held = start();
    keys(&mut held, "Shift+Right G Ctrl+Z Ctrl+Z Ctrl+Y");
    assert_eq!(held.notice(), None);
    hold(&mut held, "Ctrl+Y", 5);
    assert!(file(&held).contains("\n* 1 4 0 one\n"));
    // Saving and reloading do not lose it either.
    let mut later = start();
    keys(&mut later, "G S");
    later.saved();
    later.reloaded(ChartDoc::parse(SOLO.as_bytes()).unwrap());
    keys(&mut later, "Down G Ctrl+Y");
    assert_eq!(file(&later), rescued);
}

#[test]
fn rescued_edits_are_known_until_they_are_saved() {
    let mut editor = editor(SOLO);
    let doc = ChartDoc::parse(SOLO.replace("one", "won").as_bytes()).unwrap();
    editor.offer(doc, "Ctrl+Y".to_string());
    keys(&mut editor, "G");
    assert!(!editor.rescued());
    // What is saved now are not they.
    keys(&mut editor, "S Ctrl+Y");
    editor.saved();
    assert!(editor.rescued());
    keys(&mut editor, "Ctrl+Z");
    assert!(!editor.rescued());
    keys(&mut editor, "Ctrl+Y Right G");
    assert!(editor.rescued());
    // A save that fails changes nothing.
    keys(&mut editor, "S");
    editor.save_failed();
    assert!(editor.rescued());
    keys(&mut editor, "S");
    editor.saved();
    keys(&mut editor, "G");
    assert!(!editor.rescued() && editor.unsaved());
}

/// Once they are in the file, no way through undo and redo makes them new: the
/// next crash would call the file a changed one.
#[test]
fn saved_rescued_edits_are_not_rescued_again_by_undo() {
    let mut editor = editor(SOLO);
    let doc = ChartDoc::parse(SOLO.replace("one", "won").as_bytes()).unwrap();
    editor.offer(doc, "Ctrl+Y".to_string());
    keys(&mut editor, "Ctrl+Y Right G Right G Ctrl+Z S");
    // A step that is not closed keeps the future from before it.
    keys(&mut editor, "Shift+Right");
    editor.saved();
    keys(&mut editor, "Shift+Left Ctrl+Z");
    let mut steps = 0;
    for chord in ["Ctrl+Y", "Ctrl+Z"] {
        for _ in 0..5 {
            assert!(!editor.rescued(), "{chord}");
            keys(&mut editor, chord);
            steps += usize::from(editor.unsaved());
        }
    }
    assert!(steps > 0 && editor.doc().voices[0].lines[0].notes[0].text == "one");
}

#[test]
fn a_notice_lasts_until_the_next_key() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "C");
    assert_eq!(editor.notice(), Some(&Notice::Capitalized));
    // The key was held a little too long.
    hold(&mut editor, "Shift+Space", 2);
    assert_eq!(editor.notice(), Some(&Notice::Capitalized));
    keys(&mut editor, "B");
    assert_eq!(editor.notice(), None);
    editor.say("disk full".to_string(), Level::Warning);
    let notice = editor.notice().unwrap();
    assert_eq!(
        (notice.text().as_str(), notice.level()),
        ("disk full", Level::Warning)
    );
}
