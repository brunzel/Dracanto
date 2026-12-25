//! Chart files that the song editor opens and saves, and the copies of its
//! unsaved work.
//!
//! These files belong to the player, and other programs change them too. A save
//! therefore replaces a chart in one step, keeps the first original as
//! `<name>.txt.bak`, and refuses to overwrite what the player has not seen.
//!
//! Everything here reads and writes disks and belongs on a worker thread.

use std::fmt;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

use crate::files::{real_path, replace, sibling, Replacement};

/// Neither this ending nor `.bak` is `.txt`, so the scan does not take these
/// files for charts. The name of the game keeps clear of files that other
/// programs call `.tmp`.
const TEMPORARY: &str = ".dracanto.tmp";
const BACKUP: &str = ".bak";

/// A chart as it was read or saved last.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartFile {
    /// Where the library found the chart.
    pub path: PathBuf,
    /// The same without links. One file may be in the library more than once.
    pub real_path: PathBuf,
    /// The content that a save expects to find on the disk.
    pub bytes: Vec<u8>,
    pub stamp: Stamp,
}

/// Time and size of a file. Both can stay the same when the content changes, so
/// they are only a hint; a save compares the content.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
}

impl Stamp {
    /// A missing file has the default stamp.
    fn of(path: &Path) -> Self {
        std::fs::metadata(path).map_or(Self::default(), |data| Self {
            modified: data.modified().ok(),
            length: data.len(),
        })
    }
}

impl ChartFile {
    /// Whether another program seems to have changed, moved or deleted the file.
    /// It does not read the content.
    pub fn touched(&self) -> bool {
        Stamp::of(&self.real_path) != self.stamp
    }
}

/// What a save did.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    /// False if the file already had this content. Then nothing was touched.
    pub written: bool,
    /// The copy of the original, if this save made it.
    pub backup: Option<PathBuf>,
}

/// Why a chart was not saved. The file is then unchanged, and there is neither a
/// temporary file nor a new backup.
#[derive(Debug)]
pub enum SaveError {
    /// The file has another content than the one that was opened. After a
    /// question, [`overwrite_chart`] saves anyway.
    ChangedOnDisk,
    /// The file is gone, but its folder is there. [`overwrite_chart`] writes it
    /// again.
    Missing,
    /// The folder is gone too: renamed, or on a disk that was removed.
    FolderMissing,
    /// The file is write-protected.
    ReadOnlyFile,
    /// No file can be created in the folder.
    ReadOnlyFolder,
    /// No space left, or no more allowed.
    DiskFull,
    Other(io::Error),
}

impl SaveError {
    /// Whether [`overwrite_chart`] can help, so that a question makes sense.
    pub fn can_overwrite(&self) -> bool {
        matches!(self, SaveError::ChangedOnDisk | SaveError::Missing)
    }
}

