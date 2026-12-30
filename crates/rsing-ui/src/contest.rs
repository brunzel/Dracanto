//! What a Challenge and a team party share: the choices before the start and
//! the drawing of songs.

use std::collections::HashSet;

use rsing_library::{GroupBy, Settings, SongIndexEntry};

use crate::rng::Lcg;
use crate::rules::Mode;

mod game;
pub use game::{Call, Game};

/// Where the songs of a contest come from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    All,
    Folder(String),
    Playlist {
        name: String,
        /// Indices into the library.
        songs: Vec<usize>,
    },
}

impl Source {
    /// Name of the choice; empty for the whole library.
    pub fn name(&self) -> &str {
        match self {
            Self::All => "",
            Self::Folder(name) | Self::Playlist { name, .. } => name,
        }
    }

    /// The songs that several people can sing against each other. `folder` is
    /// what the players chose for this round.
    pub fn pool(&self, library: &[SongIndexEntry], folder: Option<&str>) -> Vec<usize> {
        use crate::song_list::{challenge_pool, suits_challenge};
        match self {
            Self::All => challenge_pool(library, folder),
            Self::Folder(name) => challenge_pool(library, Some(name)),
            Self::Playlist { songs, .. } => {
                let suits = |i: &usize| library.get(*i).is_some_and(suits_challenge);
                songs.iter().copied().filter(suits).collect()
            }
        }
    }

    /// The songs of the pool with a section for a medley. With `tagged_only`
    /// the chart itself has to name it.
    pub fn medley_pool(
        &self,
        library: &[SongIndexEntry],
        folder: Option<&str>,
        tagged_only: bool,
    ) -> Vec<usize> {
        let mut pool = self.pool(library, folder);
        pool.retain(|&i| crate::song_list::suits_medley(&library[i], tagged_only));
        pool
    }
}

/// Everything that can be chosen: the library, its folders with songs for a
/// contest, and the playlists.
pub fn sources(library: &[SongIndexEntry], playlists: Vec<(String, Vec<usize>)>) -> Vec<Source> {
    let mut sources = vec![Source::All];
    for song in library
        .iter()
        .filter(|s| crate::song_list::suits_challenge(s))
    {
        let folder = Source::Folder(crate::song_list::category_of(song).to_string());
        if !sources.contains(&folder) {
            sources.push(folder);
        }
    }
    let playlists = playlists.into_iter();
    sources.extend(playlists.map(|(name, songs)| Source::Playlist { name, songs }));
    sources
}

/// By what the players can choose the songs of a round.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChooseBy {
    All,
    Group(GroupBy),
    Year,
    Playlist,
}

impl ChooseBy {
    /// English name, for `tr`.
    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All songs",
            Self::Group(by) => crate::settings_page::group_name(by),
            Self::Year => "Year",
            Self::Playlist => "Playlists",
        }
    }
}

/// Songs that can be chosen together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    /// Empty for songs that do not say what they are chosen by.
    pub name: String,
    /// Indices into the library.
    pub songs: Vec<usize>,
}

/// One way to choose the songs of a round, with everything that it offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub by: ChooseBy,
    pub shelves: Vec<Shelf>,
}

