//! Playlists: their file, their songs in the library, and `.upl` files.

use rsing_library::playlists::{
    export_playlist, import_playlist, load_playlists, read_upl, save_playlists, write_upl,
    NameProblem, PlaylistSong, SongFinder, NAME_MAX,
};
use rsing_library::{playlist_songs, Playlist, Playlists, SongIndexEntry};

fn song(artist: &str, title: &str) -> SongIndexEntry {
    SongIndexEntry {
        medley: None,
        title: title.into(),
        lyrics: Default::default(),
        artist: artist.into(),
        txt_path: format!("{title}.txt").into(),
        folder: ".".into(),
        metadata: Default::default(),
        category: "Pop".into(),
        audio: None,
        video: None,
        cover: None,
        background: None,
        facts: rsing_library::SongFacts {
            key: format!("v1:{artist}/{title}"),
            ..Default::default()
        },
    }
}

/// A song that nobody has seen in a library yet.
fn named(artist: &str, title: &str) -> PlaylistSong {
    PlaylistSong {
        key: String::new(),
        artist: artist.into(),
        title: title.into(),
    }
}

fn titles(list: &Playlist) -> Vec<&str> {
    list.songs.iter().map(|song| song.title.as_str()).collect()
}

#[test]
fn playlists_round_trip() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("data").join("playlists.json");
    assert_eq!(load_playlists(&path), (Playlists::default(), None));
    let mut lists = Playlists::default();
    let party = lists.create("  Party \n 2026 ").unwrap();
    lists.create("Ruhig").unwrap();
    assert!(lists.add(party, &song("Ann", "Größe \"1\"")));
    save_playlists(&lists, &path).unwrap();
    assert_eq!(load_playlists(&path), (lists.clone(), None));
    assert_eq!(lists.all()[0].name, "Party 2026");
    let folder = path.parent().unwrap();
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn a_damaged_part_of_the_file_costs_only_itself() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("playlists.json");
    let text = r#"{"version": 1, "future": true, "playlists": [
        {"name": "A", "songs": [{"key": "k", "artist": 5, "title": "T"}, 7, {}, {"title": "U"}]},
        "nothing", {"name": "no songs"}, {"songs": []}, {"name": "a", "songs": []}
    ]}"#;
    std::fs::write(&path, text).unwrap();
    let (lists, report) = load_playlists(&path);
    assert_eq!(report, None);
    // Lists without a name or with a used one get a free name.
    let names: Vec<_> = lists.all().iter().map(|list| list.name.as_str()).collect();
    assert_eq!(names, ["A", "Playlist", "a 2"]);
    assert_eq!(titles(&lists.all()[0]), ["T", "U"]);
    assert_eq!(lists.all()[0].songs[0].key, "k");
}

#[test]
fn an_unusable_file_is_kept_and_reported() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("playlists.json");
    for text in [
        "{",
        "[]",
        "{}",
        r#"{"version": 2, "playlists": []}"#,
        r#"{"playlists": {}}"#,
    ] {
        std::fs::write(&path, text).unwrap();
        let (lists, report) = load_playlists(&path);
        assert!(lists.is_empty() && report.is_some(), "{text}");
        let backup = folder.path().join("playlists.json.bak");
        assert_eq!(std::fs::read_to_string(backup).unwrap(), text);
        assert!(!path.exists());
    }
}

#[test]
fn a_name_belongs_to_one_list() {
    let mut lists = Playlists::default();
    let first = lists.create("Café").unwrap();
    assert_eq!(lists.create("  "), Err(NameProblem::Empty));
    assert_eq!(lists.create("CAFE"), Err(NameProblem::Taken));
    let second = lists.create("Other").unwrap();
    assert_eq!(lists.rename(second, "café "), Err(NameProblem::Taken));
    // A list may change the spelling of its own name.
    assert_eq!(lists.rename(first, "CAFÉ"), Ok(()));
    assert_eq!(lists.get("cafe").unwrap().name, "CAFÉ");
    assert_eq!(lists.position("nobody"), None);
    let long = lists.create(&"x".repeat(100)).unwrap();
    assert_eq!(lists.all()[long].name.len(), NAME_MAX);
    // An imported one with the same long name still gets a number.
    let list = lists.all()[long].clone();
    let copy = lists.insert(list);
    assert!(lists.all()[copy].name.ends_with("x 2"));
    assert_eq!(lists.all()[copy].name.len(), NAME_MAX);
    assert_eq!(lists.delete(first).unwrap().name, "CAFÉ");
    assert_eq!(lists.delete(99), None);
    assert_eq!(lists.all().len(), 3);
}

