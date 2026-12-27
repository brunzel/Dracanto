//! MIDI files made byte by byte: what is read, what becomes a chart, and that no
//! damage makes the reader fail.

use rsing_format::midi::{MidiError, MidiFile, Selection};
use rsing_format::parse_song_bytes;

/// Ticks of a quarter note in these files.
const QUARTER: u32 = 480;

fn number(mut value: u32) -> Vec<u8> {
    let mut out = vec![(value & 0x7F) as u8];
    while value > 0x7F {
        value >>= 7;
        out.insert(0, (value & 0x7F) as u8 | 0x80);
    }
    out
}

/// One event: its distance to the last one, and its bytes.
fn after(delta: u32, bytes: &[u8]) -> Vec<u8> {
    [number(delta), bytes.to_vec()].concat()
}

fn meta(delta: u32, kind: u8, data: &[u8]) -> Vec<u8> {
    let head = [&[0xFF, kind][..], &number(data.len() as u32)].concat();
    after(delta, &[&head[..], data].concat())
}

fn track(events: &[Vec<u8>]) -> Vec<u8> {
    let body = [events.concat(), meta(0, 0x2F, &[])].concat();
    let length = (body.len() as u32).to_be_bytes();
    [&b"MTrk"[..], &length, &body].concat()
}

fn file(format: u16, division: u16, tracks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"MThd\0\0\0\x06".to_vec();
    for word in [format, tracks.len() as u16, division] {
        out.extend(word.to_be_bytes());
    }
    [out, tracks.concat()].concat()
}

/// A note of half a quarter on every quarter, with a syllable each if there are
/// any.
fn melody(keys: &[u8], words: &[&str]) -> Vec<Vec<u8>> {
    let mut events = Vec::new();
    for (i, key) in keys.iter().enumerate() {
        let rest = if i == 0 { 0 } else { QUARTER / 2 };
        if let Some(word) = words.get(i) {
            events.push(meta(rest, 0x05, word.as_bytes()));
            events.push(after(0, &[0x90, *key, 100]));
        } else {
            events.push(after(rest, &[0x90, *key, 100]));
        }
        events.push(after(QUARTER / 2, &[0x80, *key, 0]));
    }
    events
}

fn tempo(delta: u32, quarter_us: u32) -> Vec<u8> {
    meta(delta, 0x51, &quarter_us.to_be_bytes()[1..])
}

fn all(midi: &MidiFile) -> Selection {
    Selection {
        notes: midi.parts.iter().map(|p| !p.notes.is_empty()).collect(),
        lyrics: midi.parts.iter().map(|p| !p.lyrics.is_empty()).collect(),
    }
}

/// Start, length, pitch and text of every note, and the first beat of every line.
type Written = (Vec<(i64, i64, i32, String)>, Vec<i64>);

fn written(bytes: &[u8]) -> Written {
    let midi = MidiFile::parse(bytes).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    let notes = made.notes();
    let notes = notes.map(|n| (n.start, n.length, n.pitch, n.text.clone()));
    let lines = made.lines.iter().map(|line| line.start);
    (notes.collect(), lines.collect())
}

#[test]
fn a_melody_with_words_becomes_a_chart_that_the_game_reads() {
    let events = [
        vec![meta(0, 0x03, b"Voice")],
        melody(&[60, 62, 64, 59], &["/Hel", "lo ", "/new ", "line"]),
    ];
    let tracks = [track(&[tempo(0, 500_000)]), track(&events.concat())];
    let bytes = file(1, QUARTER as u16, &tracks);
    let midi = MidiFile::parse(&bytes).unwrap();
    assert_eq!(midi.parts.len(), 1);
    assert_eq!((midi.parts[0].track, midi.parts[0].channel), (1, Some(0)));
    assert_eq!(midi.parts[0].name, "Voice");
    assert_eq!(midi.parts[0].excerpt(40), "Hello new line");
    assert!(!midi.damaged && !midi.changes_tempo());

    let made = midi.convert(&midi.suggest()).unwrap();
    assert_eq!((made.bpm, made.gap_ms), (240.0, 0.0));
    assert_eq!((made.lost, made.silent), (0, 0));
    let song = parse_song_bytes(&made.chart("T", "A", "t.mp3"));
    assert_eq!(song.metadata.title, "T");
    assert_eq!(song.metadata.bpm, 240.0);
    assert_eq!(song.metadata.audio.as_deref(), Some("t.mp3"));
    let lyrics: Vec<String> = song.lines.iter().map(|line| line.lyric()).collect();
    let lyrics: Vec<&str> = lyrics.iter().map(|line| line.trim()).collect();
    assert_eq!(lyrics, ["Hello", "new line"]);
    let first = &song.lines[0].notes[0];
    // A quarter at 120 beats per minute has eight beats at 240.
    assert_eq!((first.start_beat, first.length, first.pitch), (0.0, 4.0, 0));
    assert_eq!(song.lines[1].notes[1].pitch, -1);
}

