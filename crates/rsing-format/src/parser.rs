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
    let without_bom = data.strip_prefix(&[0xEF, 0xBB, 0xBF][..]).unwrap_or(data);
    let mut song = match std::str::from_utf8(without_bom) {
        Ok(text) => parse_song(text),
        Err(_) => parse_song(&decode_song_bytes(data)),
    };
    // Nearly every chart is UTF-8, and that is known faster than the tag is found.
    if std::str::from_utf8(data).is_err() && names_cp1250(data) {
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
    // Singers from the deprecated tags, for a part without `#P1` or `#P2`.
    let mut old_names = [None, None];
    let mut tracks = [Track::default(), Track::default()];
    let mut section = Section::Common;
    // A note stands behind a player marker.
    let mut in_parts = false;
    // The line before the first marker or before the end of the file has
    // neither a break nor an `E` behind it.
    let mut common_open = false;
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
                    apply_tag(&mut song, &mut old_names, &name, &value);
                }
            }
            continue;
        }

        // --- End of file ---
        if line == "E" {
            close_with_last_note(&mut tracks);
            break;
        }

        // --- Player marker ---
        if let Some(player) = parse_player(line) {
            let closed = close_with_last_note(&mut tracks);
            common_open |= closed && section == Section::Common;
            section = player;
            if section == Section::Extra {
                report_extra_voice(&mut song, line);
            } else if section == Section::Both && song.extra_voices {
                // With a third singer nobody can tell whom `P3` means.
                section = Section::Extra;
            }
            continue;
        }
        if section == Section::Extra {
            continue;
        }

        // --- Phrase end ---
        if let Some((beat, next)) = parse_phrase_end(line) {
            let mut stray = None;
            for track in &mut tracks[section.tracks()] {
                let end = if song.metadata.relative {
                    let end = track.offset + beat;
                    track.offset += next.unwrap_or(beat);
                    end
                } else {
                    beat
                };
                if !track.close(end) {
                    stray.get_or_insert(end);
                }
            }
            if let Some(end) = stray {
                song.warnings.push(format!(
                    "phrase-end marker with no open line (beat {end:?})"
                ));
            }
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
                let (pitch, pitch_ok) = parse_pitch(parts.pitch);
                if !pitch_ok {
                    warnings.push(format!(
                        "non-integer pitch {} coerced to 0: {}",
                        py_repr(parts.pitch),
                        py_repr(&py_trunc(line))
                    ));
                }
                // Garbage degrades to 0.0: one bad number must not cost the song.
                let start = py_parse_f64(parts.start).unwrap_or(0.0);
                let length = py_parse_f64(parts.length).unwrap_or(0.0);
                if !valid_beat(start) || !valid_beat(length) {
                    song.warnings.push(format!(
                        "note with out-of-range beats ignored: {}",
                        py_repr(&py_trunc(line))
                    ));
                    continue;
                }

                // Markers close every line, so the tracks of a section always
                // begin their lines together.
                if tracks[section.tracks()].iter().all(|t| t.open.is_none()) {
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
                    written: written_text(parts.text, &text),
                    text,
                    space_before: has_lyric && starts_word,
                };
                let add = |track: &mut Track, mut note: Note| {
                    if song.metadata.relative {
                        note.start_beat += track.offset;
                    }
                    let line = track.open.get_or_insert_default();
                    if line.notes.is_empty() {
                        line.notes.reserve(8);
                    }
                    line.notes.push(note);
                };
                // Only what both sing needs a second copy.
                if let [first, others @ ..] = &mut tracks[section.tracks()] {
                    for track in others {
                        add(track, note.clone());
                    }
                    add(first, note);
                }
                in_parts |= section != Section::Common;
                song.warnings.extend(warnings);
            }
        }
    }

    // The file may end without `E` or a phrase marker. The open line is kept.
    let closed = close_with_last_note(&mut tracks);
    common_open |= closed && section == Section::Common;
    if in_parts {
        // The sections may stand in the order of the singers, for example with
        // all of `P3` at the end, but the lyrics walk the lines in time order.
        for track in &mut tracks {
            track
                .lines
                .sort_by(|a, b| a.start_beat().total_cmp(&b.start_beat()));
        }
    } else if common_open {
        // Solo charts have always had the end beat 0.0 in this case. Like the
        // order of their lines, it is a part of the fingerprint under which
        // their scores are stored.
        if let Some(line) = tracks[0].lines.last_mut() {
            line.end_beat = 0.0;
        }
    }

    let [one, two] = tracks.map(|track| track.lines);
    if one.is_empty() || two.is_empty() {
        // Only one part has notes: a solo song, whatever its markers say.
        song.lines = if one.is_empty() { two } else { one };
    } else {
        (song.p1_lines, song.p2_lines) = (one, two);
    }
    let [p1, p2] = old_names;
    song.metadata.p1 = song.metadata.p1.take().or(p1);
    song.metadata.p2 = song.metadata.p2.take().or(p2);
    song
}

