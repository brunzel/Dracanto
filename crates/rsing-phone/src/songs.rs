//! The songs that guests can choose, the shelves to browse, the search in their lyrics,
//! and sound, video, text and notes for the preview on the phone.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::time::Duration;

use serde::Serialize;

use rsing_format::{beat_to_ms, SongMetadata};
use rsing_library::saved_contests::SavedSong;
use rsing_library::search::{fold, song_year, FactWords, Hit, SearchText, SongQuery};

use crate::covers::Covers;
use crate::http::respond;

/// A song as the phones see it.
#[derive(Clone, Debug, Default)]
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
    pub video: Option<PathBuf>,
    pub cover: Option<PathBuf>,
    /// The video is so many seconds ahead of the sound.
    pub video_gap: f64,
    /// The file with the notes, for the preview.
    pub chart: PathBuf,
    pub lyrics: SearchText,
    /// The search knows its facts: year, language, genre, edition and tags.
    pub metadata: SongMetadata,
    pub length_ms: f64,
    /// The best result at the difficulty of the game.
    pub best: Option<i64>,
}

/// Songs that belong together: a folder, a genre, a playlist.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Shelf {
    /// What the library is grouped by, as in the settings. Empty for the shelves that
    /// are always there.
    pub by: String,
    /// Which one of these it is: "favourites", "playlist" and so on.
    pub kind: String,
    /// Empty if the songs do not say it.
    pub label: String,
    /// Ids, in the order of the shelf.
    pub songs: Vec<String>,
}

/// The shelves, and what the game itself shows first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shelves {
    pub all: Vec<Shelf>,
    pub by: String,
    pub sort: String,
}

struct Files {
    /// Its names, which find the song again if its chart changes.
    names: SavedSong,
    audio: Option<PathBuf>,
    video: Option<PathBuf>,
    cover: Option<PathBuf>,
    chart: PathBuf,
}

/// For the search. The names are folded.
struct Texts {
    id: String,
    title: String,
    artist: String,
    facts: FactWords,
    metadata: SongMetadata,
    lyrics: SearchText,
}

#[derive(Default)]
pub struct Songs {
    /// The list as the pages read it.
    list: Vec<u8>,
    files: HashMap<String, Files>,
    medley: HashSet<String>,
    texts: Vec<Texts>,
    covers: Covers,
}

/// A line of the lyrics with its notes.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Words {
    /// In the sound.
    pub start_ms: f64,
    pub text: String,
    pub notes: Vec<Bar>,
}

/// Start and length in milliseconds, pitch, sign in the chart, and syllable with the
/// space before it.
type Bar = (f64, f64, i32, char, String);

/// Songs that only the computer finds.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Found {
    pub count: usize,
    /// Ids of the best ones, and why: the facts and the words of the lyrics that were found.
    pub songs: Vec<(String, String)>,
}

/// More songs do not help anybody on a small screen.
const MAX_FOUND: usize = 60;

/// The parts of a medley, or the only song. Guests wish for a medley as "id+id+id".
pub fn parts(wish: &str) -> impl Iterator<Item = &str> {
    wish.split('+')
}

/// Every medley has so many songs.
pub const MEDLEY_SONGS: usize = 5;

