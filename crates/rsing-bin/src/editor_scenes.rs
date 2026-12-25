//! Exported pictures of the song editor. Songs and names are invented.
use super::*;
use crate::editor::{Question, Session, Setup, Stage};
use rsing_format::ChartDoc;
use rsing_platform::mic::MicState;
use rsing_ui::editor::help::{self, HelpView, Keyboard};
use rsing_ui::editor::{
    Command as Edit, Cursor, Editor, Grip, Help, Key as EditorKey, Keymap, Level, Mode, Place,
    Press,
};
use rsing_ui::ConfirmChoice;
use std::time::Duration;

const WORDS: [&[&str]; 6] = [
    &[
        "Drag", "on", "light", " fills", " the", " qui", "et", " har", "bour",
    ],
    &["Lan", "terns", " swing", " a", "bove", " the", " wa", "ter"],
    &["We", " are", " sail", "ing", " on"],
    &[
        "All", " the", " way", " un", "til", " the", " morn", "ing", " comes",
    ],
    &["Hold", " the", " line", "~", " and", " sing"],
    &["Eve", "ry", " har", "bour", " has", " a", " song"],
];

/// As many lines as a real song, with a melody that moves.
fn chart(lines: usize, line: impl Fn(usize) -> Option<String>) -> String {
    let mut text = String::from(
        "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:294.75\n#GAP:12340\n\
         #VIDEOGAP:-0.5\n#AUDIO:a.ogg\n#VIDEO:a.mp4\n",
    );
    let (mut beat, mut step) = (0, 0i64);
    for i in 0..lines {
        if i > 0 {
            text += &format!("- {}\n", beat - 4);
        }
        if let Some(own) = line(i) {
            text += &own.replace("{", "").replace("}", "");
            beat += 160;
            continue;
        }
        for word in WORDS[i % WORDS.len()] {
            let length = 4 + (step * 7 + i as i64) % 9;
            let pitch = [0, 2, 4, 7, 5, 4, 2, 9, 7][(step % 9) as usize] + (i as i64 % 3) * 2;
            text += &format!(": {beat} {length} {pitch} {word}\n");
            beat += length + [0, 0, 2, 0, 4][(step % 5) as usize];
            step += 1;
        }
        beat += if i % 6 == 5 { 90 } else { 14 };
    }
    text + "E\n"
}

fn editor(text: &str) -> Editor {
    let mut editor = Editor::new(ChartDoc::parse(text.as_bytes()).unwrap());
    editor.set_song(rsing_ui::editor::SongState::Ready { length_ms: 4e5 });
    editor
}

fn at(voice: usize, line: usize, note: usize) -> Place {
    Place {
        voice,
        cursor: Cursor { line, note },
    }
}

fn run(editor: &mut Editor, commands: &[Edit]) {
    for command in commands {
        editor.command(*command, false);
    }
}

const DUET: &str = "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:300\n#GAP:1000\n\
    #P1:Alex\n#P2:Sam\n#AUDIO:a.ogg\n#VIDEO:a.mp4\nP1\n\
    : 0 8 4 Drag\n: 8 6 5 on\n* 14 12 7 light\n- 40\n: 44 6 2 Fills\n: 52 6 4  the\n\
    : 60 8 5  qui\n: 68 4 4 et\n: 74 12 0  har\n: 86 10 2 bour\n- 130\n: 200 8 4 Sing\n\
    P2\n: 24 8 0 Fly\n- 60\n: 80 6 -3 Rise\n: 88 6 0  a\n: 94 10 2 bove\n: 108 6 4  the\n\
    F 116 8 0  wa\n: 124 8 -1 ter\n- 160\n: 200 8 0 Sing\nE\n";

