//! Songs with two voices: making, editing, saving, singing and dissolving them.

use super::*;
use crate::duet_rounds::{choosing, records, save, silence, sing, singing, start, until};
use rsing_format::Part;
use rsing_library::stats::{worker::Worker as Statistics, Person, Query, Store, View};
use rsing_ui::results::NextStep;
use rsing_ui::{Group, SongSelectState};

const SHIFT: ModifiersState = ModifiersState::SHIFT;

/// 62.5 ms per beat, a line at 20 s and one at 40 s.
const SONG: &str = "#TITLE:Both\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
    #MEDLEYSTARTBEAT:0\n#MEDLEYENDBEAT:336\n: 0 16 0 one\n- 16\n: 320 16 0 two\n- 340\nE\n";
/// Both voices sing at the beginning, then part 1 and part 2 in turns.
const DUET: &str = "#TITLE:Two\n#ARTIST:Synthetic\n#BPM:300\n#GAP:0\n#AUDIO:a.wav\n\
    P1\n: 0 4 0 La\n: 4 4 2  li\n- 10\n: 20 4 0 Lo\nP2\n: 0 8 4 Hey\n- 12\n: 30 4 5 Ho\nE\n";

impl Home {
    fn toggle_duet(&mut self) {
        let both = ModifiersState::CONTROL | SHIFT;
        self.press(both, KeyCode::KeyD, None);
    }

    /// Title of the song, whether it is a duet in the list, and the group.
    fn listed(&self) -> (&str, bool, &str) {
        let (list, songs) = (&self.app.song_select, &self.app.game.library);
        let song = &songs[list.selected(songs).unwrap()];
        (
            &song.title,
            song.facts.duet,
            list.group().map_or("", Group::code),
        )
    }

    /// Whether Medley and Challenge offer this song.
    fn offered(&self, song: usize) -> [bool; 2] {
        let songs = &self.app.game.library;
        let lists = [
            SongSelectState::for_medley(songs),
            SongSelectState::for_challenge(songs),
        ];
        lists.map(|list| list.visible_indices().contains(&song))
    }

    /// Sing the selected song to its end. Those in `silent` stop after the first
    /// line. Returns the scores.
    fn round(&mut self, singers: &[&str], silent: &[usize]) -> Vec<i64> {
        let app = &mut self.app;
        app.statistics.roster = singers.iter().map(|n| Person::guest((*n).into())).collect();
        app.game
            .confirm_players(singers.iter().map(|n| n.to_string()).collect());
        app.update_song_select(16.0);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::Countdown);
        let path = app.selected_audio_path().unwrap();
        app.song_audio.provide(path, silence(60_000));
        start(app);
        sing(app, 25_000.0, &[]);
        sing(app, 53_000.0, silent);
        singing(app).playback.outro_skipped = true;
        app.finish_song();
        until(app, |app| {
            app.statistics.song_records.len() == app.results.len()
        });
        self.app.results.iter().map(|row| row.score).collect()
    }

    /// From the results or the editor back into the list, which knows everything
    /// about the past soon.
    fn list_songs(&mut self) {
        // The picture of the other screen, or the list would not open again.
        self.app.update_song_select(16.0);
        if self.app.game.state == AppState::Results {
            self.app.leave_results(NextStep::Songs);
        } else {
            self.leave();
        }
        self.app.update_song_select(16.0);
        // Here nothing is left of the last count-in.
        self.app.tick_start(16.0);
        save(&mut self.app);
        self.app.statistics.songs = None;
        self.app.statistics.request_songs(None);
        until(&mut self.app, |app| app.statistics.songs.is_some());
    }

    /// Who holds the record of the song in part 0, 1 and 2.
    fn holders(&self, song: usize) -> [Option<(&str, i64)>; 3] {
        let key = &self.app.game.library[song].facts.key;
        let past = self.app.statistics.songs.as_ref().unwrap().get(key);
        [0, 1, 2].map(|part| {
            let best = past?.best[part].iter().flatten().next()?;
            assert_eq!(usize::from(best.part), part);
            Some((&*best.name, best.score))
        })
    }
}

fn of(voice: usize, line: usize, note: usize) -> Place {
    let cursor = Cursor { line, note };
    Place { voice, cursor }
}

