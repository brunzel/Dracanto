use super::*;
use crate::stats::tests::{drain, session};
use rsing_library::stats::{worker::Worker, ContestPast, HeldPlace, Store};
use rsing_ui::contest::{Options, Start};
use rsing_ui::rules::{Mode, Verdict};
use std::path::Path;

const EXCERPTS: usize = 5;

/// More rounds than any of these contests needs.
const ENOUGH: usize = 60;

fn options(modes: &[Mode]) -> Options {
    Options {
        modes: modes.to_vec(),
        ..Default::default()
    }
}

/// Two rounds where the number is planned. Six people, or three teams of two where so many are
/// possible.
fn game(kind: ContestKind, options: Options) -> Game {
    let limits = kind.limits();
    let at_once = if kind == ContestKind::Tournament && !options.groups {
        2
    } else {
        *limits.singers.end().min(&3)
    };
    let teams = limits.teams.map_or(0, |teams| *teams.end().min(&3));
    let team = |team| (team..6).step_by(teams).collect();
    let jokers = kind.jokers().map_or(0, |(_, usual)| usual);
    Game::start(Start {
        kind,
        people: (0..6).map(|i| guest(&format!("Singer {i}"))).collect(),
        teams: (0..teams).map(team).collect(),
        at_once,
        rounds: 2,
        options: Options { jokers, ..options },
        medley_songs: EXCERPTS,
        seed: 3,
    })
    .unwrap()
}

fn guest(name: &str) -> Person {
    Person::guest(name.into())
}

/// A game whose statistics lie in this file.
fn app(file: &Path) -> App {
    let themes = rsing_render::ThemeCatalog::from_dir(Path::new("/nonexistent"));
    let mut app = App::from_library(Vec::new(), Default::default(), themes);
    app.statistics.worker = Some(Worker::open(Some(file.to_path_buf())));
    drain(&mut app);
    app
}

/// Begin it, and give its id.
fn begin(app: &mut App, game: Game) -> String {
    let id = game.core().id.clone();
    app.contest.begin(game);
    app.record_contest_start();
    id
}

fn running(app: &mut App) -> &mut Game {
    app.contest.game.as_mut().unwrap()
}

/// Everything that a round needs before it starts: on a board its field, and all songs.
fn prepare(game: &mut Game) {
    if let Game::TicTacToe(board) = game {
        let free = board
            .fields()
            .iter()
            .position(|field| field.owner.is_none());
        board.choose_field(free.unwrap_or(0));
    }
    // Later rounds cannot draw a title that was sung before.
    let first = game.core().completed * EXCERPTS;
    let pool: Vec<_> = (first..first + EXCERPTS).collect();
    for at in 0..EXCERPTS {
        game.draw(&pool[at..], 0.0, None);
    }
}

/// The first microphone hits the note, the others stay silent.
fn sing(app: &mut App) {
    prepare(running(app));
    app.start_contest_round();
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
    // Only the first microphone delivered a voice.
    if app.game.state == AppState::ContestBreak {
        app.intermission_press(rsing_ui::people::Target::CountRound);
    }
}

/// The excerpts of a medley are over, with these points.
fn sing_medley(app: &mut App, scores: &[i64]) {
    prepare(running(app));
    app.start_contest_round();
    app.results = session(app, false).result_rows();
    for (row, score) in app.results.iter_mut().zip(scores) {
        row.score = *score;
    }
    app.finish_contest_medley();
}

