//! The page that makes a chart from a MIDI file: find the file, choose the part
//! with the melody and the one with the lyrics, listen, save. Files, sound and
//! the song list belong to the application.

use crate::inks::good;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rsing_format::midi::{Conversion, MidiError, MidiFile, Selection};
use rsing_render::*;

use crate::chart_check::{bpm_text, heading};
use crate::i18n::{message, numbered, tr};
use crate::pointer::{Action, HitRegion};
use crate::starlight::panel;
use crate::stats::Canvas;
use crate::viewport_scale;

/// Rows of files or parts that are seen at once.
const ROWS: usize = 11;
/// No title is longer, but a cat may sit on the keyboard.
const MAX_LETTERS: usize = 120;
/// Extensions of MIDI files, in lower case.
pub const EXTENSIONS: [&str; 3] = ["mid", "midi", "kar"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Back,
    /// A row of the list of files.
    File(usize),
    Artist,
    Title,
    /// Whether the notes or the lyrics of a part are used.
    Notes(usize),
    Lyrics(usize),
    /// Play one part alone, or stop it.
    Hear(usize),
    /// Play the melody of the chart, or stop it.
    Listen,
    Save,
}

/// What the application has to do.
#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    None,
    Leave,
    /// An empty path stands for the places where one can begin.
    ReadFolder(PathBuf),
    ReadFile(PathBuf),
    /// Tones as start, end and MIDI pitch, in milliseconds.
    Play(Vec<[f64; 3]>),
    Stop,
    Save,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    First,
    Last,
    Enter,
    Backspace,
    Escape,
    Letter(char),
}

/// A folder or a MIDI file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub folder: bool,
}

/// Whether the file name says that this is a MIDI file.
pub fn is_midi(path: &Path) -> bool {
    let extension = path.extension().and_then(|e| e.to_str());
    extension.is_some_and(|e| EXTENSIONS.contains(&e.to_lowercase().as_str()))
}

/// Folders first, both by name. Whatever is hidden or something else is left out.
pub fn listed(mut entries: Vec<Entry>) -> Vec<Entry> {
    entries.retain(|entry| {
        !entry.name.starts_with('.') && (entry.folder || is_midi(Path::new(&entry.name)))
    });
    entries.sort_by_cached_key(|entry| (!entry.folder, entry.name.to_lowercase()));
    entries
}

#[derive(Default)]
struct Files {
    /// Empty while the places are shown: the disks and the folders of the user.
    folder: PathBuf,
    /// `None` while the folder is read.
    entries: Option<Vec<Entry>>,
    cursor: usize,
    failed: bool,
}

struct Parts {
    path: PathBuf,
    file: Arc<MidiFile>,
    selection: Selection,
    chart: Option<Conversion>,
    title: String,
    artist: String,
    focus: Target,
    /// The part that is heard, or `None` for the whole melody.
    playing: Option<Option<usize>>,
    /// The first part that is seen.
    top: usize,
}

/// What was done, or what went wrong. Already translated.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub bad: bool,
}

#[derive(Default)]
pub struct Converter {
    files: Files,
    parts: Option<Parts>,
    /// The file that is being read.
    reading: Option<PathBuf>,
    pub notice: Option<Notice>,
}

/// Artist and title of a file that is called "Artist - Title".
fn names_of(path: &Path, file: &MidiFile) -> (String, String) {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let (artist, title) = match stem.split_once(" - ") {
        Some((artist, title)) => (artist.trim(), title.trim()),
        None => ("", stem.trim()),
    };
    let named = |own: &Option<String>, other: &str| {
        let own = own.as_deref().map(str::trim).filter(|own| !own.is_empty());
        let name = own.unwrap_or(other).replace(char::is_control, " ");
        name.chars().take(MAX_LETTERS).collect::<String>()
    };
    if artist.is_empty() {
        (named(&file.artist, artist), named(&file.title, title))
    } else {
        // Whoever names a file like this has thought about it.
        (artist.to_string(), title.to_string())
    }
}

pub fn midi_error(error: MidiError) -> &'static str {
    match error {
        MidiError::NoMidi => "This is no MIDI file.",
        MidiError::Format2 => "This kind of MIDI file holds separate pieces and cannot be used.",
        MidiError::Empty => "The MIDI file has neither notes nor lyrics.",
        MidiError::TooBig => "The MIDI file is too large.",
    }
}

impl Converter {
    /// Begin with the files of this folder.
    pub fn in_folder(folder: PathBuf) -> (Self, Effect) {
        let mut converter = Self::default();
        let effect = converter.enter_folder(folder);
        (converter, effect)
    }