/// A song without a note is no song; a damaged length can make one of these.
#[test]
fn a_file_whose_only_note_never_ends_makes_no_chart() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(0x0FFF_FFFF, &[0x80, 60, 0]),
    ];
    let midi = MidiFile::parse(&file(0, 1, &[track(&events)])).unwrap();
    assert_eq!(midi.parts[0].notes.len(), 1);
    assert!(midi.convert(&all(&midi)).is_none());
}

#[test]
fn format_0_is_split_by_channel() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(0, &[0x99, 35, 100]),
        after(100, &[0x80, 60, 0]),
        after(0, &[0x89, 35, 0]),
    ];
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    let channels: Vec<_> = midi.parts.iter().map(|part| part.channel).collect();
    assert_eq!(channels, [Some(0), Some(9)]);
    assert!(midi.parts[1].drums());
    // Nobody sings the drums.
    assert_eq!(midi.suggest().notes, [true, false]);
}

#[test]
fn a_status_may_be_left_out_and_a_silent_start_is_an_end() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(240, &[60, 0]),
        after(240, &[64, 100]),
        // Some programs go on behind a meta event.
        meta(0, 0x01, b"remark"),
        after(240, &[64, 0]),
    ];
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    let notes = midi.parts[0].notes.iter();
    let notes: Vec<_> = notes.map(|n| (n.start, n.end, n.key)).collect();
    assert_eq!(notes, [(0, 240, 60), (480, 720, 64)]);
    assert!(!midi.damaged);
}

#[test]
fn other_events_are_skipped() {
    let events = [
        after(0, &[0xC0, 5]),
        after(0, &[0xB0, 7, 100]),
        after(0, &[0xE0, 0, 64]),
        after(0, &[0xD0, 3]),
        after(0, &[0xA0, 60, 3]),
        after(0, &[0xF0, 3, 1, 2, 0xF7]),
        after(0, &[0x90, 60, 100]),
        after(480, &[0x80, 60, 64]),
    ];
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    assert_eq!(midi.parts[0].notes.len(), 1);
    assert!(!midi.damaged);
}

#[test]
fn a_key_can_start_again_before_its_old_end_is_written() {
    let (on, off) = ([0x90, 60, 100], [0x80, 60, 0]);
    let first = after(0, &on);
    let last = after(480, &off);
    for [second, third] in [
        [after(480, &on), after(0, &off)],
        [after(480, &off), after(0, &on)],
    ] {
        let events = [first.clone(), second, third, last.clone()];
        let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
        let notes = midi.parts[0].notes.iter();
        let notes: Vec<_> = notes.map(|n| (n.start, n.end)).collect();
        assert_eq!(notes, [(0, 480), (480, 960)]);
    }
}

#[test]
fn the_tempo_that_lasts_longest_in_all_counts() {
    // Three times a second at 120, and twice a bit longer at 75.
    let (fast, slow) = (500_000, 800_000);
    let map = [
        tempo(0, fast),
        tempo(960, slow),
        tempo(640, fast),
        tempo(960, slow),
        tempo(640, fast),
    ];
    let note = [after(0, &[0x90, 60, 100]), after(4_160, &[0x80, 60, 0])];
    let midi = MidiFile::parse(&file(1, 480, &[track(&map), track(&note)])).unwrap();
    assert_eq!(midi.convert(&all(&midi)).unwrap().bpm, 240.0);
}

