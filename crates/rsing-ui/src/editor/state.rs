//! The editor as the player sees it: modes, undo, playing and messages.

use std::collections::VecDeque;

use rsing_audio::Take;
use rsing_format::{ms_to_beat, ChartDoc, Layout};
use rsing_platform::mic::MicState;

use super::edit::{self, Edge, Work};
use super::history::History;
use super::play::{stops, stops_without_command, Media, PlayPlan, Playing, Range, SongState, Stop};
use super::record::{note_pitch, Track};
use super::{Became, Chord, Command, Cursor, Key, Keymap, Level, Notice, Place, Press};

/// As in the original, so that clicks and tones are heard well.
const SONG_VOLUME: u8 = 50;
const VOLUME_STEP: u8 = 5;

/// What the keys mean.
#[derive(Clone, Debug, PartialEq)]
pub enum Mode {
    Normal,
    /// Typing changes the text of the selected note.
    Text,
    /// Typing changes this number.
    Bpm(String),
}

/// What the live part of the editor has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    /// Start this take, instead of the one that is playing.
    Play(PlayPlan),
    /// The running take goes on, but with these clicks and tones. Its beginning
    /// and its end are the same.
    Change(Take),
    /// Stop the take. It was not finished.
    Stop,
    /// Write these bytes to the file, then call [`Editor::saved`] or
    /// [`Editor::save_failed`]. Saves are answered in their order.
    Save(Vec<u8>),
    /// Read the file again, then call [`Editor::reloaded`].
    Reload,
    /// Ask whether to leave; say it if changes would be lost.
    AskToLeave {
        unsaved: bool,
    },
    OpenHelp,
    /// From 0 to 1, for the song but not for clicks and tones.
    SongVolume(f32),
}

/// What the timeline marks, in beats.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marks {
    pub preview: Option<f64>,
    /// Its start and its end. A single one is not finished.
    pub medley: [Option<f64>; 2],
}

/// A save on its way.
#[derive(Clone, Debug)]
struct Saving {
    doc: ChartDoc,
    layout: Layout,
    without_medley: bool,
    rescued: bool,
}

/// What the mouse did with the note that it holds: a command, so many times.
type Dragged = (Option<Command>, u64);

/// The song editor without window, sound and files.
#[derive(Clone, Debug)]
pub struct Editor {
    work: Work,
    history: History,
    mode: Mode,
    notice: Option<Notice>,
    playing: Option<Playing>,
    media: Media,
    volume: u8,
    /// The chart in the file.
    saved: ChartDoc,
    /// The file counts its beats line by line.
    relative: bool,
    saving: VecDeque<Saving>,
    /// The command before this one, whose key may still be held.
    last: Option<Command>,
    dragging: Option<Dragged>,
    mic: MicState,
    /// The last pitch that was sung.
    pitch: Option<f64>,
    /// It is sung right now.
    sings: bool,
    track: Track,
}

impl Editor {
    pub fn new(doc: ChartDoc) -> Self {
        Self {
            relative: doc.relative(),
            saved: doc.clone(),
            work: Work::new(doc),
            history: History::default(),
            mode: Mode::Normal,
            notice: None,
            playing: None,
            media: Media::default(),
            volume: SONG_VOLUME,
            saving: VecDeque::new(),
            last: None,
            dragging: None,
            mic: MicState::default(),
            pitch: None,
            sings: false,
            track: Track::default(),
        }
    }

    // What the screen shows

    pub fn doc(&self) -> &ChartDoc {
        &self.work.doc
    }

    /// The selected note.
    pub fn place(&self) -> Place {
        self.work.place()
    }

    /// The voice that is edited and played, 0 or 1.
    pub fn voice(&self) -> usize {
        self.work.voice
    }

    /// The selected note of any voice.
    pub fn cursor(&self, voice: usize) -> Cursor {
        self.work.cursors[voice]
    }

    pub fn mode(&self) -> &Mode {
        &self.mode
    }

