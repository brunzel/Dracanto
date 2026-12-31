//! Deleting results: only what was meant, and never without a copy.

use super::*;
use crate::stats::worker::{Read, Reply, Worker, Write};
use rusqlite::Connection;
use std::time::{Duration, Instant};

/// Noon of two days, so that no time zone moves a result to another one.
const MONDAY: i64 = 1_768_219_200;
const TUESDAY: i64 = MONDAY + 86_400;

fn sing_at(db: &mut Store, start: &Start, scores: &[i64], ended: i64) {
    let start = Start {
        started: ended - 200,
        ..start.clone()
    };
    db.start(&start).unwrap();
    let mut end = finish(&start.id, scores);
    end.ended = ended;
    db.finish(&end).unwrap();
}

/// A result from UltraStar; without a key of a song it waits for one.
fn import(db: &Store, name: &str, score: i64, song: Option<&str>, ended: i64) {
    let sql = "INSERT INTO imported_scores VALUES
        ('Test','Synthetic',0,'easy',?1,?2,?3,0,?4,0,NULL,?3,?3)";
    let values = rusqlite::params![name, score, ended, song];
    db.db.execute(sql, values).unwrap();
}

/// All results as "round/place name points", those of UltraStar at the end.
fn all(db: &Store) -> Vec<String> {
    let sql = "SELECT attempt||'/'||slot||' '||name||' '||coalesce(score,'-') FROM performances
        UNION ALL SELECT attempt||'/'||slot||' '||name||' '||coalesce(score,'-') FROM more_performances
        UNION ALL SELECT '#'||name||' '||score FROM imported_scores ORDER BY 1";
    let mut statement = db.db.prepare(sql).unwrap();
    let rows = statement.query_map([], |r| r.get(0)).unwrap();
    rows.collect::<rusqlite::Result<_>>().unwrap()
}

pub(super) fn number(db: &Store, sql: &str) -> i64 {
    db.db.query_row(sql, [], |r| r.get(0)).unwrap()
}

/// Nothing points to something that is gone, and nothing is left over.
pub(super) fn assert_tidy(db: &Store) {
    let broken = "SELECT count(*) FROM pragma_foreign_key_check";
    assert_eq!(number(db, broken), 0);
    let empty = "SELECT count(*) FROM attempts WHERE id NOT IN (SELECT attempt FROM performances
        UNION SELECT attempt FROM more_performances)";
    assert_eq!(number(db, empty), 0);
    let lost = "SELECT count(*) FROM contest_results c WHERE NOT EXISTS(
        SELECT 1 FROM performances p WHERE p.attempt=c.attempt AND p.slot=c.slot)";
    assert_eq!(number(db, lost), 0);
    // What a contest got of somebody goes with their result, and the round with the last one.
    let lost = "SELECT count(*) FROM contest_singers s JOIN contest_rounds r USING(contest,number)
        WHERE r.attempt IS NOT NULL AND (r.attempt,s.slot) NOT IN (
         SELECT attempt,slot FROM performances UNION ALL SELECT attempt,slot FROM more_performances)";
    assert_eq!(number(db, lost), 0);
    let empty = "SELECT count(*) FROM contest_rounds
        WHERE (contest,number) NOT IN (SELECT contest,number FROM contest_singers)";
    assert_eq!(number(db, empty), 0);
    let closed = "SELECT count(*) FROM contests WHERE status IN ('completed','aborted')
        AND id NOT IN (SELECT contest FROM contest_rounds)";
    assert_eq!(number(db, closed), 0);
}

fn round(id: &str, slot: usize) -> Erase {
    Erase::Result(ResultId::Sung {
        attempt: id.into(),
        slot,
    })
}

