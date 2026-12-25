//! The player's own keys for the song editor.

use rsing_library::{load_shortcuts, save_shortcuts, Shortcuts};

fn shortcuts(entries: &[(&str, &[&str])]) -> Shortcuts {
    let owned = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    entries
        .iter()
        .map(|(command, chords)| (command.to_string(), owned(chords)))
        .collect()
}

#[test]
fn shortcuts_round_trip() {
    let folder = tempfile::tempdir().unwrap();
    // Missing folders are created, as for the settings.
    let path = folder.path().join("data").join("editor-shortcuts.json");
    assert_eq!(load_shortcuts(&path), (Shortcuts::new(), None));
    // The names mean nothing here, and a command may have no key at all.
    let own = shortcuts(&[
        ("save", &["Ctrl+S", "é \"\\ 键"]),
        ("reload", &[]),
        ("unknown command", &["F13"]),
    ]);
    save_shortcuts(&own, &path).unwrap();
    assert_eq!(load_shortcuts(&path), (own, None));
    // Everything back to the default is a valid file too.
    save_shortcuts(&Shortcuts::new(), &path).unwrap();
    assert_eq!(load_shortcuts(&path), (Shortcuts::new(), None));
    let folder = path.parent().unwrap();
    assert_eq!(std::fs::read_dir(folder).unwrap().count(), 1);
}

#[test]
fn an_unreadable_entry_leaves_only_its_own_command_at_the_default() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("editor-shortcuts.json");
    let text = r#"{"version": 1, "future": true, "shortcuts": {
        "save": ["Ctrl+S"], "play": "P", "stop": null, "split": ["A", 5], "help": []
    }}"#;
    std::fs::write(&path, text).unwrap();
    let expected = shortcuts(&[("save", &["Ctrl+S"]), ("help", &[])]);
    assert_eq!(load_shortcuts(&path), (expected, None));
    assert!(path.exists());
}

#[test]
fn an_unusable_file_is_kept_as_a_backup_and_reported() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("editor-shortcuts.json");
    let backup = folder.path().join("editor-shortcuts.json.bak");
    let own = shortcuts(&[("save", &["Ctrl+S"])]);
    save_shortcuts(&own, &path).unwrap();
    let full = std::fs::read(&path).unwrap();
    let newer = br#"{"version": 2, "shortcuts": {"save": ["Ctrl+S"]}}"#;
    let without = br#"{"version": 1, "shortcuts": ["save"]}"#;
    for damaged in [&full[..full.len() / 2], b"", b"[]", b"{}", newer, without] {
        std::fs::write(&path, damaged).unwrap();
        let (loaded, report) = load_shortcuts(&path);
        assert_eq!(loaded, Shortcuts::new());
        assert!(report.unwrap().contains("editor-shortcuts.json.bak"));
        assert_eq!(load_shortcuts(&path).1, None, "it is reported once");
        save_shortcuts(&own, &path).unwrap();
        assert_eq!(std::fs::read(&backup).unwrap(), damaged);
        assert_eq!(load_shortcuts(&path), (own.clone(), None));
    }
}

#[cfg(unix)]
#[test]
fn a_failed_save_keeps_the_previous_shortcuts() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("editor-shortcuts.json");
    let own = shortcuts(&[("save", &["Ctrl+S"])]);
    save_shortcuts(&own, &path).unwrap();
    // No new file can be made in a read-only folder.
    let mode = |bits| std::fs::set_permissions(&folder, PermissionsExt::from_mode(bits)).unwrap();
    mode(0o555);
    let failed = save_shortcuts(&Shortcuts::new(), &path);
    mode(0o755);
    if failed.is_ok() {
        eprintln!("skipped: this user may write into read-only folders");
        return;
    }
    assert_eq!(load_shortcuts(&path), (own, None));
}

#[cfg(unix)]
#[test]
fn a_linked_file_stays_a_link() {
    let folder = tempfile::tempdir().unwrap();
    let real = folder.path().join("synchronized");
    std::fs::create_dir(&real).unwrap();
    std::fs::write(real.join("shortcuts.json"), "").unwrap();
    let path = folder.path().join("editor-shortcuts.json");
    std::os::unix::fs::symlink(real.join("shortcuts.json"), &path).unwrap();
    let own = shortcuts(&[("save", &["Ctrl+S"])]);
    save_shortcuts(&own, &path).unwrap();
    assert!(std::fs::symlink_metadata(&path).unwrap().is_symlink());
    assert_eq!(load_shortcuts(&real.join("shortcuts.json")), (own, None));
}