/// Every scene: its name, and what the screen shows.
fn scene(name: &str) -> Session {
    let (long, song) = (name.contains("-long"), chart(64, |_| None));
    let title = if long {
        "Lighthousekeepersgranddaughtersseasidecafé by Moonlight (Extended Version)"
    } else {
        "Dragonlight"
    };
    let session =
        |editor: Editor| Session::shown(title, Stage::Ready(Box::new(editor)), false, None);
    let ask = |unsaved: bool, question| {
        let mut editor = editor(&song);
        editor.select(at(0, 9, 3));
        if unsaved {
            run(&mut editor, &[Edit::NoteUp]);
        }
        Session::shown(title, Stage::Ready(Box::new(editor)), false, Some(question))
    };
    let mut editor = editor(&song);
    editor.select(at(0, 9, 3));
    match name {
        "editor" => session(editor),
        "editor-kinds" => {
            let line = |i| {
                (i == 2).then(|| {
                    ": 560 10 4 Nor\n* 572 14 7 mal\nF 590 12 2  free\nR 606 26 0  rap\n\
                     G 640 30 0  gold\n: 676 3 5  short\n* 682 3 7  spark\n: 690 14 9  end\n"
                        .to_string()
                })
            };
            let mut editor = self::editor(&chart(40, line));
            editor.select(at(0, 2, 3));
            session(editor)
        }
        "editor-long" => {
            let line = |i| {
                (i == 1).then(|| {
                    let mut text = String::new();
                    for (k, word) in WORDS.iter().take(5).copied().flatten().enumerate() {
                        let pitch = [0, 12, 14, -7, 5][k % 5];
                        let beat = 200 + 4 * k;
                        let word = if k == 0 {
                            word.to_string()
                        } else {
                            format!(" {word}")
                        };
                        text += &format!(": {beat} 3 {pitch} {word}\n");
                    }
                    text
                })
            };
            let text = chart(3, line).replace("#TITLE:Dragonlight", &format!("#TITLE:{title}"));
            let mut editor = self::editor(&text);
            editor.select(at(0, 1, 30));
            run(&mut editor, &[Edit::NoteUp]);
            session(editor)
        }
        "editor-one-note" => session(self::editor("#BPM:60\n: 4 1 0 La\nE\n")),
        "editor-marks" => {
            run(
                &mut editor,
                &[
                    Edit::Preview,
                    Edit::CopyLine,
                    Edit::MedleyStart,
                    Edit::NextNote,
                    Edit::NextNote,
                    Edit::MedleyEnd,
                    Edit::PreviousNote,
                    Edit::PreviousNote,
                ],
            );
            session(editor)
        }
        // Low notes, one without a length, and a medley that ends at the edge.
        "editor-edges" => {
            let line = |i| {
                let notes = "* 960 5 -9 One\n: 966 0 -9 ~\n: 966 9 -9  low\n: 978 2 4  and\n\
                             : 982 30 -9  deep\n: 1014 6 -9 er\n";
                (i == 6).then(|| notes.to_string())
            };
            let mut editor = self::editor(&chart(12, line));
            editor.select(at(0, 5, 0));
            run(&mut editor, &[Edit::MedleyStart]);
            editor.select(at(0, 6, 0));
            run(&mut editor, &[Edit::MedleyEnd]);
            editor.select(at(0, 6, 5));
            run(&mut editor, &[Edit::Preview]);
            editor.select(at(0, 6, 1));
            session(editor)
        }
        "editor-text" | "editor-text-space" => {
            run(&mut editor, &[Edit::EditText]);
            if name == "editor-text-space" {
                "s ".chars().for_each(|typed| editor.text(typed));
            }
            session(editor)
        }
        "editor-bpm" => {
            run(&mut editor, &[Edit::EditBpm]);
            assert!(matches!(editor.mode(), Mode::Bpm(_)));
            "5".chars().for_each(|typed| editor.text(typed));
            session(editor)
        }
        "editor-saved" => {
            run(&mut editor, &[Edit::Save]);
            editor.saved();
            session(editor)
        }
        "editor-mistakes" => {
            let line = |i| {
                let notes = ": 1070 9 4 One\n: 1076 12 7  and\n: 1090 8 5  one\n";
                (i == 7).then(|| notes.to_string())
            };
            let mut editor = self::editor(&chart(12, line));
            run(&mut editor, &[Edit::NoteUp, Edit::Save]);
            editor.saved();
            session(editor)
        }
        "editor-error" => {
            let text = message(
                "Changes cannot be saved. {reason}",
                &[(
                    "reason",
                    tr("The folder of the song is write-protected.").into(),
                )],
            );
            editor.say(text, Level::Error);
            Session::shown(title, Stage::Ready(Box::new(editor)), true, None)
        }
        "editor-recovery-long" => {
            let text = "There are unsaved changes from last time, but the file has changed since \
                        then. {key} brings them back.";
            editor.say(message(text, &[("key", "Ctrl+Y".into())]), Level::Warning);
            session(editor)
        }
        "editor-leave" => ask(false, Question::Leave),
        "editor-leave-unsaved" => ask(true, Question::Leave),
        "editor-overwrite" => ask(
            true,
            Question::Overwrite {
                missing: false,
                backup: None,
            },
        ),
        "editor-overwrite-backup" => ask(
            true,
            Question::Overwrite {
                missing: false,
                backup: Some("Canti & the Embers - Dragonlight.txt.bak".into()),
            },
        ),
        "editor-missing" => ask(
            true,
            Question::Overwrite {
                missing: true,
                backup: None,
            },
        ),
        "editor-opening" => Session::shown(title, Stage::Opening, false, None),
        "editor-refused" | "editor-refused-long" => {
            let text = "Line {line} of the file has a beat with a fraction. Only whole beats can \
                        be edited.";
            let reason = message(text, &[("line", "128".into())]);
            Session::shown(title, Stage::Refused(reason), false, None)
        }
        "editor-duet" | "editor-duet-second" => {
            let mut editor = self::editor(DUET);
            editor.select(at(1, 1, 3));
            editor.select(at(0, 1, 2));
            if name == "editor-duet-second" {
                editor.select(at(1, 1, 3));
            }
            session(editor)
        }
        // Long names, a high note at the end and a row that goes on.
        "editor-duet-long" => {
            let pitches = [-5, -2, 0, 4, 7, 9, 12, 15].into_iter().enumerate();
            let high = pitches.map(|(i, pitch)| format!(": {} 7 {pitch}  la\n", 8 * i));
            let words = WORDS.concat().into_iter().chain(WORDS.concat());
            let row = words.enumerate();
            let row = row.map(|(i, word)| format!(": {} 1 {} {word}\n", i, i % 7));
            let text = format!(
                "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:300\n#AUDIO:a.ogg\n\
                 #P1:Maximiliana Alexandrovna\n#DUETSINGERP2:The Whole Choir of the Old Ferry\n\
                 P1\n{}P2\n{}E\n",
                high.collect::<String>(),
                row.collect::<String>()
            );
            let mut editor = self::editor(&text);
            editor.select(at(1, 0, 40));
            editor.select(at(0, 0, 7));
            session(editor)
        }
        // A song that has just become a duet: both parts are the same.
        "editor-duet-new" | "editor-duet-saved" | "editor-duet-other" => {
            run(&mut editor, &[Edit::ToggleDuet]);
            if name != "editor-duet-new" {
                run(&mut editor, &[Edit::GoToVoice2, Edit::NoteUp, Edit::Save]);
                editor.saved();
            }
            if name == "editor-duet-other" {
                let mut session = session(editor);
                session.warn_of_others(true, "Canti & the Embers - Dragonlight.txt");
                return session;
            }
            session(editor)
        }
        "editor-duet-text" => {
            let mut editor = self::editor(DUET);
            editor.select(at(0, 1, 2));
            editor.select(at(1, 1, 2));
            run(&mut editor, &[Edit::EditText]);
            session(editor)
        }
        "editor-playing" => {
            play(&mut editor, Edit::PlayLineSong, 854);
            session(editor)
        }
        // The break is over, and the next line has not begun.
        "editor-playing-waits" => {
            let next = editor.doc().voices[0].lines[10].start;
            play(&mut editor, Edit::PlayRestBoth, next + 2);
            assert!(editor.playing().unwrap().waits());
            session(editor)
        }
        "editor-playing-duet" => {
            let mut editor = self::editor(DUET);
            editor.select(at(0, 1, 2));
            play(&mut editor, Edit::PlayRestSong, 92);
            session(editor)
        }
        "editor-recording" => {
            sing(&mut editor, 836);
            session(editor)
        }
        "editor-recorded" => {
            sing(&mut editor, 1_000);
            editor.silent();
            editor.hear(None, 0.0);
            session(editor)
        }
        "editor-recorded-duet" => {
            let mut editor = self::editor(DUET);
            editor.select(at(1, 1, 3));
            sing(&mut editor, 140);
            editor.silent();
            session(editor)
        }
        "editor-muted" | "editor-no-microphone" => {
            let muted = name == "editor-muted";
            editor.hear(Some(-4.9), 0.0);
            editor.set_mic([MicState::Failed, MicState::Muted][usize::from(muted)]);
            if muted {
                run(&mut editor, &[Edit::SingLine]);
            }
            session(editor)
        }
        "editor-video" => {
            play(&mut editor, Edit::PlayVideo, 854);
            session(editor).with_video(sunset())
        }
        // A low note, a long syllable and more signs than there is room for.
        "editor-video-full" => {
            let mut editor = self::editor(
                "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:300\n#GAP:1000\n\
                 #VIDEO:a.mp4\n#VIDEOGAP:2.75\n: 0 8 4 Drag\n: 8 6 5 on\n* 14 12 7 light\n- 1040\n\
                 : 1044 6 -9 The\n* 1060 24 -10  lighthousekeepers\n: 1080 8 -5  sing\nE\n",
            );
            editor.select(at(0, 1, 1));
            run(&mut editor, &[Edit::Preview, Edit::MedleyStart]);
            play(&mut editor, Edit::PlayVideoClicks, 1_066);
            run(&mut editor, &[Edit::VideoGapUpMost]);
            session(editor).with_video(sunset())
        }
        "editor-video-duet" => {
            let mut editor = self::editor(DUET);
            editor.select(at(0, 1, 2));
            play(&mut editor, Edit::PlayVideo, 92);
            session(editor).with_video(sunset())
        }
        // The question is in front of the video, which goes on.
        "editor-leave-video" => {
            play(&mut editor, Edit::PlayVideo, 854);
            let stage = Stage::Ready(Box::new(editor));
            Session::shown(title, stage, false, Some(Question::Leave)).with_video(sunset())
        }
        "editor-video-failed" => {
            play(&mut editor, Edit::PlayVideo, 830);
            editor.video_failed();
            session(editor)
        }
        "editor-grip-short" => {
            // The end of a very short note, over the note behind it.
            let line = |i| {
                let notes = ": 560 8 4 One\n: 568 1 5  and\n: 569 1 5 a\n: 570 40 4  two\n\
                             : 610 60 2  three\n";
                (i == 2).then(|| notes.to_string())
            };
            let mut editor = self::editor(&chart(12, line));
            editor.select(at(0, 2, 2));
            session(editor)
        }
        "editor-drag-duet" => session(self::editor(DUET)),
        name if name.starts_with("editor-grip") || name.starts_with("editor-drag") => {
            session(editor)
        }
        _ => unreachable!("{name}"),
    }
}

