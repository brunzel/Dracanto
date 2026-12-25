//! What the commands do to the chart and to the places in it. Nothing here
//! knows about sound, modes or undo: a command makes a new chart out of an old
//! one, or says why it cannot.

use std::collections::HashSet;

use rsing_format::{beat_to_ms, ms_to_beat, ChartDoc, EditLine, EditNote, NoteType, Voice};

use super::{Command, Notice};

/// No beat of a chart file is farther away than this; the reader drops others.
const LIMIT: i64 = 1_000_000_000;
const BPM_LIMITS: std::ops::RangeInclusive<f64> = 0.01..=100_000.0;
/// Computed beats this close to a whole one are that one.
const ROUNDING: f64 = 1e-4;
/// The tag of the preview has whole milliseconds, and 0 means that there is
/// none.
const PREVIEW_MS: f64 = 1.0;

/// The selected note of a voice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cursor {
    pub line: usize,
    pub note: usize,
}

/// A note of the chart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Place {
    pub voice: usize,
    pub cursor: Cursor,
}

/// The chart and everything that points into it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Work {
    pub doc: ChartDoc,
    /// Every voice keeps its place while the other one is edited.
    pub cursors: [Cursor; 2],
    pub voice: usize,
    /// The voice and the line marked for pasting.
    pub mark: Option<(usize, usize)>,
    /// Where the start of the preview was set last. The tag is only a time, and
    /// several notes may start then.
    preview: Place,
    /// It goes on from edits that an earlier session left behind.
    pub rescued: bool,
}

/// What still has to be done to the line breaks after a command.
enum Breaks {
    /// Set those that have new neighbours.
    Beside,
    /// The command placed them itself.
    Placed,
}

impl Work {
    pub fn new(doc: ChartDoc) -> Self {
        Self {
            doc,
            cursors: Default::default(),
            voice: 0,
            mark: None,
            preview: Place::default(),
            rescued: false,
        }
    }

    /// This state instead of `now`, after undo, redo or loading the file. The
    /// mark is no part of the chart, so it does not go back with it; it only
    /// follows its line. A line that was deleted together with its mark brings
    /// it back.
    pub fn after_jump_from(mut self, now: &Work) -> Self {
        if moved_mark(&self, now) != now.mark {
            self.mark = moved_mark(now, &self);
        }
        self
    }

    pub fn cursor(&self) -> Cursor {
        self.cursors[self.voice]
    }

    pub fn place(&self) -> Place {
        Place {
            voice: self.voice,
            cursor: self.cursor(),
        }
    }

    /// The nearest note to this place.
    pub fn go_to(&mut self, place: Place) {
        self.voice = place.voice.min(self.doc.voices.len() - 1);
        self.cursors[self.voice] = place.cursor;
        self.stay_inside();
    }

    pub fn lines(&self) -> &[EditLine] {
        &self.doc.voices[self.voice].lines
    }

    pub fn line(&self) -> &EditLine {
        &self.lines()[self.cursor().line]
    }

    pub fn note(&self) -> &EditNote {
        &self.line().notes[self.cursor().note]
    }

    pub fn note_mut(&mut self) -> &mut EditNote {
        let note = self.cursor().note;
        &mut self.line_mut().notes[note]
    }

    pub fn line_mut(&mut self) -> &mut EditLine {
        let line = self.cursor().line;
        &mut self.lines_mut()[line]
    }

    fn lines_mut(&mut self) -> &mut Vec<EditLine> {
        &mut self.doc.voices[self.voice].lines
    }

    fn cursor_mut(&mut self) -> &mut Cursor {
        &mut self.cursors[self.voice]
    }

    /// Keep all places on notes that exist.
    pub fn stay_inside(&mut self) {
        self.voice = self.voice.min(self.doc.voices.len() - 1);
        for (voice, cursor) in self.doc.voices.iter().zip(&mut self.cursors) {
            cursor.line = cursor.line.min(voice.lines.len() - 1);
            cursor.note = cursor.note.min(voice.lines[cursor.line].notes.len() - 1);
        }
        let voices = &self.doc.voices;
        let exists =
            |mark: &(usize, usize)| voices.get(mark.0).is_some_and(|v| mark.1 < v.lines.len());
        self.mark = self.mark.filter(exists);
    }
}

/// Where one of the `old` lines or notes is after an edit. Something that was
/// split goes on in its first part. If there are fewer now, it may have been
/// joined with the one before it: `joined` tells whether that took it.
fn follow<T: PartialEq>(
    old: &[T],
    new: &[T],
    at: usize,
    joined: impl Fn(&T, &T) -> bool,
) -> Option<usize> {
    let same = |(a, b): &(&T, &T)| a == b;
    let head = old.iter().zip(new).take_while(same).count();
    let rest = old.len().min(new.len()) - head;
    let tail = old.iter().rev().zip(new.iter().rev()).take(rest);
    let tail = tail.take_while(same).count();
    if at < head {
        return Some(at);
    }
    if at >= old.len() - tail {
        return Some(at + new.len() - old.len());
    }
    let changed = head..new.len() - tail;
    if changed.contains(&at) {
        return Some(at);
    }
    let last = changed.last()?;
    joined(&old[at], &new[last]).then_some(last)
}