    /// What to mirror above the on-screen keyboard as the player types.
    pub fn typing_text(&self) -> Option<&str> {
        match &self.mode {
            Mode::Normal => None,
            Mode::Text => Some(&self.work.note().text),
            Mode::Bpm(number) => Some(number),
        }
    }

    pub fn notice(&self) -> Option<&Notice> {
        self.notice.as_ref()
    }

    pub fn playing(&self) -> Option<&Playing> {
        self.playing.as_ref()
    }

    /// The beat that is heard now, while something plays.
    pub fn heard_beat(&self) -> Option<f64> {
        let (playing, doc) = (self.playing()?, self.doc());
        Some(ms_to_beat(playing.at_ms(), doc.bpm(), doc.gap_ms()))
    }

    /// Loudness of the song in percent.
    pub fn volume(&self) -> u8 {
        self.volume
    }

    /// Voice and line that would be pasted.
    pub fn marked(&self) -> Option<(usize, usize)> {
        self.work.mark
    }

    /// The note where the preview starts.
    pub fn preview(&self) -> Option<Place> {
        edit::preview_place(&self.work)
    }

    /// The first and the last note of the medley. A single one is not finished.
    pub fn medley(&self) -> (Option<Place>, Option<Place>) {
        if self.relative || self.doc().is_duet() {
            return (None, None);
        }
        (Edge::Start.place(self.doc()), Edge::End.place(self.doc()))
    }

    /// The beats where the preview starts and where the medley begins and ends, as
    /// the file says. They may lie beside every note.
    pub fn marks(&self) -> Marks {
        let doc = self.doc();
        let has_medley = !self.relative && !doc.is_duet();
        let beat = |beat: Option<i64>| beat.filter(|_| has_medley).map(|beat| beat as f64);
        let preview = doc.preview_start().filter(|start| *start > 0.0);
        let preview = preview.map(|start| ms_to_beat(start * 1000.0, doc.bpm(), doc.gap_ms()));
        Marks {
            preview: preview.filter(|beat| beat.is_finite()),
            medley: [beat(doc.medley_start_beat()), beat(doc.medley_end_beat())],
        }
    }

    /// The last pitch that was sung, in semitones from C4. It stays in silence,
    /// because [`Command::SingNote`] takes it.
    pub fn pitch(&self) -> Option<f64> {
        self.pitch
    }

    /// Whether that pitch is sung right now.
    pub fn sings(&self) -> bool {
        self.sings
    }

    /// How the microphone does.
    pub fn mic(&self) -> MicState {
        self.mic
    }

    /// Whether what is sung now goes into the track.
    pub fn records(&self) -> bool {
        self.playing().is_some_and(Playing::records)
    }

    /// What the last recording has at the beats of a line, in the octave of the
    /// notes there. The other voice of a duet has none: it sings something else.
    pub fn recorded(&self, voice: usize, line: usize) -> Vec<(i64, f64)> {
        if voice != self.track.voice {
            return Vec::new();
        }
        let doc = self.doc();
        let line = doc
            .voices
            .get(voice)
            .and_then(|voice| voice.lines.get(line));
        line.map_or_else(Vec::new, |line| self.track.in_line(doc, line))
    }

    /// Whether the chart differs from the file.
    pub fn unsaved(&self) -> bool {
        self.work.doc != self.saved
    }

    /// Whether the chart goes on from edits that were offered. They belong to
    /// the file as it was then, until they are saved.
    pub fn rescued(&self) -> bool {
        self.work.rescued
    }

    /// The chart as a file, for the copy that survives a crash. It counts beats as
    /// the file does, so that its lines stay the same. Only a medley, for which a
    /// file with relative beats has no place, must not get lost here.
    pub fn bytes(&self) -> Vec<u8> {
        let doc = self.doc();
        let medley = ["MEDLEYSTARTBEAT", "MEDLEYENDBEAT"].map(|name| doc.tag(name));
        let layout = if self.relative && medley == [None, None] {
            Layout::Relative
        } else {
            Layout::Absolute
        };
        doc.to_bytes(layout)
    }

