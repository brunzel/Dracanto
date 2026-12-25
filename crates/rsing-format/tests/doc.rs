//! What the song editor keeps, what it changes and what it refuses.

use rsing_format::cp1252::encode_cp1252;
use rsing_format::{
    parse_song_bytes, ChartDoc, DocError, EditLine, EditNote, Layout, NoteType, ProblemKind, Voice,
};

const HEADER: &str = "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:300\n#GAP:100\n";

fn doc(chart: &str) -> ChartDoc {
    ChartDoc::parse(chart.as_bytes()).unwrap()
}

fn written(doc: &ChartDoc) -> String {
    String::from_utf8(doc.to_bytes(Layout::Absolute)).unwrap()
}

fn relative(doc: &ChartDoc) -> String {
    String::from_utf8(doc.to_bytes(Layout::Relative)).unwrap()
}

/// Edit a chart that starts with `HEADER` and return its body.
fn edited(body: &str, edit: impl FnOnce(&mut ChartDoc)) -> String {
    let mut doc = doc(&format!("{HEADER}{body}"));
    edit(&mut doc);
    let text = written(&doc);
    text.strip_prefix(HEADER).expect("same header").to_string()
}

#[track_caller]
fn assert_kept(chart: &str) -> ChartDoc {
    let doc = doc(chart);
    assert_eq!(written(&doc), chart);
    doc
}

fn note(start: i64, text: &str) -> EditNote {
    EditNote::new(NoteType::Normal, start, 2, 0, text)
}

// ------------------------------------------- losses of the original editor

#[test]
fn tags_that_the_original_drops_or_rewrites_are_kept() {
    for tag in [
        "#GENRE:",
        "#a line without a colon",
        "#COVER:missing file [CO].jpg",
        "#YEAR:around 1980",
        "#DuetSingerP1:Left",
        "#MEDLEYSTARTBEAT:4",
        "#PREVIEWSTART:12.5",
        "#MyOwnTag: Some Value ",
        "#GAP:1500.9",
        "#title :In lower case",
        "",
    ] {
        assert_kept(&format!("{tag}\n#BPM:300,00\n: 0 2 0 a\nE\n"));
        assert_kept(&format!("#BPM:300,00\n{tag}\n: 0 2 0 a\nE\n"));
    }
}

#[test]
fn nothing_is_added_that_nobody_asked_for() {
    let mut doc = assert_kept("#BPM:300\n: 0 2 0 a\n- 9\n: 10 2 0 a\nE\n");
    doc.voices[0].lines[0].notes[0].pitch = 5;
    assert_eq!(written(&doc), "#BPM:300\n: 0 2 5 a\n- 9\n: 10 2 0 a\nE\n");
}

#[test]
fn a_phrase_end_behind_the_last_line_is_kept() {
    let doc = assert_kept(": 0 2 0 a\n- 4\n: 6 2 0 b\n- 12\nE\n");
    assert_eq!(doc.voices[0].lines[1].start, 4);
    assert_eq!(doc.voices[0].end, Some(12));
    assert_eq!(doc.to_song().lines[1].end_beat, 12.0);
}

#[test]
fn rap_notes_stay_rap_notes() {
    let doc = assert_kept("R 0 2 0 End\nG 2 2 0 : of - it\nE\n");
    let kinds: Vec<_> = doc.voices[0].lines[0]
        .notes
        .iter()
        .map(|n| n.kind)
        .collect();
    assert_eq!(kinds, [NoteType::Rap, NoteType::RapGolden]);
}

#[test]
fn long_lyrics_are_not_cut() {
    let text = "la".repeat(80);
    let doc = assert_kept(&format!(": 0 2 0 {text}\nE\n"));
    assert_eq!(doc.voices[0].lines[0].notes[0].text, text);
}

#[test]
fn tempo_changes_stay_where_they_were_and_cost_no_tags() {
    let chart = "#BPM:300\nB 40 150\n#EXTRA:x\n: 0 2 0 a\nB 80 100,5\n: 90 2 0 b\nE\n";
    let mut doc = assert_kept(chart);
    assert_eq!(doc.tag("extra"), Some("x"));
    doc.voices[0].lines[0].notes[0].text = "o".into();
    assert_eq!(written(&doc), chart.replace("0 a", "0 o"));
}

#[test]
fn a_byte_order_mark_is_no_obstacle() {
    let doc = assert_kept("\u{feff}#TITLE:Ä\n: 0 2 0 ä\nE\n");
    assert_eq!(doc.tag("TITLE"), Some("Ä"));
}

#[test]
fn everything_behind_the_end_is_kept() {
    assert_kept(": 0 2 0 a\nE\n\n#TITLE:not a tag\n: 1.5 2 0 not a note\n\u{1a}");
    assert_kept(": 0 2 0 a\nE  ");
}

#[test]
fn notes_for_both_voices_become_notes_of_each_voice() {
    let doc = doc("#BPM:300\nP1\n: 0 2 0 a\n- 4\nP3\n:  6 2 0 both\n- 10\nP2\n: 12 2 0 b\nE\n");
    assert_eq!(doc.voices[0].lines.len(), 2);
    assert_eq!(doc.voices[1].lines.len(), 2);
    assert_eq!(
        written(&doc),
        "#BPM:300\nP1\n: 0 2 0 a\n- 4\n:  6 2 0 both\n- 10\nP2\n:  6 2 0 both\n- 10\n: 12 2 0 b\nE\n"
    );
}

