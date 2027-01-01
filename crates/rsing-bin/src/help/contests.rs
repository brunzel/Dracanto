//! Keyboard actions of the contest page underneath the help.
use super::*;
use rsing_ui::contest::Game;
use rsing_ui::contest_screen::{payers, round_back, table_back, Focus};
use rsing_ui::party_screen::Page;
use rsing_ui::people::View;

pub(super) fn contest(app: &App, rows: &mut Shortcuts) {
    match app.game.state {
        AppState::Party => match app.contest.page {
            Page::Setup => setup(app, rows, false),
            Page::Options => {
                vertical(rows);
                rows.add(&["←", "→"], "Change the value");
                rows.describe(
                    &["Enter"],
                    [
                        "Change the value or open the selection",
                        "Wert ändern oder Auswahl öffnen",
                        "Cambiar el valor o abrir la lista",
                        "Modifier la valeur ou ouvrir la liste",
                    ],
                );
                rows.add(&["Esc", "Backspace"], "Back");
            }
            Page::Modes => {
                movement(rows);
                rows.add(&["Enter", "Space"], "Choose");
                rows.add(&["Esc", "Backspace"], "Back");
            }
            Page::Round => round(app, rows),
            Page::Table => table(app, rows),
        },
        AppState::ChallengeSetup => setup(app, rows, true),
        AppState::ChallengeRound => round(app, rows),
        AppState::ChallengeTable => table(app, rows),
        AppState::SavedGame => rows.navigation(),
        AppState::ContestBreak => match app.intermission.page.view {
            View::Name => {
                rows.navigation();
                rows.describe(
                    &["A–Z"],
                    [
                        "Type a guest name",
                        "Gastnamen eingeben",
                        "Escribir el nombre del invitado",
                        "Saisir le nom de l’invité",
                    ],
                );
                rows.describe(&["Backspace"], Shortcuts::DELETE_LAST);
            }
            View::Silence(_) => {
                movement(rows);
                rows.add(&["Enter"], "Choose");
                rows.add(&["Esc"], "Repeat the round");
            }
            _ => {
                movement(rows);
                rows.add(&["Enter"], "Choose");
                if let Some(game) = &app.contest.game {
                    rows.add(&["Esc"], app.intermission.page.back_label(game));
                }
            }
        },
        AppState::ConfirmChallengeExit | AppState::ConfirmPartyExit => {
            // Tab goes forward even with Shift. R never ends a contest.
            rows.add(&["↑", "↓", "←", "→", "Tab"], "Move the selection");
            rows.add(&["Enter"], "Choose");
            rows.add(&["Y"], "Continue later");
            rows.add(&["N", "Esc"], "Cancel");
        }
        AppState::OpenMic => open_mic(app, rows),
        _ => {}
    }
    if app.statistics.asks() || app.statistics.suspended {
        rows.add(&["F5"], "Retry saving");
    }
}

fn movement(rows: &mut Shortcuts) {
    rows.add(
        &["↑", "↓", "←", "→", "Tab", "Shift+Tab"],
        "Move the selection",
    );
}

fn vertical(rows: &mut Shortcuts) {
    rows.add(&["↑", "↓", "Tab", "Shift+Tab"], "Move the selection");
}

fn setup(app: &App, rows: &mut Shortcuts, single: bool) {
    let (adjusting, player) = if single {
        let players = &app.challenge_setup.players;
        (players.adjusting, players.focus < players.num_players)
    } else {
        let setup = &app.contest.setup;
        (
            setup.players.adjusting,
            matches!(setup.focus(), rsing_ui::party::Control::Player(_)),
        )
    };
    if adjusting {
        rows.add(&["←", "→"], "Change the value");
        rows.add(&["Enter", "Esc"], "Done");
        vertical(rows);
    } else {
        movement(rows);
        rows.describe(
            &["Enter"],
            [
                "Select or edit",
                "Auswählen oder bearbeiten",
                "Seleccionar o editar",
                "Sélectionner ou modifier",
            ],
        );
        rows.add(&["Esc"], "Back");
    }
    rows.add(&["F2"], "Choose a profile");
    rows.add(&["M"], "Microphones");
    if player {
        // Typing on a player opens profile search before O reaches setup_navigation.
        rows.describe(
            &["A–Z"],
            [
                "Search for a profile",
                "Profil suchen",
                "Buscar un perfil",
                "Chercher un profil",
            ],
        );
    } else if single {
        rows.add(&["O"], "Options");
    }
}

fn table(app: &App, rows: &mut Shortcuts) {
    let Some(game) = &app.contest.game else {
        return;
    };
    let board = matches!(
        game,
        Game::TicTacToe(_) | Game::Tournament(_) | Game::Groups(_)
    );
    let switch = matches!(game, Game::Tournament(b) if !b.consolation_slots().is_empty());
    if !game.finished() || switch {
        movement(rows);
    }
    if board {
        if game.finished() && !switch {
            rows.add(&["Enter", "Space", "Esc", "Backspace"], "Close");
        } else {
            rows.add(&["Enter", "Space"], "Choose");
            rows.add(
                &["Esc", "Backspace"],
                table_back(game, app.contest.board_focus.from_round),
            );
        }
    } else if game.finished() {
        rows.add(&["Enter", "Esc"], "Close");
    } else {
        rows.add(&["Enter"], "Choose");
        rows.add(&["Esc"], table_back(game, app.contest.controls.from_round));
    }
}