/// Two days, two songs, a profile, a guest and UltraStar.
fn example() -> (Store, Person, [String; 2]) {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let two = vec![alex.clone(), Person::guest("Kim".into())];
    let solo = start("a", two.clone());
    let both = duet("b", &[(&alex, 1), (&two[1], 2)]);
    let keys = [&solo, &both].map(|start| fingerprint(&start.song).unwrap());
    sing_at(&mut db, &solo, &[5000, 6000], MONDAY);
    sing_at(&mut db, &both, &[7000, 8000], TUESDAY);
    import(&db, "Alex", 4000, Some(&keys[0]), MONDAY);
    import(&db, "Bo", 3000, None, TUESDAY);
    // Without a date.
    import(&db, "Bo", 2000, Some(&keys[0]), 0);
    (db, alex, keys)
}

#[test]
fn empty_slots_go_with_the_song_without_inflating_the_result_count() {
    let mut db = Store::memory().unwrap();
    let people = crowd();
    let round = start("mixed", people.clone());
    let key = fingerprint(&round.song).unwrap();
    sing_at(&mut db, &round, &[99, 100, 0, 0, 99, 100], MONDAY);
    sing_at(&mut db, &start("low", people), &[0; 6], TUESDAY);
    let subject = Subject {
        song: key.clone(),
        ..Default::default()
    };
    let song = Erase::Song(key);
    let choices = db.erasable(&subject).unwrap().choices;
    assert_eq!(choices, [(song.clone(), 2), (Erase::All, 2)]);
    assert_eq!(db.erase(&song), Ok(2));
    assert!(all(&db).is_empty());
    assert_eq!(number(&db, "SELECT count(*) FROM attempts"), 0);
    assert_tidy(&db);
}

#[test]
fn every_choice_deletes_exactly_what_it_counts() {
    let (db, alex, [solo, both]) = example();
    let singer = alex.id.clone().unwrap();
    let row = Subject {
        result: Some(ResultId::Sung {
            attempt: "a".into(),
            slot: 0,
        }),
        ..Default::default()
    };
    let found = db.erasable(&row).unwrap();
    assert_eq!(
        (found.singer.as_str(), found.song.as_str()),
        ("Alex", "Synthetic")
    );
    assert_eq!(found.sung, MONDAY);
    let day = match &found.choices[1].0 {
        Erase::Day(day) => day.clone(),
        other => panic!("{other:?}"),
    };
    let expected = [
        (round("a", 0), 1),
        (Erase::Day(day), 3),
        (Erase::Song(solo.clone()), 4),
        (Erase::Singer(singer.clone()), 3),
        (Erase::All, 7),
    ];
    assert_eq!(found.choices, expected);

    let left = [
        vec![
            "#Alex 4000",
            "#Bo 2000",
            "#Bo 3000",
            "a/1 Kim 6000",
            "b/0 Alex 7000",
            "b/1 Kim 8000",
        ],
        vec!["#Bo 2000", "#Bo 3000", "b/0 Alex 7000", "b/1 Kim 8000"],
        vec!["#Bo 3000", "b/0 Alex 7000", "b/1 Kim 8000"],
        vec!["#Bo 2000", "#Bo 3000", "a/1 Kim 6000", "b/1 Kim 8000"],
        vec![],
    ];
    for ((what, count), left) in expected.iter().zip(left) {
        let (mut db, known, keys) = example();
        // The profile is another one every time.
        let what = match what {
            Erase::Singer(_) => Erase::Singer(known.id.clone().unwrap()),
            what => what.clone(),
        };
        assert_eq!(db.erase(&what), Ok(*count), "{what:?}");
        assert_eq!(all(&db), left, "{what:?}");
        assert_tidy(&db);
        assert_eq!(db.erase(&what), Ok(0), "{what:?}");
        // The profile stays, and everything can be sung again.
        assert_eq!(db.profiles("", 0).unwrap(), std::slice::from_ref(&known));
        let again = start("again", vec![known.clone()]);
        sing_at(&mut db, &again, &[100], TUESDAY);
        assert!(db.record_holder(&keys[0], 0, "easy").unwrap().is_some());
        assert_eq!(keys, [solo.clone(), both.clone()]);
    }
}

