//! Parser for UltraStar .txt song files (v1.1.0).
//!
//! Public interface:
//! - [`parse_song`]
//! - [`read_song`]
//! - [`read_song_file`]
//! - [`decode_song_bytes`]
//!
//! Deprecated/unknown tags are warn-and-skip, never fatal. `#RELATIVE` and
//! `#MP3` are honored (deprecated but still in the wild). Synthetic fixtures
//! cover legacy parsing and preservation of authored lyric boundaries.

use std::path::Path;

use crate::cp1252::{decode_cp1250, decode_cp1252, py_repr, py_trunc};
use crate::model::{Line, Note, NoteType, Song};

const DEPRECATED_TAGS: [&str; 10] = [
    "RESOLUTION",
    "NOTESGAP",
    "ENCODING",
    "AUTHOR",
    "PREVIEW",
    "ALBUM",
    "SOURCE",
    "YOUTUBE",
    "LENGTH",
    "FIXER",
];

/// Decode raw bytes: UTF-8 (with/without BOM) first, CP1252 fallback.
///
/// Many real UltraStar files are CP1252 despite the UTF-8 spec. Charts from
/// Central Europe name CP1250 in the old `#ENCODING` tag; every other value
/// keeps the fallback, because the tag is often wrong for valid UTF-8.
pub fn decode_song_bytes(data: &[u8]) -> String {
    let without_bom = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
    match std::str::from_utf8(without_bom) {
        Ok(s) => s.to_string(),
        Err(_) if names_cp1250(without_bom) => decode_cp1250(without_bom),
        Err(_) => decode_cp1252(without_bom),
    }
}

/// Whether the header declares CP1250. The tag itself is always ASCII, so it
/// can be read before the encoding is known.
pub(crate) fn names_cp1250(data: &[u8]) -> bool {
    data.split(|b| matches!(b, b'\n' | b'\r'))
        .map(<[u8]>::trim_ascii)
        .filter_map(|line| line.strip_prefix(b"#"))
        .filter_map(|tag| {
            let colon = tag.iter().position(|&b| b == b':')?;
            Some((tag[..colon].trim_ascii(), tag[colon + 1..].trim_ascii()))
        })
        .find(|(name, _)| name.eq_ignore_ascii_case(b"ENCODING"))
        .is_some_and(|(_, value)| {
            [&b"CP1250"[..], b"WINDOWS-1250", b"1250"]
                .iter()
                .any(|known| value.eq_ignore_ascii_case(known))
        })
}

/// Read and decode a song file from disk.
pub fn read_song_file(path: impl AsRef<Path>) -> std::io::Result<String> {
    let data = std::fs::read(path)?;
    Ok(decode_song_bytes(&data))
}

/// Read, decode and parse a song file from disk.
pub fn read_song(path: impl AsRef<Path>) -> std::io::Result<Song> {
    Ok(parse_song_bytes(&std::fs::read(path)?))
}

/// Decode and parse a song file. The names of a CP1250 chart are also kept as
/// the CP1252 fallback reads them, because its scores are stored under them.
pub fn parse_song_bytes(data: &[u8]) -> Song {
    let mut song = parse_song(&decode_song_bytes(data));
    if names_cp1250(data) && std::str::from_utf8(data).is_err() {
        let before = parse_song(&decode_cp1252(data)).metadata;
        let names = (before.title, before.artist);
        let now = (&song.metadata.title, &song.metadata.artist);
        if (&names.0, &names.1) != now {
            song.metadata.recorded_as = Some(names);
        }
    }
    song
}

