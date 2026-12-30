//! Everybody who sang a song, best first: the long form of what stands beside it.

use rsing_library::stats::{Ranked, Ranking};
use rsing_library::DIFFICULTIES;
use rsing_platform::config::format_local_date;

use crate::i18n::tr;
use crate::list_panel::{Cursor, Line, Press, View};
use crate::starlight::score_label;

/// Lists for each part and difficulty of one song. One of them is on the screen.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RankingPanel {
    /// "Artist – Title"
    song: String,
    /// The names of both parts of a duet; empty in a solo song.
    parts: Vec<String>,
    /// Which list is shown: all difficulties of the first part come first.
    shown: usize,
    pub cursor: Cursor,
    /// `None` until the statistics have answered.
    lists: Option<Result<Box<Ranking>, ()>>,
}

impl RankingPanel {
    /// It begins with the difficulty `level` of [`DIFFICULTIES`].
    pub fn new(song: String, parts: Vec<String>, level: usize) -> Self {
        Self {
            song,
            parts,
            shown: level.min(DIFFICULTIES.len() - 1),
            cursor: Cursor::default(),
            lists: None,
        }
    }

    pub fn answer<E>(&mut self, lists: Result<Box<Ranking>, E>) {
        self.lists = Some(lists.map_err(|_| ()));
        self.cursor = Cursor::default();
    }

    /// The part (0 in a solo song) and the difficulty of a list.
    fn place(&self, list: usize) -> (usize, usize) {
        let (part, level) = (list / DIFFICULTIES.len(), list % DIFFICULTIES.len());
        (part + usize::from(!self.parts.is_empty()), level)
    }

    /// The list `steps` further on. After the last one comes the first.
    fn beside(&self, steps: isize) -> usize {
        let count = DIFFICULTIES.len() * self.parts.len().max(1);
        (self.shown as isize + steps).rem_euclid(count as isize) as usize
    }

    fn name(&self, list: usize) -> String {
        let (part, level) = self.place(list);
        let level = tr(DIFFICULTIES[level]);
        match part.checked_sub(1).and_then(|part| self.parts.get(part)) {
            Some(part) => format!("{level}  ·  {part}"),
            None => level.into(),
        }
    }

    pub fn rows(&self) -> &[Ranked] {
        let (part, level) = self.place(self.shown);
        match &self.lists {
            Some(Ok(lists)) => &lists[part][level],
            _ => &[],
        }
    }

    /// Whether the key closes the list.
    pub fn press(&mut self, press: Press) -> bool {
        match press {
            Press::Back => return true,
            Press::Out | Press::Into => {
                self.shown = self.beside(if press == Press::Out { -1 } else { 1 });
                self.cursor = Cursor::default();
            }
            press => {
                self.cursor.press(press, self.rows().len());
            }
        }
        false
    }

    pub fn view(&self) -> View {
        let rows = self.rows();
        let line = |i: usize| {
            let Ranked { name, score, sung } = &rows[i];
            let name = if name.is_empty() { tr("Guest") } else { name };
            let mut detail = score_label(*score);
            if *sung > 0 {
                detail = format!("{detail}     {}", format_local_date(*sung));
            }
            Line {
                text: format!("{}.  {name}", i + 1),
                detail,
                ..Line::default()
            }
        };
        View {
            title: tr("Ranking").into(),
            note: format!("{}\n{}", self.song, self.name(self.shown)),
            empty: tr(match &self.lists {
                None => "Loading…",
                Some(Err(())) => "Statistics unavailable. Retry saving.",
                Some(Ok(_)) => "Nobody has a result here yet.",
            })
            .into(),
            ..Default::default()
        }
        .rows(&self.cursor, rows.len(), line)
        .button("←", &self.name(self.beside(-1)), Press::Out)
        .button("→", &self.name(self.beside(1)), Press::Into)
        .button("Esc", tr("Close"), Press::Back)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranked(name: &str, score: i64) -> Ranked {
        let (name, sung) = (name.into(), 1_700_000_000);
        Ranked { name, score, sung }
    }

    fn panel(parts: &[&str], level: usize) -> RankingPanel {
        let parts = parts.iter().map(|part| part.to_string()).collect();
        RankingPanel::new("Canti – Dragonlight".into(), parts, level)
    }

    #[test]
    fn the_arrows_go_through_every_difficulty_and_part() {
        let mut lists = Ranking::default();
        lists[0][1] = vec![ranked("Kim", 9000), ranked("", 8000)];
        let mut solo = panel(&[], 1);
        assert_eq!(solo.view().empty, "Loading…");
        solo.answer(Ok::<_, ()>(Box::new(lists)));
        assert_eq!(solo.rows().len(), 2);
        let view = solo.view();
        assert!(view.note.ends_with("medium"), "{}", view.note);
        assert_eq!(view.lines[0].text, "1.  Kim");
        assert!(view.lines[0].detail.starts_with("9 000 "));
        assert_eq!(view.lines[1].text, "2.  Guest");
        solo.press(Press::Down);
        assert!(!solo.press(Press::Into));
        assert_eq!((solo.rows().len(), solo.cursor.at), (0, 0));
        assert_eq!(solo.view().empty, "Nobody has a result here yet.");
        // Three lists, then the first one again.
        solo.press(Press::Into);
        assert!(solo.view().note.ends_with("easy"));
        solo.press(Press::Into);
        assert_eq!(solo.rows().len(), 2);
        assert!(solo.press(Press::Back));
    }

    #[test]
    fn a_duet_has_lists_for_each_part() {
        let mut lists = Ranking::default();
        // Results without a part belong to no part of a duet.
        lists[0][2] = vec![ranked("Nobody", 1)];
        lists[1][2] = vec![ranked("Alex", 5000)];
        lists[2][0] = vec![ranked("Sam", 4000)];
        let mut duet = panel(&["Anna", "Ben"], 2);
        duet.answer(Ok::<_, ()>(Box::new(lists)));
        assert_eq!(duet.rows()[0].name, "Alex");
        assert!(duet.view().note.ends_with("hard  ·  Anna"));
        assert!(duet.view().buttons[1].label.ends_with("easy  ·  Ben"));
        duet.press(Press::Into);
        assert_eq!(duet.rows()[0].name, "Sam");
        for _ in 0..5 {
            duet.press(Press::Into);
        }
        assert_eq!(duet.rows()[0].name, "Alex");
    }

    #[test]
    fn statistics_that_fail_are_told() {
        let mut solo = panel(&[], 9);
        solo.answer(Err("damaged"));
        assert_eq!(solo.view().empty, "Statistics unavailable. Retry saving.");
        solo.press(Press::Down);
        assert_eq!(solo.cursor, Cursor::default());
    }
}
