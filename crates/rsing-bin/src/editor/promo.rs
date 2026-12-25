//! The film about the song editor and duets: the whole program in real time,
//! used with its own keys. `promo/make_film.sh` runs this; the camera is the one
//! of `promo_film`.
//!
//! The song of the film is "Two Lanterns High". Each line lasts four seconds, and
//! what the editor and the stage play of it is filmed at that second of the film.
//! The song is much too quiet to be heard. What the editor adds to it, such as
//! the clicks on the notes, is recorded and becomes a part of the sound.

use super::*;
use crate::promo_film::{
    program, sing_with, smooth, song_ms, tone, voice, Film, Line, Look, Props, FPS, LEVELS,
    MADE_WITH_AI, NAMES, RATE,
};
use rsing_audio::Bench;
use rsing_format::{ChartDoc, Part};
use rsing_library::Language;
use rsing_render::TEXT;
use rsing_ui::editor::layout::{EditorLayout, Staff};
use rsing_ui::editor::{Chord, Cursor};
use rsing_ui::mascot::{Antic, Visit};
use winit::event::MouseButton;

/// Large enough for a camera that goes near.
const SIZE: [u32; 2] = [2880, 1620];
const SONG: &str = "Two Lanterns High";

/// The same in English and in German.
type Said = (&'static str, &'static str);

/// What the author does.
enum Act {
    /// Press the keys of a command. The film says what it does.
    Do(Edit, Said),
    /// Press another key.
    Press(&'static str, Said),
    /// Type a letter into a syllable.
    Write(char),
}

/// Take a part of a note with the mouse and move it, in beats and semitones.
struct Pull {
    /// The button goes down then, for so many seconds.
    at: f64,
    lasts: f64,
    place: Place,
    grip: Grip,
    way: [f32; 2],
}

/// Who uses the program in the film.
struct Author {
    said: fn(Said) -> &'static str,
    /// Sorted by the second of the film.
    acts: VecDeque<(f64, Act)>,
    pulls: VecDeque<Pull>,
    /// The way of the pointer to the next note or with it.
    way: Option<[[f32; 2]; 2]>,
    /// Where the pointer rests.
    pointer: [f32; 2],
    /// The stream of the loudspeaker, and up to which sample it is in the sound of
    /// the film.
    heard: (usize, usize),
    /// When the microphone delivered its last block, in seconds of the film.
    sung: f64,
    /// The finished chart: this is what the author sings, whatever the draft says.
    score: ChartDoc,
}

impl Author {
    fn new(language: Language, score: ChartDoc) -> Self {
        let german = language == Language::German;
        let said: fn(Said) -> &'static str = if german { |s| s.1 } else { |s| s.0 };
        Self {
            said,
            acts: VecDeque::new(),
            pulls: VecDeque::new(),
            way: None,
            pointer: [0.80 * SIZE[0] as f32, 0.62 * SIZE[1] as f32],
            heard: (usize::MAX, 0),
            sung: 0.0,
            score,
        }
    }

    /// Film until this second, with these things to do.
    fn film(&mut self, film: &mut Film, until: f64, acts: Vec<(f64, Act)>) {
        self.acts.extend(acts);
        film.act(until, |app, props, now| {
            while self.acts.front().is_some_and(|(at, _)| *at <= now + 1e-6) {
                let (_, act) = self.acts.pop_front().expect("just seen");
                self.do_it(app, props, now, act);
            }
            self.pull(app, props, now);
            self.sing(app, now);
            self.listen(app, props, now);
        });
    }

    fn do_it(&self, app: &mut App, props: &mut Props, now: f64, act: Act) {
        let (shortcut, typed, does) = match act {
            Act::Do(command, does) => {
                let shortcut = app.editor_setup.keymap.chords(command)[0];
                (shortcut, None, does)
            }
            Act::Press(chord, does) => {
                let chord: Chord = chord.parse().expect("a key");
                (chord.into(), None, does)
            }
            Act::Write(letter) => {
                let chord: Chord = letter.to_uppercase().to_string().parse().expect("a letter");
                (chord.into(), Some(letter), ("", ""))
            }
        };
        let labels = &app.editor_setup.labels;
        let caps = shortcut.caps(|key| labels.of(key), keys::has_command());
        props.press(caps, (self.said)(does), now);
        press(app, shortcut, typed);
    }

