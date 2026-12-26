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
    const ALL: [Self; 3] = [Self::Full, Self::Focus, Self::Lyrics];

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
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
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
}

impl SongSort {
    pub const ALL: [Self; 5] = [
        Self::Artist,
        Self::Title,
        Self::Year,
        Self::Length,
        Self::Best,
    ];

    pub fn code(self) -> &'static str {
        match self {
            Self::Artist => "artist",
            Self::Title => "title",
            Self::Year => "year",
            Self::Length => "length",
            Self::Best => "best",
        }
    }

    pub fn from_code(code: &str) -> Self {
        let known = Self::ALL.into_iter().find(|sort| sort.code() == code);
        known.unwrap_or_default()
    }

    pub fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % Self::ALL.len()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(StageView::from_code("unknown"), StageView::Full);
        assert_eq!(SongSort::from_code("unknown"), SongSort::Artist);
    }
}
