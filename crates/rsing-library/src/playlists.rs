//! The playlists of the player, in a file beside the settings, and the `.upl`
//! files of UltraStar.
//!
//! A song in a list is known by the key of its chart, like a favorite, so the
//! list outlives a moved library. Title and artist are kept for the display, for
//! songs from an `.upl` file, and to find the song again if its chart has been
//! changed by another program. A song that the library does not have stays in
//! the list until the player removes it.
//!
//! Other modes ask [`playlist_songs`] for the songs of a list.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::search::fold;
use crate::SongIndexEntry;

/// Raise it only if an older program would misread the file.
const VERSION: u64 = 1;
/// Longest name of a playlist, in characters.
pub const NAME_MAX: usize = 40;
/// The name of a list that has none.
const NAMELESS: &str = "Playlist";
/// The extension of the files of UltraStar.
pub const EXTENSION: &str = "upl";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PlaylistSong {
    /// [`crate::SongFacts::key`]; empty for a song that was never seen.
    pub key: String,
    pub artist: String,
    pub title: String,
}

impl PlaylistSong {
    pub fn new(song: &SongIndexEntry) -> Self {
        Self {
            key: song.facts.key.clone(),
            artist: song.artist.clone(),
            title: song.title.clone(),
        }
    }

    /// Whether both are the same song. Without a key only the names can tell.
    fn same(&self, other: &Self) -> bool {
        if self.key.is_empty() || other.key.is_empty() {
            name_key(&self.artist, &self.title) == name_key(&other.artist, &other.title)
        } else {
            self.key == other.key
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playlist {
    /// Never empty, and no other list has the same one. It identifies the list.
    pub name: String,
    pub songs: Vec<PlaylistSong>,
}

impl Playlist {
    /// Where the song stands in the list.
    pub fn position(&self, song: &SongIndexEntry) -> Option<usize> {
        let song = PlaylistSong::new(song);
        self.songs.iter().position(|known| known.same(&song))
    }
}

/// Why a list cannot have this name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    Empty,
    Taken,
}

/// All playlists in the order in which they were made.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playlists {
    lists: Vec<Playlist>,
}

impl Playlists {
    pub fn all(&self) -> &[Playlist] {
        &self.lists
    }

    pub fn is_empty(&self) -> bool {
        self.lists.is_empty()
    }

    /// The list with this name. Upper case and accents do not matter.
    pub fn position(&self, name: &str) -> Option<usize> {
        let wanted = fold(&clean_name(name));
        self.lists
            .iter()
            .position(|list| fold(&list.name) == wanted)
    }

    pub fn get(&self, name: &str) -> Option<&Playlist> {
        self.position(name).map(|at| &self.lists[at])
    }

    /// Make an empty list and return its place.
    pub fn create(&mut self, name: &str) -> Result<usize, NameProblem> {
        let name = self.checked_name(name, None)?;
        Ok(self.push(name, Vec::new()))
    }

    pub fn rename(&mut self, list: usize, name: &str) -> Result<(), NameProblem> {
        let name = self.checked_name(name, Some(list))?;
        if let Some(list) = self.lists.get_mut(list) {
            list.name = name;
        }
        Ok(())
    }

    pub fn delete(&mut self, list: usize) -> Option<Playlist> {
        (list < self.lists.len()).then(|| self.lists.remove(list))
    }

    /// Take a list from elsewhere. If its name is taken, it gets a number.
    pub fn insert(&mut self, list: Playlist) -> usize {
        let name = self.free_name(&list.name);
        self.push(name, list.songs)
    }

    /// Put a song at the end of a list. Returns whether it is new there.
    pub fn add(&mut self, list: usize, song: &SongIndexEntry) -> bool {
        let Some(list) = self.lists.get_mut(list) else {
            return false;
        };
        let new = list.position(song).is_none();
        if new {
            list.songs.push(PlaylistSong::new(song));
        }
        new
    }

    pub fn remove(&mut self, list: usize, at: usize) -> Option<PlaylistSong> {
        let songs = &mut self.lists.get_mut(list)?.songs;
        (at < songs.len()).then(|| songs.remove(at))
    }

