//! In-memory lyric search and UTF-8-safe match excerpts.

use std::ops::Range;
use std::sync::Arc;

/// Display text plus a folded index built once while scanning the library. Copies share it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchText {
    text: Arc<str>,
    folded: Arc<str>,
}

impl SearchText {
    pub fn new(text: String) -> Self {
        Self {
            folded: fold(&text).into(),
            text: text.into(),
        }
    }

    pub fn from_song(song: &rsing_format::Song) -> Self {
        // A phrase break is a word boundary. Keep the voices of a duet apart so a
        // query cannot accidentally join the end of one singer to another.
        let sections = [&song.lines, &song.p1_lines, &song.p2_lines];
        Self::new(
            sections
                .into_iter()
                .map(|lines| {
                    let mut text = String::new();
                    for line in lines {
                        for word in line.lyric().split_whitespace() {
                            if !text.is_empty() {
                                text.push(' ');
                            }
                            text.push_str(word);
                        }
                    }
                    text
                })
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join("\n"),
        )
    }

    /// Whether the text contains `query`, which the caller has run through
    /// [`fold`] once for all songs.
    pub fn contains_folded(&self, query: &str) -> bool {
        !query.is_empty() && self.folded.contains(query)
    }

    /// First lyric hit with bounded context on either side. The complete hit
    /// is retained even for long queries; context never crosses duet sections.
    pub fn excerpt(&self, query: &str, context_chars: usize) -> Option<String> {
        let folded_query = fold(query);
        if folded_query.is_empty() {
            return None;
        }
        let start = self.folded.find(&folded_query)?;
        let hit = original_range(&self.text, start..start + folded_query.len());
        let before = &self.text[..hit.start];
        let after = &self.text[hit.end..];
        let left = before
            .char_indices()
            .rev()
            .take(context_chars)
            .take_while(|(_, c)| *c != '\n')
            .last()
            .map_or(hit.start, |(i, _)| i);
        let right = after
            .char_indices()
            .take(context_chars)
            .take_while(|(_, c)| *c != '\n')
            .last()
            .map_or(hit.end, |(i, c)| hit.end + i + c.len_utf8());
        // Prefer complete context words; a match inside a word is never cut.
        let left = if left > 0 && !self.text[..left].ends_with(char::is_whitespace) {
            self.text[left..hit.start]
                .find(char::is_whitespace)
                .map_or(left, |i| left + i)
        } else {
            left
        };
        let right =
            if right < self.text.len() && !self.text[right..].starts_with(char::is_whitespace) {
                self.text[hit.end..right]
                    .rfind(char::is_whitespace)
                    .map_or(right, |i| hit.end + i)
            } else {
                right
            };
        Some(format!("... {} ...", self.text[left..right].trim()))
    }
}

/// What somebody looks for among the songs, folded once for all of them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SongQuery {
    /// As it was typed.
    phrase: String,
    words: Vec<String>,
}

/// How a song was found. The better hits come first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hit {
    /// The title or the artist contains the text as it was typed.
    Name,
    /// Title and artist together contain every word, in any order.
    Words,
    /// Only the lyrics contain the text.
    Lyrics,
}

impl SongQuery {
    pub fn new(typed: &str) -> Self {
        let phrase = fold(typed);
        let mut words: Vec<String> = phrase.split_whitespace().map(str::to_string).collect();
        words.sort();
        words.dedup();
        Self { phrase, words }
    }

    /// Nothing that a text could contain.
    pub fn is_empty(&self) -> bool {
        self.phrase.is_empty()
    }

    /// Look at title and artist, both already folded.
    pub fn in_names(&self, title: &str, artist: &str) -> Option<Hit> {
        if self.is_empty() {
            None
        } else if title.contains(&self.phrase) || artist.contains(&self.phrase) {
            Some(Hit::Name)
        } else {
            self.has_words(title, artist).then_some(Hit::Words)
        }
    }

    pub fn in_lyrics(&self, lyrics: &SearchText) -> Option<Hit> {
        lyrics.contains_folded(&self.phrase).then_some(Hit::Lyrics)
    }

    fn has_words(&self, title: &str, artist: &str) -> bool {
        let found = |word: &String| title.contains(word) || artist.contains(word);
        !self.words.is_empty() && self.words.iter().all(found)
    }
}