/// The signs on the keys, in the order of `EditorKey::ALL`.
const GERMAN: &str = "abcdefghijklmnopqrstuvwxzy0123456789^ß´ü+#öä,.-<";
const DVORAK: &str = "axje.uidchtnmbrl'poygk,qf;0123456789`[]/=\\s-wvz<";

/// Draw the help over the editor, after what the player did in it.
fn draw_help(
    name: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    (w, h): (f32, f32),
    hits: &mut Vec<HitRegion>,
) {
    let after = |ms| Duration::from_millis(ms);
    let layout = match name {
        "editor-help-dvorak" => DVORAK,
        "editor-help-mac" | "editor-help-changed" | "editor-help-taken" => GERMAN,
        _ => "",
    };
    let signs = EditorKey::ALL.iter().filter(|key| {
        let key = **key;
        key <= EditorKey::Digit9 || (EditorKey::Backquote..EditorKey::Numpad0).contains(&key)
    });
    let signs: Vec<_> = signs.copied().zip(layout.chars()).collect();
    let labels = |key| {
        let sign = signs.iter().find(|(own, _)| *own == key)?;
        Some(sign.1)
    };
    let keyboard = Keyboard {
        labels: &labels,
        mac: name == "editor-help-mac",
    };
    let (at, keys): (Edit, &[&str]) = match name {
        "editor-help" | "editor-help-hover" => (Edit::Help, &[]),
        "editor-help-mac" => (Edit::NoteDown, &[]),
        "editor-help-dvorak" => (Edit::SplitNote, &[]),
        "editor-help-end" => (Edit::PasteInsert5, &[]),
        "editor-help-waiting" | "editor-help-silence" => (Edit::NoteDown, &["F2"]),
        "editor-help-reserved" => (Edit::Open, &["F2", "Ctrl+Alt+X"]),
        "editor-help-taken" => (Edit::VoiceUp, &["Shift+F2", "Ctrl+Alt+Shift+Down"]),
        "editor-help-reset-all" => (Edit::Golden, &["Delete", "Shift+F9"]),
        "editor-help-many" => (
            Edit::VoiceOctaveDown,
            &[
                "Shift+F2",
                "Ctrl+Alt+Shift+Backslash",
                "Shift+F2",
                "Ctrl+Alt+Shift+Backspace",
            ],
        ),
        "editor-help-changed" => (
            Edit::Lengthen,
            &[
                "Delete",
                "Down",
                "F2",
                "Ctrl+Alt+Shift+Home",
                "Down",
                "F2",
                "Ctrl+Alt+Shift+Left",
            ],
        ),
        _ => unreachable!("{name}"),
    };
    let mut keymap = Keymap::default();
    let mut open = Help::new(at);
    for chord in keys {
        let press = Press::new(chord.parse().expect("a chord"));
        open.key(press, after(0), &mut keymap, keyboard);
    }
    let view = HelpView {
        help: &open,
        keymap: &keymap,
        keyboard,
        now: after(if name == "editor-help-silence" {
            9000
        } else {
            900
        }),
        blink: true,
    };
    help::draw(&view, gpu, text, list, w, h, hits);
}

