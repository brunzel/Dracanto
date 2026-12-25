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

use crate::files::{real_path, replace, sibling, sync_folder, Replacement};

/// It is not `.txt`, so the scan does not take the copy for a chart.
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
    /// The disk said that it has them, or they were there before.
    kept: bool,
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
    /// The new content is in place, but the disk did not confirm it, so a power
    /// cut could bring the old one back. Write the saved content as a recovery
    /// copy then. It is not offered while the chart says the same.
    pub unconfirmed: bool,
}

/// Why a chart was not saved. The file is then as before or as another program
/// left it, unless the disk vanished in the last moment. There is no temporary
/// file. The copy of the original may be there already.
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
    /// The name of the file has no room for the ending of the copy.
    NameTooLong,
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
            SaveError::NameTooLong => write!(f, "the file name is too long to keep a copy"),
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
        kept: true,
    })
}

/// Whether a save would work, without touching the chart: everything that is
/// likely to fail is tried. Ask it when a chart is opened, so that nobody edits
/// for an hour what cannot be saved.
pub fn try_saving(chart: &ChartFile) -> Result<(), SaveError> {
    // Dropped at once, which removes the file.
    prepare(chart, &chart.bytes)?;
    match sibling(&chart.real_path, BACKUP).symlink_metadata() {
        Err(e) if e.kind() != ErrorKind::NotFound => Err(folder_error(e, &chart.real_path)),
        _ => Ok(()),
    }
}

/// The copy of the original that [`save_chart`] keeps, if there is one.
pub fn backup_of(chart: &ChartFile) -> Option<PathBuf> {
    Some(sibling(&chart.real_path, BACKUP)).filter(|backup| backup.exists())
}

/// Save a chart, unless the file is no longer the one that was opened or saved
/// last. It is no error if it already has the new content. After an error the
/// chart can be saved again.
pub fn save_chart(chart: &mut ChartFile, bytes: Vec<u8>) -> Result<Saved, SaveError> {
    save(chart, bytes, false)
}

/// Save a chart although the file was changed or deleted. Only for a player who
/// was asked. If it changes once more during the save, that is an error too, and
/// the player has to be asked again.
pub fn overwrite_chart(chart: &mut ChartFile, bytes: Vec<u8>) -> Result<Saved, SaveError> {
    save(chart, bytes, true)
}

fn save(chart: &mut ChartFile, bytes: Vec<u8>, on_purpose: bool) -> Result<Saved, SaveError> {
    let mut saved = Saved::default();
    let old = content_now(chart)?;
    let old = old.as_deref();
    if old != Some(&bytes) {
        if !on_purpose {
            unchanged(old, Some(&chart.bytes))?;
        }
        let next = prepare(chart, &bytes)?;
        let kept = next.confirmed;
        saved.backup = back_up(chart, old)?;
        finish(chart, next, old)?;
        (saved.written, chart.kept) = (true, kept);
    }
    // Also if nothing was written: the save before may not be confirmed yet.
    saved.unconfirmed = !confirmed(chart, &bytes)?;
    chart.bytes = bytes;
    chart.stamp = Stamp::of(&chart.real_path);
    Ok(saved)
}

/// Whether the disk keeps the new content from now on. An error if it is gone
/// already: another window of the game may have had its last look in the same
/// moment, and then it replaced the new content without knowing it.
fn confirmed(chart: &ChartFile, bytes: &[u8]) -> Result<bool, SaveError> {
    let synced = sync_folder(&chart.real_path).unwrap_or(false);
    unchanged(content_now(chart)?.as_deref(), Some(bytes))?;
    Ok(synced && chart.kept)
}

/// What is in the place of the chart; `None` if there is no file.
fn content_now(chart: &ChartFile) -> Result<Option<Vec<u8>>, SaveError> {
    match std::fs::read(&chart.real_path) {
        Ok(found) => Ok(Some(found)),
        Err(e) if e.kind() != ErrorKind::NotFound => Err(SaveError::Other(e)),
        Err(_) if !in_a_folder(&chart.real_path) => Err(SaveError::FolderMissing),
        Err(_) => Ok(None),
    }
}

