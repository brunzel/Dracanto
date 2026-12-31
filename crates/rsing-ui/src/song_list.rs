//! The song list of the selection screen: groups, order, search, shuffle bag
//! and fast browsing. Pure state; the application draws it and feeds it.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};

use rsing_library::search::{fold, song_year, FactWords, Hit, Reasons, SongQuery};
use rsing_library::stats::SongHistory;
use rsing_library::{GroupBy, SongIndexEntry, SongSort, UNCATEGORIZED};

use crate::i18n::tr;
use crate::rng::Lcg;
use crate::screens::{CarouselState, CAROUSEL_MOVE_TAU_MS, CAROUSEL_RANDOM_TAU_MS};

/// A chart counts as new for this long after its file was written.
const NEW_SECONDS: i64 = 30 * 24 * 60 * 60;
const MOST_SUNG: usize = 50;
/// Letters that hardly repeat, like Chinese characters, share a section until
/// it has this many songs. So does a list without letters.
const SECTION_SONGS: usize = 10;

/// What a tab of the song selection shows. Its code tells it from others: the
/// spelling of a label can change with the first song.
#[derive(Clone, Debug)]
pub enum Group {
    Favourites,
    New,
    NeverSung,
    MostSung,
    Duets,
    All,
    /// A list of the player, in the order that the player gave it.
    Playlist {
        /// `/playlist/Party`, for the settings.
        code: String,
        name: String,
    },
    Folder(String),
    /// Songs with one value of something else than the folder.
    Shared {
        /// `/genre/pop`, for the settings.
        code: String,
        /// Empty for songs that do not say it.
        label: String,
    },
}

impl PartialEq for Group {
    fn eq(&self, other: &Self) -> bool {
        self.code() == other.code()
    }
}

impl Eq for Group {}

impl Group {
    pub fn playlist(name: &str) -> Self {
        Self::Playlist {
            code: format!("/playlist/{name}"),
            name: name.into(),
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::Favourites => tr("Favorites"),
            Self::New => tr("New"),
            Self::NeverSung => tr("Never sung"),
            Self::MostSung => tr("Most sung"),
            Self::Duets => tr("Duets"),
            Self::All => tr("All songs"),
            Self::Folder(name) if name == UNCATEGORIZED => tr("Uncategorized"),
            Self::Folder(name) | Self::Playlist { name, .. } => name,
            Self::Shared { label, .. } if label.is_empty() => tr("Unknown"),
            Self::Shared { label, .. } => label,
        }
    }

    /// The name in the settings. No folder can have a slash in its name.
    pub fn code(&self) -> &str {
        match self {
            Self::Favourites => "/favourites",
            Self::New => "/new",
            Self::NeverSung => "/never-sung",
            Self::MostSung => "/most-sung",
            Self::Duets => "/duets",
            Self::All => "/all",
            Self::Folder(name) => name,
            Self::Shared { code, .. } | Self::Playlist { code, .. } => code,
        }
    }

    /// Groups that share the whole library among themselves, so that every song
    /// is in one of them.
    pub fn shares_library(&self) -> bool {
        matches!(self, Self::Folder(_) | Self::Shared { .. })
    }

    /// Groups that the game fills itself, in contrast to the user's folders and
    /// playlists.
    pub fn smart(&self) -> bool {
        !self.shares_library() && !self.is_playlist()
    }

    pub fn is_playlist(&self) -> bool {
        matches!(self, Self::Playlist { .. })
    }
}

#[derive(Clone, Debug)]
struct Tab {
    group: Group,
    songs: Vec<usize>,
}

/// What the groups and the order are built from, apart from the songs.
pub struct ListContext<'a> {
    pub favourites: &'a BTreeSet<String>,
    /// `None` while the history is loading or unavailable.
    pub history: Option<&'a SongHistory>,
    /// Entry of `DIFFICULTIES` whose best scores count.
    pub level: usize,
    /// Seconds since 1970.
    pub now: i64,
}

/// Names and facts of one song, prepared once per library.
#[derive(Clone, Debug)]
struct Names {
    /// Folded for the search.
    title: String,
    artist: String,
    /// Folded for the order: without leading signs, kana in one alphabet.
    by_title: String,
    by_artist: String,
    facts: FactWords,
}

impl Names {
    fn new(song: &SongIndexEntry) -> Self {
        let (title, artist) = (fold(&song.title), fold(&song.artist));
        Self {
            by_title: order_name(&title),
            by_artist: order_name(&artist),
            facts: FactWords::new(&song.metadata),
            title,
            artist,
        }
    }
}

/// Artist and title of a song as they decide the order of a list.
pub(crate) fn sorted_by(song: &SongIndexEntry) -> [String; 2] {
    [&song.artist, &song.title].map(|name| order_name(&fold(name)))
}

fn order_name(folded: &str) -> String {
    let start = folded.find(char::is_alphanumeric).unwrap_or(0);
    folded[start..]
        .chars()
        .map(|c| match c {
            'ァ'..='ヶ' => char::from_u32(c as u32 - 0x60).unwrap_or(c),
            c => c,
        })
        .collect()
}

/// The heading of a name in an index: its letter, `#` for a number, the
/// initial consonant in Korean and the row of the syllabary in Japanese.
fn initial(name: &str) -> String {
    const JAMO: &str = "ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎ";
    const ROWS: [(char, char); 10] = [
        ('わ', 'ゎ'),
        ('ら', 'ら'),
        ('や', 'ゃ'),
        ('ま', 'ま'),
        ('は', 'は'),
        ('な', 'な'),
        ('た', 'た'),
        ('さ', 'さ'),
        ('か', 'か'),
        ('あ', 'ぁ'),
    ];
    match name.chars().next() {
        Some('가'..='힣') => {
            let syllable = name
                .chars()
                .next()
                .map_or(0, |c| c as usize - '가' as usize);
            JAMO.chars().nth(syllable / 588).into_iter().collect()
        }
        Some(c @ 'ぁ'..='ん') => ROWS
            .iter()
            .find(|(_, first)| c >= *first)
            .map(|(row, _)| *row)
            .into_iter()
            .collect(),
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        _ => "#".into(),
    }
}

/// The same with one letter for all Chinese characters: a group for each would be no help.
fn letter(name: &str) -> String {
    match initial(name) {
        letter if is_han(&letter) => "漢".into(),
        letter => letter,
    }
}

fn is_han(heading: &str) -> bool {
    heading
        .chars()
        .next()
        .is_some_and(|c| matches!(c, '\u{3400}'..='\u{4dbf}' | '\u{4e00}'..='\u{9fff}' | '\u{f900}'..='\u{faff}'))
}

/// Song-select navigation model: one group at a time in the chosen order, an
/// optional search in names, facts and lyrics across all groups, and shuffle-bag
/// random selection. The visible songs are kept until something changes them,
/// so a frame costs the same for ten songs as for ten thousand.
#[derive(Default)]
pub struct SongSelectState {
    pub medley_only: bool,
    /// Only what a Challenge can draw, see [`suits_challenge`].
    pub challenge_only: bool,
    excluded_indices: Vec<usize>,
    /// Folder names in first-appearance order, each with a song that is offered.
    /// Challenge draws from them.
    pub categories: Vec<String>,
    tabs: Vec<Tab>,
    pub group_index: usize,
    /// Cursor within the visible songs.
    pub cursor: usize,
    /// Search text (empty = off); see [`fold`] for what counts as equal.
    pub filter: String,
    pub carousel: CarouselState,
    pub sort: SongSort,
    /// What the groups behind the smart ones stand for.
    pub group_by: GroupBy,
    /// The playlists with their songs, for the next [`Self::refresh`].
    pub playlists: Vec<(String, Vec<usize>)>,
    /// The search leaves the lyrics alone.
    pub without_lyrics: bool,
    /// Only songs whose chart names its medley excerpt, see [`suits_medley`].
    tagged_only: bool,
    /// Where the songs stand in a random order.
    shuffled: Vec<u64>,
    names: Vec<Names>,
    /// Best score per song at the current difficulty, for the order.
    best: Vec<Option<i64>>,
    plays: Vec<u32>,
    visible: Vec<usize>,
    /// Library indices already focused in the current shuffle cycle. A group
    /// starts over only after every one of its songs was seen.
    seen: HashSet<usize>,
    /// The song before the search started, and whether the user chose one of
    /// the results since the last typed letter.
    before_search: Option<usize>,
    picked: bool,
    /// Songs that lost their mark while the favourites are on screen.
    unmarked: Vec<usize>,
    /// Direction of the last step, for loading covers ahead.
    pub travel: i32,
    /// The remembered place was looked up.
    pub placed: bool,
    grouped: bool,
}

impl SongSelectState {
    pub fn new(songs: &[SongIndexEntry]) -> Self {
        let mut state = SongSelectState {
            categories: folders(songs.iter()),
            names: songs.iter().map(Names::new).collect(),
            best: vec![None; songs.len()],
            plays: vec![0; songs.len()],
            travel: 1,
            ..Default::default()
        };
        state.tabs = state.library_tabs(songs);
        state.rebuild(songs);
        state.mark_current_seen();
        state
    }

    /// Only the songs that have a medley part.
    pub fn for_medley(songs: &[SongIndexEntry]) -> Self {
        Self::for_medley_of(songs, false)
    }

    /// The same. With `tagged_only`, the chart has to name the part.
    pub fn for_medley_of(songs: &[SongIndexEntry], tagged_only: bool) -> Self {
        let mut state = Self::new(songs);
        state.medley_only = true;
        state.tagged_only = tagged_only;
        state.placed = true;
        state.limit(songs);
        state
    }

    /// Only the songs and folders that a Challenge can draw.
    pub fn for_challenge(songs: &[SongIndexEntry]) -> Self {
        let mut state = Self::new(songs);
        state.challenge_only = true;
        state.limit(songs);
        state
    }

    /// The same kind of list for a library that has just been read.
    pub fn for_library(&self, songs: &[SongIndexEntry]) -> Self {
        match (self.medley_only, self.challenge_only) {
            (true, _) => Self::for_medley_of(songs, self.tagged_only),
            (_, true) => Self::for_challenge(songs),
            _ => Self::new(songs),
        }
    }

    /// Drop the folders in which nothing is offered, and start the list again.
    fn limit(&mut self, songs: &[SongIndexEntry]) {
        self.categories = folders(songs.iter().filter(|song| self.offers(song)));
        self.seen.clear();
        self.tabs = self.library_tabs(songs);
        self.rebuild(songs);
        self.mark_current_seen();
    }

    /// The groups that share all offered songs among themselves.
    fn library_tabs(&self, songs: &[SongIndexEntry]) -> Vec<Tab> {
        if self.group_by == GroupBy::Folder {
            return self.folder_tabs(songs);
        }
        let offered = songs.iter().enumerate().filter(|(_, s)| self.offers(s));
        let groups = shared_groups(offered.map(|(index, song)| {
            let artist = &self.names[index].by_artist;
            (index, shared_values(self.group_by, song, artist))
        }));
        let tab = |(key, (value, songs)): (String, (String, Vec<usize>))| Tab {
            group: Group::Shared {
                code: format!("/{}/{key}", self.group_by.code()),
                label: value_label(self.group_by, value),
            },
            songs,
        };
        groups.into_iter().map(tab).collect()
    }

    fn folder_tabs(&self, songs: &[SongIndexEntry]) -> Vec<Tab> {
        let mut by_folder: HashMap<&str, Vec<usize>> = HashMap::new();
        for (index, song) in songs.iter().enumerate() {
            if self.offers(song) {
                by_folder.entry(category_of(song)).or_default().push(index);
            }
        }
        self.categories
            .iter()
            .filter_map(|name| {
                Some(Tab {
                    songs: by_folder.remove(name.as_str())?,
                    group: Group::Folder(name.clone()),
                })
            })
            .collect()
    }