fn follow_line(before: &Voice, after: &Voice, line: usize) -> Option<usize> {
    // The breaks around a line may move without it.
    fn notes(voice: &Voice) -> Vec<&[EditNote]> {
        voice.lines.iter().map(|line| &line.notes[..]).collect()
    }
    follow(&notes(before), &notes(after), line, |old, new| {
        new.iter().any(|note| note.start == old[0].start)
    })
}

/// Where a note is after an edit, or the one that took its place in the line.
/// Nothing if the line is gone.
pub(super) fn follow_place(before: &ChartDoc, after: &ChartDoc, place: Place) -> Option<Place> {
    let Place { voice, cursor } = place;
    let (before, after) = (before.voices.get(voice)?, after.voices.get(voice)?);
    let old = &before.lines.get(cursor.line)?.notes;
    let line = follow_line(before, after, cursor.line)?;
    let new = &after.lines[line].notes;
    let note = cursor.note.min(old.len() - 1);
    let note = follow(old, new, note, |old, new| old.start == new.start).unwrap_or(note);
    let note = note.min(new.len() - 1);
    Some(Place {
        voice,
        cursor: Cursor { line, note },
    })
}

/// The marked line of one state in another one.
fn moved_mark(from: &Work, to: &Work) -> Option<(usize, usize)> {
    let (voice, line) = from.mark?;
    let line = follow_line(&from.doc.voices[voice], to.doc.voices.get(voice)?, line)?;
    Some((voice, line))
}

