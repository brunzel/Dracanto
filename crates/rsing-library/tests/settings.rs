//! Settings roundtrip + tolerant loading.

use std::collections::BTreeMap;

use tempfile::TempDir;

use rsing_library::{
    load_settings, load_settings_reported, save_settings, CameraSize, CantiPlace, GroupBy,
    NoteSize, Settings, SheetMode, SongSort, StageView,
};

#[test]
fn default_settings() {
    let s = Settings::default();
    assert!(s.player_names.is_empty());
    assert!(s.channel_map.is_empty());
    assert_eq!(s.difficulty, "easy");
    assert_eq!(s.background_mode, "animation");
    assert_eq!(s.collage_count, 3);
    assert_eq!(s.collage_volume, 60);
    assert_eq!(s.collage_tenure, 10);
    assert_eq!(s.theme, "starlight");
}

#[test]
fn roundtrip() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let mut s = Settings {
        player_names: vec!["Alice".into(), "Bob".into()],
        player_ids: vec![Some("alice-id".into()), None],
        challenge_player_names: (0..9).map(|i| format!("Player {i}")).collect(),
        challenge_player_ids: (0..9)
            .map(|i| (i != 1).then(|| format!("profile-{i}")))
            .collect(),
        ..Settings::default()
    };
    s.channel_map.insert(0, ("USB Mic".into(), 1));
    s.difficulty = "hard".into();
    save_settings(&s, Some(&path)).unwrap();

    let loaded = load_settings(Some(&path));
    assert_eq!(loaded, s);
}

#[test]
fn missing_file_yields_defaults() {
    let tmp = TempDir::new().unwrap();
    let s = load_settings(Some(&tmp.path().join("nope.json")));
    assert_eq!(s, Settings::default());
}

#[test]
fn corrupt_file_yields_defaults() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(&path, "{not json").unwrap();
    assert_eq!(load_settings(Some(&path)), Settings::default());
}

#[test]
fn tolerant_and_clamped_fields() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "player_names": ["A", 5, "B"],
            "channel_map": {"1": ["dev", 2], "x": ["bad", 0], "2": "junk", "3": [7]},
            "difficulty": "impossible"
        }"#,
    )
    .unwrap();
    let s = load_settings(Some(&path));
    assert_eq!(s.player_names, ["A", "B"]);
    let mut expected = BTreeMap::new();
    expected.insert(1, ("dev".to_string(), 2));
    assert_eq!(s.channel_map, expected);
    assert_eq!(s.difficulty, "easy"); // invalid -> default
}

#[test]
fn missing_fields_get_their_defaults() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "background_mode": "collage",
            "collage_count": 4,
            "collage_tenure": 15,
            "collage_volume": 80,
            "difficulty": "medium",
            "player_names": ["Kim"],
            "appearance_version": 1,
            "theme": "midnight"
        }"#,
    )
    .unwrap();
    let s = load_settings(Some(&path));
    let expected = Settings {
        player_names: vec!["Kim".into()],
        difficulty: "medium".into(),
        background_mode: "collage".into(),
        collage_count: 4,
        collage_volume: 80,
        collage_tenure: 15,
        theme: "midnight".into(),
        ..Settings::default()
    };
    assert_eq!(s, expected);
}

#[test]
fn unknown_fields_are_ignored_and_not_written_back() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "appearance_version": 1,
            "difficulty": "hard",
            "octave_free": false,
            "relative_display": false,
            "theme": "midnight",
            "unheard_of": [1, {"a": null}]
        }"#,
    )
    .unwrap();
    let (loaded, problem) = load_settings_reported(Some(&path));
    let expected = Settings {
        difficulty: "hard".into(),
        theme: "midnight".into(),
        ..Settings::default()
    };
    assert_eq!((&loaded, problem), (&expected, None));
    save_settings(&loaded, Some(&path)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    for key in ["octave_free", "relative_display", "unheard_of"] {
        assert!(!text.contains(key), "{key}");
    }
    assert_eq!(load_settings(Some(&path)), expected);
}

