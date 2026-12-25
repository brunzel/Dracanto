//! Scanning of synthetic song folders.

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use rsing_library::{scan_library, UNCATEGORIZED};

fn song_txt(title: &str, artist: &str, bpm: &str, audio: &str) -> String {
    format!("#TITLE:{title}\n#ARTIST:{artist}\n#BPM:{bpm}\n#AUDIO:{audio}\n: 0 1 0 hi\n- 2\nE\n")
}

fn write_song(
    folder: &Path,
    title: Option<&str>,
    txt: Option<&str>,
    audio: bool,
    cover: bool,
    bg: bool,
) {
    fs::create_dir_all(folder).unwrap();
    let content = txt.map(str::to_string).unwrap_or_else(|| {
        song_txt(
            title.unwrap_or(folder.file_name().and_then(|n| n.to_str()).unwrap()),
            "A",
            "300",
            "a.mp3",
        )
    });
    fs::write(folder.join("song.txt"), content).unwrap();
    if audio {
        fs::write(folder.join("a.mp3"), b"fake").unwrap();
    }
    if cover {
        fs::write(folder.join("cover[CO].jpg"), b"jpg").unwrap();
    }
    if bg {
        fs::write(folder.join("bg[BG].jpg"), b"jpg").unwrap();
    }
}

#[test]
fn scan_recursive() {
    let tmp = TempDir::new().unwrap();
    write_song(
        &tmp.path().join("Pop").join("Song One"),
        None,
        None,
        true,
        false,
        false,
    );
    write_song(
        &tmp.path().join("Rock").join("Song Two"),
        None,
        None,
        true,
        false,
        false,
    );
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 2);
    let mut titles: Vec<_> = lib.songs.iter().map(|s| s.title.clone()).collect();
    titles.sort();
    assert_eq!(titles, ["Song One", "Song Two"]);
    assert_eq!(lib.errors, Vec::<String>::new());
    assert!(lib.songs.iter().all(|s| s.lyrics.contains_folded("hi")));
}

#[test]
fn duets_are_excluded_however_their_parts_are_written() {
    let tmp = TempDir::new().unwrap();
    for (index, notes) in [
        "P1\n: 0 1 0 first\nP2\n: 0 1 0 second\n",
        ": 0 1 0 common\nP1\n: 2 1 0 first\nP2\n: 2 1 0 second\n",
        ": 0 1 0 first\nP2\n: 2 1 0 second\n",
        "P3\n: 0 1 0 both\n",
    ]
    .iter()
    .enumerate()
    {
        let txt =
            format!("#TITLE:Duet {index}\n#ARTIST:Synthetic\n#BPM:120\n#AUDIO:a.mp3\n{notes}E\n");
        write_song(
            &tmp.path().join("Duets").join(index.to_string()),
            None,
            Some(&txt),
            true,
            false,
            false,
        );
    }
    let lib = scan_library(tmp.path());
    assert!(
        lib.songs.is_empty(),
        "duets must not reach selection, search or background media"
    );
    assert!(
        lib.errors.is_empty(),
        "intentional filtering is not a scan error"
    );

    write_song(
        &tmp.path().join("Solo").join("Playable"),
        Some("Playable"),
        None,
        true,
        false,
        false,
    );
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1);
    assert_eq!(lib.songs[0].title, "Playable");
    assert_eq!(lib.songs[0].category, "Solo");
}

#[test]
fn a_chart_with_notes_in_one_part_only_is_a_solo_song() {
    let tmp = TempDir::new().unwrap();
    for (name, notes) in [
        ("First", "P1\n: 0 1 0 word\n- 2\nP2\n"),
        ("Second", "P1\nP2\n: 0 1 0 word\n- 2\n"),
    ] {
        let txt = song_txt(name, "Synthetic", "120", "a.mp3").replace(": 0 1 0 hi\n- 2\n", notes);
        write_song(&tmp.path().join(name), None, Some(&txt), true, false, false);
    }
    let lib = scan_library(tmp.path());
    let titles: Vec<_> = lib.songs.iter().map(|song| song.title.as_str()).collect();
    assert_eq!(titles, ["First", "Second"], "{:?}", lib.errors);
    assert!(lib.songs.iter().all(|s| s.lyrics.contains_folded("word")));
    assert!(lib.songs.iter().all(|s| s.facts.marks > 0));
}

