//! Recursive song folder scanner.
//!
//! Public interface: [`scan_library`], [`scan_folders`], [`read_song_entry`],
//! [`chosen_of_its_kind`], [`Library`], [`SongIndexEntry`], [`SkippedSong`].
//!
//! Skips and logs invalid/unparseable song folders rather than failing.

use std::collections::HashSet;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::io::Read;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Condvar, Mutex};

use rsing_format::{parse_song_bytes, validate, Song, SongMetadata};

use crate::files::real_path;

/// Category label for songs placed directly under the library root.
pub const UNCATEGORIZED: &str = "Uncategorized";

#[derive(Clone, Debug, PartialEq)]
pub struct SongIndexEntry {
    pub medley: Option<rsing_format::medley::Medley>,
    pub title: String,
    pub lyrics: crate::search::SearchText,
    pub artist: String,
    pub txt_path: PathBuf,
    pub folder: PathBuf,
    pub metadata: SongMetadata,
    pub category: String,
    /// The files of `#AUDIO` and `#VIDEO` inside `folder`, by their real names.
    /// A video that does not exist keeps the name from the tag.
    pub audio: Option<String>,
    pub video: Option<String>,
    pub cover: Option<PathBuf>,
    pub background: Option<PathBuf>,
    pub facts: crate::SongFacts,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Library {
    pub songs: Vec<SongIndexEntry>,
    /// Messages for the log, one for each folder and kind of chart.
    pub errors: Vec<String>,
    /// Every chart and folder that is not in the list, for the player.
    pub skipped: Vec<SkippedSong>,
}

/// A chart, or a whole song folder, that the library does not have.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkippedSong {
    pub path: PathBuf,
    pub reason: SkipReason,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkipReason {
    /// What the validator of the format says, see [`rsing_format::validate`].
    Invalid(Vec<String>),
    /// The file of `#AUDIO` does not exist.
    AudioMissing(String),
    Unreadable,
    /// The folder is represented by another chart, which has this file name.
    OtherChart(String),
    /// A song folder that does not exist, for example on a disk that is not
    /// connected.
    FolderMissing,
}

impl fmt::Display for SkipReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(problems) => f.write_str(&problems.join(", ")),
            Self::AudioMissing(name) => write!(f, "audio file missing: {name}"),
            Self::Unreadable => f.write_str("unreadable file"),
            Self::OtherChart(name) => write!(f, "using {name}"),
            Self::FolderMissing => f.write_str("folder not found"),
        }
    }
}

/// The name under which the file of a tag really exists in `folder`.
///
/// Songs are mostly written on systems that ignore upper and lower case and
/// the form of accented letters (one code point, or letter and accent). Linux
/// does not, so look for the only file that differs in nothing else.
pub fn resolve_name(folder: &Path, name: Option<&String>) -> Option<String> {
    let name = name?;
    if folder.join(name).is_file() {
        return Some(name.clone());
    }
    let wanted = comparable(name);
    let mut found = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|candidate| comparable(candidate) == wanted && folder.join(candidate).is_file());
    let first = found.next()?;
    found.next().is_none().then_some(first)
}

/// A file name without upper case and accents.
fn comparable(name: &str) -> String {
    name.chars()
        .flat_map(crate::search::plain_letters)
        .collect()
}

/// The txt files of a folder, the most likely one first: a file named like the
/// folder, then by name.
fn candidates(folder: &Path, mut txts: Vec<PathBuf>) -> Vec<PathBuf> {
    txts.sort_by_key(|t| t.file_stem() != folder.file_name());
    txts
}

/// A folder that is still to be read. `open` holds the real paths of the folders from
/// the library root down to it. A folder that is already open is not entered again: a
/// link to a parent folder would repeat it forever.
struct Unread {
    path: PathBuf,
    open: Vec<PathBuf>,
}

/// What stands in one folder.
#[derive(Default)]
struct Listing {
    folder: PathBuf,
    txts: Vec<PathBuf>,
    files: Files,
    below: Vec<Unread>,
}

/// The names of the files in a song folder. They are known from the search for charts,
/// and asking the disk again for every cover takes long on a network share.
#[derive(Default)]
struct Files(HashSet<OsString>);

impl Files {
    /// Like [`resolve_name`].
    fn resolve(&self, folder: &Path, name: Option<&String>) -> Option<String> {
        let name = name?;
        if self.0.contains(OsStr::new(name)) {
            return Some(name.clone());
        }
        // A link, or a spelling that only the system understands.
        if folder.join(name).is_file() {
            return Some(name.clone());
        }
        let wanted = comparable(name);
        let names = self.0.iter().filter_map(|file| file.to_str());
        let mut same = names.filter(|file| comparable(file) == wanted);
        let first = same.next()?;
        same.next().is_none().then(|| first.to_string())
    }
}

