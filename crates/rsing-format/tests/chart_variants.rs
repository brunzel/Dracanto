//! Spellings and timing of older charts, as UltraStar Deluxe reads them.

use rsing_format::parser::parse_song;

fn chart(tags: &str, body: &str) -> rsing_format::Song {
    parse_song(&format!(
        "#TITLE:T\n#ARTIST:A\n#BPM:300\n#AUDIO:a.mp3\n{tags}{body}E\n"
    ))
}

fn starts(lines: &[rsing_format::Line]) -> Vec<Vec<f64>> {
    lines
        .iter()
        .map(|line| line.notes.iter().map(|note| note.start_beat).collect())
        .collect()
}

#[test]
fn relative_beats_count_from_the_start_of_the_line() {
    let song = chart(
        "#RELATIVE:yes\n",
        ": 0 2 0 a\n: 6 2 0 b\n- 9 12\n: 0 2 0 c\n: 3 2 0 d\n- 6\n: 1 2 0 e\n",
    );
    assert_eq!(
        starts(&song.lines),
        [vec![0.0, 6.0], vec![12.0, 15.0], vec![19.0]]
    );
    assert_eq!(song.lines[0].end_beat, 9.0);
    assert_eq!(song.lines[1].end_beat, 18.0);
}

#[test]
fn relative_duet_tracks_count_on_their_own() {
    let song = chart(
        "#RELATIVE:yes\n",
        "P1\n: 0 2 0 a\n- 4 8\n: 0 2 0 b\nP2\n: 1 2 0 c\n- 4 6\n: 0 2 0 d\n",
    );
    assert_eq!(starts(&song.p1_lines), [[0.0], [8.0]]);
    assert_eq!(starts(&song.p2_lines), [[1.0], [6.0]]);
}

#[test]
fn absolute_phrase_ends_may_name_the_next_line_or_omit_the_space() {
    let song = chart("", ": 0 2 0 a\n- 4 8\n: 8 2 0 b\n-12\n: 16 2 0 c\n");
    assert_eq!(starts(&song.lines), [[0.0], [8.0], [16.0]]);
    assert_eq!(song.lines[0].end_beat, 4.0);
    assert_eq!(song.lines[1].end_beat, 12.0);
    assert!(song.warnings.is_empty(), "{:?}", song.warnings);
}

#[test]
fn garbage_after_a_dash_is_not_a_phrase_end() {
    for line in ["-", "- x", "- 4 x", "- 4 8 12"] {
        let song = chart("", &format!(": 0 2 0 a\n{line}\n: 8 2 0 b\n"));
        assert_eq!(song.lines.len(), 1, "{line}");
        assert_eq!(song.warnings.len(), 1, "{line}");
    }
}

#[test]
fn duet_markers_may_contain_a_space() {
    let song = chart("", "P 1\n: 0 2 0 a\nP 2\n: 4 2 0 b\n");
    assert!(song.is_duet());
    assert_eq!(starts(&song.p1_lines), [[0.0]]);
    assert_eq!(starts(&song.p2_lines), [[4.0]]);
}