#[test]
fn a_chart_with_a_third_voice_is_not_used() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("A - Song");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.mp3"), b"fake").unwrap();
    let solo = song_txt("Solo", "A", "300", "a.mp3");
    let named = folder.join("A - Song.txt");
    for trio in [
        solo.replace("E\n", "P4\n: 4 1 0 ho\nE\n"),
        solo.replace("#BPM", "#P3:Third\n#BPM"),
    ] {
        fs::write(&named, trio).unwrap();
        let lib = scan_library(tmp.path());
        assert!(lib.songs.is_empty());
        assert_eq!(lib.errors.len(), 1, "{:?}", lib.errors);
        assert!(lib.errors[0].ends_with("(more than two voices)"));
    }
    let duet = "P1\n: 0 1 0 hi\nP2\n: 4 1 0 ho\nP4\n: 8 1 0 hey\n";
    fs::write(&named, solo.replace(": 0 1 0 hi\n- 2\n", duet)).unwrap();
    assert!(scan_library(tmp.path()).songs.is_empty());

    // Another chart of the folder takes its place.
    fs::write(folder.join("Z.txt"), &solo).unwrap();
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1, "{:?}", lib.errors);
    assert_eq!(lib.songs[0].txt_path, folder.join("Z.txt"));
}

#[test]
fn solo_charts_with_duet_titles_or_singer_headers_remain_visible() {
    let tmp = TempDir::new().unwrap();
    let txt = song_txt("Duet in the title", "Synthetic", "120", "a.mp3").replace(
        "#AUDIO:a.mp3",
        "#AUDIO:a.mp3\n#P1:First singer\n#P2:Second singer",
    );
    write_song(
        &tmp.path().join("Solo"),
        None,
        Some(&txt),
        true,
        false,
        false,
    );
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1);
    assert_eq!(lib.songs[0].title, "Duet in the title");
    assert!(lib.songs[0].lyrics.contains_folded("hi"));
    assert!(lib.errors.is_empty());
}

#[test]
fn category_from_subfolder() {
    let tmp = TempDir::new().unwrap();
    write_song(
        &tmp.path().join("Pop").join("Song One"),
        None,
        None,
        true,
        false,
        false,
    );
    write_song(
        &tmp.path().join("Rock").join("Song Two"),
        None,
        None,
        true,
        false,
        false,
    );
    write_song(
        &tmp.path().join("Song Three"),
        None,
        None,
        true,
        false,
        false,
    );
    let lib = scan_library(tmp.path());
    let by_title: std::collections::HashMap<_, _> = lib
        .songs
        .iter()
        .map(|s| (s.title.as_str(), s.category.as_str()))
        .collect();
    assert_eq!(by_title["Song One"], "Pop");
    assert_eq!(by_title["Song Two"], "Rock");
    assert_eq!(by_title["Song Three"], UNCATEGORIZED);
}

#[test]
fn cover_and_background_resolved() {
    let tmp = TempDir::new().unwrap();
    write_song(&tmp.path().join("S"), None, None, true, true, true);
    let txt = song_txt("T", "A", "300", "a.mp3").replace(
        "#AUDIO:a.mp3",
        "#AUDIO:a.mp3\n#COVER:cover[CO].jpg\n#BACKGROUND:bg[BG].jpg",
    );
    fs::write(tmp.path().join("S").join("song.txt"), txt).unwrap();
    let lib = scan_library(tmp.path());
    let entry = &lib.songs[0];
    assert_eq!(
        entry
            .cover
            .as_ref()
            .map(|p| p.file_name().unwrap().to_str().unwrap()),
        Some("cover[CO].jpg")
    );
    assert_eq!(
        entry
            .background
            .as_ref()
            .map(|p| p.file_name().unwrap().to_str().unwrap()),
        Some("bg[BG].jpg")
    );
}

#[test]
fn missing_audio_skipped() {
    let tmp = TempDir::new().unwrap();
    write_song(&tmp.path().join("Bad"), None, None, false, false, false);
    let lib = scan_library(tmp.path());
    assert!(lib.songs.is_empty());
    assert!(lib.errors.iter().any(|e| e.contains("audio")));
}

#[test]
fn unparseable_skipped() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("Junk");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("song.txt"),
        "#TITLE:\n#ARTIST:\n#BPM:notanumber\nE\n",
    )
    .unwrap();
    let lib = scan_library(tmp.path());
    assert!(lib.songs.is_empty());
    assert_eq!(lib.errors.len(), 1);
}

#[test]
fn cr_only_song_without_end_marker_is_admitted() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("Legacy");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("song.txt"),
        "#TITLE:Legacy\r#ARTIST:A\r#BPM:300\r#AUDIO:a.mp3\r#RELATIVE:YES\r: 0 1 0 hi",
    )
    .unwrap();
    fs::write(folder.join("a.mp3"), b"fake").unwrap();

    let library = scan_library(tmp.path());
    assert_eq!(library.songs.len(), 1);
    assert!(library.errors.is_empty());
    assert!(library.songs[0].metadata.relative);
}

#[test]
fn multiple_txt_warns_and_uses_one() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("Multi");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.txt"), song_txt("T", "A", "300", "a.mp3")).unwrap();
    fs::write(folder.join("b.txt"), song_txt("T", "A", "300", "a.mp3")).unwrap();
    fs::write(folder.join("a.mp3"), b"fake").unwrap();
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1);
    assert!(lib.errors.iter().any(|e| e.contains("multiple .txt")));
}