    /// Move a song of a list up or down, and return its new place. The ends of
    /// the list are the end.
    pub fn shift(&mut self, list: usize, at: usize, delta: i32) -> usize {
        let Some(list) = self.lists.get_mut(list) else {
            return at;
        };
        if at >= list.songs.len() {
            return at;
        }
        let last = list.songs.len() as i64 - 1;
        let to = (at as i64 + i64::from(delta)).clamp(0, last) as usize;
        let song = list.songs.remove(at);
        list.songs.insert(to, song);
        to
    }

    /// An edit gave a chart another key: the lists go with it. Returns whether
    /// a list has changed. If another chart of the library still has the old
    /// key, the lists mean that one, and nobody calls this.
    pub fn move_song(&mut self, old: &str, song: &SongIndexEntry) -> bool {
        let new = PlaylistSong::new(song);
        if old.is_empty() || new.key.is_empty() || old == new.key {
            return false;
        }
        let mut changed = false;
        for list in &mut self.lists {
            let Some(at) = list.songs.iter().position(|song| song.key == old) else {
                continue;
            };
            // It may have become a song that is in the list already.
            if list.songs.iter().any(|song| song.key == new.key) {
                list.songs.remove(at);
            } else {
                list.songs[at] = new.clone();
            }
            changed = true;
        }
        changed
    }

    /// Take a library song out of a list, together with entries that only its
    /// name leads to. They would keep it in the list.
    pub fn take_out(&mut self, list: usize, song: usize, library: &[SongIndexEntry]) {
        let (Some(list), Some(wanted)) = (self.lists.get_mut(list), library.get(song)) else {
            return;
        };
        let (finder, wanted) = (SongFinder::new(library), PlaylistSong::new(wanted));
        list.songs
            .retain(|known| !known.same(&wanted) && finder.find(known) != Some(song));
    }

    /// Give the songs from `.upl` files that the library has by now their keys,
    /// and new ones to those whose chart another program has changed. If the
    /// library has several charts with the name, for example a solo song and its
    /// duet, only one that is not in the list yet can be the changed one.
    /// `certain` says of it that no chart outside of the library can be meant.
    /// Returns whether a list has changed.
    pub fn connect(
        &mut self,
        songs: &[SongIndexEntry],
        certain: impl Fn(&SongIndexEntry) -> bool,
    ) -> bool {
        let finder = SongFinder::new(songs);
        let mut changed = false;
        for list in &mut self.lists {
            let mut renewed = false;
            let known = |song: &PlaylistSong| finder.keys.contains_key(song.key.as_str());
            let keys = list.songs.iter().filter(|song| known(song));
            let listed: HashSet<String> = keys.map(|song| song.key.clone()).collect();
            for song in list.songs.iter_mut().filter(|song| !known(song)) {
                let found = if song.key.is_empty() {
                    finder.find(song).map(|index| &songs[index])
                } else {
                    finder.changed(song, &listed).filter(|found| certain(found))
                };
                if let Some(found) = found.filter(|found| !found.facts.key.is_empty()) {
                    *song = PlaylistSong::new(found);
                    renewed = true;
                }
            }
            if renewed {
                // It may have become a song that is in the list already.
                let mut known = HashSet::new();
                list.songs
                    .retain(|song| song.key.is_empty() || known.insert(song.key.clone()));
                changed = true;
            }
        }
        changed
    }

    /// `wished`, or with a number if another list has that name.
    fn free_name(&self, wished: &str) -> String {
        let wished = match clean_name(wished) {
            name if name.is_empty() => NAMELESS.to_string(),
            name => name,
        };
        if self.position(&wished).is_none() {
            return wished;
        }
        let numbered = (2..).map(|number| {
            let end = format!(" {number}");
            let room = NAME_MAX - end.len();
            let start: String = wished.chars().take(room).collect();
            format!("{}{end}", start.trim_end())
        });
        let mut free = numbered.filter(|name| self.position(name).is_none());
        free.next().expect("numbers do not end")
    }

