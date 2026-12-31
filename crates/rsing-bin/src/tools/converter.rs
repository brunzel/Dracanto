//! The page that makes songs from MIDI files: files are read and written on a
//! thread, and the tones have an output of their own.

use super::*;
use rsing_audio::{Audition, DecodedAudio, Take, Tone};
use rsing_format::midi::{Conversion, MidiFile, MAX_MIDI_BYTES};
use rsing_library::SongIndexEntry;
use rsing_platform::folders;
use rsing_ui::converter::{midi_error, Converter, Effect, Entry, Input, Notice, Target};
use std::io::{Read as _, Write as _};
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

/// Files that can be the recording of a song.
const AUDIO: [&str; 8] = ["mp3", "ogg", "m4a", "flac", "wav", "opus", "aac", "webm"];

enum Job {
    Folder(PathBuf),
    File(PathBuf),
    Save(Box<Order>),
}

/// A chart to write beside its MIDI file.
struct Order {
    midi: PathBuf,
    title: String,
    artist: String,
    chart: Conversion,
    /// The song folders.
    library: Vec<PathBuf>,
    /// The song list shows all charts of a folder.
    every_version: bool,
}

struct Saved {
    path: PathBuf,
    /// The file that the chart names as its recording, and whether it exists.
    audio: String,
    found: bool,
    /// For the song list, if the chart is in the library.
    song: Option<SongIndexEntry>,
    /// The only solo chart of the folder that the next scan lists, if there are
    /// more now.
    chosen: Option<String>,
}

enum Answer {
    Folder(PathBuf, Option<Vec<Entry>>),
    File(PathBuf, Result<MidiFile, String>),
    Saved(Box<Result<Saved, String>>),
}

pub struct Session {
    pub ui: Converter,
    jobs: Sender<Job>,
    answers: Receiver<Answer>,
    saving: bool,
    clock: Arc<SongClock>,
    /// Opened with the first tones.
    sound: Option<Audition>,
    /// The screen from which the page was opened.
    parent: AppState,
}

impl Session {
    fn new(ui: Converter, parent: AppState) -> Self {
        let (jobs, todo) = channel();
        let (done, answers) = channel();
        let work = move || {
            for job in todo {
                if done.send(answer(job)).is_err() {
                    break;
                }
            }
        };
        let thread = std::thread::Builder::new().name("rsing-midi".into());
        // Without the thread nothing answers, and `poll` leaves the page.
        let _ = thread.spawn(work);
        Self {
            ui,
            jobs,
            answers,
            saving: false,
            clock: Arc::new(SongClock::new()),
            sound: None,
            parent,
        }
    }

    fn silence(&mut self) {
        self.ui.silent();
        if let Some(sound) = &mut self.sound {
            sound.stop();
        }
    }
}

fn answer(job: Job) -> Answer {
    match job {
        Job::Folder(folder) => {
            let entries = read_folder(&folder);
            Answer::Folder(folder, entries)
        }
        Job::File(path) => {
            let file = read_midi(&path);
            Answer::File(path, file)
        }
        Job::Save(order) => Answer::Saved(Box::new(save(&order))),
    }
}

/// The folders of the user and the disks.
fn places() -> Vec<Entry> {
    let places = rsing_platform::places::places().into_iter();
    let entry = |(_, path): (_, PathBuf)| Entry {
        name: rsing_platform::config::display_path(&path),
        path,
        folder: true,
    };
    places.map(entry).collect()
}

/// What is in a folder; an empty path stands for the places to begin at.
fn read_folder(folder: &Path) -> Option<Vec<Entry>> {
    if folder.as_os_str().is_empty() {
        return Some(places());
    }
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    let entry = |entry: std::fs::DirEntry| Entry {
        name: entry.file_name().to_string_lossy().into_owned(),
        // A link counts as what it leads to.
        folder: entry.path().is_dir(),
        path: entry.path(),
    };
    let wanted = |entry: &Entry| entry.folder || rsing_ui::converter::is_midi(&entry.path);
    Some(entries.map(entry).filter(wanted).collect())
}

