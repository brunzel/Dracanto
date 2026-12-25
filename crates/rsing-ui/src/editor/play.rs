//! What a play command plays, and where the cursor goes meanwhile.

use rsing_audio::{Take, Tone};
use rsing_format::{ms_to_beat, ChartDoc, EditLine, EditNote};

use super::edit::{follow_place, medley, ms_of, Edge, Work};
use super::{Command, Cursor, Key, Notice, Place};

/// MIDI number of the pitch 0.
const C4: i32 = 60;
/// Beats computed from the clock miss whole ones by less than this.
const ROUNDING: f64 = 1e-6;
/// The end of a take is not part of it: what begins there is not heard.
const END_MS: f64 = 1e-3;
/// A recording plays on for this long after the last sound has arrived, so that
/// no half beat is missing at its end.
const RECORD_TAIL_MS: f64 = 50.0;

/// The song of the chart, as far as it is known.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum SongState {
    #[default]
    Loading,
    /// There is none, or it cannot be decoded.
    Missing,
    Ready {
        length_ms: f64,
    },
}

/// How much is played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Range {
    Note,
    Line,
    /// From the start of the line to the end of the song.
    Rest,
    Medley,
}

/// What the live part has to start.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayPlan {
    pub take: Take,
    /// Show the video with it.
    pub video: bool,
}

/// A play command: how much, and what is heard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kind {
    range: Range,
    song: bool,
    tones: bool,
    clicks: bool,
    video: bool,
    record: bool,
}

impl Kind {
    fn of(command: Command) -> Option<Self> {
        use Command::*;
        let kind = |range, song, tones, clicks| Kind {
            range,
            song,
            tones,
            clicks,
            video: false,
            record: false,
        };
        // Every line and rest clicks. In the original some of them click only
        // if the last take did.
        Some(match command {
            PlayNoteSong => kind(Range::Note, true, false, false),
            PlayNoteTones => kind(Range::Note, false, true, false),
            PlayNoteBoth => kind(Range::Note, true, true, false),
            PlayLineSong => kind(Range::Line, true, false, true),
            PlayLineTones => kind(Range::Line, false, true, true),
            PlayLineBoth => kind(Range::Line, true, true, true),
            PlayRestSong => kind(Range::Rest, true, false, true),
            PlayRestTones => kind(Range::Rest, false, true, true),
            PlayRestBoth => kind(Range::Rest, true, true, true),
            PlayMedley => kind(Range::Medley, true, false, false),
            PlayVideo | PlayVideoClicks => Kind {
                video: true,
                ..kind(Range::Rest, true, false, command == PlayVideoClicks)
            },
            SingLine | SingRest => {
                let range = if command == SingLine {
                    Range::Line
                } else {
                    Range::Rest
                };
                Kind {
                    record: true,
                    ..kind(range, true, false, false)
                }
            }
            _ => return None,
        })
    }
}

/// What playing needs to know about the world.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Media {
    pub song: SongState,
    /// How late the microphone is.
    pub mic_delay_ms: f64,
}

/// A take that is playing.
#[derive(Clone, Debug, PartialEq)]
pub struct Playing {
    kind: Kind,
    /// The song has a video to show with it.
    video: bool,
    take: Take,
    /// What is heard now, in song time.
    at_ms: f64,
    /// The note where it was started. The cursor comes back to it if the take
    /// ends in its line.
    home: Place,
    /// Where the other voice of a duet was then. Its cursor comes back to it if
    /// the time goes back.
    other: Cursor,
    /// The break of the line is over, but its first note has not begun.
    waiting: bool,
}

/// What a command does to the take that is playing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// Stop at the note that is heard.
    Here,
    /// Stop, and go back to the first note if it is in this line.
    Home,
}

/// Commands on the arrows stop, and so does what leads elsewhere. Everything
/// else goes on: notes are marked while they are heard. A jump to the preview or
/// the medley stops only if there is such a place.
pub(super) fn stops(command: Command) -> Option<Stop> {
    use Command::*;
    match command {
        PreviousNote | NextNote | NoteLeft | NoteRight | StartLeft | StartRight | EndLeft
        | EndRight | RestLeft | RestRight => Some(Stop::Home),
        PreviousLine | NextLine | NoteUp | NoteDown | GoToVoice1 | GoToVoice2 | CopyToVoice1
        | CopyToVoice2 | MoveToVoice1 | MoveToVoice2 | FixBreaks | EditText | EditBpm | Undo
        | Redo | Reload => Some(Stop::Here),
        _ => None,
    }
}

/// An arrow stops with any modifiers, even if they mean no command: the original
/// has no other key for it.
pub(super) fn stops_without_command(key: Key) -> Option<Stop> {
    match key {
        Key::Left | Key::Right => Some(Stop::Home),
        Key::Up | Key::Down => Some(Stop::Here),
        _ => None,
    }
}

