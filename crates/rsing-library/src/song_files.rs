//! Which chart every file held when the library was read the last time.
//!
//! Results, favorites and playlists belong to the content of a chart. When another
//! program changes a file, this list tells which content it had before, so they can
//! follow it, as they do after a change in the song editor.

use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

use serde_json::{json, Map, Value};

use crate::search::fold;
use crate::stats::SongMove;
use crate::{Library, SkipReason, SongFacts, SongIndexEntry};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Known {
    key: String,
    duet: bool,
    title: String,
    artist: String,
}

impl Known {
    fn new(song: &SongIndexEntry) -> Self {
        Self {
            key: song.facts.key.clone(),
            duet: song.facts.duet,
            title: song.title.clone(),
            artist: song.artist.clone(),
        }
    }

    /// A corrected chart keeps one of its names at least. With both of them new, it is
    /// another song in a file with the same name.
    fn may_be(&self, song: &SongIndexEntry) -> bool {
        fold(&self.title) == fold(&song.title) || fold(&self.artist) == fold(&song.artist)
    }
}

/// The charts by their files.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongFiles(BTreeMap<String, Known>);

impl SongFiles {
    /// A list that cannot be read is an empty one: it only knows what the next scan
    /// finds out anyway.
    pub fn load(path: &Path) -> Self {
        let read = |data: &Map<String, Value>| Ok(Self::from_json(data));
        crate::files::read_json(path, read)
            .ok()
            .flatten()
            .unwrap_or_default()
    }

    fn from_json(data: &Map<String, Value>) -> Self {
        let files = data.get("files").and_then(Value::as_object);
        let files = files.into_iter().flatten().filter_map(|(name, song)| {
            let text = |field: &str| song[field].as_str().map(str::to_string);
            let known = Known {
                key: text("key").filter(|key| !key.is_empty())?,
                duet: song["duet"].as_bool()?,
                title: text("title")?,
                artist: text("artist")?,
            };
            Some((name.clone(), known))
        });
        Self(files.collect())
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let files: Map<String, Value> = self
            .0
            .iter()
            .map(|(name, song)| {
                let song = json!({
                    "key": song.key, "duet": song.duet, "title": song.title, "artist": song.artist,
                });
                (name.clone(), song)
            })
            .collect();
        let text = json!({ "version": 1, "files": files }).to_string();
        crate::files::replace(path, text.as_bytes())
    }

    /// Take over what a scan has found. The answer names the charts that changed since
    /// the last one: the song, and what has to move.
    ///
    /// Results stay where they are if another file still has the old content. They stay,
    /// too, if such a file is on a disk that is missing now.
    pub fn update(&mut self, library: &Library) -> Vec<(usize, SongMove)> {
        let missing: Vec<&Path> = library
            .skipped
            .iter()
            .filter(|song| song.reason == SkipReason::FolderMissing)
            .map(|song| song.path.as_path())
            .collect();
        let missing: Vec<String> = missing.into_iter().map(name_of).collect();
        let away = |name: &str| missing.iter().any(|root| Path::new(name).starts_with(root));
        let mut there: HashSet<String> = library
            .songs
            .iter()
            .map(|song| song.facts.key.clone())
            .collect();
        let others = self.0.iter().filter(|(name, _)| away(name));
        there.extend(others.map(|(_, song)| song.key.clone()));

        let mut moves = Vec::new();
        for (index, song) in library.songs.iter().enumerate() {
            let name = name_of(&song.txt_path);
            if song.facts.key.is_empty() {
                // A chart without an identity for a while. It may get one again.
                continue;
            }
            let Some(old) = self.0.insert(name, Known::new(song)) else {
                continue;
            };
            // Only the first of several changed copies can take the results along.
            if old.may_be(song) && !there.contains(&old.key) {
                let facts = SongFacts {
                    key: old.key.clone(),
                    duet: old.duet,
                    ..Default::default()
                };
                if let Some(change) = SongMove::between(&facts, song) {
                    there.insert(old.key);
                    moves.push((index, change));
                }
            }
        }
        let read: HashSet<String> = library
            .songs
            .iter()
            .map(|song| name_of(&song.txt_path))
            .collect();
        // A chart that is broken or left out now can come back later.
        self.0
            .retain(|name, _| read.contains(name) || away(name) || path_of(name).exists());
        moves
    }

    /// The song editor has written this file and moved the results itself.
    pub fn written(&mut self, song: &SongIndexEntry) {
        if !song.facts.key.is_empty() {
            self.0.insert(name_of(&song.txt_path), Known::new(song));
        }
    }
}

/// The complete path, or the way from the portable game, whose disk can have another
/// letter tomorrow.
fn name_of(path: &Path) -> String {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let home = rsing_platform::portable::home();
    home.and_then(|home| rsing_platform::portable::way_to(&full, home))
        .unwrap_or_else(|| full.to_string_lossy().into_owned())
}

