//! Which keys run which command, and how the player changes that.
//!
//! Keys are named by their place on a US keyboard, as in the original: the key
//! right of L is the same key everywhere, whatever is printed on it. Only undo
//! and redo go by the printed letter, because every other program does.

use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use super::play::{stops, stops_without_command};
use super::Command;
use crate::i18n::tr;

macro_rules! keys {
    ($($key:ident $name:literal)*) => {
        /// A key by its place on a US keyboard.
        ///
        /// The Enter key of the number block is `Enter` too.
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
        pub enum Key { $($key),* }

        impl Key {
            pub const ALL: &'static [Key] = &[$(Key::$key),*];

            /// The name in the shortcut file. The screen shows what is printed
            /// on the key instead.
            pub fn name(self) -> &'static str {
                match self { $(Key::$key => $name),* }
            }
        }
    };
}

// The names are in the shortcut files of the players: never change one.
keys! {
    A "A" B "B" C "C" D "D" E "E" F "F" G "G" H "H" I "I" J "J" K "K" L "L" M "M"
    N "N" O "O" P "P" Q "Q" R "R" S "S" T "T" U "U" V "V" W "W" X "X" Y "Y" Z "Z"
    Digit0 "0" Digit1 "1" Digit2 "2" Digit3 "3" Digit4 "4"
    Digit5 "5" Digit6 "6" Digit7 "7" Digit8 "8" Digit9 "9"
    F1 "F1" F2 "F2" F3 "F3" F4 "F4" F5 "F5" F6 "F6"
    F7 "F7" F8 "F8" F9 "F9" F10 "F10" F11 "F11" F12 "F12"
    Left "Left" Right "Right" Up "Up" Down "Down"
    Home "Home" End "End" PageUp "PageUp" PageDown "PageDown"
    Insert "Insert" Delete "Delete" Backspace "Backspace"
    Enter "Enter" Space "Space" Tab "Tab" Escape "Escape"
    Backquote "Backquote" Minus "Minus" Equal "Equal"
    BracketLeft "BracketLeft" BracketRight "BracketRight" Backslash "Backslash"
    Semicolon "Semicolon" Quote "Quote" Comma "Comma" Period "Period" Slash "Slash"
    IntlBackslash "IntlBackslash"
    Numpad0 "Numpad0" Numpad1 "Numpad1" Numpad2 "Numpad2" Numpad3 "Numpad3"
    Numpad4 "Numpad4" Numpad5 "Numpad5" Numpad6 "Numpad6" Numpad7 "Numpad7"
    Numpad8 "Numpad8" Numpad9 "Numpad9" NumpadAdd "NumpadAdd"
    NumpadSubtract "NumpadSubtract" NumpadMultiply "NumpadMultiply"
    NumpadDivide "NumpadDivide" NumpadDecimal "NumpadDecimal"
}

impl Key {
    /// The key with this letter on a US keyboard.
    fn with_letter(letter: char) -> Option<Self> {
        let index = letter.to_ascii_uppercase() as usize;
        let from_a = index.checked_sub('A' as usize)?;
        Self::ALL[..=Key::Z as usize].get(from_a).copied()
    }

    /// The name for the player. `label` is the sign on the key.
    fn shown(self, label: Option<char>) -> String {
        use Key::*;
        let name = match self {
            Left => "←",
            Right => "→",
            Up => "↑",
            Down => "↓",
            Home | End | PageUp | PageDown | Insert | Delete | Backspace | Enter | Space | Tab => {
                return tr(self.name()).to_string();
            }
            Escape => return tr("Esc").to_string(),
            Backquote => "`",
            Minus => "-",
            Equal => "=",
            BracketLeft => "[",
            BracketRight => "]",
            Backslash | IntlBackslash => "\\",
            Semicolon => ";",
            Quote => "'",
            Comma => ",",
            Period => ".",
            Slash => "/",
            NumpadAdd => "Num +",
            NumpadSubtract => "Num -",
            NumpadMultiply => "Num *",
            NumpadDivide => "Num /",
            NumpadDecimal => "Num ,",
            Numpad0 => "Num 0",
            Numpad1 => "Num 1",
            Numpad2 => "Num 2",
            Numpad3 => "Num 3",
            Numpad4 => "Num 4",
            Numpad5 => "Num 5",
            Numpad6 => "Num 6",
            Numpad7 => "Num 7",
            Numpad8 => "Num 8",
            Numpad9 => "Num 9",
            _ => self.name(),
        };
        let Some(label) = label.filter(|_| self.has_sign()) else {
            return name.to_string();
        };
        // There is no capital ß on a key.
        let mut capital = label.to_uppercase();
        let first = capital.next().filter(|_| capital.next().is_none());
        first.unwrap_or(label).to_string()
    }

    /// What is printed on it depends on the keyboard.
    pub(super) fn has_sign(self) -> bool {
        self <= Key::Digit9 || (Key::Backquote..Key::Numpad0).contains(&self)
    }

    /// Writes something when pressed alone.
    fn types(self) -> bool {
        self <= Key::Digit9 || self >= Key::Backquote || self == Key::Space
    }
}

/// A key with the modifiers held down. Left and right ones are the same; on
/// macOS Command counts as Ctrl.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Chord {
    pub key: Key,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Chord {
    pub fn new(key: Key) -> Self {
        Self {
            key,
            shift: false,
            ctrl: false,
            alt: false,
        }
    }

    /// Without a Delete key, as on a MacBook, Backspace stands for it. Typing
    /// text is the only place where the two differ.
    fn deleting(self) -> Self {
        match self.key {
            Key::Backspace => Self {
                key: Key::Delete,
                ..self
            },
            _ => self,
        }
    }
}

impl Chord {
    fn write_modifiers(self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.write_modifiers(f)?;
        f.write_str(self.key.name())
    }
}

/// The text is no chord.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

impl FromStr for Chord {
    type Err = Unreadable;

    fn from_str(text: &str) -> Result<Self, Unreadable> {
        let mut parts = text.split('+').rev();
        let name = parts.next().unwrap_or_default();
        let key = Key::ALL.iter().find(|key| key.name() == name);
        let mut chord = Chord::new(*key.ok_or(Unreadable)?);
        for part in parts {
            let held = match part {
                "Shift" => &mut chord.shift,
                "Ctrl" => &mut chord.ctrl,
                "Alt" => &mut chord.alt,
                _ => return Err(Unreadable),
            };
            if std::mem::replace(held, true) {
                return Err(Unreadable);
            }
        }
        Ok(chord)
    }
}

/// What a command is assigned to.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Shortcut {
    pub chord: Chord,
    /// The key is the one with this letter on it, wherever that is. Otherwise
    /// its place counts, whatever is printed there.
    pub printed: bool,
}

impl Shortcut {
    /// Whether this press is meant.
    pub fn fits(&self, press: Press) -> bool {
        let key = if self.printed {
            press.letter()
        } else {
            Some(press.chord.key)
        };
        key.is_some_and(|key| self.chord == Chord { key, ..press.chord })
    }

    /// The press that is meant on this keyboard, if one of its keys has the
    /// letter. `labels` tells what a key writes without modifiers, as far as it
    /// is known.
    pub fn press(&self, labels: impl Fn(Key) -> Option<char>) -> Option<Press> {
        let letter = |key: Key| labels(key).and_then(Key::with_letter);
        let mut keys = Key::ALL.iter().copied();
        let key = keys.find(|key| self.printed && letter(*key) == Some(self.chord.key));
        let key = key.unwrap_or(self.chord.key);
        let press = Press {
            label: labels(key),
            ..Press::new(Chord { key, ..self.chord })
        };
        Some(press).filter(|press| self.fits(*press))
    }
}

/// A key of a shortcut as the help draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cap {
    Name(String),
    /// An arrow, by the name of its icon.
    Icon(&'static str),
}

