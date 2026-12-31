use super::*;
mod contests;
mod erase;
mod lists;
mod people;
mod released;
mod released_1_4_2;
mod ultrastar;
use released::Released;
use released_1_4_2::{ModeResult, RoundResult, Tournament};
/// Dracanto 1.4.2 at work in the same file. Only it has written Challenges into
/// `tournaments`.
fn old(db: &mut Store) -> released_1_4_2::Released<'_> {
    db.cache.get_mut().clear();
    released_1_4_2::Released(&mut db.db)
}
fn start(id: &str, players: Vec<Person>) -> Start {
    Start {
        id: id.into(),
        song: rsing_format::parse_song(
            "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 One\n- 4\n* 8 4 2 Two\nE\n",
        ),
        category: "Pop".into(),
        difficulties: vec!["easy".into(); players.len()],
        parts: vec![0; players.len()],
        players,
        mode: "sing".into(),
        started: 100,
    }
}
/// The same names, sung in two voices.
fn duet(id: &str, singers: &[(&Person, u8)]) -> Start {
    Start {
        song: rsing_format::parse_song(
            "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\nP1\n: 0 4 0 One\n- 4\nP2\n: 8 4 2 Two\n- 12\nE\n",
        ),
        parts: singers.iter().map(|(_, part)| *part).collect(),
        ..start(id, singers.iter().map(|(person, _)| (*person).clone()).collect())
    }
}
/// Write a complete round.
fn sing(db: &mut Store, start: &Start, scores: &[i64]) {
    db.start(start).unwrap();
    db.finish(&finish(&start.id, scores)).unwrap();
}
fn table(db: &Store, view: View, song: &str) -> Vec<Vec<String>> {
    let page = db.query(&Query {
        view,
        song: song.into(),
        ..Default::default()
    });
    let rows = page.unwrap().rows.into_iter();
    rows.map(|row| row.cells.iter().map(Cell::text).collect())
        .collect()
}
fn finish(id: &str, scores: &[i64]) -> Finish {
    Finish {
        id: id.into(),
        ended: 110,
        status: "completed".into(),
        difficulties: vec!["easy".into(); scores.len()],
        changed: false,
        scores: scores
            .iter()
            .map(|&score| Score {
                counted: true,
                score,
                hit: 1,
                scored: 2,
                streak: 1,
            })
            .collect(),
        contest: None,
    }
}
#[test]
fn fingerprint_ignores_media_but_preserves_scoring_identity() {
    let a = start("a", vec![]).song;
    let mut b = a.clone();
    b.metadata.audio = Some("moved.mp3".into());
    b.metadata.cover = Some("new.png".into());
    b.lines[0].notes[0].text = "Changed lyric".into();
    assert_eq!(fingerprint(&a), fingerprint(&b));
    b.lines[0].notes[0].pitch += 1;
    assert_ne!(fingerprint(&a), fingerprint(&b));
    b.metadata.bpm = f64::NAN;
    assert!(fingerprint(&b).is_err());
}
#[test]
fn shared_play_counts_highscores_mixed_and_failures() {
    let mut db = Store::memory().unwrap();
    let people: Vec<_> = (0..4)
        .map(|n| Person::named(format!("Singer {n}")))
        .collect();
    let a = start("one", people.clone());
    db.start(&a).unwrap();
    db.start(&a).unwrap();
    let f = finish("one", &[9000, 9000, 7000, 0]);
    db.finish(&f).unwrap();
    db.finish(&f).unwrap();
    let mut conflict = f.clone();
    conflict.scores[0].score = 9001;
    assert!(db.finish(&conflict).is_err());
    let overview = db.query(&Query::default()).unwrap();
    assert_eq!(
        overview.summary,
        [
            ("Song plays", 1),
            ("Performances", 3),
            ("Players", 3),
            ("Songs", 1),
            ("Finished", 0),
        ]
    );
    let mut q = Query {
        view: View::Highscores,
        song: fingerprint(&a.song).unwrap(),
        difficulty: "easy".into(),
        ..Default::default()
    };
    let table = db.query(&q).unwrap();
    assert_eq!(table.total, 3);
    assert_eq!(table.rows[0].cells[0].text(), "1");
    assert_eq!(table.rows[1].cells[0].text(), "1");
    assert_eq!(table.rows[2].cells[0].text(), "3");
    db.start(&start("mixed", people.clone())).unwrap();
    let mut f = finish("mixed", &[10000; 4]);
    f.changed = true;
    db.finish(&f).unwrap();
    db.start(&start("abort", people)).unwrap();
    let mut f = finish("abort", &[10000; 4]);
    f.status = "aborted".into();
    db.finish(&f).unwrap();
    assert_eq!(db.query(&q).unwrap().rows[0].cells[2].text(), "9000");
    q.difficulty = "mixed".into();
    assert_eq!(db.query(&q).unwrap().total, 4);
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 2);
    for view in [
        View::Songs,
        View::Players,
        View::Contestants,
        View::Contests,
        View::History,
        View::Attempt,
        View::Standings,
    ] {
        db.query(&Query {
            view,
            ..Default::default()
        })
        .unwrap();
    }
}
#[test]
fn each_singer_needs_a_hundred_points_including_the_last_two_slots() {
    let mut db = Store::memory().unwrap();
    let people = crowd();
    let alex = people[0].id.as_deref().unwrap();
    let fay = people[5].id.as_deref().unwrap();
    let round = start("mixed", people.clone());
    let key = fingerprint(&round.song).unwrap();
    sing(&mut db, &round, &[99, 100, 0, 500, 99, 100]);
    sing(
        &mut db,
        &start("sixth", people.clone()),
        &[0, 1, 2, 3, 4, 200],
    );
    let overview = db.query(&Query::default()).unwrap();
    let totals: Vec<_> = overview.summary.iter().map(|(_, n)| *n).collect();
    assert_eq!(totals, [2, 4, 3, 1, 0]);
    assert_eq!(table(&db, View::History, "").len(), 4);
    assert_eq!(table(&db, View::Songs, "")[0][3..5], ["2", "4"]);
    assert_eq!(db.average(alex, 10, 1), Ok(None));
    assert_eq!(db.average(fay, 10, 2), Ok(Some(150.0)));
    assert_eq!(db.top_lists("mixed").unwrap()[0].rows.len(), 4);
    assert_eq!(db.ranking(&key).unwrap()[0][0].len(), 3);
    let history = db.song_history(Some(alex)).unwrap();
    let seen = history.get(&key).unwrap();
    assert_eq!(seen.plays, 2);
    assert_eq!(seen.own, PartRecords::default());
    assert_eq!(seen.top(0).unwrap().score, 500);
    for view in [
        View::History,
        View::Songs,
        View::PlayerScores,
        View::Players,
        View::Highscores,
    ] {
        let query = Query {
            view,
            player: alex.to_owned(),
            ..Default::default()
        };
        assert_eq!(db.query(&query).unwrap().total, 0, "{view:?}");
    }
    // A previous record stays aligned with its microphone even after writing.
    assert_eq!(db.records_before("sixth").unwrap(), [Some(500); 6]);
}

#[test]
fn low_rounds_have_no_song_statistics_and_leave_earlier_versions_alone() {
    let mut db = Store::memory().unwrap();
    let ada = Person::named("Ada".into());
    let kim = Person::guest("Kim".into());
    let key = fingerprint(&start("a", vec![]).song).unwrap();
    for status in ["completed", "aborted", "failed"] {
        db.start(&start(status, vec![ada.clone(), kim.clone()]))
            .unwrap();
        let mut end = finish(status, &[99, 0]);
        end.status = status.into();
        db.finish(&end).unwrap();
        db.finish(&end).unwrap();
        assert!(db.top_lists(status).unwrap().is_empty());
        assert!(table(&db, View::History, "").is_empty());
    }
    assert_eq!(db.song_history(None).unwrap(), SongHistory::default());
    assert_eq!(db.record_holder(&key, 0, "easy"), Ok(None));
    assert_eq!(db.leaders(&key, 3).unwrap(), Leaders::default());
    assert_eq!(db.profiles("Ada", 0).unwrap(), std::slice::from_ref(&ada));
    old(&mut db).round("older", &key, &[(&ada, 42)], 80);
    sing(&mut db, &start("later", vec![ada.clone()]), &[99]);
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((42, "Ada".into())))
    );
    assert_eq!(
        db.average(ada.id.as_deref().unwrap(), 10, 1),
        Ok(Some(42.0))
    );
    assert_eq!(db.song_history(None).unwrap().get(&key).unwrap().plays, 1);
    assert_eq!(table(&db, View::History, "").len(), 1);
}

