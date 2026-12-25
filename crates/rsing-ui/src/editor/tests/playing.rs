//! Takes and the cursor that follows them. One beat lasts 125 ms and beat 0 is
//! at 1000 ms, so beat 20 is at 3500 ms.

use super::*;
use rsing_audio::{Take, Tone};

fn plan(effects: Vec<Effect>) -> PlayPlan {
    match &effects[..] {
        [Effect::Play(plan)] => plan.clone(),
        other => panic!("{other:?}"),
    }
}

fn ms(beat: f64) -> f64 {
    1000.0 + 125.0 * beat
}

/// Clicks and tones in beats: easier to compare with the chart.
fn clicks(take: &Take) -> Vec<f64> {
    take.clicks_ms
        .iter()
        .map(|ms| (ms - 1000.0) / 125.0)
        .collect()
}

fn tones(take: &Take) -> Vec<(f64, f64, f64)> {
    let beat = |ms: f64| (ms - 1000.0) / 125.0;
    let tone = |tone: &Tone| (beat(tone.start_ms), beat(tone.end_ms), tone.midi);
    take.tones.iter().map(tone).collect()
}

const LINE_CLICKS: &[f64] = &[20.0, 24.0];
const REST_CLICKS: &[f64] = &[20.0, 24.0, 28.0, 32.0, 40.0, 44.0];
// A tone lasts until the next one of its line begins.
const LINE_TONES: &[(f64, f64, f64)] = &[(20.0, 24.0, 65.0), (24.0, 25.0, 67.0)];
const REST_TONES: &[(f64, f64, f64)] = &[
    (20.0, 24.0, 65.0),
    (24.0, 25.0, 67.0),
    (28.0, 32.0, 69.0),
    (32.0, 40.0, 71.0),
    (40.0, 42.0, 72.0),
    (44.0, 48.0, 63.0),
];

#[test]
fn every_play_command_has_its_take() {
    let end = 60_000.0;
    let line = (ms(20.0), ms(25.0));
    let rest = (ms(20.0), end);
    let note = (ms(24.0), ms(25.0));
    let one = &LINE_TONES[1..];
    for (chord, span, song, clicked, melody, video) in [
        ("Space", note, true, &[][..], &[][..], false),
        ("Shift+Space", note, false, &[], one, false),
        ("Ctrl+Shift+Space", note, true, &[], one, false),
        ("P", line, true, LINE_CLICKS, &[], false),
        ("Shift+P", line, false, LINE_CLICKS, LINE_TONES, false),
        ("Ctrl+Shift+P", line, true, LINE_CLICKS, LINE_TONES, false),
        ("Alt+P", rest, true, REST_CLICKS, &[], false),
        ("Alt+Shift+P", rest, false, REST_CLICKS, REST_TONES, false),
        (
            "Ctrl+Alt+Shift+P",
            rest,
            true,
            REST_CLICKS,
            REST_TONES,
            false,
        ),
        ("V", rest, true, &[], &[], true),
        ("Shift+V", rest, true, REST_CLICKS, &[], true),
        ("Alt+N", rest, true, &[], &[], false),
    ] {
        let mut editor = editor(SOLO);
        editor.select(at(0, 1, 1));
        let plan = plan(keys(&mut editor, chord));
        let take = &plan.take;
        assert_eq!((take.from_ms, take.until_ms), span, "{chord}");
        assert_eq!((take.song, plan.video), (song, video), "{chord}");
        assert_eq!(clicks(take), clicked, "{chord}");
        assert_eq!(tones(take), melody, "{chord}");
        // Lines are heard from their first note.
        let first = usize::from(chord.contains("Space"));
        assert_eq!(editor.place(), at(0, 1, first), "{chord}");
        assert_eq!(editor.playing().unwrap().records(), chord == "Alt+N");
    }
}

#[test]
fn a_recorded_line_plays_on_until_the_last_sound_has_arrived() {
    let mut editor = editor(SOLO);
    editor.set_mic_delay(180.0);
    let take = plan(keys(&mut editor, "Shift+N")).take;
    assert_eq!((take.from_ms, take.until_ms), (ms(0.0), ms(12.0) + 230.0));
    assert!(take.song && take.clicks_ms.is_empty() && take.tones.is_empty());
}

#[test]
fn the_medley_plays_from_its_start_to_its_end() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Right A Down Down Shift+A Up");
    let take = plan(keys(&mut editor, "Alt+J")).take;
    assert_eq!((take.from_ms, take.until_ms), (ms(4.0), ms(30.0)));
    assert!(take.song && take.clicks_ms.is_empty() && take.tones.is_empty());
    assert_eq!(editor.place(), at(0, 0, 1));
    editor.tick(ms(21.0), false);
    assert_eq!(editor.place(), at(0, 1, 0));
    editor.tick(ms(30.0), true);
    assert_eq!(editor.place(), at(0, 2, 0));
}