fn path_of(name: &str) -> PathBuf {
    match rsing_platform::portable::home() {
        // A complete path takes the place of the folder.
        Some(home) => home.join(name),
        None => PathBuf::from(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SkippedSong;

    /// A library of real files, because the list asks the disk about lost ones.
    struct Folder(tempfile::TempDir);

    impl Folder {
        fn new() -> Self {
            Self(tempfile::tempdir().unwrap())
        }

        fn put(&self, file: &str, title: &str, note: i32) {
            let path = self.0.path().join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path.with_file_name("a.mp3"), "").unwrap();
            let chart =
                format!("#TITLE:{title}\n#ARTIST:Band\n#BPM:120\n#MP3:a.mp3\n: 0 4 {note} La\nE\n");
            std::fs::write(path, chart).unwrap();
        }

        fn scan(&self) -> Library {
            crate::scan_library(self.0.path())
        }
    }

    fn key(library: &Library, title: &str) -> String {
        let song = library.songs.iter().find(|song| song.title == title);
        song.unwrap().facts.key.clone()
    }

    #[test]
    fn results_follow_a_chart_that_another_program_has_changed() {
        let folder = Folder::new();
        folder.put("one/one.txt", "One", 0);
        let mut files = SongFiles::default();
        let before = folder.scan();
        assert!(files.update(&before).is_empty(), "seen for the first time");
        assert!(files.update(&before).is_empty(), "nothing has changed");

        let list = folder.0.path().join("list.json");
        files.save(&list).unwrap();
        let mut files = SongFiles::load(&list);
        folder.put("one/one.txt", "One (fixed)", 5);
        let after = folder.scan();
        let moves = files.update(&after);
        assert_eq!(moves.len(), 1);
        assert_eq!(moves[0].0, 0);
        assert_eq!(moves[0].1.old, key(&before, "One"));
        assert_eq!(moves[0].1.new, key(&after, "One (fixed)"));
        assert!(!moves[0].1.shared);
        assert!(files.update(&after).is_empty(), "only once");
    }

    #[test]
    fn results_stay_with_a_copy_that_still_has_the_old_content() {
        let folder = Folder::new();
        folder.put("one/one.txt", "One", 0);
        folder.put("copy/one.txt", "One", 0);
        let mut files = SongFiles::default();
        files.update(&folder.scan());
        folder.put("one/one.txt", "One", 5);
        assert!(files.update(&folder.scan()).is_empty());
        // Of two changed copies one takes them along.
        let folder = Folder::new();
        folder.put("one/one.txt", "One", 0);
        folder.put("copy/one.txt", "One", 0);
        let mut files = SongFiles::default();
        files.update(&folder.scan());
        folder.put("one/one.txt", "One", 5);
        folder.put("copy/one.txt", "One", 7);
        assert_eq!(files.update(&folder.scan()).len(), 1);
    }

    #[test]
    fn a_copy_on_a_missing_disk_keeps_its_results() {
        let (here, stick) = (Folder::new(), Folder::new());
        here.put("one.txt", "One", 0);
        stick.put("one.txt", "One", 0);
        let mut files = SongFiles::default();
        let mut library = here.scan();
        library.songs.extend(stick.scan().songs);
        files.update(&library);

        here.put("one.txt", "One", 5);
        let mut library = here.scan();
        library.skipped.push(SkippedSong {
            path: stick.0.path().to_path_buf(),
            reason: SkipReason::FolderMissing,
        });
        assert!(files.update(&library).is_empty());
    }

    #[test]
    fn another_song_in_the_same_file_gets_no_results() {
        let folder = Folder::new();
        folder.put("song.txt", "One", 0);
        let mut files = SongFiles::default();
        files.update(&folder.scan());
        let path = folder.0.path().join("song.txt");
        let other = "#TITLE:Else\n#ARTIST:Who\n#BPM:120\n#MP3:a.mp3\n: 0 4 1 La\nE\n";
        std::fs::write(path, other).unwrap();
        assert!(files.update(&folder.scan()).is_empty());
    }

    #[test]
    fn a_chart_that_is_broken_for_a_while_is_remembered_and_a_deleted_one_is_not() {
        let folder = Folder::new();
        folder.put("one/one.txt", "One", 0);
        folder.put("two/two.txt", "Two", 0);
        let mut files = SongFiles::default();
        files.update(&folder.scan());
        std::fs::write(folder.0.path().join("one/one.txt"), "#TITLE:One\n").unwrap();
        std::fs::remove_file(folder.0.path().join("two/two.txt")).unwrap();
        assert!(files.update(&folder.scan()).is_empty());
        assert_eq!(files.0.len(), 1);
        folder.put("one/one.txt", "One", 5);
        assert_eq!(files.update(&folder.scan()).len(), 1);
    }

    #[test]
    fn what_the_editor_has_written_is_no_change_from_outside() {
        let folder = Folder::new();
        folder.put("one.txt", "One", 0);
        let mut files = SongFiles::default();
        files.update(&folder.scan());
        folder.put("one.txt", "One", 5);
        let library = folder.scan();
        files.written(&library.songs[0]);
        assert!(files.update(&library).is_empty());
    }

    #[test]
    fn a_damaged_list_is_an_empty_one() {
        let folder = Folder::new();
        let list = folder.0.path().join("list.json");
        for text in ["", "{", "[]", r#"{"files": [1]}"#, r#"{"files": {"a": 1}}"#] {
            std::fs::write(&list, text).unwrap();
            assert_eq!(SongFiles::load(&list), SongFiles::default(), "{text}");
        }
    }
}