impl Songs {
    /// Of several copies of a song, the first one counts.
    pub fn new(songs: Vec<Song>, shelves: Shelves) -> Self {
        let mut files = HashMap::new();
        let mut places = HashMap::new();
        let mut texts = Vec::new();
        let mut list = Vec::new();
        let mut medley = HashSet::new();
        for song in songs {
            if song.id.is_empty() || files.contains_key(&song.id) {
                continue;
            }
            places.insert(song.id.clone(), list.len());
            let video = song
                .video
                .filter(|path| kind_of(path).starts_with("video/"));
            list.push(serde_json::json!([
                song.id,
                song.title,
                song.artist,
                song.duet,
                song.preview,
                song.medley,
                song_year(&song.metadata),
                song.length_ms.round(),
                song.best,
                video.as_ref().map(|_| song.video_gap),
                song.cover.is_some(),
            ]));
            if song.medley {
                medley.insert(song.id.clone());
            }
            texts.push(Texts {
                id: song.id.clone(),
                title: fold(&song.title),
                artist: fold(&song.artist),
                facts: FactWords::new(&song.metadata),
                metadata: song.metadata,
                lyrics: song.lyrics,
            });
            let (audio, cover, chart) = (song.audio, song.cover, song.chart);
            let names = SavedSong {
                key: song.id.clone(),
                artist: song.artist,
                title: song.title,
            };
            files.insert(
                song.id,
                Files {
                    names,
                    audio,
                    video,
                    cover,
                    chart,
                },
            );
        }
        let all = shelves.all.into_iter().filter_map(|shelf| {
            let songs = shelf.songs.iter().filter_map(|id| places.get(id));
            let songs: Vec<_> = songs.collect();
            let some = !songs.is_empty();
            some.then(|| serde_json::json!([shelf.by, shelf.kind, shelf.label, songs]))
        });
        let list = serde_json::json!({
            "songs": list,
            "shelves": all.collect::<Vec<_>>(),
            "by": shelves.by,
            "sort": shelves.sort,
        });
        Self {
            list: list.to_string().into_bytes(),
            files,
            medley,
            texts,
            covers: Covers::default(),
        }
    }