#[test]
fn visual_fields_clamp_and_reject() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "background_mode": "slideshow",
            "collage_count": 99,
            "collage_volume": -5,
            "collage_tenure": 3,
            "mic_delay_ms": 9000,
            "mic_gate_db": -200,
            "theme": "../escape"
        }"#,
    )
    .unwrap();
    let s = load_settings(Some(&path));
    assert_eq!(s.background_mode, "animation"); // invalid mode -> default
    assert_eq!(s.collage_count, 6); // clamped to max
    assert_eq!(s.collage_volume, 0); // clamped to min
    assert_eq!(s.collage_tenure, 5); // clamped to min
    assert_eq!((s.mic_delay_ms, s.mic_gate_db), (500, -60));
    assert_eq!(s.theme, "starlight"); // path-like -> default
}

#[test]
fn microphone_settings_round_trip() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let settings = Settings {
        mic_delay_ms: 320,
        phone_delays: [("iPhone 393x852@3".to_string(), 130)].into(),
        mic_gate_db: -34,
        mic_delays: [
            (("Radio \"A\"".to_string(), 0), 150),
            (("Radio \"A\"".to_string(), 1), 160),
        ]
        .into(),
        ..Default::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), settings);
}

#[test]
fn every_microphone_has_its_own_delay() {
    let input = |name: &str, channel| (name.to_string(), channel);
    let mut settings = Settings::default();
    settings.set_mic_delay(&input("Radio", 1), 130);
    settings.set_mic_delay(&input("Laptop", 0), 9000);
    let delay = |name, channel| settings.mic_delay_of(Some(&input(name, channel)));
    assert_eq!(delay("Radio", 1), 130);
    assert_eq!(delay("Laptop", 0), 500);
    assert_eq!(delay("Radio", 0), 200, "the other channel is another one");
    assert_eq!(settings.mic_delay_of(None), 200);
}

#[test]
fn the_common_delay_of_older_versions_is_where_every_microphone_begins() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"mic_delay_ms": 320, "channel_map": {"0": ["Radio", 0]}}"#,
    )
    .unwrap();
    let mut settings = load_settings(Some(&path));
    let radio = ("Radio".to_string(), 0);
    assert_eq!(settings.mic_delay_of(Some(&radio)), 320);
    settings.set_mic_delay(&radio, 120);
    save_settings(&settings, Some(&path)).unwrap();
    let settings = load_settings(Some(&path));
    assert_eq!(settings.mic_delay_of(Some(&radio)), 120);
    assert_eq!(settings.mic_delay_of(Some(&("Laptop".to_string(), 0))), 320);
}

#[test]
fn damaged_delays_are_left_out() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"mic_delays": [["A", 0, 9000], ["B", 0], [1, 0, 50], "C", ["D", 1, -5]]}"#,
    )
    .unwrap();
    let delays = load_settings(Some(&path)).mic_delays;
    let delays: Vec<_> = delays.into_iter().collect();
    assert_eq!(
        delays,
        [(("A".to_string(), 0), 500), (("D".to_string(), 1), 0)]
    );
}

#[test]
fn stage_and_song_choices_round_trip() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let settings = Settings {
        lyrics_large: true,
        sound_volume: 35,
        picture_offset_ms: 120,
        medley_lead: 5,
        medley_pause: 0,
        applause_volume: 70,
        canti: CantiPlace::NotSinging,
        stage_view: StageView::Focus,
        sheet_mode: SheetMode::Own,
        note_size: NoteSize::Large,
        show_streaks: false,
        ask_to_leave: false,
        fullscreen: Some(false),
        group_by: GroupBy::Decade,
        player_difficulties: vec!["hard".into(), String::new(), "medium".into()],
        favourites: ["Demo/One".to_string(), "Demo/Two".to_string()].into(),
        song_sort: SongSort::Year,
        last_category: "Demo".into(),
        last_song: "Demo/One".into(),
        last_sing_mode: "medley".into(),
        last_party_mode: "teams".into(),
        ..Default::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), settings);
    let of = |player| settings.difficulty_of(player);
    assert_eq!(
        [of(0), of(1), of(2), of(3)],
        ["hard", "easy", "medium", "easy"]
    );
}

#[test]
fn damaged_stage_and_song_choices_fall_back() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "lyrics_size": 7, "sound_volume": 900, "picture_offset_ms": -5000,
            "stage_view": "cinema", "group_by": 7, "show_streaks": "no", "player_difficulties": ["insane", 3, "hard"],
            "favourites": ["Demo/One", 4], "song_sort": "colour",
            "medley_lead": 99, "medley_pause": 99, "medley_applause": "loud", "canti": "attic",
            "sheet_mode": 2, "note_size": "huge",
            "last_category": [], "last_song": null,
            "last_sing_mode": 3, "last_party_mode": ["teams"]
        }"#,
    )
    .unwrap();
    let expected = Settings {
        sound_volume: 100,
        picture_offset_ms: -300,
        medley_lead: 15,
        medley_pause: 10,
        player_difficulties: vec![String::new(), String::new(), "hard".into()],
        favourites: ["Demo/One".to_string()].into(),
        ..Default::default()
    };
    assert_eq!(load_settings(Some(&path)), expected);
}