    /// Fill the groups with what is known now. Called on entering the screen
    /// only: a list that changes under the cursor would take the song away.
    pub fn refresh(&mut self, songs: &[SongIndexEntry], context: &ListContext) {
        // The first visit starts with the whole library, not with a folder.
        let returning = std::mem::replace(&mut self.grouped, true);
        let group = self.kept_group().filter(|_| returning);
        let song = self.selected(songs).filter(|_| returning);
        let past = |song: &SongIndexEntry| context.history.and_then(|h| h.get(&song.facts.key));
        self.plays = songs
            .iter()
            .map(|s| past(s).map_or(0, |p| p.plays))
            .collect();
        self.best = songs
            .iter()
            .map(|s| Some(past(s)?.top(context.level)?.score))
            .collect();
        self.unmarked.clear();

        let offered: Vec<usize> = (0..songs.len())
            .filter(|&i| self.offers(&songs[i]))
            .collect();
        let pick = |keep: &dyn Fn(usize) -> bool| {
            offered
                .iter()
                .copied()
                .filter(|&i| keep(i))
                .collect::<Vec<_>>()
        };
        let mut most = pick(&|i| self.plays[i] > 0);
        most.sort_by_key(|&i| std::cmp::Reverse(self.plays[i]));
        most.truncate(MOST_SUNG);
        let mut tabs: Vec<Tab> = [
            (
                Group::Favourites,
                pick(&|i| context.favourites.contains(&songs[i].facts.key)),
            ),
            (
                Group::New,
                pick(&|i| (context.now - songs[i].facts.changed).abs() < NEW_SECONDS),
            ),
            (
                Group::NeverSung,
                pick(&|i| context.history.is_some() && self.plays[i] == 0),
            ),
            (Group::MostSung, most),
            (Group::Duets, pick(&|i| songs[i].facts.duet)),
        ]
        .into_iter()
        // Where every song is new, unsung or a duet, the group says nothing.
        .filter(|(group, list)| {
            let of_some = matches!(group, Group::New | Group::NeverSung | Group::Duets);
            !list.is_empty() && (!of_some || list.len() < offered.len())
        })
        .map(|(group, songs)| Tab { group, songs })
        .collect();
        tabs.extend(self.other_tabs(songs));
        self.tabs = tabs;
        // A search shows its results whatever the group below it is.
        let group = group.filter(|group| !self.filter.is_empty() || remains(songs, group, song));
        self.enter(songs, group.as_ref(), song);
    }

    /// The groups that do not depend on marks and results: the whole library, the
    /// playlists, and the groups that share the library.
    fn other_tabs(&self, songs: &[SongIndexEntry]) -> Vec<Tab> {
        let offered = |i: &usize| songs.get(*i).is_some_and(|song| self.offers(song));
        let shared = self.library_tabs(songs);
        let mut tabs = Vec::new();
        if shared.len() > 1 {
            tabs.push(Tab {
                group: Group::All,
                songs: (0..songs.len()).filter(offered).collect(),
            });
        }
        let lists = self.playlists.iter().map(|(name, listed)| Tab {
            group: Group::playlist(name),
            songs: listed.iter().copied().filter(offered).collect(),
        });
        tabs.extend(lists.filter(|tab| !tab.songs.is_empty()));
        tabs.extend(shared);
        tabs
    }

    /// The group to return to when the groups are made again. If a single one has
    /// the whole library, it stands for all songs.
    fn kept_group(&self) -> Option<Group> {
        let group = self.group()?;
        let shared = self.tabs.iter().filter(|tab| tab.group.shares_library());
        if group.shares_library() && shared.count() == 1 {
            return Some(Group::All);
        }
        Some(group.clone())
    }

    /// Other groups for the library. The groups that the game fills stay as they
    /// are, also with songs that have just lost their mark, and the selected song
    /// stays selected.
    pub fn set_grouping(&mut self, by: GroupBy, songs: &[SongIndexEntry]) {
        self.group_by = by;
        self.renew_groups(songs);
    }

    /// The playlists have changed. Nothing else does.
    pub fn set_playlists(&mut self, lists: Vec<(String, Vec<usize>)>, songs: &[SongIndexEntry]) {
        self.playlists = lists;
        self.renew_groups(songs);
    }

    /// Whether this playlist shows the song, by its chart or by its name.
    pub fn playlist_has(&self, name: &str, song: usize) -> bool {
        let mut lists = self.playlists.iter();
        lists.any(|(list, songs)| list == name && songs.contains(&song))
    }

    fn renew_groups(&mut self, songs: &[SongIndexEntry]) {
        let (group, song) = (self.kept_group(), self.selected(songs));
        self.tabs
            .retain(|tab| tab.group.smart() && tab.group != Group::All);
        let others = self.other_tabs(songs);
        self.tabs.extend(others);
        self.enter(songs, group.as_ref(), song);
    }

    /// The songs were read again, and `place` knows where each of them is now. Group,
    /// search and selected song stay, and [`Self::refresh`] has to fill the groups. If the
    /// selected song is gone, the next one takes its place.
    pub fn follow(&mut self, songs: &[SongIndexEntry], place: impl Fn(usize) -> Option<usize>) {
        let selected = (0..self.visible.len())
            .map(|step| self.visible[(self.cursor + step) % self.visible.len()])
            .find_map(&place);
        let moved = |list: &[usize]| list.iter().filter_map(|&song| place(song)).collect();
        self.visible = moved(&self.visible);
        for list in [&mut self.excluded_indices, &mut self.unmarked] {
            *list = moved(list);
        }
        for tab in &mut self.tabs {
            tab.songs = moved(&tab.songs);
        }
        self.seen = self.seen.iter().filter_map(|&song| place(song)).collect();
        self.before_search = self.before_search.and_then(&place);
        self.cursor = selected.and_then(|song| self.position(song)).unwrap_or(0);

        let random = std::mem::take(&mut self.shuffled);
        if !random.is_empty() {
            let mut new = Lcg::from_system();
            self.shuffled = songs.iter().map(|_| new.next_u64()).collect();
            for (song, random) in random.into_iter().enumerate() {
                if let Some(song) = place(song) {
                    self.shuffled[song] = random;
                }
            }
        }
        self.names = songs.iter().map(Names::new).collect();
        self.best = vec![None; songs.len()];
        self.plays = vec![0; songs.len()];
        self.categories = folders(songs.iter().filter(|song| self.offers(song)));
    }

    /// An edit changed this song. Groups and order follow when the list opens
    /// again.
    pub fn renew(&mut self, songs: &[SongIndexEntry], index: usize) {
        if let (Some(names), Some(song)) = (self.names.get_mut(index), songs.get(index)) {
            *names = Names::new(song);
        }
    }

    /// Return to where the settings left the list.
    pub fn restore(&mut self, songs: &[SongIndexEntry], group: &str, key: &str) {
        let tab = self.tabs.iter().find(|t| t.group.code() == group);
        let is_song = |i: &usize| !key.is_empty() && songs[*i].facts.key == key;
        // A copy of the chart in another folder has the same key.
        let here = tab.and_then(|tab| tab.songs.iter().copied().find(is_song));
        let song = here.or_else(|| (0..songs.len()).find(is_song));
        let group = tab.map(|t| t.group.clone());
        let group = group.filter(|group| remains(songs, group, song));
        self.cursor = 0;
        self.enter(songs, group.as_ref(), song);
    }

    /// Names for [`Self::restore`]: the group and the key of the selected song.
    pub fn place(&self, songs: &[SongIndexEntry]) -> Option<(String, String)> {
        let song = self.selected(songs)?;
        // A search result can be from anywhere.
        let group = self.tabs.get(self.group_index);
        let group = group.filter(|tab| tab.songs.contains(&song));
        let group = group.or_else(|| self.home(Some(song)));
        let group = group.map_or(String::new(), |tab| tab.group.code().to_string());
        Some((group, songs[song].facts.key.clone()))
    }

    /// The first group with the song that is one of the library.
    fn home(&self, song: Option<usize>) -> Option<&Tab> {
        let mut own = self.tabs.iter().filter(|tab| tab.group.shares_library());
        own.find(|tab| song.is_some_and(|song| tab.songs.contains(&song)))
    }

    /// Show `group`, or without it the folder of `song`, or the whole library,
    /// with the cursor on `song` where it is listed.
    fn enter(&mut self, songs: &[SongIndexEntry], group: Option<&Group>, song: Option<usize>) {
        let folder = self.home(song).map(|tab| tab.group.clone());
        self.group_index = [group, folder.as_ref()]
            .into_iter()
            .flatten()
            .find_map(|wanted| self.tabs.iter().position(|t| t.group == *wanted))
            .or_else(|| self.tabs.iter().position(|t| t.group == Group::All))
            // A single folder is the whole library, and no other group is.
            .or_else(|| self.tabs.iter().position(|t| t.group.shares_library()))
            .unwrap_or(0);
        self.rebuild(songs);
        self.cursor = song
            .and_then(|song| self.position(song))
            .unwrap_or(self.cursor.min(self.visible.len().saturating_sub(1)));
        self.carousel.reset();
        self.mark_current_seen();
    }

    pub fn groups(&self) -> impl ExactSizeIterator<Item = &Group> {
        self.tabs.iter().map(|tab| &tab.group)
    }

    /// Every group with its library indices, a playlist in the order of the player.
    pub fn shelves(&self) -> impl Iterator<Item = (&Group, &[usize])> {
        self.tabs
            .iter()
            .map(|tab| (&tab.group, tab.songs.as_slice()))
    }

    pub fn group(&self) -> Option<&Group> {
        self.tabs.get(self.group_index).map(|tab| &tab.group)
    }

    /// A search spans all groups, so there is no previous or next group.
    pub fn can_change_group(&self) -> bool {
        self.filter.is_empty() && self.tabs.len() > 1
    }

    /// The most sung songs are a ranking and a playlist has the order of the
    /// player, everything else can be sorted.
    pub fn sortable(&self) -> bool {
        let ranked = |group: &Group| *group == Group::MostSung || group.is_playlist();
        !self.filter.is_empty() || !self.group().is_some_and(ranked)
    }

    /// Number of songs that a search has found.
    pub fn search_hits(&self) -> Option<usize> {
        let searching = !SongQuery::new(&self.filter).is_empty();
        searching.then_some(self.visible.len())
    }

    /// Why the search has found this song, to color it.
    pub fn reasons(&self, song: &SongIndexEntry) -> Reasons {
        if self.filter.is_empty() {
            return Reasons::default();
        }
        let lyrics = Some(&song.lyrics).filter(|_| !self.without_lyrics);
        let query = SongQuery::new(&self.filter);
        query.reasons(&song.title, &song.artist, &song.metadata, lyrics)
    }

    /// Show the group with this code, if there is one, and stay on the song.
    pub fn show_group(&mut self, songs: &[SongIndexEntry], code: &str) -> bool {
        let tab = self.tabs.iter().find(|tab| tab.group.code() == code);
        let Some(group) = tab.map(|tab| tab.group.clone()) else {
            return false;
        };
        let song = self.selected(songs);
        if self.group() != Some(&group) {
            self.drop_unmarked();
        }
        self.filter.clear();
        self.cursor = 0;
        self.enter(songs, Some(&group), song);
        true
    }

    /// Library indices of the songs that can be navigated, in their order.
    pub fn visible_indices(&self) -> &[usize] {
        &self.visible
    }

