//! From the bytes of a chart to the document.

use std::sync::Arc;

use super::extras::{read_tag, says_yes, Extra, Extras, Kind};
use super::source::{Origin, Source};
use super::{Block, ChartDoc, DocError, EditLine, EditNote, Voice};
use crate::model::NoteType;
use crate::parser::{parse_phrase_end, parse_pitch, py_parse_f64, valid_beat};

/// The numbers and the text of a note line.
pub(super) struct NoteLine<'a> {
    pub kind: NoteType,
    pub start: i64,
    pub length: i64,
    pub pitch: i32,
    pub text: &'a str,
}

/// Read a note line; `Ok(None)` if the game does not take it for one. `line` is
/// only for the message.
///
/// Charts disagree about spaces, so this follows the parser: any whitespace may
/// stand between the fields, but the type needs some behind it (`:0 1 2` is no
/// note). Exactly one whitespace character after the pitch separates the text,
/// and all others belong to it, because they mark the beginning of a word. An
/// unreadable pitch is 0, as in the game. Beats outside any song make the game
/// skip the line, so it is no note here either.
pub(super) fn note_line(text: &str, line: usize) -> Result<Option<NoteLine<'_>>, DocError> {
    let Some((kind, [start, length, pitch], text)) = fields(text) else {
        return Ok(None);
    };
    let (start, length) = (py_parse_f64(start), py_parse_f64(length));
    let valid = |beat: Option<f64>| beat.is_none_or(valid_beat);
    if !valid(start) || !valid(length) {
        return Ok(None);
    }
    let whole = |beat: Option<f64>| whole(beat.ok_or(DocError::BadNumber { line })?, line);
    Ok(Some(NoteLine {
        kind,
        start: whole(start)?,
        length: whole(length)?,
        pitch: match parse_pitch(pitch) {
            (pitch, true) => pitch,
            _ => 0,
        },
        text,
    }))
}

fn fields(line: &str) -> Option<(NoteType, [&str; 3], &str)> {
    let mut rest = line.chars();
    let kind = NoteType::from_symbol(rest.next()?)?;
    let mut rest = rest.as_str();
    let mut fields = [""; 3];
    for field in &mut fields {
        let next = rest.trim_start();
        if next.is_empty() || next.len() == rest.len() {
            return None;
        }
        let end = next.find(char::is_whitespace).unwrap_or(next.len());
        (*field, rest) = next.split_at(end);
    }
    let mut text = rest.chars();
    text.next();
    Some((kind, fields, text.as_str()))
}

fn whole(beat: f64, line: usize) -> Result<i64, DocError> {
    if beat.fract() == 0.0 {
        Ok(beat as i64)
    } else {
        Err(DocError::FractionalBeat { line })
    }
}

/// The game could not read a beat beyond this limit from an absolute chart.
fn in_reach(beat: i64, line: usize) -> Result<i64, DocError> {
    if valid_beat(beat as f64) {
        Ok(beat)
    } else {
        Err(DocError::BadNumber { line })
    }
}

/// `B beat bpm`: the beat and the rest of the line.
pub(super) fn tempo_line(line: &str) -> Option<(f64, &str)> {
    let rest = line.strip_prefix('B')?;
    let (beat, bpm) = rest.trim().split_once(char::is_whitespace)?;
    let beat = py_parse_f64(beat).filter(|beat| valid_beat(*beat))?;
    (rest.starts_with(char::is_whitespace) && py_parse_f64(bpm).is_some())
        .then_some((beat, bpm.trim()))
}

enum Marker {
    /// The parts it stands for.
    Parts(std::ops::Range<usize>),
    ThirdVoice,
}

/// `P1`, `P2`, `P3` for both of them, or the older `P 1`. Higher numbers are
/// voices of their own.
fn marker(line: &str) -> Option<Marker> {
    match line.strip_prefix('P')?.trim() {
        "1" => Some(Marker::Parts(0..1)),
        "2" => Some(Marker::Parts(1..2)),
        "3" => Some(Marker::Parts(0..2)),
        number if voice_number(number) => Some(Marker::ThirdVoice),
        _ => None,
    }
}

fn voice_number(text: &str) -> bool {
    !text.is_empty() && !text.starts_with('0') && text.bytes().all(|b| b.is_ascii_digit())
}

/// `#P3` or higher with a name. `P1` and `P2` name the two parts.
fn names_third_voice(tag: &Kind) -> bool {
    let Kind::Tag { name, value } = tag else {
        return false;
    };
    let number = name.strip_prefix('P').unwrap_or_default();
    voice_number(number) && !matches!(number, "1" | "2") && value.as_deref() != Some("")
}

/// What ended a line, with its place in the file.
#[derive(Clone, Copy)]
enum End {
    Phrase(i64, usize),
    /// A player marker, so the line ends with its last note.
    Marker(usize),
}

/// One part while the body is read.
#[derive(Default)]
struct Part {
    /// Lines with what ended them; nothing for a line at the end of the file.
    lines: Vec<(EditLine, Option<End>)>,
    /// The last line takes more notes.
    open: bool,
    /// What the beats of the current line count from.
    offset: i64,
}

impl Part {
    fn note(&mut self, note: EditNote) {
        if !self.open {
            self.open = true;
            let line = EditLine::new(note.start, Vec::new());
            self.lines.push((line, None));
        }
        let (line, _) = self.lines.last_mut().expect("just opened");
        line.notes.push(note);
    }

    fn close(&mut self, end: End) {
        if std::mem::take(&mut self.open) {
            let (_, behind) = self.lines.last_mut().expect("an open line");
            *behind = Some(end);
        }
    }