fn read_midi(path: &Path) -> Result<MidiFile, String> {
    let read = || {
        let mut bytes = Vec::new();
        // One byte more, so that a file that is too large is known as such.
        let limit = MAX_MIDI_BYTES as u64 + 1;
        std::fs::File::open(path)?
            .take(limit)
            .read_to_end(&mut bytes)?;
        Ok(bytes)
    };
    let bytes = read().map_err(|error: std::io::Error| {
        let args = [("reason", error.to_string())];
        message("The file cannot be read: {reason}", &args)
    })?;
    MidiFile::parse(&bytes).map_err(|error| tr(midi_error(error)).to_string())
}

/// The recording beside the MIDI file, or the name that it should get. One that
/// is called exactly like it comes first, then what the game finds for a tag.
fn recording(midi: &Path) -> (String, bool) {
    let folder = midi.parent().unwrap_or(Path::new("."));
    let name = |extension: &str| {
        let path = midi.with_extension(extension);
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        name.into_owned()
    };
    let mut names = AUDIO.into_iter().map(name);
    let exact = names.find(|name| folder.join(name).is_file());
    let similar = |extension| rsing_library::resolve_name(folder, Some(&name(extension)));
    match exact.or_else(|| AUDIO.into_iter().find_map(similar)) {
        Some(found) => (found, true),
        None => (name(AUDIO[0]), false),
    }
}

/// Nothing that exists is replaced: there may be a song already.
fn save(order: &Order) -> Result<Saved, String> {
    let folder = order.midi.parent().unwrap_or(Path::new("."));
    let stem = order.midi.file_stem().unwrap_or_default().to_string_lossy();
    let (audio, found) = recording(&order.midi);
    let bytes = order.chart.chart(&order.title, &order.artist, &audio);
    let path = folders::free_path(folder, &stem, "txt");
    let write = || {
        let mut options = std::fs::OpenOptions::new();
        let mut file = options.write(true).create_new(true).open(&path)?;
        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        if written.is_err() {
            // Half a chart would only be found again as a damaged one.
            let _ = std::fs::remove_file(&path);
        }
        written
    };
    write().map_err(|error| {
        let args = [("reason", error.to_string())];
        message("The song could not be saved: {reason}", &args)
    })?;
    let song = library_song(&order.library, &path);
    let chosen = || {
        let chosen = rsing_library::chosen_of_its_kind(&path)?;
        Some(chosen.file_name()?.to_string_lossy().into_owned())
    };
    let one_of_them = song.is_some() && !order.every_version;
    let chosen = one_of_them.then(chosen).flatten();
    Ok(Saved {
        path,
        audio,
        found,
        song,
        chosen,
    })
}

/// The new chart as a scan would find it, if it is in one of the song folders.
/// They can be relative or links, a dropped file is named in full. A folder that
/// contains another one counts, as in the scan.
fn library_song(roots: &[PathBuf], chart: &Path) -> Option<SongIndexEntry> {
    let absolute = |path: &Path| std::path::absolute(path).unwrap_or_else(|_| path.into());
    let forms: [fn(&Path) -> PathBuf; 2] = [absolute, rsing_library::real_path];
    let (root, chart) = forms.iter().find_map(|form| {
        let chart = form(chart);
        let named = roots.iter().filter(|root| !root.as_os_str().is_empty());
        let inside = named.filter_map(|root| {
            let rest = chart.strip_prefix(form(root)).ok()?;
            Some((root, rest.to_path_buf()))
        });
        let (root, rest) = inside.max_by_key(|(_, rest)| rest.components().count())?;
        Some((root, root.join(rest)))
    })?;
    rsing_library::read_new_song(root, &chart).ok()
}

/// What a save has to say.
fn report(saved: &Saved) -> Notice {
    if let Some(file) = &saved.chosen {
        // Alone, because the line has no room for the path as well.
        let text = "The folder has more than one solo song now. From the next start on, the song list shows only {file} of them.";
        return Notice {
            text: message(text, &[("file", file.clone())]),
            bad: true,
        };
    }
    let file = saved.path.display().to_string();
    let args = [("path", file), ("audio", saved.audio.clone())];
    let text = if !saved.found {
        "Saved: {path}. The song still needs its recording as {audio} in the same folder."
    } else if saved.song.is_some() {
        "Saved: {path}. The song is in the song list now."
    } else {
        "Saved: {path}. The song list shows it once its folder is in your song folder."
    };
    Notice {
        text: message(text, &args),
        bad: false,
    }
}

