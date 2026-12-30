//! The files of contests and evenings that go on another day.

use super::App;
use rsing_library::saved_contests::{file_of, SavedContest};
use rsing_library::saved_states::{Found, Keeper};
use rsing_library::stats::worker::Write;
use rsing_library::ContestKind;
use std::path::PathBuf;

/// Two games can run at the same time, but only one of them owns the statistics. The files
/// belong to the same one, so they are neither read nor written before that is known.
#[derive(Default)]
pub(super) struct SavedStates {
    /// The folder of the settings, until the files belong to this game.
    folder: Option<PathBuf>,
    pub keeper: Keeper,
}

impl SavedStates {
    pub fn wait_in(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            keeper: Keeper::default(),
        }
    }

    /// The statistics are open, and nobody else has them.
    pub fn own(&mut self) {
        if let Some(folder) = self.folder.take() {
            self.keeper = Keeper::new(folder);
        }
    }

    /// All contests that can go on.
    fn contests(&self) -> impl Iterator<Item = SavedContest> + '_ {
        let found = ContestKind::ALL.map(|kind| self.keeper.load(&file_of(kind)));
        found.into_iter().filter_map(|found| match found {
            Found::State(contest) => Some(contest),
            _ => None,
        })
    }
}

impl App {
    /// The statistics are open. They learn which contests can go on, and answer with the
    /// profiles that are gone.
    pub(super) fn report_saved_states(&mut self) {
        self.saved_states.own();
        let (mut contests, mut profiles) = (Vec::new(), Vec::new());
        for contest in self.saved_states.contests() {
            let holders = contest.people.into_iter().flat_map(|member| member.holders);
            profiles.extend(holders.filter_map(|holder| holder.person.id));
            contests.push(contest.id);
        }
        self.statistics
            .write(Write::SavedStates { contests, profiles });
    }