#[test]
fn the_cursor_follows_the_line_and_comes_back() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 1));
    keys(&mut editor, "P");
    for (beat, note) in [(0.0, 0), (3.9, 0), (4.0, 1), (7.0, 1), (8.0, 2), (11.9, 2)] {
        editor.tick(ms(beat), false);
        assert_eq!(editor.place(), at(0, 0, note), "beat {beat}");
    }
    editor.tick(ms(12.0), true);
    assert_eq!(editor.place(), at(0, 0, 1));
    assert!(editor.playing().is_none());
    // Late frames of the clock do not move it any more.
    editor.tick(ms(12.0), true);
    assert_eq!(editor.place(), at(0, 0, 1));
}

/// Beginning of a note and the break of its line, in beats.
struct Sung {
    place: Place,
    start: i64,
    line: i64,
}

fn notes(doc: &ChartDoc, voice: usize) -> Vec<Sung> {
    let lines = doc.voices[voice].lines.iter().enumerate();
    let notes = lines.flat_map(|(l, line)| {
        let notes = line.notes.iter().enumerate();
        notes.map(move |(n, note)| Sung {
            place: at(voice, l, n),
            start: note.start,
            line: line.start,
        })
    });
    notes.collect()
}

/// Play the take that a key starts frame by frame, as the clock of the sound
/// goes, and compare every picture with the chart.
fn play_through(editor: &mut Editor, chord: &str, frame_ms: f64) -> usize {
    let take = plan(keys(editor, chord)).take;
    let notes = notes(editor.doc(), editor.voice());
    let beat_of = |ms: f64| (ms - 1000.0) / 125.0;
    let first = editor.place().cursor.line;
    let one_line = editor.playing().unwrap().range() == Range::Line;
    let frames = ((take.until_ms - take.from_ms) / frame_ms).ceil() as usize;
    for frame in 0..frames {
        let clock_ms = take.from_ms + frame as f64 * frame_ms;
        editor.tick(clock_ms, false);
        let beat = beat_of(clock_ms);
        assert!((editor.heard_beat().unwrap() - beat).abs() < 0.01);
        // The line whose break is over, and in it the note that has begun.
        let heard = notes.iter().filter(|note| match one_line {
            true => note.place.cursor.line == first,
            false => note.place.cursor.line >= first && note.line as f64 <= beat + 1e-6,
        });
        let line = heard.map(|note| note.place.cursor.line).max();
        let line = line.unwrap_or(first);
        let mut inside = notes.iter().filter(|note| note.place.cursor.line == line);
        let begun = |note: &&Sung| note.start as f64 <= beat + 1e-6;
        let sung = inside.clone().take_while(begun).last();
        let expected = sung.or(inside.next()).unwrap().place;
        assert_eq!(editor.place(), expected, "{chord} at beat {beat}");
        let waits = editor.playing().unwrap().waits();
        assert_eq!(waits, sung.is_none(), "{chord} at beat {beat}");
    }
    editor.tick(take.until_ms, true);
    assert!(editor.playing().is_none() && editor.heard_beat().is_none());
    frames
}

#[test]
fn whole_lines_and_the_whole_song_run_with_the_clock() {
    // 60 pictures a second, a slow computer, and hardly any.
    for frame_ms in [1000.0 / 60.0, 71.3, 480.0] {
        let mut editor = editor(SOLO);
        for chord in ["P", "Shift+P", "Ctrl+Shift+P"] {
            for line in 0..4 {
                editor.select(at(0, line, 0));
                keys(&mut editor, "Left Right");
                let home = editor.place();
                assert!(play_through(&mut editor, chord, frame_ms) > 0);
                assert_eq!(editor.place(), home, "{chord} {frame_ms}");
            }
        }
        for chord in ["Alt+P", "Ctrl+Alt+Shift+P", "V", "Shift+V"] {
            editor.select(at(0, 0, 1));
            // From the first note on to the end of the song, after 59 seconds.
            let frames = play_through(&mut editor, chord, frame_ms);
            assert_eq!(frames, (59_000.0 / frame_ms).ceil() as usize);
            assert_eq!(editor.place(), at(0, 3, 0), "{chord}");
        }
        assert_eq!(file(&editor), SOLO);
    }
}