impl App {
    /// Open the page. Without a file it shows the folder of the selected song.
    /// Only the menus and the song list lead there.
    pub(crate) fn open_midi_converter(&mut self, file: Option<PathBuf>) {
        let from = self.game.state;
        let parent = match from {
            // Another file was dropped on the page. It leads back to the same screen.
            AppState::Converter => match self.tools.converter.take() {
                Some(mut old) => {
                    old.silence();
                    old.parent
                }
                None => AppState::SongSelect,
            },
            state if state.is_menu() => from,
            AppState::SongSelect if !self.medley.enabled => from,
            _ => return,
        };
        if from == AppState::SongSelect {
            self.remember_song();
            self.browsing.held.stop();
        }
        let (ui, effect) = match file {
            Some(file) => Converter::with_file(file),
            None => {
                let selected = self.song_select.selected(&self.game.library);
                let song = selected.and_then(|i| self.game.library.get(i));
                let folder = song.map_or(&self.library_root, |song| &song.folder);
                // A path from the root can be followed upwards.
                let whole = std::path::absolute(folder).unwrap_or_else(|_| folder.clone());
                Converter::in_folder(whole)
            }
        };
        if self.settings.singing.editor_piano {
            rsing_audio::prepare_piano();
        }
        self.tools.converter = Some(Session::new(ui, parent));
        self.game.state = AppState::Converter;
        self.converter_effect(effect);
    }

    fn close_converter(&mut self) {
        let parent = match self.tools.converter.take() {
            Some(mut session) => {
                session.silence();
                session.parent
            }
            None => AppState::SongSelect,
        };
        self.ui_motion.back = true;
        self.game.state = parent;
    }

    pub(crate) fn converter_key(&mut self, key: KeyCode, typed: Option<char>) {
        let input = match key {
            KeyCode::ArrowUp => Input::Up,
            KeyCode::ArrowDown => Input::Down,
            KeyCode::ArrowLeft => Input::Left,
            KeyCode::ArrowRight => Input::Right,
            KeyCode::PageUp => Input::PageUp,
            KeyCode::PageDown => Input::PageDown,
            KeyCode::Home => Input::First,
            KeyCode::End => Input::Last,
            KeyCode::Enter | KeyCode::NumpadEnter => Input::Enter,
            KeyCode::Tab if self.modifiers.shift_key() => Input::Left,
            KeyCode::Tab => Input::Right,
            KeyCode::Backspace => Input::Backspace,
            KeyCode::Escape => Input::Escape,
            _ => match typed.filter(|letter| !letter.is_control()) {
                Some(letter) => Input::Letter(letter),
                None => return,
            },
        };
        let Some(session) = &mut self.tools.converter else {
            return self.close_converter();
        };
        let effect = session.ui.input(input);
        self.converter_effect(effect);
    }

    pub(crate) fn converter_target(&mut self, target: Target) {
        if let Some(session) = &mut self.tools.converter {
            let effect = session.ui.target(target);
            self.converter_effect(effect);
        }
    }

    pub(crate) fn converter_wheel(&mut self, steps: i32) {
        if let Some(session) = &mut self.tools.converter {
            session.ui.wheel(steps);
        }
    }

    fn converter_effect(&mut self, effect: Effect) {
        self.pointer.cancel();
        self.hit_screen = None;
        let library = self.song_roots();
        let every_version = self.settings.every_version;
        let piano = self.settings.singing.editor_piano;
        let Some(session) = &mut self.tools.converter else {
            return;
        };
        match effect {
            Effect::None => {}
            Effect::Leave => return self.close_converter(),
            Effect::ReadFolder(folder) => {
                let _ = session.jobs.send(Job::Folder(folder));
            }
            Effect::ReadFile(path) => {
                let _ = session.jobs.send(Job::File(path));
            }
            Effect::Play(tones) => {
                let sound = session.sound.get_or_insert_with(|| {
                    let no_song = Arc::new(DecodedAudio::silent(2, 0));
                    #[cfg(not(test))]
                    let audition = Audition::new(no_song, session.clock.clone());
                    #[cfg(test)]
                    let audition =
                        rsing_audio::Bench::default().audition(no_song, session.clock.clone());
                    audition
                });
                sound.set_piano(piano);
                sound.play(take(&tones));
            }
            Effect::Stop => session.silence(),
            Effect::Save if session.saving => {}
            Effect::Save => {
                if let Some((midi, title, artist, chart)) = session.ui.chart() {
                    if title.trim().is_empty() || artist.trim().is_empty() {
                        // No scan would list it.
                        session.ui.notice = Some(Notice {
                            text: tr("A song needs an artist and a title.").to_string(),
                            bad: true,
                        });
                    } else {
                        let order = Order {
                            midi: midi.to_path_buf(),
                            title: title.to_string(),
                            artist: artist.to_string(),
                            chart: chart.clone(),
                            library,
                            every_version,
                        };
                        session.saving = session.jobs.send(Job::Save(Box::new(order))).is_ok();
                    }
                }
            }
        }
        // Whoever leaves the parts does not hear them any more.
        if !session.ui.plays() {
            session.silence();
        }
    }

