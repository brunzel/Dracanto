//! Scores, favorites and the last song are stored under the fingerprint of a
//! chart. The values here were taken from Dracanto 1.0, so no change to the
//! parser can take the scores away from a song without notice.

use rsing_format::{parse_song, read_song, Part, Song};
use rsing_library::stats::fingerprint;

fn chart(body: &str) -> Song {
    parse_song(&format!(
        "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#GAP:1000\n#AUDIO:a.mp3\n{body}"
    ))
}

#[test]
fn solo_charts_keep_the_fingerprints_of_their_scores() {
    let songs = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/songs");
    for (file, stored) in [
        (
            "01_basic.txt",
            "v1:ac7909a8f22302424fb9ef110dcd888b3015431c3d3588683403e1c530896a02",
        ),
        (
            "03_relative.txt",
            "v1:3c3e27dc6751f901442870dea0f24295811a737e8526965c1208d448e91cf8c7",
        ),
        (
            "04_minimal.txt",
            "v1:65d7ca8824cdcf429b04712428a107c6b4671d2679893d2c42f204d1dd3e26e3",
        ),
        (
            "05_cp1252.txt",
            "v1:e454ab83189f5f50681586c99c11e695199efe523a9a28ea6b81002c36f39bf1",
        ),
    ] {
        let song = read_song(format!("{songs}/{file}")).unwrap();
        assert_eq!(fingerprint(&song).unwrap(), stored, "{file}");
    }

    // Two phrases of which the last has neither a break nor an `E` behind it.
    let open = "v1:c8c471723942e4c163353f1017fc15775896f40afc1069db9ecaeac2fa7567aa";
    let one_line = "v1:a5eb22180158d1dd8eecdd8bf6aaf844ce9fd49cf01599b82b147f26a6a6662d";
    for (body, stored) in [
        (
            ": 0 4 0 a\n* 4 4 2 b\n- 10\nF 12 4 0 c\nR 16 2 0 d\nG 18 2 0 e\nE\n",
            "v1:1b8826f206c476850101c30b5e99dadfc0fa11da0ff5aa37f93ae914510af0c9",
        ),
        (
            "#RELATIVE:yes\n: 0 4 0 a\n- 6 8\n: 0 4 2 b\n- 5\n: 1 4 4 c\nE\n",
            "v1:da1cc5d780b074944ca6b8b1491016745bf0e41264a0385bdea12c6219e4d58f",
        ),
        (
            ": 0 4 0 a\nP0\nX 1 2 3\n: 4 4 x b\n- 9\n- 10\n: 12 4 0 c\nE\n: 16 4 0 d\n",
            "v1:e4599057558535daa7a25a19f34ba74d4196d4057c30db60f8697be66460a26f",
        ),
        // Phrases stay in the order of the file.
        (
            ": 8 4 2 b\n- 14\n: 0 4 0 a\n- 6\nE\n",
            "v1:1e99d05fdb6e42af29147ff922aa50eb407423cfe09aee0d651f155ad8cade0d",
        ),
        (": 0 4 0 a\n- 6\n: 8 4 2 b\n", open),
        // Markers without notes behind them do not make a duet.
        (": 0 4 0 a\n- 6\n: 8 4 2 b\nP2\n", open),
        (": 0 4 0 a\n- 6\n: 8 4 2 b\nP1\nP2\nE\n", open),
        (": 0 4 0 a\n- 6\nP1\nE\n", one_line),
        ("#P1:One\n#P2:Two\n: 0 4 0 a\n- 6\nE\n", one_line),
    ] {
        let song = chart(body);
        assert!(!song.is_duet(), "{body}");
        assert_eq!(fingerprint(&song).unwrap(), stored, "{body}");
        // One voice of a solo song is the song itself.
        assert_eq!(fingerprint(&song.voice(Part::Two)).unwrap(), stored);
    }
}

#[test]
fn a_duet_is_recorded_as_a_whole_and_never_as_one_voice() {
    let duet = chart("P1\n: 0 4 0 a\n- 6\nP2\n: 8 4 2 b\n- 14\nE\n");
    let key = fingerprint(&duet).unwrap();
    for part in Part::ALL {
        assert_ne!(fingerprint(&duet.voice(part)).unwrap(), key, "{part:?}");
    }
    // Both voices take part in it.
    for (old, new) in [(": 0 4 0", ": 0 4 1"), (": 8 4 2", ": 8 4 3")] {
        let body = "P1\n: 0 4 0 a\n- 6\nP2\n: 8 4 2 b\n- 14\nE\n".replace(old, new);
        assert_ne!(fingerprint(&chart(&body)).unwrap(), key, "{new}");
    }
    // A last phrase without a break has a real end, so a break that says the
    // same changes nothing.
    let open = fingerprint(&chart("P1\n: 0 4 0 a\nP2\n: 8 4 2 b\n")).unwrap();
    let closed = "P1\n: 0 4 0 a\n- 4\nP2\n: 8 4 2 b\n- 12\nE\n";
    assert_eq!(fingerprint(&chart(closed)).unwrap(), open);
}
