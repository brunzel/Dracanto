//! Statistics pages about the songs themselves. They are made from the library
//! in memory, because the database only knows songs that somebody has sung.

use std::cmp::Ordering;

use super::{Cell, Page, Query, Row, SongHistory, View, PAGE_SIZE};
use crate::search::fold;
use crate::SongIndexEntry;

impl View {
    /// Made by [`library_page`] and not by the database.
    pub fn of_library(self) -> bool {
        matches!(self, View::NeverSung | View::WithVideo)
    }
}

/// One page of the songs that nobody has sung to the end, or of those with a
/// video. Search and category narrow the list; the other filters are about
/// performances and mean nothing here.
pub fn library_page(songs: &[SongIndexEntry], history: &SongHistory, q: &Query) -> Page {
    let video = q.view == View::WithVideo;
    let headers = match video {
        true => vec!["Song", "Artist", "Category", "Length", "Played"],
        false => vec!["Song", "Artist", "Category", "Length"],
    };
    let plays = |song: &SongIndexEntry| history.get(&song.facts.key).map_or(0, |past| past.plays);
    let search = fold(&q.search);
    let mut found: Vec<&SongIndexEntry> = songs
        .iter()
        .filter(|song| match video {
            true => song.video.is_some(),
            false => plays(song) == 0,
        })
        .filter(|song| q.category.is_empty() || song.category == q.category)
        .filter(|song| {
            search.is_empty() || fold(&format!("{} {}", song.title, song.artist)).contains(&search)
        })
        .collect();
    // Names are folded once, not in every comparison.
    let names = |song: &SongIndexEntry| (fold(&song.title), fold(&song.artist));
    let mut found: Vec<_> = found.drain(..).map(|song| (names(song), song)).collect();
    found.sort_by(|((a_title, a_artist), a), ((b_title, b_artist), b)| {
        let title = || a_title.cmp(b_title);
        let artist = || a_artist.cmp(b_artist);
        let order = match q.sort_column.and_then(|i| headers.get(i)).copied() {
            Some("Artist") => artist().then_with(title),
            Some("Category") => a.category.cmp(&b.category).then_with(title),
            Some("Length") => a.facts.length_ms.total_cmp(&b.facts.length_ms),
            Some("Played") => plays(a).cmp(&plays(b)),
            _ => title().then_with(artist),
        };
        let order = if q.reverse { order.reverse() } else { order };
        match order {
            Ordering::Equal => title().then_with(artist),
            order => order,
        }
    });
    let first = q.page.min(usize::MAX / PAGE_SIZE) * PAGE_SIZE;
    let rows = found.iter().skip(first).take(PAGE_SIZE).map(|(_, song)| {
        let mut cells = vec![
            Cell::Text(song.title.clone()),
            Cell::Text(song.artist.clone()),
            Cell::Text(song.category.clone()),
            Cell::Text(length(song.facts.length_ms)),
        ];
        let plays = plays(song);
        if video {
            cells.push(Cell::Text(plays.to_string()));
        }
        // Only a song with results has something to open.
        let key = (plays > 0).then(|| song.facts.key.clone());
        Row {
            key: key.unwrap_or_default(),
            cells,
        }
    });
    Page {
        rows: rows.collect(),
        total: found.len(),
        headers,
        ..Page::default()
    }
}

fn length(ms: f64) -> String {
    let seconds = (ms / 1000.0).round().max(0.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::SongPast;

    fn song(title: &str, artist: &str, video: bool, seconds: f64) -> SongIndexEntry {
        let chart = format!("#TITLE:{title}\n#ARTIST:{artist}\n#BPM:300\n: 0 2 0 a\nE\n");
        let parsed = rsing_format::parse_song(&chart);
        SongIndexEntry {
            medley: None,
            title: title.into(),
            artist: artist.into(),
            lyrics: Default::default(),
            txt_path: format!("{title}.txt").into(),
            folder: ".".into(),
            category: if video { "Films" } else { "Radio" }.into(),
            metadata: parsed.metadata.clone(),
            audio: None,
            video: video.then(|| "v.mp4".into()),
            cover: None,
            background: None,
            facts: crate::SongFacts {
                length_ms: seconds * 1000.0,
                ..crate::SongFacts::new(&parsed, 0)
            },
        }
    }

    fn titles(page: &Page) -> Vec<String> {
        page.rows.iter().map(|row| row.cells[0].text()).collect()
    }

    #[test]
    fn songs_that_nobody_sang_and_songs_with_a_video_are_found() {
        let songs = [
            song("Zebra", "Ann", true, 61.0),
            song("Äpfel", "Bob", false, 200.0),
            song("Moon", "Cy", true, 125.0),
        ];
        let mut history = SongHistory::default();
        history.insert(
            songs[0].facts.key.clone(),
            SongPast {
                plays: 2,
                ..Default::default()
            },
        );
        let mut q = Query {
            view: View::NeverSung,
            ..Default::default()
        };
        let page = library_page(&songs, &history, &q);
        assert_eq!(titles(&page), ["Äpfel", "Moon"]);
        assert!(page.rows.iter().all(|row| row.key.is_empty()));
        q.view = View::WithVideo;
        let page = library_page(&songs, &history, &q);
        assert_eq!(titles(&page), ["Moon", "Zebra"]);
        assert_eq!(page.rows[1].cells[4].text(), "2");
        assert_eq!(page.rows[1].cells[3].text(), "1:01");
        assert_eq!(page.rows[1].key, songs[0].facts.key);
        q.sort_column = Some(4);
        q.reverse = true;
        assert_eq!(
            titles(&library_page(&songs, &history, &q)),
            ["Zebra", "Moon"]
        );
        q.search = "CY moon".into();
        assert_eq!(library_page(&songs, &history, &q).total, 0);
        q.search = "moon cy".into();
        assert_eq!(library_page(&songs, &history, &q).total, 1);
        q.search.clear();
        q.category = "Radio".into();
        assert_eq!(library_page(&songs, &history, &q).total, 0);
    }

    #[test]
    fn long_lists_have_pages() {
        let songs: Vec<_> = (0..25)
            .map(|i| song(&format!("Song {i:02}"), "A", false, 1.0))
            .collect();
        let mut q = Query {
            view: View::NeverSung,
            page: 2,
            ..Default::default()
        };
        let page = library_page(&songs, &SongHistory::default(), &q);
        assert_eq!((page.total, page.rows.len()), (25, 5));
        assert_eq!(titles(&page)[0], "Song 20");
        q.page = usize::MAX;
        assert!(library_page(&songs, &SongHistory::default(), &q)
            .rows
            .is_empty());
    }
}
