//! Dump parsed songs as JSON to stdout, to inspect what the parser makes of a
//! chart or to compare two versions of the parser:
//!
//! ```sh
//! cargo run -p rsing-format --example parse_dump -- song1.txt song2.txt > songs.json
//! ```
//!
//! Schema (compact, not the one of the golden fixtures):
//! `[{meta: {...}, lines, p1_lines, p2_lines, extra_voices, warnings}, ...]`

use serde::Serialize;

use rsing_format::{parse_song, read_song_file, Line, Song};

#[derive(Serialize)]
struct DumpNote<'a> {
    t: &'a str,
    s: f64,
    l: f64,
    p: i32,
    x: &'a str,
    sb: bool,
}

#[derive(Serialize)]
struct DumpLine<'a> {
    e: f64,
    lyric: String,
    notes: Vec<DumpNote<'a>>,
}

#[derive(Serialize)]
struct DumpMeta<'a> {
    title: &'a str,
    artist: &'a str,
    bpm: f64,
    gap_ms: i64,
    audio: Option<&'a String>,
    video: Option<&'a String>,
    video_gap: f64,
    cover: Option<&'a String>,
    background: Option<&'a String>,
    vocals: Option<&'a String>,
    instrumental: Option<&'a String>,
    genre: &'a [String],
    tags: &'a [String],
    edition: &'a [String],
    creator: &'a [String],
    language: &'a [String],
    year: Option<i64>,
    start_sec: Option<f64>,
    end_ms: Option<i64>,
    preview_start: Option<f64>,
    medley_start_beat: Option<i64>,
    medley_end_beat: Option<i64>,
    calc_medley: Option<bool>,
    p1: Option<&'a String>,
    p2: Option<&'a String>,
    providedby: Option<&'a String>,
    comment: Option<&'a String>,
    version: Option<&'a String>,
    relative: bool,
}

#[derive(Serialize)]
struct DumpSong<'a> {
    meta: DumpMeta<'a>,
    lines: Vec<DumpLine<'a>>,
    p1_lines: Vec<DumpLine<'a>>,
    p2_lines: Vec<DumpLine<'a>>,
    extra_voices: bool,
    warnings: &'a [String],
}

fn dump_line(l: &Line) -> DumpLine<'_> {
    DumpLine {
        e: l.end_beat,
        lyric: l.lyric(),
        notes: l
            .notes
            .iter()
            .map(|n| DumpNote {
                t: n.note_type.symbol(),
                s: n.start_beat,
                l: n.length,
                p: n.pitch,
                x: &n.text,
                sb: n.space_before,
            })
            .collect(),
    }
}

fn dump_song(song: &Song) -> DumpSong<'_> {
    let m = &song.metadata;
    DumpSong {
        meta: DumpMeta {
            title: &m.title,
            artist: &m.artist,
            bpm: m.bpm,
            gap_ms: m.gap_ms,
            audio: m.audio.as_ref(),
            video: m.video.as_ref(),
            video_gap: m.video_gap,
            cover: m.cover.as_ref(),
            background: m.background.as_ref(),
            vocals: m.vocals.as_ref(),
            instrumental: m.instrumental.as_ref(),
            genre: &m.genre,
            tags: &m.tags,
            edition: &m.edition,
            creator: &m.creator,
            language: &m.language,
            year: m.year,
            start_sec: m.start_sec,
            end_ms: m.end_ms,
            preview_start: m.preview_start,
            medley_start_beat: m.medley_start_beat,
            medley_end_beat: m.medley_end_beat,
            calc_medley: m.calc_medley,
            p1: m.p1.as_ref(),
            p2: m.p2.as_ref(),
            providedby: m.providedby.as_ref(),
            comment: m.comment.as_ref(),
            version: m.version.as_ref(),
            relative: m.relative,
        },
        lines: song.lines.iter().map(dump_line).collect(),
        p1_lines: song.p1_lines.iter().map(dump_line).collect(),
        p2_lines: song.p2_lines.iter().map(dump_line).collect(),
        extra_voices: song.extra_voices,
        warnings: &song.warnings,
    }
}

fn main() {
    let parsed: Vec<Song> = std::env::args()
        .skip(1)
        .map(|path| {
            let text = read_song_file(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            parse_song(&text)
        })
        .collect();
    let songs: Vec<DumpSong<'_>> = parsed.iter().map(dump_song).collect();
    println!("{}", serde_json::to_string(&songs).expect("serialize"));
}