    // What the live part tells

    pub fn set_song(&mut self, song: SongState) {
        self.media.song = song;
    }

    /// The video that is shown cannot be played. The song goes on.
    pub fn video_failed(&mut self) {
        if let Some(playing) = self.playing.as_mut().filter(|playing| playing.video()) {
            playing.lose_video();
            self.notice = Some(Notice::VideoFailed);
        }
    }

    /// How late a sung note arrives.
    pub fn set_mic_delay(&mut self, ms: f64) {
        self.media.mic_delay_ms = ms;
    }

    /// Show a message that the editor does not know, already translated.
    pub fn say(&mut self, text: String, level: Level) {
        self.notice = Some(Notice::Other { text, level });
    }

    /// The oldest save is in the file.
    pub fn saved(&mut self) {
        let Some(saving) = self.saving.pop_front() else {
            return;
        };
        let mistakes = saving.doc.check(saving.layout);
        let without_medley = saving.without_medley;
        let duet = saving.doc.is_duet();
        let became = match (self.saved.is_duet(), duet) {
            (false, true) => Some(Became::Duet),
            (true, false) => Some(Became::Solo),
            _ => None,
        };
        self.notice = Some(match (mistakes.first(), became) {
            (Some(first), _) => Notice::SavedWithMistakes {
                first: *first,
                count: mistakes.len(),
                duet,
                without_medley,
                became,
            },
            (None, Some(Became::Duet)) => Notice::SavedAsDuet,
            (None, Some(Became::Solo)) => Notice::SavedAsSolo { without_medley },
            (None, None) if without_medley => Notice::SavedWithoutMedley,
            (None, None) => Notice::Saved,
        });
        self.relative = saving.layout == Layout::Relative;
        self.saved = saving.doc;
        // They may have been fetched while something else was saved.
        if saving.rescued {
            self.work.rescued = false;
            self.history.rescued_is_saved();
        }
    }

    /// The oldest save did not work. The caller says why.
    pub fn save_failed(&mut self) {
        self.saving.pop_front();
    }

    /// The file was read again. Undo brings the edits back that it replaced.
    pub fn reloaded(&mut self, doc: ChartDoc) {
        self.close_step();
        self.history.record(&self.work);
        self.relative = doc.relative();
        self.saved = doc.clone();
        self.work = Work::new(doc).after_jump_from(&self.work);
        self.history.close(&self.work);
        self.mode = Mode::Normal;
        self.playing = None;
        self.dragging = None;
        self.track = Track::default();
        self.notice = Some(Notice::Reloaded);
    }

    /// Offer edits that an earlier session could not save. Redo brings them, now
    /// or after other edits; `key` is what is printed on its keys.
    pub fn offer(&mut self, doc: ChartDoc, key: String) {
        let mut work = Work::new(doc);
        work.rescued = true;
        self.history.offer(work);
        self.notice = Some(Notice::Recovery { key });
    }

    /// How the microphone does now. Without it everything else still works.
    pub fn set_mic(&mut self, mic: MicState) {
        let broke = std::mem::replace(&mut self.mic, mic) != mic && mic != MicState::Works;
        self.sings &= mic == MicState::Works;
        if broke && self.records() {
            self.notice = Some(Notice::NoVoice(mic));
        }
    }

    /// A measurement of the microphone, with the song time that the device has
    /// reached. No pitch means silence.
    pub fn hear(&mut self, pitch: Option<f64>, position_ms: f64) {
        let pitch = pitch.filter(|pitch| pitch.is_finite());
        self.sings = pitch.is_some();
        self.pitch = pitch.or(self.pitch);
        if self.records() {
            self.track.add(position_ms - self.media.mic_delay_ms, pitch);
        }
    }