impl Shortcut {
    /// The key on this keyboard, what is printed on it, and whether Command
    /// stands for Ctrl.
    fn on(&self, labels: impl Fn(Key) -> Option<char>, mac: bool) -> (Key, Option<char>, bool) {
        let press = self.press(&labels);
        let key = press.map_or(self.chord.key, |press| press.chord.key);
        let label = if self.printed {
            let mut name = self.chord.key.name().chars();
            name.next().map(|letter| letter.to_ascii_lowercase())
        } else {
            labels(key)
        };
        // Turkish has two of them, and the one with a dot keeps it as a capital.
        let dotless = |key: &Key| labels(*key) == Some('ı');
        let label = match label {
            Some('i') if Key::ALL.iter().any(dotless) => Some('İ'),
            label => label,
        };
        let command = mac
            && !Press {
                label,
                ..Press::new(self.chord)
            }
            .kept_by_macos();
        (key, label, command)
    }

    /// The names of the modifiers in the language of the game.
    fn modifiers<'a>(&self, ctrl: &'a str) -> impl Iterator<Item = &'a str> {
        let Chord {
            shift,
            ctrl: c,
            alt,
            ..
        } = self.chord;
        let names = [(c, ctrl), (alt, tr("Alt")), (shift, tr("Shift"))];
        names
            .into_iter()
            .filter(|(held, _)| *held)
            .map(|(_, name)| name)
    }

    /// The keys as this player knows them: the signs that `labels` tells, and
    /// the names in the language of the game. `mac` names Command, which stands
    /// for Ctrl there.
    pub fn shown(&self, labels: impl Fn(Key) -> Option<char>, mac: bool) -> String {
        let (key, label, command) = self.on(labels, mac);
        let ctrl = if command { tr("Cmd") } else { ctrl_name(mac) };
        let mut names: Vec<&str> = self.modifiers(ctrl).collect();
        let key = key.shown(label);
        names.push(&key);
        names.join("+")
    }

    /// The same, one by one. Where both Command and Ctrl work, both are named.
    pub fn caps(&self, labels: impl Fn(Key) -> Option<char>, mac: bool) -> Vec<Cap> {
        let (key, label, command) = self.on(labels, mac);
        let both = format!("{}/{}", tr("Cmd"), ctrl_name(mac));
        let ctrl = if command { &both } else { ctrl_name(mac) };
        let names = self.modifiers(ctrl).map(|name| Cap::Name(name.to_string()));
        let key = match key {
            Key::Left => Cap::Icon("arrow_left"),
            Key::Right => Cap::Icon("arrow_right"),
            Key::Up => Cap::Icon("arrow_up"),
            Key::Down => Cap::Icon("arrow_down"),
            _ => Cap::Name(key.shown(label)),
        };
        names.chain([key]).collect()
    }
}

/// Apple prints the same name on its keyboards in all countries.
fn ctrl_name(mac: bool) -> &'static str {
    if mac {
        "Ctrl"
    } else {
        tr("Ctrl")
    }
}

/// By place, as almost all of them.
impl From<Chord> for Shortcut {
    fn from(chord: Chord) -> Self {
        Self {
            chord,
            printed: false,
        }
    }
}

/// A printed letter stands in quotes: `Ctrl+'Z'`.
impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if !self.printed {
            return self.chord.fmt(f);
        }
        self.chord.write_modifiers(f)?;
        write!(f, "'{}'", self.chord.key.name())
    }
}

impl FromStr for Shortcut {
    type Err = Unreadable;

    fn from_str(text: &str) -> Result<Self, Unreadable> {
        let Some(quoted) = text.strip_suffix('\'') else {
            return text.parse().map(Chord::into);
        };
        let (modifiers, letter) = quoted.split_once('\'').ok_or(Unreadable)?;
        let chord: Chord = format!("{modifiers}{letter}").parse()?;
        let printed = letter == chord.key.name() && chord.key <= Key::Z;
        printed.then_some(Self { chord, printed }).ok_or(Unreadable)
    }
}

/// What the keyboard reports when a key goes down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    pub chord: Chord,
    /// What the key writes without modifiers, if the system tells it.
    pub label: Option<char>,
    /// What the press writes with its modifiers.
    pub typed: Option<char>,
    /// The key was held down.
    pub repeat: bool,
}

impl Press {
    /// A press on a US keyboard.
    pub fn new(chord: Chord) -> Self {
        Self {
            chord,
            label: None,
            typed: None,
            repeat: false,
        }
    }

    /// Whether macOS does something else with Command and this key. There only
    /// the real Ctrl key reaches the editor.
    pub fn kept_by_macos(self) -> bool {
        use Key::*;
        // Quit, hide and minimize go by the letter, and the key for the next window by its
        // accent. The full screen of the game goes by the place.
        let letter = self.letter().unwrap_or(self.chord.key);
        matches!(letter, Q | H | M)
            || matches!(self.chord.key, Space | F)
            || matches!(self.label, Some('`' | '´'))
            || (self.chord.shift && matches!(self.chord.key, Digit3 | Digit4 | Digit5))
    }

    /// The press as this command knows it: inside the editor Backspace is
    /// Delete, but in the song list it corrects the search.
    fn seen_by(self, command: Command) -> Self {
        let chord = match command {
            Command::Open => self.chord,
            _ => self.chord.deleting(),
        };
        Self { chord, ..self }
    }

    /// The letter on the key, as the key that has it on a US keyboard. Where
    /// other letters are printed than Latin ones, or nothing is known, the place
    /// stands for it.
    fn letter(&self) -> Option<Key> {
        match self.label {
            // The Latin letters with accents end here.
            Some(label) if label < '\u{250}' => Key::with_letter(label),
            _ => Some(self.chord.key),
        }
    }

    /// The shortcut that a command gets when the player presses this for it.
    fn shortcut_for(&self, command: Command) -> Shortcut {
        let defaults = original().chords(command);
        if let Some(default) = defaults.iter().find(|own| own.fits(*self)) {
            return *default;
        }
        let letter = self.label.and_then(Key::with_letter);
        let letter = letter.filter(|_| goes_by_letter(command));
        Shortcut {
            chord: Chord {
                key: letter.unwrap_or(self.chord.key),
                ..self.chord
            },
            printed: letter.is_some(),
        }
    }
}

/// What a shortcut does on a keyboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Works,
    /// A printed letter and a place have met on this key, and the letter or the
    /// player's own choice comes first.
    Taken(Command),
    /// No key has this letter. This is known only when all keys have told their
    /// signs; until then the shortcut counts as working.
    NoKey,
}

/// Why a chord cannot be assigned or removed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Esc, Tab and F11 always do the same. Without them nobody could leave or
    /// find the help that repairs a wrong assignment.
    Fixed,
    /// The song list needs this key itself.
    SongList,
    /// The editor could not be opened any more.
    OnlyWayIn,
}

impl Refusal {
    /// Why, for the player; a key for [`tr`](crate::i18n::tr).
    pub fn text(self) -> &'static str {
        match self {
            Refusal::Fixed => "This key always has the same meaning.",
            Refusal::SongList => "The song list needs this key.",
            Refusal::OnlyWayIn => "The editor needs a key to open it.",
        }
    }
}

/// The chords of all commands.
#[derive(Clone, Debug, PartialEq)]
pub struct Keymap {
    /// By `Command as usize`.
    chords: Vec<Vec<Shortcut>>,
}

impl Default for Keymap {
    fn default() -> Self {
        original().clone()
    }
}

/// The chords of the original, and F1 for the help as everywhere in the game.
pub(super) fn original() -> &'static Keymap {
    static ORIGINAL: OnceLock<Keymap> = OnceLock::new();
    ORIGINAL.get_or_init(|| {
        let chords = |command: &Command| {
            let keys = command.default_keys().iter();
            let chords = keys.map(|text| text.parse().expect("the table is tested"));
            chords.collect()
        };
        Keymap {
            chords: Command::ALL.iter().map(chords).collect(),
        }
    })
}

/// The song list opens the editor, all other commands exist only inside. The
/// same chord may mean something in both places.
fn same_place(a: Command, b: Command) -> bool {
    (a == Command::Open) == (b == Command::Open)
}