    pub(super) fn poll_converter(&mut self) {
        let Some(session) = &mut self.tools.converter else {
            return;
        };
        if self.game.state != AppState::Converter {
            // Closing the window leads out of every page.
            session.silence();
            self.tools.converter = None;
            return;
        }
        if let Some(sound) = &mut session.sound {
            sound.rest();
            let runs = sound.is_playing() || (!sound.finished() && sound.recover());
            if session.ui.plays() && !runs {
                if !sound.finished() {
                    let text = "There is no sound output. Check your loudspeakers or headphones.";
                    session.ui.notice = Some(Notice {
                        text: tr(text).to_string(),
                        bad: true,
                    });
                }
                session.silence();
            }
        }
        let answer = match session.answers.try_recv() {
            Ok(answer) => answer,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                eprintln!("[rsing] MIDI: the thread has ended");
                return self.close_converter();
            }
        };
        match answer {
            Answer::Folder(folder, entries) => session.ui.show_folder(&folder, entries),
            Answer::File(path, file) => {
                let effect = session.ui.show_file(&path, file);
                self.converter_effect(effect);
            }
            Answer::Saved(saved) => {
                session.saving = false;
                match *saved {
                    Ok(saved) => {
                        session.ui.notice = Some(report(&saved));
                        self.add_song(saved.song);
                    }
                    Err(text) => session.ui.notice = Some(Notice { text, bad: true }),
                }
            }
        }
        self.pointer.cancel();
        self.hit_screen = None;
    }

    /// Put a new song behind the others, so that every index stays valid, and
    /// select it.
    fn add_song(&mut self, song: Option<SongIndexEntry>) {
        let Some(song) = song else { return };
        self.settings.last_song = song.facts.key.clone();
        self.settings.last_category = String::new();
        if self.library_reading.is_some() {
            // It may have passed the folder already.
            self.save_settings();
            self.song_select.placed = false;
            return self.read_library_again();
        }
        self.game.library.push(song);
        if self.statistics.imported.without_song > 0 {
            self.connect_imports();
        }
        self.song_select = self.song_select.for_library(&self.game.library);
        self.browsing.open_again();
        self.save_settings();
    }
}

