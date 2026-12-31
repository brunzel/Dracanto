//! The live part of the song editor: opening and saving on a worker, the
//! keyboard with its own repeat, the questions, and the song list afterwards.
//! What the commands do is decided in `rsing_ui::editor`.

mod drag;
mod files;
mod film;
pub(super) mod help;
mod keys;
pub(crate) use keys::key_of;
#[cfg(test)]
mod promo;
mod singer;
mod sound;
#[cfg(test)]
mod tests;

use super::*;
pub(super) use files::refusal;
use files::{Answer, Copies, Job, Worker};
use film::Film;
pub(super) use film::Window as VideoWindow;
use keys::{Held, Labels};
use rsing_audio::DecodedAudio;
use rsing_library::{SaveError, SongIndexEntry};
use rsing_render::PadSign;
use rsing_ui::editor::{
    draw, Command as Edit, Editor, EditorView, Effect, Grip, Hold, Key, Keymap, Level, Mode,
    Notice, Place, Press, Shortcut, SongState, Target,
};
use rsing_ui::i18n::sentences;
use rsing_ui::pad;
use rsing_ui::pointer::{Clicks, DOUBLE_CLICK};
use rsing_ui::ConfirmChoice;
use singer::Singer;
use sound::Sound;
use std::cell::Cell;
use std::collections::{HashSet, VecDeque};
use std::time::Duration;
use winit::event::Ime;

/// A song that opens faster than this shows no waiting screen.
const WAITING_AFTER: Duration = Duration::from_millis(250);

/// What the editor needs before a song is open.
#[derive(Default)]
pub(super) struct Setup {
    pub keymap: Keymap,
    pub labels: Labels,
    /// Folder for copies of unsaved work. Without it there are none, as in most
    /// tests.
    recovery: Option<PathBuf>,
    /// File for the player's keys. Without it they are forgotten, as in most
    /// tests.
    shortcuts: Option<PathBuf>,
    /// The command that was marked when the help was closed.
    helped: Option<Edit>,
    /// The file with the player's keys was damaged. It is said once.
    keys_lost: bool,
    /// The worker of the last song may still write its copy.
    closing: Option<Worker>,
    /// Tests must not open an audio device.
    #[cfg(test)]
    bench: rsing_audio::Bench,
}

/// What the song list says about the key of the editor.
pub fn song_list_hint(key: String) -> String {
    message("{key} edit", &[("key", key)])
}

impl Setup {
    /// With the files of the player.
    pub fn load() -> Self {
        let path = rsing_platform::config::editor_shortcuts_path();
        let (stored, problem) = rsing_library::load_shortcuts(&path);
        if let Some(problem) = &problem {
            eprintln!("[rsing] editor: {problem}");
        }
        let stored = stored.iter().map(|(id, chords)| (id.as_str(), chords));
        Self {
            keymap: Keymap::from_stored(stored),
            recovery: Some(rsing_platform::config::recovery_dir()),
            shortcuts: Some(path),
            keys_lost: problem.is_some(),
            ..Default::default()
        }
    }

    /// What is printed on the keys of a command.
    pub(super) fn keys_of(&self, command: Edit) -> Option<String> {
        self.keymap
            .chords(command)
            .first()
            .map(|own| self.shown(own))
    }

    pub(super) fn all_keys_of(&self, command: Edit) -> Vec<String> {
        self.keymap
            .chords(command)
            .iter()
            .map(|own| self.shown(own))
            .collect()
    }

    fn shown(&self, shortcut: &Shortcut) -> String {
        shortcut.shown(|key| self.labels.of(key), keys::has_command())
    }

    /// For the keys of the song list: which one opens the song here.
    pub fn song_list_hint(&self) -> Option<String> {
        self.keys_of(Edit::Open).map(song_list_hint)
    }

    pub(super) fn opens(&self, key: KeyCode, held: ModifiersState, typed: Option<char>) -> bool {
        keys::press(key, held, typed, &self.labels).is_some_and(|press| self.keymap.opens(press))
    }

    /// Name the keys that stop what is playing. The texts have the arrows, which
    /// may mean something else now.
    fn stop_hint(&self, text: &str) -> String {
        const ARROWS: &str = "←/→";
        let keys = self.keymap.stop_keys();
        if keys.is_empty() {
            let parts = text.split("   ").filter(|part| !part.contains(ARROWS));
            return parts.collect();
        }
        let keys: Vec<_> = keys.iter().map(|key| self.shown(key)).collect();
        pad::arrow_hint(&text.replace(ARROWS, &keys.join("/"))).into_owned()
    }

    fn recording_hint(&self) -> String {
        self.stop_hint(tr("Your voice is being recorded   ←/→ = stop"))
    }

    /// The keys that help in this mode.
    fn hint(&self, mode: &Mode, playing: bool) -> String {
        let commands: &[(Edit, &str)] = match mode {
            Mode::Normal if playing => return self.stop_hint(tr("←/→ = stop")),
            // The buttons beside them have their own keys on them.
            Mode::Normal => &[
                (Edit::EditText, "text"),
                (Edit::EditBpm, "BPM"),
                (Edit::Leave, "back"),
            ],
            Mode::Text => {
                return pad::arrow_hint(tr("Type the text   ←/→ = other note   Enter = done"))
                    .into_owned()
            }
            Mode::Bpm(_) => return tr("Type the BPM   Enter = done   Esc = cancel").to_string(),
        };
        let parts = commands.iter().filter_map(|(command, does)| {
            let args = [("key", self.keys_of(*command)?), ("does", tr(does).into())];
            Some(message("{key} = {does}", &args))
        });
        parts.collect::<Vec<_>>().join("   ")
    }

