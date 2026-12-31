//! The keys of the game, screen by screen, in the language of the game. The
//! song editor has a page of its own for its keys.
//!
//! `docs/help/en/keys.md` and its German sister are for the wiki; tests compare
//! them with this table.

use rsing_library::Language;

use crate::i18n::translate;

/// Keys that do the same, and what they do.
type Row = (&'static [&'static str], &'static str);

pub const SECTIONS: &[(&str, &[Row])] = &[
    (
        "Everywhere",
        &[
            (&["↑", "↓", "←", "→", "Tab"], "Move the selection"),
            (&["Enter"], "Choose"),
            (&["Esc"], "Back"),
            (&["F1"], "Help for this screen"),
            (&["PageUp", "PageDown"], "Song volume"),
            (&["F10"], "Sing with your phone"),
            (&["F11", "Cmd+F"], "Full screen on or off"),
            (&["F12"], "Save a picture of the screen"),
        ],
    ),
    (
        "Players",
        &[
            (&["←", "→"], "Change the number of players, after Enter"),
            (&["D"], "Change the difficulty"),
            (&["F2"], "Choose a profile"),
            (&["F3"], "Create profile"),
            (&["F4"], "Play as a guest"),
            (&["Delete"], "Delete profile"),
            (&["PageUp", "PageDown"], "Previous or next page"),
        ],
    ),
    (
        "Song selection",
        &[
            (&["←", "→"], "Browse through the songs"),
            (&["↑", "↓"], "Change the group"),
            (&["Shift+←", "Shift+→"], "Previous or next letter"),
            (&["Shift+↑", "Shift+↓"], "Jump by group initial"),
            (&["Home", "End"], "First or last song"),
            (
                &["A–Z"],
                "Search for title, artist, year, genre, language or lyrics",
            ),
            (&["Tab"], "Random song"),
            (&["Shift+Tab"], "Random song from all groups"),
            (&["F2"], "Medley of 5 random songs"),
            (&["F3"], "Favorite on or off"),
            (&["F4"], "Change grouping"),
            (&["F5"], "Put the song into the playlist or take it out"),
            (&["Shift+F5"], "Choose playlist"),
            (&["F6"], "Sort songs"),
            (&["F7"], "Playback without singing"),
            (&["F8"], "Song menu"),
            (&["F9"], "Medley with this song"),
            (&["Enter"], "Sing"),
            (&["Ctrl+E", "Cmd+E"], "Edit the song"),
            (&["Ctrl+M"], "Song from a MIDI file"),
            (&["Ctrl+R", "Cmd+R"], "Read the songs again"),
        ],
    ),
    (
        "Playlists",
        &[
            (&["Enter"], "Put the song into the list or take it out"),
            (&["→"], "Show the songs of the list"),
            (&["F2"], "Rename playlist"),
            (&["F3"], "New playlist"),
            (&["F4"], "Import a playlist"),
            (&["F7"], "Export the playlist"),
            (&["F9"], "Sing the list as a medley"),
            (&["Alt+↑", "Alt+↓"], "Move the song up or down"),
            (&["Delete"], "Delete the list, or take the song out"),
        ],
    ),
    (
        "Countdown of a duet",
        &[
            (&["Tab"], "All singers change to the other part"),
            (&["1–6"], "This singer changes to the other part"),
            (&["Space"], "Stop the countdown or let it go on"),
        ],
    ),
    (
        "Singing",
        &[
            (&["P", "Space"], "Pause or continue"),
            (&["S"], "Skip a long break or the end"),
            (&["V"], "Change the view"),
            (
                &["N"],
                "Hide notes, points, lyrics and time, one after the other",
            ),
            (&["L"], "Hide or show the lyrics"),
            (&["U", "I"], "Original vocals"),
            (&["K"], "Toggle vocals"),
            (&["W"], "Camera on or off"),
            (&["A"], "Picture format"),
            (&["E"], "Open settings"),
            (&["D"], "Change the difficulty"),
            (&["Esc"], "Leave the song"),
            (&["R"], "Start again, during a pause"),
            (&["Y", "N"], "Answer a question with yes or no"),
        ],
    ),
    (
        "Karaoke",
        &[
            (&["Enter"], "Skip the title before the song"),
            (&["P", "Space"], "Pause or continue"),
            (&["N"], "Next song"),
            (&["S"], "Skip a long break or the end"),
            (&["U", "I"], "Original vocals"),
            (&["K"], "Toggle vocals"),
            (&["W"], "Camera on or off"),
            (&["A"], "Picture format"),
            (&["E"], "Open settings"),
            (&["R"], "Start again, during a pause"),
            (&["Esc"], "Pause, then Enter for the song selection"),
        ],
    ),
    (
        "Results",
        &[
            (&["Space"], "Show everything at once"),
            (&["↑", "↓"], "Previous or next page"),
            (&["V"], "Listen to the voices"),
            (&["R"], "Sing again"),
            (&["F7"], "Accept the suggested mic delay"),
        ],
    ),
    (
        "Challenge",
        &[
            (&["O"], "Options"),
            (&["←", "→"], "Change the value"),
            (&["M"], "Microphones"),
            (&["T"], "Standings"),
            (&["R", "J"], "Draw a song or use a joker"),
            (&["Esc"], "Save and return to Party"),
        ],
    ),
    (
        "Teams",
        &[
            (&["M"], "Microphones"),
            (&["T"], "Standings"),
            (&["R", "J"], "Draw a song or use a joker"),
            (&["1–3"], "Use a joker of this team"),
            (&["F2"], "Choose a profile"),
            (&["Esc"], "Save and return to Party"),
        ],
    ),
    (
        "Tic Tac Toe",
        &[
            (&["M"], "Microphones"),
            (&["T"], "Game board"),
            (&["R", "J"], "Draw a song or use a joker"),
            (&["1–2"], "Use a joker of this team"),
            (&["Esc"], "Back"),
        ],
    ),
    (
        "Knockout tournament",
        &[
            (&["M"], "Microphones"),
            (&["T"], "Tournament bracket"),
            (&["R", "J"], "Draw a song or use a joker"),
            (&["1–2"], "Use that singer’s joker"),
            (&["Esc"], "Back"),
        ],
    ),
    (
        "Group tournament",
        &[
            (&["M"], "Microphones"),
            (&["T"], "Group tournament"),
            (&["R", "J"], "Draw a song or use a joker"),
            (&["1–6"], "Use that singer’s joker"),
            (&["Esc"], "Back"),
        ],
    ),
    (
        "Open Mic",
        &[
            (&["Enter"], "Sing now"),
            (&["Tab"], "Standings"),
            (&["←", "→"], "Rounds"),
            (&["Space"], "Choose an organizer"),
            (&["F2"], "Choose a profile"),
            (&["Delete"], "Take the next group off the queue"),
            (&["M"], "Microphones"),
            (&["A"], "Toggle auto-start"),
            (&["L"], "Let the next group sing first"),
            (&["P"], "Print QR code"),
            (&["Esc"], "Save and return to Party"),
        ],
    ),
    (
        "Medley",
        &[
            (&["Enter"], "Add to the queue"),
            (&["F9"], "Sing now"),
            (&["Shift+F9"], "Sing shuffled"),
            (
                &["Shift+PageUp", "Shift+PageDown"],
                "Page through the queue",
            ),
            (&["Delete"], "Remove last song"),
        ],
    ),
    (
        "Statistics",
        &[
            (&["Enter"], "Open, or sort by this column"),
            (&["A–Z"], "Search"),
            (&["F2"], "Filter by player"),
            (&["Delete"], "Delete results"),
            (&["PageUp", "PageDown"], "Previous or next page"),
            (&["F5"], "Retry saving"),
            (&["F6"], "Continue without recording"),
        ],
    ),
    (
        "Settings",
        &[
            (&["Home", "End"], "Jump to the beginning or end"),
            (&["Tab", "Shift+Tab"], "Previous or next category"),
            (&["←", "→"], "Change the value"),
            (&["Delete"], "Take the change back"),
        ],
    ),
    (
        "Microphones",
        &[
            (&["1–6"], "Choose the player"),
            (&["↑", "↓"], "Choose the microphone"),
            (&["Tab"], "Next setting"),
            (&["←", "→"], "Change the value"),
            (&["Enter"], "Measure the mic delay"),
            (&["Delete"], "Hide or show a microphone"),
            (&["Delete"], "Remove a phone from the list"),
        ],
    ),
    (
        "Help",
        &[
            (&["A–Z"], "Search"),
            (&["↑", "↓"], "Scroll"),
            (&["→", "Enter"], "Into the page; ↑ and ↓ scroll there"),
            (&["←"], "Back to the list of pages"),
            (&["PageUp", "PageDown"], "Scroll"),
            (&["Home", "End"], "Jump to the beginning or end"),
            (&["Tab"], "Next link or picture"),
            (&["Esc"], "Back"),
            (&["F1"], "Close"),
        ],
    ),
    ("Song editor", &[(&["F1", "Tab"], "Commands and keys")]),
];

