//! Looks into one folder of the disk, for choosing folders and files.

use std::path::{Path, PathBuf};

use crate::search::fold;

/// What is inside of a folder, sorted by name.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Listing {
    pub place: PathBuf,
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    /// The folder does not exist or may not be read.
    pub failed: bool,
}

/// Read a folder: its visible folders, and its files with this extension. This
/// blocks, so it belongs on a worker.
pub fn read_folder(place: &Path, extension: Option<&str>) -> Listing {
    let mut listing = Listing {
        place: place.into(),
        ..Default::default()
    };
    let Ok(entries) = std::fs::read_dir(place) else {
        listing.failed = true;
        return listing;
    };
    let suits = |path: &Path| {
        let own = path.extension().and_then(|own| own.to_str());
        let both = own.zip(extension);
        both.is_some_and(|(own, wanted)| own.eq_ignore_ascii_case(wanted))
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            listing.folders.push(path);
        } else if suits(&path) {
            listing.files.push(path);
        }
    }
    let name = |path: &PathBuf| fold(&path.file_name().unwrap_or_default().to_string_lossy());
    listing.folders.sort_by_cached_key(name);
    listing.files.sort_by_cached_key(name);
    listing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_lists_folders_and_the_wanted_files() {
        let folder = tempfile::tempdir().unwrap();
        for name in ["b/inner", "A", ".hidden"] {
            std::fs::create_dir_all(folder.path().join(name)).unwrap();
        }
        for name in ["list.upl", "GREAT.UPL", "song.txt", ".list.upl"] {
            std::fs::write(folder.path().join(name), "").unwrap();
        }
        let listing = read_folder(folder.path(), Some("upl"));
        assert_eq!(listing.folders, ["A", "b"].map(|n| folder.path().join(n)));
        let files = ["GREAT.UPL", "list.upl"].map(|n| folder.path().join(n));
        assert_eq!((listing.files, listing.failed), (files.into(), false));
        assert!(read_folder(folder.path(), None).files.is_empty());
        assert!(read_folder(&folder.path().join("gone"), None).failed);
    }
}