    /// What the video is shown for.
    fn video_hint(&self) -> String {
        let keys = [Edit::VideoGapDown, Edit::VideoGapUp].map(|command| self.keys_of(command));
        let stop = self.hint(&Mode::Normal, true);
        let [Some(down), Some(up)] = keys else {
            return stop;
        };
        let args = [("key", format!("{down}/{up}")), ("does", "VideoGap".into())];
        format!("{}   {stop}", message("{key} = {does}", &args))
    }

    fn button_key(&self, command: Edit) -> String {
        let sign = match command {
            Edit::PlayLineSong => PadSign::West,
            Edit::Undo => PadSign::LeftShoulder,
            Edit::Save => PadSign::Start,
            Edit::Help => PadSign::North,
            _ => return String::new(),
        };
        pad::sign(sign)
            .or_else(|| self.keys_of(command))
            .unwrap_or_default()
    }

    fn controller_hint(editor: &Editor, video: bool) -> String {
        let pair = |does: &str| pad::caption("PgUp/PgDn", does);
        let stop = pad::hint("←/→ = stop");
        if editor.records() {
            return pad::hint("Your voice is being recorded   ←/→ = stop").into_owned();
        }
        if video {
            return format!("{}    {stop}", pair("VideoGap"));
        }
        if editor.playing().is_some() {
            return stop.into_owned();
        }
        if editor.typing_text().is_some() {
            let field = if editor.mode() == &Mode::Text {
                tr("Text")
            } else {
                "BPM"
            };
            return [
                pad::caption("Type", field),
                pad::caption("Enter", tr("Done")),
                pad::caption("Esc", tr("Cancel")),
            ]
            .join("    ");
        }
        [
            pad::caption("Enter", tr("Play note")),
            pair(tr("Pitch")),
            pad::caption("Type", tr("Text")),
            pad::actions_hint(),
            pad::caption("Esc", tr("Back")),
        ]
        .join("    ")
    }
}

/// How far the song is open.
pub(super) enum Stage {
    Opening,
    /// It cannot be edited; the reason.
    Refused(String),
    Ready(Box<Editor>),
}

/// What the player has to decide.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Question {
    Leave,
    /// The file is not the one that was opened.
    Overwrite {
        /// Nobody changed it, it is gone.
        missing: bool,
        /// The copy of the original that is there already.
        backup: Option<String>,
    },
}

/// One song in the editor.
pub(super) struct Session {
    title: String,
    opened: Duration,
    stage: Stage,
    worker: Worker,
    /// Edits cannot be saved.
    locked: bool,
    /// While it is open, it has all keys and clicks.
    help: Option<Box<help::Open>>,
    question: Option<Question>,
    /// Leave as soon as everything is saved.
    leaving: bool,
    /// The last press, until the keyboard says that it is held.
    pressed: Option<(KeyCode, Press)>,
    held: Option<Held>,
    clicks: Clicks<Action>,
    /// The note under the left button, if it is down on one.
    hold: Option<Hold>,
    /// What the pointer would take, or what it holds.
    grip: Option<(Place, Grip)>,
    /// Size of the picture that the player sees, once there is one.
    size: Cell<Option<(f32, f32)>>,
    /// A long row of syllables stays around this note until then, so that a
    /// second click hits the same one as the first.
    still: Option<(Place, Duration)>,
    /// Contents that are not in the file yet. The first one is on its way.
    saves: VecDeque<Vec<u8>>,
    /// The file is read again as soon as they are written.
    reloading: bool,
    copies: Copies,
    /// The player knows that there is no copy.
    unkept: bool,
    /// The music, decoded in the background.
    song: Option<PathBuf>,
    sound: Sound,
    singer: Singer,
    film: Film,
    /// The window lets an input method compose accents now.
    ime_allowed: bool,
    /// Where the window shows what is composed.
    ime_area: Option<Rect>,
    /// It has a text that is not finished, and with it the keyboard.
    composing: bool,
}

impl Session {
    /// Without files, only to be drawn.
    #[cfg(test)]
    pub fn shown(title: &str, stage: Stage, locked: bool, question: Option<Question>) -> Self {
        Self {
            title: title.to_string(),
            opened: Duration::ZERO,
            stage,
            worker: Worker::none(),
            locked,
            help: None,
            question,
            leaving: false,
            pressed: None,
            held: None,
            clicks: Clicks::default(),
            hold: None,
            grip: None,
            size: Cell::default(),
            still: None,
            saves: VecDeque::new(),
            reloading: false,
            copies: Copies::default(),
            unkept: false,
            song: None,
            sound: Sound::new(&Setup::default()),
            singer: Singer::new(),
            film: Film::default(),
            ime_allowed: false,
            ime_area: None,
            composing: false,
        }
    }

    #[cfg(test)]
    pub fn with_video(mut self, frame: rsing_video::VideoFrame) -> Self {
        self.film.show(frame);
        self
    }

    /// The chart is about to be closed or replaced, so nothing changes it now.
    fn busy(&self) -> bool {
        self.leaving || self.reloading
    }

    fn editor(&self) -> Option<&Editor> {
        match &self.stage {
            Stage::Ready(editor) => Some(editor),
            _ => None,
        }
    }

    pub(super) fn for_controller(&self) -> Option<&Editor> {
        if self.busy() || self.question.is_some() || self.help.is_some() || self.composing {
            return None;
        }
        self.editor().filter(|editor| !editor.dragging())
    }

    pub(super) fn video_visible(&self) -> bool {
        self.film.layer().is_some()
    }

    fn editor_mut(&mut self) -> Option<&mut Editor> {
        match &mut self.stage {
            Stage::Ready(editor) => Some(editor),
            _ => None,
        }
    }