#[test]
fn a_picture_that_runs_ahead_or_behind_does_not_leave_the_take() {
    for offset in [-300.0, 300.0] {
        // From the second line: before it is the first one.
        let mut editor = editor(SOLO);
        editor.select(at(0, 1, 0));
        let take = plan(keys(&mut editor, "Alt+P")).take;
        editor.tick(take.from_ms + offset, false);
        assert_eq!(editor.place(), at(0, 1, 0));
        assert!(!editor.playing().unwrap().waits());
        assert!(editor.playing().unwrap().at_ms() >= take.from_ms);
        editor.tick(ms(45.0) + offset, false);
        let line = if offset < 0.0 { 2 } else { 3 };
        assert_eq!(editor.place().cursor.line, line);
        // A medley ends in its own line, also if the next one follows at once.
        let chart = SOLO.replace("- 27\n", "- 25\n");
        let mut editor = self::editor(&chart);
        keys(&mut editor, "A Down Right Shift+A");
        let take = plan(keys(&mut editor, "Alt+J")).take;
        assert_eq!(take.until_ms, ms(25.0));
        for (clock_ms, finished) in [(ms(24.9) + offset, false), (ms(25.0), true)] {
            editor.tick(clock_ms, finished);
            assert_eq!(editor.place().cursor.line, 1);
        }
        assert_eq!(editor.place(), at(0, 1, 1));
    }
}

#[test]
fn a_line_does_not_go_on_to_the_next_one() {
    // The next line begins before this one ends.
    let chart = SOLO.replace("- 16\n: 20", "- 9\n: 10");
    let mut editor = editor(&chart);
    keys(&mut editor, "P");
    editor.tick(ms(11.0), false);
    assert_eq!(editor.place(), at(0, 0, 2));
}

#[test]
fn the_rest_of_the_song_changes_lines_at_the_breaks() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 1));
    keys(&mut editor, "Alt+P");
    for (beat, line, note, waits) in [
        (8.0, 0, 2, false),
        (15.9, 0, 2, false),
        // The break is over, but the note has not begun.
        (16.0, 1, 0, true),
        (20.0, 1, 0, false),
        (26.9, 1, 1, false),
        (45.0, 3, 0, false),
        (400.0, 3, 0, false),
    ] {
        editor.tick(ms(beat), false);
        assert_eq!(editor.place(), at(0, line, note), "beat {beat}");
        assert_eq!(editor.playing().unwrap().waits(), waits, "beat {beat}");
    }
    // It ended in another line, so the cursor stays there.
    editor.tick(60_000.0, true);
    assert_eq!(editor.place(), at(0, 3, 0));
}

#[test]
fn the_first_arrow_only_stops() {
    for (chord, beat, stopped, next) in [
        // In the line where it started, back to its note.
        ("Right", 9.0, at(0, 0, 1), at(0, 0, 2)),
        ("Left", 9.0, at(0, 0, 1), at(0, 0, 0)),
        // Elsewhere the note that was heard is caught.
        ("Right", 25.0, at(0, 1, 1), at(0, 1, 0)),
        ("Left", 25.0, at(0, 1, 1), at(0, 1, 0)),
    ] {
        let mut editor = editor(SOLO);
        editor.select(at(0, 0, 1));
        keys(&mut editor, "Alt+P");
        editor.tick(ms(beat), false);
        assert_eq!(keys(&mut editor, chord), [Effect::Stop]);
        assert_eq!(editor.place(), stopped, "{chord} at {beat}");
        assert!(keys(&mut editor, chord).is_empty());
        assert_eq!(editor.place(), next, "{chord} at {beat}");
    }
    // A single note is no reason to wait.
    let mut editor = editor(SOLO);
    keys(&mut editor, "Space");
    assert_eq!(keys(&mut editor, "Right"), [Effect::Stop]);
    assert_eq!(editor.place(), at(0, 0, 1));
}

#[test]
fn other_arrows_stop_and_act_at_once() {
    let playing = || {
        let mut editor = editor(SOLO);
        editor.select(at(0, 0, 1));
        keys(&mut editor, "Alt+P");
        editor
    };
    // Up and down start from the line that was heard.
    for (chord, place) in [("Down", at(0, 2, 0)), ("Up", at(0, 0, 0))] {
        let mut editor = playing();
        editor.tick(ms(21.0), false);
        assert_eq!(keys(&mut editor, chord), [Effect::Stop]);
        assert_eq!(editor.place(), place, "{chord}");
    }
    // Moving a note means the one where playing started, not a neighbour as in
    // the original; in another line it is the one that was heard.
    for (chord, beat, old, new, note) in [
        ("Shift+Right", 9.0, ": 4 2 2  two", ": 5 2 2  two", 1),
        ("Alt+Right", 9.0, ": 4 2 2  two", ": 4 3 2  two", 1),
        ("Ctrl+Left", 9.0, ": 4 2 2  two", ": 3 3 2  two", 1),
        // The pitch belongs to what was heard.
        ("Ctrl+Up", 9.0, "* 8 4 4  three", "* 8 4 5  three", 2),
        ("Shift+Right", 21.0, ": 20 4 5 four", ": 21 4 5 four", 0),
    ] {
        let mut editor = playing();
        editor.tick(ms(beat), false);
        assert_eq!(keys(&mut editor, chord), [Effect::Stop], "{chord}");
        let file = file(&editor);
        assert!(file.contains(new) && !file.contains(old), "{chord}: {file}");
        assert_eq!(editor.place().cursor.note, note, "{chord}");
        assert!(editor.playing().is_none());
    }
}

