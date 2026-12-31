//! The tables of the contests: writing them, reading them together with the old Challenges,
//! deleting from them, and Dracanto 1.4.2 at work in the same file.
use super::erase::{assert_tidy, number};
use super::*;
use crate::ContestKind;
use rusqlite::types::Value;
use worker::{Reply, Worker, Write};

/// Noon of two days, so that no time zone moves a result to another one.
const MONDAY: i64 = 1_768_219_200;
const TUESDAY: i64 = MONDAY + 86_400;

fn named(names: &[&str]) -> Vec<Person> {
    let named = |name: &&str| Person::named(name.to_string());
    names.iter().map(named).collect()
}

/// A contest in which everybody sings alone.
fn single(id: &str, people: &[Person]) -> ContestStart {
    let place = |person: &Person| ContestPlace {
        team: None,
        holders: vec![Holder {
            since: 0,
            person: person.clone(),
        }],
    };
    ContestStart {
        id: id.into(),
        kind: ContestKind::Single,
        started: MONDAY,
        resume_at: None,
        planned: Some(4),
        teams: Vec::new(),
        places: people.iter().map(place).collect(),
    }
}

/// The singers of these places, with the points of the table: 2 for each singer beaten.
fn round(contest: &str, number: usize, places: &[usize], scores: &[i64]) -> ContestRound {
    let singer = |at: usize| {
        let others = || (0..scores.len()).filter(move |&other| other != at);
        let count = |sign: i64| {
            let own = move |&other: &usize| (scores[at] - scores[other]).signum() == sign;
            others().filter(own).count()
        };
        ContestSinger {
            place: places[at],
            points: scores[at],
            marks: None,
            beaten: count(1),
            drawn: count(0),
            lost: count(-1),
            award: 2 * count(1) + count(0),
            difference: others().map(|other| scores[at] - scores[other]).sum(),
        }
    };
    ContestRound {
        contest: contest.into(),
        number,
        mode: "duel".into(),
        category: "1984".into(),
        stage: None,
        jokers: Some(3),
        ended: MONDAY + 100,
        singers: (0..places.len()).map(singer).collect(),
    }
}

/// Sing a round to its end. `who` are the people of the places.
fn sing_round(db: &mut Store, who: &[&Person], round: &ContestRound) -> String {
    let id = format!("{}-{}-{}", round.contest, round.number, new_id());
    let who = who.iter().map(|person| (*person).clone()).collect();
    let mut begin = start(&id, who);
    begin.mode = "challenge".into();
    begin.started = round.ended - 90;
    db.start(&begin).unwrap();
    let scores: Vec<_> = round.singers.iter().map(|singer| singer.points).collect();
    let mut end = finish(&id, &scores);
    end.ended = round.ended;
    end.contest = Some(round.clone());
    db.finish(&end).unwrap();
    id
}

fn state(contest: &str, status: ContestStatus, ranks: &[usize]) -> ContestState {
    ContestState {
        contest: contest.into(),
        status,
        at: MONDAY + 500,
        ranks: ranks.to_vec(),
        team_ranks: Vec::new(),
    }
}

fn past(db: &Store, id: &str) -> ContestPast {
    db.contest_past(id).unwrap().expect("the contest is there")
}

/// Who had a place, with the first round and the one that was not theirs any more.
fn holders(contest: &ContestPast, place: usize) -> Vec<(&str, usize, Option<usize>)> {
    let holders = contest.places[place].holders.iter();
    let told = holders.map(|held| (held.name.as_str(), held.since, held.until));
    told.collect()
}

fn list(db: &Store, query: Query) -> Vec<String> {
    let page = db.query(&Query {
        view: View::Contests,
        ..query
    });
    page.unwrap().rows.into_iter().map(|row| row.key).collect()
}

#[test]
fn a_low_score_keeps_the_contest_result_but_leaves_no_song_result() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben"]);
    db.contest(&single("c", &people)).unwrap();
    let who: Vec<_> = people.iter().collect();
    sing_round(&mut db, &who, &round("c", 0, &[0, 1], &[99, 100]));
    sing_round(&mut db, &who, &round("c", 1, &[0, 1], &[90, 50]));
    let contest = past(&db, "c");
    let first = &contest.rounds[0].singers;
    assert_eq!((first[0].score, first[1].score), (None, Some(100)));
    assert_eq!((first[0].points, first[1].points), (99, 100));
    assert_eq!(contest.rounds[1].singers[0].points, 90);
    for place in &contest.places {
        assert_eq!((place.played, place.beaten, place.lost), (2, 1, 1));
    }
    let history = table(&db, View::History, "");
    assert_eq!(history.len(), 1);
    assert_eq!(history[0][0], "Ben");
}

