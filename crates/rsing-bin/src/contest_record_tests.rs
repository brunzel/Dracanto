use super::*;
use crate::stats::tests::{drain, session};
use rsing_library::stats::{worker::Worker, ContestPast, Store};
use rsing_ui::challenge::Challenge;
use rsing_ui::contest::Options;
use rsing_ui::party::Party;
use rsing_ui::rules::Mode;
use std::path::Path;

const EXCERPTS: usize = 5;

fn names(count: usize) -> Vec<String> {
    (0..count).map(|i| format!("Singer {i}")).collect()
}

fn options(modes: &[Mode]) -> Options {
    Options {
        modes: modes.to_vec(),
        ..Default::default()
    }
}

fn challenge(people: usize, options: Options) -> Challenge {
    Challenge::with_options(names(people), 2, 3, options, EXCERPTS).unwrap()
}

fn teams(sizes: &[usize], options: Options) -> Party {
    let mut next = 0..;
    let teams = sizes.iter().map(|size| next.by_ref().take(*size).collect());
    let everybody = names(sizes.iter().sum());
    Party::new(everybody, teams.collect(), 2, 3, options, EXCERPTS).unwrap()
}

/// A game whose statistics lie in this file.
fn app(file: &Path) -> App {
    let themes = rsing_render::ThemeCatalog::from_dir(Path::new("/nonexistent"));
    let mut app = App::from_library(Vec::new(), Default::default(), themes);
    app.statistics.worker = Some(Worker::open(Some(file.to_path_buf())));
    drain(&mut app);
    app
}

/// Begin it with guests, and give its id.
fn begin(app: &mut App, game: impl Into<Game>) -> String {
    let game = game.into();
    let people = game.names().into_iter().map(Person::guest).collect();
    app.contest.begin(game, people);
    app.record_contest_start();
    app.statistics.contest.as_ref().unwrap().id.clone()
}

/// Draw all songs of the round.
fn draw(game: &mut Game) {
    let pool: Vec<_> = (0..EXCERPTS).collect();
    for at in 0..EXCERPTS {
        game.draw(&pool[at..], 0.0, None);
    }
}

/// The first microphone hits the note, the others stay silent.
fn sing(app: &mut App) {
    let game = app.contest.game.as_mut().unwrap();
    draw(game);
    let call = game.call(&[]).unwrap();
    app.game.confirm_players(call.names);
    app.game.state = AppState::Gameplay;
    let mut session = session(app, true);
    let clock = Arc::new(SongClock::new());
    session.engine = rsing_ui::GameplayEngine::new(
        &session.song,
        session.num_players,
        44_100,
        2_048,
        clock.clone(),
        rsing_scoring::Difficulty::Easy,
    );
    let pitch = session.voices[0].model.notes[0].pitch;
    while clock.position_ms() < 1_000.0 {
        clock.advance_ms(session.engine.block_duration_ms());
        session.engine.record_pitch(0, Some(pitch));
        session.engine.update(&session.voices);
    }
    app.screen = Screen::Gameplay(Box::new(session));
    app.finish_song();
}

/// The excerpts of a medley are over, with these points.
fn sing_medley(app: &mut App, scores: &[i64]) {
    let game = app.contest.game.as_mut().unwrap();
    draw(game);
    app.game.confirm_players(game.call(&[]).unwrap().names);
    app.results = session(app, false).result_rows();
    for (row, score) in app.results.iter_mut().zip(scores) {
        row.score = *score;
    }
    app.medley.enabled = true;
    app.finish_contest_medley();
}