pub const TITLE: &str = "Keys at a glance";

pub fn markdown(language: Language) -> String {
    table(language, Some(cfg!(target_os = "macos")))
}

/// The wiki names both keyboards. In the game the first key is the
/// one offered on the player's keyboard, including Ctrl for MIDI on a Mac.
pub(super) fn table(language: Language, mac: Option<bool>) -> String {
    let tr = |text| translate(language, text);
    let mut page = format!("# {}\n", tr(TITLE));
    for (title, rows) in SECTIONS {
        let heads = (tr("Key"), tr("Effect"));
        page += &format!(
            "\n## {}\n\n| {} | {} |\n|---|---|\n",
            tr(title),
            heads.0,
            heads.1
        );
        for (keys, effect) in *rows {
            let shown = |key: &&str| match mac {
                None => true,
                Some(true) => !matches!(*key, "F11" | "Ctrl+E" | "Ctrl+R"),
                Some(false) => !key.starts_with("Cmd+"),
            };
            let keys = keys.iter().copied().filter(shown).map(|key| {
                let name = crate::pad::keyboard_name(key, language, mac == Some(true));
                format!("`{name}`")
            });
            let keys = keys.collect::<Vec<_>>().join(" ");
            let action = tr(effect);
            page += &format!("| {keys} | {action} |\n");
        }
    }
    page
}