    pub fn list(&self) -> &[u8] {
        match self.list.as_slice() {
            [] => br#"{"songs":[],"shelves":[],"by":"","sort":""}"#,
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

    /// The songs of a wish, as they are written down for another day.
    pub fn saved(&self, wish: &str) -> Vec<SavedSong> {
        let song = |id| Some(self.files.get(id)?.names.clone());
        parts(wish).filter_map(song).collect()
    }

    /// Only files of songs in the list ever leave the computer.
    pub fn audio(&self, id: &str) -> Option<PathBuf> {
        self.files.get(id)?.audio.clone()
    }

    pub fn video(&self, id: &str) -> Option<PathBuf> {
        self.files.get(id)?.video.clone()
    }

    /// The small cover as a JPEG.
    pub fn cover(&self, id: &str, sings: bool) -> Option<std::sync::Arc<Vec<u8>>> {
        let path = self.files.get(id)?.cover.as_ref()?;
        self.covers.get(id, path, sings)
    }

    /// Songs that are found by more than their title and artist, in the order of the game.
    /// The pages themselves find those with a matching name.
    pub fn search(&self, typed: &str) -> Found {
        let query = SongQuery::new(typed.trim());
        let hits = self.texts.iter().filter_map(|song| {
            let hit = query.find(&song.title, &song.artist, &song.facts, Some(&song.lyrics))?;
            (hit > Hit::Words).then_some((hit, song))
        });
        let mut hits: Vec<_> = hits.collect();
        hits.sort_by_key(|(hit, _)| *hit);
        let found = |(_, song): &(Hit, &Texts)| (song.id.clone(), self.reasons(&query, song));
        Found {
            count: hits.len(),
            songs: hits.iter().take(MAX_FOUND).map(found).collect(),
        }
    }

    /// What was found in this song, in one line.
    fn reasons(&self, query: &SongQuery, song: &Texts) -> String {
        let names = &self.files[&song.id].names;
        let lyrics = Some(&song.lyrics);
        let found = query.reasons(&names.title, &names.artist, &song.metadata, lyrics);
        let facts = found.facts.into_iter().map(|fact| fact.value);
        let words = found.lyrics.map(|(words, _)| words);
        facts.chain(words).collect::<Vec<_>>().join(" · ")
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
    let at = |beat: f64| beat_to_ms(beat, bpm, gap_ms);
    let bar = |note: &rsing_format::Note| -> Bar {
        let (start, end) = (at(note.start_beat), at(note.end_beat()));
        let sign = note.note_type.symbol().chars().next().unwrap_or(':');
        let space = if note.space_before { " " } else { "" };
        let text = if note.is_melisma() { "" } else { &note.text };
        (
            start,
            end - start,
            note.pitch,
            sign,
            format!("{space}{text}"),
        )
    };
    let words = song.lines.iter().map(|line| Words {
        start_ms: at(line.start_beat()),
        text: line.lyric().trim().to_string(),
        notes: line.notes.iter().map(bar).collect(),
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

/// What a browser has to know about a file.
fn kind_of(path: &std::path::Path) -> &'static str {
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    match extension.as_deref() {
        Some("mp3") => "audio/mpeg",
        Some("m4a" | "aac") => "audio/mp4",
        Some("ogg" | "opus") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("flac") => "audio/flac",
        Some("mp4" | "m4v") => "video/mp4",
        Some("webm") => "video/webm",
        _ => "application/octet-stream",
    }
}

/// While somebody sings, a transfer rests so long after each part: the pitches of the
/// other phones come over the same radio.
const REST: Duration = Duration::from_millis(60);
const PART: u64 = 64 * 1024;

/// Send a file, or the part of it that the browser wants: that is how it jumps.
pub fn send(
    stream: &mut impl Write,
    path: PathBuf,
    wanted: Option<&str>,
    sings: impl Fn() -> bool,
) -> io::Result<()> {
    let Ok(file) = File::open(&path) else {
        return respond(stream, "404 Not Found", "text/plain", b"not found");
    };
    let length = file.metadata()?.len();
    send_part(stream, file, length, kind_of(&path), wanted, sings)
}

/// The same with the small copy of a song.
pub fn send_copy(
    stream: &mut impl Write,
    copy: &[u8],
    wanted: Option<&str>,
    sings: impl Fn() -> bool,
) -> io::Result<()> {
    let length = copy.len() as u64;
    let kind = crate::sounds::KIND;
    send_part(stream, Cursor::new(copy), length, kind, wanted, sings)
}

fn send_part(
    stream: &mut impl Write,
    mut file: impl Read + Seek,
    length: u64,
    kind: &str,
    wanted: Option<&str>,
    sings: impl Fn() -> bool,
) -> io::Result<()> {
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
    let mut file = file.take(count);
    while io::copy(&mut (&mut file).take(PART), stream)? > 0 {
        if file.limit() > 0 && sings() {
            std::thread::sleep(REST);
        }
    }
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
        send(&mut answer, path.clone(), Some("bytes=2-4"), || true).unwrap();
        let answer = String::from_utf8(answer).unwrap();
        assert!(answer.starts_with("HTTP/1.1 206") && answer.ends_with("\r\n\r\n234"));
        assert!(answer.contains("Content-Range: bytes 2-4/10"), "{answer}");
        assert!(answer.contains("audio/mpeg"));
        let mut answer = Vec::new();
        send_copy(&mut answer, b"0123456789", Some("bytes=7-"), || false).unwrap();
        let answer = String::from_utf8(answer).unwrap();
        assert!(answer.contains("Content-Range: bytes 7-9/10"), "{answer}");
        assert!(answer.contains("audio/mp4") && answer.ends_with("\r\n\r\n789"));
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn copies_of_a_song_and_songs_without_an_id_are_not_offered() {
        let song = |id: &str, title: &str| Song {
            id: id.into(),
            title: title.into(),
            artist: "A".into(),
            medley: title != "z",
            audio: Some(title.into()),
            lyrics: SearchText::new(format!("words about {title} and more")),
            ..Default::default()
        };
        let songs = Songs::new(
            vec![song("1", "x"), song("1", "copy"), song("", "y")],
            Shelves::default(),
        );
        let list: serde_json::Value = serde_json::from_slice(songs.list()).unwrap();
        let only =
            serde_json::json!([["1", "x", "A", false, null, true, null, 0.0, null, null, false]]);
        assert_eq!(list["songs"], only);
        assert_eq!(songs.audio("1"), Some("x".into()));
        assert!(songs.has("1") && !songs.has(""));
        assert_eq!(songs.audio("../x"), None);
        let nothing = Songs::new(Vec::new(), Shelves::default());
        let read = |list| serde_json::from_slice::<serde_json::Value>(list).unwrap();
        assert_eq!(read(Songs::default().list()), read(nothing.list()));
        assert!(songs.lyrics("1").is_empty(), "the file is gone");

        let titles = [
            ("1", "a"),
            ("2", "b"),
            ("3", "c"),
            ("4", "d"),
            ("5", "e"),
            ("6", "z"),
        ];
        let titles = titles.map(|(id, title)| song(id, title)).to_vec();
        let songs = Songs::new(titles, Shelves::default());
        assert!(songs.has("1+2+3+4+5") && songs.has("5+1+2+3+4") && songs.has("6"));
        // The others have one word in their lyrics and the other one in their artist.
        let found = songs.search(" About Á ");
        assert_eq!(found.count, 6);
        assert_eq!(found.songs[0].0, "1");
        assert!(found.songs[0].1.contains("about a"), "{found:?}");
        assert_eq!(songs.search("words").songs.len(), 6);
        assert_eq!(songs.search("a").count, 0, "in every artist");
        assert_eq!(songs.search(" "), Found::default());
        for wrong in ["1+2+3+4+6", "1+1+2+3+4", "1+2", "+", "1+2+3+4+9"] {
            assert!(!songs.has(wrong), "{wrong}");
        }
    }

    /// The same words find the same songs as in the game, and say why.
    #[test]
    fn songs_are_found_by_their_facts_and_by_words_from_everywhere() {
        let song = |id: &str, year: i64, language: &str, genre: &str| Song {
            id: id.into(),
            title: format!("Harbor {id}"),
            artist: "The Synthetics".into(),
            metadata: SongMetadata {
                year: Some(year),
                language: vec![language.into()],
                genre: vec![genre.into()],
                ..Default::default()
            },
            lyrics: SearchText::new("snow is falling on the pier".into()),
            ..Default::default()
        };
        let songs = vec![
            song("a", 1984, "German", "Rock"),
            song("b", 1991, "English", "Pop"),
            song("c", 0, "English", "Rock"),
        ];
        let songs = Songs::new(songs, Shelves::default());
        let list: serde_json::Value = serde_json::from_slice(songs.list()).unwrap();
        assert_eq!(list["songs"][0][6], 1984);
        assert!(list["songs"][2][6].is_null(), "no year at all");
        for (typed, found) in [
            ("deutsch 80er", &[("a", "1984 · German")][..]),
            ("rock", &[("a", "Rock"), ("c", "Rock")]),
            ("harbor 1991", &[("b", "1991")]),
            // The game finds it by its names, and so does the page.
            ("synthetics - harbor", &[]),
            (
                "pop snow",
                &[("b", "Pop · ... snow is falling on the pier ...")],
            ),
            ("polka", &[]),
        ] {
            let songs = songs.search(typed);
            let these: Vec<_> = songs
                .songs
                .iter()
                .map(|(id, why)| (&**id, &**why))
                .collect();
            assert_eq!(these, found, "{typed}");
            assert_eq!(songs.count, found.len());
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

    #[test]
    fn the_preview_has_the_notes_with_their_syllables() {
        let chart = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:60\n#GAP:1000\n\
                     : 0 2 5 One\n* 2 2 -3  two\nF 4 4 0 ~\nE\n";
        let lines = lines(&rsing_format::parse_song(chart));
        let bars = [
            (1000.0, 500.0, 5, ':', "One".to_string()),
            (1500.0, 500.0, -3, '*', " two".to_string()),
            (2000.0, 1000.0, 0, 'F', String::new()),
        ];
        assert_eq!(lines[0].notes, bars);
    }

    #[test]
    fn shelves_have_only_songs_of_the_list_and_browsers_only_videos_they_know() {
        let song = |id: &str, video: &str| Song {
            id: id.into(),
            video: Some(video.into()),
            video_gap: 1.5,
            ..Default::default()
        };
        let shelf = |label: &str, songs: &[&str]| Shelf {
            kind: "playlist".into(),
            label: label.into(),
            songs: songs.iter().map(|id| id.to_string()).collect(),
            ..Default::default()
        };
        let shelves = Shelves {
            all: vec![shelf("Party", &["b", "gone", "a"]), shelf("Old", &["gone"])],
            by: "folder".into(),
            sort: "year".into(),
        };
        let songs = Songs::new(vec![song("a", "a.MP4"), song("b", "b.avi")], shelves);
        let list: serde_json::Value = serde_json::from_slice(songs.list()).unwrap();
        let party = serde_json::json!([["", "playlist", "Party", [1, 0]]]);
        assert_eq!(list["shelves"], party, "in the order of the player");
        assert_eq!(
            (&list["by"], &list["sort"]),
            (&"folder".into(), &"year".into())
        );
        assert_eq!(list["songs"][0][9], 1.5);
        assert!(list["songs"][1][9].is_null() && songs.video("b").is_none());
        assert_eq!(songs.video("a"), Some("a.MP4".into()));
    }
}
