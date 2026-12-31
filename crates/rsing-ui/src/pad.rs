//! Hints for a game controller. While one was used last, the signs of its
//! buttons stand where the keys stand otherwise.
//!
//! A hint keeps one English source text for both. [`hint`] finds the names of the
//! keys in the translation, because every language keeps the order of the parts,
//! and puts [`PadSign`]s in their place. So a hint is translated once.

use std::borrow::Cow;
use std::cell::Cell;

use rsing_library::Language;
use rsing_render::{PadSign, PadStyle};

use crate::i18n::{language, tr, translate};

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
        "Up/Down" | "↑" | "↓" => &[Vertical],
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
        "F10" => &[North],
        "Delete" => &[Stick],
        "Type" => &[Stick],
        _ => &[],
    }
}

/// One button as text, or nothing while no controller is used.
pub fn sign(sign: PadSign) -> Option<String> {
    let look = LOOK.get()?;
    Some(look.sign(sign))
}

impl Look {
    /// Also used while the keyboard controls the help.
    pub fn sign(self, sign: PadSign) -> String {
        let look = self;
        let sign = match sign {
            PadSign::South if look.swapped => PadSign::East,
            PadSign::East if look.swapped => PadSign::South,
            sign => sign,
        };
        sign.text(look.style)
    }
}

fn signs(buttons: &[PadSign]) -> Option<String> {
    let signs: Option<Vec<_>> = buttons.iter().map(|&button| sign(button)).collect();
    signs.filter(|signs| !signs.is_empty()).map(|s| s.join(" "))
}

/// A key or a combination as it is printed on keyboards of the language.
pub fn key_name(name: &'static str) -> String {
    keyboard_name(name, language(), cfg!(target_os = "macos"))
}

/// Keyboard shortcuts shared by the song list, its menu and the help.
/// Only shortcuts handled with Command on the Mac should advertise that key.
pub fn keyboard_name(name: &str, language: Language, mac: bool) -> String {
    let part = |part| match part {
        "Ctrl" if mac && matches!(name, "Ctrl+E" | "Ctrl+R") => translate(language, "Cmd"),
        "Ctrl" if mac => "Ctrl",
        "Del" => translate(language, "Delete"),
        "PageUp" if language == Language::English => "Page Up",
        "PageDown" if language == Language::English => "Page Down",
        key => translate(language, key),
    };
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
    caption_with(name, words, &[], " · ")
}

