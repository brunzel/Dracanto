//! The two voices of a duet: markers, line ends and the view of one voice.

use rsing_format::{medley, parse_song, validate, ChartDoc, Line, Note, Part, Song};

fn chart(tags: &str, body: &str) -> Song {
    parse_song(&format!(
        "#TITLE:T\n#ARTIST:A\n#BPM:300\n#AUDIO:a.mp3\n{tags}{body}"
    ))
}

/// Start beats and texts of the notes and the end beat of every line.
fn read(lines: &[Line]) -> Vec<(String, f64)> {
    let note = |note: &Note| format!("{}{}", note.text, note.start_beat);
    lines
        .iter()
        .map(|line| {
            let notes: Vec<_> = line.notes.iter().map(note).collect();
            (notes.join(" "), line.end_beat)
        })
        .collect()
}

fn lines(expected: &[(&str, f64)]) -> Vec<(String, f64)> {
    let line = |(notes, end): &(&str, f64)| (notes.to_string(), *end);
    expected.iter().map(line).collect()
}

/// Either one voice or two, never a mixture.
fn assert_solo_or_duet(song: &Song) {
    let filled = [&song.lines, &song.p1_lines, &song.p2_lines].map(|lines| !lines.is_empty());
    assert!(
        matches!(filled, [_, false, false] | [false, true, true]),
        "{filled:?}"
    );
    assert_eq!(song.is_duet(), filled[1]);
}

#[test]
fn p3_belongs_to_both_parts() {
    for marker in ["P3", "P 3", "P\t3 "] {
        let song = chart(
            "",
            &format!(
                "P1\n: 0 2 0 a\n- 3\nP2\n: 4 2 0 b\n- 7\n\
                 {marker}\n* 8 2 5 c \n: 10 2 5 d\n- 13\nP1\n: 16 2 0 e\nE\n"
            ),
        );
        assert_solo_or_duet(&song);
        assert_eq!(
            read(&song.p1_lines),
            lines(&[("a0", 3.0), ("c8 d10", 13.0), ("e16", 18.0)])
        );
        assert_eq!(
            read(&song.p2_lines),
            lines(&[("b4", 7.0), ("c8 d10", 13.0)])
        );
        assert_eq!(song.p1_lines[1], song.p2_lines[1]);
        assert_eq!(song.p1_lines[1].lyric(), "c d");
        assert!(song.warnings.is_empty(), "{:?}", song.warnings);
        assert!(!song.extra_voices);
    }
    // Everything together is a duet too, because the chart says so.
    let song = chart("", "P3\n: 0 2 0 a\n- 3\n: 4 2 0 b\n");
    assert_solo_or_duet(&song);
    assert!(song.is_duet());
    assert_eq!(song.p1_lines, song.p2_lines);
    assert_eq!(read(&song.p1_lines), lines(&[("a0", 3.0), ("b4", 6.0)]));
}

#[test]
fn relative_p3_counts_from_the_place_of_each_part() {
    let song = chart(
        "#RELATIVE:yes\n",
        "P1\n: 0 2 0 a\n- 4 8\nP2\n: 1 2 0 b\n- 4 20\n\
         P3\n: 0 2 0 c\n- 3 10\n: 1 2 0 d\nP1\n: 5 2 0 e\nP2\n: 6 2 0 f\nE\n",
    );
    assert_eq!(
        read(&song.p1_lines),
        lines(&[("a0", 4.0), ("c8", 11.0), ("d19", 21.0), ("e23", 25.0)])
    );
    assert_eq!(
        read(&song.p2_lines),
        lines(&[("b1", 4.0), ("c20", 23.0), ("d31", 33.0), ("f36", 38.0)])
    );
    assert!(song.warnings.len() == 1, "{:?}", song.warnings); // #RELATIVE
}

#[test]
fn problems_in_a_common_section_are_reported_once() {
    let song = chart(
        "",
        "P3\n- 0\n: 0 2 x a\n: inf 2 0 b\nnonsense\n- 3\nP1\n: 4 2 0 c\nE\n",
    );
    assert_eq!(song.warnings.len(), 4, "{:?}", song.warnings);
    assert_eq!(read(&song.p2_lines), lines(&[("a0", 3.0)]));
}