    /// Begin with this file. Its folder is there to go back to.
    pub fn with_file(path: PathBuf) -> (Self, Effect) {
        let mut converter = Self::default();
        converter.files.folder = path.parent().map(PathBuf::from).unwrap_or_default();
        let effect = converter.read(path);
        (converter, effect)
    }

    fn enter_folder(&mut self, folder: PathBuf) -> Effect {
        self.files = Files {
            folder: folder.clone(),
            ..Files::default()
        };
        Effect::ReadFolder(folder)
    }

    fn read(&mut self, path: PathBuf) -> Effect {
        self.notice = None;
        self.reading = Some(path.clone());
        Effect::ReadFile(path)
    }

    /// The content of a folder, or `None` if it cannot be read. An answer that
    /// comes late is for a folder that nobody looks at any more.
    pub fn show_folder(&mut self, folder: &Path, entries: Option<Vec<Entry>>) {
        if folder != self.files.folder || self.files.entries.is_some() {
            return;
        }
        self.files.failed = entries.is_none();
        self.files.entries = Some(listed(entries.unwrap_or_default()));
    }

    /// A file that was read, or why it was not, already translated.
    pub fn show_file(&mut self, path: &Path, file: Result<MidiFile, String>) -> Effect {
        if self.reading.as_deref() != Some(path) {
            return Effect::None;
        }
        self.reading = None;
        match file {
            Ok(file) => {
                let selection = file.suggest();
                let (artist, title) = names_of(path, &file);
                let first = selection.notes.iter().position(|chosen| *chosen);
                let mut parts = Parts {
                    path: path.to_path_buf(),
                    chart: file.convert(&selection),
                    file: Arc::new(file),
                    selection,
                    title,
                    artist,
                    focus: Target::Notes(first.unwrap_or(0)),
                    playing: None,
                    top: 0,
                };
                parts.follow();
                if parts.file.damaged {
                    self.notice = Some(Notice {
                        text: tr("The file is damaged. Only a part of it could be read.").into(),
                        bad: true,
                    });
                }
                self.parts = Some(parts);
                Effect::None
            }
            Err(text) => {
                self.notice = Some(Notice { text, bad: true });
                self.back_to_files()
            }
        }
    }

    /// The folder of the file, unless it is shown already.
    fn back_to_files(&mut self) -> Effect {
        if self.files.entries.is_some() {
            return Effect::None;
        }
        self.enter_folder(self.files.folder.clone())
    }

    /// The chart to save: the MIDI file, title, artist and the notes.
    pub fn chart(&self) -> Option<(&Path, &str, &str, &Conversion)> {
        let parts = self.parts.as_ref()?;
        let chart = parts.chart.as_ref()?;
        Some((&parts.path, &parts.title, &parts.artist, chart))
    }

    /// The tones have ended or were stopped.
    pub fn silent(&mut self) {
        if let Some(parts) = &mut self.parts {
            parts.playing = None;
        }
    }

    /// Whether something should be heard now.
    pub fn plays(&self) -> bool {
        self.parts
            .as_ref()
            .is_some_and(|parts| parts.playing.is_some())
    }

    /// Whether letters go into the title or the artist.
    pub fn writes(&self) -> bool {
        self.typing_text().is_some()
    }

    /// The name that the on-screen keyboard edits.
    pub fn typing_text(&self) -> Option<&str> {
        let parts = self.parts.as_ref()?;
        match parts.focus {
            Target::Title => Some(&parts.title),
            Target::Artist => Some(&parts.artist),
            _ => None,
        }
    }

    pub fn input(&mut self, input: Input) -> Effect {
        if self.reading.is_some() {
            return match input {
                Input::Escape | Input::Backspace => {
                    self.reading = None;
                    self.back_to_files()
                }
                _ => Effect::None,
            };
        }
        match &mut self.parts {
            None => self.files_input(input),
            Some(parts) => {
                match input {
                    Input::Escape => return self.target(Target::Back),
                    Input::Enter => {
                        let focus = parts.focus;
                        return self.target(focus);
                    }
                    Input::Letter(' ') if !parts.writes() => {
                        let focus = parts.focus;
                        return self.target(focus);
                    }
                    Input::Letter(letter) => parts.write(letter),
                    Input::Backspace => {
                        if let Some(text) = parts.text() {
                            text.pop();
                        }
                    }
                    Input::Up => parts.step(-1),
                    Input::Down => parts.step(1),
                    Input::PageUp => parts.step(-(ROWS as i32)),
                    Input::PageDown => parts.step(ROWS as i32),
                    Input::First => parts.step(i32::MIN),
                    Input::Last => parts.step(i32::MAX),
                    Input::Left => parts.aside(-1),
                    Input::Right => parts.aside(1),
                }
                Effect::None
            }
        }
    }

