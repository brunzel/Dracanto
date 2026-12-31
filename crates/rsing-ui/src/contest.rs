//! What all contests share: the choices before the start and the drawing of songs.

use std::collections::HashSet;

use rsing_library::{ContestKind, GroupBy, Settings, SongIndexEntry};

use crate::rng::Lcg;
use crate::rules::{Conditions, Mode};

mod board;
mod bracket;
mod core;
mod game;
mod groups;
mod neighbors;
pub(crate) mod people;
pub(crate) mod plan;
pub mod points;
mod saved;
mod singers;
pub use board::{Board, BoardRules, Field};
pub use bracket::{Bracket, BracketRules, Duel, Stage};
pub use core::{Core, Member, NotRecorded, Round, Seat, Side, Stake, Standing};
pub use game::{Call, Game, Start};
pub use groups::{Group, Groups};
pub use neighbors::Neighbors;
pub use people::{Exchange, Refusal};
pub use plan::{Lineup, SingerLimit, MAX_ROUNDS};
pub use points::Outcome;
pub use singers::Candidate;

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

/// Whether the rounds of a kind give points for standings. On a board and in a bracket each of
/// them decides about a field or a duel.
fn has_table(kind: ContestKind) -> bool {
    !matches!(kind, ContestKind::TicTacToe | ContestKind::Tournament)
}

/// Jokers that decide whether the Joker Bonus can be offered: those of a round, or in Teams
/// those of a team for so many rounds.
fn jokers_for_modes(kind: ContestKind, options: &Options, rounds: usize) -> usize {
    match kind {
        ContestKind::Teams => crate::party::jokers_for(rounds),
        _ => options.jokers,
    }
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

    /// Name in the file of a contest.
    pub(crate) fn code(self) -> &'static str {
        match self {
            Self::All => "",
            Self::Group(by) => by.code(),
            Self::Year => "year",
            Self::Playlist => "playlist",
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
    /// The teams choose who of them sings. Otherwise it is whoever has sung least.
    pub choose_singers: bool,
    /// Only for Tic Tac Toe, and only for the Tournament.
    pub board: BoardRules,
    pub bracket: BracketRules,
    /// Tournament with fresh groups after each phase.
    pub groups: bool,
    /// Code of the difficulty, the same for everybody.
    pub difficulty: String,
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
            choose_singers: false,
            board: BoardRules::default(),
            bracket: BracketRules::default(),
            groups: false,
            difficulty: rsing_library::DEFAULT_DIFFICULTY.to_string(),
            source: Source::All,
        }
    }
}

impl Options {
    pub fn from_settings(settings: &Settings, party: bool) -> Self {
        Self::for_kind(settings, settings_kind(party))
    }

    /// The independent choices of one contest, before its source is resolved
    /// against the current folders and playlists.
    pub fn for_kind(settings: &Settings, kind: ContestKind) -> Self {
        let board = matches!(kind, ContestKind::Tournament | ContestKind::TicTacToe);
        let mut options = Self {
            modes: modes_for(settings, kind),
            duel_share: settings.duel_share,
            jokers: match kind {
                ContestKind::Single => settings.challenge_jokers as usize,
                _ => kind
                    .jokers()
                    .map_or(settings.challenge_jokers as usize, |(_, default)| default),
            },
            handicap: settings.contest_handicap,
            drawn_pairs: settings.drawn_pairs,
            aborted_counts: settings.aborted_counts && !board,
            points_by_score: settings.points_by_score,
            medley_tagged: settings.medley_tagged,
            difficulty: settings.difficulty.clone(),
            ..Default::default()
        };
        if let Some(prefs) = settings.contest_setups.kinds.get(kind.code()) {
            if let Some((range, _)) = kind.jokers() {
                options.jokers = prefs.jokers.unwrap_or(options.jokers).min(*range.end());
            }
            options.handicap = prefs.handicap.unwrap_or(options.handicap);
            if let Some(code) = &prefs.difficulty {
                options.difficulty.clone_from(code);
            }
            options.choose_singers = prefs.choose_singers && kind.limits().teams.is_some();
            options.board.size = prefs.board_size.unwrap_or(3).clamp(3, 5);
            options.board.hidden_modes = prefs.hidden_modes;
            options.bracket.third_place = prefs.third_place.unwrap_or(true);
            options.bracket.best_of_three = prefs.best_of_three;
            options.bracket.consolation = prefs.consolation;
            options.groups = kind == ContestKind::Tournament && prefs.groups;
        }
        options
    }