/// What to highlight in one of the two names of a song: the text as it was
/// typed, or the single words if only they led to this song.
pub fn name_ranges(name: &str, typed: &str, title: &str, artist: &str) -> Vec<Range<usize>> {
    let query = SongQuery::new(typed);
    if query.in_names(&fold(title), &fold(artist)) != Some(Hit::Words) {
        return match_ranges(name, typed);
    }
    let words = query.words.iter();
    let mut ranges: Vec<_> = words.flat_map(|word| match_ranges(name, word)).collect();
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

/// The form in which texts are compared: without upper case and accents, and
/// with the letters, quotes and dashes that every keyboard types. Charts mix ’,
/// ´ and ', so nobody could guess the spelling that finds a song.
pub fn fold(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for c in text.chars() {
        // Nothing but the accent grave stands for another sign in ASCII.
        if c.is_ascii() && c != '`' {
            folded.push(c.to_ascii_lowercase());
        } else {
            folded.extend(folded_letters(c));
        }
    }
    folded
}

fn folded_letters(c: char) -> impl Iterator<Item = char> {
    plain_letters(c).flat_map(|c| {
        let (first, second) = match c {
            '’' | '‘' | '´' | '`' | 'ʼ' | '′' => ('\'', None),
            '“' | '”' | '„' => ('"', None),
            '–' | '—' | '‐' | '‑' => ('-', None),
            '\u{a0}' | '\u{202f}' => (' ', None),
            'đ' => ('d', None),
            'ı' => ('i', None),
            'ł' => ('l', None),
            'ø' => ('o', None),
            'ß' => ('s', Some('s')),
            'æ' => ('a', Some('e')),
            'œ' => ('o', Some('e')),
            c => (c, None),
        };
        std::iter::once(first).chain(second)
    })
}

/// A character without upper case and accents. A combining accent on its own
/// leaves nothing.
pub(crate) fn plain_letters(c: char) -> impl Iterator<Item = char> {
    c.to_lowercase()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .map(base_letter)
}

/// The letter under the accent, for Latin letters.
fn base_letter(c: char) -> char {
    const GROUPS: [(char, &str); 19] = [
        ('a', "àáâãäåāăą"),
        ('c', "çćĉċč"),
        ('d', "ď"),
        ('e', "èéêëēĕėęě"),
        ('g', "ĝğġģ"),
        ('h', "ĥ"),
        ('i', "ìíîïĩīĭį"),
        ('j', "ĵ"),
        ('k', "ķ"),
        ('l', "ĺļľ"),
        ('n', "ñńņň"),
        ('o', "òóôõöōŏőơ"),
        ('r', "ŕŗř"),
        ('s', "śŝşšș"),
        ('t', "ţťț"),
        ('u', "ùúûüũūŭůűųư"),
        ('w', "ŵ"),
        ('y', "ýÿŷ"),
        ('z', "źżž"),
    ];
    match c {
        '\0'..='\u{7f}' => c,
        '\u{80}'..='\u{24f}' => GROUPS
            .iter()
            .find(|(_, accented)| accented.contains(c))
            .map_or(c, |(base, _)| *base),
        'ё' => 'е',
        // Vietnamese letters with two marks, in blocks by letter.
        '\u{1ea0}'..='\u{1eb7}' => 'a',
        '\u{1eb8}'..='\u{1ec7}' => 'e',
        '\u{1ec8}'..='\u{1ecb}' => 'i',
        '\u{1ecc}'..='\u{1ee3}' => 'o',
        '\u{1ee4}'..='\u{1ef1}' => 'u',
        '\u{1ef2}'..='\u{1ef9}' => 'y',
        _ => c,
    }
}

/// Map folded byte offsets back to complete original Unicode characters.
/// Folding can expand characters and drop combining accents; an accent belongs
/// to the letter before it.
fn original_range(text: &str, folded: Range<usize>) -> Range<usize> {
    let mut offset = 0;
    let mut hit: Option<Range<usize>> = None;
    for (i, c) in text.char_indices() {
        let end = offset + folded_letters(c).map(char::len_utf8).sum::<usize>();
        if offset >= folded.end && end > offset {
            break;
        }
        if end > folded.start {
            hit.get_or_insert(i..i).end = i + c.len_utf8();
        }
        offset = end;
    }
    hit.unwrap_or(text.len()..text.len())
}

/// All matching byte ranges in the original text, including overlapping hits.
pub fn match_ranges(text: &str, query: &str) -> Vec<Range<usize>> {
    let query = fold(query);
    if query.is_empty() {
        return Vec::new();
    }
    let folded = fold(text);
    let mut ranges: Vec<Range<usize>> = Vec::new();
    for (i, _) in folded.char_indices() {
        if folded[i..].starts_with(&query) {
            let hit = original_range(text, i..i + query.len());
            if let Some(last) = ranges.last_mut().filter(|last| last.end >= hit.start) {
                last.end = last.end.max(hit.end);
            } else {
                ranges.push(hit);
            }
        }
    }
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_letters_take_a_short_way_to_the_same_result() {
        for c in ('\0'..='\u{7f}')
            .chain('\u{80}'..='\u{24f}')
            .chain("’„–ʼ′\u{202f}".chars())
        {
            let long_way: String = folded_letters(c).collect();
            assert_eq!(fold(&c.to_string()), long_way, "{c:?}");
        }
    }

    #[test]
    fn reconstructs_syllables_spaces_melismas_and_both_voices() {
        let song = rsing_format::parse_song("#TITLE:X\n#ARTIST:Y\n#BPM:120\n: 0 1 0 Hel\n: 1 1 0 lo\n: 2 1 0 ~\n: 3 1 0  world\n- 4\n: 4 1 0 again\nP1\n: 5 1 0 First\nP2\n: 6 1 0 Second\nE\n");
        let lyrics = SearchText::from_song(&song);
        assert_eq!(&*lyrics.text, "Hello world again First\nSecond");
        assert!(lyrics.contains_folded("world again"));
        assert!(lyrics.contains_folded("second"));
        assert!(!lyrics.contains_folded("first second"));
        assert_eq!(
            lyrics.excerpt("WORLD", 6).unwrap(),
            "... Hello world again ..."
        );
        assert!(lyrics.excerpt("~", 30).is_none());
    }

    #[test]
    fn highlights_unicode_case_expansion_repetition_and_overlaps() {
        let text = "İ Über ÜBER banana";
        let ranges = match_ranges(text, "über");
        assert_eq!(
            ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
            ["Über", "ÜBER"]
        );
        assert_eq!(match_ranges(text, "i"), vec![0..2]);
        assert_eq!(match_ranges("banana", "ana"), vec![1..6]);
        assert!(match_ranges(text, "").is_empty());
    }

    #[test]
    fn typographic_signs_and_accents_are_found_and_highlighted_exactly() {
        for (text, query, hit) in [
            ("Say you don’t know", "don't", "don’t"),
            ("Say you don't know", "DON’T", "don't"),
            ("Rock ´n` Roll", "'n'", "´n`"),
            ("Mein Café am Meer", "cafe", "Café"),
            ("Mein Cafe\u{301} am Meer", "cafe", "Cafe\u{301}"),
            ("Mein Cafe\u{301} am Meer", "café am", "Cafe\u{301} am"),
            ("Mein Cafe am Meer", "Café", "Cafe"),
            ("Oh – „so“", "- \"so\"", "– „so“"),
            ("Ёлка", "елка", "Ёлка"),
            ("Ich weiß, daß du", "dass", "daß"),
            ("Tiếng Việt", "tieng viet", "Tiếng Việt"),
            ("GÜNEŞ IŞIĞI", "ışığı", "IŞIĞI"),
        ] {
            let ranges = match_ranges(text, query);
            assert_eq!(
                ranges.iter().map(|r| &text[r.clone()]).collect::<Vec<_>>(),
                [hit],
                "{query} in {text}"
            );
            let lyrics = SearchText::new(text.into());
            assert!(lyrics.contains_folded(&fold(query)));
            assert!(lyrics.excerpt(query, 0).unwrap().contains(hit));
        }
        // Still literal: neither a missing sign nor another letter matches.
        assert!(match_ranges("don’t", "dont").is_empty());
        assert!(match_ranges("Über", "ueber").is_empty());
        // A lone combining accent asks for nothing and matches nothing.
        assert!(match_ranges("Cafe\u{301}", "\u{301}").is_empty());
    }

    #[test]
    fn excerpt_keeps_hit_at_edges_and_bounds_context() {
        let lyrics = SearchText::new("ä".repeat(100) + "NEEDLE" + &"ö".repeat(100));
        let excerpt = lyrics.excerpt("needle", 12).unwrap();
        assert_eq!(excerpt.chars().count(), 38);
        assert_eq!(
            &excerpt[match_ranges(&excerpt, "needle")[0].clone()],
            "NEEDLE"
        );
        assert_eq!(
            SearchText::new("End".into()).excerpt("end", 32).unwrap(),
            "... End ..."
        );
        assert!(lyrics.excerpt("missing", 12).is_none());
        assert!(lyrics.excerpt("", 12).is_none());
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
            ("synth konig", Some(Hit::Words)),
            ("  KÖNIGIN   the ", Some(Hit::Words)),
            ("königin tänzende", Some(Hit::Words)),
            // A half word counts, as it does while it is typed.
            ("the queen", None),
            ("", None),
            // A space is no word that every song has.
            ("   ", None),
        ] {
            assert_eq!(hit(typed, title, artist), expected, "{typed:?}");
        }
        // The two names do not touch each other.
        assert_eq!(hit("ab", "xa", "bx"), None);
        assert_eq!(hit("a b", "xa", "bx"), Some(Hit::Words));
        assert!(Hit::Name < Hit::Words && Hit::Words < Hit::Lyrics);
    }

    #[test]
    fn single_words_are_highlighted_only_where_they_led_to_the_song() {
        let (title, artist) = ("Song Banana", "Ana Son");
        let marked = |name: &str, typed: &str| -> Vec<String> {
            let ranges = name_ranges(name, typed, title, artist);
            ranges.into_iter().map(|r| name[r].to_string()).collect()
        };
        assert_eq!(marked(title, "ana song"), ["Song", "anana"]);
        assert_eq!(marked(artist, "son ban"), ["Son"]);
        // The whole text is in one name, so the other one shows no parts of it.
        assert_eq!(marked(title, "ana son"), Vec::<String>::new());
        assert_eq!(marked(artist, "ana son"), ["Ana Son"]);
        // Found in the lyrics: nothing to show in the names.
        assert_eq!(marked(title, "song moon"), Vec::<String>::new());
    }
}
