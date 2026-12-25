//! What the microphone delivers: the pitch for `N` and the track of a recording.

use super::*;

/// 125 ms per beat, beat 0 at 1000 ms.
fn ms(beat: f64) -> f64 {
    1000.0 + 125.0 * beat
}

/// How late the microphone is.
const DELAY: f64 = 200.0;

fn singer(chart: &str) -> Editor {
    let mut editor = editor(chart);
    editor.set_mic_delay(DELAY);
    editor
}

/// The time between two blocks of the microphone.
const BLOCK: f64 = 46.4;

/// Sing from one beat to another.
fn sing(editor: &mut Editor, from: f64, until: f64, melody: impl Fn(f64) -> Option<f64>) {
    let mut sung = ms(from);
    while sung < ms(until) {
        editor.hear(melody((sung - ms(0.0)) / 125.0), sung + DELAY);
        sung += BLOCK;
    }
}

fn beats(editor: &Editor, voice: usize, line: usize) -> Vec<i64> {
    let track = editor.recorded(voice, line);
    track.iter().map(|(beat, _)| *beat).collect()
}

#[test]
fn the_last_pitch_stays_in_silence_but_it_is_not_sung() {
    let mut editor = singer(SOLO);
    assert_eq!((editor.pitch(), editor.sings()), (None, false));
    keys(&mut editor, "N");
    assert_eq!(editor.notice(), Some(&Notice::NothingSung));
    editor.hear(Some(-4.8), 0.0);
    assert_eq!((editor.pitch(), editor.sings()), (Some(-4.8), true));
    for silence in [None, Some(f64::NAN), None] {
        editor.hear(silence, 0.0);
        assert_eq!((editor.pitch(), editor.sings()), (Some(-4.8), false));
    }
    // It is for as many notes as one likes, and each gets the octave nearest to
    // its old pitch.
    keys(&mut editor, "N Right N Down N");
    let expected = [
        (": 0 4 0 one", ": 0 4 -5 one"),
        (": 4 2 2  two", ": 4 2 7  two"),
        (": 20 4 5 four", ": 20 4 7 four"),
    ];
    assert_eq!(file(&editor), with(SOLO, &expected));
    keys(&mut editor, "Ctrl+Z Ctrl+Z Ctrl+Z");
    assert_eq!(file(&editor), SOLO);
}

#[test]
fn a_recorded_line_has_its_gaps_and_stays_behind_the_notes() {
    let mut editor = singer(SOLO);
    editor.select(at(0, 1, 1));
    keys(&mut editor, "Shift+N");
    assert!(editor.records());
    // Two octaves too low, with a breath of one beat.
    sing(&mut editor, 20.0, 26.0, |beat| {
        (!(22.0..23.0).contains(&beat)).then_some(if beat < 24.0 { -19.0 } else { -17.0 })
    });
    assert_eq!(
        editor.recorded(0, 1),
        [(20, 5.0), (21, 5.0), (23, 5.0), (24, 7.0)]
    );
    editor.tick(ms(25.0) + DELAY, true);
    assert!(!editor.records());
    assert_eq!(editor.place(), at(0, 1, 1));
    // What is sung now changes nothing, whatever is played, edited or undone.
    keys(&mut editor, "P");
    sing(&mut editor, 20.0, 26.0, |_| Some(1.0));
    keys(&mut editor, "Alt+P Down G Ctrl+Z Up");
    assert_eq!(beats(&editor, 0, 1), [20, 21, 23, 24]);
    // It lies in the song, so a note can be moved to it.
    editor.select(at(0, 1, 0));
    keys(&mut editor, "Shift+Right Ctrl+Up");
    assert_eq!(beats(&editor, 0, 1), [21, 23, 24]);
    // Only the next recording takes its place.
    editor.select(at(0, 3, 0));
    keys(&mut editor, "Alt+N");
    assert!(editor.recorded(0, 1).is_empty());
}

#[test]
fn every_beat_of_a_fast_song_is_recorded_whenever_the_blocks_come() {
    for (bpm, picture) in [(325, 60.0), (400, 60.0), (800, 60.0), (800, 30.0)] {
        for phase in 0..47 {
            let mut editor = singer(&format!("#BPM:{bpm}\n: 0 8 0 a\n: 8 4 0 b\nE\n"));
            keys(&mut editor, "Shift+N");
            let until = editor.playing().unwrap().take().until_ms;
            // The voice is there before the song. A block is read with the next
            // picture, when a bit more of the song was played.
            let mut arrives = f64::from(phase);
            let mut position = 0.0;
            while position < until {
                position = f64::min(position + 1000.0 / picture, until);
                if arrives <= position {
                    editor.hear(Some(0.0), position);
                    arrives += BLOCK;
                }
            }
            let all: Vec<i64> = (0..12).collect();
            let name = format!("BPM {bpm}, {picture} pictures, {phase} ms");
            assert_eq!(beats(&editor, 0, 0), all, "{name}");
        }
    }
}

