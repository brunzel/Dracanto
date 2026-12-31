//! Tournament draws, cutoffs, departures and continuing a draw on another day.

use rsing_library::playlists::SongFinder;
use rsing_library::saved_contests::{SavedPlan, SummaryState};
use rsing_library::stats::Person;
use rsing_library::SongIndexEntry;

use super::*;
use crate::contest::core::tests::{people, sing};
use crate::contest::tests::{song as entry, POOL};
use crate::contest::{Game, Options, Refusal};

fn setup(count: usize, at_once: usize, seed: u64) -> Start {
    Start {
        kind: ContestKind::Tournament,
        people: people(count),
        teams: Vec::new(),
        at_once,
        rounds: 0,
        options: Options {
            groups: true,
            jokers: 3,
            ..Options::default()
        },
        medley_songs: 0,
        seed,
    }
}

fn groups(game: &Game) -> &Groups {
    let Game::Groups(groups) = game else {
        panic!("no group draw")
    };
    groups
}

fn current(game: &Game) -> &Group {
    let g = groups(game);
    &g.groups()[g.open_group().unwrap()]
}

fn play(game: &mut Game, scores: &[i64]) {
    if !game.core().ready() {
        assert!(!game.draw(&POOL, 0.0, None));
    }
    let number = game.core().completed;
    assert_eq!(sing(game, scores), Ok(number));
}

fn library() -> Vec<SongIndexEntry> {
    (0..32)
        .map(|i| {
            let mut song = entry();
            song.title = format!("Title {i}");
            song.facts.key = format!("v1:{i}");
            song
        })
        .collect()
}

fn restored(game: &Game, library: &[SongIndexEntry]) -> Game {
    let saved = game.to_saved(library, 1);
    let json = serde_json::to_string(&saved).unwrap();
    let read = serde_json::from_str(&json).unwrap();
    let loaded = Game::from_saved(read, library, &SongFinder::new(library), Vec::new()).unwrap();
    assert_eq!(loaded.to_saved(library, 1), saved);
    assert!(loaded.options().groups);
    loaded
}

#[test]
fn groups_are_a_choice_even_with_two_microphones() {
    for (count, at_once) in [(2, 2), (33, 3), (6, 1), (12, 7)] {
        assert!(Game::start(setup(count, at_once, 1)).is_none());
    }
    let mut invalid = setup(8, 3, 1);
    invalid.options.jokers = 6;
    assert!(Game::start(invalid).is_none());
    let mut same = setup(7, 2, 1);
    let group_game = Game::start(same.clone()).unwrap();
    assert_eq!(group_game.kind(), ContestKind::Tournament);
    assert_eq!(groups(&group_game).groups().len(), 4);
    assert_eq!(group_game.core().rounds.len(), 3);
    let bye = &groups(&group_game).groups()[3];
    assert!(bye.done && bye.sides.len() == 1 && bye.qualified == bye.sides);
    same.options.groups = false;
    assert!(matches!(
        Game::start(same.clone()),
        Some(Game::Tournament(_))
    ));
    same.at_once = 3;
    assert!(Game::start(same).is_none());
}

#[test]
fn all_thirty_two_players_and_later_draws_survive_saving() {
    let songs = library();
    for width in [2, 6] {
        let mut game = Game::start(setup(32, width, 16)).unwrap();
        let sizes = groups(&game)
            .groups()
            .iter()
            .map(|g| g.sides.len())
            .collect::<Vec<_>>();
        let expected = if width == 2 {
            vec![2; 16]
        } else {
            vec![6, 6, 5, 5, 5, 5]
        };
        assert_eq!(sizes, expected);
        while !game.finished() {
            let scores: Vec<_> = game.singers().iter().map(|&s| 8_000 + s as i64).collect();
            play(&mut game, &scores);
            game = restored(&game, &songs);
            assert_eq!(game.core().people.len(), 32);
        }
        assert_eq!(game.leaders(), [31]);
        assert_eq!(game.ranks().len(), 32);
        assert_eq!(game.core().completed, if width == 2 { 31 } else { 9 });
    }
}

