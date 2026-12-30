//! The songs that somebody chose for a medley.

use std::collections::HashMap;
use std::ops::Range;

use rsing_library::search::fold;
use rsing_library::SongIndexEntry;

use crate::song_list::suits_medley;

pub const QUEUE_LIMIT: usize = 90;
/// Rows of the queue beside the song list, and how many of them are songs if
/// the queue is longer.
pub const QUEUE_ROWS: usize = 10;
const PAGE: usize = QUEUE_ROWS - 1;

/// Those of `songs` that a medley can use, each of them once.
pub fn medley_songs(
    songs: impl IntoIterator<Item = usize>,
    library: &[SongIndexEntry],
    tagged_only: bool,
) -> Vec<usize> {
    let mut found = Vec::new();
    for index in songs {
        let suits = library
            .get(index)
            .is_some_and(|song| suits_medley(song, tagged_only));
        if suits && !found.contains(&index) {
            found.push(index);
            if found.len() == QUEUE_LIMIT {
                break;
            }
        }
    }
    found
}

/// Put songs at the end of the queue as far as there is room. Returns how many
/// are new.
pub fn add_to_queue(queue: &mut Vec<usize>, songs: &[usize]) -> usize {
    let before = queue.len();
    for &index in songs {
        if queue.len() < QUEUE_LIMIT && !queue.contains(&index) {
            queue.push(index);
        }
    }
    queue.len() - before
}

/// The same songs in this order as far as possible, but no two of one artist
/// directly behind each other. If one artist has more than half of them, that
/// happens as seldom as it can.
pub fn artists_apart(mut songs: Vec<usize>, library: &[SongIndexEntry]) -> Vec<usize> {
    let artist = |song: usize| fold(library.get(song).map_or("", |song| &song.artist));
    let mut names: HashMap<usize, String> = HashMap::new();
    let mut left: HashMap<String, usize> = HashMap::new();
    for &song in &songs {
        let name = names.entry(song).or_insert_with(|| artist(song));
        *left.entry(name.clone()).or_default() += 1;
    }
    let mut ordered: Vec<usize> = Vec::with_capacity(songs.len());
    while !songs.is_empty() {
        let last = ordered.last().map(|song| &names[song]);
        let others = |song: &usize| Some(&names[song]) != last;
        // Whoever has more than half of the rest has to come at every turn.
        let pressing = |song: &usize| others(song) && 2 * left[&names[song]] > songs.len();
        let next = songs.iter().position(pressing);
        let next = next.or_else(|| songs.iter().position(others));
        let song = songs.remove(next.unwrap_or(0));
        if let Some(count) = left.get_mut(&names[&song]) {
            *count -= 1;
        }
        ordered.push(song);
    }
    ordered
}

/// The part of the queue that is in view. Without a chosen `top` it is the end,
/// where new songs appear.
pub fn queue_window(count: usize, top: Option<usize>) -> Range<usize> {
    if count <= QUEUE_ROWS {
        return 0..count;
    }
    let last = count - PAGE;
    let start = top.map_or(last, |top| top.min(last));
    start..start + PAGE
}

/// The next view up or down; `None` is the end of the queue again.
pub fn turn_queue(count: usize, top: Option<usize>, pages: i32) -> Option<usize> {
    let window = queue_window(count, top);
    let to = window.start as i64 + i64::from(pages) * PAGE as i64;
    let to = to.max(0) as usize;
    (to + PAGE < count).then_some(to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::medley::Medley;

    fn library(count: usize) -> Vec<SongIndexEntry> {
        let song = |i: usize| SongIndexEntry {
            medley: (!i.is_multiple_of(3)).then_some(Medley {
                start_beat: 0.0,
                end_beat: 16.0,
                automatic: i % 3 == 1,
            }),
            title: format!("Song {i}"),
            lyrics: Default::default(),
            artist: "Test".into(),
            txt_path: format!("{i}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        };
        (0..count).map(song).collect()
    }

    #[test]
    fn a_medley_takes_the_songs_that_suit_it() {
        let library = library(300);
        let list = [5, 4, 3, 4, 2, 999];
        assert_eq!(medley_songs(list, &library, false), [5, 4, 2]);
        assert_eq!(medley_songs(list, &library, true), [5, 2]);
        assert_eq!(medley_songs(0..300, &library, false).len(), QUEUE_LIMIT);
        assert_eq!(medley_songs(0..300, &library, true).len(), QUEUE_LIMIT);
        assert!(medley_songs([0, 3], &library, false).is_empty());
    }

    #[test]
    fn the_queue_has_an_end_and_no_song_twice() {
        let mut queue = vec![7];
        assert_eq!(add_to_queue(&mut queue, &[1, 7, 2, 1]), 2);
        assert_eq!(queue, [7, 1, 2]);
        let many: Vec<usize> = (100..300).collect();
        assert_eq!(add_to_queue(&mut queue, &many), QUEUE_LIMIT - 3);
        assert_eq!(add_to_queue(&mut queue, &many), 0);
    }

    #[test]
    fn artists_do_not_follow_themselves_and_no_song_is_lost() {
        let mut rng = crate::rng::Lcg(7);
        for round in 0..400 {
            let count = 1 + round % 30;
            let mut library = library(count);
            for song in &mut library {
                let name = ["Ann", "ann", "Ben", "Cleo", "Dan"][rng.below(1 + round % 5)];
                song.artist = name.into();
            }
            let mut songs: Vec<usize> = (0..count).collect();
            for at in (1..count).rev() {
                songs.swap(at, rng.below(at + 1));
            }
            let ordered = artists_apart(songs.clone(), &library);
            let artist = |song: &usize| library[*song].artist.to_lowercase();
            let pairs = ordered.windows(2);
            let together = pairs.filter(|p| artist(&p[0]) == artist(&p[1])).count();
            let of = |name: &str| songs.iter().filter(|s| artist(s) == name).count();
            let most = ["ann", "ben", "cleo", "dan"].map(of).into_iter().max();
            // The others separate one song more than there are of them.
            let needed = (2 * most.unwrap()).saturating_sub(count + 1);
            assert_eq!(together, needed, "{ordered:?}");
            let sorted = |mut songs: Vec<usize>| {
                songs.sort_unstable();
                songs
            };
            assert_eq!(sorted(ordered), sorted(songs));
        }
        assert!(artists_apart(Vec::new(), &[]).is_empty());
        // Songs of different artists keep their order.
        let mut library = library(4);
        for (song, name) in library.iter_mut().zip(["A", "B", "C", "D"]) {
            song.artist = name.into();
        }
        assert_eq!(artists_apart(vec![2, 0, 3, 1], &library), [2, 0, 3, 1]);
    }

    #[test]
    fn a_long_queue_is_turned_page_by_page() {
        assert_eq!(queue_window(10, None), 0..10);
        assert_eq!(queue_window(10, Some(4)), 0..10);
        assert_eq!(queue_window(25, None), 16..25);
        let mut top = None;
        let mut starts = Vec::new();
        for pages in [-1, -1, -1, 1, 1] {
            top = turn_queue(25, top, pages);
            starts.push(queue_window(25, top).start);
        }
        assert_eq!((starts, top), (vec![7, 0, 0, 9, 16], None));
        // Songs were removed.
        assert_eq!(queue_window(12, Some(20)), 3..12);
    }
}
