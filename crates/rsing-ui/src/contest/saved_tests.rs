//! What a contest does with a file from another day. That nothing is lost on the way is tested
//! by whole evenings.

use rsing_library::saved_contests::SavedEnd;

use super::*;
use crate::contest::core::tests::{dealt, game, people, sing};
use crate::contest::tests::song;

/// Songs of three folders, each with its own key.
fn library() -> Vec<SongIndexEntry> {
    let song = |i: usize| {
        let mut song = song();
        song.title = format!("Title {i}");
        song.category = format!("Folder {}", i % 3);
        song.facts.key = format!("v1:{i}");
        song
    };
    (0..9).map(song).collect()
}

fn load(saved: SavedContest, library: &[SongIndexEntry]) -> Game {
    let lists = vec![("Best".to_string(), vec![2, 4])];
    Game::from_saved(saved, library, &SongFinder::new(library), lists).unwrap()
}

/// One round is sung, and the song of the next one is drawn.
fn begun(options: Options, library: &[SongIndexEntry]) -> Game {
    let mut game = game(ContestKind::Single, 6, options, 1);
    game.core_mut().offer_choices(library, Vec::new());
    let pool = game.pool(library);
    assert!(!game.draw(&pool, 0.0, None));
    sing(&mut game, &[3_000, 2_000, 1_000]).unwrap();
    assert!(!game.draw(&pool, 0.0, None));
    assert!(!game.draw(&pool, 0.5, None));
    game
}

#[test]
fn songs_are_found_by_their_names_and_not_by_their_places() {
    let songs = library();
    let game = begun(Options::default(), &songs);
    let title = |game: &Game, library: &[SongIndexEntry], round: usize| {
        let song = game.core().rounds[round].song().unwrap();
        library[song].title.clone()
    };
    let drawn = [0, 1].map(|round| title(&game, &songs, round));
    // New songs in front, and the others the other way round.
    let mut today = vec![song(), song()];
    today.extend(songs.iter().rev().cloned());
    let loaded = load(game.to_saved(&songs, 1), &today);
    assert_eq!([0, 1].map(|round| title(&loaded, &today, round)), drawn);
    assert!(loaded.core().ready());
    assert_eq!(loaded.core().jokers(None), game.core().jokers(None));
}

#[test]
fn a_drawn_song_that_is_gone_is_drawn_again_for_nothing() {
    let songs = library();
    let game = begun(Options::default(), &songs);
    let drawn = game.core().current().unwrap().song().unwrap();
    let mut today = songs.clone();
    today.remove(drawn);
    let mut loaded = load(game.to_saved(&songs, 1), &today);
    let jokers = loaded.core().jokers(None);
    assert!(!loaded.core().ready() && loaded.core().may_draw(None));
    let pool = loaded.pool(&today);
    assert!(!loaded.draw(&pool, 0.0, None));
    assert_eq!(
        (loaded.core().ready(), loaded.core().jokers(None)),
        (true, jokers)
    );
    assert_eq!(loaded.core().standings(), game.core().standings());
}

#[test]
fn a_source_that_is_gone_gives_way_to_all_songs() {
    let songs = library();
    let of = |source: Source, today: &[SongIndexEntry]| {
        let options = Options {
            source,
            ..Options::default()
        };
        let loaded = load(begun(options, &songs).to_saved(&songs, 1), today);
        loaded.options().source.clone()
    };
    let folder = Source::Folder("Folder 1".into());
    assert_eq!(of(folder.clone(), &songs), folder);
    let without: Vec<_> = songs
        .iter()
        .filter(|s| s.category != "Folder 1")
        .cloned()
        .collect();
    assert_eq!(of(folder, &without), Source::All);
    // A playlist has the songs of today.
    let list = |name: &str, songs: &[usize]| Source::Playlist {
        name: name.into(),
        songs: songs.to_vec(),
    };
    assert_eq!(of(list("Best", &[1, 2, 3]), &songs), list("Best", &[2, 4]));
    assert_eq!(of(list("Gone", &[1, 2, 3]), &songs), Source::All);
}

