//! The files of the song editor. One worker per open song does everything with
//! them in order, so a slow disk never stops the picture.

use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rsing_format::{ChartDoc, DocError};
use rsing_library::{chart_files as charts, ChartFile, Recovery, SaveError, SongIndexEntry};
use rsing_ui::editor::Editor;
use rsing_ui::i18n::message;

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
    Keep {
        bytes: Vec<u8>,
        /// It goes on from the copy that was found.
        rescued: bool,
    },
    /// Put the copy back that was found.
    Restore,
    /// Remove the copy.
    Forget,
    /// Tell that everything before is done.
    Done(mpsc::Sender<()>),
}

/// A chart of the library and what it is after a save.
pub(super) type Renewed = (PathBuf, Result<SongIndexEntry, String>);

pub(super) struct Saved {
    /// All entries of the library that are this file.
    pub songs: Vec<Renewed>,
    /// The save made a duet or a solo song of the chart, and its folder has more
    /// than one of this kind now. The next scan takes only this file, unless the
    /// settings want every version.
    pub chosen: Option<String>,
}

pub(super) enum Answer {
    /// Or why the song cannot be edited, for the player.
    Opened(Result<Box<Opened>, String>),
    /// Channels and sample rate of the song, as far as its file tells.
    Sound(Option<(usize, u32)>),
    /// With an error comes the name of the backup, if there is one.
    Saved(Result<Saved, (SaveError, Option<String>)>),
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
    /// The chart was changed since.
    pub changed_elsewhere: bool,
}