    fn pull(&mut self, app: &mut App, props: &mut Props, now: f64) {
        /// Seconds for the way to a note.
        const REACH: f64 = 0.5;
        let Some(next) = self.pulls.front() else {
            return;
        };
        let size = SIZE.map(|side| side as f32);
        let start = next.at - REACH;
        if now < start {
            return show_pointer(app, props, self.pointer, false);
        }
        let down = now >= next.at;
        let begins = down && self.way.is_none_or(|[_, to]| to != self.pointer);
        let [from, to] = *self.way.get_or_insert_with(|| {
            let size = (size[0], size[1]);
            let note = drag::grip_point(open_song(app), size, next.place, next.grip);
            [self.pointer, note.expect("a note on the screen")]
        });
        if !down {
            let part = smooth((now - start) / REACH);
            let point = std::array::from_fn(|i| from[i] + (to[i] - from[i]) * part);
            return show_pointer(app, props, point, false);
        }
        if begins {
            // From here on the pointer counts from the note.
            self.pointer = to;
            show_pointer(app, props, to, false);
            app.mouse_button(MouseButton::Left, true);
        }
        let [beat, semitone] = steps(open_song(app), next.place);
        let part = smooth((now - next.at) / next.lasts);
        let point = [
            to[0] + next.way[0] * beat * part,
            to[1] - next.way[1] * semitone * part,
        ];
        show_pointer(app, props, point, true);
        if now >= next.at + next.lasts {
            app.mouse_button(MouseButton::Left, false);
            show_pointer(app, props, point, false);
            self.pointer = point;
            self.way = None;
            self.pulls.pop_front();
        }
    }

    /// Sing along while the editor records.
    fn sing(&mut self, app: &mut App, now: f64) {
        let block = microphones::BLOCK_SIZE as f64 / microphones::SAMPLE_RATE as f64;
        if (0.0..block).contains(&(now - self.sung)) {
            return;
        }
        self.sung = now;
        let delay = app.settings.mic_delay_ms as f64;
        let Some(session) = &mut app.editor else {
            return;
        };
        let at_ms = session.sound.position_ms() - delay;
        let sings = session
            .editor()
            .is_some_and(|editor| editor.playing().is_some());
        let pitch = if sings {
            sung(&self.score, at_ms)
        } else {
            None
        };
        session.singer.mic.block = match pitch {
            Some(pitch) => tone(pitch),
            None => vec![0.0; microphones::BLOCK_SIZE],
        };
    }