#[test]
fn a_row_offers_only_what_fits() {
    let (mut db, alex, [solo, _]) = example();
    let choices = |db: &Store, about: &Subject| -> Vec<Erase> {
        let found = db.erasable(about).unwrap();
        found.choices.into_iter().map(|(what, _)| what).collect()
    };
    let song = Subject {
        song: solo.clone(),
        ..Default::default()
    };
    assert_eq!(choices(&db, &song), [Erase::Song(solo.clone()), Erase::All]);
    assert_eq!(choices(&db, &Subject::default()), [Erase::All]);
    // Without a date there is no day.
    let line = "SELECT rowid FROM imported_scores WHERE ended=0";
    let undated = Subject {
        result: Some(ResultId::Imported(number(&db, line))),
        ..Default::default()
    };
    let kinds = choices(&db, &undated);
    assert!(!kinds.iter().any(|what| matches!(what, Erase::Day(_))));
    assert_eq!(kinds.len(), 4);
    // Somebody whose results are gone already.
    db.erase(&Erase::Singer(alex.id.clone().unwrap())).unwrap();
    let gone = Subject {
        singer: alex.id.unwrap(),
        ..Default::default()
    };
    assert_eq!(choices(&db, &gone), [Erase::All]);
    db.erase(&Erase::All).unwrap();
    assert!(choices(&db, &gone).is_empty());
}

/// Every row knows its result, whichever page shows it.
#[test]
fn the_rows_of_all_pages_lead_to_their_results() {
    let (db, alex, [solo, _]) = example();
    let read = |view: View, song: &str| {
        let query = Query {
            view,
            song: song.into(),
            ..Default::default()
        };
        db.query(&query).unwrap().rows
    };
    for (view, song) in [
        (View::Highscores, ""),
        (View::Highscores, solo.as_str()),
        (View::Imported, ""),
        (View::History, solo.as_str()),
    ] {
        let rows = read(view, song);
        assert!(rows.len() > 1, "{view:?}");
        for row in rows {
            let found = db.erasable(&row.about).unwrap();
            let (what, count) = &found.choices[0];
            assert_eq!(
                (what, *count),
                (&Erase::Result(row.about.result.clone().unwrap()), 1)
            );
            assert!(row
                .cells
                .iter()
                .any(|cell| cell.text().ends_with(&found.singer)));
            // The points of the row are those of the result.
            let (kind, points) = match row.about.result.unwrap() {
                ResultId::Imported(line) => {
                    let sql = format!("SELECT score FROM imported_scores WHERE rowid={line}");
                    ("imported", number(&db, &sql))
                }
                ResultId::Sung { attempt, slot } => {
                    let sql = format!(
                        "SELECT score FROM performances WHERE attempt='{attempt}' AND slot={slot}"
                    );
                    ("sung", number(&db, &sql))
                }
            };
            let points = points.to_string();
            assert!(
                row.cells.iter().any(|cell| cell.text() == points),
                "{kind} {view:?}"
            );
        }
    }
    // Three charts: the song, its duet and one that only UltraStar knows.
    let songs = read(View::Songs, "");
    assert_eq!(songs.len(), 3);
    for row in &songs {
        assert_eq!(
            (&row.about.result, row.about.song.is_empty()),
            (&None, false)
        );
        assert!(matches!(
            &db.erasable(&row.about).unwrap().choices[0].0,
            Erase::Song(_)
        ));
    }
    let unknown = songs.iter().find(|row| row.key.is_empty()).unwrap();
    assert_eq!(unknown.about.song, "test / synthetic");
    for view in [View::Players, View::Averages] {
        let rows = read(view, "");
        assert!(rows
            .iter()
            .any(|row| Some(&row.about.singer) == alex.id.as_ref()));
        assert!(rows.iter().all(|row| !row.about.singer.is_empty()));
    }
}