#[test]
fn who_had_no_applause_gets_none_from_the_new_volume() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    for (text, volume) in [
        (r#"{"medley_applause": true, "sound_volume": 60}"#, 40),
        (r#"{"medley_applause": false, "sound_volume": 60}"#, 0),
        (r#"{"medley_applause": true, "sound_volume": 0}"#, 0),
        (r#"{"applause_volume": 25, "sound_volume": 0}"#, 25),
        (r#"{"applause_volume": 400}"#, 100),
    ] {
        std::fs::write(&path, text).unwrap();
        assert_eq!(load_settings(Some(&path)).applause_volume, volume, "{text}");
    }
}

#[test]
fn numeric_strings_and_floats_are_accepted() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{
            "collage_count": "4",
            "collage_volume": 55.0,
            "collage_tenure": 20.0
        }"#,
    )
    .unwrap();
    let s = load_settings(Some(&path));
    assert_eq!(s.collage_count, 4);
    assert_eq!(s.collage_volume, 55);
    assert_eq!(s.collage_tenure, 20);
}

#[test]
fn saves_visual_fields_roundtrip_defaults() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    save_settings(&Settings::default(), Some(&path)).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    // The file must carry the visual keys even with default values.
    for key in [
        "background_mode",
        "collage_count",
        "collage_tenure",
        "collage_volume",
        "theme",
    ] {
        assert!(text.contains(&format!("\"{key}\"")), "missing {key}");
    }
    assert_eq!(load_settings(Some(&path)), Settings::default());
}

#[test]
fn starlight_migration_is_once_and_preserves_custom_themes() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    std::fs::write(
        &path,
        r#"{"theme":"midnight","difficulty":"hard","player_names":["Alex"]}"#,
    )
    .unwrap();
    let mut s = load_settings(Some(&path));
    assert_eq!(s.theme, "starlight");
    assert_eq!(s.difficulty, "hard");
    assert_eq!(s.player_names, vec!["Alex"]);
    s.theme = "midnight".into();
    save_settings(&s, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)).theme, "midnight");
    std::fs::write(&path, r#"{"theme":"custom_ocean"}"#).unwrap();
    assert_eq!(load_settings(Some(&path)).theme, "custom_ocean");
}

#[test]
fn languages_roundtrip_and_wrap_without_changing_other_settings() {
    use rsing_library::{Language, PERSISTED_LANGUAGE_CODES};
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    for language in Language::ALL {
        let settings = Settings {
            language,
            player_names: vec!["Élodie".into()],
            difficulty: "hard".into(),
            ..Settings::default()
        };
        save_settings(&settings, Some(&path)).unwrap();
        assert_eq!(load_settings(Some(&path)), settings);
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(json["language"], language.code());
        assert_eq!(language.cycle(1).cycle(-1), language);
        assert_eq!(language.cycle(Language::ALL.len() as i32), language);
    }
    assert_eq!(Language::ALL.map(Language::code), PERSISTED_LANGUAGE_CODES);
    assert_eq!(Language::ALL[0].cycle(-1), *Language::ALL.last().unwrap());
    for value in [
        r#"{}"#,
        r#"{"language":"xx","difficulty":"hard"}"#,
        r#"{"language":42}"#,
        r#"{"language":null}"#,
    ] {
        std::fs::write(&path, value).unwrap();
        let loaded = load_settings(Some(&path));
        assert_eq!(loaded.language, Language::default());
        if value.contains("hard") {
            assert_eq!(loaded.difficulty, "hard");
        }
    }

    let mut codes = PERSISTED_LANGUAGE_CODES.to_vec();
    codes.sort_unstable();
    codes.dedup();
    assert_eq!(codes.len(), PERSISTED_LANGUAGE_CODES.len());
}