    /// Let the loudspeaker of the editor play until the next picture.
    fn listen(&mut self, app: &App, props: &mut Props, now: f64) {
        let Some(stream) = open_stream(&app.editor_setup.bench) else {
            return;
        };
        let sample = |second: f64| (second * RATE as f64).round() as usize;
        // A picture that took too long must not hold up the sound.
        let (heard, before) = self.heard;
        let from = if heard == stream { before } else { sample(now) };
        let until = sample(now + 1.0 / FPS);
        if from < until {
            let bench = &app.editor_setup.bench;
            let sound = bench.render(stream, until - from, RATE as u32, 2);
            props.add(from as f64 / RATE as f64, sound.into_iter());
            self.heard = (stream, until);
        }
    }
}

/// Press and release keys, as the window reports them.
fn press(app: &mut App, shortcut: Shortcut, typed: Option<char>) {
    let Chord {
        key,
        shift,
        ctrl,
        alt,
    } = shortcut.chord;
    let code = keys::code_of(key).expect("a key of the keyboard");
    let mut held = ModifiersState::empty();
    held.set(ModifiersState::SHIFT, shift);
    held.set(ModifiersState::CONTROL, ctrl);
    held.set(ModifiersState::ALT, alt);
    app.modifiers = held;
    app.keyboard(code, typed);
    app.key_up(code);
    app.modifiers = ModifiersState::empty();
}

/// The same between two shots.
fn command(film: &mut Film, command: Edit, times: usize) {
    for _ in 0..times {
        let shortcut = film.app.editor_setup.keymap.chords(command)[0];
        press(&mut film.app, shortcut, None);
    }
    film.wait_ms(50);
}

fn show_pointer(app: &mut App, props: &mut Props, point: [f32; 2], down: bool) {
    app.mouse_move(point);
    let part = std::array::from_fn(|i| point[i] / SIZE[i] as f32);
    props.pointer = Some((part, down));
}

/// Width of a beat and height of a semitone in the line of this note.
fn steps(editor: &Editor, place: Place) -> [f32; 2] {
    let doc = editor.doc();
    let layout = EditorLayout::new(SIZE[0] as f32, SIZE[1] as f32, doc.is_duet());
    let field = layout.voices().nth(place.voice).expect("the voice").staff;
    let staff = Staff::new(
        &doc.voices[place.voice].lines[place.cursor.line],
        field,
        layout.scale,
    );
    [staff.beat(), staff.semitone()]
}

/// What a person sings of the chart at this time of the song: from below to
/// each note, with a vibrato on the long ones, and an octave lower.
fn sung(doc: &ChartDoc, at_ms: f64) -> Option<f64> {
    let lines = doc.voices.iter().flat_map(|voice| &voice.lines);
    let ms = |beat: i64| rsing_format::timing::beat_to_ms(beat as f64, doc.bpm(), doc.gap_ms());
    let mut notes = lines.flat_map(|line| &line.notes);
    let note =
        notes.find(|note| (ms(note.start)..ms(note.start + note.length)).contains(&at_ms))?;
    let into = at_ms - ms(note.start);
    let rise = -1.4 * (-into / 45.0).exp();
    let vibrato = 0.35 * ((into - 300.0) / 300.0).clamp(0.0, 1.0);
    let sway = vibrato * (into / 1000.0 * 5.5 * std::f64::consts::TAU).sin();
    Some(f64::from(note.pitch) - 12.0 + rise + sway + 0.15)
}

/// The stream that was opened last, if it is still open.
fn open_stream(bench: &Bench) -> Option<usize> {
    let events = bench.events();
    let number = |event: &String, what: &str| event.strip_prefix(what)?.parse::<usize>().ok();
    let open = events
        .iter()
        .rev()
        .find_map(|event| number(event, "open "))?;
    let closed = events.contains(&format!("close {open}"));
    (!closed).then_some(open)
}

fn open_song(app: &App) -> &Editor {
    let session = app.editor.as_deref();
    session.and_then(Session::editor).expect("an open song")
}

fn go_to_first_line(film: &mut Film) {
    while open_song(&film.app).cursor(0).line > 0 {
        command(film, Edit::PreviousLine, 1);
    }
}

/// Mark the solo song or the duet in the song list.
fn choose(film: &mut Film, duet: bool) -> usize {
    film.app.game.state = AppState::SongSelect;
    let library = film.app.game.library.iter();
    let mut songs = library.enumerate();
    let song = songs.find(|(_, song)| song.title == SONG && song.facts.duet == duet);
    let (song, _) = song.expect("the song of the film");
    // The list is made when the screen is drawn for the first time.
    film.wait(|app| app.song_select.visible_indices().contains(&song));
    let app = &mut film.app;
    app.song_select.go_to_end(false);
    while app.song_select.selected(&app.game.library) != Some(song) {
        app.song_select.move_cursor(1, &app.game.library);
    }
    song
}

/// Wait until the editor can be used and heard.
fn await_editor(film: &mut Film) {
    film.wait(|app| {
        let session = app.editor.as_ref();
        let ready = session.is_some_and(|s| s.editor().is_some() && s.song.is_none());
        ready && open_stream(&app.editor_setup.bench).is_some()
    });
    film.wait_ms(300);
}

/// The program ends without a chance to save anything.
fn crash(film: &mut Film) {
    film.app.editor = None;
    film.app.game.state = AppState::SongSelect;
}

/// These singers sing the duet from its start; returns at that second.
fn sing(film: &mut Film, song: usize, singers: usize, second: f64) {
    let app = &mut film.app;
    let levels = LEVELS[..singers].iter().map(|level| level.to_string());
    app.settings.player_difficulties = levels.collect();
    let names = NAMES[..singers].iter().map(|name| name.to_string());
    app.game.confirm_players(names.collect());
    app.game.select_song(song);
    if second > 0.0 {
        film.wait(|app| song_ms(app) >= second * 1000.0);
    }
}

/// The same act again and again.
fn repeat(from: f64, every: f64, times: usize, command: Edit, does: Said) -> Vec<(f64, Act)> {
    let act = |i| (from + every * i as f64, Act::Do(command, does));
    (0..times).map(act).collect()
}

#[test]
#[ignore = "films for several minutes; run promo/make_film.sh"]
fn the_editor_and_duets_are_filmed() {
    let variable = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name}"));
    let language = Language::from_code(&variable("RSING_FILM_LANGUAGE"));
    let data = tempfile::tempdir().unwrap();
    let library = variable("RSING_FILM_LIBRARY");
    let mut app = program(library.as_ref(), language);
    app.editor_setup.recovery = Some(data.path().join("recovery"));
    // The keys of the most common keyboard, not of the one that is connected.
    app.editor_setup.labels.system = |_| None;
    keys::name_keys_as_on_windows();
    sing_with(voice);
    let mut film = Film::of(app, &variable("RSING_FILM_OUTPUT"), SIZE);
    film.margin = Some(160.0);
    let mut songs = film.app.game.library.iter();
    let finished = songs.find(|song| song.title == SONG && song.facts.duet);
    let finished = std::fs::read(&finished.expect("the finished duet").txt_path).unwrap();
    let mut author = Author::new(language, ChartDoc::parse(&finished).unwrap());
    let (staff, words) = ([0.44, 0.40], [0.5, 0.86]);
    use Act::{Do, Press, Write};

