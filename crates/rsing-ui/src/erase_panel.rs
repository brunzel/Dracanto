//! Deleting results: what can go from a row of the statistics, and the question before it.

use rsing_library::stats::{Erasable, Erase, EraseError};
use rsing_platform::config::format_local_date;

use crate::i18n::{counted, message, tr};
use crate::list_panel::{Cursor, Line, Press, View};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
enum Step {
    #[default]
    Choose,
    /// Whether this choice is really meant.
    Ask(usize),
    Working,
}

/// What the application has to do after a key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    Erase(Erase),
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct ErasePanel {
    /// `None` until the statistics have answered.
    found: Option<Result<Erasable, ()>>,
    step: Step,
    cursor: Cursor,
    /// Why nothing was deleted the last time.
    trouble: Option<&'static str>,
}

/// What a player reads if nothing was deleted.
pub fn trouble(error: &EraseError) -> &'static str {
    match error {
        EraseError::NoCopy(_) => {
            "Nothing was deleted, because the copy of the statistics could not be written."
        }
        EraseError::Failed(_) => "The results could not be deleted.",
    }
}

impl ErasePanel {
    pub fn answer<E>(&mut self, found: Result<Erasable, E>) {
        self.found = Some(found.map_err(|_| ()));
        self.cursor = Cursor::default();
    }

    /// Everything is still there. The choices stay, so that it can be tried again.
    pub fn failed(&mut self, error: &EraseError) {
        self.trouble = Some(trouble(error));
        self.step = Step::Choose;
        self.cursor = Cursor::default();
    }

    fn choices(&self) -> &[(Erase, usize)] {
        match &self.found {
            Some(Ok(found)) => &found.choices,
            _ => &[],
        }
    }

    fn count(&self) -> usize {
        match self.step {
            Step::Choose => self.choices().len(),
            Step::Ask(_) => 2,
            Step::Working => 0,
        }
    }

    /// Go to a row, as a click does. Returns whether it was selected already.
    pub fn go(&mut self, row: usize) -> bool {
        let same = self.cursor.at == row;
        self.cursor.go(row, self.count());
        same
    }

    pub fn press(&mut self, press: Press) -> Outcome {
        if self.cursor.press(press, self.count()) {
            return Outcome::Stay;
        }
        let at = self.cursor.at;
        match (press, &self.step) {
            (Press::Enter, Step::Choose) if at < self.choices().len() => {
                self.step = Step::Ask(at);
                self.trouble = None;
                // "Cancel" comes first, so that a second Enter deletes nothing.
                self.cursor = Cursor::default();
                Outcome::Stay
            }
            (Press::Enter, Step::Ask(choice)) if at == 1 => {
                let erase = self.choices()[*choice].0.clone();
                self.step = Step::Working;
                self.cursor = Cursor::default();
                Outcome::Erase(erase)
            }
            (Press::Enter | Press::Back, Step::Ask(choice)) => {
                let choice = *choice;
                self.step = Step::Choose;
                self.cursor.go(choice, self.count());
                Outcome::Stay
            }
            (Press::Back, _) => Outcome::Close,
            _ => Outcome::Stay,
        }
    }

    /// The singer, the song and the date of the row, as far as it has them.
    fn about(&self, found: &Erasable) -> String {
        let sung = match found.sung {
            0 => String::new(),
            sung => format_local_date(sung),
        };
        let parts = [&found.singer, &found.song, &sung];
        let parts = parts.into_iter().filter(|part| !part.is_empty());
        parts.map(String::as_str).collect::<Vec<_>>().join("  ·  ")
    }

    fn name(found: &Erasable, what: &Erase) -> String {
        match what {
            Erase::Result(_) => tr("Only this result").into(),
            // The whole day, so without the time.
            Erase::Day(day) => message("All from {date}", &[("date", day.clone())]),
            Erase::Song(_) => message("All of the song {song}", &[("song", found.song.clone())]),
            Erase::Singer(_) => message(
                "All of the singer {name}",
                &[("name", found.singer.clone())],
            ),
            Erase::All => tr("All results").into(),
        }
    }

