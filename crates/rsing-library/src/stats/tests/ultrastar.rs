//! Results from UltraStar and back. All names and songs are invented.

use super::*;
use crate::stats::ultrastar::*;
use crate::{SongFacts, SongIndexEntry};
use rsing_platform::config::utc_to_clock;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// The two tables as UltraStar Deluxe makes them.
const TABLES: &str = "CREATE TABLE IF NOT EXISTS [us_scores] ([SongID] INTEGER NOT NULL, [Difficulty] INTEGER NOT NULL, [TrackCount] INTEGER NOT NULL DEFAULT 1, [TrackMask] INTEGER NOT NULL DEFAULT 1, [Player] TEXT NOT NULL, [Score] INTEGER NOT NULL, [Date] INTEGER NULL);
CREATE TABLE IF NOT EXISTS [us_songs] ([ID] INTEGER PRIMARY KEY, [Artist] TEXT NOT NULL, [Title] TEXT NOT NULL, [TimesPlayed] INTEGER NOT NULL, [Rating] INTEGER NULL, [VideoRatioAspect] INTEGER NULL, [VideoWidth] INTEGER NULL, [VideoHeight] INTEGER NULL, [LyricPosition] INTEGER NULL, [LyricAlpha] INTEGER NULL, [LyricSingFillColor] TEXT NULL, [LyricActualFillColor] TEXT NULL, [LyricNextFillColor] TEXT NULL, [LyricSingOutlineColor] TEXT NULL, [LyricActualOutlineColor] TEXT NULL, [LyricNextOutlineColor] TEXT NULL);
CREATE TABLE IF NOT EXISTS [us_statistics_info] ([ResetTime] INTEGER);
PRAGMA user_version = 2;";
const DAY: i64 = 1_768_478_400;

struct Folder(tempfile::TempDir);

