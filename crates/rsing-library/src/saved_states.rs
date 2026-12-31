//! What can go on another day: every state in a file of its own, below the folder of the
//! settings, with one thread that owns all of them.
//!
//! The game says after every step what a file has to hold. Only the last word for each file
//! counts, so a slow disk never has a queue, and a file that was deleted never comes back
//! because of an older step that was still waiting. What the disk refuses is tried again.
//!
//! A file that this version cannot use stays where it is until something new takes its
//! place. Then it is kept beside it under another name.

use std::collections::{HashSet, VecDeque};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

/// Something that is kept in a file, as a JSON object.
pub trait Keep: Serialize + DeserializeOwned {
    /// Raise it if an older program would misread the file. This version has to
    /// understand all files with a lower one.
    const VERSION: u64;

    /// Why nobody can go on with this, although it could be read.
    fn check(&self) -> Result<(), String>;
}

/// What a file holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found<T> {
    Nothing,
    State(T),
    /// A later version has written it, and this one would misread it.
    Newer,
    /// Nobody can read it, for this reason.
    Broken(String),
}

const VERSION: &str = "version";
/// The disk may be there again after so long: a folder in the network, or a file that
/// another program has just opened.
const PAUSE: Duration = Duration::from_millis(500);

fn write<T: Keep>(state: &T) -> Result<Vec<u8>, String> {
    // What nobody could go on with must not replace the step before it.
    state.check()?;
    let mut value = serde_json::to_value(state).map_err(|e| e.to_string())?;
    let Value::Object(fields) = &mut value else {
        return Err("not a JSON object".into());
    };
    fields.insert(VERSION.into(), T::VERSION.into());
    serde_json::to_vec(&value).map_err(|e| e.to_string())
}

fn read<T: Keep>(bytes: &[u8]) -> Found<T> {
    let value: Value = match serde_json::from_slice(bytes) {
        Ok(value) => value,
        Err(problem) => return Found::Broken(problem.to_string()),
    };
    match value.get(VERSION).and_then(Value::as_u64) {
        None => return Found::Broken("no version".into()),
        Some(version) if version > T::VERSION => return Found::Newer,
        Some(_) => {}
    }
    let state = serde_json::from_value::<T>(value).map_err(|e| e.to_string());
    match state.and_then(|state| state.check().map(|()| state)) {
        Ok(state) => Found::State(state),
        Err(problem) => Found::Broken(problem),
    }
}

/// The ending of the name under which a file is kept that something new replaces; none if
/// nothing would be lost.
fn keeps_as<T: Keep>(bytes: &[u8]) -> Option<&'static str> {
    match read::<T>(bytes) {
        Found::Newer => Some("newer"),
        Found::Broken(_) => Some("broken"),
        Found::Nothing | Found::State(_) => None,
    }
}

/// What a file has to hold next.
#[derive(Clone)]
struct Job {
    file: String,
    /// None deletes it.
    content: Option<Arc<Vec<u8>>>,
    keeps_as: fn(&[u8]) -> Option<&'static str>,
    /// The disk has refused it before.
    refused: bool,
}

#[derive(Default)]
struct Jobs {
    waiting: VecDeque<Job>,
    running: Option<Job>,
    started: bool,
    closing: bool,
    problem: Option<String>,
}

impl Jobs {
    /// The last word for a file that is not on the disk yet.
    fn last(&self, file: &str) -> Option<&Job> {
        let mut jobs = self.waiting.iter().chain(&self.running);
        jobs.find(|job| job.file == file)
    }

    fn idle(&self) -> bool {
        self.waiting.is_empty() && self.running.is_none()
    }
}

#[derive(Default)]
struct Shared {
    jobs: Mutex<Jobs>,
    changed: Condvar,
}

impl Shared {
    fn jobs(&self) -> MutexGuard<'_, Jobs> {
        self.jobs
            .lock()
            .unwrap_or_else(|broken| broken.into_inner())
    }
}

/// Owns the files. Names are relative to one folder, such as `contests/single.json`.
///
/// Without a folder it keeps nothing and finds nothing: the statistics belong to another
/// game that runs at the same time, and so do the files.
#[derive(Default)]
pub struct Keeper {
    folder: Option<PathBuf>,
    shared: Arc<Shared>,
}

/// Nonblocking state of the latest write to one file. Another file may be
/// waiting on the same thread, or repeatedly failing on a read-only disk.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Progress {
    Idle,
    Writing,
    Refused,
}