/// Keep the keyboard's separator and local mappings while using the same
/// spacing after a button symbol everywhere.
pub(crate) fn caption_with(
    name: &'static str,
    words: &str,
    own: &[(&str, &'static [PadSign])],
    keyboard_separator: &str,
) -> String {
    match key_with(name, own) {
        Some(sign) if active() => format!("{sign} {words}"),
        Some(key) => format!("{key}{keyboard_separator}{words}"),
        None => words.into(),
    }
}

/// The translation of a hint with keys, or with the buttons of a controller.
pub fn hint(english: &'static str) -> Cow<'static, str> {
    let translated = tr(english);
    if active() {
        Cow::Owned(with_signs(english, translated, buttons))
    } else {
        arrow_hint(translated)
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
        arrow_hint(translated)
    }
}

/// Arrows are already visual key labels. Keep punctuation after written
/// key names, including combinations such as "Page ↑".
pub fn arrow_hint(text: &str) -> Cow<'_, str> {
    const ARROWS: [char; 4] = ['←', '→', '↑', '↓'];
    if !text.contains(ARROWS) {
        return Cow::Borrowed(text);
    }
    let mut result = String::new();
    let mut start = 0;
    for (i, ch) in text.match_indices(SEPARATORS) {
        let part = text[start..i].trim_end();
        let key = BETWEEN
            .iter()
            .fold(part, |s, sep| s.rsplit_once(sep).map_or(s, |(_, k)| k))
            .trim();
        if key.ends_with(ARROWS) && !key.chars().any(char::is_alphanumeric) {
            result.push_str(part);
            result.push(' ');
            start = text.len() - text[i + ch.len()..].trim_start().len();
        }
    }
    if start == 0 {
        return Cow::Borrowed(text);
    }
    result.push_str(&text[start..]);
    Cow::Owned(result)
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

/// The controller menu has a fixed button, including on screens where Start
/// is already in use for playback, pausing, or selecting a song.
pub fn actions_hint() -> String {
    sign(PadSign::View).map_or_else(String::new, |view| format!("{view} {}", tr("Actions")))
}

/// A footer with a route to the less common actions on the current screen.
pub fn with_actions(hint: &str) -> String {
    if active() {
        format!("{hint}   {}", actions_hint())
    } else {
        hint.into()
    }
}

/// On a controller the phone dialog has a direct button.
pub fn with_phones(hint: &str) -> String {
    if active() {
        let phones = caption("F10", tr("Phones"));
        if hint.is_empty() {
            return phones;
        }
        format!("{hint}   {phones}")
    } else {
        hint.into()
    }
}

/// The two buttons that jump to either end of this list.
pub fn bounds_hint(backward: PadSign, forward: PadSign) -> String {
    let Some(look) = LOOK.get() else {
        return String::new();
    };
    format!(
        "{} {}   {} {}",
        look.sign(backward),
        tr("Start"),
        look.sign(forward),
        tr("End")
    )
}

/// "1-3 = change one part", where every singer has a button.
pub fn numbered_hint(english: &'static str, count: usize) -> String {
    let translated = crate::i18n::numbered(english, count);
    if !active() {
        return translated;
    }
    const ORDER: [PadSign; 6] = [
        PadSign::LeftShoulder,
        PadSign::RightShoulder,
        PadSign::LeftTrigger,
        PadSign::RightTrigger,
        PadSign::LeftStick,
        PadSign::RightStick,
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

/// Split just the key prefix. The action itself may contain punctuation.
const SEPARATORS: [char; 4] = ['=', '＝', ':', '：'];

fn part(
    source: &str,
    shown: &str,
    buttons: &impl Fn(&str) -> &'static [PadSign],
) -> Option<String> {
    if let (Some((keys, _)), Some((_, words))) =
        (source.split_once(SEPARATORS), shown.split_once(SEPARATORS))
    {
        let names: Vec<_> = keys.trim_end().split(" / ").collect();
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
        return signs(&wanted).map(|signs| format!("{signs} {}", words.trim_start()));
    }
    // "Enter play": the key is a word of the sentence.
    let name = source.split(' ').next().unwrap_or_default();
    let Some(sign) = signs(buttons(name)) else {
        return Some(shown.into());
    };
    for name in [tr(name), name] {
        if let Some((before, after)) = shown.split_once(name) {
            // Some translations add a separator even for "Enter play".
            if let Some(words) = after.trim_start().strip_prefix(SEPARATORS) {
                return Some(format!("{before}{sign} {}", words.trim_start()));
            }
            if before.is_empty() && !after.is_empty() {
                return Some(format!("{sign} {}", after.trim_start()));
            }
            return Some(format!("{before}{sign}{after}"));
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
        for (mac, edit, read, midi) in [
            (true, "Cmd+E", "Cmd+R", "Ctrl+M"),
            (false, "Strg+E", "Strg+R", "Strg+M"),
        ] {
            let shown = |keys| keyboard_name(keys, Language::German, mac);
            assert_eq!(shown("Ctrl+E"), edit);
            assert_eq!(shown("Ctrl+R"), read);
            assert_eq!(shown("Ctrl+M"), midi);
        }
        set_language(Language::German);
        assert_eq!(key_name("Del"), "Entf");
        assert_eq!(key_name("Shift+Tab"), "Umschalt+Tab");
        assert_eq!(key_name("F3"), "F3");
        set_language(Language::French);
        assert_eq!(key_name("Esc"), "Échap");
        set_language(Language::English);
    }

    /// Every hint that is shown with [`hint`], and how many signs it gets.
    const HINTS: &[(&str, usize)] = &[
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
        ("Up/Down = choose   Enter = open   Del = reset   Esc = back", 4),
        ("Up/Down = choose   Left/Right = change   Enter = select   Esc = back", 4),
        ("Up/Down = scroll   PgUp/PgDn = page", 3),
        ("PgUp/PgDn: page", 2),
        ("Arrows = move   Enter = select   Esc = back", 3),
        ("Esc = back", 1),
        ("Left/Right: change value · Enter / Esc: done", 3),
        (
            "Arrows / Tab: choose · Enter: select or edit · Esc: back",
            3,
        ),
        ("Left/Right: change · Up/Down: choose · Enter: done", 3),
        ("Arrows / Tab: choose · Enter: select", 2),
        ("Enter: continue · Esc: leave challenge", 2),
        ("Enter adds the selected song", 1),
        ("F5 playlist", 1),
        ("F8 menu", 1),
        ("F10: connect phones", 1),
        ("F9: sing now", 1),
        ("F9: sing now · Shift+F9: shuffled", 1),
        (
            "1-6 = player   Up/Down = device   Left/Right = channel   Delete = hide or show   Esc = back",
            6,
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
        ("←/→ = stop", 1),
        ("Your voice is being recorded   ←/→ = stop", 1),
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
            for &(english, buttons) in HINTS {
                set_look(None);
                assert_eq!(hint(english), arrow_hint(tr(english)));
                set_look(Some(XBOX));
                let shown = hint(english);
                assert_eq!(count(&shown), buttons, "{language:?} {shown}");
                assert!(!shown.contains(SEPARATORS), "{language:?} {shown}");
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
    fn arrows_and_named_keys_can_share_a_keyboard_hint() {
        assert_eq!(
            arrow_hint("↑/↓ = wählen   ←/→: ändern · Enter: fertig"),
            "↑/↓ wählen   ←/→ ändern · Enter: fertig"
        );
        assert_eq!(arrow_hint("←/→：停止"), "←/→ 停止");
        assert_eq!(
            arrow_hint("Bild ↑ = Seite   Esc: zurück"),
            "Bild ↑ = Seite   Esc: zurück"
        );
        assert_eq!(arrow_hint("←/F2 = stop"), "←/F2 = stop");
    }

    #[test]
    fn signs_stand_where_the_keys_were() {
        let sign = |sign: PadSign| sign.text(PadStyle::Xbox);
        let (a, b) = (sign(PadSign::South), sign(PadSign::East));
        set_look(Some(XBOX));
        assert_eq!(hint("Enter play"), format!("{a} play"));
        assert_eq!(
            hint("Enter: continue · Esc: leave challenge"),
            format!("{a} continue · {b} leave challenge")
        );
        assert_eq!(caption("Esc", "Leave"), format!("{b} Leave"));
        // No button changes the difficulty while singing.
        assert_eq!(caption("D", "Easy"), "Easy");
        assert_eq!(key("F4"), None);
        let three = numbered_hint("1-{n} = change one part", 3);
        assert_eq!(count(&three), 3);
        assert_eq!(key_with("F10", &[]), Some(sign(PadSign::North)));
        let six = numbered_hint("1-{n} = change one part", 6);
        assert_eq!(count(&six), 6);
        assert!(six.contains(&sign(PadSign::LeftStick)));
        assert!(six.contains(&sign(PadSign::RightStick)));
        assert_eq!(
            three,
            format!(
                "{} {} {} change one part",
                sign(PadSign::LeftShoulder),
                sign(PadSign::RightShoulder),
                sign(PadSign::LeftTrigger)
            )
        );

        set_look(Some(Look {
            swapped: true,
            style: PadStyle::PlayStation,
        }));
        let circle = PadSign::East.text(PadStyle::PlayStation);
        assert_eq!(hint("Enter play"), format!("{circle} play"));

        set_look(None);
        assert_eq!(caption("D", "Easy"), "D · Easy");
        assert_eq!(key("F4").as_deref(), Some("F4"));
        assert_eq!(hint("Space = pause"), "Space = pause");
        assert_eq!(hint("F9: sing now"), "F9: sing now");
        assert_eq!(
            numbered_hint("1-{n} = change one part", 3),
            "1-3 = change one part"
        );
    }

    #[test]
    fn phones_and_list_boundaries_only_appear_with_controller_buttons() {
        let bounds = || bounds_hint(PadSign::LeftTrigger, PadSign::RightTrigger);
        set_look(None);
        assert_eq!(bounds(), "");
        assert_eq!(with_phones("F1: Help"), "F1: Help");
        set_language(Language::German);
        for style in [PadStyle::PlayStation, PadStyle::Xbox, PadStyle::Plain] {
            let look = Look {
                style,
                swapped: true,
            };
            set_look(Some(look));
            let phones = format!("{} Handys", look.sign(PadSign::North));
            assert_eq!(with_phones(""), phones);
            assert_eq!(with_phones("Hilfe"), format!("Hilfe   {phones}"));
            assert_eq!(
                bounds(),
                format!(
                    "{} Start   {} Ende",
                    look.sign(PadSign::LeftTrigger),
                    look.sign(PadSign::RightTrigger)
                )
            );
        }
        set_look(None);
        set_language(Language::English);
    }

    #[test]
    fn screen_specific_captions_keep_the_keyboard_separator_only_on_the_keyboard() {
        let closing = || caption_with("A", "Stop", &[("A", &[PadSign::RightTrigger])], ": ");
        set_look(None);
        assert_eq!(closing(), "A: Stop");
        set_look(Some(XBOX));
        assert_eq!(
            closing(),
            format!("{} Stop", XBOX.sign(PadSign::RightTrigger))
        );
        assert_eq!(
            caption("↓", "Filters"),
            format!("{} Filters", XBOX.sign(PadSign::Vertical))
        );
        set_look(None);
    }

    #[test]
    fn pad_hints_remove_only_the_separator_after_the_buttons() {
        set_look(Some(XBOX));
        let a = XBOX.sign(PadSign::South);
        for shown in [
            "Enter: Track: 1",
            "Enter ＝ Track: 1",
            "Enter ：Track: 1",
            "Enter : Track: 1",
        ] {
            for source in ["Enter play", "Enter = play"] {
                assert_eq!(with_signs(source, shown, buttons), format!("{a} Track: 1"));
            }
        }
        assert_eq!(
            with_signs(
                "Recording paused · F5: retry",
                "Recording paused · F5: retry",
                buttons
            ),
            format!("Recording paused · {} retry", XBOX.sign(PadSign::West))
        );
        set_look(None);
    }
}
