//! What somebody looks for among the songs: a text, or several words of which each one can
//! stand in a name, in the facts or in the lyrics.

use std::ops::{Range, RangeInclusive};

use rsing_format::SongMetadata;

use super::years::{self, Years};
use super::{fold, languages, match_ranges, without_spaces, word_ranges, word_starts, SearchText};

/// Too many facts begin with a single word that is shorter than this. Beside another word it
/// narrows the songs from its first letter on.
const FACT_LETTERS: usize = 3;
/// Letters of the lyrics around a hit.
const AROUND: usize = 32;

/// What somebody looks for among the songs, folded once for all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongQuery {
    /// As it was typed.
    phrase: String,
    /// Its words, each of them once.
    words: Vec<String>,
    /// The same for the facts, where "80er Jahre" and "1990 - 1999" are one.
    parts: Vec<Word>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Word {
    text: String,
    years: Years,
}

/// How a song was found. The better hits come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hit {
    /// The title or the artist contains the text as it was typed.
    Name,
    /// Title and artist together contain every word, in any order.
    Words,
    /// Names and facts together contain every word.
    Facts,
    /// The lyrics contain the text as it was typed.
    Lyrics,
    /// Names, facts and lyrics together contain every word.
    Mixed,
}

impl Hit {
    pub const ALL: [Self; 5] = [
        Self::Name,
        Self::Words,
        Self::Facts,
        Self::Lyrics,
        Self::Mixed,
    ];
}

/// What a song says about itself besides its names, prepared once per library.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FactWords {
    /// Folded, with a line break between two values.
    text: String,
    years: Years,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FactKind {
    Year,
    Language,
    Genre,
    Edition,
    Tag,
}

/// The facts of a song one by one, except its year.
fn values(meta: &SongMetadata) -> impl Iterator<Item = (FactKind, &str)> {
    [
        (FactKind::Language, &meta.language),
        (FactKind::Genre, &meta.genre),
        (FactKind::Edition, &meta.edition),
        (FactKind::Tag, &meta.tags),
    ]
    .into_iter()
    .flat_map(|(kind, values)| values.iter().map(move |value| (kind, value.trim())))
    .filter(|(_, value)| !value.is_empty())
}

impl FactWords {
    pub fn new(meta: &SongMetadata) -> Self {
        let mut facts = Self::default();
        if let Some(year) = song_year(meta) {
            facts.years.push(year..=year);
        }
        for (kind, value) in values(meta) {
            facts.add(kind, &fold(value));
        }
        facts
    }

    fn add(&mut self, kind: FactKind, value: &str) {
        let mut push = |name: &str| {
            if !self.text.is_empty() {
                self.text.push('\n');
            }
            self.text.push_str(name);
        };
        push(value);
        if kind == FactKind::Language {
            languages::other_names(value).for_each(push);
        }
        // A tag or an edition can name a decade, too: "80s", "Hits der 80er".
        if value.contains(|c: char| c.is_ascii_digit()) {
            let decades = value.split_whitespace().filter_map(|word| {
                let word = word.trim_matches(['(', ')', '!', '?']);
                years::decade(word, true)
            });
            self.years.extend(decades.flatten());
        }
    }

    fn have(&self, word: &Word) -> bool {
        let within = |years: &RangeInclusive<i64>| {
            let mut wanted = word.years.iter();
            wanted.any(|wanted| wanted.start() <= years.start() && years.end() <= wanted.end())
        };
        self.years.iter().any(within) || word_starts(&self.text, &word.text).next().is_some()
    }
}

/// The year of a song, if it can be one.
pub fn song_year(meta: &SongMetadata) -> Option<i64> {
    meta.year.filter(|year| (1000..10_000).contains(year))
}