#[test]
fn damaged_file_is_kept_as_a_backup_and_reported() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let backup = tmp.path().join("settings.json.bak");
    let settings = Settings {
        player_names: vec!["Alice".into()],
        ..Settings::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    let full = std::fs::read(&path).unwrap();
    for damaged in [&full[..full.len() / 2], b"", b"[1, 2]", b"\xff\xfe{}"] {
        std::fs::write(&path, damaged).unwrap();
        let (loaded, report) = load_settings_reported(Some(&path));
        assert_eq!(loaded, Settings::default());
        assert!(report.unwrap().contains("settings.json.bak"));
        save_settings(&loaded, Some(&path)).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), damaged);
        assert_eq!(load_settings_reported(Some(&path)).1, None);
    }
    let missing = tmp.path().join("missing.json");
    assert_eq!(
        load_settings_reported(Some(&missing)),
        (Settings::default(), None)
    );
}

#[cfg(unix)]
#[test]
fn failed_save_keeps_the_previous_settings() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let settings = Settings {
        player_names: vec!["Alice".into()],
        ..Settings::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    // No new file can be made in a read-only folder.
    let mode = |bits| std::fs::set_permissions(&tmp, PermissionsExt::from_mode(bits)).unwrap();
    mode(0o555);
    let failed = save_settings(&Settings::default(), Some(&path));
    mode(0o755);
    if failed.is_ok() {
        eprintln!("skipped: this user may write into read-only folders");
        return;
    }
    assert_eq!(load_settings(Some(&path)), settings);
    save_settings(&Settings::default(), Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), Settings::default());
    assert_eq!(std::fs::read_dir(&tmp).unwrap().count(), 1);
}

#[test]
fn favourite_and_last_song_follow_an_edited_chart() {
    let settings = |favourites: &[&str], last: &str| Settings {
        favourites: favourites.iter().map(|key| key.to_string()).collect(),
        last_song: last.into(),
        ..Settings::default()
    };
    let mut moved = settings(&["a", "old"], "old");
    moved.move_song("old", "new");
    assert_eq!(moved, settings(&["a", "new"], "new"));
    // Another chart with the old key keeps its mark.
    let mut copied = settings(&["a", "old"], "old");
    copied.copy_favourite("old", "new");
    assert_eq!(copied, settings(&["a", "new", "old"], "new"));
    // Other songs, the same key and charts without one change nothing.
    for (old, new) in [("b", "new"), ("old", "old"), ("old", ""), ("", "new")] {
        for last in ["a", ""] {
            let mut same = settings(&["a", "old"], last);
            same.move_song(old, new);
            same.copy_favourite(old, new);
            assert_eq!(same, settings(&["a", "old"], last), "{old:?} -> {new:?}");
        }
    }
}

#[test]
fn the_camera_stays_off_until_somebody_wants_it() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let standard = Settings::default();
    assert!(!standard.camera_auto && standard.camera_mirror);
    let chosen = Settings {
        camera: "Stage camera".into(),
        camera_size: CameraSize::Large,
        camera_mirror: false,
        camera_auto: true,
        ..Settings::default()
    };
    save_settings(&chosen, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), chosen);
    // Nonsense never switches it on.
    let damaged =
        r#"{"camera": 1, "camera_size": "huge", "camera_mirror": 0, "camera_auto": "yes"}"#;
    std::fs::write(&path, damaged).unwrap();
    assert_eq!(load_settings(Some(&path)), standard);
}

#[test]
fn the_choices_for_game_controllers_are_kept_and_bounded() {
    use rsing_library::PadSigns;
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let standard = Settings::default();
    assert!(standard.gamepad && !standard.pad_swapped);
    let own = Settings {
        gamepad: false,
        pad_signs: PadSigns::PlayStation,
        pad_swapped: true,
        stick_sensitivity: 5,
        ..standard.clone()
    };
    save_settings(&own, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), own);
    for (saved, sensitivity) in [("0", 1), ("99", 5), ("\"far\"", 3)] {
        let text = format!("{{\"stick_sensitivity\": {saved}, \"pad_signs\": 7}}");
        std::fs::write(&path, text).unwrap();
        let loaded = load_settings(Some(&path));
        assert_eq!(loaded.stick_sensitivity, sensitivity);
        assert_eq!(loaded.pad_signs, PadSigns::Automatic);
    }
}