    fn files_input(&mut self, input: Input) -> Effect {
        let files = &mut self.files;
        let last = files.entries.as_ref().map_or(0, Vec::len).saturating_sub(1);
        let to = match input {
            Input::Up => files.cursor.saturating_sub(1),
            Input::Down => files.cursor + 1,
            Input::PageUp => files.cursor.saturating_sub(ROWS),
            Input::PageDown => files.cursor + ROWS,
            Input::First => 0,
            Input::Last => last,
            Input::Enter | Input::Right => {
                let entry = Target::File(files.cursor);
                return self.target(entry);
            }
            Input::Backspace | Input::Left => return self.leave_folder(),
            Input::Escape => return Effect::Leave,
            Input::Letter(letter) => {
                // The next name that begins with it.
                let entries = files.entries.as_deref().unwrap_or_default();
                let begins = |i: &usize| {
                    let first = entries[*i].name.chars().next();
                    first.is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
                };
                let after = (files.cursor + 1).min(entries.len());
                let mut order = (after..entries.len()).chain(0..after);
                order.find(begins).unwrap_or(files.cursor)
            }
        };
        files.cursor = to.min(last);
        Effect::None
    }

    /// Above the topmost folder are the places, so that one gets to another disk.
    fn leave_folder(&mut self) -> Effect {
        if self.files.folder.as_os_str().is_empty() {
            return Effect::None;
        }
        let above = self.files.folder.parent().map(Path::to_path_buf);
        self.notice = None;
        self.enter_folder(above.unwrap_or_default())
    }

    /// The wheel of the mouse.
    pub fn wheel(&mut self, steps: i32) {
        match &mut self.parts {
            None => {
                let input = if steps < 0 { Input::Up } else { Input::Down };
                for _ in 0..steps.unsigned_abs().min(20) {
                    self.files_input(input);
                }
            }
            Some(parts) => {
                let last = parts.file.parts.len().saturating_sub(ROWS) as i64;
                parts.top = (parts.top as i64 + i64::from(steps)).clamp(0, last) as usize;
            }
        }
    }

    /// A click, or Enter on what has the focus.
    pub fn target(&mut self, target: Target) -> Effect {
        if let Target::File(index) = target {
            let entries = self.files.entries.as_deref().unwrap_or_default();
            let Some(entry) = entries.get(index).cloned() else {
                return Effect::None;
            };
            self.files.cursor = index;
            if self.parts.is_some() || self.reading.is_some() {
                return Effect::None;
            }
            if entry.folder {
                self.notice = None;
                return self.enter_folder(entry.path);
            }
            return self.read(entry.path);
        }
        let Some(parts) = &mut self.parts else {
            return match target {
                Target::Back if self.reading.is_some() => self.input(Input::Escape),
                Target::Back => Effect::Leave,
                _ => Effect::None,
            };
        };
        if target != Target::Back {
            parts.focus = target;
        }
        match target {
            Target::Back => {
                self.parts = None;
                self.notice = None;
                match self.back_to_files() {
                    // The caller ends the sound whenever the parts are left.
                    Effect::None => Effect::Stop,
                    reading => reading,
                }
            }
            Target::Notes(part) => {
                parts.toggle(part, true);
                self.notice = None;
                self.replay()
            }
            Target::Lyrics(part) => {
                parts.toggle(part, false);
                self.notice = None;
                Effect::None
            }
            Target::Hear(part) => parts.play(Some(part)),
            Target::Listen => parts.play(None),
            Target::Save if parts.chart.is_some() => Effect::Save,
            Target::Save | Target::Title | Target::Artist | Target::File(_) => Effect::None,
        }
    }

    /// The melody has changed; what is heard shall not be the old one.
    fn replay(&mut self) -> Effect {
        match self.parts.as_mut().and_then(|parts| parts.playing.take()) {
            Some(_) => Effect::Stop,
            None => Effect::None,
        }
    }
}

impl Parts {
    fn writes(&self) -> bool {
        matches!(self.focus, Target::Title | Target::Artist)
    }

    fn text(&mut self) -> Option<&mut String> {
        match self.focus {
            Target::Title => Some(&mut self.title),
            Target::Artist => Some(&mut self.artist),
            _ => None,
        }
    }

    fn write(&mut self, letter: char) {
        if let Some(text) = self.text() {
            if !letter.is_control() && text.chars().count() < MAX_LETTERS {
                text.push(letter);
            }
        }
    }