// ----------------------------------------------------- lines of the file

#[test]
fn every_line_keeps_its_ending() {
    let chart = "#BPM:300\r\n: 0 2 0 a\n: 2 2 0 b\r: 4 2 0 c\r\n- 8\r\nE";
    let mut doc = assert_kept(chart);
    let line = &mut doc.voices[0].lines[0];
    line.notes[1].length = 1;
    // A new note gets the usual ending of the file.
    line.notes.insert(1, note(1, "x"));
    assert_eq!(
        written(&doc),
        "#BPM:300\r\n: 0 2 0 a\n: 1 2 0 x\r\n: 2 1 0 b\r: 4 2 0 c\r\n- 8\r\nE"
    );
}

#[test]
fn a_missing_end_stays_missing() {
    let chart = "#BPM:300\n: 0 2 0 a\n: 2 2 0 b";
    let mut doc = assert_kept(chart);
    doc.voices[0].lines[0].notes[1].text = "c".into();
    assert_eq!(written(&doc), "#BPM:300\n: 0 2 0 a\n: 2 2 0 c");
    doc.voices[0].lines[0].notes.push(note(4, "d"));
    assert_eq!(written(&doc), "#BPM:300\n: 0 2 0 a\n: 2 2 0 c\n: 4 2 0 d\n");
}

#[test]
fn odd_spacing_is_read_like_the_game_reads_it() {
    let chart = ":\t0   2 \t0  two \n:0 2 0 glued\n: 4 2 z9\n*   6,0 2.0 -3\u{a0}x\nE\n";
    let doc = assert_kept(chart);
    let notes = &doc.voices[0].lines[0].notes;
    let texts: Vec<&str> = notes.iter().map(|n| n.text.as_str()).collect();
    assert_eq!(texts, [" two ", "", "x"]);
    assert_eq!((notes[1].start, notes[1].pitch), (4, 0));
    assert_eq!(
        (notes[2].start, notes[2].length, notes[2].pitch),
        (6, 2, -3)
    );
}

#[test]
fn a_changed_line_is_written_in_the_usual_form() {
    let body = ":  0  2  0  la \n-4\n: 6 2 0 b\n-  9 10\n: 12 2 0 c\nE\n";
    let result = edited(body, |doc| {
        let lines = &mut doc.voices[0].lines;
        lines[0].notes[0].length = 3;
        lines[1].start = 5;
        // The second number keeps its distance.
        lines[2].start = 10;
        lines[2].notes[0].text = "two\nlines".into();
    });
    assert_eq!(
        result,
        ": 0 3 0  la \n- 5\n: 6 2 0 b\n- 10 11\n: 12 2 0 two lines\nE\n"
    );
}

#[test]
fn lines_that_the_game_skips_survive_the_notes_around_them() {
    let body = ": 0 2 0 a\n\none\n: 2 2 0 b\ntwo\n- 4\n: 6 2 0 c\nthree\nE\n";
    let result = edited(body, |doc| {
        let lines = &mut doc.voices[0].lines;
        lines[0].notes.remove(1);
        lines[1].notes[0] = note(7, "new");
    });
    assert_eq!(
        result,
        ": 0 2 0 a\n\none\ntwo\n- 4\n: 7 2 0 new\nthree\nE\n"
    );
    // A copy from further behind does not pull them forward.
    let result = edited(body, |doc| {
        let copy = doc.voices[0].lines[1].clone();
        doc.voices[0].lines.insert(0, copy);
        doc.voices[0].lines[1].start = -1;
    });
    assert_eq!(
        result,
        ": 6 2 0 c\n- -1\n: 0 2 0 a\n\none\n: 2 2 0 b\ntwo\n- 4\n: 6 2 0 c\nthree\nE\n"
    );
}

#[test]
fn a_phrase_end_that_ended_nothing_never_ends_a_line_later() {
    let body = ": 0 2 0 a\n- 4\n- 5\n: 6 2 0 b\nE\n";
    assert_eq!(edited(body, |_| {}), body);
    let joined = edited(body, |doc| {
        let next = doc.voices[0].lines.remove(1);
        doc.voices[0].lines[0].notes.extend(next.notes);
    });
    assert_eq!(joined, ": 0 2 0 a\n: 6 2 0 b\nE\n");
}

#[test]
fn a_line_without_notes_is_not_written() {
    let body = ": 0 2 0 a\n- 4\n: 6 2 0 b\n- 10\n: 12 2 0 c\nE\n";
    let result = edited(body, |doc| doc.voices[0].lines[1].notes.clear());
    assert_eq!(result, ": 0 2 0 a\n- 10\n: 12 2 0 c\nE\n");
}

// --------------------------------------------------------------- encoding

#[test]
fn a_cp1252_chart_keeps_all_bytes_and_its_encoding() {
    // 0x81 and 0x9D have no character in CP1252.
    let chart = b"#TITLE:Fr\xFChling \x81\x9D\r\n: 0 2 0 caf\xE9\r\nE\r\n";
    let mut doc = ChartDoc::parse(chart).unwrap();
    assert_eq!(doc.to_bytes(Layout::Absolute), chart);
    doc.voices[0].lines[0].notes[0].text = "\u{2026}ß".into();
    assert_eq!(
        doc.to_bytes(Layout::Absolute),
        b"#TITLE:Fr\xFChling \x81\x9D\r\n: 0 2 0 \x85\xDF\r\nE\r\n"
    );
}

