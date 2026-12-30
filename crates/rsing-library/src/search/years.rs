//! Years, decades and spans of years as people type them: 1984, 80er, 1980s, années 80,
//! 1990-1999. All texts are folded already, see [`super::fold`].

use std::ops::RangeInclusive;

/// The years that a word can mean. "20s" is a hundred years ago, or now.
pub(super) type Years = Vec<RangeInclusive<i64>>;

/// What stands behind the number of a decade, in the languages of the game and some of
/// their neighbors.
const ENDINGS: [&str; 41] = [
    "s",
    "'s",
    "ies",
    "'ies", // English
    "er",
    "'er",
    "ern",
    "er-jahre",
    "er-jahren", // German
    "'erne",
    "erne",
    "-tallet",
    "-talet",
    "-luku", // Danish, Norwegian, Swedish, Finnish
    "an",
    "-an", // Indonesian
    "'ler",
    "ler",
    "'lar",
    "lar",
    "'li",
    "'lerin",
    "'larin", // Turkish
    "-е",
    "-х",
    "-ые",
    "-ых",
    "е",
    "х", // Russian
    ".",
    "-te", // Czech, Polish
    "年代",
    "년대", // Chinese and Japanese, Korean
    "-এর",
    "এর", // Bengali
    "கள்",
    "-கள்",
    "களில்", // Tamil
    "ల",
    "లు",
    "ల్లో", // Telugu
];

/// Words before a number that make it a decade: années 80, anni '80, años 80.
const BEFORE: [&str; 24] = [
    "anos",
    "los anos",
    "los",
    "decada de",
    "decada de los",
    "decada dos",
    "annees",
    "les annees",
    "anni",
    "gli anni",
    "jaren",
    "de jaren",
    "lata",
    "tahun",
    "era",
    "dekade",
    "dekada",
    "dekada ng",
    "thap nien",
    "nam",
    "nhung nam",
    "miaka ya",
    "shekarun",
    "leta",
];

/// Words behind a decade that say nothing more: 80er Jahre, 80-е годы.
const BEHIND: [&str; 12] = [
    "jahre",
    "jahren",
    "yillar",
    "yillari",
    "yillarin",
    "годы",
    "годов",
    "годах",
    "leta",
    "दशक",
    "दशकात",
    "দশক",
];

/// Hindi and Marathi put a small word between the number and the decade.
const BETWEEN: [&str; 6] = ["के", "का", "की", "च्या", "चे", "चा"];

/// Bring the words together that name years: "1990 - 1999" and "80er Jahre". Everything
/// else stays a word of its own.
pub(super) fn grouped(words: &[&str]) -> Vec<(String, Option<Years>)> {
    let mut groups = Vec::new();
    let mut rest = words;
    while !rest.is_empty() {
        let (count, years) = beginning(rest);
        groups.push((rest[..count].join(" "), years));
        rest = &rest[count..];
    }
    groups
}

/// How many of the first words belong together, and the years that they mean.
fn beginning(words: &[&str]) -> (usize, Option<Years>) {
    for count in (2..=words.len().min(3)).rev() {
        // "Queen 1990 - Live": this dash only separates.
        if words[count - 1] == "-" && count < words.len() {
            continue;
        }
        if let Some(years) = span(&words[..count].concat()) {
            // "1990 1999" is no span.
            let dashed = |at: usize| words[at - 1].ends_with('-') || words[at].starts_with('-');
            if (1..count).all(dashed) {
                return (count, Some(years));
            }
        }
    }
    for count in (1..=3).rev().filter(|count| *count < words.len()) {
        let decade = plain_decade(words[count]).or_else(|| decade(words[count], false));
        if let (true, Some(years)) = (BEFORE.contains(&words[..count].join(" ").as_str()), decade) {
            return (count + 1, Some(years));
        }
    }
    let first = words[0];
    let behind = |at: usize| words.get(at).is_some_and(|word| BEHIND.contains(word));
    if let Some(years) = decade(first, false) {
        return (if behind(1) { 2 } else { 1 }, Some(years));
    }
    let linked = words.get(1).is_some_and(|word| BETWEEN.contains(word));
    if let (true, Some(years)) = (linked && behind(2), plain_decade(first)) {
        return (3, Some(years));
    }
    (1, span(first).or_else(|| number(first)))
}

/// A number that can be a decade if its neighbors say so: 80, '80 or 1980.
fn plain_decade(word: &str) -> Option<Years> {
    ten_years(word.strip_prefix('\'').unwrap_or(word))
}

