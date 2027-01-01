//! The song list, count-in, stage and results each give the same keys different jobs.

use super::*;
use crate::voice_recording::{Listening, Voices};
use rsing_ui::{pause::PauseRow, results::NextStep};

pub(super) fn songs(app: &App, rows: &mut Shortcuts) {
    match app.game.state {
        AppState::SongSelect if app.jukebox.on() => {
            rows.add(&["Tab", "→"], "Next song");
            rows.add(&["Enter"], "Sing");
            rows.add(&["Esc", "F7"], "Song selection");
        }
        AppState::SongSelect => browse(app, rows),
        AppState::Medley => {
            rows.add(&["↑", "↓", "Tab", "Shift+Tab"], "Move the selection");
            if matches!(app.medley.cursor, 4..=6) {
                rows.add(&["←", "→"], "Change the value");
                if app.medley.cursor == 5 {
                    rows.describe(
                        &["Enter"],
                        [
                            "Toggle applause",
                            "Applaus ein- oder ausschalten",
                            "Activar o desactivar los aplausos",
                            "Activer ou couper les applaudissements",
                        ],
                    );
                } else {
                    rows.add(&["Enter"], "Change the value");
                }
            } else {
                rows.add(&["←", "→"], "Move the selection");
                rows.add(&["Enter"], "Choose");
            }
            rows.add(&["Esc"], "Back");
        }
        AppState::Countdown => countdown(app, rows),
        AppState::Gameplay => gameplay(app, rows),
        AppState::ConfirmExit => {
            rows.add(&["↑", "↓", "←", "→", "Tab"], "Move the selection");
            rows.add(&["Enter"], "Choose");
            rows.add(&["Y"], "Leave the song");
            rows.add(&["N", "Esc"], "Back to the song");
        }
        AppState::Results => results(app, rows),
        _ => {}
    }
}

fn saving(app: &App, rows: &mut Shortcuts) {
    if app.statistics.asks() || app.statistics.suspended {
        rows.add(&["F5"], "Retry saving");
    }
    if app.statistics.asks() && crate::stats::shows_save_status(app.game.state, app.medley.enabled)
    {
        rows.add(&["F6"], "Continue without recording");
    }
}

fn browse(app: &App, rows: &mut Shortcuts) {
    let list = &app.song_select;
    let selected = list.selected(&app.game.library);
    let song = selected.and_then(|i| app.game.library.get(i));
    let search = !list.filter.is_empty();
    let queue = app.medley.enabled;
    let medleys = !queue && !app.game.session.karaoke && !app.in_contest() && !list.challenge_only;
    let unsaved = app.statistics.asks() || app.statistics.suspended;
    rows.filtered("Song selection", |keys| match keys[0] {
        "A–Z" => !list.without_lyrics,
        "F2" => {
            medleys
                && song.is_some()
                && !app
                    .editor_setup
                    .opens(KeyCode::F2, ModifiersState::empty(), None)
        }
        "F9" => medleys && song.is_some(),
        "F3" => song.is_some_and(|s| !s.facts.key.is_empty()),
        "F5" | "Shift+F5" => !unsaved && song.is_some(),
        "F6" => list.sortable() && (queue || !app.statistics.asks()),
        "F7" => {
            !queue
                && !list.challenge_only
                && song.is_some()
                && !app
                    .editor_setup
                    .opens(KeyCode::F7, ModifiersState::empty(), None)
        }
        "F8" => song.is_some(),
        "Enter" | "Ctrl+E" | "Cmd+E" => !queue && song.is_some(),
        "Ctrl+M" => !queue,
        "↑" | "Shift+↑" => list.can_change_group(),
        "←" | "Shift+←" | "Home" | "Tab" => song.is_some(),
        _ => true,
    });
    if list.without_lyrics {
        rows.add(&["A–Z"], "Search");
    }
    if search {
        rows.describe(&["Backspace"], Shortcuts::DELETE_LAST);
        rows.describe(
            &["Esc"],
            [
                "Clear the search",
                "Suche leeren",
                "Borrar la búsqueda",
                "Effacer la recherche",
            ],
        );
    } else {
        rows.add(&["Esc"], "Back");
        if !queue && song.is_some() && list.group().is_some_and(|group| group.is_playlist()) {
            rows.add(&["Delete"], "Take the song out");
        }
    }
    if song.is_none() {
        rows.add(&["F8"], "Playlists");
    }
    if app.game.library.is_empty() {
        rows.add(&["Enter"], "Read the songs again");
    }
    if queue {
        let n = app.medley.queue.len();
        rows.filtered("Medley", |keys| match keys[0] {
            "Enter" => {
                n < rsing_ui::medley_queue::QUEUE_LIMIT
                    && selected.is_some_and(|index| !app.medley.queue.contains(&index))
            }
            "Shift+PageUp" => n > rsing_ui::medley_queue::QUEUE_ROWS,
            _ => n > 0,
        });
    }
    saving(app, rows);
}