#[test]
fn six_singers_of_one_round_have_their_points_in_the_table() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben", "Cid", "Dora", "Eve", "Fay", "Gus"]);
    db.contest(&single("c", &people)).unwrap();
    let who: Vec<_> = people[1..].iter().collect();
    let scores = [100, 600, 300, 400, 300, 200];
    let sung = round("c", 0, &[1, 2, 3, 4, 5, 6], &scores);
    let attempt = sing_round(&mut db, &who, &sung);
    db.contest_state(&state(
        "c",
        ContestStatus::Completed,
        &[7, 6, 1, 3, 2, 3, 5],
    ))
    .unwrap();

    let contest = past(&db, "c");
    assert_eq!(
        (contest.kind, contest.planned),
        (ContestKind::Single, Some(4))
    );
    assert_eq!(contest.status, ContestStatus::Completed);
    assert_eq!(
        (contest.started, contest.ended),
        (MONDAY, Some(MONDAY + 500))
    );
    assert!(contest.teams.is_empty());
    let table = |place: &PlacePast| {
        let duels = [place.beaten, place.drawn, place.lost];
        (place.rank, place.played, duels, place.points)
    };
    let expected = [
        (Some(7), 0, [0, 0, 0], 0),
        (Some(6), 1, [0, 0, 5], 0),
        (Some(1), 1, [5, 0, 0], 10),
        (Some(3), 1, [2, 1, 2], 5),
        (Some(2), 1, [4, 0, 1], 8),
        (Some(3), 1, [2, 1, 2], 5),
        (Some(5), 1, [1, 0, 4], 2),
    ];
    let found: Vec<_> = contest.places.iter().map(table).collect();
    assert_eq!(found, expected);
    assert_eq!(contest.places[2].difference, 500 + 300 + 200 + 300 + 400);
    let [first] = &contest.rounds[..] else {
        panic!("{:?}", contest.rounds);
    };
    let song = first.song.as_ref().unwrap();
    assert_eq!(
        (song.attempt.as_str(), song.title.as_str()),
        (attempt.as_str(), "Synthetic")
    );
    assert_eq!(
        (first.mode.as_str(), first.category.as_str()),
        ("duel", "1984")
    );
    assert_eq!((first.jokers, first.ended), (Some(3), MONDAY + 100));
    // Everybody with the own name, also the two for whom the first table has no room.
    let names: Vec<_> = first
        .singers
        .iter()
        .map(|s| (s.name.as_str(), s.score))
        .collect();
    assert_eq!(names[4..], [("Fay", Some(300)), ("Gus", Some(200))]);
    assert_eq!(db.contest_past("other").unwrap(), None);

    // The pages say the same.
    let rows = |view| {
        let query = Query {
            view,
            contest: "c".into(),
            ..Default::default()
        };
        let rows = db.query(&query).unwrap().rows.into_iter();
        rows.map(|row| {
            row.cells
                .iter()
                .map(Cell::text)
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect::<Vec<_>>()
    };
    let standings = rows(View::Standings);
    assert_eq!(standings[0], "1|Cid|1|5 / 0 / 0|1700|10");
    assert_eq!(standings[6], "7|Ada|0|0 / 0 / 0|0|0");
    assert_eq!(rows(View::History).len(), 6);
    let contests = rows(View::Contests);
    assert!(contests[0].ends_with(
        "|Everybody against everybody|completed|1 / 4|Ada, Ben, Cid, Dora, Eve, Fay, Gus"
    ));
    // Whoever has not sung has not taken part.
    let contestants = rows(View::Contestants);
    assert_eq!(contestants.len(), 6);
    assert_eq!(contestants[0], "Cid|1|1|1|0|5 / 0 / 0|100.0% (5)");
}

#[test]
fn a_place_keeps_its_points_and_every_song_its_singer() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Tom", "Ann", "Mia", "Joe"]);
    let [tom, ann, mia, joe] = &people[..] else {
        unreachable!()
    };
    db.contest(&single("c", &people[..2])).unwrap();
    sing_round(&mut db, &[tom, ann], &round("c", 0, &[0, 1], &[900, 100]));
    let change = |since, planned, places: &[(usize, Option<&Person>)]| ContestPeople {
        contest: "c".into(),
        since,
        planned: Some(planned),
        places: places
            .iter()
            .map(|&(place, person)| PlaceChange {
                place,
                team: None,
                person: person.cloned(),
            })
            .collect(),
    };
    // Mia takes over from Tom, and Joe gets a new place. Joe was there for a moment before.
    db.contest_people(&change(1, 9, &[(0, Some(joe))])).unwrap();
    let taken = change(1, 7, &[(0, Some(mia)), (2, Some(joe))]);
    for _ in 0..2 {
        db.contest_people(&taken).unwrap();
        let contest = past(&db, "c");
        assert_eq!(contest.planned, Some(7));
        assert_eq!(
            holders(&contest, 0),
            [("Tom", 0, Some(1)), ("Mia", 1, None)]
        );
        assert_eq!(holders(&contest, 2), [("Joe", 1, None)]);
    }
    sing_round(&mut db, &[mia, joe], &round("c", 1, &[0, 2], &[300, 800]));
    // A medley leaves no scores. Who sang it is known by the places.
    let mut medley = round("c", 2, &[0, 1], &[500, 400]);
    medley.mode = "short-medley".into();
    db.contest_round(&medley).unwrap();
    db.contest_round(&medley).unwrap();
    // Two swap their places, somebody leaves and comes back.
    db.contest_people(&change(3, 7, &[(0, Some(ann)), (1, Some(mia))]))
        .unwrap();
    db.contest_people(&change(3, 6, &[(2, None)])).unwrap();
    assert_eq!(holders(&past(&db, "c"), 2), [("Joe", 1, Some(3))]);
    db.contest_people(&change(5, 6, &[(2, Some(joe))])).unwrap();
    let mut last = round("c", 3, &[0, 1], &[700, 200]);
    last.ended = TUESDAY;
    sing_round(&mut db, &[ann, mia], &last);
    db.contest_state(&state("c", ContestStatus::Completed, &[1, 3, 2]))
        .unwrap();

    let contest = past(&db, "c");
    assert_eq!(
        holders(&contest, 0),
        [("Tom", 0, Some(1)), ("Mia", 1, Some(3)), ("Ann", 3, None)]
    );
    assert_eq!(
        holders(&contest, 1),
        [("Ann", 0, Some(3)), ("Mia", 3, None)]
    );
    assert_eq!(holders(&contest, 2), [("Joe", 1, None)]);
    let singers = |round: &RoundPast| -> Vec<String> {
        round.singers.iter().map(|s| s.name.clone()).collect()
    };
    let singers: Vec<_> = contest.rounds.iter().map(singers).collect();
    assert_eq!(
        singers,
        [
            ["Tom", "Ann"],
            ["Mia", "Joe"],
            ["Mia", "Ann"],
            ["Ann", "Mia"]
        ]
    );
    assert_eq!(
        (&contest.rounds[2].song, contest.rounds[2].singers[0].score),
        (&None, None)
    );
    // The points stay with the place: 2 of Tom, none and 2 of Mia, 2 of Ann.
    assert_eq!((contest.places[0].points, contest.places[0].played), (6, 4));

    // The win belongs to whoever has the place at the end.
    let kinds = |person: &Person| {
        let kinds = db.kinds_of(person.id.as_ref().unwrap()).unwrap();
        let [kind] = &kinds[..] else {
            panic!("{kinds:?}");
        };
        assert_eq!(
            (kind.kind, kind.contests, kind.finished),
            (ContestKind::Single, 1, 1)
        );
        (
            kind.wins(),
            kind.places.clone(),
            [kind.beaten, kind.drawn, kind.lost],
        )
    };
    assert_eq!(kinds(tom), (0, vec![], [1, 0, 0]));
    assert_eq!(kinds(ann), (1, vec![1], [1, 0, 2]));
    assert_eq!(kinds(mia), (0, vec![0, 0, 1], [1, 0, 2]));
    let contestants = table(&db, View::Contestants, "");
    assert_eq!(contestants[0][..5], ["Ann", "1", "1", "1", "0"]);
    assert!(contestants
        .iter()
        .any(|row| row[..5] == ["Tom", "1", "1", "0", "0"]));
    // Everybody who ever had a place finds the contest.
    for person in &people {
        let query = Query {
            player: person.id.clone().unwrap(),
            ..Default::default()
        };
        assert_eq!(list(&db, query), ["c"]);
    }
    assert_tidy(&db);
}

