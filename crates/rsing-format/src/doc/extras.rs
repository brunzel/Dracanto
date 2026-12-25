//! Everything in a chart that is not sung: tags, blank lines, tempo changes and
//! lines that the game skips. They stay in the order of the file.

use super::one_line;
use super::source::{Origin, Source};
use crate::parser::parse_tag_line;

/// The order of the UltraStar specification (docs/SONG-FORMAT.md, sections 2
/// and 4), for tags that are new in a file. `#RELATIVE` is no longer a part of
/// it and stands before `#BPM`, where the original editor puts it.
const ORDER: [&str; 30] = [
    "VERSION",
    "TITLE",
    "ARTIST",
    "MP3",
    "AUDIO",
    "RELATIVE",
    "BPM",
    "GAP",
    "COVER",
    "BACKGROUND",
    "VIDEO",
    "VIDEOGAP",
    "VOCALS",
    "INSTRUMENTAL",
    "GENRE",
    "TAGS",
    "EDITION",
    "CREATOR",
    "LANGUAGE",
    "YEAR",
    "START",
    "END",
    "PREVIEWSTART",
    "MEDLEYSTARTBEAT",
    "MEDLEYENDBEAT",
    "CALCMEDLEY",
    "P1",
    "P2",
    "PROVIDEDBY",
    "COMMENT",
];

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Kind {
    Tag {
        /// In upper case, as the parser compares it.
        name: String,
        /// `None` for a removed tag of the file. Its place is kept, so that
        /// setting it again restores the old line.
        value: Option<String>,
    },
    /// `B beat bpm`, a change of tempo. The game skips it.
    Tempo {
        /// What its beat counts from in a relative chart.
        offset: i64,
    },
    /// A phrase end without a line before it.
    Stray,
    /// Blank or not understood.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Extra {
    /// Only tags can be new. They belong behind the entry before them.
    pub origin: Origin,
    pub kind: Kind,
}

impl Extra {
    fn new_tag(name: &str, value: &str) -> Self {
        Self {
            origin: Origin::default(),
            kind: Kind::Tag {
                name: name.to_string(),
                value: Some(value.to_string()),
            },
        }
    }

    fn is_tag(&self, wanted: &str) -> bool {
        matches!(&self.kind, Kind::Tag { name, .. } if name == wanted)
    }

    fn value(&self) -> Option<&str> {
        match &self.kind {
            Kind::Tag { value, .. } => value.as_deref(),
            _ => None,
        }
    }

    /// The line for a tag: the old one if it still says the same, else with the
    /// new value inside the old spelling. `None` for a removed tag.
    pub fn tag_text(&self, source: &Source) -> Option<String> {
        let Kind::Tag { name, value } = &self.kind else {
            return None;
        };
        let value = value.as_deref()?;
        let old = self.origin.0.and_then(|at| source.lines.get(at));
        let Some((spelling, old)) = old.and_then(|line| line.text.split_once(':')) else {
            return Some(format!("#{name}:{value}"));
        };
        let start = old.len() - old.trim_start().len();
        let end = start + old.trim().len();
        Some(format!(
            "{spelling}:{}{value}{}",
            &old[..start],
            &old[end..]
        ))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Extras {
    pub list: Vec<Extra>,
    /// The first line of the file that belongs to the body.
    pub body: usize,
}

impl Extras {
    /// The tag that counts: the last one of this name.
    pub fn tag(&self, name: &str) -> Option<&str> {
        let name = name.to_uppercase();
        let tags = self.list.iter().rev().filter(|extra| extra.is_tag(&name));
        tags.filter_map(Extra::value).next()
    }

    /// The value that this tag had when the file was read.
    pub fn in_file<'a>(&self, name: &str, source: &'a Source) -> Option<&'a str> {
        let name = name.to_uppercase();
        let tags = self.list.iter().rev().filter(|extra| extra.is_tag(&name));
        let line = tags.filter_map(|extra| extra.origin.0).next()?;
        let (_, value) = source.lines.get(line)?.text.split_once(':')?;
        Some(value.trim())
    }

    pub fn set_tag(&mut self, name: &str, new: Option<&str>) {
        let name = name.trim().to_uppercase();
        let Some(new) = new else {
            // All of them, or an older one would count from now on.
            self.remove(|tag, _| tag == name);
            return;
        };
        let new = one_line(new.trim());
        let last = |removed: bool| {
            let mut tags = self.list.iter();
            tags.rposition(|extra| extra.is_tag(&name) && extra.value().is_none() == removed)
        };
        let tag = Extra::new_tag(&name, &new);
        match last(false).or_else(|| last(true)) {
            Some(at) => self.list[at].kind = tag.kind,
            None => self.list.insert(self.place(&name), tag),
        }
    }

