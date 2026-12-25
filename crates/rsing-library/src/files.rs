//! Files that are replaced in one step: a crash or a full disk leaves either the
//! old or the new content, never a part of it.

use std::io::{self, Write as _};
use std::path::{Path, PathBuf};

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
}

impl Replacement {
    /// `temporary` must be in the folder of `target`, because a file moves in one
    /// step only within a disk. The new file gets the permissions of `like`, and
    /// its other attributes where the system copies them.
    pub fn write(
        target: &Path,
        temporary: PathBuf,
        like: Option<&Path>,
        bytes: &[u8],
    ) -> io::Result<Self> {
        // Only a crash leaves one. It may be write-protected, so remove it
        // instead of writing into it.
        let _ = std::fs::remove_file(&temporary);
        let next = Self {
            target: target.to_path_buf(),
            temporary,
        };
        let mut file = match like {
            Some(like) => {
                std::fs::copy(like, &next.temporary)?;
                let mut old = std::fs::OpenOptions::new();
                old.write(true).truncate(true).open(&next.temporary)?
            }
            None => std::fs::File::create(&next.temporary)?,
        };
        file.write_all(bytes)?;
        file.sync_all()?;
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

/// Write a file of the game's own data folder, which is created if necessary.
/// A linked file is replaced where it really is, and the link stays.
pub(crate) fn replace(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let path = real_path(path);
    Replacement::write(&path, sibling(&path, ".tmp"), None, bytes)?.commit()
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