/// A painted picture in the place of a video: a sun over the sea.
fn sunset() -> rsing_video::VideoFrame {
    const W: usize = 640;
    const H: usize = 360;
    let sun = |x: usize, y: usize| {
        let (dx, dy) = (x as f32 - 250.0, y as f32 - 190.0);
        dx * dx + dy * dy < 70.0 * 70.0 && y < 230
    };
    let light = |i: usize| {
        let (x, y) = (i % W, i / W);
        match y {
            _ if sun(x, y) => 225,
            0..230 => 60 + (y / 3) as u8,
            _ if (x + 3 * y) % 61 < 9 => 130,
            _ => 70 - ((y - 230) / 4) as u8,
        }
    };
    let color = |i: usize| {
        let (x, y) = (2 * (i % (W / 2)), 2 * (i / (W / 2)));
        match y {
            _ if sun(x, y) => [60, 160],
            0..230 => [110, 128 + (y / 5) as u8],
            _ => [150, 110],
        }
    };
    let chroma = (0..W * H / 4).flat_map(color);
    rsing_video::VideoFrame {
        width: W as u32,
        height: H as u32,
        nv12: true,
        planes: vec![(0..W * H).map(light).collect(), chroma.collect()],
        ..Default::default()
    }
}

/// Play until `beat` is heard.
fn play(editor: &mut Editor, command: Edit, beat: i64) {
    run(editor, &[command]);
    let doc = editor.doc();
    let ms = rsing_format::beat_to_ms(beat as f64, doc.bpm(), doc.gap_ms());
    editor.tick(ms, false);
}

