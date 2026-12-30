//! Small persisted choices of the singing screen and the song selection.

/// What the singing screen shows besides the lyrics.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StageView {
    /// Notes, voices, score cards and effects.
    #[default]
    Full,
    /// Notes, voices and lyrics, without cards and effects.
    Focus,
    /// Lyrics only, as in classic karaoke.
    Lyrics,
}

impl StageView {
    pub const ALL: [Self; 3] = [Self::Full, Self::Focus, Self::Lyrics];

    pub fn code(self) -> &'static str {
        match self {
            Self::Full => "full",
            Self::Focus => "focus",
            Self::Lyrics => "lyrics",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|view| view.code() == code);
        known.unwrap_or_default()
    }

    pub fn next(self) -> Self {
        self.cycle(1)
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// Whether the singers share a note sheet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SheetMode {
    /// One sheet per part of the song, for all who sing it.
    #[default]
    Shared,
    /// One sheet per singer.
    Own,
}

impl SheetMode {
    pub const ALL: [Self; 2] = [Self::Shared, Self::Own];

    pub fn code(self) -> &'static str {
        match self {
            Self::Shared => "shared",
            Self::Own => "own",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|mode| mode.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// How large the notes of the singing screen are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NoteSize {
    Small,
    #[default]
    Normal,
    Large,
}

impl NoteSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Normal, Self::Large];

    pub fn code(self) -> &'static str {
        match self {
            Self::Small => "small",
            Self::Normal => "normal",
            Self::Large => "large",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|size| size.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }

    /// The height of a note, compared with the normal one. It only changes the
    /// picture: which pitch counts depends on the difficulty alone.
    pub fn factor(self) -> f32 {
        match self {
            Self::Small => 0.8,
            Self::Normal => 1.0,
            Self::Large => 1.25,
        }
    }
}

/// Where the dragon Canti appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CantiPlace {
    #[default]
    Everywhere,
    /// Not from the count-in to the last note.
    NotSinging,
    Nowhere,
}

impl CantiPlace {
    const ALL: [Self; 3] = [Self::Everywhere, Self::NotSinging, Self::Nowhere];

    pub fn code(self) -> &'static str {
        match self {
            Self::Everywhere => "everywhere",
            Self::NotSinging => "not_singing",
            Self::Nowhere => "nowhere",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|place| place.code() == code);
        known.unwrap_or_default()
    }
}

/// The size that a camera is asked for. It uses the nearest one that it has.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl CameraSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn pixels(self) -> (u32, u32) {
        match self {
            Self::Small => (640, 480),
            Self::Medium => (1280, 720),
            Self::Large => (1920, 1080),
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Small => "640x480",
            Self::Medium => "1280x720",
            Self::Large => "1920x1080",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|size| size.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// Order of the songs inside a category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SongSort {
    #[default]
    Artist,
    Title,
    Year,
    Length,
    /// Best stored score first.
    Best,
    /// Another order whenever it is chosen.
    Random,
}

impl SongSort {
    pub const ALL: [Self; 6] = [
        Self::Artist,
        Self::Title,
        Self::Year,
        Self::Length,
        Self::Best,
        Self::Random,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Artist => "artist",
            Self::Title => "title",
            Self::Year => "year",
            Self::Length => "length",
            Self::Best => "best",
            Self::Random => "random",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|sort| sort.code() == code);
        known.unwrap_or_default()
    }

    pub fn next(self) -> Self {
        self.cycle(1)
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// What the groups of the song selection stand for, besides the ones that the
/// game fills itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum GroupBy {
    #[default]
    Folder,
    Genre,
    Decade,
    Language,
    Edition,
    /// First letter of the artist.
    Letter,
    Artist,
    /// Where the part for a medley comes from, if there is one.
    Medley,
}

impl GroupBy {
    pub const ALL: [Self; 8] = [
        Self::Folder,
        Self::Genre,
        Self::Decade,
        Self::Language,
        Self::Edition,
        Self::Letter,
        Self::Artist,
        Self::Medley,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Folder => "folder",
            Self::Genre => "genre",
            Self::Decade => "decade",
            Self::Language => "language",
            Self::Edition => "edition",
            Self::Letter => "letter",
            Self::Artist => "artist",
            Self::Medley => "medley",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|by| by.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// Which signs stand for the buttons of a game controller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadSigns {
    /// Those of the controller that was used last.
    #[default]
    Automatic,
    Xbox,
    PlayStation,
}

impl PadSigns {
    pub const ALL: [Self; 3] = [Self::Automatic, Self::Xbox, Self::PlayStation];

    pub fn code(self) -> &'static str {
        match self {
            Self::Automatic => "automatic",
            Self::Xbox => "xbox",
            Self::PlayStation => "playstation",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|signs| signs.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

/// When the song selection goes on to a random song by itself.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ShuffleTime {
    #[default]
    Off,
    /// After so many seconds of a song: 15 to 120 in steps of 15.
    Seconds(u8),
    /// At the end of the song, which then plays from its beginning.
    SongEnd,
}

impl ShuffleTime {
    const STEP: u8 = 15;
    const STEPS: u8 = 8;