#[test]
fn nobody_gets_a_second_bye_while_a_remaining_singer_has_had_none() {
    let mut draws = std::collections::HashSet::new();
    for seed in 0..40 {
        let mut game = Game::start(setup(9, 2, seed)).unwrap();
        let mut byes = [0; 9];
        while !game.finished() {
            let phase = current(&game).phase;
            let draw = groups(&game).groups().iter().filter(|g| g.phase == phase);
            if let Some(bye) = draw.clone().find(|g| g.sides.len() == 1) {
                let players = draw.flat_map(|g| &g.sides);
                let singer = bye.sides[0];
                assert!(players.map(|&s| byes[s]).all(|n| n >= byes[singer]));
                byes[singer] += 1;
                if phase == 1 {
                    draws.insert(singer);
                }
            }
            while !game.finished() && current(&game).phase == phase {
                // Keep those who already had a bye in play whenever possible.
                let sides = game.singers();
                let first = byes[sides[0]] >= byes[sides[1]];
                play(&mut game, if first { &[2, 1] } else { &[1, 2] });
            }
        }
        assert_eq!(byes.iter().sum::<usize>(), 3);
    }
    assert!(draws.len() > 1, "the seed changes who gets a bye");
}

#[test]
fn every_draw_is_balanced_and_converges_on_the_strongest_singer() {
    assert_eq!(Groups::sizes(16, 6), [6, 5, 5]);
    assert_eq!(Groups::sizes(9, 4), [3, 3, 3]);
    assert_eq!(Groups::sizes(7, 6), [4, 3]);
    for count in 3..=32 {
        for width in 2..=6 {
            let mut game = Game::start(setup(count, width, 7)).unwrap();
            let mut remaining: Vec<usize> = (0..count).collect();
            let mut phase = 0;
            let mut progress = 0.0;
            while !game.finished() {
                phase += 1;
                let draw: Vec<_> = groups(&game)
                    .groups()
                    .iter()
                    .filter(|g| g.phase == phase)
                    .cloned()
                    .collect();
                assert_eq!(draw.len(), remaining.len().div_ceil(width));
                let mut all: Vec<_> = draw.iter().flat_map(|g| g.sides.iter().copied()).collect();
                all.sort_unstable();
                remaining.sort_unstable();
                assert_eq!(all, remaining);
                let largest = draw[0].sides.len();
                let final_phase = remaining.len() <= width;
                let mut next = Vec::new();
                for group in draw {
                    let mut sides = group.sides.clone();
                    let n = sides.len();
                    assert!((1..=width).contains(&n) && largest - n <= 1);
                    assert_eq!(group.finale, final_phase);
                    assert_eq!(group.quota, if n > 3 && !final_phase { 2 } else { 1 });
                    if n > 1 {
                        assert_eq!(game.singers(), sides);
                        assert_eq!(current(&game), &group);
                        let scores: Vec<_> = sides.iter().map(|&s| 9_000 - s as i64).collect();
                        play(&mut game, &scores);
                        assert!(game.progress() > progress);
                        progress = game.progress();
                    } else {
                        assert_eq!(width, 2);
                        assert!(group.done);
                    }
                    sides.sort_unstable();
                    next.extend_from_slice(&sides[..group.quota]);
                }
                assert!(next.len() < remaining.len());
                remaining = next;
                assert_eq!(game.finished(), final_phase);
            }
            assert_eq!(game.leaders(), [0]);
            assert_eq!(groups(&game).winner(), Some(0));
            assert_eq!(game.progress(), 1.0);
            let songs: Vec<_> = game
                .core()
                .rounds
                .iter()
                .map(|r| r.song().unwrap())
                .collect();
            assert_eq!(songs, (0..game.core().completed).collect::<Vec<_>>());
        }
    }
}

#[test]
fn a_tie_matters_only_across_the_last_available_place() {
    let mut setup = setup(10, 5, 80);
    setup.options.modes = vec![Mode::Blind];
    let mut game = Game::start(setup).unwrap();
    let first = game.singers();
    play(&mut game, &[8_000, 8_000, 3_000, 3_000, 3_000]);
    assert_eq!(groups(&game).groups()[0].qualified, first[..2]);
    assert_eq!(current(&game).number, 2);
    assert_eq!(game.mode(), Some(Mode::Blind));
    let second = game.singers();
    play(&mut game, &[9_000, 6_000, 6_000, 6_000, 3_000]);
    assert_eq!(current(&game).qualified, second[..1]);
    assert_eq!(current(&game).tiebreak, second[1..4]);
    assert_eq!(game.mode(), Some(Mode::Duel));
    assert_eq!(game.singers(), second[1..4]);
    play(&mut game, &[5_000, 5_000, 1_000]);
    assert_eq!(current(&game).qualified, second[..1]);
    assert_eq!(game.singers(), second[1..3]);
    play(&mut game, &[1_000, 2_000]);
    assert_eq!(groups(&game).groups()[1].qualified, [second[0], second[2]]);
    assert!(current(&game).finale);
    assert_eq!(current(&game).quota, 1);
    let final_draw = game.singers();
    play(&mut game, &[9_000, 3_000, 9_000, 3_000]);
    assert_eq!(game.singers(), [final_draw[0], final_draw[2]]);
    assert!(game.ranks().is_empty());
    play(&mut game, &[9_000, 9_001]);
    let ranks = game.ranks();
    assert_eq!(game.leaders(), [final_draw[2]]);
    assert_eq!(ranks[final_draw[0]], 2);
    assert_eq!(ranks[final_draw[1]], 3);
    assert_eq!(ranks[final_draw[3]], 3);
}