#[test]
fn every_singer_competes_at_the_own_difficulty() {
    let mut db = Store::memory().unwrap();
    let people: Vec<_> = (0..3)
        .map(|n| Person::named(format!("Singer {n}")))
        .collect();
    let sing = |db: &mut Store, id: &str, levels: [&str; 3], scores: [i64; 3], changed: bool| {
        let levels = levels.map(String::from).to_vec();
        let mut a = start(id, people.clone());
        a.difficulties.clone_from(&levels);
        db.start(&a).unwrap();
        assert_eq!(db.records_before(id).unwrap().len(), 3);
        let mut f = finish(id, &scores);
        f.difficulties = levels;
        f.changed = changed;
        db.finish(&f).unwrap();
    };
    let levels = ["easy", "hard", "medium"];
    sing(&mut db, "one", levels, [9000, 4000, 6000], false);
    // Changed in the middle of the song: comparable with nothing.
    sing(&mut db, "two", levels, [9900, 9800, 9700], true);
    let now = start("now", people.clone());
    db.start(&now).unwrap();
    assert_eq!(db.records_before("now").unwrap(), [Some(9000); 3]);
    let mut other = start("other", people[..2].to_vec());
    other.difficulties = vec!["medium".into(), "hard".into()];
    db.start(&other).unwrap();
    let records = db.records_before("other").unwrap();
    assert_eq!(records, [Some(6000), Some(4000)]);
    for (level, name, score) in [
        ("easy", "Singer 0", "9000"),
        ("hard", "Singer 1", "4000"),
        ("medium", "Singer 2", "6000"),
    ] {
        let table = db
            .query(&Query {
                view: View::Highscores,
                song: fingerprint(&now.song).unwrap(),
                difficulty: level.into(),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(table.total, 1, "{level}");
        assert_eq!(table.rows[0].cells[1].text(), name);
        assert_eq!(table.rows[0].cells[2].text(), score);
    }
    let mut short = start("short", people);
    short.difficulties.pop();
    assert!(db.start(&short).is_err());
}
#[test]
fn an_old_challenge_counts_participation_once() {
    let mut db = Store::memory().unwrap();
    let players = vec![
        Person::named("Alex".into()),
        Person::named("Sam".into()),
        Person::named("Unused".into()),
    ];
    old(&mut db).tournament(&Tournament {
        id: "t".into(),
        started: 90,
        rounds: 2,
        players: players.clone(),
    });
    for n in 0..2 {
        let id = format!("r{n}");
        let mut a = start(&id, players[..2].to_vec());
        a.mode = "challenge".into();
        db.start(&a).unwrap();
        let round = RoundResult {
            tournament: "t".into(),
            number: n,
            players: [0, 1],
            ranks: (n == 1).then(|| vec![1, 2, 3]),
        };
        let scores = finish(&id, &[8000, 6000]).scores;
        old(&mut db).finish(&id, &scores, 110, Some(round), None);
    }
    let p = db
        .query(&Query {
            view: View::Contestants,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(p.total, 2);
    assert_eq!(p.rows[0].cells[1].text(), "1");
    assert_eq!(p.rows[0].cells[3].text(), "1");
    let standings = db
        .query(&Query {
            view: View::Standings,
            contest: "t".into(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(standings.total, 3);
    assert_eq!(standings.rows[0].cells[5].text(), "4");
    let summary = db.query(&Query::default()).unwrap().summary;
    assert_eq!((summary[0].1, summary[4]), (2, ("Finished", 1)));
}
#[test]
fn compound_columns_sort_by_their_number_and_names_ignore_case() {
    let mut db = Store::memory().unwrap();
    let people: Vec<_> = ["bea", "Cid", "Abe"]
        .map(|n| Person::named(n.into()))
        .into();
    // Abe wins 1 of 11 duels against Cid, and bea wins the only one of hers.
    old(&mut db).tournament(&Tournament {
        id: "t".into(),
        started: 90,
        rounds: 12,
        players: people.clone(),
    });
    for round in 0..12 {
        let id = format!("a{round}");
        let [first, second, scores] = if round == 11 {
            [0, 1, 0]
        } else {
            [2, 1, usize::from(round > 0)]
        };
        let mut attempt = start(&id, vec![people[first].clone(), people[second].clone()]);
        attempt.mode = "challenge".into();
        db.start(&attempt).unwrap();
        let scores = finish(&id, [&[9000, 10], &[10, 9000]][scores]).scores;
        let round = RoundResult {
            tournament: "t".into(),
            number: round,
            players: [first, second],
            ranks: (round == 11).then(|| vec![2, 1, 3]),
        };
        old(&mut db).finish(&id, &scores, 110, Some(round), None);
    }
    let names = |view, column, reverse| -> Vec<String> {
        let page = db
            .query(&Query {
                view,
                contest: "t".into(),
                sort_column: Some(column),
                reverse,
                ..Default::default()
            })
            .unwrap();
        let name = page.headers.iter().position(|h| *h == "Player").unwrap();
        page.rows.iter().map(|r| r.cells[name].text()).collect()
    };
    // Win rates: Abe 9.1 %, Cid 83.3 %, bea 100.0 %; as text "100" is the first.
    assert_eq!(names(View::Contestants, 6, false), ["Abe", "Cid", "bea"]);
    // Wins: 10 for Cid, one each for the others.
    assert_eq!(names(View::Contestants, 5, true)[0], "Cid");
    assert_eq!(names(View::Standings, 3, true)[0], "Cid");
    assert_eq!(names(View::Contestants, 0, false), ["Abe", "bea", "Cid"]);
    assert_eq!(names(View::Players, 1, true), ["Cid", "bea", "Abe"]);
}
#[test]
fn reopen_recovers_interrupted_and_excludes_second_writer() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stats.sqlite3");
    {
        let mut db = Store::open(&path).unwrap();
        db.start(&start("unfinished", vec![Person::guest("Guest".into())]))
            .unwrap();
        assert!(Store::open(&path).is_err());
    }
    let db = Store::open(&path).unwrap();
    let page = db.query(&Query::default()).unwrap();
    assert_eq!(page.rows[0].cells[5].text(), "interrupted");
    assert_eq!(page.summary[0].1, 0);
}
#[test]
fn invalid_scores_and_duplicate_profiles_rollback() {
    let mut db = Store::memory().unwrap();
    let person = Person::named("Same".into());
    assert!(db
        .start(&start("bad", vec![person.clone(), person]))
        .is_err());
    db.start(&start("valid", vec![Person::guest("Guest".into())]))
        .unwrap();
    assert!(db.finish(&finish("valid", &[10001])).is_err());
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 0);
}

#[test]
fn filters_pagination_guests_and_same_name_profiles_are_independent() {
    let mut db = Store::memory().unwrap();
    let a = Person::named("Same".into());
    let b = Person::named("Same".into());
    for i in 0..25 {
        let id = format!("a{i}");
        let mut s = start(&id, vec![if i % 2 == 0 { a.clone() } else { b.clone() }]);
        s.started = 100 + i;
        s.category = if i < 10 { "Pop" } else { "Rock" }.into();
        db.start(&s).unwrap();
        let mut f = finish(&id, &[100 + i]);
        f.ended = 200 + i;
        db.finish(&f).unwrap();
    }
    db.start(&start("guest", vec![Person::guest("Same".into())]))
        .unwrap();
    db.finish(&finish("guest", &[9999])).unwrap();
    let q = Query {
        view: View::Highscores,
        song: fingerprint(&start("", vec![]).song).unwrap(),
        ..Default::default()
    };
    let rows = db.query(&q).unwrap();
    // Two profiles have the name, so nobody knows which of them the third singer is.
    assert_eq!(rows.total, 3);
    assert_eq!(rows.rows[0].cells[1].text(), "Same");
    assert_eq!(rows.rows[0].cells[2].text(), "9999");
    assert!(rows.rows[1].cells[1].text().ends_with(" · Same"));
    assert_eq!(rows.rows[1].cells[2].text(), "124");
    // The song record counts guests, but neither the round itself nor another
    // difficulty.
    let mut now = start("now", vec![a.clone(), Person::guest("Child".into())]);
    now.difficulties[1] = "hard".into();
    db.start(&now).unwrap();
    assert_eq!(db.records_before("now").unwrap(), [Some(9999), None]);
    let mut done = finish("now", &[10_000, 10_000]);
    done.difficulties[1] = "hard".into();
    db.finish(&done).unwrap();
    assert_eq!(db.records_before("now").unwrap(), [Some(9999), None]);
    assert!(db.records_before("unknown").unwrap().is_empty());
    let holder = |difficulty: &str| db.record_holder(&q.song, 0, difficulty).unwrap();
    assert_eq!(holder("easy").map(|r| r.0), Some(10_000));
    assert_eq!(holder("hard"), Some((10_000, "Child".into())));
    assert_eq!(holder("other"), None);
    assert_eq!(db.record_holder("unknown", 0, "easy").unwrap(), None);
    db.db
        .execute("DELETE FROM performances WHERE attempt='now'", [])
        .unwrap();
    db.db
        .execute("DELETE FROM attempts WHERE id='now'", [])
        .unwrap();
    assert_eq!(
        db.record_holder(&q.song, 0, "easy").unwrap(),
        Some((9999, "Same".into()))
    );
    let q = Query {
        view: View::History,
        category: "Rock".into(),
        since: 210,
        until: 220,
        ..Default::default()
    };
    assert_eq!(db.query(&q).unwrap().total, 10);
    let q = Query {
        view: View::History,
        first: 10,
        ..Default::default()
    };
    let page = db.query(&q).unwrap();
    assert_eq!((page.first, page.rows.len()), (10, page.total - 10));
    let q = Query {
        view: View::History,
        player: a.id.unwrap(),
        ..Default::default()
    };
    assert_eq!(db.query(&q).unwrap().total, 13);
    assert_eq!(
        db.query(&Query {
            search: "' OR 1=1 --".into(),
            ..Default::default()
        })
        .unwrap()
        .total,
        0
    );
    assert_eq!(
        db.query(&Query {
            version: 999,
            ..Default::default()
        })
        .unwrap()
        .total,
        0
    );
    assert_eq!(db.profiles("Same", 0).unwrap().len(), 2);
}
#[test]
fn newer_schema_and_unknown_database_are_preserved() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("new.sqlite3");
    let db = rusqlite::Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE future(value);INSERT INTO future VALUES(42);PRAGMA user_version=99;",
    )
    .unwrap();
    drop(db);
    assert!(Store::open(&path).is_err());
    let db = rusqlite::Connection::open(&path).unwrap();
    assert_eq!(
        db.query_row("SELECT value FROM future", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        42
    );
    db.execute_batch("PRAGMA user_version=0").unwrap();
    drop(db);
    assert!(Store::open(&path).is_err());
}
#[test]
fn writer_queue_retains_failed_commands_and_retries_in_order() {
    use std::time::{Duration, Instant};
    use worker::{Worker, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stats.sqlite3");
    let mut w = Worker::open(Some(path.clone()));
    let deadline = Instant::now() + Duration::from_secs(5);
    while !w.ready {
        w.poll();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    let lock = rusqlite::Connection::open(&path).unwrap();
    lock.execute_batch("BEGIN IMMEDIATE").unwrap();
    w.enqueue(Write::Start(Box::new(start(
        "queued",
        vec![Person::guest("Guest".into())],
    ))))
    .unwrap();
    w.enqueue(Write::Finish(Box::new(finish("queued", &[5000]))))
        .unwrap();
    while w.error.is_none() {
        w.poll();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(w.pending(), 2);
    assert!(!w.can_start());
    // Results that were to be deleted meanwhile stay, now and later.
    w.enqueue(Write::Erase(Erase::All)).unwrap();
    assert_eq!(w.pending(), 3);
    w.retry();
    let mut refused = false;
    while !refused {
        let replies = w.poll();
        refused = replies
            .iter()
            .any(|r| matches!(r, worker::Reply::Erased(Err(_))));
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(w.pending(), 2);
    lock.execute_batch("ROLLBACK").unwrap();
    w.retry();
    while !w.saved() {
        w.poll();
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(
        lock.query_row(
            "SELECT count(*) FROM attempts WHERE status='completed'",
            [],
            |r| r.get::<_, i64>(0)
        )
        .unwrap(),
        1
    );
}
#[test]
fn an_invalid_record_is_reported_and_does_not_block_later_ones() {
    use std::time::{Duration, Instant};
    use worker::{Reply, Worker, Write};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stats.sqlite3");
    let mut w = Worker::open(Some(path.clone()));
    let mut damaged = start("damaged", vec![Person::guest("Guest".into())]);
    damaged.song.lines[0].notes[0].start_beat = f64::INFINITY;
    w.enqueue(Write::Start(Box::new(damaged))).unwrap();
    w.enqueue(Write::Finish(Box::new(finish("damaged", &[5000]))))
        .unwrap();
    w.enqueue(Write::Start(Box::new(start(
        "valid",
        vec![Person::guest("Guest".into())],
    ))))
    .unwrap();
    w.enqueue(Write::Finish(Box::new(finish("valid", &[6000]))))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut rejected = 0;
    while !w.saved() {
        rejected += w
            .poll()
            .iter()
            .filter(|reply| matches!(reply, Reply::Rejected(_)))
            .count();
        assert_eq!(w.error, None);
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(rejected, 2);
    let db = rusqlite::Connection::open(&path).unwrap();
    let saved: String = db
        .query_row(
            "SELECT group_concat(id) FROM attempts WHERE status='completed'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(saved, "valid");
}
#[test]
fn results_with_a_failed_microphone_do_not_count() {
    let mut db = Store::memory().unwrap();
    let people = vec![Person::named("Alex".into()), Person::named("Sam".into())];
    old(&mut db).tournament(&Tournament {
        id: "party".into(),
        started: 90,
        rounds: 1,
        players: people.clone(),
    });
    let mut round = start("round", people.clone());
    round.mode = "challenge".into();
    db.start(&round).unwrap();
    let mut result = finish("round", &[0, 7000]);
    result.scores[0].counted = false;
    let duel = RoundResult {
        tournament: "party".into(),
        number: 0,
        players: [0, 1],
        ranks: Some(vec![2, 1]),
    };
    old(&mut db).finish("round", &result.scores, 110, Some(duel), None);
    let rows = |view, contest: &str| -> Vec<Vec<String>> {
        db.query(&Query {
            view,
            contest: contest.into(),
            ..Default::default()
        })
        .unwrap()
        .rows
        .iter()
        .map(|row| row.cells.iter().map(|c| c.text()).collect())
        .collect()
    };
    let players = rows(View::Players, "");
    assert_eq!(players.len(), 1);
    assert_eq!(players[0][1], "Sam");
    let highscores = rows(View::Highscores, "");
    assert_eq!(highscores.len(), 1);
    assert_eq!(highscores[0][2], "Sam");
    let party = rows(View::Contestants, "");
    let of = |name: &str| party.iter().find(|r| r[0] == name).unwrap();
    assert_eq!(of("Alex")[5..], ["0 / 0 / 0", "0.0% (0)"]);
    assert_eq!(of("Sam")[5..], ["1 / 0 / 0", "100.0% (1)"]);
    // The tournament itself keeps the duel that was played.
    let standings = rows(View::Standings, "party");
    assert_eq!(standings[0][1], "Sam");
    assert_eq!(standings[1][3], "0 / 0 / 1");

    // Records without the mark count.
    let old = r#"{"score":1,"hit":1,"scored":2,"streak":1}"#;
    let score: Score = serde_json::from_str(old).unwrap();
    assert!(score.counted);
    assert_eq!(serde_json::to_string(&score).unwrap(), old);
}
#[test]
fn queue_saturation_keeps_all_pending_records() {
    use worker::{Worker, Write, CAPACITY};
    let mut w = Worker::open(None);
    for i in 0..CAPACITY {
        w.enqueue(Write::DeleteProfile(format!("{i}"))).unwrap();
    }
    assert!(!w.can_start());
    assert!(w.enqueue(Write::RemoveImports).is_err());
    assert_eq!(w.pending(), CAPACITY);
}

#[test]
#[ignore = "manual synthetic database benchmark: 100000 attempts / 400000 performances"]
fn benchmark_statistics() {
    let dir = tempfile::tempdir().unwrap();
    let db = Store::open(&dir.path().join("bench.sqlite3")).unwrap();
    db.db.execute_batch("BEGIN;
      INSERT INTO players SELECT 'p'||value,'Singer '||value,0 FROM json_each('[0,1,2,3]');
      INSERT INTO songs VALUES('song','Synthetic chart','Synthetic artist');
      WITH RECURSIVE n(i) AS(VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<100000)
      INSERT INTO attempts SELECT 'a'||i,'song','Synthetic chart','Synthetic artist','Pop','sing',i,i+1,'completed',1,'{}',NULL FROM n;
      INSERT INTO performances(attempt,slot,player,name,initial,final,difficulty,score)
      SELECT a.id,CAST(substr(p.id,2) AS INTEGER),p.id,p.name,'easy','easy','easy',a.started%10001 FROM attempts a CROSS JOIN players p;
      COMMIT;").unwrap();
    let profile_begin = std::time::Instant::now();
    assert_eq!(db.profiles("", 0).unwrap().len(), 4);
    eprintln!("Recent profiles: {:?}", profile_begin.elapsed());
    for (view, song, player) in [
        (View::Overview, "", ""),
        (View::Songs, "", ""),
        (View::Highscores, "", ""),
        (View::Highscores, "song", ""),
        (View::Players, "", ""),
        (View::PlayerScores, "", "p0"),
        (View::Contestants, "", ""),
        (View::Contests, "", ""),
        (View::History, "", ""),
    ] {
        let q = Query {
            view,
            song: song.into(),
            player: player.into(),
            ..Default::default()
        };
        let cold = std::time::Instant::now();
        db.query(&q).unwrap();
        eprintln!("{view:?} cold: {:?}", cold.elapsed());
        let begin = std::time::Instant::now();
        let page = db.query(&q).unwrap();
        eprintln!(
            "{view:?}: {:?}, rows={} total={}",
            begin.elapsed(),
            page.rows.len(),
            page.total
        );
    }
    db.checkpoint();
    eprintln!(
        "WAL bytes after checkpoint: {}",
        std::fs::metadata(dir.path().join("bench.sqlite3-wal"))
            .map(|m| m.len())
            .unwrap_or(0)
    );
    eprintln!(
        "Database bytes: {}",
        std::fs::metadata(dir.path().join("bench.sqlite3"))
            .unwrap()
            .len()
    );
}

#[test]
fn unicode_search_and_cache_invalidation_follow_new_results() {
    let mut db = Store::memory().unwrap();
    let person = Person::named("Änne".into());
    db.profile(&person).unwrap();
    assert_eq!(db.profiles("än", 0).unwrap().len(), 1);
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 0);
    db.start(&start("new", vec![person])).unwrap();
    db.finish(&finish("new", &[1234])).unwrap();
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 1);
    assert_eq!(
        db.query(&Query {
            search: "änne".into(),
            ..Default::default()
        })
        .unwrap()
        .total,
        1
    );
}
#[test]
fn disk_full_and_read_only_leave_existing_history_intact() {
    let mut db = Store::memory().unwrap();
    db.start(&start("good", vec![Person::guest("Guest".into())]))
        .unwrap();
    db.finish(&finish("good", &[5000])).unwrap();
    db.db.execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(db
        .start(&start("readonly", vec![Person::guest("Guest".into())]))
        .is_err());
    db.db.execute_batch("PRAGMA query_only=OFF").unwrap();
    let pages: i64 = db
        .db
        .query_row("PRAGMA page_count", [], |r| r.get(0))
        .unwrap();
    db.db
        .execute_batch(&format!("PRAGMA max_page_count={pages}"))
        .unwrap();
    let mut large = start("full", vec![Person::guest("Guest".into())]);
    large.song.metadata.title = "A".repeat(100000);
    assert!(db.start(&large).is_err());
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 1);
}

#[test]
fn phones_precede_other_profiles_across_pages_without_duplicating_known_guests() {
    let mut store = Store::memory().unwrap();
    let phones = vec!["Sam".into(), "Kim".into()];
    let known = Person::named("Sam".into());
    store.profile(&known).unwrap();
    for i in 0..15 {
        store.profile(&Person::named(format!("Other {i}"))).unwrap();
    }
    let first = store.profiles_with_phones("", 0, false, &phones).unwrap();
    assert!(first[..2].contains(&known));
    assert!(first[..2].contains(&Person::guest("Kim".into())));
    let second = store
        .profiles_with_phones("", PROFILE_PAGE_SIZE, false, &phones)
        .unwrap();
    assert_eq!(second.len() + PROFILE_PAGE_SIZE, 17);
    assert_eq!(
        store.profiles_with_phones("im", 0, false, &phones).unwrap(),
        vec![Person::guest("Kim".into())]
    );
}
#[test]
fn profiles_order_recent_sing_and_challenge_use_then_creation_with_bounded_pages() {
    let mut db = Store::memory().unwrap();
    let people: Vec<_> = (0..28)
        .map(|i| Person::named(format!("Profile {i:02}")))
        .collect();
    for (i, p) in people.iter().enumerate() {
        db.profile(p).unwrap();
        db.db
            .execute(
                "UPDATE players SET created=?1 WHERE id=?2",
                rusqlite::params![i as i64, p.id],
            )
            .unwrap();
    }
    let mut first = start("first", vec![people[0].clone()]);
    first.started = 100;
    db.start(&first).unwrap();
    old(&mut db).tournament(&Tournament {
        id: "recent-party".into(),
        started: 200,
        rounds: 2,
        players: vec![people[1].clone(), Person::guest("Guest".into())],
    });
    let mut latest = start("latest", vec![people[2].clone()]);
    latest.started = 300;
    db.start(&latest).unwrap();
    db.profile(&people[0]).unwrap(); // Selection alone does not reorder history.
    let page = db.profiles("", 0).unwrap();
    assert_eq!(page.len(), PROFILE_PAGE_SIZE + 1); // One look-ahead row.
    assert_eq!(
        page[..4].iter().map(|p| p.id.clone()).collect::<Vec<_>>(),
        [2, 1, 0, 27].map(|i| people[i].id.clone())
    );
    let second = db.profiles("", PROFILE_PAGE_SIZE).unwrap();
    assert_eq!(page[PROFILE_PAGE_SIZE].id, second[0].id);
    let last = db.profiles("", 2 * PROFILE_PAGE_SIZE).unwrap();
    assert_eq!(last.len(), 4);
    assert_eq!(db.profiles("Profile 01", 0).unwrap()[0].id, people[1].id);
}

#[test]
fn song_records_choose_one_winner_and_activity_combines_difficulties() {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let sam = Person::named("Sam".into());
    for (id, title, difficulty, scores, status, changed, ended) in [
        ("a", "Alpha", "easy", [7000, 8000], "completed", false, 110),
        ("b", "Alpha", "hard", [9000, 9000], "completed", false, 120),
        ("c", "Alpha", "easy", [9000, 7000], "completed", false, 130),
        ("d", "Alpha", "hard", [10000, 10000], "aborted", false, 140),
        ("e", "Alpha", "easy", [10000, 10000], "completed", true, 150),
        ("f", "Beta", "medium", [2000, 3000], "completed", false, 160),
    ] {
        let mut a = start(id, vec![alex.clone(), sam.clone()]);
        a.song.metadata.title = title.into();
        a.difficulties.fill(difficulty.into());
        db.start(&a).unwrap();
        let mut f = finish(id, &scores);
        f.difficulties.fill(difficulty.into());
        f.status = status.into();
        f.changed = changed;
        f.ended = ended;
        db.finish(&f).unwrap();
    }
    let q = Query {
        view: View::Highscores,
        ..Default::default()
    };
    let records = db.query(&q).unwrap();
    assert_eq!(
        records.headers,
        ["Song", "Artist", "Player", "Points", "Difficulty", "Date"]
    );
    assert_eq!(records.total, 2);
    assert_eq!(
        records.rows[0]
            .cells
            .iter()
            .map(Cell::text)
            .collect::<Vec<_>>(),
        ["Alpha", "Test", "Alex", "9000", "hard", "120"]
    );
    assert_eq!(records.rows[1].cells[0].text(), "Beta");
    let easy = db
        .query(&Query {
            difficulty: "easy".into(),
            ..q.clone()
        })
        .unwrap();
    assert_eq!(easy.total, 1);
    assert_eq!(easy.rows[0].cells[5].text(), "130");
    let mixed = db
        .query(&Query {
            difficulty: "mixed".into(),
            ..q.clone()
        })
        .unwrap();
    assert_eq!(mixed.rows[0].cells[3].text(), "10000");
    let dated = db
        .query(&Query {
            since: 110,
            until: 120,
            ..q.clone()
        })
        .unwrap();
    assert_eq!(dated.rows[0].cells[2].text(), "Sam");
    let players = db
        .query(&Query {
            view: View::Players,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(players.total, 2); // One row per profile, including mixed completions.
    assert_eq!(players.rows[0].cells[0].text(), "1");
    assert_eq!(players.rows[1].cells[0].text(), "1");
    assert_eq!(players.rows[0].cells[2].text(), "5");
    assert_eq!(players.rows[0].cells[3].text(), "2");
    let personal = db
        .query(&Query {
            view: View::PlayerScores,
            player: alex.id.clone().unwrap(),
            ..Default::default()
        })
        .unwrap();
    assert_eq!(personal.total, 4);
    let easy = personal
        .rows
        .iter()
        .find(|r| r.cells[0].text() == "easy")
        .unwrap();
    assert_eq!(easy.cells[2].text(), "2");
    assert_eq!(easy.cells[4].text(), "9000");
    assert_eq!(easy.cells[5].text(), "8000");
    let overview = db.query(&Query::default()).unwrap();
    assert_eq!(overview.highlights.len(), 3);
    assert_eq!(overview.highlights[0][0].name, "Alpha");
    assert_eq!(overview.highlights[0][0].value, 4); // Shared play, not eight performances.
    assert_eq!(overview.highlights[1][0].name, "Alex");
    assert_eq!(overview.highlights[1][0].value, 5);
    assert_eq!(overview.highlights[2][0].value, 9000);
    let mut a = start("guest-record", vec![Person::guest("Visitor".into())]);
    a.song.metadata.title = "Alpha".into();
    db.start(&a).unwrap();
    db.finish(&finish("guest-record", &[9500])).unwrap();
    let records = db.query(&q).unwrap();
    assert!(matches!(&records.rows[0].cells[2], Cell::Text(name) if name == "Visitor"));
    assert_eq!(records.rows[0].cells[3].text(), "9500");
    assert_eq!(
        db.query(&Query {
            view: View::Players,
            ..Default::default()
        })
        .unwrap()
        .total,
        3
    );
}

#[test]
fn record_pages_are_alphabetical_stable_and_filterable() {
    let mut db = Store::memory().unwrap();
    let person = Person::named("Singer".into());
    for i in (0..23).rev() {
        let id = format!("song-{i:02}");
        let mut a = start(&id, vec![person.clone()]);
        a.song.metadata.title = id.clone();
        a.category = if i % 2 == 0 { "Pop" } else { "Rock" }.into();
        db.start(&a).unwrap();
        db.finish(&finish(&id, &[5000 + i])).unwrap();
    }
    let q = Query {
        view: View::Highscores,
        ..Default::default()
    };
    for first in [0, 10, 20] {
        let p = db.query(&Query { first, ..q.clone() }).unwrap();
        assert_eq!((p.total, p.first), (23, first));
        assert_eq!(p.rows[0].cells[0].text(), format!("song-{first:02}"));
        assert_eq!(p.rows.len(), 23 - first);
    }
    assert_eq!(
        db.query(&Query {
            category: "Pop".into(),
            ..q.clone()
        })
        .unwrap()
        .total,
        12
    );
    assert_eq!(
        db.query(&Query {
            search: "song-22".into(),
            ..q.clone()
        })
        .unwrap()
        .total,
        1
    );
    assert_eq!(
        db.query(&Query {
            version: 99,
            ..q.clone()
        })
        .unwrap()
        .total,
        0
    );
    let reversed = db.query(&Query { reverse: true, ..q }).unwrap();
    assert_eq!(reversed.rows[0].cells[0].text(), "song-22");
}

#[test]
fn deleting_profile_preserves_history_and_never_reuses_identity() {
    let mut db = Store::memory().unwrap();
    let person = Person::named("Alex".into());
    db.start(&start("kept", vec![person.clone()])).unwrap();
    db.finish(&finish("kept", &[8765])).unwrap();
    let before = db.query(&Query::default()).unwrap();
    let id = person.id.clone().unwrap();
    db.delete_profile(&id).unwrap();
    db.delete_profile(&id).unwrap();
    assert!(db.profiles("", 0).unwrap().is_empty());
    assert_eq!(
        db.profiles_including_deleted("", 0, true).unwrap()[0].id,
        person.id
    );
    assert_eq!(db.query(&Query::default()).unwrap().summary, before.summary);
    let records = db
        .query(&Query {
            view: View::Highscores,
            ..Default::default()
        })
        .unwrap();
    assert_eq!(records.rows[0].cells[2].text(), "Alex");
    assert_eq!(records.rows[0].cells[3].text(), "8765");
    assert!(db.profile(&person).is_err());
    assert!(db.start(&start("reuse", vec![person.clone()])).is_err());
    let replacement = Person::named("Alex".into());
    db.profile(&replacement).unwrap();
    assert_ne!(replacement.id, person.id);
    assert_eq!(db.profiles("", 0).unwrap().len(), 1);
    assert_eq!(
        db.deleted_selections(&[id.clone(), replacement.id.unwrap()])
            .unwrap(),
        vec![id]
    );
    db.db.execute_batch("PRAGMA query_only=ON").unwrap();
    assert!(db.delete_profile("unknown").is_err());
    assert_eq!(db.profiles("", 0).unwrap().len(), 1);
}

/// The copies that a migration left in the folder of a database.
fn copies(folder: &std::path::Path, kind: &str) -> Vec<std::path::PathBuf> {
    let entries = std::fs::read_dir(folder).unwrap().flatten();
    entries
        .map(|e| e.path())
        .filter(|path| path.to_string_lossy().contains(kind))
        .filter(|path| path.extension().is_some_and(|e| e == "sqlite3"))
        .collect()
}
/// Names and definitions of all columns, table by table.
fn columns(db: &rusqlite::Connection) -> Vec<String> {
    let mut statement = db
        .prepare(
            "SELECT m.name||' '||c.name||' '||c.type||' '||c.\"notnull\"||' '||coalesce(c.dflt_value,'')
             FROM sqlite_master m JOIN pragma_table_info(m.name) c WHERE m.type='table' ORDER BY m.name,c.cid",
        )
        .unwrap();
    let rows = statement.query_map([], |r| r.get(0)).unwrap();
    rows.collect::<rusqlite::Result<_>>().unwrap()
}

#[test]
fn a_file_of_schema_one_is_copied_once_and_gets_everything_new() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let person = Person::named("Saved".into());
    let key = fingerprint(&start("x", vec![]).song).unwrap();
    Released::create(&path).round("saved", &key, "sing", &[(&person, 8000)]);
    rusqlite::Connection::open(&path)
        .unwrap()
        .execute_batch("DROP TABLE deleted_profiles; PRAGMA user_version=1;")
        .unwrap();
    let mut db = Store::open(&path).unwrap();
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 1);
    let version = |db: &rusqlite::Connection| {
        db.query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
            .unwrap()
    };
    assert_eq!(version(&db.db), 2);
    assert_eq!(columns(&db.db), columns(&Store::memory().unwrap().db));
    assert!(copies(dir.path(), "before-parts-").is_empty());
    let backups = copies(dir.path(), "before-v2-");
    assert_eq!(backups.len(), 1);
    let backup = rusqlite::Connection::open(&backups[0]).unwrap();
    assert_eq!(version(&backup), 1);
    assert_eq!(
        backup
            .query_row("SELECT score FROM performances", [], |r| r.get::<_, i64>(0))
            .unwrap(),
        8000
    );
    db.delete_profile(person.id.as_ref().unwrap()).unwrap();
    drop(db);
    let db = Store::open(&path).unwrap();
    assert!(db.profiles("", 0).unwrap().is_empty());
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 1);
}

#[test]
fn a_file_of_version_one_zero_gets_parts_after_one_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone()]);
    let key = fingerprint(&solo.song).unwrap();
    Released::create(&path).round("old", &key, "sing", &[(&alex, 7000)]);
    let old = columns(&rusqlite::Connection::open(&path).unwrap());

    let mut db = Store::open(&path).unwrap();
    assert_eq!(columns(&db.db), columns(&Store::memory().unwrap().db));
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((7000, "Alex".into())))
    );
    let backups = copies(dir.path(), "before-parts-");
    assert_eq!(backups.len(), 1);
    let backup = rusqlite::Connection::open(&backups[0]).unwrap();
    assert_eq!(columns(&backup), old);
    let score = backup.query_row("SELECT score FROM performances", [], |r| r.get(0));
    assert_eq!(score, Ok(7000));

    // The two programs take turns. Neither copies nor converts again.
    sing(&mut db, &solo, &[7100]);
    sing(&mut db, &duet("duet", &[(&alex, 1), (&sam, 2)]), &[1, 2]);
    drop(db);
    Released::open(&path).round("later", &key, "sing", &[(&sam, 7200)]);
    let db = Store::open(&path).unwrap();
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((7200, "Sam".into())))
    );
    assert_eq!(copies(dir.path(), "before-").len(), 1);
}

/// Six people, the last two of whom only the second table can hold.
fn crowd() -> Vec<Person> {
    ["Alex", "Bo", "Cleo", "Dana", "Eli", "Fay"]
        .map(|name| Person::named(name.into()))
        .to_vec()
}

#[test]
fn players_five_and_six_count_like_the_others() {
    let mut db = Store::memory().unwrap();
    let mut people = crowd();
    let round = start("six", people.clone());
    let key = fingerprint(&round.song).unwrap();
    sing(&mut db, &round, &[1000, 2000, 3000, 4000, 5000, 9000]);
    let slots = |table: &str| -> i64 {
        let count = format!("SELECT count(*) FROM {table}");
        db.db.query_row(&count, [], |r| r.get(0)).unwrap()
    };
    assert_eq!((slots("performances"), slots("more_performances")), (4, 2));

    // Records, the song list and the overview.
    let fay = people[5].id.clone().unwrap();
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((9000, "Fay".into())))
    );
    let history = db.song_history(Some(&fay)).unwrap();
    let past = history.get(&key).unwrap();
    assert_eq!(past.plays, 1);
    assert_eq!(past.top(0).unwrap().name, "Fay");
    assert_eq!(past.own[0][0].as_ref().unwrap().score, 9000);
    let overview = db.query(&Query::default()).unwrap();
    let counts: Vec<i64> = overview.summary.iter().map(|(_, n)| *n).collect();
    assert_eq!(counts, [1, 6, 6, 1, 0]);
    assert_eq!(overview.highlights[2][0].detail, "Fay");
    // The lists of the best results.
    let top = db.top_lists("six").unwrap();
    assert_eq!((top.len(), top[0].rows.len()), (1, 6));
    assert_eq!((&*top[0].rows[0].name, top[0].rows[0].score), ("Fay", 9000));
    let best = &db.leaders(&key, 3).unwrap()[0];
    assert_eq!((&*best[0].name, best[0].score), ("Fay", 9000));
    assert_eq!((&*best[1].name, best[1].score), ("Eli", 5000));
    // Every table with players.
    assert_eq!(table(&db, View::Players, "").len(), 6);
    assert_eq!(table(&db, View::History, "").len(), 6);
    assert_eq!(table(&db, View::Songs, "")[0][3..5], ["1", "6"]);
    let ranks = table(&db, View::Highscores, &key);
    assert_eq!(ranks[0][..3], ["1", "Fay", "9000"]);
    assert_eq!(ranks[5][..3], ["6", "Alex", "1000"]);
    let scores = db.query(&Query {
        view: View::PlayerScores,
        player: fay.clone(),
        ..Default::default()
    });
    assert_eq!(scores.unwrap().rows[0].cells[4].text(), "9000");

    // Whoever sang last is offered first, and the next round knows the record.
    people.rotate_left(4);
    let mut next = start("next", people[..5].to_vec());
    next.started = 200;
    db.start(&next).unwrap();
    assert_eq!(db.records_before("next").unwrap(), [Some(9000); 5]);
    db.finish(&finish("next", &[100, 200, 300, 400, 9500]))
        .unwrap();
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((9500, "Cleo".into())))
    );
    let mut alone = start("alone", vec![Person::named("Gil".into())]);
    alone.started = 150;
    sing(&mut db, &alone, &[100]);
    let offered = db.profiles("", 0).unwrap();
    let latest: Vec<_> = offered[5..].iter().map(|p| p.name.as_str()).collect();
    assert_eq!(latest, ["Gil", "Dana"], "after the five of the last round");

    // A deleted profile keeps its results.
    db.delete_profile(&fay).unwrap();
    assert!(!db.profiles("", 0).unwrap().iter().any(|p| p.name == "Fay"));
    assert_eq!(db.query(&Query::default()).unwrap().summary[1].1, 12);
    assert!(db.start(&start("reuse", crowd_with(&people[1]))).is_err());
}
/// Five new people and somebody who is not.
fn crowd_with(last: &Person) -> Vec<Person> {
    let mut people = crowd();
    people[5] = last.clone();
    people
}