/// Do what a command says with the chart. Commands that do something else
/// change nothing here. `relative` says that the file counts its beats line by
/// line; the original has no medley there.
pub(super) fn run(
    before: &Work,
    command: Command,
    relative: bool,
) -> Result<(Work, Option<Notice>), Notice> {
    use Command::*;
    let mut work = before.clone();
    let mut breaks = Breaks::Beside;
    let w = &mut work;
    let notice = match command {
        PreviousLine => go_to_line(w, -1),
        NextLine => go_to_line(w, 1),
        PreviousNote => go_to_note(w, -1),
        NextNote => go_to_note(w, 1),
        GoToVoice1 => go_to_voice(w, 0)?,
        GoToVoice2 => go_to_voice(w, 1)?,
        GoToPreview => go_to_preview(w)?,
        GoToMedleyStart => go_to_medley(w, relative, Edge::Start)?,
        GoToMedleyEnd => go_to_medley(w, relative, Edge::End)?,

        Golden => toggle_golden(w.note_mut()),
        Freestyle => toggle_freestyle(w.note_mut()),
        NoteUp => transpose([w.note_mut()], 1),
        NoteDown => transpose([w.note_mut()], -1),
        LineUp => transpose(&mut w.line_mut().notes, 1),
        LineDown => transpose(&mut w.line_mut().notes, -1),
        LineOctaveUp => transpose(&mut w.line_mut().notes, 12),
        LineOctaveDown => transpose(&mut w.line_mut().notes, -12),
        VoiceUp => transpose_voice(w, 1),
        VoiceDown => transpose_voice(w, -1),
        VoiceOctaveUp => transpose_voice(w, 12),
        VoiceOctaveDown => transpose_voice(w, -12),

        NoteLeft => shift(w.note_mut(), -1, 0),
        NoteRight => shift(w.note_mut(), 1, 0),
        StartLeft => shift(w.note_mut(), -1, 1),
        // Only a note that keeps a length gets shorter.
        StartRight if w.note().length > 1 => shift(w.note_mut(), 1, -1),
        EndLeft if w.note().length > 1 => shift(w.note_mut(), 0, -1),
        StartRight | EndLeft => None,
        EndRight | Lengthen => shift(w.note_mut(), 0, 1),
        RestLeft | RestRight => {
            breaks = Breaks::Placed;
            move_rest(w, if command == RestLeft { -1 } else { 1 })
        }
        DeleteLine => delete_line(w)?,
        DeleteNote => delete_note(w)?,
        SplitNote => split_note(w),

        ShiftText => shift_text(w)?,
        FixBreaks => {
            breaks = Breaks::Placed;
            set_all_breaks(&mut w.doc)
        }
        Capitalize => capitalize(&mut w.doc),
        CleanSpaces => {
            all_lines(&mut w.doc).for_each(clean_spaces);
            Some(Notice::SpacesCleaned)
        }
        SplitLine => split_line(w)?,
        JoinLine => join_line(w)?,

        Preview => toggle_preview(w),
        MedleyStart => toggle_medley(w, relative, Edge::Start)?,
        MedleyEnd => toggle_medley(w, relative, Edge::End)?,

        ToggleDuet => toggle_duet(w),
        CopyToVoice1 => copy_to_voice(w, 0)?,
        CopyToVoice2 => copy_to_voice(w, 1)?,
        MoveToVoice1 => move_to_voice(w, 0)?,
        MoveToVoice2 => move_to_voice(w, 1)?,

        GapUp => add_gap(&mut w.doc, 10.0),
        GapDown => add_gap(&mut w.doc, -10.0),
        GapUpMore => add_gap(&mut w.doc, 1000.0),
        GapDownMore => add_gap(&mut w.doc, -1000.0),
        VideoGapUp => add_video_gap(&mut w.doc, 1.0),
        VideoGapDown => add_video_gap(&mut w.doc, -1.0),
        VideoGapUpMore => add_video_gap(&mut w.doc, 10.0),
        VideoGapDownMore => add_video_gap(&mut w.doc, -10.0),
        VideoGapUpMost => add_video_gap(&mut w.doc, 100.0),
        VideoGapDownMost => add_video_gap(&mut w.doc, -100.0),
        BpmUp => step_bpm(&mut w.doc, 1.0, 20.0)?,
        BpmDown => step_bpm(&mut w.doc, -1.0, 20.0)?,
        BpmUpMore => replace_bpm(&mut w.doc, |bpm| bpm + 1.0)?,
        BpmDownMore => replace_bpm(&mut w.doc, |bpm| bpm - 1.0)?,
        BpmUpLess => step_bpm(&mut w.doc, 1.0, 100.0)?,
        BpmDownLess => step_bpm(&mut w.doc, -1.0, 100.0)?,
        DoubleBpm => {
            let bpm = w.doc.bpm() * 2.0;
            return convert_bpm(before, bpm, Notice::BpmDoubled);
        }
        HalveBpm => {
            let bpm = w.doc.bpm() / 2.0;
            return convert_bpm(before, bpm, Notice::BpmHalved);
        }

        CopyLine => {
            w.mark = Some((w.voice, w.cursor().line));
            Some(Notice::LineMarked)
        }
        PasteText => paste_text(w)?,
        PasteLine => paste_line(w)?,
        PasteNotes => paste_notes(w)?,
        PasteOver4 => paste_over(w, 4)?,
        PasteOver5 => paste_over(w, 5)?,
        PasteInsert4 => paste_insert(w, 4)?,
        PasteInsert5 => paste_insert(w, 5)?,

        Help | Leave | Open | Save | SaveRelative | Reload | Undo | Redo | EditText | EditBpm
        | SingNote | SingLine | SingRest | PlayNoteSong | PlayNoteTones | PlayNoteBoth
        | PlayLineSong | PlayLineTones | PlayLineBoth | PlayRestSong | PlayRestTones
        | PlayRestBoth | PlayVideo | PlayVideoClicks | PlayMedley | VolumeUp | VolumeDown => None,
    };
    if let Breaks::Beside = breaks {
        for (old, new) in before.doc.voices.iter().zip(&mut work.doc.voices) {
            set_breaks_beside_edits(old, new);
        }
    }
    finish(before, &mut work, |beat| beat)?;
    Ok((work, notice))
}

/// The rules that hold after every command. `dangling` moves a medley tag that
/// did not name a note.
fn finish(before: &Work, work: &mut Work, dangling: impl Fn(i64) -> i64) -> Result<(), Notice> {
    for voice in &mut work.doc.voices {
        // Nothing is written for the first line.
        voice.lines[0].start = voice.lines[0].notes[0].start;
    }
    if in_reach(&before.doc) && !in_reach(&work.doc) {
        return Err(Notice::TooFar);
    }
    for edge in [Edge::Start, Edge::End] {
        keep_medley_note(&before.doc, &mut work.doc, edge, &dangling);
    }
    if work.mark == before.mark {
        work.mark = moved_mark(before, work);
    }
    work.stay_inside();
    Ok(())
}

/// Whether the reader would accept all beats.
fn in_reach(doc: &ChartDoc) -> bool {
    let near = |beat: i64| beat.unsigned_abs() <= LIMIT as u64;
    doc.voices.iter().all(|voice| {
        let mut notes = voice.lines.iter().flat_map(|line| &line.notes);
        voice.end.is_none_or(near)
            && voice.lines.iter().all(|line| near(line.start))
            && notes.all(|note| near(note.start) && near(note.length))
    })
}

// Moving around

/// One step in a circle.
fn step(at: usize, by: i64, len: usize) -> usize {
    (at as i64 + by).rem_euclid(len as i64) as usize
}