/// Whether a piece of code on a page is a key, or keys that are pressed
/// together, and not the name of a file.
pub fn is_key(code: &str) -> bool {
    const NAMES: &[&str] = &[
        "Page Up",
        "Page Down",
        "PageUp",
        "PageDown",
        "Home",
        "End",
        "Insert",
        "Delete",
        "Backspace",
        "Enter",
        "Space",
        "Tab",
        "Esc",
        "Shift",
        "Ctrl",
        "Alt",
        "Cmd",
        "A–Z",
    ];
    let single = |name: &str| {
        let mut chars = name.chars();
        let one = chars.next().is_some() && chars.next().is_none();
        let function = name.strip_prefix('F').and_then(|n| n.parse::<u8>().ok());
        let mut range = name.split('–');
        let digits = |part: Option<&str>| part.is_some_and(|p| p.parse::<u8>().is_ok());
        one || function.is_some_and(|n| (1..=24).contains(&n))
            || (digits(range.next()) && digits(range.next()))
            || NAMES.contains(&name)
            || Language::ALL
                .into_iter()
                .any(|language| NAMES.iter().any(|key| translate(language, key) == name))
    };
    // The key + stands behind a + of its own.
    single(code)
        || code
            .strip_suffix("++")
            .unwrap_or(code)
            .split('+')
            .all(single)
}