#[test]
fn a_contest_goes_on_after_the_program_was_ended() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let people = named(&["Ada", "Ben"]);
    let who = [&people[0], &people[1]];
    let mut contest = single("c", &people);
    {
        let mut db = Store::open(&path).unwrap();
        db.contest(&contest).unwrap();
        sing_round(&mut db, &who, &round("c", 0, &[0, 1], &[900, 100]));
        // Cut off in the middle of a song.
        db.start(&start("half", people.clone())).unwrap();
        assert_eq!(past(&db, "c").ended, None);
    }
    let mut db = Store::open(&path).unwrap();
    let paused = past(&db, "c");
    assert_eq!(paused.status, ContestStatus::Paused);
    assert_eq!(paused.ended, Some(MONDAY + 100), "when it was last played");
    db.keep_contests(&["c".into()]).unwrap();
    assert_eq!(past(&db, "c").status, ContestStatus::Paused);

    // Two times the same: a retry writes nothing twice, and nothing is lost.
    contest.planned = Some(5);
    for _ in 0..2 {
        db.contest(&contest).unwrap();
        let running = past(&db, "c");
        assert_eq!(running.status, ContestStatus::InProgress);
        assert_eq!((running.ended, running.planned), (None, Some(5)));
        assert_eq!((running.rounds.len(), running.places[0].points), (1, 2));
        assert_eq!(holders(&running, 0), [("Ada", 0, None)]);
    }
    sing_round(&mut db, &who, &round("c", 1, &[0, 1], &[200, 300]));
    db.contest_state(&state("c", ContestStatus::Paused, &[]))
        .unwrap();
    assert_eq!(past(&db, "c").ended, Some(MONDAY + 500));
    db.contest(&contest).unwrap();
    assert!(db
        .contest_state(&state("c", ContestStatus::Completed, &[1]))
        .is_err());
    assert_eq!(past(&db, "c").status, ContestStatus::InProgress);
    db.contest_state(&state("c", ContestStatus::Completed, &[1, 1]))
        .unwrap();
    let kinds = db.kinds_of(people[0].id.as_ref().unwrap()).unwrap();
    assert_eq!((kinds[0].wins(), kinds[0].shared), (1, 1));
    assert_eq!(table(&db, View::Contestants, "")[0][3..5], ["1", "1"]);
}

/// The people of the saved state are the right ones, whatever the file knows beyond that.
#[test]
fn a_contest_that_goes_back_takes_its_people_and_its_rounds_along() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Tom", "Ann", "Mia"]);
    let [tom, ann, mia] = &people[..] else {
        unreachable!()
    };
    let contest = single("c", &people[..2]);
    db.contest(&contest).unwrap();
    // This change and this round are in no saved state.
    db.contest_people(&ContestPeople {
        contest: "c".into(),
        since: 0,
        planned: Some(4),
        places: vec![PlaceChange {
            place: 0,
            team: None,
            person: Some(mia.clone()),
        }],
    })
    .unwrap();
    let first = sing_round(&mut db, &[mia, ann], &round("c", 0, &[0, 1], &[900, 100]));
    db.contest(&contest).unwrap();
    assert_eq!(holders(&past(&db, "c"), 0), [("Tom", 0, None)]);
    let second = sing_round(&mut db, &[tom, ann], &round("c", 0, &[0, 1], &[100, 900]));
    assert_eq!(db.take_refused(), None);

    let contest = past(&db, "c");
    let [only] = &contest.rounds[..] else {
        panic!("{:?}", contest.rounds);
    };
    assert_eq!(only.song.as_ref().unwrap().attempt, second);
    assert_eq!((contest.places[0].points, contest.places[1].points), (0, 2));
    // The song that is not of the contest any more was sung all the same.
    assert_eq!(
        number(
            &db,
            "SELECT count(*) FROM attempts WHERE status='completed'"
        ),
        2
    );
    assert_ne!(first, second);
    assert_tidy(&db);
}

#[test]
fn resuming_an_older_file_removes_only_later_rounds_and_new_places() {
    // The database and saved game have different workers. Quit after each database
    // write beyond the save and resume the same older state twice.
    let people = named(&["Ada", "Ben", "Cid"]);
    let mut contest = single("c", &people[..2]);
    contest.resume_at = Some(1);
    let who = [&people[0], &people[1]];
    for through in 0..=2 {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("statistics.sqlite3");
        let mut db = Store::open(&file).unwrap();
        db.contest(&contest).unwrap();
        sing_round(&mut db, &who, &round("c", 0, &[0, 1], &[100, 200]));
        if through >= 1 {
            db.contest_people(&ContestPeople {
                contest: "c".into(),
                since: 1,
                planned: Some(5),
                places: vec![PlaceChange {
                    place: 2,
                    team: None,
                    person: Some(people[2].clone()),
                }],
            })
            .unwrap();
        }
        if through >= 2 {
            sing_round(
                &mut db,
                &[&people[2], &people[1]],
                &round("c", 1, &[2, 1], &[800, 700]),
            );
        }
        drop(db);
        let mut db = Store::open(&file).unwrap();
        for _ in 0..2 {
            db.contest(&contest).unwrap();
            let saved = past(&db, "c");
            assert_eq!(saved.places.len(), 2);
            assert_eq!(saved.rounds.len(), 1);
            assert_eq!(saved.places[1].points, 2);
            assert_eq!(saved.planned, Some(4));
        }
        db.contest_state(&state("c", ContestStatus::Completed, &[2, 1]))
            .unwrap();
        assert_eq!(
            number(
                &db,
                "SELECT count(*) FROM attempts WHERE status='completed'"
            ),
            if through >= 2 { 2 } else { 1 }
        );
        assert_tidy(&db);
    }
}

#[test]
fn the_scores_are_saved_even_if_the_contest_refuses_the_round() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben"]);
    let who = [&people[0], &people[1]];
    let unknown = round("unknown", 0, &[0, 1], &[900, 100]);
    sing_round(&mut db, &who, &unknown);
    assert!(db.take_refused().unwrap().contains("FOREIGN KEY"));
    db.contest(&single("c", &people)).unwrap();
    sing_round(&mut db, &who, &round("c", 0, &[0, 1], &[800, 200]));
    assert_eq!(db.take_refused(), None);
    // A place that is not there, and a round with more singers than the song.
    sing_round(&mut db, &who, &round("c", 0, &[0, 5], &[700, 300]));
    assert!(db.take_refused().is_some());
    db.start(&start("alone", people[..1].to_vec())).unwrap();
    let mut end = finish("alone", &[600]);
    end.contest = Some(round("c", 1, &[0, 1], &[600, 300]));
    db.finish(&end).unwrap();
    assert!(db.take_refused().is_some());
    db.finish(&end).unwrap();
    assert_eq!(db.take_refused(), None, "it was said once");

    assert_eq!(
        number(
            &db,
            "SELECT count(*) FROM attempts WHERE status='completed'"
        ),
        4
    );
    let contest = past(&db, "c");
    assert_eq!(
        (contest.rounds.len(), contest.places[0].difference),
        (1, 600)
    );
    // A round that comes alone has nothing to save without its contest.
    assert!(db.contest_round(&unknown).is_err());
    assert!(db
        .contest_people(&ContestPeople {
            contest: "unknown".into(),
            since: 0,
            planned: None,
            places: Vec::new(),
        })
        .is_err());
    assert_tidy(&db);
}

