//! The list that takes over results from UltraStar and writes them for it. Files and
//! statistics belong to the application; what a result means is decided in
//! [`rsing_library::stats::ultrastar`].

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use rsing_library::stats::ultrastar::{Import, Imported, Preview, Singers, Unclear};
use rsing_library::stats::Person;

use crate::i18n::{message, numbered, tr};
use crate::list_panel::{Cursor, Line, Press, View};

/// The longest name of a profile.
const NAME_MAX: usize = 24;
/// Without a profile, a name counts for itself.
pub const KEEP_NAME: &str = "Keep the name";

/// Who a name of UltraStar is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Who {
    /// The name says enough. In the statistics, it counts like a profile.
    Name,
    New,
    Profile(Person),
}

#[derive(Debug)]
struct Singer {
    name: String,
    results: usize,
    who: Who,
}

#[derive(Debug)]
struct Song {
    unclear: Unclear,
    /// What the charts are called for people, in the order of their keys.
    charts: Vec<String>,
    chosen: Option<usize>,
}

/// A file that was read, and the answers so far.
#[derive(Debug)]
struct Plan {
    preview: Preview,
    singers: Vec<Singer>,
    songs: Vec<Song>,
    profiles: Vec<Person>,
}

/// A question about one row of the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Asking {
    Who(usize),
    Chart(usize),
}

/// A file with results that was just written, as people read it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewFile {
    pub name: String,
    pub folder: String,
    pub results: usize,
}

/// What a worker does while the dialog waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Work {
    Read,
    Import,
    Export,
    Remove,
}

#[derive(Debug, Default)]
enum Step {
    #[default]
    Menu,
    /// All imported results go away.
    Remove,
    Working(Work),
    /// The import is done, and somebody has to hear of it.
    Done,
    /// The export is done.
    Exported(NewFile),
    Plan(Box<Plan>, Option<(Asking, Cursor)>),
}

#[derive(Debug, Default)]
pub struct UltraStarPanel {
    step: Step,
    cursor: Cursor,
    /// Something that went wrong or has just happened, already translated.
    pub notice: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stay,
    Close,
    /// Choose the file to read.
    Open,
    /// Choose the folder for a new file.
    Export,
    Import(Box<Import>),
    Remove,
    /// Look at what was imported.
    Show,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Entry {
    Import,
    Export,
    Remove,
}

fn entries(imported: Imported) -> &'static [Entry] {
    match imported.all {
        0 => &[Entry::Import, Entry::Export],
        _ => &[Entry::Import, Entry::Export, Entry::Remove],
    }
}

/// What can change with a key. The preview itself stays the same.
impl Hash for UltraStarPanel {
    fn hash<H: Hasher>(&self, state: &mut H) {
        (&self.cursor, &self.notice).hash(state);
        std::mem::discriminant(&self.step).hash(state);
        if let Step::Plan(plan, asking) = &self.step {
            asking.hash(state);
            for singer in &plan.singers {
                match &singer.who {
                    Who::Name => 0.hash(state),
                    Who::New => 1.hash(state),
                    Who::Profile(person) => person.id.hash(state),
                }
            }
            for song in &plan.songs {
                song.chosen.hash(state);
            }
        }
    }
}

impl Plan {
    fn new(preview: Preview, singers: Singers, chart: impl Fn(&str) -> String) -> Self {
        let Singers {
            profiles,
            known,
            songs: stored,
        } = singers;
        let suggest = |name: &str| {
            let same = |a: &str| rsing_library::search::fold(a.trim());
            let mut alike = profiles.iter().filter(|p| same(&p.name) == same(name));
            // Two profiles with this name are nobody in particular.
            let only = alike.next().filter(|_| alike.next().is_none());
            // An answer that was given before counts, also if it was to keep the name.
            known.get(name).cloned().unwrap_or(only.cloned())
        };
        let singers = preview.singers.iter().map(|(name, results)| Singer {
            name: name.clone(),
            results: *results,
            who: suggest(name).map_or(Who::Name, Who::Profile),
        });
        let songs = preview.unclear.iter().map(|unclear| Song {
            charts: unclear.charts.iter().map(|key| chart(key)).collect(),
            unclear: unclear.clone(),
            chosen: stored
                .get(&unclear.name)
                .and_then(|key| unclear.charts.iter().position(|chart| chart == key)),
        });
        Self {
            singers: singers.collect(),
            songs: songs.collect(),
            preview,
            profiles,
        }
    }