    /// Call it every frame while something plays: `clock_ms` is what the picture
    /// shows now, `finished` that the take was heard to its end. Before a command
    /// call it with what the player hears now, which may be a little earlier.
    pub fn tick(&mut self, clock_ms: f64, finished: bool) {
        if let Some(playing) = &mut self.playing {
            playing.follow(&mut self.work, clock_ms);
        }
        if finished {
            self.silent();
        }
    }

    /// The take is over, by itself or because the sound broke.
    pub fn silent(&mut self) {
        if let Some(playing) = self.playing.take() {
            playing.go_home(&mut self.work);
        }
    }

    // What the player does

    /// A key went down. Presses that mean nothing here only end a recording.
    pub fn key(&mut self, keymap: &Keymap, press: Press) -> Vec<Effect> {
        if !press.repeat {
            self.end_recording();
        }
        if self.dragging() {
            // The mouse holds a note; only giving up is possible.
            if press.chord.key == Key::Escape {
                self.cancel_drag();
            }
            return Vec::new();
        }
        let command = match self.mode {
            Mode::Normal => keymap.command(press),
            Mode::Text | Mode::Bpm(_) => {
                // Ctrl with Alt is AltGr, which writes.
                let Chord { ctrl, alt, .. } = press.chord;
                let typed = press.typed.filter(|_| !ctrl || alt);
                if let Some(typed) = typed.filter(|typed| !typed.is_control()) {
                    self.text(typed);
                    return Vec::new();
                }
                if press.chord.key == Key::Backspace {
                    self.erase();
                    return Vec::new();
                }
                self.command_while_typing(keymap, press)
            }
        };
        match command {
            Some(command) => self.command(command, press.repeat),
            // A key that ended a mode is still down. Its message stays.
            None if press.repeat => Vec::new(),
            None => {
                self.notice = None;
                let mut effects = Vec::new();
                if let Some(stop) = stops_without_command(press.chord.key) {
                    self.stop(stop, &mut effects);
                }
                effects
            }
        }
    }

    /// While typing only a few keys do something else, as in the original.
    /// Nobody expects a shortcut to change notes then.
    fn command_while_typing(&self, keymap: &Keymap, press: Press) -> Option<Command> {
        use Command::*;
        let Chord {
            key,
            shift,
            ctrl,
            alt,
            ..
        } = press.chord;
        let text = self.mode == Mode::Text;
        match key {
            Key::Enter if text => return Some(EditText),
            Key::Enter => return Some(EditBpm),
            Key::Left | Key::Right | Key::Up | Key::Down if !text || ctrl || alt => return None,
            Key::Left if !shift => return Some(PreviousNote),
            Key::Right if !shift => return Some(NextNote),
            Key::Up => return Some(if shift { GoToVoice1 } else { PreviousLine }),
            Key::Down => return Some(if shift { GoToVoice2 } else { NextLine }),
            _ => {}
        }
        let command = keymap.command(press);
        command.filter(|command| self.works_while_typing(*command))
    }

    fn works_while_typing(&self, command: Command) -> bool {
        use Command::*;
        let text = self.mode == Mode::Text;
        match command {
            Leave | Help => true,
            EditText | Save | SaveRelative | Undo | Redo => text,
            EditBpm => !text,
            _ => false,
        }
    }

    /// Whether the mouse does more than open the help. A number that is being
    /// typed is not in the chart yet, so nothing may drop it, as no key does.
    /// What is typed into a syllable is there already, and the mouse may end that.
    pub fn offers_notes(&self) -> bool {
        !matches!(self.mode, Mode::Bpm(_))
    }

    /// Whether a button or the wheel does anything now.
    pub fn offers(&self, command: Command) -> bool {
        self.offers_notes() || self.works_while_typing(command)
    }

    /// What is sung from now on belongs to nothing. The song goes on.
    pub fn end_recording(&mut self) {
        if let Some(playing) = &mut self.playing {
            playing.end_record();
        }
    }