    /// Whether something is heard. The player may only listen, so the display
    /// must not fall asleep.
    pub fn plays(&self) -> bool {
        self.editor()
            .is_some_and(|editor| editor.playing().is_some())
    }

    fn say(&mut self, text: String, level: Level) {
        if let Some(editor) = self.editor_mut() {
            editor.say(text, level);
        }
    }

    /// The chart is a duet or a solo song since this save, and its folder has
    /// others of this kind. The next scan takes only `file`.
    pub(super) fn warn_of_others(&mut self, duet: bool, file: &str) {
        let Some(editor) = self.editor_mut() else {
            return;
        };
        let text = if duet {
            "The folder has more than one duet now. From the next start on, the song list shows only {file} of them."
        } else {
            "The folder has more than one solo song now. From the next start on, the song list shows only {file} of them."
        };
        let others = message(text, &[("file", short_name(file))]);
        // What the save changed is still news.
        let saved = editor.notice().map(Notice::text).unwrap_or_default();
        editor.say(sentences(&saved, &others), Level::Warning);
    }

    /// Stop what plays, whoever asks for it.
    fn silence(&mut self) {
        if let Stage::Ready(editor) = &mut self.stage {
            self.sound.silence(editor);
        }
    }

    /// Write the content whose turn it is. After the last one the file can be
    /// read again.
    fn write(&mut self, overwrite: bool) {
        if let Some(bytes) = self.saves.front().cloned() {
            self.worker.send(Job::Save { bytes, overwrite });
        } else if self.reloading {
            self.worker.send(Job::Reload);
        }
    }

    /// The note that a long row of syllables has in its middle as long as it
    /// must not move.
    fn still(&self, now: Duration) -> Option<Place> {
        let (place, until) = self.still?;
        (now <= until).then_some(place)
    }

    /// Nothing more comes from the player: keep what is not saved.
    fn keep_unsaved(&mut self, now: Duration) {
        if let Stage::Ready(editor) = &self.stage {
            self.copies.leave(editor, now, &self.worker);
        }
    }
}

impl App {
    /// A key press that the editor or the way into it takes. `typed` is what
    /// the press writes.
    pub(super) fn editor_key(&mut self, code: KeyCode, typed: Option<char>) -> bool {
        let now = self.pointer_epoch.elapsed();
        match self.game.state {
            AppState::SongSelect => {
                let opens = self.editor_setup.opens(code, self.modifiers, typed);
                // In a medley the keys do nothing, but they are no search either.
                if opens && !self.medley.enabled {
                    self.open_editor(now);
                }
                opens
            }
            AppState::Editor => {
                let press = keys::press(code, self.modifiers, typed, &self.editor_setup.labels);
                let Some(session) = &mut self.editor else {
                    self.game.state = AppState::SongSelect;
                    return true;
                };
                session.still = None;
                if !matches!(session.stage, Stage::Ready(_)) {
                    if matches!(
                        code,
                        KeyCode::Escape
                            | KeyCode::Enter
                            | KeyCode::NumpadEnter
                            | KeyCode::Backspace
                    ) {
                        self.close_editor(now);
                    }
                } else if session.help.is_some() {
                    self.help_key(code, press);
                } else if let Some(press) = press {
                    // Leaving does not have to wait for a slow disk.
                    let leaves = press.chord.key == Key::Escape && !session.leaving;
                    // The input method gives the keyboard back with a press that
                    // it does not want. That one still belongs to its text.
                    if !std::mem::take(&mut session.composing) && (leaves || !session.busy()) {
                        session.pressed = Some((code, press));
                        self.editor_press(press);
                    }
                } else {
                    self.editor_text(keys::written(self.modifiers, typed).into_iter());
                }
                true
            }
            AppState::ConfirmEditor => {
                // The question about the file comes some time after the save.
                // Whoever works on then has not answered it: Ctrl+Y is no yes.
                let held = self.modifiers;
                if held.control_key() || held.alt_key() || held.super_key() {
                    return true;
                }
                if let Some(choice) = self.confirm_choice(code) {
                    self.answer_editor(choice == ConfirmChoice::Abort, now);
                }
                true
            }
            _ => false,
        }
    }

    /// Command stands for Ctrl in the editor, but not where macOS uses it.
    pub(super) fn editor_takes_command(&self, code: KeyCode) -> bool {
        let setup = &self.editor_setup;
        let press = keys::press(code, self.modifiers, None, &setup.labels);
        let press = press.filter(|_| cfg!(target_os = "macos"));
        let takes = press.is_some_and(|press| match self.game.state {
            AppState::SongSelect => setup.keymap.opens(press),
            state => state == AppState::Editor,
        });
        // The help says so if it is not possible.
        takes || (cfg!(target_os = "macos") && self.help_listens())
    }

    /// A key without a name. macOS has some with signs on them.
    pub(super) fn unnamed_key(&mut self, text: impl Iterator<Item = char>) {
        let held = self.modifiers;
        self.help_unusable();
        self.editor_text(text.filter_map(|sign| keys::written(held, Some(sign))));
    }

    /// News from the input method.
    pub(super) fn editor_ime(&mut self, news: Ime) {
        let Some(session) = &mut self.editor else {
            return;
        };
        session.composing = matches!(&news, Ime::Preedit(text, _) if !text.is_empty());
        if session.composing {
            // The release of a key that is still down may never come.
            session.held = None;
        }
        if let Ime::Commit(text) = news {
            self.editor_text(text.chars());
        }
    }

