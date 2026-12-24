use rsing_library::{load_settings, save_settings};
#[test]
fn motion_settings_legacy_invalid_and_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.json");
    for value in [
        "{}",
        r#"{"motion_mode":null}"#,
        r#"{"motion_mode":5}"#,
        r#"{"motion_mode":"unknown"}"#,
    ] {
        std::fs::write(&path, value).unwrap();
        let s = load_settings(Some(&path));
        save_settings(&s, Some(&path)).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["motion_mode"], "normal");
    }
    for code in ["reduced", "normal", "vivid"] {
        std::fs::write(
            &path,
            format!(r#"{{"motion_mode":"{code}","player_names":["Ada"]}}"#),
        )
        .unwrap();
        let s = load_settings(Some(&path));
        save_settings(&s, Some(&path)).unwrap();
        let saved: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["motion_mode"], code);
        assert_eq!(saved["player_names"][0], "Ada");
    }
}