impl fmt::Display for SaveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SaveError::ChangedOnDisk => write!(f, "the file was changed by another program"),
            SaveError::Missing => write!(f, "the file was moved or deleted"),
            SaveError::FolderMissing => write!(f, "the folder was moved or deleted"),
            SaveError::ReadOnlyFile => write!(f, "the file is write-protected"),
            SaveError::ReadOnlyFolder => write!(f, "the folder is write-protected"),
            SaveError::DiskFull => write!(f, "the disk is full"),
            SaveError::Other(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for SaveError {}

/// Read a chart for editing.
pub fn open_chart(path: &Path) -> io::Result<ChartFile> {
    // Taken first: a change while the file is read must not look current.
    let stamp = Stamp::of(path);
    Ok(ChartFile {
        bytes: std::fs::read(path)?,
        path: path.to_path_buf(),
        real_path: real_path(path),
        stamp,
    })
}

/// Save a chart, unless the file is no longer the one that was opened or saved
/// last. After an error the chart is as before and can be saved again.
pub fn save_chart(chart: &mut ChartFile, bytes: Vec<u8>) -> Result<Saved, SaveError> {
    save(chart, bytes, false)
}

/// Save a chart although the file was changed or deleted. Only for a player who
/// was asked.
pub fn overwrite_chart(chart: &mut ChartFile, bytes: Vec<u8>) -> Result<Saved, SaveError> {
    save(chart, bytes, true)
}

fn save(chart: &mut ChartFile, bytes: Vec<u8>, on_purpose: bool) -> Result<Saved, SaveError> {
    let mut saved = Saved::default();
    if content_to_replace(chart, on_purpose)?.as_ref() != Some(&bytes) {
        let next = prepare(chart, &bytes)?;
        saved.backup = finish(chart, next, on_purpose)?;
        saved.written = true;
    }
    chart.bytes = bytes;
    chart.stamp = Stamp::of(&chart.real_path);
    Ok(saved)
}

/// What is in the place of the chart now; `None` if there is no file. An error
/// if the player does not know it and was not asked.
fn content_to_replace(chart: &ChartFile, on_purpose: bool) -> Result<Option<Vec<u8>>, SaveError> {
    match std::fs::read(&chart.real_path) {
        Ok(found) if on_purpose || found == chart.bytes => Ok(Some(found)),
        Ok(_) => Err(SaveError::ChangedOnDisk),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(SaveError::Other(e)),
        Err(_) if !in_a_folder(&chart.real_path) => Err(SaveError::FolderMissing),
        Err(_) if on_purpose => Ok(None),
        Err(_) => Err(SaveError::Missing),
    }
}

fn in_a_folder(chart: &Path) -> bool {
    chart.parent().is_some_and(Path::is_dir)
}

/// Write the new content beside the chart. All that is slow or likely to fail
/// happens here, while the chart is still untouched.
fn prepare(chart: &ChartFile, bytes: &[u8]) -> Result<Replacement, SaveError> {
    let target = &chart.real_path;
    // Replacing a file needs no right to write into it, so ask for that first:
    // the player may have locked it on purpose.
    let like = match std::fs::OpenOptions::new().write(true).open(target) {
        Ok(_) => Some(target.as_path()),
        Err(e) if e.kind() == ErrorKind::NotFound => None,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => return Err(SaveError::ReadOnlyFile),
        Err(e) => return Err(folder_error(e, target)),
    };
    Replacement::write(target, sibling(target, TEMPORARY), like, bytes)
        .map_err(|e| folder_error(e, target))
}

/// Put the new content in place, after a last look at the old one and with a
/// copy of it.
fn finish(
    chart: &ChartFile,
    next: Replacement,
    on_purpose: bool,
) -> Result<Option<PathBuf>, SaveError> {
    let old = content_to_replace(chart, on_purpose)?;
    // A deleted file was the one that was opened, as far as anybody knows.
    let backup = back_up(&chart.real_path, old.as_ref().unwrap_or(&chart.bytes))?;
    next.commit().map_err(|e| {
        // The copy belongs to the first save, and this was none.
        if let Some(backup) = &backup {
            let _ = std::fs::remove_file(backup);
        }
        match e.kind() {
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SaveError::DiskFull,
            // The folder took the new file. Now another program holds the old
            // one, which only the message of the system can explain.
            _ => SaveError::Other(e),
        }
    })?;
    Ok(backup)
}

/// Keep the content that the first save replaces. A copy that exists is older
/// and therefore closer to the original.
fn back_up(target: &Path, bytes: &[u8]) -> Result<Option<PathBuf>, SaveError> {
    let backup = sibling(target, BACKUP);
    if backup.symlink_metadata().is_ok() {
        return Ok(None);
    }
    let like = target.exists().then_some(target);
    // A half-written copy would keep its place forever.
    Replacement::write(&backup, sibling(&backup, TEMPORARY), like, bytes)
        .and_then(Replacement::commit)
        .map_err(|e| folder_error(e, target))?;
    Ok(Some(backup))
}

/// Why a file in the folder of the chart could not be created.
fn folder_error(error: io::Error, chart: &Path) -> SaveError {
    match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => SaveError::ReadOnlyFolder,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SaveError::DiskFull,
        ErrorKind::NotFound if !in_a_folder(chart) => SaveError::FolderMissing,
        _ => SaveError::Other(error),
    }
}

/// Unsaved work on a chart, left by a crash or by leaving the editor.
#[derive(Clone, Debug, PartialEq)]
pub struct Recovery {
    /// The edited chart as it would have been saved.
    pub bytes: Vec<u8>,
    /// When it was written, in seconds since 1970.
    pub time: i64,
    /// The chart is no longer the one that was edited. Saving the recovered text
    /// would undo what another program changed since then.
    pub changed_elsewhere: bool,
}

const RECOVERY_VERSION: u64 = 1;