#[test]
fn macos_appledouble_files_are_ignored() {
    // A library copied from a Mac (tar, exFAT/FAT USB sticks) carries a
    // binary `._<name>` companion next to every file; it sorts first.
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("Pop").join("Song");
    write_song(&folder, Some("Real"), None, true, false, false);
    fs::write(folder.join("._song.txt"), b"\0\x05\x16\x07Mac OS X").unwrap();
    fs::create_dir_all(tmp.path().join("._Pop")).unwrap();
    let lib = scan_library(tmp.path());
    assert_eq!(lib.errors, Vec::<String>::new());
    assert_eq!(lib.songs.len(), 1);
    assert_eq!(lib.songs[0].title, "Real");
}

#[test]
fn nonexistent_root() {
    let tmp = TempDir::new().unwrap();
    let lib = scan_library(&tmp.path().join("does-not-exist"));
    assert!(lib.songs.is_empty());
    assert!(!lib.errors.is_empty());
}

#[test]
fn folder_without_txt_ignored() {
    let tmp = TempDir::new().unwrap();
    fs::create_dir_all(tmp.path().join("empty")).unwrap();
    fs::write(tmp.path().join("empty").join("cover.jpg"), b"x").unwrap();
    let lib = scan_library(tmp.path());
    assert!(lib.songs.is_empty());
    assert_eq!(lib.errors, Vec::<String>::new());
}

#[cfg(unix)]
#[test]
fn linked_folders_are_read_and_links_to_parents_end() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new().unwrap();
    let library = tmp.path().join("library");
    let outside = tmp.path().join("outside");
    let song = |folder: &Path| write_song(folder, None, None, true, false, false);
    song(&library.join("Pop").join("One"));
    song(&library.join("Rock").join("Two"));
    song(&outside.join("Three"));
    // A folder outside the library, and one song in a second category.
    symlink(&outside, library.join("Linked")).unwrap();
    symlink(library.join("Pop/One"), library.join("Rock/One")).unwrap();
    // Links to the own folder, to the library, to the folder around it, and
    // from the linked folder back into the library.
    symlink(".", library.join("Pop/One/self")).unwrap();
    symlink("../..", library.join("Pop/One/library")).unwrap();
    symlink(tmp.path(), library.join("Rock/Two/around")).unwrap();
    symlink(&library, outside.join("Three/library")).unwrap();

    let lib = scan_library(&library);
    let folders: Vec<_> = lib
        .songs
        .iter()
        .map(|song| song.folder.strip_prefix(&library).unwrap())
        .collect();
    let expected = [
        "Linked/Three",
        "Pop/One",
        "Rock/One",
        "Rock/Two",
        "Rock/Two/around/outside/Three",
    ];
    assert_eq!(folders, expected.map(Path::new));
    assert_eq!(lib.errors, Vec::<String>::new());
}

#[test]
fn medleys_are_indexed_without_rewriting_charts_and_respect_opt_out() {
    let tmp = TempDir::new().unwrap();
    let notes = ": 0 240 0 Synthetic\n- 241\n: 256 240 0 Synthetic\nE\n";
    for (name, tags) in [
        ("Auto", ""),
        ("Off", "#CALCMEDLEY:off\n"),
        (
            "Tagged",
            "#CALCMEDLEY:off\n#MEDLEYSTARTBEAT:16\n#MEDLEYENDBEAT:200\n",
        ),
    ] {
        let text = format!("#TITLE:{name}\n#ARTIST:Test\n#BPM:120\n#AUDIO:a.mp3\n{tags}{notes}");
        let folder = tmp.path().join(name);
        write_song(&folder, None, Some(&text), true, false, false);
        let lib = scan_library(tmp.path());
        let entry = lib.songs.iter().find(|e| e.title == name).unwrap();
        assert_eq!(entry.medley.is_some(), name != "Off");
        if let Some(m) = entry.medley {
            assert_eq!(m.automatic, name == "Auto");
        }
        assert_eq!(fs::read_to_string(folder.join("song.txt")).unwrap(), text);
    }
}

#[test]
fn a_solo_chart_beside_a_duet_or_broken_chart_is_used() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("A - Song");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("a.mp3"), b"fake").unwrap();
    let solo = song_txt("Solo", "A", "300", "a.mp3");
    let duet = solo.replace(": 0 1 0 hi\n- 2\n", "P1\n: 0 1 0 hi\nP2\n: 4 1 0 ho\n");
    // The preferred name and the first name both belong to unusable charts.
    fs::write(folder.join("A - Song.txt"), &duet).unwrap();
    fs::write(folder.join("A - Broken.txt"), "no song").unwrap();
    fs::write(folder.join("Z.TXT"), &solo).unwrap();
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1, "{:?}", lib.errors);
    assert_eq!(lib.songs[0].title, "Solo");
    assert_eq!(lib.songs[0].txt_path, folder.join("Z.TXT"));

    // Only duets: hidden without an error.
    fs::remove_file(folder.join("Z.TXT")).unwrap();
    fs::remove_file(folder.join("A - Broken.txt")).unwrap();
    let lib = scan_library(tmp.path());
    assert!(lib.songs.is_empty() && lib.errors.is_empty());
}

