//! Which keys run which command, and how the player changes that.
//!
//! Keys are named by their place on a US keyboard, as in the original: the key
//! right of L is the same key everywhere, whatever is printed on it. Only undo
//! and redo go by the printed letter, because every other program does.

use std::collections::HashSet;
use std::fmt;
use std::str::FromStr;
use std::sync::OnceLock;

use super::Command;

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
    /// The key that carries this sign on a US keyboard.
    fn printing(sign: char) -> Option<Self> {
        let punctuation = match sign {
            '`' => Key::Backquote,
            '-' => Key::Minus,
            '=' => Key::Equal,
            '[' => Key::BracketLeft,
            ']' => Key::BracketRight,
            '\\' => Key::Backslash,
            ';' => Key::Semicolon,
            '\'' => Key::Quote,
            ',' => Key::Comma,
            '.' => Key::Period,
            '/' => Key::Slash,
            _ => {
                let name = sign.to_ascii_uppercase().to_string();
                return Key::ALL.iter().copied().find(|key| key.name() == name);
            }
        };
        Some(punctuation)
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

impl fmt::Display for Chord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (held, name) in [
            (self.ctrl, "Ctrl"),
            (self.alt, "Alt"),
            (self.shift, "Shift"),
        ] {
            if held {
                write!(f, "{name}+")?;
            }
        }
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

    /// The press as this command knows it: inside the editor Backspace is
    /// Delete, but in the song list it corrects the search.
    fn seen_by(self, command: Command) -> Self {
        let chord = match command {
            Command::Open => self.chord,
            _ => self.chord.deleting(),
        };
        Self { chord, ..self }
    }

    /// The chord with the printed sign instead of the place. Where a key shows
    /// a sign that a US keyboard does not have, as in another script, the place
    /// counts.
    fn printed(&self) -> Chord {
        let key = self.label.and_then(Key::printing);
        Chord {
            key: key.unwrap_or(self.chord.key),
            ..self.chord
        }
    }

    /// How this command names the chord.
    fn chord_for(&self, command: Command) -> Chord {
        if goes_by_letter(command) {
            self.printed()
        } else {
            self.chord
        }
    }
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
    chords: Vec<Vec<Chord>>,
}

impl Default for Keymap {
    fn default() -> Self {
        original().clone()
    }
}

/// The chords of the original.
fn original() -> &'static Keymap {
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
fn fixed_chord(command: Command) -> Option<Chord> {
    match command {
        Command::Help => Some(Chord::new(Key::Tab)),
        Command::Leave => Some(Chord::new(Key::Escape)),
        _ => None,
    }
}

/// Keys with one meaning in every mode, also with modifiers. F11 is the full
/// screen everywhere in the game.
fn is_fixed(key: Key) -> bool {
    matches!(key, Key::Tab | Key::Escape | Key::F11)
}

/// Whether the song list uses this chord. Everything that writes goes into its
/// search, and it does not look at modifiers for the other keys. On Windows
/// Ctrl with Alt is the key AltGr, which writes as well.
fn in_song_list(chord: Chord) -> bool {
    use Key::*;
    if chord.key.types() {
        // Ctrl+F (Command+F) is the full screen on macOS.
        return !chord.ctrl || chord.alt || chord.key == F;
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
            | F3
            | F5
            | F6
            | F9
            | Tab
            | Backspace
            | Enter
            | Escape
            | F11
    )
}