    /// Text that belongs to no single key: composed accents and other writing
    /// systems, or what follows the first letter of a press.
    pub(super) fn editor_text(&mut self, text: impl Iterator<Item = char>) {
        let mut text = text.peekable();
        if self.game.state != AppState::Editor || text.peek().is_none() {
            return;
        }
        let session = self.editor.as_mut();
        if let Some(session) = session.filter(|s| !s.busy() && s.help.is_none()) {
            session.held = None;
            session.still = None;
            if let Some(editor) = session.editor_mut() {
                text.for_each(|typed| editor.text(typed));
            }
        }
    }

    /// A key of the keyboard went down and has done its work; from now on it
    /// repeats. Clicks that stand for a key do not.
    pub(super) fn hold_editor_key(&mut self) {
        let now = self.pointer_epoch.elapsed();
        let editing = self.game.state == AppState::Editor;
        if let Some(session) = &mut self.editor {
            let press = session.pressed.take();
            let writing = session.editor().is_some_and(|e| *e.mode() != Mode::Normal);
            session.held = press.filter(|_| editing).map(|(code, press)| {
                let letter = press.typed.is_some() || code == KeyCode::Backspace;
                Held::new(code, press, writing && letter, now)
            });
        }
    }

    pub(super) fn editor_key_up(&mut self, code: KeyCode) {
        if let Some(session) = &mut self.editor {
            session.held = session.held.take().filter(|held| held.code != code);
        }
    }

    /// The window lost the keyboard, and with it the release of a held key.
    pub(super) fn release_editor_keys(&mut self) {
        if let Some(session) = &mut self.editor {
            session.let_note_go(false);
            session.held = None;
            session.composing = false;
        }
    }

    /// A click on a note, a syllable or a line.
    pub(super) fn editor_click(&mut self, target: Target) {
        let now = self.pointer_epoch.elapsed();
        let Some(session) = self.editor.as_mut().filter(|session| !session.busy()) else {
            return;
        };
        if !session.editor().is_some_and(Editor::offers_notes) {
            return;
        }
        // The row of the other voice stays around its own note.
        let voice = target.place().voice;
        let middle = session.still(now).filter(|place| place.voice == voice);
        let selected = |editor: &Editor| Place {
            voice,
            cursor: editor.cursor(voice),
        };
        let middle = middle.or(session.editor().map(selected));
        let middle = middle.filter(|_| matches!(target, Target::Syllable(_)));
        session.still = middle.map(|place| (place, now + DOUBLE_CLICK));
        let double = session.clicks.click(Action::Editor(target), now);
        session.held = None;
        self.run_editor_command(|editor, _| match target {
            Target::Note(_) if double => editor.command(Edit::PlayNoteSong, false),
            Target::Syllable(_) if double && *editor.mode() != Mode::Text => {
                editor.command(Edit::EditText, false)
            }
            _ => editor.select(target.place()),
        });
    }

    /// Like the mouse, a controller runs a command independently of the
    /// player's keyboard layout. Held buttons count as one undo step.
    pub(super) fn controller_edit(&mut self, command: Edit, repeat: bool) {
        if self.game.state != AppState::Editor || command == Edit::Open {
            return;
        }
        let Some(session) = self.editor.as_mut() else {
            return;
        };
        if session
            .for_controller()
            .is_some_and(|editor| editor.offers(command))
        {
            (session.pressed, session.held, session.hold, session.still) = (None, None, None, None);
            self.run_editor_command(|editor, _| editor.command(command, repeat));
        }
    }

    /// A button does what its key does, but nothing holds it down.
    pub(super) fn editor_button(&mut self, command: Edit) {
        if self.game.state == AppState::SongSelect {
            if command == Edit::Open && !self.medley.enabled {
                self.open_editor(self.pointer_epoch.elapsed());
            }
            return;
        }
        let now = self.pointer_epoch.elapsed();
        let Some(session) = self.editor.as_mut().filter(|session| !session.busy()) else {
            return;
        };
        if !session
            .editor()
            .is_some_and(|editor| editor.offers(command))
        {
            return;
        }
        (session.held, session.still) = (None, None);
        let double = session.clicks.click(Action::EditorCommand(command), now);
        if double && command == Edit::EditBpm {
            // Who opens a number like a file shall not close it at once.
            return;
        }
        self.run_editor_command(|editor, _| editor.command(command, false));
    }

    /// The mouse works in the voice under it. Below it may be a note, or the
    /// free part of a field, where a click changes the voice.
    pub(super) fn editor_voice_at(&mut self, action: Option<Action>) {
        let Some(session) = self.editor.as_ref().filter(|session| !session.busy()) else {
            return;
        };
        let voice = match action {
            Some(Action::Editor(target)) => target.place().voice,
            Some(Action::EditorCommand(Edit::GoToVoice1)) => 0,
            Some(Action::EditorCommand(Edit::GoToVoice2)) => 1,
            _ => return,
        };
        // The help covers the voices, and a dragged note stays where it is.
        if session.help.is_none()
            && session
                .editor()
                .is_some_and(|e| e.voice() != voice && !e.dragging())
        {
            self.editor_button([Edit::GoToVoice1, Edit::GoToVoice2][voice]);
        }
    }

    /// The − or + beside a number: as on their keys, Shift and Ctrl choose the
    /// size of the step.
    pub(super) fn editor_step(&mut self, command: Edit) {
        let held = keys::chord(Key::Space, self.modifiers);
        if let Some(command) = command.with_modifiers(held.shift, held.ctrl, held.alt) {
            self.editor_button(command);
        }
    }

