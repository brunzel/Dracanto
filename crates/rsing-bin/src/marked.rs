//! A line of text that knows which of its characters a search has found.

use std::ops::Range;

use rsing_library::search::{FactKind, FoundFact, Reasons};
use rsing_ui::i18n::tr;

/// Between two facts of a song.
pub(super) const DOT: &str = "  ·  ";

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Marked {
    pub text: String,
    pub found: Vec<Range<usize>>,
}

impl Marked {
    pub fn new(text: &str, found: Vec<Range<usize>>) -> Self {
        Self {
            text: text.into(),
            found,
        }
    }

    /// More text at the end, with `separator` in front unless the line was empty.
    pub fn add(&mut self, separator: &str, more: &Marked) {
        if more.text.is_empty() {
            return;
        }
        if !self.text.is_empty() {
            self.text.push_str(separator);
        }
        let start = self.text.len();
        let moved = |range: &Range<usize>| range.start + start..range.end + start;
        self.found.extend(more.found.iter().map(moved));
        self.text.push_str(&more.text);
    }

    pub fn add_text(&mut self, separator: &str, text: &str) {
        self.add(separator, &Self::new(text, Vec::new()));
    }
}

/// The first `count` values of one kind, behind each other. One that was found is always
/// among them.
pub(super) fn values(
    values: &[String],
    kind: FactKind,
    count: usize,
    found: &[FoundFact],
) -> Marked {
    let mark = |value: &str| {
        let mut facts = found.iter().filter(|fact| fact.kind == kind);
        facts.find(|fact| fact.value == value.trim())
    };
    let mut shown: Vec<&String> = values.iter().collect();
    if values.iter().skip(count).any(|value| mark(value).is_some()) {
        shown.sort_by_key(|value| mark(value).is_none());
    }
    let mut line = Marked::default();
    for value in shown.into_iter().take(count) {
        let ranges = mark(value).map_or_else(Vec::new, |fact| fact.ranges.clone());
        line.add(" / ", &Marked::new(value.trim(), ranges));
    }
    line
}

/// What was found and stands nowhere else beside the song: its edition and tags, for a
/// medley also genre and language, and some words of the lyrics.
pub(super) fn reasons_line(reasons: &Reasons, medley: bool) -> Marked {
    let mut line = Marked::default();
    for fact in &reasons.facts {
        let name = match fact.kind {
            FactKind::Edition => "Edition",
            FactKind::Genre if medley => "Genre",
            FactKind::Language if medley => "Language",
            FactKind::Tag => "#",
            _ => continue,
        };
        let mut named = Marked::default();
        if name == "#" {
            named.add_text("", name);
        } else {
            named.add_text("", &format!("{}: ", tr(name)));
        }
        named.add("", &Marked::new(&fact.value, fact.ranges.clone()));
        line.add(DOT, &named);
    }
    if let Some((words, found)) = &reasons.lyrics {
        line.add(DOT, &Marked::new(words, found.clone()));
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn marked(line: &Marked) -> Vec<&str> {
        line.found.iter().map(|r| &line.text[r.clone()]).collect()
    }

    fn fact(kind: FactKind, value: &str, found: Range<usize>) -> FoundFact {
        FoundFact {
            kind,
            value: value.into(),
            ranges: vec![found],
        }
    }

    #[test]
    fn a_found_value_is_never_among_those_that_are_left_out() {
        let genres = ["Pop", "Rock", "Folk"].map(String::from);
        let line = |found: &[FoundFact]| values(&genres, FactKind::Genre, 2, found);
        assert_eq!(line(&[]).text, "Pop / Rock");
        // Nothing moves as long as it can be seen anyway.
        let rock = line(&[fact(FactKind::Genre, "Rock", 0..2)]);
        assert_eq!((&*rock.text, marked(&rock)), ("Pop / Rock", vec!["Ro"]));
        let folk = line(&[fact(FactKind::Genre, "Folk", 0..4)]);
        assert_eq!((&*folk.text, marked(&folk)), ("Folk / Pop", vec!["Folk"]));
        let other = line(&[fact(FactKind::Tag, "Folk", 0..4)]);
        assert_eq!((&*other.text, marked(&other)), ("Pop / Rock", vec![]));
    }

    #[test]
    fn what_stands_nowhere_else_is_named_above_the_title() {
        let cheese = 4..9;
        let reasons = Reasons {
            facts: vec![
                fact(FactKind::Year, "1984", 0..4),
                fact(FactKind::Genre, "Pop", 0..3),
                fact(FactKind::Edition, "Party Hits", 6..10),
                fact(FactKind::Tag, "Weihnachten", 0..5),
            ],
            lyrics: Some(("... Käse und Brot ...".into(), vec![cheese])),
            ..Default::default()
        };
        let line = reasons_line(&reasons, false);
        assert_eq!(
            line.text,
            "Edition: Party Hits  ·  #Weihnachten  ·  ... Käse und Brot ..."
        );
        assert_eq!(marked(&line), ["Hits", "Weihn", "Käse"]);
        // The choice for a medley has no line with the genre.
        let line = reasons_line(&reasons, true);
        assert!(line.text.starts_with("Genre: Pop  ·  Edition: "));
        assert_eq!(reasons_line(&Reasons::default(), true), Marked::default());
    }
}
