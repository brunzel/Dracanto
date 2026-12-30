//! Cost of the song list with a large invented library:
//! `cargo run --release -p rsing-ui --example song_list [songs]`

use std::time::Instant;

use rsing_library::{search::SearchText, GroupBy, NewPlaces, SongIndexEntry, SongSort};
use rsing_ui::{ListContext, SongSelectState};

const LANGUAGES: [&str; 5] = ["English", "German", "Deutsch", "Español", "日本語"];
const GENRES: [&str; 6] = ["Pop", "Rock", "Hip-Hop", "R&B", "Schlager", "Soundtrack"];

/// Every song has 260 words of lyrics and the usual facts, every artist two or three songs.
fn library(count: usize) -> Vec<SongIndexEntry> {
    (0..count)
        .map(|i| {
            let words = (0..260)
                .map(|k| format!("la{} ", (i * 31 + k * 7) % 997))
                .collect::<String>();
            let metadata = rsing_format::SongMetadata {
                year: Some(1955 + (i / 30 % 70) as i64),
                language: vec![LANGUAGES[i % 5].into()],
                genre: vec![GENRES[i % 6].into(), GENRES[i / 7 % 6].into()],
                edition: vec![format!("Invented Hits {}", i % 40)],
                tags: vec!["Party".into(), format!("Mood {}", i % 9)],
                ..Default::default()
            };
            SongIndexEntry {
                medley: None,
                title: format!("Song {i:05}"),
                lyrics: SearchText::new(words),
                artist: format!("{} Band {}", (b'A' + (i % 26) as u8) as char, i / 60),
                txt_path: format!("/library/{i}/song.txt").into(),
                folder: format!("/library/{i}").into(),
                metadata,
                category: format!("Folder {}", i % 6),
                audio: None,
                video: None,
                cover: None,
                background: None,
                facts: Default::default(),
            }
        })
        .collect()
}

/// The shortest of some runs in milliseconds: other programs only make it longer.
fn shortest(runs: usize, mut work: impl FnMut()) -> f64 {
    let run = |_| {
        let start = Instant::now();
        work();
        start.elapsed().as_secs_f64() * 1000.0
    };
    (0..runs).map(run).fold(f64::MAX, f64::min)
}

fn main() {
    let count = std::env::args().nth(1).and_then(|count| count.parse().ok());
    let songs = library(count.unwrap_or(20_000));
    println!("{} songs", songs.len());
    let new = shortest(5, || drop(SongSelectState::new(&songs)));
    println!("open: {new:.1} ms");
    let mut state = SongSelectState::new(&songs);
    let favourites = Default::default();
    let context = ListContext {
        favourites: &favourites,
        history: None,
        level: 0,
        now: 0,
    };
    for by in [GroupBy::Genre, GroupBy::Artist] {
        let time = shortest(5, || state.set_grouping(by, &songs));
        println!("group by {}: {time:.1} ms", by.code());
    }
    println!("{} groups", state.groups().len());
    let enter = shortest(5, || state.refresh(&songs, &context));
    println!("enter: {enter:.1} ms");
    let next = shortest(50, || state.move_category(1, &songs));
    println!("next group: {next:.3} ms");
    let letter = shortest(26, || state.jump_category(1, &songs));
    println!("next letter: {letter:.3} ms");
    let again = shortest(5, || {
        let places = NewPlaces::new(&songs, &songs);
        state.follow(&songs, |song| places.of(song));
        state.refresh(&songs, &context);
    });
    println!("take over the songs again: {again:.1} ms");

    for sort in [SongSort::Artist, SongSort::Title] {
        state.set_sort(sort, &songs);
        println!("typed letter by letter, by {}:", sort.code());
        for typed in [
            "song 1",
            "deutsch 80er rock",
            "band 1984",
            "pop 1990-1999",
            "la99 party",
            "la9 la8 la7",
            "qqq qqq",
        ] {
            let ends = typed.char_indices().map(|(at, c)| at + c.len_utf8());
            let mut times: Vec<_> = ends.map(|end| (&typed[..end], f64::MAX)).collect();
            for _ in 0..5 {
                state.set_filter(String::new(), &songs);
                for (text, time) in &mut times {
                    *time = time.min(shortest(1, || state.set_filter((*text).into(), &songs)));
                }
            }
            let slowest = times.into_iter().max_by(|a, b| a.1.total_cmp(&b.1));
            let hits = state.search_hits().unwrap_or(0);
            let (at, time) = slowest.unwrap_or_default();
            println!("  {typed:<18} {hits:>6} hits, at most {time:>5.1} ms (at \"{at}\")");
        }
    }
    let frame = shortest(200, || {
        // What one frame asks for: the selection three times, the list twice.
        for _ in 0..3 {
            std::hint::black_box(state.selected(&songs));
        }
        for _ in 0..2 {
            std::hint::black_box(state.visible_indices().len());
        }
    });
    println!("frame: {frame:.6} ms");
}