#[test]
fn a_round_of_six_is_written_completely_or_not_at_all() {
    let mut db = Store::memory().unwrap();
    let people = crowd();
    let nobody = Vec::new();
    let seven = [people.clone(), vec![Person::guest("Seven".into())]].concat();
    for (id, players) in [("none", nobody), ("seven", seven)] {
        assert!(db.start(&start(id, players)).is_err(), "{id}");
    }
    // The same profile in both tables.
    let twice = [people[..5].to_vec(), vec![people[0].clone()]].concat();
    assert!(matches!(
        db.start(&start("twice", twice)),
        Err(WriteError::Rejected(_))
    ));
    let guests = vec![Person::guest("Guest".into()); 6];
    db.start(&start("guests", guests)).unwrap();
    assert!(db.finish(&finish("guests", &[1; 4])).is_err());
    assert!(db
        .finish(&finish("guests", &[1, 1, 1, 1, 1, 10001]))
        .is_err());
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 0);
    db.finish(&finish("guests", &[100; 6])).unwrap();
    assert_eq!(db.query(&Query::default()).unwrap().summary[1].1, 6);
}

#[test]
fn results_of_six_follow_an_edited_chart() {
    let mut db = Store::memory().unwrap();
    let people = crowd();
    let parts = [1, 2, 1, 2, 1, 2];
    let singers: Vec<_> = people.iter().zip(parts).collect();
    let both = duet("six", &singers);
    let old = fingerprint(&both.song).unwrap();
    sing(&mut db, &both, &[1000, 2000, 3000, 4000, 8000, 9000]);
    let holder = |db: &Store, part| db.record_holder(&old, part, "easy").unwrap().unwrap();
    assert_eq!(holder(&db, 1), (8000, "Eli".into()));
    assert_eq!(holder(&db, 2), (9000, "Fay".into()));
    db.move_song(&edit(&old, "v1:solo", Conversion::DuetToSolo))
        .unwrap();
    assert_eq!(
        db.record_holder("v1:solo", 0, "easy"),
        Ok(Some((8000, "Eli".into())))
    );
    let history = db.song_history(None).unwrap();
    assert_eq!(history.get("v1:solo").unwrap().top(0).unwrap().score, 8000);
}

