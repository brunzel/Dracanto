//! Results, standings and chance. The board and the bracket have more tests of their own.

use super::*;
use crate::contest::Game;

/// The kinds with standings.
pub(crate) const KINDS: [ContestKind; 3] =
    [ContestKind::Single, ContestKind::League, ContestKind::Teams];

pub(crate) fn people(count: usize) -> Vec<Person> {
    (0..count).map(|i| Person::guest(format!("P{i}"))).collect()
}

/// Everybody in one of the teams, one after the other.
pub(crate) fn dealt(people: usize, teams: usize) -> Vec<Vec<usize>> {
    let team = |team| (team..people).step_by(teams).collect();
    (0..teams).map(team).collect()
}

/// A contest with six people: alone, or in three teams.
pub(crate) fn game(kind: ContestKind, rounds: usize, options: Options, seed: u64) -> Game {
    let teams = kind.limits().teams.map_or(Vec::new(), |_| dealt(6, 3));
    let start = Start {
        kind,
        people: people(6),
        teams,
        at_once: 3,
        rounds,
        options,
        medley_songs: 0,
        seed,
    };
    Game::start(start).unwrap()
}

/// Sing the open round with these scores.
pub(crate) fn sing(game: &mut Game, scores: &[i64]) -> Result<usize, NotRecorded> {
    let core = game.core();
    let (number, mode) = (core.completed, core.current().unwrap().mode);
    game.record(number, Verdict::of_scores(mode, scores))
}

#[test]
fn numbers_that_a_kind_does_not_allow_are_refused() {
    let start = |kind, count, teams, at_once, rounds| {
        Game::start(Start {
            kind,
            people: people(count),
            teams,
            at_once,
            rounds,
            options: Options::default(),
            medley_songs: 0,
            seed: 1,
        })
        .is_some()
    };
    use ContestKind::*;
    assert!(start(Single, 24, vec![], 6, 99));
    assert!(!start(Single, 25, vec![], 2, 9), "too many people");
    assert!(!start(Single, 3, vec![], 4, 9), "too few for the round");
    assert!(!start(Single, 9, vec![], 7, 9), "too many microphones");
    assert!(!start(Single, 9, vec![], 1, 9));
    assert!(!start(Single, 9, vec![], 2, 0) && !start(Single, 9, vec![], 2, 100));
    assert!(start(League, 24, dealt(24, 8), 6, 99));
    assert!(!start(League, 24, dealt(24, 9), 2, 9), "too many teams");
    assert!(!start(League, 4, dealt(3, 2), 2, 9), "somebody has no team");
    assert!(
        !start(League, 3, vec![vec![0, 1], vec![1, 2]], 2, 9),
        "in two teams"
    );
    assert!(
        !start(League, 2, vec![vec![0, 1], vec![]], 2, 9),
        "an empty team"
    );
    assert!(start(TicTacToe, 20, dealt(20, 2), 2, 0));
    assert!(!start(TicTacToe, 6, dealt(6, 3), 2, 0), "a third team");
    assert!(!start(TicTacToe, 4, dealt(4, 2), 3, 0));
    assert!(start(Tournament, 3, vec![], 2, 0) && start(Tournament, 16, vec![], 2, 0));
    assert!(!start(Tournament, 2, vec![], 2, 0) && !start(Tournament, 17, vec![], 2, 0));
    assert!(!start(Tournament, 4, vec![], 3, 0));
}

#[test]
fn a_result_counts_once_and_only_for_its_round() {
    for kind in KINDS {
        let mut game = game(kind, 4, Options::default(), 3);
        let scores = [7_000, 5_000, 3_000];
        assert_eq!(
            sing(&mut game, &scores),
            Err(NotRecorded::Songs),
            "{kind:?}"
        );
        assert!(!game.draw(&[1, 2, 3, 4, 5], 0.0, None));
        assert_eq!(sing(&mut game, &scores[..2]), Err(NotRecorded::Singers));
        let verdict = Verdict::of_scores(Mode::Duel, &scores);
        assert_eq!(game.record(1, verdict.clone()), Err(NotRecorded::Round));
        assert_eq!(game.record(0, verdict.clone()), Ok(0));
        let after = game.core().standings();
        assert_eq!(game.record(0, verdict.clone()), Err(NotRecorded::Round));
        assert_eq!((game.core().standings(), game.core().completed), (after, 1));
        game.core_mut().end_now();
        assert_eq!(game.record(1, verdict), Err(NotRecorded::Over));
    }
}