    fn checked_name(&self, name: &str, own: Option<usize>) -> Result<String, NameProblem> {
        let name = clean_name(name);
        if name.is_empty() {
            return Err(NameProblem::Empty);
        }
        match self.position(&name) {
            Some(other) if Some(other) != own => Err(NameProblem::Taken),
            _ => Ok(name),
        }
    }

    fn push(&mut self, name: String, songs: Vec<PlaylistSong>) -> usize {
        self.lists.push(Playlist { name, songs });
        self.lists.len() - 1
    }
}

/// A name in one line, without needless spaces and not too long.
fn clean_name(name: &str) -> String {
    let words: Vec<&str> = name
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect();
    let name: String = words.join(" ").chars().take(NAME_MAX).collect();
    name.trim_end().to_string()
}

// Songs of the library

/// Finds the songs of playlists in one library. Make it once for many lists.
pub struct SongFinder<'a> {
    songs: &'a [SongIndexEntry],
    keys: HashMap<&'a str, usize>,
    /// Folding thousands of names takes a moment, and most songs have a key.
    names: OnceCell<HashMap<String, Vec<usize>>>,
}

impl<'a> SongFinder<'a> {
    pub fn new(songs: &'a [SongIndexEntry]) -> Self {
        let mut keys = HashMap::new();
        for (index, song) in songs.iter().enumerate() {
            if !song.facts.key.is_empty() {
                // Of several copies the first one is as good as the others.
                keys.entry(song.facts.key.as_str()).or_insert(index);
            }
        }
        Self {
            songs,
            keys,
            names: OnceCell::new(),
        }
    }

    /// The library index of a song: the chart with its key, otherwise one with
    /// the same artist and title. A solo song comes before a duet.
    pub fn find(&self, song: &PlaylistSong) -> Option<usize> {
        if let Some(index) = self.keys.get(song.key.as_str()) {
            return Some(*index);
        }
        let exact = spelled(&song.artist, &song.title);
        self.named(song).iter().copied().min_by_key(|&index| {
            let other = &self.songs[index];
            let differs = spelled(&other.artist, &other.title) != exact;
            (other.facts.duet, differs, index)
        })
    }

    /// All library songs with the name of this one.
    fn named(&self, song: &PlaylistSong) -> &[usize] {
        let names = self.names.get_or_init(|| {
            let mut names: HashMap<String, Vec<usize>> = HashMap::new();
            for (index, song) in self.songs.iter().enumerate() {
                let name = name_key(&song.artist, &song.title);
                names.entry(name).or_default().push(index);
            }
            names
        });
        let found = names.get(&name_key(&song.artist, &song.title));
        found.map_or(&[], Vec::as_slice)
    }

    /// The song that this one with an unknown key has become, if only one can
    /// be meant. `listed` are the keys that stand in its list already.
    fn changed(&self, song: &PlaylistSong, listed: &HashSet<String>) -> Option<&'a SongIndexEntry> {
        let songs = self.songs;
        // Copies of a chart are one song.
        let named: HashMap<&str, &SongIndexEntry> = self
            .named(song)
            .iter()
            .map(|&index| (songs[index].facts.key.as_str(), &songs[index]))
            .collect();
        if named.len() == 1 {
            return named.into_values().next();
        }
        let mut new = named.into_iter().filter(|(key, _)| !listed.contains(*key));
        let (_, found) = new.next()?;
        new.next().is_none().then_some(found)
    }

    /// The library index of every song of a list; `None` where it is missing.
    pub fn places(&self, list: &Playlist) -> Vec<Option<usize>> {
        list.songs.iter().map(|song| self.find(song)).collect()
    }

    /// The songs of a list that the library has, each of them once.
    pub fn songs(&self, list: &Playlist) -> Vec<usize> {
        let mut known = HashSet::new();
        let found = self.places(list).into_iter().flatten();
        found.filter(|index| known.insert(*index)).collect()
    }
}

/// The library indices of a playlist in the order of the list. Songs that the
/// library does not have are left out. The caller decides which of them suit
/// its mode, for example no duets in a Challenge.
pub fn playlist_songs(list: &Playlist, songs: &[SongIndexEntry]) -> Vec<usize> {
    SongFinder::new(songs).songs(list)
}