#[test]
fn a_three_way_tie_for_two_places_can_narrow_to_two_for_one() {
    let mut game = Game::start(setup(8, 4, 3)).unwrap();
    let draw = game.singers();
    play(&mut game, &[7_000, 7_000, 7_000, 1_000]);
    assert!(current(&game).qualified.is_empty());
    assert_eq!(game.singers(), draw[..3]);
    play(&mut game, &[7_000, 4_000, 4_000]);
    assert_eq!(current(&game).qualified, draw[..1]);
    assert_eq!(game.singers(), draw[1..3]);
    game.leave(draw[1]).unwrap();
    assert_eq!(groups(&game).groups()[0].qualified, [draw[0], draw[2]]);
    assert_eq!(current(&game).number, 2);
    assert_eq!(game.come_back(draw[1]), Err(Refusal::Drawn));
    assert_eq!(
        game.join(Person::guest("New".into()), None),
        Err(Refusal::Drawn)
    );
}

#[test]
fn a_paused_group_keeps_its_song_while_another_sings_then_a_tie_survives_reload() {
    let songs = library();
    let mut game = Game::start(setup(8, 4, 99)).unwrap();
    let first = game.singers();
    let draw = |game: &mut Game, payer| {
        let pool = game.pool(&songs);
        assert!(!game.draw(&pool, 0.0, payer));
        game.core().current().unwrap().song().unwrap()
    };
    assert_eq!(draw(&mut game, None), 0);
    assert_eq!(draw(&mut game, Some(first[0])), 1);
    assert_eq!(game.core().jokers(Some(first[0])), 2);
    assert!(!game.pool(&songs).contains(&0));
    game.pause(first[1]).unwrap();
    assert_eq!(current(&game).number, 2);
    assert!(!game.pool(&songs).contains(&1));
    // The first group's rejected song is available to the next group.
    assert_eq!(draw(&mut game, None), 0);
    play(&mut game, &[8_000, 6_000, 2_000, 1_000]);
    let mut game = restored(&game, &songs);
    assert_eq!(game.core().waits_for(), [first[1]]);
    assert_eq!(game.core().current().unwrap().song(), Some(1));
    assert!(game.call(&songs).is_none());
    assert_eq!(sing(&mut game, &[8_000; 4]), Err(NotRecorded::Singers));
    game.come_back(first[1]).unwrap();
    play(&mut game, &[9_000, 7_000, 7_000, 4_000]);
    assert_eq!(game.singers(), first[1..3]);
    assert_eq!(draw(&mut game, None), 2);
    assert_eq!(
        game.to_saved(&songs, 2).summary().state,
        SummaryState::Groups {
            phase: 1,
            number: 1,
            finale: false,
            tiebreak: true,
        }
    );
    let mut loaded = restored(&game, &songs);
    for next in [&mut game, &mut loaded] {
        play(next, &[6_000, 6_001]);
        assert!(current(next).finale);
        assert_eq!(draw(next, None), 3);
        play(next, &[7_000, 7_000, 5_000, 4_000]);
        assert_eq!(draw(next, None), 4);
        play(next, &[7_000, 7_001]);
    }
    assert_eq!(game.to_saved(&songs, 9), loaded.to_saved(&songs, 9));
    assert_eq!(restored(&loaded, &songs).leaders(), game.leaders());
}