fn round(app: &App, rows: &mut Shortcuts) {
    let Some(game) = &app.contest.game else {
        return;
    };
    let core = game.core();
    let Some(current) = core.current() else {
        return;
    };
    let controls = &app.contest.controls;
    if controls.payment.is_some() {
        movement(rows);
        rows.describe(
            &["Enter"],
            [
                "Use the selected joker",
                "Ausgewählten Joker einsetzen",
                "Usar el comodín elegido",
                "Utiliser le joker choisi",
            ],
        );
        rows.add(&["Esc"], "Cancel");
        return;
    }
    let targets = controls.targets(game, false, app.contest.microphones);
    let focus = controls.selected(game, &targets);
    if matches!(focus, Focus::Choose(_)) {
        movement(rows);
        rows.add(&["Enter"], "Choose who sings");
        rows.add(&["Esc"], round_back(game));
        return;
    }
    if matches!(focus, Focus::Kind | Focus::Shelf) {
        vertical(rows);
        rows.add(&["←", "→"], "Change the value");
    } else {
        movement(rows);
    }
    let enter = match focus {
        Focus::Joker | Focus::Neighbor(_) => "Another song · 1 joker",
        Focus::Start if !core.waits_for().is_empty() => "People",
        Focus::Start | Focus::Kind | Focus::Shelf if controls.filtering(game) => "Confirm filter",
        Focus::Start if core.ready() => "Sing now",
        Focus::Start => "Draw a song",
        _ => "Choose",
    };
    rows.add(&["Enter"], enter);
    rows.add(&["M"], "Microphones");
    rows.add(&["T"], rsing_ui::contest_screen::table_label(game));

    // Reprice offers exactly as round_key does. A free draw does not spend
    // a joker and a Challenge medley never allows a paid replacement.
    let paid = core.ready();
    let eligible = payers(core);
    if !paid || (!controls.no_alternative && !eligible.is_empty()) {
        let label = if paid {
            "Another song · 1 joker"
        } else {
            "Draw a song"
        };
        rows.add(&["R", "J"], label);
        if !core.is_challenge() {
            let digits = ["1", "2", "3", "4", "5", "6"];
            let keys: Vec<_> = current
                .seats
                .iter()
                .zip(digits)
                .filter_map(|(seat, key)| (!paid || eligible.contains(&seat.side)).then_some(key))
                .collect();
            if !keys.is_empty() {
                if !paid {
                    rows.add(&keys, label);
                } else if matches!(game, Game::Tournament(_) | Game::Groups(_)) {
                    rows.add(&keys, "Use that singer’s joker");
                } else {
                    rows.add(&keys, "Use a joker of this team");
                }
            }
        }
    }
    rows.add(&["Esc"], round_back(game));
}