/// 80s, 80er, '80s or 1980s. Somebody who is still typing has only the beginning of the
/// ending; `complete` wants all of it.
pub(super) fn decade(word: &str, complete: bool) -> Option<Years> {
    let short = word.strip_prefix('\'');
    let word = short.unwrap_or(word);
    let (digits, ending) = word.split_at(digits(word));
    let known = |known: &&str| match complete {
        true => *known == ending,
        false => known.starts_with(ending),
    };
    // "1990-" is the beginning of a span.
    let named = !ending.is_empty() && !(ending == "-" && digits.len() == 4);
    let named = named && ENDINGS.iter().any(known);
    (named || (short.is_some() && ending.is_empty()))
        .then(|| ten_years(digits))
        .flatten()
}

/// The ten years from 80 or 1980 on.
fn ten_years(digits: &str) -> Option<Years> {
    let first: i64 = digits.parse().ok().filter(|first| first % 10 == 0)?;
    let firsts = match (digits.len(), first) {
        (4, 1000..) => vec![first],
        (2, 20) => vec![1920, 2020],
        (2, 0..20) => vec![2000 + first],
        (2, _) => vec![1900 + first],
        _ => return None,
    };
    Some(firsts.into_iter().map(|at| at..=at + 9).collect())
}

/// A bare number: a year, or its first digits while somebody types it. Two digits can also
/// be the end of a year.
fn number(word: &str) -> Option<Years> {
    if word.is_empty() || digits(word) < word.len() {
        return None;
    }
    let value: i64 = word.parse().ok()?;
    let years = match (word.len(), value) {
        (4, 1000..) => value..=value,
        (3, 100..) => value * 10..=value * 10 + 9,
        (2, 15..=21) => value * 100..=value * 100 + 99,
        (2, _) if value % 10 == 0 => return ten_years(word),
        (2, _) => short_year(value)..=short_year(value),
        (1, 1 | 2) => value * 1000..=value * 1000 + 999,
        (1, 3..) => 1900 + value * 10..=1909 + value * 10,
        _ => return None,
    };
    Some(vec![years])
}

fn short_year(value: i64) -> i64 {
    value + if value < 30 { 2000 } else { 1900 }
}

/// 1990-1999, 1990-99, 80s-90s or 90-99. Without an end it goes on until today, and an end
/// that is still being typed reaches as far as it can.
fn span(word: &str) -> Option<Years> {
    let dash = word.match_indices('-').map(|(at, _)| at).find(|&at| {
        let next = &word[at + 1..];
        next.is_empty() || next.starts_with(|c: char| c == '\'' || c.is_ascii_digit())
    })?;
    let (from, to) = (&word[..dash], &word[dash + 1..]);
    let years = edge(from)?;
    let first = years.first()?;
    if to.is_empty() {
        // "80-" is too little to say what it will be.
        return (from.len() > 2).then(|| vec![*first.start()..=9999]);
    }
    let short = |to: &str| -> Option<i64> {
        let value: i64 = to.parse().ok()?;
        let century = first.start() / 100 * 100;
        match to.len() {
            2 if century + value >= *first.start() => Some(century + value),
            2 if value < 15 => Some(century + 100 + value),
            1..=3 if value > 0 => Some((value + 1) * 10_i64.pow(4 - to.len() as u32) - 1),
            _ => None,
        }
    };
    let written_out = from.len() > 2 && digits(to) == to.len() && to.len() < 4;
    let last = if written_out {
        short(to)?..=short(to)?
    } else {
        edge(to)?.pop()?
    };
    let (start, end) = (first.start(), last.end());
    Some(vec![*start.min(last.start())..=*end.max(first.end())])
}

/// One end of a span.
fn edge(word: &str) -> Option<Years> {
    let bare = digits(word) == word.len();
    let years = decade(word, false).or_else(|| number(word).filter(|_| bare))?;
    match word.len() {
        // The first digits of a year are no year.
        1 | 3 if bare => None,
        2 if bare => ten_years(word).or_else(|| {
            let year = short_year(word.parse().ok()?);
            Some(vec![year..=year])
        }),
        _ => Some(years),
    }
}

