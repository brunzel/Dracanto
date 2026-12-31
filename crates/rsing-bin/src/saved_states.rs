//! The files of contests and evenings that go on another day.

use super::App;
use rsing_library::saved_contests::{file_of, SavedContest, Summary};
use rsing_library::saved_states::{Found, Keeper, Progress};
use rsing_library::stats::worker::Write;
use rsing_library::ContestKind;
use rsing_ui::contest::{Game, Stake};
use rsing_ui::{party_screen::Page, AppState};
use std::path::PathBuf;

const SESSION_EVENING: &str = "You can continue this evening until you quit the game.";

/// Two games can run at the same time, but only one of them owns the statistics. The files
/// belong to the same one, so they are neither read nor written before that is known.
#[derive(Default)]
pub(super) struct SavedStates {
    /// The folder of the settings, until the files belong to this game.
    folder: Option<PathBuf>,
    pub keeper: Keeper,
    pub summaries: Vec<Summary>,
    written: Option<(String, u64)>,
    invalid: bool,
    leaving: Option<Leaving>,
    // The final table and the database can finish in either order. Never
    // remove a newer contest that has already taken the same file.
    dismissed: Vec<(ContestKind, String)>,
    confirmed: Vec<String>,
}

/// Only finish a pending Back action while the same page and game are open.
enum Leaving {
    Contest(AppState, Page, String, u64),
    Evening,
}

impl SavedStates {
    pub fn wait_in(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            ..Default::default()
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
        self.saved_states.written = None;
        self.saved_states.summaries = ContestKind::ALL
            .into_iter()
            .filter_map(|kind| Summary::of(kind, &self.saved_states.keeper.load(&file_of(kind))))
            .collect();
        let (mut contests, mut profiles) = (Vec::new(), Vec::new());
        for contest in self.saved_states.contests() {
            let holders = contest.people.into_iter().flat_map(|member| member.holders);
            profiles.extend(holders.filter_map(|holder| holder.person.id));
            contests.push(contest.id);
        }
        self.statistics
            .write(Write::SavedStates { contests, profiles });
    }

    pub(super) fn keep_contest(&mut self) {
        let files = &mut self.saved_states;
        if let Some(problem) = files.keeper.take_problem() {
            eprintln!("[rsing] {problem}");
            self.tools.say(
                rsing_ui::i18n::tr("The game could not be saved.").into(),
                true,
            );
        }
        let Some(game) = &self.contest.game else {
            return;
        };
        let core = game.core();
        if files
            .written
            .as_ref()
            .is_some_and(|(id, r)| id == &core.id && *r == core.revision())
        {
            return;
        }
        if files.folder.is_some() || !files.keeper.owns_files() {
            return;
        }
        let kind = game.kind();
        let state = game.to_saved(&self.game.library, rsing_library::stats::now());
        files.written = Some((core.id.clone(), core.revision()));
        files.invalid = !files.keeper.save(&file_of(kind), &state);
        if files.invalid {
            return;
        }
        files.summaries.retain(|s| s.kind != Some(kind));
        files.summaries.push(state.summary());
        files.dismissed.retain(|(k, _)| *k != kind);
    }

    /// Back must not throw away the only copy of the running game. Usually
    /// the last move has already reached disk and we can leave immediately.
    pub(super) fn pause_or_close_contest(&mut self) {
        self.keep_contest();
        let Some(game) = &self.contest.game else {
            return;
        };
        if game.finished() {
            return self.leave_contest();
        }
        let files = &mut self.saved_states;
        if files.folder.is_some() || files.invalid {
            return self.cannot_pause();
        }
        let core = game.core();
        files.leaving = Some(Leaving::Contest(
            self.game.state,
            self.contest.page,
            core.id.clone(),
            core.revision(),
        ));
        self.follow_party_return();
    }

    pub(super) fn pause_evening(&mut self) {
        self.open_mic.page.automatic.hold();
        if !self.write_evening() {
            if self.saved_states.keeper.owns_files() {
                return self.cannot_pause();
            }
            self.return_from_evening();
            self.tools
                .say(rsing_ui::i18n::tr(SESSION_EVENING).into(), true);
            return;
        }
        self.saved_states.leaving = Some(Leaving::Evening);
        self.follow_party_return();
    }

    fn return_from_evening(&mut self) {
        self.open_mic.page.running = false;
        self.open_cards(AppState::PartyMenu);
    }

    fn cannot_pause(&mut self) {
        self.saved_states.leaving = None;
        self.tools.say(
            rsing_ui::i18n::tr("The game could not be saved.").into(),
            true,
        );
    }

