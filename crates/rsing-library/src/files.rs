//! Files that are replaced in one step: a crash or a full disk leaves either the
//! old or the new content, never a part of it.

use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, UNIX_EPOCH};

use rsing_platform::disk;
use serde_json::{Map, Value};

/// `settings.json` -> `settings.json<suffix>` in the same folder.
pub(crate) fn sibling(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// The path without links. Where the system cannot tell, the path is at least
/// complete, so that it names the same file from every folder.
pub fn real_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path)
        .or_else(|_| std::path::absolute(path))
        .unwrap_or_else(|_| path.to_path_buf())
}

/// The new content of a file, complete on the disk but not in its place yet.
/// Dropping it removes it, so no error leaves a temporary file behind.
pub(crate) struct Replacement {
    target: PathBuf,
    temporary: PathBuf,
    /// The disk has said that it has the content.
    pub confirmed: bool,
}

impl Replacement {
    /// The new file gets the permissions of `like`, and its other attributes
    /// where the system copies them.
    pub fn write(target: &Path, like: Option<&Path>, bytes: &[u8]) -> io::Result<Self> {
        remove_leftovers(target);
        let mut next = Self {
            target: target.to_path_buf(),
            // In the same folder, because a file moves in one step only within a
            // disk.
            temporary: target.with_file_name(temporary_name()),
            confirmed: false,
        };
        let mut file = match like {
            Some(like) => create_like(like, &next.temporary)?,
            None => File::create(&next.temporary)?,
        };
        file.write_all(bytes)?;
        next.confirmed = system::sync(&file)?;
        Ok(next)
    }

    /// Take the place of the target. This replaces an existing file on every
    /// supported system.
    pub fn commit(self) -> io::Result<()> {
        std::fs::rename(&self.temporary, &self.target)
    }
}

impl Drop for Replacement {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.temporary);
    }
}

/// An empty file with the permissions of `like`, as far as the disk takes them:
/// on Linux nobody but its owner can change them on a mounted Windows disk or
/// network folder. The other attributes that macOS and Windows know come along
/// only with a copy of the whole file, and some disks refuse a part of that.
fn create_like(like: &Path, path: &Path) -> io::Result<File> {
    if disk::COPY_KEEPS_ATTRIBUTES {
        let mut old = File::options();
        old.write(true).truncate(true);
        let copied = system::copy(like, path).and_then(|_| old.open(path));
        if copied.is_ok() {
            return copied;
        }
        let _ = std::fs::remove_file(path);
    }
    let file = File::create(path)?;
    let permissions = std::fs::metadata(like).map(|data| data.permissions());
    let _ = permissions.and_then(|own| system::set_permissions(path, own));
    Ok(file)
}

/// What some disks refuse. The tests let them refuse it here.
#[cfg(not(test))]
mod system {
    pub use rsing_platform::disk::sync;
    pub use std::fs::{copy, set_permissions};
}
#[cfg(test)]
pub(crate) use tests::system;

const TEMPORARY_START: &str = ".dracanto-";
const TEMPORARY_END: &str = ".tmp";

/// A name of its own for every write: two windows of the game may save the same
/// file at the same time, even on two computers with one network folder. A shared
/// name would put the half-written content of one in place for the other. It is
/// short, because the name of the target may be as long as the system allows.
fn temporary_name() -> String {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    let time = UNIX_EPOCH.elapsed().unwrap_or_default().as_nanos();
    let (process, count) = (std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed));
    format!("{TEMPORARY_START}{time}-{process}-{count}{TEMPORARY_END}")
}

/// Remove what a crash left beside `target`. Younger files may belong to a save
/// that is still running.
fn remove_leftovers(target: &Path) {
    const AGE: Duration = Duration::from_secs(24 * 60 * 60);
    let now = UNIX_EPOCH.elapsed().unwrap_or_default();
    let Some(Ok(files)) = target.parent().map(std::fs::read_dir) else {
        return;
    };
    for file in files.flatten() {
        let made = file.file_name().to_str().and_then(time_in_name);
        if made.is_some_and(|made| made + AGE.as_nanos() < now.as_nanos()) {
            let _ = std::fs::remove_file(file.path());
        }
    }
}

/// When a temporary file was made. The system does not know it: a copy can have
/// the time of the file it was made from.
fn time_in_name(name: &str) -> Option<u128> {
    let name = name.strip_prefix(TEMPORARY_START)?;
    let (time, _) = name.strip_suffix(TEMPORARY_END)?.split_once('-')?;
    time.parse::<u64>().ok().map(u128::from)
}

/// Wait until the disk knows which files the folder of `path` has now, and
/// return whether it says so. Without it, a power cut some seconds after a rename
/// can bring the old file back. The standard library cannot do this on Windows,
/// so that gap stays there.
pub(crate) fn sync_folder(path: &Path) -> io::Result<bool> {
    match path.parent() {
        Some(folder) if disk::SYNCS_FOLDERS => system::sync(&File::open(folder)?),
        _ => Ok(true),
    }
}

/// Write a file of the game's own data folder, which is created if necessary.
/// A linked file is replaced where it really is, and the link stays.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let path = real_path(path);
    Replacement::write(&path, None, bytes)?.commit()
}