impl Folder {
    fn new() -> Self {
        Self(tempfile::tempdir().unwrap())
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.path().join(name)
    }
    /// A database with songs and scores, written as SQL.
    fn database(&self, sql: &str) -> PathBuf {
        let path = self.file("Ultrastar.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch(TABLES).unwrap();
        db.execute_batch(sql).unwrap();
        path
    }
}

/// The synthetic song of the other tests, a duet of the same name, and others.
fn example(folder: &Folder) -> PathBuf {
    folder.database(&format!(
        "INSERT INTO us_songs(ID,Artist,Title,TimesPlayed) VALUES (1,'test','SYNTHETIC',3),(2,'Nobody','Gone',1);
         INSERT INTO us_scores VALUES (1,0,1,1,'Ada',9000,{DAY}),(1,0,1,1,'Ada',7000,{DAY}+60),
         (1,0,1,1,'Bo',8000,NULL),(1,0,2,2,'Bo',5000,{DAY}),(2,2,1,1,'Bo',4000,{DAY}),
         (1,0,1,1,'Bo',8000,NULL);"
    ))
}

fn song(artist: &str, title: &str, key: &str, duet: bool) -> SongIndexEntry {
    SongIndexEntry {
        title: title.into(),
        artist: artist.into(),
        lyrics: Default::default(),
        txt_path: format!("{key}.txt").into(),
        folder: ".".into(),
        metadata: Default::default(),
        medley: None,
        category: String::new(),
        audio: None,
        video: None,
        cover: None,
        background: None,
        facts: SongFacts {
            key: key.into(),
            duet,
            ..Default::default()
        },
    }
}

fn key(start: &Start) -> String {
    fingerprint(&start.song).unwrap()
}

/// The solo song and the duet of the other tests.
fn names() -> SongNames {
    let solo = key(&start("a", vec![Person::guest("A".into())]));
    let two = key(&duet("b", &[(&Person::guest("A".into()), 1)]));
    SongNames::new(&[
        song("Test", "Synthetic", &solo, false),
        song("Test", "Synthetic", &two, true),
    ])
}

fn import(db: &mut Store, path: &Path, names: &SongNames, people: &[(&str, &Person)]) {
    let people = people
        .iter()
        .map(|(name, person)| (name.to_string(), (*person).clone()))
        .collect();
    let preview = Preview::new(read(path).unwrap(), names);
    db.import(&preview.import(people, [])).unwrap();
}

#[test]
fn a_file_is_read_with_its_voices_and_dates_and_stays_as_it_is() {
    let folder = Folder::new();
    let path = example(&folder);
    let before = std::fs::read(&path).unwrap();
    let source = read(&path).unwrap();
    assert_eq!((source.scores.len(), source.unusable), (6, 0));
    let first = &source.scores[0];
    assert_eq!((first.name.as_str(), first.score), ("Ada", 9000));
    assert_eq!(
        (first.clock, first.track, first.difficulty),
        (DAY, 0, "easy")
    );
    assert_eq!(source.scores[3].track, 2);
    assert_eq!(source.scores[4].difficulty, "hard");
    // The same result twice, both without a date.
    assert_eq!((source.scores[2].repeat, source.scores[5].repeat), (0, 1));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn an_old_file_has_neither_dates_nor_voices_and_other_letters() {
    let folder = Folder::new();
    let path = folder.file("old.db");
    let db = Connection::open(&path).unwrap();
    db.execute_batch(
        "CREATE TABLE US_Scores (SongID INT(11), Difficulty INT(1), Player VARCHAR(150), Score INT(5));
         CREATE TABLE US_Songs (ID INTEGER PRIMARY KEY, Artist VARCHAR(255), Title VARCHAR(255), TimesPlayed INT(5));
         INSERT INTO US_Songs VALUES (1,CAST(x'42E46E6400' AS TEXT),'Lied',1);
         INSERT INTO US_Scores VALUES (1,1,CAST(x'4DFC6C6C657200' AS TEXT),5000);",
    )
    .unwrap();
    drop(db);
    let source = read(&path).unwrap();
    let score = &source.scores[0];
    assert_eq!(
        (score.artist.as_str(), score.name.as_str()),
        ("Bänd", "Müller")
    );
    assert_eq!(
        (score.clock, score.track, score.difficulty),
        (0, 0, "medium")
    );
}

#[test]
fn what_makes_no_sense_is_counted_and_a_strange_file_is_refused() {
    let folder = Folder::new();
    let path = folder.database(
        "INSERT INTO us_songs(ID,Artist,Title,TimesPlayed) VALUES (1,'A','B',1);
         INSERT INTO us_scores VALUES (1,3,1,1,'Ada',9000,NULL),(1,0,1,1,'Ada',10001,NULL),
         (1,0,1,1,'Ada',0,NULL),(1,0,2,3,'Ada',5000,NULL),(1,0,1,1,'',5000,NULL),(1,0,1,1,'Ada',5000,'NULL');",
    );
    let source = read(&path).unwrap();
    assert_eq!((source.scores.len(), source.unusable), (1, 5));
    // UltraStar itself wrote this word when it converted its oldest files.
    assert_eq!(source.scores[0].clock, 0);

    let text = folder.file("text.db");
    std::fs::write(
        &text,
        "This is a text and no database, even though it is long enough.".repeat(20),
    )
    .unwrap();
    assert_eq!(read(&text), Err(ReadError::Foreign));
    let empty = folder.file("empty.db");
    std::fs::write(&empty, "").unwrap();
    assert_eq!(read(&empty), Err(ReadError::Foreign));
    // The statistics of this game are no file of UltraStar.
    let own = folder.file("statistics.db");
    drop(Store::open(&own).unwrap());
    assert_eq!(read(&own), Err(ReadError::Foreign));
    assert!(matches!(
        read(&folder.file("gone.db")),
        Err(ReadError::Unreadable(_))
    ));
    assert!(!folder.file("gone.db").exists());
}

#[test]
fn a_song_is_found_by_its_names_and_several_charts_are_a_question() {
    let names = SongNames::new(&[
        song("Band", "Song", "one", false),
        song("Band", "Song", "duet", true),
        song("BAND", "song", "loud", false),
        song("Käfer", "Lied", "a", false),
        song("Käfer", "Lied", "b", false),
        song("Käfer", "Lied", "b", false),
    ]);
    let one = |key: &str| Match::One(key.into());
    // The exact spelling wins over another one.
    assert_eq!(names.find("Band", "Song", false), one("one"));
    assert_eq!(names.find("BAND", "song", false), one("loud"));
    assert_eq!(names.find("band", "SONG", true), one("duet"));
    let both = Match::Several(vec!["a".into(), "b".into()]);
    assert_eq!(names.find("kafer", "lied", false), both);
    assert_eq!(names.find("Band", "Other", false), Match::None);
}

#[test]
fn the_preview_says_what_would_happen() {
    let folder = Folder::new();
    let source = read(&example(&folder)).unwrap();
    let preview = Preview::new(source.clone(), &names());
    assert_eq!((preview.fitting, preview.missing), (5, 1));
    assert_eq!(preview.singers, [("Bo".into(), 4), ("Ada".into(), 2)]);
    let several = SongNames::new(&[
        song("Test", "Synthetic", "a", false),
        song("Test", "Synthetic", "b", false),
    ]);
    let preview = Preview::new(source, &several);
    assert_eq!((preview.fitting, preview.missing), (0, 2));
    let unclear = &preview.unclear[0];
    assert_eq!((unclear.scores, unclear.charts.len()), (4, 2));
}

#[test]
fn imported_results_stand_in_the_lists_and_count_as_records_and_plays() {
    let folder = Folder::new();
    let path = example(&folder);
    let (ada, kim) = (Person::named("Ada K".into()), Person::named("Kim".into()));
    let mut db = Store::memory().unwrap();
    let round = start("round", vec![kim.clone()]);
    let song = key(&round);
    sing(&mut db, &round, &[6000]);
    import(&mut db, &path, &names(), &[("Ada", &ada)]);
    let counted = Imported {
        all: 6,
        without_song: 1,
    };
    assert_eq!(db.imported().unwrap(), counted);

    let easy = |db: &Store| -> Vec<(String, i64)> {
        let [easy, ..] = db.leaders(&song, 9).unwrap();
        easy.into_iter().map(|r| (r.name, r.score)).collect()
    };
    let row = |name: &str, score| (name.to_string(), score);
    let best = [row("Ada K", 9000), row("Bo", 8000), row("Kim", 6000)];
    assert_eq!(easy(&db), best);
    let top = db.top_lists("round").unwrap();
    let rows: Vec<_> = top[0]
        .rows
        .iter()
        .map(|r| (r.place, &*r.name, r.new))
        .collect();
    assert_eq!(rows.first(), Some(&(1, "Ada K", false)));
    assert_eq!(rows.last(), Some(&(5, "Kim", true)));

    // They are records, own best results and plays.
    assert_eq!(
        db.record_holder(&song, 0, "easy").unwrap(),
        Some((9000, "Ada K".into()))
    );
    let history = db.song_history(ada.id.as_deref()).unwrap();
    let past = history.get(&song).unwrap();
    // One here, and there two with a date and two of which nobody knows the date.
    assert_eq!(past.plays, 5);
    for best in [&past.own, &past.best] {
        let best = best[0][0].as_ref().unwrap();
        assert_eq!((&*best.name, best.score), ("Ada K", 9000));
    }
    let of_kim = db.song_history(kim.id.as_deref()).unwrap();
    let own = &of_kim.get(&song).unwrap().own;
    assert_eq!(own[0][0].as_ref().unwrap().score, 6000);
    sing(&mut db, &start("second", vec![kim]), &[6500]);
    assert_eq!(db.records_before("second").unwrap(), [Some(9000)]);
    assert_eq!(db.average(ada.id.as_ref().unwrap(), 5, 1).unwrap(), None);
    // The duet is a chart of its own. A song that is not there opens nothing.
    let songs = table(&db, View::Songs, "");
    let songs: Vec<_> = songs.iter().map(|row| row[1..5].join("|")).collect();
    assert_eq!(
        songs,
        [
            "Synthetic|Test|6|6",
            "Gone|Nobody|1|1",
            "SYNTHETIC|test|1|1"
        ]
    );
    let query = |view| Query {
        view,
        ..Default::default()
    };
    let keys = db.query(&query(View::Songs)).unwrap().rows;
    let keys: Vec<_> = keys.iter().map(|row| &*row.key).collect();
    let two = key(&duet("b", &[(&Person::guest("A".into()), 1)]));
    assert_eq!(keys, [&*song, "", &*two]);
    let artists = table(&db, View::Artists, "");
    let artists: Vec<_> = artists.iter().map(|row| row[1..5].join("|")).collect();
    assert_eq!(artists, ["Test|7|2|7", "Nobody|1|1|1"]);
    // Everybody has a page and finds there what was counted.
    let players = table(&db, View::Players, "");
    let players: Vec<_> = players.iter().map(|row| row[1..4].join("|")).collect();
    assert_eq!(players, ["Bo|4|3", "Ada K|2|1", "Kim|2|1"]);
    let page = |song: &str, player: &Person| {
        let query = Query {
            song: song.into(),
            player: player.id.clone().unwrap_or_default(),
            ..query(View::History)
        };
        let rows = db.query(&query).unwrap().rows.into_iter();
        rows.map(|row| (row.key, row.cells[4].text()))
            .collect::<Vec<_>>()
    };
    let imported = (String::new(), "UltraStar".to_string());
    assert_eq!(page("", &ada), [imported.clone(), imported]);
    assert_eq!(page(&song, &Person::guest("all".into())).len(), 6);
    // The page of everything has its own place for them.
    assert_eq!(table(&db, View::History, "").len(), 2);
    assert_eq!(db.average(ada.id.as_ref().unwrap(), 5, 1).unwrap(), None);

    // The page of all records has the best of both games, one row for each part.
    let records = table(&db, View::Highscores, "");
    let best: Vec<_> = records.iter().map(|row| (&*row[2], &*row[3])).collect();
    assert_eq!(best, [("Ada K", "9000"), ("Bo", "5000")]);
    let overview = db.query(&Query::default()).unwrap();
    assert_eq!(overview.highlights[2][0].value, 9000);
    // The charts tell both games apart.
    let share = overview.charts.points[9];
    assert_eq!((share.here, share.ultrastar), (0, 1));
    let sung: Vec<_> = overview.charts.activity.iter().map(|c| c.results).collect();
    // Of six results two have no date.
    assert_eq!(sung.iter().map(|s| s.ultrastar).sum::<i64>(), 4);
    assert_eq!(overview.summary[5], ("Results from UltraStar", 6));
    let totals: Vec<_> = overview.summary.iter().map(|(_, n)| *n).collect();
    assert_eq!(totals, [8, 8, 3, 3, 0, 6], "both games");
    assert_eq!(overview.highlights[0][0].value, 6);

    // Who sang in both games is there once, with the better result of the two.
    let mut both = Store::memory().unwrap();
    sing(&mut both, &start("own", vec![ada.clone()]), &[9500]);
    import(&mut both, &path, &names(), &[("Ada", &ada)]);
    assert_eq!(easy(&both), [row("Ada K", 9500), row("Bo", 8000)]);

    // The page of the song has them in a group of their own.
    let page = table(&db, View::Highscores, &song);
    let rows: Vec<_> = page
        .iter()
        .map(|r| (r[0].as_str(), r[1].as_str(), r[4].as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("1", "Kim", "1"),
            ("1", "Ada K", "UltraStar"),
            ("2", "Bo", "UltraStar")
        ]
    );
    // Their own page also has the song that is not there, and a line for no date.
    let page = table(&db, View::Imported, "");
    assert_eq!(page.len(), 6);
    assert_eq!(&page[0][..4], ["Gone", "Nobody", "Bo", "4000"]);
    assert!(page.iter().any(|row| row[5] == "—"));
}

#[test]
fn a_second_import_changes_answers_and_adds_nothing() {
    let folder = Folder::new();
    let path = example(&folder);
    let ada = Person::named("Ada K".into());
    let mut db = Store::memory().unwrap();
    assert_eq!(db.singers().unwrap(), Singers::default());
    import(&mut db, &path, &names(), &[]);
    // To keep a name is an answer, too.
    let known = db.singers().unwrap().known;
    assert_eq!(known, [("Ada".into(), None), ("Bo".into(), None)].into());
    import(&mut db, &path, &names(), &[("Ada", &ada)]);
    assert_eq!(db.imported().unwrap().all, 6);
    let singers = db.singers().unwrap();
    assert_eq!(singers.profiles.as_slice(), std::slice::from_ref(&ada));
    assert_eq!(singers.known["Ada"], Some(ada.clone()));
    let solo = key(&start("a", vec![Person::guest("A".into())]));
    let song = |duet| ("test".to_string(), "SYNTHETIC".to_string(), duet);
    assert_eq!(
        (singers.songs.len(), &singers.songs[&song(false)]),
        (2, &solo)
    );
    // A library without the songs takes nothing away from what is known.
    import(&mut db, &path, &SongNames::default(), &[("Ada", &ada)]);
    assert_eq!(db.imported().unwrap().without_song, 1);
    db.delete_profile(ada.id.as_ref().unwrap()).unwrap();
    let singers = db.singers().unwrap();
    assert_eq!((singers.profiles.len(), &singers.known["Ada"]), (0, &None));
    db.remove_imports().unwrap();
    assert_eq!(db.imported().unwrap(), Imported::default());
}

#[test]
fn results_wait_for_their_song() {
    let folder = Folder::new();
    let path = example(&folder);
    let mut db = Store::memory().unwrap();
    import(&mut db, &path, &SongNames::default(), &[]);
    assert_eq!(db.imported().unwrap().without_song, 6);
    db.connect_imports(&names()).unwrap();
    assert_eq!(db.imported().unwrap().without_song, 1);
    let song = key(&start("a", vec![Person::guest("A".into())]));
    assert_eq!(db.leaders(&song, 9).unwrap()[0].len(), 2);
}

#[test]
fn results_of_a_chart_that_is_gone_find_the_one_that_is_there() {
    let folder = Folder::new();
    let mut db = Store::memory().unwrap();
    let chart = |key: &str| SongNames::new(&[song("Test", "Synthetic", key, false)]);
    import(&mut db, &example(&folder), &chart("old"), &[]);
    let found = |db: &Store, key: &str| db.leaders(key, 9).unwrap()[0].len();
    assert_eq!(found(&db, "old"), 2);
    // An empty library is one that nobody has read yet, or a disk that is not there.
    db.connect_imports(&SongNames::default()).unwrap();
    assert_eq!(found(&db, "old"), 2);
    // Whatever fits stays where it is, also if there is a choice now.
    let both = [
        song("Test", "Synthetic", "old", false),
        song("Test", "Synthetic", "new", false),
    ];
    db.connect_imports(&SongNames::new(&both)).unwrap();
    assert_eq!(found(&db, "old"), 2);
    db.connect_imports(&chart("new")).unwrap();
    assert_eq!((found(&db, "old"), found(&db, "new")), (0, 2));
}

#[test]
fn own_results_are_known_after_a_change_of_the_song_and_in_another_country() {
    let folder = Folder::new();
    let ada = Person::named("Ada".into());
    let mut db = Store::memory().unwrap();
    sing(&mut db, &start("solo", vec![ada.clone()]), &[6000]);
    let path = db
        .export(&folder.file("own.db"))
        .map(|_| folder.file("own.db"));
    let path = path.unwrap();
    // The solo song becomes a duet, and has another key.
    let old = key(&start("a", vec![Person::guest("A".into())]));
    let change = SongMove {
        old,
        new: "pair".into(),
        title: "Synthetic".into(),
        artist: "Test".into(),
        conversion: Conversion::SoloToDuet,
        chart: "song.txt".into(),
        shared: false,
    };
    db.move_song(&change).unwrap();
    import(&mut db, &path, &names(), &[]);
    assert_eq!(db.imported().unwrap().all, 0);
    // The clock of the other computer is five and three quarter hours ahead.
    let file = Connection::open(&path).unwrap();
    let ahead = |seconds: i64| {
        let sql = "UPDATE us_scores SET Date=Date+?1";
        file.execute(sql, [seconds]).unwrap();
    };
    ahead(5 * 3600 + 2700);
    import(&mut db, &path, &names(), &[]);
    assert_eq!(db.imported().unwrap().all, 0);
    // Somebody else with the same points, and another time, are other results.
    file.execute("UPDATE us_scores SET Player='Bo'", [])
        .unwrap();
    import(&mut db, &path, &names(), &[]);
    assert_eq!(db.imported().unwrap().all, 1);
    file.execute("UPDATE us_scores SET Player='Ada'", [])
        .unwrap();
    ahead(60);
    import(&mut db, &path, &names(), &[]);
    assert_eq!(db.imported().unwrap().all, 2);
}

#[test]
fn a_date_in_the_future_leaves_room_for_the_others() {
    let folder = Folder::new();
    let path = folder.database(&format!(
        "INSERT INTO us_songs(ID,Artist,Title,TimesPlayed) VALUES (1,'A','B',1);
         INSERT INTO us_scores VALUES (1,0,1,1,'Ada',9000,{DAY}),(1,0,1,1,'Ada',8000,9999999999);"
    ));
    let mut db = Store::memory().unwrap();
    import(&mut db, &path, &names(), &[]);
    let page = db.query(&Query::default()).unwrap();
    assert_eq!(page.charts.activity.len(), 7);
    let ada = Query {
        view: View::History,
        player: "name ada".into(),
        ..Default::default()
    };
    // The line of a singer knows both games.
    assert_eq!(db.query(&ada).unwrap().charts.progress.len(), 2);
}

#[test]
fn imported_results_follow_an_edited_song() {
    let folder = Folder::new();
    let path = example(&folder);
    let mut db = Store::memory().unwrap();
    import(&mut db, &path, &names(), &[]);
    let two = key(&duet("b", &[(&Person::guest("A".into()), 1)]));
    let change = |old: &str, new: &str, conversion| SongMove {
        old: old.into(),
        new: new.into(),
        title: "Synthetic".into(),
        artist: "Test".into(),
        conversion,
        chart: "song.txt".into(),
        shared: false,
    };
    let solo = key(&start("a", vec![Person::guest("A".into())]));
    db.move_song(&change(&solo, "new", Conversion::Same))
        .unwrap();
    assert_eq!(db.leaders("new", 9).unwrap()[0].len(), 2);
    // The second voice is gone, and its result waits.
    db.move_song(&change(&two, "alone", Conversion::DuetToSolo))
        .unwrap();
    assert!(db.leaders("alone", 9).unwrap()[0].is_empty());
    assert_eq!(db.imported().unwrap().without_song, 2);
    db.move_song(&change("new", "pair", Conversion::SoloToDuet))
        .unwrap();
    assert!(db.leaders("pair", 9).unwrap()[0]
        .iter()
        .all(|r| r.part == 1));
}

/// Artist, title, singer, difficulty, number of voices, voice, score and date.
type Score = (String, String, String, i64, i64, i64, i64, Option<i64>);

/// What later versions of UltraStar do once with a file of version 1.
const WITHOUT_ZEROS: &str = "UPDATE us_scores SET Player=CAST(substr(CAST(Player AS BLOB),1,length(CAST(Player AS BLOB))-1) AS TEXT) WHERE substr(CAST(Player AS BLOB),-1)=x'00';
UPDATE us_songs SET Artist=CAST(substr(CAST(Artist AS BLOB),1,length(CAST(Artist AS BLOB))-1) AS TEXT) WHERE substr(CAST(Artist AS BLOB),-1)=x'00';
UPDATE us_songs SET Title=CAST(substr(CAST(Title AS BLOB),1,length(CAST(Title AS BLOB))-1) AS TEXT) WHERE substr(CAST(Title AS BLOB),-1)=x'00';";

/// Every score of a file with the names of its song.
fn content(path: &Path) -> Vec<Score> {
    let db = Connection::open(path).unwrap();
    db.execute_batch(WITHOUT_ZEROS).unwrap();
    let mut rows = db
        .prepare(
            "SELECT o.Artist,o.Title,s.Player,s.Difficulty,s.TrackCount,s.TrackMask,s.Score,s.Date
             FROM us_scores s JOIN us_songs o ON o.ID=s.SongID ORDER BY 1,2,3,7,8",
        )
        .unwrap();
    let rows = rows.query_map([], |r| {
        Ok((
            r.get(0)?,
            r.get(1)?,
            r.get(2)?,
            r.get(3)?,
            r.get(4)?,
            r.get(5)?,
            r.get(6)?,
            r.get(7)?,
        ))
    });
    rows.unwrap().collect::<rusqlite::Result<_>>().unwrap()
}

#[test]
fn an_exported_file_has_the_tables_of_ultrastar() {
    let columns = |db: &Connection, table: &str| {
        let mut rows = db
            .prepare("SELECT name,type,\"notnull\",pk FROM pragma_table_info(?1)")
            .unwrap();
        let rows = rows.query_map(params![table], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, i64>(2)?,
                r.get::<_, i64>(3)?,
            ))
        });
        rows.unwrap().collect::<rusqlite::Result<Vec<_>>>().unwrap()
    };
    let folder = Folder::new();
    let theirs = Connection::open(folder.database("")).unwrap();
    let ours = Store::memory()
        .unwrap()
        .export_into(folder.0.path())
        .unwrap();
    let (ours, _) = ours;
    assert_eq!(ours, folder.file("Ultrastar (2).db"), "nothing is replaced");
    let ours = Connection::open(ours).unwrap();
    for table in ["us_scores", "us_songs", "us_statistics_info"] {
        let (ours, theirs) = (columns(&ours, table), columns(&theirs, table));
        assert!(!ours.is_empty());
        assert_eq!(ours, theirs, "{table}");
    }
    let version: i64 = ours
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    // UltraStar makes the rest itself, and all of it has to go without an error.
    ours.execute_batch(TABLES).unwrap();
    let info: i64 = ours
        .query_row("SELECT count(*) FROM us_statistics_info", [], |r| r.get(0))
        .unwrap();
    assert_eq!(info, 1);
}

