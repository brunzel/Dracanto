//! Cost of the song list with a large synthetic library.

use rsing_library::{search::SearchText, SongIndexEntry};
use rsing_ui::SongSelectState;
use std::time::Instant;

fn library(count: usize) -> Vec<SongIndexEntry> {
    (0..count)
        .map(|i| {
            let words = |seed: usize| {
                (0..260)
                    .map(|k| format!("la{} ", (i * 31 + k * seed) % 997))
                    .collect::<String>()
            };
            SongIndexEntry {
                medley: None,
                title: format!("Song {i:05}"),
                lyrics: SearchText::new(words(7)),
                artist: format!("Artist {}", i % 700),
                txt_path: format!("/library/{i}/song.txt").into(),
                folder: format!("/library/{i}").into(),
                metadata: Default::default(),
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

/// `cargo test --release -p rsing-ui --test song_list -- --ignored --nocapture`
#[test]
#[ignore = "manual measurement"]
fn measure_song_list_per_frame() {
    let songs = library(5000);
    let start = Instant::now();
    let mut state = SongSelectState::new(&songs);
    println!("open: {:.1} ms", start.elapsed().as_secs_f64() * 1000.0);
    for (name, filter) in [
        ("folder", ""),
        ("search with hits", "la99"),
        ("search without hits", "qqq"),
    ] {
        let start = Instant::now();
        state.set_filter(filter.into(), &songs);
        let typed = start.elapsed().as_secs_f64() * 1000.0;
        let start = Instant::now();
        let mut sum = 0;
        for _ in 0..200 {
            // What one frame asks for: the selection three times, the list twice.
            for _ in 0..3 {
                sum += state.selected(&songs).unwrap_or(0);
            }
            for _ in 0..2 {
                sum += state.visible_indices().len();
            }
        }
        println!(
            "{name}: {:.6} ms per frame, {typed:.1} ms per typed letter ({sum})",
            start.elapsed().as_secs_f64() * 1000.0 / 200.0
        );
    }
}