#[test]
fn a_result_waits_for_a_singer_whom_the_team_has_to_choose() {
    let options = Options {
        choose_singers: true,
        ..Options::default()
    };
    let mut game = game(ContestKind::Teams, 4, options, 3);
    assert!(!game.draw(&[1, 2, 3], 0.0, None));
    assert_eq!(sing(&mut game, &[3, 2, 1]), Err(NotRecorded::Singers));
    assert_eq!(game.call(&[]), None);
    while game.core().chooser().is_some() {
        let core = game.core_mut();
        assert!((0..6).any(|place| core.choose(place)));
    }
    assert!(game.call(&[]).is_some());
    assert_eq!(sing(&mut game, &[3, 2, 1]), Ok(0));
}

#[test]
fn the_standings_are_the_sum_of_the_rounds() {
    let mut rng = crate::rules::seeded(8);
    for (seed, kind) in KINDS.into_iter().cycle().enumerate().take(60) {
        let options = Options {
            points_by_score: seed % 2 == 0,
            ..Options::default()
        };
        let mut game = game(kind, 6, options, seed as u64);
        while !game.finished() {
            assert!(!game.draw(&[0, 1, 2, 3, 4, 5, 6, 7], 0.5, None));
            let scores: Vec<_> = (0..3).map(|_| rng.below(90) as i64 * 10).collect();
            sing(&mut game, &scores).unwrap();
        }
        let core = game.core();
        let rows = core.standings();
        let given = core.rounds.iter().flat_map(|round| &round.outcomes);
        let given: usize = given.map(|outcome| outcome.points).sum();
        assert_eq!(rows.iter().map(|row| row.points).sum::<usize>(), given);
        assert_eq!(rows.iter().map(|row| row.played).sum::<usize>(), 18);
        assert_eq!(rows.iter().map(|row| row.difference).sum::<i64>(), 0);
        let wins: usize = rows.iter().map(|row| row.wins).sum();
        assert_eq!(wins, rows.iter().map(|row| row.losses).sum::<usize>());
        for row in &rows {
            assert_eq!(row.wins + row.draws + row.losses, 2 * row.played);
        }
        // The order goes with the ranks, and whoever has more points stands before the others.
        let (order, ranks) = (core.order(), core.ranks());
        assert_eq!(ranks[order[0]], 1);
        for pair in order.windows(2) {
            assert!(ranks[pair[0]] <= ranks[pair[1]]);
            assert!(rows[pair[0]].points >= rows[pair[1]].points);
        }
        // Six rounds of three: everybody of six people sang three times.
        assert!(kind != ContestKind::Single || rows.iter().all(|row| row.played == 3));
        assert_eq!(core.people.iter().map(|m| m.sung).sum::<usize>(), 18);
    }
}

/// Rule 39: the Challenge looks at the score differences of all duels, and Teams at nothing
/// more than the points.
#[test]
fn equal_points_are_separated_only_in_the_challenge() {
    for (kind, ranks) in [(ContestKind::Single, [2, 1]), (ContestKind::Teams, [1, 1])] {
        let two = |people, teams| Start {
            kind,
            people,
            teams,
            at_once: 2,
            rounds: 2,
            options: Options::default(),
            medley_songs: 0,
            seed: 5,
        };
        let teams = kind.limits().teams.map_or(Vec::new(), |_| dealt(2, 2));
        let mut game = Game::start(two(people(2), teams)).unwrap();
        for scores in [[5_000, 4_000], [4_000, 9_000]] {
            assert!(!game.draw(&[0, 1, 2], 0.0, None));
            let sides = game.core().current().unwrap().sides();
            let scores: Vec<_> = sides.iter().map(|&side| scores[side]).collect();
            sing(&mut game, &scores).unwrap();
        }
        let core = game.core();
        assert_eq!(core.ranks(), ranks, "{kind:?}");
        assert_eq!(core.order(), [1, 0], "who has sung more stands first");
        let rows = core.standings();
        assert_eq!(rows[0].points, rows[1].points);
    }
}

