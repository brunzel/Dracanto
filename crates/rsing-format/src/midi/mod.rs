//! Standard MIDI Files, as far as a chart can be made from them: notes, tempo,
//! lyrics and names of formats 0 and 1. Everything else is skipped.
//!
//! The reader never fails on the inside of a file. A damaged track ends where it
//! is damaged and keeps what was read before, and [`MidiFile::damaged`] says so.
//! The size of the result is bounded, whatever a file claims.

mod convert;

pub use convert::{Conversion, Selection};

use std::fmt;

use crate::cp1252::decode_cp1252;

/// Bigger files are refused. Real ones have some hundred kilobytes.
pub const MAX_MIDI_BYTES: usize = 16 * 1024 * 1024;
const MAX_TRACKS: usize = 1024;
/// Notes, texts and tempo changes of a whole file, each.
const MAX_EVENTS: usize = 200_000;
/// A syllable or a name. Longer texts are cut.
const MAX_TEXT_BYTES: usize = 512;
/// A quarter at 120 beats per minute, the tempo of a file that names none.
const DEFAULT_QUARTER_US: u32 = 500_000;
/// The channel of the drums in General MIDI, counted from 0.
const DRUMS: u8 = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiError {
    /// It does not start as a MIDI file does.
    NoMidi,
    /// Format 2 holds separate pieces instead of one song.
    Format2,
    /// Neither notes nor lyrics.
    Empty,
    TooBig,
}

impl fmt::Display for MidiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            MidiError::NoMidi => "this is no MIDI file",
            MidiError::Format2 => "MIDI format 2 is not supported",
            MidiError::Empty => "the MIDI file has no notes",
            MidiError::TooBig => "the MIDI file is too big",
        })
    }
}

impl std::error::Error for MidiError {}

/// How long a tick is.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Division {
    /// Ticks per quarter note; the tempo decides.
    Quarter(u16),
    /// Ticks per second, from a frame rate. The tempo means nothing.
    Second(f64),
}

/// From this tick on, a quarter note lasts so many microseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Tempo {
    tick: u64,
    quarter_us: u32,
    /// Time of the tick in the song.
    ms: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiNote {
    pub start: u64,
    pub end: u64,
    /// MIDI number: 60 is C4.
    pub key: u8,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiText {
    pub tick: u64,
    pub text: String,
}

/// What one track plays on one channel, with the lyrics of the track.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MidiPart {
    /// Counted from 0.
    pub track: usize,
    /// Counted from 0. A track that only has lyrics has none.
    pub channel: Option<u8>,
    /// The name of the track, maybe empty.
    pub name: String,
    /// In the order of their starts.
    pub notes: Vec<MidiNote>,
    /// Syllables in the order of time. If a track plays on several channels, the
    /// first of them has the lyrics.
    pub lyrics: Vec<MidiText>,
}

impl MidiPart {
    pub fn drums(&self) -> bool {
        self.channel == Some(DRUMS)
    }

    /// The beginning of the lyrics in one line, for a list.
    pub fn excerpt(&self, letters: usize) -> String {
        let mut out = String::new();
        for syllable in &self.lyrics {
            let new_line = syllable.text.starts_with(['/', '\\', '\r', '\n']);
            if new_line && !out.is_empty() && !out.ends_with(' ') {
                out.push(' ');
            }
            out.extend(
                syllable
                    .text
                    .chars()
                    .filter(|c| !matches!(c, '/' | '\\') && !c.is_control()),
            );
            if out.chars().count() >= letters {
                break;
            }
        }
        out.trim().chars().take(letters).collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MidiFile {
    /// Title and artist, if a karaoke file names them.
    pub title: Option<String>,
    pub artist: Option<String>,
    pub parts: Vec<MidiPart>,
    /// The file is damaged or cut off, and only a part of it could be read.
    pub damaged: bool,
    division: Division,
    /// In the order of time. The first one is at tick 0.
    tempos: Vec<Tempo>,
}

impl MidiFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, MidiError> {
        if bytes.len() > MAX_MIDI_BYTES {
            return Err(MidiError::TooBig);
        }
        let mut file = Reader::new(bytes);
        // Some files stand inside a RIFF container.
        if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"RMID") {
            file.at = 20;
        }
        let header = match file.chunk() {
            Some((b"MThd", header)) if header.bytes.len() >= 6 => header,
            _ => return Err(MidiError::NoMidi),
        };
        let word = |at: usize| u16::from_be_bytes([header.bytes[at], header.bytes[at + 1]]);
        let (format, division) = (word(0), word(4));
        if format == 2 {
            return Err(MidiError::Format2);
        }
        let division = match division {
            // Nobody can count with it; most files have something like 480.
            0 => Division::Quarter(480),
            quarter if quarter & 0x8000 == 0 => Division::Quarter(quarter),
            frames => {
                let rate = f64::from((frames >> 8) as u8 as i8).abs();
                // 29 stands for the 29.97 frames of American television.
                let rate = if rate == 29.0 { 29.97 } else { rate.max(1.0) };
                Division::Second(rate * f64::from((frames & 0xFF).max(1)))
            }
        };
        let mut content = Content::default();
        // The number of tracks in the header is often wrong, so the end of the
        // file counts.
        let mut track = 0;
        while let Some((name, mut chunk)) = file.chunk() {
            if name != b"MTrk" {
                continue;
            }
            if track == MAX_TRACKS {
                content.damaged = true;
                break;
            }
            content.track(track, &mut chunk);
            content.damaged |= chunk.short;
            track += 1;
        }
        content.damaged |= track < usize::from(word(2));
        if content.parts.is_empty() {
            return Err(MidiError::Empty);
        }
        let mut names = content.names.into_iter();
        Ok(Self {
            title: names.next(),
            artist: names.next(),
            parts: content.parts,
            damaged: content.damaged,
            tempos: tempo_map(content.tempos, division),
            division,
        })
    }

