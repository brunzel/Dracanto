//! Where the songs of a library are after their folders were read again.

use std::collections::HashMap;
use std::path::Path;

use crate::SongIndexEntry;

/// For every song of the old library its place in the new one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewPlaces {
    places: Vec<Option<usize>>,
    /// So many songs were not there before.
    pub added: usize,
}

impl NewPlaces {
    /// A song is known by its file, and in another file by its chart. If one of several
    /// copies is gone, another one takes its place.
    pub fn new(before: &[SongIndexEntry], now: &[SongIndexEntry]) -> Self {
        let files = now.iter().enumerate();
        let files: HashMap<&Path, usize> = files.map(|(i, s)| (&*s.txt_path, i)).collect();
        let mut places: Vec<Option<usize>> = before
            .iter()
            .map(|song| files.get(&*song.txt_path).copied())
            .collect();
        let mut known = vec![false; now.len()];
        for place in places.iter().flatten() {
            known[*place] = true;
        }

        let key = |song: &'_ SongIndexEntry| !song.facts.key.is_empty();
        let mut copies: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, song) in now.iter().enumerate().filter(|(_, song)| key(song)) {
            copies.entry(&song.facts.key).or_default().push(index);
        }
        let gone = before.iter().zip(&mut places);
        for (song, place) in gone.filter(|(song, place)| place.is_none() && key(song)) {
            let Some(copies) = copies.get(song.facts.key.as_str()) else {
                continue;
            };
            // Moved to a file that nobody knows yet, or a copy that was there before.
            let moved = copies.iter().copied().find(|&index| !known[index]);
            *place = moved.or_else(|| copies.first().copied());
            if let Some(index) = moved {
                known[index] = true;
            }
        }
        Self {
            places,
            added: known.iter().filter(|known| !**known).count(),
        }
    }

    /// The new place of the song that was at `song`, unless it is gone.
    pub fn of(&self, song: usize) -> Option<usize> {
        *self.places.get(song)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(file: &str, key: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: file.into(),
            lyrics: Default::default(),
            artist: String::new(),
            txt_path: file.into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: crate::SongFacts {
                key: key.into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn songs_are_found_again_by_their_file_or_their_chart() {
        let before = [
            song("stays", "a"),
            song("edited", "b"),
            song("moved", "c"),
            song("gone", "d"),
            song("copy 1", "e"),
            song("copy 2", "e"),
            song("nameless", ""),
        ];
        let now = [
            song("new", "f"),
            song("edited", "b2"),
            song("elsewhere", "c"),
            song("copy 1", "e"),
            song("stays", "a"),
            song("another nameless", ""),
        ];
        let places = NewPlaces::new(&before, &now);
        let of: Vec<_> = (0..8).map(|at| places.of(at)).collect();
        let expected = [
            Some(4),
            Some(1),
            Some(2),
            None,
            Some(3),
            Some(3),
            None,
            None,
        ];
        assert_eq!(of, expected);
        assert_eq!(places.added, 2);
        // One more copy of a known song is a new one.
        let more = [song("copy 1", "e"), song("copy 3", "e")];
        assert_eq!(NewPlaces::new(&before[4..5], &more).added, 1);
        assert_eq!(NewPlaces::new(&[], &now).added, now.len());
    }
}