#[test]
fn a_shelf_that_is_gone_gives_way_to_all_songs() {
    let mut songs = library();
    for (i, song) in songs.iter_mut().enumerate() {
        song.metadata.genre = vec![if i < 5 { "Pop" } else { "Rock" }.to_string()];
    }
    let mut game = game(ContestKind::Single, 6, Options::default(), 1);
    game.core_mut().offer_choices(&songs, Vec::new());
    let kinds = game.core().choices.iter();
    let mut kinds = kinds
        .enumerate()
        .filter(|(_, choice)| choice.shelves.len() > 1);
    let kind = kinds
        .find(|(_, choice)| choice.by.code() == "genre")
        .unwrap()
        .0;
    let shelves = &game.core().choices[kind].shelves;
    let rock = shelves
        .iter()
        .position(|shelf| shelf.name == "Rock")
        .unwrap();
    game.core_mut().set_choice([kind, rock]);
    let saved = game.to_saved(&songs, 1);
    let shelf = |game: &Game| game.core().shelf().unwrap().name.clone();
    assert_eq!(shelf(&load(saved.clone(), &songs)), "Rock");
    assert!(!game.draw(&game.pool(&songs), 0.0, None));
    // Older versions saved whatever the singer browsed last.
    game.core_mut().open_round().unwrap().choice = [0, 0];
    assert_eq!(shelf(&load(game.to_saved(&songs, 1), &songs)), "Rock");
    for song in &mut songs {
        song.metadata.genre = vec!["Pop".into()];
    }
    let loaded = load(saved, &songs);
    assert_eq!(
        (shelf(&loaded), loaded.pool(&songs).len()),
        (String::new(), songs.len())
    );
}

#[test]
fn what_a_later_version_has_written_is_left_out() {
    let songs = library();
    let mut saved = begun(Options::default(), &songs).to_saved(&songs, 1);
    saved.options.modes = vec!["mode_of_tomorrow".into(), Mode::Blind.code().into()];
    saved.rounds[1].mode = "mode_of_tomorrow".into();
    let SavedPlan::Single(table) = &mut saved.plan else {
        panic!("a contest of single people");
    };
    table.bag = vec![Mode::Blind.code().into(), "mode_of_tomorrow".into()];
    // The table stays as it was, also if the points are given in another way today.
    saved.rounds[0].points = vec![5, 5, 5];
    let loaded = load(saved, &songs);
    assert_eq!(loaded.options().modes, [Mode::Blind]);
    assert_eq!(loaded.mode(), Some(Mode::Duel));
    let rows = loaded.core().standings();
    assert_eq!(rows.iter().map(|row| row.points).sum::<usize>(), 15);
    let Game::Challenge(challenge) = loaded else {
        panic!("a Challenge");
    };
    assert_eq!(challenge.bag(), [Mode::Blind]);
}

#[test]
fn a_contest_that_was_over_is_over() {
    let songs = library();
    let mut game = begun(Options::default(), &songs);
    game.core_mut().end_now();
    let saved = game.to_saved(&songs, 1);
    assert_eq!((saved.end, saved.saved_at), (Some(SavedEnd::Early), 1));
    let loaded = load(saved, &songs);
    assert!(loaded.finished());
    assert_eq!(
        (loaded.core().completed, loaded.core().rounds.len()),
        (1, 6)
    );
}

#[test]
fn a_board_that_makes_no_sense_is_not_opened() {
    let songs = library();
    let start = |kind, teams| {
        let start = crate::contest::Start {
            kind,
            people: people(4),
            teams,
            at_once: 2,
            rounds: 4,
            options: Options::default(),
            medley_songs: 0,
            seed: 1,
        };
        Game::start(start).unwrap().to_saved(&songs, 1)
    };
    let saved = start(ContestKind::TicTacToe, dealt(4, 2));
    let SavedPlan::TicTacToe(board) = saved.plan.clone() else {
        panic!("a board");
    };
    let opens = |mut saved: SavedContest, size: usize, fields: usize| {
        let mut board = board.clone();
        board.size = size;
        board.fields.resize(fields, board.fields[0].clone());
        saved.plan = SavedPlan::TicTacToe(board);
        let finder = SongFinder::new(&songs);
        Game::from_saved(saved, &songs, &finder, Vec::new()).is_some()
    };
    assert!(opens(saved.clone(), 3, 9) && opens(saved.clone(), 5, 25));
    let mut broken = saved.clone();
    broken.rounds[0].seats.clear();
    assert!(!opens(broken, 3, 9), "every field needs both teams");
    assert!(!opens(saved.clone(), 3, 8) && !opens(saved.clone(), 2, 4));
    assert!(!opens(saved, 6, 36));
    let four = start(ContestKind::Single, Vec::new());
    assert!(!opens(four, 3, 9), "a board is for two sides");
}

#[test]
fn an_old_file_that_refilled_the_deck_remembers_sung_songs_from_the_results() {
    let songs = library();
    let mut saved = begun(Options::default(), &songs).to_saved(&songs, 1);
    saved.deck.played.clear();
    saved.rounds[1].songs.drawn = saved.rounds[0].songs.drawn.clone();
    saved.rounds[1].songs.offered.clear();
    let mut game = load(saved, &songs);
    let sung = game.core().rounds[0].song().unwrap();
    assert!(!game.core().ready());
    assert!(!game.pool(&songs).contains(&sung));
    assert!(game.draw(&[sung], 0.0, None));
    let left = game.core().jokers(None);
    assert!(!game.draw(&[sung, 2], 0.0, None));
    assert_eq!(game.core().jokers(None), left);
}