    fn in_time_order(&self) -> bool {
        self.lines.is_sorted_by_key(|(line, _)| line.start)
    }

    fn sort(&mut self) {
        self.lines.sort_by_key(|(line, _)| line.start);
    }

    /// Give every phrase end to the line behind it.
    fn voice(self) -> Voice {
        let mut voice = Voice::default();
        let mut before = None;
        for (mut line, behind) in self.lines {
            if let Some(last_note) = voice.lines.last().and_then(EditLine::end) {
                let (start, at) = match before {
                    Some(End::Phrase(end, at)) => (end, Some(at)),
                    Some(End::Marker(at)) => (last_note, Some(at)),
                    None => (last_note, None),
                };
                line.start = start;
                line.origin = Origin(at);
            }
            voice.lines.push(line);
            before = behind;
        }
        if let Some(End::Phrase(end, at)) = before {
            voice.end = Some(end);
            voice.end_origin = Origin(Some(at));
        }
        voice
    }
}

pub(super) fn read(bytes: &[u8]) -> Result<ChartDoc, DocError> {
    let mut source = Source::read(bytes);
    let mut parts = [Part::default(), Part::default()];
    // Sections with the parts that sing in them. Notes before the first marker
    // belong to the first part.
    let mut sections = vec![(None, 0..1)];
    let (mut early_notes, mut notes_in_sections) = (false, false);
    let mut list = Vec::new();
    let mut body = None;
    let mut relative = false;
    let mut read_relative = false;
    let mut tail = source.lines.len();

    for (at, line) in source.lines.iter_mut().enumerate() {
        let number = at + 1;
        let origin = Origin(Some(at));
        line.relative = relative;
        let raw = line.text.as_str();
        // The parser trims control lines, but only at their end.
        let text = raw.trim_end();
        let current = sections.last().expect("never empty").1.clone();
        let offset = parts[current.start].offset;

        let kind = if let Some(tag) = read_tag(text) {
            if names_third_voice(&tag) {
                return Err(DocError::ThirdVoice { line: number });
            }
            if let Kind::Tag { name, value } = &tag {
                if name == "RELATIVE" {
                    relative = value.as_deref().is_some_and(says_yes);
                }
            }
            tag
        } else if text == "E" {
            tail = at;
            break;
        } else if let Some(marker) = marker(text) {
            let Marker::Parts(new) = marker else {
                return Err(DocError::ThirdVoice { line: number });
            };
            for part in &mut parts {
                part.close(End::Marker(at));
            }
            sections.push((Some(at), new));
            body.get_or_insert(at);
            continue;
        } else if let Some((beat, next)) = parse_phrase_end(text) {
            let open = parts[current.start].open;
            read_relative |= relative;
            for part in &mut parts[current] {
                let offset = part.offset;
                if relative {
                    part.offset += whole(next.unwrap_or(beat), number)?;
                }
                // Without `#RELATIVE` the game ignores the second number, and
                // with no open line it ignores the first one as well.
                if open {
                    let start = if relative { offset } else { 0 };
                    let end = in_reach(start + whole(beat, number)?, number)?;
                    part.close(End::Phrase(end, at));
                }
            }
            if open {
                body.get_or_insert(at);
                continue;
            }
            Kind::Stray
        } else if let Some(note) = note_line(raw, number)? {
            read_relative |= relative;
            for part in &mut parts[current] {
                let offset = if relative { part.offset } else { 0 };
                let start = in_reach(note.start + offset, number)?;
                let mut note = EditNote::new(note.kind, start, note.length, note.pitch, note.text);
                note.origin = origin;
                part.note(note);
            }
            if sections.len() == 1 {
                early_notes = true;
            } else {
                notes_in_sections = true;
            }
            body.get_or_insert(at);
            continue;
        } else if tempo_line(text).is_some() {
            read_relative |= relative;
            let offset = if relative { offset } else { 0 };
            Kind::Tempo { offset }
        } else {
            Kind::Other
        };
        list.push(Extra { origin, kind });
    }

    // Sections may stand in any order, so the game sorts the lines of a part.
    // Without sections it keeps the order of the file.
    let sorted = !notes_in_sections || parts.iter().all(Part::in_time_order);
    if !sorted {
        parts.iter_mut().for_each(Part::sort);
    }
    let sung = [0, 1].map(|part: usize| !parts[part].lines.is_empty());
    let voice_of = |part: usize| sung[part].then(|| usize::from(part == 1 && sung[0]));
    let shared = sections.iter().any(|(_, parts)| parts.len() > 1);
    let mut blocks = Vec::new();
    if sorted && !shared {
        // Without notes the lines before the first marker are only the header.
        let header = usize::from(notes_in_sections && !early_notes);
        blocks.extend(sections[header..].iter().map(|(marker, parts)| Block {
            marker: *marker,
            voice: voice_of(parts.start),
        }));
    }
    let voices: Vec<Voice> = parts
        .into_iter()
        .map(Part::voice)
        .filter(|voice| !voice.lines.is_empty())
        .collect();
    if voices.is_empty() {
        return Err(DocError::NoNotes);
    }
    let extras = Extras {
        list,
        body: body.unwrap_or(tail),
    };
    // A tag that no beat obeyed and that the last one takes back is harmless
    // only until something new stands behind it.
    let contradiction = !relative && extras.mentions_relative();
    let keep = (!sorted || contradiction) && !shared && !read_relative && !relative;
    Ok(ChartDoc {
        as_read: keep.then(|| Arc::new((voices.clone(), extras.clone()))),
        voices,
        extras,
        blocks,
        tail,
        source: Arc::new(source),
    })
}
