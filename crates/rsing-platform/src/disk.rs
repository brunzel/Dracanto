//! Writing what is in memory to the disk, before a file takes the place of an
//! older one.

use std::fs::File;
use std::io::{self, ErrorKind};

/// Whether a copy of a whole file brings attributes along that the standard library
/// cannot set, such as labels of the Finder and access rights on Windows.
pub const COPY_KEEPS_ATTRIBUTES: bool = cfg!(any(target_os = "macos", windows));

/// Whether [`sync`] takes a folder. The standard library cannot open one on Windows.
pub const SYNCS_FOLDERS: bool = cfg!(unix);

/// Wait until the disk has the content of a file or a folder. Returns whether it
/// says so: some file systems, mostly of other computers, know no such request.
/// That is no failure, because the content itself was accepted.
pub fn sync(file: &File) -> io::Result<bool> {
    ask(|| file.sync_all(), || plain_sync(file))
}

/// On macOS the standard library asks the drive to empty its own cache as well,
/// which only file systems on local drives have to understand. Network folders
/// often refuse it, but keep what a plain request sends them.
fn ask(
    full: impl FnOnce() -> io::Result<()>,
    plain: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    match full() {
        Err(error) if is_unknown(&error) => {}
        result => return result.map(|()| true),
    }
    match plain() {
        Err(error) if is_unknown(&error) => Ok(false),
        result => result.map(|()| true),
    }
}

/// Whether the file system does not know the request. Any other error may mean
/// that the content is lost.
fn is_unknown(error: &io::Error) -> bool {
    // ENOTTY, and on macOS ENOTSUP: the standard library has no kind for them.
    let numbers: &[i32] = match std::env::consts::OS {
        "macos" => &[25, 45],
        "linux" => &[25],
        _ => &[],
    };
    let kinds = [ErrorKind::Unsupported, ErrorKind::InvalidInput];
    kinds.contains(&error.kind()) || error.raw_os_error().is_some_and(|n| numbers.contains(&n))
}

#[cfg(target_os = "macos")]
fn plain_sync(file: &File) -> io::Result<()> {
    use std::os::fd::AsRawFd;
    extern "C" {
        fn fsync(file: i32) -> i32;
    }
    // SAFETY: the file is open as long as it is borrowed.
    match unsafe { fsync(file.as_raw_fd()) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

/// The standard library has nothing simpler here.
#[cfg(not(target_os = "macos"))]
fn plain_sync(file: &File) -> io::Result<()> {
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn a_file_system_without_the_full_request_gets_the_plain_one() {
        // ENOTTY, EINVAL, and on macOS ENOTSUP and EOPNOTSUPP. Linux has one
        // number for both.
        let others: &[i32] = if cfg!(target_os = "macos") {
            &[45, 102]
        } else {
            &[95]
        };
        let error = |number| move || Err(io::Error::from_raw_os_error(number));
        for unknown in [25, 22].iter().chain(others) {
            assert!(ask(error(*unknown), || Ok(())).unwrap(), "{unknown}");
            assert!(!ask(error(*unknown), error(*unknown)).unwrap(), "{unknown}");
            // The plain request may tell what the full one did not get to.
            let failed = ask(error(*unknown), error(5)).unwrap_err();
            assert_eq!(failed.raw_os_error(), Some(5));
        }
        // EIO and ENOSPC: a second request could be answered as if nothing had
        // happened.
        for lost in [5, 28] {
            let failed = ask(error(lost), || panic!("asked again")).unwrap_err();
            assert_eq!(failed.raw_os_error(), Some(lost));
        }
        assert!(ask(|| Ok(()), || panic!("asked again")).unwrap());
    }

    #[test]
    fn this_disk_confirms_a_file() {
        let path = std::env::temp_dir().join(format!("rsing-disk-{}", std::process::id()));
        let file = File::create(&path).unwrap();
        let answers = (sync(&file), plain_sync(&file));
        drop(file);
        std::fs::remove_file(&path).unwrap();
        assert!(matches!(answers, (Ok(true), Ok(()))), "{answers:?}");
    }
}