/// Parse UltraStar txt content into a [`Song`].
///
/// Never fails on deprecated/unknown tags or malformed note lines (those
/// produce warnings and are skipped).
pub fn parse_song(text: &str) -> Song {
    let mut song = Song::default();
    let mut section = Section::Common;
    let mut finished = false;
    // For RELATIVE mode: the beat that a track's current line counts from. Only
    // a phrase end moves it, as in UltraStar Deluxe.
    let mut offsets = [0.0f64; 3];
    let mut open_line: Option<Line> = None;
    // Normalize trailing lyric whitespace to the next visible syllable's
    // space_before flag, including across held or textless notes.
    let mut pending_word_boundary = false;

    // Accepts LF, CRLF and old files with CR only.
    for raw_line in text.split(['\n', '\r']) {
        // Control lines may be trimmed, but note text must retain whitespace.
        let line = raw_line.trim_end();
        if line.trim().is_empty() {
            continue;
        }
        if finished {
            continue;
        }

        // --- Tags ---
        if let Some(body) = line.strip_prefix('#') {
            match parse_tag_line(body) {
                None => {
                    song.warnings.push(format!(
                        "malformed tag line ignored: {}",
                        py_repr(&py_trunc(line))
                    ));
                }
                Some((name, value)) => {
                    apply_tag(&mut song, &name, &value);
                }
            }
            continue;
        }

        // --- End of file ---
        if line == "E" {
            finished = true;
            if let Some(mut l) = open_line.take() {
                if !l.notes.is_empty() {
                    l.end_beat = l.notes.last().expect("non-empty checked").end_beat();
                }
                push_line(&mut song, section, l);
            }
            continue;
        }

        // --- Player delimiter ---
        if let Some(player) = parse_player(line) {
            close_line(&mut song, section, &mut open_line, 0.0);
            section = player;
            continue;
        }

        // --- Phrase end ---
        if let Some((beat, next)) = parse_phrase_end(line) {
            let end = if song.metadata.relative {
                let offset = &mut offsets[section as usize];
                let end = *offset + beat;
                *offset += next.unwrap_or(beat);
                end
            } else {
                beat
            };
            close_line(&mut song, section, &mut open_line, end);
            continue;
        }

        // --- Note line ---
        match parse_note_line(raw_line) {
            None => {
                song.warnings.push(format!(
                    "unrecognized line ignored: {}",
                    py_repr(&py_trunc(line))
                ));
            }
            Some(parts) => {
                let mut warnings = Vec::new();
                let (pitch, pitch_ok) = parse_pitch(&parts.pitch);
                if !pitch_ok {
                    warnings.push(format!(
                        "non-integer pitch {} coerced to 0: {}",
                        py_repr(&parts.pitch),
                        py_repr(&py_trunc(line))
                    ));
                }
                // Garbage degrades to 0.0: one bad number must not cost the song.
                let start = py_parse_f64(&parts.start).unwrap_or(0.0);
                let length = py_parse_f64(&parts.length).unwrap_or(0.0);
                if !valid_beat(start) || !valid_beat(length) {
                    song.warnings.push(format!(
                        "note with out-of-range beats ignored: {}",
                        py_repr(&py_trunc(line))
                    ));
                    continue;
                }
                let start = if song.metadata.relative {
                    offsets[section as usize] + start
                } else {
                    start
                };

                if open_line.is_none() {
                    pending_word_boundary = false;
                }
                let text = visible_text(parts.text);
                let has_lyric = !text.is_empty() && text != "~";
                let starts_word = pending_word_boundary || parts.leading >= 2;
                pending_word_boundary = parts.trailing || (!has_lyric && starts_word);
                let note = Note {
                    note_type: NoteType::from_symbol(parts.kind).expect("validated symbol"),
                    start_beat: start,
                    length,
                    pitch: if pitch_ok { pitch } else { 0 },
                    text,
                    space_before: has_lyric && starts_word,
                };
                match &mut open_line {
                    None => {
                        open_line = Some(Line {
                            notes: vec![note],
                            end_beat: 0.0,
                        });
                    }
                    Some(l) => l.notes.push(note),
                }
                song.warnings.extend(warnings);
            }
        }
    }

    // The file may end without `E` or a phrase marker. The open line is kept
    // then, with the default end beat (0.0).
    if let Some(line) = open_line.take() {
        push_line(&mut song, section, line);
    }

    song
}

// ---------------------------------------------------------------- internals

/// Many charts put the end of a held word on its continuation note, as in
/// `~n` or `~,`. The tilde only says that the vowel goes on.
fn visible_text(text: String) -> String {
    if !text.contains('~') {
        return text;
    }
    let rest = text.replace('~', "");
    let rest = rest.trim();
    if rest.is_empty() { "~" } else { rest }.to_string()
}

#[derive(Clone, Copy, PartialEq)]
enum Section {
    Common,
    P1,
    P2,
}

fn push_line(song: &mut Song, section: Section, line: Line) {
    match section {
        Section::Common => song.lines.push(line),
        Section::P1 => song.p1_lines.push(line),
        Section::P2 => song.p2_lines.push(line),
    }
}