    /// Time of a tick from the start of the file.
    pub fn ms(&self, tick: u64) -> f64 {
        let at = self.tempos.partition_point(|tempo| tempo.tick <= tick);
        let tempo = self.tempos[at.saturating_sub(1)];
        tempo.ms
            + self
                .division
                .ms((tick - tempo.tick) as f64, tempo.quarter_us)
    }

    /// Whether the tempo changes somewhere.
    pub fn changes_tempo(&self) -> bool {
        self.tempos
            .iter()
            .any(|tempo| tempo.quarter_us != self.tempos[0].quarter_us)
    }

    /// Quarter notes per minute at a tick.
    pub fn tempo_at(&self, tick: u64) -> f64 {
        let at = self.tempos.partition_point(|tempo| tempo.tick <= tick);
        60e6 / f64::from(self.tempos[at.saturating_sub(1)].quarter_us)
    }

    /// The tempo that lasts longest between two ticks.
    fn main_tempo(&self, from: u64, until: u64) -> f64 {
        let mut lengths: Vec<(u32, f64)> = Vec::new();
        // Where each tempo stands in `lengths`: a file can have very many.
        let mut places = std::collections::HashMap::new();
        for (at, tempo) in self.tempos.iter().enumerate() {
            let next = self.tempos.get(at + 1).map_or(until, |next| next.tick);
            let (start, end) = (tempo.tick.max(from), next.min(until));
            if start >= end {
                continue;
            }
            let ms = self.ms(end) - self.ms(start);
            let at = *places.entry(tempo.quarter_us).or_insert(lengths.len());
            match lengths.get_mut(at) {
                Some((_, sum)) => *sum += ms,
                None => lengths.push((tempo.quarter_us, ms)),
            }
        }
        let longest = lengths
            .into_iter()
            .reduce(|a, b| if b.1 > a.1 { b } else { a });
        longest.map_or_else(|| self.tempo_at(from), |(us, _)| 60e6 / f64::from(us))
    }

    /// Notes for the melody and lyrics that fit each other, as a first choice:
    /// the part with most syllables, and the one that sings most of them. Without
    /// lyrics the name of the track decides, then the first part without drums.
    pub fn suggest(&self) -> Selection {
        let mut chosen = Selection {
            notes: vec![false; self.parts.len()],
            lyrics: vec![false; self.parts.len()],
        };
        let words = |part: &MidiPart| part.lyrics.len();
        // A single text is mostly a remark. The first one wins a draw.
        let sung = (0..self.parts.len()).filter(|&i| words(&self.parts[i]) > 1);
        let sung = sung.reduce(|a, b| {
            if words(&self.parts[b]) > words(&self.parts[a]) {
                b
            } else {
                a
            }
        });
        let melodies = || {
            let parts = self.parts.iter().enumerate();
            parts.filter(|(_, part)| !part.notes.is_empty() && !part.drums())
        };
        let mut notes = None;
        if let Some(sung) = sung {
            chosen.lyrics[sung] = true;
            let ticks: std::collections::HashSet<u64> = self.parts[sung]
                .lyrics
                .iter()
                .map(|word| word.tick)
                .collect();
            // An accompaniment hits many syllables too, but has other notes as well.
            let fit = |part: &MidiPart| {
                let mut starts: Vec<u64> = part.notes.iter().map(|note| note.start).collect();
                starts.dedup();
                let hits = starts.iter().filter(|start| ticks.contains(start)).count();
                2.0 * hits as f64 / (part.notes.len() + ticks.len()) as f64
            };
            let best =
                melodies()
                    .map(|(i, part)| (i, fit(part)))
                    .reduce(|a, b| if b.1 > a.1 { b } else { a });
            notes = best.filter(|(_, fit)| *fit > 0.2).map(|(i, _)| i);
        }
        let named = || {
            const NAMES: [&str; 6] = ["melod", "vocal", "voice", "lead", "sing", "gesang"];
            melodies().find(|(_, part)| {
                let name = part.name.to_lowercase();
                NAMES.iter().any(|known| name.contains(known))
            })
        };
        let notes = notes
            .or_else(|| named().map(|(i, _)| i))
            .or_else(|| melodies().next().map(|(i, _)| i));
        if let Some(notes) = notes {
            chosen.notes[notes] = true;
        }
        chosen
    }
}