impl Keeper {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            shared: Arc::default(),
        }
    }

    pub fn owns_files(&self) -> bool {
        self.folder.is_some()
    }

    /// What was saved last, also if the disk does not have it yet.
    pub fn load<T: Keep>(&self, file: &str) -> Found<T> {
        let Some(folder) = &self.folder else {
            return Found::Nothing;
        };
        let last = self.shared.jobs().last(file).map(|job| job.content.clone());
        let bytes = match last {
            Some(Some(content)) => Ok(content.to_vec()),
            Some(None) => return Found::Nothing,
            None => std::fs::read(folder.join(file)),
        };
        match bytes {
            Ok(bytes) => read(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Found::Nothing,
            Err(e) => Found::Broken(e.to_string()),
        }
    }

    /// False if this process cannot write the files or the state is invalid.
    /// An accepted request still needs to finish. See [`Self::progress`].
    pub fn save<T: Keep>(&self, file: &str, state: &T) -> bool {
        match write(state) {
            Ok(content) => {
                self.queue::<T>(file, Some(content));
                self.owns_files()
            }
            Err(problem) => {
                self.shared.jobs().problem = Some(format!("{file}: {problem}"));
                false
            }
        }
    }

    pub fn progress(&self, file: &str) -> Progress {
        let jobs = self.shared.jobs();
        match jobs.last(file) {
            None => Progress::Idle,
            Some(job) if job.refused || !jobs.started => Progress::Refused,
            Some(_) => Progress::Writing,
        }
    }

    /// Nobody goes on with it. A file that this version cannot use stays.
    pub fn delete<T: Keep>(&self, file: &str) {
        self.queue::<T>(file, None);
    }

    /// Why something could not be written, once for each step.
    pub fn take_problem(&self) -> Option<String> {
        self.shared.jobs().problem.take()
    }

    /// Wait until the disk has everything, but not longer than this.
    pub fn wait(&self, longest: Duration) -> bool {
        let until = Instant::now() + longest;
        let mut jobs = self.shared.jobs();
        while !jobs.idle() {
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            let waited = self.shared.changed.wait_timeout(jobs, left);
            jobs = waited.unwrap_or_else(|broken| broken.into_inner()).0;
        }
        true
    }

    fn queue<T: Keep>(&self, file: &str, content: Option<Vec<u8>>) {
        let Some(folder) = &self.folder else {
            return;
        };
        let mut jobs = self.shared.jobs();
        jobs.waiting.retain(|job| job.file != file);
        jobs.waiting.push_back(Job {
            file: file.to_string(),
            content: content.map(Arc::new),
            keeps_as: keeps_as::<T>,
            refused: false,
        });
        if !jobs.started {
            let (shared, folder) = (self.shared.clone(), folder.clone());
            let thread = std::thread::Builder::new().name("rsing-saved-states".into());
            match thread.spawn(move || work(&shared, &folder)) {
                Ok(_) => jobs.started = true,
                Err(e) => jobs.problem = Some(e.to_string()),
            }
        }
        self.shared.changed.notify_all();
    }
}

impl Drop for Keeper {
    /// The thread finishes what waits. Whoever ends the program has waited before.
    fn drop(&mut self) {
        self.shared.jobs().closing = true;
        self.shared.changed.notify_all();
    }
}

fn work(shared: &Shared, folder: &Path) {
    // Files that hold something of this version, so nobody has to look again.
    let mut known = HashSet::new();
    let mut jobs = shared.jobs();
    loop {
        if let Some(job) = jobs.waiting.pop_front() {
            jobs.running = Some(job.clone());
            drop(jobs);
            let done = carry_out(&job, folder, &mut known);
            jobs = shared.jobs();
            jobs.running = None;
            if let Err(e) = done {
                if !job.refused {
                    jobs.problem = Some(format!("{}: {e}", job.file));
                }
                if jobs.last(&job.file).is_none() && !jobs.closing {
                    let refused = true;
                    jobs.waiting.push_back(Job { refused, ..job });
                    let waited = shared.changed.wait_timeout(jobs, PAUSE);
                    jobs = waited.unwrap_or_else(|broken| broken.into_inner()).0;
                    continue;
                }
            }
            shared.changed.notify_all();
        } else if jobs.closing {
            return;
        } else {
            let waited = shared.changed.wait(jobs);
            jobs = waited.unwrap_or_else(|broken| broken.into_inner());
        }
    }
}

fn carry_out(job: &Job, folder: &Path, known: &mut HashSet<String>) -> io::Result<()> {
    let path = folder.join(&job.file);
    let mut foreign = None;
    if !known.contains(&job.file) {
        foreign = match std::fs::read(&path) {
            Ok(bytes) => (job.keeps_as)(&bytes),
            Err(e) if e.kind() == io::ErrorKind::NotFound => None,
            // Whatever it is, nothing may take its place.
            Err(e) => return Err(e),
        };
    }
    let Some(content) = &job.content else {
        if foreign.is_some() {
            return Ok(());
        }
        return match std::fs::remove_file(&path) {
            Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        };
    };
    if let Some(ending) = foreign {
        std::fs::rename(&path, path.with_extension(format!("{ending}.json")))?;
    }
    crate::files::replace(&path, content)?;
    known.insert(job.file.clone());
    Ok(())
}

#[cfg(test)]
#[path = "saved_states_tests.rs"]
mod tests;