#[test]
fn of_each_kind_only_one_contest_is_open() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben"]);
    let who = [&people[0], &people[1]];
    let of = |id: &str, kind| ContestStart {
        kind,
        ..single(id, &people)
    };
    let status = |db: &Store, id: &str| db.contest_past(id).unwrap().map(|c| c.status);
    db.contest(&of("empty", ContestKind::Single)).unwrap();
    db.contest(&of("first", ContestKind::Single)).unwrap();
    assert_eq!(status(&db, "empty"), None, "nobody has sung in it");
    sing_round(&mut db, &who, &round("first", 0, &[0, 1], &[1, 2]));
    db.contest(&of("bracket", ContestKind::Tournament)).unwrap();
    sing_round(&mut db, &who, &round("bracket", 0, &[0, 1], &[1, 2]));
    assert_eq!(status(&db, "first"), Some(ContestStatus::InProgress));
    db.contest_state(&state("first", ContestStatus::Paused, &[]))
        .unwrap();
    db.contest(&of("second", ContestKind::Single)).unwrap();
    assert_eq!(status(&db, "first"), Some(ContestStatus::Aborted));
    assert_eq!(status(&db, "second"), Some(ContestStatus::InProgress));
    assert_eq!(status(&db, "bracket"), Some(ContestStatus::InProgress));
    assert_eq!(past(&db, "first").places[1].rank, None);

    // At the start only contests with a saved state can go on.
    for id in ["second", "bracket"] {
        db.contest_state(&state(id, ContestStatus::Paused, &[]))
            .unwrap();
    }
    db.keep_contests(&["second".into(), "unknown".into()])
        .unwrap();
    assert_eq!(status(&db, "second"), Some(ContestStatus::Paused));
    assert_eq!(status(&db, "bracket"), Some(ContestStatus::Aborted));
    db.keep_contests(&[]).unwrap();
    assert_eq!(status(&db, "second"), None);
    // The end of something that is gone already says nothing.
    db.contest_state(&state("second", ContestStatus::Aborted, &[]))
        .unwrap();
    assert_tidy(&db);
}

#[test]
fn somebody_with_a_deleted_profile_goes_on_as_a_guest() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben", "Cid"]);
    db.contest(&single("c", &people[..2])).unwrap();
    sing_round(
        &mut db,
        &[&people[0], &people[1]],
        &round("c", 0, &[0, 1], &[900, 100]),
    );
    db.profile(&people[2]).unwrap();
    for person in &people {
        db.delete_profile(person.id.as_ref().unwrap()).unwrap();
    }
    // The game may still name the profiles: a saved state does.
    db.contest(&single("c", &people[..2])).unwrap();
    db.contest_people(&ContestPeople {
        contest: "c".into(),
        since: 1,
        planned: Some(4),
        places: vec![PlaceChange {
            place: 1,
            team: None,
            person: Some(people[2].clone()),
        }],
    })
    .unwrap();
    let profiles = "SELECT count(*) FROM contest_people WHERE player IS NOT NULL";
    assert_eq!(number(&db, profiles), 0);
    let guests: Vec<_> = people
        .iter()
        .map(|p| Person::guest(p.name.clone()))
        .collect();
    sing_round(
        &mut db,
        &[&guests[0], &guests[2]],
        &round("c", 1, &[0, 1], &[900, 100]),
    );
    let contest = past(&db, "c");
    assert_eq!(
        holders(&contest, 1),
        [("Ben", 0, Some(1)), ("Cid", 1, None)]
    );
    // Everything of Ada is still together.
    let kinds = db.kinds_of(people[0].id.as_ref().unwrap()).unwrap();
    assert_eq!((kinds[0].contests, kinds[0].beaten), (1, 2));
}

/// A contest of two teams that share the points, one that is over and an old Challenge.
fn three_contests() -> (Store, Vec<Person>) {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben", "Cid", "Dora"]);
    old(&mut db).tournament(&Tournament {
        id: "old".into(),
        started: MONDAY - 86_400,
        rounds: 1,
        players: people[..2].to_vec(),
    });
    let mut begin = start("duel", people[..2].to_vec());
    begin.mode = "challenge".into();
    db.start(&begin).unwrap();
    let duel = RoundResult {
        tournament: "old".into(),
        number: 0,
        players: [0, 1],
        ranks: Some(vec![1, 2]),
    };
    let scores = finish("duel", &[5_000, 4_990]).scores;
    old(&mut db).finish("duel", &scores, MONDAY - 86_000, Some(duel), None);

    let mut teams = ContestStart {
        kind: ContestKind::Teams,
        teams: vec!["Blue".into(), "Red".into()],
        ..single("teams", &people)
    };
    for (place, team) in teams.places.iter_mut().zip([0, 0, 1, 1]) {
        place.team = Some(team);
    }
    db.contest(&teams).unwrap();
    let mut one = round("teams", 0, &[0, 2], &[900, 100]);
    one.singers[0].award = 1;
    sing_round(&mut db, &[&people[0], &people[2]], &one);
    db.contest_state(&ContestState {
        team_ranks: vec![1, 2],
        ..state("teams", ContestStatus::Completed, &[1, 1, 2, 2])
    })
    .unwrap();

    db.contest(&ContestStart {
        started: TUESDAY - 300,
        ..single("new", &people[1..])
    })
    .unwrap();
    let mut medley = round("new", 0, &[0, 1, 2], &[300, 200, 100]);
    medley.ended = TUESDAY;
    db.contest_round(&medley).unwrap();
    let mut one = round("new", 1, &[1, 2], &[900, 100]);
    one.ended = TUESDAY;
    sing_round(&mut db, &[&people[2], &people[3]], &one);
    (db, people)
}