#[test]
fn a_text_that_does_not_fit_turns_the_chart_into_utf8() {
    let chart = "#TITLE:Frühling\n#ENCODING:CP1252\n#GAP:5\n: 0 2 0 a\nE\n";
    let mut bytes = encode_cp1252(chart).unwrap();
    for bom in [false, true] {
        if bom {
            bytes.splice(0..0, [0xEF, 0xBB, 0xBF]);
        }
        let mut doc = ChartDoc::parse(&bytes).unwrap();
        doc.voices[0].lines[0].notes[0].text = "ř".into();
        assert_eq!(written(&doc), "#TITLE:Frühling\n#GAP:5\n: 0 2 0 ř\nE\n");
        assert_eq!(doc.to_song().metadata.title, "Frühling");
        // The document itself still knows the tag, so undo is complete.
        doc.voices[0].lines[0].notes[0].text = "a".into();
        assert_eq!(doc.to_bytes(Layout::Absolute), bytes);
    }
}

#[test]
fn a_cp1250_chart_stays_cp1250_as_long_as_its_tag_says_so() {
    let chart = b"#ENCODING:CP1250\n#TITLE:P\xF8\xEDb\xECh\n: 0 2 0 a\nE\n";
    let mut doc = ChartDoc::parse(chart).unwrap();
    doc.voices[0].lines[0].notes[0].text = "ř".into();
    let bytes = doc.to_bytes(Layout::Absolute);
    assert_eq!(
        bytes,
        b"#ENCODING:CP1250\n#TITLE:P\xF8\xEDb\xECh\n: 0 2 0 \xF8\nE\n"
    );
    // Without the tag these bytes would be read as CP1252.
    doc.set_tag("ENCODING", None);
    assert_eq!(written(&doc), "#TITLE:Příběh\n: 0 2 0 ř\nE\n");
}

#[test]
fn a_plain_chart_becomes_utf8_with_its_first_special_letter() {
    for (tag, kept) in [
        ("CP1250", false),
        ("Latin1", false),
        ("UTF8", true),
        ("utf-8", true),
        ("", true),
    ] {
        let tag = format!("#ENCODING:{tag}\n");
        let mut doc = assert_kept(&format!("{tag}: 0 2 0 a\nE\n"));
        doc.voices[0].lines[0].notes[0].text = "é".into();
        let kept = if kept { &tag } else { "" };
        assert_eq!(written(&doc), format!("{kept}: 0 2 0 é\nE\n"));
    }
    // Valid UTF-8 with a forgotten tag is left alone.
    assert_kept("#ENCODING:CP1250\n#TITLE:Příběh\n: 0 2 0 a\nE\n");
}

#[test]
fn an_edit_never_makes_cp1252_look_like_utf8() {
    // "Ã¤" is a valid UTF-8 "ä". Only the other letter shows the encoding.
    let mut doc = ChartDoc::parse(b": 0 2 0 \xC3\xA4\n: 2 2 0 \xFC\nE\n").unwrap();
    doc.voices[0].lines[0].notes[1].text = "u".into();
    assert_eq!(written(&doc), ": 0 2 0 Ã¤\n: 2 2 0 u\nE\n");
}

// --------------------------------------------------------- relative beats

const RELATIVE: &str = "#TITLE:T\n#RELATIVE:yes\n#BPM:300\n: 0 2 0 a\n: 6 2 0 b\n- 9 12\n\
                        : 0 2 0 c\n- 6\n- 1 2\nB 1 200\n: 1 2 0 d\n- 5 5\nE\n";

#[test]
fn a_relative_chart_is_read_and_written_with_absolute_beats() {
    let doc = doc(RELATIVE);
    let lines = &doc.voices[0].lines;
    let starts: Vec<i64> = lines.iter().map(|line| line.start).collect();
    assert_eq!(starts, [0, 9, 18]);
    assert_eq!(lines[2].notes[0].start, 21);
    assert_eq!(doc.voices[0].end, Some(25));
    assert!(doc.relative());
    // As the original: absolute beats and no tag. The phrase end that ended
    // nothing only moved the beats, and the change of tempo counts like a note.
    assert_eq!(
        written(&doc),
        "#TITLE:T\n#BPM:300\n: 0 2 0 a\n: 6 2 0 b\n- 9\n: 12 2 0 c\n- 18\nB 21 200\n\
         : 21 2 0 d\n- 25\nE\n"
    );
    let (game, before) = (doc.to_song(), parse_song_bytes(RELATIVE.as_bytes()));
    assert_eq!(game.lines, before.lines);
    assert!(!game.metadata.relative);
}

#[test]
fn an_unedited_relative_chart_can_stay_as_it_is() {
    assert_eq!(relative(&doc(RELATIVE)), RELATIVE);
}

#[test]
fn relative_beats_are_written_like_the_original_does() {
    let chart = format!("{HEADER}: 0 2 0 a\n- 9 10\n: 10 2 0 b\n- 18\n: 20 2 0 c\nE\n");
    assert_eq!(
        relative(&doc(&chart)),
        "#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#RELATIVE:yes\n#BPM:300\n#GAP:100\n\
         : 0 2 0 a\n- 9 9\n: 1 2 0 b\n- 9 9\n: 2 2 0 c\nE\n"
    );
}