#[test]
fn every_key_ends_the_recording_but_not_always_the_song() {
    let keymap = Keymap::default();
    for (chord, plays) in [
        ("G", true),
        ("PageUp", true),
        ("N", true),
        ("Left", false),
        // They mean nothing, or nothing with these modifiers.
        ("Q", true),
        ("Ctrl+Alt+F9", true),
        ("Ctrl+Alt+Left", false),
    ] {
        let mut editor = singer(SOLO);
        keys(&mut editor, "Shift+N");
        // The key that started it may still be down.
        hold(&mut editor, "Shift+N", 3);
        sing(&mut editor, 0.0, 3.0, |_| Some(0.0));
        assert!(editor.records());
        keys(&mut editor, chord);
        assert_eq!(editor.playing().is_some(), plays, "{chord}");
        assert!(!editor.records(), "{chord}");
        sing(&mut editor, 3.0, 6.0, |_| Some(0.0));
        assert_eq!(beats(&editor, 0, 0), [0, 1, 2], "{chord}");
    }
    for chord in ["Q", "Ctrl+Alt+F9"] {
        assert_eq!(keymap.command(press(chord)), None, "{chord}");
    }
    // Some keyboards have keys of which only the sign is known.
    let mut editor = singer(SOLO);
    keys(&mut editor, "Shift+N");
    editor.text('ç');
    assert!(!editor.records() && editor.playing().is_some());
    assert_eq!(file(&editor), SOLO);
}

#[test]
fn what_was_sung_before_the_song_began_is_not_recorded() {
    for delay in [0.0, DELAY] {
        let mut editor = singer(SOLO);
        editor.set_mic_delay(delay);
        keys(&mut editor, "Shift+N");
        // The output is still opening, and the song stands at its beginning.
        for _ in 0..20 {
            editor.hear(Some(3.0), ms(0.0));
        }
        editor.hear(Some(3.0), ms(0.0) + delay);
        assert!(editor.recorded(0, 0).is_empty(), "{delay}");
        for step in 1..12 {
            editor.hear(Some(0.0), ms(0.0) + delay + BLOCK * f64::from(step));
        }
        assert_eq!(editor.recorded(0, 0)[0], (0, 0.0), "{delay}");
    }
}

#[test]
fn the_last_note_is_recorded_although_the_song_ends_with_it() {
    let mut editor = singer(SOLO);
    let until = |editor: &mut Editor, length_ms| {
        editor.set_song(SongState::Ready { length_ms });
        keys(editor, "Alt+N");
        editor.playing().unwrap().take().until_ms
    };
    let last = ms(48.0);
    assert_eq!(until(&mut editor, last), last + DELAY + 50.0);
    assert_eq!(until(&mut editor, last + 100.0), last + DELAY + 50.0);
    assert_eq!(until(&mut editor, last + 5_000.0), last + 5_000.0);
    // Notes behind the end of a song that is too short do not count.
    assert_eq!(until(&mut editor, 3_000.0), 3_000.0 + DELAY + 50.0);
    // Without a recording nobody has to wait.
    editor.set_song(SongState::Ready { length_ms: last });
    keys(&mut editor, "Alt+P");
    assert_eq!(editor.playing().unwrap().take().until_ms, last);
}

#[test]
fn a_recording_belongs_to_the_voice_for_which_it_was_sung() {
    let mut editor = singer(DUET);
    keys(&mut editor, "Shift+Down Shift+N");
    sing(&mut editor, 0.0, 8.0, |_| Some(1.0));
    assert_eq!(beats(&editor, 1, 0), [0, 1, 2, 3, 4, 5, 6, 7]);
    // The other one has notes at the same time, but somebody else sings them.
    assert!(beats(&editor, 0, 0).is_empty());
    keys(&mut editor, "Shift+Up");
    assert_eq!(beats(&editor, 1, 0).len(), 8);
    keys(&mut editor, "Shift+N");
    sing(&mut editor, 0.0, 8.0, |_| Some(1.0));
    assert_eq!(
        (beats(&editor, 0, 0).len(), beats(&editor, 1, 0).len()),
        (8, 0)
    );
}

#[test]
fn without_a_microphone_everything_else_works_and_it_is_said() {
    for mic in [MicState::Muted, MicState::Failed] {
        let broken = Some(Notice::NoVoice(mic));
        let mut editor = singer(SOLO);
        editor.set_mic(mic);
        // Nobody has asked for it yet.
        assert_eq!((editor.mic(), editor.notice()), (mic, None));
        for chord in ["N", "Shift+N", "Alt+N"] {
            keys(&mut editor, chord);
            assert_eq!(editor.notice(), broken.as_ref(), "{chord}");
        }
        assert_eq!(editor.notice().unwrap().level(), Level::Warning);
        assert!(editor.playing().is_some(), "the song is heard all the same");
        keys(&mut editor, "Up Ctrl+Up");
        assert_eq!(editor.notice(), None);
        assert!(editor.unsaved());

        // It comes back, and with it the voice.
        editor.set_mic(MicState::Works);
        keys(&mut editor, "Alt+N");
        assert_eq!(editor.notice(), None);
        editor.hear(Some(2.0), ms(1.0));
        assert!(editor.sings());
        // It breaks during a recording. The last pitch can still be used.
        editor.set_mic(mic);
        assert!(!editor.sings());
        assert_eq!(editor.notice(), broken.as_ref());
        keys(&mut editor, "Ctrl+C");
        editor.set_mic(mic);
        assert_eq!(editor.notice(), Some(&Notice::LineMarked), "said once");
        keys(&mut editor, "N");
        assert_eq!((editor.pitch(), editor.notice()), (Some(2.0), None));
    }
}