fn go_to_line(work: &mut Work, by: i64) -> Option<Notice> {
    let line = step(work.cursor().line, by, work.lines().len());
    *work.cursor_mut() = Cursor { line, note: 0 };
    None
}

fn go_to_note(work: &mut Work, by: i64) -> Option<Notice> {
    let note = step(work.cursor().note, by, work.line().notes.len());
    work.cursor_mut().note = note;
    None
}

fn go_to_voice(work: &mut Work, voice: usize) -> Result<Option<Notice>, Notice> {
    if !work.doc.is_duet() {
        return Err(Notice::OnlyInDuet);
    }
    work.voice = voice;
    Ok(None)
}

fn go_to_preview(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let place = preview_place(work).ok_or(Notice::NoPreview)?;
    work.go_to(place);
    Ok(None)
}

/// All notes with their places.
fn notes(doc: &ChartDoc) -> impl Iterator<Item = (Place, &EditNote)> {
    doc.voices.iter().enumerate().flat_map(|(voice, v)| {
        v.lines.iter().enumerate().flat_map(move |(line, l)| {
            l.notes.iter().enumerate().map(move |(note, n)| {
                let cursor = Cursor { line, note };
                (Place { voice, cursor }, n)
            })
        })
    })
}

/// The time of a beat in the song.
pub(super) fn ms_of(doc: &ChartDoc, beat: i64) -> f64 {
    beat_to_ms(beat as f64, doc.bpm(), doc.gap_ms())
}

/// When the preview starts if it starts with this note. The song cannot start
/// before its beginning.
fn preview_ms(doc: &ChartDoc, note: &EditNote) -> f64 {
    ms_of(doc, note.start).max(PREVIEW_MS)
}

/// The note that `#PREVIEWSTART` means. The tag is a time, so it may lie
/// between the notes: then it is the nearest one, as in the original.
pub(super) fn preview_place(work: &Work) -> Option<Place> {
    let doc = &work.doc;
    let ms = doc.preview_start().filter(|start| *start > 0.0)? * 1000.0;
    let beat = ms_to_beat(ms, doc.bpm(), doc.gap_ms());
    let distance = |note: &EditNote| {
        let start = note.start as f64;
        if (preview_ms(doc, note) - ms).abs() <= PREVIEW_MS {
            -2.0
        } else if start <= beat && beat < note.end() as f64 {
            -1.0
        } else {
            (start - beat).abs()
        }
    };
    // Among notes that start together the one where it was set, or at least its
    // voice.
    let elsewhere = |place: Place| (place != work.preview, place.voice != work.preview.voice);
    let nearest = notes(doc).min_by(|(a, note), (b, other)| {
        let nearer = distance(note).total_cmp(&distance(other));
        nearer.then_with(|| elsewhere(*a).cmp(&elsewhere(*b)))
    });
    nearest.map(|(place, _)| place)
}

// Notes

fn toggle_golden(note: &mut EditNote) -> Option<Notice> {
    note.kind = match note.kind {
        NoteType::Normal | NoteType::Freestyle => NoteType::Golden,
        NoteType::Golden => NoteType::Normal,
        // The original does not know rap notes. They stay what they are.
        NoteType::Rap => NoteType::RapGolden,
        NoteType::RapGolden => NoteType::Rap,
    };
    None
}

fn toggle_freestyle(note: &mut EditNote) -> Option<Notice> {
    note.kind = match note.kind {
        NoteType::Freestyle => NoteType::Normal,
        _ => NoteType::Freestyle,
    };
    None
}

fn transpose<'a>(notes: impl IntoIterator<Item = &'a mut EditNote>, by: i32) -> Option<Notice> {
    for note in notes {
        note.pitch = note.pitch.saturating_add(by);
    }
    None
}

fn transpose_voice(work: &mut Work, by: i32) -> Option<Notice> {
    transpose(
        work.lines_mut().iter_mut().flat_map(|line| &mut line.notes),
        by,
    )
}

fn shift(note: &mut EditNote, start: i64, length: i64) -> Option<Notice> {
    note.start += start;
    note.length += length;
    None
}

/// Move everything from the cursor to the end of the voice. The breaks between
/// moved lines move with them.
fn move_rest(work: &mut Work, by: i64) -> Option<Notice> {
    let Cursor { line, note } = work.cursor();
    let voice = &mut work.doc.voices[work.voice];
    for moved in &mut voice.lines[line].notes[note..] {
        moved.start += by;
    }
    for later in &mut voice.lines[line + 1..] {
        later.start += by;
        later.notes.iter_mut().for_each(|note| note.start += by);
    }
    voice.end = voice.end.map(|end| end + by);
    if note == 0 {
        set_break(voice, line);
    }
    None
}