#[test]
fn a_file_of_version_one_one_gets_room_for_six_after_one_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let people = crowd();
    let solo = start("solo", people[..4].to_vec());
    let key = fingerprint(&solo.song).unwrap();
    sing(
        &mut Store::open(&path).unwrap(),
        &solo,
        &[100, 200, 300, 7000],
    );
    let file = rusqlite::Connection::open(&path).unwrap();
    file.execute_batch("DROP TABLE more_performances").unwrap();
    drop(file);

    let mut db = Store::open(&path).unwrap();
    assert_eq!(columns(&db.db), columns(&Store::memory().unwrap().db));
    assert_eq!(copies(dir.path(), "before-six-players-").len(), 1);
    let six = start("six", people.clone());
    sing(&mut db, &six, &[100, 200, 300, 400, 500, 9000]);
    drop(db);

    // 1.0 finds the first four, and nothing of this round is in its way.
    let released = Released::open(&path);
    released.assert_all_statements_fit();
    assert_eq!(released.record_holder(&key), (7000, "Dana".into()));
    assert_eq!(released.records_before("six"), [Some(7000); 4]);
    released.round("later", &key, "sing", &[(&people[5], 8000)]);
    released.delete_profile(people[4].id.as_ref().unwrap());
    drop(released);

    let db = Store::open(&path).unwrap();
    assert_eq!(copies(dir.path(), "before-").len(), 1);
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((9000, "Fay".into())))
    );
    assert_eq!(db.records_before("later").unwrap(), [Some(9000)]);
    assert_eq!(db.query(&Query::default()).unwrap().summary[1].1, 11);
}

