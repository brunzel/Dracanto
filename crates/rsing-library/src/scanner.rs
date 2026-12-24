//! Recursive song folder scanner.
//!
//! Public interface: [`scan_library`], [`Library`], [`SongIndexEntry`].
//!
//! Skips and logs invalid/unparseable song folders rather than failing.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use rsing_format::{read_song, validate, SongMetadata};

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
        } else if path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("txt"))
        {
            out.push(path);
        }
    }
}

/// The path without links, or the given one where the system cannot tell.
fn real_path(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Read one chart. `Ok(None)` is a duet: gameplay consumes common lines only,
/// so duets stay out of the library.
fn read_chart(folder: &Path, txt_path: &Path) -> Result<Option<rsing_format::Song>, String> {
    let song = read_song(txt_path)
        .map_err(|_| format!("failed to parse {}: unreadable file", txt_path.display()))?;
    if song.is_duet() {
        return Ok(None);
    }
    let problems = validate(&song);
    if !problems.is_empty() {
        return Err(format!(
            "skipped {} ({})",
            folder.display(),
            problems.join(", ")
        ));
    }
    Ok(Some(song))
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
                        found
                            .songs
                            .extend(scan_folder(root, folder, txts, &mut found.errors));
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

/// The song of one folder, or the reason why it has none.
fn scan_folder(
    root: &Path,
    folder: &Path,
    txts: &[PathBuf],
    errors: &mut Vec<String>,
) -> Option<SongIndexEntry> {
    let mut problems = Vec::new();
    let chosen =
        candidates(folder, txts.to_vec())
            .into_iter()
            .find_map(|txt_path| match read_chart(folder, &txt_path) {
                Ok(song) => song.map(|song| (txt_path, song)),
                Err(problem) => {
                    problems.push(problem);
                    None
                }
            });
    let Some((txt_path, song)) = chosen else {
        errors.extend(problems.into_iter().next());
        return None;
    };
    if txts.len() > 1 {
        errors.push(format!(
            "folder {} has multiple .txt files; using {}",
            folder.display(),
            txt_path.file_name().and_then(|n| n.to_str()).unwrap_or("?")
        ));
    }

    let audio = resolve_name(folder, song.metadata.audio.as_ref());
    if song.metadata.audio.is_some() && audio.is_none() {
        errors.push(format!(
            "skipped {} (audio file missing: {})",
            folder.display(),
            song.metadata.audio.as_deref().unwrap_or("?")
        ));
        return None;
    }
    let lyrics = crate::search::SearchText::from_song(&song);
    let medley = rsing_format::medley::select(&song);
    let facts = crate::SongFacts::new(&song, changed(&txt_path));
    let meta = song.metadata;

    let rel = folder.strip_prefix(root).unwrap_or(folder);
    let parts: Vec<_> = rel.components().collect();
    let category = if parts.len() > 1 {
        parts[0].as_os_str().to_string_lossy().into_owned()
    } else {
        UNCATEGORIZED.to_string()
    };

    Some(SongIndexEntry {
        medley: medley.filter(|_| audio.is_some()),
        title: meta.title.clone(),
        lyrics,
        artist: meta.artist.clone(),
        txt_path,
        folder: folder.to_path_buf(),
        category,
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