fn delete_line(work: &mut Work) -> Result<Option<Notice>, Notice> {
    if work.lines().len() == 1 {
        return Err(Notice::OnlyLine);
    }
    let Cursor { line, .. } = work.cursor();
    work.lines_mut().remove(line);
    *work.cursor_mut() = Cursor {
        line: line.saturating_sub(1),
        note: 0,
    };
    Ok(Some(Notice::LineDeleted))
}

fn delete_note(work: &mut Work) -> Result<Option<Notice>, Notice> {
    if work.line().notes.len() == 1 {
        return delete_line(work).map_err(|_| Notice::OnlyNote);
    }
    let Cursor { note, .. } = work.cursor();
    let line = work.line_mut();
    line.notes.remove(note);
    clean_spaces(line);
    // The cursor stands on the next note now, or `finish` takes it back to the
    // last one.
    Ok(Some(Notice::NoteDeleted))
}

/// The second half continues the syllable. A note of length 1 has nothing to
/// give: a new note of length 0 stands behind it, and the cursor on that, ready
/// for making it longer.
fn split_note(work: &mut Work) -> Option<Notice> {
    let Cursor { note, .. } = work.cursor();
    let first = work.note_mut();
    let mut second = first.clone();
    first.length = (first.length + 1).div_euclid(2);
    second.start += first.length;
    second.length -= first.length;
    let continues = second.length > 0;
    second.text = if continues { "~" } else { " " }.to_string();
    work.line_mut().notes.insert(note + 1, second);
    if !continues {
        work.cursor_mut().note += 1;
    }
    None
}

// Lines and breaks

/// The beats that a break has to stand between: the end of the line before and
/// the start of this one.
fn neighbours(lines: &[EditLine], line: usize) -> (i64, i64) {
    let end = lines[line - 1].end().expect("a line has notes");
    (end, lines[line].notes[0].start)
}

/// Where the original puts the break.
fn break_between(end: i64, next: i64) -> i64 {
    match next - end {
        0 | 1 => next,
        2 => next - 1,
        3 => next - 2,
        _ => end + 2,
    }
}

fn set_break(voice: &mut Voice, line: usize) {
    if line > 0 {
        let (end, next) = neighbours(&voice.lines, line);
        voice.lines[line].start = break_between(end, next);
    }
}

fn set_all_breaks(doc: &mut ChartDoc) -> Option<Notice> {
    for voice in &mut doc.voices {
        (1..voice.lines.len()).for_each(|line| set_break(voice, line));
    }
    Some(Notice::BreaksSet)
}

/// Set the breaks that have new neighbours after an edit. All others stay where
/// the author of the chart put them; the original moves them all.
fn set_breaks_beside_edits(before: &Voice, after: &mut Voice) {
    let breaks = |voice: &Voice| -> Vec<(i64, i64, i64)> {
        let lines = 1..voice.lines.len();
        let one = |line| {
            let (end, next) = neighbours(&voice.lines, line);
            (end, next, voice.lines[line].start)
        };
        lines.map(one).collect()
    };
    let old: HashSet<_> = breaks(before).into_iter().collect();
    for (at, found) in breaks(after).into_iter().enumerate() {
        if !old.contains(&found) {
            set_break(after, at + 1);
        }
    }
    let last = |voice: &Voice| voice.lines.last().and_then(EditLine::end);
    if let (Some(end), Some(old), Some(new)) = (after.end, last(before), last(after)) {
        after.end = Some(end + new - old);
    }
}

fn split_line(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let Cursor { line, note } = work.cursor();
    if note == 0 {
        return Err(Notice::AlreadyFirst);
    }
    let first = work.line_mut();
    let mut second = EditLine::new(0, first.notes.split_off(note));
    clean_spaces(first);
    clean_spaces(&mut second);
    work.lines_mut().insert(line + 1, second);
    *work.cursor_mut() = Cursor {
        line: line + 1,
        note: 0,
    };
    Ok(None)
}

fn join_line(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let Cursor { line, .. } = work.cursor();
    if line + 1 == work.lines().len() {
        return Err(Notice::NoNextLine);
    }
    let mut next = work.lines_mut().remove(line + 1).notes;
    if !next[0].text.starts_with(' ') {
        next[0].text.insert(0, ' ');
    }
    let line = work.line_mut();
    line.notes.append(&mut next);
    clean_spaces(line);
    Ok(None)
}

// Text

fn all_lines(doc: &mut ChartDoc) -> impl Iterator<Item = &mut EditLine> {
    doc.voices.iter_mut().flat_map(|voice| &mut voice.lines)
}

/// No space at the start of the line, and only one at the end of a note. Other
/// spaces stay: they separate the words.
pub(super) fn clean_spaces(line: &mut EditLine) {
    let first = &mut line.notes[0].text;
    let spaces = first.len() - first.trim_start_matches(' ').len();
    first.drain(..spaces);
    for note in &mut line.notes {
        while note.text.ends_with("  ") {
            note.text.pop();
        }
    }
}