    /// The wheel only turns pages; it never changes a value.
    pub(super) fn editor_wheel(&mut self, steps: i32) {
        if self.help_wheel(steps) {
            return;
        }
        let command = if steps > 0 {
            Edit::NextLine
        } else {
            Edit::PreviousLine
        };
        let session = self.editor.as_mut();
        let Some(session) = session.filter(|session| !session.busy()) else {
            return;
        };
        // A note that is dragged does not change its line.
        let turns = |editor: &Editor| editor.offers(command) && !editor.dragging();
        if !session.editor().is_some_and(turns) {
            return;
        }
        session.hold = None;
        for _ in 0..steps.unsigned_abs() {
            self.run_editor_command(|editor, _| editor.command(command, false));
        }
    }

    fn editor_press(&mut self, press: Press) {
        let Some(session) = &mut self.editor else {
            return;
        };
        if session.help.is_some() {
            self.help_press(press);
            return;
        }
        if session.editor().is_some_and(|editor| editor.dragging()) {
            if press.chord.key == Key::Escape {
                session.let_note_go(false);
            }
            // If the key stays down, it does nothing after the drag either.
            (session.pressed, session.held) = (None, None);
            return;
        }
        // The line may be another one afterwards.
        session.hold = None;
        self.run_editor_command(|editor, keymap| editor.key(keymap, press));
    }

    /// Let the player do something, and do what follows from it. All commands
    /// come through here, from keys, clicks and the wheel.
    fn run_editor_command(&mut self, does: impl FnOnce(&mut Editor, &Keymap) -> Vec<Effect>) {
        let Some(session) = &mut self.editor else {
            return;
        };
        let Stage::Ready(editor) = &mut session.stage else {
            return;
        };
        session
            .sound
            .answer(editor, self.settings.picture_offset_ms);
        let effects = does(editor, &self.editor_setup.keymap);
        if editor.notice() == Some(&Notice::Recovered) {
            session.copies.fetched();
        }
        self.run_editor_effects(effects);
    }

