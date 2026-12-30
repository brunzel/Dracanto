//! Hints for a game controller. While one was used last, the signs of its
//! buttons stand where the keys stand otherwise.
//!
//! A hint keeps one English source text for both. [`hint`] finds the names of the
//! keys in the translation, because every language keeps the order of the parts,
//! and puts [`PadSign`]s in their place. So a hint is translated once.

use std::borrow::Cow;
use std::cell::Cell;

use rsing_render::{PadSign, PadStyle};

use crate::i18n::tr;

/// What the hints show for a controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub style: PadStyle,
    /// The lower button goes back and the right one confirms.
    pub swapped: bool,
}

thread_local! { static LOOK: Cell<Option<Look>> = const { Cell::new(None) }; }

/// `None` while the keyboard or the mouse was used last.
pub fn set_look(look: Option<Look>) {
    LOOK.set(look);
}

/// Whether a controller was used last.
pub fn active() -> bool {
    LOOK.get().is_some()
}

/// The buttons that do what a key does, by its name in an English hint. This is
/// the other side of the table in `rsing-bin/src/gamepad.rs`.
fn buttons(key: &str) -> &'static [PadSign] {
    use PadSign::*;
    match key {
        "Up/Down" => &[Vertical],
        "Left/Right" | "←/→" => &[Horizontal],
        "Arrows" | "arrows" => &[Cross],
        "Enter" => &[South],
        "Esc" => &[East],
        "Tab" | "S" | "R" | "Del" | "F5" => &[West],
        "F3" | "F6" | "F7" | "N" => &[North],
        "Space" | "P" | "F8" | "F9" => &[Start],
        "PgUp/PgDn" => &[LeftTrigger, RightTrigger],
        "1-6" => &[LeftShoulder, RightShoulder],
        "F1" => &[View],
        "Type" => &[Stick],
        _ => &[],
    }
}

/// One button as text, or nothing while no controller is used.
pub fn sign(sign: PadSign) -> Option<String> {
    let look = LOOK.get()?;
    let sign = match sign {
        PadSign::South if look.swapped => PadSign::East,
        PadSign::East if look.swapped => PadSign::South,
        sign => sign,
    };
    Some(sign.text(look.style))
}

fn signs(buttons: &[PadSign]) -> Option<String> {
    let signs: Option<Vec<_>> = buttons.iter().map(|&button| sign(button)).collect();
    signs.filter(|signs| !signs.is_empty()).map(|s| s.join(" "))
}

/// A key or a combination as it is printed on keyboards of the language.
pub fn key_name(name: &'static str) -> String {
    let part = |part| tr(if part == "Del" { "Delete" } else { part });
    name.split('+').map(part).collect::<Vec<_>>().join("+")
}

/// The name of a key, or the button that does the same. `None` if a controller is
/// used that has no button for it.
pub fn key(name: &'static str) -> Option<Cow<'static, str>> {
    if active() {
        signs(buttons(name)).map(Cow::Owned)
    } else {
        Some(Cow::Borrowed(name))
    }
}

/// A caption of a button on the screen with its key: "P · Pause".
pub fn caption(name: &'static str, words: &str) -> String {
    match key(name) {
        Some(sign) if active() => format!("{sign} {words}"),
        Some(_) => format!("{} · {words}", key_name(name)),
        None => words.into(),
    }
}

/// The translation of a hint with keys, or with the buttons of a controller.
pub fn hint(english: &'static str) -> Cow<'static, str> {
    let translated = tr(english);
    if active() {
        Cow::Owned(with_signs(english, translated, buttons))
    } else {
        Cow::Borrowed(translated)
    }
}

/// A hint of a page where some buttons do something else than usual.
pub fn hint_with(english: &'static str, own: &[(&str, &'static [PadSign])]) -> Cow<'static, str> {
    let translated = tr(english);
    if active() {
        Cow::Owned(with_signs(english, translated, |key| {
            buttons_with(key, own)
        }))
    } else {
        Cow::Borrowed(translated)
    }
}