#[test]
fn songs_are_added_once_and_keep_their_order() {
    let mut lists = Playlists::default();
    let list = lists.create("List").unwrap();
    for title in ["One", "Two", "Three"] {
        assert!(lists.add(list, &song("A", title)));
    }
    assert!(!lists.add(list, &song("A", "Two")));
    assert_eq!(lists.shift(list, 2, -1), 1);
    assert_eq!(titles(&lists.all()[list]), ["One", "Three", "Two"]);
    assert_eq!(lists.shift(list, 0, -1), 0);
    assert_eq!(lists.shift(list, 0, 9), 2);
    assert_eq!(titles(&lists.all()[list]), ["Three", "Two", "One"]);
    assert_eq!(lists.remove(list, 1).unwrap().title, "Two");
    assert_eq!(lists.remove(list, 2), None);
    assert_eq!(titles(&lists.all()[list]), ["Three", "One"]);
    // Places that do not exist change nothing.
    assert_eq!((lists.shift(list, 5, 1), lists.shift(7, 0, 1)), (5, 0));
    assert!(!lists.add(7, &song("A", "One")));
}

#[test]
fn a_list_becomes_library_indices_in_its_own_order() {
    let mut library = vec![song("A", "One"), song("B", "Two"), song("C", "Three")];
    let mut lists = Playlists::default();
    let list = lists.create("List").unwrap();
    for index in [2, 0, 1] {
        lists.add(list, &library[index]);
    }
    let found =
        |lists: &Playlists, library: &[SongIndexEntry]| playlist_songs(&lists.all()[list], library);
    assert_eq!(found(&lists, &library), [2, 0, 1]);
    // Another program changed the chart: the names still find it.
    library[0].facts.key = "v1:changed".into();
    assert_eq!(found(&lists, &library), [2, 0, 1]);
    // A song that is gone stays in the list, and the others are found.
    library.remove(1);
    assert_eq!(found(&lists, &library), [1, 0]);
    let places = SongFinder::new(&library).places(&lists.all()[list]);
    assert_eq!(places, [Some(1), Some(0), None]);
    assert_eq!(lists.all()[list].songs.len(), 3);
    // Two copies of a chart are one song, and an empty library is no problem.
    let twins = [song("C", "Three"), song("C", "Three")];
    assert_eq!(found(&lists, &twins), [0]);
    assert!(found(&lists, &[]).is_empty());
}

#[test]
fn the_lists_follow_an_edited_chart() {
    let mut lists = Playlists::default();
    let (one, both) = (lists.create("One").unwrap(), lists.create("Both").unwrap());
    let (old, new) = (song("A", "Old"), song("A", "New"));
    lists.add(one, &old);
    for song in [&old, &new] {
        lists.add(both, song);
    }
    for (from, to) in [("", &new), ("v1:nobody", &new), (&*old.facts.key, &old)] {
        assert!(!lists.clone().move_song(from, to), "{from:?}");
    }
    assert!(lists.move_song(&old.facts.key, &new));
    assert_eq!(lists.all()[one].songs, [PlaylistSong::new(&new)]);
    assert_eq!(lists.all()[both].songs, [PlaylistSong::new(&new)]);
}

const HEADER: &str = "######################################\r\n\
#Ultrastar Deluxe Playlist Format v1.0\r\n\
#Playlist \"Ours\" with 3 Songs.\r\n\
######################################\r\n\
#Name: Ours\r\n\
#Songs:\r\n";

