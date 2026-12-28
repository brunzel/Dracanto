//! Choose a folder or a file with the keys of the game. Reading a folder can
//! take long on a sleeping disk, so the application does it on a worker with
//! [`rsing_library::folders::read_folder`] and hands in the [`Listing`].

use std::path::{Path, PathBuf};

use rsing_library::folders::Listing;

use crate::i18n::tr;
use crate::list_panel::{Cursor, Line, Press, View};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Wanted {
    SongFolder,
    /// An `.upl` file.
    Playlist,
    ExportFolder,
    /// The file `Ultrastar.db`.
    UltraStar,
    /// Where to write such a file.
    UltraStarFolder,
}

impl Wanted {
    fn title(self) -> &'static str {
        tr(match self {
            Self::SongFolder => "Add a song folder",
            Self::Playlist => "Import a playlist",
            Self::ExportFolder => "Export the playlist",
            Self::UltraStar => "Import results",
            Self::UltraStarFolder => "Export results",
        })
    }

    /// Whether a new file is written there.
    fn saves(self) -> bool {
        matches!(self, Self::ExportFolder | Self::UltraStarFolder)
    }

    fn folder(self) -> bool {
        self.extension().is_none()
    }

    /// The extension of the files that can be chosen.
    pub fn extension(self) -> Option<&'static str> {
        match self {
            Self::Playlist => Some(rsing_library::playlists::EXTENSION),
            Self::UltraStar => Some(rsing_library::stats::ultrastar::EXTENSION),
            Self::SongFolder | Self::ExportFolder | Self::UltraStarFolder => None,
        }
    }
}

fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Up,
    /// Take the folder that is open.
    This,
    Place(usize),
    Folder(usize),
    File(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct FileBrowser {
    pub wanted: Wanted,
    /// Where to begin: names and folders.
    pub places: Vec<(String, PathBuf)>,
    /// `None` while the places are shown.
    at: Option<PathBuf>,
    /// `None` while the folder is being read.
    listing: Option<Listing>,
    cursor: Cursor,
    /// The folder that was left upwards; it is selected again.
    from: Option<PathBuf>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    /// Read this folder and hand it in with [`FileBrowser::show`].
    Read(PathBuf),
    Chosen(PathBuf),
}

impl FileBrowser {
    /// The places are looked for on a worker, too, and come later.
    pub fn new(wanted: Wanted) -> Self {
        Self {
            wanted,
            places: Vec::new(),
            at: None,
            listing: None,
            cursor: Cursor::default(),
            from: None,
        }
    }

    /// A folder was read. An answer that nobody waits for any more is dropped.
    pub fn show(&mut self, listing: Listing) {
        if self.at.as_ref() != Some(&listing.place) {
            return;
        }
        let from = self.from.take();
        let known = listing
            .folders
            .iter()
            .position(|f| Some(f) == from.as_ref());
        self.listing = Some(listing);
        let rows = self.rows();
        let row = known.and_then(|at| rows.iter().position(|row| *row == Row::Folder(at)));
        // Not the way back, if there is something else.
        self.cursor = Cursor::default();
        self.cursor.go(row.unwrap_or(1), rows.len());
    }

    fn rows(&self) -> Vec<Row> {
        if self.at.is_none() {
            return (0..self.places.len()).map(Row::Place).collect();
        }
        let mut rows = vec![Row::Up];
        if let Some(listing) = &self.listing {
            if self.wanted.folder() && !listing.failed {
                rows.push(Row::This);
            }
            rows.extend((0..listing.folders.len()).map(Row::Folder));
            rows.extend((0..listing.files.len()).map(Row::File));
        }
        rows
    }

    pub fn press(&mut self, press: Press) -> Outcome {
        let rows = self.rows();
        if self.cursor.press(press, rows.len()) {
            return Outcome::Stay;
        }
        let row = rows.get(self.cursor.at).copied();
        let found = |list: fn(&Listing) -> &Vec<PathBuf>, i: usize| {
            let listing = self.listing.as_ref().expect("its rows are shown");
            list(listing)[i].clone()
        };
        match (press, row) {
            (Press::Back, _) => Outcome::Close,
            (Press::Out | Press::Erase, _) | (Press::Enter, Some(Row::Up)) => self.up(),
            (Press::Enter, Some(Row::This)) => {
                Outcome::Chosen(self.at.clone().expect("a folder is open"))
            }
            (Press::Enter, Some(Row::File(i))) => Outcome::Chosen(found(|l| &l.files, i)),
            (Press::Enter | Press::Into, Some(Row::Place(i))) => {
                self.open(self.places[i].1.clone())
            }
            (Press::Enter | Press::Into, Some(Row::Folder(i))) => {
                let folder = found(|l| &l.folders, i);
                self.open(folder)
            }
            _ => Outcome::Stay,
        }
    }

    fn open(&mut self, folder: PathBuf) -> Outcome {
        self.at = Some(folder.clone());
        self.listing = None;
        self.cursor = Cursor::default();
        Outcome::Read(folder)
    }

    /// Out of a folder; above the topmost one are the places.
    fn up(&mut self) -> Outcome {
        let Some(at) = self.at.take() else {
            return Outcome::Stay;
        };
        match at.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => {
                let parent = parent.to_path_buf();
                self.from = Some(at);
                self.open(parent)
            }
            _ => {
                self.listing = None;
                self.cursor = Cursor::default();
                Outcome::Stay
            }
        }
    }

    /// Go to a row, as a click does. Returns whether it was selected already.
    pub fn go(&mut self, row: usize) -> bool {
        let same = self.cursor.at == row;
        self.cursor.go(row, self.rows().len());
        same
    }

    /// `shown` writes a path for people.
    pub fn view(&self, shown: impl Fn(&Path) -> String) -> View {
        let rows = self.rows();
        let listing = self.listing.as_ref();
        let line = |i: usize| match rows[i] {
            Row::Up => Line::new("arrow_left", tr("One folder up")),
            Row::This => Line::new("check", tr("Use this folder")),
            Row::Place(i) => {
                let (name, path) = &self.places[i];
                Line::new("disc", name).detail(shown(path))
            }
            Row::Folder(i) => Line {
                text: listing.map_or(String::new(), |l| name(&l.folders[i])),
                icon: Some("arrow_right"),
                ..Default::default()
            },
            Row::File(i) => Line {
                text: listing.map_or(String::new(), |l| name(&l.files[i])),
                icon: Some("music_note"),
                ..Default::default()
            },
        };
        let place = self.at.as_deref().map(&shown);
        let (note, alert) = match (&self.at, listing) {
            // A file is found, and a new one is put somewhere.
            (None, _) if self.wanted.saves() => (tr("Where should the file go?").into(), false),
            (None, _) => (tr("Where shall we look?").into(), false),
            (Some(_), None) => (tr("Reading the folder…").into(), false),
            (Some(_), Some(listing)) if listing.failed => {
                (tr("This folder cannot be read.").into(), true)
            }
            _ => (place.unwrap_or_default(), false),
        };
        View {
            title: self.wanted.title().into(),
            note,
            alert,
            ..Default::default()
        }
        .rows(&self.cursor, rows.len(), line)
        .button("Enter", tr("Select"), Press::Enter)
        .button("←", tr("One folder up"), Press::Out)
        .button("Esc", tr("Cancel"), Press::Back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `/home` with the folders `A` and `b`, and `/home/b` without anything.
    fn tree(place: &Path, extension: Option<&str>) -> Listing {
        let inside = |names: &[&str]| names.iter().map(|name| place.join(name)).collect();
        let home = place == Path::new("/home");
        Listing {
            place: place.into(),
            folders: inside(if home { &["A", "b"] } else { &[] }),
            files: inside(match extension {
                Some(_) if home => &["list.upl", "OLD.UPL"],
                _ => &[],
            }),
            failed: place.ends_with("gone"),
        }
    }

    fn browser(wanted: Wanted, place: &str) -> FileBrowser {
        let mut browser = FileBrowser::new(wanted);
        browser.places = vec![("Start".into(), place.into())];
        browser
    }

    /// Follow the browser into the folder that it wants to read.
    fn follow(browser: &mut FileBrowser, outcome: Outcome) -> PathBuf {
        let Outcome::Read(folder) = outcome else {
            panic!("{outcome:?}");
        };
        browser.show(tree(&folder, browser.wanted.extension()));
        folder
    }

    fn texts(browser: &FileBrowser) -> Vec<String> {
        let view = browser.view(|path| path.display().to_string());
        view.lines.into_iter().map(|line| line.text).collect()
    }

    #[test]
    fn a_folder_shows_folders_and_the_wanted_files() {
        let mut browser = browser(Wanted::Playlist, "/home");
        assert_eq!(texts(&browser), ["Start"]);
        let opened = browser.press(Press::Enter);
        assert_eq!(follow(&mut browser, opened), Path::new("/home"));
        assert_eq!(texts(&browser)[1..], ["A", "b", "list.upl", "OLD.UPL"]);
        browser.press(Press::Last);
        let chosen = Outcome::Chosen("/home/OLD.UPL".into());
        assert_eq!(browser.press(Press::Enter), chosen);
        assert_eq!(browser.press(Press::Back), Outcome::Close);
    }

    #[test]
    fn a_folder_is_chosen_from_inside_and_left_upwards() {
        let mut browser = browser(Wanted::SongFolder, "/home/b");
        let opened = browser.press(Press::Into);
        let b = follow(&mut browser, opened);
        assert_eq!(browser.press(Press::Enter), Outcome::Chosen(b));
        let opened = browser.press(Press::Out);
        assert_eq!(follow(&mut browser, opened), Path::new("/home"));
        // The folder that was left is selected, and no files are offered.
        assert_eq!(texts(&browser)[2..], ["A", "b"]);
        assert_eq!(browser.cursor.at, 3);
        assert!(!browser.go(2) && browser.go(2));
        let opened = browser.press(Press::Enter);
        browser.show(tree(Path::new("/home"), None));
        assert!(browser.listing.is_none(), "an old answer is dropped");
        assert_eq!(follow(&mut browser, opened), Path::new("/home/A"));
    }

    #[test]
    fn nobody_searches_for_a_place_to_save() {
        for (wanted, question) in [
            (Wanted::SongFolder, "Where shall we look?"),
            (Wanted::Playlist, "Where shall we look?"),
            (Wanted::UltraStar, "Where shall we look?"),
            (Wanted::ExportFolder, "Where should the file go?"),
            (Wanted::UltraStarFolder, "Where should the file go?"),
        ] {
            let view = browser(wanted, "/home").view(|_| String::new());
            assert_eq!(view.note, tr(question), "{wanted:?}");
        }
    }

    #[test]
    fn a_folder_that_is_gone_cannot_be_chosen() {
        let mut gone = browser(Wanted::ExportFolder, "/gone");
        let opened = gone.press(Press::Enter);
        follow(&mut gone, opened);
        assert_eq!(gone.rows(), [Row::Up]);
        assert!(gone.view(|_| String::new()).alert);
        // Above the topmost folder are the places.
        let mut top = browser(Wanted::ExportFolder, "/");
        top.press(Press::Enter);
        assert_eq!(top.press(Press::Out), Outcome::Stay);
        assert_eq!(top.rows(), [Row::Place(0)]);
    }
}
