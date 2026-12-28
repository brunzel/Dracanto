//! The songs that guests can choose, the search in their lyrics, and sound and text for
//! listening on the phone.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;

use serde::Serialize;

use rsing_format::beat_to_ms;
use rsing_library::search::{fold, SearchText, SongQuery};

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
    /// The file with the notes, for the lines while listening.
    pub chart: PathBuf,
    pub lyrics: SearchText,
}

struct Files {
    audio: Option<PathBuf>,
    chart: PathBuf,
}

/// Folded, for the search.
struct Texts {
    id: String,
    title: String,
    artist: String,
    lyrics: SearchText,
}

#[derive(Default)]
pub struct Songs {
    /// The list as the pages read it.
    list: Vec<u8>,
    files: HashMap<String, Files>,
    medley: HashSet<String>,
    texts: Vec<Texts>,
}

/// A line of the lyrics.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Words {
    /// In the sound.
    pub start_ms: f64,
    pub text: String,
}

/// Songs with the text somewhere in their lyrics.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub count: usize,
    /// Ids of the first ones, and the words around the hit.
    pub songs: Vec<(String, String)>,
}

/// More songs do not help anybody on a small screen.
const MAX_FOUND: usize = 60;
/// Letters around the hit.
const AROUND: usize = 24;

/// The parts of a medley, or the only song. Guests wish for a medley as "id+id+id".
pub fn parts(wish: &str) -> impl Iterator<Item = &str> {
    wish.split('+')
}

/// Every medley has so many songs.
pub const MEDLEY_SONGS: usize = 5;

impl Songs {
    /// Of several copies of a song, the first one counts.
    pub fn new(songs: Vec<Song>) -> Self {
        let mut files = HashMap::new();
        let mut texts = Vec::new();
        let mut list = Vec::new();
        let mut medley = HashSet::new();
        for song in songs {
            if song.id.is_empty() || files.contains_key(&song.id) {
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
            texts.push(Texts {
                id: song.id.clone(),
                title: fold(&song.title),
                artist: fold(&song.artist),
                lyrics: song.lyrics,
            });
            let (audio, chart) = (song.audio, song.chart);
            files.insert(song.id, Files { audio, chart });
        }
        Self {
            list: serde_json::Value::Array(list).to_string().into_bytes(),
            files,
            medley,
            texts,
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
            [song] => self.files.contains_key(*song),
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
        self.files.get(id)?.audio.clone()
    }

    /// Songs with the typed text in their lyrics. The pages themselves find those with
    /// a matching title or artist.
    pub fn search(&self, typed: &str) -> Found {
        let query = SongQuery::new(typed.trim());
        let hits = self.texts.iter().filter(|song| {
            query.in_names(&song.title, &song.artist).is_none()
                && query.in_lyrics(&song.lyrics).is_some()
        });
        let mut found = Found::default();
        for song in hits {
            found.count += 1;
            if found.songs.len() < MAX_FOUND {
                let words = song.lyrics.excerpt(typed.trim(), AROUND);
                found
                    .songs
                    .push((song.id.clone(), words.unwrap_or_default()));
            }
        }
        found
    }

    /// The lyrics line by line, in the order of their times.
    pub fn lyrics(&self, id: &str) -> Vec<Words> {
        let song = self.files.get(id);
        let song = song.and_then(|files| rsing_format::read_song(&files.chart).ok());
        song.map(|song| lines(&song)).unwrap_or_default()
    }
}

fn lines(song: &rsing_format::Song) -> Vec<Words> {
    let (bpm, gap_ms) = (song.metadata.bpm, song.metadata.gap_ms as f64);
    let words = song.lines.iter().map(|line| Words {
        start_ms: beat_to_ms(line.start_beat(), bpm, gap_ms),
        text: line.lyric().trim().to_string(),
    });
    words
        .filter(|line| !line.text.is_empty() && line.start_ms.is_finite())
        .collect()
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
            chart: PathBuf::new(),
            lyrics: SearchText::new(format!("words about {title} and more")),
        };
        let songs = Songs::new(vec![song("1", "x"), song("1", "copy"), song("", "y")]);
        assert_eq!(songs.list(), br#"[["1","x","A",false,null,true]]"#);
        assert_eq!(songs.audio("1"), Some("x".into()));
        assert!(songs.has("1") && !songs.has(""));
        assert_eq!(songs.audio("../x"), None);
        assert_eq!(Songs::default().list(), b"[]");
        assert!(songs.lyrics("1").is_empty(), "the file is gone");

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
        let found = songs.search(" About Á ");
        assert_eq!(found.count, 1);
        assert_eq!(found.songs[0].0, "1");
        assert!(found.songs[0].1.contains("about a"), "{found:?}");
        assert_eq!(songs.search("words").songs.len(), 6);
        assert_eq!(songs.search("a").count, 0, "in every artist");
        assert_eq!(songs.search(" "), Found::default());
        for wrong in ["1+2+3+4+6", "1+1+2+3+4", "1+2", "+", "1+2+3+4+9"] {
            assert!(!songs.has(wrong), "{wrong}");
        }
    }

    #[test]
    fn lines_begin_with_their_first_note_in_the_sound() {
        let chart = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:60\n#GAP:1000\n\
                     : 0 2 0 One\n: 2 2 0  two\n- 6\n: 7 1 0 ~\n- 8\n: 8 2 0 Three\nE\n";
        let lines = lines(&rsing_format::parse_song(chart));
        let lines: Vec<_> = lines
            .iter()
            .map(|l| (l.start_ms, l.text.as_str()))
            .collect();
        assert_eq!(lines, [(1000.0, "One two"), (3000.0, "Three")]);
    }
}