    /// Something was typed or composed. Outside the typing modes it is a key
    /// that means nothing.
    pub fn text(&mut self, typed: char) {
        if typed.is_control() || self.dragging() {
            return;
        }
        self.notice = None;
        match &mut self.mode {
            Mode::Normal => self.end_recording(),
            Mode::Text => self.change_text(|text| text.push(typed)),
            Mode::Bpm(number) => {
                if typed.is_ascii_digit() || matches!(typed, ',' | '.') {
                    number.push(typed);
                }
            }
        }
    }

    fn erase(&mut self) {
        self.notice = None;
        match &mut self.mode {
            Mode::Normal => {}
            Mode::Text => self.change_text(|text| {
                text.pop();
            }),
            Mode::Bpm(number) => {
                number.pop();
            }
        }
    }

    /// What is typed into one syllable is one step.
    fn change_text(&mut self, change: impl FnOnce(&mut String)) {
        // An arrow that is still held begins a new step.
        self.last = None;
        self.history.record(&self.work);
        change(&mut self.work.note_mut().text);
    }

    /// The next change is a step of its own. Needless spaces of a line where
    /// something was typed go now, as in the original: before, the author may
    /// still be typing behind them.
    fn close_step(&mut self) {
        if self.mode == Mode::Text && self.history.changing(&self.work) {
            edit::clean_spaces(self.work.line_mut());
        }
        self.history.close(&self.work);
    }

    /// Whether the syllable that is typed stays the same one. Giving it up then
    /// needs everything that was typed until now.
    fn keeps_syllable(&self, command: Command) -> bool {
        use Command::*;
        self.mode == Mode::Text
            && match command {
                Leave | Help => true,
                GoToVoice1 | GoToVoice2 => !self.doc().is_duet(),
                _ => false,
            }
    }

    /// Run a command, from the keyboard, the mouse or the help. `repeat` says
    /// that its key is held down.
    pub fn command(&mut self, command: Command, repeat: bool) -> Vec<Effect> {
        // A held key does what was undone, but it does not fetch another chart.
        let fetches = command == Command::Redo && self.history.offers_next();
        if repeat && (!command.repeats() || fetches) {
            return Vec::new();
        }
        self.notice = None;
        let goes_on = self.dragging() || (repeat && self.last == Some(command));
        if !goes_on && !self.keeps_syllable(command) {
            self.close_step();
        }
        self.last = Some(command);
        self.end_recording();
        let mut effects = Vec::new();
        if let Err(notice) = self.run(command, &mut effects) {
            self.notice = Some(notice);
        }
        effects
    }

    /// Select a note with the mouse, if it [may](Self::offers_notes).
    pub fn select(&mut self, place: Place) -> Vec<Effect> {
        if !self.offers_notes() {
            return Vec::new();
        }
        self.notice = None;
        self.close_step();
        self.last = None;
        let mut effects = Vec::new();
        self.stop(Stop::Here, &mut effects);
        self.work.go_to(place);
        effects
    }

    /// The mouse takes the selected note. All commands until
    /// [`end_drag`](Self::end_drag) are one step.
    pub fn begin_drag(&mut self) {
        self.close_step();
        self.dragging = Some((None, 0));
    }

    pub fn dragging(&self) -> bool {
        self.dragging.is_some()
    }

    /// Where the pointer is now, the note is as if the key of this command had
    /// been pressed so often. Only that counts and not the detours before: a way
    /// back starts anew from the beginning, or the line breaks beside the note
    /// would remember how far it was away.
    pub fn drag(&mut self, command: Command, times: u64) -> Vec<Effect> {
        let Some((before, done)) = self.dragging else {
            return Vec::new();
        };
        let onward = before == Some(command) && done <= times;
        if !onward {
            self.put_back();
        }
        let mut effects = Vec::new();
        for _ in if onward { done } else { 0 }..times {
            let note = self.work.note().clone();
            effects.extend(self.command(command, false));
            // At a limit a key does nothing, however often it is pressed.
            if *self.work.note() == note {
                break;
            }
        }
        self.dragging = Some((Some(command), times));
        effects
    }