/// The chord that a command keeps whatever the player does.
fn fixed_chord(command: Command) -> Option<Shortcut> {
    let key = match command {
        Command::Help => Key::Tab,
        Command::Leave => Key::Escape,
        _ => return None,
    };
    Some(Chord::new(key).into())
}

/// Keys with one meaning in every mode, also with modifiers. F11 is the full
/// screen everywhere in the game, and F12 takes a picture of it.
fn is_fixed(key: Key) -> bool {
    matches!(key, Key::Tab | Key::Escape | Key::F11 | Key::F12)
}

/// Whether the song list uses this chord. Everything that writes goes into its
/// search, and it does not look at modifiers for the other keys. On Windows
/// Ctrl with Alt is the key AltGr, which writes as well.
fn in_song_list(chord: Chord) -> bool {
    use Key::*;
    if chord.key.types() {
        // Full screen, MIDI import and reading the song folders again must
        // still be reachable after changing the key that opens the editor.
        return !chord.ctrl || chord.alt || matches!(chord.key, F | M | R);
    }
    matches!(
        chord.key,
        Left | Right
            | Up
            | Down
            | PageUp
            | PageDown
            | Home
            | End
            | F1
            | F3
            | F4
            | F5
            | F6
            | F8
            | F9
            | Tab
            | Backspace
            | Enter
            | Escape
            | F11
            | F12
    )
}

impl Keymap {
    pub fn chords(&self, command: Command) -> &[Shortcut] {
        &self.chords[command as usize]
    }

    /// The command of a key press in the editor.
    pub fn command(&self, press: Press) -> Option<Command> {
        match press.chord.key {
            Key::Escape => return Some(Command::Leave),
            Key::Tab => return Some(Command::Help),
            _ => {}
        }
        let press = press.seen_by(Command::Save);
        self.exact(press, Command::Save)
            .or_else(|| self.with_stray_modifier(press))
    }

    /// The keys to name to somebody who wants to stop what is playing: the two
    /// horizontal arrows. One that means something else now may let the song go
    /// on. Then it is the key that has its usual command, and without any such
    /// key the same for the other two arrows.
    pub fn stop_keys(&self) -> Vec<Shortcut> {
        use Command::*;
        let stops_here = |arrow| match self.command(Press::new(Chord::new(arrow))) {
            Some(command) => stops(command).is_some(),
            None => stops_without_command(arrow).is_some(),
        };
        let key = |(arrow, usual): (Key, Command)| match stops_here(arrow) {
            true => Some(Chord::new(arrow).into()),
            false => self.chords(usual).first().copied(),
        };
        let notes = [(Key::Left, PreviousNote), (Key::Right, NextNote)];
        let lines = [(Key::Up, PreviousLine), (Key::Down, NextLine)];
        let pairs = [notes, lines].into_iter();
        let mut keys = pairs.map(|pair| pair.into_iter().filter_map(key).collect::<Vec<_>>());
        keys.find(|keys| !keys.is_empty()).unwrap_or_default()
    }

    /// Whether this press opens the editor from the song list.
    pub fn opens(&self, press: Press) -> bool {
        self.exact(press, Command::Open).is_some()
    }

    /// Whether one of its shortcuts reaches this command on the keyboard that
    /// `labels` knows.
    pub fn reach(
        &self,
        command: Command,
        shortcut: Shortcut,
        labels: impl Fn(Key) -> Option<char>,
    ) -> Reach {
        let Some(press) = shortcut.press(&labels) else {
            // On Linux a key tells its sign only when it is pressed. The letter
            // may be on one that has not told it yet.
            let silent = |key: &Key| key.has_sign() && labels(*key).is_none();
            let unsure = Key::ALL.iter().any(silent);
            return if unsure { Reach::Works } else { Reach::NoKey };
        };
        if command == Command::Open && self.opens(press) {
            return Reach::Works;
        }
        match self.command(press) {
            Some(other) if other != command => Reach::Taken(other),
            Some(_) => Reach::Works,
            None => Reach::NoKey,
        }
    }

    /// The command with exactly this chord, among those that exist in the same
    /// place as `place`. On another keyboard than the one where they were
    /// assigned a letter and a place can meet on one key; then the command that
    /// the player gave it wins.
    fn exact(&self, press: Press, place: Command) -> Option<Command> {
        let mut usual = None;
        for command in Command::ALL.iter().copied() {
            let found = self.chords(command).iter().find(|own| own.fits(press));
            let Some(found) = found.filter(|_| same_place(command, place)) else {
                continue;
            };
            if !original().chords(command).contains(found) {
                return Some(command);
            }
            usual = usual.or(Some(command));
        }
        usual
    }

    /// Where the original looks at modifiers only for another command on the
    /// same key, a hand may be slow to let go of them: after Ctrl+Up the space
    /// bar plays the note at once, and Ctrl+S saves.
    fn with_stray_modifier(&self, press: Press) -> Option<Command> {
        use Command::*;
        let Chord {
            shift, ctrl, alt, ..
        } = press.chord;
        // At first Shift may still mean something, as in Shift+S.
        [shift, false].into_iter().find_map(|kept| {
            let chord = Chord {
                shift: kept,
                ..Chord::new(press.chord.key)
            };
            let command = self.exact(Press { chord, ..press }, Save)?;
            let forgiven = match command {
                Lengthen | Reload | FixBreaks | Golden | Freestyle | ShiftText | EditText
                | EditBpm => true,
                Save | PlayNoteSong | MedleyStart | GoToMedleyStart | Preview => ctrl || alt,
                _ => false,
            };
            forgiven.then_some(command)
        })
    }

    /// The shortcut of a command that this press is.
    pub(super) fn meant(&self, command: Command, press: Press) -> Option<&Shortcut> {
        let press = press.seen_by(command);
        self.chords(command).iter().find(|own| own.fits(press))
    }

    /// The commands that would lose a chord if `command` got this one. Usually
    /// that is one at most.
    pub fn taken_by(&self, command: Command, press: Press) -> Result<Vec<Command>, Refusal> {
        let press = press.seen_by(command);
        if is_fixed(press.chord.key) && fixed_chord(command) != Some(press.chord.into()) {
            return Err(Refusal::Fixed);
        }
        if command == Command::Open && in_song_list(press.chord) {
            return Err(Refusal::SongList);
        }
        let has = |other: &Command| self.chords(*other).iter().any(|own| own.fits(press));
        Ok(others(command).filter(has).collect())
    }

    /// Give a chord to a command, instead of one of its own or in addition to
    /// them. The commands that had it lose it and are returned.
    pub fn assign(
        &mut self,
        command: Command,
        press: Press,
        instead: Option<Shortcut>,
    ) -> Result<Vec<Command>, Refusal> {
        let losers = self.taken_by(command, press)?;
        let press = press.seen_by(command);
        for loser in &losers {
            self.chords[*loser as usize].retain(|own| !own.fits(press));
        }
        let chords = &mut self.chords[command as usize];
        let instead = instead.filter(|old| Some(*old) != fixed_chord(command));
        let old = chords.iter().position(|own| Some(*own) == instead);
        let has = chords.iter().any(|own| own.fits(press));
        match old {
            // The new one takes the place of the old one.
            Some(old) if !has => chords[old] = press.shortcut_for(command),
            None if !has => chords.push(press.shortcut_for(command)),
            Some(old) if !chords[old].fits(press) => {
                chords.remove(old);
            }
            _ => {}
        }
        Ok(losers)
    }

    /// Take a chord from a command.
    pub fn remove(&mut self, command: Command, chord: Shortcut) -> Result<(), Refusal> {
        if fixed_chord(command) == Some(chord) {
            return Err(Refusal::Fixed);
        }
        let chords = &mut self.chords[command as usize];
        if command == Command::Open && chords[..] == [chord] {
            return Err(Refusal::OnlyWayIn);
        }
        chords.retain(|own| *own != chord);
        Ok(())
    }