// ---------------------------------------------------------------- internals

/// Many charts put the end of a held word on its continuation note, as in
/// `~n` or `~,`. The tilde only says that the vowel goes on.
fn visible_text(text: &str) -> String {
    if !text.as_bytes().contains(&b'~') {
        return text.to_string();
    }
    let rest = text.replace('~', "");
    let rest = rest.trim();
    if rest.is_empty() { "~" } else { rest }.to_string()
}

/// What the file says, if it is more than the `visible` text.
fn written_text(text: &str, visible: &str) -> Option<Box<str>> {
    let text = text.trim();
    (text != visible && text.contains('~')).then(|| text.into())
}

/// The lines of one part while the body is read. A solo chart needs only the
/// first track.
#[derive(Default)]
struct Track {
    lines: Vec<Line>,
    open: Option<Line>,
    /// For RELATIVE mode: the beat that the current line counts from. Only a
    /// phrase end moves it, as in UltraStar Deluxe.
    offset: f64,
}

impl Track {
    /// Close the open line. False if there is none.
    fn close(&mut self, end_beat: f64) -> bool {
        let Some(mut line) = self.open.take() else {
            return false;
        };
        line.end_beat = end_beat;
        self.lines.push(line);
        true
    }
}

/// Close the lines that no phrase end has closed: they end with their last
/// note. False if there are none.
fn close_with_last_note(tracks: &mut [Track]) -> bool {
    let mut closed = false;
    for track in tracks {
        let last = track.open.as_ref().and_then(|line| line.notes.last());
        if let Some(end) = last.map(Note::end_beat) {
            closed |= track.close(end);
        }
    }
    closed
}

/// The part of the body between two player markers.
#[derive(Clone, Copy, PartialEq)]
enum Section {
    /// Before the first marker. In a duet these notes belong to the first part.
    Common,
    One,
    Two,
    Both,
    /// A voice that Dracanto cannot sing.
    Extra,
}

impl Section {
    /// The tracks that get the notes.
    fn tracks(self) -> std::ops::Range<usize> {
        match self {
            Section::Common | Section::One => 0..1,
            Section::Two => 1..2,
            Section::Both => 0..2,
            Section::Extra => 0..0,
        }
    }
}