    /// The row and the column of the focus: names, the parts, and the buttons.
    fn at(&self) -> (usize, usize) {
        let buttons = self.file.parts.len() + 1;
        match self.focus {
            Target::Artist | Target::File(_) => (0, 0),
            Target::Title => (0, 1),
            Target::Notes(part) => (part + 1, 0),
            Target::Lyrics(part) => (part + 1, 1),
            Target::Hear(part) => (part + 1, 2),
            Target::Listen => (buttons, 0),
            Target::Save => (buttons, 1),
            Target::Back => (buttons, 2),
        }
    }

    fn focus_on(&mut self, row: usize, column: usize) {
        let buttons = self.file.parts.len() + 1;
        let row = row.min(buttons);
        self.focus = if row == 0 {
            [Target::Artist, Target::Title][column.min(1)]
        } else if row == buttons && self.chart.is_none() {
            // Until a melody is selected, Listen and Save have no buttons.
            Target::Back
        } else if row == buttons {
            [Target::Listen, Target::Save, Target::Back][column.min(2)]
        } else {
            let part = row - 1;
            let track = &self.file.parts[part];
            if track.notes.is_empty() {
                Target::Lyrics(part)
            } else if track.lyrics.is_empty() {
                // Skip the empty middle column in the direction of travel.
                let hear = column >= 2 || (column == 1 && self.focus == Target::Notes(part));
                if hear {
                    Target::Hear(part)
                } else {
                    Target::Notes(part)
                }
            } else {
                [
                    Target::Notes(part),
                    Target::Lyrics(part),
                    Target::Hear(part),
                ][column.min(2)]
            }
        };
        self.follow();
    }

    fn step(&mut self, rows: i32) {
        let (row, column) = self.at();
        let row = (row as i64 + i64::from(rows)).max(0) as usize;
        self.focus_on(row, column);
    }

    fn aside(&mut self, columns: i32) {
        let (row, column) = self.at();
        let column = (column as i64 + i64::from(columns)).max(0) as usize;
        self.focus_on(row, column);
    }

    /// Scroll to the part with the focus.
    fn follow(&mut self) {
        let (row, _) = self.at();
        if let Some(part) = row.checked_sub(1).filter(|p| *p < self.file.parts.len()) {
            let first = (part + 1).saturating_sub(ROWS);
            self.top = self.top.clamp(first, part);
        }
    }

    fn toggle(&mut self, part: usize, notes: bool) {
        let Some(own) = self.file.parts.get(part) else {
            return;
        };
        let (marks, empty) = if notes {
            (&mut self.selection.notes, own.notes.is_empty())
        } else {
            (&mut self.selection.lyrics, own.lyrics.is_empty())
        };
        if let Some(mark) = marks.get_mut(part).filter(|_| !empty) {
            *mark = !*mark;
            self.chart = self.file.convert(&self.selection);
        }
    }

    /// Play a part or the chart. What plays already is stopped.
    fn play(&mut self, part: Option<usize>) -> Effect {
        if self.playing.take() == Some(part) {
            return Effect::Stop;
        }
        let tones: Vec<[f64; 3]> = match part {
            Some(part) => {
                let Some(part) = self.file.parts.get(part) else {
                    return Effect::Stop;
                };
                let tone = |note: &rsing_format::midi::MidiNote| {
                    let time = [note.start, note.end].map(|tick| self.file.ms(tick));
                    [time[0], time[1], f64::from(note.key)]
                };
                part.notes.iter().map(tone).collect()
            }
            None => self.chart.as_ref().map(tones).unwrap_or_default(),
        };
        if tones.is_empty() {
            return Effect::Stop;
        }
        self.playing = Some(part);
        Effect::Play(tones)
    }
}

fn tones(chart: &Conversion) -> Vec<[f64; 3]> {
    let tone = |note: &rsing_format::EditNote| {
        let end = chart.ms(note.start + note.length);
        [chart.ms(note.start), end, f64::from(note.pitch + 60)]
    };
    chart.notes().map(tone).collect()
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    converter: &Converter,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = viewport_scale(w, h);
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits,
        scale: s,
        left: (w - 1280.0 * s) / 2.0,
    };
    let title = tr("Song from a MIDI file");
    match &converter.parts {
        Some(parts) => {
            let file = parts.path.file_name().unwrap_or_default();
            heading(&mut c, title, &file.to_string_lossy());
            draw_parts(&mut c, parts);
        }
        None => {
            let folder = &converter.files.folder;
            let folder = if folder.as_os_str().is_empty() {
                tr("Where shall we look?").to_string()
            } else {
                folder.display().to_string()
            };
            heading(&mut c, title, &folder);
            draw_files(&mut c, converter);
        }
    }
    if let Some(notice) = &converter.notice {
        let color = if notice.bad { DANGER } else { good() };
        c.label(&notice.text, 60.0, 690.0, 17.0, 1160.0, color);
    }
}