fn read_folder(dir: &Unread) -> Listing {
    let mut listing = Listing {
        folder: dir.path.clone(),
        ..Default::default()
    };
    let Ok(entries) = std::fs::read_dir(&dir.path) else {
        return listing;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        // macOS writes AppleDouble companions (`._song.txt`) when it copies
        // onto non-HFS media or through tar; they are metadata, not songs.
        if name.to_string_lossy().starts_with("._") {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type();
        // Only a link has to be followed to know what and where it is.
        let folder = match &kind {
            Ok(kind) if kind.is_dir() => dir.open.last().map(|parent| parent.join(&name)),
            Ok(kind) if kind.is_symlink() && path.is_dir() => Some(real_path(&path)),
            _ => None,
        };
        if let Some(real) = folder {
            if !dir.open.contains(&real) {
                let open = dir.open.iter().cloned().chain([real]).collect();
                listing.below.push(Unread { path, open });
            }
            continue;
        }
        if is_txt(&path) {
            listing.txts.push(path);
        }
        let is_file = match kind {
            Ok(kind) if !kind.is_symlink() => kind.is_file(),
            _ => entry.path().is_file(),
        };
        if is_file {
            listing.files.0.insert(name);
        }
    }
    listing.txts.sort();
    listing
}

/// The folders with charts below `root`, in the order of their paths. All folders of one
/// depth are read at the same time.
fn song_folders(root: &Path) -> Vec<Listing> {
    let mut unread = vec![Unread {
        path: root.to_path_buf(),
        open: vec![real_path(root)],
    }];
    let mut found = Vec::new();
    while !unread.is_empty() {
        let read = on_threads(&unread, read_folder);
        unread = Vec::new();
        for mut listing in read.into_iter().flatten() {
            unread.append(&mut listing.below);
            if !listing.txts.is_empty() {
                found.push(listing);
            }
        }
    }
    found.sort_by(|a, b| a.folder.cmp(&b.folder));
    found
}

/// Do the work for every item and keep their order. Every thread takes the next item when
/// it is done with one, so a slow core or a slow folder holds nobody up. An item whose
/// work panics is `None`.
fn on_threads<T: Sync, R: Send>(items: &[T], work: impl Fn(&T) -> R + Sync) -> Vec<Option<R>> {
    let next = AtomicUsize::new(0);
    let take = || {
        let mut done = Vec::new();
        loop {
            let at = next.fetch_add(1, Ordering::Relaxed);
            let Some(item) = items.get(at) else {
                return done;
            };
            let result = catch_unwind(AssertUnwindSafe(|| work(item)));
            done.push((at, result.ok()));
        }
    };
    let mut results: Vec<Option<R>> = items.iter().map(|_| None).collect();
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..SCAN_THREADS.min(items.len()))
            .map(|_| scope.spawn(take))
            .collect();
        for worker in workers {
            for (at, result) in worker.join().unwrap_or_default() {
                results[at] = result;
            }
        }
    });
    results
}

fn is_txt(path: &Path) -> bool {
    let extension = path.extension();
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
}

/// Scan `root` recursively for song folders (folders containing .txt).
pub fn scan_library(root: &Path) -> Library {
    scan_folders(&[root.to_path_buf()], false)
}

/// Scan several song folders as one library. A folder that is missing hides
/// nothing of the others. With `every_version`, a folder gives all its different
/// charts instead of its first solo chart and its first duet.
///
/// Reading and parsing charts is independent work, so several threads share the
/// folders. The result keeps their order.
pub fn scan_folders(roots: &[PathBuf], every_version: bool) -> Library {
    let mut lib = Library::default();
    let mut folders: Vec<(&Path, Listing)> = Vec::new();
    for root in separate(roots) {
        // It may also be there and closed to the game.
        if std::fs::read_dir(root).is_err() {
            lib.errors
                .push(format!("library root not found: {}", root.display()));
            lib.skipped.push(SkippedSong {
                path: root.to_path_buf(),
                reason: SkipReason::FolderMissing,
            });
            continue;
        }
        let found = song_folders(root);
        folders.extend(found.into_iter().map(|listing| (root, listing)));
    }

    let cores = Cores::new(std::thread::available_parallelism().map_or(1, |n| n.get()));
    let read = on_threads(&folders, |(root, listing)| {
        scan_folder(root, listing, &cores, every_version)
    });
    for ((_, listing), kinds) in folders.iter().zip(read) {
        // A chart that breaks the parser must not hide the whole library.
        let Some(kinds) = kinds else {
            lib.errors
                .push(format!("folder {} is unreadable", listing.folder.display()));
            continue;
        };
        for kind in kinds {
            lib.errors.extend(kind.message(&listing.folder));
            lib.skipped.extend(kind.skipped());
            lib.songs.extend(kind.used);
        }
    }
    lib
}

/// So many files are read at the same time, also on a computer with two cores: on a
/// network share the threads mostly wait.
const SCAN_THREADS: usize = 8;

