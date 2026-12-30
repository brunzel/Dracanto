//! Golden tests: parser, model, timing and validator have to reproduce the
//! values in `fixtures/golden` exactly, including the texts of the warnings.
//! The values come from a separate reference implementation; only the warning
//! about a player marker behind a closed phrase was wrong there and is gone.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::Deserialize;

use rsing_format::{
    beat_to_ms, ms_per_beat, ms_to_beat, parse_song, read_song_file, validate, Line, Note,
    NoteType, SongMetadata, NO_PITCH,
};

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../fixtures")
}

// ------------------------------------------------------------- golden types

#[derive(Deserialize)]
struct FormatGolden {
    note_type_symbols: HashMap<String, String>,
    no_pitch: i32,
    songs: Vec<GoldenSong>,
}

#[derive(Deserialize)]
struct GoldenSong {
    file: String,
    metadata: GoldenMeta,
    lines: Vec<GoldenLine>,
    p1_lines: Vec<GoldenLine>,
    p2_lines: Vec<GoldenLine>,
    warnings: Vec<String>,
    validator: Vec<String>,
}

#[derive(Deserialize)]
struct GoldenMeta {
    title: String,
    artist: String,
    bpm: f64,
    gap_ms: i64,
    audio: Option<String>,
    video: Option<String>,
    video_gap: f64,
    cover: Option<String>,
    background: Option<String>,
    vocals: Option<String>,
    instrumental: Option<String>,
    genre: Vec<String>,
    tags: Vec<String>,
    edition: Vec<String>,
    creator: Vec<String>,
    language: Vec<String>,
    year: Option<i64>,
    start_sec: Option<f64>,
    end_ms: Option<i64>,
    preview_start: Option<f64>,
    medley_start_beat: Option<i64>,
    medley_end_beat: Option<i64>,
    calc_medley: Option<bool>,
    p1: Option<String>,
    p2: Option<String>,
    providedby: Option<String>,
    comment: Option<String>,
    version: Option<String>,
    relative: bool,
}

#[derive(Deserialize)]
struct GoldenLine {
    end_beat: f64,
    start_beat: f64,
    lyric: String,
    notes: Vec<GoldenNote>,
}

#[derive(Deserialize)]
struct GoldenNote {
    #[serde(rename = "type")]
    kind: String,
    start: f64,
    length: f64,
    pitch: i32,
    text: String,
    space_before: bool,
}

#[derive(Deserialize)]
struct TimingGolden {
    ms_per_minute: f64,
    bpm_multiplier: f64,
    cases: Vec<TimingCase>,
}

#[derive(Deserialize, Debug)]
struct TimingCase {
    bpm: f64,
    beat: f64,
    gap_ms: f64,
    ms_per_beat: f64,
    beat_to_ms: f64,
    ms_to_beat: f64,
}

// ------------------------------------------------------------ conversions

impl From<&GoldenMeta> for SongMetadata {
    fn from(g: &GoldenMeta) -> Self {
        SongMetadata {
            title: g.title.clone(),
            artist: g.artist.clone(),
            bpm: g.bpm,
            gap_ms: g.gap_ms,
            audio: g.audio.clone(),
            video: g.video.clone(),
            video_gap: g.video_gap,
            cover: g.cover.clone(),
            background: g.background.clone(),
            vocals: g.vocals.clone(),
            instrumental: g.instrumental.clone(),
            genre: g.genre.clone(),
            tags: g.tags.clone(),
            edition: g.edition.clone(),
            creator: g.creator.clone(),
            language: g.language.clone(),
            year: g.year,
            start_sec: g.start_sec,
            end_ms: g.end_ms,
            preview_start: g.preview_start,
            medley_start_beat: g.medley_start_beat,
            medley_end_beat: g.medley_end_beat,
            calc_medley: g.calc_medley,
            p1: g.p1.clone(),
            p2: g.p2.clone(),
            providedby: g.providedby.clone(),
            comment: g.comment.clone(),
            version: g.version.clone(),
            relative: g.relative,
            recorded_as: None,
        }
    }
}