/// The key or the button of such a page. `None` if no button does it.
pub fn key_with(name: &'static str, own: &[(&str, &'static [PadSign])]) -> Option<String> {
    match active() {
        true => signs(buttons_with(name, own)),
        false => Some(key_name(name)),
    }
}

fn buttons_with(key: &str, own: &[(&str, &'static [PadSign])]) -> &'static [PadSign] {
    let found = own.iter().find(|(name, _)| *name == key);
    found.map_or_else(|| buttons(key), |(_, signs)| signs)
}

/// "1-3 = change one part", where every singer has a button.
pub fn numbered_hint(english: &'static str, count: usize) -> String {
    let translated = crate::i18n::numbered(english, count);
    if !active() {
        return translated;
    }
    const ORDER: [PadSign; 4] = [
        PadSign::LeftShoulder,
        PadSign::RightShoulder,
        PadSign::LeftTrigger,
        PadSign::RightTrigger,
    ];
    let shown = &ORDER[..count.min(ORDER.len())];
    with_signs(english, &translated, |_| shown)
}

const BETWEEN: [&str; 2] = ["   ", " · "];

/// Replace the keys of all parts of a hint. A part whose keys have no button is
/// left out.
fn with_signs(
    english: &str,
    translated: &str,
    buttons: impl Fn(&str) -> &'static [PadSign],
) -> String {
    let between = BETWEEN
        .into_iter()
        .find(|between| english.contains(between))
        .unwrap_or(BETWEEN[0]);
    let parts = english.split(between).zip(translated.split(between));
    let parts: Vec<_> = parts
        .filter_map(|(source, shown)| part(source, shown, &buttons))
        .collect();
    parts.join(between)
}

/// Where the keys end: "Enter = select", "Enter: select", or French with a space.
fn keys_end(part: &str) -> Option<usize> {
    part.find(['=', ':', '：'])
        .map(|at| part[..at].trim_end().len())
}

fn part(
    source: &str,
    shown: &str,
    buttons: &impl Fn(&str) -> &'static [PadSign],
) -> Option<String> {
    if let (Some(end), Some(shown_end)) = (keys_end(source), keys_end(shown)) {
        let names: Vec<_> = source[..end].split(" / ").collect();
        let mut wanted = Vec::new();
        for name in &names {
            // Beside the arrows, Tab only is another way to walk.
            if *name == "Tab" && names.len() > 1 {
                continue;
            }
            for button in buttons(name) {
                if !wanted.contains(button) {
                    wanted.push(*button);
                }
            }
        }
        return signs(&wanted).map(|signs| signs + &shown[shown_end..]);
    }
    // "Enter play": the key is a word of the sentence.
    let name = source.split(' ').next().unwrap_or_default();
    let Some(sign) = signs(buttons(name)) else {
        return Some(shown.into());
    };
    for name in [tr(name), name] {
        if shown.contains(name) {
            return Some(shown.replacen(name, &sign, 1));
        }
    }
    Some(format!("{sign} {shown}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::set_language;
    use rsing_library::Language;

    const XBOX: Look = Look {
        style: PadStyle::Xbox,
        swapped: false,
    };

    #[test]
    fn keys_are_named_as_on_the_keyboard_of_the_language() {
        set_language(Language::German);
        assert_eq!(key_name("Del"), "Entf");
        assert_eq!(key_name("Shift+Tab"), "Umschalt+Tab");
        assert_eq!(key_name("F3"), "F3");
        set_language(Language::French);
        assert_eq!(key_name("Esc"), "Échap");
        set_language(Language::English);
    }

    /// Every hint that is shown with [`hint`], and how many signs it gets.
    const HINTS: [(&str, usize); 25] = [
        (
            "Up/Down = choose   Left/Right = change   Enter = open   Del = reset   Esc = back",
            5,
        ),
        ("Up/Down = choose   Enter = select   Esc = back", 3),
        ("Up/Down = choose   Enter = select   Esc = quit", 3),
        (
            "Up/Down = choose   Left/Right = change   Del = reset   Esc = back",
            4,
        ),
        ("Up/Down = choose   Enter = open   Esc = back", 3),
        ("Left/Right: change value · Enter / Esc: done", 3),
        (
            "Arrows / Tab: choose · Enter: select or edit · Esc: back",
            3,
        ),
        ("Left/Right: change · Up/Down: choose · Enter: done", 3),
        ("Arrows / Tab: choose · Enter: select · Esc: standings", 3),
        ("Enter: continue · Esc: leave challenge", 2),
        ("Enter adds the selected song", 1),
        ("F9: sing now", 1),
        ("F9: sing now · Shift+F9: shuffled", 1),
        (
            "1-6 = player   Up/Down = device   Left/Right = channel   Delete = hide or show   Esc = back",
            5,
        ),
        ("Tab switches between the channel and these settings.", 1),
        (
            "Tab / arrows: select · Enter: activate · Esc / right-click: settings",
            3,
        ),
        ("Enter add to queue", 1),
        ("Enter play", 1),
        ("Esc back", 1),
        ("Esc clears the search", 1),
        ("Tab random", 1),
        (
            "Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back",
            5,
        ),
        ("Arrows / Tab: choose · Enter: select · Esc: back", 3),
        ("F5: retry saving · F6: continue without recording", 2),
        ("Space = pause", 1),
    ];

    /// How many buttons a text names. The second half of a wide one stands
    /// directly behind the first one.
    fn count(text: &str) -> usize {
        let signs = |style| PadSign::ALL.map(|sign| sign.text(style));
        let of = |style| -> usize {
            let signs = signs(style);
            signs
                .iter()
                .map(|sign| text.matches(sign.as_str()).count())
                .sum()
        };
        of(PadStyle::Xbox) + of(PadStyle::PlayStation) + of(PadStyle::Plain)
    }

    #[test]
    fn hints_name_the_buttons_in_every_language() {
        for language in Language::ALL {
            set_language(language);
            for (english, buttons) in HINTS {
                set_look(None);
                assert_eq!(hint(english), tr(english));
                set_look(Some(XBOX));
                let shown = hint(english);
                assert_eq!(count(&shown), buttons, "{language:?} {shown}");
                let parts = |text: &str| {
                    let split = |between| text.split(between).count();
                    split(BETWEEN[0]).max(split(BETWEEN[1]))
                };
                assert_eq!(parts(tr(english)), parts(english), "{language:?} {english}");
                for key in ["Enter", "Esc", "Tab", "PgUp", "F9"] {
                    assert!(!shown.contains(key), "{language:?} {shown}");
                }
            }
        }
        set_look(None);
        set_language(Language::English);
    }

    #[test]
    fn signs_stand_where_the_keys_were() {
        let sign = |sign: PadSign| sign.text(PadStyle::Xbox);
        let (a, b) = (sign(PadSign::South), sign(PadSign::East));
        set_look(Some(XBOX));
        assert_eq!(hint("Enter play"), format!("{a} play"));
        assert_eq!(
            hint("Enter: continue · Esc: leave challenge"),
            format!("{a}: continue · {b}: leave challenge")
        );
        assert_eq!(caption("Esc", "Leave"), format!("{b} Leave"));
        // No button changes the difficulty while singing.
        assert_eq!(caption("D", "Easy"), "Easy");
        assert_eq!(key("F4"), None);
        let three = numbered_hint("1-{n} = change one part", 3);
        assert_eq!(count(&three), 3);
        assert!(three.ends_with(" = change one part"), "{three}");

        set_look(Some(Look {
            swapped: true,
            style: PadStyle::PlayStation,
        }));
        let circle = PadSign::East.text(PadStyle::PlayStation);
        assert_eq!(hint("Enter play"), format!("{circle} play"));

        set_look(None);
        assert_eq!(caption("D", "Easy"), "D · Easy");
        assert_eq!(key("F4").as_deref(), Some("F4"));
        assert_eq!(
            numbered_hint("1-{n} = change one part", 3),
            "1-3 = change one part"
        );
    }
}