/// Read the file after the game has written everything.
fn saved_statistics(mut app: App, file: &Path) -> Store {
    drain(&mut app);
    let worker = app.statistics.worker.as_ref().unwrap();
    assert_eq!(worker.error, None);
    drop(app);
    let started = std::time::Instant::now();
    // The worker lets the file go a moment later.
    loop {
        match Store::open(file) {
            Ok(store) => return store,
            Err(e) => assert!(started.elapsed().as_secs() < 5, "{e}"),
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

fn written(app: App, file: &Path, contest: &str) -> Option<ContestPast> {
    saved_statistics(app, file).contest_past(contest).unwrap()
}

#[test]
fn a_record_and_the_part_of_the_contest_are_two_questions() {
    let file = tempfile::tempdir().unwrap();
    let mut app = app(&file.path().join("statistics.sqlite3"));
    assert!(app.counts_as_record());
    for mode in [Mode::Duel, Mode::Blind, Mode::FirstTo5000] {
        for abandoned in [true, false] {
            for kind in ContestKind::ALL {
                begin(&mut app, game(kind, options(&[mode])));
                let game = running(&mut app);
                prepare(game);
                let scores = &[5_100, 4_000, 3_000][..game.singers().len()];
                let mut verdict = Verdict::of_scores(mode, scores);
                if abandoned {
                    verdict.unchanged = false;
                }
                app.contest.recorded = game.record(0, verdict.clone()).ok();
                app.contest.last = Some(verdict);
                assert_eq!(
                    app.counts_as_record(),
                    !abandoned && mode != Mode::FirstTo5000,
                    "{mode:?}"
                );
                let round = app.sung_round().unwrap();
                assert_eq!((round.mode.as_str(), round.number), (mode.code(), 0));
                assert_eq!(round.singers[0].beaten, scores.len() - 1);
                assert_eq!(app.sung_round(), None, "every round only once");
            }
        }
    }
}

#[test]
fn only_ranked_party_songs_offer_the_top_list_before_the_board() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    app.settings.top_list = true;
    let mut contests = Vec::new();
    for mode in [
        Mode::Duel,
        Mode::Blind,
        Mode::ScoreSwap,
        Mode::LinePoints,
        Mode::FirstTo5000,
        Mode::BlindTo5000,
        Mode::UnscoredTo5000,
        Mode::Lead500,
        Mode::Lead1000,
        Mode::Lead2000,
        Mode::Lead3000,
        Mode::Behind1000,
        Mode::BattleLines,
        Mode::LineBonus,
        Mode::AtMost3000,
        Mode::PitchPerfect,
        Mode::MusicOff,
    ] {
        let id = begin(&mut app, game(ContestKind::TicTacToe, options(&[mode])));
        sing(&mut app);
        assert_eq!(app.game.state, AppState::Results);
        let round = &running(&mut app).core().rounds[0];
        assert_eq!(round.mode, mode);
        let eligible = round.verdict.as_ref().unwrap().unchanged;
        assert_eq!(eligible, matches!(mode, Mode::Duel | Mode::Blind));
        contests.push((id, mode, eligible));
        drain(&mut app);
        app.show_for(6000.);
        if eligible {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
            while !app.results_screen.pages.top_pending() || app.statistics.song_records.is_empty()
            {
                app.poll_statistics();
                assert!(
                    std::time::Instant::now() < deadline,
                    "{mode:?}: top {:?}, records {:?}, scores {:?}",
                    app.results_screen.pages.top,
                    app.statistics.song_records,
                    app.results
                        .iter()
                        .map(|r| (r.score, r.mic_failed))
                        .collect::<Vec<_>>()
                );
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            assert_eq!(
                app.statistics.song_records[0].is_some(),
                mode == Mode::Blind
            );
            assert_eq!(app.statistics.song_records[1], None, "silent singer");
            let list = &app.results_screen.pages.top[0];
            assert_eq!(list.rows.iter().filter(|row| row.new).count(), 1);
            assert_eq!(app.results_destination(), Some("The best results"));
            app.key_down(KeyCode::Enter, None);
            assert!(app.results_screen.pages.on_top());
            assert_eq!(app.game.state, AppState::Results);
        } else {
            assert_eq!(app.results_screen.pages.count(), 1);
            assert!(app.statistics.song_records.is_empty());
        }
        assert_eq!(app.results_destination(), Some("Game board"));
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Party);
        assert_eq!(app.contest.page, rsing_ui::party_screen::Page::Table);
        assert_eq!(running(&mut app).core().completed, 1);
        app.leave_contest();
    }
    // Verify the stored leaderboard separately from the visibility of its page.
    let store = saved_statistics(app, &file);
    for (id, mode, eligible) in contests {
        let past = store.contest_past(&id).unwrap().unwrap();
        let round = &past.rounds[0];
        assert_eq!(round.mode, mode.code());
        let attempt = &round.song.as_ref().unwrap().attempt;
        assert_eq!(
            store.top_lists(attempt).unwrap().is_empty(),
            !eligible,
            "{mode:?}"
        );
    }
}

/// Whatever the rule of a mode is: the statistics never say anything else than the table.
#[test]
fn the_statistics_get_what_stands_in_the_table() {
    let scores = [
        [5_100, 4_000, 4_000],
        [3_000, 3_000, 3_000],
        [6_020, 6_000, 5_980],
        [1_000, 9_000, 9_000],
        [0, 0, 0],
        [4_000, 4_600, 5_300],
    ];
    for kind in ContestKind::ALL {
        for (mode, points_by_score) in Mode::ALL.into_iter().flat_map(|m| [(m, false), (m, true)]) {
            let options = Options {
                points_by_score,
                ..options(&[mode])
            };
            let mut game = game(kind, options);
            let mut sums = vec![ContestSinger::default(); game.core().sides.len()];
            for scores in scores.iter().cycle().take(ENOUGH) {
                prepare(&mut game);
                let Some(mode) = game.mode() else {
                    break;
                };
                let singers = game.singers();
                let verdict = Verdict::of_scores(mode, &scores[..singers.len()]);
                let (round, points) = (game.core().completed, verdict.scores.clone());
                let number = game.record(round, verdict).unwrap();
                let round = contest_round(&game, number).unwrap();
                assert_eq!((round.number, round.singers.len()), (number, singers.len()));
                assert_eq!(round.jokers.is_some(), game.core().is_challenge());
                for (seat, singer) in round.singers.iter().enumerate() {
                    assert_eq!(singer.place, singers[seat]);
                    assert_eq!(singer.points, points[seat], "{mode:?}");
                    let sum = &mut sums[game.core().side_of(singer.place).unwrap()];
                    sum.points += singer.points;
                    sum.beaten += singer.beaten;
                    sum.drawn += singer.drawn;
                    sum.lost += singer.lost;
                    sum.award += singer.award;
                    sum.difference += singer.difference;
                }
            }
            for (row, sum) in game.core().standings().iter().zip(&sums) {
                let table = (row.wins, row.draws, row.losses, row.points);
                let told = (sum.beaten, sum.drawn, sum.lost, sum.award);
                assert_eq!(told, table, "{kind:?} {mode:?} {points_by_score}");
                assert_eq!(sum.points, row.scored);
                assert_eq!(sum.difference, row.difference);
            }
        }
    }
}

#[test]
fn all_thirty_team_members_survive_a_saved_game_and_have_a_statistics_row() {
    use rsing_library::playlists::SongFinder;
    use rsing_library::saved_states::Keep;

    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    app.game.library = crate::party::tests::library(12);
    let game = Game::start(Start {
        kind: ContestKind::Teams,
        people: (0..30).map(|p| guest(&format!("Singer {p}"))).collect(),
        teams: (0..3).map(|t| (10 * t..10 * t + 10).collect()).collect(),
        at_once: 3,
        rounds: 2,
        options: options(&[Mode::Duel]),
        medley_songs: 0,
        seed: 3,
    })
    .unwrap();
    let id = begin(&mut app, game);
    sing(&mut app);
    let library = &app.game.library;
    let saved = app.contest.game.as_ref().unwrap().to_saved(library, 1);
    saved.check().unwrap();
    let loaded = Game::from_saved(saved, library, &SongFinder::new(library), Vec::new()).unwrap();
    assert_eq!(loaded.core().people.len(), 30);
    assert_eq!(loaded.core().name(29), "Singer 29");
    app.contest.game = Some(loaded);
    sing(&mut app);
    app.leave_contest();
    let past = written(app, &file, &id).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    assert_eq!(past.teams.len(), 3);
    assert_eq!(past.places.len(), 30);
    for (p, place) in past.places.iter().enumerate() {
        assert_eq!(place.team, Some(p / 10));
        assert_eq!(place.holders[0].name, format!("Singer {p}"));
    }
}

#[test]
fn a_whole_contest_stands_in_the_statistics() {
    for kind in ContestKind::ALL {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("statistics.sqlite3");
        let mut app = app(&file);
        let mut game = game(kind, options(&[Mode::Duel]));
        game.core_mut().set_team_names(&["Blue birds".into()]);
        let contest = begin(&mut app, game);
        let first = running(&mut app).singers()[0];
        sing(&mut app);
        assert!(app.contest.last.as_ref().unwrap().scores[0] > 0);
        // A normal duel first, and a medley after it.
        let round = running(&mut app).core().completed;
        running(&mut app).core_mut().rounds[round].mode = Mode::Medley;
        if let Game::TicTacToe(_) = running(&mut app) {
            // There the field decides about the mode.
            sing(&mut app);
        } else {
            sing_medley(&mut app, &[2_000, 7_000]);
        }
        for _ in 0..ENOUGH {
            if !running(&mut app).finished() {
                sing(&mut app);
            }
        }
        let game = running(&mut app);
        assert!(game.finished());
        let (places, team_ranks) = ranks(game);
        assert_eq!(places.len(), 6);
        let (rows, completed) = (game.core().standings(), game.core().completed);
        let sides: Vec<_> = (0..6).map(|place| game.core().side_of(place)).collect();
        app.leave_contest();
        let past = written(app, &file, &contest).unwrap();
        assert_eq!((past.kind, past.status), (kind, ContestStatus::Completed));
        if kind.limits().teams.is_some() {
            assert_eq!(past.teams[0].name, "Blue birds");
            assert!(past.teams[1..].iter().all(|team| team.name.is_empty()));
        } else {
            assert!(past.teams.is_empty());
        }
        let table = !matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament);
        assert_eq!(past.planned, table.then_some(2));
        assert_eq!(past.rounds.len(), completed);
        let found = past.places.iter().map(|place| place.rank.unwrap());
        assert_eq!(found.collect::<Vec<_>>(), places);
        let found: Vec<_> = past.teams.iter().map(|team| team.rank.unwrap()).collect();
        assert_eq!(found, team_ranks);
        for (side, row) in rows.iter().enumerate() {
            let own = |(place, _): &(usize, _)| sides[*place] == Some(side);
            let own = past.places.iter().enumerate().filter(own);
            let points: usize = own.map(|(_, place)| place.points).sum();
            assert_eq!(points, row.points, "{kind:?}");
        }
        for round in &past.rounds {
            let stage = round.stage;
            assert_eq!(stage.is_none(), table, "{kind:?} {stage:?}");
        }
        let duel = &past.rounds[0];
        assert_eq!((duel.number, duel.mode.as_str()), (0, "duel"));
        assert_eq!(duel.song.as_ref().unwrap().title, "Synthetic");
        assert_eq!(duel.singers[0].name, format!("Singer {first}"));
        let medley = &past.rounds[1];
        assert_eq!(medley.number, 1);
        if kind != ContestKind::TicTacToe {
            assert_eq!(medley.mode, "medley");
            assert!(medley.song.is_none());
            assert_eq!(medley.singers[1].points, 7_000);
            assert_eq!(medley.singers[1].beaten, medley.singers.len() - 1);
        }
    }
}

#[test]
fn a_full_group_tournament_keeps_all_thirty_two_places_in_the_statistics() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let tournament = Game::start(Start {
        kind: ContestKind::Tournament,
        people: (1..=32).map(|i| guest(&format!("Singer {i}"))).collect(),
        teams: Vec::new(),
        at_once: 2,
        rounds: 0,
        options: Options {
            groups: true,
            ..options(&[])
        },
        medley_songs: 0,
        seed: 2,
    })
    .unwrap();
    let id = begin(&mut app, tournament);
    for _ in 0..31 {
        sing(&mut app);
    }
    let expected = running(&mut app).ranks();
    assert_eq!(expected.len(), 32);
    app.leave_contest();
    let past = written(app, &file, &id).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    assert_eq!(past.rounds.len(), 31);
    assert_eq!(
        past.rounds[15].stage,
        Some(RoundStage::Group {
            phase: 1,
            number: 16
        })
    );
    assert_eq!(
        past.rounds[30].stage,
        Some(RoundStage::Group {
            phase: 5,
            number: 1
        })
    );
    let actual = past
        .places
        .iter()
        .filter_map(|p| p.rank)
        .collect::<Vec<_>>();
    assert_eq!(actual, expected);
}