    /// The import itself, the singers, the songs.
    fn rows(&self) -> usize {
        1 + self.singers.len() + self.songs.len()
    }

    fn question(&self, row: usize) -> Option<Asking> {
        let row = row.checked_sub(1)?;
        match row.checked_sub(self.singers.len()) {
            None => Some(Asking::Who(row)),
            Some(song) => (song < self.songs.len()).then_some(Asking::Chart(song)),
        }
    }

    /// How many answers there are, and which one was given.
    fn answers(&self, asking: Asking) -> (usize, usize) {
        match asking {
            Asking::Who(at) => {
                let given = match &self.singers[at].who {
                    Who::Name => 0,
                    Who::New => 1,
                    Who::Profile(person) => {
                        let at = self.profiles.iter().position(|p| p == person);
                        at.map_or(0, |at| at + 2)
                    }
                };
                (self.profiles.len() + 2, given)
            }
            Asking::Chart(at) => {
                let song = &self.songs[at];
                (song.charts.len() + 1, song.chosen.map_or(0, |at| at + 1))
            }
        }
    }

    fn answer(&mut self, asking: Asking, answer: usize) {
        match asking {
            Asking::Who(at) => {
                self.singers[at].who = match answer {
                    0 => Who::Name,
                    1 => Who::New,
                    at => self
                        .profiles
                        .get(at - 2)
                        .cloned()
                        .map_or(Who::Name, Who::Profile),
                };
            }
            Asking::Chart(at) => self.songs[at].chosen = answer.checked_sub(1),
        }
    }

    fn import(self) -> Import {
        let person = |singer: Singer| {
            let person = match singer.who {
                Who::Name => return None,
                Who::Profile(person) => person,
                Who::New => {
                    let name: String = singer.name.chars().take(NAME_MAX).collect();
                    Person::named(name.trim().into())
                }
            };
            Some((singer.name, person))
        };
        let people: HashMap<_, _> = self.singers.into_iter().filter_map(person).collect();
        let charts = self.songs.into_iter().filter_map(|song| {
            let chart = song.unclear.charts.get(song.chosen?)?.clone();
            Some((song.unclear.name, chart))
        });
        self.preview.import(people, charts)
    }

    fn view(&self, cursor: &Cursor) -> View {
        let preview = &self.preview;
        let unclear: usize = preview.unclear.iter().map(|song| song.scores).sum();
        let numbers = [
            ("fitting", preview.fitting.to_string()),
            ("unclear", unclear.to_string()),
            ("missing", preview.missing.to_string()),
        ];
        let mut note = message("{fitting} fit your songs, {unclear} could mean several, {missing} have no song yet and wait for it. Check who each name is.", &numbers);
        if preview.source.unusable > 0 {
            let unusable = numbered(
                "Rows of the file that cannot be read as a result: {n}.",
                preview.source.unusable,
            );
            note = format!("{note} {unusable}");
        }
        let line = |row: usize| match self.question(row) {
            None => Line::new(
                "check",
                numbered("Import {n} results", preview.source.scores.len()),
            ),
            Some(Asking::Who(at)) => {
                let singer = &self.singers[at];
                let detail = match &singer.who {
                    Who::Name => tr(KEEP_NAME),
                    Who::New => tr("New profile"),
                    Who::Profile(person) => &person.name,
                };
                Line::new("users", format!("{} ({})", singer.name, singer.results)).detail(detail)
            }
            Some(Asking::Chart(at)) => {
                let song = &self.songs[at];
                let chosen = song.chosen.and_then(|at| song.charts.get(at));
                let detail = chosen.map_or(tr("Decide later"), String::as_str);
                Line::new("music_note", song.title()).detail(detail)
            }
        };
        View {
            title: tr("Import results").into(),
            note,
            ..Default::default()
        }
        .rows(cursor, self.rows(), line)
        .button("Enter", tr("Select"), Press::Enter)
        .button("Esc", tr("Cancel"), Press::Back)
    }

