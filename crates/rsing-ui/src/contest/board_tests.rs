//! Fields, rows and who wins the board. People who come and go, and files, are tested by whole
//! evenings.

use rsing_library::stats::Person;
use rsing_library::ContestKind;

use super::*;
use crate::contest::core::tests::{dealt, people};
use crate::contest::{Game, Options};

use crate::contest::tests::POOL;

/// Two teams of two.
fn board(options: Options, seed: u64) -> Board {
    let start = Start {
        kind: ContestKind::TicTacToe,
        people: people(4),
        teams: dealt(4, 2),
        at_once: 2,
        rounds: 0,
        options,
        medley_songs: 9,
        seed,
    };
    Board::start(start).unwrap()
}

fn of_size(size: usize, seed: u64) -> Board {
    let rules = BoardRules {
        size,
        hidden_modes: false,
    };
    let options = Options {
        board: rules,
        ..Options::default()
    };
    board(options, seed)
}

/// Sing the open round with these points for the two sides.
fn sing(board: &mut Board, scores: [i64; 2]) {
    assert!(board.core.draw(&POOL, 0.4, None));
    let (number, mode) = (board.completed, board.current().unwrap().mode);
    let verdict = Verdict::of_scores(mode, &scores);
    assert_eq!(board.record(number, verdict), Ok(number));
}

/// One side gets a field.
fn take(board: &mut Board, at: usize, side: usize) {
    assert!(board.choose_field(at), "field {at}");
    sing(board, [[5_001, 5_000], [5_000, 5_001]][side]);
}

fn free(board: &Board) -> Vec<usize> {
    let fields = board.fields().iter().enumerate();
    let free = fields.filter(|(_, field)| field.owner.is_none());
    free.map(|(at, _)| at).collect()
}

#[test]
fn every_row_of_a_board_is_known() {
    for (size, count, length) in [(3, 8, 3), (4, 10, 4), (5, 28, 4)] {
        let rules = BoardRules {
            size,
            hidden_modes: false,
        };
        let rows = rules.rows();
        assert_eq!(rows.len(), count, "size {size}");
        for row in &rows {
            assert_eq!(row.len(), length);
            let steps: Vec<_> = row.windows(2).map(|pair| pair[1] - pair[0]).collect();
            assert!(steps.iter().all(|step| *step == steps[0]), "{row:?}");
            assert!([1, size - 1, size, size + 1].contains(&steps[0]), "{row:?}");
            // No row goes on at the other edge of the board.
            let across = |at: &usize| at % size;
            let width =
                row.iter().map(across).max().unwrap() - row.iter().map(across).min().unwrap();
            assert_eq!(
                width,
                if steps[0] == size { 0 } else { length - 1 },
                "{row:?}"
            );
        }
    }
}

#[test]
fn a_row_wins_at_once() {
    let mut board = of_size(3, 1);
    for (at, side) in [(4, 0), (0, 1), (2, 0), (8, 1)] {
        take(&mut board, at, side);
        assert!(!board.finished() && board.line().is_empty());
        assert_eq!((board.winner(), board.ranks()), (None, vec![]));
    }
    assert_eq!((board.taken(0), board.taken(1)), (2, 2));
    assert!(!board.choose_field(4), "it has an owner");
    assert!(!board.choose_field(9), "there is none");
    take(&mut board, 6, 0);
    assert!(board.finished());
    assert_eq!(board.line(), [2, 4, 6]);
    assert_eq!((board.winner(), board.ranks()), (Some(0), vec![1, 2]));
    assert_eq!(board.rounds.len(), 5, "nothing is left to sing");
    assert!(!board.choose_field(1));

    // One field can complete two rows, and a row can be longer than it has to be.
    let mut board = of_size(5, 1);
    for at in [0, 1, 3, 4, 7, 12, 17] {
        board.fields[at].owner = Some(1);
    }
    take(&mut board, 2, 1);
    assert_eq!(board.line(), [0, 1, 2, 3, 4, 7, 12, 17]);
    assert_eq!(board.winner(), Some(1));
}