    /// The mouse lets the note go where it is.
    pub fn end_drag(&mut self) {
        self.history.close(&self.work);
        self.last = None;
        self.dragging = None;
    }

    /// Put the note back.
    pub fn cancel_drag(&mut self) {
        if self.dragging.take().is_some() {
            self.put_back();
            self.last = None;
        }
    }

    fn put_back(&mut self) {
        self.notice = None;
        if let Some(before) = self.history.cancel() {
            self.work = before;
        }
    }

    fn run(&mut self, command: Command, effects: &mut Vec<Effect>) -> Result<(), Notice> {
        use Command::*;
        if self.run_while_typing(command)? {
            return Ok(());
        }
        if let Some(stop) = stops(command) {
            let line_played = self.stop(stop, effects);
            // The first arrow only stops, so that the note that was heard can be
            // caught.
            if line_played && matches!(command, PreviousNote | NextNote) {
                return Ok(());
            }
        }
        match command {
            Open => {}
            Help => effects.push(Effect::OpenHelp),
            Leave => effects.push(Effect::AskToLeave {
                unsaved: self.unsaved(),
            }),
            Save => self.save(Layout::Absolute, false, effects),
            SaveRelative => {
                if self.doc().is_duet() {
                    return Err(Notice::RelativeInDuet);
                }
                let doc = self.doc();
                let medley = doc.medley_start_beat().or(doc.medley_end_beat()).is_some();
                if medley {
                    // The file will not have the tags, so the chart loses them
                    // as well, and undo brings them back.
                    self.history.record(&self.work);
                    self.work.doc.set_medley_start_beat(None);
                    self.work.doc.set_medley_end_beat(None);
                }
                self.save(Layout::Relative, medley, effects);
            }
            Reload => effects.push(Effect::Reload),
            Undo => self.work = self.history.undo(&self.work).ok_or(Notice::NothingToUndo)?,
            Redo => {
                let rescued = self.history.offers_next();
                self.work = self.history.redo(&self.work).ok_or(Notice::NothingToRedo)?;
                if rescued {
                    self.notice = Some(Notice::Recovered);
                }
            }
            VolumeUp | VolumeDown => {
                self.volume = match command {
                    VolumeUp => (self.volume + VOLUME_STEP).min(100),
                    _ => self.volume.saturating_sub(VOLUME_STEP),
                };
                self.notice = Some(Notice::Volume(self.volume));
                effects.push(Effect::SongVolume(f32::from(self.volume) / 100.0));
            }
            EditText => self.mode = Mode::Text,
            EditBpm => self.mode = Mode::Bpm(bpm_text(self.doc())),
            SingNote => {
                // Who sings needs the bar, which is behind the video.
                if let Some(playing) = &mut self.playing {
                    playing.close_video();
                }
                let silent = match self.mic {
                    MicState::Works => Notice::NothingSung,
                    broken => Notice::NoVoice(broken),
                };
                let sung = self.pitch.ok_or(silent)?;
                let mut after = self.work.clone();
                let note = after.note_mut();
                note.pitch = note_pitch(sung, note.pitch);
                self.take_over(after, effects);
            }
            GoToPreview | GoToMedleyStart | GoToMedleyEnd => {
                let (after, notice) = edit::run(&self.work, command, self.relative)?;
                self.stop(Stop::Here, effects);
                self.notice = notice;
                self.work = after;
            }
            _ if command.plays() => {
                let before = self.playing.as_ref();
                let work = &mut self.work;
                let playing = Playing::start(work, command, before, self.media, self.relative)?;
                if playing.records() {
                    self.track = Track::new(self.work.voice, playing.take().from_ms);
                    if self.mic != MicState::Works {
                        self.notice = Some(Notice::NoVoice(self.mic));
                    }
                }
                if playing.lacks_video() {
                    self.notice = Some(Notice::NoVideo);
                }
                effects.push(Effect::Play(playing.plan()));
                self.playing = Some(playing);
            }
            _ => {
                let (after, notice) = edit::run(&self.work, command, self.relative)?;
                if after.voice != self.work.voice {
                    // The voice that plays is gone with its duet.
                    self.stop(Stop::Here, effects);
                }
                self.notice = notice;
                self.take_over(after, effects);
            }
        }
        Ok(())
    }