pub(super) struct Worker {
    jobs: Option<mpsc::Sender<Job>>,
    answers: mpsc::Receiver<Answer>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    /// Open `chart`, which has this `song`. `library` names all charts with
    /// their categories, and with `every_version` it takes all charts of a folder.
    /// The worker `before` this one may still write a copy for
    /// the same song.
    pub fn start(
        chart: PathBuf,
        song: Option<PathBuf>,
        library: Vec<(PathBuf, String)>,
        every_version: bool,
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
                let (song, recovery) = (song.as_deref(), recovery.as_deref());
                let _ = work(
                    &chart,
                    song,
                    &library,
                    every_version,
                    recovery,
                    &todo,
                    &done,
                );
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
    song: Option<&Path>,
    library: &[(PathBuf, String)],
    every_version: bool,
    recovery: Option<&Path>,
    jobs: &mpsc::Receiver<Job>,
    done: &mpsc::Sender<Answer>,
) -> Result<(), mpsc::SendError<Answer>> {
    let (mut chart, doc) = match read_chart(path) {
        Ok(read) => read,
        Err(reason) => return done.send(Answer::Opened(Err(reason))),
    };
    let mut duet = doc.is_duet();
    let (found, offer) = recovery
        .and_then(|folder| find_copy(&chart, folder))
        .unzip();
    let opened = Opened {
        doc,
        found: offer,
        locked: charts::try_saving(&chart).err(),
    };
    done.send(Answer::Opened(Ok(Box::new(opened))))?;
    done.send(Answer::Sound(song.and_then(rsing_audio::audio_format)))?;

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
                        let before = std::mem::replace(&mut duet, is_duet(&chart));
                        let chosen = (duet != before && !every_version).then(|| {
                            let chosen = rsing_library::chosen_of_its_kind(&chart.path)?;
                            Some(chosen.file_name()?.to_string_lossy().into_owned())
                        });
                        let read = |(path, category): &&(PathBuf, String)| {
                            let song = rsing_library::read_song_entry(path, category);
                            (path.clone(), song)
                        };
                        Ok(Saved {
                            songs: same.iter().map(read).collect(),
                            chosen: chosen.flatten(),
                        })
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
                duet = doc.is_duet();
                Box::new(doc)
            })))?,
            Job::Keep { bytes, rescued } => {
                let from = found.as_ref().filter(|_| rescued);
                keep(&chart, from, &bytes, recovery, done)?;
            }
            Job::Restore => {
                if let Some(found) = &found {
                    keep(&chart, Some(found), &found.bytes, recovery, done)?;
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

/// Write the copy of unsaved work. What goes on `from` a copy that was found
/// belongs to the chart as it was then, so it stays known if that has changed.
fn keep(
    chart: &ChartFile,
    from: Option<&Recovery>,
    bytes: &[u8],
    recovery: Option<&Path>,
    done: &mpsc::Sender<Answer>,
) -> Result<(), mpsc::SendError<Answer>> {
    let Some(folder) = recovery else {
        return Ok(());
    };
    let kept = match from {
        Some(from) => charts::continue_recovery(chart, from, bytes, folder),
        None => charts::write_recovery(chart, bytes, folder),
    };
    match kept {
        Err(error) => done.send(Answer::NotKept(error.to_string())),
        Ok(()) => Ok(()),
    }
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
    Ok((chart, doc))
}

fn is_duet(chart: &ChartFile) -> bool {
    ChartDoc::parse(&chart.bytes).is_ok_and(|doc| doc.is_duet())
}

pub(crate) fn refusal(error: &DocError) -> String {
    let (text, line) = match error {
        DocError::NoNotes => ("The file has no notes.", 0),
        DocError::FractionalBeat { line } => (
            "Line {line} of the file has a beat with a fraction. Only whole beats can be edited.",
            *line,
        ),
        DocError::ThirdVoice { line } => ("Line {line} of the file is for a third part.", *line),
        DocError::BadNumber { line } => (
            "Line {line} of the file has a number that cannot be read.",
            *line,
        ),
    };
    message(text, &[("line", line.to_string())])
}

fn find_copy(chart: &ChartFile, folder: &Path) -> Option<(Recovery, Found)> {
    let found = charts::find_recovery(chart, folder).unwrap_or_else(|error| {
        eprintln!("[rsing] editor: {error}");
        None
    })?;
    let doc = ChartDoc::parse(&found.bytes);
    let doc = doc.map_err(|error| eprintln!("[rsing] editor: unsaved work: {error}"));
    let offer = Found {
        doc: doc.ok()?,
        changed_elsewhere: found.changed_elsewhere,
    };
    Some((found, offer))
}

/// The copy of unsaved work in the data folder. There is one per chart.
#[derive(Default)]
pub(super) struct Copies {
    there: Kept,
    /// When ours was written last.
    at: Option<Duration>,
    /// The player has not looked at the copy of an earlier session yet.
    offered: bool,
}

/// What is in the folder.
#[derive(Default, PartialEq)]
enum Kept {
    #[default]
    Nothing,
    /// Nothing, or ours that was sent before the worker told of its save.
    Unknown,
    /// The one of an earlier session.
    Found,
    Ours {
        bytes: Vec<u8>,
        rescued: bool,
    },
}

impl Copies {
    pub fn found(&mut self) {
        self.there = Kept::Found;
        self.offered = true;
    }

    /// The player has brought the old copy back. From now on it is unsaved work
    /// like any other, and ours may have taken its place in the meantime.
    pub fn fetched(&mut self) {
        self.offered = false;
        self.at = None;
    }

    /// The worker has removed the copy after a save.
    pub fn saved(&mut self) {
        self.there = Kept::Unknown;
        self.at = None;
    }

    /// Call it every frame.
    pub fn follow(&mut self, editor: &Editor, now: Duration, worker: &Worker) {
        let waits = |at| now.saturating_sub(at) < KEEP_EVERY;
        if !editor.unsaved() || !self.at.is_some_and(waits) {
            self.leave(editor, now, worker);
        }
    }

    /// The editor closes, or the whole program.
    pub fn leave(&mut self, editor: &Editor, now: Duration, worker: &Worker) {
        let (next, job) = if editor.unsaved() {
            self.at = Some(now);
            let (bytes, rescued) = (editor.bytes(), editor.rescued());
            let job = Job::Keep {
                bytes: bytes.clone(),
                rescued,
            };
            (Kept::Ours { bytes, rescued }, job)
        } else {
            self.at = None;
            // Nobody has looked at the old one yet, so it comes back.
            if self.offered {
                (Kept::Found, Job::Restore)
            } else {
                (Kept::Nothing, Job::Forget)
            }
        };
        if self.there != next {
            worker.send(job);
            self.there = next;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