#[test]
fn a_failed_migration_changes_nothing_and_leaves_no_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let alex = Person::named("Alex".into());
    let key = fingerprint(&start("x", vec![]).song).unwrap();
    Released::create(&path).round("old", &key, "sing", &[(&alex, 7000)]);
    let other = rusqlite::Connection::open(&path).unwrap();
    let old = columns(&other);
    // Once before the copy, because another program writes, and once after it:
    // the last step finds a table that must not be there.
    for (trouble, end) in [
        ("BEGIN IMMEDIATE", "ROLLBACK"),
        (
            "CREATE TABLE dissolved_duets(id)",
            "DROP TABLE dissolved_duets",
        ),
    ] {
        other.execute_batch(trouble).unwrap();
        for _ in 0..2 {
            assert!(Store::open(&path).is_err(), "{trouble}");
            assert!(copies(dir.path(), "before-").is_empty(), "{trouble}");
        }
        other.execute_batch(end).unwrap();
        assert_eq!(columns(&other), old, "{trouble}");
        let released = Released::open(&path);
        released.assert_all_statements_fit();
        assert_eq!(released.record_holder(&key), (7000, "Alex".into()));
    }
    let db = Store::open(&path).unwrap();
    assert_eq!(
        db.record_holder(&key, 0, "easy"),
        Ok(Some((7000, "Alex".into())))
    );
    assert_eq!(copies(dir.path(), "before-parts-").len(), 1);
}

#[test]
fn version_one_zero_reads_and_writes_the_current_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone()]);
    let both = duet("duet", &[(&alex, 1), (&sam, 2)]);
    let (solo_key, duet_key) = (
        fingerprint(&solo.song).unwrap(),
        fingerprint(&both.song).unwrap(),
    );
    let mut db = Store::open(&path).unwrap();
    sing(&mut db, &solo, &[7000]);
    sing(&mut db, &both, &[6000, 9000]);
    let gone = duet("gone", &[(&sam, 2)]);
    sing(&mut db, &gone, &[100]);
    // Also a file in which a duet became a solo song.
    db.move_song(&SongMove {
        old: duet_key.clone(),
        new: "v1:dissolved".into(),
        title: "Dissolved".into(),
        artist: "Test".into(),
        conversion: Conversion::DuetToSolo,
        chart: "gone.txt".into(),
        shared: false,
    })
    .unwrap();
    sing(
        &mut db,
        &duet("again", &[(&alex, 1), (&sam, 2)]),
        &[6100, 9100],
    );
    drop(db);

    let released = Released::open(&path);
    released.assert_all_statements_fit();
    assert_eq!(released.profiles(), 2);
    assert_eq!(released.record_holder(&solo_key), (7000, "Alex".into()));
    // It knows no parts: the better one is the record of the song.
    assert_eq!(released.record_holder(&duet_key), (9100, "Sam".into()));
    released.round(
        "one-zero",
        &solo_key,
        "sing",
        &[(&sam, 8000), (&alex, 7500)],
    );
    assert_eq!(released.records_before("one-zero"), [Some(7000); 2]);
    let party = Tournament {
        id: "party".into(),
        started: 100,
        rounds: 1,
        players: vec![alex.clone(), sam.clone(), Person::named("Kim".into())],
    };
    released.tournament(&party, &solo_key);
    assert_eq!(released.profiles(), 3);
    released.delete_profile(party.players[2].id.as_ref().unwrap());
    assert_eq!(released.profiles(), 2);
    // Three songs: solo, duet and dissolved duet. Ten results in six rounds.
    let (best, [songs, records, _, players, .., history, _, _, _, _, _]) = released.rows();
    assert_eq!((best, songs, records, players, history), (3, 3, 3, 2, 10));
    drop(released);

    // Everything is there afterwards, and results of 1.0 belong to solo songs.
    let db = Store::open(&path).unwrap();
    assert!(copies(dir.path(), "before-").is_empty());
    let parts = |attempt: &str| -> Vec<u8> {
        let mut parts = db
            .db
            .prepare("SELECT part FROM performances WHERE attempt=?1 ORDER BY slot")
            .unwrap();
        let rows = parts.query_map([attempt], |r| r.get(0)).unwrap();
        rows.collect::<rusqlite::Result<_>>().unwrap()
    };
    assert_eq!((parts("one-zero"), parts("duel")), (vec![0, 0], vec![0, 0]));
    assert_eq!((parts("again"), parts("duet")), (vec![1, 2], vec![0, 2]));
    assert_eq!(
        db.record_holder(&solo_key, 0, "easy"),
        Ok(Some((8000, "Sam".into())))
    );
    assert_eq!(table(&db, View::Contestants, "").len(), 2);
}

#[test]
fn records_belong_to_a_part() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let kim = Person::guest("Kim".into());
    let key = fingerprint(&duet("x", &[]).song).unwrap();
    sing(&mut db, &duet("a", &[(&alex, 1), (&sam, 2)]), &[6000, 9000]);
    sing(&mut db, &duet("b", &[(&alex, 2), (&kim, 1)]), &[5000, 8000]);
    // Everybody meets the record of the own part.
    db.start(&duet("c", &[(&sam, 1), (&alex, 2), (&kim, 1)]))
        .unwrap();
    assert_eq!(
        db.records_before("c"),
        Ok(vec![Some(8000), Some(9000), Some(8000)])
    );
    assert_eq!(
        db.record_holder(&key, 1, "easy"),
        Ok(Some((8000, "Kim".into())))
    );
    assert_eq!(
        db.record_holder(&key, 2, "easy"),
        Ok(Some((9000, "Sam".into())))
    );
    assert_eq!(db.record_holder(&key, 0, "easy"), Ok(None));
    assert_eq!(db.record_holder(&key, 1, "hard"), Ok(None));

    let history = db.song_history(alex.id.as_deref()).unwrap();
    let past = history.get(&key).unwrap();
    let result = |name: &str, score, part| {
        Some(BestResult {
            name: name.into(),
            score,
            part,
        })
    };
    assert_eq!(past.plays, 2);
    assert_eq!(past.best[0], [None, None, None]);
    assert_eq!(past.best[1][0], result("Kim", 8000, 1));
    assert_eq!(past.best[2][0], result("Sam", 9000, 2));
    assert_eq!(past.own[1][0], result("Alex", 6000, 1));
    assert_eq!(past.own[2][0], result("Alex", 5000, 2));
    assert_eq!(past.top(0), past.best[2][0].as_ref());
    assert_eq!((past.top(1), past.top(9)), (None, None));
}