impl SongQuery {
    pub fn new(typed: &str) -> Self {
        let folded = fold(typed);
        // A space behind the last word changes nothing yet.
        let phrase = match folded.trim() {
            "" => folded.as_str(),
            phrase => phrase,
        };
        let split = || {
            let words = phrase.split_whitespace();
            words.map(|word| word.trim_matches([',', ';']))
        };
        // The dash in "Queen - 1984" is no word, unless there is nothing else.
        let sign = |word: &&str| !word.contains(char::is_alphanumeric);
        let only_signs = split().all(|word| sign(&word));
        let said = |word: &&str| only_signs || !sign(word);
        let mut words: Vec<String> = split().filter(said).map(str::to_string).collect();
        words.sort();
        words.dedup();
        words.retain(|word| !word.is_empty());

        let typed: Vec<&str> = split().filter(|word| !word.is_empty()).collect();
        let parts = years::grouped(&typed).into_iter();
        let parts = parts.filter(|(text, _)| said(&text.as_str()));
        let mut parts: Vec<Word> = parts
            .map(|(text, years)| Word {
                text,
                years: years.unwrap_or_default(),
            })
            .collect();
        if let [word] = parts.as_slice() {
            let letters = word.text.chars().count();
            // "80" and "84" say enough, "19" does not.
            let year = |years: &RangeInclusive<i64>| years.end() - years.start() < 10;
            let year = letters > 1 && word.years.first().is_some_and(year);
            if letters < FACT_LETTERS && !year && !word.text.starts_with(without_spaces) {
                parts.clear();
            }
        }
        Self {
            phrase: phrase.to_string(),
            words,
            parts,
        }
    }

    /// Nothing that a text could contain.
    pub fn is_empty(&self) -> bool {
        self.phrase.is_empty()
    }

    /// How this song is found, if it is. The names are folded already. Without `lyrics`,
    /// nothing is looked up there.
    pub fn find(
        &self,
        title: &str,
        artist: &str,
        facts: &FactWords,
        lyrics: Option<&SearchText>,
    ) -> Option<Hit> {
        if let Some(hit) = self.in_names(title, artist) {
            return Some(hit);
        }
        let known = |word: &&Word| {
            title.contains(&word.text) || artist.contains(&word.text) || facts.have(word)
        };
        let mut missing = self.parts.iter().filter(|word| !known(word)).peekable();
        if !self.parts.is_empty() && missing.peek().is_none() {
            return Some(Hit::Facts);
        }
        let lyrics = lyrics?;
        self.in_lyrics(lyrics).or_else(|| {
            // A single word would have been found just now.
            let several = self.parts.len() > 1;
            (several && missing.all(|word| lyrics.has_word(&word.text))).then_some(Hit::Mixed)
        })
    }

    /// Look at title and artist alone, both already folded.
    pub fn in_names(&self, title: &str, artist: &str) -> Option<Hit> {
        if self.is_empty() {
            None
        } else if title.contains(&self.phrase) || artist.contains(&self.phrase) {
            Some(Hit::Name)
        } else {
            self.has_words(title, artist).then_some(Hit::Words)
        }
    }

    /// Look for the text as it was typed in the lyrics alone.
    pub fn in_lyrics(&self, lyrics: &SearchText) -> Option<Hit> {
        lyrics.contains_folded(&self.phrase).then_some(Hit::Lyrics)
    }

    fn has_words(&self, title: &str, artist: &str) -> bool {
        let found = |word: &String| title.contains(word) || artist.contains(word);
        !self.words.is_empty() && self.words.iter().all(found)
    }