#[test]
fn the_group_tournament_records_its_draw_and_the_final_in_the_statistics() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let options = Options {
        groups: true,
        ..options(&[])
    };
    let id = begin(&mut app, game(ContestKind::Tournament, options));
    for size in [3, 3, 2] {
        assert_eq!(running(&mut app).singers().len(), size);
        sing(&mut app);
    }
    assert!(running(&mut app).finished());
    let (places, _) = ranks(running(&mut app));
    assert_eq!(places.iter().filter(|&&rank| rank == 1).count(), 1);
    app.leave_contest();
    let past = written(app, &file, &id).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    assert_eq!(past.rounds.len(), 3);
    for (round, (phase, number)) in past.rounds.iter().zip([(1, 1), (1, 2), (2, 1)]) {
        assert_eq!(round.stage, Some(RoundStage::Group { phase, number }));
    }
    assert_eq!(
        past.places
            .iter()
            .filter_map(|p| p.rank)
            .collect::<Vec<_>>(),
        places
    );
}

/// The stage of a round is the one that the bracket and the board know.
#[test]
fn the_statistics_know_what_a_round_was_about() {
    use rsing_library::saved_contests::Stage;
    let home = tempfile::tempdir().unwrap();
    let mut app = app(&home.path().join("statistics.sqlite3"));
    for (kind, stages) in [
        (
            ContestKind::TicTacToe,
            vec![RoundStage::Field(0), RoundStage::Field(1)],
        ),
        (
            ContestKind::Tournament,
            // Two of six people have a bye.
            [
                Stage::Quarterfinal,
                Stage::Quarterfinal,
                Stage::Semifinal,
                Stage::Semifinal,
                Stage::ThirdPlace,
                Stage::Final,
            ]
            .map(|stage| RoundStage::Duel {
                stage,
                consolation: false,
            })
            .into(),
        ),
    ] {
        begin(&mut app, game(kind, options(&[])));
        for stage in stages {
            let number = running(&mut app).core().completed;
            sing(&mut app);
            let round = contest_round(running(&mut app), number).unwrap();
            assert_eq!(round.stage, Some(stage.code()));
        }
        app.leave_contest();
    }
}