    fn run_editor_effects(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            let Some(session) = &mut self.editor else {
                return;
            };
            match effect {
                Effect::Save(bytes) => {
                    session.saves.push_back(bytes);
                    if session.saves.len() == 1 {
                        session.write(false);
                    }
                }
                Effect::Reload => {
                    session.reloading = true;
                    // Saves that wait come first, as they were asked for first.
                    if session.saves.is_empty() {
                        session.write(false);
                    }
                }
                Effect::AskToLeave { .. } => self.ask_in_editor(Question::Leave),
                Effect::OpenHelp => self.open_help(),
                sound => session.sound.run(sound),
            }
        }
    }

    // Opening and leaving

    fn open_editor(&mut self, now: Duration) {
        // Quitting can lead out of an open editor, if the results cannot be
        // saved.
        if self.editor.is_some() {
            self.close_editor(now);
        }
        let songs = &self.game.library;
        let Some(index) = self.song_select.selected(songs) else {
            return;
        };
        self.remember_song();
        self.browsing.held.stop();
        self.editor_setup.labels.read_keyboard();
        let song = &self.game.library[index];
        let all = self.game.library.iter();
        let charts = all.map(|song| (song.txt_path.clone(), song.category.clone()));
        let audio = song.audio.as_ref().map(|name| song.folder.join(name));
        let worker = Worker::start(
            song.txt_path.clone(),
            audio.clone(),
            charts.collect(),
            self.settings.every_version,
            self.editor_setup.recovery.clone(),
            self.editor_setup.closing.take(),
        );
        if let Some(path) = &audio {
            self.song_audio.request(path);
        }
        self.editor = Some(Box::new(Session {
            title: format!("{} · {}", song.title, song.artist),
            opened: now,
            stage: Stage::Opening,
            worker,
            locked: false,
            help: None,
            question: None,
            leaving: false,
            pressed: None,
            held: None,
            clicks: Clicks::default(),
            hold: None,
            grip: None,
            size: Cell::default(),
            still: None,
            saves: VecDeque::new(),
            reloading: false,
            copies: Copies::default(),
            unkept: false,
            song: audio,
            sound: Sound::new(&self.editor_setup).with_piano(self.settings.singing.editor_piano),
            singer: Singer::new(),
            film: Film::new(song.folder.clone()),
            ime_allowed: false,
            ime_area: None,
            composing: false,
        }));
        self.game.state = AppState::Editor;
    }

    fn close_editor(&mut self, now: Duration) {
        if let Some(mut session) = self.editor.take() {
            session.keep_unsaved(now);
            session.worker.finish();
            self.editor_setup.closing = Some(session.worker);
            if session.ime_allowed {
                self.compose_accents(false);
            }
        }
        self.song_audio.cancel();
        self.ui_motion.back = true;
        self.game.state = AppState::SongSelect;
    }

    /// The program ends. Unsaved edits wait for the next time.
    pub(super) fn finish_editor(&mut self) {
        if let Some(session) = &mut self.editor {
            session.silence();
            session.let_note_go(false);
        }
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while self.editor.as_ref().is_some_and(|session| {
            !session.saves.is_empty() && session.question.is_none() && !session.worker.idle()
        }) {
            if std::time::Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(2));
            self.poll_editor(self.pointer_epoch.elapsed());
        }
        if let Some(session) = &mut self.editor {
            session.keep_unsaved(self.pointer_epoch.elapsed());
        }
        // The editor may go on: the results may not be saved yet.
        let closing = self.editor_setup.closing.iter();
        for worker in closing.chain(self.editor.iter().map(|session| &session.worker)) {
            worker.wait(deadline);
        }
    }

    fn ask_in_editor(&mut self, question: Question) {
        // As in the original, Esc and Enter leave. A file is not overwritten
        // that easily.
        self.dialog_focus = match question {
            Question::Leave => ConfirmChoice::Abort,
            Question::Overwrite { .. } => ConfirmChoice::Resume,
        };
        if let Some(session) = &mut self.editor {
            session.held = None;
            session.let_note_go(false);
            session.question = Some(question);
            self.game.state = AppState::ConfirmEditor;
        }
    }

    fn answer_editor(&mut self, yes: bool, now: Duration) {
        self.game.state = AppState::Editor;
        self.dialog_focus = Default::default();
        let Some(session) = &mut self.editor else {
            return;
        };
        match session.question.take() {
            Some(Question::Leave) if yes => {
                session.leaving = true;
                self.poll_editor(now);
            }
            Some(Question::Overwrite { .. }) if yes => session.write(true),
            Some(Question::Overwrite { .. }) => {
                // All that wait would ask the same.
                let refused = session.saves.drain(..).count();
                if let Some(editor) = session.editor_mut() {
                    (0..refused).for_each(|_| editor.save_failed());
                }
                session.say(tr("The song was not saved.").to_string(), Level::Warning);
                session.write(false);
            }
            _ => {}
        }
    }

    // Every frame

    pub(super) fn update_editor(&mut self) {
        if self.editor.is_none() {
            return;
        }
        let now = self.pointer_epoch.elapsed();
        self.poll_editor(now);
        self.repeat_editor_key(now);
        self.move_note(now);
        let (state, grip) = (self.game.state, self.grip());
        let Some(session) = &mut self.editor else {
            return;
        };
        session.grip = grip;
        if !state.is_editor() {
            // Quitting can lead out of an open editor. No key would stop it there.
            session.silence();
            session.let_note_go(false);
            session.singer.rest();
        }
        if let Stage::Ready(editor) = &mut session.stage {
            // What is on its way into the file needs no copy, and what the mouse
            // still holds may go back.
            let saving = !session.saves.is_empty() && session.question.is_none();
            if !saving && !editor.dragging() {
                session.copies.follow(editor, now, &session.worker);
            }
            if let Some(path) = session.song.take_if(|path| self.song_audio.settled(path)) {
                let decoded = self.song_audio.take(&path).and_then(Result::ok);
                editor.set_song(session.sound.set_song(decoded));
            }
            if state.is_editor() {
                // Before the end of a take is noticed: it may be its last sound.
                let position_ms = session.sound.position_ms();
                let singer = &mut session.singer;
                singer.follow(editor, &self.settings, position_ms, now);
            }
            let offset_ms = self.settings.picture_offset_ms;
            session.sound.follow(editor, offset_ms);
            let clock = session.sound.clock();
            session
                .film
                .follow(editor, clock, &self.song_videos, offset_ms, now);
            // It gives way to news of the song itself, but it does not get lost.
            let quiet = editor.notice().is_none() && *editor.mode() == Mode::Normal;
            if quiet && std::mem::take(&mut self.editor_setup.keys_lost) {
                let text = tr("Your changed keys could not be read. The usual ones work.");
                editor.say(text.to_string(), Level::Warning);
            }
        }
        // Dead keys compose only while text is typed. Everywhere else they are
        // keys like all others.
        let typing = session.editor().is_some_and(|e| *e.mode() == Mode::Text);
        let compose = typing && state == AppState::Editor && session.help.is_none();
        if std::mem::replace(&mut session.ime_allowed, compose) != compose {
            session.ime_area = None;
            self.compose_accents(compose);
        }
        if compose {
            self.place_accents();
        }
    }

    fn compose_accents(&self, compose: bool) {
        if let Some(window) = &self.window {
            window.set_ime_allowed(compose);
        }
    }

    /// Typing can go on in the other voice, and the window can get another size.
    fn place_accents(&mut self) {
        let (Some(window), Some(session)) = (&self.window, &mut self.editor) else {
            return;
        };
        let size = window.inner_size();
        let (w, h) = (size.width as f32, size.height as f32);
        let Some(area) = session.editor().and_then(|editor| typed_at(editor, w, h)) else {
            return;
        };
        if session.ime_area.replace(area) != Some(area) {
            window.set_ime_cursor_area(
                winit::dpi::PhysicalPosition::new(area.x, area.y),
                winit::dpi::PhysicalSize::new(area.w, area.h),
            );
        }
    }

    /// A held key acts again in the time of the original, whatever the system
    /// is set to.
    fn repeat_editor_key(&mut self, now: Duration) {
        if self.game.state != AppState::Editor {
            return;
        }
        let held = self.editor.as_mut().and_then(|s| s.held.as_mut());
        if let Some(press) = held.and_then(|held| held.due(now)) {
            self.editor_press(press);
        }
    }

    /// Take what the worker has done.
    fn poll_editor(&mut self, now: Duration) {
        while let Some(answer) = self.editor.as_mut().and_then(|s| s.worker.answer()) {
            self.take_editor_answer(answer);
        }
        // A worker that broke down answers nothing any more.
        let done = |session: &Session| {
            session.leaving && (session.saves.is_empty() || session.worker.idle())
        };
        if self.game.state == AppState::Editor && self.editor.as_deref().is_some_and(done) {
            self.close_editor(now);
        }
    }

    fn take_editor_answer(&mut self, answer: Answer) {
        let redo = self.editor_setup.keys_of(Edit::Redo);
        let Some(session) = &mut self.editor else {
            return;
        };
        match answer {
            Answer::Opened(Err(reason)) => {
                session.stage = Stage::Refused(reason);
                self.song_audio.cancel();
            }
            Answer::Opened(Ok(opened)) => {
                let mut editor = Editor::new(opened.doc);
                let volume = f32::from(editor.volume()) / 100.0;
                session.sound.run(Effect::SongVolume(volume));
                if session.song.is_none() {
                    editor.set_song(SongState::Missing);
                }
                if let Some(error) = &opened.locked {
                    session.locked = true;
                    let args = [("reason", reason(error))];
                    let text = message("Changes cannot be saved. {reason}", &args);
                    editor.say(text, Level::Error);
                }
                if let Some(found) = opened.found {
                    let key = redo.unwrap_or_else(|| tr("Redo").to_string());
                    session.copies.found();
                    editor.offer(found.doc, key.clone());
                    if found.changed_elsewhere {
                        let text = "There are unsaved changes from last time, but the file has \
                                    changed since then. {key} brings them back.";
                        editor.say(message(text, &[("key", key)]), Level::Warning);
                    }
                }
                session.stage = Stage::Ready(Box::new(editor));
            }
            Answer::Sound(format) => {
                // A song that is decoded already knows it better.
                let format = format.filter(|_| session.song.is_some());
                session.sound.wake(format);
            }
            Answer::Reloaded(read) => {
                session.reloading = false;
                session.hold = None;
                match (read, session.editor_mut()) {
                    (Ok(doc), Some(editor)) => editor.reloaded(*doc),
                    (Err(reason), _) => session.say(reason, Level::Error),
                    (Ok(_), None) => {}
                }
            }
            Answer::Saved(Ok(files::Saved { songs, chosen })) => {
                session.saves.pop_front();
                session.locked = false;
                if let Some(editor) = session.editor_mut() {
                    editor.saved();
                }
                session.copies.saved();
                session.write(false);
                let is_duet = |song: &SongIndexEntry| song.facts.duet;
                let duet = songs
                    .iter()
                    .any(|(_, song)| song.as_ref().is_ok_and(is_duet));
                let problem = self.renew_songs(songs);
                let Some(session) = &mut self.editor else {
                    return;
                };
                if let Some(problem) = problem {
                    let args = [("reason", problem)];
                    let text = "Saved, but the song list cannot use the song any more: {reason}";
                    session.say(message(text, &args), Level::Warning);
                } else if let Some(file) = chosen {
                    session.warn_of_others(duet, &file);
                }
            }
            Answer::Saved(Err((error, backup))) => {
                session.leaving = false;
                if error.can_overwrite() {
                    let missing = matches!(error, SaveError::Missing);
                    return self.ask_in_editor(Question::Overwrite { missing, backup });
                }
                session.saves.pop_front();
                if let Some(editor) = session.editor_mut() {
                    editor.save_failed();
                }
                let args = [("reason", reason(&error))];
                session.say(message("Not saved. {reason}", &args), Level::Error);
                session.write(false);
            }
            Answer::NotKept(error) if !std::mem::replace(&mut session.unkept, true) => {
                let args = [("reason", error)];
                let text = "Your unsaved changes could not be put aside: {reason}";
                session.say(message(text, &args), Level::Warning);
            }
            Answer::NotKept(_) => {}
        }
    }

    // The song list after a save

    /// Put the charts that were read again in the place of the old ones. All
    /// indices of the library stay as they are. Returns why the list could not
    /// use a chart any more; its old entry stays then.
    fn renew_songs(&mut self, songs: Vec<files::Renewed>) -> Option<String> {
        let mut problem = None;
        let mut moved = HashSet::new();
        let written: Vec<PathBuf> = songs.iter().map(|(path, _)| path.clone()).collect();
        for (path, song) in songs {
            let mut library = self.game.library.iter();
            let Some(index) = library.position(|song| song.txt_path == path) else {
                continue;
            };
            let song = match song {
                Ok(song) => song,
                Err(reason) => {
                    problem = Some(reason);
                    continue;
                }
            };
            self.move_results(index, &song, &written, &mut moved);
            self.chart_files.list.written(&song);
            self.chart_files.unsaved = true;
            let old = std::mem::replace(&mut self.game.library[index], song);
            self.song_select.renew(&self.game.library, index);
            let song = &self.game.library[index];
            if old.metadata.preview_start != song.metadata.preview_start || old.video != song.video
            {
                self.background_collage.refresh();
            }
        }
        if !moved.is_empty() {
            self.save_settings();
            // A voice that was taken away and has come back has results that wait.
            if self.statistics.imported.without_song > 0 {
                self.connect_imports();
            }
        }
        problem
    }

    /// Results, mark and the remembered place belong to the content of a chart.
    /// They follow its edits. If another file still has the old content, only
    /// the results go on that came there with this chart.
    fn move_results(
        &mut self,
        index: usize,
        song: &SongIndexEntry,
        written: &[PathBuf],
        moved: &mut HashSet<String>,
    ) {
        use rsing_library::stats::{worker::Write, SongMove};
        let library = &self.game.library;
        let Some(mut change) = SongMove::between(&library[index].facts, song) else {
            return;
        };
        if !moved.insert(change.old.clone()) {
            return;
        }
        let mut others = library
            .iter()
            .filter(|song| !written.contains(&song.txt_path));
        change.shared = others.any(|song| song.facts.key == change.old);
        if change.shared {
            self.settings.copy_favourite(&change.old, &change.new);
        } else {
            self.settings.move_song(&change.old, &change.new);
            self.panels.move_song(&change.old, song);
        }
        if let Some(history) = &mut self.statistics.songs {
            history.move_song(&change);
        }
        self.statistics.write(Write::MoveSong(change));
    }
}

