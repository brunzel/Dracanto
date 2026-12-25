//! The order of notes, phrase ends and markers in the written file.
//!
//! Tags, blank lines and other extras stay between the notes where they stood.
//! The editor may have moved, copied or deleted those notes, so the longest run
//! of lines that is still in the order of the file decides: its lines are
//! anchors, and an extra goes before the first anchor that stood behind it.

use super::source::Origin;
use super::{ChartDoc, EditNote, Voice};

pub(super) enum What<'a> {
    /// A player marker for this voice.
    Marker(usize),
    Break(i64),
    Note(&'a EditNote),
}

pub(super) struct Piece<'a> {
    pub what: What<'a>,
    pub origin: Origin,
    pub anchor: bool,
}

impl<'a> Piece<'a> {
    fn new(what: What<'a>, origin: Origin) -> Self {
        Self {
            what,
            origin,
            anchor: false,
        }
    }
}

/// `sections`: keep the sections of the file, if it has the same voices as the
/// document. Otherwise a duet gets one section per voice, and a solo song has
/// no marker.
pub(super) fn pieces(doc: &ChartDoc, sections: bool) -> Vec<Piece<'_>> {
    let voices = doc.blocks.iter().filter_map(|block| block.voice).max();
    if sections && voices.map(|last| last + 1) == Some(doc.voices.len()) {
        return in_sections(doc);
    }
    let mut pieces = Vec::new();
    for (at, voice) in doc.voices.iter().enumerate() {
        if doc.is_duet() {
            pieces.push(Piece::new(What::Marker(at), Origin::default()));
        }
        pieces.extend(sung(voice));
    }
    set_anchors(&mut pieces, |_| true);
    pieces
}

/// Lines and phrase ends of a voice. Lines without notes are left out, because
/// the game would skip their phrase end.
fn sung(voice: &Voice) -> Vec<Piece<'_>> {
    let mut pieces = Vec::new();
    for line in voice.lines.iter().filter(|line| !line.notes.is_empty()) {
        if !pieces.is_empty() {
            pieces.push(Piece::new(What::Break(line.start), line.origin));
        }
        let notes = line.notes.iter();
        pieces.extend(notes.map(|note| Piece::new(What::Note(note), note.origin)));
    }
    if let Some(end) = voice.end.filter(|_| !pieces.is_empty()) {
        pieces.push(Piece::new(What::Break(end), voice.end_origin));
    }
    pieces
}

fn in_sections(doc: &ChartDoc) -> Vec<Piece<'_>> {
    let block_of = |origin: Origin| {
        let at = origin.0?;
        let behind = doc.blocks.partition_point(|b| b.marker <= Some(at));
        behind.checked_sub(1)
    };
    let mut blocks: Vec<Vec<Piece>> = Vec::new();
    for block in &doc.blocks {
        let marker = block.marker.map(|at| Piece {
            // Only its old text is ever written.
            what: What::Marker(block.voice.unwrap_or_default()),
            origin: Origin(Some(at)),
            anchor: true,
        });
        blocks.push(marker.into_iter().collect());
    }
    for (at, voice) in doc.voices.iter().enumerate() {
        let own = |origin| block_of(origin).filter(|&b| doc.blocks[b].voice == Some(at));
        let mut pieces = sung(voice);
        set_anchors(&mut pieces, |origin| own(origin).is_some());
        let sections = doc.blocks.iter().position(|b| b.voice == Some(at));
        // New lines stay with the line before them.
        let mut block = sections.expect("every voice has a section");
        let mut end = None;
        let mut pieces = pieces.into_iter().peekable();
        while pieces.peek().is_some() {
            // A phrase end and the line behind it.
            let mut line: Vec<Piece> = pieces.next().into_iter().collect();
            while let Some(note) = pieces.next_if(|p| !matches!(p.what, What::Break(_))) {
                line.push(note);
            }
            // All notes of a line belong together: a marker between them would
            // end it.
            let mut anchors = line
                .iter()
                .filter(|p| p.anchor && matches!(p.what, What::Note(_)));
            let next = anchors.find_map(|p| own(p.origin)).unwrap_or(block);
            for mut piece in line {
                let mut target = next;
                match piece.what {
                    What::Break(start) => {
                        // The marker behind this section ends the line as well.
                        // The original does not know that, so a phrase end is
                        // left out only where the file had none.
                        let marker = doc.blocks.get(block + 1).and_then(|b| b.marker);
                        let implied = marker.is_some() && piece.origin.0 == marker;
                        if implied && next != block && end == Some(start) {
                            continue;
                        }
                        target = block;
                    }
                    What::Note(note) => end = Some(note.end()),
                    What::Marker(_) => {}
                }
                piece.anchor &= block_of(piece.origin) == Some(target);
                blocks[target].push(piece);
            }
            block = next;
        }
    }
    blocks.into_iter().flatten().collect()
}

/// Mark the longest run of pieces that are still in the order of the file.
/// Pieces that are not `usable` are never a part of it.
fn set_anchors(pieces: &mut [Piece], usable: impl Fn(Origin) -> bool) {
    let origins: Vec<Option<usize>> = pieces
        .iter()
        .map(|piece| piece.origin.0.filter(|_| usable(piece.origin)))
        .collect();
    // The last piece of the best run of every length, and the piece before
    // each one in its run.
    let mut ends: Vec<usize> = Vec::new();
    let mut before = vec![None; origins.len()];
    for (at, origin) in origins.iter().enumerate() {
        if origin.is_none() {
            continue;
        }
        let length = ends.partition_point(|&end| origins[end] < *origin);
        before[at] = length.checked_sub(1).map(|shorter| ends[shorter]);
        match ends.get_mut(length) {
            // Of two copies the first one stays an anchor.
            Some(end) if origins[*end] == *origin => {}
            Some(end) => *end = at,
            None => ends.push(at),
        }
    }
    let mut next = ends.last().copied();
    while let Some(at) = next {
        pieces[at].anchor = true;
        next = before[at];
    }
}