#[test]
fn the_list_names_each_kind_and_ending_early_gives_nobody_first_place() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben", "Cid"]);
    for kind in ContestKind::ALL {
        let id = kind.code();
        let mut start = single(id, &people);
        start.kind = kind;
        if kind.limits().teams.is_some() {
            start.teams = vec!["007".into(), String::new()];
            for (i, place) in start.places.iter_mut().enumerate() {
                place.team = Some(i % 2);
            }
        }
        db.contest(&start).unwrap();
        sing_round(
            &mut db,
            &[&people[0], &people[1]],
            &round(id, 0, &[0, 1], &[5000, 3500]),
        );
        db.contest_state(&state(id, ContestStatus::Paused, &[]))
            .unwrap();
        let query = Query {
            view: View::Contests,
            kind: Some(kind),
            status: Some(ContestStatus::Paused),
            ..Default::default()
        };
        let rows = db.query(&query).unwrap().rows;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].cells[1], Cell::Label(kind.title().into()));
        let ranks = |db: &Store| {
            let page = db
                .query(&Query {
                    view: View::Standings,
                    contest: id.into(),
                    ..Default::default()
                })
                .unwrap();
            assert_eq!(page.total, 3);
            if kind.limits().teams.is_some() {
                assert_eq!(page.headers[2], "Team");
                for row in &page.rows {
                    let team = if row.cells[1].text() == "Ben" {
                        Cell::TeamNumber(2)
                    } else {
                        Cell::Text("007".into())
                    };
                    assert_eq!(row.cells[2], team);
                }
            } else {
                assert!(!page.headers.contains(&"Team"));
            }
            page.rows
                .iter()
                .map(|row| row.cells[0].text())
                .collect::<Vec<_>>()
        };
        if matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament) {
            assert_eq!(ranks(&db), ["—"; 3]);
        } else {
            assert_eq!(ranks(&db)[0], "1");
        }
        db.contest_state(&state(id, ContestStatus::Aborted, &[]))
            .unwrap();
        assert_eq!(ranks(&db), ["—"; 3]);
        assert!(db.query(&query).unwrap().rows.is_empty());
    }
    assert!(table(&db, View::Contestants, "")
        .iter()
        .all(|row| row[3] == "0"));
}

#[test]
fn old_and_new_contests_stand_in_one_list() {
    let (db, people) = three_contests();
    let id = |at: usize| people[at].id.clone().unwrap();
    assert_eq!(list(&db, Query::default()), ["new", "teams", "old"]);
    let rows = table(&db, View::Contests, "");
    assert_eq!(
        rows[0][1..],
        [
            "Everybody against everybody",
            "in_progress",
            "2 / 4",
            "Ben, Cid, Dora"
        ]
    );
    assert_eq!(
        rows[1][1..],
        ["Teams", "completed", "1 / 4", "Ada, Ben, Cid, Dora"]
    );
    assert_eq!(
        rows[2][1..],
        [
            "Everybody against everybody",
            "completed",
            "1 / 1",
            "Ada, Ben"
        ]
    );
    let kind = |kind| Query {
        kind: Some(kind),
        ..Default::default()
    };
    assert_eq!(list(&db, kind(ContestKind::Single)), ["new", "old"]);
    assert_eq!(list(&db, kind(ContestKind::Teams)), ["teams"]);
    assert!(list(&db, kind(ContestKind::League)).is_empty());
    let state = |status| Query {
        status: Some(status),
        ..Default::default()
    };
    assert_eq!(list(&db, state(ContestStatus::Completed)), ["teams", "old"]);
    assert_eq!(list(&db, state(ContestStatus::InProgress)), ["new"]);
    for (query, expected) in [
        (
            Query {
                since: MONDAY,
                ..Default::default()
            },
            vec!["new", "teams"],
        ),
        (
            Query {
                until: MONDAY,
                ..Default::default()
            },
            vec!["old"],
        ),
        (
            Query {
                player: id(0),
                ..Default::default()
            },
            vec!["teams", "old"],
        ),
        (
            Query {
                search: "dor".into(),
                ..Default::default()
            },
            vec!["new", "teams"],
        ),
        (
            Query {
                mode: "sing".into(),
                ..Default::default()
            },
            vec!["teams"],
        ),
        (
            Query {
                mode: "challenge".into(),
                ..Default::default()
            },
            vec!["new", "old"],
        ),
        (
            Query {
                difficulty: "hard".into(),
                ..Default::default()
            },
            vec![],
        ),
        (
            Query {
                category: "Pop".into(),
                ..Default::default()
            },
            vec!["new", "teams", "old"],
        ),
    ] {
        assert_eq!(list(&db, query.clone()), expected, "{query:?}");
    }

    // An old Challenge has the outcomes of its time, without the draw below 50 points.
    let challenge = past(&db, "old");
    assert_eq!(
        (challenge.kind, challenge.planned),
        (ContestKind::Single, Some(1))
    );
    assert_eq!(
        (challenge.places[0].beaten, challenge.places[0].points),
        (1, 2)
    );
    assert_eq!(challenge.places[1].rank, Some(2));
    assert_eq!(challenge.places[1].difference, -10);
    assert_eq!(challenge.rounds[0].mode, "duel");
    assert_eq!(holders(&challenge, 1), [("Ben", 0, None)]);
    let teams = past(&db, "teams");
    let told = |team: &TeamPast| (team.name.clone(), team.rank, team.points);
    let told: Vec<_> = teams.teams.iter().map(told).collect();
    assert_eq!(
        told,
        [("Blue".into(), Some(1), 1), ("Red".into(), Some(2), 0)]
    );
    assert_eq!(teams.places[3].team, Some(1));

    // One person in all kinds. A win of the team is shared with no other team.
    let ada = db.kinds_of(&id(0)).unwrap();
    let told: Vec<_> = ada
        .iter()
        .map(|k| (k.kind, k.contests, k.wins(), k.shared))
        .collect();
    assert_eq!(
        told,
        [
            (ContestKind::Single, 1, 1, 0),
            (ContestKind::Teams, 1, 1, 0)
        ]
    );
    let ben = db.kinds_of(&id(1)).unwrap();
    // The team has won, but Ben has not sung for it.
    assert_eq!(ben.len(), 1);
    assert_eq!(
        (ben[0].contests, ben[0].finished, &ben[0].places[..]),
        (2, 1, &[0, 1][..])
    );
    let contestants = |query: Query| -> Vec<String> {
        let page = db.query(&Query {
            view: View::Contestants,
            ..query
        });
        let rows = page.unwrap().rows.into_iter();
        rows.map(|row| {
            row.cells
                .iter()
                .map(Cell::text)
                .collect::<Vec<_>>()
                .join("|")
        })
        .collect()
    };
    let all = contestants(Query::default());
    assert_eq!(all[0], "Ada|2|2|2|0|2 / 0 / 0|100.0% (2)");
    assert_eq!(all.len(), 4);
    assert_eq!(contestants(kind(ContestKind::Teams)).len(), 2);
    assert_eq!(contestants(state(ContestStatus::Completed)).len(), 3);
    let summary = db.query(&Query::default()).unwrap().summary;
    assert_eq!(summary[4], ("Finished", 2));
    let standings = Query {
        view: View::Standings,
        contest: "teams".into(),
        ..Default::default()
    };
    let rows = db.query(&standings).unwrap().rows;
    let cells: Vec<_> = rows[1].cells.iter().map(Cell::text).collect();
    // Everybody has the points of the team, but Ben has not sung.
    assert_eq!(cells, ["1", "Ben", "Blue", "0", "0 / 0 / 0", "0", "1"]);
    let red = db
        .query(&Query {
            sort_column: Some(2),
            reverse: true,
            ..standings
        })
        .unwrap();
    assert_eq!(red.rows[0].cells[2].text(), "Red");
}