/// Artist and title in one text with a single `:` between all parts. An `.upl`
/// file divides the two with a colon and does not protect the ones inside of
/// them. This form is the same wherever a line is divided, so comparing it once
/// is trying every colon.
fn spelled(artist: &str, title: &str) -> String {
    let line = format!("{artist}:{title}");
    let parts = line.split(':').map(|part| {
        let words: Vec<&str> = part.split_whitespace().collect();
        words.join(" ")
    });
    parts.collect::<Vec<_>>().join(":")
}

fn name_key(artist: &str, title: &str) -> String {
    fold(&spelled(artist, title))
}

// The file beside the settings

/// Load the file and describe an unusable one. Like the settings, it is moved to
/// `<name>.bak`. A list or a song that cannot be read is left out.
pub fn load_playlists(path: &Path) -> (Playlists, Option<String>) {
    match crate::files::read_json(path, from_json) {
        Ok(lists) => (lists.unwrap_or_default(), None),
        Err(report) => (Playlists::default(), Some(report)),
    }
}

fn from_json(data: &Map<String, Value>) -> Result<Playlists, String> {
    let version = data.get("version").and_then(Value::as_u64);
    if version.is_some_and(|version| version > VERSION) {
        return Err("made by a newer version of the game".into());
    }
    let Some(entries) = data.get("playlists").and_then(Value::as_array) else {
        return Err("no list of playlists".into());
    };
    let mut lists = Playlists::default();
    for entry in entries {
        let Some(songs) = entry.get("songs").and_then(Value::as_array) else {
            continue;
        };
        let name = entry.get("name").and_then(Value::as_str);
        lists.insert(Playlist {
            name: name.unwrap_or_default().into(),
            songs: songs.iter().filter_map(song_from_json).collect(),
        });
    }
    Ok(lists)
}

fn song_from_json(data: &Value) -> Option<PlaylistSong> {
    let text = |name: &str| {
        let text = data.get(name).and_then(Value::as_str);
        text.unwrap_or_default().to_string()
    };
    let song = PlaylistSong {
        key: text("key"),
        artist: text("artist"),
        title: text("title"),
    };
    (song != PlaylistSong::default()).then_some(song)
}

/// Replace the file in one step. Missing folders are created.
pub fn save_playlists(lists: &Playlists, path: &Path) -> io::Result<()> {
    let song = |song: &PlaylistSong| serde_json::json!({ "key": song.key, "artist": song.artist, "title": song.title });
    let list = |list: &Playlist| {
        let songs: Vec<Value> = list.songs.iter().map(song).collect();
        serde_json::json!({ "name": list.name, "songs": songs })
    };
    let lists: Vec<Value> = lists.lists.iter().map(list).collect();
    let data = serde_json::json!({ "version": VERSION, "playlists": lists });
    let text = serde_json::to_string_pretty(&data).expect("serializable");
    crate::files::replace(path, text.as_bytes())
}

// The files of UltraStar

/// A list from an `.upl` file, and how many of its songs the library does not
/// have. They are in the list all the same.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Imported {
    pub list: Playlist,
    pub missing: usize,
}

/// Read an `.upl` file. This blocks, so it belongs on a worker.
pub fn import_playlist(path: &Path, songs: &[SongIndexEntry]) -> io::Result<Imported> {
    let bytes = std::fs::read(path)?;
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(read_upl(&bytes, &name, songs))
}