/// Whoever comes and goes between the rounds is told before the next one.
#[test]
fn the_statistics_follow_the_people() {
    for kind in ContestKind::ALL {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("statistics.sqlite3");
        let mut app = app(&file);
        let contest = begin(&mut app, game(kind, options(&[])));
        sing(&mut app);
        let first = running(&mut app).core().rounds[0].singers()[0];
        let game = running(&mut app);
        game.replace(first, guest("Mia")).unwrap();
        let other = (first + 1) % 6;
        game.leave(other).unwrap();
        let team = game.kind().limits().teams.map(|_| 0);
        let joined = game.join(guest("Noah"), team).ok();
        assert_eq!(joined.is_none(), kind == ContestKind::Tournament);
        assert!(!game.finished());
        let planned = planned(game);
        sing(&mut app);
        let status = match running(&mut app).finished() {
            true => ContestStatus::Completed,
            false => ContestStatus::Aborted,
        };
        app.leave_contest();
        let past = written(app, &file, &contest).unwrap();
        assert_eq!(past.status, status, "{kind:?}");
        assert_eq!((past.planned, past.rounds.len()), (planned, 2));
        assert_eq!(past.places.len(), 6 + joined.iter().count());
        let holders = |place: usize| -> Vec<_> {
            let held = |held: &HeldPlace| (held.name.clone(), held.since, held.until);
            past.places[place].holders.iter().map(held).collect()
        };
        let old = format!("Singer {first}");
        assert_eq!(
            holders(first),
            [(old, 0, Some(1)), ("Mia".into(), 1, None)],
            "{kind:?}"
        );
        assert_eq!(holders(other), [(format!("Singer {other}"), 0, Some(1))]);
        if let Some(joined) = joined {
            assert_eq!(holders(joined), [("Noah".into(), 1, None)]);
            assert_eq!(past.places[joined].team, team);
        }
    }
}