#[test]
fn very_many_tempos_do_not_take_long() {
    let count = 200_000;
    let map: Vec<_> = (0..count)
        .map(|i| tempo(u32::from(i > 0), 300_000 + i))
        .collect();
    let note = [after(0, &[0x90, 60, 100]), after(count, &[0x80, 60, 0])];
    let midi = MidiFile::parse(&file(1, 480, &[track(&map), track(&note)])).unwrap();
    let begin = std::time::Instant::now();
    let made = midi.convert(&all(&midi)).unwrap();
    // Comparing every tempo with all others takes minutes.
    assert!(begin.elapsed().as_secs() < 20);
    // Each lasts one tick, so the slowest one is the longest.
    assert_eq!(made.bpm.round(), 240.0);
}

#[test]
fn a_change_of_the_tempo_keeps_the_time_of_the_notes() {
    // Two quarters at 120, then three at 60.
    let map = track(&[tempo(0, 500_000), tempo(2 * QUARTER, 1_000_000)]);
    let song = track(&melody(&[60, 61, 62, 63, 64], &[]));
    let midi = MidiFile::parse(&file(1, 480, &[map, song])).unwrap();
    assert!(midi.changes_tempo());
    assert_eq!((midi.tempo_at(0), midi.tempo_at(960)), (120.0, 60.0));
    assert_eq!((midi.ms(960), midi.ms(1440)), (1000.0, 2000.0));
    let made = midi.convert(&all(&midi)).unwrap();
    // The slower tempo lasts longer; it is doubled until beats are short.
    assert_eq!(made.bpm, 240.0);
    let starts: Vec<f64> = made.notes().map(|note| made.ms(note.start)).collect();
    assert_eq!(starts, [0.0, 500.0, 1000.0, 2000.0, 3000.0]);
}

#[test]
fn the_first_note_starts_at_beat_0_and_its_time_is_the_gap() {
    let mut events = melody(&[60, 62], &[]);
    events[0] = after(4 * QUARTER, &[0x90, 60, 100]);
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    assert_eq!(made.gap_ms, 2000.0);
    assert_eq!(made.lines[0].notes[0].start, 0);
    let song = parse_song_bytes(&made.chart("T", "A", "a"));
    assert_eq!(song.metadata.gap_ms, 2000);
}

#[test]
fn ticks_can_count_frames() {
    // 25 frames with 40 ticks: a tick is a millisecond.
    let division = u16::from_be_bytes([(-25i8) as u8, 40]);
    let events = [
        after(1000, &[0x90, 60, 100]),
        after(500, &[0x80, 60, 0]),
        // The tempo means nothing here.
        tempo(0, 100_000),
        after(0, &[0x90, 62, 100]),
        after(500, &[0x80, 62, 0]),
    ];
    let midi = MidiFile::parse(&file(0, division, &[track(&events)])).unwrap();
    assert_eq!((midi.ms(1000), midi.ms(2000)), (1000.0, 2000.0));
    assert_eq!(midi.convert(&all(&midi)).unwrap().gap_ms, 1000.0);
}

#[test]
fn one_note_at_a_time_and_the_highest_of_a_chord() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(0, &[0x90, 67, 100]),
        after(0, &[0x90, 64, 100]),
        // Starts while the chord still sounds.
        after(240, &[0x90, 69, 100]),
        after(240, &[0x80, 60, 0]),
        after(0, &[0x80, 67, 0]),
        after(0, &[0x80, 64, 0]),
        after(0, &[0x80, 69, 0]),
    ];
    let (notes, _) = written(&file(0, 480, &[track(&events)]));
    let notes: Vec<_> = notes.iter().map(|n| (n.0, n.1, n.2)).collect();
    assert_eq!(notes, [(0, 4, 7), (4, 4, 9)]);
}

