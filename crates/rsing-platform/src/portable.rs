//! The portable game: with a file `portable.txt` beside the program, everything
//! that the game writes stays in the folder `Data` beside it.

use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

/// Its content does not matter.
const MARK: &str = "portable.txt";
/// Windows hides the ending, so people write it twice.
const MARK_TWICE: &str = "portable.txt.txt";
const DATA: &str = "Data";
/// Stands in the data folder until somebody has said whether the data of the usual
/// folder should be copied, and with [`COPY`] in it until that is done.
const FIRST_START: &str = "first-start";
const COPY: &[u8] = b"copy";
const SETTINGS: &str = "settings.json";
const STATISTICS: &str = "statistics.sqlite3";

static HOME: OnceLock<PathBuf> = OnceLock::new();

/// The folder with the program, if the game is portable.
pub fn home() -> Option<&'static Path> {
    HOME.get().map(PathBuf::as_path)
}

/// The folder in which the program lies. On macOS that is the one with the app.
fn folder_of(program: &Path) -> Option<&Path> {
    let folder = program.parent()?;
    if folder.ends_with("Contents/MacOS") {
        return folder.parent()?.parent()?.parent();
    }
    Some(folder)
}

fn find(program: &Path) -> Option<PathBuf> {
    let folder = folder_of(program)?;
    let marked = [MARK, MARK_TWICE]
        .iter()
        .any(|mark| folder.join(mark).is_file());
    marked.then(|| folder.to_path_buf())
}

/// Why the portable game could not start as people expect.
#[derive(Debug)]
pub enum Problem {
    /// Nothing can be written beside the program. The data must not go to another
    /// place than people think, so the game ends.
    Unwritable(PathBuf, io::Error),
    /// The data was not copied. The game goes on and asks again.
    NotCopied(io::Error),
}

/// Look for the mark, and keep all data beside the program if it is there. If the
/// player wanted a copy of the usual data, it is made now, while nothing is open.
/// Has to come before anything is read.
pub fn start() -> Result<(), Problem> {
    let Some(home) = std::env::current_exe().ok().and_then(|exe| find(&exe)) else {
        return Ok(());
    };
    let data = home.join(DATA);
    let usual = crate::config::usual_config_dir();
    prepare(&data, &usual).map_err(|error| Problem::Unwritable(data.clone(), error))?;
    // Players look here for the place of their songs.
    let _ = std::fs::create_dir_all(songs_in(&home));
    let copied = copy_if_wanted(&usual, &data);
    crate::config::set_data_dir(data);
    let _ = HOME.set(home);
    copied.map_err(Problem::NotCopied)
}

/// The main folder with songs of the portable game.
pub fn songs() -> Option<PathBuf> {
    home().map(songs_in)
}

fn songs_in(home: &Path) -> PathBuf {
    home.join("Songs")
}

fn has_data(folder: &Path) -> bool {
    [SETTINGS, STATISTICS]
        .iter()
        .any(|file| folder.join(file).exists())
}

fn prepare(data: &Path, usual: &Path) -> io::Result<()> {
    std::fs::create_dir_all(data)?;
    let probe = data.join(".write-test");
    std::fs::write(&probe, b"")?;
    std::fs::remove_file(&probe)?;
    if !has_data(data) && has_data(usual) {
        std::fs::write(data.join(FIRST_START), b"")?;
    }
    Ok(())
}

/// The settings of the usual folder, while nobody has said yet whether to copy them.
pub fn asks_for_copy() -> Option<PathBuf> {
    let asks = home()?.join(DATA).join(FIRST_START).exists();
    asks.then(|| crate::config::usual_config_dir().join(SETTINGS))
}

/// Remember the answer. The copy is made by the next [`start`].
pub fn answer(copy: bool) -> io::Result<()> {
    let Some(home) = home() else { return Ok(()) };
    let note = home.join(DATA).join(FIRST_START);
    if copy {
        std::fs::write(note, COPY)
    } else {
        std::fs::remove_file(note)
    }
}