#[test]
fn a_round_forgets_only_the_deleted_singers() {
    let mut db = Store::memory().unwrap();
    let crowd: Vec<_> = (0..6)
        .map(|n| Person::named(format!("Singer {n}")))
        .collect();
    sing_at(
        &mut db,
        &start("six", crowd.clone()),
        &[1111, 2222, 3333, 4444, 5555, 6666],
        MONDAY,
    );
    for slot in [1, 5] {
        assert_eq!(db.erase(&round("six", slot)), Ok(1));
    }
    assert_eq!(all(&db).len(), 4);
    let sql = "SELECT start_payload||finish_payload FROM attempts";
    let kept: String = db.db.query_row(sql, [], |r| r.get(0)).unwrap();
    for (slot, person) in crowd.iter().enumerate() {
        let known = ![1, 5].contains(&slot);
        let points = ((slot + 1) * 1111).to_string();
        let id = person.id.as_ref().unwrap();
        for text in [&person.name, id, &points] {
            assert_eq!(kept.contains(text.as_str()), known, "{text}");
        }
    }
    // The others still have their places.
    assert_eq!(all(&db)[1], "six/2 Singer 2 3333");
    db.start(&start("rule", crowd[..2].to_vec())).unwrap();
    let by_mode = ModeResult {
        contest: "party",
        mode: "duel",
        points: vec![77_001, 77_002],
        won: vec![false, true],
    };
    let scores = finish("rule", &[4100, 4200]).scores;
    old(&mut db).finish("rule", &scores, 110, None, Some(by_mode));
    assert_eq!(db.erase(&round("rule", 1)), Ok(1));
    let kept = "SELECT finish_payload FROM attempts WHERE id='rule'";
    let kept: String = db.db.query_row(kept, [], |r| r.get(0)).unwrap();
    assert!(kept.contains("77001") && !kept.contains("77002"), "{kept}");
    assert_eq!(number(&db, "SELECT count(*) FROM contest_results"), 1);
    assert_tidy(&db);
}

#[test]
fn old_challenges_go_with_their_last_round_and_never_a_song_that_is_sung() {
    let mut db = Store::memory().unwrap();
    let players = vec![Person::named("Alex".into()), Person::named("Sam".into())];
    for id in ["done", "left"] {
        old(&mut db).tournament(&Tournament {
            id: id.into(),
            started: 90,
            rounds: 2,
            players: players.clone(),
        });
    }
    for number in 0..2 {
        let id = format!("done{number}");
        db.start(&start(&id, players.clone())).unwrap();
        let round = RoundResult {
            tournament: "done".into(),
            number,
            players: [0, 1],
            ranks: (number == 1).then(|| vec![1, 2]),
        };
        let scores = finish(&id, &[8000, 6000]).scores;
        old(&mut db).finish(&id, &scores, 110, Some(round), None);
    }
    old(&mut db).leave("left", 120);
    // A song is being sung.
    db.start(&start("now", vec![players[0].clone()])).unwrap();

    // Of the first round only one result goes; the round is still there.
    assert_eq!(db.erase(&round("done0", 0)), Ok(1));
    assert_eq!(number(&db, "SELECT count(*) FROM tournament_rounds"), 2);
    assert_eq!(db.erase(&round("done0", 1)), Ok(1));
    assert_eq!(number(&db, "SELECT count(*) FROM tournament_rounds"), 1);
    assert_eq!(table(&db, View::Contests, "").len(), 2);
    assert_tidy(&db);

    // What is being sung is not offered and not deleted.
    let now = ResultId::Sung {
        attempt: "now".into(),
        slot: 0,
    };
    let about = Subject {
        result: Some(now.clone()),
        ..Default::default()
    };
    assert_eq!(db.erase(&Erase::Result(now)), Ok(0));
    assert_eq!(db.erasable(&about).unwrap().choices, [(Erase::All, 2)]);
    assert_eq!(db.erase(&Erase::All), Ok(2));
    assert_eq!(number(&db, "SELECT count(*) FROM tournaments"), 0);
    assert_tidy(&db);
    // It goes on as if nothing had happened.
    db.finish(&finish("now", &[1000])).unwrap();
    assert_eq!(db.erase(&Erase::All), Ok(1));
    for table in ["attempts", "tournament_players", "songs"] {
        assert_eq!(
            number(&db, &format!("SELECT count(*) FROM {table}")),
            0,
            "{table}"
        );
    }
}