/// How many digits the word begins with.
fn digits(word: &str) -> usize {
    word.bytes().take_while(u8::is_ascii_digit).count()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::fold;

    fn years(typed: &str) -> Vec<(String, Option<Years>)> {
        let typed = fold(typed);
        grouped(&typed.split_whitespace().collect::<Vec<_>>())
    }

    /// The only years of a text, in which nothing else stands.
    fn only(typed: &str) -> Option<(i64, i64)> {
        match years(typed).as_slice() {
            [(_, Some(years))] => {
                let (first, last) = (years.first()?, years.last()?);
                Some((*first.start(), *last.end()))
            }
            _ => None,
        }
    }

    #[test]
    fn a_decade_is_understood_in_many_languages() {
        for typed in [
            "80s",
            "80er",
            "80e",
            "80's",
            "’80s",
            "'80",
            "1980s",
            "1980er",
            "80er Jahre",
            "80er-Jahre",
            "80ern",
            "años 80",
            "los 80",
            "los años 80",
            "década de 1980",
            "années 80",
            "les années 1980",
            "anni 80",
            "anni ’80",
            "80年代",
            "1980年代",
            "80년대",
            "anos 80",
            "década de 80",
            "tahun 80-an",
            "80an",
            "80-е",
            "80-е годы",
            "80'ler",
            "80'li yıllar",
            "những năm 80",
            "thập niên 80",
            "80 के दशक",
            "80 च्या दशकात",
            "80-এর দশক",
            "80களில்",
            "80ల్లో",
            "miaka ya 80",
            "shekarun 80",
            "dekada 80",
            "80-tallet",
            "lata 80.",
            "jaren 80",
        ] {
            assert_eq!(only(typed), Some((1980, 1989)), "{typed}");
        }
        assert_eq!(only("2000er"), Some((2000, 2009)));
        assert_eq!(only("00s"), Some((2000, 2009)));
        assert_eq!(only("10er"), Some((2010, 2019)));
        // A hundred years ago, or now.
        assert_eq!(years("20er")[0].1, Some(vec![1920..=1929, 2020..=2029]));
        // Neither a decade nor a year.
        for typed in [
            "10cc", "85s", "50cent", "808", "mp3", "8-bit", "1980x", "'n'",
        ] {
            let is_decade = decade(&fold(typed), false).is_some();
            assert!(!is_decade, "{typed}");
        }
        // Fifty years are no fifties.
        assert_eq!(years("50 Jahre").len(), 2);
    }

    #[test]
    fn a_year_narrows_the_songs_from_its_first_digit_on() {
        for (typed, expected) in [
            ("1984", (1984, 1984)),
            ("198", (1980, 1989)),
            ("19", (1900, 1999)),
            ("20", (2000, 2099)),
            ("1", (1000, 1999)),
            ("8", (1980, 1989)),
            ("80", (1980, 1989)),
            ("84", (1984, 1984)),
            ("05", (2005, 2005)),
        ] {
            assert_eq!(only(typed), Some(expected), "{typed}");
        }
        for typed in ["0", "0815", "19845", "4711a"] {
            assert_eq!(only(typed), None, "{typed}");
        }
    }

    #[test]
    fn a_span_may_be_written_in_many_ways_and_backwards() {
        for typed in [
            "1990-1999",
            "1990–1999",
            "1990 - 1999",
            "1990 – 1999",
            "1990- 1999",
            "1990 -1999",
            "1990-99",
            "1999-1990",
            "90-99",
            "90s-90s",
        ] {
            assert_eq!(only(typed), Some((1990, 1999)), "{typed}");
        }
        assert_eq!(only("80s-90s"), Some((1980, 1999)));
        assert_eq!(only("80-90er"), Some((1980, 1999)));
        assert_eq!(only("80er - 2000er"), Some((1980, 2009)));
        assert_eq!(only("1998-2003"), Some((1998, 2003)));
        assert_eq!(only("1998-03"), Some((1998, 2003)));
        // On the way to 1990-1999 no letter takes the songs away.
        for (typed, last) in [
            ("1990-", 9999),
            ("1990 -", 9999),
            ("1990-1", 1999),
            ("1990-19", 1999),
            ("1990-199", 1999),
        ] {
            assert_eq!(only(typed), Some((1990, last)), "{typed}");
        }
        // Two years beside each other are two words.
        assert_eq!(years("1990 1999").len(), 2);
        assert_eq!(years("queen 1990 - 1999 rock").len(), 3);
        assert_eq!(years("24-7")[0].1, None);
    }

    #[test]
    fn every_ending_and_every_word_is_folded() {
        let words = ENDINGS.iter().chain(&BEFORE).chain(&BEHIND).chain(&BETWEEN);
        for word in words {
            assert_eq!(fold(word), *word);
        }
    }
}