#[test]
fn an_edit_in_a_relative_chart_moves_only_what_it_should() {
    let mut doc = doc(RELATIVE);
    doc.voices[0].lines[1].start = 10;
    let saved = ChartDoc::parse(relative(&doc).as_bytes()).unwrap();
    assert_eq!(saved.voices, doc.voices);
    assert!(relative(&doc).contains("- 10 10\n: 2 2 0 c\n"));
}

#[test]
fn relative_charts_lose_their_medley_tags_and_duets_stay_absolute() {
    let medley = "#BPM:300\n#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:2\n: 0 2 0 a\nE\n";
    assert_eq!(
        relative(&doc(medley)),
        "#RELATIVE:yes\n#BPM:300\n: 0 2 0 a\nE\n"
    );
    let duet = "#BPM:300\nP1\n: 0 2 0 a\nP2\n: 4 2 0 b\nE\n";
    assert_eq!(relative(&doc(duet)), duet);
}

#[test]
fn a_tag_that_denies_relative_beats_may_stay() {
    let doc = assert_kept("#RELATIVE:no\n#BPM:300\n: 0 2 0 a\n- 4\n: 6 2 0 b\nE\n");
    assert_eq!(
        relative(&doc),
        "#RELATIVE:yes\n#BPM:300\n: 0 2 0 a\n- 4 4\n: 2 2 0 b\nE\n"
    );
}

#[test]
fn a_relative_chart_is_written_with_the_only_value_that_the_original_knows() {
    let chart = |value| format!("#RELATIVE:{value}\n#BPM:300\n: 0 2 0 a\n- 9 9\n: 1 2 0 b\nE\n");
    for value in ["true", "1", "On"] {
        let doc = doc(&chart(value));
        assert_eq!(doc.voices[0].lines[1].notes[0].start, 10);
        assert_eq!(relative(&doc), chart("yes"), "{value}");
    }
    // This spelling is good enough for both.
    assert_eq!(relative(&doc(&chart("YES"))), chart("YES"));
}

#[test]
fn setting_relative_beats_keeps_a_tag_that_says_the_same() {
    for (tag, relative) in [("YES", true), ("On", true), ("no", false), ("0", false)] {
        let mut doc = doc(&format!("#Relative:{tag}\n: 0 2 0 a\nE\n"));
        doc.set_relative(relative);
        assert_eq!(doc.tag("RELATIVE"), Some(tag));
        doc.set_relative(!relative);
        assert_eq!(doc.relative(), !relative);
    }
}

/// The start of every line in the game.
fn game_starts(chart: &str) -> Vec<f64> {
    let song = parse_song_bytes(chart.as_bytes());
    let lines = [song.lines, song.p1_lines, song.p2_lines].concat();
    lines.iter().map(|line| line.start_beat()).collect()
}

#[test]
fn relative_tags_that_contradict_each_other_move_no_note() {
    let chart = "#RELATIVE:yes\n#BPM:300\nP1\n#RELATIVE:no\n: 10 2 0 a\n- 13\n: 14 2 0 b\nE\n";
    let mut doc = assert_kept(chart);
    for beat in [5, 2] {
        let line = EditLine::new(beat, vec![note(beat, "new")]);
        doc.voices[0].lines.insert(0, line);
        doc.voices[0].lines[1].start = doc.voices[0].lines[1].notes[0].start;
    }
    // The new lines stand between the two tags.
    assert_eq!(game_starts(&written(&doc)), [2.0, 5.0, 10.0, 14.0]);
    doc.voices[0].lines.drain(..2);
    assert_eq!(written(&doc), chart);
}

#[test]
fn a_new_relative_tag_stands_before_everything_that_moves_beats() {
    let chart = "#RELATIVE:yes\n- 5\n#COMMENT:x\n: 0 2 0 a\n- 4\n: 1 2 0 b\n#RELATIVE:no\nE\n";
    let text = relative(&doc(chart));
    assert_eq!(game_starts(chart), [5.0, 10.0]);
    assert_eq!(game_starts(&text), [5.0, 10.0]);
    assert!(text.starts_with("#RELATIVE:yes\n- 5\n#COMMENT:x\n"));
}

// ------------------------------------------------------------------- tags

#[test]
fn a_tag_changes_where_it_stands_and_keeps_its_spelling() {
    let mut doc = doc("#Gap : 1500,50 \n#BPM:300\n#TITLE:T\n: 0 2 0 a\nE\n");
    doc.set_gap_ms(doc.gap_ms() + 10.0);
    doc.set_bpm(doc.bpm() + 0.05);
    doc.set_tag("title", Some(" New\nTitle ".into()));
    assert_eq!(
        written(&doc),
        "#Gap : 1510,5 \n#BPM:300.05\n#TITLE:New Title\n: 0 2 0 a\nE\n"
    );
    doc.set_gap_ms(1500.5);
    doc.set_bpm(300.0);
    assert!(written(&doc).starts_with("#Gap : 1500,50 \n#BPM:300\n"));
}