    /// Whoever has no profile any more stays in every contest as a guest of the same name.
    pub(super) fn make_guests(&mut self, deleted: &[String]) {
        if let Some(game) = &mut self.contest.game {
            game.core_mut().make_guests(deleted);
        }
        let gone = |id: &mut String| deleted.contains(id);
        for mut contest in self.saved_states.contests() {
            let members = contest.people.iter_mut();
            let people = members.flat_map(|member| &mut member.holders);
            let changed = people.filter_map(|holder| holder.person.id.take_if(gone));
            if changed.count() > 0 {
                let file = file_of(contest.kind());
                self.saved_states.keeper.save(&file, &contest);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::tests::drain;
    use crate::theme_catalog;
    use rsing_library::saved_contests::{SavedMember, SavedPlan};
    use rsing_library::stats::worker::{Read, Reply, Worker};
    use rsing_library::stats::{self as data, ContestStatus, Holder, Person, Store};
    use rsing_ui::contest::Game;
    use std::path::Path;
    use std::time::{Duration, Instant};

    fn contest(id: &str) -> SavedContest {
        SavedContest {
            id: id.into(),
            started: 1,
            saved_at: 2,
            people: Vec::new(),
            sides: Vec::new(),
            rounds: Vec::new(),
            completed: 0,
            options: Default::default(),
            deck: Default::default(),
            seed: 3,
            rng: 4,
            end: None,
            plan: SavedPlan::Teams,
        }
    }

    /// A game that has just started with the files of `home`.
    fn game(home: &Path) -> App {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        app.saved_states = SavedStates::wait_in(home.to_path_buf());
        let statistics = home.join("statistics.sqlite3");
        app.statistics.worker = Some(Worker::open(Some(statistics)));
        app
    }

    fn answered(app: &mut App) {
        let started = Instant::now();
        let known = |app: &App| {
            let worker = app.statistics.worker.as_ref().unwrap();
            worker.ready || worker.error.is_some()
        };
        while !known(app) {
            assert!(started.elapsed() < Duration::from_secs(10));
            app.poll_statistics();
            std::thread::yield_now();
        }
    }

    #[test]
    fn only_the_game_with_the_statistics_has_the_saved_states() {
        let home = tempfile::tempdir().unwrap();
        let file = file_of(ContestKind::Teams);
        let mut first = game(home.path());
        first.saved_states.keeper.save(&file, &contest("early"));
        assert!(!home.path().join(&file).exists(), "it is not known yet");
        answered(&mut first);
        first.saved_states.keeper.save(&file, &contest("first"));

        let mut second = game(home.path());
        answered(&mut second);
        let keeper = &second.saved_states.keeper;
        assert_eq!(keeper.load::<SavedContest>(&file), Found::Nothing);
        keeper.save(&file, &contest("second"));
        keeper.delete::<SavedContest>(&file);
        second.finish_before_exit();

        // The end of the program waits for the last step.
        first.finish_before_exit();
        assert!(home.path().join(&file).exists());
        let keeper = Keeper::new(home.path().to_path_buf());
        assert_eq!(keeper.load(&file), Found::State(contest("first")));
    }

    /// Rule 30: nobody loses a place because a profile goes.
    #[test]
    fn whoever_has_no_profile_any_more_stays_as_a_guest() {
        let home = tempfile::tempdir().unwrap();
        let [ann, ben, cleo] = ["Ann", "Ben", "Cleo"].map(|name| Person {
            id: Some(name.to_lowercase()),
            name: name.into(),
        });
        let mut statistics = Store::open(&home.path().join("statistics.sqlite3")).unwrap();
        for person in [&ann, &ben, &cleo] {
            statistics.profile(person).unwrap();
        }
        // This happened while the file was somewhere else.
        statistics.delete_profile("ann").unwrap();
        drop(statistics);
        let member = |holders: &[&Person]| SavedMember {
            holders: (0..)
                .zip(holders)
                .map(|(since, person)| Holder {
                    since,
                    person: (*person).clone(),
                })
                .collect(),
            presence: Default::default(),
            sung: 0,
            head_start: 0,
        };
        let file = file_of(ContestKind::Teams);
        let saved = SavedContest {
            people: vec![member(&[&ann, &ben]), member(&[&cleo])],
            ..contest("saved")
        };
        let keeper = Keeper::new(home.path().to_path_buf());
        keeper.save(&file, &saved);
        assert!(keeper.wait(Duration::from_secs(5)));

        let mut app = game(home.path());
        answered(&mut app);
        let ids = |app: &App| {
            let Found::State(contest) = app.saved_states.keeper.load::<SavedContest>(&file) else {
                panic!("the contest is gone");
            };
            let names: Vec<_> = contest
                .people
                .iter()
                .map(|m| m.name().to_string())
                .collect();
            assert_eq!(names, ["Ben", "Cleo"]);
            let holders = contest.people.into_iter().flat_map(|m| m.holders);
            let ids = holders.map(|holder| holder.person.id.unwrap_or_default());
            ids.collect::<Vec<_>>()
        };
        drain(&mut app);
        assert_eq!(ids(&app), ["", "ben", "cleo"]);

        // And now while the contest is open.
        let challenge = rsing_ui::contest::Start {
            kind: ContestKind::Single,
            people: vec![ben, cleo.clone()],
            teams: Vec::new(),
            at_once: 2,
            rounds: 1,
            options: Default::default(),
            medley_songs: 0,
            seed: 1,
        };
        app.contest.begin(Game::start(challenge).unwrap());
        app.statistics.write(Write::DeleteProfile("ben".into()));
        drain(&mut app);
        assert_eq!(ids(&app), ["", "", "cleo"]);
        let people = app.contest.game.as_ref().unwrap().core().persons();
        assert_eq!(people, [Person::guest("Ben".into()), cleo]);
    }

    #[test]
    fn only_a_contest_with_a_saved_state_goes_on() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("statistics.sqlite3");
        let mut statistics = Store::open(&file).unwrap();
        for (id, kind) in [
            ("saved", ContestKind::Teams),
            ("lost", ContestKind::Tournament),
        ] {
            let place = data::ContestPlace {
                team: None,
                holders: vec![Holder {
                    since: 0,
                    person: Person::guest("Ann".into()),
                }],
            };
            let start = data::ContestStart {
                id: id.into(),
                kind,
                started: 1,
                planned: None,
                teams: Vec::new(),
                places: vec![place],
            };
            statistics.contest(&start).unwrap();
            let round = data::ContestRound {
                contest: id.into(),
                number: 0,
                mode: "medley".into(),
                category: String::new(),
                stage: None,
                jokers: None,
                ended: 2,
                singers: vec![Default::default()],
            };
            statistics.contest_round(&round).unwrap();
        }
        drop(statistics);
        let keeper = Keeper::new(home.path().to_path_buf());
        keeper.save(&file_of(ContestKind::Teams), &contest("saved"));
        assert!(keeper.wait(Duration::from_secs(5)));

        let mut app = game(home.path());
        answered(&mut app);
        drain(&mut app);
        let worker = app.statistics.worker.as_mut().unwrap();
        let status = |worker: &mut Worker, id: &str| {
            worker.read(0, Read::Contest(id.into()));
            let started = Instant::now();
            loop {
                assert!(started.elapsed() < Duration::from_secs(5));
                for reply in worker.poll() {
                    if let Reply::Contest(_, past) = reply {
                        return past.unwrap().unwrap().status;
                    }
                }
                std::thread::yield_now();
            }
        };
        assert_eq!(status(worker, "saved"), ContestStatus::Paused);
        assert_eq!(status(worker, "lost"), ContestStatus::Aborted);
    }
}