impl Keymap {
    pub fn chords(&self, command: Command) -> &[Chord] {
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

    /// Whether this press opens the editor from the song list.
    pub fn opens(&self, press: Press) -> bool {
        self.exact(press, Command::Open).is_some()
    }

    /// The command with exactly this chord, among those that exist in the same
    /// place as `place`. Two can match, because undo and redo go by the letter
    /// and the others by the place; then the one that the player assigned wins.
    fn exact(&self, press: Press, place: Command) -> Option<Command> {
        let mut usual = None;
        for command in Command::ALL.iter().copied() {
            let chord = press.chord_for(command);
            if !same_place(command, place) || !self.chords(command).contains(&chord) {
                continue;
            }
            if !original().chords(command).contains(&chord) {
                return Some(command);
            }
            usual = usual.or(Some(command));
        }
        usual
    }

    /// The original takes some keys whatever Ctrl does, and `S` with Alt too.
    /// Hands are used to that: Ctrl+S saves.
    fn with_stray_modifier(&self, press: Press) -> Option<Command> {
        use Command::*;
        let Chord { ctrl, alt, .. } = press.chord;
        if ctrl == alt {
            return None;
        }
        let chord = Chord {
            ctrl: false,
            alt: false,
            ..press.chord
        };
        let command = self.exact(Press { chord, ..press }, Save)?;
        let tolerant = match command {
            Save => true,
            Reload | FixBreaks | Golden | Freestyle | ShiftText | EditText | EditBpm => ctrl,
            _ => false,
        };
        tolerant.then_some(command)
    }

    /// The command that would lose its chord if `command` got this one.
    pub fn taken_by(&self, command: Command, press: Press) -> Result<Option<Command>, Refusal> {
        let press = press.seen_by(command);
        if is_fixed(press.chord.key) && fixed_chord(command) != Some(press.chord) {
            return Err(Refusal::Fixed);
        }
        if command == Command::Open && in_song_list(press.chord) {
            return Err(Refusal::SongList);
        }
        let found = self.exact(press, command);
        Ok(found.filter(|other| *other != command))
    }

    /// Give a chord to a command, instead of its other ones or in addition to
    /// them. The command that had it loses it and is returned.
    pub fn assign(
        &mut self,
        command: Command,
        press: Press,
        additional: bool,
    ) -> Result<Option<Command>, Refusal> {
        let loser = self.taken_by(command, press)?;
        let press = press.seen_by(command);
        for other in others(command) {
            let chord = press.chord_for(other);
            self.chords[other as usize].retain(|own| *own != chord);
        }
        let chord = press.chord_for(command);
        let chords = &mut self.chords[command as usize];
        if !additional {
            chords.retain(|own| Some(*own) == fixed_chord(command));
        }
        if !chords.contains(&chord) {
            chords.push(chord);
        }
        Ok(loser)
    }

    /// Take a chord from a command.
    pub fn remove(&mut self, command: Command, chord: Chord) -> Result<(), Refusal> {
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

    /// Give a command the chords of the original again. Commands that had got
    /// one of them lose it and are returned.
    pub fn reset(&mut self, command: Command) -> Vec<Command> {
        let chords = original().chords(command);
        let losers = others(command)
            .filter(|other| {
                let own = &mut self.chords[*other as usize];
                let before = own.len();
                own.retain(|chord| !chords.contains(chord));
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
                let chords = self.chords(*command).iter().map(Chord::to_string);
                (command.id().to_string(), chords.collect())
            })
            .collect()
    }

    /// Read what [`stored`](Self::stored) wrote. An entry that makes no sense
    /// leaves its command as in the original. If two commands claim a chord,
    /// one that the file names comes before one with its usual keys.
    pub fn from_stored<'a, C>(entries: impl IntoIterator<Item = (&'a str, C)>) -> Self
    where
        C: IntoIterator,
        C::Item: AsRef<str>,
    {
        let mut map = Self::default();
        let mut order = Vec::new();
        for (id, chords) in entries {
            let chords = chords.into_iter().map(|text| text.as_ref().parse());
            let chords: Result<Vec<Chord>, _> = chords.collect();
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
            // The letter and the place of a key are two different things.
            let kind = (command == Command::Open, goes_by_letter(command));
            map.chords[command as usize].retain(|chord| taken.insert((kind, *chord)));
        }
        map
    }
}

fn others(command: Command) -> impl Iterator<Item = Command> {
    let all = Command::ALL.iter().copied();
    all.filter(move |other| *other != command && same_place(*other, command))
}

/// The chord of these commands is a printed letter, not a place.
fn goes_by_letter(command: Command) -> bool {
    matches!(command, Command::Undo | Command::Redo)
}

