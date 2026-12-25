//! Saving charts and keeping unsaved work.

use std::path::Path;

use rsing_library::{
    backup_of, continue_recovery, drop_recovery, find_recovery, open_chart, overwrite_chart,
    save_chart, scan_library, try_saving, write_recovery, ChartFile, Recovery, SaveError, Saved,
};
use tempfile::TempDir;

/// Neither UTF-8 nor one kind of line ending: files are bytes here.
const OLD: &[u8] = b"#TITLE:D\xe9mo\r\n#ARTIST:A\n: 0 4 0 one\r\nE";
const NEW: &[u8] = b"#TITLE:D\xe9mo\r\n#ARTIST:A\n: 0 4 2 one\r\nE";

fn song() -> (TempDir, ChartFile) {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("song.txt");
    std::fs::write(&path, OLD).unwrap();
    let chart = open_chart(&path).unwrap();
    (folder, chart)
}

fn names(folder: &Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap().flatten();
    let mut names: Vec<_> = entries
        .map(|entry| entry.file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn read(folder: &Path, name: &str) -> Vec<u8> {
    std::fs::read(folder.join(name)).unwrap()
}

/// An administrator may do everything, so a test with a protected folder
/// proves nothing then.
#[cfg(unix)]
fn protected(folder: &Path) -> bool {
    let probe = std::fs::write(folder.join("probe"), "");
    if probe.is_ok() {
        std::fs::remove_file(folder.join("probe")).unwrap();
        eprintln!("skipped: this user may write into read-only folders");
    }
    probe.is_err()
}

#[test]
fn a_save_replaces_the_chart_and_keeps_the_original_once() {
    let (folder, mut chart) = song();
    let folder = folder.path();
    assert_eq!(chart.bytes, OLD);
    let backup = chart.real_path.with_file_name("song.txt.bak");
    let first = save_chart(&mut chart, NEW.to_vec()).unwrap();
    assert!(first.written && !first.unconfirmed);
    assert_eq!(first.backup, Some(backup));
    assert_eq!(names(folder), ["song.txt", "song.txt.bak"]);
    assert_eq!(read(folder, "song.txt"), NEW);
    assert_eq!(read(folder, "song.txt.bak"), OLD);
    // The next save knows the content of this one, and the copy stays.
    assert!(!chart.touched());
    let second = save_chart(&mut chart, b"third".to_vec()).unwrap();
    assert_eq!((second.written, second.backup), (true, None));
    assert_eq!(read(folder, "song.txt"), b"third");
    assert_eq!(read(folder, "song.txt.bak"), OLD);
    assert_eq!(names(folder), ["song.txt", "song.txt.bak"]);
}

#[test]
fn a_backup_that_exists_is_never_overwritten() {
    let (folder, mut chart) = song();
    std::fs::write(folder.path().join("song.txt.bak"), "years ago").unwrap();
    let saved = save_chart(&mut chart, NEW.to_vec()).unwrap();
    assert_eq!((saved.written, saved.backup), (true, None));
    assert_eq!(read(folder.path(), "song.txt.bak"), b"years ago");
}

#[test]
fn saving_the_same_content_touches_nothing() {
    let (folder, mut chart) = song();
    let long_ago = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    set_time(&chart.path, long_ago);
    let before = std::fs::metadata(&chart.path).unwrap();
    assert_eq!(
        save_chart(&mut chart, OLD.to_vec()).unwrap(),
        Saved::default()
    );
    let after = std::fs::metadata(&chart.path).unwrap();
    assert_eq!(after.modified().unwrap(), before.modified().unwrap());
    assert_eq!(names(folder.path()), ["song.txt"]);
}

fn set_time(path: &Path, time: std::time::SystemTime) {
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(time).unwrap();
}

#[test]
fn a_chart_that_another_program_changed_is_only_overwritten_on_purpose() {
    let (folder, mut chart) = song();
    let folder = folder.path();
    // Same length and time: only the content tells.
    let time = std::fs::metadata(&chart.path).unwrap().modified().unwrap();
    let foreign: Vec<u8> = OLD.iter().rev().copied().collect();
    std::fs::write(&chart.path, &foreign).unwrap();
    set_time(&chart.path, time);
    let opened = chart.clone();
    for _ in 0..2 {
        let refused = save_chart(&mut chart, NEW.to_vec()).unwrap_err();
        assert!(matches!(refused, SaveError::ChangedOnDisk), "{refused:?}");
        assert!(refused.can_overwrite());
        assert_eq!(chart, opened, "it can be saved again");
        assert_eq!(names(folder), ["song.txt"]);
        assert_eq!(read(folder, "song.txt"), foreign);
    }
    // The copy holds what this save takes away.
    assert!(overwrite_chart(&mut chart, NEW.to_vec())
        .unwrap()
        .backup
        .is_some());
    assert_eq!(read(folder, "song.txt"), NEW);
    assert_eq!(read(folder, "song.txt.bak"), foreign);
    // Somebody else did the same work already.
    std::fs::write(&chart.path, "same").unwrap();
    let nothing = save_chart(&mut chart, b"same".to_vec()).unwrap();
    assert_eq!(nothing, Saved::default());
    // From now on it is the player's file again.
    save_chart(&mut chart, b"third".to_vec()).unwrap();
    assert_eq!(read(folder, "song.txt"), b"third");
}

#[test]
fn a_chart_that_is_gone_is_only_written_again_on_purpose() {
    let (folder, mut chart) = song();
    let folder = folder.path();
    assert!(!chart.touched());
    std::fs::remove_file(&chart.path).unwrap();
    assert!(chart.touched());
    let refused = save_chart(&mut chart, NEW.to_vec()).unwrap_err();
    assert!(matches!(refused, SaveError::Missing), "{refused:?}");
    assert!(refused.can_overwrite());
    assert!(names(folder).is_empty());
    overwrite_chart(&mut chart, NEW.to_vec()).unwrap();
    assert_eq!(read(folder, "song.txt"), NEW);
    assert_eq!(read(folder, "song.txt.bak"), OLD);
    assert!(!chart.touched());
}

#[test]
fn a_missing_folder_is_not_created() {
    let (root, mut chart) = song();
    let folder = root.path().join("Song");
    std::fs::create_dir(&folder).unwrap();
    std::fs::rename(&chart.path, folder.join("song.txt")).unwrap();
    chart = open_chart(&folder.join("song.txt")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    for save in [save_chart, overwrite_chart] {
        let refused = save(&mut chart, NEW.to_vec()).unwrap_err();
        assert!(matches!(refused, SaveError::FolderMissing), "{refused:?}");
        assert!(!refused.can_overwrite(), "a question would not help");
    }
    assert!(!folder.exists());
}

#[test]
fn what_a_crash_left_behind_is_cleaned_up() {
    let (folder, mut chart) = song();
    let left = folder.path().join(".dracanto-1766650000000000000-7-0.tmp");
    std::fs::write(&left, "half").unwrap();
    save_chart(&mut chart, NEW.to_vec()).unwrap();
    assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
    assert_eq!(read(folder.path(), "song.txt"), NEW);
}

/// The systems allow 255 characters or bytes.
#[test]
fn a_long_file_name_is_no_problem_until_the_copy_has_no_room() {
    for (length, fits) in [(239, true), (251, true), (252, false), (255, false)] {
        let folder = tempfile::tempdir().unwrap();
        let name = format!("{}.txt", "a".repeat(length - 4));
        std::fs::write(folder.path().join(&name), OLD).unwrap();
        let mut chart = open_chart(&folder.path().join(&name)).unwrap();
        // Known before anything is edited.
        let tried = try_saving(&chart);
        assert_eq!(names(folder.path()), [name.as_str()]);
        assert_eq!(tried.is_ok(), fits, "{tried:?}");
        let saved = save_chart(&mut chart, NEW.to_vec());
        if fits {
            let backup = format!("{name}.bak");
            assert_eq!(names(folder.path()), [name.as_str(), &backup]);
            assert_eq!(read(folder.path(), &name), NEW);
        } else {
            let refused = saved.unwrap_err();
            assert!(matches!(refused, SaveError::NameTooLong), "{refused:?}");
            assert!(matches!(tried, Err(SaveError::NameTooLong)), "{tried:?}");
            assert_eq!(names(folder.path()), [name.as_str()]);
            assert_eq!(read(folder.path(), &name), OLD);
        }
    }
}

#[test]
fn trying_to_save_changes_nothing() {
    let (folder, chart) = song();
    let before = std::fs::metadata(&chart.path).unwrap().modified().unwrap();
    try_saving(&chart).unwrap();
    assert_eq!(names(folder.path()), ["song.txt"]);
    assert_eq!(read(folder.path(), "song.txt"), OLD);
    assert_eq!(
        std::fs::metadata(&chart.path).unwrap().modified().unwrap(),
        before
    );
    assert_eq!(backup_of(&chart), None);
    // The copy of the original does not stand in the way.
    save_chart(&mut chart.clone(), NEW.to_vec()).unwrap();
    let chart = open_chart(&chart.path).unwrap();
    try_saving(&chart).unwrap();
    let backup = backup_of(&chart).unwrap();
    assert_eq!(backup.file_name().unwrap(), "song.txt.bak");
}

#[test]
fn a_write_protected_chart_is_left_alone() {
    let (folder, mut chart) = song();
    let protect = |on| {
        let mut mode = std::fs::metadata(&chart.path).unwrap().permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        mode.set_readonly(on);
        std::fs::set_permissions(&chart.path, mode).unwrap();
    };
    protect(true);
    let writable = std::fs::File::options().write(true).open(&chart.path);
    if writable.is_ok() {
        eprintln!("skipped: this user may write into read-only files");
        return;
    }
    for save in [save_chart, overwrite_chart] {
        let refused = save(&mut chart.clone(), NEW.to_vec()).unwrap_err();
        assert!(matches!(refused, SaveError::ReadOnlyFile), "{refused:?}");
    }
    let tried = try_saving(&chart);
    assert!(matches!(tried, Err(SaveError::ReadOnlyFile)), "{tried:?}");
    assert_eq!(names(folder.path()), ["song.txt"]);
    assert_eq!(read(folder.path(), "song.txt"), OLD);
    protect(false);
    save_chart(&mut chart, NEW.to_vec()).unwrap();
}

#[cfg(unix)]
#[test]
fn a_read_only_folder_is_named_as_the_reason() {
    use std::os::unix::fs::PermissionsExt;
    let (folder, mut chart) = song();
    let folder = folder.path();
    let mode = |bits| std::fs::set_permissions(folder, PermissionsExt::from_mode(bits)).unwrap();
    mode(0o555);
    let refused = protected(folder).then(|| {
        let tried = try_saving(&chart).unwrap_err();
        [tried, save_chart(&mut chart, NEW.to_vec()).unwrap_err()]
    });
    mode(0o755);
    let Some(refused) = refused else { return };
    for refused in refused {
        assert!(matches!(refused, SaveError::ReadOnlyFolder), "{refused:?}");
    }
    assert_eq!(names(folder), ["song.txt"]);
    assert_eq!(read(folder, "song.txt"), OLD);
    save_chart(&mut chart, NEW.to_vec()).unwrap();
}

#[cfg(unix)]
#[test]
fn a_save_that_the_disk_does_not_confirm_is_told_apart() {
    use std::os::unix::fs::PermissionsExt;
    let (folder, mut chart) = song();
    let folder = folder.path();
    let mode = |bits| std::fs::set_permissions(folder, PermissionsExt::from_mode(bits)).unwrap();
    // Files can be made in this folder, but nobody can open the folder itself.
    mode(0o333);
    let skip = std::fs::File::open(folder).is_ok();
    let saved = save_chart(&mut chart, NEW.to_vec()).unwrap();
    // Saving once more writes nothing, but it is no confirmation either.
    let again = save_chart(&mut chart, NEW.to_vec()).unwrap();
    mode(0o755);
    if skip {
        eprintln!("skipped: this user may open every folder");
        return;
    }
    assert!(saved.written && saved.unconfirmed);
    assert!(!again.written && again.unconfirmed);
    // It is a save all the same: the chart is new and the copy stays.
    assert_eq!(names(folder), ["song.txt", "song.txt.bak"]);
    assert_eq!(read(folder, "song.txt"), NEW);
    // A recovery copy is only offered if the old chart is back.
    let recovery = folder.join("recovery");
    write_recovery(&chart, NEW, &recovery).unwrap();
    assert_eq!(find_recovery(&chart, &recovery).unwrap(), None);
    std::fs::write(&chart.path, OLD).unwrap();
    let old = open_chart(&chart.path).unwrap();
    let found = find_recovery(&old, &recovery).unwrap().unwrap();
    assert_eq!(
        (found.bytes.as_slice(), found.changed_elsewhere),
        (NEW, true)
    );
    std::fs::write(&chart.path, NEW).unwrap();
    let later = save_chart(&mut chart, NEW.to_vec()).unwrap();
    assert_eq!(later, Saved::default(), "the disk has it now");
}

#[cfg(unix)]
#[test]
fn chart_and_backup_keep_the_permissions() {
    use std::os::unix::fs::PermissionsExt;
    // Neither is what a new file would get.
    for bits in [0o600, 0o666] {
        let (_folder, mut chart) = song();
        std::fs::set_permissions(&chart.path, PermissionsExt::from_mode(bits)).unwrap();
        let backup = save_chart(&mut chart, NEW.to_vec()).unwrap().backup;
        for path in [&chart.path, &backup.unwrap()] {
            let mode = std::fs::metadata(path).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, bits, "{}", path.display());
        }
    }
}

#[cfg(unix)]
#[test]
fn a_linked_chart_is_saved_where_it_really_is() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let [real, links] = ["real", "links"].map(|name| {
        let folder = root.path().join(name);
        std::fs::create_dir(&folder).unwrap();
        folder
    });
    std::fs::write(real.join("song.txt"), OLD).unwrap();
    symlink("../real/song.txt", links.join("other name.txt")).unwrap();
    symlink(&real, root.path().join("folder")).unwrap();
    let recovery = root.path().join("recovery");

    let mut linked = open_chart(&links.join("other name.txt")).unwrap();
    write_recovery(&linked, b"unsaved", &recovery).unwrap();
    save_chart(&mut linked, NEW.to_vec()).unwrap();
    let link = std::fs::symlink_metadata(&linked.path).unwrap();
    assert!(link.is_symlink(), "the link stays");
    assert_eq!(names(&links), ["other name.txt"]);
    assert_eq!(names(&real), ["song.txt", "song.txt.bak"]);
    assert_eq!(read(&real, "song.txt"), NEW);

    // Every way to the file is the same chart.
    let mut other = open_chart(&root.path().join("folder").join("song.txt")).unwrap();
    assert_ne!(other.path, linked.path);
    assert_eq!(other.real_path, linked.real_path);
    let found = find_recovery(&other, &recovery).unwrap().unwrap();
    assert_eq!(found.bytes, b"unsaved");
    save_chart(&mut other, b"third".to_vec()).unwrap();
    assert_eq!(read(&links, "other name.txt"), b"third");
    assert!(linked.touched());
}

#[test]
fn the_scan_takes_none_of_the_files_for_a_chart() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("Song");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("a.mp3"), b"fake").unwrap();
    let text = b"#TITLE:T\n#ARTIST:A\n#BPM:300\n#AUDIO:a.mp3\n: 0 4 0 one\nE\n";
    let path = folder.join("song.txt");
    std::fs::write(&path, text).unwrap();
    let mut chart = open_chart(&path).unwrap();
    save_chart(&mut chart, [text, "after\n".as_bytes()].concat()).unwrap();
    std::fs::write(folder.join(".dracanto-1-7-0.tmp"), text).unwrap();
    assert_eq!(names(&folder).len(), 4);
    let library = scan_library(root.path());
    assert_eq!(library.songs.len(), 1);
    assert_eq!(library.songs[0].txt_path, path);
    assert_eq!(library.errors, Vec::<String>::new());
}