fn capitalize(doc: &mut ChartDoc) -> Option<Notice> {
    for line in all_lines(doc) {
        let text = &mut line.notes[0].text;
        let first = text.char_indices().find(|(_, letter)| *letter != ' ');
        let Some((at, letter)) = first else {
            continue;
        };
        let mut capital = letter.to_uppercase();
        // A letter without a capital of its own becomes two; it stays.
        if let (Some(capital), None) = (capital.next(), capital.next()) {
            text.replace_range(at..at + letter.len_utf8(), capital.encode_utf8(&mut [0; 4]));
        }
    }
    Some(Notice::Capitalized)
}

/// Give the text of every note from the cursor on to the next one. The last
/// note of the line gets two texts, the cursor a dash to type over. The text of
/// the last note itself has nowhere to go.
fn shift_text(work: &mut Work) -> Result<Option<Notice>, Notice> {
    if work.line().notes.len() == 1 {
        return Err(Notice::NoNextNote);
    }
    let Cursor { note, .. } = work.cursor();
    let notes = &mut work.line_mut().notes[note..];
    if let [.., before, last] = &mut notes[..] {
        last.text.insert_str(0, &before.text);
    }
    for at in (1..notes.len() - 1).rev() {
        notes[at].text = notes[at - 1].text.clone();
    }
    notes[0].text = "- ".to_string();
    Ok(None)
}

// Pasting. The original marks a line and copies what it holds when pasting, so
// a line can be corrected after it was marked.

fn marked(work: &Work, count: usize) -> Result<Vec<EditLine>, Notice> {
    let (voice, line) = work.mark.ok_or(Notice::NothingMarked)?;
    let lines = &work.doc.voices[voice].lines;
    let lines = lines.get(line..line + count).ok_or(Notice::TooFewLines)?;
    Ok(lines.to_vec())
}

fn paste_text(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let source = &marked(work, 1)?[0].notes;
    let line = work.line_mut();
    if line.notes.len() < source.len() {
        return Err(Notice::TooFewNotes);
    }
    for (note, source) in line.notes.iter_mut().zip(source) {
        note.text.clone_from(&source.text);
    }
    clean_spaces(line);
    Ok(Some(Notice::TextPasted))
}

/// The notes of another line, starting at this beat.
fn notes_at(source: &EditLine, start: i64) -> Vec<EditNote> {
    let by = start - source.notes[0].start;
    let mut notes = source.notes.clone();
    notes.iter_mut().for_each(|note| note.start += by);
    notes
}

fn replace_notes(line: &mut EditLine, source: &EditLine) {
    line.notes = notes_at(source, line.notes[0].start);
    clean_spaces(line);
}

fn paste_line(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let source = marked(work, 1)?;
    replace_notes(work.line_mut(), &source[0]);
    Ok(Some(Notice::LinePasted))
}

fn paste_notes(work: &mut Work) -> Result<Option<Notice>, Notice> {
    let source = marked(work, 1)?;
    let line = work.line_mut();
    let mut notes = notes_at(&source[0], line.notes[0].start);
    let mut texts = line
        .notes
        .iter_mut()
        .map(|note| std::mem::take(&mut note.text));
    for note in &mut notes {
        note.text = texts.next().unwrap_or_default();
    }
    drop(texts);
    line.notes = notes;
    clean_spaces(line);
    Ok(Some(Notice::NotesPasted))
}

fn paste_over(work: &mut Work, count: usize) -> Result<Option<Notice>, Notice> {
    if work.doc.is_duet() {
        return Err(Notice::NotInDuet);
    }
    let sources = marked(work, count)?;
    let line = work.cursor().line;
    let lines = work.lines_mut().get_mut(line..line + count);
    for (line, source) in lines.ok_or(Notice::TooFewLines)?.iter_mut().zip(&sources) {
        replace_notes(line, source);
    }
    Ok(Some(Notice::LinesPasted(count)))
}

/// The first line replaces the one at the cursor. The others follow it with the
/// distances that they have where they come from; nothing behind them moves.
fn paste_insert(work: &mut Work, count: usize) -> Result<Option<Notice>, Notice> {
    if work.doc.is_duet() {
        return Err(Notice::NotInDuet);
    }
    let sources = marked(work, count)?;
    let line = work.cursor().line;
    let by = work.line().notes[0].start - sources[0].notes[0].start;
    replace_notes(work.line_mut(), &sources[0]);
    let new = sources[1..].iter().map(|source| {
        let mut line = EditLine::new(0, notes_at(source, source.notes[0].start + by));
        clean_spaces(&mut line);
        line
    });
    work.lines_mut().splice(line + 1..line + 1, new);
    Ok(Some(Notice::LinesPasted(count)))
}