#[test]
fn an_arrow_stops_whatever_is_held_with_it() {
    for (chord, stopped) in [
        // Left and right go back to the note where playing started.
        ("Ctrl+Alt+Right", at(0, 0, 1)),
        ("Ctrl+Shift+Right", at(0, 0, 1)),
        ("Alt+Shift+Left", at(0, 0, 1)),
        // Up and down stay at the note that was heard.
        ("Alt+Up", at(0, 0, 2)),
        ("Alt+Down", at(0, 0, 2)),
        ("Ctrl+Alt+Down", at(0, 0, 2)),
        ("Alt+Shift+Up", at(0, 0, 2)),
        // A command that cannot do anything in this song.
        ("Shift+Down", at(0, 0, 2)),
    ] {
        let mut editor = editor(SOLO);
        editor.select(at(0, 0, 1));
        keys(&mut editor, "Alt+P");
        editor.tick(ms(9.0), false);
        assert_eq!(keys(&mut editor, chord), [Effect::Stop], "{chord}");
        assert!(editor.playing().is_none(), "{chord}");
        assert_eq!(editor.place(), stopped, "{chord}");
        assert_eq!(file(&editor), SOLO, "{chord}");
        assert!(keys(&mut editor, chord).is_empty(), "{chord}");
    }
}

#[test]
fn a_jump_that_leads_nowhere_does_not_stop() {
    let relative = SOLO.replace("#GAP:1000\n", "#GAP:1000\n#RELATIVE:yes\n");
    for (chart, chord, notice) in [
        (SOLO, "J", Notice::NoMedleyStart),
        (SOLO, "Shift+J", Notice::NoMedleyEnd),
        (SOLO, "Shift+K", Notice::NoPreview),
        (DUET, "J", Notice::MedleyInDuet),
        (relative.as_str(), "Shift+J", Notice::MedleyWithRelative),
    ] {
        let mut editor = editor(chart);
        keys(&mut editor, "Alt+P");
        editor.tick(ms(5.0), false);
        assert!(keys(&mut editor, chord).is_empty(), "{chord}");
        assert_eq!(editor.notice(), Some(&notice), "{chord}");
        assert!(editor.playing().is_some(), "{chord}");
        assert_eq!(editor.place(), at(0, 0, 1), "{chord}");
    }
}

#[test]
fn what_leads_elsewhere_stops_and_marks_do_not() {
    let start = || {
        let mut editor = editor(SOLO);
        keys(&mut editor, "K A Down Shift+A G Up P");
        editor.tick(ms(5.0), false);
        editor
    };
    for chord in ["T", "F4", "F5", "Shift+K", "J", "Shift+J", "Ctrl+Z", "R"] {
        let mut editor = start();
        assert_eq!(keys(&mut editor, chord)[0], Effect::Stop, "{chord}");
        assert!(editor.playing().is_none(), "{chord}");
    }
    for chord in [
        "G",
        "F",
        "K",
        "A",
        "Shift+A",
        "Slash",
        "Shift+Slash",
        "0",
        "Shift+9",
        "8",
        "Equal",
        "Shift+M",
        "C",
        "Shift+C",
        "Period",
        "Ctrl+Slash",
        "Ctrl+Delete",
        "Backquote",
        "PageUp",
        "PageDown",
        "S",
        "Tab",
        "Escape",
        "Ctrl+C",
        "Ctrl+PageUp",
        "NumpadAdd",
        "Ctrl+Shift+D",
        "B",
    ] {
        let mut editor = start();
        let effects = keys(&mut editor, chord);
        assert!(!effects.contains(&Effect::Stop), "{chord}");
        assert!(editor.playing().is_some(), "{chord}");
    }
}

#[test]
fn dissolving_a_duet_silences_the_voice_that_goes() {
    for (chords, goes_on) in [("P", true), ("Shift+Down P", false)] {
        let mut editor = editor(DUET);
        keys(&mut editor, chords);
        let effects = keys(&mut editor, "Ctrl+Shift+D");
        assert_eq!(effects.contains(&Effect::Stop), !goes_on, "{chords}");
        assert_eq!(editor.playing().is_some(), goes_on, "{chords}");
        assert_eq!(editor.notice(), Some(&Notice::DuetDissolved));
        assert_eq!(editor.place(), at(0, 0, 0));
    }
}

