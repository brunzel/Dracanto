//! Opens the page that checks a chart. The file is read on a thread.

use super::*;
use rsing_format::quality::{examine, BestScores, ChartReport};
use rsing_library::stats::SongPast;
use rsing_ui::chart_check::{ChartCheck, Target};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

/// What the worker found out, or why it could not, already translated.
type Checked = Result<Found, String>;

struct Found {
    report: ChartReport,
    /// Why the song editor cannot open the chart, already translated.
    refusal: Option<String>,
    missing: Vec<String>,
}

pub struct Session {
    pub ui: ChartCheck,
    song: usize,
    checking: Option<Receiver<Checked>>,
}

/// The best result on each level, whoever sang it and in whichever part.
fn best_scores(past: Option<&SongPast>) -> BestScores {
    let best = |level: usize| {
        let parts = past?.best.iter();
        parts
            .filter_map(|part| Some(part[level].as_ref()?.score))
            .max()
    };
    [best(0), best(1), best(2)]
}

fn check(path: &std::path::Path, best: BestScores) -> Checked {
    let bytes = std::fs::read(path).map_err(|error| {
        let args = [("reason", error.to_string())];
        message("The file cannot be read: {reason}", &args)
    })?;
    let report = examine(&bytes, best);
    let refusal = report.unreadable.as_ref().map(editor::refusal);
    Ok(Found {
        report,
        refusal,
        missing: rsing_library::check::missing_files(path),
    })
}

impl App {
    /// Check the chart of a song of the library and show the result. The page
    /// leads back to the song list.
    pub(crate) fn open_chart_check(&mut self, song: usize) {
        let Some(entry) = self.game.library.get(song) else {
            return;
        };
        self.browsing.held.stop();
        let songs = self.statistics.songs.as_ref();
        let best = best_scores(songs.and_then(|songs| songs.get(&entry.facts.key)));
        let path = entry.txt_path.clone();
        let (done, checking) = channel();
        let thread = std::thread::Builder::new().name("rsing-chart-check".into());
        // Without the thread the channel is closed, and `poll` says so.
        let _ = thread.spawn(move || done.send(check(&path, best)));
        let mut ui = ChartCheck::new(format!("{} · {}", entry.title, entry.artist));
        ui.for_medley = self.medley.enabled;
        self.tools.check = Some(Session {
            ui,
            song,
            checking: Some(checking),
        });
        self.game.state = AppState::ChartCheck;
    }

    fn close_chart_check(&mut self) {
        self.tools.check = None;
        self.ui_motion.back = true;
        self.game.state = AppState::SongSelect;
    }

    pub(crate) fn chart_check_key(&mut self, key: KeyCode) {
        let target = match key {
            KeyCode::Escape | KeyCode::Backspace => Target::Back,
            KeyCode::Enter | KeyCode::NumpadEnter => Target::Edit,
            KeyCode::ArrowUp => Target::Scroll(-1),
            KeyCode::ArrowDown => Target::Scroll(1),
            KeyCode::PageUp => Target::Scroll(-10),
            KeyCode::PageDown => Target::Scroll(10),
            _ => return,
        };
        self.chart_check_target(target);
    }

    pub(crate) fn chart_check_target(&mut self, target: Target) {
        self.pointer.cancel();
        self.hit_screen = None;
        let Some(session) = &mut self.tools.check else {
            return self.close_chart_check();
        };
        match target {
            Target::Scroll(lines) => session.ui.scroll(lines),
            Target::Back => self.close_chart_check(),
            Target::Edit => {
                let editable = session.ui.offers_editor();
                // The editor opens what the song list has selected.
                let selected = self.song_select.selected(&self.game.library);
                if selected == Some(session.song) && editable {
                    self.close_chart_check();
                    self.editor_button(rsing_ui::editor::Command::Open);
                }
            }
        }
    }

    pub(super) fn poll_chart_check(&mut self) {
        let Some(session) = &mut self.tools.check else {
            return;
        };
        if self.game.state != AppState::ChartCheck {
            self.tools.check = None;
            return;
        }
        let Some(checking) = &session.checking else {
            return;
        };
        let checked = match checking.try_recv() {
            Err(TryRecvError::Empty) => return,
            Ok(checked) => checked,
            Err(TryRecvError::Disconnected) => {
                Err(tr("The chart could not be checked.").to_string())
            }
        };
        session.checking = None;
        match checked {
            Ok(found) => session
                .ui
                .show(Ok(found.report), found.refusal, &found.missing),
            Err(text) => session.ui.show(Err(text), None, &[]),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::stats::BestResult;

    #[test]
    fn the_best_of_both_parts_counts() {
        let result = |score| {
            Some(BestResult {
                name: "Ada".into(),
                score,
                part: 0,
            })
        };
        let mut past = SongPast::default();
        assert_eq!(best_scores(None), [None; 3]);
        past.best[1][2] = result(4000);
        past.best[2][2] = result(6000);
        assert_eq!(best_scores(Some(&past)), [None, None, Some(6000)]);
    }

    #[test]
    fn a_song_is_checked_and_the_page_leads_back_to_the_list() {
        let folder = std::env::temp_dir().join(format!("rsing-check-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let chart = "#TITLE:A\n#ARTIST:B\n#MP3:a.mp3\n#BPM:300\n: 0 4 0 la\n: 8 4 0 la\nE\n";
        std::fs::write(folder.join("a.txt"), chart).unwrap();
        std::fs::write(folder.join("a.mp3"), "sound").unwrap();
        let songs = rsing_library::scan_library(&folder).songs;
        assert_eq!(songs.len(), 1);
        let mut app = App::from_library(songs, Default::default(), theme_catalog());
        app.game.state = AppState::SongSelect;
        app.open_chart_check(7);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.open_chart_check(0);
        assert_eq!(app.game.state, AppState::ChartCheck);
        for _ in 0..1000 {
            app.poll_tools();
            if app.tools.check.as_ref().unwrap().ui.report.is_some() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let session = app.tools.check.as_ref().unwrap();
        let report = session.ui.report.as_ref().unwrap().as_ref().unwrap();
        assert_eq!(report.notes, 2);
        assert!(report.is_clean());
        // The page knows the song by its place in this library.
        let (sender, receiver) = channel();
        app.library_reading = Some(receiver);
        sender
            .send(rsing_library::Library::default().into())
            .unwrap();
        app.poll_library();
        assert_eq!(app.game.library.len(), 1);
        // The editor does not open while a medley is put together.
        app.tools.check.as_mut().unwrap().ui.for_medley = true;
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ChartCheck);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        app.poll_library();
        assert!(app.game.library.is_empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