/// Lets no more threads compute than there are cores, so that the menu stays smooth on a
/// small computer while the others wait for the disk.
struct Cores {
    free: Mutex<usize>,
    returned: Condvar,
}

impl Cores {
    fn new(count: usize) -> Self {
        Self {
            free: Mutex::new(count),
            returned: Condvar::new(),
        }
    }

    /// Wait for a core. It is free again when the result is dropped, also by a panic.
    fn take(&self) -> Core<'_> {
        let free = self.free.lock().expect("no panic with this lock");
        let mut free = self
            .returned
            .wait_while(free, |free| *free == 0)
            .expect("no panic with this lock");
        *free -= 1;
        Core(self)
    }
}

struct Core<'a>(&'a Cores);

impl Drop for Core<'_> {
    fn drop(&mut self) {
        *self.0.free.lock().expect("no panic with this lock") += 1;
        self.0.returned.notify_one();
    }
}

/// The song folders that no other one contains, so that no song is there twice.
/// One that is missing stays, wherever it would be: the player has to know it.
fn separate(roots: &[PathBuf]) -> Vec<&Path> {
    if let [root] = roots {
        return vec![root];
    }
    let real: Vec<PathBuf> = roots.iter().map(|root| real_path(root)).collect();
    let contained = |at: usize| {
        let mut others = real.iter().enumerate();
        others.any(|(other, folder)| {
            let inside = real[at] != *folder && roots[at].is_dir();
            real[at].starts_with(folder) && (inside || real[at] == *folder && other < at)
        })
    };
    let own = (0..roots.len()).filter(|&at| !contained(at));
    own.map(|at| roots[at].as_path()).collect()
}

/// The solo charts and the duets of one folder, in this order.
fn scan_folder(root: &Path, listing: &Listing, cores: &Cores, every_version: bool) -> [Kind; 2] {
    let folder = listing.folder.as_path();
    let category = category(root, folder);
    let mut kinds = [Kind::default(), Kind::default()];
    for path in candidates(folder, listing.txts.clone()) {
        let (duet, chart) = read_chart(&path, &category, Some((&listing.files, cores)));
        // The folder may still have a song, so the message names the file.
        let chart = chart.map_err(|reason| SkippedSong { path, reason });
        kinds[usize::from(duet)].add(chart, every_version);
    }
    kinds
}

/// The solo charts or the duets of one folder. Usually the first usable one is
/// used.
#[derive(Default)]
struct Kind {
    used: Vec<SongIndexEntry>,
    others: Vec<PathBuf>,
    problems: Vec<SkippedSong>,
}

impl Kind {
    fn add(&mut self, chart: Result<SongIndexEntry, SkippedSong>, every_version: bool) {
        match chart {
            Ok(song) => {
                let known = |used: &SongIndexEntry| !every_version || same_version(used, &song);
                if self.used.iter().any(known) {
                    self.others.push(song.txt_path);
                } else {
                    self.used.push(song);
                }
            }
            Err(problem) => self.problems.push(problem),
        }
    }

    /// The charts of this kind that are missing in the list. The kinds do not
    /// speak for each other: a duet does not replace a broken solo chart.
    fn skipped(&self) -> Vec<SkippedSong> {
        let used = self.used.first().map(|song| file_name(&song.txt_path));
        let others = self.others.iter().zip(used.iter().cycle());
        let others = others.map(|(path, used)| SkippedSong {
            path: path.clone(),
            reason: SkipReason::OtherChart(used.clone()),
        });
        others.chain(self.problems.iter().cloned()).collect()
    }

    /// The same in one line. A broken chart is no message if the folder has a song.
    fn message(&self, folder: &Path) -> Option<String> {
        let first = self.skipped().into_iter().next()?;
        Some(match first.reason {
            SkipReason::OtherChart(name) => format!(
                "folder {} has multiple .txt files; using {name}",
                folder.display()
            ),
            _ if !self.used.is_empty() => return None,
            reason => format!("skipped {} ({reason})", first.path.display()),
        })
    }
}

/// Two charts of one folder that nobody could tell apart.
fn same_version(a: &SongIndexEntry, b: &SongIndexEntry) -> bool {
    !a.facts.key.is_empty()
        && a.facts.key == b.facts.key
        && (&a.audio, &a.video) == (&b.audio, &b.video)
}

fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

/// What tells this song from others with the same title and artist: its file if
/// another one is in the same folder, otherwise its folder. `None` if there is
/// only one version.
pub fn version_name(songs: &[SongIndexEntry], index: usize) -> Option<String> {
    let song = songs.get(index)?;
    let others: Vec<_> = songs
        .iter()
        .enumerate()
        .filter(|(i, other)| {
            *i != index
                && (&other.title, &other.artist) == (&song.title, &song.artist)
                && other.facts.duet == song.facts.duet
        })
        .map(|(_, other)| other)
        .collect();
    if others.is_empty() {
        None
    } else if others.iter().any(|other| other.folder == song.folder) {
        let name = song.txt_path.file_stem().unwrap_or_default();
        Some(name.to_string_lossy().into_owned())
    } else if others.iter().all(|other| other.category != song.category) {
        Some(song.category.clone())
    } else {
        Some(file_name(&song.folder))
    }
}