    // 0-4: what is new.
    film.wait_ms(1_500);
    film.cut(Look::Card);
    let line = |after, y, size, color, text: &str| Line {
        after,
        place: (Some(150.0), y),
        size,
        color,
        text: text.into(),
    };
    film.lines = vec![
        line(
            0.1,
            262.0,
            48.0,
            TEXT,
            film.said("New in Dracanto", "Neu in Dracanto"),
        ),
        line(
            0.5,
            340.0,
            150.0,
            TEXT,
            film.said("Song editor", "Song-Editor"),
        ),
        line(
            1.0,
            520.0,
            150.0,
            ACCENT,
            film.said("and duets", "und Duette"),
        ),
        line(
            1.5,
            930.0,
            34.0,
            TEXT,
            film.said(MADE_WITH_AI.0, MADE_WITH_AI.1),
        ),
    ];
    film.act(4.0, |app, _, now| visit(app, now, 1.0, Antic::Jump));

    // 4-12: a key opens the song, and more keys correct its first line.
    choose(&mut film, false);
    film.wait_ms(1_800);
    film.cut(Look::Framed);
    film.caption(
        "Fix the notes and words of your songs.",
        "Verbessere Noten und Text deiner Songs.",
    );
    let open = (5.5, Do(Edit::Open, ("open the editor", "Editor öffnen")));
    author.film(&mut film, 6.75, vec![open]);
    film.go(Look::Near(staff, 1.3));
    film.caption_with(
        "The same keys as in the CMD Mod.",
        "Dieselben Tasten wie im CMD Mod.",
        "UltraStar Deluxe Challenge, Medley & Duet Mod",
    );
    let next = ("next note", "nächste Note");
    let mut acts = repeat(7.0, 0.5, 3, Edit::NextNote, next);
    acts.extend(repeat(8.5, 0.5, 2, Edit::NoteUp, ("higher", "höher")));
    author.film(&mut film, 9.4, acts);
    film.go(Look::Near([0.66, 0.40], 1.3));
    let mut acts = repeat(9.5, 0.25, 3, Edit::NextNote, next);
    acts.extend(repeat(
        10.25,
        0.125,
        4,
        Edit::EndRight,
        ("longer", "länger"),
    ));
    acts.push((11.0, Do(Edit::Golden, ("golden note", "goldene Note"))));
    author.film(&mut film, 11.5, acts);