    pub fn code(self) -> String {
        match self {
            Self::Off => "off".into(),
            Self::Seconds(seconds) => seconds.to_string(),
            Self::SongEnd => "end".into(),
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = (0..Self::STEPS + 2).map(Self::at);
        let mut known = known.filter(|time| time.code() == code);
        known.next().unwrap_or_default()
    }

    /// The next or previous choice. After the last one the first one follows.
    pub fn step(self, delta: i32) -> Self {
        let place = match self {
            Self::Off => 0,
            Self::Seconds(seconds) => seconds / Self::STEP,
            Self::SongEnd => Self::STEPS + 1,
        };
        let count = i32::from(Self::STEPS) + 2;
        Self::at((i32::from(place) + delta).rem_euclid(count) as u8)
    }

    fn at(place: u8) -> Self {
        match place {
            0 => Self::Off,
            place if place <= Self::STEPS => Self::Seconds(place * Self::STEP),
            _ => Self::SongEnd,
        }
    }
}

/// Whose results stand beside the selected song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BestList {
    /// The record, and the best result of the first singer.
    #[default]
    Record,
    Off,
    /// The three best singers, each with their best result.
    Top3,
    /// The five best ones.
    Top5,
}

impl BestList {
    pub const ALL: [Self; 4] = [Self::Record, Self::Off, Self::Top3, Self::Top5];

    /// How many singers stand there, each with their best result.
    pub fn singers(self) -> usize {
        match self {
            Self::Top3 => 3,
            Self::Top5 => 5,
            Self::Record | Self::Off => 0,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Record => "record",
            Self::Off => "off",
            Self::Top3 => "top3",
            Self::Top5 => "top5",
        }
    }

    pub fn from_code(code: &str) -> Self {
        // Up to 1.2.1 there was also a list with several results of one singer.
        let code = if code == "players" { "top3" } else { code };
        let known = Self::ALL.into_iter().find(|list| list.code() == code);
        known.unwrap_or_default()
    }

    pub fn cycle(self, delta: i32) -> Self {
        turned(&Self::ALL, self as usize, delta)
    }
}

fn turned<T: Copy>(all: &[T], at: usize, delta: i32) -> T {
    all[(at as i64 + i64::from(delta)).rem_euclid(all.len() as i64) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camera_sizes_survive_their_code_and_grow() {
        let mut size = CameraSize::Small;
        for next in [CameraSize::Medium, CameraSize::Large, CameraSize::Small] {
            assert_eq!(CameraSize::from_code(size.code()), size);
            let (w, h) = size.pixels();
            assert_eq!(size.code(), format!("{w}x{h}"));
            size = size.cycle(1);
            assert_eq!(size, next);
        }
        assert_eq!(CameraSize::from_code("4K"), CameraSize::Medium);
    }

    #[test]
    fn every_choice_survives_its_code_and_the_cycle_visits_all() {
        let (mut view, mut sort) = (StageView::default(), SongSort::default());
        for _ in StageView::ALL {
            assert_eq!(StageView::from_code(view.code()), view);
            view = view.next();
        }
        for _ in SongSort::ALL {
            assert_eq!(SongSort::from_code(sort.code()), sort);
            sort = sort.next();
        }
        assert_eq!((view, sort), Default::default());
        let (mut mode, mut size) = (SheetMode::default(), NoteSize::default());
        for _ in SheetMode::ALL {
            assert_eq!(SheetMode::from_code(mode.code()), mode);
            mode = mode.cycle(1);
        }
        for _ in NoteSize::ALL {
            assert_eq!(NoteSize::from_code(size.code()), size);
            size = size.cycle(-1);
        }
        assert_eq!((mode, size), (SheetMode::Shared, NoteSize::Normal));
        assert_eq!(SheetMode::from_code("unknown"), SheetMode::Shared);
        assert_eq!(NoteSize::from_code("unknown"), NoteSize::Normal);
        assert_eq!(sort.cycle(-1), SongSort::Random);
        let mut by = GroupBy::default();
        for _ in GroupBy::ALL {
            assert_eq!(GroupBy::from_code(by.code()), by);
            by = by.cycle(-1);
        }
        assert_eq!(by, GroupBy::Folder);
        let mut best = BestList::default();
        for _ in BestList::ALL {
            assert_eq!(BestList::from_code(best.code()), best);
            best = best.cycle(1);
        }
        assert_eq!(best, BestList::from_code("unknown"));
        assert_eq!(BestList::from_code("players"), BestList::Top3);
        assert_eq!(GroupBy::from_code("unknown"), GroupBy::Folder);
        for signs in PadSigns::ALL {
            assert_eq!(PadSigns::from_code(signs.code()), signs);
            assert_eq!(signs.cycle(1).cycle(-1), signs);
        }
        assert_eq!(PadSigns::from_code("unknown"), PadSigns::Automatic);
        assert_eq!(StageView::from_code("unknown"), StageView::Full);
        assert_eq!(SongSort::from_code("unknown"), SongSort::Artist);
    }

    #[test]
    fn the_time_of_the_shuffle_survives_its_code_and_goes_around() {
        let mut time = ShuffleTime::default();
        let mut codes = Vec::new();
        for _ in 0..10 {
            assert_eq!(ShuffleTime::from_code(&time.code()), time);
            assert_eq!(time.step(1).step(-1), time);
            codes.push(time.code());
            time = time.step(1);
        }
        let expected = [
            "off", "15", "30", "45", "60", "75", "90", "105", "120", "end",
        ];
        assert_eq!(
            (codes, time),
            (expected.map(String::from).into(), ShuffleTime::Off)
        );
        for damaged in ["", "0", "20", "135", "END"] {
            assert_eq!(ShuffleTime::from_code(damaged), ShuffleTime::Off);
        }
    }
}