    fn question_view(&self, asking: Asking, cursor: &Cursor) -> View {
        let (count, given) = self.answers(asking);
        let title = match asking {
            Asking::Who(at) => {
                message("Who is {name}?", &[("name", self.singers[at].name.clone())])
            }
            Asking::Chart(at) => {
                message("Which song is {song}?", &[("song", self.songs[at].title())])
            }
        };
        let text = |row: usize| match (asking, row) {
            (Asking::Who(_), 0) => tr(KEEP_NAME),
            (Asking::Who(_), 1) => tr("New profile"),
            (Asking::Who(_), row) => &self.profiles[row - 2].name,
            (Asking::Chart(_), 0) => tr("Decide later"),
            (Asking::Chart(at), row) => &self.songs[at].charts[row - 1],
        };
        View {
            title,
            ..Default::default()
        }
        .rows(cursor, count, |row| Line {
            text: text(row).into(),
            icon: (row == given).then_some("check"),
            ..Default::default()
        })
        .button("Enter", tr("Select"), Press::Enter)
        .button("Esc", tr("Cancel"), Press::Back)
    }
}

impl Song {
    fn title(&self) -> String {
        let (artist, title, _) = &self.unclear.name;
        format!("{artist} – {title}")
    }
}

impl UltraStarPanel {
    /// A worker has begun. Until it is done there is nothing to choose.
    pub fn work(&mut self, work: Work) {
        self.notice = None;
        self.cursor = Cursor::default();
        self.step = Step::Working(work);
    }

    /// Everything is stored, or something has failed. A plan stays.
    pub fn done(&mut self, notice: Option<String>, imported: Imported) {
        let failed = notice.is_some();
        match self.step {
            Step::Working(Work::Import) if !failed && imported.all > 0 => self.step = Step::Done,
            // These two end with a plan or with a new file, not with something stored.
            Step::Working(Work::Read | Work::Export) if !failed => {}
            Step::Working(_) => self.step = Step::Menu,
            _ => {}
        }
        self.notice = notice.or(self.notice.take());
    }

    /// The new file is there.
    pub fn exported(&mut self, file: NewFile) {
        if matches!(self.step, Step::Working(Work::Export)) {
            self.step = Step::Exported(file);
        }
    }

    pub fn works(&self) -> bool {
        matches!(self.step, Step::Working(_))
    }

    /// The results of a file. `chart` says what a chart is called for people.
    pub fn show(&mut self, preview: Preview, singers: Singers, chart: impl Fn(&str) -> String) {
        self.cursor = Cursor::default();
        self.step = Step::Plan(Box::new(Plan::new(preview, singers, chart)), None);
    }

    fn count(&self, imported: Imported) -> usize {
        match &self.step {
            Step::Menu => entries(imported).len(),
            Step::Remove | Step::Done => 2,
            Step::Exported(_) => 1,
            Step::Working(_) => 0,
            Step::Plan(plan, None) => plan.rows(),
            Step::Plan(plan, Some((asking, _))) => plan.answers(*asking).0,
        }
    }

    /// Go to a row, as a click does. Returns whether it was selected already.
    pub fn go(&mut self, row: usize, imported: Imported) -> bool {
        let count = self.count(imported);
        let cursor = match &mut self.step {
            Step::Plan(_, Some((_, cursor))) => cursor,
            _ => &mut self.cursor,
        };
        let same = cursor.at == row;
        cursor.go(row, count);
        same
    }