/// The first folder below the library root, if the song is not directly in it.
fn category(root: &Path, folder: &Path) -> String {
    let rel = folder.strip_prefix(root).unwrap_or(folder);
    let mut parts = rel.components();
    match (parts.next(), parts.next()) {
        (Some(first), Some(_)) => first.as_os_str().to_string_lossy().into_owned(),
        _ => UNCATEGORIZED.to_string(),
    }
}

/// Read one chart file, solo or duet, with the checks of the scan. The error is
/// only the reason why it is no song, for example that its music is missing.
/// Whoever shows it knows the file and decides how to name it.
///
/// `category` depends on the place in the library, not on the chart. Whoever
/// reads a chart again passes the category that it had.
pub fn read_song_entry(txt_path: &Path, category: &str) -> Result<SongIndexEntry, String> {
    let (_, chart) = read_chart(txt_path, category, None);
    chart.map_err(|reason| reason.to_string())
}

/// Read a chart that has come into the library since the scan, with the category
/// that the scan would give it. A chart outside of `root` does not belong there.
pub fn read_new_song(root: &Path, txt_path: &Path) -> Result<SongIndexEntry, String> {
    let folder = txt_path.parent().unwrap_or(root);
    if !folder.starts_with(root) {
        return Err("the chart is not in the library".into());
    }
    read_song_entry(txt_path, &category(root, folder))
}

/// Which chart a scan takes from the folder of this one, if the folder has more
/// than one usable chart of its kind, solo or duet. The others do not get into
/// the list, and that can be this one.
pub fn chosen_of_its_kind(txt_path: &Path) -> Option<PathBuf> {
    let folder = txt_path.parent()?;
    let (duet, _) = read_chart(txt_path, "", None);
    let files = std::fs::read_dir(folder).ok()?.flatten();
    let hidden = |path: &PathBuf| {
        let name = path.file_name().unwrap_or_default();
        name.to_string_lossy().starts_with("._")
    };
    let mut txts: Vec<PathBuf> = files
        .map(|entry| entry.path())
        .filter(|path| is_txt(path) && !hidden(path) && path.is_file())
        .collect();
    txts.sort();
    let usable =
        |path: &PathBuf| matches!(read_chart(path, "", None), (kind, Ok(_)) if kind == duet);
    let mut charts = candidates(folder, txts).into_iter().filter(usable);
    let first = charts.next()?;
    charts.next().map(|_| first)
}

/// Whether a chart is a duet, which is also known of one with a problem, and
/// its entry.
fn read_chart(
    txt_path: &Path,
    category: &str,
    scan: Option<(&Files, &Cores)>,
) -> (bool, Result<SongIndexEntry, SkipReason>) {
    let Ok((data, changed)) = read_with_time(txt_path) else {
        return (false, Err(SkipReason::Unreadable));
    };
    let _core = scan.map(|(_, cores)| cores.take());
    let song = parse_song_bytes(&data);
    let files = scan.map(|(files, _)| files);
    let duet = song.is_duet();
    (duet, song_entry(song, changed, txt_path, category, files))
}

/// The bytes of a file and the time of its last change, without asking for it by name again.
fn read_with_time(path: &Path) -> std::io::Result<(Vec<u8>, i64)> {
    let mut file = std::fs::File::open(path)?;
    let about = file.metadata()?;
    let mut data = Vec::with_capacity(about.len() as usize + 1);
    file.read_to_end(&mut data)?;
    Ok((data, changed(&about)))
}

fn song_entry(
    song: Song,
    changed: i64,
    txt_path: &Path,
    category: &str,
    files: Option<&Files>,
) -> Result<SongIndexEntry, SkipReason> {
    let folder = txt_path.parent().unwrap_or(Path::new(""));
    let problems = validate(&song);
    if !problems.is_empty() {
        return Err(SkipReason::Invalid(problems));
    }
    let find = |name: Option<&String>| match files {
        Some(files) => files.resolve(folder, name),
        None => resolve_name(folder, name),
    };
    let audio = find(song.metadata.audio.as_ref());
    if let (Some(name), None) = (&song.metadata.audio, &audio) {
        return Err(SkipReason::AudioMissing(name.clone()));
    }
    let lyrics = crate::search::SearchText::from_song(&song);
    let medley = rsing_format::medley::select(&song);
    let facts = crate::SongFacts::new(&song, changed);
    let mut meta = song.metadata;
    // Keep optional backing tracks out of the mandatory audio path.
    meta.instrumental = find(meta.instrumental.as_ref());
    meta.vocals = find(meta.vocals.as_ref());
    Ok(SongIndexEntry {
        medley: medley.filter(|_| audio.is_some()),
        title: meta.title.clone(),
        lyrics,
        artist: meta.artist.clone(),
        txt_path: txt_path.to_path_buf(),
        folder: folder.to_path_buf(),
        category: category.to_string(),
        audio,
        video: find(meta.video.as_ref()).or(meta.video.clone()),
        cover: find(meta.cover.as_ref()).map(|name| folder.join(name)),
        background: find(meta.background.as_ref()).map(|name| folder.join(name)),
        metadata: meta,
        facts,
    })
}