/// A contest that goes on another day tells everything again, and nothing is there twice.
#[test]
fn a_contest_goes_on_in_the_statistics() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let contest = begin(&mut app, game(ContestKind::Teams, options(&[])));
    sing(&mut app);
    let game = running(&mut app);
    game.leave(0).unwrap();
    // As if the program had ended here, and the contest had come back from its file.
    let game = app.contest.game.take().unwrap();
    assert_eq!(begin(&mut app, game), contest);
    sing(&mut app);
    assert!(running(&mut app).finished());
    let past = written(app, &file, &contest).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    let numbers: Vec<_> = past.rounds.iter().map(|round| round.number).collect();
    assert_eq!(numbers, [0, 1]);
    assert_eq!(past.places[0].holders.len(), 1);
    assert_eq!(past.places[0].holders[0].until, Some(1));
}

#[test]
fn a_contest_that_is_left_has_no_winner() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let empty = begin(&mut app, game(ContestKind::Single, options(&[])));
    app.leave_contest();
    let left = begin(&mut app, game(ContestKind::Teams, options(&[])));
    sing(&mut app);
    app.leave_contest();
    // Also if its last page was shown before.
    let ended = begin(&mut app, game(ContestKind::League, options(&[])));
    sing(&mut app);
    running(&mut app).core_mut().end_now();
    app.leave_contest();
    assert!(app.statistics.contest.is_none());
    let past = written(app, &file, &left).unwrap();
    let store = Store::open(&file).unwrap();
    for past in [past, store.contest_past(&ended).unwrap().unwrap()] {
        assert_eq!(past.status, ContestStatus::Aborted);
        assert!(past.places.iter().all(|place| place.rank.is_none()));
        assert_eq!(past.rounds.len(), 1);
    }
    assert!(store.contest_past(&empty).unwrap().is_none(), "no song");
}