fn golden_note(g: &GoldenNote) -> Note {
    let symbol = g.kind.chars().next().expect("non-empty symbol");
    Note {
        note_type: NoteType::from_symbol(symbol).expect("known symbol"),
        start_beat: g.start,
        length: g.length,
        pitch: g.pitch,
        text: g.text.clone(),
        written: None,
        space_before: g.space_before,
    }
}

// ------------------------------------------------------------------ tests

#[test]
fn note_type_symbols_match_golden() {
    let golden: FormatGolden = serde_json::from_str(
        &std::fs::read_to_string(fixtures_dir().join("golden/format_golden.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(golden.no_pitch, NO_PITCH);
    for (name, symbol) in &golden.note_type_symbols {
        let t = match name.as_str() {
            "NORMAL" => NoteType::Normal,
            "GOLDEN" => NoteType::Golden,
            "FREESTYLE" => NoteType::Freestyle,
            "RAP" => NoteType::Rap,
            "RAP_GOLDEN" => NoteType::RapGolden,
            other => panic!("unknown golden note type {other}"),
        };
        assert_eq!(t.symbol(), symbol, "symbol mismatch for {name}");
        assert_eq!(
            NoteType::from_symbol(symbol.chars().next().unwrap()),
            Some(t)
        );
    }
}

#[test]
fn parse_matches_golden() {
    let golden: FormatGolden = serde_json::from_str(
        &std::fs::read_to_string(fixtures_dir().join("golden/format_golden.json")).unwrap(),
    )
    .unwrap();

    for gs in &golden.songs {
        let text = read_song_file(fixtures_dir().join("songs").join(&gs.file)).unwrap();
        let song = parse_song(&text);

        assert_eq!(
            song.metadata,
            SongMetadata::from(&gs.metadata),
            "{}",
            gs.file
        );
        assert_eq!(
            song.is_duet(),
            !gs.p1_lines.is_empty() || !gs.p2_lines.is_empty()
        );

        let check_lines = |actual: &[Line], expected: &[GoldenLine], label: String| {
            assert_eq!(actual.len(), expected.len(), "{label}: line count");
            for (l, g) in actual.iter().zip(expected.iter()) {
                assert_eq!(l.end_beat, g.end_beat, "{label}: end_beat");
                assert_eq!(l.start_beat(), g.start_beat, "{label}: start_beat");
                assert_eq!(l.lyric(), g.lyric, "{label}: lyric");
                // The reference knows only the visible text.
                let mut notes = l.notes.clone();
                notes.iter_mut().for_each(|note| note.written = None);
                assert_eq!(
                    notes,
                    g.notes.iter().map(golden_note).collect::<Vec<_>>(),
                    "{label}: notes"
                );
            }
        };
        check_lines(&song.lines, &gs.lines, format!("{} lines", gs.file));
        check_lines(
            &song.p1_lines,
            &gs.p1_lines,
            format!("{} p1_lines", gs.file),
        );
        check_lines(
            &song.p2_lines,
            &gs.p2_lines,
            format!("{} p2_lines", gs.file),
        );

        assert_eq!(song.warnings, gs.warnings, "{}: warnings", gs.file);
        assert_eq!(validate(&song), gs.validator, "{}: validator", gs.file);
    }
}

#[test]
fn timing_matches_golden() {
    let golden: TimingGolden = serde_json::from_str(
        &std::fs::read_to_string(fixtures_dir().join("golden/timing_golden.json")).unwrap(),
    )
    .unwrap();

    assert_eq!(golden.ms_per_minute, 60_000.0);
    assert_eq!(golden.bpm_multiplier, 4.0);

    for case in &golden.cases {
        assert_eq!(
            ms_per_beat(case.bpm),
            case.ms_per_beat,
            "ms_per_beat {:?}",
            case
        );
        assert_eq!(
            beat_to_ms(case.beat, case.bpm, case.gap_ms),
            case.beat_to_ms,
            "beat_to_ms {:?}",
            case
        );
        assert_eq!(
            ms_to_beat(case.beat_to_ms, case.bpm, case.gap_ms),
            case.ms_to_beat,
            "ms_to_beat(roundtrip) {:?}",
            case
        );
    }
}

#[test]
fn decode_utf8_bom_and_cp1252() {
    // BOM + UTF-8 payload
    let bom_utf8: &[u8] = &[0xEF, 0xBB, 0xBF, b'#', b'A'];
    assert_eq!(rsing_format::decode_song_bytes(bom_utf8), "#A");
    // Invalid UTF-8 -> CP1252 (0xE9 = é)
    assert_eq!(rsing_format::decode_song_bytes(&[0xE9]), "é");
    // Undefined CP1252 byte 0x81 maps to the C1 control.
    assert_eq!(rsing_format::decode_song_bytes(&[0x81]), "\u{81}");
    // A UTF-8 BOM is stripped before falling back for a legacy CP1252 body.
    assert_eq!(
        rsing_format::decode_song_bytes(&[0xEF, 0xBB, 0xBF, 0xE9]),
        "é"
    );
}

#[test]
fn parser_accepts_cr_only_uppercase_booleans_and_physical_eof() {
    let text =
        "#TITLE:T\r#ARTIST:A\r#AUDIO:a.mp3\r#BPM:300\r#RELATIVE:YES\r#CALCMEDLEY:TRUE\r: 0 2 5 hi";
    let song = parse_song(text);
    assert!(song.metadata.relative);
    assert_eq!(song.metadata.calc_medley, Some(true));
    assert_eq!(song.lines.len(), 1);
    assert_eq!(song.lines[0].notes.len(), 1);
    assert_eq!(song.lines[0].end_beat, 0.0);
}

#[test]
fn malformed_numbers_degrade_without_panicking() {
    let text =
        "#TITLE:T\n#ARTIST:A\n#AUDIO:a.mp3\n#BPM:nope\n#GAP:infinity\n: bad 2 pitch lyric\nE\n";
    let song = parse_song(text);
    assert_eq!(song.metadata.bpm, 0.0);
    assert_eq!(song.metadata.gap_ms, 0);
    assert_eq!(song.lines[0].notes[0].start_beat, 0.0);
    assert_eq!(song.lines[0].notes[0].pitch, 0);
    assert!(validate(&song).contains(&"missing or invalid #BPM".to_string()));
}

#[test]
fn a_declared_cp1250_chart_keeps_its_central_european_letters() {
    // "Příběh" and "Dvořák" in CP1250; read as CP1252 they turn into "Pøíbìh".
    let body = b"#TITLE:P\xF8\xEDb\xECh\r\n#ARTIST:Dvo\xF8\xE1k\r\n";
    for tag in ["#ENCODING:CP1250", "#encoding: windows-1250 "] {
        let mut data = format!("{tag}\r\n").into_bytes();
        data.extend_from_slice(body);
        let song = rsing_format::parse_song_bytes(&data);
        assert_eq!(song.metadata.title, "Příběh");
        assert_eq!(song.metadata.artist, "Dvořák");
        // Stored scores belong to the names of the CP1252 fallback.
        let before = ("Pøíbìh".to_string(), "Dvoøák".to_string());
        assert_eq!(song.metadata.recorded_as, Some(before));
    }
    let plain = rsing_format::parse_song_bytes(b"#ENCODING:CP1250\n#TITLE:Plain\n");
    assert_eq!(plain.metadata.recorded_as, None);
    // Any other declaration, or none, keeps the CP1252 fallback.
    for tag in ["#ENCODING:CP1252\r\n", "#ENCODING:LOCALE\r\n", ""] {
        let mut data = tag.as_bytes().to_vec();
        data.extend_from_slice(body);
        assert_eq!(
            parse_song(&rsing_format::decode_song_bytes(&data))
                .metadata
                .title,
            "Pøíbìh"
        );
    }
    // Valid UTF-8 wins over a tag that was forgotten during a conversion.
    assert_eq!(
        parse_song(&rsing_format::decode_song_bytes(
            "#ENCODING:CP1250\n#TITLE:Příběh\n".as_bytes()
        ))
        .metadata
        .title,
        "Příběh"
    );
}
