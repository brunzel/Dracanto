//! A text file with everything that was sung since the start of the program, one
//! line for each song. It appears with the first song.

use super::*;
use rsing_platform::folders;
use std::io::Write as _;
use std::path::Path;
use std::sync::mpsc::{channel, sync_channel, Receiver, SyncSender};

/// More than anybody sings in one evening.
const MAX_LINES: usize = 5_000;
/// Lines that may wait for a slow disk.
const WAITING: usize = 64;

pub struct Singer {
    pub name: String,
    pub score: i64,
    /// Translated.
    pub level: String,
}

#[derive(Default)]
pub struct SessionLog {
    writer: Option<(SyncSender<String>, Receiver<String>)>,
    lines: usize,
}

impl SessionLog {
    /// Add a line. Another folder counts from the next start on.
    pub fn write(&mut self, folder: PathBuf, line: String) {
        if self.lines >= MAX_LINES {
            return;
        }
        self.lines += 1;
        let (writer, _) = self.writer.get_or_insert_with(|| {
            let (lines, waiting) = sync_channel::<String>(WAITING);
            let (failed, failure) = channel();
            let work = move || {
                let name = format!("Session {}", folders::file_time());
                let path = folders::free_path(&folder, &name, "txt");
                let mut told = false;
                for line in waiting {
                    let Err(error) = append(&path, &line) else {
                        continue;
                    };
                    if !std::mem::replace(&mut told, true) {
                        let _ = failed.send(format!("{}: {error}", path.display()));
                    }
                }
            };
            let thread = std::thread::Builder::new().name("rsing-session-log".into());
            let _ = thread.spawn(work);
            (lines, failure)
        });
        if writer.try_send(line).is_err() {
            eprintln!("[rsing] session log: a line is lost");
        }
    }

    /// Why the file cannot be written. It is told once.
    pub fn poll(&mut self) -> Option<String> {
        self.writer.as_ref()?.1.try_recv().ok()
    }
}

/// Each line is in the file at once, so a crash loses nothing.
fn append(path: &Path, line: &str) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?;
    file.write_all(format!("{line}\n").as_bytes())
}

/// `20:15 · Sing · Band - Song · Ada: 8450 (Medium)`
pub fn line(mode: &str, song: &str, singers: &[Singer]) -> String {
    let clock = folders::file_time();
    // The time of a file name has points instead of colons.
    let clock = clock.get(11..16).unwrap_or_default().replace('.', ":");
    let mut parts = vec![clock, mode.to_string(), song.to_string()];
    for singer in singers {
        let name = match singer.name.trim() {
            "" => tr("Guest"),
            name => name,
        };
        parts.push(format!("{name}: {} ({})", singer.score, singer.level));
    }
    parts.join(" · ").replace(char::is_control, " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn singer(name: &str, score: i64) -> Singer {
        Singer {
            name: name.into(),
            score,
            level: "Medium".into(),
        }
    }

    #[test]
    fn a_line_names_the_time_the_song_and_everybody_who_sang() {
        let singers = [singer("Ada", 8450), singer("Kim\n", 7020)];
        let line = line("Sing", "A Song · Some Band", &singers);
        let (clock, rest) = line.split_once(" · ").unwrap();
        assert_eq!(clock.len(), 5, "{clock}");
        assert_eq!(clock.as_bytes()[2], b':');
        assert_eq!(
            rest,
            "Sing · A Song · Some Band · Ada: 8450 (Medium) · Kim: 7020 (Medium)"
        );
    }

    #[test]
    fn one_file_grows_with_every_song() {
        let folder = std::env::temp_dir().join(format!("rsing-log-{}", std::process::id()));
        let mut log = SessionLog::default();
        assert!(!folder.exists());
        log.write(folder.clone(), "one".into());
        log.write("another folder".into(), "two".into());
        let read = || {
            let file = std::fs::read_dir(&folder).ok()?.next()?.ok()?;
            std::fs::read_to_string(file.path()).ok()
        };
        for _ in 0..1000 {
            if read().is_some_and(|text| text == "one\ntwo\n") {
                std::fs::remove_dir_all(&folder).unwrap();
                assert_eq!(log.poll(), None);
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the lines are missing");
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_reported_once() {
        let file = std::env::temp_dir().join(format!("rsing-log-file-{}", std::process::id()));
        std::fs::write(&file, "").unwrap();
        let mut log = SessionLog::default();
        log.write(file.join("below a file"), "one".into());
        log.write(file.clone(), "two".into());
        let failure = (0..1000).find_map(|_| {
            std::thread::sleep(std::time::Duration::from_millis(5));
            log.poll()
        });
        assert!(failure.is_some());
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(log.poll(), None);
        std::fs::remove_file(file).unwrap();
    }
}