/// The usual folder stays as it is. A copy that fails changes nothing.
fn copy_if_wanted(usual: &Path, data: &Path) -> io::Result<()> {
    let note = data.join(FIRST_START);
    if std::fs::read(&note).ok().as_deref() != Some(COPY) {
        return Ok(());
    }
    let new = data.join(".copy");
    let _ = std::fs::remove_dir_all(&new);
    if let Err(error) = copy_folder(usual, &new) {
        let _ = std::fs::remove_dir_all(&new);
        std::fs::write(&note, b"")?;
        return Err(error);
    }
    // What the first start has written goes, or it would mix with the copy.
    for rest in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(data.join(format!("{STATISTICS}{rest}")));
    }
    move_into(&new, data)?;
    std::fs::remove_dir_all(&new)?;
    std::fs::remove_file(note)
}

fn copy_folder(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let text = name.to_string_lossy();
        // Locks, older copies and unfinished files belong to the other place. Backing
        // tracks can take 2 GiB, and the game makes them again.
        let stays = text.contains(".owner.")
            || text == crate::config::BACKING_CACHE
            || text.starts_with("statistics.before-")
            || text.ends_with("-shm")
            || text.ends_with(".tmp");
        if stays {
            continue;
        }
        // Follow links: a linked folder with themes comes along.
        let (source, target) = (entry.path(), to.join(&name));
        if source.is_dir() {
            copy_folder(&source, &target)?;
        } else {
            std::fs::copy(&source, &target)?;
        }
    }
    Ok(())
}

fn move_into(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            move_into(&entry.path(), &target)?;
        } else {
            std::fs::rename(entry.path(), target)?;
        }
    }
    Ok(())
}

/// The way from `home` to an absolute `path` on the same disk, with `/` on every
/// system. A path has none if it shares nothing with `home`.
pub fn way_to(path: &Path, home: &Path) -> Option<String> {
    let (path, home): (Vec<_>, Vec<_>) = (path.components().collect(), home.components().collect());
    let shared = path.iter().zip(&home).take_while(|(a, b)| a == b).count();
    let plain = |part: &Component| !matches!(part, Component::Prefix(_) | Component::RootDir);
    // The disk of Windows is shared at least, and more than the root elsewhere.
    let disk = path
        .first()
        .is_some_and(|part| matches!(part, Component::Prefix(_)));
    if shared == 0 || !(disk || path[..shared].iter().any(plain)) {
        return None;
    }
    let up = home[shared..].iter().map(|_| Some(".."));
    let down = path[shared..].iter().map(|part| part.as_os_str().to_str());
    let parts: Option<Vec<_>> = up.chain(down).collect();
    let parts = parts?;
    Some(if parts.is_empty() {
        ".".into()
    } else {
        parts.join("/")
    })
}