#[test]
fn the_teams_take_turns_whoever_gets_the_field() {
    let begins: std::collections::HashSet<_> =
        (0..20).map(|seed| of_size(3, seed).turn()).collect();
    assert_eq!(begins.len(), 2, "chance decides who begins");
    let mut board = of_size(4, 3);
    let first = board.turn();
    for (number, at) in [0, 1, 4, 5].into_iter().enumerate() {
        assert_eq!(board.turn(), (first + number) % 2);
        assert!(board.chooses() && board.open_field().is_none());
        take(&mut board, at, 0);
        assert_eq!(board.fields()[at].owner, Some(0));
    }
}

#[test]
fn a_field_that_nobody_gets_is_a_normal_duel_from_then_on() {
    let options = Options {
        modes: vec![Mode::AtLeast7500],
        board: BoardRules {
            size: 3,
            hidden_modes: true,
        },
        ..Options::default()
    };
    let mut board = board(options, 1);
    let turn = board.turn();
    assert_eq!(board.shown_mode(4), None);
    assert!(board.choose_field(4));
    assert_eq!(board.shown_mode(4), Some(Mode::AtLeast7500));
    assert_eq!(board.current().unwrap().mode, Mode::AtLeast7500);
    sing(&mut board, [6_000, 5_000]);
    assert_eq!(
        (board.fields()[4].owner, board.fields()[4].plain),
        (None, true)
    );
    assert_eq!(
        board.shown_mode(4),
        Some(Mode::Duel),
        "nothing to hide any more"
    );
    assert_eq!(board.shown_mode(5), None);
    assert_ne!(board.turn(), turn);
    // Two with the same points do not get it either, but a single point more is enough.
    assert!(board.choose_field(4));
    sing(&mut board, [6_000, 6_000]);
    assert!(board.fields()[4].owner.is_none() && board.turn() == turn);
    take(&mut board, 4, 1);
    assert_eq!(board.fields()[4].owner, Some(1));
    assert_eq!(board.shown_mode(4), Some(Mode::Duel));
}

#[test]
fn an_interrupted_song_keeps_the_field_the_turn_and_the_singers() {
    let mut board = of_size(3, 1);
    assert!(!board.may_draw(None), "nobody knows yet what is sung");
    assert!(!board.core.draw(&POOL, 0.4, None));
    assert!(board.choose_field(2));
    assert!(!board.choose_field(3), "the field is chosen");
    assert!(board.core.draw(&POOL, 0.4, None));
    let before = |board: &Board| {
        let round = board.current().unwrap();
        (
            board.turn(),
            board.open_field(),
            round.singers(),
            round.song(),
        )
    };
    let known = before(&board);
    board.core.begin_again();
    assert_eq!(before(&board), known);
    // The option for songs that are left holds only where there are standings.
    board.core.options.aborted_counts = true;
    assert!(!board.counts_when_left());
}

#[test]
fn a_full_board_without_a_row_goes_to_whoever_has_more_fields() {
    let mut board = of_size(3, 1);
    // 0 1 0 / 0 1 1 / 1 0 0
    for (at, side) in [0, 1, 0, 0, 1, 1, 1, 0].into_iter().enumerate() {
        board.fields[at].owner = Some(side);
    }
    take(&mut board, 8, 0);
    assert!(board.line().is_empty());
    assert_eq!((board.winner(), board.ranks()), (Some(0), vec![1, 2]));
}

#[test]
fn a_board_shared_in_half_is_decided_by_a_duel() {
    let options = Options {
        modes: vec![Mode::Secret5000],
        board: BoardRules {
            size: 4,
            hidden_modes: false,
        },
        ..Options::default()
    };
    let mut board = board(options, 1);
    // Two fields of one side and two of the other in every row and column.
    for at in 0..15 {
        board.fields[at].owner = Some((at / 2 + at / 4) % 2);
    }
    assert!(board.choose_field(15));
    sing(&mut board, [6_000, 4_000]);
    assert_eq!((board.taken(0), board.taken(1)), (8, 8));
    assert_eq!((board.finished(), board.winner()), (false, None));
    for _ in 0..3 {
        assert!(!board.chooses() && board.open_field().is_none());
        let round = board.current().unwrap();
        assert_eq!((round.stake, round.mode), (Stake::Board, Mode::Duel));
        sing(&mut board, [6_000, 6_000]);
    }
    sing(&mut board, [5_999, 6_000]);
    assert_eq!((board.winner(), board.taken(1)), (Some(1), 8));
}