impl Playing {
    /// Start a play command. The cursor goes to where the take begins.
    pub(super) fn start(
        work: &mut Work,
        command: Command,
        before: Option<&Playing>,
        media: Media,
        relative: bool,
    ) -> Result<Self, Notice> {
        let kind = Kind::of(command).expect("a play command");
        let mut start = work.clone();
        if let Some(before) = before.filter(|before| before.kind.video && kind.video) {
            start.go_to(before.home);
            start.cursors[1 - start.voice] = before.other;
            start.stay_inside();
        }
        if kind.range == Range::Medley {
            medley(work, relative)?;
            start.go_to(Edge::Start.place(&work.doc).ok_or(Notice::NoMedleyStart)?);
        }
        let home = start.place();
        let other = start.cursors[1 - start.voice];
        if matches!(kind.range, Range::Line | Range::Rest) {
            start.go_to(Place {
                cursor: Cursor {
                    note: 0,
                    ..home.cursor
                },
                ..home
            });
        }
        let (from_ms, until_ms) = span(&start, kind, media)?;
        let mut take = Take {
            from_ms,
            until_ms,
            song: kind.song,
            ..Take::default()
        };
        add_notes(&mut take, &start, kind, home);
        let video = kind.video && start.doc.video().is_some();
        *work = start;
        Ok(Self {
            kind,
            video,
            at_ms: take.from_ms,
            take,
            home,
            other,
            waiting: false,
        })
    }

    pub fn range(&self) -> Range {
        self.kind.range
    }

    /// Whether the video is shown.
    pub fn video(&self) -> bool {
        self.video
    }

    /// The video was asked for, but the song has none. It plays all the same.
    pub(super) fn lacks_video(&self) -> bool {
        self.kind.video && !self.video
    }

    /// Whether what is sung now is recorded.
    pub fn records(&self) -> bool {
        self.kind.record
    }

    pub fn take(&self) -> &Take {
        &self.take
    }

    /// Where the song is now, always inside the take.
    pub fn at_ms(&self) -> f64 {
        self.at_ms
    }

    pub(super) fn end_record(&mut self) {
        self.kind.record = false;
    }

    /// The song goes on without the picture, and the next video starts from the
    /// line where the cursor is then.
    pub(super) fn close_video(&mut self) {
        self.kind.video = false;
        self.video = false;
    }

    /// Its video cannot be played. As with a song that has none, `V` still goes
    /// back to where it started.
    pub(super) fn lose_video(&mut self) {
        self.video = false;
    }

    pub(super) fn plan(&self) -> PlayPlan {
        PlayPlan {
            take: self.take.clone(),
            video: self.video,
        }
    }

    /// The cursor already shows the next line, but nothing is sung there yet.
    pub fn waits(&self) -> bool {
        self.waiting
    }

    /// The cursor after the take has ended, by itself or by a key.
    pub(super) fn go_home(&self, work: &mut Work) {
        let place = work.place();
        let same_line =
            place.voice == self.home.voice && place.cursor.line == self.home.cursor.line;
        if same_line && self.kind.range != Range::Note {
            work.go_to(self.home);
        }
    }

    /// Take over an edit while playing: marks and times change what is still to
    /// be heard, the end stays. Returns whether the take has to change.
    pub(super) fn edited(&mut self, before: &Work, after: &Work) -> bool {
        // If the line was deleted, there is no way back.
        let home = follow_place(&before.doc, &after.doc, self.home);
        self.home = home.unwrap_or(after.place());
        if !before.doc.is_duet() {
            // A second voice that is made now starts with a cursor of its own.
            self.other = after.cursors[1 - after.voice];
        }
        if self.kind.range == Range::Note {
            return false;
        }
        let mut take = Take {
            clicks_ms: Vec::new(),
            tones: Vec::new(),
            ..self.take
        };
        add_notes(&mut take, after, self.kind, self.home);
        let changed = take != self.take;
        self.take = take;
        changed
    }

    /// Move the cursor to what is heard now. A picture that runs ahead of the
    /// sound or behind it does not leave the take.
    pub(super) fn follow(&mut self, work: &mut Work, clock_ms: f64) {
        let Take {
            from_ms, until_ms, ..
        } = self.take;
        let clock_ms = clock_ms.min(until_ms - END_MS).max(from_ms);
        self.at_ms = clock_ms;
        let beat_at = |doc: &ChartDoc, ms| ms_to_beat(ms, doc.bpm(), doc.gap_ms()) + ROUNDING;
        let beat = beat_at(&work.doc, clock_ms);
        let mut cursor = work.cursor();
        match self.kind.range {
            Range::Note => return,
            Range::Line => {}
            Range::Rest | Range::Medley => {
                let first = self.home.cursor.line.min(work.lines().len() - 1);
                cursor.line = first + begun(&work.lines()[first + 1..], beat);
            }
        }
        let sung = sung(&work.lines()[cursor.line], beat);
        cursor.note = sung.saturating_sub(1);
        self.waiting = sung == 0;
        work.cursors[work.voice] = cursor;
        if self.kind.range == Range::Rest && work.doc.is_duet() {
            let from = beat_at(&work.doc, self.take.from_ms) - 2.0 * ROUNDING;
            let other = 1 - work.voice;
            let heard = heard_since(&work.doc.voices[other].lines, from, beat);
            work.cursors[other] = heard.unwrap_or(self.other);
            work.stay_inside();
        }
    }
}