/// Sing the current line until `beat`: an octave too low and not quite clean,
/// with a breath in the middle.
fn sing(editor: &mut Editor, beat: i64) {
    let line = editor.place();
    let notes = editor.doc().voices[line.voice].lines[line.cursor.line]
        .notes
        .clone();
    let (bpm, gap) = (editor.doc().bpm(), editor.doc().gap_ms());
    run(editor, &[Edit::SingLine]);
    let ms = |beat: f64| rsing_format::beat_to_ms(beat, bpm, gap);
    let mut at_ms = ms(notes[0].start as f64);
    let middle = notes[notes.len() / 2].start as f64;
    while at_ms < ms(beat as f64) {
        at_ms += 23.0;
        let now = rsing_format::ms_to_beat(at_ms, bpm, gap);
        let note = notes.iter().rev().find(|note| note.start as f64 <= now);
        let begun = note.map(|note| (now - note.start as f64, note.pitch));
        let silent = (middle - 3.0..middle).contains(&now);
        let pitch = begun.filter(|_| !silent).map(|(since, pitch)| {
            // It slides into every note and swings a little on it.
            let slide = 2.5 * (-since / 1.2).exp();
            f64::from(pitch) - 12.0 - slide + 0.35 * (now * 1.1).sin()
        });
        editor.hear(pitch, at_ms);
    }
    editor.tick(at_ms, false);
}