#[test]
fn notes_shorter_than_a_beat_last_a_beat() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(1, &[0x80, 60, 0]),
        after(479, &[0x90, 60, 100]),
        after(480, &[0x80, 60, 0]),
    ];
    let (notes, _) = written(&file(0, 480, &[track(&events)]));
    assert_eq!((notes[0].1, notes[1].0), (1, 8));
}

#[test]
fn an_open_note_ends_with_its_key_or_with_the_track() {
    let events = [
        after(0, &[0x90, 60, 100]),
        after(480, &[0x90, 60, 100]),
        meta(480, 0x01, b""),
    ];
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    let notes = midi.parts[0].notes.iter();
    let notes: Vec<_> = notes.map(|n| (n.start, n.end)).collect();
    assert_eq!(notes, [(0, 480), (480, 960)]);
}

#[test]
fn a_karaoke_file_names_the_song_and_has_its_words_as_texts() {
    let words = track(&[
        meta(0, 0x01, b"@KMIDI KARAOKE FILE"),
        meta(0, 0x01, b"@TA Made Up Song"),
        meta(0, 0x01, b"@TNobody"),
        meta(0, 0x01, b"\\One"),
        meta(QUARTER, 0x01, b" two"),
        meta(QUARTER, 0x01, b"/three"),
    ]);
    let song = track(&melody(&[60, 62, 64], &[]));
    let bytes = file(1, 480, &[words, song]);
    let midi = MidiFile::parse(&bytes).unwrap();
    assert_eq!(midi.title.as_deref(), Some("A Made Up Song"));
    assert_eq!(midi.artist.as_deref(), Some("Nobody"));
    assert_eq!(midi.parts[0].channel, None);
    let chosen = midi.suggest();
    assert_eq!(chosen.notes, [false, true]);
    assert_eq!(chosen.lyrics, [true, false]);
    let (notes, lines) = written(&bytes);
    let texts: Vec<&str> = notes.iter().map(|n| n.3.as_str()).collect();
    assert_eq!(texts, ["One", " two", "three"]);
    assert_eq!(lines.len(), 2);
}

#[test]
fn hyphens_join_syllables_where_nobody_wrote_spaces() {
    let song = track(&melody(&[60, 62, 64, 65], &["Won-", "der", "is\r", "near"]));
    let (notes, lines) = written(&file(0, 480, &[song]));
    let texts: Vec<&str> = notes.iter().map(|n| n.3.as_str()).collect();
    assert_eq!(texts, ["Won", "der ", "is ", "near "]);
    assert_eq!(lines.len(), 2);
}

#[test]
fn notes_without_a_word_hold_the_last_one() {
    let song = track(&melody(&[60, 62, 64], &["oh "]));
    let midi = MidiFile::parse(&file(0, 480, &[song])).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    let texts: Vec<&str> = made.notes().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, ["oh ", "~", "~"]);
    assert_eq!(made.silent, 2);
    let silent = Selection {
        lyrics: vec![],
        ..all(&midi)
    };
    let made = midi.convert(&silent).unwrap();
    assert!(made.notes().all(|note| note.text == "-"));
    assert_eq!(made.silent, 0);
}

#[test]
fn words_far_from_every_note_are_counted_and_left_out() {
    let words = track(&[meta(0, 0x05, b"near "), meta(20 * QUARTER, 0x05, b"far")]);
    let song = track(&melody(&[60, 62], &[]));
    let midi = MidiFile::parse(&file(1, 480, &[words, song])).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    assert_eq!(made.lost, 1);
    assert!(made.notes().all(|note| note.text != "far"));
}

#[test]
fn without_marks_a_line_ends_at_a_pause_or_when_it_is_full() {
    let mut events = melody(&[60; 4], &[]);
    let mut late = melody(&[60; 40], &[]);
    late[0] = after(5 * QUARTER, &[0x90, 60, 100]);
    events.extend(late);
    let midi = MidiFile::parse(&file(0, 480, &[track(&events)])).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    let lengths: Vec<usize> = made.lines.iter().map(|line| line.notes.len()).collect();
    assert_eq!(lengths, [4, 24, 16]);
    // A line is seen soon after the last word, and never before it is over.
    for pair in made.lines.windows(2) {
        let end = pair[0].end().unwrap();
        assert!(pair[1].start >= end && pair[1].start <= pair[1].notes[0].start);
        assert!(pair[1].start <= end + 2);
    }
}