/// Remember that there are more than two voices, with one warning per chart.
fn report_extra_voice(song: &mut Song, line: &str) {
    if !song.extra_voices {
        song.extra_voices = true;
        song.warnings.push(format!(
            "more than two voices, others ignored: {}",
            py_repr(&py_trunc(line))
        ));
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
    if value.contains(',') {
        return value.replace(',', ".").trim().parse::<f64>().ok();
    }
    let value = value.trim();
    // Beats are nearly always short whole numbers, which are exact in an `f64`.
    if !value.is_empty() && value.len() <= 9 && value.bytes().all(|b| b.is_ascii_digit()) {
        let digits = value.bytes().map(|b| u32::from(b - b'0'));
        return Some(digits.fold(0, |sum, digit| sum * 10 + digit).into());
    }
    value.parse::<f64>().ok()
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

/// The name of a duet singer. An empty tag names nobody.
fn singer(value: &str) -> Option<String> {
    (!value.is_empty()).then(|| value.to_string())
}

/// The names of the deprecated `#DUETSINGERP1` and `#DUETSINGERP2` go to
/// `old_names`, because `#P1` and `#P2` win wherever they stand.
fn apply_tag(song: &mut Song, old_names: &mut [Option<String>; 2], name: &str, value: &str) {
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
            old_names[0] = singer(value);
            song.warnings
                .push("deprecated tag honored: #DUETSINGERP1".to_string());
        }
        "DUETSINGERP2" => {
            old_names[1] = singer(value);
            song.warnings
                .push("deprecated tag honored: #DUETSINGERP2".to_string());
        }
        "MP3" => {
            song.warnings
                .push("deprecated tag honored: #MP3 (use #AUDIO)".to_string());
            meta.audio.get_or_insert_with(|| value.to_string());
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
        "P1" => meta.p1 = singer(value),
        "P2" => meta.p2 = singer(value),
        "PROVIDEDBY" => meta.providedby = Some(value.to_string()),
        "COMMENT" => meta.comment = Some(value.to_string()),
        "VERSION" => meta.version = Some(value.to_string()),
        _ if !value.is_empty() && name.strip_prefix('P').is_some_and(positive_number) => {
            report_extra_voice(song, &format!("#{name}"));
        }
        _ => song.warnings.push(format!("unknown tag ignored: #{name}")),
    }
}

/// `P1`, `P2`, `P3` for both of them, or the older `P 1`. Higher numbers are
/// voices of their own.
fn parse_player(line: &str) -> Option<Section> {
    match line.strip_prefix('P')?.trim() {
        "1" => Some(Section::One),
        "2" => Some(Section::Two),
        "3" => Some(Section::Both),
        number if positive_number(number) => Some(Section::Extra),
        _ => None,
    }
}

/// Digits only and no leading zero, so that a damaged line is no marker.
fn positive_number(text: &str) -> bool {
    !text.is_empty() && !text.starts_with('0') && text.bytes().all(|b| b.is_ascii_digit())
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

struct NoteParts<'a> {
    kind: char,
    start: &'a str,
    length: &'a str,
    pitch: &'a str,
    /// Trimmed note text.
    text: &'a str,
    /// Number of leading whitespace chars in the raw remainder.
    leading: usize,
    /// Whitespace after a nonempty lyric or continuation marker.
    trailing: bool,
}

/// `^([:*FRG])\s+(\S+)\s+(\S+)\s+(\S+)(.*)$` without a regex dependency.
fn parse_note_line(line: &str) -> Option<NoteParts<'_>> {
    let kind = line.chars().next()?;
    NoteType::from_symbol(kind)?;
    let rest = &line[1..]; // kind is one ASCII byte
    if !rest.starts_with(char::is_whitespace) {
        return None;
    }

    let mut pos = 0usize;
    let mut tokens = [""; 3];
    for token in &mut tokens {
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
        *token = &rest[start..pos];
    }

    let raw_text = &rest[pos..];
    let text = raw_text.trim();
    let leading = raw_text
        .chars()
        .take_while(|c: &char| c.is_whitespace())
        .count();
    Some(NoteParts {
        kind,
        start: tokens[0],
        length: tokens[1],
        pitch: tokens[2],
        text,
        leading,
        trailing: !text.is_empty() && raw_text.ends_with(char::is_whitespace),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_whole_numbers_read_like_all_others() {
        for text in [
            "0",
            "7",
            "007",
            " 42 ",
            "123456789",
            "999999999",
            "1234567890",
            "4294967296",
            "1.5",
            "-3",
            "+3",
            "1e3",
            ".5",
            "",
            " ",
            "x",
            "1 2",
            "\u{663}",
        ] {
            assert_eq!(py_parse_f64(text), text.trim().parse().ok(), "{text:?}");
        }
        assert_eq!(py_parse_f64("12,5"), Some(12.5));
        assert_eq!(py_parse_f64("1,2,3"), None);
    }

    #[test]
    fn a_mark_at_the_start_changes_nothing_in_any_encoding() {
        let chart = "#TITLE:Žluť\n#ARTIST:A\n#BPM:120\n#AUDIO:a.mp3\n: 0 4 0 la\nE\n";
        let plain = parse_song_bytes(chart.as_bytes());
        assert_eq!(plain, parse_song(chart));
        let marked = [&[0xEF, 0xBB, 0xBF], chart.as_bytes()].concat();
        assert_eq!(parse_song_bytes(&marked), plain);
        // The tag does not matter if the bytes are UTF-8.
        let tagged = format!("#ENCODING:CP1250\n{chart}");
        assert_eq!(
            parse_song_bytes(tagged.as_bytes()).metadata.recorded_as,
            None
        );
    }

    #[test]
    fn explicit_audio_wins_over_the_deprecated_tag_in_either_order() {
        for tags in ["#AUDIO:a.wav\n#MP3:b.mp3", "#MP3:b.mp3\n#AUDIO:a.wav"] {
            assert_eq!(parse_song(tags).metadata.audio.as_deref(), Some("a.wav"));
        }
    }
}
