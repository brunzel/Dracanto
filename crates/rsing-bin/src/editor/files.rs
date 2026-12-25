//! The files of the song editor. One worker per open song does everything with
//! them in order, so a slow disk never stops the picture.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rsing_format::{ChartDoc, DocError};
use rsing_library::{chart_files as charts, ChartFile, SaveError, SongIndexEntry};
use rsing_ui::editor::Editor;
use rsing_ui::i18n::{message, tr};

/// At most so much work is lost in a crash.
const KEEP_EVERY: Duration = Duration::from_secs(5);

pub(super) enum Job {
    Save {
        bytes: Vec<u8>,
        /// The player was asked.
        overwrite: bool,
    },
    Reload,
    /// Write the copy of unsaved work.
    Keep(Vec<u8>),
    /// Remove it.
    Forget,
    /// Tell that everything before is done.
    Done(mpsc::Sender<()>),
}

/// A chart of the library and what it is after a save.
pub(super) type Renewed = (PathBuf, Result<SongIndexEntry, String>);

pub(super) enum Answer {
    /// Or why the song cannot be edited, for the player.
    Opened(Result<Box<Opened>, String>),
    /// All entries of the library that are this file. With an error comes the
    /// name of the backup, if there is one.
    Saved(Result<Vec<Renewed>, (SaveError, Option<String>)>),
    Reloaded(Result<Box<ChartDoc>, String>),
    NotKept(String),
}

pub(super) struct Opened {
    pub doc: ChartDoc,
    /// Unsaved work of an earlier session.
    pub found: Option<Found>,
    /// Why nothing can be saved.
    pub locked: Option<SaveError>,
}

pub(super) struct Found {
    pub doc: ChartDoc,
    pub bytes: Vec<u8>,
    /// Another program has changed the chart since.
    pub changed_elsewhere: bool,
}

pub(super) struct Worker {
    jobs: Option<mpsc::Sender<Job>>,
    answers: mpsc::Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Open `chart`. `library` names all charts with their categories. The
    /// worker `before` this one may still write a copy for the same song.
    pub fn start(
        chart: PathBuf,
        library: Vec<(PathBuf, String)>,
        recovery: Option<PathBuf>,
        before: Option<Worker>,
    ) -> Self {
        let (jobs, todo) = mpsc::channel();
        let (done, answers) = mpsc::channel();
        let before = before.and_then(|worker| worker.thread);
        let thread = std::thread::Builder::new()
            .name("rsing-song-editor".into())
            .spawn(move || {
                if let Some(before) = before {
                    let _ = before.join();
                }
                let _ = work(&chart, &library, recovery.as_deref(), &todo, &done);
            })
            .expect("spawn editor worker");
        Self {
            jobs: Some(jobs),
            answers,
            thread: Some(thread),
        }
    }

    #[cfg(test)]
    pub fn none() -> Self {
        Self {
            jobs: None,
            answers: mpsc::channel().1,
            thread: None,
        }
    }

    pub fn send(&self, job: Job) {
        if let Some(jobs) = &self.jobs {
            let _ = jobs.send(job);
        }
    }

    pub fn answer(&self) -> Option<Answer> {
        self.answers.try_recv().ok()
    }