#[test]
fn both_record_tables_name_the_part_only_where_a_duet_is_listed() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone(), sam.clone()]);
    let both = duet("a", &[(&alex, 1), (&sam, 2)]);
    let key = |start: &Start| fingerprint(&start.song).unwrap();
    sing(&mut db, &solo, &[7000, 6000]);
    let headers = |db: &Store, song: String| {
        let view = View::Highscores;
        let q = Query {
            view,
            song,
            ..Default::default()
        };
        db.query(&q).unwrap().headers
    };
    assert!(!headers(&db, String::new()).contains(&"Part"));
    assert!(!headers(&db, key(&solo)).contains(&"Part"));

    sing(&mut db, &both, &[6000, 9000]);
    sing(&mut db, &duet("b", &[(&alex, 1), (&sam, 1)]), &[5000, 6500]);
    assert_eq!(headers(&db, String::new())[6..], ["Part"]);
    assert_eq!(headers(&db, key(&both))[7..], ["Part"]);
    assert!(!headers(&db, key(&solo)).contains(&"Part"));
    // One record per song and part, a solo song with an empty cell.
    let records = table(&db, View::Highscores, "");
    let columns = |rows: &[Vec<String>], [a, b, c]: [usize; 3]| -> Vec<String> {
        rows.iter()
            .map(|r| format!("{} {} {}", r[a], r[b], r[c]))
            .collect()
    };
    assert_eq!(
        columns(&records, [2, 3, 6]),
        ["Alex 7000 —", "Sam 6500 1", "Sam 9000 2"]
    );
    // Every singer once per part, with a ranking for each part.
    let song = table(&db, View::Highscores, &key(&both));
    assert_eq!(
        columns(&song, [1, 2, 7]),
        ["Sam 6500 1", "Alex 6000 1", "Sam 9000 2"]
    );
    let ranks: Vec<_> = song.iter().map(|row| row[0].as_str()).collect();
    assert_eq!(ranks, ["1", "2", "1"]);
    // A guest is marked in the same column as before.
    let kim = Person::guest("Kim".into());
    sing(&mut db, &duet("c", &[(&kim, 2)]), &[9500]);
    let page = db
        .query(&Query {
            view: View::Highscores,
            sort_column: Some(6),
            reverse: true,
            ..Default::default()
        })
        .unwrap();
    assert!(matches!(&page.rows[0].cells[2], Cell::Text(name) if name == "Kim"));
}

#[test]
fn the_history_names_the_part_only_where_a_duet_is_listed() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone(), sam.clone()]);
    let both = duet("both", &[(&alex, 2), (&sam, 1)]);
    let page = |db: &Store, view: View, attempt: &str| {
        let q = Query {
            view,
            attempt: attempt.into(),
            ..Default::default()
        };
        db.query(&q).unwrap()
    };
    sing(&mut db, &solo, &[7000, 6000]);
    let before = page(&db, View::History, "");
    assert_eq!(before.headers.last(), Some(&"Date"));
    assert_eq!(before.rows[0].cells.len(), before.headers.len());
    assert!(!before.names_parts());

    sing(&mut db, &both, &[5000, 9000]);
    let shown = |view, attempt: &str| {
        let page = page(&db, view, attempt);
        assert!(page.names_parts());
        let row = |row: &Row| [0, 2, 7].map(|i| row.cells[i].text()).join(" ");
        let mut rows: Vec<_> = page.rows.iter().map(row).collect();
        rows.sort();
        rows
    };
    let parts = ["Alex 5000 2", "Sam 9000 1"];
    assert_eq!(shown(View::Attempt, "both"), parts);
    let all = shown(View::History, "");
    assert_eq!(
        all,
        ["Alex 5000 2", "Alex 7000 —", "Sam 6000 —", "Sam 9000 1"]
    );
    // One round of a solo song needs no column for it.
    assert!(!page(&db, View::Attempt, "solo").names_parts());
    // The best result of the overview belongs to a part, too.
    let highest = |db: &Store| page(db, View::Overview, "").highlights[2][0].clone();
    assert_eq!((highest(&db).value, highest(&db).part), (9000, 1));
    let another = start("another", vec![alex.clone()]);
    sing(&mut db, &another, &[9500]);
    assert_eq!((highest(&db).value, highest(&db).part), (9500, 0));
}

#[test]
fn a_round_with_impossible_parts_is_rejected() {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let mut round = duet("a", &[(&alex, 1)]);
    for parts in [vec![], vec![0], vec![3], vec![1, 2]] {
        round.parts = parts;
        assert!(matches!(db.start(&round), Err(WriteError::Rejected(_))));
    }
    // One voice, cut out as a solo song, has a key that no chart has.
    round.parts = vec![2];
    let voice = std::mem::take(&mut round.song.p2_lines);
    round.song.p1_lines.clear();
    round.song.lines = voice;
    assert!(matches!(db.start(&round), Err(WriteError::Rejected(_))));
    assert_eq!(db.query(&Query::default()).unwrap().summary[1].1, 0);
}

fn edit(old: &str, new: &str, conversion: Conversion) -> SongMove {
    SongMove {
        old: old.into(),
        new: new.into(),
        title: "Edited".into(),
        artist: "Test".into(),
        conversion,
        chart: "edited.txt".into(),
        shared: false,
    }
}

#[test]
fn results_follow_an_edited_chart() {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let solo = start("solo", vec![alex.clone()]);
    let old = fingerprint(&solo.song).unwrap();
    sing(&mut db, &solo, &[7000]);
    let mut other = start("other", vec![alex.clone()]);
    other.song.metadata.title = "Untouched".into();
    sing(&mut db, &other, &[4000]);
    // Fill the cache, which must not outlive the move.
    assert_eq!(table(&db, View::Highscores, "")[0][0], "Synthetic");

    let step = edit(&old, "v1:new", Conversion::Same);
    db.move_song(&step).unwrap();
    db.move_song(&step).unwrap();
    let records = table(&db, View::Highscores, "");
    assert_eq!(records.len(), 2);
    assert_eq!(records[0][..4], ["Edited", "Test", "Alex", "7000"]);
    let history = db.song_history(None).unwrap();
    assert_eq!(history.get(&old), None);
    assert_eq!(history.get("v1:new").unwrap().plays, 1);
    assert_eq!(history.get("v1:new").unwrap().top(0).unwrap().score, 7000);
    // The chart that was really sung is still known.
    let payload: String = db
        .db
        .query_row(
            "SELECT start_payload FROM attempts WHERE id='solo'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(payload.contains(&old));

    // Results of an equal chart that was there before are joined.
    sing(&mut db, &start("late", vec![alex]), &[7500]);
    db.move_song(&step).unwrap();
    assert_eq!(
        db.song_history(None).unwrap().get("v1:new").unwrap().plays,
        2
    );
    // Nothing to do, and nothing that could be right.
    db.move_song(&edit("v1:never-sung", "v1:x", Conversion::DuetToSolo))
        .unwrap();
    db.move_song(&edit("v1:new", "v1:new", Conversion::Same))
        .unwrap();
    for (old, new, conversion) in [
        ("", "v1:x", Conversion::Same),
        ("v1:new", "", Conversion::Same),
        ("v1:new", "v1:new", Conversion::SoloToDuet),
    ] {
        let refused = db.move_song(&edit(old, new, conversion));
        assert!(matches!(refused, Err(WriteError::Rejected(_))));
    }
}

#[test]
fn a_conversion_moves_part_one_and_leaves_part_two_in_the_history() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone()]);
    let key = fingerprint(&solo.song).unwrap();
    sing(&mut db, &solo, &[7000]);
    let holders = |db: &Store, song: &str| {
        [0, 1, 2].map(|part| {
            let holder = db.record_holder(song, part, "easy").unwrap();
            holder.map(|(score, _)| score)
        })
    };
    // A solo song becomes a duet: its results are those of part 1.
    let both = duet("both", &[(&alex, 1), (&sam, 2)]);
    let duet_key = fingerprint(&both.song).unwrap();
    db.move_song(&edit(&key, &duet_key, Conversion::SoloToDuet))
        .unwrap();
    assert_eq!(holders(&db, &duet_key), [None, Some(7000), None]);
    sing(&mut db, &both, &[6000, 9000]);
    assert_eq!(holders(&db, &duet_key), [None, Some(7000), Some(9000)]);
    // The tile leads to the table of records, so it must show one of them.
    let highest = |db: &Store| db.query(&Query::default()).unwrap().highlights[2][0].value;
    assert_eq!(highest(&db), 9000);

    // And a solo song again, which is edited once more.
    db.move_song(&edit(&duet_key, &key, Conversion::DuetToSolo))
        .unwrap();
    db.move_song(&edit(&key, "v1:later", Conversion::Same))
        .unwrap();
    let past = db.song_history(sam.id.as_deref()).unwrap();
    let past = past.get("v1:later").unwrap();
    assert_eq!(past.plays, 2, "the rounds stay, whoever sang what");
    assert_eq!(past.top(0).unwrap().score, 7000);
    assert!(past.best[2].iter().chain(&past.own[2]).all(Option::is_none));
    for song in ["", "v1:later"] {
        let records = table(&db, View::Highscores, song);
        assert_eq!(records.len(), 1, "{records:?}");
        assert!(records[0].contains(&"7000".into()));
        assert!(!records[0].contains(&"Sam".into()));
    }
    assert_eq!(highest(&db), 7000);
    let history = table(&db, View::History, "v1:later");
    let mut parts: Vec<_> = history.iter().map(|row| (&*row[2], &*row[7])).collect();
    parts.sort_unstable();
    // The column tells why the best result is no record any more.
    assert_eq!(parts, [("6000", "—"), ("7000", "—"), ("9000", "2")]);
    // Personal statistics keep the round, too.
    assert_eq!(table(&db, View::Players, "").len(), 2);

    // Undone in the editor, part 2 has its record back.
    db.move_song(&edit("v1:later", &duet_key, Conversion::SoloToDuet))
        .unwrap();
    assert_eq!(holders(&db, &duet_key), [None, Some(7000), Some(9000)]);
    assert_eq!(table(&db, View::Highscores, "").len(), 2);
}

/// A folder may hold a song and its duet. Who dissolves the duet makes the same
/// chart of it as the song, and the results of both have one key for a while.
#[test]
fn results_leave_a_shared_chart_only_with_the_one_that_brought_them() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone()]);
    let both = duet("both", &[(&alex, 1), (&sam, 2)]);
    let (key, duet_key) = (
        fingerprint(&solo.song).unwrap(),
        fingerprint(&both.song).unwrap(),
    );
    sing(&mut db, &solo, &[3000]);
    sing(&mut db, &both, &[7000, 8000]);
    let before = db.song_history(None).unwrap();
    let shared = |old: &str, new: &str, conversion| SongMove {
        shared: true,
        ..edit(old, new, conversion)
    };
    let dissolve = edit(&duet_key, &key, Conversion::DuetToSolo);
    let undo = shared(&key, &duet_key, Conversion::SoloToDuet);
    // Undone at once, or after another edit. A write may be repeated.
    for steps in [
        vec![dissolve.clone(), undo.clone(), undo.clone()],
        vec![
            dissolve.clone(),
            shared(&key, "v1:x", Conversion::Same),
            edit("v1:x", &key, Conversion::Same),
            undo.clone(),
        ],
    ] {
        for step in &steps {
            db.move_song(step).unwrap();
        }
        assert_eq!(db.song_history(None).unwrap(), before);
    }
    // The other file has brought nothing: the results stay where they are.
    db.move_song(&dissolve).unwrap();
    db.move_song(&SongMove {
        chart: "other.txt".into(),
        ..undo.clone()
    })
    .unwrap();
    let joined = db.song_history(None).unwrap();
    assert_eq!(joined.get(&duet_key), None);
    assert_eq!(joined.get(&key).unwrap().plays, 2);
    // Only the database can take them apart.
    let mut memory = joined.clone();
    memory.move_song(&undo);
    assert_eq!(memory, joined);
}