    pub fn visible<'a>(&self, songs: &'a [SongIndexEntry]) -> Vec<&'a SongIndexEntry> {
        self.visible.iter().filter_map(|&i| songs.get(i)).collect()
    }

    /// The library index of the selected song (None when nothing matches).
    pub fn selected(&self, songs: &[SongIndexEntry]) -> Option<usize> {
        self.visible
            .get(self.cursor)
            .copied()
            .filter(|&index| index < songs.len())
    }

    fn position(&self, song: usize) -> Option<usize> {
        self.visible.iter().position(|&index| index == song)
    }

    /// Search across all groups. Ending the search returns to the song before
    /// it, unless the user went to one of the results.
    pub fn set_filter(&mut self, text: String, songs: &[SongIndexEntry]) {
        if text == self.filter {
            return;
        }
        let selected = self.selected(songs);
        if self.filter.is_empty() {
            self.before_search = selected;
        }
        let chosen = if std::mem::take(&mut self.picked) {
            selected
        } else {
            self.before_search
        };
        self.filter = text;
        self.cursor = 0;
        if self.filter.is_empty() {
            let group = self.group().cloned();
            let listed = |tab: &Tab| chosen.is_none_or(|song| tab.songs.contains(&song));
            let stays = self.tabs.get(self.group_index).is_some_and(listed);
            self.enter(songs, group.filter(|_| stays).as_ref(), chosen);
            self.before_search = None;
        } else {
            self.rebuild(songs);
            self.carousel.reset();
            self.mark_current_seen();
        }
    }

    /// Left/right: wrap within the visible songs.
    pub fn move_cursor(&mut self, delta: i32, songs: &[SongIndexEntry]) {
        let n = self.visible.len() as i64;
        if n > 0 && !songs.is_empty() {
            self.travel = delta.signum();
            self.go_to((self.cursor as i64 + i64::from(delta)).rem_euclid(n) as usize);
        }
    }

    /// Steps of a held key. They end at the first and last song: at full speed
    /// nobody could tell that the list has started over.
    pub fn browse(&mut self, steps: i32) {
        if let Some(last) = self.visible.len().checked_sub(1) {
            self.travel = steps.signum();
            self.go_to((self.cursor as i64 + i64::from(steps)).clamp(0, last as i64) as usize);
        }
    }

    pub fn go_to_end(&mut self, last: bool) {
        if !self.visible.is_empty() {
            self.travel = if last { -1 } else { 1 };
            self.go_to(if last { self.visible.len() - 1 } else { 0 });
        }
    }

    fn go_to(&mut self, position: usize) {
        self.picked |= position != self.cursor;
        self.cursor = position;
        self.carousel.tau_ms = CAROUSEL_MOVE_TAU_MS;
        self.mark_current_seen();
    }

    /// Page keys: to the next heading of the index, or back to the start of
    /// the current one and then to the one before.
    pub fn jump(&mut self, direction: i32, songs: &[SongIndexEntry]) {
        if let Some(target) = next_start(&self.sections(songs), self.cursor, direction) {
            self.travel = direction.signum();
            self.go_to(target);
        }
    }

    fn sections(&self, songs: &[SongIndexEntry]) -> Vec<usize> {
        let mut starts: Vec<usize> = Vec::new();
        let mut current = String::new();
        for (position, &index) in self.visible.iter().enumerate() {
            let heading = self.section(songs, index);
            let few = |start: &usize| position - start < SECTION_SONGS;
            let together = match starts.last() {
                None => false,
                Some(_) if heading == current && !heading.is_empty() => true,
                Some(start) => {
                    few(start) && (heading.is_empty() || is_han(&heading) && is_han(&current))
                }
            };
            if !together {
                starts.push(position);
                current = heading;
            }
        }
        starts
    }

    /// What songs under one heading have in common; empty for a ranking.
    fn section(&self, songs: &[SongIndexEntry], index: usize) -> String {
        if !self.sortable() {
            return String::new();
        }
        match self.sort {
            SongSort::Artist => initial(&self.names[index].by_artist),
            SongSort::Title => initial(&self.names[index].by_title),
            SongSort::Year => match songs[index].metadata.year {
                Some(year) => format!("{}", year.div_euclid(10)),
                None => "?".into(),
            },
            SongSort::Length => format!("{}", songs[index].facts.length_ms as u64 / 60_000),
            SongSort::Best => match self.best[index] {
                Some(score) => format!("{}", score / 1000),
                None => "?".into(),
            },
            // Nothing stands together, so the page keys go in even steps.
            SongSort::Random => String::new(),
        }
    }

    /// The sorted property of the selected song, short enough for a glance
    /// while the list flies past.
    pub fn heading(&self, songs: &[SongIndexEntry]) -> String {
        let Some(index) = self.selected(songs) else {
            return String::new();
        };
        let place = || (self.cursor + 1).to_string();
        if !self.sortable() {
            return match self.group() {
                Some(Group::MostSung) => format!("{}×", self.plays[index]),
                _ => place(),
            };
        }
        let unknown = || "–".to_string();
        match self.sort {
            SongSort::Artist | SongSort::Title => self.section(songs, index),
            SongSort::Year => songs[index]
                .metadata
                .year
                .map_or_else(unknown, |year| year.to_string()),
            SongSort::Length => clock(songs[index].facts.length_ms),
            SongSort::Best => self.best[index].map_or_else(unknown, crate::starlight::score_label),
            SongSort::Random => place(),
        }
    }

    /// Change the order and stay on the selected song.
    pub fn set_sort(&mut self, sort: SongSort, songs: &[SongIndexEntry]) {
        if self.sort == sort {
            return;
        }
        self.sort = sort;
        self.shuffled.clear();
        let song = self.selected(songs);
        self.rebuild(songs);
        self.cursor = song.and_then(|song| self.position(song)).unwrap_or(0);
        self.carousel.reset();
    }

    /// Show a mark of the selected song at once. A song that loses it stays
    /// among the favourites until the group is left, so that a slip can be
    /// taken back.
    pub fn mark_favourite(&mut self, songs: &[SongIndexEntry], index: usize, marked: bool) {
        let song = self.selected(songs);
        self.unmarked.retain(|&i| i != index);
        let tab = self.tabs.iter().position(|t| t.group == Group::Favourites);
        match (tab, marked) {
            (Some(tab), true) => {
                let list = &mut self.tabs[tab].songs;
                if let Err(at) = list.binary_search(&index) {
                    list.insert(at, index);
                }
            }
            (None, true) => {
                let tab = Tab {
                    group: Group::Favourites,
                    songs: vec![index],
                };
                self.tabs.insert(0, tab);
                self.group_index += 1;
            }
            (Some(tab), false) => {
                self.unmarked.push(index);
                if tab != self.group_index {
                    self.drop_unmarked();
                }
            }
            (None, false) => {}
        }
        self.rebuild(songs);
        self.cursor = song.and_then(|song| self.position(song)).unwrap_or(0);
    }

    fn drop_unmarked(&mut self) {
        let unmarked = std::mem::take(&mut self.unmarked);
        let Some(at) = self.tabs.iter().position(|t| t.group == Group::Favourites) else {
            return;
        };
        self.tabs[at].songs.retain(|i| !unmarked.contains(i));
        if self.tabs[at].songs.is_empty() {
            self.tabs.remove(at);
            self.group_index -= usize::from(self.group_index > at);
        }
    }

    /// Hide queued songs while retaining the current song, or its next available
    /// successor when removed.
    pub fn set_queued_songs(&mut self, songs: &[SongIndexEntry], queued: &[usize]) {
        let previous = std::mem::take(&mut self.visible);
        let next = (0..previous.len())
            .map(|offset| previous[(self.cursor + offset) % previous.len()])
            .find(|index| !queued.contains(index));
        self.excluded_indices = queued.to_vec();
        self.rebuild(songs);
        self.cursor = next.and_then(|index| self.position(index)).unwrap_or(0);
        self.carousel.reset();
        self.mark_current_seen();
    }

    /// Up/down: change the group (no-op during a search). The selected song
    /// stays selected if the new group has it, otherwise the first one is.
    pub fn move_category(&mut self, delta: i32, songs: &[SongIndexEntry]) {
        let n = self.tabs.len() as i64;
        if !self.filter.is_empty() || n == 0 {
            return;
        }
        let wanted = (self.group_index as i64 + i64::from(delta)).rem_euclid(n) as usize;
        self.show_tab(wanted, songs);
    }

    /// Steps of a held key. As among the songs, they end at the first and last group.
    pub fn browse_categories(&mut self, steps: i32, songs: &[SongIndexEntry]) {
        if let Some(last) = self.tabs.len().checked_sub(1) {
            let wanted = self.group_index as i64 + i64::from(steps);
            self.show_tab(wanted.clamp(0, last as i64) as usize, songs);
        }
    }

    /// Shift and up/down: to the first group with the next letter, or back to the start
    /// of this letter and then to the one before.
    pub fn jump_category(&mut self, direction: i32, songs: &[SongIndexEntry]) {
        let mut starts = Vec::new();
        let mut current = None;
        for (at, tab) in self.tabs.iter().enumerate() {
            // The groups that the game fills stand together, and so do the playlists.
            let kind = (tab.group.shares_library(), tab.group.is_playlist());
            let section = Some((kind, group_letter(&tab.group)));
            if section != current {
                starts.push(at);
                current = section;
            }
        }
        if let Some(target) = next_start(&starts, self.group_index, direction) {
            self.show_tab(target, songs);
        }
    }

    /// The letter of the shown group for a glance. Years and medley parts have none.
    pub fn category_heading(&self) -> String {
        let letters = !matches!(self.group_by, GroupBy::Decade | GroupBy::Medley);
        let group = self.group().filter(|_| letters);
        group.map_or(String::new(), group_letter)
    }

    fn show_tab(&mut self, wanted: usize, songs: &[SongIndexEntry]) {
        if wanted == self.group_index || !self.filter.is_empty() {
            return;
        }
        let song = self.selected(songs);
        let group = self.tabs[wanted].group.clone();
        self.drop_unmarked();
        self.cursor = 0;
        self.enter(songs, Some(&group), song);
    }

    /// Tab: pick an unseen song of the group. Songs reached by hand count as
    /// seen too. Once every song had its turn, the group starts over. Search
    /// results use the same knowledge but never start a group over.
    pub fn random_select(&mut self, songs: &[SongIndexEntry], rng: &mut dyn FnMut() -> f64) {
        if self.selected(songs).is_none() {
            return;
        }
        // The selected song is no news, whichever bag is used.
        let others = |list: &Self| {
            (0..list.visible.len())
                .filter(|&at| at != list.cursor || list.visible.len() == 1)
                .collect::<Vec<_>>()
        };
        let mut candidates = others(self);
        candidates.retain(|&at| !self.seen.contains(&self.visible[at]));
        if candidates.is_empty() {
            if self.filter.is_empty() {
                for index in &self.visible {
                    self.seen.remove(index);
                }
            }
            candidates = others(self);
        }
        let pick = (rng() * candidates.len() as f64) as usize % candidates.len();
        self.go_to(candidates[pick]);
        self.carousel.tau_ms = CAROUSEL_RANDOM_TAU_MS;
    }

    /// A random song of the whole library that was not seen yet. The list stays
    /// in its group if the song is there, and shows all songs otherwise. A search
    /// ends.
    pub fn random_anywhere(&mut self, songs: &[SongIndexEntry], rng: &mut dyn FnMut() -> f64) {
        let current = self.selected(songs);
        let offered: Vec<usize> = (0..songs.len())
            .filter(|i| self.offers(&songs[*i]) && !self.excluded_indices.contains(i))
            .filter(|&i| Some(i) != current)
            .collect();
        if offered.is_empty() {
            return;
        }
        let unseen = |state: &Self| -> Vec<usize> {
            let fresh = |i: &usize| !state.seen.contains(i);
            offered.iter().copied().filter(fresh).collect()
        };
        let mut candidates = unseen(self);
        if candidates.is_empty() {
            self.seen.clear();
            candidates = unseen(self);
        }
        let pick = (rng() * candidates.len() as f64) as usize % candidates.len();
        let song = candidates[pick];
        let here = self.tabs.get(self.group_index);
        let here = here.filter(|tab| tab.songs.contains(&song));
        let group = here.map_or(Group::All, |tab| tab.group.clone());
        if self.group() != Some(&group) {
            self.drop_unmarked();
        }
        self.filter.clear();
        self.before_search = None;
        self.picked = false;
        self.cursor = 0;
        self.enter(songs, Some(&group), Some(song));
    }

    fn mark_current_seen(&mut self) {
        self.seen.extend(self.visible.get(self.cursor));
    }

    /// Whether the song can be chosen here at all.
    fn offers(&self, song: &SongIndexEntry) -> bool {
        (!self.medley_only || suits_medley(song, self.tagged_only))
            && (!self.challenge_only || suits_challenge(song))
    }

    /// Collect and order the visible songs again.
    fn rebuild(&mut self, songs: &[SongIndexEntry]) {
        if self.sort == SongSort::Random && self.shuffled.len() != songs.len() {
            let mut random = Lcg::from_system();
            self.shuffled = songs.iter().map(|_| random.next_u64()).collect();
        }
        let free = |i: &usize| !self.excluded_indices.contains(i);
        let mut visible: Vec<usize>;
        if self.filter.is_empty() {
            let tab = self.tabs.get(self.group_index);
            visible = tab.map_or(Vec::new(), |t| {
                t.songs.iter().copied().filter(free).collect()
            });
            if self.sortable() {
                self.order(&mut visible, songs);
            }
        } else {
            // Whoever types a title wants that song before all the songs that
            // only sing the word.
            let query = SongQuery::new(&self.filter);
            let mut found = Hit::ALL.map(|_| Vec::new());
            for index in (0..songs.len()).filter(free) {
                let (song, names) = (&songs[index], &self.names[index]);
                if query.is_empty() || !self.offers(song) {
                    continue;
                }
                let lyrics = Some(&song.lyrics).filter(|_| !self.without_lyrics);
                let hit = query.find(&names.title, &names.artist, &names.facts, lyrics);
                if let Some(hit) = hit {
                    found[hit as usize].push(index);
                }
            }
            for list in &mut found {
                self.order(list, songs);
            }
            visible = found.concat();
        }
        self.visible = visible;
    }

    fn order(&self, list: &mut [usize], songs: &[SongIndexEntry]) {
        let unknown_last = |a: bool, b: bool| b.cmp(&a);
        list.sort_by(|&a, &b| {
            let (x, y) = (&self.names[a], &self.names[b]);
            let title = x.by_title.cmp(&y.by_title);
            let artist = x.by_artist.cmp(&y.by_artist);
            let by_value = match self.sort {
                SongSort::Artist => Ordering::Equal,
                SongSort::Title => title,
                SongSort::Year => {
                    let (a, b) = (songs[a].metadata.year, songs[b].metadata.year);
                    unknown_last(a.is_some(), b.is_some()).then(a.cmp(&b))
                }
                SongSort::Length => songs[a]
                    .facts
                    .length_ms
                    .total_cmp(&songs[b].facts.length_ms),
                SongSort::Best => self.best[b].cmp(&self.best[a]),
                SongSort::Random => self.shuffled[a].cmp(&self.shuffled[b]),
            };
            by_value.then(artist).then(title).then(a.cmp(&b))
        });
    }
}