#[test]
fn a_third_voice_is_left_out_and_reported_once() {
    for marker in ["P4", "P 4", "P9", "P12"] {
        let song = chart(
            "",
            &format!(
                "P1\n: 0 2 0 a\n- 3\n{marker}\n: 4 2 0 x\n- 7\nnonsense\n: 8 2 0 x\n\
                 P2\n: 12 2 0 b\n{marker}\n: 16 2 0 x\nP3\n: 20 2 0 x\nE\n"
            ),
        );
        assert!(song.extra_voices, "{marker}");
        assert_eq!(read(&song.p1_lines), lines(&[("a0", 3.0)]));
        assert_eq!(read(&song.p2_lines), lines(&[("b12", 14.0)]));
        assert_eq!(song.warnings.len(), 1, "{:?}", song.warnings);
        assert_eq!(validate(&song), ["more than two voices"]);
        assert!(song.voices().iter().all(|voice| voice.extra_voices));
    }
    // Beside one voice only, it does not make a solo song either.
    let song = chart("", ": 0 2 0 a\nP4\n: 4 2 0 x\nE\n");
    assert_eq!(read(&song.lines).len(), 1);
    assert!(song.extra_voices);
}

#[test]
fn the_name_of_a_third_singer_makes_p3_a_voice_of_its_own() {
    let body = "P1\n: 0 2 0 a\nP2\n: 4 2 0 b\nP3\n: 8 2 0 c\nE\n";
    for tag in ["#P3:Third\n", "#p3: Third\n", "#P4:Fourth\n"] {
        let song = chart(tag, body);
        assert!(song.extra_voices, "{tag}");
        assert_eq!(read(&song.p1_lines), lines(&[("a0", 2.0)]));
        assert_eq!(read(&song.p2_lines), lines(&[("b4", 6.0)]));
        assert_eq!(song.warnings.len(), 1, "{:?}", song.warnings);
    }
    // An empty tag names nobody.
    let song = chart("#P3:\n", body);
    assert!(!song.extra_voices);
    assert_eq!(song.p1_lines.len(), 2);
}

#[test]
fn damaged_markers_are_no_voices() {
    for marker in ["P", "P0", "P04", "P-4", "P+4", "P4x", "p1", " P1", "P1 2"] {
        let song = chart("", &format!(": 0 2 0 a\n{marker}\n: 4 2 0 b\n- 7\nE\n"));
        assert_eq!(read(&song.lines), lines(&[("a0 b4", 7.0)]), "{marker}");
        assert!(!song.extra_voices);
        assert_eq!(song.warnings.len(), 1, "{marker}");
    }
}

#[test]
fn a_part_may_come_in_several_blocks() {
    let song = chart(
        "",
        "P1\n: 0 2 0 a\n- 3\nP2\n: 4 2 0 b\nP1\n: 8 2 0 c\n: 10 2 0 d\nP2\n: 12 2 0 e\n- 15\nE\n",
    );
    assert_eq!(
        read(&song.p1_lines),
        lines(&[("a0", 3.0), ("c8 d10", 12.0)])
    );
    assert_eq!(read(&song.p2_lines), lines(&[("b4", 6.0), ("e12", 15.0)]));
    assert!(song.warnings.is_empty(), "{:?}", song.warnings);
}