fn close_line(song: &mut Song, section: Section, open_line: &mut Option<Line>, end_beat: f64) {
    match open_line.take() {
        Some(mut l) => {
            l.end_beat = end_beat;
            push_line(song, section, l);
        }
        None => song.warnings.push(format!(
            "phrase-end marker with no open line (beat {end_beat:?})"
        )),
    }
}

/// Split `#NAME: value` (without the leading `#`) into (uppercased name,
/// trimmed value); `None` when there is no colon.
pub(crate) fn parse_tag_line(body: &str) -> Option<(String, String)> {
    let (name, value) = body.split_once(':')?;
    Some((name.trim().to_uppercase(), value.trim().to_string()))
}

fn list_values(value: &str) -> Vec<String> {
    value
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .collect()
}

/// A decimal number. Some files use a comma as the decimal separator.
pub(crate) fn py_parse_f64(value: &str) -> Option<f64> {
    value.replace(',', ".").trim().parse::<f64>().ok()
}

/// Like [`py_parse_f64`] for tags: infinities and NaN count as unparsable.
fn finite_f64(value: &str) -> Option<f64> {
    py_parse_f64(value).filter(|v| v.is_finite())
}

/// Beats far outside any song (30 days even at 1000 BPM) are damaged data.
/// The limit also keeps relative positions and beat arithmetic exact.
pub(crate) fn valid_beat(beat: f64) -> bool {
    beat.abs() <= 1e9 // false for NaN
}

/// A number truncated toward zero; `None` for NaN and infinities.
fn py_parse_int(value: &str) -> Option<i64> {
    let f = py_parse_f64(value)?;
    if f.is_finite() {
        Some(f as i64)
    } else {
        None
    }
}

pub(crate) fn parse_pitch(raw: &str) -> (i32, bool) {
    // An optional sign and decimal digits, no fraction.
    let ok = {
        let digits = raw.strip_prefix(['+', '-']).unwrap_or(raw);
        !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit())
    };
    if ok {
        match raw.parse::<i32>() {
            Ok(v) => (v, true),
            Err(_) => (0, false), // out of i32 range -> coerce like a failure
        }
    } else {
        (0, false)
    }
}

fn apply_tag(song: &mut Song, name: &str, value: &str) {
    if DEPRECATED_TAGS.contains(&name) {
        song.warnings
            .push(format!("deprecated tag ignored: #{name}"));
        return;
    }

    let meta = &mut song.metadata;
    match name {
        "RELATIVE" => {
            meta.relative = matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "yes" | "true" | "1" | "on"
            );
            song.warnings
                .push("deprecated tag honored: #RELATIVE".to_string());
        }
        "DUETSINGERP1" => {
            meta.p1 = Some(value.to_string());
            song.warnings
                .push("deprecated tag honored: #DUETSINGERP1".to_string());
        }
        "DUETSINGERP2" => {
            meta.p2 = Some(value.to_string());
            song.warnings
                .push("deprecated tag honored: #DUETSINGERP2".to_string());
        }
        "MP3" => {
            song.warnings
                .push("deprecated tag honored: #MP3 (use #AUDIO)".to_string());
            meta.audio = Some(value.to_string());
        }
        "CALCMEDLEY" => {
            meta.calc_medley = Some(matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "on" | "yes" | "true" | "1"
            ));
        }
        "GENRE" => meta.genre.extend(list_values(value)),
        "TAGS" => meta.tags.extend(list_values(value)),
        "EDITION" => meta.edition.extend(list_values(value)),
        "CREATOR" => meta.creator.extend(list_values(value)),
        "LANGUAGE" => meta.language.extend(list_values(value)),
        "TITLE" => meta.title = value.to_string(),
        "ARTIST" => meta.artist = value.to_string(),
        "BPM" => meta.bpm = finite_f64(value).unwrap_or(0.0),
        "GAP" => meta.gap_ms = py_parse_int(value).unwrap_or(0),
        "AUDIO" => meta.audio = Some(value.to_string()),
        "VIDEO" => meta.video = Some(value.to_string()),
        "VIDEOGAP" => meta.video_gap = finite_f64(value).unwrap_or(0.0),
        "COVER" => meta.cover = Some(value.to_string()),
        "BACKGROUND" => meta.background = Some(value.to_string()),
        "VOCALS" => meta.vocals = Some(value.to_string()),
        "INSTRUMENTAL" => meta.instrumental = Some(value.to_string()),
        "YEAR" => meta.year = py_parse_int(value),
        "START" => meta.start_sec = finite_f64(value),
        "END" => meta.end_ms = py_parse_int(value),
        "PREVIEWSTART" => meta.preview_start = finite_f64(value),
        "MEDLEYSTARTBEAT" => meta.medley_start_beat = py_parse_int(value),
        "MEDLEYENDBEAT" => meta.medley_end_beat = py_parse_int(value),
        "P1" => meta.p1 = Some(value.to_string()),
        "P2" => meta.p2 = Some(value.to_string()),
        "PROVIDEDBY" => meta.providedby = Some(value.to_string()),
        "COMMENT" => meta.comment = Some(value.to_string()),
        "VERSION" => meta.version = Some(value.to_string()),
        _ => song.warnings.push(format!("unknown tag ignored: #{name}")),
    }
}