/// The start of the next section, or of this one and then of the one before. After the last
/// one comes the first.
fn next_start(starts: &[usize], at: usize, direction: i32) -> Option<usize> {
    if direction > 0 {
        let next = starts.iter().find(|&&start| start > at);
        next.or(starts.first()).copied()
    } else {
        let before = starts.iter().rev().find(|&&start| start < at);
        before.or(starts.last()).copied()
    }
}

/// Songs with the same value, by its folded name: how the first of them writes it,
/// and all of them. Songs that do not say it come last.
fn shared_groups(
    songs: impl Iterator<Item = (usize, Vec<String>)>,
) -> Vec<(String, (String, Vec<usize>))> {
    // Pop and POP are the same; the first spelling is shown.
    let mut groups: HashMap<String, (String, Vec<usize>)> = HashMap::new();
    for (index, values) in songs {
        for value in values {
            let (_, list) = groups
                .entry(fold(&value))
                .or_insert_with(|| (value, Vec::new()));
            if list.last() != Some(&index) {
                list.push(index);
            }
        }
    }
    let mut groups: Vec<_> = groups.into_iter().collect();
    // As the songs are ordered: a quotation mark in front is no letter.
    groups.sort_by_cached_key(|(name, _)| (name.is_empty(), order_name(name), name.clone()));
    groups
}

/// The groups by medley part: their codes, which bring them into this order, and
/// their names.
const MEDLEY_PARTS: [(&str, &str); 3] = [
    ("by-marks", "With marks"),
    ("found", "Found automatically"),
    ("none", "No medley part"),
];

/// A decade is known by its first year and shown with its last one, too.
fn value_label(by: GroupBy, value: String) -> String {
    match (by, value.parse::<i64>()) {
        (GroupBy::Decade, Ok(first)) => format!("{first}–{}", first + 9),
        (GroupBy::Medley, _) => {
            let mut parts = MEDLEY_PARTS.iter();
            let part = parts.find(|(code, _)| *code == value);
            part.map_or(value, |(_, name)| tr(name).into())
        }
        _ => value,
    }
}

/// The songs of a contest by what they say about themselves: a name, empty for
/// songs that do not say it, and their places in the library. Without `by`, it is
/// their year.
pub fn challenge_shelves(
    songs: &[SongIndexEntry],
    by: Option<GroupBy>,
) -> Vec<(String, Vec<usize>)> {
    let suited = || songs.iter().enumerate().filter(|(_, s)| suits_challenge(s));
    if by == Some(GroupBy::Folder) {
        // In the order of the library, as everywhere.
        let names = folders(suited().map(|(_, song)| song));
        let of = |name: String| {
            let songs = challenge_pool(songs, Some(&name));
            match name.as_str() {
                UNCATEGORIZED => (tr("Uncategorized").into(), songs),
                _ => (name, songs),
            }
        };
        return names.into_iter().map(of).collect();
    }
    let values = |song: &SongIndexEntry| match by {
        Some(by) => shared_values(by, song, &song.artist),
        None => vec![song_year(&song.metadata).map_or_else(String::new, |year| year.to_string())],
    };
    let groups = shared_groups(suited().map(|(index, song)| (index, values(song))));
    let shelf = |(_, (value, songs)): (String, (String, Vec<usize>))| {
        (by.map_or(value.clone(), |by| value_label(by, value)), songs)
    };
    groups.into_iter().map(shelf).collect()
}

/// The values of a song that it is grouped by; one empty value if it has none.
fn shared_values(by: GroupBy, song: &SongIndexEntry, artist: &str) -> Vec<String> {
    let data = &song.metadata;
    let listed = |values: &[String]| -> Vec<String> {
        let named = values.iter().map(|value| value.trim());
        named.filter(|v| !v.is_empty()).map(Into::into).collect()
    };
    let mut values = match by {
        GroupBy::Folder => vec![category_of(song).into()],
        GroupBy::Genre => listed(&data.genre),
        GroupBy::Language => listed(&data.language),
        GroupBy::Edition => listed(&data.edition),
        GroupBy::Decade => {
            let decade = song_year(data).map(|year| (year / 10 * 10).to_string());
            decade.into_iter().collect()
        }
        GroupBy::Letter => vec![letter(artist)],
        GroupBy::Artist => listed(std::slice::from_ref(&song.artist)),
        GroupBy::Medley => {
            let part = song.medley.map_or(2, |part| usize::from(part.automatic));
            vec![MEDLEY_PARTS[part].0.into()]
        }
    };
    if values.is_empty() {
        values.push(String::new());
    }
    values
}

/// Category of a library entry; empty categories map to `Uncategorized`.
pub(crate) fn category_of(entry: &SongIndexEntry) -> &str {
    if entry.category.is_empty() {
        UNCATEGORIZED
    } else {
        &entry.category
    }
}

/// Whether two singers can compete in this song. The parts of a duet have
/// different notes, so they are no duel.
pub fn suits_challenge(song: &SongIndexEntry) -> bool {
    !song.facts.duet
}

/// Whether a medley can use this song: its chart names an excerpt, or one was
/// found in the notes and nobody insists on a named one.
pub fn suits_medley(song: &SongIndexEntry, tagged_only: bool) -> bool {
    let excerpt = song.medley.as_ref();
    excerpt.is_some_and(|excerpt| !tagged_only || !excerpt.automatic)
}

/// What a Challenge can draw: from the whole library or from one folder.
pub fn challenge_pool(songs: &[SongIndexEntry], folder: Option<&str>) -> Vec<usize> {
    let listed = |song: &SongIndexEntry| folder.is_none_or(|name| name == category_of(song));
    let drawn = |(_, song): &(usize, &SongIndexEntry)| suits_challenge(song) && listed(song);
    songs
        .iter()
        .enumerate()
        .filter(drawn)
        .map(|(i, _)| i)
        .collect()
}

/// Folder names in first-appearance order over the library list.
fn folders<'a>(songs: impl Iterator<Item = &'a SongIndexEntry>) -> Vec<String> {
    let mut order: Vec<String> = Vec::new();
    for name in songs.map(category_of) {
        // Songs of one folder follow each other.
        if order.last().is_none_or(|last| last != name) && !order.iter().any(|known| known == name)
        {
            order.push(name.to_string());
        }
    }
    order
}