/// Why a file cannot be written, for the player.
fn reason(error: &SaveError) -> String {
    let text = match error {
        SaveError::ChangedOnDisk => "Another program has changed the file.",
        SaveError::Missing => "The file is no longer there.",
        SaveError::FolderMissing => "The folder of the song is no longer there.",
        SaveError::ReadOnlyFile => "The file is write-protected.",
        SaveError::ReadOnlyFolder => "The folder of the song is write-protected.",
        SaveError::DiskFull => "The disk is full.",
        SaveError::NameTooLong => "The file name is too long for a backup copy.",
        SaveError::Other(error) => return error.to_string(),
    };
    tr(text).to_string()
}

/// Title, text and the button that says yes. `edits`: there are unsaved ones,
/// and whether they are kept for the next time.
fn question_copy(question: &Question, edits: Option<bool>) -> (&'static str, String, &'static str) {
    match question {
        Question::Leave => {
            let text = match edits {
                None => "",
                Some(true) => tr(
                    "There are unsaved changes. They are offered again when you open the song \
                     the next time.",
                ),
                Some(false) => tr("There are unsaved changes. They will be lost."),
            };
            (tr("Leave the editor?"), text.to_string(), tr("Leave"))
        }
        Question::Overwrite { missing: true, .. } => (
            tr("Write the file again?"),
            tr("The file is no longer there.").to_string(),
            tr("Save"),
        ),
        Question::Overwrite { backup, .. } => {
            let text = match backup {
                None => {
                    "Another program has changed the file since you opened it. Its version is \
                     kept as a backup."
                }
                Some(_) => {
                    "Another program has changed the file since you opened it. Its version will \
                     be lost, because the backup {name} is there already."
                }
            };
            let args = [("name", short_name(backup.as_deref().unwrap_or_default()))];
            let title = tr("Overwrite the file?");
            (title, message(text, &args), tr("Overwrite"))
        }
    }
}

