//! Input on the board and bracket. Only a free field can start a new round.
//! Returning from the round page must never change its field, song or jokers.

use super::{party::FINALE_MS, App, AppState, KeyCode};
use rsing_ui::board_screen::Target;
use rsing_ui::contest::Game;
use rsing_ui::navigation::Direction;
use rsing_ui::party_screen::Page;

impl App {
    pub(super) fn board_key(&mut self, key: KeyCode) {
        let Some(game) = self.contest.game.as_ref() else {
            return;
        };
        let focus = &mut self.contest.board_focus;
        match key {
            KeyCode::ArrowLeft => focus.step(game, Direction::Left),
            KeyCode::ArrowRight => focus.step(game, Direction::Right),
            KeyCode::ArrowUp => focus.step(game, Direction::Up),
            KeyCode::ArrowDown => focus.step(game, Direction::Down),
            KeyCode::Tab => focus.turn(game, if self.modifiers.shift_key() { -1 } else { 1 }),
            KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Space => {
                let target = focus.target(game);
                self.board_click(target);
            }
            KeyCode::Escape | KeyCode::Backspace => {
                if game.finished() || focus.from_round {
                    self.board_click(Target::Continue);
                } else {
                    self.pause_or_close_contest();
                }
            }
            _ => {}
        }
    }

    pub(super) fn board_click(&mut self, target: Target) {
        if self.game.state != AppState::Party || self.contest.page != Page::Table {
            return;
        }
        let Some(game @ (Game::TicTacToe(_) | Game::Tournament(_) | Game::Groups(_))) =
            self.contest.game.as_mut()
        else {
            return;
        };
        if !self.contest.board_focus.select(game, target) {
            return;
        }
        match target {
            Target::People => return self.open_people(None),
            Target::Leave => return self.begin_leave_contest(),
            Target::OtherBracket => return self.contest.board_focus.switch(),
            Target::Continue if game.finished() => {
                if game.core().presentation_ms >= FINALE_MS {
                    self.leave_contest();
                }
                return;
            }
            Target::Continue if self.contest.board_focus.from_round => {
                return self.show_contest(Page::Round);
            }
            Target::Continue => {}
            Target::Field(at) => {
                let Game::TicTacToe(board) = game else { return };
                if !board.choose_field(at) {
                    return;
                }
            }
        }
        // A medley can have a song already without being ready. Looking at the
        // bracket and coming back must not add another song to it.
        let draw = game
            .core()
            .current()
            .is_some_and(|round| round.song().is_none());
        self.show_contest(Page::Round);
        if draw {
            self.draw_contest_song(None);
        }
        self.keep_contest();
    }
}

#[cfg(test)]
pub(super) fn scene(name: &str) -> super::party::Contest {
    use rsing_library::{stats::Person, ContestKind, Settings};
    use rsing_ui::contest::{BoardRules, BracketRules, Options, Start};
    use rsing_ui::party::Setup;
    use rsing_ui::rules::{Mode, Verdict};
    let names = [
        "Alex",
        "Sam",
        "Kim",
        "Robin",
        "Charlie",
        "Jules",
        "Taylor",
        "Morgan",
        "Mika",
        "Noah",
        "Greta",
        "Mia",
        "Luca",
        "Kai",
        "Pam",
        "Eli",
        "Olivia",
        "Nika",
        "Charlie Lee",
        "Max",
        "Noor",
        "Millie",
        "Jay",
        "Finn",
        "Juno",
        "Emil",
        "Yuki",
        "Val",
        "Ali",
        "Mary",
        "Nora",
        "Felix",
    ];
    let groups = name.starts_with("party-groups");
    let mics = if name.starts_with("party-groups-large") {
        2
    } else {
        6
    };
    let board = name.starts_with("party-ttt");
    let kind = if board {
        ContestKind::TicTacToe
    } else {
        ContestKind::Tournament
    };
    let count = match name {
        _ if name.starts_with("party-groups-large") || name.starts_with("party-groups-wide") => 32,
        "party-ttt-options" => 6,
        "party-bracket-options" => 5,
        "party-bracket" => 13,
        _ if board => 4,
        _ => 16,
    };
    let mut settings = Settings::default();
    settings.contest_setups.names = names[..count].iter().map(|name| name.to_string()).collect();
    if groups {
        settings.contest_setups.edit(kind, |prefs| {
            prefs.groups = true;
            prefs.singers = Some(mics);
        });
    }
    let mut contest = super::party::Contest::new(&settings);
    contest.setup = Setup::from_settings(kind, &settings);
    let options = Options {
        groups,
        board: BoardRules {
            size: if name == "party-ttt-won" { 3 } else { 5 },
            hidden_modes: name == "party-ttt-hidden",
        },
        bracket: BracketRules {
            third_place: true,
            best_of_three: true,
            consolation: true,
        },
        modes: if board {
            vec![
                Mode::Blind,
                Mode::Handicap5000,
                Mode::FirstTo5000,
                Mode::Lead500,
                Mode::TeamSinging,
                Mode::Unscored,
                Mode::MusicOff,
                Mode::ScoreSwap,
                Mode::BlindInLead,
            ]
        } else {
            vec![]
        },
        jokers: kind.jokers().unwrap().1,
        ..Options::default()
    };
    let mut game = Game::start(Start {
        kind,
        people: settings
            .contest_setups
            .names
            .into_iter()
            .map(Person::guest)
            .collect(),
        teams: contest.setup.teams(),
        at_once: if groups { mics } else { 2 },
        rounds: 0,
        options,
        medley_songs: 0,
        seed: 33,
    })
    .unwrap();
    let turns = match name {
        "party-groups-large" => 9,
        "party-groups-wide" => 3,
        "party-groups" | "party-groups-round" | "party-groups-tie" => 1,
        "party-groups-final" => 3,
        "party-groups-won" => 4,
        "party-ttt-won" => 5,
        "party-ttt" | "party-ttt-hidden" | "party-ttt-round" => 7,
        "party-bracket" | "party-bracket-round" => 6,
        "party-bracket-second" => 14,
        "party-bracket-final" => 28,
        _ => 0,
    };
    for number in 0..turns {
        if game.finished() {
            break;
        }
        if let Game::TicTacToe(board) = &mut game {
            let at = if name == "party-ttt-won" {
                [0, 3, 4, 1, 8][number]
            } else {
                [5, 8, 10, 21, 15, 13, 19][number]
            };
            assert!(board.choose_field(at));
        }
        let mode = game.mode().unwrap();
        let scores = if groups {
            let mut scores = (0..game.singers().len())
                .map(|i| 9400 - i as i64 * 850)
                .collect::<Vec<_>>();
            if name == "party-groups-tie" {
                scores[2] = scores[1];
            }
            scores
        } else if number % 2 == 0 {
            vec![8_350, 6_112]
        } else {
            vec![5_120, 7_550]
        };
        assert!(!game.draw(&[number + 3], 0.0, None));
        game.record(number, Verdict::of_scores(mode, &scores))
            .unwrap();
    }
    if let Game::TicTacToe(board) = &mut game {
        board.set_team_names(&["Northern Lights".into(), "Canti & the Embers".into()]);
        if name == "party-ttt-round" {
            assert!(board.choose_field(0));
        }
    }
    contest.begin(game);
    contest.page = if name.ends_with("-setup") {
        Page::Setup
    } else if name.ends_with("-round") {
        Page::Round
    } else if name.ends_with("options") {
        Page::Options
    } else {
        Page::Table
    };
    contest
}