    /// What to color for a song that [`Self::find`] has found.
    pub fn reasons(
        &self,
        title: &str,
        artist: &str,
        meta: &SongMetadata,
        lyrics: Option<&SearchText>,
    ) -> Reasons {
        let folded = [title, artist].map(fold);
        let facts = FactWords::new(meta);
        let hit = self.find(&folded[0], &folded[1], &facts, lyrics);
        let words: Vec<&str> = match hit {
            None | Some(Hit::Name | Hit::Lyrics) => vec![&self.phrase],
            Some(Hit::Words) => self.words.iter().map(String::as_str).collect(),
            Some(Hit::Facts | Hit::Mixed) => self.parts.iter().map(|w| w.text.as_str()).collect(),
        };
        let marks = |name: &str| joined(words.iter().flat_map(|word| match_ranges(name, word)));
        let mut reasons = Reasons {
            title: marks(title),
            artist: marks(artist),
            facts: Vec::new(),
            lyrics: None,
        };
        if matches!(hit, Some(Hit::Facts | Hit::Mixed)) {
            reasons.facts = self.found_facts(meta);
        }
        let Some(lyrics) = lyrics else {
            return reasons;
        };
        reasons.lyrics = if hit == Some(Hit::Mixed) {
            // The longest word that stands nowhere else says most about the song.
            let elsewhere = |word: &Word| {
                folded.iter().any(|name| name.contains(&word.text)) || facts.have(word)
            };
            let sung = self.parts.iter().filter(|word| !elsewhere(word));
            let word = sung.max_by_key(|word| word.text.chars().count());
            word.and_then(|word| {
                let around = lyrics.excerpt_of_word(&word.text, AROUND)?;
                let marks = word_ranges(&around, &word.text);
                Some((around, marks))
            })
        } else {
            let around = lyrics.excerpt(&self.phrase, AROUND);
            around.map(|around| {
                let marks = match_ranges(&around, &self.phrase);
                (around, marks)
            })
        };
        reasons
    }

    /// Every fact that one of the words means.
    fn found_facts(&self, meta: &SongMetadata) -> Vec<FoundFact> {
        let mut found = Vec::new();
        let mut look = |kind, value: String, alone: FactWords| {
            let mut ranges = Vec::new();
            for word in self.parts.iter().filter(|word| alone.have(word)) {
                let marks = word_ranges(&value, &word.text);
                if marks.is_empty() {
                    // A decade means the whole year, and "deutsch" means all of "German".
                    ranges.push(0..value.len());
                }
                ranges.extend(marks);
            }
            if !ranges.is_empty() {
                let ranges = joined(ranges.into_iter());
                found.push(FoundFact {
                    kind,
                    value,
                    ranges,
                });
            }
        };
        if let Some(year) = song_year(meta) {
            let alone = FactWords {
                years: vec![year..=year],
                ..Default::default()
            };
            look(FactKind::Year, year.to_string(), alone);
        }
        for (kind, value) in values(meta) {
            let mut alone = FactWords::default();
            alone.add(kind, &fold(value));
            look(kind, value.to_string(), alone);
        }
        found
    }
}

/// Why a song is among the hits: what to color in its names, and the facts and the words
/// of the lyrics that were found.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reasons {
    pub title: Vec<Range<usize>>,
    pub artist: Vec<Range<usize>>,
    pub facts: Vec<FoundFact>,
    /// Some words of the lyrics, and what was found in them.
    pub lyrics: Option<(String, Vec<Range<usize>>)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundFact {
    pub kind: FactKind,
    /// As the chart writes it.
    pub value: String,
    pub ranges: Vec<Range<usize>>,
}

/// Ranges in their order. Those that touch become one.
fn joined(ranges: impl Iterator<Item = Range<usize>>) -> Vec<Range<usize>> {
    let mut ranges: Vec<_> = ranges.collect();
    ranges.sort_by_key(|range| range.start);
    let mut joined: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match joined.last_mut().filter(|last| last.end >= range.start) {
            Some(last) => last.end = last.end.max(range.end),
            None => joined.push(range),
        }
    }
    joined
}

#[cfg(test)]
mod tests {
    use super::*;

    fn texts(list: &[&str]) -> Vec<String> {
        list.iter().map(|text| text.to_string()).collect()
    }

    /// Title, artist, facts and lyrics of an invented song.
    struct Tune {
        names: [&'static str; 2],
        meta: SongMetadata,
        lyrics: SearchText,
    }

    impl Tune {
        fn new(title: &'static str, artist: &'static str, lyrics: &str) -> Self {
            Self {
                names: [title, artist],
                meta: SongMetadata::default(),
                lyrics: SearchText::new(lyrics.into()),
            }
        }

