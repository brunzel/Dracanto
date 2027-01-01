//! The pages of the help, built into the game from `docs/help`. A page has one
//! file for each language it is written in; the other languages of the game show
//! the English one. The page of the keys is made from [`super::keys`] instead,
//! so that it speaks every language.

use std::borrow::Cow;

use rsing_library::Language;

use super::keys;
use super::markdown::{parse, plain, Block};

/// Column order shared by articles, headings, illustrations and descriptions
/// of shortcuts that only appear in the help.
pub const WRITTEN: [Language; 4] = [
    Language::English,
    Language::German,
    Language::Spanish,
    Language::French,
];

pub fn localized<T: Copy>(language: Language, choices: [T; WRITTEN.len()]) -> T {
    let column = WRITTEN.iter().position(|&l| l == language).unwrap_or(0);
    choices[column]
}

/// A page and its texts.
#[derive(Debug)]
pub struct Page {
    /// File name without ending; links use it.
    pub id: &'static str,
    files: [&'static str; WRITTEN.len()],
}

/// Pages that stand together in the contents.
#[derive(Debug)]
pub struct Group {
    titles: [&'static str; WRITTEN.len()],
    pub pages: &'static [Page],
}

macro_rules! text {
    ($language:literal, $id:literal) => {
        include_str!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/help/",
            $language,
            "/",
            $id,
            ".md"
        ))
    };
}

macro_rules! groups {
    ($($en:literal / $de:literal / $es:literal / $fr:literal: $($id:literal)+;)+) => {
        &[$(Group {
            titles: [$en, $de, $es, $fr],
            pages: &[$(Page {
                id: $id,
                files: [text!("en", $id), text!("de", $id), text!("es", $id), text!("fr", $id)],
            }),+],
        }),+]
    };
}

/// All pages in the order of the contents. The wiki has the same order: its
/// script reads this table.
pub const GROUPS: &[Group] = groups! {
    "Get started" / "Erste Schritte" / "Para empezar" / "Pour commencer":
        "getting-started" "songs" "microphones" "players" "gamepad";
    "Sing" / "Singen" / "Cantar" / "Chanter":
        "song-selection" "playlists" "singing" "duets" "scoring" "medley" "karaoke" "challenge" "party"
        "open-mic" "modes" "statistics";
    "Make it yours" / "Anpassen" / "Personalizar" / "Personnaliser":
        "settings" "themes" "camera-and-recording" "editor";
    "Look it up" / "Nachschlagen" / "Consultas" / "Référence":
        "keys" "data" "troubleshooting" "about";
};

macro_rules! jpeg {
    ($lang:literal, $name:literal) => {
        include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../docs/help/",
            $lang,
            "/pictures/",
            $name,
            ".jpg"
        ))
    };
}

macro_rules! pictures {
    ($($name:literal)*) => {
        &[$(($name, [
            jpeg!("en", $name), jpeg!("de", $name), jpeg!("es", $name), jpeg!("fr", $name),
        ])),*]
    };
}

type Picture = (&'static str, [&'static [u8]; WRITTEN.len()]);

/// One screenshot per article language.
const PICTURES: &[Picture] = pictures! {
    "song-selection"
    "singing"
    "retro"
    "results"
    "song-menu"
    "playlists"
    "players"
    "karaoke-solo"
    "people-list"
    "party-menu"
    "party-league"
    "party-ttt"
    "party-bracket"
    "party-groups"
    "contests"
    "party-setup"
    "party-options"
    "party-round"
    "party-table"
    "open-mic"
    "modes"
    "six-singers"
    "duet"
    "microphones"
    "gamepad"
    "settings"
    "skipped-songs"
    "medley-queue"
    "challenge-round"
    "statistics"
    "editor"
};

/// The language in which the pages are shown.
pub fn written(language: Language) -> Language {
    localized(language, WRITTEN)
}

impl Group {
    pub fn title(&self, language: Language) -> &'static str {
        localized(language, self.titles)
    }
}

impl Page {
    pub fn source(&self, language: Language) -> Cow<'static, str> {
        if self.id == "keys" {
            return keys::markdown(language).into();
        }
        self.file(language).into()
    }

    /// The file in `docs/help`, also of the page of the keys.
    pub fn file(&self, language: Language) -> &'static str {
        localized(language, self.files)
    }

    pub fn blocks(&self, language: Language) -> Vec<Block> {
        parse(&self.source(language))
    }

    /// The text of its first heading.
    pub fn title(&self, language: Language) -> String {
        let source = self.source(language);
        let first = source.lines().find(|line| line.starts_with("# "));
        let title = first.map_or(self.id, |line| &line[2..]);
        plain(&super::markdown::spans(title))
    }
}

pub fn all() -> impl Iterator<Item = &'static Page> {
    GROUPS.iter().flat_map(|group| group.pages)
}

pub fn count() -> usize {
    all().count()
}

pub fn at(index: usize) -> &'static Page {
    all().nth(index).unwrap_or(&GROUPS[0].pages[0])
}

pub fn index_of(id: &str) -> Option<usize> {
    all().position(|page| page.id == id)
}

/// The page and the heading of a link that stands on `from`. `None` leads out
/// of the help.
pub fn goal(from: usize, link: &str) -> Option<(usize, Option<&str>)> {
    let (file, heading) = match link.split_once('#') {
        Some((file, heading)) => (file, Some(heading)),
        None => (link, None),
    };
    if file.is_empty() {
        return Some((from, heading));
    }
    Some((index_of(file.strip_suffix(".md")?)?, heading))
}

/// The bytes of a JPEG.
pub fn picture(name: &str, language: Language) -> Option<&'static [u8]> {
    let (_, files) = PICTURES.iter().find(|(own, ..)| *own == name)?;
    Some(localized(language, *files))
}

/// Width and height, without decoding it.
pub fn picture_size(name: &str, language: Language) -> Option<(f32, f32)> {
    jpeg_size(picture(name, language)?)
}

fn jpeg_size(data: &[u8]) -> Option<(f32, f32)> {
    let number = |at: usize| Some(u16::from_be_bytes([*data.get(at)?, *data.get(at + 1)?]));
    let mut at = 2;
    loop {
        if *data.get(at)? != 0xff {
            return None;
        }
        match *data.get(at + 1)? {
            // The frame header, whatever its coding is.
            0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                return Some((number(at + 7)?.into(), number(at + 5)?.into()));
            }
            _ => at += 2 + usize::from(number(at + 2)?),
        }
    }
}

#[cfg(test)]
pub(super) fn picture_names() -> impl Iterator<Item = &'static str> {
    PICTURES.iter().map(|(name, ..)| *name)
}
