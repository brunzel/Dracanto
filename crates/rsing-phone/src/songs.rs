//! The songs that guests can choose, and their sound for listening on the phone.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use crate::http::respond;

/// A song as the phones see it.
#[derive(Clone, Debug)]
pub struct Song {
    /// Stays the same as long as the chart does.
    pub id: String,
    pub title: String,
    pub artist: String,
    pub duet: bool,
    /// Has an excerpt that can be a part of a medley.
    pub medley: bool,
    /// Where listening begins, in seconds.
    pub preview: Option<f64>,
    pub audio: Option<PathBuf>,
}

#[derive(Default)]
pub struct Songs {
    /// The list as the pages read it.
    list: Vec<u8>,
    audio: HashMap<String, Option<PathBuf>>,
    medley: HashSet<String>,
}

/// The parts of a medley, or the only song. Guests wish for a medley as "id+id+id".
pub fn parts(wish: &str) -> impl Iterator<Item = &str> {
    wish.split('+')
}

/// Every medley has so many songs.
pub const MEDLEY_SONGS: usize = 5;

impl Songs {
    /// Of several copies of a song, the first one counts.
    pub fn new(songs: Vec<Song>) -> Self {
        let mut audio = HashMap::new();
        let mut list = Vec::new();
        let mut medley = HashSet::new();
        for song in songs {
            if song.id.is_empty() || audio.contains_key(&song.id) {
                continue;
            }
            list.push(serde_json::json!([
                song.id,
                song.title,
                song.artist,
                song.duet,
                song.preview,
                song.medley,
            ]));
            if song.medley {
                medley.insert(song.id.clone());
            }
            audio.insert(song.id, song.audio);
        }
        Self {
            list: serde_json::Value::Array(list).to_string().into_bytes(),
            audio,
            medley,
        }
    }

    pub fn list(&self) -> &[u8] {
        match self.list.as_slice() {
            [] => b"[]",
            list => list,
        }
    }

    /// Whether this can be sung: a song, or a medley without repetitions.
    pub fn has(&self, wish: &str) -> bool {
        let songs: Vec<_> = parts(wish).collect();
        match songs.as_slice() {
            [song] => self.audio.contains_key(*song),
            songs => {
                let different: HashSet<_> = songs.iter().collect();
                songs.len() == MEDLEY_SONGS
                    && different.len() == songs.len()
                    && songs.iter().all(|song| self.medley.contains(*song))
            }
        }
    }

    /// Only files of songs in the list ever leave the computer.
    pub fn audio(&self, id: &str) -> Option<PathBuf> {
        self.audio.get(id).cloned().flatten()
    }
}

/// The first and the last byte that a browser asks for. `None` for all of them.
fn range(header: Option<&str>, length: u64) -> Option<(u64, u64)> {
    let (first, last) = header?.strip_prefix("bytes=")?.split_once('-')?;
    let end = length.checked_sub(1)?;
    let range = match (first.parse::<u64>(), last.parse::<u64>()) {
        (Ok(first), Ok(last)) => (first, last.min(end)),
        (Ok(first), Err(_)) if last.is_empty() => (first, end),
        (Err(_), Ok(count)) if first.is_empty() => (length.saturating_sub(count), end),
        _ => return None,
    };
    (range.0 <= range.1).then_some(range)
}

/// Send a file, or the part of it that the browser wants: that is how it jumps.
pub fn send(stream: &mut impl Write, path: PathBuf, wanted: Option<&str>) -> io::Result<()> {
    let Ok(mut file) = File::open(&path) else {
        return respond(stream, "404 Not Found", "text/plain", b"not found");
    };
    let length = file.metadata()?.len();
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    let kind = match extension.as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a" | "aac") => "audio/mp4",
        Some("ogg" | "opus") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("flac") => "audio/flac",
        Some("mp4") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    };
    let part = range(wanted, length);
    let (first, last) = part.unwrap_or((0, length.saturating_sub(1)));
    let count = if length == 0 { 0 } else { last - first + 1 };
    let status = match part {
        Some(_) => format!("206 Partial Content\r\nContent-Range: bytes {first}-{last}/{length}"),
        None => "200 OK".to_string(),
    };
    write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {count}\r\n\
         Accept-Ranges: bytes\r\nCache-Control: no-store\r\n\
         X-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
    )?;
    file.seek(SeekFrom::Start(first))?;
    io::copy(&mut file.take(count), stream)?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browsers_get_the_part_they_ask_for() {
        assert_eq!(range(None, 10), None);
        assert_eq!(range(Some("bytes=0-1"), 10), Some((0, 1)));
        assert_eq!(range(Some("bytes=4-"), 10), Some((4, 9)));
        assert_eq!(range(Some("bytes=-3"), 10), Some((7, 9)));
        assert_eq!(range(Some("bytes=5-99"), 10), Some((5, 9)));
        for wrong in [
            "bytes=9-2",
            "bytes=10-",
            "bytes=a-b",
            "lines=1-2",
            "bytes=-",
        ] {
            assert_eq!(range(Some(wrong), 10), None, "{wrong}");
        }
        assert_eq!(range(Some("bytes=0-"), 0), None);

        let path = std::env::temp_dir().join(format!("rsing-song-{}.mp3", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let mut answer = Vec::new();
        send(&mut answer, path.clone(), Some("bytes=2-4")).unwrap();
        let answer = String::from_utf8(answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 206") && answer.ends_with("\r\n\r\n234"));
        assert!(answer.contains("Content-Range: bytes 2-4/10"), "{answer}");
        assert!(answer.contains("audio/mpeg"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn copies_of_a_song_and_songs_without_an_id_are_not_offered() {
        let song = |id: &str, title: &str| Song {
            id: id.into(),
            title: title.into(),
            artist: "A".into(),
            duet: false,
            medley: title != "z",
            preview: None,
            audio: Some(title.into()),
        };
        let songs = Songs::new(vec![song("1", "x"), song("1", "copy"), song("", "y")]);
        assert_eq!(songs.list(), br#"[["1","x","A",false,null,true]]"#);
        assert_eq!(songs.audio("1"), Some("x".into()));
        assert!(songs.has("1") && !songs.has(""));
        assert_eq!(songs.audio("../x"), None);
        assert_eq!(Songs::default().list(), b"[]");

        let titles = [
            ("1", "a"),
            ("2", "b"),
            ("3", "c"),
            ("4", "d"),
            ("5", "e"),
            ("6", "z"),
        ];
        let songs = Songs::new(titles.map(|(id, title)| song(id, title)).to_vec());
        assert!(songs.has("1+2+3+4+5") && songs.has("5+1+2+3+4") && songs.has("6"));
        for wrong in ["1+2+3+4+6", "1+1+2+3+4", "1+2", "+", "1+2+3+4+9"] {
            assert!(!songs.has(wrong), "{wrong}");
        }
    }
}