#[test]
fn a_decimal_comma_survives_whole_numbers() {
    let mut doc = doc("#VIDEOGAP:0,9\n#BPM:298,5\n#GAP:1500,5\n: 0 2 0 a\nE\n");
    doc.set_video_gap(1.0);
    doc.set_bpm(597.0);
    doc.set_gap_ms(1510.0);
    assert!(written(&doc).starts_with("#VIDEOGAP:1\n#BPM:597\n#GAP:1510\n"));
    doc.set_video_gap(1.1);
    doc.set_bpm(298.75);
    doc.set_gap_ms(1510.5);
    assert!(written(&doc).starts_with("#VIDEOGAP:1,1\n#BPM:298,75\n#GAP:1510,5\n"));
    doc.set_video_gap(0.9);
    assert_eq!(doc.tag("VIDEOGAP"), Some("0,9"));
    // A removed tag had a comma too, but a new value with a dot counts more.
    doc.set_tag("VIDEOGAP", None);
    doc.set_video_gap(1.1);
    assert_eq!(doc.tag("VIDEOGAP"), Some("1,1"));
    doc.set_tag("VIDEOGAP", Some("2.5".into()));
    doc.set_video_gap(2.6);
    assert_eq!(doc.tag("VIDEOGAP"), Some("2.6"));
}

#[test]
fn a_new_number_counts_even_if_the_old_one_only_rounds_to_it() {
    // The game cuts the fraction off, so these are 4, 7 and 1499.
    let chart = "#MEDLEYSTARTBEAT:4.7\n#MEDLEYENDBEAT:7,5\n#GAP:1499.9999\n: 0 2 0 a\nE\n";
    let mut doc = doc(chart);
    assert_eq!(doc.medley_start_beat(), Some(4));
    doc.set_medley_start_beat(Some(4));
    doc.set_gap_ms(doc.gap_ms());
    assert_eq!(written(&doc), chart);
    doc.set_medley_start_beat(Some(5));
    doc.set_medley_end_beat(Some(8));
    doc.set_gap_ms(1500.0);
    assert_eq!(doc.medley_start_beat(), Some(5));
    assert_eq!(doc.medley_end_beat(), Some(8));
    let game = doc.to_song().metadata;
    assert_eq!(
        (game.medley_start_beat, game.medley_end_beat),
        (Some(5), Some(8))
    );
    assert_eq!(game.gap_ms, 1500);
    // The beats that the game read before bring the old spelling back.
    doc.set_medley_start_beat(Some(4));
    doc.set_medley_end_beat(Some(7));
    assert_eq!(written(&doc), chart.replace("1499.9999", "1500"));
}

#[test]
fn digits_that_are_never_written_survive_a_step_and_its_reversal() {
    let chart = "#GAP:1500.1234\n#VIDEOGAP:1,23456\n#BPM:298.3712345\n: 0 2 0 a\nE\n";
    let mut doc = doc(chart);
    for by in [10.0, -10.0, 0.0] {
        doc.set_gap_ms(doc.gap_ms() + by);
        doc.set_video_gap(doc.video_gap() + by / 1000.0);
        doc.set_bpm(doc.bpm() + by);
        assert_eq!(written(&doc) == chart, by <= 0.0);
    }
}

#[test]
fn numbers_have_no_needless_digits() {
    let mut doc = doc("#BPM:300\n: 0 2 0 a\nE\n");
    for (bpm, text) in [
        (120.1 + 0.05, "120.15"),
        (299.99999999, "300"),
        (298.37 / 4.0, "74.5925"),
        (1200.0, "1200"),
    ] {
        doc.set_bpm(bpm);
        assert_eq!(doc.tag("BPM"), Some(text));
    }
    doc.set_bpm(f64::NAN);
    assert_eq!(doc.bpm(), 1200.0);
    doc.set_video_gap(-0.01);
    assert_eq!(doc.tag("VIDEOGAP"), Some("-0.01"));
    doc.set_preview_start(Some(41.123_456));
    assert_eq!(doc.tag("PREVIEWSTART"), Some("41.123"));
}

#[test]
fn a_zero_adds_no_tag_but_changes_one() {
    let mut without = doc("#BPM:300\n: 0 2 0 a\nE\n");
    without.set_video_gap(0.1);
    assert_eq!(without.video_gap(), 0.1);
    without.set_video_gap(0.0);
    without.set_gap_ms(-0.0);
    assert_eq!(without, doc("#BPM:300\n: 0 2 0 a\nE\n"));
    let mut with = doc("#VIDEOGAP:1.5\n: 0 2 0 a\nE\n");
    with.set_video_gap(0.0);
    assert_eq!(written(&with), "#VIDEOGAP:0\n: 0 2 0 a\nE\n");
}