#[test]
fn marks_go_to_the_note_that_is_heard() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 2));
    keys(&mut editor, "Alt+P");
    editor.tick(ms(5.0), false);
    keys(&mut editor, "G");
    assert!(file(&editor).contains("* 4 2 2  two"));
    editor.tick(ms(24.5), false);
    keys(&mut editor, "F K");
    assert!(file(&editor).contains("F 24 1 7  five"));
    assert_eq!(editor.preview(), Some(at(0, 1, 1)));
    editor.hear(Some(12.0), ms(24.5));
    keys(&mut editor, "N");
    assert!(file(&editor).contains("F 24 1 12  five"));
}

#[test]
fn a_line_can_be_split_while_it_is_heard() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 2, 0));
    keys(&mut editor, "Ctrl+Shift+P");
    editor.tick(ms(33.0), false);
    let effects = keys(&mut editor, "Slash");
    // The clicks are the same. The tone before the new line ends with its note.
    let [Effect::Change(take)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(clicks(take), [28.0, 32.0, 40.0]);
    assert_eq!(tones(take)[0], (28.0, 30.0, 69.0));
    assert_eq!((take.from_ms, take.until_ms), (ms(28.0), ms(42.0)));
    assert_eq!(editor.place(), at(0, 3, 0));
    editor.tick(ms(40.5), false);
    assert_eq!(editor.place(), at(0, 3, 1));
    editor.tick(ms(42.0), true);
    assert_eq!(editor.place(), at(0, 3, 1));
}

#[test]
fn the_cursor_comes_back_to_its_note_after_others_came_or_went() {
    // Started at " three"; an earlier note is heard when the line is edited.
    for (chord, beat, home) in [
        ("Ctrl+Slash", 1.0, 3),
        ("Ctrl+Slash", 5.0, 3),
        ("Ctrl+Delete", 1.0, 1),
        ("Ctrl+Delete", 5.0, 1),
        // It was split itself: its first half. It was deleted: what is there now.
        ("Ctrl+Slash", 9.0, 2),
        ("Ctrl+Delete", 9.0, 1),
        // As many notes as before.
        ("Ctrl+PageUp", 1.0, 2),
        ("Shift+M", 1.0, 2),
    ] {
        let mut editor = editor(SOLO);
        editor.select(at(0, 0, 2));
        keys(&mut editor, "P");
        editor.tick(ms(beat), false);
        keys(&mut editor, chord);
        editor.tick(ms(12.0), true);
        assert_eq!(editor.place(), at(0, 0, home), "{chord} at {beat}");
    }
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 2));
    keys(&mut editor, "P");
    editor.tick(ms(1.0), false);
    keys(&mut editor, "Ctrl+Slash Shift+Right");
    let expected = [
        (": 0 4 0 one", ": 0 2 0 one\n: 2 2 0 ~"),
        ("* 8 4 4  three", "* 9 4 4  three"),
        ("- 16", "- 15"),
    ];
    assert_eq!(file(&editor), with(SOLO, &expected));
}

#[test]
fn clicks_follow_the_gap_and_the_bpm_at_once() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "P");
    let effects = keys(&mut editor, "0");
    let [Effect::Change(take)] = &effects[..] else {
        panic!("{effects:?}");
    };
    assert_eq!(take.clicks_ms, [1010.0, 1510.0, 2010.0]);
    // The song itself does not jump, and it ends where it would have.
    assert_eq!((take.from_ms, take.until_ms), (1000.0, 2500.0));
    editor.tick(1505.0, false);
    assert_eq!(editor.place(), at(0, 0, 0));
    keys(&mut editor, "9");
    editor.tick(1505.0, false);
    assert_eq!(editor.place(), at(0, 0, 1));
    // Without clicks nothing has to change.
    keys(&mut editor, "V");
    assert!(keys(&mut editor, "0").is_empty());
}

#[test]
fn playing_again_starts_the_line_that_is_heard() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 1));
    keys(&mut editor, "Alt+P");
    editor.tick(ms(24.0), false);
    let take = plan(keys(&mut editor, "P")).take;
    assert_eq!(take.from_ms, ms(20.0));
    editor.tick(ms(25.0), true);
    assert_eq!(editor.place(), at(0, 1, 1));
}

#[test]
fn the_note_key_catches_the_note_that_is_heard() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "P");
    editor.tick(ms(9.0), false);
    let take = plan(keys(&mut editor, "Space")).take;
    assert_eq!((take.from_ms, take.until_ms), (ms(8.0), ms(12.0)));
    editor.tick(ms(12.0), true);
    assert_eq!(editor.place(), at(0, 0, 2));
    // A split may select another note meanwhile, and it stays selected.
    editor.select(at(0, 1, 1));
    keys(&mut editor, "Space Ctrl+Slash");
    editor.tick(ms(25.0), true);
    assert_eq!(editor.place(), at(0, 1, 2));
}