    /// Commands with another meaning in the typing modes. Everything else ends
    /// the mode first; returns whether that is all.
    fn run_while_typing(&mut self, command: Command) -> Result<bool, Notice> {
        use Command::*;
        match (&self.mode, command) {
            (Mode::Normal, _) | (_, Help) | (Mode::Text, Undo | Redo) => return Ok(false),
            (Mode::Text, Leave) => {
                // Only the syllable that is being typed is given up.
                if let Some(before) = self.history.cancel() {
                    self.work = before;
                }
            }
            (
                Mode::Text,
                PreviousNote | NextNote | PreviousLine | NextLine | GoToVoice1 | GoToVoice2,
            ) => {
                self.work = edit::run(&self.work, command, self.relative)?.0;
                return Ok(true);
            }
            (Mode::Bpm(number), EditBpm) => {
                let number = number.clone();
                self.mode = Mode::Normal;
                self.apply_bpm(&number)?;
                return Ok(true);
            }
            (Mode::Text, EditText) | (Mode::Bpm(_), Leave) => {}
            _ => {
                self.mode = Mode::Normal;
                return Ok(false);
            }
        }
        self.mode = Mode::Normal;
        Ok(true)
    }

    fn apply_bpm(&mut self, number: &str) -> Result<(), Notice> {
        if number == bpm_text(self.doc()) {
            // The shown number may have fewer digits than the real one.
            return Ok(());
        }
        let bpm = number
            .replace(',', ".")
            .parse()
            .map_err(|_| Notice::BadBpm)?;
        let (after, _) = edit::convert_bpm(&self.work, bpm, None)?;
        // Nothing plays while a number is typed.
        self.take_over(after, &mut Vec::new());
        Ok(())
    }

    /// Continue with an edited chart, as an own step if it changed.
    fn take_over(&mut self, after: Work, effects: &mut Vec<Effect>) {
        if after.doc != self.work.doc {
            self.history.record(&self.work);
            if let Some(playing) = &mut self.playing {
                if playing.edited(&self.work, &after) {
                    effects.push(Effect::Change(playing.take().clone()));
                }
            }
        }
        self.work = after;
    }

    /// Stop what is playing. Returns whether that was more than a single note.
    fn stop(&mut self, stop: Stop, effects: &mut Vec<Effect>) -> bool {
        let Some(playing) = self.playing.take() else {
            return false;
        };
        effects.push(Effect::Stop);
        if stop == Stop::Home {
            playing.go_home(&mut self.work);
        }
        playing.range() != Range::Note
    }

    fn save(&mut self, layout: Layout, without_medley: bool, effects: &mut Vec<Effect>) {
        let doc = self.work.doc.clone();
        effects.push(Effect::Save(doc.to_bytes(layout)));
        self.saving.push_back(Saving {
            doc,
            layout,
            without_medley,
            rescued: self.work.rescued,
        });
    }
}

/// The BPM without needless digits, as the player types it.
fn bpm_text(doc: &ChartDoc) -> String {
    number(doc.bpm())
}

/// A number of the header as it is shown and typed: with all digits that
/// matter, or two different values would look the same.
pub(super) fn number(value: f64) -> String {
    let text = format!("{value:.6}");
    let short = text.trim_end_matches('0').trim_end_matches('.');
    if short == "-0" { "0" } else { short }.to_string()
}
