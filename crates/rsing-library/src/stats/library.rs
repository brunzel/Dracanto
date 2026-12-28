//! The statistics page about songs without results. It is made from the library
//! in memory, because the database only knows songs that somebody has sung.

use std::cmp::Ordering;

use super::{Cell, Page, Query, Row, SongHistory, View, ROWS_READ};
use crate::search::fold;
use crate::SongIndexEntry;

impl View {
    /// Made by [`library_page`] and not by the database.
    pub fn of_library(self) -> bool {
        self == View::NeverSung
    }
}

/// One page of the songs that nobody has sung to the end. Search and category narrow the list; the other filters are about
/// performances and mean nothing here.
pub fn library_page(songs: &[SongIndexEntry], history: &SongHistory, q: &Query) -> Page {
    let headers = vec!["Song", "Artist", "Category", "Length"];
    let sung = |song: &SongIndexEntry| history.get(&song.facts.key).is_some_and(|p| p.plays > 0);
    let search = fold(&q.search);
    let mut found: Vec<&SongIndexEntry> = songs
        .iter()
        .filter(|song| !sung(song))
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
            _ => title().then_with(artist),
        };
        let order = if q.reverse { order.reverse() } else { order };
        match order {
            Ordering::Equal => title().then_with(artist),
            order => order,
        }
    });
    let rows = found.iter().skip(q.first).take(ROWS_READ).map(|(_, song)| {
        let cells = vec![
            Cell::Text(song.title.clone()),
            Cell::Text(song.artist.clone()),
            Cell::Text(song.category.clone()),
            Cell::Text(length(song.facts.length_ms)),
        ];
        // Without results there is nothing to open.
        Row {
            key: String::new(),
            cells,
        }
    });
    Page {
        first: q.first,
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
    fn songs_that_nobody_sang_are_found() {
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
        assert_eq!(page.rows[1].cells[3].text(), "2:05");
        q.sort_column = Some(3);
        assert_eq!(
            titles(&library_page(&songs, &history, &q)),
            ["Moon", "Äpfel"]
        );
        q.search = "CY moon".into();
        assert_eq!(library_page(&songs, &history, &q).total, 0);
        q.search = "moon cy".into();
        assert_eq!(library_page(&songs, &history, &q).total, 1);
        q.search.clear();
        q.category = "Radio".into();
        assert_eq!(titles(&library_page(&songs, &history, &q)), ["Äpfel"]);
    }

    #[test]
    fn long_lists_are_read_in_parts() {
        let songs: Vec<_> = (0..ROWS_READ + 25)
            .map(|i| song(&format!("Song {i:03}"), "A", false, 1.0))
            .collect();
        let mut q = Query {
            view: View::NeverSung,
            first: 20,
            ..Default::default()
        };
        let page = library_page(&songs, &SongHistory::default(), &q);
        assert_eq!((page.total, page.rows.len()), (ROWS_READ + 25, ROWS_READ));
        assert_eq!((page.first, &*titles(&page)[0]), (20, "Song 020"));
        q.first = ROWS_READ;
        let page = library_page(&songs, &SongHistory::default(), &q);
        assert_eq!(page.rows.len(), 25);
        q.first = usize::MAX;
        assert!(library_page(&songs, &SongHistory::default(), &q)
            .rows
            .is_empty());
    }
}