#[test]
fn the_video_starts_again_where_it_started() {
    let mut editor = editor(DUET);
    keys(&mut editor, "Shift+Down Down V");
    editor.tick(ms(61.0), false);
    assert_eq!(editor.place(), at(1, 2, 0));
    let plan = plan(keys(&mut editor, "Shift+V"));
    assert!(plan.video);
    assert_eq!(plan.take.from_ms, ms(30.0));
    assert_eq!(editor.place(), at(1, 1, 0));
    // The song without the video does not go back.
    editor.tick(ms(61.0), false);
    keys(&mut editor, "P");
    assert_eq!(editor.place(), at(1, 2, 0));
}

/// Until something has begun there, the other voice stays where its singer left
/// it, however often the video starts again.
#[test]
fn the_video_brings_the_other_voice_back_as_well() {
    let mut editor = editor(DUET);
    keys(&mut editor, "Down V");
    assert_eq!((editor.place(), editor.cursor(1).line), (at(0, 1, 0), 0));
    editor.tick(ms(23.0), false);
    assert_eq!(editor.cursor(1).line, 0);
    for again in ["V", "Shift+V", "V"] {
        editor.tick(ms(61.0), false);
        assert_eq!((editor.place(), editor.cursor(1).line), (at(0, 2, 0), 2));
        keys(&mut editor, again);
        assert_eq!((editor.place(), editor.cursor(1).line), (at(0, 1, 0), 0));
        editor.tick(ms(23.0), false);
        assert_eq!(editor.cursor(1).line, 0, "{again}");
    }
}

#[test]
fn everything_but_the_gap_closes_the_video() {
    let watch = || {
        let mut editor = editor(SOLO);
        keys(&mut editor, "Down V");
        editor.tick(ms(30.0), false);
        assert!(editor.playing().unwrap().video());
        editor
    };
    for (chord, ms) in [("7", -10), ("Shift+7", -100), ("Ctrl+7", -1000)] {
        for (chord, ms) in [(chord.to_string(), ms), (chord.replace('7', "8"), -ms)] {
            let mut editor = watch();
            let place = editor.place();
            // The gap says where the video is, and the sound knows nothing of it.
            assert!(hold(&mut editor, &chord, 3).is_empty(), "{chord}");
            assert_eq!(editor.doc().video_gap(), f64::from(3 * ms) / 1000.0);
            assert!(editor.playing().unwrap().video(), "{chord}");
            assert_eq!(editor.place(), place);
        }
    }
    let shows = |editor: &Editor| editor.playing().is_some_and(Playing::video);
    for chord in [
        "P", "Shift+P", "Alt+P", "Space", "Right", "Down", "Up", "Shift+N",
    ] {
        let mut editor = watch();
        keys(&mut editor, chord);
        assert!(!shows(&editor), "{chord}");
    }
    // Undo turns the song off, and the video with it.
    let mut editor = watch();
    keys(&mut editor, "Shift+8");
    assert_eq!(keys(&mut editor, "Ctrl+Z"), [Effect::Stop]);
    assert_eq!(editor.doc().video_gap(), 0.0);
    assert!(editor.playing().is_none());
    let mut editor = watch();
    editor.tick(60_000.0, true);
    assert!(!shows(&editor));
}

#[test]
fn n_closes_the_video_and_the_song_goes_on() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "Down V");
    editor.tick(ms(45.0), false);
    assert!(keys(&mut editor, "N").is_empty());
    let playing = editor.playing().unwrap();
    assert!(!playing.video());
    assert_eq!(playing.at_ms(), ms(45.0));
    // The next one starts from here and not from where the first one started.
    let line = editor.place().cursor.line;
    assert!(line > 1);
    let plan = plan(keys(&mut editor, "V"));
    assert!(plan.video && plan.take.from_ms > ms(20.0));
    assert_eq!(editor.place(), at(0, line, 0));
}

#[test]
fn a_video_that_cannot_be_played_is_said_and_the_song_goes_on() {
    let mut editor = editor(SOLO);
    editor.video_failed();
    keys(&mut editor, "P");
    editor.video_failed();
    assert_eq!(editor.notice(), None, "nobody wants to see it");
    keys(&mut editor, "Down V");
    editor.tick(ms(45.0), false);
    editor.video_failed();
    assert_eq!(editor.notice(), Some(&Notice::VideoFailed));
    assert!(!editor.playing().unwrap().video());
    // The file may be there now. It is tried again from the same line.
    let plan = plan(keys(&mut editor, "V"));
    assert!(plan.video && editor.playing().unwrap().video());
    assert_eq!((plan.take.from_ms, editor.notice()), (ms(20.0), None));
}