/// The table, Canti and the statistics mean the same: without a point, nobody has won.
#[test]
fn nobody_wins_a_contest_without_a_point() {
    for kind in [ContestKind::Single, ContestKind::League, ContestKind::Teams] {
        for (best, won) in [(4_900, false), (5_100, true)] {
            let home = tempfile::tempdir().unwrap();
            let file = home.path().join("statistics.sqlite3");
            let mut app = app(&file);
            let contest = begin(&mut app, game(kind, options(&[Mode::AtLeast5000])));
            assert!(!app.shows_contest_winner());
            while !running(&mut app).finished() {
                assert!(!app.shows_contest_winner());
                sing_medley(&mut app, &[best, 3_000, 2_000]);
                assert_eq!(app.game.state, AppState::Results);
                assert!(!app.shows_contest_winner());
                app.show_for(6000.);
                app.key_down(KeyCode::Enter, None);
            }
            assert_eq!(app.shows_contest_winner(), won, "{kind:?}");
            let leaders = running(&mut app).leaders();
            assert_eq!(!leaders.is_empty(), won);
            let past = written(app, &file, &contest).unwrap();
            assert_eq!(past.status, ContestStatus::Completed);
            let first = past.places.iter().filter(|place| place.rank == Some(1));
            assert_eq!(first.count() > 0, won, "{kind:?}");
        }
    }
}

/// Somebody plays without the statistics for a while, and turns them on again.
#[test]
fn a_contest_is_recorded_from_the_moment_when_it_can_be() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    app.statistics.suspended = true;
    let contest = begin(&mut app, game(ContestKind::Teams, options(&[])));
    sing(&mut app);
    assert!(app.statistics.worker.as_ref().unwrap().saved(), "nothing");
    app.statistics.suspended = false;
    sing(&mut app);
    let past = written(app, &file, &contest).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    let numbers: Vec<_> = past.rounds.iter().map(|round| round.number).collect();
    assert_eq!(numbers, [1], "it is still the second round");
}