#[test]
fn media_names_match_despite_case_and_accent_form() {
    let tmp = TempDir::new().unwrap();
    let folder = tmp.path().join("Song");
    fs::create_dir_all(&folder).unwrap();
    // The tag has composed letters; the file has letter and accent apart.
    fs::write(folder.join("Mo\u{308}we.MP3"), b"fake").unwrap();
    fs::write(folder.join("Clip.mp4"), b"fake").unwrap();
    let txt = song_txt("S", "A", "300", "M\u{f6}we.mp3").replace("#BPM", "#VIDEO:clip.MP4\n#BPM");
    fs::write(folder.join("song.txt"), txt).unwrap();
    let lib = scan_library(tmp.path());
    assert_eq!(lib.songs.len(), 1, "{:?}", lib.errors);
    let song = &lib.songs[0];
    assert!(folder.join(song.audio.as_ref().unwrap()).is_file());
    assert!(folder.join(song.video.as_ref().unwrap()).is_file());
}

#[test]
fn an_ambiguous_media_name_is_not_guessed() {
    let tmp = TempDir::new().unwrap();
    fs::write(tmp.path().join("aé.mp3"), b"fake").unwrap();
    fs::write(tmp.path().join("aè.mp3"), b"fake").unwrap();
    let find = |name: &str| rsing_library::resolve_name(tmp.path(), Some(&name.to_string()));
    assert_eq!(find("ae.mp3"), None);
    assert_eq!(find("missing.mp3"), None);
    assert_eq!(find("aé.mp3").as_deref(), Some("aé.mp3"));
}

#[test]
fn songs_keep_folder_order_whatever_thread_read_them() {
    let tmp = TempDir::new().unwrap();
    for i in 0..40 {
        let folder = tmp.path().join("Pop").join(format!("{i:02}"));
        // Every fifth folder reports a problem instead of a song.
        let txt = (i % 5 == 0).then_some("#TITLE:Broken\n");
        write_song(&folder, Some(&format!("{i:02}")), txt, true, false, false);
    }
    let library = scan_library(tmp.path());
    let titles: Vec<_> = library.songs.iter().map(|s| s.title.clone()).collect();
    let expected: Vec<_> = (0..40)
        .filter(|i| i % 5 != 0)
        .map(|i| format!("{i:02}"))
        .collect();
    assert_eq!(titles, expected);
    assert_eq!(library.errors.len(), 8);
    assert!(library.errors.is_sorted());
}

#[test]
fn facts_belong_to_the_chart_and_survive_a_moved_library() {
    let tmp = TempDir::new().unwrap();
    let before = tmp.path().join("before");
    write_song(
        &before.join("Pop").join("One"),
        None,
        None,
        true,
        false,
        false,
    );
    let first = scan_library(&before).songs.remove(0).facts;
    assert!(first.key.starts_with("v1:"));
    assert!(first.changed > 1_600_000_000 && first.marks > 0);
    let after = tmp.path().join("elsewhere").join("Songs");
    fs::create_dir_all(after.parent().unwrap()).unwrap();
    fs::rename(&before, &after).unwrap();
    assert_eq!(scan_library(&after).songs.remove(0).facts, first);
}

/// `cargo test --release -p rsing-library --test scanner -- --ignored --nocapture`
#[test]
#[ignore = "manual measurement"]
fn measure_scan_of_a_large_library() {
    let tmp = TempDir::new().unwrap();
    let notes: String = (0..400)
        .map(|i| {
            let end = if i % 8 == 7 {
                format!("- {}\n", i * 5 + 4)
            } else {
                String::new()
            };
            format!(": {} 4 {} la{i} \n{end}", i * 5, i % 12)
        })
        .collect();
    for i in 0..3000 {
        let folder = tmp
            .path()
            .join(format!("Folder {}", i % 6))
            .join(format!("Song {i}"));
        let txt = format!("#TITLE:Song {i}\n#ARTIST:A\n#BPM:300\n#AUDIO:a.mp3\n{notes}E\n");
        write_song(&folder, None, Some(&txt), true, true, false);
    }
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let songs = scan_library(tmp.path()).songs.len();
        println!(
            "{songs} songs in {:.0} ms",
            start.elapsed().as_secs_f64() * 1000.0
        );
    }
}