/// Read a JSON object with `read`; `None` if there is no file, as at the first
/// start. An unusable file is moved to `<name>.bak`, so that the next save
/// cannot destroy it, and the error says so.
pub(crate) fn read_json<T>(
    path: &Path,
    read: impl FnOnce(&Map<String, Value>) -> Result<T, String>,
) -> Result<Option<T>, String> {
    let content = match std::fs::read(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => Err(e.to_string()),
        Ok(bytes) => match serde_json::from_slice(&bytes) {
            Ok(Value::Object(data)) => read(&data),
            Ok(_) => Err("not a JSON object".to_string()),
            Err(e) => Err(e.to_string()),
        },
    };
    content.map(Some).map_err(|problem| {
        let backup = sibling(path, ".bak");
        let outcome = match std::fs::rename(path, &backup) {
            Ok(()) => format!("kept as {}", backup.display()),
            Err(e) => format!("backup failed: {e}"),
        };
        format!("{} is unusable ({problem}), {outcome}", path.display())
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// The real disk, or one that refuses what this test wants it to.
    pub(crate) mod system {
        use std::cell::Cell;
        use std::fs::{File, Permissions};
        use std::io;
        use std::path::Path;

        #[derive(Clone, Copy, Default)]
        pub struct Refused {
            pub copy: bool,
            pub permissions: bool,
            /// Whether it leaves the request open, or its error.
            pub sync: Option<Result<bool, i32>>,
        }

        thread_local!(static REFUSED: Cell<Refused> = const { Cell::new(Refused {
            copy: false,
            permissions: false,
            sync: None,
        }) });

        /// Until the end of the test, or until the disk is another one.
        pub fn refuse(what: Refused) {
            REFUSED.set(what);
        }

        fn allowed(refused: bool) -> io::Result<()> {
            // EPERM, as Linux answers.
            let refusal = || Err(io::Error::from_raw_os_error(1));
            if refused {
                refusal()
            } else {
                Ok(())
            }
        }

        pub fn copy(from: &Path, to: &Path) -> io::Result<u64> {
            // The file is there already when its attributes are refused.
            let copied = std::fs::copy(from, to)?;
            allowed(REFUSED.get().copy).map(|()| copied)
        }

        pub fn set_permissions(path: &Path, new: Permissions) -> io::Result<()> {
            allowed(REFUSED.get().permissions)?;
            std::fs::set_permissions(path, new)
        }

        pub fn sync(file: &File) -> io::Result<bool> {
            match REFUSED.get().sync {
                Some(answer) => answer.map_err(io::Error::from_raw_os_error),
                None => rsing_platform::disk::sync(file),
            }
        }
    }

    fn names(folder: &Path) -> Vec<String> {
        let entries = std::fs::read_dir(folder).unwrap().flatten();
        let mut names: Vec<_> = entries
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn only_a_complete_file_takes_the_place_of_the_target() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let target = folder.join("a.json");
        replace(&target, b"old").unwrap();
        // Two at the same time: each has a file of its own.
        let first = Replacement::write(&target, None, b"first").unwrap();
        let second = Replacement::write(&target, None, b"second").unwrap();
        assert_eq!(names(folder).len(), 3);
        first.commit().unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"first");
        second.commit().unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"second");
        // One that fails, and one that is given up.
        let failed = Replacement::write(&target, None, b"third").unwrap();
        std::fs::remove_file(&failed.temporary).unwrap();
        assert!(failed.commit().is_err());
        drop(Replacement::write(&target, None, b"third").unwrap());
        assert_eq!(std::fs::read(&target).unwrap(), b"second");
        assert_eq!(names(folder), ["a.json"]);
    }

    /// Without a copy of the whole file at least the permissions come along.
    #[cfg(unix)]
    #[test]
    fn a_disk_that_refuses_attributes_still_takes_the_permissions() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let target = folder.path().join("a.txt");
        std::fs::write(&target, "a longer text").unwrap();
        system::refuse(system::Refused {
            copy: true,
            ..Default::default()
        });
        for bits in [0o600, 0o666] {
            std::fs::set_permissions(&target, PermissionsExt::from_mode(bits)).unwrap();
            let next = Replacement::write(&target, Some(&target), b"new").unwrap();
            next.commit().unwrap();
            let mode = std::fs::metadata(&target).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, bits);
            assert_eq!(std::fs::read(&target).unwrap(), b"new");
        }
        assert_eq!(names(folder.path()), ["a.txt"]);
    }

    #[test]
    fn only_old_temporary_files_of_the_game_are_removed() {
        let folder = tempfile::tempdir().unwrap();
        let folder = folder.path();
        let hours_ago = |hours: u64| {
            let time = UNIX_EPOCH.elapsed().unwrap() - Duration::from_secs(hours * 60 * 60);
            format!(".dracanto-{}-7-0.tmp", time.as_nanos())
        };
        let (old, young) = (hours_ago(25), hours_ago(23));
        let mut kept = vec![young, temporary_name()];
        for other in [
            ".dracanto-1-7-0",
            ".dracanto-1.tmp",
            ".dracanto-notes-1.tmp",
            "1-7-0.tmp",
            "a.txt",
        ] {
            kept.push(other.to_string());
        }
        for name in kept.iter().chain([&old]) {
            std::fs::write(folder.join(name), "").unwrap();
        }
        replace(&folder.join("a.txt"), b"new").unwrap();
        kept.sort();
        assert_eq!(names(folder), kept);
    }

    #[test]
    fn the_folder_of_a_file_can_be_synchronized() {
        let folder = tempfile::tempdir().unwrap();
        assert!(sync_folder(&folder.path().join("a.txt")).unwrap());
        let gone = folder.path().join("gone").join("a.txt");
        assert_eq!(sync_folder(&gone).is_err(), disk::SYNCS_FOLDERS);
    }
}