#[test]
fn new_tags_go_to_their_usual_place_before_the_notes() {
    let mut doc = doc(&format!(
        "#VIDEO:v.mp4\n{HEADER}#LANGUAGE:English\n#OWN:x\n\n: 0 2 0 a\n#YEAR:1980\nE\n"
    ));
    doc.set_video_gap(0.5);
    doc.set_medley_end_beat(Some(2));
    doc.set_medley_start_beat(Some(0));
    doc.set_preview_start(Some(1.25));
    doc.set_tag("VERSION", Some("1.1.0".into()));
    doc.set_tag("Another", Some("y".into()));
    assert_eq!(
        written(&doc),
        "#VERSION:1.1.0\n#VIDEO:v.mp4\n#VIDEOGAP:0.5\n#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n\
         #BPM:300\n#GAP:100\n#LANGUAGE:English\n#PREVIEWSTART:1.25\n#MEDLEYSTARTBEAT:0\n\
         #MEDLEYENDBEAT:2\n#OWN:x\n#ANOTHER:y\n\n: 0 2 0 a\n#YEAR:1980\nE\n"
    );
    // A chart that starts with a note.
    let mut bare = ChartDoc::parse(b": 0 2 0 a\nE\n").unwrap();
    bare.set_bpm(300.0);
    bare.set_gap_ms(20.0);
    assert_eq!(written(&bare), "#BPM:300\n#GAP:20\n: 0 2 0 a\nE\n");
}

#[test]
fn the_last_tag_of_a_name_counts_and_removing_removes_all() {
    let chart = "#GAP:1\n#BPM:300\n#gap:2\n: 0 2 0 a\nE\n";
    let mut doc = assert_kept(chart);
    assert_eq!(doc.gap_ms(), 2.0);
    doc.set_gap_ms(3.0);
    assert_eq!(written(&doc), chart.replace("gap:2", "gap:3"));
    doc.set_tag("GAP", None);
    assert_eq!(doc.tag("GAP"), None);
    assert_eq!(written(&doc), "#BPM:300\n: 0 2 0 a\nE\n");
    // Its old place is not forgotten.
    doc.set_gap_ms(4.0);
    assert_eq!(written(&doc), "#BPM:300\n#gap:4\n: 0 2 0 a\nE\n");
}

// ------------------------------------------------------------------ duets

#[test]
fn a_duet_keeps_its_sections() {
    let chart = "#BPM:300\n: 0 2 0 early\n- 3\nP 2\n: 4 2 0 b\nP1\n\n: 8 2 0 a\nP2\n- 11\n\
                 : 12 2 0 d\n- 15\nP1  \nE\n";
    let mut doc = assert_kept(chart);
    assert_eq!(doc.voices[0].lines.len(), 2);
    // The marker ended this line, so it ends with its last note.
    assert_eq!(doc.voices[1].lines[1].start, 6);
    assert_eq!(doc.voices[1].end, Some(15));

    doc.voices[0].lines[1].notes[0].pitch = 3;
    doc.voices[1]
        .lines
        .insert(1, EditLine::new(6, vec![note(6, "c")]));
    // Behind the new line the marker no longer says where the next one starts.
    assert_eq!(
        written(&doc),
        "#BPM:300\n: 0 2 0 early\n- 3\nP 2\n: 4 2 0 b\n- 6\n: 6 2 0 c\n- 6\nP1\n\n\
         : 8 2 3 a\nP2\n- 11\n: 12 2 0 d\n- 15\nP1  \nE\n"
    );
}

#[test]
fn sections_that_are_not_in_time_order_are_sorted_with_the_first_edit() {
    let chart = "P1\n: 20 2 0 d\n- 24\nodd\nP2\n: 4 2 0 b\nP1\n:  0 2 0 a\n: 2 2 0 a\n- 5\nE\n";
    let mut doc = assert_kept(chart);
    let starts = |doc: &ChartDoc| -> Vec<i64> {
        doc.voices[0].lines.iter().map(|line| line.start).collect()
    };
    // Every line takes its phrase end along.
    assert_eq!(starts(&doc), [0, 5]);
    assert_eq!(doc.voices[0].end, Some(24));

    doc.voices[1].lines[0].notes[0].pitch = 1;
    assert_eq!(
        written(&doc),
        "P1\n:  0 2 0 a\n: 2 2 0 a\n- 5\n: 20 2 0 d\n- 24\nP2\nodd\n: 4 2 1 b\nE\n"
    );
    doc.voices[1].lines[0].notes[0].pitch = 0;
    assert_eq!(written(&doc), chart);
    // Without sections the order of the file counts, as in the game.
    let doc = assert_kept(": 20 2 0 b\n- 24\n: 0 2 0 a\nE\n");
    assert_eq!(starts(&doc), [20, 24]);
}

#[test]
fn a_joined_line_is_not_cut_by_a_marker() {
    let mut doc = doc("P1\n: 0 2 0 a\n- 3\nP2\n: 0 2 0 b\nP1\n: 4 2 0 c\n: 6 2 0 d\nE\n");
    let next = doc.voices[0].lines.remove(1);
    doc.voices[0].lines[0].notes.extend(next.notes);
    let text = written(&doc);
    assert_eq!(
        text,
        "P1\n: 0 2 0 a\n: 4 2 0 c\n: 6 2 0 d\nP2\n: 0 2 0 b\nP1\nE\n"
    );
    assert_eq!(ChartDoc::parse(text.as_bytes()).unwrap().voices, doc.voices);
}

#[test]
fn a_new_phrase_end_is_written_even_where_a_marker_would_do() {
    // For the original, a marker does not end a line.
    let chart = "P1\n: 0 2 0 a\n- 2\nP2\n: 0 6 0 b\n- 6\nP1\n: 2 2 0 c\n: 6 2 0 d\nE\n";
    let mut doc = assert_kept(chart);
    let lines = &mut doc.voices[0].lines;
    let next = lines.remove(1);
    lines[0].notes.extend(next.notes);
    let half = lines[0].notes.split_off(1);
    lines.push(EditLine::new(2, half));
    assert_eq!(written(&doc), chart);
}