#[test]
fn every_version_of_ultrastar_finds_the_songs_of_an_exported_file() {
    let folder = Folder::new();
    let mut db = Store::memory().unwrap();
    sing(
        &mut db,
        &start("a", vec![Person::guest("Ada".into())]),
        &[5000],
    );
    let (path, _) = db.export_into(folder.0.path()).unwrap();
    let file = Connection::open(path).unwrap();
    let find = |artist: &str, title: &str| -> i64 {
        let query = "SELECT count(*) FROM us_scores WHERE SongID=(SELECT ID FROM us_songs WHERE Artist=?1 AND Title=?2)";
        file.query_row(query, [artist, title], |r| r.get(0))
            .unwrap()
    };
    // Up to 2026.4 it asks with a zero at the end, later without.
    assert_eq!(find("Test\0", "Synthetic\0"), 1);
    assert_eq!(find("Test", "Synthetic"), 0);
    file.execute_batch(WITHOUT_ZEROS).unwrap();
    assert_eq!(find("Test", "Synthetic"), 1);
}

#[test]
fn own_and_imported_results_go_back_and_come_again_without_doubles() {
    let folder = Folder::new();
    let path = example(&folder);
    let (ada, kim) = (Person::named("Ada K".into()), Person::named("Kim".into()));
    let mut db = Store::memory().unwrap();
    import(&mut db, &path, &names(), &[("Ada", &ada)]);
    // Untouched, the file comes back as it was.
    let (same, _) = db.export_into(folder.0.path()).unwrap();
    assert_eq!(content(&same), content(&path));
    // Two dates, and two results that nobody can assign to a round.
    let file = Connection::open(&same).unwrap();
    let plays = |title: &str| -> i64 {
        let sql = "SELECT TimesPlayed FROM us_songs WHERE Title=?1";
        file.query_row(sql, [title], |r| r.get(0)).unwrap()
    };
    assert_eq!((plays("SYNTHETIC"), plays("Gone")), (4, 1));

    sing(&mut db, &start("solo", vec![ada, kim.clone()]), &[6000, 0]);
    sing(
        &mut db,
        &duet("duet", &[(&kim, 1), (&Person::guest("Lu".into()), 2)]),
        &[3000, 2000],
    );
    // Neither a changed difficulty nor a song that was left counts.
    db.start(&start("mixed", vec![kim.clone()])).unwrap();
    db.finish(&Finish {
        changed: true,
        ..finish("mixed", &[9999])
    })
    .unwrap();
    db.start(&start("left", vec![kim])).unwrap();
    db.finish(&Finish {
        status: "aborted".into(),
        ..finish("left", &[9998])
    })
    .unwrap();
    let (path, _) = db.export_into(folder.0.path()).unwrap();
    let all = content(&path);
    assert_eq!(all.len(), 6 + 3);
    let clock = Some(utc_to_clock(110));
    let row = |song: (&str, &str), name: &str, tracks, mask, score| {
        (
            song.0.to_string(),
            song.1.to_string(),
            name.to_string(),
            0,
            tracks,
            mask,
            score,
            clock,
        )
    };
    // Song and singer have the names that UltraStar knows.
    let known = ("test", "SYNTHETIC");
    assert!(all.contains(&row(known, "Ada", 1, 1, 6000)), "{all:?}");
    assert!(all.contains(&row(known, "Kim", 2, 1, 3000)));
    assert!(all.contains(&row(known, "Lu", 2, 2, 2000)));

    import(&mut db, &path, &names(), &[]);
    assert_eq!(db.imported().unwrap().all, 6);
    // On another computer they are all from UltraStar.
    let mut other = Store::memory().unwrap();
    import(&mut other, &path, &names(), &[]);
    assert_eq!(other.imported().unwrap().all, 9);
    assert!(!folder.file("Ultrastar.db.tmp").exists());
}

#[test]
fn equal_results_are_neither_lost_nor_doubled_between_two_parts_of_a_list() {
    let db = Store::memory().unwrap();
    let count = ROWS_READ + 60;
    for i in 0..count {
        let sql =
            "INSERT INTO imported_scores VALUES('Band',?1,0,'easy','Bo',5000,0,0,NULL,0,NULL,0,1)";
        db.db
            .execute(sql, [format!("Song {}", (i * 7) % count)])
            .unwrap();
    }
    for view in [View::Imported, View::Songs] {
        for sort_column in [None, Some(3)] {
            let part = |first| {
                let query = Query {
                    view,
                    first,
                    sort_column,
                    ..Default::default()
                };
                let page = db.query(&query).unwrap();
                assert_eq!(page.total, count, "also those that are not read yet");
                let rows = page.rows.into_iter();
                rows.map(|row| row.cells.iter().map(|c| c.text()).collect::<Vec<_>>())
                    .collect::<Vec<_>>()
            };
            let (start, end) = (part(0), part(150));
            assert_eq!((start.len(), end.len()), (ROWS_READ, count - 150));
            assert_eq!(
                start[150..],
                end[..ROWS_READ - 150],
                "{view:?} {sort_column:?}"
            );
        }
    }
}