// Preview and medley

fn toggle_preview(work: &mut Work) -> Option<Notice> {
    let here = work.place();
    if preview_place(work) == Some(here) {
        work.doc.set_preview_start(None);
    } else {
        let ms = preview_ms(&work.doc, work.note());
        work.doc.set_preview_start(Some(ms / 1000.0));
        work.preview = here;
    }
    None
}

/// One end of the medley.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Edge {
    Start,
    End,
}

impl Edge {
    fn tag(self, doc: &ChartDoc) -> Option<i64> {
        match self {
            Edge::Start => doc.medley_start_beat(),
            Edge::End => doc.medley_end_beat(),
        }
    }

    fn set_tag(self, doc: &mut ChartDoc, beat: Option<i64>) {
        match self {
            Edge::Start => doc.set_medley_start_beat(beat),
            Edge::End => doc.set_medley_end_beat(beat),
        }
    }

    /// The beat that the tag has for this note.
    fn of(self, note: &EditNote) -> i64 {
        match self {
            Edge::Start => note.start,
            Edge::End => note.end(),
        }
    }

    /// The note that the tag of a chart names.
    pub fn place(self, doc: &ChartDoc) -> Option<Place> {
        let beat = self.tag(doc)?;
        let mut notes = notes(doc);
        let found = notes.find(|(_, note)| self.of(note) == beat);
        found.map(|(place, _)| place)
    }
}

fn may_have_medley(work: &Work, relative: bool) -> Result<(), Notice> {
    if relative {
        return Err(Notice::MedleyWithRelative);
    }
    if work.doc.is_duet() {
        return Err(Notice::MedleyInDuet);
    }
    Ok(())
}

/// The beats of a medley that can be played, or what it lacks.
pub(super) fn medley(work: &Work, relative: bool) -> Result<(i64, i64), Notice> {
    may_have_medley(work, relative)?;
    let start = work.doc.medley_start_beat().ok_or(Notice::NoMedleyStart)?;
    let end = work.doc.medley_end_beat().ok_or(Notice::NoMedleyEnd)?;
    if start >= end {
        return Err(Notice::MedleyReversed);
    }
    Ok((start, end))
}

/// How long the medley is, or what it still lacks.
fn medley_notice(work: &Work) -> Notice {
    match medley(work, false) {
        Ok((start, end)) => {
            let ms = ms_of(&work.doc, end) - ms_of(&work.doc, start);
            Notice::MedleyLength(ms / 1000.0)
        }
        Err(notice) => notice,
    }
}

fn toggle_medley(work: &mut Work, relative: bool, edge: Edge) -> Result<Option<Notice>, Notice> {
    may_have_medley(work, relative)?;
    let here = Some(edge.of(work.note()));
    let new = here.filter(|_| here != edge.tag(&work.doc));
    edge.set_tag(&mut work.doc, new);
    let has_any = Edge::Start.tag(&work.doc).or(Edge::End.tag(&work.doc));
    Ok(has_any.map(|_| medley_notice(work)))
}

fn go_to_medley(work: &mut Work, relative: bool, edge: Edge) -> Result<Option<Notice>, Notice> {
    may_have_medley(work, relative)?;
    let missing = match edge {
        Edge::Start => Notice::NoMedleyStart,
        Edge::End => Notice::NoMedleyEnd,
    };
    // Without an end the original goes to the start.
    let place = edge.place(&work.doc);
    let place = place.or_else(|| Edge::Start.place(&work.doc));
    work.go_to(place.ok_or(missing)?);
    Ok(Some(medley_notice(work)))
}

/// A medley tag belongs to its note, whose beat may have changed. If the note
/// is gone, the tag goes too. A tag that named no note before stays as it is.
fn keep_medley_note(
    before: &ChartDoc,
    after: &mut ChartDoc,
    edge: Edge,
    dangling: impl Fn(i64) -> i64,
) {
    let Some(beat) = edge
        .tag(before)
        .filter(|_| edge.tag(after) == edge.tag(before))
    else {
        return;
    };
    let new = match edge.place(before) {
        None => Some(dangling(beat)),
        Some(place) if same_shape(before, after) => {
            let line = &after.voices[place.voice].lines[place.cursor.line];
            Some(edge.of(&line.notes[place.cursor.note]))
        }
        Some(_) => edge.place(after).map(|_| beat),
    };
    edge.set_tag(after, new);
}

/// Every place is still the same note.
fn same_shape(a: &ChartDoc, b: &ChartDoc) -> bool {
    a.voices.len() == b.voices.len()
        && a.voices.iter().zip(&b.voices).all(|(a, b)| {
            let same = |(a, b): (&EditLine, &EditLine)| a.notes.len() == b.notes.len();
            a.lines.len() == b.lines.len() && a.lines.iter().zip(&b.lines).all(same)
        })
}

