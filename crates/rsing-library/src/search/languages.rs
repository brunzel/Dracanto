//! The names under which a language of a song is found, whichever of them the chart uses.

use std::collections::HashMap;
use std::sync::LazyLock;

use super::fold;

/// The English, the German and the own name. Some have more than one.
const NAMES: [&[&str]; 54] = [
    &["English", "Englisch"],
    &["German", "Deutsch"],
    &["Spanish", "Spanisch", "Español", "Castellano"],
    &["French", "Französisch", "Français"],
    &["Italian", "Italienisch", "Italiano"],
    &["Portuguese", "Portugiesisch", "Português"],
    &["Dutch", "Niederländisch", "Holländisch", "Nederlands"],
    &["Swedish", "Schwedisch", "Svenska"],
    &["Norwegian", "Norwegisch", "Norsk"],
    &["Danish", "Dänisch", "Dansk"],
    &["Finnish", "Finnisch", "Suomi"],
    &["Icelandic", "Isländisch", "Íslenska"],
    &["Polish", "Polnisch", "Polski"],
    &["Czech", "Tschechisch", "Čeština", "Česky"],
    &["Slovak", "Slowakisch", "Slovenčina"],
    &["Slovenian", "Slowenisch", "Slovenščina"],
    &["Croatian", "Kroatisch", "Hrvatski"],
    &["Serbian", "Serbisch", "Srpski", "Српски"],
    &["Bosnian", "Bosnisch", "Bosanski"],
    &["Hungarian", "Ungarisch", "Magyar"],
    &["Romanian", "Rumänisch", "Română"],
    &["Bulgarian", "Bulgarisch", "Български"],
    &["Greek", "Griechisch", "Ελληνικά"],
    &["Turkish", "Türkisch", "Türkçe"],
    &["Russian", "Russisch", "Русский"],
    &["Ukrainian", "Ukrainisch", "Українська"],
    &["Japanese", "Japanisch", "日本語"],
    &["Chinese", "Chinesisch", "中文", "Mandarin", "汉语", "漢語"],
    &["Korean", "Koreanisch", "한국어"],
    &["Hindi", "हिन्दी"],
    &["Bengali", "Bengalisch", "বাংলা"],
    &["Tamil", "தமிழ்"],
    &["Telugu", "తెలుగు"],
    &["Marathi", "मराठी"],
    &["Vietnamese", "Vietnamesisch", "Tiếng Việt"],
    &["Indonesian", "Indonesisch", "Bahasa Indonesia"],
    &["Tagalog", "Filipino", "Philippinisch"],
    &["Thai", "Thailändisch", "ไทย", "ภาษาไทย"],
    &["Swahili", "Suaheli", "Kiswahili"],
    &["Hausa"],
    &["Nigerian Pidgin", "Naijá"],
    &["Hebrew", "Hebräisch", "עברית"],
    &["Arabic", "Arabisch", "العربية"],
    &["Persian", "Persisch", "فارسی", "Farsi"],
    &["Latin", "Latein", "Latina"],
    &["Catalan", "Katalanisch", "Català"],
    &["Basque", "Baskisch", "Euskara"],
    &["Irish", "Irisch", "Gaeilge"],
    &["Welsh", "Walisisch", "Cymraeg"],
    &["Estonian", "Estnisch", "Eesti"],
    &["Latvian", "Lettisch", "Latviešu"],
    &["Lithuanian", "Litauisch", "Lietuvių"],
    &["Albanian", "Albanisch", "Shqip"],
    &["Swiss German", "Schweizerdeutsch", "Schwiizerdütsch"],
];

type Row = Vec<String>;

/// All names of the language that this folded text names, folded as well.
fn named(name: &str) -> Option<&'static Row> {
    static ROWS: LazyLock<Vec<Row>> = LazyLock::new(|| {
        let folded = |names: &&[&str]| names.iter().map(|name| fold(name)).collect();
        NAMES.iter().map(folded).collect()
    });
    static PLACES: LazyLock<HashMap<&'static str, usize>> = LazyLock::new(|| {
        let names = |(row, names): (usize, &'static Row)| {
            names.iter().map(move |name| (name.as_str(), row))
        };
        ROWS.iter().enumerate().flat_map(names).collect()
    });
    ROWS.get(*PLACES.get(name)?)
}

/// The other names of the languages in a folded value of `#LANGUAGE`. Charts also write
/// "English (US)" and "German/English".
pub(super) fn other_names(value: &str) -> impl Iterator<Item = &'static str> + use<'_> {
    let whole = named(value.trim());
    let words = value.split(|c: char| !c.is_alphanumeric());
    let words = words.filter_map(named).filter(move |_| whole.is_none());
    let names = whole.into_iter().chain(words).flatten();
    names.map(String::as_str).filter(move |name| *name != value)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Language;

    #[test]
    fn a_language_has_its_english_german_and_own_name() {
        let others = |value: &str| other_names(&fold(value)).collect::<Vec<_>>();
        assert_eq!(others("Deutsch"), ["german"]);
        assert_eq!(others("German"), ["deutsch"]);
        assert_eq!(others("Français"), ["french", "franzosisch"]);
        assert_eq!(others("日本語"), ["japanese", "japanisch"]);
        assert_eq!(others("Tiếng Việt"), ["vietnamese", "vietnamesisch"]);
        // Every name that belongs to a part of the value.
        let both = others("German / English");
        assert!(both.contains(&"deutsch") && both.contains(&"englisch"));
        assert!(others("English (US)").contains(&"englisch"));
        assert!(others("Klingon").is_empty() && others("").is_empty());
    }

    #[test]
    fn the_languages_of_the_game_are_known_and_no_name_means_two() {
        for language in Language::ALL {
            let name = match language {
                Language::ChineseSimplified => "中文",
                Language::PortugueseBrazil => "Português",
                language => language.native_name(),
            };
            assert!(named(&fold(name)).is_some(), "{name}");
        }
        let mut names: Vec<_> = NAMES.iter().flat_map(|row| row.iter()).collect();
        let count = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), count);
    }
}