#[test]
fn whoever_is_alone_at_the_bottom_is_last() {
    let mut game = game(ContestKind::Teams, 5, Options::default(), 3);
    let last = |game: &Game| {
        let entrants = game.entrants();
        entrants.iter().map(|e| e.last).collect::<Vec<_>>()
    };
    assert_eq!(last(&game), [false; 3], "everybody has nothing");
    for (scores, expected) in [
        ([9, 5, 5], [false; 3]),
        ([5, 9, 1], [false, false, true]),
        ([1, 5, 9], [false, false, false]),
        ([1, 5, 9], [true, false, false]),
    ] {
        assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
        sing(&mut game, &scores.map(|score| score * 1_000)).unwrap();
        assert_eq!(last(&game), expected, "{:?}", game.core().standings());
    }
}

#[test]
fn a_round_that_begins_again_keeps_its_song_and_gets_other_chance() {
    for kind in KINDS {
        let mut game = game(kind, 4, Options::default(), 3);
        assert!(!game.draw(&[1, 2, 3], 0.0, None));
        let (seed, call) = (game.round_seed(), game.call(&[]));
        let jokers = game.core().jokers(Some(0));
        game.core_mut().begin_again();
        assert_ne!(game.round_seed(), seed);
        assert_eq!(
            (game.call(&[]), game.core().jokers(Some(0))),
            (call, jokers)
        );
    }
}

#[test]
fn chance_of_a_round_never_repeats() {
    let mut game = game(ContestKind::Single, 40, Options::default(), 7);
    let mut seeds = std::collections::HashSet::new();
    while !game.finished() {
        for _ in 0..3 {
            assert!(seeds.insert(game.round_seed()));
            game.core_mut().begin_again();
        }
        assert!(!game.draw(&crate::contest::tests::POOL, 0.0, None));
        sing(&mut game, &[3_000, 2_000, 1_000]).unwrap();
    }
}

#[test]
fn the_end_before_the_last_round_keeps_what_was_planned() {
    for kind in KINDS {
        let mut game = game(kind, 4, Options::default(), 3);
        assert!(!game.draw(&[1, 2, 3], 0.0, None));
        sing(&mut game, &[3_000, 2_000, 1_000]).unwrap();
        game.core_mut().end_now();
        let core = game.core();
        assert!(game.finished() && core.current().is_none());
        assert_eq!((core.completed, core.rounds.len()), (1, 4));
        assert_eq!(core.end, Some(SavedEnd::Early));
        assert_eq!((game.mode(), game.call(&[])), (None, None));
    }
}

/// Every mode that is offered can be sung and recorded with as many singers as it says.
#[test]
fn every_offered_mode_can_be_sung_by_two_to_six() {
    for kind in ContestKind::ALL {
        let limits = kind.limits();
        for at_once in limits.singers.clone() {
            for mode in Mode::ALL {
                let teams = limits.teams.is_some();
                let start = Start {
                    kind,
                    people: people(if teams {
                        2 * at_once
                    } else {
                        at_once.max(*limits.people.start())
                    }),
                    teams: if teams {
                        dealt(2 * at_once, at_once)
                    } else {
                        vec![]
                    },
                    at_once,
                    rounds: 2,
                    options: Options {
                        groups: kind == ContestKind::Tournament && at_once > 2,
                        modes: vec![mode],
                        duel_share: 0,
                        ..Options::default()
                    },
                    medley_songs: 9,
                    seed: 4,
                };
                let with = start.conditions();
                let offered = mode.obstacle(with).is_none();
                let mut game = Game::start(start).unwrap();
                let expected = if offered { mode } else { Mode::Duel };
                if let Game::TicTacToe(board) = &mut game {
                    assert!(board.choose_field(0));
                }
                // A field and a duel that nobody has won are normal ones the next time.
                let rounds = if KINDS.contains(&kind) { 2 } else { 1 };
                while game.core().completed < rounds {
                    assert_eq!(game.mode(), Some(expected), "{kind:?} with {at_once}");
                    for _ in 0..5 {
                        if !game.core().ready() {
                            assert!(!game.draw(&[0, 1, 2, 3, 4, 5, 6, 7, 8], 0.0, None));
                        }
                    }
                    let entrants = game.entrants();
                    assert_eq!(entrants.len(), at_once);
                    assert_eq!(game.call(&[]).unwrap().names.len(), at_once);
                    let scores: Vec<_> = (1..=at_once as i64).map(|i| i * 1_000).collect();
                    sing(&mut game, &scores).unwrap();
                }
            }
        }
    }
}