/// Keep unsaved work in `folder`, normally
/// [`recovery_dir`](rsing_platform::config::recovery_dir). It is not beside the
/// chart, because that folder may be read-only. There is one file for each
/// chart, and it replaces the one before.
///
/// The first line describes the copy, the rest is the chart. So a player can
/// get at the text without the game, even if the chart itself is gone.
pub fn write_recovery(chart: &ChartFile, bytes: &[u8], folder: &Path) -> io::Result<()> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |age| age.as_secs());
    let about = serde_json::json!({
        "version": RECOVERY_VERSION,
        "path": chart.real_path.to_string_lossy(),
        "opened": hash(&chart.bytes),
        "time": time,
    });
    let mut content = about.to_string().into_bytes();
    content.push(b'\n');
    content.extend_from_slice(bytes);
    replace(&recovery_file(chart, folder), &content)
}

/// Unsaved work on a chart that was just opened. There is nothing to recover if
/// the chart already says the same. A copy that cannot be read is an error and
/// stays where it is.
pub fn find_recovery(chart: &ChartFile, folder: &Path) -> io::Result<Option<Recovery>> {
    let content = match std::fs::read(recovery_file(chart, folder)) {
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        content => content?,
    };
    let recovery = parse_recovery(&content, &hash(&chart.bytes))
        .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "unreadable recovery copy"))?;
    Ok((recovery.bytes != chart.bytes).then_some(recovery))
}

fn parse_recovery(content: &[u8], now: &str) -> Option<Recovery> {
    let end = content.iter().position(|byte| *byte == b'\n')?;
    let about: serde_json::Value = serde_json::from_slice(&content[..end]).ok()?;
    if about["version"].as_u64()? != RECOVERY_VERSION {
        return None;
    }
    Some(Recovery {
        bytes: content[end + 1..].to_vec(),
        time: about["time"].as_i64()?,
        changed_elsewhere: about["opened"].as_str()? != now,
    })
}

/// Remove the copy after a save or when the player does not want it. It is no
/// error if there is none.
pub fn drop_recovery(chart: &ChartFile, folder: &Path) -> io::Result<()> {
    match std::fs::remove_file(recovery_file(chart, folder)) {
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Named by the real path, so every link to a chart finds its copy.
fn recovery_file(chart: &ChartFile, folder: &Path) -> PathBuf {
    let name = hash(chart.real_path.as_os_str().as_encoded_bytes());
    folder.join(name).with_extension("txt")
}

fn hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chart(folder: &Path) -> ChartFile {
        let path = folder.join("song.txt");
        std::fs::write(&path, "old").unwrap();
        open_chart(&path).unwrap()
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
    fn a_change_while_the_new_content_is_written_is_noticed() {
        let folder = tempfile::tempdir().unwrap();
        let chart = chart(folder.path());
        let next = prepare(&chart, b"new").unwrap();
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.dracanto.tmp"]);
        std::fs::write(&chart.path, "foreign").unwrap();
        let refused = finish(&chart, next, false);
        assert!(matches!(refused, Err(SaveError::ChangedOnDisk)));
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"foreign");
        assert_eq!(names(folder.path()), ["song.txt"]);
    }

    #[test]
    fn a_failure_in_the_last_step_takes_back_its_own_backup_only() {
        let folder = tempfile::tempdir().unwrap();
        let chart = chart(folder.path());
        let fail = || {
            let next = prepare(&chart, b"new").unwrap();
            // Without the new file the last step cannot work.
            std::fs::remove_file(folder.path().join("song.txt.dracanto.tmp")).unwrap();
            finish(&chart, next, false).unwrap_err()
        };
        assert!(matches!(fail(), SaveError::Other(_)));
        assert_eq!(names(folder.path()), ["song.txt"]);
        std::fs::write(folder.path().join("song.txt.bak"), "older").unwrap();
        fail();
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"old");
    }

    #[test]
    fn errors_of_the_system_get_a_reason() {
        let folder = tempfile::tempdir().unwrap();
        let here = folder.path().join("song.txt");
        let gone = folder.path().join("gone").join("song.txt");
        let reason = |kind: ErrorKind, chart| folder_error(kind.into(), chart).to_string();
        for kind in [ErrorKind::StorageFull, ErrorKind::QuotaExceeded] {
            assert_eq!(reason(kind, &here), "the disk is full");
        }
        for kind in [ErrorKind::PermissionDenied, ErrorKind::ReadOnlyFilesystem] {
            assert_eq!(reason(kind, &here), "the folder is write-protected");
        }
        let missing = ErrorKind::NotFound;
        assert_eq!(reason(missing, &gone), "the folder was moved or deleted");
        assert_eq!(reason(missing, &here), missing.to_string());
    }
}