#[test]
fn a_contest_forgets_what_is_deleted() {
    let sung = |attempt: &str, slot| {
        Erase::Result(ResultId::Sung {
            attempt: attempt.into(),
            slot,
        })
    };
    let attempt = |db: &Store, contest: &str| {
        let contest = past(db, contest);
        let song = contest.rounds.iter().find_map(|round| round.song.clone());
        song.unwrap().attempt
    };
    let number_of = |db: &Store, table: &str| number(db, &format!("SELECT count(*) FROM {table}"));

    // One of two results: the round stays, and so does what the other one got.
    let (mut db, _) = three_contests();
    let teams = attempt(&db, "teams");
    assert_eq!(db.erase(&sung(&teams, 1)), Ok(1));
    let contest = past(&db, "teams");
    assert_eq!(contest.rounds[0].singers.len(), 1);
    assert_eq!(contest.teams[0].points, 1);
    let payload = "SELECT finish_payload FROM attempts WHERE id=?1";
    let payload: String = db.db.query_row(payload, [&teams], |r| r.get(0)).unwrap();
    assert!(
        payload.contains("900") && !payload.contains("\"points\":100"),
        "{payload}"
    );
    assert_tidy(&db);
    // With the last one the contest goes.
    assert_eq!(db.erase(&sung(&teams, 0)), Ok(1));
    assert_eq!(db.contest_past("teams").unwrap(), None);
    for table in ["contest_teams", "contest_people"] {
        assert_eq!(
            number_of(&db, table),
            [0, 3][usize::from(table == "contest_people")]
        );
    }
    assert_tidy(&db);

    // A day takes the medleys along. A contest that is still open stays without them.
    let (mut db, _) = three_contests();
    let day = "SELECT date(ended,'unixepoch','localtime') FROM attempts ORDER BY ended DESC";
    let day: String = db.db.query_row(day, [], |r| r.get(0)).unwrap();
    assert_eq!(db.erase(&Erase::Day(day)), Ok(2));
    assert_eq!(list(&db, Query::default()), ["new", "teams", "old"]);
    assert!(past(&db, "new").rounds.is_empty());
    assert_eq!(past(&db, "new").places.len(), 3);
    assert_tidy(&db);
    db.contest_state(&state("new", ContestStatus::Aborted, &[]))
        .unwrap();
    assert_eq!(list(&db, Query::default()), ["teams", "old"]);

    // Somebody goes with everything that they have sung, and stands in the final standings.
    let (mut db, people) = three_contests();
    let cid = people[2].id.clone().unwrap();
    assert_eq!(db.erase(&Erase::Singer(cid.clone())), Ok(2));
    assert_eq!(db.kinds_of(&cid), Ok(Vec::new()));
    let contest = past(&db, "new");
    let singers: Vec<_> = contest
        .rounds
        .iter()
        .map(|round| round.singers.len())
        .collect();
    assert_eq!(singers, [2, 1]);
    assert_eq!(holders(&contest, 1), [("Cid", 0, None)]);
    assert_tidy(&db);

    let (mut db, _) = three_contests();
    assert_eq!(db.erase(&Erase::All), Ok(6));
    assert_eq!(list(&db, Query::default()), ["new"], "it goes on");
    for table in [
        "contest_rounds",
        "contest_singers",
        "tournaments",
        "attempts",
    ] {
        assert_eq!(number_of(&db, table), 0, "{table}");
    }
    assert_tidy(&db);
}