impl Division {
    fn ms(self, ticks: f64, quarter_us: u32) -> f64 {
        match self {
            Division::Quarter(quarter) => {
                ticks * f64::from(quarter_us) / 1000.0 / f64::from(quarter)
            }
            Division::Second(second) => ticks * 1000.0 / second,
        }
    }
}

fn tempo_map(mut changes: Vec<(u64, u32)>, division: Division) -> Vec<Tempo> {
    changes.sort_by_key(|&(tick, _)| tick);
    let mut map = vec![Tempo {
        tick: 0,
        quarter_us: DEFAULT_QUARTER_US,
        ms: 0.0,
    }];
    if matches!(division, Division::Second(_)) {
        return map;
    }
    for (tick, quarter_us) in changes {
        let last = map.last_mut().expect("starts with one");
        if last.tick == tick {
            last.quarter_us = quarter_us;
        } else {
            let ms = last.ms + division.ms((tick - last.tick) as f64, last.quarter_us);
            map.push(Tempo {
                tick,
                quarter_us,
                ms,
            });
        }
    }
    map
}

/// What has been read so far.
#[derive(Default)]
struct Content {
    parts: Vec<MidiPart>,
    tempos: Vec<(u64, u32)>,
    /// `@T` lines of a karaoke file: the title, then the artist.
    names: Vec<String>,
    notes: usize,
    texts: usize,
    damaged: bool,
}

impl Content {
    fn track(&mut self, track: usize, events: &mut Reader) {
        let mut name = String::new();
        // Notes and the open ones among them, by channel.
        let mut notes: Vec<Vec<MidiNote>> = vec![Vec::new(); 16];
        let mut open = vec![[None::<u64>; 128]; 16];
        // When a note was ended by the same key starting again.
        let mut replaced = vec![[None::<u64>; 128]; 16];
        let (mut lyrics, mut texts) = (Vec::new(), Vec::new());
        let mut tick = 0u64;
        let mut running = None;
        let ended = loop {
            if events.rest().is_empty() {
                // Many files lack the end of the track, and nothing is lost by it.
                break true;
            }
            let Some(delta) = events.number() else {
                break false;
            };
            tick += u64::from(delta);
            let Some(event) = events.event(&mut running) else {
                break false;
            };
            match event {
                Event::Note { channel, key, on } => {
                    let (channel, at) = (usize::from(channel), usize::from(key));
                    if !on && replaced[channel][at].take() == Some(tick) {
                        // The end of the old note, written behind the start of
                        // the new one.
                        continue;
                    }
                    // The same key again ends the note that still sounds.
                    if let Some(start) = open[channel][at].take() {
                        let end = tick;
                        notes[channel].push(MidiNote { start, end, key });
                        replaced[channel][at] = on.then_some(tick);
                    }
                    if on {
                        self.notes += 1;
                        if self.notes > MAX_EVENTS {
                            break false;
                        }
                        open[channel][at] = Some(tick);
                    }
                }
                Event::Meta(0x01, data) => texts.push((tick, data)),
                Event::Meta(0x05, data) => lyrics.push((tick, data)),
                Event::Meta(0x03, data) if name.is_empty() => {
                    name = text(data).trim().to_string();
                }
                Event::Meta(0x51, &[a, b, c]) => {
                    let quarter_us = u32::from_be_bytes([0, a, b, c]);
                    if quarter_us > 0 && self.tempos.len() < MAX_EVENTS {
                        self.tempos.push((tick, quarter_us));
                    }
                }
                Event::Meta(0x2F, _) => break true,
                Event::Meta(..) | Event::Other => {}
            }
            if lyrics.len() + texts.len() + self.texts > MAX_EVENTS {
                break false;
            }
        };
        self.damaged |= !ended;
        for (channel, open) in open.iter().enumerate() {
            for (key, start) in (0u8..).zip(open) {
                if let &Some(start) = start {
                    // Without an end it lasts as long as the track.
                    let end = tick.max(start + 1);
                    notes[channel].push(MidiNote { start, end, key });
                }
            }
        }
        // Karaoke files have the lyrics as plain texts, after some header lines.
        let words = if lyrics.is_empty() { texts } else { lyrics };
        self.texts += words.len();
        let mut lyrics = Vec::new();
        for (tick, data) in words {
            let word = text(data);
            match word.strip_prefix('@') {
                Some(line) => {
                    if let Some(name) = line.strip_prefix('T') {
                        let name = name.trim();
                        if !name.is_empty() && self.names.len() < 2 {
                            self.names.push(name.to_string());
                        }
                    }
                }
                None if word.is_empty() => {}
                None => lyrics.push(MidiText { tick, text: word }),
            }
        }
        for (channel, mut notes) in (0u8..).zip(notes) {
            if !notes.is_empty() {
                notes.sort_by_key(|note| (note.start, note.key));
                self.parts.push(MidiPart {
                    track,
                    channel: Some(channel),
                    name: name.clone(),
                    notes,
                    lyrics: std::mem::take(&mut lyrics),
                });
            }
        }
        if !lyrics.is_empty() {
            self.parts.push(MidiPart {
                track,
                channel: None,
                name,
                notes: Vec::new(),
                lyrics,
            });
        }
    }
}