/// Minutes and seconds.
pub fn clock(ms: f64) -> String {
    let seconds = (ms.max(0.0) / 1000.0) as u64;
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The search text for a field of `max_w`. A long one loses its beginning,
/// because the end is what is being typed.
pub fn search_text(text: &str, max_w: f32, mut width: impl FnMut(&str) -> f32) -> String {
    if width(text) <= max_w {
        return text.to_string();
    }
    let starts: Vec<usize> = text.char_indices().map(|(i, _)| i).skip(1).collect();
    let fits = starts.partition_point(|&start| width(&format!("…{}", &text[start..])) > max_w);
    format!(
        "…{}",
        &text[starts.get(fits).copied().unwrap_or(text.len())..]
    )
}

/// Pause before a held arrow key repeats, and the songs per second after it.
const HOLD_MS: f64 = 300.0;
const SPEEDS: [(f64, f64); 3] = [(HOLD_MS, 6.0), (600.0, 12.0), (2000.0, 24.0)];
/// How long the heading stays after the last fast step.
const HEADING_MS: f64 = 600.0;

/// A held arrow key. It has its own clock, because the repeat rate of the
/// system is neither known nor meant for thousands of songs.
#[derive(Debug, Default)]
pub struct HeldBrowse {
    direction: i32,
    /// It goes through the groups, or did so last, and not through the songs.
    groups: bool,
    held_ms: f64,
    heading_ms: f64,
}

impl HeldBrowse {
    /// The key went down. The first step is the caller's.
    pub fn press(&mut self, direction: i32, groups: bool) {
        (self.direction, self.groups) = (direction, groups);
        self.held_ms = 0.0;
    }

    pub fn release(&mut self, direction: i32, groups: bool) {
        if (self.direction, self.groups) == (direction, groups) {
            self.stop();
        }
    }

    pub fn groups(&self) -> bool {
        self.groups
    }

    pub fn stop(&mut self) {
        self.direction = 0;
        self.held_ms = 0.0;
    }

    /// Show the heading for a moment, as after a jump.
    pub fn show_heading(&mut self, groups: bool) {
        (self.heading_ms, self.groups) = (HEADING_MS, groups);
    }

    /// Steps that are due, with their direction.
    pub fn advance(&mut self, dt_ms: f64) -> i32 {
        let dt_ms = if dt_ms.is_finite() {
            dt_ms.max(0.0)
        } else {
            0.0
        };
        self.heading_ms = (self.heading_ms - dt_ms).max(0.0);
        if self.direction == 0 {
            return 0;
        }
        let before = held_steps(self.held_ms);
        self.held_ms += dt_ms;
        if self.songs_per_second() >= 12.0 {
            self.show_heading(self.groups);
        }
        (held_steps(self.held_ms) - before) as i32 * self.direction
    }

    pub fn songs_per_second(&self) -> f64 {
        let reached = SPEEDS.iter().rev().find(|(from, _)| self.held_ms >= *from);
        reached.map_or(0.0, |(_, speed)| *speed)
    }

    /// Too fast to look at single songs, so nothing is loaded for them.
    pub fn flying(&self) -> bool {
        self.songs_per_second() > 6.0
    }

    pub fn heading_alpha(&self) -> f32 {
        (self.heading_ms / 160.0).min(1.0) as f32
    }
}

/// Steps since the key went down, the first at the end of the pause.
fn held_steps(held_ms: f64) -> f64 {
    if held_ms < HOLD_MS {
        return 0.0;
    }
    let mut steps = 1.0;
    for (i, (from, speed)) in SPEEDS.iter().enumerate() {
        let until = SPEEDS.get(i + 1).map_or(f64::MAX, |next| next.0);
        steps += (held_ms.min(until) - from).max(0.0) / 1000.0 * speed;
    }
    steps.floor()
}

/// The first letter of a group of the library; empty for the others, and for the songs that
/// do not say it.
fn group_letter(group: &Group) -> String {
    let name = match group {
        Group::Folder(name) if name != UNCATEGORIZED => name,
        Group::Shared { label, .. } => label,
        _ => return String::new(),
    };
    match order_name(&fold(name)) {
        name if name.is_empty() => name,
        name => letter(&name),
    }
}

/// Whether the list returns to this group with the song that was selected there.
/// In the other groups the next song takes the place of one that leaves. But a
/// duet leaves its group only if the editor has made it a solo song, and then the
/// player wants to go on with this one: its folder has it.
fn remains(songs: &[SongIndexEntry], group: &Group, song: Option<usize>) -> bool {
    let song = song.and_then(|song| songs.get(song));
    *group != Group::Duets || song.is_none_or(|song| song.facts.duet)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(title: &str, artist: &str, category: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: title.into(),
            lyrics: Default::default(),
            artist: artist.into(),
            txt_path: format!("{title}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: category.into(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        }
    }

    fn folder(state: &SongSelectState) -> &str {
        state.group().map_or("", Group::code)
    }

    fn library() -> Vec<SongIndexEntry> {
        vec![
            // In artist order, which is the default, within every folder.
            entry("Alpha", "Vic", "Pop"),
            entry("Beta", "Yan", "Pop"),
            entry("Gamma", "Xen", "Rock"),
            entry("Delta", "Wes", ""), // -> Uncategorized
            entry("Epsilon", "Zed", "Pop"),
        ]
    }

    #[test]
    fn categories_follow_encounter_order() {
        let lib = library();
        let ss = SongSelectState::new(&lib);
        assert_eq!(ss.categories, ["Pop", "Rock", "Uncategorized"]);
    }

    #[test]
    fn navigation_stays_within_category() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        assert_eq!(ss.selected(&lib), Some(0));
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), Some(1));
        ss.move_cursor(1, &lib); // wraps within Pop (3 songs)
        assert_eq!(ss.selected(&lib), Some(4));
        ss.move_cursor(-1, &lib);
        assert_eq!(ss.selected(&lib), Some(1));
    }

    #[test]
    fn category_move_resets_cursor_and_wraps() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.move_cursor(1, &lib);
        ss.move_category(1, &lib); // Rock
        assert_eq!(folder(&ss), "Rock");
        assert_eq!(ss.cursor, 0);
        assert_eq!(ss.selected(&lib), Some(2));
        ss.move_category(-1, &lib); // back to Pop
        assert_eq!(folder(&ss), "Pop");
        ss.move_category(-1, &lib); // wraps to last category
        assert_eq!(folder(&ss), "Uncategorized");
    }

    #[test]
    fn filter_searches_title_and_artist_across_categories() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        // "an" only matches Beta via artist "Yan" — across categories.
        ss.set_filter("an".into(), &lib);
        assert_eq!(ss.visible(&lib).len(), 1);
        assert_eq!(ss.selected(&lib), Some(1));
        // Category navigation is disabled while filtering.
        ss.move_category(1, &lib);
        assert_eq!(folder(&ss), "Pop");
        // "a" matches Alpha/Beta/Gamma (title) and Delta (title) — 4 songs,
        // in the order of their artists.
        ss.set_filter("a".into(), &lib);
        assert_eq!(ss.visible_indices(), [0, 3, 2, 1]);
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), Some(3));
        ss.move_cursor(-2, &lib); // wraps below the first result
        assert_eq!(ss.selected(&lib), Some(1));
    }

    #[test]
    fn lyric_filter_crosses_categories_and_clears_cleanly() {
        let mut lib = library();
        lib[2].lyrics = rsing_library::search::SearchText::new("A bright midnight sky".into());
        let mut ss = SongSelectState::new(&lib);
        ss.set_filter("MIDnight".into(), &lib);
        assert_eq!(ss.selected(&lib), Some(2));
        assert_eq!(ss.visible(&lib).len(), 1);
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), Some(2));
        ss.set_filter("absent".into(), &lib);
        assert!(ss.selected(&lib).is_none());
        ss.set_filter(String::new(), &lib);
        assert_eq!(ss.visible(&lib).len(), 3);
        assert_eq!(ss.selected(&lib), Some(0));
    }

    #[test]
    fn filter_edit_resets_cursor() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.set_filter("a".into(), &lib);
        ss.move_cursor(2, &lib);
        assert_eq!(ss.cursor, 2);
        ss.set_filter("al".into(), &lib);
        assert_eq!(ss.cursor, 0);
        assert_eq!(ss.selected(&lib), Some(0)); // Alpha
    }

    #[test]
    fn no_match_and_empty_library_are_safe() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.set_filter("zzz".into(), &lib);
        assert_eq!(ss.selected(&lib), None);
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), None);
        let empty: Vec<SongIndexEntry> = Vec::new();
        let mut ss = SongSelectState::new(&empty);
        ss.move_cursor(1, &empty);
        ss.move_category(1, &empty);
        assert_eq!(ss.selected(&empty), None);
    }

    #[test]
    fn random_select_uses_every_category_song_before_resetting() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        // Alpha starts focused, so the first pick skips it.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(1));
        // Only Epsilon remains unseen in Pop.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(4));
        // All Pop songs were seen, so the next Tab starts a fresh bag.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(0));
    }

    #[test]
    fn manually_focused_songs_are_removed_from_random_bag() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.move_cursor(1, &lib); // Alpha and Beta have now both been focused.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(4)); // Epsilon is the only unseen Pop song.
    }

    #[test]
    fn random_bags_are_independent_per_category() {
        let lib = vec![
            entry("Pop A", "A", "Pop"),
            entry("Rock A", "B", "Rock"),
            entry("Pop B", "C", "Pop"),
            entry("Rock B", "D", "Rock"),
        ];
        let mut ss = SongSelectState::new(&lib); // Pop A seen.
        ss.move_category(1, &lib); // Rock A seen.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(3)); // Rock B.

        ss.move_category(-1, &lib); // Pop A is still the only seen Pop song.
        ss.random_select(&lib, &mut || 0.0);
        assert_eq!(ss.selected(&lib), Some(2)); // Pop B, not a Pop reset.
    }

    fn keyed(title: &str, artist: &str, category: &str) -> SongIndexEntry {
        let mut song = entry(title, artist, category);
        song.facts.key = format!("v1:{title}");
        song
    }

    fn history(songs: &[(&str, u32, Option<i64>)]) -> SongHistory {
        let mut history = SongHistory::default();
        for (title, plays, best) in songs {
            let mut past = rsing_library::stats::SongPast {
                plays: *plays,
                ..Default::default()
            };
            past.best[0][1] = best.map(|score| rsing_library::stats::BestResult {
                name: "Alex".into(),
                score,
                part: 0,
            });
            history.insert(format!("v1:{title}"), past);
        }
        history
    }

    const NOW: i64 = 2_000_000_000;

    #[test]
    fn nothing_changed_keeps_the_place_in_the_list() {
        // One folder only: the category keys lead back to it.
        let lib = [entry("A", "A", "Pop"), entry("B", "B", "Pop")];
        let mut ss = SongSelectState::new(&lib);
        ss.move_cursor(1, &lib);
        ss.move_category(1, &lib);
        ss.move_category(-1, &lib);
        // Backspace or the clear button without a search.
        ss.set_filter(String::new(), &lib);
        assert_eq!(ss.selected(&lib), Some(1));
    }

    #[test]
    fn the_search_returns_to_the_song_before_it_or_to_the_chosen_result() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.move_cursor(1, &lib); // Beta
        ss.set_filter("g".into(), &lib);
        ss.set_filter("ga".into(), &lib);
        assert_eq!(ss.selected(&lib), Some(2)); // Gamma in Rock
        ss.set_filter(String::new(), &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Pop", Some(1)));
        // Going to a result means the user wants to be there.
        ss.set_filter("a".into(), &lib);
        ss.move_cursor(2, &lib);
        assert_eq!(ss.selected(&lib), Some(2));
        ss.set_filter(String::new(), &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Rock", Some(2)));
    }

    #[test]
    fn titles_come_before_lyrics_and_signs_do_not_matter() {
        let mut lib = library();
        lib[0].lyrics = rsing_library::search::SearchText::new("You don’t know beta".into());
        lib[3].title = "Don`t".into();
        let mut ss = SongSelectState::new(&lib);
        ss.set_filter("don't".into(), &lib);
        assert_eq!(ss.visible_indices(), [3, 0]);
        ss.set_filter("BÉTA".into(), &lib);
        assert_eq!(ss.visible_indices(), [1, 0]);
    }

    #[test]
    fn smart_groups_follow_marks_dates_and_history() {
        let mut lib: Vec<_> = ["Alpha", "Beta", "Gamma", "Delta"]
            .iter()
            .enumerate()
            .map(|(i, title)| keyed(title, title, ["Pop", "Rock"][i % 2]))
            .collect();
        lib[1].facts.changed = NOW - 29 * 24 * 60 * 60;
        let favourites = BTreeSet::from(["v1:Gamma".to_string(), "v1:gone".to_string()]);
        let past = history(&[("Alpha", 2, Some(7000)), ("Delta", 5, Some(9000))]);
        let mut context = ListContext {
            favourites: &favourites,
            history: Some(&past),
            level: 1,
            now: NOW,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        let groups: Vec<_> = ss
            .tabs
            .iter()
            .map(|t| (t.group.code(), t.songs.clone()))
            .collect();
        assert_eq!(
            groups,
            [
                ("/favourites", vec![2]),
                ("/new", vec![1]),
                ("/never-sung", vec![1, 2]),
                ("/most-sung", vec![3, 0]),
                ("/all", vec![0, 1, 2, 3]),
                ("Pop", vec![0, 2]),
                ("Rock", vec![1, 3]),
            ]
        );
        // The first start opens the whole library.
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/all", Some(0)));
        assert_eq!(ss.categories, ["Pop", "Rock"]);
        ss.move_category(1, &lib);
        // The ranking keeps its order and says how often a song was sung.
        ss.move_category(-2, &lib);
        assert_eq!(
            (folder(&ss), ss.visible_indices()),
            ("/most-sung", &[3, 0][..])
        );
        assert!(!ss.sortable());
        // Alpha is in this group too, so it stays selected.
        assert_eq!((ss.cursor, ss.heading(&lib)), (1, "2×".to_string()));

        // Without a history nothing is known to be unsung.
        context.history = None;
        ss.refresh(&lib, &context);
        assert!(ss
            .groups()
            .all(|g| !matches!(g, Group::NeverSung | Group::MostSung)));
        // The group is gone, so its song is shown in its folder.
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Pop", Some(0)));
        // Groups that hold everything are no help.
        let nothing = SongHistory::default();
        context.history = Some(&nothing);
        for song in &mut lib {
            song.facts.changed = NOW;
        }
        ss.refresh(&lib, &context);
        assert!(ss
            .groups()
            .all(|g| !matches!(g, Group::New | Group::NeverSung)));
    }

    /// The songs with these titles become duets, which have no medley part.
    fn with_duets(mut lib: Vec<SongIndexEntry>, titles: &[&str]) -> Vec<SongIndexEntry> {
        for song in &mut lib {
            song.facts.duet = titles.contains(&&*song.title);
            song.medley = (!song.facts.duet).then_some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 100.0,
                automatic: true,
            });
        }
        lib
    }

    fn codes(state: &SongSelectState) -> Vec<&str> {
        state.groups().map(Group::code).collect()
    }

    fn refreshed(mut state: SongSelectState, lib: &[SongIndexEntry]) -> SongSelectState {
        let context = ListContext {
            favourites: &BTreeSet::new(),
            history: None,
            level: 0,
            now: NOW,
        };
        state.refresh(lib, &context);
        state
    }

    #[test]
    fn songs_can_be_grouped_by_what_they_say_about_themselves() {
        let mut lib = library();
        for song in &mut lib {
            song.facts.key = format!("v1:{}", song.title);
        }
        let genres: [&[&str]; 4] = [&["Rock", "Pop"], &["pop "], &[], &[" "]];
        for (song, genres) in lib.iter_mut().zip(genres) {
            song.metadata.genre = genres.iter().map(|g| g.to_string()).collect();
        }
        for (song, year) in lib
            .iter_mut()
            .zip([Some(1989), Some(1990), None, Some(1999)])
        {
            song.metadata.year = year;
        }
        let context = |favourites| ListContext {
            favourites,
            history: None,
            level: 0,
            now: 0,
        };
        let none = BTreeSet::new();
        let tabs = |state: &SongSelectState| -> Vec<(String, Vec<usize>)> {
            let own = state.tabs.iter().filter(|tab| !tab.group.smart());
            own.map(|t| (t.group.label().into(), t.songs.clone()))
                .collect()
        };
        let mut ss = SongSelectState::new(&lib);
        ss.group_by = GroupBy::Genre;
        ss.refresh(&lib, &context(&none));
        // Two genres are two groups, and the spelling makes no difference.
        let unknown = tr("Unknown").to_string();
        let expected = [
            ("Pop".into(), vec![0, 1]),
            ("Rock".into(), vec![0]),
            (unknown.clone(), vec![2, 3, 4]),
        ];
        assert_eq!(tabs(&ss), expected);
        assert_eq!(
            ss.categories,
            ["Pop", "Rock", UNCATEGORIZED],
            "a Challenge still draws from folders"
        );
        ss.group_by = GroupBy::Decade;
        ss.refresh(&lib, &context(&none));
        let expected = [
            ("1980–1989".into(), vec![0]),
            ("1990–1999".into(), vec![1, 3]),
            (unknown, vec![2, 4]),
        ];
        assert_eq!(tabs(&ss), expected);
        // The place of the settings is found again, and the song leads to its
        // group when the kind of the groups changes.
        ss.restore(&lib, "/decade/1990", &lib[1].facts.key);
        assert_eq!(ss.visible_indices(), [3, 1]);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/decade/1990", Some(1)));
        ss.set_grouping(GroupBy::Letter, &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/letter/y", Some(1)));
    }

    #[test]
    fn every_song_stands_in_one_group_by_its_medley_part() {
        let mut lib: Vec<_> = ["A", "B", "C", "D", "E"]
            .map(|title| keyed(title, title, "Pop"))
            .into();
        let part = |automatic| {
            Some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 100.0,
                automatic,
            })
        };
        for (song, part) in lib
            .iter_mut()
            .zip([None, part(true), part(false), None, part(true)])
        {
            song.medley = part;
        }
        let mut ss = SongSelectState::new(&lib);
        ss.set_grouping(GroupBy::Medley, &lib);
        let shared = |ss: &SongSelectState| -> Vec<(String, Vec<usize>)> {
            let tabs = ss.tabs.iter().filter(|tab| tab.group.shares_library());
            tabs.map(|tab| (tab.group.label().into(), tab.songs.clone()))
                .collect()
        };
        let named = |name: &str, songs: &[usize]| (tr(name).to_string(), songs.to_vec());
        let expected = [
            named("With marks", &[2]),
            named("Found automatically", &[1, 4]),
            named("No medley part", &[0, 3]),
        ];
        assert_eq!(shared(&ss), expected);
        // The place is found again, whatever the language.
        assert!(ss.show_group(&lib, "/medley/none"));
        assert_eq!(ss.visible_indices(), [0, 3]);
        // The list of a medley has no songs without a part.
        let mut ss = SongSelectState::for_medley(&lib);
        ss.set_grouping(GroupBy::Medley, &lib);
        assert_eq!(shared(&ss), expected[..2]);
    }

    #[test]
    fn a_group_is_found_again_however_its_first_song_spells_it() {
        let mut lib = vec![keyed("A", "A", "Pop"), keyed("B", "B", "Pop")];
        lib[0].metadata.genre = vec!["Dance".into(), "Pop".into()];
        lib[1].metadata.genre = vec!["POP".into()];
        let mut ss = SongSelectState::new(&lib);
        ss.set_grouping(GroupBy::Genre, &lib);
        assert!(ss.show_group(&lib, "/genre/pop"));
        let (group, song) = ss.place(&lib).unwrap();
        assert_eq!(ss.group().unwrap().label(), "Pop");
        lib.swap(0, 1);
        let mut ss = SongSelectState::new(&lib);
        ss.set_grouping(GroupBy::Genre, &lib);
        ss.restore(&lib, &group, &song);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/genre/pop", Some(1)));
        assert_eq!(ss.group().unwrap().label(), "POP");
    }

    #[test]
    fn another_grouping_keeps_all_songs_and_songs_without_their_mark() {
        let lib: Vec<_> = ["A", "B", "C", "D"]
            .map(|title| keyed(title, title, if title < "C" { "Pop" } else { "Rock" }))
            .into();
        let marked: BTreeSet<_> = lib[..2].iter().map(|s| s.facts.key.clone()).collect();
        let context = ListContext {
            favourites: &marked,
            history: None,
            level: 0,
            now: 0,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.move_cursor(2, &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/all", Some(2)));
        // No song names its edition, so one group has them all.
        ss.set_grouping(GroupBy::Edition, &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/edition/", Some(2)));
        ss.set_grouping(GroupBy::Letter, &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/all", Some(2)));
        // From one of several groups the song leads to its next one.
        ss.show_group(&lib, "/letter/c");
        ss.set_grouping(GroupBy::Folder, &lib);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Rock", Some(2)));

        // A slip can still be taken back.
        ss.show_group(&lib, "/favourites");
        assert_eq!(ss.selected(&lib), Some(0));
        ss.mark_favourite(&lib, 0, false);
        ss.set_grouping(GroupBy::Letter, &lib);
        ss.set_playlists(vec![("Party".into(), vec![3])], &lib);
        let now = (folder(&ss), ss.selected(&lib));
        assert_eq!(now, ("/favourites", Some(0)));
        assert!(ss.groups().any(|group| group.label() == "Party"));
        // It goes with the group.
        ss.show_group(&lib, "/all");
        ss.show_group(&lib, "/favourites");
        assert_eq!(ss.visible_indices(), [1]);
    }

    #[test]
    fn words_in_any_order_are_found_behind_the_phrase_and_before_the_lyrics() {
        let mut lib = vec![
            entry("Moon", "Blue Band", "Pop"),
            entry("Blue Moon", "Ann", "Pop"),
            entry("Other", "Ben", "Pop"),
            entry("Moon", "Cleo", "Pop"),
        ];
        lib[2].lyrics = rsing_library::search::SearchText::new("a blue moon above".into());
        let mut ss = SongSelectState::new(&lib);
        assert_eq!(ss.search_hits(), None);
        ss.set_filter("blue moon".into(), &lib);
        assert_eq!(ss.visible_indices(), [1, 0, 2]);
        assert_eq!(ss.search_hits(), Some(3));
        // The words of the lyrics count too, at the very end.
        ss.set_filter("moon blue ".into(), &lib);
        assert_eq!(ss.visible_indices(), [1, 0, 2]);
        // The setting leaves the lyrics alone.
        ss.without_lyrics = true;
        ss.set_filter("blue moon".into(), &lib);
        assert_eq!(ss.visible_indices(), [1, 0]);
        ss.set_filter("nothing".into(), &lib);
        assert_eq!(ss.search_hits(), Some(0));
    }

    #[test]
    fn facts_are_found_behind_the_names_and_before_the_lyrics() {
        let mut lib = vec![
            entry("Song", "Dora", "Pop"),
            entry("Rock It", "Ann", "Pop"),
            entry("Other", "Ben", "Pop"),
            entry("Rock", "Cleo", "Pop"),
            entry("Slow Tune", "Eve", "Pop"),
        ];
        lib[0].metadata.genre = vec!["Soft Rock".into()];
        lib[0].metadata.year = Some(1984);
        lib[2].lyrics = rsing_library::search::SearchText::new("we rock the 80s".into());
        lib[3].metadata.year = Some(1987);
        lib[4].metadata.tags = vec!["Rock".into()];
        lib[4].metadata.language = vec!["German".into()];
        let mut ss = SongSelectState::new(&lib);
        let mut found = |typed: &str, without_lyrics| {
            ss.without_lyrics = without_lyrics;
            ss.set_filter(String::new(), &lib);
            ss.set_filter(typed.into(), &lib);
            ss.visible_indices().to_vec()
        };
        assert_eq!(found("rock", false), [1, 3, 0, 4, 2]);
        assert_eq!(found("80er rock", false), [3, 0]);
        assert_eq!(found("rock 80s", false), [3, 0, 2]);
        assert_eq!(found("deutsch rock", false), [4]);
        // The setting leaves out the lyrics and nothing else.
        assert_eq!(found("rock 80s", true), [3, 0]);
        assert_eq!(found("deutsch rock", true), [4]);
    }

    #[test]
    fn songs_that_are_read_again_keep_group_search_and_selection() {
        let lib: Vec<_> = ["A", "B", "C", "D", "E"]
            .map(|title| keyed(title, title, if title < "C" { "Pop" } else { "Rock" }))
            .into();
        let none = BTreeSet::new();
        let context = ListContext {
            favourites: &none,
            history: None,
            level: 0,
            now: 0,
        };
        // C is gone, and two new songs stand in front.
        let mut now = vec![keyed("X", "X", "Pop"), keyed("Y", "Y", "Jazz")];
        now.extend(lib.iter().filter(|song| song.title != "C").cloned());
        let place = |song: usize| match song {
            2 => None,
            song => Some(song + if song < 2 { 2 } else { 1 }),
        };
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.show_group(&lib, "Rock");
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), Some(3), "D");
        ss.follow(&now, place);
        assert_eq!(ss.selected(&now), Some(4), "still D");
        ss.refresh(&now, &context);
        assert_eq!((folder(&ss), ss.selected(&now)), ("Rock", Some(4)));
        assert_eq!(ss.visible_indices(), [4, 5]);

        // The next song takes the place of one that is gone.
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.show_group(&lib, "Rock");
        assert_eq!(ss.selected(&lib), Some(2), "C");
        ss.follow(&now, place);
        ss.refresh(&now, &context);
        assert_eq!((folder(&ss), ss.selected(&now)), ("Rock", Some(4)));

        // A search goes on and still knows the song before it.
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.show_group(&lib, "Pop");
        ss.move_cursor(1, &lib);
        assert_eq!(ss.selected(&lib), Some(1), "B");
        ss.set_filter("d".into(), &lib);
        ss.set_queued_songs(&lib, &[4]);
        ss.follow(&now, place);
        ss.refresh(&now, &context);
        assert_eq!(ss.selected(&now), Some(4), "D");
        ss.set_filter("e".into(), &now);
        assert_eq!(ss.selected(&now), None, "E waits in the queue");
        ss.set_filter(String::new(), &now);
        assert_eq!((folder(&ss), ss.selected(&now)), ("Pop", Some(3)));

        // A random order stays as it was, too.
        let mut ss = SongSelectState::new(&lib);
        ss.set_sort(SongSort::Random, &lib);
        ss.refresh(&lib, &context);
        let kept = |song: &usize| place(*song);
        let before: Vec<_> = ss.visible_indices().iter().filter_map(kept).collect();
        ss.follow(&now, place);
        ss.refresh(&now, &context);
        let after = ss.visible_indices().iter().copied();
        assert_eq!(after.filter(|song| *song > 1).collect::<Vec<_>>(), before);
        assert_eq!(ss.visible_indices().len(), now.len());
    }

    #[test]
    fn artists_have_groups_and_shift_leads_from_letter_to_letter() {
        let mut lib: Vec<_> = [
            "\"Ärzte\"",
            "Anna",
            "ben",
            "Cleo",
            "Clio",
            "anna",
            "王菲",
            "周杰倫",
        ]
        .iter()
        .enumerate()
        .map(|(i, artist)| keyed(&format!("Song {i}"), artist, "Pop"))
        .collect();
        lib.push(keyed("Nameless", " ", "Pop"));
        let none = BTreeSet::new();
        let context = ListContext {
            favourites: &none,
            history: None,
            level: 0,
            now: 0,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.group_by = GroupBy::Artist;
        ss.playlists = vec![("Party".into(), vec![1]), ("Zebra".into(), vec![2])];
        ss.refresh(&lib, &context);
        let labels: Vec<_> = ss.groups().map(Group::label).collect();
        assert_eq!(
            labels,
            [
                "All songs",
                "Party",
                "Zebra",
                "Anna",
                "\"Ärzte\"",
                "ben",
                "Cleo",
                "Clio",
                "周杰倫",
                "王菲",
                "Unknown"
            ]
        );
        assert_eq!(ss.tabs[3].songs, [1, 5], "both spellings");

        let mut jump = |direction| {
            ss.jump_category(direction, &lib);
            let label = ss.group().map_or("", Group::label).to_string();
            (label, ss.category_heading())
        };
        for (label, heading) in [
            ("Party", ""),
            ("Anna", "A"),
            ("ben", "B"),
            ("Cleo", "C"),
            ("周杰倫", "漢"),
            ("Unknown", ""),
            ("All songs", ""),
        ] {
            assert_eq!(jump(1), (label.to_string(), heading.to_string()));
        }
        assert_eq!(jump(-1).0, "Unknown");
        assert_eq!(jump(-1).0, "周杰倫");
        assert_eq!(jump(-1).0, "Cleo");
        ss.move_category(1, &lib);
        ss.jump_category(-1, &lib);
        assert_eq!(
            folder(&ss),
            "/artist/cleo",
            "first to the start of the letter"
        );

        // A held key stops at both ends, and a search has no groups.
        ss.browse_categories(99, &lib);
        assert_eq!(ss.group_index, ss.groups().len() - 1);
        ss.browse_categories(-99, &lib);
        assert_eq!(ss.group_index, 0);
        ss.set_filter("song".into(), &lib);
        ss.jump_category(1, &lib);
        ss.browse_categories(1, &lib);
        assert_eq!(ss.group_index, 0);
    }

    #[test]
    fn a_playlist_is_a_group_in_its_own_order() {
        let lib: Vec<_> = ["A", "B", "C", "D"]
            .map(|title| keyed(title, title, if title < "C" { "Pop" } else { "Rock" }))
            .into();
        let none = BTreeSet::new();
        let context = ListContext {
            favourites: &none,
            history: None,
            level: 0,
            now: 0,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.playlists = vec![
            ("Party".into(), vec![3, 0, 2]),
            ("Empty".into(), Vec::new()),
        ];
        ss.refresh(&lib, &context);
        let codes: Vec<_> = ss.groups().map(Group::code).collect();
        assert_eq!(codes, ["/all", "/playlist/Party", "Pop", "Rock"]);
        assert!(ss.show_group(&lib, "/playlist/Party"));
        assert_eq!(ss.visible_indices(), [3, 0, 2]);
        assert_eq!(ss.selected(&lib), Some(0), "the song stays selected");
        assert_eq!((ss.sortable(), ss.heading(&lib)), (false, "2".into()));
        assert!(!ss.show_group(&lib, "/playlist/Empty"));
        // The next start finds the place again.
        let (group, song) = ss.place(&lib).unwrap();
        ss.restore(&lib, "", "");
        ss.restore(&lib, &group, &song);
        assert_eq!(
            (folder(&ss), ss.selected(&lib)),
            ("/playlist/Party", Some(0))
        );
        // Without the list, the song leads to its folder, never to a playlist.
        ss.playlists.truncate(0);
        ss.refresh(&lib, &context);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Pop", Some(0)));
    }

    #[test]
    fn the_random_order_stays_until_it_is_chosen_again() {
        let lib: Vec<_> = (0..40)
            .map(|i| entry(&format!("Song {i:02}"), "A", "Pop"))
            .collect();
        let mut ss = SongSelectState::new(&lib);
        let sorted = ss.visible_indices().to_vec();
        ss.set_sort(SongSort::Random, &lib);
        let first = ss.visible_indices().to_vec();
        assert_ne!(first, sorted);
        assert_eq!(ss.selected(&lib), Some(0));
        assert_eq!(ss.heading(&lib), (ss.cursor + 1).to_string());
        ss.set_filter("song".into(), &lib);
        assert_eq!(ss.visible_indices(), first);
        ss.set_filter(String::new(), &lib);
        assert_eq!(ss.visible_indices(), first);
        ss.go_to_end(false);
        ss.jump(1, &lib);
        assert_eq!(ss.cursor, SECTION_SONGS);
        ss.set_sort(SongSort::Artist, &lib);
        ss.set_sort(SongSort::Random, &lib);
        assert_ne!(ss.visible_indices(), first);
        let mut all = ss.visible_indices().to_vec();
        all.sort();
        assert_eq!(all, sorted);
    }

    #[test]
    fn a_random_song_of_all_groups_is_never_one_that_was_seen() {
        let lib = library();
        let none = BTreeSet::new();
        let context = ListContext {
            favourites: &none,
            history: None,
            level: 0,
            now: 0,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.restore(&lib, "Pop", "");
        ss.set_filter("a".into(), &lib);
        let mut seen: HashSet<_> = ss.selected(&lib).into_iter().collect();
        for _ in 1..lib.len() {
            ss.random_anywhere(&lib, &mut || 0.99);
            assert!(ss.filter.is_empty());
            assert!(seen.insert(ss.selected(&lib).unwrap()));
        }
        // Then it starts over, but not with the same song.
        let last = ss.selected(&lib);
        ss.random_anywhere(&lib, &mut || 0.0);
        assert_ne!(ss.selected(&lib), last);
        assert_eq!(folder(&ss), "/all");
        let mut alone = SongSelectState::new(&lib[..1]);
        alone.random_anywhere(&lib[..1], &mut || 0.0);
        assert_eq!(alone.selected(&lib[..1]), Some(0));
    }

    #[test]
    fn a_medley_can_insist_on_named_excerpts() {
        let mut lib = library();
        for (song, automatic) in lib.iter_mut().zip([true, false]) {
            song.medley = Some(rsing_format::medley::Medley {
                start_beat: 0.0,
                end_beat: 16.0,
                automatic,
            });
        }
        let all = SongSelectState::for_medley(&lib);
        assert_eq!(all.visible_indices(), [0, 1]);
        let named = SongSelectState::for_medley_of(&lib, true);
        assert_eq!(named.visible_indices(), [1]);
        assert_eq!(named.for_library(&lib).visible_indices(), [1]);
    }

    #[test]
    fn duets_have_a_group_unless_they_are_none_or_all() {
        let lib = with_duets(library(), &["Beta", "Delta"]);
        let mut ss = refreshed(SongSelectState::new(&lib), &lib);
        let expected = ["/duets", "/all", "Pop", "Rock", UNCATEGORIZED];
        assert_eq!(codes(&ss), expected);
        assert_eq!(folder(&ss), "/all");
        ss.move_category(-1, &lib);
        // Sorted by artist like every group but the ranking.
        assert_eq!((folder(&ss), ss.visible_indices()), ("/duets", &[3, 1][..]));
        assert!(ss.sortable());
        // The place in the list is kept under its code.
        let mut later = refreshed(SongSelectState::new(&lib), &lib);
        later.restore(&lib, "/duets", "");
        assert_eq!(folder(&later), "/duets");

        for titles in [&[][..], &["Alpha", "Beta", "Gamma", "Delta", "Epsilon"]] {
            let lib = with_duets(library(), titles);
            let ss = refreshed(SongSelectState::new(&lib), &lib);
            assert_eq!(codes(&ss)[0], "/all", "{titles:?}");
        }
    }

    /// The editor does that. The song is what the player worked on, so the list
    /// must not show another one.
    #[test]
    fn a_duet_that_was_dissolved_is_shown_in_its_folder() {
        let titles = ["Alpha", "Beta", "Delta"];
        let lib = with_duets(library(), &titles);
        let left = with_duets(library(), &["Alpha", "Delta"]);
        let mut ss = refreshed(SongSelectState::new(&lib), &lib);
        ss.move_category(-1, &lib);
        while ss.selected(&lib) != Some(1) {
            ss.move_cursor(1, &lib);
        }
        assert_eq!(folder(&ss), "/duets");
        let mut searching = refreshed(SongSelectState::new(&lib), &lib);
        searching.move_category(-1, &lib);

        ss.renew(&left, 1);
        let ss = refreshed(ss, &left);
        assert_eq!(codes(&ss)[0], "/duets", "the others are still there");
        assert_eq!((folder(&ss), ss.selected(&left)), ("Pop", Some(1)));
        // The same after a restart.
        let mut left = left;
        for (i, song) in left.iter_mut().enumerate() {
            song.facts.key = format!("v1:{i}");
        }
        let place = |key: &str| {
            let mut later = refreshed(SongSelectState::new(&left), &left);
            later.restore(&left, "/duets", key);
            (folder(&later).to_string(), later.selected(&left))
        };
        assert_eq!(place("v1:1"), ("Pop".into(), Some(1)));
        assert_eq!(place("v1:3"), ("/duets".into(), Some(3)));
        assert_eq!(place("v1:gone"), ("/duets".into(), Some(0)));

        // A song that was found leaves the group below the search as it is.
        let before = searching.selected(&lib);
        searching.set_filter("beta".into(), &lib);
        assert_eq!(searching.selected(&lib), Some(1));
        let mut searching = refreshed(searching, &left);
        assert_eq!(searching.selected(&left), Some(1));
        searching.set_filter(String::new(), &left);
        assert_eq!(
            (folder(&searching), searching.selected(&left)),
            ("/duets", before)
        );
    }

    #[test]
    fn the_first_start_opens_the_only_folder_and_not_its_duets() {
        let songs = vec![entry("Alpha", "Vic", "Pop"), entry("Beta", "Yan", "Pop")];
        let lib = with_duets(songs, &["Beta"]);
        let ss = refreshed(SongSelectState::new(&lib), &lib);
        assert_eq!(codes(&ss), ["/duets", "Pop"]);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Pop", Some(0)));
    }

    #[test]
    fn a_challenge_draws_no_duets_and_offers_no_folder_of_duets() {
        let lib = with_duets(library(), &["Beta", "Gamma"]);
        let songs = SongSelectState::new(&lib);
        assert_eq!(songs.categories, ["Pop", "Rock", UNCATEGORIZED]);
        let challenge = refreshed(SongSelectState::for_challenge(&lib), &lib);
        assert_eq!(challenge.categories, ["Pop", UNCATEGORIZED]);
        assert_eq!(codes(&challenge), ["/all", "Pop", UNCATEGORIZED]);
        assert_eq!(challenge.visible_indices().len(), 3);
        assert_eq!(challenge_pool(&lib, None), [0, 3, 4]);
        assert_eq!(challenge_pool(&lib, Some("Pop")), [0, 4]);
        assert_eq!(challenge_pool(&lib, Some("Rock")), [0; 0]);
        assert_eq!(challenge_pool(&lib, Some(UNCATEGORIZED)), [3]);
        // Nothing but duets leaves nothing to draw.
        let lib = with_duets(vec![entry("Alpha", "Vic", "Pop")], &["Alpha"]);
        let challenge = SongSelectState::for_challenge(&lib);
        assert!(challenge.categories.is_empty() && challenge.selected(&lib).is_none());
        assert!(challenge_pool(&lib, None).is_empty());
    }

    #[test]
    fn a_library_that_arrives_later_keeps_the_kind_of_the_list() {
        let lib = with_duets(library(), &["Beta", "Gamma"]);
        let kinds = [
            (SongSelectState::new(&[]), 5, 3),
            (SongSelectState::for_medley(&[]), 3, 2),
            (SongSelectState::for_challenge(&[]), 3, 2),
        ];
        for (before, songs, categories) in kinds {
            let mut after = refreshed(before.for_library(&lib), &lib);
            assert_eq!(after.medley_only, before.medley_only);
            assert_eq!(after.challenge_only, before.challenge_only);
            assert_eq!(after.categories.len(), categories);
            after.restore(&lib, "/all", "");
            assert_eq!(after.visible_indices().len(), songs);
        }
    }

    #[test]
    fn a_medley_never_shows_a_duet() {
        let lib = with_duets(library(), &["Beta", "Gamma"]);
        let mut ss = refreshed(SongSelectState::for_medley(&lib), &lib);
        assert!(!codes(&ss).contains(&"/duets"));
        ss.set_filter("a".into(), &lib);
        assert!(!ss.visible_indices().is_empty());
        assert!(ss.visible_indices().iter().all(|&i| !lib[i].facts.duet));
    }

    #[test]
    fn a_random_song_may_be_a_duet() {
        let lib = with_duets(library(), &["Beta", "Delta"]);
        let mut ss = refreshed(SongSelectState::new(&lib), &lib);
        // The song at the start and four draws are the whole library.
        let mut drawn = BTreeSet::from([ss.selected(&lib).unwrap()]);
        for _ in 0..4 {
            ss.random_select(&lib, &mut || 0.5);
            drawn.insert(ss.selected(&lib).unwrap());
        }
        assert!(drawn.contains(&1) && drawn.contains(&3) && drawn.len() == 5);
    }

    #[test]
    fn a_song_that_leaves_its_group_makes_room_for_the_next() {
        let lib = ["A", "B", "C", "D"].map(|t| keyed(t, t, "Pop"));
        let none = BTreeSet::new();
        let before = history(&[("D", 1, None)]);
        let mut context = ListContext {
            favourites: &none,
            history: Some(&before),
            level: 0,
            now: NOW,
        };
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(&lib, &context);
        ss.restore(&lib, "/never-sung", "v1:B");
        assert_eq!(ss.selected(&lib), Some(1));
        let after = history(&[("D", 1, None), ("B", 1, None)]);
        context.history = Some(&after);
        ss.refresh(&lib, &context);
        assert_eq!((folder(&ss), ss.selected(&lib)), ("/never-sung", Some(2)));
    }

    #[test]
    fn the_last_place_is_found_by_key_and_falls_back_sensibly() {
        let lib = library().into_iter().enumerate().map(|(i, mut song)| {
            song.facts.key = format!("v1:{i}");
            song
        });
        let lib: Vec<_> = lib.collect();
        let place = |group: &str, key: &str| {
            let mut ss = SongSelectState::new(&lib);
            ss.restore(&lib, group, key);
            (folder(&ss).to_string(), ss.selected(&lib))
        };
        assert_eq!(place("Pop", "v1:4"), ("Pop".into(), Some(4)));
        // The song moved to another folder: the remembered folder wins.
        assert_eq!(place("Rock", "v1:4"), ("Rock".into(), Some(2)));
        // The folder is gone: the song wins.
        assert_eq!(place("Jazz", "v1:2"), ("Rock".into(), Some(2)));
        assert_eq!(place("Jazz", "v1:gone"), ("Pop".into(), Some(0)));
        assert_eq!(place("", ""), ("Pop".into(), Some(0)));

        // The same chart in two folders: the one of the remembered folder.
        let mut twins = lib.clone();
        twins[4].facts.key = "v1:1".into();
        twins[4].category = "Rock".into();
        let copies = [("Pop", 1), ("Rock", 4)];
        for (group, index) in copies {
            let mut ss = SongSelectState::new(&twins);
            ss.restore(&twins, group, "v1:1");
            assert_eq!((folder(&ss), ss.selected(&twins)), (group, Some(index)));
        }
    }

    #[test]
    fn marks_act_at_once_but_a_slip_can_be_taken_back() {
        let lib = ["A", "B", "C"].map(|t| keyed(t, t, "Pop"));
        let mut ss = SongSelectState::new(&lib);
        ss.move_cursor(1, &lib);
        ss.mark_favourite(&lib, 1, true);
        ss.mark_favourite(&lib, 0, true);
        // The mark opens a group but leaves the user where they are.
        assert_eq!((folder(&ss), ss.selected(&lib)), ("Pop", Some(1)));
        ss.move_category(-1, &lib);
        assert_eq!(
            (folder(&ss), ss.visible_indices()),
            ("/favourites", &[0, 1][..])
        );
        assert_eq!(ss.selected(&lib), Some(1));
        ss.mark_favourite(&lib, 1, false);
        assert_eq!(ss.selected(&lib), Some(1));
        ss.mark_favourite(&lib, 1, true);
        ss.mark_favourite(&lib, 0, false);
        ss.move_category(1, &lib);
        ss.move_category(-1, &lib);
        assert_eq!(ss.visible_indices(), [1]);
        // Taking the last mark away from outside closes the group.
        ss.move_category(1, &lib);
        ss.mark_favourite(&lib, 1, false);
        assert_eq!((ss.groups().len(), folder(&ss)), (1, "Pop"));
        assert_eq!(ss.selected(&lib), Some(1));
    }

    #[test]
    fn every_order_keeps_the_song_and_puts_the_unknown_last() {
        let mut lib = vec![
            keyed("Çb", "The Ärzte", "Pop"),
            keyed("(Ab)", "abba", "Pop"),
            keyed("99", "Zz", "Pop"),
            keyed("Ca", "Ärzte", "Pop"),
        ];
        for (song, (year, minutes)) in lib.iter_mut().zip([
            (Some(1999), 3.0),
            (None, 2.0),
            (Some(1984), 5.0),
            (Some(2020), 4.0),
        ]) {
            song.metadata.year = year;
            song.facts.length_ms = minutes * 60_000.0;
        }
        let past = history(&[("Ca", 1, Some(9000)), ("99", 1, Some(500))]);
        let none = BTreeSet::new();
        let mut ss = SongSelectState::new(&lib);
        ss.refresh(
            &lib,
            &ListContext {
                favourites: &none,
                history: Some(&past),
                level: 1,
                now: NOW,
            },
        );
        ss.restore(&lib, "Pop", "v1:99");
        for (sort, order, heading) in [
            (SongSort::Artist, [1, 3, 0, 2], "Z"),
            (SongSort::Title, [2, 1, 3, 0], "#"),
            (SongSort::Year, [2, 0, 3, 1], "1984"),
            (SongSort::Length, [1, 0, 3, 2], "5:00"),
            (SongSort::Best, [3, 2, 1, 0], "500"),
        ] {
            ss.set_sort(sort, &lib);
            assert_eq!(ss.visible_indices(), order, "{sort:?}");
            assert_eq!(ss.selected(&lib), Some(2));
            assert_eq!(ss.heading(&lib), heading);
        }
    }

    #[test]
    fn page_keys_visit_every_heading_of_the_index() {
        let artists = [
            "1000", "'74", "Abba", "Ärzte", "Beta", "Ёлка", "елка", "Яна",
        ];
        let lib: Vec<_> = artists.iter().map(|a| entry(a, a, "Pop")).collect();
        let mut ss = SongSelectState::new(&lib);
        let mut headings = Vec::new();
        for _ in 0..5 {
            headings.push((ss.cursor, ss.heading(&lib)));
            ss.jump(1, &lib);
        }
        let expected = [(0, "#"), (2, "A"), (4, "B"), (5, "Е"), (7, "Я")];
        assert_eq!(headings, expected.map(|(at, name)| (at, name.to_string())));
        assert_eq!(ss.cursor, 0, "the index is a ring like the list");
        ss.jump(-1, &lib);
        assert_eq!(ss.cursor, 7);
        ss.move_cursor(-1, &lib); // second song under its letter
        ss.jump(-1, &lib);
        assert_eq!(ss.cursor, 5);
        ss.go_to_end(true);
        assert_eq!(ss.cursor, 7);
        ss.go_to_end(false);
        assert_eq!(ss.cursor, 0);
    }

    #[test]
    fn page_keys_work_without_an_alphabet() {
        assert_eq!(initial("한글"), "ㅎ");
        assert_eq!(initial(&order_name("ガラス")), "か");
        assert_eq!(initial("がらす"), "か");
        assert_eq!(initial("ん"), "わ");
        assert_eq!(initial("हिंदी"), "ह");
        assert_eq!(initial("東京"), "東");
        assert_eq!(initial(""), "#");
        // Every song starts with another character; pages of ten still help.
        let lib: Vec<_> = (0..25)
            .map(|i| {
                let name = char::from_u32(0x4e00 + i * 7).unwrap().to_string();
                entry(&name, &name, "Pop")
            })
            .collect();
        let mut ss = SongSelectState::new(&lib);
        ss.jump(1, &lib);
        assert_eq!(ss.cursor, 10);
        ss.jump(1, &lib);
        assert_eq!(ss.cursor, 20);
        ss.jump(1, &lib);
        assert_eq!(ss.cursor, 0);
    }

    #[test]
    fn random_never_picks_the_selected_song_again() {
        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        for step in 0..50 {
            let before = ss.selected(&lib);
            ss.random_select(&lib, &mut || f64::from(step % 10) / 10.0);
            assert_ne!(ss.selected(&lib), before);
        }
        // Neither among results that were all seen, however often it is asked.
        ss.set_filter("a".into(), &lib);
        for step in 0..50 {
            let before = ss.selected(&lib);
            ss.random_select(&lib, &mut || f64::from(step % 10) / 10.0);
            assert_ne!(ss.selected(&lib), before);
        }
        // A single song stays selected.
        ss.set_filter("gamma".into(), &lib);
        ss.random_select(&lib, &mut || 0.9);
        assert_eq!(ss.selected(&lib), Some(2));
    }

    #[test]
    fn a_held_key_speeds_up_and_ends_at_the_last_song() {
        let mut held = HeldBrowse::default();
        held.press(1, false);
        let mut total = 0;
        let mut at = |held: &mut HeldBrowse, ms: usize| {
            for _ in 0..ms / 10 {
                total += held.advance(10.0);
            }
            (total, held.songs_per_second())
        };
        assert_eq!(at(&mut held, 290), (0, 0.0));
        assert_eq!(at(&mut held, 10), (1, 6.0));
        assert!(!held.flying() && held.heading_alpha() == 0.0);
        assert_eq!(at(&mut held, 300), (2, 12.0));
        assert!(held.flying());
        assert_eq!(at(&mut held, 1400), (19, 24.0));
        assert_eq!(at(&mut held, 1000), (43, 24.0));
        assert_eq!(held.heading_alpha(), 1.0);
        held.release(-1, false); // the other key
        held.release(1, true);
        assert!(held.flying());
        held.release(1, false);
        assert!(!held.flying());
        assert_eq!(held.advance(1000.0), 0);
        assert_eq!(held.heading_alpha(), 0.0);
        // The same steps arrive however long the frames are.
        held.press(-1, false);
        assert_eq!(held.advance(2000.0), -19);

        let lib = library();
        let mut ss = SongSelectState::new(&lib);
        ss.browse(40);
        assert_eq!(ss.cursor, 2);
        ss.browse(-40);
        assert_eq!(ss.cursor, 0);
    }

    #[test]
    fn a_long_search_shows_its_end() {
        let width = |text: &str| text.chars().count() as f32;
        assert_eq!(search_text("short", 5.0, width), "short");
        assert_eq!(search_text("a long search", 7.0, width), "…search");
        assert_eq!(search_text("àéîõü", 3.0, width), "…õü");
        assert_eq!(search_text("wide", 0.5, width), "…");
    }
}