    /// Where a new tag goes: behind the nearest tag of the header that comes
    /// earlier in the usual order.
    fn place(&self, name: &str) -> usize {
        let rank = |name: &str| ORDER.iter().position(|known| *known == name);
        let tags = || {
            let header = self.list[..self.header()].iter().enumerate();
            header.filter_map(|(at, extra)| match &extra.kind {
                Kind::Tag { name, .. } => Some((at, rank(name))),
                _ => None,
            })
        };
        let last = || tags().next_back().map_or(0, |(at, _)| at + 1);
        let Some(new) = rank(name) else {
            return last();
        };
        let before = tags().filter_map(|(at, rank)| Some((rank?, at)));
        match before.filter(|(rank, _)| *rank < new).max() {
            Some((_, at)) => at + 1,
            // No tag comes earlier. Without any tag this is the first line.
            None => tags().next().map_or(0, |(at, _)| at),
        }
    }

    /// Number of entries before the body.
    fn header(&self) -> usize {
        let in_body = |extra: &Extra| extra.origin.0.is_some_and(|at| at >= self.body);
        let first = self.list.iter().position(in_body);
        first.unwrap_or(self.list.len())
    }

    fn remove(&mut self, wrong: impl Fn(&str, &str) -> bool) {
        self.list.retain_mut(|extra| {
            let Kind::Tag { name, value } = &mut extra.kind else {
                return true;
            };
            if value.as_deref().is_some_and(|value| wrong(name, value)) {
                *value = None;
            }
            // Nobody needs the place of a tag that was never in the file.
            value.is_some() || extra.origin.0.is_some()
        });
    }

    /// As the original editor: absolute beats need no tag. `#RELATIVE:no` may
    /// stay, it says the same.
    pub fn make_absolute(&mut self) {
        self.remove(|name, value| name == "RELATIVE" && says_yes(value));
    }

    /// One tag for the whole chart, before the first note. The original editor
    /// writes no medley tags then, because it cannot use them.
    ///
    /// It only knows the value `yes`, so other spellings are replaced.
    pub fn make_relative(&mut self) {
        self.remove(|name, _| matches!(name, "MEDLEYSTARTBEAT" | "MEDLEYENDBEAT"));
        let relative = |extra: &Extra| extra.is_tag("RELATIVE") && extra.value().is_some();
        let before_notes = self.list[..self.header()].iter().any(relative);
        let tags = self.list.iter().filter(|extra| relative(extra));
        if before_notes && tags.filter_map(Extra::value).all(says_yes) {
            let other = |value: &str| !value.eq_ignore_ascii_case("yes");
            for extra in self.list.iter_mut().filter(|extra| relative(extra)) {
                if extra.value().is_some_and(other) {
                    extra.kind = Extra::new_tag("RELATIVE", "yes").kind;
                }
            }
            return;
        }
        // Not in the place of an old one, which may be between the notes, and
        // before the first phrase end: even one that ends nothing moves beats.
        self.list.retain(|extra| !extra.is_tag("RELATIVE"));
        let stray = self.list.iter().position(|extra| extra.kind == Kind::Stray);
        let at = self.place("RELATIVE");
        let at = stray.map_or(at, |stray| at.min(stray));
        self.list.insert(at, Extra::new_tag("RELATIVE", "yes"));
    }

    /// Whether any tag asks for relative beats, also if another one denies it.
    pub fn mentions_relative(&self) -> bool {
        let mut tags = self.list.iter().filter(|extra| extra.is_tag("RELATIVE"));
        tags.any(|extra| extra.value().is_some_and(says_yes))
    }

    /// For a file that becomes UTF-8. Programs that trust the tag would show
    /// wrong letters.
    pub fn drop_foreign_encoding(&mut self) {
        self.remove(|name, value| {
            let utf8 = ["", "UTF8", "UTF-8"];
            name == "ENCODING" && !utf8.iter().any(|known| value.eq_ignore_ascii_case(known))
        });
    }
}

/// `#RELATIVE` as the parser reads it.
pub(super) fn says_yes(value: &str) -> bool {
    ["yes", "true", "1", "on"]
        .iter()
        .any(|yes| value.trim().eq_ignore_ascii_case(yes))
}

/// A tag line, or nothing if there is no colon.
pub(super) fn read_tag(line: &str) -> Option<Kind> {
    let (name, value) = parse_tag_line(line.strip_prefix('#')?)?;
    Some(Kind::Tag {
        name,
        value: Some(value),
    })
}