#[test]
fn the_first_deletion_after_a_start_leaves_a_copy() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let kept = dir.path().join("statistics.before-delete.sqlite3");
    let in_copy = || -> i64 {
        let copy = Connection::open(&kept).unwrap();
        let rounds = copy.query_row("SELECT count(*) FROM attempts", [], |r| r.get(0));
        rounds.unwrap()
    };
    let mut db = Store::open(&path).unwrap();
    for id in ["a", "b", "c", "d"] {
        sing_at(
            &mut db,
            &start(id, vec![Person::guest("Kim".into())]),
            &[5000],
            MONDAY,
        );
    }
    // Nothing to delete needs no copy.
    assert_eq!(db.erase(&round("nobody", 0)), Ok(0));
    assert!(!kept.exists());
    assert_eq!(db.erase(&round("a", 0)), Ok(1));
    assert_eq!(db.erase(&round("b", 0)), Ok(1));
    assert_eq!(in_copy(), 4);
    drop(db);
    let mut db = Store::open(&path).unwrap();
    assert_eq!(db.erase(&round("c", 0)), Ok(1));
    assert_eq!(in_copy(), 2, "the copy of the last start is replaced");
    drop(db);
    assert_eq!(copies(dir.path(), "before-").len(), 1);

    // Dracanto 1.0 still reads the file, and the copy is a file like any other.
    let released = Released::open(&path);
    released.assert_all_statements_fit();
    drop(released);
    assert_eq!(all(&Store::open(&kept).unwrap()).len(), 2);
}

#[test]
fn without_a_copy_nothing_is_deleted() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let kept = dir.path().join("statistics.before-delete.sqlite3");
    let mut db = Store::open(&path).unwrap();
    sing_at(
        &mut db,
        &start("a", vec![Person::guest("Kim".into())]),
        &[5000],
        MONDAY,
    );
    // Something is in the way that no file can replace.
    std::fs::create_dir_all(kept.join("folder")).unwrap();
    assert!(matches!(db.erase(&Erase::All), Err(EraseError::NoCopy(_))));
    assert_eq!(all(&db).len(), 1);
    let left = copies(dir.path(), "before-delete");
    assert_eq!(left, std::slice::from_ref(&kept), "no half copy stays");
    std::fs::remove_dir_all(&kept).unwrap();
    assert_eq!(db.erase(&Erase::All), Ok(1));
    assert!(kept.is_file());
}

#[test]
fn a_failed_deletion_changes_nothing() {
    let (mut db, ..) = example();
    let before = all(&db);
    // The last table of the deletion refuses.
    db.db
        .execute_batch(
            "CREATE TEMP TRIGGER no BEFORE DELETE ON songs BEGIN SELECT raise(ABORT,'no'); END;",
        )
        .unwrap();
    assert!(matches!(db.erase(&Erase::All), Err(EraseError::Failed(_))));
    assert_eq!(all(&db), before);
    db.db.execute_batch("DROP TRIGGER no").unwrap();
    assert_eq!(db.erase(&Erase::All), Ok(7));
}

#[test]
fn the_worker_deletes_once_and_goes_on() {
    let mut worker = Worker::open(None);
    let kim = vec![Person::guest("Kim".into())];
    worker
        .enqueue(Write::Start(Box::new(start("a", kim.clone()))))
        .unwrap();
    worker
        .enqueue(Write::Finish(Box::new(finish("a", &[5000]))))
        .unwrap();
    worker.enqueue(Write::Erase(Erase::All)).unwrap();
    worker
        .enqueue(Write::Start(Box::new(start("b", kim))))
        .unwrap();
    worker
        .enqueue(Write::Finish(Box::new(finish("b", &[6000]))))
        .unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    let (mut erased, mut counts, mut asked) = (Vec::new(), None, false);
    while counts.is_none() {
        for reply in worker.poll() {
            match reply {
                Reply::Erased(result) => erased.push(result),
                Reply::Erasable(7, found) => counts = Some(found.unwrap().choices),
                _ => {}
            }
        }
        if worker.saved() && !asked {
            asked = true;
            worker.read(7, Read::Erasable(Subject::default()));
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(erased, [Ok(1)]);
    assert_eq!(counts.unwrap(), [(Erase::All, 1)]);
}
