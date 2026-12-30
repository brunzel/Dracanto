use rsing_format::parse_song;

#[test]
fn word_boundaries_accept_leading_trailing_and_mixed_spaces() {
    for notes in [
        ": 0 2 0 Mor\n: 2 2 0 gen \n: 4 2 0 ist \n: 6 2 0 schön",
        ": 0 2 0 Mor\n: 2 2 0 gen\n: 4 2 0  ist\n: 6 2 0  schön",
        ": 0 2 0 Mor\n: 2 2 0 gen \n: 4 2 0  ist\n: 6 2 0  schön",
    ] {
        for newline in ["\n", "\r\n", "\r"] {
            let chart = format!("#BPM:120\n{notes}\nE\n").replace('\n', newline);
            let song = parse_song(&chart);
            assert!(song.warnings.is_empty());
            let line = &song.lines[0];
            assert_eq!(line.lyric(), "Morgen ist schön", "{chart:?}");
            assert_eq!(
                line.notes
                    .iter()
                    .map(|n| n.space_before)
                    .collect::<Vec<_>>(),
                [false, false, true, true]
            );
            assert!(line.notes.iter().all(|n| n.text == n.text.trim()));
        }
    }
}

#[test]
fn word_boundary_survives_continuations_and_empty_text() {
    for notes in [
        ": 0 2 0 Sing \n: 2 2 2 ~\n: 4 2 0 ~\n: 6 2 0 mit",
        ": 0 2 0 Sing\n: 2 2 2 ~ \n: 4 2 0 ~\n: 6 2 0 mit",
        ": 0 2 0 Sing \n: 2 2 2\n: 4 2 0 ~\n: 6 2 0 mit",
        ": 0 2 0 Sing\n: 2 2 2  \n: 4 2 0 ~\n: 6 2 0 mit",
        ": 0 2 0 Sing\n: 2 2 2  ~\n: 4 2 0 ~\n: 6 2 0 mit",
    ] {
        let song = parse_song(&format!("#BPM:120\n{notes}\nE\n"));
        assert_eq!(song.lines[0].lyric(), "Sing mit", "{notes:?}");
        assert!(song.lines[0].notes[3].space_before);
    }
}

#[test]
fn trailing_boundaries_do_not_leak_across_phrases_or_players() {
    let song = parse_song(
        "#BPM:120\n: 0 2 0 End \n- 4\n: 4 2 0 New \nP1\n: 8 2 0 One \nP2\n: 12 2 0 Two\nE",
    );
    for line in song
        .lines
        .iter()
        .chain(&song.p1_lines)
        .chain(&song.p2_lines)
    {
        assert!(!line.notes[0].space_before);
        assert_eq!(line.lyric(), line.notes[0].text);
    }
}

#[test]
fn a_tilde_beside_text_is_a_held_vowel_and_not_a_character() {
    let song = parse_song(
        "#BPM:120\n: 0 2 0 Sho\n: 2 2 2 ~w \n: 4 2 0 me\n: 6 2 0 ~\n: 8 2 0 ~~\n: 10 2 0 ~,\nE\n",
    );
    let line = &song.lines[0];
    assert_eq!(line.lyric(), "Show me,");
    let held: Vec<bool> = line.notes.iter().map(|n| n.is_melisma()).collect();
    assert_eq!(held, [false, false, false, true, true, false]);
    assert!(line.notes[2].space_before);
    // What the file says is kept beside the visible text.
    let written: Vec<&str> = line.notes.iter().map(|n| n.with_tildes()).collect();
    assert_eq!(written, ["Sho", "~w", "me", "~", "~~", "~,"]);
}
