//! Recursive song folder scanner.
//!
//! Public interface: [`scan_library`], [`read_song_entry`],
//! [`chosen_of_its_kind`], [`Library`], [`SongIndexEntry`].
//!
//! Skips and logs invalid/unparseable song folders rather than failing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rsing_format::{read_song, validate, Song, SongMetadata};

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
    pub errors: Vec<String>,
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

fn resolve(folder: &Path, name: Option<&String>) -> Option<PathBuf> {
    resolve_name(folder, name).map(|name| folder.join(name))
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

/// Collect the txt files below `dir`. `open` holds the real paths of the
/// folders from the library root down to `dir`. A folder that is already open
/// is not entered again: a link to a parent folder would repeat it forever.
fn collect_txts(dir: &Path, open: &mut Vec<PathBuf>, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        // macOS writes AppleDouble companions (`._song.txt`) when it copies
        // onto non-HFS media or through tar; they are metadata, not songs.
        if entry.file_name().to_string_lossy().starts_with("._") {
            continue;
        }
        let path = entry.path();
        // Only a link has to be followed to know what and where it is.
        let folder = match entry.file_type() {
            Ok(kind) if kind.is_dir() => open.last().map(|parent| parent.join(entry.file_name())),
            Ok(kind) if kind.is_symlink() && path.is_dir() => Some(real_path(&path)),
            _ => None,
        };
        if let Some(real) = folder {
            if !open.contains(&real) {
                open.push(real);
                collect_txts(&path, open, out);
                open.pop();
            }
        } else if is_txt(&path) {
            out.push(path);
        }
    }
}

fn is_txt(path: &Path) -> bool {
    let extension = path.extension();
    extension.is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
}

/// Scan `root` recursively for song folders (folders containing .txt).
///
/// Reading and parsing charts is independent work, so the folders are divided
/// among the processor cores. The result keeps the order of the folders.
pub fn scan_library(root: &Path) -> Library {
    let mut lib = Library::default();
    if !root.is_dir() {
        lib.errors
            .push(format!("library root not found: {}", root.display()));
        return lib;
    }

    let mut txts = Vec::new();
    collect_txts(root, &mut vec![real_path(root)], &mut txts);
    txts.sort();

    let mut by_folder: BTreeMap<PathBuf, Vec<PathBuf>> = BTreeMap::new();
    for txt in txts {
        if let Some(parent) = txt.parent() {
            by_folder.entry(parent.to_path_buf()).or_default().push(txt);
        }
    }

    let folders: Vec<_> = by_folder.into_iter().collect();
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_SCAN_THREADS);
    std::thread::scope(|scope| {
        let parts: Vec<_> = folders
            .chunks(folders.len().div_ceil(threads).max(1))
            .map(|part| {
                scope.spawn(move || {
                    let mut found = Library::default();
                    for (folder, txts) in part {
                        for kind in scan_folder(root, folder, txts) {
                            found.errors.extend(kind.message(folder));
                            found.songs.extend(kind.used);
                        }
                    }
                    found
                })
            })
            .collect();
        for part in parts {
            // A chart that breaks the parser must not hide the whole library.
            match part.join() {
                Ok(found) => {
                    lib.songs.extend(found.songs);
                    lib.errors.extend(found.errors);
                }
                Err(_) => lib.errors.push("part of the library is unreadable".into()),
            }
        }
    });
    lib
}

const MAX_SCAN_THREADS: usize = 8;

/// The solo charts and the duets of one folder, in this order.
fn scan_folder(root: &Path, folder: &Path, txts: &[PathBuf]) -> [Kind; 2] {
    let category = category(root, folder);
    let mut kinds = [Kind::default(), Kind::default()];
    for txt_path in candidates(folder, txts.to_vec()) {
        let (duet, chart) = read_chart(&txt_path, &category);
        // The folder may still have a song, so the message names the file.
        let chart = chart.map_err(|reason| format!("skipped {} ({reason})", txt_path.display()));
        kinds[usize::from(duet)].add(chart);
    }
    kinds
}

/// The solo charts or the duets of one folder. The first usable one is used.
#[derive(Default)]
struct Kind {
    used: Option<SongIndexEntry>,
    repeated: bool,
    problem: Option<String>,
}

impl Kind {
    fn add(&mut self, chart: Result<SongIndexEntry, String>) {
        match chart {
            Ok(song) => {
                self.repeated |= self.used.is_some();
                self.used.get_or_insert(song);
            }
            Err(problem) => {
                self.problem.get_or_insert(problem);
            }
        }
    }

    /// Why a chart of this kind is missing in the list. The kinds do not speak
    /// for each other: a duet does not replace a broken solo chart.
    fn message(&self, folder: &Path) -> Option<String> {
        let Some(song) = &self.used else {
            return self.problem.clone();
        };
        self.repeated.then(|| {
            let name = song.txt_path.file_name().and_then(|name| name.to_str());
            format!(
                "folder {} has multiple .txt files; using {}",
                folder.display(),
                name.unwrap_or("?")
            )
        })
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
    read_chart(txt_path, category).1
}

/// Which chart a scan takes from the folder of this one, if the folder has more
/// than one usable chart of its kind, solo or duet. The others do not get into
/// the list, and that can be this one.
pub fn chosen_of_its_kind(txt_path: &Path) -> Option<PathBuf> {
    let folder = txt_path.parent()?;
    let (duet, _) = read_chart(txt_path, "");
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
    let usable = |path: &PathBuf| matches!(read_chart(path, ""), (kind, Ok(_)) if kind == duet);
    let mut charts = candidates(folder, txts).into_iter().filter(usable);
    let first = charts.next()?;
    charts.next().map(|_| first)
}

/// Whether a chart is a duet, which is also known of one with a problem, and
/// its entry.
fn read_chart(txt_path: &Path, category: &str) -> (bool, Result<SongIndexEntry, String>) {
    match read_song(txt_path) {
        Ok(song) => (song.is_duet(), song_entry(song, txt_path, category)),
        Err(_) => (false, Err("unreadable file".to_string())),
    }
}

fn song_entry(song: Song, txt_path: &Path, category: &str) -> Result<SongIndexEntry, String> {
    let folder = txt_path.parent().unwrap_or(Path::new(""));
    let problems = validate(&song);
    if !problems.is_empty() {
        return Err(problems.join(", "));
    }
    let audio = resolve_name(folder, song.metadata.audio.as_ref());
    if let (Some(name), None) = (&song.metadata.audio, &audio) {
        return Err(format!("audio file missing: {name}"));
    }
    let lyrics = crate::search::SearchText::from_song(&song);
    let medley = rsing_format::medley::select(&song);
    let facts = crate::SongFacts::new(&song, changed(txt_path));
    let meta = song.metadata;
    Ok(SongIndexEntry {
        medley: medley.filter(|_| audio.is_some()),
        title: meta.title.clone(),
        lyrics,
        artist: meta.artist.clone(),
        txt_path: txt_path.to_path_buf(),
        folder: folder.to_path_buf(),
        category: category.to_string(),
        audio,
        video: resolve_name(folder, meta.video.as_ref()).or(meta.video.clone()),
        cover: resolve(folder, meta.cover.as_ref()),
        background: resolve(folder, meta.background.as_ref()),
        metadata: meta,
        facts,
    })
}

/// Last change of a file in seconds since 1970; zero when unknown.
fn changed(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|data| data.modified())
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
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
}
