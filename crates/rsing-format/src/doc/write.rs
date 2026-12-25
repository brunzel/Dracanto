//! From the document to the bytes of a chart.

use super::extras::{Extras, Kind};
use super::pieces::{pieces, Piece, What};
use super::read::{note_line, tempo_line};
use super::source::{Origin, SourceLine};
use super::{one_line, ChartDoc, EditNote, Layout};
use crate::parser::parse_phrase_end;

pub(super) fn write(doc: &ChartDoc, layout: Layout) -> Vec<u8> {
    let relative = layout == Layout::Relative && !doc.is_duet();
    let mut extras = doc.extras.clone();
    if relative {
        extras.make_relative();
    } else if doc.read_relative || doc.relative() {
        extras.make_absolute();
    }
    let text = Writer::new(doc, &extras, relative).chart();
    doc.source.encode(&text).unwrap_or_else(|| {
        extras.drop_foreign_encoding();
        Writer::new(doc, &extras, relative).chart().into_bytes()
    })
}

struct Writer<'a> {
    doc: &'a ChartDoc,
    extras: &'a Extras,
    /// Entries of `extras` that are written.
    done: usize,
    relative: bool,
    /// What the beats of the current line count from; always 0 with absolute
    /// beats.
    offset: i64,
    /// A note stands behind the last phrase end or marker.
    open: bool,
    out: String,
    /// The last line has no ending yet, because it was the last one of the file.
    unfinished: bool,
}

impl<'a> Writer<'a> {
    fn new(doc: &'a ChartDoc, extras: &'a Extras, relative: bool) -> Self {
        Self {
            doc,
            extras,
            done: 0,
            relative,
            offset: 0,
            open: false,
            out: String::new(),
            unfinished: false,
        }
    }

    fn chart(mut self) -> String {
        let as_read =
            |(voices, extras): &(_, _)| (voices, extras) == (&self.doc.voices, self.extras);
        if !self.relative && self.doc.as_read.as_deref().is_some_and(as_read) {
            (0..self.doc.source.lines.len()).for_each(|at| self.old_line(at));
            return self.out;
        }
        self.extras_before(self.extras.body);
        // Relative sections count on their own, so the markers of a solo song
        // must not separate its lines.
        let marked = self.doc.blocks.iter().any(|block| block.marker.is_some());
        for piece in pieces(self.doc, !(self.relative && marked)) {
            self.piece(&piece);
        }
        self.extras_before(usize::MAX);
        for at in self.doc.tail..self.doc.source.lines.len() {
            self.old_line(at);
        }
        self.out
    }

    fn piece(&mut self, piece: &Piece) {
        if let (true, Some(at)) = (piece.anchor, piece.origin.0) {
            self.extras_before(at);
        }
        match piece.what {
            What::Marker(voice) => {
                match piece.origin.0 {
                    Some(at) => self.old_line(at),
                    None => self.line(&format!("P{}", voice + 1), piece.origin),
                }
                self.open = false;
            }
            What::Break(start) => self.phrase_end(start, piece.origin),
            What::Note(note) => self.note(note),
        }
    }

    fn note(&mut self, note: &EditNote) {
        self.open = true;
        let start = note.start - self.offset;
        let old = self
            .source(note.origin)
            .map(|line| note_line(&line.text, 0));
        if let Some(Ok(Some(old))) = old {
            if (old.kind, old.start, old.length, old.pitch, old.text)
                == (
                    note.kind,
                    start,
                    note.length,
                    note.pitch,
                    note.text.as_str(),
                )
            {
                return self.old_line(note.origin.0.unwrap_or_default());
            }
        }
        let (kind, text) = (note.kind.symbol(), one_line(&note.text));
        let (length, pitch) = (note.length, note.pitch);
        self.line(
            &format!("{kind} {start} {length} {pitch} {text}"),
            note.origin,
        );
    }

    fn phrase_end(&mut self, start: i64, origin: Origin) {
        self.open = false;
        let beat = start - self.offset;
        let old = self
            .source(origin)
            .filter(|line| line.relative == self.relative)
            .and_then(|line| parse_phrase_end(&line.text))
            .map(|(beat, next)| (beat as i64, next.map(|next| next as i64)));
        if let Some((_, next)) = old.filter(|(old, _)| *old == beat) {
            self.advance(next.unwrap_or(beat));
            return self.old_line(origin.0.unwrap_or_default());
        }
        let text = match old {
            _ if self.relative => format!("- {beat} {beat}"),
            // The second number keeps its distance.
            Some((old, Some(next))) => format!("- {beat} {}", beat + next - old),
            _ => format!("- {beat}"),
        };
        self.advance(beat);
        self.line(&text, origin);
    }

    fn advance(&mut self, beats: i64) {
        if self.relative {
            self.offset += beats;
        }
    }

    /// Write the extras that stood before this line of the file.
    fn extras_before(&mut self, line: usize) {
        while let Some(extra) = self.extras.list.get(self.done) {
            if extra.origin.0.is_some_and(|at| at >= line) {
                break;
            }
            self.done += 1;
            let at = extra.origin.0.unwrap_or_default();
            match &extra.kind {
                Kind::Tag { .. } => {
                    if let Some(text) = extra.tag_text(&self.doc.source) {
                        self.line(&text, extra.origin);
                    }
                }
                Kind::Tempo { offset } => self.tempo(at, *offset),
                Kind::Stray => self.stray(at),
                Kind::Other => self.old_line(at),
            }
        }
    }

    fn tempo(&mut self, at: usize, offset: i64) {
        let moved = offset - self.offset;
        match tempo_line(&self.doc.source.lines[at].text) {
            Some((beat, bpm)) if moved != 0 => {
                let text = format!("B {} {bpm}", beat + moved as f64);
                self.line(&text, Origin(Some(at)));
            }
            _ => self.old_line(at),
        }
    }

    /// A phrase end that ends nothing. Behind a note it would, and in the other
    /// layout its numbers are wrong; it says nothing that would be missed.
    fn stray(&mut self, at: usize) {
        let line = &self.doc.source.lines[at];
        if self.open || line.relative != self.relative {
            return;
        }
        if let Some((beat, next)) = parse_phrase_end(&line.text) {
            self.advance(next.unwrap_or(beat) as i64);
        }
        self.old_line(at);
    }

    fn source(&self, origin: Origin) -> Option<&'a SourceLine> {
        self.doc.source.lines.get(origin.0?)
    }

    fn old_line(&mut self, at: usize) {
        let text = &self.doc.source.lines[at].text;
        self.line(text, Origin(Some(at)));
    }

    /// A changed line keeps the ending it had.
    fn line(&mut self, text: &str, origin: Origin) {
        let newline = self.doc.source.newline;
        if self.unfinished {
            self.out.push_str(newline);
        }
        let ending = self.source(origin).map_or(newline, |line| line.ending);
        self.out.push_str(text);
        self.out.push_str(ending);
        self.unfinished = ending.is_empty();
    }
}