/// Where a folder is now, that was at `path` and at the end of `way` from the program.
/// The disk can have another letter or name on this computer.
pub fn found_at(path: &str, way: &str, home: &Path) -> String {
    let mut place = home.to_path_buf();
    for part in way.split('/') {
        match part {
            "." => {}
            ".." => {
                place.pop();
            }
            part => place.push(part),
        }
    }
    match place.to_str() {
        Some(found) if place.is_dir() => found.into(),
        _ => path.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mark_lies_beside_the_program_and_on_a_mac_beside_the_app() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let program = folder.join("Dracanto.exe");
        let app = folder.join("Dracanto.app/Contents/MacOS/rsing");
        assert_eq!(find(&program), None);
        for mark in [MARK, MARK_TWICE] {
            std::fs::write(folder.join(mark), "").unwrap();
            assert_eq!(find(&program).as_deref(), Some(folder), "{mark}");
            assert_eq!(find(&app).as_deref(), Some(folder), "{mark}");
            std::fs::remove_file(folder.join(mark)).unwrap();
        }
    }

    #[test]
    fn the_usual_data_is_copied_once_and_only_after_a_question() {
        let folder = tempfile::tempdir().unwrap();
        let (usual, data) = (folder.path().join("usual"), folder.path().join("Data"));
        // Nothing to copy, so there is no question.
        prepare(&data, &usual).unwrap();
        assert!(!data.join(FIRST_START).exists());

        for name in ["Themes/own", "models", crate::config::BACKING_CACHE] {
            std::fs::create_dir_all(usual.join(name)).unwrap();
        }
        let track = format!("{}/song", crate::config::BACKING_CACHE);
        for file in [
            &track,
            "models/htdemucs.safetensors",
            SETTINGS,
            STATISTICS,
            "statistics.sqlite3-wal",
            "statistics.sqlite3-shm",
            "statistics.owner.sqlite3",
            "statistics.before-parts-1.sqlite3",
            "Themes/own/theme.yaml",
        ] {
            std::fs::write(usual.join(file), "usual").unwrap();
        }
        prepare(&data, &usual).unwrap();
        let note = data.join(FIRST_START);
        assert!(note.exists());
        // The first start opens new statistics. The question stays without an answer.
        std::fs::write(data.join(STATISTICS), "new").unwrap();
        std::fs::write(data.join("statistics.sqlite3-wal"), "new").unwrap();
        let read = |file: &str| std::fs::read_to_string(data.join(file)).ok();
        prepare(&data, &usual).unwrap();
        copy_if_wanted(&usual, &data).unwrap();
        assert!(note.exists());
        assert_eq!(read(STATISTICS).as_deref(), Some("new"));

        std::fs::write(&note, COPY).unwrap();
        copy_if_wanted(&usual, &data).unwrap();
        for file in [
            SETTINGS,
            STATISTICS,
            "statistics.sqlite3-wal",
            "Themes/own/theme.yaml",
            "models/htdemucs.safetensors",
        ] {
            assert_eq!(read(file).as_deref(), Some("usual"), "{file}");
        }
        assert_eq!(read("statistics.owner.sqlite3"), None);
        assert_eq!(read(&track), None);
        assert_eq!(read("statistics.before-parts-1.sqlite3"), None);
        assert!(!note.exists() && !data.join(".copy").exists());
        // What is written from now on is never overwritten.
        std::fs::write(data.join(SETTINGS), "portable").unwrap();
        prepare(&data, &usual).unwrap();
        copy_if_wanted(&usual, &data).unwrap();
        assert_eq!(read(SETTINGS).as_deref(), Some("portable"));
        let original = std::fs::read_to_string(usual.join(SETTINGS)).unwrap();
        assert_eq!(original, "usual");
    }

    #[test]
    fn a_copy_that_fails_changes_nothing_and_is_asked_for_again() {
        let folder = tempfile::tempdir().unwrap();
        let (usual, data) = (folder.path().join("gone"), folder.path().join("Data"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join(SETTINGS), "new").unwrap();
        std::fs::write(data.join(FIRST_START), COPY).unwrap();
        assert!(copy_if_wanted(&usual, &data).is_err());
        assert_eq!(std::fs::read(data.join(FIRST_START)).unwrap(), b"");
        assert_eq!(std::fs::read(data.join(SETTINGS)).unwrap(), b"new");
        assert!(!data.join(".copy").exists());
    }

    #[test]
    fn a_place_that_cannot_be_written_is_an_error() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("Data");
        std::fs::write(&file, "").unwrap();
        assert!(prepare(&file, folder.path()).is_err());
    }

    #[test]
    fn folders_on_the_same_disk_are_found_under_another_name_of_it() {
        let disks = tempfile::tempdir().unwrap();
        // With the separators of the system, as the game writes them.
        let disk = |name: &str| -> PathBuf { disks.path().join(name).components().collect() };
        let (home, songs) = (disk("E/Dracanto"), disk("E/Karaoke/Pop"));
        let way = way_to(&songs, &home).unwrap();
        assert_eq!(way, "../Karaoke/Pop");
        assert_eq!(way_to(&home.join("Songs"), &home).unwrap(), "Songs");
        assert_eq!(way_to(&home, &home).unwrap(), ".");

        let old = songs.to_str().unwrap();
        let there = disk("F/Karaoke/Pop");
        std::fs::create_dir_all(&there).unwrap();
        assert_eq!(
            found_at(old, &way, &disk("F/Dracanto")),
            there.to_str().unwrap()
        );
        // Not there: the old name stays, and the list shows it as missing.
        assert_eq!(found_at(old, &way, &disk("G/Dracanto")), old);
    }

    #[test]
    fn another_disk_has_no_way() {
        #[cfg(windows)]
        let (home, near, far) = (r"E:\Dracanto", r"E:\Songs", r"C:\Songs");
        #[cfg(not(windows))]
        let (home, near, far) = ("/stick/Dracanto", "/stick/Songs", "/srv/Songs");
        assert_eq!(
            way_to(Path::new(near), Path::new(home)).unwrap(),
            "../Songs"
        );
        assert_eq!(way_to(Path::new(far), Path::new(home)), None);
    }
}
