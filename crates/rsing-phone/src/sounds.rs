//! Small copies of songs whose own file is a bad one for a phone.
//!
//! A phone loads a song as a whole, and then jumps to the middle. FLAC is ten times as
//! large as it has to be, and usually has no table that says where a moment is: Safari
//! guesses, and is seconds beside the notes.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

/// Makes a small M4A of a file. The game brings it along, because it needs FFmpeg.
pub type Shrink = fn(&Path) -> Option<Vec<u8>>;

pub const KIND: &str = "audio/mp4";
/// Copies that stay in memory, each with about four megabytes.
const KEPT: usize = 8;

type Small = Option<Arc<Vec<u8>>>;

#[derive(Default)]
pub struct Sounds {
    shrink: OnceLock<Shrink>,
    /// The last one that was asked for stands at the end. `None` for a file that could not
    /// be read; it is not tried again at once.
    kept: Mutex<VecDeque<(PathBuf, Small)>>,
}

impl Sounds {
    pub fn set(&self, shrink: Shrink) {
        let _ = self.shrink.set(shrink);
    }

    /// `None` if the phone gets the file itself. The copies are made one after the other,
    /// however many phones ask at once: the game needs the processor and the memory.
    pub fn get(&self, path: &Path) -> Small {
        let shrink = self.shrink.get()?;
        if suits_phones(path) {
            return None;
        }
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        let known = kept.iter().position(|(of, _)| of == path);
        let known = known.and_then(|at| kept.remove(at));
        let (path, small) =
            known.unwrap_or_else(|| (path.to_path_buf(), shrink(path).map(Arc::new)));
        if kept.len() >= KEPT {
            kept.pop_front();
        }
        kept.push_back((path, small.clone()));
        small
    }
}

/// Small, known to every browser, and with a place for every moment.
fn suits_phones(path: &Path) -> bool {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    matches!(extension.as_deref(), Some("mp3" | "m4a"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn only_unsuitable_files_get_a_copy_and_the_last_ones_are_kept() {
        static MADE: AtomicUsize = AtomicUsize::new(0);
        let sounds = Sounds::default();
        assert_eq!(sounds.get(Path::new("a.flac")), None, "nobody can make one");
        sounds.set(|path| {
            MADE.fetch_add(1, Ordering::Relaxed);
            (path != Path::new("broken.wav")).then(|| path.to_string_lossy().into_owned().into())
        });
        for own in ["a.mp3", "a.MP3", "a.m4a"] {
            assert_eq!(sounds.get(Path::new(own)), None);
        }
        assert_eq!(MADE.load(Ordering::Relaxed), 0);
        for _ in 0..2 {
            assert_eq!(**sounds.get(Path::new("a.FLAC")).unwrap(), *b"a.FLAC");
            assert_eq!(sounds.get(Path::new("broken.wav")), None);
        }
        assert_eq!(MADE.load(Ordering::Relaxed), 2);
        // The first one is asked for all the time, so another one gives way.
        for index in 0..KEPT {
            sounds.get(Path::new(&format!("{index}.ogg")));
            sounds.get(Path::new("a.FLAC"));
        }
        assert_eq!(MADE.load(Ordering::Relaxed), 2 + KEPT);
        assert_eq!(sounds.kept.lock().unwrap().len(), KEPT);
    }
}