/// All ways to choose the songs of a round. What leaves no choice is left out, as
/// the edition if no song names one.
pub fn choices(library: &[SongIndexEntry], playlists: Vec<(String, Vec<usize>)>) -> Vec<Choice> {
    use crate::song_list::{challenge_pool, challenge_shelves, suits_challenge};
    let shelf = |(name, songs): (String, Vec<usize>)| Shelf { name, songs };
    let grouped = |by: Option<GroupBy>| -> Vec<Shelf> {
        let shelves = challenge_shelves(library, by);
        shelves.into_iter().map(shelf).collect()
    };
    let all = (String::new(), challenge_pool(library, None));
    let mut choices = vec![Choice {
        by: ChooseBy::All,
        shelves: vec![shelf(all)],
    }];
    for by in [
        ChooseBy::Group(GroupBy::Folder),
        ChooseBy::Group(GroupBy::Genre),
        ChooseBy::Group(GroupBy::Decade),
        ChooseBy::Year,
        ChooseBy::Group(GroupBy::Language),
        ChooseBy::Group(GroupBy::Edition),
    ] {
        let shelves = match by {
            ChooseBy::Group(by) => grouped(Some(by)),
            _ => grouped(None),
        };
        if shelves.len() > 1 {
            choices.push(Choice { by, shelves });
        }
    }
    let suited = |(name, mut songs): (String, Vec<usize>)| {
        songs.retain(|&i| library.get(i).is_some_and(suits_challenge));
        shelf((name, songs))
    };
    let lists = playlists.into_iter().map(suited);
    let shelves: Vec<_> = lists.filter(|list| !list.songs.is_empty()).collect();
    if !shelves.is_empty() {
        choices.push(Choice {
            by: ChooseBy::Playlist,
            shelves,
        });
    }
    choices
}

/// The rules of one contest. The standard is the Challenge as it always was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Options {
    /// Without any, every round is a normal duel.
    pub modes: Vec<Mode>,
    /// Share of normal duels in percent.
    pub duel_share: i64,
    pub jokers: usize,
    pub handicap: bool,
    /// Pairings are drawn instead of following a fixed plan.
    pub drawn_pairs: bool,
    /// A duel that is left counts with the points so far.
    pub aborted_counts: bool,
    /// The higher score wins, whatever the mode says.
    pub points_by_score: bool,
    /// Medleys use only songs whose chart names the excerpt.
    pub medley_tagged: bool,
    pub source: Source,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            modes: Vec::new(),
            duel_share: 0,
            jokers: 5,
            handicap: false,
            drawn_pairs: false,
            aborted_counts: false,
            points_by_score: false,
            medley_tagged: false,
            source: Source::All,
        }
    }
}

impl Options {
    /// The choices that the settings hold.
    pub fn from_settings(settings: &Settings, party: bool) -> Self {
        Self {
            modes: selected_modes(settings, party),
            duel_share: settings.duel_share,
            jokers: settings.challenge_jokers as usize,
            handicap: settings.contest_handicap,
            drawn_pairs: settings.drawn_pairs,
            aborted_counts: settings.aborted_counts,
            points_by_score: settings.points_by_score,
            medley_tagged: settings.medley_tagged,
            source: Source::All,
        }
    }

    /// The modes of `count` rounds, as far as they can be played.
    pub fn draw_modes(&self, with: crate::rules::Conditions, count: usize, seed: u64) -> Vec<Mode> {
        let modes = self.modes.iter().copied();
        let modes: Vec<_> = modes.filter(|mode| mode.playable(with)).collect();
        crate::rules::draw_modes(&modes, self.duel_share, count, seed)
    }
}

/// The modes that the settings name. A Challenge and Teams have their own: at
/// first a Challenge has none, and Teams have the standard selection.
pub fn selected_modes(settings: &Settings, party: bool) -> Vec<Mode> {
    let codes = match (&settings.party_modes, party) {
        (_, false) => &settings.challenge_modes,
        (Some(codes), true) => codes,
        (None, true) => return Mode::standard_selection(),
    };
    let modes = codes.iter().filter_map(|code| Mode::from_code(code));
    let modes: Vec<_> = modes.collect();
    // Whoever chose only modes of a later version wants modes.
    if party && modes.is_empty() && !codes.is_empty() {
        return Mode::standard_selection();
    }
    modes
}

/// Keep a selection in the settings. The standard one of Teams is not written
/// out, so that a later version can add to it.
pub fn save_modes(settings: &mut Settings, party: bool, modes: &[Mode]) {
    let codes = modes.iter().map(|mode| mode.code().to_string()).collect();
    if party {
        settings.party_modes = (modes != Mode::standard_selection()).then_some(codes);
    } else {
        settings.challenge_modes = codes;
    }
}