        fn hit(&self, typed: &str, lyrics: bool) -> Option<Hit> {
            let [title, artist] = self.names.map(fold);
            let lyrics = lyrics.then_some(&self.lyrics);
            SongQuery::new(typed).find(&title, &artist, &FactWords::new(&self.meta), lyrics)
        }

        fn reasons(&self, typed: &str) -> Reasons {
            let [title, artist] = self.names;
            SongQuery::new(typed).reasons(title, artist, &self.meta, Some(&self.lyrics))
        }
    }

    fn glass_harbor() -> Tune {
        let mut tune = Tune::new(
            "Glass Harbor",
            "The Synthetics",
            "snow is falling on the pier",
        );
        tune.meta.year = Some(1984);
        tune.meta.language = texts(&["German", "English"]);
        tune.meta.genre = texts(&["Soft Rock", "R&B"]);
        tune.meta.edition = texts(&["Party Hits 3"]);
        tune.meta.tags = texts(&["Weihnachten"]);
        tune
    }

    #[test]
    fn words_are_found_in_any_order_over_title_and_artist() {
        let hit = |typed: &str, title: &str, artist: &str| {
            SongQuery::new(typed).in_names(&fold(title), &fold(artist))
        };
        let (title, artist) = ("Tänzende Königin", "The Synthetics");
        for (typed, expected) in [
            ("tanzende kon", Some(Hit::Name)),
            ("the syn", Some(Hit::Name)),
            ("the ", Some(Hit::Name)),
            ("synth konig", Some(Hit::Words)),
            ("  KÖNIGIN   the ", Some(Hit::Words)),
            ("königin tänzende", Some(Hit::Words)),
            // Signs between the names are no words.
            ("The Synthetics - Tänzende Königin", Some(Hit::Words)),
            ("königin, the", Some(Hit::Words)),
            // A half word counts, as it does while it is typed.
            ("the queen", None),
            ("", None),
            // A space is no word that every song has.
            ("   ", None),
            ("-", None),
        ] {
            assert_eq!(hit(typed, title, artist), expected, "{typed:?}");
        }
        assert_eq!(hit("-", "Uh-Oh", "X"), Some(Hit::Name));
        // The two names do not touch each other.
        assert_eq!(hit("ab", "xa", "bx"), None);
        assert_eq!(hit("a b", "xa", "bx"), Some(Hit::Words));
        assert!(Hit::ALL.is_sorted());
    }

    #[test]
    fn every_word_may_stand_in_another_fact() {
        let tune = glass_harbor();
        for typed in [
            "synthetics 1984",
            "1984 glass",
            "deutsch 80er rock",
            "Rock German 80s",
            "englisch 1980-1989",
            "weihnachten englisch",
            "WEIHNACHTEN",
            "party hits",
            "r&b",
            "80er Jahre",
            "1980er",
            "198",
            "80",
            "84",
            "synthetics 1",
            "synthetics 19",
            "rock d",
            "gérman",
        ] {
            assert_eq!(tune.hit(typed, true), Some(Hit::Facts), "{typed}");
            // The setting that leaves out the lyrics leaves out nothing else.
            assert_eq!(tune.hit(typed, false), Some(Hit::Facts), "{typed}");
        }
        for typed in [
            "1985",
            "90er",
            "synthetics 1990-1999",
            "französisch",
            "synthetics pop",
            // The middle of a word is found in names only.
            "ock",
            "eihnachten",
            // Too short to say what it will be.
            "19",
            "8",
            "de",
            "pa",
        ] {
            assert_eq!(tune.hit(typed, true), None, "{typed}");
        }
    }

