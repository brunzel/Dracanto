//! From the keyboard of the window to the keys of the editor.

use std::collections::HashMap;
use std::time::Duration;

use rsing_ui::editor::{Chord, Key, Press};
use winit::keyboard::{KeyCode, ModifiersState, PhysicalKey};
use winit::platform::scancode::PhysicalKeyExtScancode;

/// Delay and interval of the original.
const REPEAT: Duration = Duration::from_millis(125);
/// Who writes keeps a key down for that long without meaning it.
const REPEAT_LETTERS: Duration = Duration::from_millis(500);

macro_rules! same_names {
    ($($name:ident)*) => { &[$((KeyCode::$name, Key::$name)),*] };
}

/// Keys that are called the same on both sides.
const KEYS: &[(KeyCode, Key)] = same_names! {
    Digit0 Digit1 Digit2 Digit3 Digit4 Digit5 Digit6 Digit7 Digit8 Digit9
    F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12
    Home End PageUp PageDown Insert Delete Backspace Enter Space Tab Escape
    Backquote Minus Equal BracketLeft BracketRight Backslash Semicolon Quote
    Comma Period Slash IntlBackslash
    Numpad0 Numpad1 Numpad2 Numpad3 Numpad4 Numpad5 Numpad6 Numpad7 Numpad8
    Numpad9 NumpadAdd NumpadSubtract NumpadMultiply NumpadDivide NumpadDecimal
};

const OTHERS: &[(KeyCode, Key)] = &[
    (KeyCode::KeyA, Key::A),
    (KeyCode::KeyB, Key::B),
    (KeyCode::KeyC, Key::C),
    (KeyCode::KeyD, Key::D),
    (KeyCode::KeyE, Key::E),
    (KeyCode::KeyF, Key::F),
    (KeyCode::KeyG, Key::G),
    (KeyCode::KeyH, Key::H),
    (KeyCode::KeyI, Key::I),
    (KeyCode::KeyJ, Key::J),
    (KeyCode::KeyK, Key::K),
    (KeyCode::KeyL, Key::L),
    (KeyCode::KeyM, Key::M),
    (KeyCode::KeyN, Key::N),
    (KeyCode::KeyO, Key::O),
    (KeyCode::KeyP, Key::P),
    (KeyCode::KeyQ, Key::Q),
    (KeyCode::KeyR, Key::R),
    (KeyCode::KeyS, Key::S),
    (KeyCode::KeyT, Key::T),
    (KeyCode::KeyU, Key::U),
    (KeyCode::KeyV, Key::V),
    (KeyCode::KeyW, Key::W),
    (KeyCode::KeyX, Key::X),
    (KeyCode::KeyY, Key::Y),
    (KeyCode::KeyZ, Key::Z),
    (KeyCode::ArrowLeft, Key::Left),
    (KeyCode::ArrowRight, Key::Right),
    (KeyCode::ArrowUp, Key::Up),
    (KeyCode::ArrowDown, Key::Down),
    // Last, so that Enter is the key whose name is looked up.
    (KeyCode::NumpadEnter, Key::Enter),
];

pub(super) fn keys() -> impl Iterator<Item = &'static (KeyCode, Key)> {
    KEYS.iter().chain(OTHERS)
}

pub(crate) fn key_of(code: KeyCode) -> Option<Key> {
    keys().find(|(own, _)| *own == code).map(|(_, key)| *key)
}

pub(super) fn code_of(key: Key) -> Option<KeyCode> {
    keys().find(|(_, own)| *own == key).map(|(code, _)| *code)
}

/// Keys that mean something only together with others.
pub(super) fn is_modifier(code: KeyCode) -> bool {
    use KeyCode::*;
    matches!(
        code,
        ShiftLeft
            | ShiftRight
            | ControlLeft
            | ControlRight
            | AltLeft
            | AltRight
            | SuperLeft
            | SuperRight
            | CapsLock
            | NumLock
            | Fn
            | FnLock
    )
}

/// Whether the keys are named as on a keyboard with a Command key.
pub(super) fn has_command() -> bool {
    #[cfg(test)]
    if AS_ON_WINDOWS.get() {
        return false;
    }
    cfg!(target_os = "macos")
}