#[test]
fn the_other_voice_follows_only_to_the_end_of_the_song() {
    let mut editor = editor(DUET);
    keys(&mut editor, "Down Shift+Down Down Down Shift+Up P");
    editor.tick(ms(23.0), true);
    assert_eq!(editor.cursor(1).line, 2);
    keys(&mut editor, "Alt+P");
    // Nothing has begun there yet, so it stays where its singer left it.
    editor.tick(ms(23.0), false);
    assert_eq!(editor.cursor(1).line, 2);
    editor.tick(ms(30.0), false);
    assert_eq!(editor.cursor(1).line, 1);
    editor.tick(ms(62.0), false);
    assert_eq!((editor.place(), editor.cursor(1).line), (at(0, 2, 0), 2));
    // What begins together with the take counts.
    keys(&mut editor, "Up Up");
    keys(&mut editor, "Alt+P");
    editor.tick(ms(0.0), false);
    assert_eq!(editor.cursor(1).line, 0);
    keys(&mut editor, "Down Alt+P");
    // Clicks come from the active voice alone.
    assert_eq!(clicks(editor.playing().unwrap().take()), [20.0, 40.0]);
}

/// The time goes back when the GAP grows, and before a command, which counts what
/// is heard and not what the picture shows.
#[test]
fn the_other_voice_goes_back_with_the_time() {
    // Voice 2 is left at the end. After the start of the take it goes on at 30.
    let start = |chords: &str| {
        let mut editor = editor(DUET);
        keys(&mut editor, "Shift+Down Down Down Shift+Up Down Alt+P");
        editor.tick(ms(31.0), false);
        assert_eq!(editor.cursor(1), at(1, 1, 0).cursor);
        keys(&mut editor, chords);
        editor
    };
    let mut early = start("G");
    early.tick(ms(29.0), false);
    assert_eq!(early.cursor(1), at(1, 2, 0).cursor);
    keys(&mut early, "Shift+Down");
    assert_eq!(early.place(), at(1, 2, 0));

    let mut later = start("Shift+0");
    later.tick(ms(31.0), false);
    assert_eq!(later.cursor(1), at(1, 2, 0).cursor);
    later.tick(ms(31.0) + 1_000.0, false);
    assert_eq!(later.cursor(1), at(1, 1, 0).cursor);

    // A voice that is made meanwhile does not know the cursor of an older one.
    let mut made = editor(DUET);
    keys(
        &mut made,
        "Shift+Down Down Down Shift+Up Ctrl+Shift+D Down Alt+P",
    );
    keys(&mut made, "Ctrl+Shift+D 9");
    made.tick(ms(21.0), false);
    assert_eq!(made.cursor(1), at(1, 0, 0).cursor);

    // A line that is given up during the take leaves its place to the last one.
    use Command::*;
    let mut given_up = editor(DUET);
    given_up.begin_drag();
    let edits = [
        GoToVoice2,
        NextLine,
        NoteUp,
        GoToVoice1,
        NextNote,
        SplitLine,
        NextLine,
        NextLine,
        GoToVoice2,
        PlayRestSong,
    ];
    for command in edits {
        given_up.command(command, false);
    }
    assert_eq!(given_up.cursor(0).line, 3);
    given_up.cancel_drag();
    given_up.tick(ms(31.0), false);
    assert_eq!(given_up.cursor(0).line, 2);
}

#[test]
fn without_a_song_the_tones_still_play() {
    for (state, notice) in [
        (SongState::Loading, Notice::SongLoading),
        (SongState::Missing, Notice::SongMissing),
    ] {
        let mut editor = editor(SOLO);
        editor.set_song(state);
        for chord in ["Space", "P", "Ctrl+Shift+P", "V", "Shift+N", "Alt+P"] {
            assert!(keys(&mut editor, chord).is_empty(), "{chord}");
            assert_eq!(editor.notice(), Some(&notice), "{chord}");
        }
        assert!(editor.playing().is_none());
        let take = plan(keys(&mut editor, "Alt+Shift+P")).take;
        assert_eq!(take.until_ms, ms(48.0));
        plan(keys(&mut editor, "Shift+Space"));
    }
}

#[test]
fn without_a_video_the_song_plays_all_the_same() {
    let mut editor = editor(&with(SOLO, &[("#VIDEO:a.mp4", "#VIDEO:")]));
    editor.select(at(0, 1, 1));
    for (chord, clicked) in [("V", &[][..]), ("Shift+V", REST_CLICKS)] {
        let plan = plan(keys(&mut editor, chord));
        assert_eq!(
            (plan.take.from_ms, plan.take.until_ms),
            (ms(20.0), 60_000.0)
        );
        assert!(plan.take.song && !plan.video, "{chord}");
        assert!(!editor.playing().unwrap().video(), "{chord}");
        assert_eq!(clicks(&plan.take), clicked, "{chord}");
        assert_eq!(editor.notice(), Some(&Notice::NoVideo), "{chord}");
        // Again from the line where it started, as with a video.
        editor.tick(ms(45.0), false);
        assert_eq!(editor.place(), at(0, 3, 0));
    }
}

