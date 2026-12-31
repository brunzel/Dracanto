//! Every way of choosing a song shares the same history for all sides.

use rsing_library::playlists::SongFinder;

use super::core::tests::{dealt, people, sing};
use super::*;

fn library(n: usize) -> Vec<SongIndexEntry> {
    let entry = |i| {
        let mut song = super::tests::song();
        song.title = format!("Title {i}");
        song.facts.key = format!("v1:{i}");
        song.medley = Some(rsing_format::medley::Medley {
            start_beat: 0.0,
            end_beat: 48.0,
            automatic: false,
        });
        song
    };
    (0..n).map(entry).collect()
}

fn game(kind: ContestKind, modes: Vec<Mode>) -> Game {
    let teams = kind.limits().teams.map_or(Vec::new(), |_| dealt(4, 2));
    let mut game = Game::start(Start {
        kind,
        people: people(4),
        teams,
        at_once: 2,
        rounds: 9,
        options: Options {
            modes,
            ..Default::default()
        },
        medley_songs: 6,
        seed: 1,
    })
    .unwrap();
    if let Game::TicTacToe(board) = &mut game {
        assert!(board.choose_field(0));
    }
    game
}

fn resume(game: &Game, songs: &[SongIndexEntry]) -> Game {
    let saved = game.to_saved(songs, 1);
    Game::from_saved(saved, songs, &SongFinder::new(songs), vec![]).unwrap()
}

#[test]
fn no_side_can_restore_a_skipped_song_by_going_back_or_drawing_again() {
    let library = library(5);
    for kind in ContestKind::ALL {
        let mut game = game(kind, vec![]);
        let pool = game.pool(&library);
        let sides = game.core().current().unwrap().sides();
        let first = Some(sides[0]);
        let second = game.core().song_picker().or(Some(sides[1]));
        assert!(!game.core().can_redraw(&library));
        assert!(!game.draw(&pool, 0.5, None));
        assert_eq!(game.core().current().unwrap().song(), Some(2));
        assert!(game.core().can_redraw(&library));
        assert!(game.core_mut().take_neighbor(&library, 3, first));
        // A second team tries to undo the first team's joker.
        let left = game.core().jokers(second);
        assert_eq!(game.core().neighbors(&library).before, Some(1));
        assert!(!game.core_mut().take_neighbor(&library, 2, second));
        assert_eq!(game.core().jokers(second), left);
        assert!(game.core_mut().take_neighbor(&library, 1, second));
        let mut game = resume(&game, &library);
        assert_eq!(game.pool(&library), [0, 4], "{kind:?}");
        assert_eq!(game.core().neighbors(&library).after, Some(4));
        // Even a stale pool is checked at the moment of spending a joker.
        assert!(!game.draw(&pool, 0.0, first));
        assert_eq!(game.core().current().unwrap().song(), Some(0));
        assert!(game.core_mut().take_neighbor(&library, 4, second));
        assert_eq!(game.core().neighbors(&library), Neighbors::default());
        assert!(!game.core().can_redraw(&library));
        let (left, revision) = (game.core().jokers(first), game.core().revision());
        assert!(left > 0);
        assert!(game.draw(&pool, 0.8, first), "no alternative");
        assert_eq!(
            (game.core().jokers(first), game.core().revision()),
            (left, revision)
        );
        assert_eq!(game.core().current().unwrap().song(), Some(4));

        // A new round frees the skipped songs. The song actually sung stays out.
        sing(&mut game, &[8, 7]).unwrap();
        let mut game = resume(&game, &library);
        if let Game::TicTacToe(board) = &mut game {
            assert!(board.choose_field(1));
        }
        assert_eq!(game.pool(&library), [0, 1, 2, 3]);
        assert!(game.draw(&[4], 0.0, None));
        assert!(!game.draw(&pool, 1.0, None));
        assert_eq!(game.core().current().unwrap().song(), Some(3));
        assert_eq!(game.core().neighbors(&library).after, None);
    }
}