/// Refuse to replace what the player does not know.
fn unchanged(now: Option<&[u8]>, known: Option<&[u8]>) -> Result<(), SaveError> {
    match now {
        now if now == known => Ok(()),
        Some(_) => Err(SaveError::ChangedOnDisk),
        None => Err(SaveError::Missing),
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
    Replacement::write(target, like, bytes).map_err(|e| folder_error(e, target))
}

/// Keep the content that the first save replaces. A copy that exists is older
/// and therefore closer to the original.
///
/// It stays even if the save fails after this: the reason may be that another
/// window of the game saved the chart at the same time and relies on this copy.
fn back_up(chart: &ChartFile, old: Option<&[u8]>) -> Result<Option<PathBuf>, SaveError> {
    let target = &chart.real_path;
    let backup = sibling(target, BACKUP);
    if backup.symlink_metadata().is_ok() {
        return Ok(None);
    }
    let like = target.exists().then_some(target.as_path());
    // A deleted file was the one that was opened, as far as anybody knows.
    let bytes = old.unwrap_or(&chart.bytes);
    // A half-written copy would keep its place forever.
    Replacement::write(&backup, like, bytes)
        .and_then(Replacement::commit)
        .map_err(|e| folder_error(e, target))?;
    Ok(Some(backup))
}

/// Put the new content in place of `old`. Nothing slow may come between the last
/// look at the chart and the rename, because a change in between would be lost.
fn finish(chart: &ChartFile, next: Replacement, old: Option<&[u8]>) -> Result<(), SaveError> {
    unchanged(content_now(chart)?.as_deref(), old)?;
    next.commit().map_err(|e| match e.kind() {
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SaveError::DiskFull,
        // The folder took the new file. Now another program holds the old one,
        // which only the message of the system can explain.
        _ => SaveError::Other(e),
    })
}

/// Why a file in the folder of the chart could not be created.
fn folder_error(error: io::Error, chart: &Path) -> SaveError {
    match error.kind() {
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => SaveError::ReadOnlyFolder,
        ErrorKind::StorageFull | ErrorKind::QuotaExceeded => SaveError::DiskFull,
        ErrorKind::InvalidFilename => SaveError::NameTooLong,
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
    /// would undo what was changed since then.
    pub changed_elsewhere: bool,
    /// The content of the chart that was edited, as a hash.
    opened: String,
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
    write_copy(chart, bytes, &hash(&chart.bytes), folder)
}

/// Keep unsaved work that goes on from the copy `from`, or `from` itself. It
/// still belongs to the chart that was edited then: if that one has changed
/// since, the next [`find_recovery`] has to say so again.
pub fn continue_recovery(
    chart: &ChartFile,
    from: &Recovery,
    bytes: &[u8],
    folder: &Path,
) -> io::Result<()> {
    write_copy(chart, bytes, &from.opened, folder)
}

fn write_copy(chart: &ChartFile, bytes: &[u8], opened: &str, folder: &Path) -> io::Result<()> {
    let time = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |age| age.as_secs());
    let about = serde_json::json!({
        "version": RECOVERY_VERSION,
        "path": chart.real_path.to_string_lossy(),
        "opened": opened,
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
    let opened = about["opened"].as_str()?;
    Some(Recovery {
        bytes: content[end + 1..].to_vec(),
        time: about["time"].as_i64()?,
        changed_elsewhere: opened != now,
        opened: opened.to_string(),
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
    use crate::files::system::{refuse, Refused};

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

    /// A save up to the moment before its last look at the chart.
    fn begin(chart: &ChartFile, text: &str) -> Replacement {
        let next = prepare(chart, text.as_bytes()).unwrap();
        back_up(chart, Some(b"old")).unwrap();
        next
    }

    #[test]
    fn a_change_during_the_save_is_noticed_in_the_last_moment() {
        // The new content and the copy are complete, only the rename is missing.
        let folder = tempfile::tempdir().unwrap();
        let chart = chart(folder.path());
        let next = begin(&chart, "new");
        assert_eq!(names(folder.path())[1..], ["song.txt", "song.txt.bak"]);
        std::fs::write(&chart.path, "foreign").unwrap();
        let refused = finish(&chart, next, Some(b"old"));
        assert!(matches!(refused, Err(SaveError::ChangedOnDisk)));
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"foreign");
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);

        // The same if it vanishes, or comes back while it is written again.
        std::fs::write(&chart.path, "old").unwrap();
        let next = begin(&chart, "new");
        std::fs::remove_file(&chart.path).unwrap();
        let refused = finish(&chart, next, Some(b"old"));
        assert!(matches!(refused, Err(SaveError::Missing)));
        let next = begin(&chart, "new");
        std::fs::write(&chart.path, "foreign").unwrap();
        let refused = finish(&chart, next, None);
        assert!(matches!(refused, Err(SaveError::ChangedOnDisk)));
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"foreign");
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
    }

    #[test]
    fn two_saves_at_the_same_time_do_not_mix() {
        let folder = tempfile::tempdir().unwrap();
        let chart = chart(folder.path());
        // The refused save is the one that made the copy, and the other needs it.
        let second = begin(&chart, "second");
        let first = begin(&chart, "first");
        finish(&chart, first, Some(b"old")).unwrap();
        let refused = finish(&chart, second, Some(b"old"));
        assert!(matches!(refused, Err(SaveError::ChangedOnDisk)));
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"first");
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
        let backup = folder.path().join("song.txt.bak");
        assert_eq!(std::fs::read(backup).unwrap(), b"old");

        // Both looked before one of them was done: only the last one is saved.
        let [third, fourth] = ["third", "fourth"].map(|text| begin(&chart, text));
        third.commit().unwrap();
        fourth.commit().unwrap();
        let refused = confirmed(&chart, b"third");
        assert!(matches!(refused, Err(SaveError::ChangedOnDisk)));
        assert!(confirmed(&chart, b"fourth").unwrap());
    }

    #[test]
    fn a_failure_in_the_last_step_keeps_the_chart() {
        let folder = tempfile::tempdir().unwrap();
        let mut chart = chart(folder.path());
        let next = begin(&chart, "new");
        // Without the new file the last step cannot work.
        let new = &names(folder.path())[0];
        assert!(new.starts_with(".dracanto-"), "{new}");
        std::fs::remove_file(folder.path().join(new)).unwrap();
        let failed = finish(&chart, next, Some(b"old"));
        assert!(matches!(failed, Err(SaveError::Other(_))));
        assert_eq!(std::fs::read(&chart.path).unwrap(), b"old");
        assert!(save_chart(&mut chart, b"new".to_vec()).unwrap().written);
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
        let backup = folder.path().join("song.txt.bak");
        assert_eq!(std::fs::read(backup).unwrap(), b"old");
    }

    /// A save, and one more that has nothing to write.
    fn save_twice(refused: Refused) -> (tempfile::TempDir, [Result<Saved, SaveError>; 2]) {
        let folder = tempfile::tempdir().unwrap();
        let mut chart = chart(folder.path());
        refuse(refused);
        let tried = try_saving(&chart);
        let saves = [(); 2].map(|()| save_chart(&mut chart, b"new".to_vec()));
        refuse(Refused::default());
        assert_eq!(tried.is_ok(), saves[0].is_ok());
        (folder, saves)
    }

    /// As with a network folder of a computer that knows no request for it.
    #[test]
    fn a_disk_that_confirms_nothing_still_saves() {
        let sync = Some(Ok(false));
        let (folder, saves) = save_twice(Refused {
            sync,
            ..Default::default()
        });
        let [first, second] = saves.map(Result::unwrap);
        assert!(first.written && first.unconfirmed);
        assert!(!second.written && second.unconfirmed, "nothing has changed");
        let read = |name| std::fs::read(folder.path().join(name)).unwrap();
        assert_eq!(read("song.txt"), b"new");
        assert_eq!(read("song.txt.bak"), b"old");
        assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
        // An error of the disk is something else: the content may be lost.
        let sync = Some(Err(ErrorKind::Other));
        let (folder, saves) = save_twice(Refused {
            sync,
            ..Default::default()
        });
        assert!(saves
            .iter()
            .all(|saved| matches!(saved, Err(SaveError::Other(_)))));
        assert_eq!(names(folder.path()), ["song.txt"]);
        assert_eq!(
            std::fs::read(folder.path().join("song.txt")).unwrap(),
            b"old"
        );
    }

    /// As with a Windows disk or a network folder that Linux has mounted for
    /// another user: everybody may write there, and nobody may change a mode.
    #[test]
    fn a_disk_that_takes_no_permissions_is_not_write_protected() {
        for permissions in [false, true] {
            let (folder, saves) = save_twice(Refused {
                copy: true,
                permissions,
                sync: None,
            });
            let [first, second] = saves.map(Result::unwrap);
            assert!(first.written && !first.unconfirmed && !second.unconfirmed);
            assert_eq!(names(folder.path()), ["song.txt", "song.txt.bak"]);
            assert_eq!(
                std::fs::read(folder.path().join("song.txt")).unwrap(),
                b"new"
            );
        }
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