/// The whole way of a song: solo song, duet and solo song again.
#[test]
fn a_song_becomes_a_duet_is_sung_and_becomes_a_solo_song_again() {
    let mut home = home(&[("other", CHART), ("song", SONG)]);
    let database = home.dir.path().join("statistics.sqlite3");
    home.app.statistics.worker = Some(Statistics::open(Some(database.clone())));
    home.app.update_song_select(16.0);
    while home.listed().0 != "Both" {
        home.key(KeyCode::ArrowRight);
    }
    home.key(KeyCode::F3);
    let song = home.app.song_select.selected(&home.app.game.library);
    let song = song.unwrap();
    assert_eq!(home.offered(song), [true; 2]);

    // Ann stops after the first line and holds the record all the same.
    assert_eq!(home.round(&["Ann"], &[0]), [5_000]);
    home.list_songs();
    assert_eq!(home.holders(song), [Some(("Ann", 5_000)), None, None]);

    // Both voices are the same at first, and then each has edits of its own.
    let solo_key = home.app.game.library[song].facts.key.clone();
    home.open();
    home.toggle_duet();
    assert!(home.editor().doc().is_duet(), "{}", home.message());
    home.ctrl(KeyCode::ArrowUp);
    home.press(SHIFT, KeyCode::ArrowDown, None);
    home.key(KeyCode::ArrowDown);
    assert_eq!(home.editor().place(), of(1, 1, 0));
    home.key(KeyCode::F4);
    home.press(ModifiersState::empty(), KeyCode::KeyX, Some('x'));
    home.key(KeyCode::Enter);
    home.save();
    let text = "File saved. As a duet the song no longer appears in Challenge, party and Medley.";
    assert_eq!(home.message(), text);
    let duet = home.read("song");
    let notes = "P1\n: 0 16 1 one\n- 16\n: 320 16 0 two\n- 340\n\
                 P2\n: 0 16 0 one\n- 16\n: 320 16 0 twox\n- 340\nE\n";
    assert!(duet.ends_with(notes), "{duet}");
    assert!(!duet.contains("MEDLEY"), "{duet}");

    // The list knows at once, before the statistics have answered.
    let entry = &home.app.game.library[song];
    assert!(entry.facts.duet && entry.medley.is_none());
    assert_ne!(entry.facts.key, solo_key);
    assert_eq!(home.holders(song), [None, Some(("Ann", 5_000)), None]);
    assert_eq!(home.offered(song), [false; 2]);
    home.list_songs();
    assert_eq!((home.listed().0, home.listed().1), ("Both", true));
    let duets = |home: &Home| home.app.song_select.groups().any(|g| *g == Group::Duets);
    assert!(duets(&home));
    let key = &home.app.game.library[song].facts.key;
    assert!(home.app.settings.favourites.contains(key));

    // It is sung like every other duet. Part 2 is better than everything before.
    assert_eq!(home.round(&["Ann", "Ben"], &[0]), [5_000, 10_000]);
    let sung: Vec<_> = home.app.results.iter().map(|row| row.part).collect();
    assert_eq!(sung, [Some(Part::One), Some(Part::Two)]);
    home.list_songs();
    let expected = [None, Some(("Ann", 5_000)), Some(("Ben", 10_000))];
    assert_eq!(home.holders(song), expected);

    // Part 1 is left, whichever voice is edited.
    while home.listed().2 != "/duets" {
        home.key(KeyCode::ArrowUp);
    }
    home.open();
    home.press(SHIFT, KeyCode::ArrowDown, None);
    home.toggle_duet();
    assert_eq!(home.editor().doc().voices.len(), 1);
    home.save();
    assert_eq!(home.message(), "File saved. The song is no longer a duet.");
    let solo = home.read("song");
    let notes = "#AUDIO:a.wav\n: 0 16 1 one\n- 16\n: 320 16 0 two\n- 340\nE\n";
    assert!(solo.ends_with(notes), "{solo}");
    // Nobody ever sees the result of part 2 as a record of the solo song: not in
    // the list, neither before nor after the answer of the statistics, ...
    assert_eq!(home.holders(song), [Some(("Ann", 5_000)), None, None]);
    home.list_songs();
    // The group of the duets is gone, but not the song.
    assert_eq!(home.listed(), ("Both", false, "Test"));
    assert_eq!(home.holders(song), [Some(("Ann", 5_000)), None, None]);
    assert!(!duets(&home));
    // A Challenge can draw it again. A medley needs its tags, and those of a song
    // this short went with the first conversion.
    assert_eq!(home.offered(song), [false, true]);
    // ... not in the count-in, where it is the score to beat, ...
    home.app.game.confirm_players(vec!["Ben".into()]);
    home.app.update_song_select(16.0);
    home.key(KeyCode::Enter);
    choosing(&mut home.app);
    assert_eq!(records(&mut home.app), [Some(5_000)]);
    home.key(KeyCode::Escape);
    assert_eq!(home.app.game.state, AppState::SongSelect);
    // ... not in the results, where Ben only beats Ann, ...
    assert_eq!(home.round(&["Ben"], &[]), [10_000]);
    assert_eq!(home.app.results[0].part, None);
    assert_eq!(home.app.statistics.song_records, [Some(5_000)]);
    home.list_songs();
    assert_eq!(home.holders(song), [Some(("Ben", 10_000)), None, None]);
    // ... and not in the tables.
    home.app.statistics.worker = None;
    let deadline = Instant::now() + Duration::from_secs(10);
    let store = loop {
        match Store::open(&database) {
            Ok(store) => break store,
            Err(error) => assert!(Instant::now() < deadline, "{error}"),
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let table = |view| {
        let query = Query {
            view,
            ..Default::default()
        };
        let rows = store.query(&query).unwrap().rows.into_iter();
        let texts = |row: rsing_library::stats::Row| {
            let cells = row.cells.iter().map(|cell| cell.text());
            cells.collect::<Vec<_>>()
        };
        rows.map(texts).collect::<Vec<_>>()
    };
    let highscores = table(View::Highscores);
    assert_eq!(highscores.len(), 1, "{highscores:?}");
    assert_eq!(highscores[0][..4], ["Both", "Synthetic", "Ben", "10000"]);
    // The history still tells who sang what.
    assert_eq!(table(View::History).len(), 4);
}

/// The library has a song and a duet that was made of its copy. Dissolved, the
/// duet is the same chart as the song, and undo must find its results again.
#[test]
fn a_duet_that_is_dissolved_beside_its_song_gets_its_records_back_with_undo() {
    let mut home = home(&[("solo", SONG), ("song", SONG)]);
    let database = home.dir.path().join("statistics.sqlite3");
    home.app.statistics.worker = Some(Statistics::open(Some(database)));
    home.app.update_song_select(16.0);
    let select = |home: &mut Home, song| {
        while home.app.song_select.selected(&home.app.game.library) != Some(song) {
            home.key(KeyCode::ArrowRight);
        }
    };
    let past = |home: &Home, song: usize| {
        let key = &home.app.game.library[song].facts.key;
        let plays = home.app.statistics.songs.as_ref().unwrap().get(key);
        (
            plays.map_or(0, |past| past.plays),
            home.holders(song).map(|best| best.map(|b| b.1)),
        )
    };
    let (solo, song) = (0, 1);
    select(&mut home, solo);
    assert_eq!(home.round(&["Ann"], &[0]), [5_000]);
    home.list_songs();
    select(&mut home, song);
    home.open();
    home.toggle_duet();
    home.save();
    home.list_songs();
    select(&mut home, song);
    assert_eq!(home.round(&["Ben", "Cleo"], &[1]), [10_000, 5_000]);
    home.list_songs();
    let before = [solo, song].map(|song| past(&home, song));
    let expected = [
        (1, [Some(5_000), None, None]),
        (1, [None, Some(10_000), Some(5_000)]),
    ];
    assert_eq!(before, expected);

    select(&mut home, song);
    home.open();
    home.toggle_duet();
    home.save();
    let key = |home: &Home, song: usize| home.app.game.library[song].facts.key.clone();
    assert_eq!(key(&home, solo), key(&home, song));
    home.ctrl(KeyCode::KeyZ);
    home.save();
    assert!(home.editor().doc().is_duet());
    home.list_songs();
    assert_eq!([solo, song].map(|song| past(&home, song)), expected);
}

/// The next duet would take its place in the group, and the keys would sing or
/// edit that one.
#[test]
fn a_dissolved_duet_stays_selected_among_other_duets() {
    let [first, third] = ["First", "Third"].map(|title| DUET.replace("Two", title));
    let mut home = home(&[("a", CHART), ("b", &first), ("c", DUET), ("d", &third)]);
    home.app.update_song_select(16.0);
    while home.listed().2 != "/duets" {
        home.key(KeyCode::ArrowUp);
    }
    while home.listed().0 != "Two" {
        home.key(KeyCode::ArrowRight);
    }
    home.open();
    home.toggle_duet();
    home.save();
    // The picture of the other screen, or the list would not open again.
    home.app.update_song_select(16.0);
    home.leave();
    home.app.update_song_select(16.0);
    assert_eq!(home.listed(), ("Two", false, "Test"));
    let groups = &mut home.app.song_select.groups();
    assert!(groups.any(|group| *group == Group::Duets));
}

#[test]
fn a_second_song_of_the_same_kind_is_warned_of() {
    let mut home = home(&[("song", SONG)]);
    let folder = home.chart("song").with_file_name("");
    let root = home.dir.path().join("songs");
    let titles = |root: &Path| {
        let songs = rsing_library::scan_library(root).songs.into_iter();
        songs.map(|song| song.title).collect::<Vec<_>>()
    };
    // The folder has a duet already, and both charts are in the list.
    fs::write(folder.join("b.txt"), DUET).unwrap();
    let duet = read_song_entry(&folder.join("b.txt"), "Test").unwrap();
    home.app.game.library.push(duet);
    assert_eq!(titles(&root), ["Both", "Two"]);

    home.open();
    home.toggle_duet();
    home.save();
    let first = "File saved. As a duet the song no longer appears in Challenge, party and Medley. ";
    let others = "The folder has more than one duet now. From the next start on, the song \
                  list shows only a.txt of them.";
    assert_eq!(home.message(), format!("{first}{others}"));
    assert_eq!(home.editor().notice().unwrap().level(), Level::Warning);
    // It is true, and until then nothing is missing.
    assert_eq!(titles(&root), ["Both"]);
    assert_eq!(home.app.game.library.len(), 2);
    // It is said once.
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    assert_eq!(home.message(), "File saved");
    // The two do not get in each other's way as a solo song and a duet.
    home.toggle_duet();
    home.save();
    assert_eq!(home.message(), "File saved. The song is no longer a duet.");
    assert_eq!(titles(&root), ["Both", "Two"]);

    // The other way round, the chart that is edited can be the one that goes.
    fs::write(folder.join("0.txt"), SONG.replace("Both", "First")).unwrap();
    home.toggle_duet();
    home.save();
    assert_eq!(titles(&root), ["First", "Both"]);
    home.toggle_duet();
    home.save();
    let others = "The folder has more than one solo song now. From the next start on, the \
                  song list shows only 0.txt of them.";
    let message = home.message();
    assert!(message.ends_with(others), "{message}");
    assert_eq!(titles(&root), ["First", "Two"]);
}

#[test]
fn nothing_goes_if_every_version_is_shown() {
    let mut home = home(&[("song", SONG)]);
    fs::write(home.chart("song").with_file_name("b.txt"), DUET).unwrap();
    home.app.settings.every_version = true;
    home.open();
    home.toggle_duet();
    home.save();
    let text = "File saved. As a duet the song no longer appears in Challenge, party and Medley.";
    assert_eq!(home.message(), text);
}

/// Another program made the duet, and it is not news of this save.
#[test]
fn a_duet_that_was_read_again_is_saved_without_a_word() {
    let mut home = home(&[("song", SONG)]);
    let file = home.chart("song");
    fs::write(file.with_file_name("b.txt"), DUET).unwrap();
    home.open();
    fs::write(&file, DUET).unwrap();
    home.press(ModifiersState::empty(), KeyCode::KeyR, Some('r'));
    home.wait("read", |app| {
        let editor = app.editor.as_ref().unwrap().editor().unwrap();
        editor.doc().is_duet()
    });
    home.ctrl(KeyCode::ArrowUp);
    home.save();
    assert_eq!(home.message(), "File saved");
    assert!(home.app.game.library[0].facts.duet);
}

#[test]
fn a_chart_with_notes_for_one_part_is_a_solo_song() {
    let first = DUET.split("P2").next().unwrap().to_string() + "P2\nE\n";
    let second = DUET.replace(": 0 4 0 La\n: 4 4 2  li\n- 10\n: 20 4 0 Lo\n", "");
    for (chart, notes) in [(first, 3), (second, 2)] {
        let mut home = home(&[("one", &chart)]);
        home.open();
        let voices = &home.editor().doc().voices;
        let count = voices[0].lines.iter().map(|line| line.notes.len());
        assert_eq!((voices.len(), count.sum::<usize>()), (1, notes));
        home.save();
        assert_eq!(
            (home.read("one"), home.message()),
            (chart, "File saved".into())
        );
        // A second voice can be made as in every other solo song.
        home.toggle_duet();
        home.press(SHIFT, KeyCode::ArrowDown, None);
        home.ctrl(KeyCode::ArrowDown);
        home.save();
        assert!(home.app.game.library[0].facts.duet, "{}", home.message());
        let song = rsing_format::read_song(home.chart("one")).unwrap();
        let sung = |part| {
            let lines = song.voice(part).lines.clone();
            let notes = lines.into_iter().flat_map(|line| line.notes);
            notes.map(|note| note.pitch).collect::<Vec<_>>()
        };
        let (one, two) = (sung(Part::One), sung(Part::Two));
        assert_eq!((one.len(), one[0] - 1), (notes, two[0]));
        assert_eq!(one[1..], two[1..]);
        home.leave();
    }
}

#[test]
fn unsaved_duets_are_offered_the_next_time() {
    let mut home = home(&[("one", CHART)]);
    home.open();
    home.toggle_duet();
    home.press(SHIFT, KeyCode::ArrowDown, None);
    home.ctrl(KeyCode::ArrowUp);
    home.leave();
    assert_eq!(home.read("one"), CHART);
    home.open();
    assert!(!home.editor().doc().is_duet());
    home.fetch();
    let voices = &home.editor().doc().voices;
    assert_eq!(voices.len(), 2);
    let pitch = |voice: usize| voices[voice].lines[0].notes[0].pitch;
    assert_eq!([pitch(0), pitch(1)], [0, 1]);
}

// The mouse

#[test]
fn clicks_and_the_wheel_change_the_voice() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    assert_eq!(home.editor().place(), of(0, 0, 0));
    let click = |home: &mut Home, target| {
        home.app.mouse_action(Action::Editor(target));
        home.editor().place()
    };
    // Every target of a voice leads into it.
    let line = Target::Line { voice: 1, line: 1 };
    assert_eq!(click(&mut home, line), of(1, 1, 0));
    let note = Target::Note(of(0, 0, 1));
    assert_eq!(click(&mut home, note), of(0, 0, 1));
    let syllable = Target::Syllable(of(1, 1, 0));
    assert_eq!(click(&mut home, syllable), of(1, 1, 0));
    // So does the free part of its fields, with the cursor where it was.
    let free = [Edit::GoToVoice1, Edit::GoToVoice2].map(Action::EditorCommand);
    home.app.mouse_action(free[0]);
    assert_eq!(home.editor().place(), of(0, 0, 1));
    home.app.mouse_action(free[1]);
    assert_eq!(home.editor().place(), of(1, 1, 0));

    // The wheel turns the lines of the voice below the pointer.
    let mut wheel = |action: Option<Action>, steps: f32| {
        let area = Rect::new(0.0, 0.0, 9.0, 9.0);
        let hit = action.map(|action| rsing_ui::pointer::HitRegion::new(area, action));
        home.app.hit_regions = hit.into_iter().collect();
        home.app.hit_screen = Some(AppState::Editor);
        home.app.pointer.position = Some([4.0, 4.0]);
        let delta = winit::event::MouseScrollDelta::LineDelta(0.0, -steps);
        home.app.mouse_wheel(delta);
        home.editor().place()
    };
    assert_eq!(wheel(Some(Action::Editor(note)), 1.0), of(0, 1, 0));
    assert_eq!(wheel(Some(free[1]), -1.0), of(1, 0, 0));
    assert_eq!(wheel(None, 1.0), of(1, 1, 0));
    let play = Action::EditorCommand(Edit::PlayLineSong);
    assert_eq!(wheel(Some(play), -1.0), of(1, 0, 0));
    assert_eq!(wheel(Some(Action::Editor(line)), 1.0), of(1, 1, 0));
}

/// Every point in the fields of a voice means that voice, and whatever lies
/// there gets the clicks before the field itself.
#[test]
fn the_fields_of_a_voice_lead_to_it() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    let mut home = home(&[("one", DUET)]);
    home.open();
    let layout = rsing_ui::editor::layout::EditorLayout::new(1280.0, 720.0, true);
    for active in [0, 1, 0] {
        let hits = targets(&home.app, Duration::ZERO, &gpu, &mut text);
        for (voice, fields) in layout.voices().enumerate() {
            let mut free = 0;
            let fields = [fields.staff, fields.overview, fields.lyrics];
            for (field, step) in fields
                .into_iter()
                .flat_map(|f| (1..80).map(move |i| (f, i)))
            {
                let (x, y) = (field.x + field.w * step as f32 / 80.0, field.centery());
                let y = y + field.h * 0.4 * (step % 3 - 1) as f32;
                match rsing_ui::pointer::hit_test(&hits, [x, y]).map(|hit| hit.action) {
                    Some(Action::Editor(target)) => assert_eq!(target.place().voice, voice),
                    Some(Action::EditorCommand(command)) => {
                        assert_eq!(command, [Edit::GoToVoice1, Edit::GoToVoice2][voice]);
                        free += 1;
                    }
                    None => assert_eq!(voice, active, "nothing happens at {x} {y}"),
                    other => panic!("{other:?}"),
                }
            }
            assert_eq!(free > 50, voice != active, "{free}");
        }
        for (i, hit) in hits.iter().enumerate() {
            if matches!(hit.action, Action::Editor(_)) {
                let center = [hit.rect.centerx(), hit.rect.centery()];
                assert_eq!(rsing_ui::pointer::hit_index(&hits, center), Some(i));
            }
        }
        let other = [Edit::GoToVoice1, Edit::GoToVoice2][1 - active];
        home.app.mouse_action(Action::EditorCommand(other));
    }
    // A solo song has no other voice.
    home.toggle_duet();
    let hits = targets(&home.app, Duration::ZERO, &gpu, &mut text);
    let change = [Edit::GoToVoice1, Edit::GoToVoice2].map(Action::EditorCommand);
    assert!(hits.iter().all(|hit| !change.contains(&hit.action)));
}