/// Switch a mode on or off. The order is that of the list.
pub fn toggle_mode(modes: &mut Vec<Mode>, mode: Mode) {
    let on = !modes.contains(&mode);
    let chosen = |m: &Mode| if *m == mode { on } else { modes.contains(m) };
    *modes = Mode::ALL.into_iter().filter(chosen).collect();
}

/// Draws songs so that none comes twice before all others had their turn.
#[derive(Clone, Debug, Default)]
pub struct Deck {
    played: HashSet<usize>,
    broken: HashSet<usize>,
}

impl Deck {
    /// Another song than `current`. Played songs and `offered` alternatives are
    /// exhausted before either repeats. None if there is no other one.
    pub fn draw(
        &mut self,
        pool: &[usize],
        current: Option<usize>,
        offered: &mut HashSet<usize>,
        random: f64,
    ) -> Option<usize> {
        if pool.is_empty() {
            return None;
        }
        // If nothing else is left, try again: a network folder may be back.
        if pool.iter().all(|i| self.broken.contains(i)) {
            self.broken.retain(|i| !pool.contains(i));
        }
        let pool: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.broken.contains(i))
            .collect();
        if pool.iter().all(|i| self.played.contains(i)) {
            for i in &pool {
                self.played.remove(i);
            }
        }
        let eligible: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| !self.played.contains(i))
            .collect();
        if eligible.len() == 1 && current == Some(eligible[0]) {
            return None;
        }
        let mut candidates: Vec<_> = eligible
            .iter()
            .copied()
            .filter(|i| !offered.contains(i))
            .collect();
        if candidates.is_empty() {
            offered.clear();
            candidates = eligible;
            if candidates.len() > 1 {
                candidates.retain(|i| Some(*i) != current);
            }
        }
        let pick =
            ((random.clamp(0.0, 1.0) * candidates.len() as f64) as usize).min(candidates.len() - 1);
        let song = candidates[pick];
        offered.insert(song);
        Some(song)
    }

    pub fn play(&mut self, songs: impl IntoIterator<Item = usize>) {
        self.played.extend(songs);
    }

    /// The song cannot be played, so it is not drawn again.
    pub fn discard(&mut self, song: Option<usize>) {
        self.broken.extend(song);
    }
}

/// The songs of one round: one, or several for a medley.
#[derive(Clone, Debug, Default)]
pub struct Songs {
    pub drawn: Vec<usize>,
    /// The rest of a medley, which nobody sees before it is sung.
    surprises: Vec<usize>,
    offered: HashSet<usize>,
    /// What could be drawn beside the drawn ones.
    others: Vec<usize>,
}

impl Songs {
    /// So many have to be drawn before the round can start.
    pub fn wanted(mode: Mode) -> usize {
        mode.medley().map_or(1, |medley| medley.chosen)
    }

    /// A medley is shorter if no other song can be played any more.
    pub fn complete(&self, mode: Mode) -> bool {
        let last = mode.medley().is_some() && !self.drawn.is_empty() && self.others.is_empty();
        last || self.drawn.len() >= Self::wanted(mode)
    }

    /// Draw the next song, or another one instead of the last.
    pub fn draw(&mut self, mode: Mode, deck: &mut Deck, pool: &[usize], random: f64) -> bool {
        let current = if self.complete(mode) {
            self.drawn.last().copied()
        } else {
            None
        };
        let kept = self.drawn.len() - usize::from(current.is_some());
        let kept = &self.drawn[..kept];
        let pool: Vec<_> = pool.iter().copied().filter(|i| !kept.contains(i)).collect();
        let Some(song) = deck.draw(&pool, current, &mut self.offered, random) else {
            return false;
        };
        if current.is_some() {
            self.drawn.pop();
        }
        self.drawn.push(song);
        let other = |i: &usize| *i != song && !deck.broken.contains(i);
        self.others = pool.into_iter().filter(other).collect();
        self.surprises.clear();
        true
    }