#[test]
fn sections_in_any_order_give_phrases_in_time_order() {
    let in_time = chart(
        "",
        "P1\n: 0 2 0 a\n- 3\nP2\n: 4 2 0 b\n- 7\nP3\n: 8 2 0 c\n: 10 2 0 d\n- 13\n\
         P1\n: 20 2 0 e\n- 23\nE\n",
    );
    assert_eq!(
        read(&in_time.p1_lines),
        lines(&[("a0", 3.0), ("c8 d10", 13.0), ("e20", 23.0)])
    );
    // Grouped by singer with `P3` at the end, and with an early phrase of the
    // first part in a later section of it.
    for body in [
        "P1\n: 0 2 0 a\n- 3\n: 20 2 0 e\n- 23\nP2\n: 4 2 0 b\n- 7\n\
         P3\n: 8 2 0 c\n: 10 2 0 d\n- 13\nE\n",
        "P3\n: 8 2 0 c\n: 10 2 0 d\n- 13\nP1\n: 20 2 0 e\n- 23\nP2\n: 4 2 0 b\n- 7\n\
         P1\n: 0 2 0 a\n- 3\nE\n",
    ] {
        assert_eq!(chart("", body), in_time, "{body}");
    }

    // A single part in several sections too.
    let song = chart("", ": 8 2 0 b\nP1\n: 4 2 0 a\nE\n");
    assert_eq!(read(&song.lines), lines(&[("a4", 6.0), ("b8", 10.0)]));
}

#[test]
fn a_chart_without_sections_keeps_the_order_of_its_file() {
    // Stored scores depend on it.
    for end in ["E\n", "P1\nP2\nE\n"] {
        let song = chart("", &format!(": 8 2 0 b\n- 11\n: 0 2 0 a\n- 3\n{end}"));
        assert_eq!(read(&song.lines), lines(&[("b8", 11.0), ("a0", 3.0)]));
    }
}

#[test]
fn notes_before_the_first_marker_belong_to_the_first_part() {
    let song = chart("", ": 0 2 0 a\nP2\n: 4 2 0 b\nP1\n: 8 2 0 c\nE\n");
    assert_solo_or_duet(&song);
    assert_eq!(read(&song.p1_lines), lines(&[("a0", 2.0), ("c8", 10.0)]));
    assert_eq!(read(&song.p2_lines), lines(&[("b4", 6.0)]));

    // Relative beats go on as in a second block of the same part.
    let song = chart(
        "#RELATIVE:yes\n",
        ": 0 2 0 a\n- 4 8\nP1\n: 1 2 0 b\nP2\n: 2 2 0 c\nE\n",
    );
    assert_eq!(read(&song.p1_lines), lines(&[("a0", 4.0), ("b9", 11.0)]));
    assert_eq!(read(&song.p2_lines), lines(&[("c2", 4.0)]));
}

#[test]
fn a_chart_with_notes_in_one_part_only_is_a_solo_song() {
    let notes = ": 0 2 0 a\n- 3\n: 4 2 0 b\n";
    let expected = lines(&[("a0", 3.0), ("b4", 6.0)]);
    for body in [
        format!("P1\n{notes}E\n"),
        format!("P2\n{notes}E\n"),
        format!("P1\nP2\n{notes}"),
        format!("P1\n{notes}P2\nE\n"),
        ": 0 2 0 a\n- 3\nP1\n: 4 2 0 b\nP2\n".into(),
    ] {
        let song = chart("", &body);
        assert_solo_or_duet(&song);
        assert!(!song.is_duet(), "{body}");
        assert_eq!(read(&song.lines), expected, "{body}");
        assert!(song.warnings.is_empty(), "{:?}", song.warnings);
        assert!(validate(&song).is_empty());
    }
}

#[test]
fn a_line_without_a_break_ends_with_its_last_note() {
    // At a marker and at the end of a file without `E`.
    let open = "P1\n: 0 2 0 a\n: 6 3 0 b\nP2\n: 4 2 0 c\n: 12 4 0 d\n";
    for body in [open.to_string(), format!("{open}E\n")] {
        let song = chart("", &body);
        assert_eq!(read(&song.p1_lines), lines(&[("a0 b6", 9.0)]));
        assert_eq!(read(&song.p2_lines), lines(&[("c4 d12", 16.0)]));
        assert!(song.warnings.is_empty(), "{:?}", song.warnings);
    }
}