#[test]
fn a_solo_song_becomes_a_duet_and_back() {
    let chart = "#BPM:300\n: 0 2 0 a\nodd\n- 4\n: 6 2 0 b\n- 9\nE\n";
    let mut doc = assert_kept(chart);
    let copy = doc.voices[0].clone();
    doc.voices.push(copy);
    assert!(doc.is_duet() && doc.to_song().is_duet());
    let notes = ": 0 2 0 a\n- 4\n: 6 2 0 b\n- 9\n";
    assert_eq!(
        written(&doc),
        format!(
            "#BPM:300\nP1\n{}P2\n{notes}E\n",
            notes.replace("a\n", "a\nodd\n")
        )
    );
    doc.voices.truncate(1);
    assert_eq!(written(&doc), chart);

    let mut duet = self::doc("P1\n: 0 2 0 a\nP2\n:  4 2 0 b\nE\n");
    duet.voices.remove(0);
    assert_eq!(written(&duet), ":  4 2 0 b\nE\n");
}

#[test]
fn a_duet_with_one_silent_part_is_a_solo_song() {
    for chart in [
        "P1\n: 0 2 0 a\nP2\nE\n",
        "P1\nP2\n: 0 2 0 a\n- 4\n: 6 2 0 b\nE\n",
        "P1\n- 3\nP2\n: 0 2 0 a\n",
    ] {
        let mut doc = assert_kept(chart);
        assert!(!doc.is_duet(), "{chart}");
        doc.voices[0].lines[0].notes[0].text = "o".into();
        assert_eq!(written(&doc), chart.replace("0 a", "0 o"));
    }
}

#[test]
fn a_new_first_line_of_a_duet_stays_in_its_section() {
    let mut doc = doc("#BPM:300\nP1\n: 4 2 0 a\nP2\n: 4 2 0 b\nE\n");
    for voice in &mut doc.voices {
        voice.lines[0].start = 3;
        voice
            .lines
            .insert(0, EditLine::new(0, vec![note(0, "new")]));
    }
    assert_eq!(
        written(&doc),
        "#BPM:300\nP1\n: 0 2 0 new\n- 3\n: 4 2 0 a\nP2\n: 0 2 0 new\n- 3\n: 4 2 0 b\nE\n"
    );
}

// --------------------------------------------------------------- refusals

#[test]
fn charts_that_cannot_be_edited_are_refused_with_the_line() {
    for (chart, error) in [
        ("", DocError::NoNotes),
        ("Just a readme.\r\n\r\nE", DocError::NoNotes),
        ("#TITLE:T\n#BPM:300\nE\n: 0 2 0 a\n", DocError::NoNotes),
        (
            ": 0 2 0 a\r\n: 2.5 2 0 b\r\nE",
            DocError::FractionalBeat { line: 2 },
        ),
        ("\n\n: 0 0,5 0 a\nE\n", DocError::FractionalBeat { line: 3 }),
        (
            ": 0 2 0 a\n- 4.5\nE\n",
            DocError::FractionalBeat { line: 2 },
        ),
        (
            "P1\n: 0 2 0 a\nP4\n: 0 2 0 b\nE\n",
            DocError::ThirdVoice { line: 3 },
        ),
        (
            "#P3:Someone\n: 0 2 0 a\nE\n",
            DocError::ThirdVoice { line: 1 },
        ),
        (": 0 2 0 a\n: x 2 0 b\nE\n", DocError::BadNumber { line: 2 }),
        (
            ": 0 2 0 a\n: 2 -- 0 b\nE\n",
            DocError::BadNumber { line: 2 },
        ),
    ] {
        assert_eq!(ChartDoc::parse(chart.as_bytes()), Err(error), "{chart:?}");
        assert!(!error.to_string().is_empty());
    }
}

#[test]
fn numbers_that_the_game_never_looks_at_are_no_reason_to_refuse() {
    assert_kept("#P3:\n: 0 2 0 a\n- 4 5.5\n- 7.5\n: 1e300 2 0 far\n: 6 2 0 b\nE\n: 1.5 2 0 c\n");
    // With relative beats they move all notes behind them.
    let chart = "#RELATIVE:yes\n: 0 2 0 a\n- 4 5.5\n: 6 2 0 b\nE\n";
    let error = ChartDoc::parse(chart.as_bytes());
    assert_eq!(error, Err(DocError::FractionalBeat { line: 3 }));
    let far = "#RELATIVE:yes\n- 900000000\n- 900000000\n: 0 2 0 a\nE\n";
    let error = ChartDoc::parse(far.as_bytes());
    assert_eq!(error, Err(DocError::BadNumber { line: 4 }));
}

// ----------------------------------------------------------------- checks

/// Kind, line and note of every problem.
fn problems(doc: &ChartDoc) -> Vec<(ProblemKind, usize, usize, Option<usize>)> {
    let problems = doc.check(Layout::Absolute).into_iter();
    problems
        .map(|p| (p.kind, p.voice, p.line, p.note))
        .collect()
}