    /// All songs of a medley, with the surprises. They stay the same if the
    /// round is started again. A surprise is a song that nobody has sung yet, as
    /// long as there is one, and never one that could not be played.
    pub(crate) fn medley(
        &mut self,
        mode: Mode,
        pool: &[usize],
        deck: &Deck,
        rng: &mut Lcg,
    ) -> Vec<usize> {
        let Some(plan) = mode.medley() else {
            return self.drawn.clone();
        };
        while self.drawn.len() + self.surprises.len() < plan.songs {
            let known = |i: &usize| self.drawn.contains(i) || self.surprises.contains(i);
            let usable = |i: &usize| !known(i) && !deck.broken.contains(i);
            let new: Vec<_> = pool.iter().copied().filter(usable).collect();
            if new.is_empty() {
                break;
            }
            let fresh = new.iter().copied().filter(|i| !deck.played.contains(i));
            let fresh: Vec<_> = fresh.collect();
            let from = if fresh.is_empty() { &new } else { &fresh };
            self.surprises.push(from[rng.below(from.len())]);
        }
        self.all()
    }

    /// Everything that was sung with this draw.
    pub(crate) fn all(&self) -> Vec<usize> {
        [&self.drawn[..], &self.surprises].concat()
    }

    /// Take back a song that cannot be played.
    pub fn remove(&mut self, song: Option<usize>) {
        self.drawn.retain(|i| Some(*i) != song);
        self.surprises.retain(|i| Some(*i) != song);
        self.others.retain(|i| Some(*i) != song);
    }
}