    /// Give a command the chords of the original again, if it has others.
    /// Commands to which the player has given one of them on this keyboard lose
    /// it and are returned. Where two chords of the original meet on one key, as
    /// on a Dvorak keyboard, both commands keep theirs, as in the original.
    /// `labels` tells what a key writes without modifiers, as far as it is
    /// known.
    pub fn reset(
        &mut self,
        command: Command,
        labels: impl Fn(Key) -> Option<char>,
    ) -> Vec<Command> {
        if !self.changed(command) {
            return Vec::new();
        }
        let chords = original().chords(command);
        let presses = chords.iter().filter_map(|own| own.press(&labels));
        let presses: Vec<Press> = presses.collect();
        let losers = others(command)
            .filter(|other| {
                let own = &mut self.chords[*other as usize];
                let before = own.len();
                let usual = original().chords(*other);
                own.retain(|own| {
                    usual.contains(own) || !presses.iter().any(|press| own.fits(*press))
                });
                own.len() < before
            })
            .collect();
        self.chords[command as usize] = chords.to_vec();
        losers
    }

    /// Give all commands the chords of the original again.
    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    /// Whether a command has other chords than in the original.
    pub fn changed(&self, command: Command) -> bool {
        self.chords(command) != original().chords(command)
    }

    /// What the shortcut file holds: the id and the chords of every command
    /// that differs from the original. An empty list is a command without a
    /// key.
    pub fn stored(&self) -> Vec<(String, Vec<String>)> {
        let changed = Command::ALL
            .iter()
            .filter(|command| self.changed(**command));
        changed
            .map(|command| {
                let chords = self.chords(*command).iter().map(Shortcut::to_string);
                (command.id().to_string(), chords.collect())
            })
            .collect()
    }

    /// Read what [`stored`](Self::stored) wrote. An entry that makes no sense
    /// leaves its command as in the original. If two commands claim a chord,
    /// one that the file names comes before one with its usual keys. Whether a
    /// letter and a place are the same key depends on the keyboard, so that is
    /// left to the press.
    pub fn from_stored<'a, C>(entries: impl IntoIterator<Item = (&'a str, C)>) -> Self
    where
        C: IntoIterator,
        C::Item: AsRef<str>,
    {
        let mut map = Self::default();
        let mut order = Vec::new();
        for (id, chords) in entries {
            let chords = chords.into_iter().map(|text| text.as_ref().parse());
            let chords: Result<Vec<Shortcut>, _> = chords.collect();
            if let (Some(command), Ok(chords)) = (Command::from_id(id), chords) {
                if allowed(command, &chords) && !order.contains(&command) {
                    map.chords[command as usize] = chords;
                    order.push(command);
                }
            }
        }
        let named = order.len();
        let all = Command::ALL.iter().copied();
        order.extend(
            all.filter(|c| !order[..named].contains(c))
                .collect::<Vec<_>>(),
        );
        let mut taken = HashSet::new();
        for command in order {
            let open = command == Command::Open;
            map.chords[command as usize].retain(|chord| taken.insert((open, *chord)));
        }
        map
    }
}

fn others(command: Command) -> impl Iterator<Item = Command> {
    let all = Command::ALL.iter().copied();
    all.filter(move |other| *other != command && same_place(*other, command))
}

/// These commands stay on their letter when the keyboard changes.
fn goes_by_letter(command: Command) -> bool {
    matches!(command, Command::Undo | Command::Redo)
}