pub(super) const SCENES: [&str; 61] = [
    "editor",
    "editor-kinds",
    "editor-long",
    "editor-one-note",
    "editor-marks",
    "editor-edges",
    "editor-text",
    "editor-text-space",
    "editor-bpm",
    "editor-saved",
    "editor-mistakes",
    "editor-error",
    "editor-recovery-long",
    "editor-leave",
    "editor-leave-unsaved",
    "editor-overwrite",
    "editor-overwrite-backup",
    "editor-missing",
    "editor-opening",
    "editor-refused",
    "editor-refused-long",
    "editor-duet",
    "editor-duet-second",
    "editor-duet-long",
    "editor-duet-new",
    "editor-duet-saved",
    "editor-duet-other",
    "editor-duet-text",
    "editor-playing",
    "editor-playing-waits",
    "editor-playing-duet",
    "editor-grip",
    "editor-grip-short",
    "editor-drag",
    "editor-drag-end",
    "editor-drag-pitch",
    "editor-drag-duet",
    "editor-recording",
    "editor-recorded",
    "editor-recorded-duet",
    "editor-muted",
    "editor-no-microphone",
    "editor-video",
    "editor-video-full",
    "editor-video-duet",
    "editor-video-failed",
    "editor-leave-video",
    "editor-hover",
    "editor-keys",
    "editor-help",
    "editor-help-mac",
    "editor-help-dvorak",
    "editor-help-end",
    "editor-help-waiting",
    "editor-help-silence",
    "editor-help-reserved",
    "editor-help-taken",
    "editor-help-reset-all",
    "editor-help-many",
    "editor-help-changed",
    "editor-help-hover",
];

/// Draw a scene as the game does, with the feedback of the pointer.
pub(super) fn draw(
    name: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    (w, h): (f32, f32),
    hits: &mut Vec<HitRegion>,
) -> Option<editor::VideoWindow> {
    let hover = name == "editor-hover";
    let helps = name.starts_with("editor-help");
    let long_keys = name == "editor-keys";
    let plain = hover || helps || long_keys;
    let mut session = scene(if plain { "editor" } else { name });
    let focus = if name.starts_with("editor-leave") {
        ConfirmChoice::Abort
    } else {
        ConfirmChoice::Resume
    };
    rsing_ui::background::draw_background(list, w, h, 0.0);
    let mut setup = Setup::default();
    if long_keys {
        // A chord that is too long for its button, and a button without a key.
        let changed: [(&str, &[&str]); 3] = [
            ("play-line-song", &["Ctrl+Alt+Shift+PageDown"]),
            ("undo", &[]),
            ("save", &["Ctrl+Alt+Shift+PageUp"]),
        ];
        setup.keymap = Keymap::from_stored(changed);
    }
    // Long after opening, right after a key.
    let now = Duration::from_millis(1100);
    let (place, grip, way) = match name {
        "editor-grip" => (at(0, 9, 5), Grip::Start, None),
        "editor-grip-short" => (at(0, 2, 2), Grip::End, None),
        "editor-drag" => (at(0, 9, 4), Grip::Whole, Some([0.055, 0.02])),
        // Behind the right edge, where the picture goes along.
        "editor-drag-end" => (at(0, 9, 8), Grip::End, Some([0.05, 0.0])),
        "editor-drag-pitch" => (at(0, 9, 3), Grip::Whole, Some([0.01, -0.2])),
        "editor-drag-duet" => (at(1, 0, 0), Grip::End, Some([-0.1, 0.0])),
        _ => (Place::default(), Grip::Whole, None),
    };
    session.show_grip(place, grip, way, (w, h));
    let video = editor::draw(&session, &setup, focus, now, gpu, text, list, w, h, hits);
    if helps {
        draw_help(name, gpu, text, list, (w, h), hits);
    }
    use rsing_ui::editor::Target::Note;
    let note = |hit: &HitRegion| matches!(hit.action, Action::Editor(Note(_)));
    let hovered = match name {
        "editor-hover" => hits.iter().position(note),
        "editor-help-hover" => Some(4),
        _ => None,
    };
    let state = if name.contains("leave") || name.contains("overwrite") {
        AppState::ConfirmEditor
    } else {
        AppState::Editor
    };
    let policy = rsing_ui::motion::MotionPolicy {
        mode: rsing_library::MotionMode::Reduced,
    };
    rsing_ui::motion::set_policy(policy);
    let mut motion = ui_motion::UiMotion::default();
    motion.update(state, false, 0, 1000.0, false, policy);
    let dialog = motion.finish(list, hits, hovered, None, w, h);
    list.items.extend(dialog.items);
    video
}