    pub fn press(&mut self, press: Press, imported: Imported) -> Outcome {
        let count = self.count(imported);
        let cursor = match &mut self.step {
            Step::Plan(_, Some((_, cursor))) => cursor,
            _ => &mut self.cursor,
        };
        if cursor.press(press, count) {
            return Outcome::Stay;
        }
        let at = cursor.at;
        match (press, &mut self.step) {
            (Press::Back, Step::Menu | Step::Working(_) | Step::Done) => Outcome::Close,
            (Press::Enter | Press::Back, Step::Exported(_)) => Outcome::Close,
            (Press::Enter, Step::Done) if at == 0 => Outcome::Show,
            (Press::Enter, Step::Done) => Outcome::Close,
            (Press::Back, Step::Plan(_, asking @ Some(_))) => {
                *asking = None;
                Outcome::Stay
            }
            (Press::Back, _) => self.menu(),
            (Press::Enter, Step::Menu) => {
                self.notice = None;
                match entries(imported).get(at) {
                    Some(Entry::Import) => Outcome::Open,
                    Some(Entry::Export) => Outcome::Export,
                    Some(Entry::Remove) => {
                        self.cursor = Cursor::default();
                        self.step = Step::Remove;
                        Outcome::Stay
                    }
                    None => Outcome::Stay,
                }
            }
            (Press::Enter, Step::Remove) if at == 0 => self.menu(),
            (Press::Enter, Step::Remove) => {
                self.work(Work::Remove);
                Outcome::Remove
            }
            (Press::Enter, Step::Plan(plan, asking)) => {
                match (*asking, plan.question(at)) {
                    (Some((question, _)), _) => {
                        plan.answer(question, at);
                        *asking = None;
                    }
                    (None, Some(question)) => {
                        let (count, given) = plan.answers(question);
                        let mut cursor = Cursor::default();
                        cursor.go(given, count);
                        *asking = Some((question, cursor));
                    }
                    (None, None) => {
                        let Step::Plan(plan, _) = std::mem::take(&mut self.step) else {
                            return Outcome::Stay;
                        };
                        self.work(Work::Import);
                        return Outcome::Import(Box::new(plan.import()));
                    }
                }
                Outcome::Stay
            }
            _ => Outcome::Stay,
        }
    }

    fn menu(&mut self) -> Outcome {
        self.cursor = Cursor::default();
        self.step = Step::Menu;
        Outcome::Stay
    }