/// The song list shows what is in memory until the database has answered.
#[test]
fn the_history_in_memory_changes_like_the_database() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("solo", vec![alex.clone()]);
    let both = duet("both", &[(&alex, 1), (&sam, 2)]);
    let (key, duet_key) = (
        fingerprint(&solo.song).unwrap(),
        fingerprint(&both.song).unwrap(),
    );
    sing(&mut db, &solo, &[7000]);
    let own = sam.id.as_deref();
    let mut memory = db.song_history(own).unwrap();
    let step = |db: &mut Store, memory: &mut SongHistory, old: &str, new: &str, conversion| {
        let change = edit(old, new, conversion);
        db.move_song(&change).unwrap();
        memory.move_song(&change);
        assert_eq!(*memory, db.song_history(own).unwrap(), "{conversion:?}");
    };
    step(
        &mut db,
        &mut memory,
        &key,
        &duet_key,
        Conversion::SoloToDuet,
    );
    sing(&mut db, &both, &[6000, 9000]);
    memory = db.song_history(own).unwrap();
    assert_eq!(memory.get(&duet_key).unwrap().top(0).unwrap().score, 9000);
    step(&mut db, &mut memory, &duet_key, "v1:x", Conversion::Same);
    step(&mut db, &mut memory, "v1:x", &key, Conversion::DuetToSolo);
    assert_eq!(memory.get(&key).unwrap().top(0).unwrap().score, 7000);
    // Two pasts can be joined only by the database.
    let before = memory.clone();
    memory.insert("v1:y".into(), SongPast::default());
    memory.move_song(&edit(&key, "v1:y", Conversion::Same));
    assert_eq!(memory.get(&key), before.get(&key));
}

#[test]
fn a_dissolved_duet_without_results_of_part_one_has_no_record() {
    let mut db = Store::memory().unwrap();
    let sam = Person::named("Sam".into());
    let second = duet("second", &[(&sam, 2)]);
    sing(&mut db, &second, &[9000]);
    let key = fingerprint(&second.song).unwrap();
    db.move_song(&edit(&key, "v1:solo", Conversion::DuetToSolo))
        .unwrap();
    assert!(table(&db, View::Highscores, "").is_empty());
    let history = db.song_history(None).unwrap();
    assert_eq!(history.get("v1:solo").unwrap().top(0), None);
    assert_eq!(table(&db, View::History, "").len(), 1);
}

#[test]
fn a_failed_move_changes_nothing() {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let solo = start("solo", vec![alex]);
    let key = fingerprint(&solo.song).unwrap();
    sing(&mut db, &solo, &[7000]);
    db.db
        .execute_batch(
            "CREATE TEMP TRIGGER full BEFORE UPDATE ON attempts BEGIN SELECT RAISE(ABORT,'full'); END",
        )
        .unwrap();
    let step = edit(&key, "v1:new", Conversion::SoloToDuet);
    assert!(db.move_song(&step).is_err());
    // The parts were changed before the failure and are back.
    assert!(db.record_holder(&key, 0, "easy").unwrap().is_some());
    db.db.execute_batch("DROP TRIGGER full").unwrap();
    db.move_song(&step).unwrap();
    assert!(db.record_holder("v1:new", 1, "easy").unwrap().is_some());
}

#[test]
fn the_move_is_made_from_the_entries_before_and_after_an_edit() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.mp3"), b"fake").unwrap();
    let path = dir.path().join("song.txt");
    let entry = |notes: &str| {
        let head = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#AUDIO:a.mp3\n";
        std::fs::write(&path, format!("{head}{notes}E\n")).unwrap();
        crate::read_song_entry(&path, "Pop").unwrap()
    };
    let solo = entry(": 0 4 0 One\n");
    let words = entry(": 0 4 0 Two\n");
    let moved = entry(": 0 5 0 One\n");
    let duet = entry("P1\n: 0 4 0 One\nP2\n: 8 4 0 Two\n");
    let conversion = |old: &crate::SongIndexEntry, new| {
        SongMove::between(&old.facts, new).map(|step| step.conversion)
    };
    assert_eq!(conversion(&solo, &words), None, "the key is the same");
    assert_eq!(conversion(&solo, &moved), Some(Conversion::Same));
    assert_eq!(conversion(&solo, &duet), Some(Conversion::SoloToDuet));
    assert_eq!(conversion(&duet, &moved), Some(Conversion::DuetToSolo));
    let step = SongMove::between(&solo.facts, &moved).unwrap();
    assert_eq!((&step.old, &step.new), (&solo.facts.key, &moved.facts.key));
    assert_eq!((&*step.title, &*step.artist), ("Synthetic", "Test"));
    assert_eq!(SongMove::between(&Default::default(), &solo), None);
}