fn draw_files(c: &mut Canvas<'_>, converter: &Converter) {
    let s = c.scale;
    let files = &converter.files;
    let whole = c.rect(60.0, 134.0, 1160.0, 490.0);
    panel(c.list, whole, s, ACCENT);
    let entries = files.entries.as_deref().unwrap_or_default();
    let nothing = match &files.entries {
        _ if converter.reading.is_some() => Some("Reading the file…"),
        None => Some("Reading the folder…"),
        Some(_) if files.failed => Some("This folder cannot be read."),
        Some(entries) if entries.is_empty() => Some("There are no MIDI files and folders here."),
        Some(_) => None,
    };
    if let Some(text) = nothing {
        c.label(tr(text), 90.0, 160.0, 20.0, 1100.0, TEXT_DIM);
    } else {
        let top = files.cursor.saturating_sub(ROWS / 2);
        let top = top.min(entries.len().saturating_sub(ROWS));
        for (i, entry) in entries.iter().enumerate().skip(top).take(ROWS) {
            let y = 148.0 + (i - top) as f32 * 42.0;
            let row = c.rect(76.0, y, 1128.0, 38.0);
            let action = Action::Converter(Target::File(i));
            let selected = i == files.cursor;
            if selected {
                crate::motion::mark_focus(action, row, 9.0 * s);
            }
            let fill = if selected { SURFACE_SOFT } else { SURFACE };
            c.list.rrect(row.x, row.y, row.w, row.h, 9.0 * s, fill);
            c.hits.push(HitRegion::new(row, action).rounded(9.0 * s));
            let icon = if entry.folder {
                "arrow_right"
            } else {
                "music_note"
            };
            let place = c.rect(90.0, y + 10.0, 18.0, 18.0);
            draw_icon(
                c.list,
                icon,
                place,
                if selected { ACCENT } else { TEXT_DIM },
            );
            c.label(&entry.name, 124.0, y + 7.0, 18.0, 1060.0, TEXT);
        }
    }
    let back = Action::Converter(Target::Back);
    c.button(tr("Back"), [60.0, 640.0, 200.0, 40.0], back, false);
    let open = crate::pad::hint_with(
        "Enter = open   Backspace = folder above   Esc = back",
        &[("Backspace", &[PadSign::West])],
    );
    let scroll = crate::pad::hint("Up/Down = scroll   PgUp/PgDn = page");
    let hint = format!("{scroll}   {open}");
    c.label(&hint, 290.0, 650.0, 15.0, 930.0, TEXT_MUTED);
}

fn draw_parts(c: &mut Canvas<'_>, parts: &Parts) {
    let s = c.scale;
    for (target, name, value, x) in [
        (Target::Artist, "Artist", &parts.artist, 60.0),
        (Target::Title, "Title", &parts.title, 650.0),
    ] {
        let action = Action::Converter(target);
        let place = c.rect(x, 126.0, 570.0, 42.0);
        let focus = parts.focus == target;
        if focus {
            crate::motion::mark_focus(action, place, 8.0 * s);
        }
        c.list
            .rrect(place.x, place.y, place.w, place.h, 8.0 * s, SURFACE);
        let border = if focus { ACCENT } else { PANEL_BORDER };
        c.list
            .rrect_stroke(place.x, place.y, place.w, place.h, 8.0 * s, s, border);
        let label = if focus && crate::pad::active() {
            crate::pad::caption("Type", tr(name))
        } else {
            tr(name).to_string()
        };
        c.label(&label, x + 14.0, 138.0, 14.0, 90.0, TEXT_DIM);
        let shown = if focus {
            format!("{value}|")
        } else {
            value.clone()
        };
        c.label(&shown, x + 110.0, 135.0, 18.0, 446.0, TEXT);
        c.hits.push(HitRegion::new(place, action).rounded(8.0 * s));
    }
    let whole = c.rect(60.0, 180.0, 1160.0, 402.0);
    panel(c.list, whole, s, ACCENT);
    for (name, x, width) in [
        ("Track", 80.0, 300.0),
        ("Notes", 390.0, 130.0),
        ("Sung lyrics", 530.0, 380.0),
        ("Listening", 1080.0, 130.0),
    ] {
        c.label(tr(name), x, 188.0, 14.0, width, TEXT_DIM);
    }
    let shown = parts.file.parts.iter().enumerate();
    for (i, part) in shown.skip(parts.top).take(ROWS) {
        let y = 210.0 + (i - parts.top) as f32 * 33.0;
        let mut name = numbered("Track {n}", part.track + 1);
        if part.drums() {
            name = format!("{name} · {}", tr("Drums"));
        } else if let Some(channel) = part.channel {
            name = format!("{name} · {}", numbered("Channel {n}", channel as usize + 1));
        }
        if !part.name.is_empty() {
            name = format!("{} · {name}", part.name);
        }
        c.label(&name, 80.0, y + 5.0, 16.0, 300.0, TEXT);
        let count = part.notes.len().to_string();
        let notes = (
            Target::Notes(i),
            390.0,
            130.0,
            count,
            !part.notes.is_empty(),
        );
        let lyrics = part.excerpt(60);
        let words = (
            Target::Lyrics(i),
            530.0,
            540.0,
            lyrics,
            !part.lyrics.is_empty(),
        );
        for (target, x, width, value, usable) in [notes, words] {
            let on = match target {
                Target::Notes(i) => parts.selection.notes.get(i),
                _ => parts.selection.lyrics.get(i),
            };
            let on = on.copied().unwrap_or(false);
            draw_box(c, parts, target, [x, y, width, 29.0], &value, usable, on);
        }
        let playing = parts.playing == Some(Some(i));
        let label = tr(if playing { "Stop" } else { "Play" });
        let action = Action::Converter(Target::Hear(i));
        let focus = parts.focus == Target::Hear(i);
        if !part.notes.is_empty() {
            c.button(label, [1080.0, y, 124.0, 29.0], action, focus);
        }
    }
    draw_chart(c, parts);
}