#[test]
fn a_joker_never_shortens_a_medley_or_puts_the_skipped_song_into_its_surprises() {
    let library = library(6);
    for mode in Mode::ALL {
        let Some(plan) = mode.medley() else { continue };
        let mut game = game(ContestKind::Teams, vec![mode]);
        let payer = Some(0);
        assert_eq!(game.mode(), Some(mode));
        for _ in 0..plan.chosen {
            assert!(!game.draw(&[0, 1, 2, 3, 4], 0.0, None));
        }
        let skipped = game.core().current().unwrap().song().unwrap();
        assert!(!game.core().can_redraw(&library[..5]));
        let left = game.core().jokers(payer);
        assert!(game.draw(&[0, 1, 2, 3, 4, 4, 4], 0.0, payer));
        assert_eq!(game.core().jokers(payer), left);
        assert!(game.core().can_redraw(&library));
        let pool = game.pool(&library);
        assert!(!game.draw(&pool, 0.0, payer));
        assert_eq!(game.core().jokers(payer), left - 1);
        assert!(!game.core().can_redraw(&library));

        let mut game = resume(&game, &library);
        let queue = game.call(&library).unwrap().songs;
        assert_eq!(queue.len(), 5);
        assert!(!queue.contains(&skipped));
        assert_eq!(queue.iter().collect::<HashSet<_>>().len(), 5);
        let mut game = resume(&game, &library);
        assert_eq!(game.call(&library).unwrap().songs, queue);
        sing(&mut game, &[9, 8]).unwrap();
        assert_eq!(game.pool(&library), [skipped]);
        assert!(!game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
        assert_eq!(game.call(&library).unwrap().songs, [skipped]);
        sing(&mut game, &[9, 8]).unwrap();
        let mut game = resume(&game, &library);
        assert!(game.pool(&library).is_empty());
        assert!(game.draw(&[0, 1, 2, 3, 4, 5], 0.0, None));
        assert!(!game.core().ready());
    }
}

#[test]
fn league_locks_the_filter_and_neighbors_until_the_round_ends() {
    let library = library(4);
    let mut game = game(ContestKind::League, vec![]);
    let playlists = vec![("Favorites".to_string(), vec![0, 1])];
    game.core_mut().offer_choices(&library, playlists);
    let list = game.core().choices.len() - 1;
    game.core_mut().set_choice([list, 0]);
    assert!(!game.draw(&[0], 0.0, None));
    assert!(!game.draw(&[1], 0.0, None));
    game.core_mut().set_choice([0, 0]);
    assert!(game.pool(&library).is_empty());
    assert_eq!(game.core().neighbors(&library), Neighbors::default());
    assert!(!game.core().can_redraw(&library));
    assert_eq!(game.core().current().unwrap().choice, [list, 0]);
    sing(&mut game, &[9, 8]).unwrap();
    game.core_mut().set_choice([list, 0]);
    assert_eq!(game.pool(&library), [0]);
}

#[test]
fn challenge_medleys_have_no_picker_or_jokers_but_still_replace_broken_tracks() {
    use crate::challenge::RoundFocus;
    let library = library(8);
    for kind in [ContestKind::Single, ContestKind::League] {
        for mode in Mode::ALL {
            let Some(plan) = mode.medley() else { continue };
            let mut game = game(kind, vec![mode]);
            assert_eq!(game.mode(), Some(mode));
            assert!(game.core().rounds.iter().all(|round| round.jokers == 0));
            let pool = game.pool(&library);
            for _ in 0..plan.chosen {
                assert!(game.core().may_draw(None));
                assert!(!game.draw(&pool, 0.0, None));
            }
            // Older versions saved the normal joker allowance in medleys too.
            let mut saved = game.to_saved(&library, 1);
            for round in &mut saved.rounds {
                round.jokers = 5;
            }
            let mut game =
                Game::from_saved(saved, &library, &SongFinder::new(&library), vec![]).unwrap();
            assert!(game.core().rounds.iter().all(|round| round.jokers == 0));
            assert_eq!(game.core().song_picker(), None);
            assert!(!game.core().can_redraw(&library));
            assert!(game.core().entrants().iter().all(|e| e.jokers == 0));
            let current = game.core().current().unwrap().songs.drawn.clone();
            let revision = game.core().revision();
            let sides = game.core().current().unwrap().sides();
            for payer in sides.into_iter().map(Some).chain([None]) {
                assert_eq!(game.core().jokers(payer), 0);
                assert!(!game.core().may_draw(payer));
                assert!(!game.core_mut().draw(&pool, 1.0, payer));
            }
            let Game::Challenge(challenge) = &mut game else {
                unreachable!()
            };
            assert!(!challenge.draw_song(&pool, 1.0));
            assert!(!challenge
                .controls()
                .iter()
                .any(|(focus, _)| *focus == RoundFocus::Joker));
            assert_eq!(game.core().current().unwrap().songs.drawn, current);
            assert_eq!(game.core().revision(), revision);

            let broken = current[0];
            game.discard(Some(broken));
            assert!(game.core().may_draw(None));
            assert!(!game.draw(&pool, 1.0, None));
            assert!(!game.core().may_draw(None));
            let called = game.call(&library).unwrap();
            assert_eq!(called.songs.len(), 5);
            assert!(!called.songs.contains(&broken));
        }
    }
}