/// Whether a list from the shortcut file could have come from the help.
fn allowed(command: Command, chords: &[Chord]) -> bool {
    let fixed = fixed_chord(command);
    let own = |chord: &Chord| match command {
        Command::Open => !in_song_list(*chord),
        _ => Some(*chord) == fixed || !is_fixed(chord.key),
    };
    chords
        .iter()
        .all(|chord| own(chord) && *chord == chord.deleting())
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

    fn command(chord: &str) -> Option<Command> {
        Keymap::default().command(press(chord))
    }

    #[test]
    fn every_default_chord_runs_its_command() {
        let keymap = Keymap::default();
        for command in Command::ALL.iter().copied() {
            for chord in keymap.chords(command) {
                let press = Press::new(*chord);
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
    fn no_chord_means_two_things() {
        let keymap = Keymap::default();
        let mut seen = HashSet::new();
        for command in Command::ALL.iter() {
            for chord in keymap.chords(*command) {
                assert!(seen.insert(*chord), "{chord} twice, also {command:?}");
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
        // The order of the modifiers does not matter.
        assert_eq!("Shift+Ctrl+P".parse::<Chord>(), "Ctrl+Shift+P".parse());
    }

    #[test]
    fn some_keys_do_not_mind_a_stray_modifier() {
        use Command::*;
        for (chord, expected) in [
            ("Ctrl+S", Some(Save)),
            ("Alt+S", Some(Save)),
            ("Ctrl+Shift+S", Some(SaveRelative)),
            ("Ctrl+R", Some(Reload)),
            ("Ctrl+T", Some(FixBreaks)),
            ("Ctrl+G", Some(Golden)),
            ("Ctrl+F", Some(Freestyle)),
            ("Ctrl+Period", Some(ShiftText)),
            ("Ctrl+F4", Some(EditText)),
            ("Ctrl+F5", Some(EditBpm)),
            ("Alt+R", None),
            ("Shift+G", None),
            ("Ctrl+K", None),
            // With both it could be a sign of the keyboard.
            ("Ctrl+Alt+S", None),
        ] {
            let found = command(chord);
            // Shift+S is a command of its own, so it is not forgiven.
            let expected = if chord == "Ctrl+Shift+S" {
                None
            } else {
                expected
            };
            assert_eq!(found, expected, "{chord}");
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
            .assign(Command::Golden, press("Backspace"), true)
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
            // Dvorak has the semicolon there.
            ("Ctrl+Z", ';', None),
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
    fn a_new_chord_replaces_the_old_ones() {
        let mut keymap = Keymap::default();
        assert_eq!(keymap.assign(Command::Golden, press("B"), false), Ok(None));
        assert_eq!(keymap.command(press("B")), Some(Command::Golden));
        assert_eq!(keymap.command(press("G")), None);
        assert_eq!(keymap.assign(Command::Golden, press("G"), true), Ok(None));
        assert_eq!(keymap.chords(Command::Golden).len(), 2);
        assert!(keymap.changed(Command::Golden));
        assert_eq!(keymap.remove(Command::Golden, press("B").chord), Ok(()));
        assert!(!keymap.changed(Command::Golden));
    }

    #[test]
    fn a_taken_chord_leaves_its_command() {
        let mut keymap = Keymap::default();
        let taken = keymap.taken_by(Command::Golden, press("F"));
        assert_eq!(taken, Ok(Some(Command::Freestyle)));
        assert_eq!(
            keymap.chords(Command::Freestyle).len(),
            1,
            "only a question"
        );
        let loser = keymap.assign(Command::Golden, press("F"), false);
        assert_eq!(loser, Ok(Some(Command::Freestyle)));
        assert!(keymap.chords(Command::Freestyle).is_empty());
        assert_eq!(keymap.command(press("F")), Some(Command::Golden));
        // Giving it back takes it from the other one.
        assert_eq!(keymap.reset(Command::Freestyle), [Command::Golden]);
        assert!(keymap.chords(Command::Golden).is_empty());
        keymap.reset_all();
        assert_eq!(keymap, Keymap::default());
    }

    #[test]
    fn an_assigned_chord_comes_before_a_stray_modifier() {
        let mut keymap = Keymap::default();
        keymap
            .assign(Command::Golden, press("Ctrl+S"), true)
            .unwrap();
        assert_eq!(keymap.command(press("Ctrl+S")), Some(Command::Golden));
        assert_eq!(keymap.command(press("S")), Some(Command::Save));
        assert_eq!(keymap.command(press("Alt+S")), Some(Command::Save));
        // The tolerance follows the command to its new key.
        keymap.assign(Command::Reload, press("B"), false).unwrap();
        assert_eq!(keymap.command(press("Ctrl+B")), Some(Command::Reload));
    }

    #[test]
    fn undo_can_move_to_another_letter() {
        let mut keymap = Keymap::default();
        // Pressed on a German keyboard, where the key prints Z.
        let key = printed("Ctrl+Y", 'z');
        assert_eq!(
            keymap.assign(Command::Golden, key, true),
            Ok(Some(Command::Undo))
        );
        assert!(keymap.chords(Command::Undo).is_empty());
        assert_eq!(keymap.command(key), Some(Command::Golden));
        let undo = keymap.assign(Command::Undo, printed("Ctrl+Slash", '-'), false);
        assert_eq!(undo, Ok(Some(Command::SplitNote)));
        assert_eq!(keymap.chords(Command::Undo), [press("Ctrl+Minus").chord]);
        assert_eq!(
            keymap.command(printed("Ctrl+Slash", '-')),
            Some(Command::Undo)
        );
    }

    #[test]
    fn what_the_player_assigned_wins_on_another_keyboard() {
        let mut keymap = Keymap::default();
        keymap
            .assign(Command::Golden, press("Ctrl+Y"), true)
            .unwrap();
        // Then a German keyboard is plugged in: Z for undo is on that key.
        assert_eq!(
            keymap.command(printed("Ctrl+Y", 'z')),
            Some(Command::Golden)
        );
        assert_eq!(keymap.command(printed("Ctrl+Z", 'z')), Some(Command::Undo));
    }

    #[test]
    fn some_keys_are_fixed() {
        let mut keymap = Keymap::default();
        for chord in ["Escape", "Ctrl+Escape", "Tab", "Shift+Tab", "F11"] {
            let refused = keymap.assign(Command::Golden, press(chord), true);
            assert_eq!(refused, Err(Refusal::Fixed), "{chord}");
        }
        let tab = press("Tab");
        assert_eq!(keymap.assign(Command::Help, tab, false), Ok(None));
        assert_eq!(keymap.remove(Command::Help, tab.chord), Err(Refusal::Fixed));
        // A second key is possible, and the first one stays.
        keymap.assign(Command::Help, press("F1"), false).unwrap();
        assert_eq!(keymap.command(tab), Some(Command::Help));
        assert_eq!(keymap.command(press("F1")), Some(Command::Help));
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
            "Up",
            "Ctrl+Up",
            "PageDown",
            "Home",
            "F3",
            "F5",
            "F6",
            "F9",
            "Backspace",
            "Enter",
        ] {
            let refused = keymap.assign(Command::Open, press(chord), false);
            assert_eq!(refused, Err(Refusal::SongList), "{chord}");
        }
        let open = press("Ctrl+E").chord;
        assert_eq!(keymap.remove(Command::Open, open), Err(Refusal::OnlyWayIn));
        // Inside the editor F4 means something else; that is no conflict.
        assert_eq!(keymap.assign(Command::Open, press("F4"), false), Ok(None));
        assert!(keymap.opens(press("F4")) && !keymap.opens(press("Ctrl+E")));
        assert_eq!(keymap.command(press("F4")), Some(Command::EditText));
        assert_eq!(
            keymap.assign(Command::Golden, press("Ctrl+E"), true),
            Ok(None)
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
        keymap.assign(Command::Golden, press("F"), true).unwrap();
        keymap.assign(Command::Open, press("F8"), false).unwrap();
        keymap
            .assign(Command::Undo, printed("Ctrl+Y", 'x'), true)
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
                text("undo", &["Ctrl+Z", "Ctrl+X"]),
                text("open", &["F8"]),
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
        ]);
        let mut expected = Keymap::default();
        expected
            .assign(Command::Freestyle, press("Ctrl+B"), false)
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

    /// Whatever the player assigns, every chord keeps one meaning, the editor
    /// can be opened, understood and left, and the file holds all of it.
    #[test]
    fn any_assignments_survive_the_file() {
        let mut random = crate::rng::Lcg(7);
        for _ in 0..60 {
            let mut keymap = Keymap::default();
            for _ in 0..40 {
                let command = Command::ALL[random.below(Command::ALL.len())];
                let key = Key::ALL[random.below(Key::ALL.len())];
                let chord = Chord {
                    key,
                    shift: random.below(2) == 0,
                    ctrl: random.below(2) == 0,
                    alt: random.below(3) == 0,
                };
                let press = Press::new(chord);
                match random.below(6) {
                    0 => drop(keymap.reset(command)),
                    1 => {
                        let own = keymap.chords(command).first().copied();
                        let _ = own.map(|own| keymap.remove(command, own));
                    }
                    n => {
                        if keymap.assign(command, press, n == 2).is_ok() {
                            let runs = match command {
                                Command::Open => keymap.opens(press),
                                _ => keymap.command(press) == Some(command),
                            };
                            assert!(runs, "{command:?} {chord}");
                        }
                    }
                }
                assert_eq!(stored_again(&keymap), keymap);
            }
            let mut seen = HashSet::new();
            for command in Command::ALL.iter().copied() {
                for chord in keymap.chords(command) {
                    let open = command == Command::Open;
                    assert!(seen.insert((open, *chord)), "{command:?} {chord}");
                }
            }
            assert!(!keymap.chords(Command::Open).is_empty());
            assert_eq!(keymap.command(press("Tab")), Some(Command::Help));
            assert_eq!(keymap.command(press("Escape")), Some(Command::Leave));
        }
    }
}