/// Dracanto 1.4.2 opens a file of today, writes into it and deletes from it. It knows
/// nothing of the contests, and they are in order again afterwards.
#[test]
fn dracanto_1_4_2_goes_on_with_a_file_that_knows_contests() {
    use released_1_4_2::Released;
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let names = ["Ada", "Ben", "Cid", "Dora", "Eve", "Fay"];
    let people = named(&names);
    let who: Vec<_> = people.iter().collect();
    let mut db = Store::open(&path).unwrap();
    db.contest(&single("six", &people)).unwrap();
    let scores = [600, 500, 400, 300, 200, 100];
    let six = sing_round(
        &mut db,
        &who,
        &round("six", 0, &[0, 1, 2, 3, 4, 5], &scores),
    );
    let duel = sing_round(&mut db, &who[..2], &round("six", 1, &[0, 1], &[700, 800]));
    db.contest_round(&round("six", 2, &[2, 3], &[50, 60]))
        .unwrap();
    db.contest_state(&state("six", ContestStatus::Completed, &[1, 2, 3, 4, 5, 6]))
        .unwrap();
    // One more with a single round, one with a medley only, and one that is open.
    let of = |id: &str, kind| ContestStart {
        kind,
        ..single(id, &people)
    };
    db.contest(&of("once", ContestKind::Tournament)).unwrap();
    let mut monday = round("once", 0, &[0, 1], &[10, 20]);
    monday.ended = MONDAY - 86_400;
    sing_round(&mut db, &who[..2], &monday);
    db.contest_state(&state(
        "once",
        ContestStatus::Completed,
        &[2, 1, 3, 3, 5, 5],
    ))
    .unwrap();
    db.contest(&of("medley", ContestKind::TicTacToe)).unwrap();
    db.contest_round(&round("medley", 0, &[0, 1], &[1, 2]))
        .unwrap();
    db.contest_state(&ContestState {
        at: MONDAY + 400,
        ..state("medley", ContestStatus::Aborted, &[])
    })
    .unwrap();
    db.contest(&of("open", ContestKind::League)).unwrap();
    let running = sing_round(&mut db, &who[..2], &round("open", 0, &[0, 1], &[30, 40]));
    drop(db);

    let mut file = Released::connect(&path);
    let mut released = Released(&mut file);
    released.round(
        "later",
        "v1:other",
        &[(&people[0], 5_000), (&people[5], 4_000)],
        TUESDAY,
    );
    released.tournament(&Tournament {
        id: "old".into(),
        started: TUESDAY,
        rounds: 1,
        players: people[..2].to_vec(),
    });
    released.round(
        "old-duel",
        "v1:other",
        &[(&people[0], 1), (&people[1], 2)],
        TUESDAY,
    );
    released
        .0
        .execute("DELETE FROM attempts WHERE 0", [])
        .unwrap();
    released.delete_profile(people[4].id.as_ref().unwrap());
    // One of the first four singers and one of the others.
    let one = |attempt: &str, slot: i64| vec![Value::from(attempt.to_string()), slot.into()];
    for slot in [1, 5] {
        let result = "imported=0 AND attempt=?1 AND slot=?2";
        assert_eq!(released.erase(result, &one(&six, slot)), 1);
    }
    // A whole round, the only one of a contest, and the one of a contest that is open.
    for attempt in [&duel, &running] {
        let both = "imported=0 AND attempt=?1";
        assert_eq!(released.erase(both, &[Value::from(attempt.clone())]), 2);
    }
    let day = "sung>0 AND date(sung,'unixepoch','localtime')=date(?1,'unixepoch','localtime')";
    assert_eq!(released.erase(day, &[Value::from(monday.ended)]), 2);
    drop(file);

    let mut db = Store::open(&path).unwrap();
    assert_tidy(&db);
    assert_eq!(
        list(&db, Query::default()),
        ["old", "six", "medley", "open"]
    );
    let contest = past(&db, "six");
    let singers: Vec<Vec<_>> = contest
        .rounds
        .iter()
        .map(|round| round.singers.iter().map(|s| s.name.as_str()).collect())
        .collect();
    assert_eq!(
        singers,
        [vec!["Ada", "Cid", "Dora", "Eve"], vec!["Cid", "Dora"]]
    );
    let numbers: Vec<_> = contest.rounds.iter().map(|round| round.number).collect();
    assert_eq!(numbers, [0, 2]);
    // What stood in the table still does: Ada has beaten five.
    assert_eq!(
        (contest.places[0].beaten, contest.places[0].rank),
        (5, Some(1))
    );
    assert_eq!(past(&db, "open").status, ContestStatus::Paused);
    // It goes on, and so does everything else.
    db.contest(&of("open", ContestKind::League)).unwrap();
    sing_round(&mut db, &who[..2], &round("open", 0, &[0, 1], &[300, 400]));
    assert_eq!(past(&db, "open").rounds.len(), 1);
    assert_eq!(db.query(&Query::default()).unwrap().summary[0].1, 4);
    drop(db);

    // Everything goes, except for what 1.4.2 does not know.
    let mut file = Released::connect(&path);
    assert!(Released(&mut file).erase("1", &[]) > 0);
    drop(file);
    let db = Store::open(&path).unwrap();
    assert_tidy(&db);
    assert_eq!(list(&db, Query::default()), ["six", "medley", "open"]);
    assert_eq!(past(&db, "six").rounds.len(), 1, "its medley");
}

#[test]
fn the_worker_writes_contests_and_says_what_is_gone() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let people = named(&["Ada", "Ben"]);
    // More people than the setups of all versions before had places.
    let crowd: Vec<_> = (0..200)
        .map(|n| Person::named(format!("Singer {n}")))
        .collect();
    {
        let mut db = Store::open(&path).unwrap();
        db.contest(&single("saved", &people)).unwrap();
        sing_round(
            &mut db,
            &[&people[0], &people[1]],
            &round("saved", 0, &[0, 1], &[1, 2]),
        );
        db.contest(&ContestStart {
            kind: ContestKind::League,
            ..single("lost", &people)
        })
        .unwrap();
        sing_round(
            &mut db,
            &[&people[0], &people[1]],
            &round("lost", 0, &[0, 1], &[1, 2]),
        );
        for person in &crowd {
            db.profile(person).unwrap();
        }
        db.delete_profile(crowd[199].id.as_ref().unwrap()).unwrap();
    }
    let ids: Vec<_> = crowd
        .iter()
        .filter_map(|person| person.id.clone())
        .collect();
    let mut worker = Worker::open_with_selections(Some(path.clone()), ids.clone());
    worker
        .enqueue(Write::SavedStates {
            contests: vec!["saved".into()],
            profiles: ids.clone(),
        })
        .unwrap();
    worker
        .enqueue(Write::Contest(Box::new(single("saved", &people))))
        .unwrap();
    worker
        .enqueue(Write::ContestRound(Box::new(round(
            "saved",
            1,
            &[0, 1],
            &[3, 4],
        ))))
        .unwrap();
    worker
        .enqueue(Write::Start(Box::new(start("a", people.clone()))))
        .unwrap();
    let mut end = finish("a", &[5, 6]);
    end.contest = Some(round("unknown", 2, &[0, 1], &[5, 6]));
    worker.enqueue(Write::Finish(Box::new(end))).unwrap();
    worker
        .enqueue(Write::ContestState(state(
            "saved",
            ContestStatus::Completed,
            &[2, 1],
        )))
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let (mut gone, mut refused, mut asked) = (Vec::new(), 0, false);
    let (mut contest, mut kinds) = (None, None);
    while contest.is_none() || kinds.is_none() {
        for reply in worker.poll() {
            match reply {
                Reply::DeletedProfiles(ids) => gone.push(ids),
                Reply::ContestRefused(_) => refused += 1,
                Reply::Contest(1, found) => contest = found.unwrap(),
                Reply::KindsOf(2, found) => kinds = Some(found.unwrap()),
                Reply::Rejected(e) | Reply::Error(e) => panic!("{e}"),
                _ => {}
            }
        }
        if worker.saved() && !asked {
            asked = true;
            worker.read(1, worker::Read::Contest("saved".into()));
            worker.read(2, worker::Read::KindsOf(people[1].id.clone().unwrap()));
        }
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // Once for the settings and once for the saved states.
    assert_eq!(gone, vec![vec![ids[199].clone()]; 2]);
    assert_eq!(refused, 1);
    let contest = contest.unwrap();
    assert_eq!(
        (contest.status, contest.rounds.len()),
        (ContestStatus::Completed, 2)
    );
    let kinds = kinds.unwrap();
    let told: Vec<_> = kinds
        .iter()
        .map(|k| (k.kind, k.contests, k.wins()))
        .collect();
    assert_eq!(
        told,
        [(ContestKind::Single, 1, 1), (ContestKind::League, 1, 0)]
    );
    drop(worker);
}