    /// The selected modes that a contest can offer. Without any of them, every round is a
    /// normal duel.
    pub fn playable_modes(&self, with: Conditions) -> Vec<Mode> {
        let modes = self.modes.iter().copied();
        modes.filter(|mode| mode.playable(with)).collect()
    }

    /// The modes of `count` rounds, as far as they can be played, and the ones that added
    /// rounds get before one comes a second time.
    pub(crate) fn deal_modes(
        &self,
        with: Conditions,
        count: usize,
        seed: u64,
    ) -> (Vec<Mode>, Vec<Mode>) {
        crate::rules::deal_modes(&self.playable_modes(with), self.duel_share, count, seed)
    }
}

fn settings_kind(party: bool) -> ContestKind {
    if party {
        ContestKind::Teams
    } else {
        ContestKind::Single
    }
}

/// The two mode selectors on the settings page.
pub fn selected_modes(settings: &Settings, party: bool) -> Vec<Mode> {
    modes_for(settings, settings_kind(party))
}

fn modes_for(settings: &Settings, kind: ContestKind) -> Vec<Mode> {
    let own = settings
        .contest_setups
        .kinds
        .get(kind.code())
        .and_then(|setup| setup.modes.as_ref());
    let codes = match (own, kind) {
        (Some(codes), _) => codes,
        (None, ContestKind::Single) => &settings.challenge_modes,
        (None, ContestKind::Teams) => match &settings.party_modes {
            Some(codes) => codes,
            None => return Mode::standard_selection(),
        },
        _ => return Vec::new(),
    };
    let modes: Vec<_> = codes
        .iter()
        .filter_map(|code| Mode::from_code(code))
        .collect();
    // Whoever chose only modes of a later version wants modes.
    if kind == ContestKind::Teams && modes.is_empty() && !codes.is_empty() {
        return Mode::standard_selection();
    }
    modes
}

pub fn save_modes(settings: &mut Settings, party: bool, modes: &[Mode]) {
    save_modes_for(settings, settings_kind(party), modes);
}

/// Preserve legacy values for 1.4.2. The standard selection of Teams can
/// follow future additions when there is no older selection to override.
pub fn save_modes_for(settings: &mut Settings, kind: ContestKind, modes: &[Mode]) {
    let use_default = match kind {
        ContestKind::Teams => settings.party_modes.is_none() && modes == Mode::standard_selection(),
        ContestKind::Single => settings.challenge_modes.is_empty() && modes.is_empty(),
        _ => modes.is_empty(),
    };
    let codes = (!use_default).then(|| modes.iter().map(|mode| mode.code().to_string()).collect());
    settings
        .contest_setups
        .edit(kind, |setup| setup.modes = codes);
}

/// Switch a mode on or off. The order is that of the list.
pub fn toggle_mode(modes: &mut Vec<Mode>, mode: Mode) {
    let on = !modes.contains(&mode);
    let chosen = |m: &Mode| if *m == mode { on } else { modes.contains(m) };
    *modes = Mode::ALL.into_iter().filter(chosen).collect();
}

/// Songs that stay out of every draw until the contest ends.
#[derive(Clone, Debug, Default)]
pub struct Deck {
    played: HashSet<usize>,
    broken: HashSet<usize>,
}

impl Deck {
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
    /// Every visible proposal, including songs rejected by any side in this round.
    offered: HashSet<usize>,
    /// Whether a medley could be continued after the last draw.
    has_others: bool,
}

impl Songs {
    /// So many have to be drawn before the round can start.
    pub fn wanted(mode: Mode) -> usize {
        mode.medley().map_or(1, |medley| medley.chosen)
    }