#[test]
fn an_upl_file_keeps_the_songs_that_are_missing() {
    let library = [song("Ann", "One"), song("Ben", "Two")];
    let text = format!("{HEADER}Ben : Two\r\nCleo : Lost\r\n\r\nann:ONE\r\nBen : Two\r\n");
    let imported = read_upl(text.as_bytes(), "file", &library);
    assert_eq!(imported.missing, 1);
    assert_eq!(imported.list.name, "Ours");
    let expected = [
        PlaylistSong::new(&library[1]),
        named("Cleo", "Lost"),
        PlaylistSong::new(&library[0]),
    ];
    assert_eq!(imported.list.songs, expected);

    // Later the library has it, and the list gets its key.
    let mut lists = Playlists::default();
    let list = lists.insert(imported.list);
    assert!(!lists.connect(&library, |_| true));
    let later = [song("Cleo", "Lost")];
    assert!(lists.connect(&later, |_| true));
    assert_eq!(lists.all()[list].songs[1], PlaylistSong::new(&later[0]));
    assert!(!lists.connect(&later, |_| true));
}

#[test]
fn a_long_list_of_unknown_songs_is_read_quickly() {
    let library = [song("Ann", "One")];
    let mut text = String::from("Ann : One\n");
    for i in 0..5_000 {
        text += &format!("Band {i} : Song\n");
    }
    text += "BAND 7 : song\nann:one\n";
    let begin = std::time::Instant::now();
    let imported = read_upl(text.as_bytes(), "file", &library);
    // Comparing every song with all before it takes minutes.
    assert!(begin.elapsed().as_secs() < 20);
    assert_eq!(imported.list.songs.len(), 5_001);
    assert_eq!(imported.missing, 5_000);
}

#[test]
fn a_song_whose_chart_was_changed_elsewhere_is_in_the_list_once() {
    let (old, other) = (song("Ann", "One"), song("Ben", "Two"));
    let mut new = old.clone();
    new.facts.key = "v1:new".into();
    let mut lists = Playlists::default();
    let list = lists.create("List").unwrap();
    for song in [&old, &other] {
        lists.add(list, song);
    }
    let library = [new.clone(), other.clone()];
    let mut kept = lists.clone();
    assert!(!kept.connect(&library, |_| false), "another chart is meant");
    assert_eq!(kept, lists);
    // Older versions could add it once more.
    assert!(lists.add(list, &new));
    assert!(lists.connect(&library, |_| true));
    let expected = [PlaylistSong::new(&new), PlaylistSong::new(&other)];
    assert_eq!(lists.all()[list].songs, expected);
    assert!(!lists.add(list, &new));
    assert!(!lists.connect(&library, |_| true));
}

#[test]
fn a_changed_chart_does_not_become_another_one_with_its_name() {
    let solo = song("Ann", "One");
    let mut old = solo.clone();
    old.facts.key = "v1:duet".into();
    old.facts.duet = true;
    let mut new = old.clone();
    new.facts.key = "v1:new duet".into();
    let library = [solo.clone(), new.clone()];
    let mut lists = Playlists::default();
    let (one, both) = (lists.create("One").unwrap(), lists.create("Both").unwrap());
    lists.add(one, &old);
    for song in [&old, &solo] {
        lists.add(both, song);
    }
    assert!(lists.connect(&library, |_| true));
    // Nobody knows which of the two it was.
    assert_eq!(lists.all()[one].songs, [PlaylistSong::new(&old)]);
    // Here the other one is in the list already.
    let expected = [PlaylistSong::new(&new), PlaylistSong::new(&solo)];
    assert_eq!(lists.all()[both].songs, expected);
    assert!(!lists.connect(&library, |_| true));
}

