//! The files of contests and evenings that go on another day.

use rsing_library::saved_states::Keeper;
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{theme_catalog, App};
    use rsing_library::saved_contests::{file_of, SavedContest, SavedPlan};
    use rsing_library::saved_states::Found;
    use rsing_library::stats::worker::Worker;
    use rsing_library::ContestKind;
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
}
