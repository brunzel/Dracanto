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
            (&["PageUp", "PageDown"], "Previous or next page"),
        ],
    ),
    (
        "Song selection",
        &[
            (&["←", "→"], "Browse through the songs"),
            (&["↑", "↓"], "Change the group"),
            (&["Shift+←", "Shift+→"], "Previous or next letter"),
            (
                &["Shift+↑", "Shift+↓"],
                "Previous or next letter of the groups",
            ),
            (&["Home", "End"], "First or last song"),
            (
                &["A–Z"],
                "Search for title, artist, year, genre, language or lyrics",
            ),
            (&["Tab"], "Random song"),
            (&["Shift+Tab"], "Random song from all groups"),
            (&["F2"], "Medley of 5 random songs"),
            (&["F3"], "Favorite on or off"),
            (&["F4"], "Change what the groups stand for"),
            (&["F5"], "Put the song into the playlist or take it out"),
            (&["Shift+F5"], "Choose the playlist for the song"),
            (&["F6"], "Change the order"),
            (&["F7"], "Playback without singing"),
            (&["F8"], "Song menu"),
            (&["F9"], "Medley with this song"),
            (&["Enter"], "Sing"),
            (&["Ctrl+E"], "Edit the song"),
            (&["Ctrl+M"], "Song from a MIDI file"),
            (&["Ctrl+R"], "Read the songs again"),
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
            (&["K"], "Remove the voice or bring it back"),
            (&["W"], "Camera on or off"),
            (&["A"], "Picture format"),
            (&["E"], "Settings, without losing the song"),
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
            (&["K"], "Remove the voice or bring it back"),
            (&["W"], "Camera on or off"),
            (&["A"], "Picture format"),
            (&["E"], "Settings, without losing the song"),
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
            (&["R", "J"], "Draw a song or use a joker"),
            (&["Esc"], "Standings"),
        ],
    ),
    (
        "Teams",
        &[
            (&["R"], "Draw a song"),
            (&["1–3"], "Use a joker of this team"),
            (&["F2"], "Choose a profile"),
            (&["Esc"], "Standings"),
        ],
    ),
    (
        "Open Mic",
        &[
            (&["Enter"], "Sing now"),
            (&["Tab"], "Standings"),
            (&["←", "→"], "Rounds"),
            (&["Space"], "Make a guest the organizer"),
            (&["F2"], "Choose a profile"),
            (&["Delete"], "Take the next group off the queue"),
            (&["A"], "Start the songs automatically, or stop that"),
            (&["L"], "Let the next group sing first"),
            (&["P"], "Print the picture"),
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
                "Turn the pages of the queue",
            ),
            (&["Delete"], "Take the last song out of the queue"),
        ],
    ),
    (
        "Statistics",
        &[
            (&["Enter"], "Open, or sort by this column"),
            (&["A–Z"], "Search"),
            (&["F2"], "Show one player only"),
            (&["Delete"], "Delete results"),
            (&["PageUp", "PageDown"], "Previous or next page"),
            (&["F5"], "Retry saving"),
            (&["F6"], "Continue without recording"),
        ],
    ),
    (
        "Settings",
        &[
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
            (&["↑", "↓"], "Previous or next page"),
            (&["→", "Enter"], "Into the page; ↑ and ↓ scroll there"),
            (&["←"], "Back to the list of pages"),
            (&["PageUp", "PageDown"], "Scroll"),
            (&["Tab"], "Next link or picture"),
            (&["Esc"], "Back"),
            (&["F1"], "Close"),
        ],
    ),
    ("Song editor", &[(&["F1", "Tab"], "Commands and keys")]),
];

pub const TITLE: &str = "Keys at a glance";

/// `Ctrl+E` as it is printed on the keys of this language.
fn printed(keys: &str, language: Language) -> String {
    let names = keys.split('+').map(|name| match (name, language) {
        // Written as one word, it is a key of the catalog.
        ("PageUp", Language::English) => "Page Up",
        ("PageDown", Language::English) => "Page Down",
        _ => translate(language, name),
    });
    names.collect::<Vec<_>>().join("+")
}

/// The page, as it stands in `docs/help`, without the notice at its end.
pub fn markdown(language: Language) -> String {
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
            let keys = keys.iter().map(|k| format!("`{}`", printed(k, language)));
            let keys = keys.collect::<Vec<_>>().join(" ");
            page += &format!("| {keys} | {} |\n", tr(effect));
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