#[test]
fn only_a_break_without_a_line_is_reported() {
    let song = chart(
        "",
        "P1\n: 0 2 0 a\n- 3\nP2\n: 4 2 0 b\n- 7\n- 8\nP1\n- 9\nE\n",
    );
    assert_eq!(
        song.warnings,
        [
            "phrase-end marker with no open line (beat 8.0)",
            "phrase-end marker with no open line (beat 9.0)"
        ]
    );
}

#[test]
fn p1_and_p2_win_over_the_older_tags_in_any_order() {
    for tags in [
        "#P1:Kim\n#DUETSINGERP1:Old\n#DUETSINGERP2:Lee\n",
        "#DUETSINGERP1:Old\n#DUETSINGERP2:Lee\n#P1:Kim\n",
        "#DuetSingerP1:Old\n#DuetSingerP2:Lee\n#P2:\n#P1:Kim\n",
    ] {
        let meta = chart(tags, "").metadata;
        assert_eq!(meta.p1.as_deref(), Some("Kim"), "{tags}");
        assert_eq!(meta.p2.as_deref(), Some("Lee"), "{tags}");
    }
    let meta = chart("#P1:\n#DUETSINGERP2:\n", "").metadata;
    assert_eq!((meta.p1, meta.p2), (None, None));
}

#[test]
fn the_editor_names_the_same_singers_as_the_game() {
    let names = ["#P1", "#p1", "#DuetSingerP1", "#P2", "#DUETSINGERP2"];
    let tags: Vec<String> = names
        .iter()
        .flat_map(|name| ["Kim", " Lee ", "", "  "].map(|value| format!("{name}:{value}\n")))
        .collect();
    let mut named = 0;
    for first in &tags {
        for (second, third) in tags.iter().zip(tags.iter().skip(7)) {
            let text = format!("#BPM:300\n{first}{second}{third}P1\n: 0 1 0 a\nP2\n: 0 1 0 b\nE\n");
            let doc = ChartDoc::parse(text.as_bytes()).unwrap();
            let meta = parse_song(&text).metadata;
            let singers = Part::ALL.map(|part| doc.singer(part));
            assert_eq!(singers, [meta.p1.as_deref(), meta.p2.as_deref()], "{text}");
            named += singers.iter().flatten().count();
        }
    }
    assert!(named > 100, "{named}");
}

#[test]
fn a_voice_is_a_solo_song_with_the_same_metadata() {
    let duet = chart(
        "#P1:Kim\n#GAP:1200\n#UNKNOWN:x\n",
        "P1\n: 0 2 0 a\n- 3\n: 4 2 0 b\nP2\n: 4 2 0 c\nE\n",
    );
    let [one, two] = Part::ALL.map(|part| duet.voice(part));
    for voice in [&one, &two] {
        assert!(!voice.is_duet());
        assert_solo_or_duet(voice);
        assert_eq!(voice.metadata, duet.metadata);
        assert_eq!(voice.warnings, duet.warnings);
        assert!(validate(voice).is_empty());
        // The voice of a voice is the same again.
        assert_eq!(voice.voice(Part::Two), *voice);
    }
    assert_eq!(one.lines, duet.p1_lines);
    assert_eq!(two.lines, duet.p2_lines);
    assert_eq!(duet.voices(), [one, two]);
}

#[test]
fn a_solo_song_has_one_voice_which_is_itself() {
    let long: String = (0..40)
        .map(|i| format!(": {} 30 0 la\n- {}\n", i * 40, i * 40 + 35))
        .collect();
    // The second one has notes in one part only.
    for body in [long.clone(), format!("P2\n{long}")] {
        let solo = chart("#P1:Kim\n", &body);
        assert_eq!(solo.voices(), std::slice::from_ref(&solo));
        for part in Part::ALL {
            assert_eq!(solo.voice(part), solo);
        }
        assert!(medley::select(&solo).is_some());
    }
}

#[test]
fn parts_have_an_index_and_a_partner() {
    assert_eq!(Part::ALL.map(Part::index), [0, 1]);
    assert_eq!(Part::ALL.map(Part::other), [Part::Two, Part::One]);
    assert!(Part::One < Part::Two);
}