/// The file can name another video when it is read again, or one at last.
#[test]
fn whether_there_is_a_video_is_what_the_chart_says_now() {
    let without = with(SOLO, &[("#VIDEO:a.mp4", "#COMMENT:none")]);
    let mut editor = editor(&without);
    let shows = |editor: &mut Editor| plan(keys(editor, "V")).video;
    assert!(!shows(&mut editor));
    editor.reloaded(ChartDoc::parse(SOLO.as_bytes()).unwrap());
    assert!(shows(&mut editor));
    keys(&mut editor, "Ctrl+Z");
    assert!(!shows(&mut editor));
    keys(&mut editor, "Ctrl+Y");
    assert!(shows(&mut editor));
}

#[test]
fn nothing_plays_behind_the_end_of_the_song() {
    let mut editor = editor(SOLO);
    editor.set_song(SongState::Ready { length_ms: 4000.0 });
    editor.select(at(0, 2, 0));
    for chord in ["Space", "P", "Alt+P", "Alt+Shift+P"] {
        assert!(keys(&mut editor, chord).is_empty(), "{chord}");
        assert_eq!(editor.notice(), Some(&Notice::BehindSong), "{chord}");
        assert_eq!(editor.place(), at(0, 2, 0));
    }
    // Tones need no song.
    plan(keys(&mut editor, "Shift+P"));
}

#[test]
fn a_held_play_key_does_not_start_again() {
    let mut editor = editor(SOLO);
    keys(&mut editor, "P");
    assert!(hold(&mut editor, "P", 3).is_empty());
    assert!(editor.playing().is_some());
}

#[test]
fn broken_sound_ends_playing_like_the_end_of_the_line() {
    let mut editor = editor(SOLO);
    editor.select(at(0, 0, 2));
    keys(&mut editor, "P");
    editor.silent();
    assert!(editor.playing().is_none());
    assert_eq!(editor.place(), at(0, 0, 2));
}

#[test]
fn the_recording_is_as_late_as_the_microphone() {
    let mut editor = editor(SOLO);
    editor.set_mic_delay(200.0);
    editor.hear(Some(2.0), ms(0.0));
    assert!(editor.recorded(0, 0).is_empty(), "nothing is recorded yet");
    keys(&mut editor, "Alt+N");
    for step in 0..400 {
        // Silence until beat 4 is heard, then an octave above the notes.
        let heard = ms(0.0) + f64::from(step) * 20.0;
        let sung = (heard - 200.0 >= ms(4.0)).then_some(14.0);
        editor.hear(sung, heard);
    }
    let beats: Vec<(i64, f64)> = editor.recorded(0, 0);
    assert_eq!(beats.first(), Some(&(4, 2.0)));
    assert_eq!(beats.last(), Some(&(11, 2.0)));
    assert_eq!(beats.len(), 8);
    // It follows the times of the notes.
    keys(&mut editor, "Shift+M");
    assert_eq!(editor.recorded(0, 0).len(), 16);
    // The key has ended the recording, but the song goes on.
    assert!(!editor.playing().unwrap().records());
    let before = editor.recorded(0, 1).len();
    editor.hear(Some(5.0), 30_000.0);
    assert_eq!(editor.recorded(0, 1).len(), before);
    // What arrives at first was sung before the recording began.
    editor.set_mic_delay(500.0);
    editor.select(at(0, 2, 0));
    keys(&mut editor, "Shift+D Shift+N");
    editor.hear(Some(5.0), ms(28.0));
    assert!(editor.recorded(0, 1).is_empty());
    // The next one starts with an empty track.
    keys(&mut editor, "Shift+N");
    assert!(editor.recorded(0, 0).is_empty());
}

#[test]
fn a_recording_belongs_to_the_voice_for_which_it_was_sung() {
    let mut editor = editor(DUET);
    let mut sing = |chords: &str| {
        keys(&mut editor, chords);
        for beat in 0..20 {
            editor.hear(Some(2.0), ms(f64::from(beat)));
        }
        let has_track = |voice| !editor.recorded(voice, 0).is_empty();
        [0, 1].map(has_track)
    };
    // Both voices have notes at these beats.
    assert_eq!(sing("Alt+N"), [true, false]);
    assert_eq!(sing("Shift+Down"), [true, false], "only a look at it");
    assert_eq!(sing("Alt+N"), [false, true]);
    assert_eq!(sing("Shift+Up"), [false, true]);
}