#[test]
fn colons_inside_of_names_are_understood_at_every_place() {
    let library = [
        song("Trio: Live", "Part 1: The Start"),
        song("Re:Do", "Song"),
        song("#1 Band", "Hit"),
    ];
    let text = "Trio: Live : Part 1: The Start\nRe:Do : Song\n#1 Band : Hit\nX:Y : Z\n";
    let imported = read_upl(text.as_bytes(), "file", &library);
    let keys: Vec<_> = imported.list.songs.iter().map(|s| s.key.as_str()).collect();
    let mut expected: Vec<_> = library.iter().map(|s| s.facts.key.as_str()).collect();
    expected.push("");
    assert_eq!(keys, expected);
    // The colon with spaces divides a song that nobody knows.
    assert_eq!(imported.list.songs[3], named("X:Y", "Z"));
    assert_eq!(
        imported.list.name, "file",
        "the file has no name of its own"
    );
    // Of two songs that share the letters, the spelling decides.
    let library = [song("Ana", "SONG"), song("Ána", "Song")];
    let imported = read_upl("Ána : Song".as_bytes(), "", &library);
    assert_eq!(imported.list.songs[0].key, library[1].facts.key);
}

#[test]
fn old_and_new_encodings_and_line_ends_are_read() {
    let library = [song("Käthe", "Süßer Traum – Live")];
    let line = "#Name: Schöne Lieder\nKäthe : Süßer Traum – Live\n";
    let mut old = Vec::new();
    for c in line.chars() {
        old.push(if c == '–' { 0x96 } else { c as u32 as u8 });
    }
    let mut marked = vec![0xEF, 0xBB, 0xBF];
    marked.extend(line.as_bytes());
    let mac = line.replace('\n', "\r").into_bytes();
    for bytes in [line.as_bytes(), &old, &marked, &mac] {
        let imported = read_upl(bytes, "file", &library);
        assert_eq!((imported.list.songs.len(), imported.missing), (1, 0));
        assert_eq!(imported.list.name, "Schöne Lieder");
    }
    let empty = read_upl(b"", "Leer", &library);
    assert_eq!((empty.list.name.as_str(), empty.missing), ("Leer", 0));
    // Lines without a colon say nothing, and neither does a colon alone.
    assert!(read_upl(b"abc\n:\n", "x", &library).list.songs.is_empty());
}

#[test]
fn a_solo_song_comes_before_the_duet_of_the_same_name() {
    let mut library = [song("Ann", "One"), song("ann", "One")];
    library[0].facts.duet = true;
    let list = Playlist {
        name: "L".into(),
        songs: vec![named("Ann", "One")],
    };
    assert_eq!(playlist_songs(&list, &library), [1]);
    assert_eq!(playlist_songs(&list, &library[..1]), [0]);
}

#[test]
fn an_exported_file_is_read_back_and_replaces_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let library = [song("Käthe", "Traum: Teil 2")];
    let list = Playlist {
        name: "Hits: 80/90?".into(),
        songs: vec![PlaylistSong::new(&library[0]), named("Cleo", "Lost\nLine")],
    };
    let text = write_upl(&list);
    assert!(text.starts_with(&"#".repeat(38)) && text.ends_with("Cleo : Lost Line\r\n"));
    let first = export_playlist(&list, folder.path()).unwrap();
    assert_eq!(first, folder.path().join("Hits_ 80_90_.upl"));
    let second = export_playlist(&list, folder.path()).unwrap();
    assert_eq!(second, folder.path().join("Hits_ 80_90_ 2.upl"));
    let imported = import_playlist(&second, &library).unwrap();
    let told = (imported.list.name.as_str(), imported.missing);
    assert_eq!(told, ("Hits: 80/90?", 1));
    assert_eq!(imported.list.songs[0], list.songs[0]);
    assert_eq!(imported.list.songs[1], named("Cleo", "Lost Line"));
    let empty = |name: &str| Playlist {
        name: name.into(),
        songs: Vec::new(),
    };
    for (name, file) in [
        ("con", "_con.upl"),
        ("..", "Playlist.upl"),
        ("lpt1.x", "_lpt1.x.upl"),
    ] {
        let path = export_playlist(&empty(name), folder.path()).unwrap();
        assert_eq!(path, folder.path().join(file));
    }
    let gone = folder.path().join("gone");
    assert!(export_playlist(&list, &gone).is_err() && !gone.exists());
    assert!(import_playlist(&gone, &library).is_err());
}