#[test]
fn a_made_chart_passes_the_check() {
    use rsing_format::{ChartDoc, Layout};
    let words = ["a ", "/b ", "c", "/d ", "e"];
    let song = track(&melody(&[60, 60, 72, 48, 55], &words));
    let midi = MidiFile::parse(&file(0, 96, &[song])).unwrap();
    let made = midi.convert(&all(&midi)).unwrap();
    let doc = ChartDoc::parse(&made.chart("Title\nwith a break", "Ä", "a.mp3")).unwrap();
    assert!(doc.check(Layout::Absolute).is_empty());
    assert_eq!(doc.tag("TITLE"), Some("Title with a break"));
    assert_eq!(doc.tag("ARTIST"), Some("Ä"));
}

#[test]
fn what_is_no_song_is_refused() {
    let refused = |bytes: &[u8]| MidiFile::parse(bytes).unwrap_err();
    assert_eq!(refused(b""), MidiError::NoMidi);
    assert_eq!(refused(b"RIFF"), MidiError::NoMidi);
    assert_eq!(refused(b"#TITLE:a chart\n"), MidiError::NoMidi);
    let song = track(&melody(&[60], &[]));
    assert_eq!(refused(&file(2, 480, &[song])), MidiError::Format2);
    assert_eq!(refused(&file(1, 480, &[track(&[])])), MidiError::Empty);
}

#[test]
fn a_cut_file_keeps_what_was_there() {
    let song = track(&melody(&[60, 62, 64], &["a ", "b ", "c"]));
    let bytes = file(0, 480, &[song]);
    // Without the end of the track and the last end of a note.
    let midi = MidiFile::parse(&bytes[..bytes.len() - 9]).unwrap();
    assert!(midi.damaged);
    assert_eq!(midi.parts[0].notes.len(), 3);
    for length in 0..bytes.len() {
        if let Ok(midi) = MidiFile::parse(&bytes[..length]) {
            midi.convert(&all(&midi));
        }
    }
}

#[test]
fn no_damage_makes_the_reader_fail() {
    let words = melody(&[60, 62, 64, 65], &["a-", "b", "/c", "d"]);
    let good = file(1, 480, &[track(&[tempo(0, 400_000)]), track(&words)]);
    let mut state = 0x2545_F491_4F6C_DD1Du64;
    let mut random = || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..5_000 {
        let mut bytes = good.clone();
        for _ in 0..1 + random() % 6 {
            // The start of the file stays, or nothing behind it is read.
            let at = 8 + (random() as usize) % (bytes.len() - 8);
            bytes[at] = random() as u8;
        }
        let Ok(midi) = MidiFile::parse(&bytes) else {
            continue;
        };
        let suggested = midi.suggest();
        assert_eq!(suggested.notes.len(), midi.parts.len());
        for selection in [suggested, all(&midi)] {
            let Some(made) = midi.convert(&selection) else {
                continue;
            };
            let song = parse_song_bytes(&made.chart("T", "A", "a"));
            assert!(!song.lines.is_empty());
            assert!(made.notes().all(|note| note.length > 0 && note.start >= 0));
        }
    }
}

#[test]
fn texts_may_have_an_old_encoding() {
    let song = track(&[
        meta(0, 0x05, b"gr\xfcn "),
        after(0, &[0x90, 60, 100]),
        meta(240, 0x05, "blün".as_bytes()),
        after(0, &[0x80, 60, 0]),
    ]);
    let midi = MidiFile::parse(&file(0, 480, &[song])).unwrap();
    let texts = midi.parts[0].lyrics.iter();
    let texts: Vec<&str> = texts.map(|l| l.text.as_str()).collect();
    assert_eq!(texts, ["grün ", "blün"]);
}