/// Whoever was in a contest last stands first in the list of the profiles.
#[test]
fn a_contest_is_recent_use_of_a_profile() {
    let mut db = Store::memory().unwrap();
    let people = named(&["Ada", "Ben", "Cid"]);
    for person in &people {
        db.profile(person).unwrap();
    }
    db.start(&start("a", vec![people[1].clone()])).unwrap();
    db.contest(&single("c", &people[2..])).unwrap();
    let found: Vec<_> = db
        .profiles("", 0)
        .unwrap()
        .into_iter()
        .map(|p| p.name)
        .collect();
    assert_eq!(found, ["Cid", "Ben", "Ada"]);
}

#[test]
#[ignore = "manual synthetic database benchmark: 50000 attempts / 2000 contests"]
fn benchmark_contests() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("statistics.sqlite3");
    let db = Store::open(&path).unwrap();
    // 50,000 songs of four singers. 2,000 contests with 16 rounds of three, every fifth of
    // them a medley, and 200 old Challenges with ten duels.
    db.db
        .execute_batch(
            "BEGIN;
             CREATE TEMP TABLE n AS WITH RECURSIVE n(i) AS(VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<49999) SELECT i FROM n;
             INSERT INTO players SELECT 'p'||i,'Singer '||i,i FROM n WHERE i<40;
             INSERT INTO songs SELECT 's'||i,'Song '||i,'Artist '||(i%300) FROM n WHERE i<3000;
             INSERT INTO attempts SELECT 'a'||i,'s'||(i*7%3000),'Song '||(i*7%3000),'Artist '||(i*7%3000%300),'Pop','challenge',i*600,i*600+200,'completed',1,'{}','{}' FROM n;
             INSERT INTO performances(attempt,slot,player,name,initial,final,difficulty,score,hit,scored,streak)
              SELECT 'a'||i,s.value,CASE WHEN (i+s.value)%5 THEN 'p'||((i/16*4+s.value)%40) END,'Singer '||((i/16*4+s.value)%40),'easy','easy','easy',(i*37+s.value*991)%10001,1,2,1 FROM n,json_each('[0,1,2,3]') s;
             INSERT INTO contests SELECT 'c'||i,CASE i%5 WHEN 0 THEN 'single' WHEN 1 THEN 'league' WHEN 2 THEN 'teams' WHEN 3 THEN 'tic_tac_toe' ELSE 'tournament' END,i*9600,i*9600+9500,16,CASE i%7 WHEN 0 THEN 'aborted' ELSE 'completed' END FROM n WHERE i<2000;
             INSERT INTO contest_teams SELECT 'c'||i,t.value,'Team '||t.value,t.value+1 FROM n,json_each('[0,1,2]') t WHERE i<2000 AND i%5 IN (1,2);
             INSERT INTO contest_places SELECT 'c'||i,s.value,CASE WHEN i%5 IN (1,2) THEN s.value%3 END,s.value%3+1 FROM n,json_each('[0,1,2,3,4,5,6,7]') s WHERE i<2000;
             INSERT INTO contest_people SELECT 'c'||i,s.value,0,CASE WHEN s.value=0 THEN 8 END,'p'||((i*4+s.value)%40),'Singer '||((i*4+s.value)%40) FROM n,json_each('[0,1,2,3,4,5,6,7]') s WHERE i<2000;
             INSERT INTO contest_people SELECT 'c'||i,0,8,NULL,NULL,'Guest '||(i%50) FROM n WHERE i<2000;
             INSERT INTO contest_rounds SELECT 'c'||(i/16),i%16,CASE WHEN i%5 THEN 'a'||i END,'duel','',NULL,3,i*600+200 FROM n WHERE i<32000;
             INSERT INTO contest_singers SELECT 'c'||(i/16),i%16,s.value,s.value,(i*37+s.value*991)%10001,NULL,2-s.value,0,s.value,2*(2-s.value),100 FROM n,json_each('[0,1,2]') s WHERE i<32000;
             INSERT INTO tournaments SELECT 't'||i,i*6000+20000000,i*6000+20005000,10,'completed',1,'{}' FROM n WHERE i<200;
             INSERT INTO tournament_players SELECT 't'||i,s.value,'p'||((i+s.value)%40),'Singer '||((i+s.value)%40),s.value+1 FROM n,json_each('[0,1,2]') s WHERE i<200;
             INSERT INTO tournament_rounds SELECT 't'||(i/10),i%10,'a'||(i+40000),0,1,'',1 FROM n WHERE i<2000;
             COMMIT;",
        )
        .unwrap();
    let timed = |name: &str, read: &mut dyn FnMut()| {
        let begun = std::time::Instant::now();
        read();
        eprintln!("{name}: {:?}", begun.elapsed());
    };
    let every = Query::default;
    let singer = Query {
        player: "p7".into(),
        ..every()
    };
    let song = Query {
        song: "s7".into(),
        ..every()
    };
    let kind = Query {
        kind: Some(ContestKind::League),
        ..every()
    };
    let contest = Query {
        contest: "c777".into(),
        ..every()
    };
    for (view, name, query) in [
        (View::Overview, "all", every()),
        (View::Overview, "a singer", singer.clone()),
        (View::Contestants, "all", every()),
        (View::Contestants, "a kind", kind),
        (View::Contestants, "a song", song.clone()),
        (View::Contests, "all", every()),
        (View::Contests, "a singer", singer),
        (View::Contests, "a song", song),
        (View::Standings, "a contest", contest.clone()),
        (View::History, "a contest", contest),
    ] {
        let query = Query { view, ..query };
        timed(&format!("{view:?} of {name}"), &mut || {
            db.query(&query).unwrap();
        });
    }
    timed("one contest", &mut || {
        past(&db, "c777");
    });
    timed("one old Challenge", &mut || {
        past(&db, "t77");
    });
    timed("the kinds of a singer", &mut || {
        db.kinds_of("p7").unwrap();
    });
    timed("the profiles", &mut || {
        db.profiles("", 0).unwrap();
    });
    drop(db);
    let mut db = None;
    timed("opening", &mut || db = Some(Store::open(&path).unwrap()));
    let mut db = db.unwrap();
    timed("deleting a singer", &mut || {
        db.erase(&Erase::Singer("p7".into())).unwrap();
    });
    assert_tidy(&db);
}