/// The announced singer starts a rotation over the present members of each
/// team. Neither the starting person nor the others spend a solo turn.
#[test]
fn team_singing_reaches_every_present_member_without_spending_a_solo_turn() {
    use crate::rules::{Mode, Progress, Referee};
    let modes = vec![Mode::TeamSinging];
    for kind in [
        ContestKind::Teams,
        ContestKind::League,
        ContestKind::TicTacToe,
    ] {
        let large = *kind.limits().members.end();
        for choose_singers in [false, true] {
            let options = Options {
                modes: modes.clone(),
                choose_singers,
                ..Default::default()
            };
            let mut game = Game::start(Start {
                kind,
                people: people(large + 1),
                teams: vec![(0..large).collect(), vec![large]],
                at_once: 2,
                rounds: 4,
                options,
                medley_songs: 0,
                seed: 11,
            })
            .unwrap();
            game.pause(1).unwrap();
            if let Game::TicTacToe(board) = &mut game {
                assert!(board.choose_field(0));
            }
            game.draw(&[1, 2], 0.3, None);
            let core = game.core();
            assert!(core.can_start() && core.chooser().is_none());
            assert_eq!(game.mode(), Some(Mode::TeamSinging));
            let mut referee = Referee::new(Mode::TeamSinging, &core.entrants(), 52, 1);
            let mut heard = std::collections::HashSet::new();
            for line in 0..52 {
                for (seat, place) in game.singers().into_iter().enumerate() {
                    let side = core.side_of(place).unwrap();
                    let members = core.present(side);
                    let index = members.iter().position(|&i| i == place).unwrap();
                    let length = (52 / members.len()).clamp(2, 7);
                    let expected = members[(index + line / length) % members.len()];
                    let (turn, next) = referee.turn(seat).unwrap();
                    assert_eq!(
                        core.member_at(seat, turn),
                        Some(expected),
                        "{kind:?} {line}"
                    );
                    let until = length - line % length;
                    assert_eq!(
                        next.is_some(),
                        members.len() > 1 && until <= 2 && line + until < 52
                    );
                    heard.insert(expected);
                }
                referee.update(Progress {
                    lines: &[(0, 1.0), (1, 1.0)],
                    ..Default::default()
                });
            }
            assert_eq!(heard.len(), large);
            assert!(!heard.contains(&1));
            game.record(0, referee.verdict()).unwrap();
            assert!(game.core().people.iter().all(|m| m.sung == 0));
        }
    }
}

#[test]
fn the_first_side_alone_can_spend_the_rounds_jokers() {
    for kind in [ContestKind::Single, ContestKind::League] {
        let options = Options {
            jokers: 3,
            ..Default::default()
        };
        let mut game = game(kind, 6, options, 22);
        let pool: Vec<_> = (0..24).collect();
        for _ in 0..6 {
            let round = game.core().current().unwrap();
            let (picker, other) = (round.seats[0].side, round.seats[1].side);
            assert_eq!(game.core().song_picker(), Some(picker));
            assert_eq!(game.core().jokers(Some(picker)), 3);
            assert_eq!(game.core().jokers(Some(other)), 0);
            game.draw(&pool, 0.1, None);
            assert!(!game.core().may_draw(Some(other)));
            assert_eq!(crate::contest_screen::payers(game.core()), [picker]);
            game.draw(&pool, 0.6, Some(picker));
            assert_eq!(game.core().entrants()[0].jokers, 2);
            assert_eq!(game.core().entrants()[1].jokers, 0);
            sing(&mut game, &[4000; 3]).unwrap();
        }
        assert_eq!(game.core().song_picker(), None);
    }
}