fn countdown(app: &App, rows: &mut Shortcuts) {
    if app.game.session.karaoke {
        rows.add(&["Enter"], "Skip the title before the song");
        rows.add(&["P", "Space"], "Stop the countdown or let it go on");
        if app.karaoke.queue.next().is_some() {
            rows.add(&["N"], "Next song");
        }
    } else if app
        .counting
        .stage
        .as_ref()
        .is_some_and(|s| s.voices.len() > 1)
    {
        rows.add(&["Tab"], "All singers change to the other part");
        const DIGITS: [&str; 6] = ["1", "2", "3", "4", "5", "6"];
        let players = app.game.session.num_players.min(DIGITS.len());
        if players > 0 {
            rows.add(&DIGITS[..players], "This singer changes to the other part");
        }
        rows.add(&["Space"], "Stop the countdown or let it go on");
    }
    rows.add(&["Esc"], "Cancel");
}

fn gameplay(app: &App, rows: &mut Shortcuts) {
    let controls = app.gameplay_controls();
    let karaoke = app.game.session.karaoke;
    let next = karaoke && app.karaoke.queue.next().is_some();
    if controls.paused {
        rows.add(&["P", "Space", "Esc"], "Resume");
        rows.add(&["↑", "↓", "Tab", "Shift+Tab"], "Move the selection");
        if app.pause.row == PauseRow::Buttons {
            rows.add(&["←", "→"], "Move the selection");
            rows.add(&["Enter"], "Choose");
        } else {
            rows.add(&["←", "→"], "Change the value");
        }
        if controls.restart {
            rows.add(&["R"], "Restart");
        }
        if !karaoke {
            rows.add(&["N"], "Resume");
        }
        rows.add(&["Y"], "Leave the song");
        rows.add(&["E"], "Open settings");
        rows.add(&["K"], "Toggle vocals");
        rows.add(&["U", "I"], "Original vocals");
    } else {
        let section = if karaoke { "Karaoke" } else { "Singing" };
        rows.filtered(section, |keys| match keys[0] {
            "Enter" | "R" | "Y" => false,
            "N" if karaoke => false,
            "L" | "N" => !app.in_contest(),
            "S" => controls.skip,
            _ => true,
        });
    }
    if next {
        rows.add(&["N"], "Next song");
    }
    rows.add(&["Shift+PageDown", "Shift+PageUp"], "Original vocals");
}