/// Last change of a file in seconds since 1970; zero when unknown.
fn changed(about: &std::fs::Metadata) -> i64 {
    let time = about.modified().ok();
    time.and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |age| age.as_secs() as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "#ARTIST:A\n#BPM:300\n#AUDIO:a.mp3\n";
    const SOLO: &str = ": 0 4 0 one\n- 5\n: 8 4 2 two\nE\n";
    const DUET: &str = "P1\n: 0 4 0 high\n- 5\nP2\n: 8 4 2 low\n- 13\nE\n";

    /// A folder with music and these charts: file name, title, notes.
    fn folder(charts: &[(&str, &str, &str)]) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let folder = root.path().join("Pop").join("A - Song");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.mp3"), b"fake").unwrap();
        for (name, title, notes) in charts {
            let text = format!("#TITLE:{title}\n{HEAD}{notes}");
            std::fs::write(folder.join(name), text).unwrap();
        }
        root
    }

    #[test]
    fn a_file_name_is_found_in_the_listing_as_on_the_disk() {
        let files = |names: &[&str]| Files(names.iter().map(OsString::from).collect());
        // Nothing is there, so only the listing can answer.
        let nowhere = Path::new("no-such-folder");
        let find = |names: &[&str], tag: &str| files(names).resolve(nowhere, Some(&tag.into()));
        let named = |name: &str| Some(name.to_string());
        assert_eq!(find(&["a.mp3", "A.mp3"], "a.mp3"), named("a.mp3"));
        assert_eq!(
            find(&["Mu\u{308}de.MP3"], "m\u{fc}de.mp3"),
            named("Mu\u{308}de.MP3")
        );
        assert_eq!(
            find(&["A.mp3", "a.MP3"], "a.mp3"),
            None,
            "two could be meant"
        );
        assert_eq!(find(&["b.mp3"], "a.mp3"), None);
        assert_eq!(files(&["a.mp3"]).resolve(nowhere, None), None);
    }

    #[test]
    fn the_scan_finds_the_media_that_a_chart_read_alone_finds() {
        let notes = SOLO.replace(": 0", "#COVER:Art/c.jpg\n#VIDEO:v.mp4\n: 0");
        let root = folder(&[("a.txt", "Song", &notes)]);
        let folder = root.path().join("Pop").join("A - Song");
        std::fs::create_dir(folder.join("Art")).unwrap();
        std::fs::write(folder.join("Art/c.jpg"), b"fake").unwrap();
        #[cfg(unix)]
        {
            std::fs::write(root.path().join("shared.mp4"), b"fake").unwrap();
            std::os::unix::fs::symlink(root.path().join("shared.mp4"), folder.join("v.mp4"))
                .unwrap();
            // A link counts as a file of the folder, whatever its spelling.
            let listing = read_folder(&Unread {
                path: folder.clone(),
                open: vec![folder.clone()],
            });
            let nowhere = Path::new("no-such-folder");
            let found = listing.files.resolve(nowhere, Some(&"V.MP4".into()));
            assert_eq!(found.as_deref(), Some("v.mp4"));
        }
        let song = scan_library(root.path()).songs.remove(0);
        assert_eq!(song.cover, Some(folder.join("Art/c.jpg")));
        // The link on Unix; without a file the name of the tag stays.
        assert_eq!(song.video.as_deref(), Some("v.mp4"));
        assert_eq!(read_song_entry(&song.txt_path, "Pop"), Ok(song));
    }

    #[test]
    fn work_on_many_threads_keeps_its_order_and_survives_a_panic() {
        let items: Vec<usize> = (0..500).collect();
        let done = on_threads(&items, |&item| {
            assert_ne!(item, 77, "this one breaks on purpose");
            item * 2
        });
        assert_eq!(done.len(), items.len());
        for (item, result) in done.into_iter().enumerate() {
            assert_eq!(result, (item != 77).then_some(item * 2));
        }
        assert!(on_threads(&[], |_: &usize| 0).is_empty());
    }

    #[test]
    fn no_more_threads_compute_than_there_are_cores() {
        let cores = Cores::new(2);
        let (busy, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let items: Vec<usize> = (0..40).collect();
        let done = on_threads(&items, |&item| {
            let _core = cores.take();
            most.fetch_max(busy.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(std::time::Duration::from_millis(2));
            busy.fetch_sub(1, Ordering::SeqCst);
            // A panic gives its core back, or the scan would wait forever.
            assert!(item >= 4, "this one breaks on purpose");
        });
        assert_eq!(done.iter().flatten().count(), 36);
        assert_eq!(most.into_inner(), 2);
        assert_eq!(*cores.free.lock().unwrap(), 2);
    }

    #[test]
    fn optional_tracks_do_not_replace_the_master_or_block_a_scan() {
        let notes = format!("#INSTRUMENTAL:band.wav\n#VOCALS:missing.wav\n{SOLO}");
        let root = folder(&[("a.txt", "Song", &notes)]);
        let folder = root.path().join("Pop/A - Song");
        std::fs::write(folder.join("band.wav"), b"fixture").unwrap();
        let entry = read_song_entry(&folder.join("a.txt"), "Pop").unwrap();
        assert_eq!(entry.audio.as_deref(), Some("a.mp3"));
        assert_eq!(entry.metadata.instrumental.as_deref(), Some("band.wav"));
        assert!(entry.metadata.vocals.is_none());
    }

    /// Titles in list order and messages.
    type Found = (Vec<String>, Vec<String>);

    fn told(library: Library) -> Found {
        let titles = library.songs.into_iter().map(|song| song.title);
        (titles.collect(), library.errors)
    }

    fn found(charts: &[(&str, &str, &str)]) -> Found {
        told(scan_library(folder(charts).path()))
    }

    #[test]
    fn a_folder_gives_its_first_solo_chart_and_its_first_duet() {
        // The duet has the preferred name, but the solo chart comes first.
        let both = [("A - Song.txt", "Duet", DUET), ("b.txt", "Solo", SOLO)];
        assert_eq!(found(&both).0, ["Solo", "Duet"]);
        assert!(found(&both).1.is_empty(), "two kinds are no conflict");
        assert_eq!(found(&both[..1]).0, ["Duet"]);
        assert_eq!(found(&both[1..]).0, ["Solo"]);
        // The name of the folder decides within a kind, then the alphabet.
        let (titles, _) = found(&[
            ("a.txt", "Solo a", SOLO),
            ("b.txt", "Duet b", DUET),
            ("c.txt", "Duet c", DUET),
            ("A - Song.txt", "Solo named", SOLO),
        ]);
        assert_eq!(titles, ["Solo named", "Duet b"]);
    }

    #[test]
    fn only_a_second_chart_of_the_same_kind_is_reported() {
        let (titles, errors) = found(&[
            ("a.txt", "Duet a", DUET),
            ("b.txt", "Duet b", DUET),
            ("c.txt", "Duet c", DUET),
            ("d.txt", "Solo", SOLO),
            ("readme.txt", "", "no song"),
        ]);
        assert_eq!(titles, ["Solo", "Duet a"]);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].ends_with("multiple .txt files; using a.txt"));
    }

    #[test]
    fn a_chart_knows_which_one_of_its_kind_the_scan_takes() {
        let lost = SOLO.replace(": 0", "#AUDIO:gone.mp3\n: 0");
        let root = folder(&[
            ("b.txt", "Duet b", DUET),
            ("a.txt", "Solo", SOLO),
            ("c.TXT", "Duet c", DUET),
            ("lost.txt", "Lost", &lost),
            ("._a.txt", "Shadow", SOLO),
            ("notes.md", "Text", SOLO),
        ]);
        let folder = root.path().join("Pop/A - Song");
        let chosen = |name: &str| {
            let chart = chosen_of_its_kind(&folder.join(name))?;
            Some(chart.file_name()?.to_string_lossy().into_owned())
        };
        assert_eq!(chosen("c.TXT").as_deref(), Some("b.txt"));
        assert_eq!(chosen("b.txt").as_deref(), Some("b.txt"));
        // Nothing usable competes with the solo chart, not even below.
        assert_eq!(chosen("a.txt"), None);
        std::fs::create_dir(folder.join("more")).unwrap();
        std::fs::copy(folder.join("a.txt"), folder.join("more/a.txt")).unwrap();
        assert_eq!(chosen("a.txt"), None);
        // The name of the folder comes first, as in the scan.
        std::fs::copy(folder.join("c.TXT"), folder.join("A - Song.txt")).unwrap();
        assert_eq!(chosen("b.txt").as_deref(), Some("A - Song.txt"));
        let library = scan_library(root.path());
        let duet = library.songs.iter().find(|song| song.facts.duet).unwrap();
        assert_eq!(duet.title, "Duet c");
        assert_eq!(chosen_of_its_kind(&folder.join("gone.txt")), None);
    }

    #[test]
    fn a_kind_without_a_usable_chart_tells_its_first_problem() {
        // An empty title and the lost music are two different problems.
        let lost = SOLO.replace(": 0", "#AUDIO:gone.mp3\n: 0");
        let broken = [("a.txt", "", SOLO), ("b.txt", "Lost", lost.as_str())];
        let duet = ("c.txt", "Duet", DUET);
        for charts in [&broken[..], &[broken[0], broken[1], duet]] {
            let (titles, errors) = found(charts);
            assert_eq!(titles, &["Duet"][..charts.len() - 2]);
            assert_eq!(errors.len(), 1, "{errors:?}");
            assert!(errors[0].ends_with("(missing #TITLE)"), "{errors:?}");
        }
        // The same for a duet beside a solo chart.
        let (titles, errors) = found(&[("a.txt", "", DUET), ("b.txt", "Solo", SOLO)]);
        assert_eq!(titles, ["Solo"]);
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn a_broken_duet_is_reported_like_a_solo_chart() {
        let lost = DUET.replace("P1", "#AUDIO:gone.mp3\nP1");
        let trio = DUET.replace("E\n", "P4\n: 16 4 0 third\nE\n");
        let solo = ("c.txt", "Solo", SOLO);
        for (title, notes, problem) in [
            ("", DUET, "(missing #TITLE)"),
            ("Lost", &*lost, "(audio file missing: gone.mp3)"),
            ("Trio", &*trio, "(more than two voices)"),
        ] {
            let broken = ("a.txt", title, notes);
            for charts in [&[broken][..], &[broken, solo]] {
                let (titles, errors) = found(charts);
                assert_eq!(titles, &["Solo"][..charts.len() - 1]);
                assert_eq!(errors.len(), 1, "{errors:?}");
                // The solo song beside it is not the one that is missing.
                assert!(errors[0].contains("a.txt"), "{errors:?}");
                assert!(errors[0].ends_with(problem), "{errors:?}");
            }
            // A duet that works takes its place.
            let (titles, errors) = found(&[broken, ("b.txt", "Duet", DUET)]);
            assert_eq!((titles.len(), errors.len()), (1, 0), "{errors:?}");
        }
    }

    #[test]
    fn a_chart_without_its_music_leaves_the_place_to_the_next_one() {
        let root = folder(&[("a.txt", "Lost", SOLO), ("b.txt", "Found", SOLO)]);
        let lost = root.path().join("Pop/A - Song/a.txt");
        let text = std::fs::read_to_string(&lost).unwrap();
        std::fs::write(&lost, text.replace("a.mp3", "gone.mp3")).unwrap();
        let library = scan_library(root.path());
        assert_eq!(library.songs.len(), 1);
        assert_eq!(library.songs[0].title, "Found");
        assert_eq!(library.errors, Vec::<String>::new());
    }

    #[test]
    fn a_chart_read_alone_tells_the_reason_and_the_scan_adds_the_file() {
        let lost = SOLO.replace(": 0", "#AUDIO:gone.mp3\n: 0");
        let trio = DUET.replace("E\n", "P4\n: 16 4 0 third\nE\n");
        for (title, notes, reason) in [
            ("", SOLO, "missing #TITLE"),
            ("Lost", &*lost, "audio file missing: gone.mp3"),
            ("Trio", &*trio, "more than two voices"),
        ] {
            let root = folder(&[("a.txt", title, notes)]);
            let chart = root.path().join("Pop").join("A - Song").join("a.txt");
            assert_eq!(read_song_entry(&chart, "Pop"), Err(reason.to_string()));
            let told = format!("skipped {} ({reason})", chart.display());
            assert_eq!(scan_library(root.path()).errors, [told]);
        }
        let gone = read_song_entry(Path::new("gone.txt"), "Pop");
        assert_eq!(gone, Err("unreadable file".to_string()));
    }

    #[test]
    fn a_solo_song_and_a_duet_of_one_folder_are_two_songs() {
        let root = folder(&[("a.txt", "Solo", SOLO), ("b.txt", "Duet", DUET)]);
        let all = scan_library(root.path()).songs;
        let kinds: Vec<_> = all.iter().map(|song| song.facts.duet).collect();
        assert_eq!(kinds, [false, true]);
        assert_ne!(all[0].facts.key, all[1].facts.key);
        // Both voices can be searched, and a duet has no excerpt for a medley.
        assert!(all[1].lyrics.contains_folded("high") && all[1].lyrics.contains_folded("low"));
        assert_eq!(all[1].medley, None);
        // A hit in one voice shows nothing of the other one.
        assert_eq!(all[1].lyrics.excerpt("low", 32).unwrap(), "... low ...");
    }

    #[test]
    fn a_chart_read_alone_is_the_entry_of_the_scan() {
        let root = folder(&[("a.txt", "Solo", SOLO), ("b.txt", "Duet", DUET)]);
        for song in scan_library(root.path()).songs {
            assert_eq!(song.category, "Pop");
            let again = read_song_entry(&song.txt_path, &song.category);
            assert_eq!(again, Ok(song));
        }
    }

    /// The names of the skipped files and why.
    fn skipped(library: &Library) -> Vec<(String, String)> {
        let skipped = library.skipped.iter();
        skipped
            .map(|song| (file_name(&song.path), song.reason.to_string()))
            .collect()
    }

    #[test]
    fn everything_that_is_not_in_the_list_is_told_with_its_reason() {
        let lost = |notes: &str| format!("#AUDIO:gone.mp3\n{notes}");
        let root = folder(&[
            ("a.txt", "Solo a", SOLO),
            ("b.txt", "Solo b", SOLO),
            ("c.txt", "Solo c", SOLO),
            ("d.txt", "Duet", &lost(DUET)),
            ("e.txt", "Solo e", &lost(SOLO)),
        ]);
        let library = scan_library(root.path());
        let own = |file: &str, reason: &str| (file.to_string(), reason.to_string());
        assert_eq!(
            skipped(&library),
            [
                own("b.txt", "using a.txt"),
                own("c.txt", "using a.txt"),
                own("e.txt", "audio file missing: gone.mp3"),
                own("d.txt", "audio file missing: gone.mp3"),
            ]
        );
        assert_eq!(library.errors.len(), 2, "one line for each kind");
    }

    #[test]
    fn every_version_of_a_folder_is_a_song_if_that_is_wanted() {
        let karaoke = SOLO.replace(": 0", "#AUDIO:b.mp3\n: 0");
        let root = folder(&[
            ("a.txt", "Song", SOLO),
            ("b.txt", "Song", &karaoke),
            ("c.txt", "Song", SOLO),
            (
                "d.txt",
                "Song",
                &SOLO.replace("two", "2").replace("4 2", "4 3"),
            ),
            ("e.txt", "Song", DUET),
        ]);
        std::fs::write(root.path().join("Pop/A - Song/b.mp3"), b"fake").unwrap();
        let roots = [root.path().to_path_buf()];
        assert_eq!(scan_folders(&roots, false).songs.len(), 2);
        let library = scan_folders(&roots, true);
        let files = library.songs.iter().map(|song| file_name(&song.txt_path));
        let files: Vec<_> = files.collect();
        assert_eq!(files, ["a.txt", "b.txt", "d.txt", "e.txt"]);
        // The third one is the first one again.
        assert_eq!(skipped(&library)[0].0, "c.txt");
        let versions: Vec<_> = (0..4).map(|i| version_name(&library.songs, i)).collect();
        let named = |name: &str| Some(name.to_string());
        assert_eq!(versions, [named("a"), named("b"), named("d"), None]);
    }

    #[test]
    fn several_song_folders_are_one_library() {
        let (one, two) = (
            folder(&[("a.txt", "Song", SOLO)]),
            folder(&[("a.txt", "Song", SOLO)]),
        );
        std::fs::rename(two.path().join("Pop"), two.path().join("Rock")).unwrap();
        let gone = one.path().join("gone");
        let roots = [
            one.path().join("Pop"),
            two.path().to_path_buf(),
            gone.join("..").join("..").join("no-such-folder"),
            one.path().to_path_buf(),
            two.path().to_path_buf(),
        ];
        let library = scan_folders(&roots, false);
        // A folder inside of another one, or named twice, is read once.
        let categories = library.songs.iter().map(|song| song.category.as_str());
        let categories: Vec<_> = categories.collect();
        assert_eq!(categories, ["Rock", "Pop"]);
        assert_eq!(library.skipped.len(), 1);
        assert_eq!(library.skipped[0].reason, SkipReason::FolderMissing);
        assert_eq!(library.errors.len(), 1);
        // Also if it would be inside of another one.
        let real = real_path(one.path());
        let library = scan_folders(&[real.clone(), real.join("gone")], false);
        assert_eq!(library.songs.len(), 1);
        assert_eq!(library.skipped[0].path, real.join("gone"));
        let library = scan_folders(&roots, false);
        // The same chart in two folders are two songs with one history.
        assert_eq!(library.songs[0].facts.key, library.songs[1].facts.key);
        let versions = [0, 1].map(|i| version_name(&library.songs, i).unwrap());
        assert_eq!(versions, ["Rock", "Pop"]);
        assert_eq!(scan_folders(&[], true), Library::default());
    }

    /// Otherwise its songs would vanish without a reason.
    #[cfg(unix)]
    #[test]
    fn a_folder_that_is_closed_to_the_game_counts_as_missing() {
        use std::os::unix::fs::PermissionsExt;
        let root = tempfile::tempdir().unwrap();
        let mode = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(root.path(), mode).unwrap();
        };
        mode(0o000);
        let closed = std::fs::read_dir(root.path()).is_err();
        let library = scan_folders(&[root.path().to_path_buf()], false);
        mode(0o755);
        // The administrator may read everything.
        assert_eq!(library.skipped.len(), usize::from(closed));
        let missing = |song: &SkippedSong| song.reason == SkipReason::FolderMissing;
        assert!(library.skipped.iter().all(missing));
    }
}