/// A mark that can be set, with what it stands for.
fn draw_box(
    c: &mut Canvas<'_>,
    parts: &Parts,
    target: Target,
    [x, y, w, h]: [f32; 4],
    value: &str,
    usable: bool,
    on: bool,
) {
    let s = c.scale;
    let action = Action::Converter(target);
    let place = c.rect(x, y, w, h);
    if parts.focus == target {
        crate::motion::mark_focus(action, place, 7.0 * s);
        c.list
            .rrect_stroke(place.x, place.y, place.w, place.h, 7.0 * s, s, ACCENT);
    }
    if !usable {
        c.label("–", x + 9.0, y + 5.0, 16.0, 30.0, TEXT_MUTED);
        return;
    }
    let mark = c.rect(x + 7.0, y + 6.0, 17.0, 17.0);
    if on {
        c.list
            .rrect(mark.x, mark.y, mark.w, mark.h, 4.0 * s, ACCENT);
        draw_icon(c.list, "check", mark, SCRIM);
    } else {
        c.list
            .rrect_stroke(mark.x, mark.y, mark.w, mark.h, 4.0 * s, s, TEXT_DIM);
    }
    let ink = if on { TEXT } else { TEXT_DIM };
    c.label(value, x + 34.0, y + 5.0, 16.0, w - 42.0, ink);
    c.hits.push(HitRegion::new(place, action).rounded(7.0 * s));
}

