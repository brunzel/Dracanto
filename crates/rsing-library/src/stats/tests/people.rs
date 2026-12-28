//! A singer counts the same with a profile and without one.

use super::*;

fn guest(name: &str) -> Person {
    Person::guest(name.into())
}

/// The first cells of all rows of a page.
fn rows(db: &Store, q: &Query, cells: usize) -> Vec<String> {
    let page = db.query(q).unwrap();
    let text = |row: &Row| {
        let cells: Vec<_> = row.cells.iter().take(cells).map(Cell::text).collect();
        cells.join(" ")
    };
    page.rows.iter().map(text).collect()
}

fn view(view: View) -> Query {
    Query {
        view,
        ..Default::default()
    }
}

#[test]
fn a_name_without_a_profile_has_a_row_an_average_and_a_page() {
    let mut db = Store::memory().unwrap();
    let ada = Person::named("Ada".into());
    sing(
        &mut db,
        &start("a", vec![ada, guest("Bärbel")]),
        &[4000, 6000],
    );
    sing(&mut db, &start("b", vec![guest("BÄRBEL ")]), &[8000]);
    assert_eq!(
        rows(&db, &view(View::Players), 3),
        ["1 Bärbel 2", "2 Ada 1"]
    );
    assert_eq!(
        rows(&db, &view(View::Averages), 5),
        ["1 Bärbel easy 7000 8000", "2 Ada easy 4000 4000"]
    );
    let page = db.query(&view(View::Overview)).unwrap();
    assert!(page.summary.contains(&("Players", 2)));
    assert_eq!(page.highlights[1][0].name, "Bärbel");
    // The key of the row opens the page of the singer.
    let key = db.query(&view(View::Players)).unwrap().rows[0].key.clone();
    let own = Query {
        player: key,
        ..view(View::History)
    };
    let own = db.query(&own).unwrap();
    assert_eq!((own.total, own.charts.progress.len()), (2, 2));
}

#[test]
fn the_same_name_is_the_same_singer_with_and_without_a_profile() {
    let mut db = Store::memory().unwrap();
    let alex = Person::named("Alex".into());
    let id = alex.id.clone().unwrap();
    sing(&mut db, &start("a", vec![alex.clone()]), &[4000]);
    sing(&mut db, &start("b", vec![guest("alex")]), &[8000]);
    assert_eq!(rows(&db, &view(View::Players), 3), ["1 Alex 2"]);
    assert_eq!(db.average(&id, 5, 1).unwrap(), Some(6000.0));
    let song = fingerprint(&start("", vec![]).song).unwrap();
    let past = db.song_history(Some(&id)).unwrap();
    assert_eq!(
        past.get(&song).unwrap().own[0][0].as_ref().unwrap().score,
        8000
    );
    let best = &db.leaders(&song, 3).unwrap()[0];
    assert_eq!((best.len(), best[0].score), (1, 8000));
    // Deleting the profile takes nothing apart, and a new one of this name goes on.
    db.delete_profile(&id).unwrap();
    assert_eq!(rows(&db, &view(View::Players), 3), ["1 Alex 2"]);
    sing(
        &mut db,
        &start("c", vec![Person::named("Alex".into())]),
        &[1000],
    );
    let counts: Vec<_> = db.query(&view(View::Players)).unwrap().rows;
    let counts: Vec<_> = counts.iter().map(|row| row.cells[2].text()).collect();
    assert_eq!(counts, ["2", "1"]);
}

#[test]
fn a_challenge_counts_for_names_without_a_profile() {
    let mut db = Store::memory().unwrap();
    let people = vec![Person::named("Ada".into()), guest("Bob")];
    let tournament = Tournament {
        id: "t".into(),
        players: people.clone(),
        rounds: 1,
        started: 100,
    };
    db.tournament(&tournament).unwrap();
    let standings = Query {
        tournament: "t".into(),
        ..view(View::Standings)
    };
    let page = db.query(&standings).unwrap();
    let bob = page.rows.iter().find(|row| row.cells[1].text() == "Bob");
    let own = Query {
        player: bob.unwrap().key.clone(),
        ..view(View::Tournaments)
    };
    assert_eq!(db.query(&own).unwrap().total, 1);
}

#[test]
fn averages_and_the_own_scores_cover_both_games() {
    let mut db = Store::memory().unwrap();
    sing(&mut db, &start("a", vec![guest("Kira")]), &[4000]);
    let score = |name: &str, title: &str, score: i64, ended: i64| {
        let add = "INSERT INTO imported_scores
             (artist,title,track,difficulty,name,score,clock,repeat,song,part,player,ended,imported)
             VALUES ('Test',?1,0,'easy',?2,?3,?4,0,NULL,0,NULL,?4,1)";
        let values = rusqlite::params![title, name, score, ended];
        db.db.execute(add, values).unwrap();
    };
    // Neither a song in the library nor a date is needed.
    score("KIRA", "One", 6000, 50);
    score("Kira", "Two", 8000, 0);
    score("Dirk", "One", 7000, 50);
    assert_eq!(
        rows(&db, &view(View::Averages), 7),
        ["1 Dirk easy 7000 7000 1 1", "2 Kira easy 6000 8000 3 3"]
    );
    // The two games have different rules, so the page of a singer keeps them apart.
    let own = Query {
        player: "name kira".into(),
        ..view(View::PlayerScores)
    };
    assert_eq!(
        rows(&db, &own, 6),
        ["easy 1 1 1 4000 4000", "easy UltraStar 2 2 8000 7000"]
    );
}