/// Text events name no encoding. What is valid UTF-8 is hardly anything else.
fn text(data: &[u8]) -> String {
    let data = match data {
        [start @ .., 0] => start,
        data => data,
    };
    let data = &data[..data.len().min(MAX_TEXT_BYTES)];
    match std::str::from_utf8(data) {
        Ok(text) => text.to_string(),
        // The limit may have cut a letter.
        Err(e) if e.error_len().is_none() && data.len() == MAX_TEXT_BYTES => {
            String::from_utf8_lossy(&data[..e.valid_up_to()]).into_owned()
        }
        Err(_) => decode_cp1252(data),
    }
}

enum Event<'a> {
    Note { channel: u8, key: u8, on: bool },
    Meta(u8, &'a [u8]),
    Other,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The file ends before this chunk does.
    short: bool,
}

impl<'a> Reader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            short: false,
        }
    }

    fn rest(&self) -> &'a [u8] {
        self.bytes.get(self.at..).unwrap_or_default()
    }

    fn byte(&mut self) -> Option<u8> {
        let byte = *self.bytes.get(self.at)?;
        self.at += 1;
        Some(byte)
    }

    /// A data byte of a channel event has no highest bit.
    fn data(&mut self) -> Option<u8> {
        self.byte().filter(|byte| byte & 0x80 == 0)
    }

    fn take(&mut self, length: usize) -> Option<&'a [u8]> {
        let taken = self.rest().get(..length)?;
        self.at += length;
        Some(taken)
    }

    /// A chunk with its name. One that is longer than the file is cut.
    fn chunk(&mut self) -> Option<(&'a [u8; 4], Reader<'a>)> {
        let name = self.take(4)?.try_into().ok()?;
        let length = u32::from_be_bytes(self.take(4)?.try_into().ok()?) as usize;
        let short = self.rest().len() < length;
        let bytes = self.take(length.min(self.rest().len()))?;
        Some((
            name,
            Reader {
                bytes,
                at: 0,
                short,
            },
        ))
    }

    /// A number of up to four bytes with seven bits each.
    fn number(&mut self) -> Option<u32> {
        let mut value = 0;
        for _ in 0..4 {
            let byte = self.byte()?;
            value = value << 7 | u32::from(byte & 0x7F);
            if byte & 0x80 == 0 {
                return Some(value);
            }
        }
        None
    }

    fn event(&mut self, running: &mut Option<u8>) -> Option<Event<'a>> {
        let mut status = *self.rest().first()?;
        if status & 0x80 != 0 {
            self.at += 1;
        } else {
            // The status of the last event still counts.
            status = (*running)?;
        }
        match status {
            0x80..=0xEF => *running = Some(status),
            // Some programs go on with the old status behind a meta event,
            // although the standard ends it there.
            0xFF => {
                let kind = self.byte()?;
                let length = self.number()? as usize;
                return Some(Event::Meta(kind, self.take(length)?));
            }
            0xF0 | 0xF7 => {
                *running = None;
                let length = self.number()? as usize;
                self.take(length)?;
                return Some(Event::Other);
            }
            // These have no place in a file.
            _ => return None,
        }
        let channel = status & 0x0F;
        let first = self.data()?;
        Some(match status & 0xF0 {
            0x80 | 0x90 => {
                let velocity = self.data()?;
                Event::Note {
                    channel,
                    key: first,
                    on: status & 0xF0 == 0x90 && velocity > 0,
                }
            }
            // Program and pressure of a channel have one byte.
            0xC0 | 0xD0 => Event::Other,
            _ => {
                self.data()?;
                Event::Other
            }
        })
    }
}