/// The recording stops in the middle, but the end is told, also with somebody new.
#[test]
fn a_contest_ends_in_the_statistics_although_they_have_a_gap() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("statistics.sqlite3");
    let mut app = app(&file);
    let contest = begin(&mut app, game(ContestKind::Teams, options(&[])));
    sing(&mut app);
    app.statistics.suspended = true;
    running(&mut app).join(guest("Noah"), Some(1)).unwrap();
    sing(&mut app);
    app.leave_contest();
    app.statistics.suspended = false;
    let past = written(app, &file, &contest).unwrap();
    assert_eq!(past.status, ContestStatus::Completed);
    assert_eq!((past.rounds.len(), past.places.len()), (1, 7));
}

#[test]
fn every_contest_resumes_at_people_and_keeps_the_draw() {
    use rsing_library::saved_contests::{file_of, SavedContest};
    use rsing_library::saved_states::{Found, Keeper};
    use rsing_ui::party_screen::Page;
    use rsing_ui::people::Target;
    for (kind, groups) in ContestKind::ALL
        .into_iter()
        .map(|kind| (kind, false))
        .chain([(ContestKind::Tournament, true)])
    {
        let home = tempfile::tempdir().unwrap();
        let db = home.path().join("statistics.sqlite3");
        let mut app = app(&db);
        app.saved_states.keeper = Keeper::new(home.path().to_owned());
        app.game.library = crate::party::tests::library(12);
        let mut game = game(
            kind,
            Options {
                groups,
                ..options(&[])
            },
        );
        let teams = has_teams(&game);
        game.core_mut()
            .set_team_names(&["  Blue birds ".into(), " ".into()]);
        let id = begin(&mut app, game);
        prepare(running(&mut app));
        let round = running(&mut app).core().current().unwrap();
        let before = (round.song(), round.singers(), round.jokers);
        assert!(before.0.is_some());
        app.show_contest(Page::Table);
        app.begin_leave_contest();
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::KeyN, None);
        assert!(app.in_contest());
        app.begin_leave_contest();
        app.key_down(KeyCode::KeyY, None);
        assert!(app
            .saved_states
            .keeper
            .wait(std::time::Duration::from_secs(3)));
        app.follow_saved_page();
        assert_eq!(app.game.state, AppState::PartyMenu);
        let file = file_of(kind);
        assert!(home.path().join(&file).exists());
        drain(&mut app);
        // Read it from disk, including the summary on the card.
        app.saved_states.keeper = Keeper::new(home.path().to_owned());
        app.report_saved_states();
        let card = match kind {
            ContestKind::Single | ContestKind::League => Entry::Challenge,
            ContestKind::Teams => Entry::Teams,
            ContestKind::TicTacToe => Entry::TicTacToe,
            ContestKind::Tournament => Entry::Tournament,
        };
        app.open_entry(card);
        assert_eq!(app.game.state, AppState::SavedGame);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ContestBreak, "{kind:?}");
        assert_eq!(app.intermission.page.focus, Target::Go);
        assert_eq!(matches!(running(&mut app), Game::Groups(_)), groups);
        let core = running(&mut app).core();
        assert_eq!(core.id, id);
        if teams {
            assert_eq!(core.team_name(0), "Blue birds");
            assert_eq!(core.team_name(1), rsing_ui::i18n::numbered("Team {n}", 2));
            assert!(core.sides[1..].iter().all(|side| side.name.is_empty()));
        } else {
            assert!(core.sides.iter().all(|side| side.name.is_empty()));
        }
        let round = core.current().unwrap();
        assert_eq!((round.song(), round.singers(), round.jokers), before);
        app.intermission_press(Target::Name(0));
        app.intermission_press(Target::Replace);
        app.selected_person(guest("Mia"));
        assert_ne!(running(&mut app).core().name(0), "Mia");
        app.intermission_press(Target::Accept);
        assert_eq!(running(&mut app).core().name(0), "Mia");
        app.key_down(KeyCode::Enter, None);
        app.begin_leave_contest();
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Enter, None);
        assert!(running(&mut app).finished());
        assert!(running(&mut app).leaders().is_empty());
        assert!(matches!(
            app.saved_states.keeper.load::<SavedContest>(&file),
            Found::State(_)
        ));
        app.leave_contest();
        drain(&mut app);
        assert!(app
            .saved_states
            .keeper
            .wait(std::time::Duration::from_secs(3)));
        assert!(!home.path().join(&file).exists(), "{kind:?}");
    }
}