    pub fn view(&self, imported: Imported) -> View {
        let title = tr("Results from UltraStar").to_string();
        let cursor = &self.cursor;
        match &self.step {
            Step::Plan(plan, None) => plan.view(cursor),
            Step::Plan(plan, Some((asking, cursor))) => plan.question_view(*asking, cursor),
            Step::Working(_) => View {
                title,
                empty: tr("Loading…").into(),
                ..Default::default()
            }
            .button("Esc", tr("Back"), Press::Back),
            Step::Done => View {
                title: tr("Import finished").into(),
                note: message(
                    "{n} results from UltraStar are in the game now. {fitting} belong to your songs, {waiting} wait for their song.",
                    &[
                        ("n", imported.all.to_string()),
                        ("fitting", (imported.all - imported.without_song).to_string()),
                        ("waiting", imported.without_song.to_string()),
                    ],
                ),
                ..Default::default()
            }
            .rows(cursor, 2, |row| match row {
                0 => Line::new("trophy", tr("Show the results")),
                _ => Line::new("check", tr("Done")),
            })
            .button("Enter", tr("Select"), Press::Enter),
            Step::Exported(file) => View {
                title: tr("Export finished").into(),
                note: message(
                    "The new file {file} holds all results ({n}). You will find it in {folder}.",
                    &[
                        ("file", file.name.clone()),
                        ("n", file.results.to_string()),
                        ("folder", file.folder.clone()),
                    ],
                ),
                ..Default::default()
            }
            .rows(cursor, 1, |_| Line::new("check", tr("Done")))
            .button("Enter", tr("Select"), Press::Enter),
            Step::Remove => View {
                title: tr("Remove imported results").into(),
                note: tr("Only the results from UltraStar go away. What was sung here stays.")
                    .into(),
                ..Default::default()
            }
            .rows(cursor, 2, |row| match row {
                0 => Line::new("arrow_left", tr("Keep it")),
                _ => Line::new("cross", tr("Delete it")),
            })
            .button("Enter", tr("Select"), Press::Enter)
            .button("Esc", tr("Cancel"), Press::Back),
            Step::Menu => {
                let numbers = [
                    ("n", imported.all.to_string()),
                    ("waiting", imported.without_song.to_string()),
                ];
                let note = match (&self.notice, imported.all) {
                    (Some(notice), _) => notice.clone(),
                    (None, 0) => tr("Your file of UltraStar is only read, never changed.").into(),
                    (None, _) => message(
                        "Imported results: {n}, waiting for their song: {waiting}",
                        &numbers,
                    ),
                };
                View {
                    title,
                    note,
                    alert: self.notice.is_some(),
                    ..Default::default()
                }
                .rows(cursor, entries(imported).len(), |row| {
                    match entries(imported)[row] {
                        Entry::Import => Line::new("arrow_down", tr("Import results")),
                        Entry::Export => Line::new("arrow_up", tr("Export results")),
                        Entry::Remove => Line::new("cross", tr("Remove imported results")),
                    }
                })
                .button("Enter", tr("Select"), Press::Enter)
                .button("Esc", tr("Back"), Press::Back)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::stats::ultrastar::{Found, SongNames, Source};
    use rsing_library::SongIndexEntry;

    const NONE: Imported = Imported {
        all: 0,
        without_song: 0,
    };

    fn found(name: &str, title: &str) -> Found {
        Found {
            artist: "Band".into(),
            title: title.into(),
            track: 0,
            difficulty: "easy",
            name: name.into(),
            score: 5000,
            clock: 0,
            repeat: 0,
        }
    }

    fn song(title: &str, key: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: title.into(),
            lyrics: Default::default(),
            artist: "Band".into(),
            txt_path: "song.txt".into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: String::new(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: key.into(),
                ..Default::default()
            },
        }
    }

    /// Ada has two results, Bo and Cy one each. "Two" is there twice.
    fn panel(profiles: &[&Person], known: &[(&str, Option<&Person>)]) -> UltraStarPanel {
        let source = Source {
            scores: vec![
                found("Ada", "One"),
                found("Ada", "Two"),
                found("Bo", "One"),
                found("Cy", "Gone"),
            ],
            unusable: 0,
        };
        let names = SongNames::new(&[song("One", "1"), song("Two", "2a"), song("Two", "2b")]);
        let mut panel = UltraStarPanel::default();
        let singers = Singers {
            profiles: profiles.iter().map(|p| (*p).clone()).collect(),
            known: known
                .iter()
                .map(|(name, p)| (name.to_string(), p.cloned()))
                .collect(),
            // This was answered in an earlier import.
            songs: if known.is_empty() {
                HashMap::new()
            } else {
                HashMap::from([(("Band".into(), "Two".into(), false), "2b".into())])
            },
        };
        panel.show(Preview::new(source, &names), singers, |key| {
            format!("folder {key}")
        });
        panel
    }

    fn details(panel: &UltraStarPanel) -> Vec<String> {
        let lines = panel.view(NONE).lines;
        lines.into_iter().map(|line| line.detail).collect()
    }

    fn press(panel: &mut UltraStarPanel, presses: &[Press]) -> Outcome {
        let mut outcome = Outcome::Stay;
        for key in presses {
            outcome = panel.press(*key, NONE);
        }
        outcome
    }

    #[test]
    fn the_same_name_is_suggested_and_the_last_import_is_remembered() {
        let person = |name: &str| Person::named(name.into());
        let (ada, kim) = (person("ADA"), person("Kim"));
        let first = panel(&[&ada, &kim], &[]);
        let keep = tr(KEEP_NAME);
        assert_eq!(details(&first), ["", "ADA", keep, keep, "Decide later"]);
        let again = panel(&[&ada, &kim], &[("Ada", None), ("Bo", Some(&kim))]);
        assert_eq!(details(&again), ["", keep, "Kim", keep, "folder 2b"]);
        // With two of them nobody is suggested.
        let twice = panel(&[&ada, &person("Ada")], &[]);
        assert_eq!(details(&twice)[1], tr(KEEP_NAME));
    }

    #[test]
    fn every_answer_can_be_changed_before_the_import() {
        let kim = Person::named("Kim".into());
        let mut panel = panel(&[&kim], &[]);
        // Ada is Kim, Bo gets a new profile, and "Two" is the second chart.
        press(
            &mut panel,
            &[Press::Down, Press::Enter, Press::Last, Press::Enter],
        );
        press(
            &mut panel,
            &[Press::Down, Press::Enter, Press::Down, Press::Enter],
        );
        press(
            &mut panel,
            &[Press::Last, Press::Enter, Press::Last, Press::Enter],
        );
        assert_eq!(
            details(&panel),
            ["", "Kim", "New profile", tr(KEEP_NAME), "folder 2b"]
        );
        // Esc leaves only the question.
        press(&mut panel, &[Press::Enter, Press::First, Press::Back]);
        assert_eq!(details(&panel)[4], "folder 2b");
        let outcome = press(&mut panel, &[Press::First, Press::Enter]);
        assert!(matches!(outcome, Outcome::Import(_)));
        assert!(panel.works());
        let some = Imported {
            all: 4,
            without_song: 1,
        };
        // It ends with a page that says so, and that leads to the results.
        panel.done(None, some);
        let view = panel.view(some);
        assert_eq!((view.count, &*view.title), (2, tr("Import finished")));
        assert_eq!(panel.press(Press::Enter, some), Outcome::Show);
        assert_eq!(panel.press(Press::Back, some), Outcome::Close);
        panel.press(Press::Down, some);
        assert_eq!(panel.press(Press::Enter, some), Outcome::Close);
    }

    #[test]
    fn an_export_ends_with_the_name_of_the_new_file() {
        let file = NewFile {
            name: "Ultrastar (2).db".into(),
            folder: "~/Desktop".into(),
            results: 57,
        };
        for press in [Press::Enter, Press::Back] {
            let mut panel = UltraStarPanel::default();
            panel.work(Work::Export);
            // Something else was stored meanwhile.
            panel.done(None, NONE);
            assert!(panel.works());
            panel.exported(file.clone());
            let view = panel.view(NONE);
            assert_eq!((view.count, &*view.title), (1, tr("Export finished")));
            for part in [&file.name, &file.folder, "57"] {
                assert!(view.note.contains(part), "{}", view.note);
            }
            assert!(!view.alert);
            assert_eq!(panel.press(press, NONE), Outcome::Close);
        }
        // A failure stays where one can try again, and says so.
        let mut panel = UltraStarPanel::default();
        panel.work(Work::Export);
        panel.done(Some("Failed".into()), NONE);
        let view = panel.view(NONE);
        assert!(view.alert && view.note == "Failed" && view.count == 2);
    }

    #[test]
    fn only_a_finished_import_says_so() {
        let some = Imported {
            all: 4,
            without_song: 1,
        };
        for (work, notice, after) in [
            (Work::Remove, None, some),
            (Work::Import, Some("Failed".into()), some),
            (Work::Import, None, NONE),
        ] {
            let mut panel = UltraStarPanel::default();
            panel.work(work);
            panel.done(notice, after);
            assert!(matches!(panel.step, Step::Menu));
        }
    }

    #[test]
    fn imported_results_go_only_after_a_question() {
        let some = Imported {
            all: 3,
            without_song: 1,
        };
        let mut panel = UltraStarPanel::default();
        assert_eq!(panel.view(NONE).count, 2);
        assert_eq!(panel.view(some).count, 3);
        panel.press(Press::Last, some);
        assert_eq!(panel.press(Press::Enter, some), Outcome::Stay);
        // The first answer keeps them.
        assert_eq!(panel.press(Press::Enter, some), Outcome::Stay);
        panel.press(Press::Last, some);
        panel.press(Press::Enter, some);
        panel.press(Press::Down, some);
        assert_eq!(panel.press(Press::Enter, some), Outcome::Remove);
        assert_eq!(panel.press(Press::Back, some), Outcome::Close);
    }
}