/// A file name that fits into a question: its beginning and its end.
fn short_name(name: &str) -> String {
    const ENDS: usize = 30;
    let letters: Vec<char> = name.chars().collect();
    if letters.len() <= 2 * ENDS + 1 {
        return name.to_string();
    }
    let (start, end) = (&letters[..ENDS], &letters[letters.len() - ENDS..]);
    start.iter().chain(&['…']).chain(end).collect()
}

/// Where the text is that is typed: in the middle of the syllables.
fn typed_at(editor: &Editor, w: f32, h: f32) -> Option<Rect> {
    let duet = editor.doc().is_duet();
    let layout = rsing_ui::editor::layout::EditorLayout::new(w, h, duet);
    let lyrics = layout.voices().nth(editor.voice())?.lyrics;
    Some(Rect::new(lyrics.centerx(), lyrics.y, 1.0, lyrics.h))
}

/// The picture of the editor with its question. Returns the video if it is shown;
/// it lies between two parts of the list.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    session: &Session,
    setup: &Setup,
    focus: ConfirmChoice,
    now: Duration,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Option<VideoWindow> {
    let editor = match &session.stage {
        Stage::Ready(editor) => editor,
        Stage::Opening if now.saturating_sub(session.opened) < WAITING_AFTER => return None,
        Stage::Opening => {
            let detail = tr("The song is still loading.");
            let room = draw::draw_waiting(&session.title, detail, gpu, text, list, w, h);
            draw_back(room, gpu, text, list, w, h, hits);
            return None;
        }
        Stage::Refused(reason) => {
            let title = tr("This song cannot be edited");
            let text_ = format!("{}\n{reason}", session.title);
            let room = draw::draw_waiting(title, &text_, gpu, text, list, w, h);
            draw_back(room, gpu, text, list, w, h, hits);
            return None;
        }
    };
    session.size.set(Some((w, h)));
    let keys = |(command, _)| setup.button_key(command);
    let hold = session.hold.as_ref();
    let video = session.film.layer();
    let hint = if pad::active() {
        Setup::controller_hint(editor, video.is_some())
    } else if editor.records() {
        setup.recording_hint()
    } else if video.is_some() {
        setup.video_hint()
    } else {
        setup.hint(editor.mode(), session.plays())
    };
    let view = EditorView {
        editor,
        locked: session.locked,
        hint: &hint,
        keys: &draw::BUTTONS.map(keys),
        still: session.still(now),
        grip: session.grip,
        drag: hold.and_then(|hold| Some((hold.place(), hold.staff(editor)?))),
        video: video.is_some(),
    };
    let place = draw::draw(&view, gpu, text, list, w, h, hits);
    if let Some(open) = &session.help {
        help::draw(open, setup, now, gpu, text, list, w, h, hits);
    }
    if let Some(question) = &session.question {
        let edits = editor.unsaved().then_some(!session.unkept);
        draw_question(question, edits, focus, gpu, text, list, w, h, hits);
    }
    let (layer, place) = (video.cloned()?, place?);
    Some(VideoWindow { layer, place })
}

fn draw_back(
    room: Rect,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let buttons = [(tr("Back"), Command::Back, ConfirmChoice::Resume)];
    let rect = std::iter::once(room);
    mouse::draw_buttons(rect, &buttons, None, gpu, text, list, w, h, hits);
}

#[allow(clippy::too_many_arguments)]
fn draw_question(
    question: &Question,
    edits: Option<bool>,
    focus: ConfirmChoice,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    hits.clear();
    let (title, body, yes) = question_copy(question, edits);
    draw_confirm_overlay(title, &body, gpu, text, list, w, h);
    let buttons = [
        (tr("Cancel"), Command::Back, ConfirmChoice::Resume),
        (yes, Command::Confirm, ConfirmChoice::Abort),
    ];
    let scale = rsing_ui::viewport_scale(w, h);
    let rects = confirmation_layout(text, &body, w, h).buttons(buttons.len(), scale);
    mouse::draw_buttons(rects, &buttons, Some(focus), gpu, text, list, w, h, hits);
}