#[test]
fn opening_tells_why_it_fails() {
    let folder = tempfile::tempdir().unwrap();
    let missing = open_chart(&folder.path().join("song.txt")).unwrap_err();
    assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
    assert!(open_chart(folder.path()).is_err(), "a folder is no chart");
}

#[test]
fn unsaved_work_is_found_again_until_it_is_dropped() {
    let (root, chart) = song();
    // The folder does not exist before the first copy.
    let folder = root.path().join("data").join("recovery");
    assert_eq!(find_recovery(&chart, &folder).unwrap(), None);
    drop_recovery(&chart, &folder).unwrap();
    let now = || {
        let age = std::time::UNIX_EPOCH.elapsed().unwrap();
        age.as_secs() as i64
    };
    let before = now();
    // The text comes back byte for byte, and the last copy counts.
    for text in [b"\nfirst\r\n\n".as_slice(), b"", NEW] {
        write_recovery(&chart, text, &folder).unwrap();
        let found = find_recovery(&chart, &folder).unwrap().unwrap();
        assert_eq!(found.bytes, text);
        assert!(!found.changed_elsewhere);
        assert!((before..=now()).contains(&found.time));
        assert_eq!(names(&folder).len(), 1);
    }
    // A person finds the chart in it too.
    let content = read(&folder, &names(&folder)[0]);
    let about = String::from_utf8_lossy(&content);
    let about: serde_json::Value = serde_json::from_str(about.lines().next().unwrap()).unwrap();
    assert_eq!(about["path"], chart.real_path.to_str().unwrap());
    assert!(content.ends_with(NEW));
    // Another chart has its own copy.
    let other = root.path().join("other.txt");
    std::fs::write(&other, OLD).unwrap();
    let other = open_chart(&other).unwrap();
    assert_eq!(find_recovery(&other, &folder).unwrap(), None);
    write_recovery(&other, b"other", &folder).unwrap();
    drop_recovery(&chart, &folder).unwrap();
    assert_eq!(find_recovery(&chart, &folder).unwrap(), None);
    assert!(find_recovery(&other, &folder).unwrap().is_some());
    assert_eq!(names(&folder).len(), 1);
}