/// Optional: RSING_SCENE_FILTER, RSING_SCENE_THEME, RSING_SCENE_LANGUAGE and
/// RSING_SCENE_SIZES ("1280x720,640x360").
#[test]
#[ignore = "manual GPU scene export; set RSING_EDITOR_OUTPUT"]
fn export_editor_scenes() {
    let out = PathBuf::from(std::env::var_os("RSING_EDITOR_OUTPUT").expect("RSING_EDITOR_OUTPUT"));
    std::fs::create_dir_all(&out).unwrap();
    let setting = |key: &str, default: &str| std::env::var(key).unwrap_or_else(|_| default.into());
    let filter = setting("RSING_SCENE_FILTER", "");
    let theme = setting("RSING_SCENE_THEME", "starlight");
    let code = setting("RSING_SCENE_LANGUAGE", "en");
    rsing_ui::i18n::set_language(rsing_library::Language::from_code(&code));
    rsing_render::set_active_palette(rsing_render::palette_for(&theme, "editor"));
    let gpu = rsing_render::create_gpu().expect("GPU required for visual acceptance");
    let mut renderer = Renderer::new(Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let mut videos = VideoRenderer::new(&gpu);
    let mut text = TextRenderer::new();
    let sizes = setting("RSING_SCENE_SIZES", "1280x720");
    for name in SCENES {
        if !filter.is_empty() && !filter.split(',').any(|part| name == part) {
            continue;
        }
        for size in sizes.split(',') {
            let (width, height) = size.split_once('x').expect("WIDTHxHEIGHT");
            let (width, height) = (width.parse().unwrap(), height.parse().unwrap());
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            let mut list = DrawList::new();
            let mut hits = Vec::new();
            let size = (width as f32, height as f32);
            let video = draw(name, &gpu, &mut text, &mut list, size, &mut hits);
            let (texture, target) = rsing_render::offscreen_target(&gpu.device, width, height);
            text.atlas.prepare(&gpu.device, &gpu.queue);
            let target = Target {
                view: &target,
                width,
                height,
            };
            if let Some(video) = video {
                renderer.render(&mut text.atlas, &target, Some(BG), &DrawList::new());
                video.render(list, &mut renderer, &mut text, &mut videos, &target);
            } else {
                renderer.render(&mut text.atlas, &target, Some(BG), &list);
            }
            let pixels = rsing_render::readback_rgba8(&gpu, &texture, width, height);
            let suffix = if height == 720 {
                String::new()
            } else {
                format!("-{height}")
            };
            let path = out.join(format!("{name}{suffix}.png"));
            rsing_render::save_rgba8_png(&path, width, height, &pixels).unwrap();
        }
    }
}
