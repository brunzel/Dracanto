//! Where people keep their files: folders of the user and other disks. They
//! are the starting points for choosing a folder or a file.

use std::path::{Path, PathBuf};

use crate::config::home_dir;
use crate::folders::user_folder;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Place {
    Home,
    Desktop,
    Documents,
    Downloads,
    Music,
    /// Where UltraStar Deluxe keeps its results.
    UltraStar,
    /// A disk with its name.
    Disk(String),
}

/// All places that exist now. Asking a sleeping disk takes time, so this belongs
/// on a worker.
pub fn places() -> Vec<(Place, PathBuf)> {
    let mut places = user_places(&home_dir(), user_folder);
    if cfg!(windows) {
        let _quiet = NoDiskQuestions::new();
        let drives = ('C'..='Z').map(|letter| format!("{letter}:"));
        let drives = drives.map(|name| (PathBuf::from(format!("{name}\\")), name));
        let found = drives.filter(|(path, _)| path.is_dir());
        places.extend(found.map(|(path, name)| (Place::Disk(name), path)));
        return places;
    }
    let user = home_dir();
    let user = user.file_name().unwrap_or_default();
    let mounts = if cfg!(target_os = "macos") {
        vec![PathBuf::from("/Volumes")]
    } else {
        vec![
            Path::new("/run/media").join(user),
            Path::new("/media").join(user),
            PathBuf::from("/mnt"),
        ]
    };
    places.extend(mounts.iter().flat_map(|folder| disks_in(folder)));
    places
}

/// The folder of UltraStar Deluxe, if it has one for this user. Its name can be hidden
/// from every list. A game that was only unpacked keeps everything beside itself. On
/// the Mac old versions had a folder for every number.
pub fn ultrastar() -> Option<(Place, PathBuf)> {
    let folder = if cfg!(windows) {
        PathBuf::from(std::env::var_os("APPDATA")?).join("ultrastardx")
    } else if cfg!(target_os = "macos") {
        newest_ultrastar(&home_dir().join("Library/Application Support"))?
    } else {
        home_dir().join(".ultrastardx")
    };
    folder.is_dir().then_some((Place::UltraStar, folder))
}

/// The folder in here whose UltraStar was used last.
fn newest_ultrastar(folder: &Path) -> Option<PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let named = entries.filter(|e| e.file_name().to_string_lossy().starts_with("UltraStar"));
    let dated = named.filter_map(|entry| {
        let results = std::fs::metadata(entry.path().join("Ultrastar.db")).ok()?;
        Some((results.modified().ok()?, entry.path()))
    });
    dated.max().map(|(_, path)| path)
}

/// Windows may ask for a disk when a card reader without one is looked at. While
/// this lives, it does not do so for this thread.
struct NoDiskQuestions {
    #[cfg(windows)]
    before: u32,
}

#[cfg(windows)]
#[link(name = "kernel32")]
extern "system" {
    fn SetThreadErrorMode(new: u32, old: *mut u32) -> i32;
}

impl NoDiskQuestions {
    fn new() -> Self {
        #[cfg(windows)]
        {
            // SEM_FAILCRITICALERRORS
            const FAIL_WITHOUT_ASKING: u32 = 1;
            let mut before = 0;
            // SAFETY: a flag for this thread, and a place for the old ones.
            unsafe { SetThreadErrorMode(FAIL_WITHOUT_ASKING, &mut before) };
            Self { before }
        }
        #[cfg(not(windows))]
        Self {}
    }
}

#[cfg(windows)]
impl Drop for NoDiskQuestions {
    fn drop(&mut self) {
        // SAFETY: the flags that `new` found; nobody asks for the present ones.
        unsafe { SetThreadErrorMode(self.before, std::ptr::null_mut()) };
    }
}

/// `folder` finds a folder by its name in the list of Linux and by its usual one.
fn user_places(home: &Path, folder: impl Fn(&str, &str) -> PathBuf) -> Vec<(Place, PathBuf)> {
    let inside = [
        (Place::Music, folder("XDG_MUSIC_DIR", "Music")),
        (Place::Desktop, folder("XDG_DESKTOP_DIR", "Desktop")),
        (Place::Documents, folder("XDG_DOCUMENTS_DIR", "Documents")),
        (Place::Downloads, folder("XDG_DOWNLOAD_DIR", "Downloads")),
    ];
    let all = std::iter::once((Place::Home, home.to_path_buf())).chain(inside);
    all.filter(|(_, path)| path.is_dir()).collect()
}

/// Every folder in here is a disk. What the system hides is none for people.
fn disks_in(folder: &Path) -> Vec<(Place, PathBuf)> {
    let name = |path: &Path| -> String {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().into()
    };
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut disks: Vec<PathBuf> = entries
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .filter(|path| !name(path).starts_with('.'))
        .collect();
    disks.sort();
    let disks = disks.into_iter();
    disks.map(|path| (Place::Disk(name(&path)), path)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn questions_for_a_disk_are_off_only_while_drives_are_looked_at() {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetThreadErrorMode() -> u32;
        }
        // SAFETY: a plain call without arguments.
        let mode = || unsafe { GetThreadErrorMode() };
        let before = mode();
        let quiet = NoDiskQuestions::new();
        assert_eq!(mode() & 1, 1);
        drop(quiet);
        assert_eq!(mode(), before);
    }

    #[test]
    fn the_ultrastar_that_was_used_last_is_found_under_any_number() {
        let home = std::env::temp_dir().join(format!("rsing-ultrastar-{}", std::process::id()));
        assert_eq!(newest_ultrastar(&home), None);
        for (name, age) in [
            ("UltraStarDeluxe1.3", 10),
            ("UltraStar Deluxe", 90),
            ("Other", 0),
        ] {
            std::fs::create_dir_all(home.join(name)).unwrap();
            let file = std::fs::File::create(home.join(name).join("Ultrastar.db")).unwrap();
            let then = std::time::SystemTime::now() - std::time::Duration::from_secs(age);
            file.set_modified(then).unwrap();
        }
        std::fs::create_dir_all(home.join("UltraStar without results")).unwrap();
        assert_eq!(
            newest_ultrastar(&home),
            Some(home.join("UltraStarDeluxe1.3"))
        );
        std::fs::remove_dir_all(home).unwrap();
    }

    #[test]
    fn only_places_that_exist_are_offered() {
        let home = std::env::temp_dir().join(format!("rsing-places-{}", std::process::id()));
        for name in ["Musik", "Downloads", "Disks/b", "Disks/A"] {
            std::fs::create_dir_all(home.join(name)).unwrap();
        }
        std::fs::write(home.join("Disks/file"), "").unwrap();
        let expected = [
            (Place::Home, home.clone()),
            (Place::Music, home.join("Musik")),
            (Place::Downloads, home.join("Downloads")),
        ];
        // The system may call a folder something else.
        let folder = |xdg: &str, name: &str| match xdg {
            "XDG_MUSIC_DIR" => home.join("Musik"),
            _ => home.join(name),
        };
        assert_eq!(user_places(&home, folder), expected);
        let disk = |name: &str| (Place::Disk(name.into()), home.join("Disks").join(name));
        assert_eq!(disks_in(&home.join("Disks")), [disk("A"), disk("b")]);
        assert!(disks_in(&home.join("gone")).is_empty());
        std::fs::remove_dir_all(home).unwrap();
    }
}