#[test]
fn unsaved_work_on_a_chart_that_changed_since_is_marked() {
    let (root, mut chart) = song();
    let folder = root.path().join("recovery");
    write_recovery(&chart, b"unsaved", &folder).unwrap();
    let again = |chart: &ChartFile| {
        let chart = open_chart(&chart.path).unwrap();
        find_recovery(&chart, &folder).unwrap()
    };
    let marked = |found: Option<Recovery>| found.map(|found| found.changed_elsewhere);
    assert_eq!(marked(again(&chart)), Some(false));
    std::fs::write(&chart.path, "foreign").unwrap();
    assert_eq!(marked(again(&chart)), Some(true));
    // The copy of a chart that was saved in between belongs to the saved one.
    overwrite_chart(&mut chart, NEW.to_vec()).unwrap();
    write_recovery(&chart, b"unsaved", &folder).unwrap();
    assert_eq!(marked(again(&chart)), Some(false));
}

#[test]
fn work_that_goes_on_from_a_copy_keeps_its_mark() {
    let (root, mut chart) = song();
    let folder = root.path().join("recovery");
    write_recovery(&chart, b"unsaved", &folder).unwrap();
    let old = find_recovery(&chart, &folder).unwrap().unwrap();
    // Nothing has changed until now, however often the copy is written.
    continue_recovery(&chart, &old, b"unsaved", &folder).unwrap();
    let again = find_recovery(&chart, &folder).unwrap().unwrap();
    assert_eq!(
        (again.bytes.as_slice(), again.changed_elsewhere),
        (b"unsaved".as_slice(), false)
    );
    // A save makes the copy an old one, no matter who writes it again.
    save_chart(&mut chart, NEW.to_vec()).unwrap();
    for bytes in [b"unsaved".as_slice(), b"and more"] {
        continue_recovery(&chart, &again, bytes, &folder).unwrap();
        let found = find_recovery(&chart, &folder).unwrap().unwrap();
        assert_eq!(
            (found.bytes.as_slice(), found.changed_elsewhere),
            (bytes, true)
        );
    }
}