/// Understand the content of an `.upl` file: a header with `#Name:`, and then a
/// line `Artist : Title` for every song. Old versions write CP1252, new ones
/// UTF-8. Without a name in the file the list is called `file_name`.
pub fn read_upl(bytes: &[u8], file_name: &str, songs: &[SongIndexEntry]) -> Imported {
    let text = rsing_format::decode_song_bytes(bytes);
    let finder = SongFinder::new(songs);
    let mut list = Playlist {
        name: file_name.into(),
        songs: Vec::new(),
    };
    let mut missing = 0;
    // What the list has, as `PlaylistSong::same` compares it. A file can have
    // very many songs.
    let (mut keys, mut names, mut unkeyed) = (HashSet::new(), HashSet::new(), HashSet::new());
    // Files from an old Mac end their lines with a carriage return only.
    for line in text.split(['\n', '\r']).map(str::trim) {
        // The spaces around a colon show better than others where it divides.
        let divided = line.split_once(" : ").or_else(|| line.split_once(':'));
        let Some((artist, title)) = divided else {
            continue;
        };
        let mut song = PlaylistSong {
            key: String::new(),
            artist: artist.trim().into(),
            title: title.trim().into(),
        };
        let found = finder.find(&song).map(|index| &songs[index]);
        if let (Some(tag), None) = (line.strip_prefix('#'), found) {
            // An artist may begin with this sign, too, but then the library
            // has to know the song.
            let (tag, value) = tag.split_once(':').unwrap_or_default();
            if tag.trim().eq_ignore_ascii_case("name") && !value.trim().is_empty() {
                list.name = value.trim().into();
            }
            continue;
        }
        match found {
            Some(found) => song = PlaylistSong::new(found),
            None if song.artist.is_empty() && song.title.is_empty() => continue,
            None => {}
        }
        let name = name_key(&song.artist, &song.title);
        let known = if song.key.is_empty() {
            names.contains(&name)
        } else {
            keys.contains(&song.key) || unkeyed.contains(&name)
        };
        if !known {
            if song.key.is_empty() {
                unkeyed.insert(name.clone());
            } else {
                keys.insert(song.key.clone());
            }
            names.insert(name);
            missing += usize::from(found.is_none());
            list.songs.push(song);
        }
    }
    list.name = clean_name(&list.name);
    Imported { list, missing }
}

/// The list as an `.upl` file: UTF-8, with the line ends that every version of
/// UltraStar reads. Missing songs are written like the others.
pub fn write_upl(list: &Playlist) -> String {
    let mut lines = vec![
        "######################################".to_string(),
        "#Ultrastar Deluxe Playlist Format v1.0".to_string(),
        format!(
            "#Playlist \"{}\" with {} Songs.",
            list.name,
            list.songs.len()
        ),
        "######################################".to_string(),
        format!("#Name: {}", list.name),
        "#Songs:".to_string(),
    ];
    let one_line = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    lines.extend(list.songs.iter().map(|song| {
        let (artist, title) = (one_line(&song.artist), one_line(&song.title));
        format!("{artist} : {title}")
    }));
    lines.push(String::new());
    lines.join("\r\n")
}

/// Write the list into this folder and return the new file. Files that are there
/// already stay as they are. This blocks, so it belongs on a worker.
pub fn export_playlist(list: &Playlist, folder: &Path) -> io::Result<PathBuf> {
    if !folder.is_dir() {
        return Err(io::ErrorKind::NotFound.into());
    }
    let name = file_name(&list.name);
    let numbered = (1..).map(|number| match number {
        1 => folder.join(format!("{name}.{EXTENSION}")),
        number => folder.join(format!("{name} {number}.{EXTENSION}")),
    });
    let mut free = numbered.filter(|path| std::fs::symlink_metadata(path).is_err());
    let path = free.next().expect("numbers do not end");
    crate::files::replace(&path, write_upl(list).as_bytes())?;
    Ok(path)
}

/// The name of a list as a file name that every system accepts.
fn file_name(name: &str) -> String {
    let allowed = |c: char| {
        let forbidden = c.is_control() || r#"<>:"/\|?*"#.contains(c);
        if forbidden {
            '_'
        } else {
            c
        }
    };
    let name: String = name.chars().map(allowed).collect();
    let name = name.trim_matches(['.', ' ']);
    // Windows keeps the names of old devices for itself.
    let start = name.split('.').next().unwrap_or_default().trim_end();
    let start = start.to_ascii_uppercase();
    let device = ["CON", "PRN", "AUX", "NUL"].contains(&start.as_str())
        || start.len() == 4
            && (start.starts_with("COM") || start.starts_with("LPT"))
            && start.ends_with(|c: char| c.is_ascii_digit());
    match name {
        "" => NAMELESS.to_string(),
        name if device => format!("_{name}"),
        name => name.to_string(),
    }
}