// Duet

fn toggle_duet(work: &mut Work) -> Option<Notice> {
    if work.doc.is_duet() {
        work.doc.voices.truncate(1);
        work.voice = 0;
        work.cursors[0].note = 0;
        return Some(Notice::DuetDissolved);
    }
    let first = work.doc.voices[0].clone();
    work.doc.voices.push(first);
    work.cursors[1] = Cursor::default();
    work.doc.set_medley_start_beat(None);
    work.doc.set_medley_end_beat(None);
    Some(Notice::DuetMade)
}

/// Copy the line of the active voice to the same time in the other one. A line
/// that covers it whole is replaced; otherwise it needs a gap.
fn copy_to_voice(work: &mut Work, target: usize) -> Result<Option<Notice>, Notice> {
    if !work.doc.is_duet() {
        return Err(Notice::OnlyInDuet);
    }
    if work.voice == target {
        return Err(Notice::WrongVoice(1 - target));
    }
    let mut line = EditLine::new(0, work.line().notes.clone());
    clean_spaces(&mut line);
    let (start, end) = (line.notes[0].start, line.end().expect("a line has notes"));
    let lines = &mut work.doc.voices[target].lines;
    let first = |line: &EditLine| line.notes[0].start;
    let last = |line: &EditLine| line.end().expect("a line has notes");
    let covers = |other: &EditLine| first(other) <= start && end <= last(other);
    let gap = |at: &usize| {
        let free_before = *at == 0 || last(&lines[*at - 1]) <= start;
        let free_behind = *at == lines.len() || end <= first(&lines[*at]);
        free_before && free_behind
    };
    if let Some(at) = lines.iter().position(covers) {
        lines[at].notes = line.notes;
    } else if let Some(at) = (0..=lines.len()).find(gap) {
        lines.insert(at, line);
    } else {
        return Err(Notice::PartlyCovered);
    }
    work.cursors[target].note = 0;
    Ok(Some(Notice::LineCopied { voice: target }))
}

fn move_to_voice(work: &mut Work, target: usize) -> Result<Option<Notice>, Notice> {
    copy_to_voice(work, target)?;
    delete_line(work)?;
    Ok(Some(Notice::LineMoved { voice: target }))
}

// Times

fn add_gap(doc: &mut ChartDoc, ms: f64) -> Option<Notice> {
    doc.set_gap_ms(doc.gap_ms() + ms);
    None
}

/// In steps of 10 ms, to which the value is rounded.
fn add_video_gap(doc: &mut ChartDoc, steps: f64) -> Option<Notice> {
    let gap = (doc.video_gap() * 100.0).round_ties_even() + steps;
    doc.set_video_gap(gap / 100.0);
    None
}

/// Go to the next multiple of a small step.
fn step_bpm(doc: &mut ChartDoc, by: f64, steps_per_beat: f64) -> Result<Option<Notice>, Notice> {
    replace_bpm(doc, |bpm| {
        (bpm * steps_per_beat + by).round_ties_even() / steps_per_beat
    })
}

/// Change the BPM alone: the notes keep their beats and get other times.
fn replace_bpm(doc: &mut ChartDoc, new: impl Fn(f64) -> f64) -> Result<Option<Notice>, Notice> {
    let bpm = new(doc.bpm());
    if !BPM_LIMITS.contains(&bpm) {
        return Err(Notice::BadBpm);
    }
    doc.set_bpm(bpm);
    Ok(None)
}

/// Change the BPM and give the notes other beats, so that they keep their times
/// as well as whole beats can.
pub(super) fn convert_bpm(
    before: &Work,
    bpm: f64,
    notice: impl Into<Option<Notice>>,
) -> Result<(Work, Option<Notice>), Notice> {
    let old = before.doc.bpm();
    let mut work = before.clone();
    replace_bpm(&mut work.doc, |_| bpm)?;
    // Without a BPM the notes had no times that could be kept.
    let scaled = |beat: i64| match old > 0.0 {
        true => beat as f64 * bpm / old,
        false => beat as f64,
    };
    let up = |beat: i64| (scaled(beat) - ROUNDING).ceil() as i64;
    let down = |beat: i64| (scaled(beat) + ROUNDING).floor() as i64;
    for voice in &mut work.doc.voices {
        for line in &mut voice.lines {
            line.start = up(line.start);
            for note in &mut line.notes {
                note.start = up(note.start);
                note.length = down(note.length).max(1);
            }
        }
        let last = voice.lines.last().and_then(EditLine::end);
        voice.end = voice.end.map(|end| up(end).max(last.unwrap_or(i64::MIN)));
    }
    finish(before, &mut work, up)?;
    Ok((work, notice.into()))
}