    // 12-20: listen to the third line, and correct a word in the fourth one.
    film.go(Look::Framed);
    film.caption(
        "The same workflow, all by keyboard.",
        "Derselbe Ablauf, ganz per Tastatur.",
    );
    let play = Do(Edit::PlayLineSong, ("play the line", "Zeile abspielen"));
    let down = || Do(Edit::NextLine, ("next line", "nächste Zeile"));
    let mut acts = repeat(
        11.5,
        0.25,
        2,
        Edit::NextLine,
        ("next line", "nächste Zeile"),
    );
    acts.extend([(12.0, play), (15.6, down())]);
    author.film(&mut film, 15.75, acts);
    film.go(Look::Near(words, 1.5));
    let mut acts = repeat(15.8, 0.1, 6, Edit::NextNote, next);
    acts.push((16.75, Do(Edit::EditText, ("text", "Text"))));
    acts.extend((0..3).map(|i| (17.1 + 0.12 * f64::from(i), Press("Backspace", ("", "")))));
    let letters = "know".chars().enumerate();
    acts.extend(letters.map(|(i, letter)| (17.6 + 0.14 * i as f64, Write(letter))));
    acts.push((18.35, Press("Enter", ("done", "fertig"))));
    acts.push((18.9, Do(Edit::Save, ("save", "speichern"))));
    acts.push((19.65, down()));
    author.film(&mut film, 19.7, acts);

    // 20-28: a voice for the fifth line and the video for the sixth one.
    film.go(Look::Near([0.5, 0.33], 1.22));
    film.caption(
        "Sing the notes, with the same keys.",
        "Noten einsingen, mit denselben Tasten.",
    );
    let record = Do(Edit::SingLine, ("record the voice", "Stimme aufnehmen"));
    // The last note is wrong and gets the pitch that is sung there.
    let take = Do(Edit::SingNote, ("use the sung pitch", "Tonhöhe übernehmen"));
    author.film(
        &mut film,
        23.9,
        vec![(20.0, record), (22.75, take), (23.85, down())],
    );
    film.go(Look::Near([0.72, 0.16], 1.45));
    film.caption(
        "Sync the video while it plays.",
        "Das Video läuft beim Anpassen mit.",
    );
    let video = Do(
        Edit::PlayVideoClicks,
        ("song, video and clicks", "Song, Video und Klicks"),
    );
    let mut acts = vec![(24.0, video)];
    acts.extend(repeat(
        25.0,
        0.5,
        3,
        Edit::VideoGapUpMore,
        ("VideoGap +100 ms", "VideoGap +100 ms"),
    ));
    acts.extend(repeat(
        26.5,
        0.25,
        3,
        Edit::VideoGapUp,
        ("VideoGap +10 ms", "VideoGap +10 ms"),
    ));
    author.film(&mut film, 28.0, acts);

    // 28-32: what the second half of the editor is about. The clicks go on.
    film.go(Look::Veiled);
    film.hush();
    let middle = |after, y, size, color, text: &str| Line {
        place: (None, y),
        ..line(after, y, size, color, text)
    };
    let into = 28.0 - film.shot_second();
    film.lines = vec![
        middle(
            into,
            330.0,
            84.0,
            TEXT,
            film.said("And under the hood", "Und technisch"),
        ),
        middle(
            into + 0.25,
            440.0,
            150.0,
            ACCENT,
            film.said("a whole new level.", "eine neue Stufe."),
        ),
        middle(
            into + 0.5,
            690.0,
            44.0,
            TEXT,
            film.said(
                "Built from scratch in Rust · clicks exactly on the note",
                "Von Grund auf neu in Rust · Klicks exakt auf der Note",
            ),
        ),
    ];
    author.film(&mut film, 32.0, vec![]);