#[test]
fn a_board_ends_whoever_wins_the_rounds() {
    let mut rng = crate::rules::seeded(4);
    let mut ends = [0; 3];
    for seed in 0..300 {
        let mut board = of_size(3 + seed as usize % 3, seed);
        let mut rounds = 0;
        while !board.finished() {
            if board.chooses() {
                let free = free(&board);
                assert!(board.choose_field(free[rng.below(free.len())]));
            }
            // Every fourth round has no winner.
            let scores = [[1, 0], [0, 1], [1, 0], [1, 1]][rng.below(4)];
            sing(&mut board, scores.map(|score| 4_000 + score));
            rounds += 1;
            assert!(rounds < 200, "it never ends");
        }
        let winner = board.winner().unwrap();
        let line = board.line();
        let fields = [winner, 1 - winner].map(|side| board.taken(side));
        assert!(line
            .iter()
            .all(|&at| board.fields()[at].owner == Some(winner)));
        if line.is_empty() {
            assert!(free(&board).is_empty() && fields[0] >= fields[1]);
        }
        ends[if line.is_empty() {
            1 + usize::from(fields[0] == fields[1])
        } else {
            0
        }] += 1;
        // Everybody of a team sings before somebody sings twice more.
        for team in &board.sides {
            let sung = team.members.iter().map(|&place| board.people[place].sung);
            assert!(sung.clone().max().unwrap() - sung.min().unwrap() <= 1);
        }
    }
    assert!(
        ends.iter().all(|count| *count > 0),
        "every end has come: {ends:?}"
    );
}

#[test]
fn the_team_that_stays_wins() {
    let mut game = Game::from(of_size(3, 1));
    for place in [1, 3] {
        assert!(!game.finished());
        game.leave(place).unwrap();
    }
    assert_eq!((game.finished(), game.ranks()), (true, vec![1, 2]));
    // Whoever ends a board early has not won it.
    let mut game = Game::from(of_size(3, 1));
    game.core_mut().end_now();
    assert_eq!((game.finished(), game.ranks()), (true, vec![]));
}

#[test]
fn a_field_for_teams_goes_when_the_last_team_of_two_is_gone() {
    let options = Options {
        modes: vec![Mode::TeamSinging, Mode::Blind],
        ..Options::default()
    };
    let mut game = Game::from(board(options, 2));
    let modes = |game: &Game| {
        let Game::TicTacToe(board) = game else {
            panic!("a board");
        };
        let modes = board.fields().iter().map(|field| field.mode);
        modes.collect::<Vec<_>>()
    };
    let before = modes(&game);
    game.leave(0).unwrap();
    assert_eq!(modes(&game), before, "the other team has two");
    let Game::TicTacToe(board) = &mut game else {
        panic!("a board");
    };
    let open = before
        .iter()
        .position(|mode| *mode == Mode::TeamSinging)
        .unwrap();
    assert!(board.choose_field(open));
    game.leave(1).unwrap();
    let after = modes(&game);
    for (at, mode) in after.into_iter().enumerate() {
        assert_eq!(mode == Mode::TeamSinging, at == open, "field {at}");
    }
}

#[test]
fn nobody_chooses_who_begins_if_the_whole_team_sings() {
    for (mode, chooses) in [(Mode::TeamSinging, false), (Mode::Blind, true)] {
        let options = Options {
            modes: vec![mode],
            choose_singers: true,
            ..Options::default()
        };
        let mut board = board(options, 2);
        assert!(board.choose_field(0));
        assert!(board.core.draw(&POOL, 0.4, None));
        assert_eq!(board.chooser().is_some(), chooses, "{mode:?}");
        assert_eq!(board.can_start(), !chooses);
    }
}