#[test]
fn work_that_was_saved_is_not_offered() {
    let (root, mut chart) = song();
    let folder = root.path().join("recovery");
    write_recovery(&chart, NEW, &folder).unwrap();
    // The game ended after the save, before it removed the copy.
    save_chart(&mut chart, NEW.to_vec()).unwrap();
    assert_eq!(find_recovery(&chart, &folder).unwrap(), None);
}

#[test]
fn a_damaged_copy_is_reported_and_kept() {
    let (root, chart) = song();
    let folder = root.path().join("recovery");
    write_recovery(&chart, NEW, &folder).unwrap();
    let file = folder.join(&names(&folder)[0]);
    let content = std::fs::read(&file).unwrap();
    let newer = [
        br#"{"version":2,"opened":"","time":0}"#.as_slice(),
        b"\ntext",
    ]
    .concat();
    for damaged in [&content[..20], b"", b"\n\n", b"{}\ntext", &newer] {
        std::fs::write(&file, damaged).unwrap();
        let error = find_recovery(&chart, &folder).unwrap_err();
        assert_eq!(error.kind(), std::io::ErrorKind::InvalidData);
        assert_eq!(std::fs::read(&file).unwrap(), damaged);
    }
    // It does not stop the next copy.
    write_recovery(&chart, NEW, &folder).unwrap();
    assert!(find_recovery(&chart, &folder).unwrap().is_some());
}

#[test]
fn everything_can_move_to_a_worker_thread() {
    fn check<T: Send + 'static>() {}
    check::<ChartFile>();
    check::<Result<Saved, SaveError>>();
    check::<std::io::Result<Option<Recovery>>>();
}