/// What the choice makes, and the buttons.
fn draw_chart(c: &mut Canvas<'_>, parts: &Parts) {
    let text = match &parts.chart {
        None => tr("Choose the part with the melody.").to_string(),
        Some(chart) => {
            let mut text = message(
                "BPM {bpm} · GAP {gap} ms · lines: {lines} · notes: {notes}",
                &[
                    ("bpm", bpm_text(chart.bpm)),
                    ("gap", format!("{:.0}", chart.gap_ms)),
                    ("lines", chart.lines.len().to_string()),
                    ("notes", chart.notes().count().to_string()),
                ],
            );
            for (count, source) in [
                (chart.silent, "notes without a syllable: {n}"),
                (chart.lost, "syllables without a note: {n}"),
            ] {
                if count > 0 {
                    text = format!("{text} · {}", numbered(source, count));
                }
            }
            text
        }
    };
    c.label(&text, 60.0, 594.0, 17.0, 1160.0, TEXT_DIM);
    let playing = parts.playing == Some(None);
    let listen = tr(if playing { "Stop" } else { "Play the melody" });
    let ready = parts.chart.is_some();
    for (target, name, x, width) in [
        (Target::Listen, listen, 60.0, 300.0),
        (Target::Save, tr("Save as a song"), 376.0, 300.0),
        (Target::Back, tr("Back"), 692.0, 200.0),
    ] {
        if ready || target == Target::Back {
            let action = Action::Converter(target);
            let place = [x, 634.0, width, 44.0];
            let focus = parts.focus == target;
            let name = match target {
                Target::Back => crate::pad::caption("Esc", name),
                _ if focus => crate::pad::caption("Enter", name),
                _ => name.into(),
            };
            c.button(&name, place, action, focus);
        }
    }
    let hint = crate::pad::hint("Arrows = move   Enter = select   Esc = back");
    c.label(&hint, 908.0, 647.0, 14.0, 310.0, TEXT_DIM);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(events: &[u8]) -> Vec<u8> {
        let mut chunk = b"MTrk".to_vec();
        chunk.extend((events.len() as u32 + 4).to_be_bytes());
        chunk.extend(events);
        chunk.extend([0, 0xFF, 0x2F, 0]);
        chunk
    }

    /// A file with one track: three notes with syllables, and a track without
    /// lyrics.
    fn midi() -> Vec<u8> {
        let mut sung = Vec::new();
        for (i, syllable) in [b"la ", b"lo ", b"lu "].iter().enumerate() {
            sung.extend([0, 0xFF, 0x05, 3]);
            sung.extend(*syllable);
            sung.extend([0, 0x90, 60 + i as u8, 90, 96, 0x80, 60 + i as u8, 0]);
        }
        let mut file = b"MThd\0\0\0\x06\0\x01\0\x02\0\x60".to_vec();
        file.extend(track(&sung));
        file.extend(track(&[0, 0x91, 40, 90, 96, 0x81, 40, 0]));
        file
    }

    fn opened() -> Converter {
        let path = PathBuf::from("/music/Some Band - A Song.mid");
        let (mut converter, effect) = Converter::with_file(path.clone());
        assert_eq!(effect, Effect::ReadFile(path.clone()));
        let file = MidiFile::parse(&midi()).unwrap();
        assert_eq!(converter.show_file(&path, Ok(file)), Effect::None);
        converter
    }

    fn entry(name: &str, folder: bool) -> Entry {
        Entry {
            name: name.into(),
            path: Path::new("/music").join(name),
            folder,
        }
    }

    #[test]
    fn a_folder_shows_its_folders_and_midi_files_and_nothing_else() {
        let names = ["b.mid", "a.KAR", "song.txt", ".hidden.mid"];
        let mut entries: Vec<_> = names.map(|name| entry(name, false)).into();
        entries.extend([entry("Zoo", true), entry(".git", true)]);
        let listed: Vec<_> = listed(entries).into_iter().map(|e| e.name).collect();
        assert_eq!(listed, ["Zoo", "a.KAR", "b.mid"]);
    }

    #[test]
    fn keys_walk_through_folders_and_open_a_file() {
        let (mut converter, _) = Converter::in_folder("/music".into());
        let old = Some(vec![entry("late.mid", false)]);
        converter.show_folder(Path::new("/other"), old);
        assert!(converter.files.entries.is_none(), "the answer for another");
        let entries = vec![
            entry("a.mid", false),
            entry("Sub", true),
            entry("b.mid", false),
        ];
        converter.show_folder(Path::new("/music"), Some(entries));
        assert_eq!(
            converter.input(Input::Enter),
            Effect::ReadFolder("/music/Sub".into())
        );
        assert_eq!(
            converter.input(Input::Backspace),
            Effect::ReadFolder("/music".into())
        );
        let entries = vec![entry("a.mid", false), entry("b.mid", false)];
        converter.show_folder(Path::new("/music"), Some(entries));
        converter.input(Input::Letter('B'));
        assert_eq!(
            converter.input(Input::Enter),
            Effect::ReadFile("/music/b.mid".into())
        );
        let error = "This is no MIDI file.".to_string();
        converter.show_file(Path::new("/music/b.mid"), Err(error));
        assert!(converter.notice.as_ref().unwrap().bad);
        assert_eq!(converter.input(Input::Escape), Effect::Leave);
    }

    #[test]
    fn the_file_name_gives_artist_and_title() {
        let converter = opened();
        let (_, title, artist, chart) = converter.chart().unwrap();
        assert_eq!((artist, title), ("Some Band", "A Song"));
        assert_eq!(chart.notes().count(), 3);
        let text: Vec<_> = chart.notes().map(|note| note.text.trim()).collect();
        assert_eq!(text, ["la", "lo", "lu"]);
    }

    #[test]
    fn letters_write_only_into_the_names() {
        let mut converter = opened();
        assert!(!converter.writes());
        converter.input(Input::First);
        assert!(converter.writes());
        converter.input(Input::Letter(' '));
        converter.input(Input::Letter('é'));
        assert_eq!(converter.chart().unwrap().2, "Some Band é");
        converter.input(Input::Backspace);
        converter.input(Input::Right);
        converter.input(Input::Letter('!'));
        let (_, title, artist, _) = converter.chart().unwrap();
        assert_eq!((artist, title), ("Some Band ", "A Song!"));
    }

    #[test]
    fn marks_change_the_chart_and_the_same_button_stops_what_it_plays() {
        let mut converter = opened();
        let Effect::Play(whole) = converter.target(Target::Listen) else {
            panic!("no sound");
        };
        let pitches: Vec<_> = whole.iter().map(|tone| tone[2]).collect();
        assert_eq!(pitches, [60.0, 61.0, 62.0]);
        assert!(whole.iter().all(|tone| tone[0] < tone[1]));
        assert_eq!(converter.target(Target::Listen), Effect::Stop);
        let Effect::Play(part) = converter.target(Target::Hear(1)) else {
            panic!("no sound");
        };
        assert_eq!(part[0][2], 40.0);
        // The melody is another one now, so nothing old goes on.
        assert_eq!(converter.target(Target::Notes(0)), Effect::Stop);
        assert!(converter.chart().is_none(), "no part with notes is left");
        assert_eq!(converter.target(Target::Save), Effect::None);
        converter.target(Target::Notes(1));
        assert_eq!(converter.chart().unwrap().3.notes().count(), 1);
        assert_eq!(converter.target(Target::Save), Effect::Save);
        // It has no lyrics, so there is nothing to mark.
        converter.target(Target::Lyrics(1));
        let parts = converter.parts.as_ref().unwrap();
        assert!(!parts.selection.lyrics[1]);
    }

    #[test]
    fn the_focus_goes_from_the_names_over_the_parts_to_the_buttons() {
        let mut converter = opened();
        let focus = |c: &Converter| c.parts.as_ref().unwrap().focus;
        converter.input(Input::First);
        assert_eq!(focus(&converter), Target::Artist);
        converter.input(Input::Down);
        converter.input(Input::Right);
        converter.input(Input::Right);
        converter.input(Input::Right);
        assert_eq!(focus(&converter), Target::Hear(0));
        converter.input(Input::Down);
        converter.input(Input::Down);
        assert_eq!(focus(&converter), Target::Back);
        converter.input(Input::Left);
        assert_eq!(focus(&converter), Target::Save);
        converter.input(Input::Last);
        assert_eq!(focus(&converter), Target::Save);
    }

    #[test]
    fn the_controller_skips_empty_columns_and_missing_buttons() {
        let mut converter = opened();
        let focus = |c: &Converter| c.parts.as_ref().unwrap().focus;
        converter.target(Target::Notes(0));
        assert!(converter.chart().is_none());
        converter.input(Input::Last);
        assert_eq!(focus(&converter), Target::Back);
        converter.input(Input::Left);
        assert_eq!(focus(&converter), Target::Back);
        converter.input(Input::Up);
        assert_eq!(focus(&converter), Target::Hear(1));
        converter.input(Input::Left);
        assert_eq!(focus(&converter), Target::Notes(1));
        converter.input(Input::Right);
        assert_eq!(focus(&converter), Target::Hear(1));
    }

    #[test]
    fn a_part_without_notes_has_nothing_to_hear() {
        let mut converter = opened();
        let words = track(&[0, 0xFF, 0x05, 2, b'l', b'a']);
        let mut file = midi();
        file[11] = 3;
        file.extend(words);
        let file = MidiFile::parse(&file).unwrap();
        assert!(file.parts[2].notes.is_empty());
        converter.parts.as_mut().unwrap().file = Arc::new(file);
        let focus = |c: &Converter| c.parts.as_ref().unwrap().focus;
        converter.parts.as_mut().unwrap().focus = Target::Hear(1);
        converter.input(Input::Down);
        assert_eq!(focus(&converter), Target::Lyrics(2));
        converter.input(Input::Right);
        assert_eq!(focus(&converter), Target::Lyrics(2));
    }

    #[test]
    fn above_the_topmost_folder_are_the_places() {
        let (mut converter, _) = Converter::in_folder("/music".into());
        let root = Effect::ReadFolder("/".into());
        assert_eq!(converter.input(Input::Backspace), root);
        let places = Effect::ReadFolder(PathBuf::new());
        assert_eq!(converter.input(Input::Backspace), places);
        assert_eq!(converter.input(Input::Backspace), Effect::None);
        let disk = Entry {
            name: "/Volumes/Disk".into(),
            path: "/Volumes/Disk".into(),
            folder: true,
        };
        converter.show_folder(Path::new(""), Some(vec![disk]));
        let open = Effect::ReadFolder("/Volumes/Disk".into());
        assert_eq!(converter.input(Input::Enter), open);
    }

    #[test]
    fn leaving_the_parts_shows_the_folder_of_the_file() {
        let mut converter = opened();
        assert_eq!(
            converter.input(Input::Escape),
            Effect::ReadFolder("/music".into())
        );
        assert!(converter.chart().is_none());
    }
}