#[test]
fn the_worker_moves_results_in_the_order_of_the_writes() {
    let alex = Person::named("Alex".into());
    let solo = start("solo", vec![alex.clone()]);
    let key = fingerprint(&solo.song).unwrap();
    let mut worker = worker::Worker::open(None);
    for write in [
        worker::Write::Start(Box::new(solo)),
        worker::Write::Finish(Box::new(finish("solo", &[7000]))),
        worker::Write::MoveSong(edit(&key, "v1:duet", Conversion::SoloToDuet)),
    ] {
        worker.enqueue(write).unwrap();
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let mut holders = Vec::new();
    while holders.is_empty() {
        for reply in worker.poll() {
            match reply {
                worker::Reply::Holders(1, result) => holders = result.unwrap(),
                worker::Reply::Error(e) | worker::Reply::Rejected(e) => panic!("{e}"),
                _ => {}
            }
        }
        if worker.saved() {
            let song = "v1:duet".into();
            let of = [2, 1].map(|part| (part, "easy".into())).into();
            worker.read(1, worker::Read::Holders { song, of });
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // The answers follow the questions: nobody has sung part 2.
    assert_eq!(holders, [None, Some((7000, "Alex".into()))]);
}

#[test]
fn worker_reports_deleted_saved_selections_before_becoming_ready() {
    use std::time::{Duration, Instant};
    use worker::{Reply, Worker};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let person = Person::named("Retired".into());
    let id = person.id.clone().unwrap();
    {
        let mut db = Store::open(&path).unwrap();
        db.profile(&person).unwrap();
        db.delete_profile(&id).unwrap();
    }
    let mut worker = Worker::open_with_selections(Some(path), vec![id.clone()]);
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut cleared = false;
    while !worker.ready {
        for reply in worker.poll() {
            match reply {
                Reply::DeletedProfiles(ids) => {
                    assert_eq!(ids, vec![id.clone()]);
                    cleared = true;
                }
                Reply::Ready => assert!(cleared),
                Reply::Error(error) => panic!("{error}"),
                _ => {}
            }
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(cleared);
}

#[test]
fn stored_rounds_of_the_removed_lyric_scoring_stay_readable_and_separate() {
    let mut db = Store::memory().unwrap();
    for (id, score) in [("classic", 9000), ("lyrics", 9500)] {
        db.start(&start(id, vec![Person::named("Singer".into())]))
            .unwrap();
        db.finish(&finish(id, &[score])).unwrap();
    }
    db.db
        .execute("UPDATE attempts SET version=2 WHERE id='lyrics'", [])
        .unwrap();
    let mut q = Query {
        view: View::Highscores,
        difficulty: "easy".into(),
        ..Default::default()
    };
    for version in [SCORING_VERSION, LATEST_SCORING_VERSION] {
        q.version = version;
        assert_eq!(db.query(&q).unwrap().total, 1, "version {version}");
    }
}

#[test]
fn song_history_counts_rounds_and_keeps_the_best_per_difficulty() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let key = fingerprint(&start("x", vec![]).song).unwrap();
    assert_eq!(db.song_history(None).unwrap(), SongHistory::default());

    db.start(&start("one", vec![alex.clone(), sam.clone()]))
        .unwrap();
    db.finish(&finish("one", &[7000, 6000])).unwrap();
    db.start(&start(
        "two",
        vec![sam.clone(), Person::guest("Kim".into())],
    ))
    .unwrap();
    db.finish(&finish("two", &[6500, 8000])).unwrap();
    // A changed difficulty, an aborted round and a dead microphone leave no score.
    db.start(&start("mixed", vec![sam.clone()])).unwrap();
    let mut mixed = finish("mixed", &[9900]);
    mixed.changed = true;
    db.finish(&mixed).unwrap();
    db.start(&start("aborted", vec![sam.clone()])).unwrap();
    let mut aborted = finish("aborted", &[9800]);
    aborted.status = "aborted".into();
    db.finish(&aborted).unwrap();
    db.start(&start("silent", vec![sam.clone()])).unwrap();
    let mut silent = finish("silent", &[9700]);
    silent.scores[0].counted = false;
    db.finish(&silent).unwrap();

    let history = db.song_history(sam.id.as_deref()).unwrap();
    let past = history.get(&key).unwrap();
    assert_eq!(past.plays, 4);
    let best = past.best[0][0].as_ref().unwrap();
    assert_eq!(
        (best.name.as_str(), best.score, best.part),
        ("Kim", 8000, 0)
    );
    assert_eq!(past.own[0][0].as_ref().unwrap().score, 6500);
    assert_eq!((&past.best[0][1], &past.own[0][2]), (&None, &None));
    // A guest has no history of their own.
    let guest = db.song_history(None).unwrap();
    assert_eq!(guest.get(&key).unwrap().own, PartRecords::default());
    assert_eq!(guest.get(&key).unwrap().best, past.best);
}

#[test]
fn everybody_leads_a_song_with_one_result_only() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let kim = Person::guest("Kim".into());
    let key = fingerprint(&start("x", vec![]).song).unwrap();
    assert_eq!(db.leaders(&key, 3).unwrap(), Leaders::default());
    for (id, singers, scores) in [
        ("one", [&alex, &sam], [9000, 6000]),
        ("two", [&alex, &kim], [8000, 7000]),
        ("three", [&alex, &kim], [8500, 6500]),
    ] {
        let start = start(id, singers.map(Clone::clone).to_vec());
        sing(&mut db, &start, &scores);
    }
    let names = |count: usize| -> Vec<(String, i64)> {
        let [easy, medium, hard] = db.leaders(&key, count).unwrap();
        assert!(medium.is_empty() && hard.is_empty());
        easy.into_iter().map(|r| (r.name, r.score)).collect()
    };
    let told = |list: &[(&str, i64)]| -> Vec<(String, i64)> {
        list.iter()
            .map(|(name, s)| (name.to_string(), *s))
            .collect()
    };
    // Guests have no profile, so the name tells them apart.
    let expected = told(&[("Alex", 9000), ("Kim", 7000), ("Sam", 6000)]);
    assert_eq!(names(3), expected);
    assert_eq!(names(1), expected[..1]);
    assert_eq!(db.leaders("v1:other", 3).unwrap(), Leaders::default());
}

#[test]
fn a_ranking_lists_every_singer_once_per_part_and_difficulty() {
    let mut db = Store::memory().unwrap();
    let (alex, sam) = (Person::named("Alex".into()), Person::named("Sam".into()));
    let solo = start("one", vec![alex.clone(), sam.clone()]);
    let key = fingerprint(&solo.song).unwrap();
    assert_eq!(db.ranking(&key).unwrap(), Ranking::default());
    sing(&mut db, &solo, &[9000, 6000]);
    let again = start("two", vec![alex.clone(), Person::guest("Kim".into())]);
    sing(&mut db, &again, &[8000, 7000]);
    let told = |list: &[Ranked]| -> Vec<(String, i64)> {
        list.iter().map(|r| (r.name.clone(), r.score)).collect()
    };
    let list = |entries: &[(&str, i64)]| -> Vec<(String, i64)> {
        let own = |(name, score): &(&str, i64)| (name.to_string(), *score);
        entries.iter().map(own).collect()
    };
    let ranking = db.ranking(&key).unwrap();
    let expected = list(&[("Alex", 9000), ("Kim", 7000), ("Sam", 6000)]);
    assert_eq!(told(&ranking[0][0]), expected);
    assert!(ranking[0][0].iter().all(|r| r.sung > 0));
    let others = ranking.iter().flatten().skip(1);
    assert!(others.into_iter().all(Vec::is_empty));

    // In a duet a singer can lead one part and be second in the other.
    let first = duet("a", &[(&alex, 1), (&sam, 2)]);
    let second = duet("b", &[(&sam, 1), (&alex, 2)]);
    sing(&mut db, &first, &[5000, 4000]);
    sing(&mut db, &second, &[5500, 3000]);
    let ranking = db.ranking(&fingerprint(&first.song).unwrap()).unwrap();
    assert!(ranking[0].iter().all(Vec::is_empty));
    assert_eq!(told(&ranking[1][0]), list(&[("Sam", 5500), ("Alex", 5000)]));
    assert_eq!(told(&ranking[2][0]), list(&[("Sam", 4000), ("Alex", 3000)]));
}

#[test]
fn reads_of_different_kinds_do_not_drop_each_other() {
    let mut worker = worker::Worker::open(None);
    // Asked before the database is even open, so nothing is answered in between.
    worker.read(1, worker::Read::Songs(None));
    worker.read(
        2,
        worker::Read::Profiles(String::new(), 0, false, Vec::new()),
    );
    worker.read(3, worker::Read::Profiles("a".into(), 0, false, Vec::new()));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    let (mut songs, mut profiles) = (Vec::new(), Vec::new());
    while (songs.is_empty() || !profiles.contains(&3)) && std::time::Instant::now() < deadline {
        for reply in worker.poll() {
            match reply {
                worker::Reply::Songs(id, result) => songs.push((id, result.is_ok())),
                worker::Reply::Profiles(id, _) => profiles.push(id),
                _ => {}
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert_eq!(songs, [(1, true)]);
    assert!(profiles.contains(&3));
}

#[test]
fn the_rule_of_a_mode_decides_a_round_and_never_gives_a_record() {
    let mut db = Store::memory().unwrap();
    let players = vec![Person::named("Alex".into()), Person::named("Sam".into())];
    old(&mut db).tournament(&Tournament {
        id: "t".into(),
        started: 90,
        rounds: 3,
        players: players.clone(),
    });
    // The lower score wins, then nobody, then both.
    for (n, won) in [[false, true], [false, false], [true, true]]
        .into_iter()
        .enumerate()
    {
        let id = format!("r{n}");
        let mut a = start(&id, players.clone());
        a.mode = "challenge".into();
        db.start(&a).unwrap();
        let mut scores = finish(&id, &[9_000, 5_000]).scores;
        for score in &mut scores {
            score.counted = false;
        }
        let by_mode = ModeResult {
            contest: "challenge",
            mode: "at-least-7500",
            points: vec![9_000, 5_000],
            won: won.to_vec(),
        };
        let round = RoundResult {
            tournament: "t".into(),
            number: n,
            players: [0, 1],
            ranks: (n == 2).then(|| vec![2, 1]),
        };
        old(&mut db).finish(&id, &scores, 110, Some(round), Some(by_mode));
    }
    let standings = db.query(&Query {
        view: View::Standings,
        contest: "t".into(),
        ..Default::default()
    });
    let rows = standings.unwrap().rows;
    assert_eq!(rows[0].cells[1].text(), "Sam");
    assert_eq!(rows[0].cells[3].text(), "1 / 1 / 1");
    assert_eq!(rows[1].cells[3].text(), "0 / 1 / 2");
    let party = table(&db, View::Contestants, "");
    assert!(party.iter().any(|row| row.iter().any(|c| c == "1 / 1 / 1")));
    assert!(table(&db, View::Highscores, "").is_empty(), "no records");
    // The song was sung all the same, here as in the list of the songs.
    let songs = table(&db, View::Songs, "");
    assert_eq!((songs[0][3].as_str(), songs[0][4].as_str()), ("3", "0"));
    let overview = db.query(&Query::default()).unwrap();
    assert_eq!(
        overview.summary[..2],
        [("Song plays", 3), ("Performances", 0)]
    );
    assert_eq!(overview.highlights[0][0].value, 3);
    let key = fingerprint(&start("a", vec![]).song).unwrap();
    let history = db.song_history(None).unwrap();
    assert_eq!(history.get(&key).unwrap().plays, 3);
    assert_eq!(db.average(players[0].id.as_ref().unwrap(), 10, 1), Ok(None));
    // A medley at the end changes the ranks once more.
    old(&mut db).ranks("t", &[1, 2]);
    let ranks = table_of_standings(&db);
    assert_eq!(ranks, [["1", "Alex"], ["2", "Sam"]]);
}
fn table_of_standings(db: &Store) -> Vec<[String; 2]> {
    let page = db.query(&Query {
        view: View::Standings,
        contest: "t".into(),
        ..Default::default()
    });
    let rows = page.unwrap().rows.into_iter();
    rows.map(|row| [row.cells[0].text(), row.cells[1].text()])
        .collect()
}
#[test]
fn the_state_of_a_contest_is_found_by_its_code() {
    for status in ContestStatus::ALL {
        assert_eq!(ContestStatus::from_code(status.code()), Some(status));
    }
    assert_eq!(ContestStatus::from_code("interrupted"), None);
}
#[test]
fn a_normal_round_is_written_as_before() {
    let text = serde_json::to_string(&finish("a", &[1])).unwrap();
    assert!(!text.contains("contest"));
    assert_eq!(
        serde_json::from_str::<Finish>(&text).unwrap(),
        finish("a", &[1])
    );
}
#[test]
fn the_average_needs_enough_of_the_latest_results() {
    let mut db = Store::memory().unwrap();
    let person = Person::named("Alex".into());
    let id = person.id.clone().unwrap();
    for n in 0..12 {
        let attempt = format!("a{n:02}");
        db.start(&start(&attempt, vec![person.clone()])).unwrap();
        let mut f = finish(&attempt, &[if n < 2 { 10_000 } else { 4_000 + n }]);
        f.ended = 200 + n;
        // One whose microphone failed does not count.
        f.scores[0].counted = n != 5;
        db.finish(&f).unwrap();
        let average = db.average(&id, 10, 4).unwrap();
        assert_eq!(average.is_some(), n >= 3, "after {} results", n + 1);
    }
    // 1 to 11 without 5 are the latest ten.
    let sum: i64 = 10_000
        + [2, 3, 4, 6, 7, 8, 9, 10, 11]
            .map(|n| 4_000 + n)
            .iter()
            .sum::<i64>();
    assert_eq!(db.average(&id, 10, 4), Ok(Some(sum as f64 / 10.0)));
    assert_eq!(db.average("unknown", 10, 4), Ok(None));
}
#[test]
fn the_average_knows_the_places_five_and_six() {
    let mut db = Store::memory().unwrap();
    let mut people = crowd();
    let fay = people[5].id.clone().unwrap();
    // Twice in the last place, then twice in the first one.
    for (n, score) in [9_000, 8_000, 3_000, 2_000].into_iter().enumerate() {
        if n == 2 {
            people.swap(0, 5);
        }
        let attempt = format!("a{n}");
        db.start(&start(&attempt, people.clone())).unwrap();
        let mut scores = [1_000; 6];
        scores[if n < 2 { 5 } else { 0 }] = score;
        let mut f = finish(&attempt, &scores);
        f.ended = 200 + n as i64;
        db.finish(&f).unwrap();
    }
    assert_eq!(db.average(&fay, 10, 4), Ok(Some(5_500.0)));
    // The latest ones count, in whatever table they are.
    assert_eq!(db.average(&fay, 3, 3), Ok(Some(13_000.0 / 3.0)));
}
#[test]
fn dracanto_1_0_goes_on_with_a_file_that_knows_modes() {
    let folder = std::env::temp_dir().join(format!("rsing-contest-{}", new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("statistics.sqlite3");
    drop(Store::open(&path).unwrap());
    let db = rusqlite::Connection::open(&path).unwrap();
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 2, "1.0 refuses a higher one");
    // It inserts by position, so no table that it knows may get a column.
    for (table, columns) in [
        ("attempts", 12),
        ("tournament_rounds", 7),
        ("tournament_players", 5),
    ] {
        let count = "SELECT count(*) FROM pragma_table_info(?1)";
        let count: i64 = db.query_row(count, [table], |r| r.get(0)).unwrap();
        assert_eq!(count, columns, "{table}");
    }
    drop(db);
    drop(Store::open(&path).unwrap());
    std::fs::remove_dir_all(folder).unwrap();
}
#[test]
fn the_charts_follow_the_results_and_the_singer() {
    let mut db = Store::memory().unwrap();
    let people = vec![Person::named("Ann".into()), Person::named("Bo".into())];
    let noon = 1_773_144_000; // 2026-03-10, far from midnight in every country with songs.
    for (i, scores) in [[4_200, 10_000], [6_100, 800], [6_900, 0]]
        .iter()
        .enumerate()
    {
        let id = format!("r{i}");
        db.start(&start(&id, people.clone())).unwrap();
        let mut end = finish(&id, scores);
        end.ended = noon + i as i64 * 86_400;
        db.finish(&end).unwrap();
    }
    let overview = db.query(&Query::default()).unwrap();
    let days = &overview.charts.activity;
    let results: Vec<_> = days.iter().map(|day| day.results.here).collect();
    assert_eq!(results, [0, 0, 0, 0, 2, 2, 1]);
    let points = overview.charts.points.map(|share| share.here);
    assert_eq!(
        points,
        [1, 0, 0, 0, 1, 0, 2, 0, 0, 1],
        "10,000 is in the last"
    );
    assert!(overview.charts.progress.is_empty());

    let played = |view| {
        let query = Query {
            view,
            ..Default::default()
        };
        db.query(&query).unwrap().charts.most_played
    };
    assert_eq!((played(View::Songs), played(View::Players)), (3, 3));
    let ann = Query {
        view: View::History,
        player: people[0].id.clone().unwrap(),
        ..Default::default()
    };
    let progress = db.query(&ann).unwrap().charts.progress;
    let points: Vec<_> = progress.iter().map(|(_, points)| *points).collect();
    assert_eq!(points, [4_200, 6_100, 6_900], "oldest first");
}