    // 32-38: the mouse, and all steps back and forth.
    go_to_first_line(&mut film);
    film.wait_ms(300);
    film.cut(Look::Framed);
    film.caption("Drag notes with the mouse.", "Noten mit der Maus ziehen.");
    let last = open_song(&film.app).doc().voices[0].lines[0].notes.len() - 1;
    let place = |note| Place {
        voice: 0,
        cursor: Cursor { line: 0, note },
    };
    author.pulls = VecDeque::from([
        Pull {
            at: 32.85,
            lasts: 0.8,
            place: place(2),
            grip: Grip::Whole,
            way: [0.0, 4.0],
        },
        Pull {
            at: 34.25,
            lasts: 0.7,
            place: place(last),
            grip: Grip::Start,
            way: [-2.0, 0.0],
        },
    ]);
    author.film(&mut film, 35.25, vec![]);
    film.props.pointer = None;
    film.app.pointer_left();
    film.caption("Up to 200 steps back.", "Bis zu 200 Schritte zurück.");
    let mut acts = repeat(35.5, 0.0625, 16, Edit::Undo, ("undo", "rückgängig"));
    acts.extend(repeat(
        36.75,
        0.0625,
        16,
        Edit::Redo,
        ("redo", "wiederholen"),
    ));
    author.film(&mut film, 38.0, acts);

    // 38-42.25: a crash, and everything is there again.
    film.go_dark();
    film.caption("Crashed?", "Abgestürzt?");
    author.film(&mut film, 38.75, vec![]);
    // The copy of the last changes is written every five seconds.
    film.wait_ms(5_500);
    crash(&mut film);
    choose(&mut film, false);
    film.wait_ms(600);
    film.cut(Look::Framed);
    film.caption("Your work is still there.", "Deine Arbeit ist noch da.");
    let open = Do(Edit::Open, ("open the editor", "Editor öffnen"));
    let back = Do(Edit::Redo, ("bring it back", "zurückholen"));
    author.film(&mut film, 42.25, vec![(39.15, open), (40.75, back)]);

    // 42.25-45: other keys.
    film.app.editor_setup.helped = Some(Edit::VolumeDown);
    command(&mut film, Edit::Help, 1);
    film.wait_ms(400);
    film.cut(Look::Near([0.36, 0.56], 1.3));
    film.caption(
        "Shortcuts the way you want them.",
        "Tastenkürzel, wie du sie willst.",
    );
    author.film(
        &mut film,
        45.0,
        vec![
            (42.75, Press("Down", ("choose a command", "Befehl wählen"))),
            (43.25, Press("F2", ("change its keys", "Tasten ändern"))),
            (43.9, Press("Q", ("new key", "neue Taste"))),
        ],
    );
    command(&mut film, Edit::Help, 1);

    // 45-48: a second voice.
    film.wait_ms(300);
    film.cut(Look::Framed);
    film.caption("Turn a song into a duet.", "Mach aus einem Song ein Duett.");
    let mut acts = vec![
        (
            45.5,
            Do(
                Edit::ToggleDuet,
                ("add a second part", "zweite Stimme anlegen"),
            ),
        ),
        (46.25, Do(Edit::GoToVoice2, ("go to part 2", "zu Stimme 2"))),
    ];
    acts.extend(repeat(
        46.75,
        0.25,
        3,
        Edit::LineDown,
        ("pitch of the line −1", "Tonhöhe der Zeile −1"),
    ));
    author.film(&mut film, 48.0, acts);

    // 48-52: the finished duet.
    crash(&mut film);
    let duet = choose(&mut film, true);
    command(&mut film, Edit::Open, 1);
    await_editor(&mut film);
    for go in [Edit::GoToVoice2, Edit::GoToVoice1] {
        command(&mut film, go, 1);
        command(&mut film, Edit::NextLine, 6);
    }
    film.wait_ms(300);
    film.cut(Look::Framed);
    film.caption(
        "Two voices, two sets of words.",
        "Zwei Stimmen, zwei Texte.",
    );
    let play = Do(Edit::PlayRestSong, ("play from here", "ab hier abspielen"));
    author.film(&mut film, 52.0, vec![(48.0, play)]);