/// Pairings that nobody can foresee. Every pair meets once before one meets
/// again. Inside of that, nobody sings three times in a row if it can be
/// avoided, whoever has sung less comes first, and rests are shared.
pub fn draw_pairs(players: usize, count: usize, seed: u64) -> Vec<[usize; 2]> {
    let mut rng = crate::rules::seeded(seed);
    let mut met = vec![vec![0; players]; players];
    let mut sung = vec![0; players];
    let mut chose = vec![0; players];
    let mut rounds: Vec<[usize; 2]> = Vec::with_capacity(count);
    for _ in 0..count {
        let mut best = Vec::new();
        let mut least = None;
        let sang = |back: usize, player: usize| {
            let round = rounds.len().checked_sub(back).map(|i| rounds[i]);
            round.is_some_and(|pair| pair.contains(&player))
        };
        for a in 0..players {
            for b in a + 1..players {
                let third = |p| usize::from(players > 2 && sang(1, p) && sang(2, p));
                let cost = (
                    met[a][b],
                    third(a) + third(b),
                    sung[a] + sung[b],
                    usize::from(sang(1, a)) + usize::from(sang(1, b)),
                );
                if least.is_none_or(|least| cost < least) {
                    least = Some(cost);
                    best.clear();
                }
                if least == Some(cost) {
                    best.push([a, b]);
                }
            }
        }
        let [a, b] = best[rng.below(best.len())];
        met[a][b] += 1;
        sung[a] += 1;
        sung[b] += 1;
        // Choosing the song goes round as well.
        let second_first = match usize::cmp(&chose[a], &chose[b]) {
            std::cmp::Ordering::Less => false,
            std::cmp::Ordering::Greater => true,
            std::cmp::Ordering::Equal => rng.below(2) == 1,
        };
        let pair = if second_first { [b, a] } else { [a, b] };
        chose[pair[0]] += 1;
        rounds.push(pair);
    }
    rounds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_contest_is_what_it_always_was_out_of_the_box() {
        let settings = Settings::default();
        assert_eq!(Options::from_settings(&settings, false), Options::default());
        let party = Options::from_settings(&settings, true);
        assert_eq!(party.modes.len(), 19);
        let with = crate::rules::Conditions {
            singers: 2,
            team_size: 1,
            jokers: 5,
            medley_songs: 0,
        };
        assert_eq!(Options::default().draw_modes(with, 40, 1), [Mode::Duel; 40]);
        let drawn = party.draw_modes(with, 40, 1);
        assert!(drawn.iter().all(|mode| mode.medley().is_none()));
        assert_eq!(drawn.iter().collect::<HashSet<_>>().len(), 12);
    }

    fn saying(category: &str, genres: &[&str], year: Option<i64>) -> SongIndexEntry {
        let mut song = song();
        song.category = category.into();
        song.metadata.genre = genres.iter().map(|genre| genre.to_string()).collect();
        song.metadata.year = year;
        song
    }

    fn named(choices: &[Choice], by: ChooseBy) -> Vec<(&str, &[usize])> {
        let choice = choices.iter().find(|choice| choice.by == by);
        let shelves = choice.map_or(&[][..], |choice| &choice.shelves);
        shelves
            .iter()
            .map(|shelf| (shelf.name.as_str(), shelf.songs.as_slice()))
            .collect()
    }

    #[test]
    fn the_songs_of_a_round_are_chosen_by_what_they_say_about_themselves() {
        let library = [
            saying("B", &["Pop", "Rock"], Some(1984)),
            saying("A", &["rock"], Some(1989)),
            saying("A", &[], None),
        ];
        let lists = vec![
            ("Party".to_string(), vec![2, 0]),
            ("Empty".to_string(), vec![]),
        ];
        let choices = choices(&library, lists);
        let kinds: Vec<_> = choices.iter().map(|choice| choice.by).collect();
        // Nobody names a language or an edition: that would be no choice.
        assert_eq!(
            kinds,
            [
                ChooseBy::All,
                ChooseBy::Group(GroupBy::Folder),
                ChooseBy::Group(GroupBy::Genre),
                ChooseBy::Group(GroupBy::Decade),
                ChooseBy::Year,
                ChooseBy::Playlist,
            ]
        );
        assert_eq!(named(&choices, ChooseBy::All), [("", &[0, 1, 2][..])]);
        let genres = named(&choices, ChooseBy::Group(GroupBy::Genre));
        // One song has two of them; the ones without any come last.
        assert_eq!(genres, [("Pop", &[0][..]), ("Rock", &[0, 1]), ("", &[2])]);
        let decades = named(&choices, ChooseBy::Group(GroupBy::Decade));
        assert_eq!(decades, [("1980–1989", &[0, 1][..]), ("", &[2])]);
        let years = named(&choices, ChooseBy::Year);
        assert_eq!(years, [("1984", &[0][..]), ("1989", &[1]), ("", &[2])]);
        let lists = named(&choices, ChooseBy::Playlist);
        assert_eq!(lists, [("Party", &[2, 0][..])]);
        assert_eq!(super::choices(&[], Vec::new()).len(), 1);
    }

    #[test]
    fn a_selection_of_modes_survives_the_settings() {
        let mut settings = Settings::default();
        let mut modes = selected_modes(&settings, true);
        toggle_mode(&mut modes, Mode::Joker);
        toggle_mode(&mut modes, Mode::Duel);
        save_modes(&mut settings, true, &modes);
        assert_eq!(settings.party_modes.as_ref().unwrap().len(), 19);
        assert_eq!(selected_modes(&settings, true), modes);
        assert!(selected_modes(&settings, false).is_empty());
        toggle_mode(&mut modes, Mode::Duel);
        toggle_mode(&mut modes, Mode::Joker);
        save_modes(&mut settings, true, &modes);
        assert_eq!(settings, Settings::default(), "the standard is not written");
        settings.party_modes = Some(vec!["from_a_later_version".into()]);
        assert_eq!(selected_modes(&settings, true).len(), 19);
        // A Challenge has its own, and the standard selection is one of many.
        save_modes(&mut settings, false, &Mode::standard_selection());
        assert_eq!(selected_modes(&settings, false).len(), 19);
        let mut one = vec![Mode::Blind];
        toggle_mode(&mut one, Mode::Blind);
        assert!(one.is_empty());
        for party in [false, true] {
            save_modes(&mut settings, party, &one);
            assert!(selected_modes(&settings, party).is_empty());
            let with = crate::rules::Conditions {
                singers: 2,
                team_size: 1,
                jokers: 5,
                medley_songs: 20,
            };
            let options = Options::from_settings(&settings, party);
            assert_eq!(options.draw_modes(with, 9, 1), [Mode::Duel; 9]);
        }
    }

    #[test]
    fn drawn_pairs_are_fair() {
        for players in 2..=9 {
            let season = players * (players - 1) / 2;
            for seed in 0..20 {
                let rounds = draw_pairs(players, season * 2, seed);
                assert_eq!(rounds, draw_pairs(players, season * 2, seed));
                for half in rounds.chunks(season) {
                    let pairs: HashSet<_> =
                        half.iter().map(|[a, b]| (*a.min(b), *a.max(b))).collect();
                    assert_eq!(pairs.len(), season, "every pair once");
                }
                assert!(rounds.iter().all(|[a, b]| a != b));
                let chose = |p| rounds.iter().filter(|r| r[0] == p).count();
                let chose: Vec<_> = (0..players).map(chose).collect();
                let spread = chose.iter().max().unwrap() - chose.iter().min().unwrap();
                assert!(spread <= 4, "{players}: {chose:?}");
            }
        }
        assert_ne!(draw_pairs(6, 15, 1), draw_pairs(6, 15, 2));
    }

    #[test]
    fn a_medley_draws_its_songs_one_after_the_other() {
        let (mut deck, mut songs) = (Deck::default(), Songs::default());
        let pool: Vec<_> = (0..9).collect();
        for i in 0..5 {
            assert!(!songs.complete(Mode::Medley), "{i}");
            assert!(songs.draw(Mode::Medley, &mut deck, &pool, 0.5));
        }
        assert!(songs.complete(Mode::Medley));
        let before = songs.drawn.clone();
        assert_eq!(before.iter().collect::<HashSet<_>>().len(), 5);
        // Now the last one is replaced.
        assert!(songs.draw(Mode::Medley, &mut deck, &pool, 0.5));
        assert_eq!(songs.drawn[..4], before[..4]);
        assert_ne!(songs.drawn[4], before[4]);
        assert_eq!(
            songs.medley(Mode::Medley, &pool, &deck, &mut Lcg(1)),
            songs.drawn
        );
    }

    #[test]
    fn the_surprises_of_a_medley_stay_the_same() {
        let (mut deck, mut songs) = (Deck::default(), Songs::default());
        let pool: Vec<_> = (0..9).collect();
        assert!(songs.draw(Mode::MedleySurprise, &mut deck, &pool, 0.0));
        assert!(songs.complete(Mode::MedleySurprise));
        let queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(1));
        assert_eq!(queue.iter().collect::<HashSet<_>>().len(), 5);
        assert_eq!(queue[0], 0);
        assert_eq!(
            songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(2)),
            queue
        );
        // A small library repeats nothing but has fewer songs.
        let mut few = Songs::default();
        let queue = few.medley(Mode::Medley, &[3, 4], &deck, &mut Lcg(1));
        assert_eq!(queue.len(), 2);
    }

    #[test]
    fn a_surprise_that_cannot_be_played_does_not_come_back() {
        let (mut deck, mut songs) = (Deck::default(), Songs::default());
        let pool: Vec<_> = (0..5).collect();
        assert!(songs.draw(Mode::MedleySurprise, &mut deck, &pool, 0.0));
        let queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(1));
        assert_eq!(queue.len(), 5);
        let broken = Some(queue[2]);
        deck.discard(broken);
        songs.remove(broken);
        let queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(1));
        assert_eq!(queue.len(), 4, "the only other song is broken");
        assert!(queue.iter().all(|song| Some(*song) != broken));
    }

    #[test]
    fn a_medley_begins_with_the_songs_that_can_be_played() {
        let (mut deck, pool) = (Deck::default(), [0, 1, 2, 3, 4]);
        let draw = |songs: &mut Songs, deck: &mut Deck| {
            while !songs.complete(Mode::Medley) {
                assert!(songs.draw(Mode::Medley, deck, &pool, 0.3));
            }
        };
        let mut songs = Songs::default();
        draw(&mut songs, &mut deck);
        assert_eq!(songs.drawn.len(), 5);
        for left in (1..5).rev() {
            let broken = Some(songs.drawn[0]);
            deck.discard(broken);
            songs.remove(broken);
            assert!(songs.complete(Mode::Medley), "{left} songs");
            // There is no other one, not even for a joker.
            assert!(!songs.draw(Mode::Medley, &mut deck, &pool, 0.3));
            let queue = songs.medley(Mode::Medley, &pool, &deck, &mut Lcg(1));
            assert_eq!((queue.len(), queue), (left, songs.drawn.clone()));
            // The next round knows the broken ones already.
            let mut next = Songs::default();
            draw(&mut next, &mut deck);
            assert_eq!(next.drawn.len(), left);
        }
        // Without a single one, everything is tried again.
        let last = songs.drawn.first().copied();
        deck.discard(last);
        songs.remove(last);
        assert!(!songs.complete(Mode::Medley));
        draw(&mut songs, &mut deck);
        assert_eq!(songs.drawn.len(), 5);
    }

    #[test]
    fn only_folders_with_songs_for_a_contest_can_be_chosen() {
        let song = |folder: &str, duet| {
            let mut song = song();
            song.category = folder.into();
            song.facts.duet = duet;
            song
        };
        let library = [song("A", false), song("Duets", true), song("Z", true)];
        let folder = |name: &str| Source::Folder(name.into());
        assert_eq!(sources(&library, Vec::new()), [Source::All, folder("A")]);
        let library = [song("Duets", true), song("Z", true), song("Z", false)];
        assert_eq!(sources(&library, Vec::new()), [Source::All, folder("Z")]);
    }

    #[test]
    fn surprises_repeat_no_song_before_the_others_were_sung() {
        for seed in 0..20 {
            let (mut deck, mut songs) = (Deck::default(), Songs::default());
            let pool: Vec<_> = (0..10).collect();
            deck.play(5..10);
            assert!(songs.draw(Mode::MedleySurprise, &mut deck, &pool, 0.0));
            let mut queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(seed));
            queue.sort_unstable();
            assert_eq!(queue, [0, 1, 2, 3, 4], "{seed}");
            // With too few new songs, the others are better than nothing.
            deck.play([1, 2]);
            let mut songs = Songs::default();
            assert!(songs.draw(Mode::MedleySurprise, &mut deck, &pool, 0.0));
            let queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(seed));
            assert_eq!(queue.len(), 5);
            assert!([0, 3, 4].iter().all(|song| queue.contains(song)));
        }
    }

    fn song() -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: "Synthetic".into(),
            artist: "Test".into(),
            txt_path: "song.txt".into(),
            folder: ".".into(),
            category: "Test".into(),
            metadata: Default::default(),
            lyrics: Default::default(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        }
    }

    #[test]
    fn a_contest_can_insist_on_medley_tags() {
        let song = |automatic| SongIndexEntry {
            medley: Some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 48.0,
                automatic,
            }),
            ..song()
        };
        let library = [song(true), song(false)];
        assert_eq!(Source::All.medley_pool(&library, None, false), [0, 1]);
        assert_eq!(Source::All.medley_pool(&library, None, true), [1]);
        let settings = Settings {
            medley_tagged: true,
            ..Default::default()
        };
        assert!(Options::from_settings(&settings, true).medley_tagged);
    }
}
