//! Top lists after a round, and the pages for artists
//! and averages.
use super::*;

fn key(start: &Start) -> String {
    fingerprint(&start.song).unwrap()
}

fn singers(names: &[&str]) -> Vec<Person> {
    let named = |name: &&str| Person::named(name.to_string());
    names.iter().map(named).collect()
}

#[test]
fn the_top_list_marks_the_round_and_shares_places() {
    let mut db = Store::memory().unwrap();
    let ann = singers(&["Ann"]);
    for (id, score) in [("a", 5000), ("b", 7000), ("c", 7000)] {
        sing(&mut db, &start(id, ann.clone()), &[score]);
    }
    let guest = start("now", vec![Person::guest("Bob".into())]);
    sing(&mut db, &guest, &[6000]);
    let lists = db.top_lists("now").unwrap();
    assert_eq!(lists.len(), 1);
    assert_eq!((lists[0].part, lists[0].difficulty.as_str()), (0, "easy"));
    let rows: Vec<_> = lists[0]
        .rows
        .iter()
        .map(|r| (r.place, r.name.as_str(), r.score, r.new))
        .collect();
    assert_eq!(
        rows,
        [
            (1, "Ann", 7000, false),
            (1, "Ann", 7000, false),
            (3, "Bob", 6000, true),
            (4, "Ann", 5000, false),
        ]
    );
    assert!(lists[0].rows.iter().all(|row| row.date == 110));
}

#[test]
fn a_round_behind_the_eighth_place_is_shown_with_its_place() {
    let mut db = Store::memory().unwrap();
    let ann = singers(&["Ann", "Bob"]);
    for i in 0..10 {
        let id = format!("old{i}");
        sing(&mut db, &start(&id, ann[..1].to_vec()), &[9000 - i * 10]);
    }
    sing(&mut db, &start("now", ann.clone()), &[100, 50]);
    let rows = &db.top_lists("now").unwrap()[0].rows;
    assert_eq!(rows.len(), TOP_ROWS + 1);
    let last = rows.last().unwrap();
    // Only the better one of the two, so that the list keeps its length.
    assert_eq!((last.place, last.score, last.new), (11, 100, true));
    assert_eq!(rows.iter().filter(|row| row.new).count(), 1);
}

#[test]
fn every_difficulty_and_part_of_a_round_has_its_list() {
    let mut db = Store::memory().unwrap();
    let people = singers(&["Ann", "Bob"]);
    let mut now = start("now", people.clone());
    now.difficulties = vec!["hard".into(), "easy".into()];
    db.start(&now).unwrap();
    let mut f = finish("now", &[4000, 8000]);
    f.difficulties = now.difficulties.clone();
    db.finish(&f).unwrap();
    let lists = db.top_lists("now").unwrap();
    let found: Vec<_> = lists
        .iter()
        .map(|l| (l.difficulty.as_str(), l.rows.len()))
        .collect();
    assert_eq!(found, [("hard", 1), ("easy", 1)]);
    let two = duet("two", &[(&people[0], 1), (&people[1], 2)]);
    sing(&mut db, &two, &[3000, 6000]);
    let lists = db.top_lists("two").unwrap();
    let parts: Vec<_> = lists.iter().map(|l| (l.part, l.rows[0].score)).collect();
    assert_eq!(parts, [(1, 3000), (2, 6000)]);
}

#[test]
fn rounds_that_do_not_count_have_no_list() {
    let mut db = Store::memory().unwrap();
    let ann = singers(&["Ann"]);
    db.start(&start("open", ann.clone())).unwrap();
    assert!(db.top_lists("open").unwrap().is_empty());
    db.start(&start("mixed", ann.clone())).unwrap();
    let mut mixed = finish("mixed", &[9999]);
    mixed.changed = true;
    db.finish(&mixed).unwrap();
    assert!(db.top_lists("mixed").unwrap().is_empty());
    db.start(&start("silent", ann.clone())).unwrap();
    let mut silent = finish("silent", &[0]);
    silent.scores[0].counted = false;
    db.finish(&silent).unwrap();
    assert!(db.top_lists("silent").unwrap().is_empty());
    assert!(db.top_lists("unknown").unwrap().is_empty());
    sing(&mut db, &start("low", ann.clone()), &[99]);
    assert!(db.top_lists("low").unwrap().is_empty());
    sing(&mut db, &start("now", ann), &[100]);
    assert_eq!(db.top_lists("now").unwrap()[0].rows.len(), 1);
}

fn other_song(id: &str, title: &str, artist: &str, players: Vec<Person>) -> Start {
    let mut start = start(id, players);
    start.song.metadata.title = title.into();
    start.song.metadata.artist = artist.into();
    start
}

#[test]
fn artists_are_ranked_by_their_rounds_and_open_their_songs() {
    let mut db = Store::memory().unwrap();
    let people = singers(&["Ann", "Bob"]);
    for (id, title, artist) in [
        ("a", "One", "The Same"),
        ("b", "Two", "the same"),
        ("c", "Three", "Other"),
    ] {
        sing(
            &mut db,
            &other_song(id, title, artist, people.clone()),
            &[100, 200],
        );
    }
    let rows = table(&db, View::Artists, "");
    assert_eq!(rows.len(), 2);
    // Two songs, two rounds, four performances.
    assert_eq!(rows[0][0], "1");
    assert_eq!(rows[0][2..5], ["2", "2", "4"].map(String::from));
    assert_eq!(rows[1][1], "Other");
}

#[test]
fn averages_have_ranks_of_their_own_for_every_difficulty() {
    let mut db = Store::memory().unwrap();
    let people = singers(&["Ann", "Bob"]);
    for (id, level, scores) in [
        ("a", "easy", [9000, 5000]),
        ("b", "easy", [2000, 6000]),
        ("c", "hard", [1000, 3000]),
    ] {
        let mut round = start(id, people.clone());
        round.difficulties = vec![level.into(); 2];
        db.start(&round).unwrap();
        let mut f = finish(id, &scores);
        f.difficulties = round.difficulties;
        db.finish(&f).unwrap();
    }
    let rows = table(&db, View::Averages, "");
    let rows: Vec<_> = rows.iter().map(|r| r[..6].join(" ")).collect();
    assert_eq!(
        rows,
        [
            "1 Ann easy 5500 9000 2",
            "1 Bob easy 5500 6000 2",
            "1 Bob hard 3000 3000 1",
            "2 Ann hard 1000 1000 1",
        ]
    );
}

#[test]
fn pages_about_the_library_never_ask_the_database() {
    let db = Store::memory().unwrap();
    {
        let view = View::NeverSung;
        assert!(view.of_library());
        let q = Query {
            view,
            ..Default::default()
        };
        assert!(db.query(&q).is_err());
    }
}

#[test]
fn a_part_that_the_song_has_lost_is_in_no_list() {
    let mut db = Store::memory().unwrap();
    let sam = Person::named("Sam".into());
    let second = duet("second", &[(&sam, 2)]);
    sing(&mut db, &second, &[9000]);
    let duet = key(&second);
    let best = |db: &Store, song: &str| db.leaders(song, 3).unwrap()[0].clone();
    assert_eq!(best(&db, &duet).len(), 1);
    db.move_song(&edit(&duet, "v1:solo", Conversion::DuetToSolo))
        .unwrap();
    assert!(best(&db, "v1:solo").is_empty());
}