    // 52-54: who sings what. It begins the other way round.
    crash(&mut film);
    choose(&mut film, true);
    sing(&mut film, duet, 2, 0.0);
    let tab: Chord = "Tab".parse().expect("a key");
    film.wait(|app| {
        let swapped = app.game.session.parts() == [Part::Two, Part::One];
        if !swapped {
            press(app, tab.into(), None);
        }
        swapped
    });
    film.wait_ms(700);
    film.cut(Look::Near([0.85, 0.20], 1.5));
    film.caption(
        "Who sings what? You decide.",
        "Wer singt was? Ihr entscheidet.",
    );
    let swap = Press("Tab", ("swap the parts", "Stimmen tauschen"));
    author.film(&mut film, 54.0, vec![(52.75, swap)]);
    assert_eq!(film.app.game.session.parts(), [Part::One, Part::Two]);

    // 54-62: the chorus for two.
    film.wait(|app| song_ms(app) >= 54_000.0);
    film.cut(Look::Framed);
    film.caption(
        "Everybody sings their own words.",
        "Jeder singt den eigenen Text.",
    );
    film.act(57.0, |_, _, _| {});
    film.go(Look::Full);
    film.act(62.0, |_, _, _| {});
    eprintln!("song at 62 s: {:.0} ms", song_ms(&film.app));
    film.app.leave_song();

    // 62-66.5: the end of the chorus for four.
    sing(&mut film, duet, 4, 62.0);
    film.cut(Look::Framed);
    film.caption("Or with four of you.", "Oder zu viert.");
    eprintln!("song for four at 62 s: {:.0} ms", song_ms(&film.app));
    film.act(66.5, |_, _, _| {});
    eprintln!("song at 66.5 s: {:.0} ms", song_ms(&film.app));

    // 66.5-70: no winner.
    film.wait(|app| app.game.state == AppState::Results);
    film.wait_ms(1_200);
    film.cut(Look::Framed);
    film.caption(
        "Together, not against each other.",
        "Miteinander statt gegeneinander.",
    );
    film.act(70.0, |_, _, _| {});

    // 70-78: the end.
    film.app.game.state = AppState::MainMenu;
    film.wait_ms(300);
    let lines = [
        line(
            0.5,
            545.0,
            66.0,
            ACCENT,
            film.said("Song editor and duets.", "Song-Editor und Duette."),
        ),
        line(
            1.5,
            680.0,
            40.0,
            TEXT,
            film.said(
                "The editor: conventions of the CMD Mod,",
                "Der Editor: Konventionen aus dem CMD Mod,",
            ),
        ),
        line(
            1.5,
            738.0,
            40.0,
            TEXT,
            film.said("technology on a new level", "Technik auf einer neuen Stufe"),
        ),
        line(
            2.0,
            796.0,
            40.0,
            TEXT,
            film.said(
                "Free and open source · macOS · Windows · Linux",
                "Kostenlos und quelloffen · macOS · Windows · Linux",
            ),
        ),
        line(2.0, 854.0, 40.0, TEXT, "github.com/brunzel/Dracanto"),
    ];
    film.end_card(lines);
    film.dark = 77.2;
    film.act(78.0, |app, _, now| {
        visit(app, now, 70.5, Antic::Jump);
        visit(app, now, 74.0, Antic::Bow);
    });
    let sound = std::mem::take(&mut film.props.sound);
    let bytes: Vec<u8> = sound.iter().flat_map(|s| s.to_le_bytes()).collect();
    std::fs::write(variable("RSING_FILM_SOUND"), bytes).unwrap();
    let repeated = film.finish();
    eprintln!("film written, {repeated} frames shown twice");
}

/// Canti does something at this second.
fn visit(app: &mut App, now: f64, at: f64, antic: Antic) {
    if (at..at + 0.05).contains(&now) && app.mascot.visit.is_none() {
        app.mascot.visit = Some(Visit {
            antic,
            time: 0.0,
            from_right: true,
        });
    }
}
