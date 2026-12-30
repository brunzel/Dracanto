//! The songs beside a drawn one: whoever gets a song that nobody knows can take the one that
//! stands before or after it.

use rsing_library::SongIndexEntry;

use super::core::Core;

/// The songs around another one, by artist and title.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Neighbors {
    pub before: Option<usize>,
    pub after: Option<usize>,
}

/// The songs of `pool` that stand next to `song`. The song itself need not be in it.
fn neighbors(library: &[SongIndexEntry], pool: &[usize], song: usize) -> Neighbors {
    let place = |song: usize| {
        let entry = library.get(song)?;
        Some((crate::song_list::sorted_by(entry), song))
    };
    let Some(own) = place(song) else {
        return Neighbors::default();
    };
    let (mut before, mut after) = (None, None);
    for other in pool.iter().filter_map(|&other| place(other)) {
        if other < own && before.as_ref().is_none_or(|before| other > *before) {
            before = Some(other);
        } else if other > own && after.as_ref().is_none_or(|after| other < *after) {
            after = Some(other);
        }
    }
    Neighbors {
        before: before.map(|(_, song)| song),
        after: after.map(|(_, song)| song),
    }
}

impl Core {
    /// The neighbors of the drawn song among those that this round can draw and nobody has
    /// sung. None in a medley. It looks at every song of the pool, so a page asks again only
    /// when [`Core::revision`] has changed.
    pub fn neighbors(&self, library: &[SongIndexEntry]) -> Neighbors {
        let round = self.current().filter(|round| round.mode.medley().is_none());
        let Some(song) = round.and_then(super::Round::song) else {
            return Neighbors::default();
        };
        let held = self.held();
        let mut pool = self.pool(library);
        pool.retain(|song| {
            let gone = self.deck.played.contains(song) || self.deck.broken.contains(song);
            !gone && !held.contains(song)
        });
        neighbors(library, &pool, song)
    }

    /// Sing one of the neighbors instead. It costs a joker like another draw. False if there is
    /// none to pay with, or if the song is no neighbor.
    pub fn take_neighbor(
        &mut self,
        library: &[SongIndexEntry],
        song: usize,
        payer: Option<usize>,
    ) -> bool {
        let Neighbors { before, after } = self.neighbors(library);
        if self.jokers(payer) == 0 || ![before, after].contains(&Some(song)) {
            return false;
        }
        self.pay(payer);
        if let Some(round) = self.open_round() {
            round.songs.exchange(song);
            round.drawn_from = round.choice;
        }
        self.presentation_ms = 0.0;
        self.changed();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::challenge::Challenge;
    use crate::contest::tests::song;

    fn library(names: &[(&str, &str)]) -> Vec<SongIndexEntry> {
        let entry = |(artist, title): &(&str, &str)| SongIndexEntry {
            artist: artist.to_string(),
            title: title.to_string(),
            ..song()
        };
        names.iter().map(entry).collect()
    }

    #[test]
    fn neighbors_stand_in_the_order_of_artist_and_title() {
        let library = library(&[
            ("Queen", "B"),
            ("abba", "Z"),
            ("ABBA", "a"),
            ("...Queen", "A"),
            ("Zappa", "1"),
            ("Ärzte", "C"),
            ("Queen", "B"),
        ]);
        // abba a, abba z, arzte c, queen a, queen b (twice), zappa 1.
        let all = [0, 1, 2, 3, 4, 5, 6];
        let of = |pool: &[usize], song| {
            let found = neighbors(&library, pool, song);
            (found.before, found.after)
        };
        assert_eq!(of(&all, 2), (None, Some(1)));
        assert_eq!(of(&all, 1), (Some(2), Some(5)));
        assert_eq!(of(&all, 3), (Some(5), Some(0)));
        // Two songs with the same names are two neighbors.
        assert_eq!(of(&all, 0), (Some(3), Some(6)));
        assert_eq!(of(&all, 6), (Some(0), Some(4)));
        assert_eq!(of(&all, 4), (Some(6), None));
        // Only what the round can draw counts, wherever the drawn song came from.
        assert_eq!(of(&[2, 4], 0), (Some(2), Some(4)));
        assert_eq!(of(&[0], 0), (None, None));
        assert_eq!(of(&all, 99), (None, None));
    }

    #[test]
    fn a_neighbor_costs_a_joker_and_is_no_song_that_was_sung() {
        use crate::rules::{Mode, Verdict};
        let library = library(&[("A", "1"), ("B", "1"), ("C", "1"), ("D", "1"), ("E", "1")]);
        let names = vec!["Ann".into(), "Ben".into()];
        let mut c = Challenge::new(names, 3, 0).unwrap();
        let around = |c: &Challenge| {
            let found = c.neighbors(&library);
            (found.before, found.after)
        };
        assert_eq!(around(&c), (None, None), "nothing is drawn");
        assert!(c.draw_song(&[1], 0.0));
        assert_eq!(c.record(0, Verdict::of_scores(Mode::Duel, &[9, 8])), Ok(0));
        assert!(c.draw_song(&[2], 0.0));
        assert_eq!(around(&c), (Some(0), Some(3)), "1 was sung");
        let revision = c.revision();
        assert!(!c.take_neighbor(&library, 4, None), "not beside it");
        assert_eq!(c.revision(), revision);
        assert!(c.take_neighbor(&library, 3, None));
        let round = c.current().unwrap();
        assert_eq!((round.song(), round.jokers), (Some(3), 4));
        assert!(c.revision() > revision);
        // A song that cannot be played is no neighbor either.
        c.discard(Some(3));
        assert!(c.draw_song(&[2], 0.0));
        assert_eq!(around(&c), (Some(0), Some(4)));
        for song in [0, 2, 4, 2] {
            assert!(c.take_neighbor(&library, song, None));
        }
        assert_eq!((around(&c), c.jokers(None)), ((Some(0), Some(4)), 0));
        assert!(!c.take_neighbor(&library, 4, None), "no joker is left");
    }
}