/// From the first tone on: nobody wants to wait for a long prelude.
fn take(tones: &[[f64; 3]]) -> Take {
    let first = tones.iter().map(|tone| tone[0]).fold(f64::MAX, f64::min);
    let last = tones.iter().map(|tone| tone[1]).fold(f64::MIN, f64::max);
    let tone = |&[start_ms, end_ms, midi]: &[f64; 3]| Tone {
        start_ms,
        end_ms,
        midi,
    };
    Take {
        from_ms: first - 50.0,
        until_ms: last + 100.0,
        song: false,
        tones: tones.iter().map(tone).collect(),
        ..Take::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One track with three syllables.
    fn midi() -> Vec<u8> {
        let mut track = Vec::new();
        for (i, syllable) in [b"la ", b"lo ", b"lu "].iter().enumerate() {
            track.extend([0, 0xFF, 0x05, 3]);
            track.extend(*syllable);
            track.extend([0, 0x90, 60 + i as u8, 90, 96, 0x80, 60 + i as u8, 0]);
        }
        track.extend([0, 0xFF, 0x2F, 0]);
        let mut file = b"MThd\0\0\0\x06\0\0\0\x01\0\x60MTrk".to_vec();
        file.extend((track.len() as u32).to_be_bytes());
        file.extend(track);
        file
    }

    struct Home(PathBuf);

    impl Home {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("rsing-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("Band - Song")).unwrap();
            Self(folder)
        }

        fn file(&self, name: &str) -> PathBuf {
            self.0.join("Band - Song").join(name)
        }
    }

    impl Drop for Home {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn app(home: &Home) -> App {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        app.library_root = home.0.clone();
        app.game.state = AppState::MainMenu;
        app
    }

    /// Poll until something is there.
    fn wait(app: &mut App, done: impl Fn(&App) -> bool) {
        for _ in 0..1000 {
            app.poll_tools();
            if done(app) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("the worker does not answer");
    }

    fn ui(app: &App) -> &Converter {
        &app.tools.converter.as_ref().unwrap().ui
    }

    #[test]
    fn a_controller_edits_the_title_and_saves_the_midi_chart() {
        use crate::gamepad::tests::{press, KeysAgain};
        use rsing_platform::gamepad::Button::*;
        let _reset = KeysAgain;
        let home = Home::new("controller-midi");
        let file = home.file("Band - Song.mid");
        std::fs::write(&file, midi()).unwrap();
        let mut app = app(&home);
        app.dropped(file);
        wait(&mut app, |app| ui(app).chart().is_some());
        for button in [LeftShoulder, Left, Right, South] {
            press(&mut app, button);
        }
        assert_eq!(app.letters_text(), "Song");
        for button in [West, Start] {
            press(&mut app, button);
        }
        assert_eq!(ui(&app).typing_text(), Some("Son"));
        // The title and Save are both in the second column.
        for button in [RightShoulder, South] {
            press(&mut app, button);
        }
        wait(&mut app, |app| ui(app).notice.is_some());
        let saved = std::fs::read(home.file("Band - Song.txt")).unwrap();
        assert_eq!(rsing_format::parse_song_bytes(&saved).metadata.title, "Son");
        press(&mut app, East);
        assert!(ui(&app).chart().is_none());
        press(&mut app, West);
        assert_eq!(app.game.state, AppState::Converter);
        press(&mut app, East);
        assert_eq!(app.game.state, AppState::MainMenu);
    }

    #[test]
    fn a_dropped_file_becomes_a_song_and_never_replaces_one() {
        let home = Home::new("midi");
        let file = home.file("Band - Song.mid");
        std::fs::write(&file, midi()).unwrap();
        let mut app = app(&home);
        app.dropped(file.clone());
        assert_eq!(app.game.state, AppState::Converter);
        wait(&mut app, |app| ui(app).chart().is_some());
        app.converter_target(Target::Save);
        wait(&mut app, |app| ui(app).notice.is_some());
        let first = std::fs::read(home.file("Band - Song.txt")).unwrap();
        let song = rsing_format::parse_song_bytes(&first);
        assert_eq!(song.metadata.title, "Song");
        assert_eq!(song.metadata.artist, "Band");
        assert!(app.game.library.is_empty(), "it has no recording yet");
        // With a recording it is a song, and the first chart stays as it is.
        std::fs::write(home.file("Band - Song.ogg"), "sound").unwrap();
        app.tools.converter.as_mut().unwrap().ui.notice = None;
        app.converter_target(Target::Save);
        wait(&mut app, |app| ui(app).notice.is_some());
        assert_eq!(std::fs::read(home.file("Band - Song.txt")).unwrap(), first);
        assert!(home.file("Band - Song (2).txt").is_file());
        assert_eq!(app.game.library.len(), 1);
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::MainMenu);
        assert!(app.tools.converter.is_none());
        // It leads back to the page that it was dropped on.
        app.game.state = AppState::PartyMenu;
        app.dropped(file);
        assert_eq!(app.game.state, AppState::Converter);
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::PartyMenu);
    }

    /// Save the chart on the page and wait for the answer.
    fn save_and_wait(app: &mut App) -> Notice {
        app.tools.converter.as_mut().unwrap().ui.notice = None;
        app.converter_target(Target::Save);
        wait(app, |app| ui(app).notice.is_some());
        ui(app).notice.clone().unwrap()
    }

    #[test]
    fn a_second_chart_in_the_folder_is_announced_as_one_of_them() {
        for every_version in [false, true] {
            let home = Home::new(&format!("midi-twice-{every_version}"));
            let file = home.file("Band - Song.mid");
            std::fs::write(&file, midi()).unwrap();
            std::fs::write(home.file("Band - Song.ogg"), "sound").unwrap();
            let mut app = app(&home);
            app.settings.every_version = every_version;
            app.dropped(file);
            wait(&mut app, |app| ui(app).chart().is_some());
            assert!(!save_and_wait(&mut app).bad);
            let second = save_and_wait(&mut app);
            assert!(home.file("Band - Song (2).txt").is_file());
            assert_eq!(second.bad, !every_version);
            if every_version {
                assert!(second.text.contains("Band - Song (2).txt"));
            } else {
                // The one that a scan would take, which has the name of the folder.
                assert!(second.text.contains("shows only Band - Song.txt"));
            }
        }
    }

    #[test]
    fn a_song_without_artist_or_title_is_not_saved() {
        let home = Home::new("midi-nameless");
        let file = home.file("song.mid");
        std::fs::write(&file, midi()).unwrap();
        std::fs::write(home.file("song.ogg"), "sound").unwrap();
        let mut app = app(&home);
        app.dropped(file);
        wait(&mut app, |app| ui(app).chart().is_some());
        let notice = save_and_wait(&mut app);
        assert!(notice.bad);
        assert_eq!(notice.text, "A song needs an artist and a title.");
        assert!(!home.file("song.txt").exists());

        app.converter_target(Target::Artist);
        app.key_down(KeyCode::KeyA, Some('A'));
        assert!(!save_and_wait(&mut app).bad);
        assert!(home.file("song.txt").is_file());
        assert_eq!(app.game.library.len(), 1);
        assert_eq!(app.game.library[0].artist, "A");
    }

    #[test]
    fn a_recording_is_found_as_the_game_finds_it() {
        let home = Home::new("midi-recording");
        let file = home.file("Bänd - Song.mid");
        std::fs::write(&file, midi()).unwrap();
        assert_eq!(recording(&file), ("Bänd - Song.mp3".into(), false));
        // The accent makes them different names on every system, as upper case
        // does on Linux.
        std::fs::write(home.file("BAND - Song.OGG"), "sound").unwrap();
        assert_eq!(recording(&file), ("BAND - Song.OGG".into(), true));
        let mut app = app(&home);
        app.dropped(file);
        wait(&mut app, |app| ui(app).chart().is_some());
        assert!(!save_and_wait(&mut app).bad);
        assert_eq!(app.game.library.len(), 1);
    }

    #[test]
    fn a_recording_with_the_same_name_comes_before_a_similar_one() {
        let home = Home::new("midi-similar");
        let file = home.file("Bänd - Song.mid");
        std::fs::write(home.file("Band - Song.mp3"), "another song").unwrap();
        std::fs::write(home.file("Bänd - Song.ogg"), "sound").unwrap();
        assert_eq!(recording(&file), ("Bänd - Song.ogg".into(), true));
    }

    #[test]
    fn a_folder_with_very_many_entries_is_listed_whole() {
        let home = Home::new("midi-many");
        let folder = home.0.join("Band - Song");
        for i in 0..5_001 {
            std::fs::write(folder.join(format!("{i}.mid")), "").unwrap();
        }
        assert_eq!(read_folder(&folder).unwrap().len(), 5_001);
    }

    #[test]
    fn a_second_file_leads_back_to_the_same_screen() {
        let home = Home::new("midi-second");
        let files = ["Band - One.mid", "Band - Two.mid"].map(|name| home.file(name));
        for file in &files {
            std::fs::write(file, midi()).unwrap();
        }
        std::fs::write(home.file("Band - One.ogg"), "sound").unwrap();
        let mut app = app(&home);
        app.settings.last_song = "before".into();
        for file in &files {
            app.dropped(file.clone());
            wait(&mut app, |app| ui(app).chart().is_some());
        }
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(
            app.game.state,
            AppState::MainMenu,
            "nobody has chosen singers"
        );
        assert_eq!(app.settings.last_song, "before");
        // The song that was just made stays the selected one.
        app.game.state = AppState::SongSelect;
        app.dropped(files[0].clone());
        wait(&mut app, |app| ui(app).chart().is_some());
        app.converter_target(Target::Save);
        wait(&mut app, |app| ui(app).notice.is_some());
        let made = app.game.library[0].facts.key.clone();
        app.settings.last_category = "kept".into();
        app.dropped(files[1].clone());
        assert_eq!(app.settings.last_song, made);
        assert_eq!(app.settings.last_category, "kept");
        wait(&mut app, |app| ui(app).chart().is_some());
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::SongSelect);
    }

    #[test]
    fn a_song_in_any_song_folder_gets_into_the_list() {
        let home = Home::new("midi-more");
        let more = home.0.join("more");
        let folder = more.join("Rock").join("Band - Song");
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("Band - Song.mid");
        std::fs::write(&file, midi()).unwrap();
        std::fs::write(folder.join("Band - Song.ogg"), "sound").unwrap();
        let mut app = app(&home);
        app.library_root = home.0.join("Band - Song");
        app.settings.song_folders = vec![more.to_str().unwrap().into()];
        app.dropped(file);
        wait(&mut app, |app| ui(app).chart().is_some());
        app.converter_target(Target::Save);
        wait(&mut app, |app| ui(app).notice.is_some());
        assert_eq!(app.game.library.len(), 1);
        assert_eq!(app.game.library[0].category, "Rock");

        // The outermost folder counts, and one can be named in another way.
        let chart = folder.join("Band - Song.txt");
        let category = |roots: &[PathBuf]| library_song(roots, &chart).map(|song| song.category);
        let roots = [folder.clone(), more.clone()];
        assert_eq!(category(&roots).as_deref(), Some("Rock"));
        let around = more.join("Rock").join("..");
        assert_eq!(category(&[around]).as_deref(), Some("Rock"));
        assert_eq!(
            category(&[home.0.join("Band - Song"), PathBuf::new()]),
            None
        );
    }

    #[test]
    fn a_song_that_is_saved_while_the_library_is_read_is_not_lost() {
        let home = Home::new("midi-reading");
        let file = home.file("Band - Song.mid");
        std::fs::write(&file, midi()).unwrap();
        std::fs::write(home.file("Band - Song.ogg"), "sound").unwrap();
        let mut app = app(&home);
        app.dropped(file);
        wait(&mut app, |app| ui(app).chart().is_some());
        // This reading has passed the folder and finds nothing there.
        let (sender, receiver) = channel();
        sender.send(Default::default()).unwrap();
        app.library_reading = Some(receiver);
        app.converter_target(Target::Save);
        wait(&mut app, |app| ui(app).notice.is_some());
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        for _ in 0..1000 {
            app.poll_library();
            if app.library_reading.is_none() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(app.game.library.len(), 1);
        assert_eq!(app.settings.last_song, app.game.library[0].facts.key);
    }

    #[test]
    fn a_file_that_is_no_midi_file_leads_back_to_its_folder() {
        let home = Home::new("no-midi");
        let file = home.file("wrong.mid");
        std::fs::write(&file, "nothing").unwrap();
        let mut app = app(&home);
        app.open_midi_converter(Some(file));
        wait(&mut app, |app| ui(app).notice.is_some());
        assert!(ui(&app).notice.as_ref().unwrap().bad);
        assert!(ui(&app).chart().is_none());
        assert_eq!(app.game.state, AppState::Converter);
    }

    #[test]
    fn a_folder_is_listed_without_what_does_not_belong_there() {
        let home = Home::new("midi-list");
        for name in ["b.mid", "a.kar", "song.txt"] {
            std::fs::write(home.file(name), "").unwrap();
        }
        let entries = read_folder(&home.0.join("Band - Song")).unwrap();
        let names: Vec<_> = rsing_ui::converter::listed(entries)
            .into_iter()
            .map(|entry| entry.name)
            .collect();
        assert_eq!(names, ["a.kar", "b.mid"]);
        assert!(read_folder(&home.0.join("missing")).is_none());
        let places = read_folder(Path::new("")).unwrap();
        assert!(places
            .iter()
            .all(|place| place.folder && place.path.is_dir()));
        assert!(!rsing_ui::converter::listed(places).is_empty());
    }

    #[test]
    fn a_take_begins_with_its_first_tone() {
        let take = take(&[[9000.0, 9500.0, 60.0], [8000.0, 8200.0, 62.0]]);
        assert_eq!((take.from_ms, take.until_ms), (7950.0, 9600.0));
        assert_eq!(take.tones.len(), 2);
        assert!(!take.song);
    }
}