#[test]
fn a_clean_chart_has_no_problems() {
    let doc = doc(
        "#MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:8\nF -100 0 0 x\n: 0 2 0 a\n: 2 2 0 b\n\
                   - 4\n: 4 4 0 c\n- 6\nE\n",
    );
    assert_eq!(problems(&doc), []);
}

#[test]
fn no_note_starts_before_the_first_line_of_the_original() {
    for (beat, expected) in [
        (-100, vec![]),
        (-101, vec![(ProblemKind::NoteStart, 0, 0, Some(0))]),
    ] {
        assert_eq!(problems(&doc(&format!(": {beat} 2 0 a\nE\n"))), expected);
    }
}

#[test]
fn every_mistake_is_found_at_its_place() {
    use ProblemKind::*;
    for (body, expected) in [
        (
            ": 5 2 0 a\n: 3 1 0 b\n",
            vec![(NoteEnd, 0, 0, Some(0)), (NoteStart, 0, 0, Some(1))],
        ),
        (": 5 -1 0 a\n", vec![(NegativeLength, 0, 0, Some(0))]),
        ("* 5 0 0 a\nF 6 0 0 b\n", vec![(ZeroLength, 0, 0, Some(0))]),
        (": 0 3 0 a\n: 2 1 0 b\n", vec![(NoteEnd, 0, 0, Some(0))]),
        (
            ": 0 5 0 a\n- 4\n: 6 1 0 b\n",
            vec![(NoteEnd, 0, 0, Some(0))],
        ),
        (
            ": 5 1 0 a\n- 4\n: 6 1 0 b\n",
            vec![(NoteEnd, 0, 0, Some(0)), (LineStart, 0, 1, None)],
        ),
        (
            ": 0 1 0 a\n- 4\n: 3 1 0 b\n",
            vec![(NoteStart, 0, 1, Some(0))],
        ),
        (
            "P1\n: 0 1 0 a\nP2\n: 0 0 0 b\n",
            vec![(ZeroLength, 1, 0, Some(0))],
        ),
    ] {
        assert_eq!(problems(&doc(&format!("{body}E\n"))), expected, "{body}");
    }
}

#[test]
fn lines_without_notes_are_problems_except_at_the_end() {
    let mut doc = doc(": 0 2 0 a\nE\n");
    doc.voices[0].lines.push(EditLine::new(4, Vec::new()));
    assert_eq!(problems(&doc), []);
    doc.voices[0]
        .lines
        .push(EditLine::new(6, vec![note(6, "b")]));
    assert_eq!(problems(&doc), [(ProblemKind::EmptyLine, 0, 1, None)]);
    doc.voices.push(Voice::default());
    assert_eq!(problems(&doc)[1], (ProblemKind::NoLines, 1, 0, None));
}

#[test]
fn medley_tags_have_to_meet_a_note() {
    let notes = ": 0 2 0 a\n- 4\n: 6 2 0 b\n: 8 2 0 c\nE\n";
    let found = |start: i64, end: i64| {
        let tags = format!("#MEDLEYSTARTBEAT:{start}\n#MEDLEYENDBEAT:{end}\n");
        problems(&doc(&format!("{tags}{notes}")))
    };
    assert_eq!(found(0, 10), []);
    assert_eq!(found(5, 10), [(ProblemKind::MedleyStart, 0, 1, Some(0))]);
    assert_eq!(found(6, 99), [(ProblemKind::MedleyEnd, 0, 1, Some(1))]);
    // Not a pair, so the original ignores it.
    assert_eq!(found(9, 1), []);
    assert_eq!(found(5, 5), []);
    // A note of the second voice is good enough.
    let duet = "#MEDLEYSTARTBEAT:4\n#MEDLEYENDBEAT:7\nP1\n: 0 2 0 a\nP2\n: 4 3 0 b\nE\n";
    assert_eq!(problems(&doc(duet)), []);
}

#[test]
fn medley_tags_are_checked_only_if_they_are_written() {
    let notes = ": 0 2 0 a\n- 4 4\n: 6 2 0 b\nE\n";
    let tags = "#MEDLEYSTARTBEAT:3\n#MEDLEYENDBEAT:99\n";
    // The tag in the file does not matter, only the layout that is saved.
    for relative in ["", "#RELATIVE:yes\n"] {
        let doc = doc(&format!("{relative}{tags}{notes}"));
        let kinds: Vec<_> = problems(&doc).iter().map(|problem| problem.0).collect();
        assert_eq!(kinds, [ProblemKind::MedleyStart, ProblemKind::MedleyEnd]);
        assert_eq!(doc.check(Layout::Relative), []);
    }
    // A duet keeps absolute beats and its tags in both layouts.
    let duet = doc(&format!("{tags}P1\n: 0 2 0 a\nP2\n: 4 3 0 b\nE\n"));
    assert_eq!(duet.check(Layout::Relative).len(), 2);
}

#[test]
fn equality_is_about_content_and_not_about_origin() {
    let parsed = doc(":  0 2 0 a\nE\n");
    assert_eq!(parsed.voices[0].lines[0].notes[0], note(0, "a"));
    let mut changed = parsed.clone();
    changed.voices[0] = Voice::new(vec![EditLine::new(0, vec![note(0, "a")])]);
    assert_eq!(changed, parsed);
    changed.voices[0].lines[0].notes[0].pitch = 1;
    assert_ne!(changed, parsed);
}