    pub fn view(&self) -> View {
        let title = tr("Delete results").to_string();
        let Some(Ok(found)) = &self.found else {
            return View {
                title,
                empty: tr(match self.found {
                    None => "Loading…",
                    _ => "Statistics unavailable. Retry saving.",
                })
                .into(),
                ..Default::default()
            }
            .button("Esc", tr("Cancel"), Press::Back);
        };
        match self.step {
            Step::Working => View {
                title,
                empty: tr("Loading…").into(),
                ..Default::default()
            }
            .button("Esc", tr("Back"), Press::Back),
            Step::Ask(choice) => {
                let (what, count) = &found.choices[choice];
                View {
                    title: counted("Delete 1 result?", "Delete {n} results?", *count),
                    note: tr("The game copies all statistics first. It cannot bring back by itself what was deleted.").into(),
                    ..Default::default()
                }
                .rows(&self.cursor, 2, |row| match row {
                    0 => Line::new("arrow_left", tr("Cancel")),
                    _ => Line::new("cross", tr("Delete it")).detail(Self::name(found, what)),
                })
                .button("Enter", tr("Select"), Press::Enter)
                .button("Esc", tr("Cancel"), Press::Back)
            }
            Step::Choose => View {
                title,
                note: match self.trouble {
                    Some(trouble) => tr(trouble).into(),
                    None => self.about(found),
                },
                alert: self.trouble.is_some(),
                empty: tr("There are no results to delete.").into(),
                ..Default::default()
            }
            .rows(&self.cursor, found.choices.len(), |row| {
                let (what, count) = &found.choices[row];
                Line::new("cross", Self::name(found, what)).detail(counted(
                    "1 result",
                    "{n} results",
                    *count,
                ))
            })
            .button("Enter", tr("Select"), Press::Enter)
            .button("Esc", tr("Cancel"), Press::Back),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::stats::ResultId;

    fn panel() -> ErasePanel {
        let mut panel = ErasePanel::default();
        let result = ResultId::Imported(7);
        panel.answer(Ok::<_, ()>(Erasable {
            singer: "Kim".into(),
            song: "Dragonlight".into(),
            sung: 1_700_000_000,
            choices: vec![
                (Erase::Result(result), 1),
                (Erase::Day("2023-11-14".into()), 3),
                (Erase::Singer("kim".into()), 12),
                (Erase::All, 40),
            ],
        }));
        panel
    }

    #[test]
    fn nothing_goes_without_a_second_answer() {
        let mut panel = panel();
        let view = panel.view();
        assert!(view.note.starts_with("Kim  ·  Dragonlight  ·  "));
        let rows: Vec<_> = view.lines.iter().map(|line| line.text.as_str()).collect();
        let expected = [
            "Only this result",
            "All from 2023-11-14",
            "All of the singer Kim",
            "All results",
        ];
        assert_eq!(rows, expected);
        assert_eq!(view.lines[0].detail, "1 result");
        assert_eq!(view.lines[2].detail, "12 results");

        panel.go(2);
        // Enter twice only leads to the question and back to the same row.
        assert_eq!(panel.press(Press::Enter), Outcome::Stay);
        let view = panel.view();
        assert_eq!(
            (view.title.as_str(), view.selected),
            ("Delete 12 results?", 0)
        );
        assert_eq!(view.lines[1].detail, "All of the singer Kim");
        assert_eq!(panel.press(Press::Enter), Outcome::Stay);
        assert_eq!((panel.view().count, panel.view().selected), (4, 2));

        panel.press(Press::Enter);
        panel.press(Press::Back);
        assert_eq!(panel.view().count, 4);
        panel.press(Press::Enter);
        assert!(!panel.go(1), "the first click only selects");
        let erase = Erase::Singer("kim".into());
        assert_eq!(panel.press(Press::Enter), Outcome::Erase(erase));
        // Nobody can ask for it twice.
        assert_eq!(panel.press(Press::Enter), Outcome::Stay);
        assert_eq!(panel.press(Press::Back), Outcome::Close);
    }

    #[test]
    fn a_failure_says_why_and_offers_everything_again() {
        let mut panel = panel();
        for press in [Press::Enter, Press::Down, Press::Enter] {
            panel.press(press);
        }
        assert_eq!(panel.view().count, 0);
        panel.failed(&EraseError::NoCopy("disk full".into()));
        let view = panel.view();
        assert!(view.alert && view.note.starts_with("Nothing was deleted"));
        assert_eq!(view.count, 4);
        panel.press(Press::Enter);
        assert!(!panel.view().alert);
    }

    #[test]
    fn nothing_to_delete_is_said() {
        let mut panel = ErasePanel::default();
        assert_eq!(panel.view().empty, "Loading…");
        assert_eq!(panel.press(Press::Enter), Outcome::Stay);
        panel.answer(Ok::<_, ()>(Erasable::default()));
        assert_eq!(panel.view().empty, "There are no results to delete.");
        assert_eq!(panel.press(Press::Enter), Outcome::Stay);
        panel.answer(Err("damaged"));
        assert_eq!(panel.view().empty, "Statistics unavailable. Retry saving.");
        assert_eq!(panel.press(Press::Back), Outcome::Close);
    }
}