    /// Nothing comes any more, not even an answer.
    pub fn idle(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// No more jobs. What it has got is still done.
    pub fn finish(&mut self) {
        self.jobs = None;
    }

    /// Wait until everything is written, but not longer than that.
    pub fn wait(&self, deadline: Instant) {
        let (tell, done) = mpsc::channel();
        self.send(Job::Done(tell));
        // Without jobs it is done when it ends.
        let _ = done.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        while self.jobs.is_none() && !self.idle() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

/// Ends when the editor is gone or the song cannot be edited.
fn work(
    path: &Path,
    library: &[(PathBuf, String)],
    recovery: Option<&Path>,
    jobs: &mpsc::Receiver<Job>,
    done: &mpsc::Sender<Answer>,
) -> Result<(), mpsc::SendError<Answer>> {
    let (mut chart, doc) = match read_chart(path) {
        Ok(read) => read,
        Err(reason) => return done.send(Answer::Opened(Err(reason))),
    };
    let opened = Opened {
        doc,
        found: recovery.and_then(|folder| find_copy(&chart, folder)),
        locked: charts::try_saving(&chart).err(),
    };
    done.send(Answer::Opened(Ok(Box::new(opened))))?;

    let real = &chart.real_path.clone();
    // Links can put one file into the library more than once.
    let same = library
        .iter()
        .filter(|(path, _)| path == &chart.path || rsing_library::real_path(path) == *real);
    let same: Vec<&(PathBuf, String)> = same.collect();
    // The disk has not confirmed the last save. The copy stays then.
    let mut unconfirmed = false;
    for job in jobs {
        match job {
            Job::Save { bytes, overwrite } => {
                let saved = if overwrite {
                    charts::overwrite_chart(&mut chart, bytes)
                } else {
                    charts::save_chart(&mut chart, bytes)
                };
                done.send(Answer::Saved(match saved {
                    Ok(saved) => {
                        unconfirmed = saved.unconfirmed;
                        tidy(&chart, unconfirmed, recovery);
                        let read = |(path, category): &&(PathBuf, String)| {
                            let song = rsing_library::read_song_entry(path, category);
                            (path.clone(), song.map_err(|error| short(path, &error)))
                        };
                        Ok(same.iter().map(read).collect())
                    }
                    Err(error) => {
                        let backup = charts::backup_of(&chart);
                        let name = backup.as_deref().and_then(Path::file_name);
                        let name = name.map(|name| name.to_string_lossy().into_owned());
                        Err((error, name))
                    }
                }))?;
            }
            Job::Reload => done.send(Answer::Reloaded(read_chart(path).map(|(file, doc)| {
                chart = file;
                Box::new(doc)
            })))?,
            Job::Keep(bytes) => {
                if let Some(folder) = recovery {
                    if let Err(error) = charts::write_recovery(&chart, &bytes, folder) {
                        done.send(Answer::NotKept(error.to_string()))?;
                    }
                }
            }
            Job::Forget => tidy(&chart, unconfirmed, recovery),
            Job::Done(tell) => {
                let _ = tell.send(());
            }
        }
    }
    Ok(())
}

/// Nothing is unsaved. The copy goes, but only when the chart is safe.
fn tidy(chart: &ChartFile, unconfirmed: bool, recovery: Option<&Path>) {
    let Some(folder) = recovery else { return };
    let done = if unconfirmed {
        charts::write_recovery(chart, &chart.bytes, folder)
    } else {
        charts::drop_recovery(chart, folder)
    };
    if let Err(error) = done {
        eprintln!("[rsing] editor: {error}");
    }
}

/// Read a chart, or say why it cannot be edited.
fn read_chart(path: &Path) -> Result<(ChartFile, ChartDoc), String> {
    let chart = charts::open_chart(path).map_err(|error| {
        let args = [("reason", error.to_string())];
        message("The file cannot be read: {reason}", &args)
    })?;
    let doc = ChartDoc::parse(&chart.bytes).map_err(|error| refusal(&error))?;
    // DUETS: together with the key in `App::editor_press` this is all that
    // keeps them out until both voices can be edited.
    if doc.is_duet() {
        return Err(tr("Duets cannot be edited yet.").to_string());
    }
    Ok((chart, doc))
}

fn refusal(error: &DocError) -> String {
    let (text, line) = match error {
        DocError::NoNotes => ("The file has no notes.", 0),
        DocError::FractionalBeat { line } => (
            "Line {line} of the file has a beat with a fraction. Only whole beats can be edited.",
            *line,
        ),
        DocError::ThirdVoice { line } => ("Line {line} of the file is for a third voice.", *line),
        DocError::BadNumber { line } => (
            "Line {line} of the file has a number that cannot be read.",
            *line,
        ),
    };
    message(text, &[("line", line.to_string())])
}

fn find_copy(chart: &ChartFile, folder: &Path) -> Option<Found> {
    let found = charts::find_recovery(chart, folder).unwrap_or_else(|error| {
        eprintln!("[rsing] editor: {error}");
        None
    })?;
    let doc = ChartDoc::parse(&found.bytes);
    let doc = doc.map_err(|error| eprintln!("[rsing] editor: unsaved work: {error}"));
    Some(Found {
        // It was made with the same limits.
        doc: doc.ok().filter(|doc| !doc.is_duet())?,
        bytes: found.bytes,
        changed_elsewhere: found.changed_elsewhere,
    })
}

/// The problem of the scan without the folder, which the player knows.
fn short(chart: &Path, problem: &str) -> String {
    let folder = chart.parent().unwrap_or(Path::new("")).display();
    let rest = problem.strip_prefix(&format!("skipped {folder} ("));
    let rest = rest.and_then(|rest| rest.strip_suffix(')'));
    rest.unwrap_or(problem).to_string()
}

/// The copy of unsaved work in the data folder. There is one per chart.
#[derive(Default)]
pub(super) struct Copies {
    /// What this session wrote there last.
    written: Option<Vec<u8>>,
    at: Option<Duration>,
    /// The copy of an earlier session, until the player has seen it.
    found: Option<Vec<u8>>,
    /// Ours took its place, or a save removed it.
    replaced: bool,
}

impl Copies {
    pub fn found(&mut self, bytes: Vec<u8>) {
        self.found = Some(bytes);
    }

    /// The player has brought the old copy back. From now on it is ours.
    pub fn fetched(&mut self) {
        self.written = self.found.take().or(self.written.take());
    }

    /// The worker has removed the copy after a save.
    pub fn saved(&mut self) {
        self.written = None;
        self.at = None;
        self.replaced = true;
    }

    /// Call it every frame.
    pub fn follow(&mut self, editor: &Editor, now: Duration, worker: &Worker) {
        if editor.unsaved() {
            if self
                .at
                .is_none_or(|at| now.saturating_sub(at) >= KEEP_EVERY)
            {
                self.write(editor, now, worker);
            }
        } else if self.written.is_some() {
            self.restore(worker);
        }
    }

    /// The editor closes, or the whole program.
    pub fn leave(&mut self, editor: &Editor, now: Duration, worker: &Worker) {
        if editor.unsaved() {
            self.write(editor, now, worker);
        } else if self.written.is_some() || (self.replaced && self.found.is_some()) {
            self.restore(worker);
        }
    }

    fn write(&mut self, editor: &Editor, now: Duration, worker: &Worker) {
        self.at = Some(now);
        let bytes = editor.bytes();
        if self.written.as_ref() != Some(&bytes) {
            worker.send(Job::Keep(bytes.clone()));
            self.written = Some(bytes);
            self.replaced = true;
        }
    }

    /// Nothing is unsaved: put the old copy back that nobody has looked at, or
    /// none.
    fn restore(&mut self, worker: &Worker) {
        self.written = None;
        self.at = None;
        self.replaced = false;
        worker.send(match &self.found {
            Some(bytes) => Job::Keep(bytes.clone()),
            None => Job::Forget,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_of_the_scan_is_told_without_its_folder() {
        let chart = Path::new("/songs/A - B/a.txt");
        let told = short(chart, "skipped /songs/A - B (audio file missing: a.mp3)");
        assert_eq!(told, "audio file missing: a.mp3");
        assert_eq!(short(chart, "something else"), "something else");
    }

    #[test]
    fn every_refusal_names_its_line() {
        for error in [
            DocError::FractionalBeat { line: 7 },
            DocError::ThirdVoice { line: 7 },
            DocError::BadNumber { line: 7 },
        ] {
            assert!(refusal(&error).starts_with("Line 7 "), "{error}");
        }
    }
}