    /// A medley is shorter if no other song can be played any more.
    pub fn complete(&self, mode: Mode) -> bool {
        let last = mode.medley().is_some() && !self.drawn.is_empty() && !self.has_others;
        last || self.drawn.len() >= Self::wanted(mode)
    }

    /// One rule for the visible neighbors, random draws and hidden medley tracks.
    fn available(&self, deck: &Deck, song: &usize) -> bool {
        !deck.played.contains(song)
            && !deck.broken.contains(song)
            && !self.offered.contains(song)
            && !self.surprises.contains(song)
    }

    /// Keep the rest of the medley intact. A playlist may list a song more than once.
    fn can_replace(&self, mode: Mode, pool: &[usize]) -> bool {
        let Some(plan) = mode.medley() else {
            return !pool.is_empty();
        };
        let kept = self.drawn.len().saturating_sub(1) + self.surprises.len();
        let mut distinct = HashSet::new();
        pool.iter()
            .any(|song| distinct.insert(song) && kept + distinct.len() >= plan.songs)
    }

    /// Draw the next song, or another one instead of the last. Recheck even a pool
    /// that was obtained before somebody else exchanged a song.
    pub fn draw(&mut self, mode: Mode, deck: &Deck, pool: &[usize], random: f64) -> bool {
        let pool: Vec<_> = pool
            .iter()
            .copied()
            .filter(|i| self.available(deck, i))
            .collect();
        let replace = self.complete(mode);
        if pool.is_empty() || (replace && !self.can_replace(mode, &pool)) {
            return false;
        }
        let pick = ((random.clamp(0.0, 1.0) * pool.len() as f64) as usize).min(pool.len() - 1);
        let song = pool[pick];
        if replace {
            self.drawn.pop();
        }
        self.drawn.push(song);
        self.offered.insert(song);
        self.has_others = pool.iter().any(|&i| i != song);
        true
    }

    /// Sing this song instead of the drawn one.
    fn exchange(&mut self, song: usize) {
        self.drawn = vec![song];
        self.offered.insert(song);
    }

    /// All songs of a medley, with the surprises. They stay the same if the
    /// round is started again. A small pool gives a shorter medley.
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
            let fresh: Vec<_> = pool
                .iter()
                .copied()
                .filter(|i| self.available(deck, i))
                .collect();
            if fresh.is_empty() {
                break;
            }
            self.surprises.push(fresh[rng.below(fresh.len())]);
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
    }
}

/// Whole evenings of chance.
#[cfg(test)]
mod evening_tests;