/// What the file has, after the game has written everything.
fn written(mut app: App, file: &Path, contest: &str) -> Option<ContestPast> {
    drain(&mut app);
    drop(app);
    let started = std::time::Instant::now();
    // The worker lets the file go a moment later.
    let store = loop {
        match Store::open(file) {
            Ok(store) => break store,
            Err(e) => assert!(started.elapsed().as_secs() < 5, "{e}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    };
    store.contest_past(contest).unwrap()
}

#[test]
fn a_record_and_the_part_of_the_contest_are_two_questions() {
    let file = tempfile::tempdir().unwrap();
    let mut app = app(&file.path().join("statistics.sqlite3"));
    assert!(app.counts_as_record());
    for mode in [Mode::Duel, Mode::Blind, Mode::FirstTo5000] {
        for unchanged in [true, false] {
            for game in [
                Game::from(challenge(2, options(&[mode]))),
                teams(&[1, 1], options(&[mode])).into(),
            ] {
                begin(&mut app, game);
                let game = app.contest.game.as_mut().unwrap();
                draw(game);
                let verdict = Verdict {
                    unchanged,
                    ..Verdict::of_scores(mode, &[5_100, 4_000])
                };
                assert!(game.record(verdict.clone()));
                app.contest.last = Some(verdict);
                assert_eq!(app.counts_as_record(), unchanged, "{mode:?}");
                let round = app.sung_round().unwrap();
                assert_eq!((round.mode.as_str(), round.number), (mode.code(), 0));
                assert_eq!(round.singers[0].beaten, 1);
                assert_eq!(app.sung_round(), None, "every round only once");
            }
        }
    }
}

/// Whatever the rule of a mode is: the statistics never say anything else than the table.
#[test]
fn the_statistics_get_what_stands_in_the_table() {
    let scores = [
        [5_100, 4_000, 4_000],
        [3_000, 3_000, 3_000],
        [6_020, 6_000, 1_000],
        [1_000, 9_000, 9_000],
        [0, 0, 0],
        [4_000, 4_600, 5_300],
    ];
    for mode in Mode::ALL {
        for points_by_score in [false, true] {
            let options = Options {
                points_by_score,
                ..options(&[mode])
            };
            for game in [
                Game::from(challenge(3, options.clone())),
                teams(&[2, 1, 1], options.clone()).into(),
            ] {
                let mut game = game;
                let mut sums = vec![ContestSinger::default(); 4];
                for (number, scores) in scores.iter().cycle().enumerate() {
                    draw(&mut game);
                    let Some(mode) = game.mode() else {
                        break;
                    };
                    let scores = &scores[..game.singers().len()];
                    let singers = game.singers().to_vec();
                    let verdict = Verdict::of_scores(mode, scores);
                    let points = verdict.scores.clone();
                    assert!(game.record(verdict), "{mode:?}");
                    let round = contest_round(&game, "id").unwrap();
                    assert_eq!((round.number, round.singers.len()), (number, scores.len()));
                    for (seat, singer) in round.singers.iter().enumerate() {
                        assert_eq!(singer.place, singers[seat]);
                        assert_eq!(singer.points, points[seat], "{mode:?}");
                        let sum = &mut sums[singer.place];
                        sum.points += singer.points;
                        sum.beaten += singer.beaten;
                        sum.drawn += singer.drawn;
                        sum.lost += singer.lost;
                        sum.award += singer.award;
                        sum.difference += singer.difference;
                    }
                }
                match &game {
                    Game::Challenge(challenge) => {
                        for (row, sum) in challenge.standings.iter().zip(&sums) {
                            let table = (row.wins, row.draws, row.losses, row.points);
                            let told = (sum.beaten, sum.drawn, sum.lost, sum.award);
                            assert_eq!(told, table, "{mode:?} {points_by_score}");
                            assert_eq!(sum.points, row.scored);
                            assert_eq!(sum.difference, row.scored - row.conceded);
                        }
                    }
                    Game::Teams(party) => {
                        for team in &party.teams {
                            let own = team.members.iter().map(|place| sums[*place].award);
                            assert_eq!(own.sum::<usize>(), team.points, "{mode:?}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_whole_contest_stands_in_the_statistics() {
    for kind in [ContestKind::Single, ContestKind::Teams] {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("statistics.sqlite3");
        let mut app = app(&file);
        // One normal duel and one medley.
        let modes = options(&[Mode::Duel]);
        let contest = match kind {
            ContestKind::Single => {
                let mut game = challenge(2, modes);
                game.rounds.truncate(2);
                game.rounds[1].mode = Mode::Medley;
                begin(&mut app, game)
            }
            _ => {
                let mut game = teams(&[2, 1], modes);
                game.rounds[1].mode = Mode::Medley;
                begin(&mut app, game)
            }
        };
        let first = app.contest.game.as_ref().unwrap().singers()[0];
        sing(&mut app);
        assert!(app.contest.last.as_ref().unwrap().scores[0] > 0);
        sing_medley(&mut app, &[2_000, 7_000]);
        let game = app.contest.game.as_ref().unwrap();
        assert!(game.finished());
        let (places, team_ranks) = ranks(game);
        app.leave_contest();
        let past = written(app, &file, &contest).unwrap();
        assert_eq!((past.kind, past.status), (kind, ContestStatus::Completed));
        assert_eq!(past.planned, Some(2));
        let found: Vec<_> = past
            .places
            .iter()
            .map(|place| place.rank.unwrap())
            .collect();
        assert_eq!(found, places);
        let found: Vec<_> = past.teams.iter().map(|team| team.rank.unwrap()).collect();
        assert_eq!(found, team_ranks);
        let [duel, medley] = &past.rounds[..] else {
            panic!("{:?}", past.rounds);
        };
        assert_eq!((duel.number, duel.mode.as_str()), (0, "duel"));
        assert_eq!(duel.song.as_ref().unwrap().title, "Synthetic");
        assert_eq!(duel.singers[0].name, format!("Singer {first}"));
        assert_eq!((medley.number, medley.mode.as_str()), (1, "medley"));
        assert!(medley.song.is_none());
        assert_eq!(medley.singers[1].points, 7_000);
        assert_eq!(medley.singers[1].beaten, 1);
    }
}

#[test]
fn a_contest_that_is_left_has_no_winner() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut game = app(&file);
    let empty = begin(&mut game, challenge(2, options(&[Mode::Duel])));
    game.leave_contest();
    let left = begin(&mut game, teams(&[1, 1], options(&[Mode::Duel])));
    sing(&mut game);
    game.leave_contest();
    assert!(game.statistics.contest.is_none());
    let past = written(game, &file, &left).unwrap();
    assert_eq!(past.status, ContestStatus::Aborted);
    assert!(past.places.iter().all(|place| place.rank.is_none()));
    assert_eq!(past.rounds.len(), 1);
    let store = Store::open(&file).unwrap();
    assert!(store.contest_past(&empty).unwrap().is_none(), "no song");
}

/// Somebody plays without the statistics for a while, and turns them on again.
#[test]
fn a_contest_is_recorded_from_the_moment_when_it_can_be() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    app.statistics.suspended = true;
    let contest = begin(&mut app, teams(&[1, 1], options(&[Mode::Duel])));
    sing(&mut app);
    assert!(app.statistics.worker.as_ref().unwrap().saved(), "nothing");
    app.statistics.suspended = false;
    sing(&mut app);
    let past = written(app, &file, &contest).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    let numbers: Vec<_> = past.rounds.iter().map(|round| round.number).collect();
    assert_eq!(numbers, [1], "it is still the second round");
}

/// The recording stops in the middle, but the end is told.
#[test]
fn a_contest_ends_in_the_statistics_although_they_have_a_gap() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let contest = begin(&mut app, teams(&[1, 1], options(&[Mode::Duel])));
    sing(&mut app);
    app.statistics.suspended = true;
    sing(&mut app);
    app.leave_contest();
    app.statistics.suspended = false;
    let past = written(app, &file, &contest).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    assert_eq!(past.rounds.len(), 1);
}