    #[test]
    fn the_better_hit_counts() {
        let tune = glass_harbor();
        for (typed, hit) in [
            ("harbor", Some(Hit::Name)),
            ("harbor the", Some(Hit::Words)),
            ("harbor rock", Some(Hit::Facts)),
            ("falling on", Some(Hit::Lyrics)),
            ("all", Some(Hit::Lyrics)),
            ("snow harbor", Some(Hit::Mixed)),
            ("pier falling 1984", Some(Hit::Mixed)),
            // Every "man" and every "all" would be in half of the songs.
            ("harbor all", None),
            ("snow 1985", None),
        ] {
            assert_eq!(tune.hit(typed, true), hit, "{typed}");
            let names = hit.filter(|hit| *hit < Hit::Lyrics);
            assert_eq!(tune.hit(typed, false), names, "{typed}");
        }
        // The year is also a text.
        let old = Tune::new("1999", "Nobody", "");
        assert_eq!(old.hit("1999", true), Some(Hit::Name));
    }

    #[test]
    fn a_decade_may_stand_in_a_tag_instead_of_the_year() {
        let mut tune = Tune::new("A", "B", "");
        tune.meta.tags = texts(&["Hits der 80er"]);
        assert_eq!(tune.hit("80s", true), Some(Hit::Facts));
        assert_eq!(tune.hit("1980-1999", true), Some(Hit::Facts));
        // Nobody knows which year it was.
        assert_eq!(tune.hit("1984", true), None);
        // A number is not a decade by itself.
        tune.meta.tags = texts(&["Top 80", "24-7"]);
        assert_eq!(tune.hit("80s", true), None);
        assert_eq!(tune.hit("top 80", true), Some(Hit::Facts));
    }

    #[test]
    fn scripts_without_spaces_are_found_everywhere() {
        let mut tune = Tune::new("A", "B", "夜の海へ行く");
        tune.meta.language = texts(&["日本語"]);
        for typed in ["日本", "本語", "japanisch", "japanese 日本"] {
            assert_eq!(tune.hit(typed, true), Some(Hit::Facts), "{typed}");
        }
        assert_eq!(tune.hit("日本 海へ", true), Some(Hit::Mixed));
    }

    #[test]
    fn what_was_found_is_marked_where_it_stands() {
        let marked = |name: &str, ranges: &[Range<usize>]| -> Vec<String> {
            ranges.iter().map(|r| name[r.clone()].to_string()).collect()
        };
        let none = Vec::<String>::new();
        let tune = Tune::new("Song Banana", "Ana Son", "");
        let names = |typed: &str| {
            let found = tune.reasons(typed);
            let [title, artist] = tune.names;
            [marked(title, &found.title), marked(artist, &found.artist)]
        };
        assert_eq!(names("ana song")[0], ["Song", "anana"]);
        assert_eq!(names("son ban")[1], ["Son"]);
        // The whole text is in one name, so the other one shows no parts of it.
        assert_eq!(names("ana son"), [none.clone(), vec!["Ana Son".into()]]);
        assert_eq!(names("nothing"), [none.clone(), none.clone()]);

        let tune = glass_harbor();
        let facts = |typed: &str| -> Vec<(FactKind, Vec<String>)> {
            let found = tune.reasons(typed).facts.into_iter();
            let shown = found.map(|fact| (fact.kind, marked(&fact.value, &fact.ranges)));
            shown.collect()
        };
        assert_eq!(
            facts("deutsch 80er rock"),
            [
                (FactKind::Year, texts(&["1984"])),
                (FactKind::Language, texts(&["German"])),
                (FactKind::Genre, texts(&["Rock"])),
            ]
        );
        assert_eq!(facts("weihn"), [(FactKind::Tag, texts(&["Weihn"]))]);
        assert_eq!(facts("party glass")[0].0, FactKind::Edition);
        let found = tune.reasons("rock harbor");
        assert_eq!(marked("Glass Harbor", &found.title), ["Harbor"]);
        assert_eq!(found.lyrics, None);
        // Whoever types a name sees no other reason.
        assert!(facts("glass").is_empty());

        let (words, ranges) = tune.reasons("glass falling").lyrics.unwrap();
        assert_eq!(marked(&words, &ranges), ["falling"]);
        let found = tune.reasons("falling on");
        let (words, ranges) = found.lyrics.unwrap();
        assert_eq!(marked(&words, &ranges), ["falling on"]);
        assert!(found.title.is_empty() && found.facts.is_empty());
    }
}