#[cfg(test)]
thread_local! {
    static AS_ON_WINDOWS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The film about the editor names the keys that most players have, wherever it
/// is made. This holds for the rest of the thread.
#[cfg(test)]
pub(super) fn name_keys_as_on_windows() {
    AS_ON_WINDOWS.set(true);
}

/// The chord of a press. On macOS Command counts as Ctrl.
pub(super) fn chord(key: Key, held: ModifiersState) -> Chord {
    chord_on(cfg!(target_os = "macos"), key, held)
}

fn chord_on(mac: bool, key: Key, held: ModifiersState) -> Chord {
    Chord {
        key,
        shift: held.shift_key(),
        ctrl: held.control_key() || (mac && held.super_key()),
        alt: held.alt_key(),
    }
}

/// A key press for the editor, or nothing if it belongs to the system or to a
/// key that the editor does not know.
pub(super) fn press(
    code: KeyCode,
    held: ModifiersState,
    typed: Option<char>,
    labels: &Labels,
) -> Option<Press> {
    press_on(cfg!(target_os = "macos"), code, held, typed, labels)
}

fn press_on(
    mac: bool,
    code: KeyCode,
    held: ModifiersState,
    typed: Option<char>,
    labels: &Labels,
) -> Option<Press> {
    let key = key_of(code)?;
    let press = Press {
        label: labels.of(key),
        typed: written_on(mac, held, typed),
        ..Press::new(chord_on(mac, key, held))
    };
    let system = mac && held.super_key() && !held.control_key() && press.kept_by_macos();
    (!system).then_some(press)
}

/// The sign that a press writes, also on a key that [`press`] does not know:
/// Brazilian and Japanese keyboards have signs there. A shortcut writes nothing.
pub(super) fn written(held: ModifiersState, typed: Option<char>) -> Option<char> {
    written_on(cfg!(target_os = "macos"), held, typed)
}

fn written_on(mac: bool, held: ModifiersState, typed: Option<char>) -> Option<char> {
    // Ctrl with Alt is AltGr, but not on macOS.
    let alt_gr = !mac && held.alt_key();
    let shortcut = held.super_key() || (held.control_key() && !alt_gr);
    // macOS has signs for function keys, which are no letters.
    let function = |sign: &char| ('\u{f700}'..='\u{f7ff}').contains(sign);
    typed.filter(|sign| !shortcut && !function(sign))
}

/// What is printed on the keys.
pub(crate) struct Labels {
    signs: HashMap<Key, char>,
    /// The sign of a scancode, if the system tells it.
    pub system: fn(u32) -> Option<char>,
}

impl Default for Labels {
    fn default() -> Self {
        Self {
            signs: HashMap::new(),
            system: rsing_platform::keyboard::printed,
        }
    }
}

impl Labels {
    pub fn of(&self, key: Key) -> Option<char> {
        self.signs.get(&key).copied()
    }

    /// Ask the system for all keys, if it can tell.
    pub fn read_keyboard(&mut self) {
        for key in Key::ALL {
            let code = code_of(*key).and_then(|code| PhysicalKey::Code(code).to_scancode());
            if let Some(sign) = code.and_then(self.system) {
                self.signs.insert(*key, sign);
            }
        }
    }

    /// Every press tells what its key writes. On Linux nothing else does, and
    /// elsewhere the player may change the layout at any time.
    pub fn learn(&mut self, code: KeyCode, event: &winit::event::KeyEvent) {
        use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
        let sign = match event.key_without_modifiers() {
            winit::keyboard::Key::Character(text) => text.chars().next(),
            winit::keyboard::Key::Dead(accent) => accent,
            _ => None,
        };
        self.note(code, sign);
    }

    fn note(&mut self, code: KeyCode, sign: Option<char>) {
        let sign = sign.filter(|sign| !sign.is_control() && !sign.is_whitespace());
        if let Some((key, sign)) = key_of(code).zip(sign) {
            self.signs.insert(key, sign);
        }
    }
}

/// A key that is held down, with the modifiers of the moment when it went down.
/// Who lets go of Ctrl before the arrow does not want to leave the line.
#[derive(Debug)]
pub(super) struct Held {
    pub code: KeyCode,
    press: Press,
    next: Duration,
}

impl Held {
    /// `writes`: the press writes or erases a letter.
    pub fn new(code: KeyCode, press: Press, writes: bool, now: Duration) -> Self {
        Self {
            code,
            press,
            next: now + if writes { REPEAT_LETTERS } else { REPEAT },
        }
    }

    /// The press again, if it is time. After a pause of the program one comes,
    /// not all that were missed.
    pub fn due(&mut self, now: Duration) -> Option<Press> {
        if now < self.next {
            return None;
        }
        self.next += REPEAT;
        if self.next <= now {
            self.next = now + REPEAT;
        }
        Some(Press {
            repeat: true,
            ..self.press
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_ui::editor::{Command, Keymap};

    const NONE: ModifiersState = ModifiersState::empty();

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    #[test]
    fn every_key_of_the_editor_is_on_the_keyboard() {
        for key in Key::ALL {
            let code = code_of(*key).unwrap_or_else(|| panic!("{key:?}"));
            assert_eq!(key_of(code), Some(*key));
        }
        assert_eq!(key_of(KeyCode::NumpadEnter), Some(Key::Enter));
        assert_eq!(key_of(KeyCode::ShiftLeft), None);
    }

    #[test]
    fn command_is_ctrl_on_a_mac_only() {
        let labels = Labels::default();
        let command = |mac, code, held| {
            let press = press_on(mac, code, held, None, &labels)?;
            Keymap::default().command(press)
        };
        let (cmd, ctrl) = (ModifiersState::SUPER, ModifiersState::CONTROL);
        let (up, shift) = (KeyCode::ArrowUp, ModifiersState::SHIFT);
        for held in [cmd, ctrl, cmd | ctrl] {
            assert_eq!(command(true, up, held), Some(Command::NoteUp));
        }
        assert_eq!(command(false, up, ctrl), Some(Command::NoteUp));
        assert_eq!(command(false, up, cmd), Some(Command::PreviousLine));
        assert_eq!(command(true, KeyCode::KeyZ, cmd), Some(Command::Undo));
        // The system uses these itself; the real Ctrl key works.
        for (code, more) in [
            (KeyCode::KeyQ, NONE),
            (KeyCode::KeyH, NONE),
            (KeyCode::KeyM, NONE),
            (KeyCode::Space, NONE),
            (KeyCode::Digit4, shift),
        ] {
            assert_eq!(press_on(true, code, cmd | more, None, &labels), None);
            assert!(press_on(true, code, ctrl | more, None, &labels).is_some());
        }
        let paste = command(true, KeyCode::Digit4, ctrl | shift);
        assert_eq!(paste, Some(Command::PasteOver4));
    }

    #[test]
    fn the_next_window_of_macos_keeps_its_key() {
        let mut german = Labels::default();
        german.note(KeyCode::Equal, Some('´'));
        let cmd = ModifiersState::SUPER;
        assert_eq!(press_on(true, KeyCode::Equal, cmd, None, &german), None);
        let us = Labels::default();
        assert!(press_on(true, KeyCode::Equal, cmd, None, &us).is_some());
    }

    #[test]
    fn option_writes_on_a_mac_and_alt_gr_elsewhere() {
        let labels = Labels::default();
        let typed = |mac, held| {
            let press = press_on(mac, KeyCode::KeyL, held, Some('@'), &labels);
            press.and_then(|press| press.typed)
        };
        let (alt, ctrl) = (ModifiersState::ALT, ModifiersState::CONTROL);
        assert_eq!(typed(true, alt), Some('@'));
        assert_eq!(typed(true, alt | ctrl), None);
        assert_eq!(typed(true, alt | ModifiersState::SUPER), None);
        assert_eq!(typed(false, alt | ctrl), Some('@'));
        assert_eq!(typed(false, ctrl), None);
        // The menu key of a PC on a Mac is no letter.
        assert_eq!(written_on(true, NONE, Some('\u{f735}')), None);
        assert_eq!(written_on(true, NONE, Some('?')), Some('?'));
    }

    #[test]
    fn labels_are_learned_from_presses() {
        let mut labels = Labels::default();
        labels.read_keyboard();
        labels.note(KeyCode::KeyY, Some('z'));
        assert_eq!(labels.of(Key::Y), Some('z'));
        labels.note(KeyCode::KeyY, Some('\u{1a}'));
        labels.note(KeyCode::Enter, Some('\r'));
        assert_eq!(labels.of(Key::Y), Some('z'));
        assert_eq!(labels.of(Key::Enter), None);
        // Undo goes by the letter.
        let undo = press_on(false, KeyCode::KeyY, ModifiersState::CONTROL, None, &labels);
        assert_eq!(
            Keymap::default().command(undo.unwrap()),
            Some(Command::Undo)
        );
    }

    #[test]
    fn a_held_key_acts_eight_times_a_second() {
        let press = Press::new(Chord::new(Key::Right));
        let mut held = Held::new(KeyCode::ArrowRight, press, false, ms(1000));
        assert_eq!(held.due(ms(1124)), None);
        let again = held.due(ms(1125)).unwrap();
        assert!(again.repeat);
        assert_eq!(again.chord, press.chord);
        // Frames do not fall on the beat of the repeat; its rate stays.
        let frames = (1126..2126).step_by(16);
        let count = frames.filter(|now| held.due(ms(*now)).is_some()).count();
        assert_eq!(count, 7);
        // One comes after a long break, and the next in its time.
        assert!(held.due(ms(9000)).is_some());
        assert_eq!(held.due(ms(9001)), None);
        assert_eq!(held.due(ms(9124)), None);
        assert!(held.due(ms(9125)).is_some());
        // A letter waits longer, but then it is as fast.
        let mut letter = Held::new(KeyCode::KeyA, press, true, ms(1000));
        assert_eq!(letter.due(ms(1499)), None);
        assert!(letter.due(ms(1500)).is_some());
        assert!(letter.due(ms(1625)).is_some());
    }
}