/// `P1`, `P2` or the older `P 1`, `P 2`.
fn parse_player(line: &str) -> Option<Section> {
    match line.strip_prefix('P')?.trim() {
        "1" => Some(Section::P1),
        "2" => Some(Section::P2),
        _ => None,
    }
}

/// `- beat`, or `- beat next` with the start of the next line, which only
/// relative charts need. The space after the dash may be missing.
pub(crate) fn parse_phrase_end(line: &str) -> Option<(f64, Option<f64>)> {
    let mut numbers = line.strip_prefix('-')?.split_whitespace();
    let beat = parse_beat(numbers.next()?)?;
    let next = numbers.next().map(parse_beat);
    if next == Some(None) || numbers.next().is_some() {
        return None;
    }
    Some((beat, next.flatten()))
}

/// `-?\d+(\.\d+)?` without a regex dependency.
fn parse_beat(rest: &str) -> Option<f64> {
    let digits = rest.strip_prefix('-').unwrap_or(rest);
    let (int_part, frac_part) = match digits.split_once('.') {
        Some((i, f)) => (i, Some(f)),
        None => (digits, None),
    };
    let valid = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !valid(int_part) {
        return None;
    }
    if let Some(f) = frac_part {
        if !valid(f) {
            return None;
        }
    }
    rest.parse::<f64>().ok().filter(|v| valid_beat(*v))
}

struct NoteParts {
    kind: char,
    start: String,
    length: String,
    pitch: String,
    /// Trimmed note text.
    text: String,
    /// Number of leading whitespace chars in the raw remainder.
    leading: usize,
    /// Whitespace after a nonempty lyric or continuation marker.
    trailing: bool,
}

/// `^([:*FRG])\s+(\S+)\s+(\S+)\s+(\S+)(.*)$` without a regex dependency.
fn parse_note_line(line: &str) -> Option<NoteParts> {
    let kind = line.chars().next()?;
    NoteType::from_symbol(kind)?;
    let rest = &line[1..]; // kind is one ASCII byte
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }

    let mut pos = 0usize;
    let mut tokens: Vec<&str> = Vec::with_capacity(4);
    while tokens.len() < 3 {
        // Whitespace separator (guaranteed before every token by construction,
        // but verify for the first).
        let mut any_ws = false;
        while let Some(c) = rest[pos..].chars().next() {
            if c.is_whitespace() {
                any_ws = true;
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        if !any_ws && pos != 0 {
            return None;
        }
        if pos >= rest.len() {
            return None;
        }
        let start = pos;
        while let Some(c) = rest[pos..].chars().next() {
            if !c.is_whitespace() {
                pos += c.len_utf8();
            } else {
                break;
            }
        }
        tokens.push(&rest[start..pos]);
    }

    let raw_text = &rest[pos..];
    let leading = raw_text
        .chars()
        .take_while(|c: &char| c.is_whitespace())
        .count();
    Some(NoteParts {
        kind,
        start: tokens[0].to_string(),
        length: tokens[1].to_string(),
        pitch: tokens[2].to_string(),
        text: raw_text.trim().to_string(),
        leading,
        trailing: !raw_text.trim().is_empty() && raw_text.ends_with(char::is_whitespace),
    })
}