fn open_mic(app: &App, rows: &mut Shortcuts) {
    let page = &app.open_mic.page;
    let checking = app.open_mic.check.is_some();
    let table = !checking && page.table;
    let guests = !checking && !table;
    let print = app.phone_desk.phones().is_some();
    rows.filtered("Open Mic", |keys| match keys[0] {
        "Enter" | "A" => !page.finished(),
        "Tab" | "Space" | "F2" => guests,
        "Delete" | "Esc" => false,
        "L" => checking,
        "P" => print,
        _ => true,
    });
    if page.finished() {
        rows.add(&["Enter"], "Open end");
    }
    if checking {
        if !page.finished() {
            rows.add(&["Space"], "Toggle auto-start");
        }
        rows.add(&["Esc"], if page.table { "Standings" } else { "Queue" });
    } else if table {
        rows.add(&["↑", "↓"], "Previous or next page");
        rows.add(&["Tab", "Esc"], "Queue");
    } else {
        rows.add(&["↑", "↓"], "Choose the player");
        rows.add(
            &["Delete", "Backspace"],
            "Take the next group off the queue",
        );
        let back = if app.saved_states.keeper.owns_files() {
            "Save and return to Party"
        } else {
            "Party"
        };
        rows.add(&["Esc"], back);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> App {
        let themes =
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-themes"));
        App::from_library(Vec::new(), Default::default(), themes)
    }

    fn shortcuts(app: &App) -> Shortcuts {
        let mut rows = Shortcuts::default();
        contest(app, &mut rows);
        rows
    }

    #[test]
    fn setup_shortcuts_follow_player_focus_and_the_options_page() {
        let mut app = app();
        app.game.state = AppState::ChallengeSetup;
        app.challenge_setup.players.focus = 0;
        let keys = shortcuts(&app);
        assert!(keys.has("F2") && keys.has("A–Z") && !keys.has("O"));
        let mic = |app: &App| {
            app.screen_controls()
                .0
                .into_iter()
                .find(|r| r.effect == tr("Microphones"))
                .unwrap()
        };
        assert!(mic(&app).keys.is_empty());
        assert!(!mic(&app).buttons.is_empty());
        app.challenge_setup.players.focus = app.challenge_setup.players.num_players;
        assert_eq!(mic(&app).keys, ["M"]);
        let keys = shortcuts(&app);
        assert!(keys.has("O") && !keys.has("A–Z"));
        app.game.state = AppState::Party;
        app.contest.page = Page::Options;
        let keys = shortcuts(&app);
        assert!(keys.has("Backspace") && !keys.has("F2") && !keys.has("Space"));
        app.contest.page = Page::Modes;
        assert!(shortcuts(&app).has("Space"));
    }

    #[test]
    fn challenge_joker_shortcuts_only_apply_to_available_songs() {
        let mut app = app();
        app.game.state = AppState::ChallengeRound;
        let mut challenge =
            rsing_ui::challenge::Challenge::new(vec!["Alex".into(), "Kim".into()], 2, 1).unwrap();
        assert!(challenge.draw_song(&[0, 1], 0.0));
        app.contest.game = Some(challenge.into());
        let keys = shortcuts(&app);
        assert!(keys.has("R") && keys.has("J") && !keys.has("1"));
        assert!(keys.has("M") && keys.has("T"));
        app.contest.controls.no_alternative = true;
        assert!(!shortcuts(&app).has("R"));
        app.contest.controls.no_alternative = false;
        app.game.state = AppState::ChallengeTable;
        assert!(!shortcuts(&app).has("R"));
        app.game.state = AppState::ConfirmChallengeExit;
        let keys = shortcuts(&app);
        assert!(keys.has("Y") && keys.has("N") && !keys.has("R"));
    }

    #[test]
    fn tournament_shortcuts_follow_the_current_group_size() {
        let mut app = app();
        app.game.state = AppState::Party;
        for (scene, count) in [
            ("party-groups-setup", 6),
            ("party-groups-round", 5),
            ("party-groups-tie", 2),
            ("party-bracket-round", 2),
        ] {
            app.contest = crate::board_screen::scene(scene);
            app.contest.page = Page::Round;
            let game = app.contest.game.as_mut().unwrap();
            assert!(!game.draw(&[0, 1, 2], 0.0, None));
            let keys = shortcuts(&app);
            for i in 1..=6 {
                assert_eq!(keys.has(&i.to_string()), i <= count, "{scene}, {i}");
            }
            assert_eq!(
                app.contest.help().1,
                Some(if scene.starts_with("party-groups") {
                    "GroupTournament"
                } else {
                    "Tournament"
                })
            );
        }
    }

    #[test]
    fn teams_can_spend_their_own_joker_until_the_payer_prompt() {
        let mut app = app();
        let mut party = rsing_ui::party::Party::new(
            vec!["Alex".into(), "Kim".into()],
            vec![vec![0], vec![1]],
            5,
            1,
            Default::default(),
            0,
        )
        .unwrap();
        assert!(party.draw_song(&[0, 1, 2], 0.0, None));
        app.game.state = AppState::Party;
        app.contest.page = Page::Round;
        app.contest.game = Some(party.into());
        let keys = shortcuts(&app);
        assert!(keys.has("1") && keys.has("2") && !keys.has("3"));
        app.contest.controls.payment = Some(None);
        let keys = shortcuts(&app);
        assert!(keys.has("Enter") && keys.has("Esc"));
        assert!(!keys.has("1") && !keys.has("J") && !keys.has("R"));
        assert!(!keys.has("M") && !keys.has("T"));
    }

    #[test]
    fn challenge_medleys_have_a_free_draw_but_no_joker() {
        let mut app = app();
        let options = rsing_ui::contest::Options {
            modes: vec![rsing_ui::rules::Mode::MedleySurprise],
            ..Default::default()
        };
        let challenge = rsing_ui::challenge::Challenge::with_options(
            vec!["Alex".into(), "Kim".into()],
            2,
            1,
            options,
            6,
        )
        .unwrap();
        app.game.state = AppState::ChallengeRound;
        app.contest.game = Some(challenge.into());
        assert!(shortcuts(&app).has("R"));
        let game = app.contest.game.as_mut().unwrap();
        assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
        assert!(game.core().ready());
        let keys = shortcuts(&app);
        assert!(!keys.has("J") && !keys.has("R"));
    }

    #[test]
    fn open_mic_guest_keys_do_not_apply_to_standings() {
        let mut app = app();
        app.game.state = AppState::OpenMic;
        let keys = shortcuts(&app);
        assert!(keys.has("F2") && keys.has("Space") && keys.has("Backspace"));
        assert!(!keys.has("L"));
        app.open_mic.page.table = true;
        let keys = shortcuts(&app);
        assert!(keys.has("Tab") && keys.has("↑") && keys.has("A"));
        assert!(!keys.has("Delete") && !keys.has("Space") && !keys.has("F2"));
        app.open_mic.page.rounds = Some(5);
        app.open_mic.page.played = 5;
        let keys = shortcuts(&app);
        assert!(keys.has("Enter") && !keys.has("A"));
    }
}