/// The names of the older tags count as in the rest of the game.
#[test]
fn both_voices_are_named_beside_their_text() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    let mut drawn = |tags: &str| {
        let mut home = home(&[("one", &format!("{tags}{DUET}"))]);
        home.open();
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let (mut list, mut hits) = (DrawList::new(), Vec::new());
        let session = home.app.editor.as_deref().unwrap();
        let (setup, focus) = (&home.app.editor_setup, home.app.dialog_focus);
        let (w, h) = (1280.0, 720.0);
        draw(
            session,
            setup,
            focus,
            Duration::ZERO,
            &gpu,
            &mut text,
            &mut list,
            w,
            h,
            &mut hits,
        );
        format!("{:?}", list.items)
    };
    let names = ["", "#P1:Kim\n", "#P2:Kim\n", "#P1:Kim\n#P2:Lee\n"].map(&mut drawn);
    for (i, name) in names.iter().enumerate() {
        assert!(!names[..i].contains(name), "{i}");
    }
    assert_eq!(drawn("#DUETSINGERP1:Kim\n"), names[1]);
    assert_eq!(
        drawn("#P1:Kim\n#DUETSINGERP2:Lee\n#DUETSINGERP1:Old\n"),
        names[3]
    );
}

/// The long row of a voice stays where it is during a double click, even if the
/// first click comes from the other voice.
#[test]
fn a_double_click_in_a_long_row_of_the_other_voice_hits_one_syllable() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut text = TextRenderer::new();
    let notes: String = (0..40)
        .map(|i| format!(": {} 3 0  syllable{i}\n", 4 * i))
        .collect();
    let head = DUET.split("P1").next().unwrap();
    let mut home = home(&[("one", &format!("{head}P1\n{notes}P2\n{notes}E\n"))]);
    home.open();
    let mut clicked = 0;
    for voice in [1, 0, 1] {
        // The cursors are far apart, so the rows show different parts.
        for (voice, note) in [(voice, 25), (1 - voice, 3)] {
            home.app.editor_click(Target::Note(of(voice, 0, note)));
        }
        let hits = targets(&home.app, Duration::ZERO, &gpu, &mut text);
        let row = hits.into_iter().filter(
            |hit| matches!(hit.action, Action::Editor(Target::Syllable(p)) if p.voice == voice),
        );
        for hit in row.collect::<Vec<_>>() {
            home.app.editor_click(Target::Note(of(voice, 0, 25)));
            // The last click on a syllable was in the other voice.
            home.app.editor_click(Target::Syllable(of(1 - voice, 0, 3)));
            let now = first_click(&mut home, hit.action);
            let point = [hit.rect.centerx(), hit.rect.centery()];
            let hits = targets(&home.app, now, &gpu, &mut text);
            let second = rsing_ui::pointer::hit_test(&hits, point).unwrap();
            assert_eq!(second.action, hit.action);
            // Drawing takes long on a busy computer.
            let now = home.app.pointer_epoch.elapsed();
            let clicks = &mut home.app.editor.as_mut().unwrap().clicks;
            clicks.forget();
            clicks.click(hit.action, now);
            home.app.mouse_action(second.action);
            assert_eq!(*home.editor().mode(), Mode::Text);
            assert_eq!(
                Action::Editor(Target::Syllable(home.editor().place())),
                hit.action
            );
            home.key(KeyCode::Enter);
            clicked += 1;
        }
    }
    assert!(clicked > 12, "{clicked}");
}