#[test]
fn lists_logs_and_folders_round_trip_and_survive_damage() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let settings = Settings {
        top_list: true,
        session_log: true,
        output_folder: tmp.path().join("Pictures").display().to_string(),
        hardware_decoding: false,
        ..Default::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), settings);
    let damaged = r#"{"top_list": 1, "session_log": "yes",
        "output_folder": "../somewhere", "hardware_decoding": null}"#;
    std::fs::write(&path, damaged).unwrap();
    assert_eq!(load_settings(Some(&path)), Settings::default());
    std::fs::write(&path, r#"{"output_folder": "desktop"}"#).unwrap();
    assert_eq!(load_settings(Some(&path)).output_folder, "desktop");
}

#[test]
fn choices_of_a_contest_survive_and_stay_inside_their_bounds() {
    let tmp = TempDir::new().unwrap();
    let path = tmp.path().join("settings.json");
    let settings = Settings {
        challenge_modes: vec!["duel".into(), "blind".into()],
        party_modes: Some(Vec::new()),
        duel_share: 30,
        music_off_share: 45,
        challenge_jokers: 0,
        contest_handicap: true,
        drawn_pairs: true,
        aborted_counts: true,
        points_by_score: true,
        party_player_names: vec!["Ada".into(), String::new(), "Lin".into()],
        party_player_ids: vec![Some("id".into()), None, None],
        party_teams: vec![1, 1, 1],
        party_rounds: 32,
        ..Settings::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), settings);
    let wild = r#"{"duel_share": 900, "music_off_share": 0, "challenge_jokers": -3, "party_rounds": 1,
        "party_teams": [0, 19, 2, 2], "party_modes": [1, "duel"], "challenge_modes": true, "drawn_pairs": "yes"}"#;
    std::fs::write(&path, wild).unwrap();
    let read = load_settings(Some(&path));
    assert_eq!((read.duel_share, read.music_off_share), (100, 5));
    assert_eq!((read.challenge_jokers, read.party_rounds), (0, 2));
    assert_eq!(read.party_teams, [1, 10, 2]);
    assert_eq!(read.party_modes, Some(vec!["duel".to_string()]));
    assert!(read.challenge_modes.is_empty());
    assert!(!read.drawn_pairs);
    std::fs::write(&path, r#"{"party_teams": [3]}"#).unwrap();
    assert_eq!(load_settings(Some(&path)).party_teams, [2, 2]);
}

#[test]
fn choices_for_the_song_selection_round_trip_and_damaged_ones_fall_back() {
    use rsing_library::{BestList, ShuffleTime};
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("settings.json");
    let settings = Settings {
        song_folders: vec!["/songs/one".into(), "/songs/two".into()],
        every_version: true,
        search_lyrics: false,
        shuffle: ShuffleTime::Seconds(45),
        best_list: BestList::Top5,
        song_counter: true,
        song_difficulty: false,
        preview_volume: 35,
        preview_fade_ms: 2000,
        preview_video: false,
        medley_tagged: true,
        open_mic_autostart: true,
        ..Default::default()
    };
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)), settings);
    let damaged = r#"{"song_folders": [3, "", "/a"], "shuffle": 30, "best_list": "x",
        "preview_volume": 900, "preview_fade_ms": -5, "preview_video": "no"}"#;
    std::fs::write(&path, damaged).unwrap();
    let expected = Settings {
        song_folders: vec!["/a".into()],
        preview_fade_ms: 0,
        ..Default::default()
    };
    assert_eq!(load_settings(Some(&path)), expected);
}

#[test]
fn phones_of_one_model_share_their_delay() {
    let mut settings = Settings::default();
    assert_eq!(settings.phone_delay_of("A"), 120);
    for (model, delay) in [("A", 150), ("B", 90), ("C", 9_000)] {
        settings.set_phone_delay(model, delay);
    }
    assert_eq!(settings.phone_delay_of("B"), 90);
    assert_eq!(settings.phone_delay_of("C"), 500);
    assert_eq!(settings.phone_delay_of("D"), 120, "never measured");
}

#[test]
fn hidden_microphones_stay_hidden_and_a_damaged_list_hides_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    let mut settings = Settings::default();
    assert!(settings.hidden_mics.is_empty());
    settings.hidden_mics.insert("Remote Desktop Audio".into());
    save_settings(&settings, Some(&path)).unwrap();
    assert_eq!(load_settings(Some(&path)).hidden_mics, settings.hidden_mics);
    std::fs::write(&path, r#"{"hidden_mics": {"USB": 1}}"#).unwrap();
    assert!(load_settings(Some(&path)).hidden_mics.is_empty());
}