#[test]
fn a_withdrawal_can_reduce_the_quota_or_decide_a_group_without_a_song() {
    let songs = library();
    let mut game = Game::start(setup(8, 4, 8)).unwrap();
    let first = game.singers();
    game.leave(first[0]).unwrap();
    assert_eq!(current(&game).quota, 1);
    assert_eq!(game.singers(), first[1..]);
    game.leave(first[1]).unwrap();
    game.leave(first[2]).unwrap();
    assert_eq!(current(&game).number, 2);
    assert_eq!(groups(&game).groups()[0].qualified, first[3..]);
    assert_eq!(game.core().completed, 0);
    game.leave(first[3]).unwrap();
    let mut game = restored(&game, &songs);
    let second = game.singers();
    game.leave(second[0]).unwrap();
    play(&mut game, &[9_000, 6_000, 3_000]);
    assert!(game.finished());
    assert_eq!(game.core().completed, 1);
    assert_eq!(restored(&game, &songs).leaders(), [second[1]]);
}

#[test]
fn a_single_draw_can_be_the_final_and_early_exit_declares_no_winner() {
    let songs = library();
    let mut game = Game::start(setup(6, 6, 1)).unwrap();
    assert!(current(&game).finale);
    let original = game.singers();
    play(&mut game, &[6_000, 5_999, 5_999, 1_000, 2_000, 2_000]);
    assert!(game.finished());
    assert_eq!(game.leaders(), original[..1]);
    let mut game = Game::start(setup(5, 6, 1)).unwrap();
    play(&mut game, &[5_000; 5]);
    assert_eq!(current(&game).tiebreak, game.singers());
    game.core_mut().end_now();
    let loaded = restored(&game, &songs);
    assert_eq!(loaded.core().end, Some(SavedEnd::Early));
    assert!(loaded.finished() && loaded.leaders().is_empty());
}

#[test]
fn a_special_mode_and_the_score_override_use_the_same_points_as_the_round() {
    for points_by_score in [false, true] {
        let mut start = setup(3, 3, 1);
        start.options.points_by_score = points_by_score;
        start.options.modes = vec![Mode::Reach7000];
        let mut game = Game::start(start).unwrap();
        let draw = game.singers();
        play(&mut game, &[8_000, 7_000, 6_000]);
        let points: Vec<_> = game.core().rounds[0]
            .outcomes
            .iter()
            .map(|r| r.points)
            .collect();
        if points_by_score {
            assert_eq!(points, [2, 1, 0]);
            assert_eq!(game.leaders(), draw[..1]);
        } else {
            assert_eq!(points, [2, 2, 0]);
            assert_eq!(current(&game).tiebreak, draw[..2]);
        }
    }
}

#[test]
fn repeats_use_plain_duels_and_a_different_song_even_when_nobody_won() {
    let mut start = setup(3, 3, 1);
    start.options.modes = vec![Mode::Reach7000];
    let mut game = Game::start(start).unwrap();
    assert_eq!(game.mode(), Some(Mode::Reach7000));
    play(&mut game, &[6_000, 5_000, 4_000]);
    assert_eq!(game.mode(), Some(Mode::Duel));
    assert_eq!(game.singers().len(), 3);
    assert!(game.draw(&[0], 0.0, None));
    assert_eq!(
        sing(&mut game, &[6_000, 5_000, 4_000]),
        Err(NotRecorded::Songs)
    );
    play(&mut game, &[6_000, 5_000, 4_000]);
    assert!(game.finished());
}

#[test]
fn malformed_draws_do_not_resume() {
    let songs = library();
    let mut game = Game::start(setup(12, 4, 3)).unwrap();
    play(&mut game, &[8_000, 5_000, 5_000, 2_000]);
    let finder = SongFinder::new(&songs);
    for change in 0..9 {
        let mut saved = game.to_saved(&songs, 1);
        let SavedPlan::Groups(plan) = &mut saved.plan else {
            unreachable!()
        };
        let group = &mut plan.groups[0];
        match change {
            0 => plan.at_once = 1,
            1 => group.sides[1] = group.sides[0],
            2 => group.number = 5,
            3 => group.tiebreak[0] = group.qualified[0],
            4 => group.quota = 0,
            5 => saved.rounds[1].seats.clear(),
            6 => saved.rounds[1].decides = None,
            7 => {
                group.tiebreak.clear();
                saved.rounds[1].seats = saved.rounds[0].seats.clone();
            }
            _ => group.done = true,
        }
        assert!(Game::from_saved(saved, &songs, &finder, Vec::new()).is_none());
    }
}