/// Two clicks on one syllable of the other voice edit it, also while text is
/// typed in this one.
#[test]
fn a_double_click_edits_the_text_of_the_other_voice() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    let syllable = Action::Editor(Target::Syllable(of(1, 0, 0)));
    home.app.mouse_action(syllable);
    assert_eq!(*home.editor().mode(), Mode::Normal);
    home.app.mouse_action(syllable);
    assert_eq!(*home.editor().mode(), Mode::Text);
    home.press(ModifiersState::empty(), KeyCode::KeyA, Some('a'));
    home.press(SHIFT, KeyCode::ArrowUp, None);
    assert_eq!(
        (home.editor().voice(), home.editor().mode()),
        (0, &Mode::Text)
    );
    home.press(ModifiersState::empty(), KeyCode::KeyB, Some('b'));
    home.key(KeyCode::Enter);
    let text = |voice: usize| &*home.editor().doc().voices[voice].lines[0].notes[0].text;
    assert_eq!([text(0), text(1)], ["Lab", "Heya"]);
}

/// The window of an input method opens at the text that is typed.
#[test]
fn accents_are_composed_in_the_voice_that_is_typed() {
    let mut home = home(&[("one", DUET)]);
    home.open();
    for (w, h) in [(1280.0, 720.0), (640.0, 360.0)] {
        let field = |home: &Home, voice| {
            let duet = home.editor().doc().is_duet();
            let layout = rsing_ui::editor::layout::EditorLayout::new(w, h, duet);
            let mut voices = layout.voices().copied();
            voices.nth(voice).unwrap().lyrics
        };
        for (key, voice) in [(KeyCode::ArrowUp, 0), (KeyCode::ArrowDown, 1)] {
            home.press(SHIFT, key, None);
            let area = typed_at(home.editor(), w, h).unwrap();
            let field = field(&home, voice);
            assert_eq!(
                (area.x, area.y, area.h),
                (field.centerx(), field.y, field.h)
            );
        }
        home.toggle_duet();
        let area = typed_at(home.editor(), w, h).unwrap();
        assert_eq!(area.y, field(&home, 0).y);
        home.ctrl(KeyCode::KeyZ);
    }
}