/// How many of these lines have begun with their break.
fn begun(lines: &[EditLine], beat: f64) -> usize {
    let begun = |line: &&EditLine| line.start as f64 <= beat;
    lines.iter().take_while(begun).count()
}

/// How many notes of the line have begun.
fn sung(line: &EditLine, beat: f64) -> usize {
    let begun = |note: &&EditNote| note.start as f64 <= beat;
    line.notes.iter().take_while(begun).count()
}

/// Where the other voice is, if anything has begun there since the take did.
/// Until then it stays where its singer left it.
fn heard_since(lines: &[EditLine], from: f64, beat: f64) -> Option<Cursor> {
    let line = begun(lines, beat).checked_sub(1)?;
    let sung = sung(&lines[line], beat);
    let last = sung
        .checked_sub(1)
        .map(|note| lines[line].notes[note].start);
    let last = last.map_or(lines[line].start, |note| note.max(lines[line].start));
    (last as f64 >= from).then_some(Cursor {
        line,
        note: sung.saturating_sub(1),
    })
}

/// Beginning and end of a take in the song.
fn span(work: &Work, kind: Kind, media: Media) -> Result<(f64, f64), Notice> {
    let length = match media.song {
        SongState::Ready { length_ms } => Some(length_ms),
        SongState::Loading if kind.song => return Err(Notice::SongLoading),
        SongState::Missing if kind.song => return Err(Notice::SongMissing),
        _ => None,
    };
    let ms = |beat| ms_of(&work.doc, beat);
    let end_of = |line: &EditLine| ms(line.end().expect("a line has notes"));
    // The last sound arrives when the notes are over.
    let arrived = |end_ms: f64| end_ms + media.mic_delay_ms + RECORD_TAIL_MS;
    let from = ms(work.note().start);
    let until = match kind.range {
        Range::Note => ms(work.note().end()),
        Range::Line if kind.record => arrived(end_of(work.line())),
        Range::Line => end_of(work.line()),
        Range::Rest => {
            let notes = end_of(work.lines().last().expect("a voice has lines"));
            // Without the song the tones still have an end.
            let end = length.unwrap_or(notes);
            // The song may stop with its last note.
            let sung = kind.record.then(|| arrived(notes.min(end)));
            sung.map_or(end, |sung| sung.max(end))
        }
        Range::Medley => {
            let end = work.doc.medley_end_beat().ok_or(Notice::NoMedleyEnd)?;
            ms(end)
        }
    };
    let behind = |length| from > length;
    if (kind.song && length.is_some_and(behind)) || (kind.range == Range::Rest && from > until) {
        return Err(Notice::BehindSong);
    }
    Ok((from, until))
}

/// Clicks and tones of the active voice.
fn add_notes(take: &mut Take, work: &Work, kind: Kind, home: Place) {
    let doc = &work.doc;
    if kind.range == Range::Note {
        if kind.tones {
            take.tones.push(tone(doc, work.note(), work.note().end()));
        }
        return;
    }
    let first = home.cursor.line.min(work.lines().len() - 1);
    let lines = match kind.range {
        // A line that was split while it is heard goes on in the next one.
        Range::Line => &work.lines()[first..=work.cursor().line.max(first)],
        _ => &work.lines()[first..],
    };
    if kind.clicks {
        let notes = lines.iter().flat_map(|line| &line.notes);
        take.clicks_ms
            .extend(notes.map(|note| ms_of(doc, note.start)));
    }
    if kind.tones {
        for line in lines {
            // As in the original a tone lasts until the next one of the line, so
            // that the melody is easy to follow.
            let next = line.notes.iter().skip(1).map(|note| note.start);
            let ends = next.chain(line.end());
            let tones = line.notes.iter().zip(ends);
            take.tones
                .extend(tones.map(|(note, end)| tone(doc, note, end)));
        }
    }
}

fn tone(doc: &ChartDoc, note: &EditNote, end: i64) -> Tone {
    Tone {
        start_ms: ms_of(doc, note.start),
        end_ms: ms_of(doc, end),
        midi: f64::from(note.pitch) + f64::from(C4),
    }
}