/// Whether a list from the shortcut file could have come from the help.
fn allowed(command: Command, chords: &[Shortcut]) -> bool {
    let fixed = fixed_chord(command);
    let own = |Shortcut { chord, printed }: Shortcut| {
        let possible = match command {
            Command::Open => !in_song_list(chord),
            _ => Some(chord.into()) == fixed || !is_fixed(chord.key),
        };
        possible && chord == chord.deleting() && (!printed || goes_by_letter(command))
    };
    chords.iter().all(|shortcut| own(*shortcut))
        && fixed.is_none_or(|fixed| chords.contains(&fixed))
        && (command != Command::Open || !chords.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(chord: &str) -> Press {
        Press::new(chord.parse().unwrap())
    }

    /// A key of another keyboard: its place and what is printed on it.
    fn printed(chord: &str, label: char) -> Press {
        Press {
            label: Some(label),
            ..press(chord)
        }
    }

    fn shortcut(text: &str) -> Shortcut {
        text.parse().unwrap()
    }

    fn command(chord: &str) -> Option<Command> {
        Keymap::default().command(press(chord))
    }

    /// The writing keys of a US keyboard, row by row.
    const WRITING: [Key; 47] = {
        use Key::*;
        [
            Backquote,
            Digit1,
            Digit2,
            Digit3,
            Digit4,
            Digit5,
            Digit6,
            Digit7,
            Digit8,
            Digit9,
            Digit0,
            Minus,
            Equal, //
            Q,
            W,
            E,
            R,
            T,
            Y,
            U,
            I,
            O,
            P,
            BracketLeft,
            BracketRight,
            Backslash, //
            A,
            S,
            D,
            F,
            G,
            H,
            J,
            K,
            L,
            Semicolon,
            Quote, //
            Z,
            X,
            C,
            V,
            B,
            N,
            M,
            Comma,
            Period,
            Slash,
        ]
    };
    /// What other keyboards have there.
    const US: &str = "`1234567890-=qwertyuiop[]\\asdfghjkl;'zxcvbnm,./";
    const GERMAN: &str = "^1234567890ß´qwertzuiopü+#asdfghjklöäyxcvbnm,.-";
    const FRENCH: &str = "²&é\"'(-è_çà)=azertyuiop^$*qsdfghjklmùwxcvbn,;:!";
    const DVORAK: &str = "`1234567890[]',.pyfgcrl/=\\aoeuidhtns-;qjkxbmwvz";
    const TURKISH: &str = "\"1234567890*-fgğıodrnhpqwxuieaütkmlyşjövcçzsb.,";
    const GREEK: &str = "`1234567890-=;ςερτυθιοπ[]\\ασδφγηξκλ΄'ζχψωβνμ,./";

    fn labels(keyboard: &str) -> impl Fn(Key) -> Option<char> + Copy + '_ {
        move |key| match key {
            Key::NumpadAdd => Some('+'),
            Key::NumpadSubtract => Some('-'),
            Key::Space => Some(' '),
            _ => {
                let at = WRITING.iter().position(|writing| *writing == key)?;
                keyboard.chars().nth(at)
            }
        }
    }

    /// A press of the key at this place of a keyboard.
    fn press_on(keyboard: &str, chord: Chord) -> Press {
        Press {
            label: labels(keyboard)(chord.key),
            ..Press::new(chord)
        }
    }

    #[test]
    fn every_default_chord_runs_its_command() {
        let keymap = Keymap::default();
        for command in Command::ALL.iter().copied() {
            for chord in keymap.chords(command) {
                let press = Press::new(chord.chord);
                assert_eq!(chord.to_string().parse(), Ok(*chord));
                if command == Command::Open {
                    assert!(keymap.opens(press));
                    assert_eq!(keymap.command(press), None);
                } else {
                    assert_eq!(keymap.command(press), Some(command), "{chord}");
                    assert!(!keymap.opens(press));
                }
            }
        }
    }

    #[test]
    fn the_keys_that_stop_are_known_whatever_the_arrows_mean() {
        let press = |key| Press::new(Chord::new(key));
        let shown = |keymap: &Keymap| {
            let keys = keymap.stop_keys();
            keys.iter().map(Shortcut::to_string).collect::<Vec<_>>()
        };
        let mut keymap = Keymap::default();
        assert_eq!(shown(&keymap), ["Left", "Right"]);
        // Without a command they stop too, as they do with one that stops.
        let left = Chord::new(Key::Left).into();
        keymap.remove(Command::PreviousNote, left).unwrap();
        assert_eq!(shown(&keymap), ["Left", "Right"]);
        let right = press(Key::Right);
        keymap.assign(Command::NoteUp, right, None).unwrap();
        assert_eq!(shown(&keymap), ["Left", "Right"]);
        // The song goes on while notes become golden.
        keymap.assign(Command::Golden, right, None).unwrap();
        assert_eq!(shown(&keymap), ["Left"]);
        let j = press(Key::J);
        keymap.assign(Command::NextNote, j, None).unwrap();
        assert_eq!(shown(&keymap), ["Left", "J"]);
        // Neither the arrows nor their commands are left.
        keymap.remove(Command::NextNote, j.chord.into()).unwrap();
        let left = press(Key::Left);
        keymap.assign(Command::Lengthen, left, None).unwrap();
        assert_eq!(shown(&keymap), ["Up", "Down"]);
        for key in [Key::Up, Key::Down] {
            keymap.assign(Command::Golden, press(key), None).unwrap();
        }
        assert_eq!(keymap.stop_keys(), []);
    }

    #[test]
    fn no_chord_means_two_things() {
        let keymap = Keymap::default();
        let mut seen = HashSet::new();
        for command in Command::ALL.iter() {
            for chord in keymap.chords(*command) {
                assert!(seen.insert(chord.chord), "{chord} twice, also {command:?}");
            }
        }
    }

    #[test]
    fn names_are_unique_and_readable_again() {
        let mut names = HashSet::new();
        for key in Key::ALL.iter().copied() {
            assert!(names.insert(key.name()), "{key:?}");
            for bits in 0..8 {
                let chord = Chord {
                    key,
                    shift: bits & 1 > 0,
                    ctrl: bits & 2 > 0,
                    alt: bits & 4 > 0,
                };
                assert_eq!(chord.to_string().parse(), Ok(chord));
            }
        }
        for text in [
            "",
            "+",
            "Ctrl",
            "Ctrl+",
            "ctrl+S",
            "Ctrl+Ctrl+S",
            "Ctrl S",
            "Hyper+S",
        ] {
            assert_eq!(text.parse::<Chord>(), Err(Unreadable), "{text}");
        }
        for text in [
            "'", "''", "Z'", "'Z", "'5'", "'Tab'", "'z'", "''Z'", "'Ctrl+Z'",
        ] {
            assert_eq!(text.parse::<Shortcut>(), Err(Unreadable), "{text}");
        }
        assert_eq!(shortcut("Shift+'Z'").to_string(), "Shift+'Z'");
        assert_ne!(shortcut("Shift+'Z'"), shortcut("Shift+Z"));
        // The order of the modifiers does not matter.
        assert_eq!("Shift+Ctrl+P".parse::<Chord>(), "Ctrl+Shift+P".parse());
    }

    #[test]
    fn some_keys_do_not_mind_a_stray_modifier() {
        use Command::*;
        const ANY: &str = "Shift Ctrl Alt Ctrl+Alt Ctrl+Shift Alt+Shift Ctrl+Alt+Shift";
        for (key, always, tolerant) in [
            // The original looks for the other command of the key and takes
            // everything else for this one.
            ("S", Save, "Ctrl Alt Ctrl+Alt Ctrl+Shift Alt+Shift"),
            ("Space", PlayNoteSong, "Ctrl Alt Ctrl+Alt Alt+Shift"),
            ("A", MedleyStart, "Ctrl Alt Ctrl+Alt Ctrl+Shift"),
            ("J", GoToMedleyStart, "Ctrl Ctrl+Alt Ctrl+Shift Alt+Shift"),
            ("K", Preview, "Ctrl Alt Ctrl+Alt Ctrl+Shift"),
            // These are alone on their key, and it does not look at modifiers.
            ("Backquote", Lengthen, ANY),
            ("R", Reload, ANY),
            ("T", FixBreaks, ANY),
            ("G", Golden, ANY),
            ("F", Freestyle, ANY),
            ("Period", ShiftText, ANY),
            ("F4", EditText, ANY),
            ("F5", EditBpm, ANY),
        ] {
            for held in tolerant.split(' ') {
                let chord = format!("{held}+{key}");
                assert_eq!(command(&chord), Some(always), "{chord}");
            }
        }
        for (chord, expected) in [
            // These mean something themselves.
            ("Shift+S", Some(SaveRelative)),
            ("Shift+Space", Some(PlayNoteTones)),
            ("Ctrl+Shift+Space", Some(PlayNoteBoth)),
            ("Shift+A", Some(MedleyEnd)),
            ("Shift+J", Some(GoToMedleyEnd)),
            ("Alt+J", Some(PlayMedley)),
            ("Shift+K", Some(GoToPreview)),
            ("Ctrl+P", None),
            ("Alt+N", Some(SingRest)),
            ("Ctrl+N", None),
        ] {
            assert_eq!(command(chord), expected, "{chord}");
        }
    }

    #[test]
    fn help_and_leaving_work_with_every_modifier() {
        for chord in ["Tab", "Shift+Tab", "Ctrl+Alt+Tab"] {
            assert_eq!(command(chord), Some(Command::Help));
        }
        for chord in ["Escape", "Ctrl+Shift+Escape"] {
            assert_eq!(command(chord), Some(Command::Leave));
        }
    }

    #[test]
    fn backspace_stands_for_delete() {
        assert_eq!(command("Ctrl+Backspace"), Some(Command::DeleteNote));
        assert_eq!(command("Shift+Backspace"), Some(Command::DeleteLine));
        let mut keymap = Keymap::default();
        keymap
            .assign(Command::Golden, press("Backspace"), None)
            .unwrap();
        assert_eq!(keymap.command(press("Delete")), Some(Command::Golden));
    }

    #[test]
    fn undo_goes_by_the_printed_letter() {
        let keymap = Keymap::default();
        // A German keyboard: Z and Y have changed places.
        for (place, label, expected) in [
            ("Ctrl+Y", 'z', Some(Command::Undo)),
            ("Ctrl+Z", 'y', Some(Command::Redo)),
            // On a French one W is where Z is, and Z where W is.
            ("Ctrl+W", 'Z', Some(Command::Undo)),
            ("Ctrl+Z", 'w', None),
            // Turkish Q keyboard, Greek and Russian letters: the place counts.
            ("Ctrl+Z", 'ζ', Some(Command::Undo)),
            ("Ctrl+Y", 'н', Some(Command::Redo)),
            // Dvorak has the semicolon there, and the Turkish F keyboard ğ
            // where E is: Latin letters too.
            ("Ctrl+Z", ';', None),
            ("Ctrl+Z", 'ğ', None),
            ("Ctrl+Slash", 'z', Some(Command::Undo)),
        ] {
            assert_eq!(
                keymap.command(printed(place, label)),
                expected,
                "{place} {label}"
            );
        }
        // All other commands go by the place.
        let press = printed("Slash", '-');
        assert_eq!(keymap.command(press), Some(Command::SplitLine));
        assert_eq!(keymap.command(printed("Y", 'z')), None);
    }

    #[test]
    fn a_new_chord_replaces_the_old_one() {
        let mut keymap = Keymap::default();
        assert_eq!(
            keymap.assign(Command::Golden, press("B"), Some(shortcut("G"))),
            Ok(vec![])
        );
        assert_eq!(keymap.command(press("B")), Some(Command::Golden));
        assert_eq!(keymap.command(press("G")), None);
        assert_eq!(keymap.assign(Command::Golden, press("G"), None), Ok(vec![]));
        assert_eq!(keymap.chords(Command::Golden).len(), 2);
        assert!(keymap.changed(Command::Golden));
        assert_eq!(keymap.remove(Command::Golden, shortcut("B")), Ok(()));
        assert!(!keymap.changed(Command::Golden));
    }

    #[test]
    fn a_new_chord_takes_the_place_of_one_old_one() {
        use Command::VoiceUp;
        let own = |chords: &str| chords.split(' ').map(shortcut).collect::<Vec<_>>();
        for (old, new, expected) in [
            ("Ctrl+Alt+PageUp", "Home", "Home NumpadAdd"),
            ("NumpadAdd", "Home", "Ctrl+Alt+PageUp Home"),
            // One that it has already.
            ("NumpadAdd", "NumpadAdd", "Ctrl+Alt+PageUp NumpadAdd"),
            ("NumpadAdd", "Ctrl+Alt+PageUp", "Ctrl+Alt+PageUp"),
            ("Ctrl+Alt+PageUp", "NumpadAdd", "NumpadAdd"),
            // One that it does not have.
            ("End", "Home", "Ctrl+Alt+PageUp NumpadAdd Home"),
        ] {
            let mut keymap = Keymap::default();
            let lost = keymap.assign(VoiceUp, press(new), Some(shortcut(old)));
            assert_eq!(lost, Ok(vec![]));
            assert_eq!(keymap.chords(VoiceUp), own(expected), "{old} {new}");
        }
    }

    #[test]
    fn a_taken_chord_leaves_its_command() {
        let mut keymap = Keymap::default();
        let taken = keymap.taken_by(Command::Golden, press("F"));
        assert_eq!(taken, Ok(vec![Command::Freestyle]));
        assert_eq!(
            keymap.chords(Command::Freestyle).len(),
            1,
            "only a question"
        );
        let loser = keymap.assign(Command::Golden, press("F"), Some(shortcut("G")));
        assert_eq!(loser, Ok(vec![Command::Freestyle]));
        assert!(keymap.chords(Command::Freestyle).is_empty());
        assert_eq!(keymap.command(press("F")), Some(Command::Golden));
        // Giving it back takes it from the other one.
        assert_eq!(
            keymap.reset(Command::Freestyle, labels(US)),
            [Command::Golden]
        );
        assert!(keymap.chords(Command::Golden).is_empty());
        keymap.reset_all();
        assert_eq!(keymap, Keymap::default());
    }

    #[test]
    fn an_assigned_chord_comes_before_a_stray_modifier() {
        let mut keymap = Keymap::default();
        keymap
            .assign(Command::Golden, press("Ctrl+S"), None)
            .unwrap();
        assert_eq!(keymap.command(press("Ctrl+S")), Some(Command::Golden));
        assert_eq!(keymap.command(press("S")), Some(Command::Save));
        assert_eq!(keymap.command(press("Alt+S")), Some(Command::Save));
        // The tolerance follows the command to its new key.
        let old = Some(shortcut("R"));
        keymap.assign(Command::Reload, press("B"), old).unwrap();
        assert_eq!(keymap.command(press("Ctrl+B")), Some(Command::Reload));
    }

    #[test]
    fn undo_and_places_meet_on_the_same_key() {
        use Command::*;
        let german = |chord: &str| press_on(GERMAN, press(chord).chord);
        // The key that prints Z is where Y is on a US keyboard.
        let mut keymap = Keymap::default();
        let key = german("Ctrl+Y");
        assert_eq!(keymap.assign(Golden, key, None), Ok(vec![Undo]));
        assert!(keymap.chords(Undo).is_empty());
        assert_eq!(keymap.command(key), Some(Golden));
        assert_eq!(keymap.reset(Undo, labels(GERMAN)), [Golden]);
        assert_eq!(keymap, Keymap::default());
        assert_eq!(keymap.command(key), Some(Undo));
        // The place of Z is another key, so undo does not take that.
        assert_eq!(
            keymap.assign(Golden, german("Ctrl+Z"), None),
            Ok(vec![Redo])
        );
        assert_eq!(keymap.reset(Undo, labels(GERMAN)), []);
        assert_eq!(keymap.command(german("Ctrl+Z")), Some(Golden));
        // Two commands from another keyboard can sit there; both lose it.
        let mut keymap = Keymap::default();
        keymap.assign(Golden, press("Ctrl+Y"), None).unwrap();
        keymap.reset(Redo, labels(GERMAN));
        let taken = keymap.taken_by(Freestyle, key);
        assert_eq!(taken, Ok(vec![Undo, Golden]));
        assert_eq!(keymap.assign(Freestyle, key, None), taken);
        assert_eq!(keymap.command(key), Some(Freestyle));
    }

    /// Dvorak has Z on the key that splits a note.
    #[test]
    fn original_chords_that_meet_on_a_key_stay_with_a_reset() {
        use Command::*;
        let mut keymap = Keymap::default();
        for command in [SplitNote, Undo] {
            assert_eq!(keymap.reset(command, labels(DVORAK)), []);
            assert_eq!(keymap, Keymap::default(), "{command:?} was as before");
            let home = press("Ctrl+Home");
            let old = keymap.chords(command)[0];
            keymap.assign(command, home, Some(old)).unwrap();
            assert_eq!(keymap.reset(command, labels(DVORAK)), []);
            assert_eq!(keymap, Keymap::default(), "{command:?} is as before");
        }
        // What the player has put there gives way, but only to a command that
        // gets its keys back.
        let key = press_on(DVORAK, press("Ctrl+Slash").chord);
        assert_eq!(keymap.assign(Golden, key, None), Ok(vec![Undo, SplitNote]));
        assert_eq!(keymap.reset(SplitNote, labels(DVORAK)), [Golden]);
        assert_eq!(keymap.reset(Undo, labels(DVORAK)), []);
        assert_eq!(keymap, Keymap::default());
        // The same key of a US keyboard, before the player had a German one.
        keymap.assign(Golden, press("Ctrl+Y"), None).unwrap();
        let before = keymap.clone();
        assert_eq!(keymap.reset(Undo, labels(GERMAN)), []);
        assert_eq!(keymap, before);
    }

    #[test]
    fn undo_can_move_to_any_key() {
        use Command::*;
        // The keyboard, the key and what undo has then.
        for (keyboard, chord, stored, losers) in [
            (GERMAN, "Ctrl+X", "Ctrl+'X'", &[][..]),
            // Its letter goes with it to another keyboard.
            (FRENCH, "Shift+Semicolon", "Shift+'M'", &[]),
            // Signs have different places everywhere, so for them the place
            // counts: `-` is not the key left of the equals sign here.
            (GERMAN, "Ctrl+Slash", "Ctrl+Slash", &[SplitNote]),
            (GERMAN, "NumpadSubtract", "NumpadSubtract", &[VoiceDown]),
            // Also where a letter is on a US keyboard.
            (FRENCH, "Shift+M", "Shift+M", &[DoubleBpm]),
            (DVORAK, "Ctrl+Z", "Ctrl+Z", &[]),
            (GREEK, "Ctrl+X", "Ctrl+X", &[]),
            (GERMAN, "F8", "F8", &[]),
            // The key that it has anyway.
            (GERMAN, "Ctrl+Y", "Ctrl+'Z'", &[]),
            (GREEK, "Ctrl+Z", "Ctrl+'Z'", &[]),
        ] {
            let mut keymap = Keymap::default();
            let press = press_on(keyboard, press(chord).chord);
            let lost = keymap.assign(Undo, press, Some(shortcut("Ctrl+'Z'")));
            assert_eq!(lost.as_deref(), Ok(losers), "{chord}");
            assert_eq!(keymap.chords(Undo), [shortcut(stored)], "{chord}");
            assert_eq!(keymap.command(press), Some(Undo), "{chord}");
            assert_eq!(stored_again(&keymap), keymap);
        }
        let mut keymap = Keymap::default();
        keymap
            .assign(Undo, press_on(GERMAN, press("Ctrl+Slash").chord), None)
            .unwrap();
        let other = press_on(GERMAN, press("Ctrl+Minus").chord);
        assert_eq!(keymap.command(other), Some(BpmDownLess));
    }

    #[test]
    fn what_the_player_assigned_wins_on_another_keyboard() {
        let mut keymap = Keymap::default();
        keymap
            .assign(Command::Golden, press("Ctrl+Y"), None)
            .unwrap();
        // Then a German keyboard is plugged in: Z for undo is on that key.
        assert_eq!(
            keymap.command(printed("Ctrl+Y", 'z')),
            Some(Command::Golden)
        );
        assert_eq!(keymap.command(printed("Ctrl+Z", 'z')), Some(Command::Undo));
    }

    #[test]
    fn a_shortcut_knows_its_key_on_a_keyboard() {
        for (keyboard, text, place) in [
            (US, "Ctrl+'Z'", Some("Ctrl+Z")),
            (GERMAN, "Ctrl+'Z'", Some("Ctrl+Y")),
            (GERMAN, "Ctrl+Z", Some("Ctrl+Z")),
            (FRENCH, "'M'", Some("Semicolon")),
            (DVORAK, "'Z'", Some("Slash")),
            (GREEK, "'Z'", Some("Z")),
            // No key has it.
            ("", "'Z'", Some("Z")),
            ("ü", "Backquote", Some("Backquote")),
            (&"-".repeat(47), "'Z'", None),
        ] {
            let press = shortcut(text).press(labels(keyboard));
            let found = press.map(|press| press.chord);
            assert_eq!(found, place.map(|place| super::tests::press(place).chord));
        }
    }

    /// Without a system that tells the signs, only the pressed keys are known.
    #[test]
    fn a_letter_is_missing_only_when_all_keys_are_known() {
        let keymap = Keymap::default();
        let reach = |command: Command, labels: &dyn Fn(Key) -> Option<char>| {
            keymap.reach(command, keymap.chords(command)[0], labels)
        };
        // A German keyboard after the first undo or redo, a French one after W.
        for (command, place, sign) in [
            (Command::Redo, Key::Y, 'z'),
            (Command::Undo, Key::Z, 'y'),
            (Command::Undo, Key::Z, 'w'),
        ] {
            let pressed = |key| (key == place).then_some(sign);
            assert_eq!(reach(command, &pressed), Reach::Works, "{sign}");
        }
        let all_but =
            |missing: Key| move |key: Key| (key.has_sign() && key != missing).then_some('x');
        for last in Key::ALL.iter().filter(|key| key.has_sign()) {
            assert_eq!(reach(Command::Undo, &all_but(*last)), Reach::Works);
        }
        // Keys without a sign never tell one.
        assert_eq!(reach(Command::Undo, &all_but(Key::Space)), Reach::NoKey);
    }

    #[test]
    fn a_shortcut_shows_what_is_on_the_key() {
        let german = labels(GERMAN);
        let shown = |text: &str, mac| shortcut(text).shown(german, mac);
        assert_eq!(shown("Ctrl+'Z'", false), "Ctrl+Z");
        assert_eq!(shown("Ctrl+'Z'", true), "Cmd+Z");
        assert_eq!(shown("Z", false), "Y");
        assert_eq!(shown("Ctrl+Alt+Shift+Left", true), "Cmd+Alt+Shift+←");
        assert_eq!(shown("Escape", false), "Esc");
        assert_eq!(shown("Numpad5", false), "Num 5");
        assert_eq!(shown("F4", false), "F4");
        // Command does not reach the editor there.
        for kept in ["Ctrl+Q", "Ctrl+M", "Ctrl+Space", "Ctrl+Shift+4"] {
            assert!(shown(kept, true).starts_with("Ctrl+"), "{kept}");
        }
        assert!(shown("Ctrl+4", true).starts_with("Cmd+"));
        // The full screen goes by the place: Dvorak has U there and F elsewhere.
        let dvorak = |text: &str| shortcut(text).shown(labels(DVORAK), true);
        assert_eq!(
            (dvorak("Ctrl+F"), dvorak("Ctrl+Y")),
            ("Ctrl+U".into(), "Cmd+F".into())
        );
        // Without a label the sign of a US keyboard is better than nothing.
        assert_eq!(shortcut("Minus").shown(|_| None, false), "-");
        assert_eq!(shortcut("Minus").shown(|_| Some('ß'), false), "ß");
        assert_eq!(shortcut("Equal").shown(|_| Some('´'), true), "´");
        assert_eq!(shortcut("Ctrl+Equal").shown(|_| Some('´'), true), "Ctrl+´");
        assert_eq!(shortcut("Ctrl+Equal").shown(|_| Some('='), true), "Cmd+=");
    }

    #[test]
    fn the_two_letters_i_of_turkish_look_different() {
        let shown = |keyboard, text: &str| shortcut(text).shown(labels(keyboard), false);
        // The F keyboard has the one without a dot where R is.
        assert_eq!(shown(TURKISH, "Ctrl+R"), "Ctrl+I");
        assert_eq!(shown(TURKISH, "Ctrl+S"), "Ctrl+İ");
        assert_eq!(shown(TURKISH, "Ctrl+'I'"), "Ctrl+İ");
        for keyboard in [US, GERMAN, ""] {
            assert_eq!(shown(keyboard, "Ctrl+I"), "Ctrl+I");
            assert_eq!(shown(keyboard, "Ctrl+'I'"), "Ctrl+I");
        }
    }

    #[test]
    fn a_shortcut_is_drawn_key_by_key() {
        let caps = |text: &str, mac| {
            let caps = shortcut(text).caps(labels(GERMAN), mac);
            let caps = caps.into_iter().map(|cap| match cap {
                Cap::Name(name) => name,
                Cap::Icon(name) => format!("({name})"),
            });
            caps.collect::<Vec<_>>().join(" ")
        };
        assert_eq!(
            caps("Ctrl+Alt+Shift+Up", false),
            "Ctrl Alt Shift (arrow_up)"
        );
        assert_eq!(caps("Shift+Left", true), "Shift (arrow_left)");
        assert_eq!(caps("Z", false), "Y");
        // Where the system keeps Command, only the other key is named.
        assert_eq!(caps("Ctrl+'Z'", true), "Cmd/Ctrl Z");
        assert_eq!(caps("Ctrl+Shift+4", true), "Ctrl Shift 4");
    }

    #[test]
    fn some_keys_are_fixed() {
        let mut keymap = Keymap::default();
        for chord in ["Escape", "Ctrl+Escape", "Tab", "Shift+Tab", "F11", "F12"] {
            let refused = keymap.assign(Command::Golden, press(chord), None);
            assert_eq!(refused, Err(Refusal::Fixed), "{chord}");
        }
        let (tab, fixed) = (press("Tab"), Some(shortcut("Tab")));
        assert_eq!(keymap.assign(Command::Help, tab, fixed), Ok(vec![]));
        let both = [shortcut("Tab"), shortcut("F1")];
        assert_eq!(keymap.chords(Command::Help), both);
        assert_eq!(
            keymap.remove(Command::Help, shortcut("Tab")),
            Err(Refusal::Fixed)
        );
        // Another key is possible, and the first one stays.
        keymap.assign(Command::Help, press("F7"), fixed).unwrap();
        for key in ["Tab", "F1", "F7"] {
            assert_eq!(keymap.command(press(key)), Some(Command::Help), "{key}");
        }
    }

    #[test]
    fn f1_belongs_to_the_help_unless_the_player_gave_it_away() {
        let mut keymap = Keymap::default();
        let losers = keymap.assign(Command::Golden, press("F1"), None);
        assert_eq!(losers, Ok(vec![Command::Help]));
        assert_eq!(keymap.command(press("F1")), Some(Command::Golden));
        assert_eq!(keymap.command(press("Tab")), Some(Command::Help));
        // A file from before F1 had a meaning of its own.
        let old = Keymap::from_stored([("golden", ["G", "F1"])]);
        assert_eq!(old.command(press("F1")), Some(Command::Golden));
        assert_eq!(old.chords(Command::Help), [shortcut("Tab")]);
        // In the song list F1 opens the help of the game.
        let refused = keymap.assign(Command::Open, press("F1"), None);
        assert_eq!(refused, Err(Refusal::SongList));
        let old = Keymap::from_stored([("open", ["F1"])]);
        assert_eq!(old.chords(Command::Open), [shortcut("Ctrl+E")]);
    }

    #[test]
    fn the_song_list_keeps_its_keys() {
        let mut keymap = Keymap::default();
        for chord in [
            "E",
            "Shift+E",
            "Alt+E",
            "Space",
            "7",
            "Slash",
            "Numpad5",
            "Ctrl+Alt+Q",
            "Ctrl+F",
            "Ctrl+M",
            "Ctrl+R",
            "Up",
            "Ctrl+Up",
            "PageDown",
            "Home",
            "F3",
            "F4",
            "F5",
            "F6",
            "F8",
            "F9",
            "Backspace",
            "Enter",
        ] {
            let refused = keymap.assign(Command::Open, press(chord), None);
            assert_eq!(refused, Err(Refusal::SongList), "{chord}");
        }
        let open = shortcut("Ctrl+E");
        assert_eq!(keymap.remove(Command::Open, open), Err(Refusal::OnlyWayIn));
        // Inside the editor this means something else; that is no conflict.
        let slash = press("Ctrl+Slash");
        let assigned = keymap.assign(Command::Open, slash, Some(open));
        assert_eq!(assigned, Ok(vec![]));
        assert!(keymap.opens(slash) && !keymap.opens(press("Ctrl+E")));
        assert_eq!(keymap.command(slash), Some(Command::SplitNote));
        assert_eq!(
            keymap.assign(Command::Golden, press("Ctrl+E"), None),
            Ok(vec![])
        );
    }

    fn stored_again(keymap: &Keymap) -> Keymap {
        let stored = keymap.stored();
        Keymap::from_stored(stored.iter().map(|(id, chords)| (id.as_str(), chords)))
    }

    #[test]
    fn only_deviations_are_stored() {
        assert!(Keymap::default().stored().is_empty());
        let mut keymap = Keymap::default();
        keymap.assign(Command::Golden, press("F"), None).unwrap();
        let open = Some(shortcut("Ctrl+E"));
        keymap.assign(Command::Open, press("F7"), open).unwrap();
        keymap
            .assign(Command::Undo, printed("Ctrl+Y", 'x'), None)
            .unwrap();
        let text = |id: &str, chords: &[&str]| {
            (
                id.to_string(),
                chords.iter().map(|c| c.to_string()).collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            keymap.stored(),
            [
                text("undo", &["Ctrl+'Z'", "Ctrl+'X'"]),
                text("open", &["F7"]),
                text("golden", &["G", "F"]),
                text("freestyle", &[]),
            ]
        );
        assert_eq!(stored_again(&keymap), keymap);
    }

    #[test]
    fn unreadable_entries_fall_back_to_the_default() {
        let keymap = Keymap::from_stored([
            ("golden", vec!["B", "Hyper+B"]),
            ("no-such-command", vec!["M"]),
            ("freestyle", vec!["Ctrl+B"]),
            ("freestyle", vec!["Ctrl+M"]),
            // The help never writes these.
            ("leave", vec!["Q"]),
            ("help", vec![]),
            ("save", vec!["Escape"]),
            ("open", vec![]),
            ("reload", vec!["Backspace"]),
            ("capitalize", vec!["'B'"]),
        ]);
        let mut expected = Keymap::default();
        expected
            .assign(Command::Freestyle, press("Ctrl+B"), Some(shortcut("F")))
            .unwrap();
        assert_eq!(keymap, expected);
        let open = Keymap::from_stored([("open", ["Ctrl+Alt+E"])]);
        assert_eq!(open, Keymap::default());
    }

    #[test]
    fn a_chord_from_the_file_wins_against_a_default() {
        // A later version may give a command a key that the player uses.
        let keymap = Keymap::from_stored([("golden", vec!["F", "F"]), ("capitalize", vec!["F"])]);
        assert_eq!(keymap.command(press("F")), Some(Command::Golden));
        assert_eq!(keymap.chords(Command::Golden).len(), 1);
        assert!(keymap.chords(Command::Freestyle).is_empty());
        assert!(keymap.chords(Command::Capitalize).is_empty());
    }

    /// What every key of a keyboard does, in the editor and in the song list.
    fn meanings(keymap: &Keymap, keyboard: &str) -> Vec<(Press, Option<Command>, Option<Command>)> {
        let keys = Key::ALL.iter().flat_map(|key| {
            (0..4).map(|bits| Chord {
                key: *key,
                shift: bits & 1 > 0,
                ctrl: bits & 2 > 0,
                alt: false,
            })
        });
        keys.map(|chord| {
            let press = press_on(keyboard, chord);
            let inside = keymap.exact(press.seen_by(Command::Save), Command::Save);
            (press, inside, keymap.exact(press, Command::Open))
        })
        .collect()
    }

    /// Whatever the player assigns on whatever keyboard, only that key gets
    /// another meaning, every chord keeps one, the editor can be opened,
    /// understood and left, and the file holds all of it.
    #[test]
    fn any_assignments_survive_the_file() {
        let mut random = crate::rng::Lcg(7);
        let keyboards = [US, GERMAN, FRENCH, DVORAK, TURKISH, GREEK, ""];
        for keyboard in keyboards.iter().cycle().take(14) {
            let mut keymap = Keymap::default();
            // Two chords of the original may meet on a key.
            let usual = |command: Command, own: &Shortcut| original().chords(command).contains(own);
            let mut before = meanings(&keymap, keyboard);
            for _ in 0..60 {
                // Undo and redo are the difficult ones.
                let command = match random.below(4) {
                    0 => [Command::Undo, Command::Redo][random.below(2)],
                    _ => Command::ALL[random.below(Command::ALL.len())],
                };
                let chord = Chord {
                    key: Key::ALL[random.below(Key::ALL.len())],
                    shift: random.below(2) == 0,
                    ctrl: random.below(2) == 0,
                    alt: false,
                };
                let press = press_on(keyboard, chord);
                // The keys that the command gets, and whether it loses others.
                let mut given = Vec::new();
                let mut replaced = true;
                match random.below(6) {
                    0 => {
                        let changed = keymap.changed(command);
                        let losers = keymap.reset(command, labels(keyboard));
                        assert!(!losers.contains(&command));
                        assert!(changed || losers.is_empty());
                        let own = keymap.chords(command).iter().filter(|own| {
                            match keymap.reach(command, **own, labels(keyboard)) {
                                Reach::Taken(other) if changed => {
                                    let mut others = keymap.chords(other).iter();
                                    assert!(others.any(|own| usual(other, own)));
                                    false
                                }
                                reach => changed && reach == Reach::Works,
                            }
                        });
                        given.extend(own.filter_map(|own| own.press(labels(keyboard))));
                    }
                    1 => {
                        let own = keymap.chords(command).first().copied();
                        let _ = own.map(|own| keymap.remove(command, own));
                    }
                    n => {
                        let taken = keymap.taken_by(command, press);
                        let own = keymap.chords(command);
                        let old = own.get(random.below(own.len().max(1))).copied();
                        let losers = keymap.assign(command, press, old.filter(|_| n != 2));
                        assert_eq!(losers, taken);
                        replaced = n != 2;
                        given.extend(losers.map(|_| press.seen_by(command)));
                    }
                }
                let after = meanings(&keymap, keyboard);
                for ((press, inside, open), (_, new_inside, new_open)) in before.iter().zip(&after)
                {
                    let (old, new) = match command {
                        Command::Open => (open, new_open),
                        _ => (inside, new_inside),
                    };
                    if given.contains(&press.seen_by(command)) {
                        assert_eq!(*new, Some(command), "{:?}", press.chord);
                    } else if !(replaced && *old == Some(command)) {
                        assert_eq!(new, old, "{command:?} changed {:?}", press.chord);
                    }
                    // The other place does not notice.
                    match command {
                        Command::Open => assert_eq!(inside, new_inside),
                        _ => assert_eq!(open, new_open),
                    }
                }
                before = after;
                assert_eq!(stored_again(&keymap), keymap);
            }
            let mut seen = HashSet::new();
            for command in Command::ALL.iter().copied() {
                let own = keymap.chords(command).iter();
                for chord in own.filter(|own| !usual(command, own)) {
                    let open = command == Command::Open;
                    let press = chord.press(labels(keyboard)).map(|press| press.chord);
                    let twice = press.is_some_and(|press| !seen.insert((open, press)));
                    assert!(!twice, "{command:?} {chord}");
                }
            }
            assert!(!keymap.chords(Command::Open).is_empty());
            assert_eq!(keymap.command(press("Tab")), Some(Command::Help));
            assert_eq!(keymap.command(press("Escape")), Some(Command::Leave));
        }
    }
}