#[cfg(test)]
mod pool_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// Enough unique songs even for a long tournament with a second bracket.
    pub(super) const POOL: [usize; 128] = {
        let mut pool = [0; 128];
        let mut i = 0;
        while i < pool.len() {
            pool[i] = i;
            i += 1;
        }
        pool
    };

    #[test]
    fn a_contest_is_what_it_always_was_out_of_the_box() {
        let settings = Settings::default();
        assert_eq!(Options::from_settings(&settings, false), Options::default());
        let party = Options::from_settings(&settings, true);
        assert_eq!(party.modes.len(), 19);
        let with = Conditions {
            singers: 2,
            team_size: 1,
            jokers: 5,
            medley_songs: 0,
            table: true,
        };
        assert_eq!(
            Options::default().deal_modes(with, 40, 1).0,
            [Mode::Duel; 40]
        );
        let drawn = party.deal_modes(with, 40, 1).0;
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
        assert_eq!(
            settings.contest_setups.kinds["teams"]
                .modes
                .as_ref()
                .unwrap()
                .len(),
            19
        );
        assert!(settings.party_modes.is_none());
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
        assert!(settings.challenge_modes.is_empty());
        assert!(Options::for_kind(&settings, ContestKind::League)
            .modes
            .is_empty());
        let mut one = vec![Mode::Blind];
        toggle_mode(&mut one, Mode::Blind);
        assert!(one.is_empty());
        for party in [false, true] {
            save_modes(&mut settings, party, &one);
            assert!(selected_modes(&settings, party).is_empty());
            let with = Conditions {
                singers: 2,
                team_size: 1,
                jokers: 5,
                medley_songs: 20,
                table: true,
            };
            let options = Options::from_settings(&settings, party);
            assert_eq!(options.deal_modes(with, 9, 1).0, [Mode::Duel; 9]);
        }
    }

    #[test]
    fn a_medley_draws_its_songs_one_after_the_other() {
        let (deck, mut songs) = (Deck::default(), Songs::default());
        let pool: Vec<_> = (0..9).collect();
        for i in 0..5 {
            assert!(!songs.complete(Mode::Medley), "{i}");
            assert!(songs.draw(Mode::Medley, &deck, &pool, 0.5));
        }
        assert!(songs.complete(Mode::Medley));
        let before = songs.drawn.clone();
        assert_eq!(before.iter().collect::<HashSet<_>>().len(), 5);
        // Now the last one is replaced.
        assert!(songs.draw(Mode::Medley, &deck, &pool, 0.5));
        assert_eq!(songs.drawn[..4], before[..4]);
        assert_ne!(songs.drawn[4], before[4]);
        assert_eq!(
            songs.medley(Mode::Medley, &pool, &deck, &mut Lcg(1)),
            songs.drawn
        );
    }

    #[test]
    fn the_surprises_of_a_medley_stay_the_same() {
        let (deck, mut songs) = (Deck::default(), Songs::default());
        let pool: Vec<_> = (0..9).collect();
        assert!(songs.draw(Mode::MedleySurprise, &deck, &pool, 0.0));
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
        assert!(songs.draw(Mode::MedleySurprise, &deck, &pool, 0.0));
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
        let draw = |songs: &mut Songs, deck: &Deck| {
            while !songs.complete(Mode::Medley) {
                assert!(songs.draw(Mode::Medley, deck, &pool, 0.3));
            }
        };
        let mut songs = Songs::default();
        draw(&mut songs, &deck);
        assert_eq!(songs.drawn.len(), 5);
        for left in (1..5).rev() {
            let broken = Some(songs.drawn[0]);
            deck.discard(broken);
            songs.remove(broken);
            assert!(songs.complete(Mode::Medley), "{left} songs");
            // There is no other one, not even for a joker.
            assert!(!songs.draw(Mode::Medley, &deck, &pool, 0.3));
            let queue = songs.medley(Mode::Medley, &pool, &deck, &mut Lcg(1));
            assert_eq!((queue.len(), queue), (left, songs.drawn.clone()));
            // The next round knows the broken ones already.
            let mut next = Songs::default();
            draw(&mut next, &deck);
            assert_eq!(next.drawn.len(), left);
        }
        // With no playable songs left the pool stays empty.
        let last = songs.drawn.first().copied();
        deck.discard(last);
        songs.remove(last);
        assert!(!songs.complete(Mode::Medley));
        assert!(!songs.draw(Mode::Medley, &deck, &pool, 0.3));
        assert!(songs.drawn.is_empty());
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
    fn surprises_never_repeat_a_song_even_if_the_medley_becomes_shorter() {
        for seed in 0..20 {
            let (mut deck, mut songs) = (Deck::default(), Songs::default());
            let pool: Vec<_> = (0..10).collect();
            deck.play(5..10);
            assert!(songs.draw(Mode::MedleySurprise, &deck, &pool, 0.0));
            let mut queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(seed));
            queue.sort_unstable();
            assert_eq!(queue, [0, 1, 2, 3, 4], "{seed}");
            deck.play([1, 2]);
            let mut songs = Songs::default();
            assert!(songs.draw(Mode::MedleySurprise, &deck, &pool, 0.0));
            let queue = songs.medley(Mode::MedleySurprise, &pool, &deck, &mut Lcg(seed));
            assert_eq!(queue.len(), 3);
            assert!([0, 3, 4].iter().all(|song| queue.contains(song)));
        }
    }

    pub(super) fn song() -> SongIndexEntry {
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