    /// Called once per frame. Never wait for a disk or a retry on the UI
    /// thread. A refused write stays queued and the player can try again.
    pub(super) fn follow_party_return(&mut self) {
        if self.tools.toast.is_some() {
            let session = rsing_ui::i18n::tr(SESSION_EVENING);
            if self.game.state == AppState::PartyMenu {
                self.tools.keep_saying(session);
            } else {
                self.tools.toast.take_if(|toast| toast.text == session);
            }
        }
        let Some(leaving) = self.saved_states.leaving.take() else {
            return;
        };
        if self.covers_page() {
            return;
        }
        let keeper = &self.saved_states.keeper;
        let progress = match &leaving {
            Leaving::Contest(state, page, id, revision) => {
                let Some(game) = &self.contest.game else {
                    return;
                };
                let core = game.core();
                if *state != self.game.state
                    || *page != self.contest.page
                    || id != &core.id
                    || *revision != core.revision()
                {
                    return;
                }
                keeper.progress(&file_of(game.kind()))
            }
            Leaving::Evening => {
                if self.game.state != AppState::OpenMic
                    || self.open_mic.check.is_some()
                    || self.open_mic.page.table
                {
                    return;
                }
                keeper.progress(rsing_library::saved_evening::FILE)
            }
        };
        match progress {
            Progress::Writing => self.saved_states.leaving = Some(leaving),
            Progress::Refused => self.cannot_pause(),
            Progress::Idle => match leaving {
                Leaving::Contest(..) => self.leave_contest(),
                Leaving::Evening => self.return_from_evening(),
            },
        }
    }

    pub(super) fn continue_contest(&mut self, kind: ContestKind) {
        let found = self
            .saved_states
            .keeper
            .load::<SavedContest>(&file_of(kind));
        let library = &self.game.library;
        let finder = rsing_library::playlists::SongFinder::new(library);
        let game = match found {
            Found::State(state) if state.kind() == kind => {
                Game::from_saved(state, library, &finder, self.playlists())
            }
            _ => None,
        };
        let Some(game) = game else {
            self.tools.say(
                rsing_ui::i18n::tr("The saved game cannot be read").into(),
                true,
            );
            self.open_cards(rsing_ui::AppState::PartyMenu);
            return;
        };
        self.leave_modes();
        self.song_select = rsing_ui::SongSelectState::for_challenge(&self.game.library);
        let table = game.finished()
            || matches!(game, Game::Tournament(_) | Game::Groups(_))
            || game
                .core()
                .current()
                .is_some_and(|r| r.stake == Stake::AnyField);
        let finished = game.finished();
        self.statistics.roster = game.core().persons();
        self.contest.last = game
            .core()
            .completed
            .checked_sub(1)
            .and_then(|i| game.core().rounds[i].verdict.clone());
        self.contest.for_party = !game.core().is_challenge();
        self.contest.begin(game);
        self.remember_people();
        self.record_contest_start();
        self.show_contest(if table { Page::Table } else { Page::Round });
        if finished {
            self.record_contest_end()
        } else {
            self.request_averages();
            self.open_people(None);
        }
    }

    pub(super) fn dismiss_contest(&mut self) {
        let Some(game) = self.contest.game.as_ref().filter(|g| g.finished()) else {
            return;
        };
        let id = game.core().id.clone();
        let files = &mut self.saved_states;
        files.dismissed.retain(|(kind, _)| *kind != game.kind());
        files.dismissed.push((game.kind(), id));
        self.retire_contests();
    }

    pub(super) fn contest_closed(&mut self, id: String) {
        let files = &mut self.saved_states;
        if files.dismissed.iter().any(|(_, i)| i == &id)
            || self
                .contest
                .game
                .as_ref()
                .is_some_and(|g| g.core().id == id)
        {
            files.confirmed.push(id);
            self.retire_contests();
        }
    }

    fn retire_contests(&mut self) {
        let files = &mut self.saved_states;
        files.dismissed.retain(|(kind, id)| {
            if !files.confirmed.contains(id) {
                return true;
            }
            files.confirmed.retain(|i| i != id);
            files.keeper.delete::<SavedContest>(&file_of(*kind));
            files.summaries.retain(|s| s.kind != Some(*kind));
            false
        });
        self.refresh_cards();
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
    fn opening_help_cancels_the_pending_return_to_party() {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        app.game.state = AppState::OpenMic;
        app.saved_states.leaving = Some(Leaving::Evening);
        app.key_down(crate::KeyCode::F1, None);
        app.follow_saved_page();
        assert_eq!(app.game.state, AppState::OpenMic);
        assert!(app.saved_states.leaving.is_none());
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
                resume_at: None,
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