/// Rule 44: nobody sings a third time before everybody of the team has sung twice.
#[test]
fn whoever_has_sung_more_than_others_of_the_team_waits() {
    let options = Options {
        choose_singers: true,
        ..Options::default()
    };
    let mut board = board(options, 2);
    assert!(board.choose_field(0) && board.core.draw(&POOL, 0.4, None));
    while let Some(seat) = board.chooser() {
        let candidates = board.candidates(seat);
        assert!(candidates.iter().all(|c| c.may_sing() && c.goal.is_none()));
        assert!(board.core.choose(candidates[0].place));
    }
    let verdict = Verdict::of_scores(Mode::Duel, &[2, 1]);
    board.record(0, verdict).unwrap();
    for side in 0..2 {
        let locked: Vec<_> = board.candidates(side).iter().map(|c| c.locked).collect();
        assert_eq!(locked, [true, false]);
    }
    assert!(board.choose_field(1) && board.core.draw(&POOL, 0.4, None));
    assert!(board.can_start(), "only one of each team is left");
}

#[test]
fn every_team_has_its_own_jokers() {
    let mut board = of_size(3, 1);
    assert!(board.sides.iter().all(|side| side.jokers == 5));
    assert!(board.choose_field(0) && board.core.draw(&POOL, 0.4, None));
    assert!(!board.may_draw(None), "somebody has to pay");
    assert!(board.core.draw(&POOL, 0.4, Some(1)));
    assert_eq!(
        board.sides.iter().map(|s| s.jokers).collect::<Vec<_>>(),
        [5, 4]
    );
}

#[test]
fn numbers_that_no_board_has_are_refused() {
    let start = |size, jokers| {
        Board::start(Start {
            kind: ContestKind::TicTacToe,
            people: (0..2).map(|i| Person::guest(i.to_string())).collect(),
            teams: dealt(2, 2),
            at_once: 2,
            rounds: 0,
            options: Options {
                jokers,
                board: BoardRules {
                    size,
                    hidden_modes: false,
                },
                ..Options::default()
            },
            medley_songs: 0,
            seed: 1,
        })
        .is_some()
    };
    assert!(start(3, 0) && start(4, 5) && start(5, 9));
    assert!(!start(2, 5) && !start(6, 5) && !start(3, 10));
}

#[test]
fn a_small_board_is_not_enough_for_a_big_team() {
    let enough = |size, members| {
        BoardRules {
            size,
            hidden_modes: false,
        }
        .enough_for(members)
    };
    assert!(enough(3, 4) && !enough(3, 5));
    assert!(enough(4, 8) && !enough(4, 9));
    assert!(enough(5, 10));
}

/// The next singer is first drawn assuming that whoever sings this field will
/// get credit for one song. A field for the whole team changes that calculation.
#[test]
fn the_next_singer_is_still_eligible_after_a_team_field() {
    for seed in 0..32 {
        let options = Options {
            modes: vec![Mode::Blind, Mode::TeamSinging],
            ..Default::default()
        };
        let mut board = board(options, seed);
        let field = |mode| board.fields().iter().position(|f| f.mode == mode).unwrap();
        let (single, team) = (field(Mode::Blind), field(Mode::TeamSinging));
        let first = board.current().unwrap().singers();
        take(&mut board, single, 0);
        assert!(board.choose_field(team));
        let next = board.rounds[board.completed + 1].singers();
        assert!(next.iter().all(|i| !first.contains(i)), "seed {seed}");
        sing(&mut board, [7_200, 8_100]);
        assert_eq!(board.current().unwrap().singers(), next);
        for side in 0..2 {
            for member in board.candidates(side) {
                assert_eq!(member.sung, usize::from(first.contains(&member.place)));
                assert_eq!(member.may_sing(), next.contains(&member.place));
            }
        }
    }
}

#[test]
fn the_selected_field_can_give_either_team_a_winning_line() {
    for size in BoardRules::SIZES {
        let mut board = of_size(size, 3);
        let need = board.options.board.in_a_row();
        assert_eq!(board.wins_on(0), [false; 2]);
        for at in 1..need {
            take(&mut board, at, 0);
        }
        assert_eq!(board.wins_on(0), [true, false]);
        for at in 1..need {
            take(&mut board, at * size, 1);
        }
        assert_eq!(board.wins_on(0), [true, true]);
        assert_eq!(board.wins_on(1), [false; 2]);
        take(&mut board, 0, 1);
        assert_eq!(board.winner(), Some(1));
        assert_eq!(board.wins_on(size + 1), [false; 2]);
    }
}