fn results(app: &App, rows: &mut Shortcuts) {
    let steps = app.results_steps();
    let results = &app.results_screen;
    if !app
        .ui_motion
        .results
        .reveal_complete(rsing_ui::motion::policy())
    {
        rows.add(&["Space"], "Show everything at once");
    }
    if results.pages.count() > 1 {
        if app.music().is_none() {
            rows.add(&["↑", "↓", "PageUp", "PageDown"], "Previous or next page");
        } else {
            rows.add(&["↑", "↓"], "Previous or next page");
        }
    }
    if steps.len() > 1 {
        rows.add(&["←", "→", "Tab"], "Move the selection");
        rows.add(&["Enter"], "Choose");
    } else {
        rows.add(&["Enter"], "Continue");
    }
    if steps.contains(&NextStep::Restart) {
        rows.add(&["R"], "Sing again");
    }
    if results
        .delay
        .offer
        .as_ref()
        .is_some_and(|offer| !offer.applied)
    {
        rows.add(&["F7"], "Accept the suggested mic delay");
    }
    match &app.stage_extras.voices {
        Voices::Saved(_, Listening::No) => rows.add(&["V"], "Listen to the voices"),
        Voices::Saved(_, Listening::Playing(_) | Listening::Mixing(..)) => {
            rows.add(&["V"], "Stop the voices")
        }
        _ => {}
    }
    if app.open_mic.page.running {
        rows.add(&["A"], "Toggle auto-start");
    }
    rows.add(&["Esc"], "Back");
    saving(app, rows);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(state: AppState) -> App {
        let themes = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/no-themes"));
        let mut app =
            App::from_library(crate::party::tests::library(6), Default::default(), themes);
        app.game.state = state;
        app
    }

    fn keys(app: &App) -> Shortcuts {
        let mut rows = Shortcuts::default();
        songs(app, &mut rows);
        rows
    }

    #[test]
    fn song_menu_and_actions_are_separate_ways_to_reach_commands() {
        let mut app = app(AppState::SongSelect);
        app.settings.pad_signs = rsing_library::PadSigns::Xbox;
        let pad = app.help_bindings();
        let for_key = |key: &str| pad.for_keys(&[key.into()]);
        assert!(for_key("Ctrl+E").contains(tr("Song menu")));
        assert!(for_key("F7").contains(tr("Song menu")));
        assert!(for_key("Ctrl+M").contains(tr("Actions")));
        assert!(for_key("Ctrl+R").contains(tr("Actions")));
        app.medley.enabled = true;
        assert!(app.help_bindings().for_keys(&["Ctrl+E".into()]).is_empty());
    }

    #[test]
    fn the_song_menu_only_lists_shortcuts_for_available_entries_in_help() {
        let mut app = app(AppState::SongSelect);
        app.game.session.karaoke = true;
        app.open_song_menu();
        let (rows, _) = app.screen_controls();
        let has = |key: &str| rows.iter().any(|row| row.keys.iter().any(|k| k == key));
        assert!(has("F3") && has("F7") && has(&rsing_ui::pad::key_name("Enter")));
        assert!(!has("F2") && !has("F9") && !has("F4"));
    }

    #[test]
    fn song_keys_follow_the_list_search_and_playback() {
        let mut app = app(AppState::SongSelect);
        let full = keys(&app);
        assert!(full.has("F2") && full.has("F9") && full.has("Ctrl+M"));
        assert!(!full.has("Shift+F9") && !full.has("Backspace"));
        app.game.session.karaoke = true;
        let karaoke = keys(&app);
        assert!(
            karaoke.has("Enter") && karaoke.has("F7") && !karaoke.has("F2") && !karaoke.has("F9")
        );
        app.game.session.karaoke = false;
        app.medley.enabled = true;
        let empty = keys(&app);
        assert!(empty.has("Enter") && !empty.has("F9") && !empty.has("Ctrl+M"));
        app.medley.queue = vec![app.song_select.selected(&app.game.library).unwrap()];
        let queued = keys(&app);
        assert!(
            queued.has("Delete")
                && queued.has("Shift+F9")
                && !queued.has("F7")
                && !queued.has("Enter")
        );
        app.medley.enabled = false;
        app.song_select
            .set_filter("Synthetic".into(), &app.game.library);
        let search = keys(&app);
        assert!(search.has("Backspace") && !search.has("Shift+↑"));
        app.start_jukebox();
        let playing = keys(&app);
        assert!(playing.has("F7") && playing.has("Tab") && playing.has("→"));
        assert!(!playing.has("F9") && !playing.has("F8") && !playing.has("Backspace"));
    }

    #[test]
    fn only_a_duet_can_switch_parts_and_only_existing_singers_are_listed() {
        let mut app = app(AppState::Countdown);
        let count = keys(&app);
        assert!(count.has("Esc") && !count.has("Space") && !count.has("Tab"));
        let song = rsing_format::parse_song(
            "#TITLE:Duet\n#ARTIST:Test\n#BPM:120\nP1\n: 0 4 0 la\nP2\n: 0 4 0 li\nE\n",
        );
        app.counting.stage = Some(crate::song_start::Stage::new(&song, app.stage_view()));
        app.game.session.num_players = 2;
        let duet = keys(&app);
        assert!(duet.has("Tab") && duet.has("Space") && duet.has("2") && !duet.has("3"));
        app.game.session.karaoke = true;
        let karaoke = keys(&app);
        assert!(
            karaoke.has("Enter") && karaoke.has("P") && !karaoke.has("Tab") && !karaoke.has("N")
        );
        app.karaoke.queue = rsing_ui::karaoke::Queue::new(&[0, 1], 0, true);
        assert!(keys(&app).has("N"));
    }

    #[test]
    fn the_pause_and_exit_dialog_have_their_own_keys() {
        let mut app = app(AppState::Gameplay);
        let mut session = crate::tests::long_session();
        session.paused = false;
        app.screen = Screen::Gameplay(Box::new(session));
        let active = keys(&app);
        assert!(active.has("W") && active.has("U") && active.has("Shift+PageUp"));
        assert!(!active.has("R") && !active.has("Y"));
        if let Screen::Gameplay(session) = &mut app.screen {
            session.paused = true;
        }
        let pause = keys(&app);
        assert!(pause.has("R") && pause.has("Y") && pause.has("I") && pause.has("Shift+PageDown"));
        assert!(!pause.has("W") && !pause.has("D"));
        app.game.state = AppState::ConfirmExit;
        let confirm = keys(&app);
        assert!(confirm.has("Y") && confirm.has("N") && !confirm.has("R") && !confirm.has("P"));
    }

    #[test]
    fn results_offer_recordings_and_restarts_only_when_available() {
        let mut app = app(AppState::Results);
        let single = keys(&app);
        assert!(single.has("R") && single.has("Tab") && !single.has("F7") && !single.has("V"));
        app.medley.enabled = true;
        assert!(!keys(&app).has("R"));
        app.medley.enabled = false;
        app.open_mic.page.running = true;
        app.stage_extras.voices = Voices::Saved(Vec::new(), Listening::No);
        let evening = keys(&app);
        assert!(evening.has("A") && evening.has("V") && !evening.has("R") && !evening.has("Tab"));
    }
}
