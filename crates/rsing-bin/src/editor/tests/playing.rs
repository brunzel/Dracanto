//! Playing in the whole program, on a loudspeaker that the test turns by hand.
//! One beat of the chart lasts 50 ms, so its first line is over after 700 ms,
//! the second one goes from 1000 to 2000 ms, and the last one to 2700 ms.

use super::*;
use rsing_audio::{Bench, SongClock};
use rsing_format::NoteType;
use rsing_ui::editor::Range;

const RATE: u32 = 48_000;
pub(super) const BEAT: f64 = 50.0;
const SONG_HZ: f64 = 3_300.0;
const CLICK_HZ: f64 = 1_800.0;
const SONG_MS: usize = 3_000;

pub(super) const SHIFT: ModifiersState = ModifiersState::SHIFT;
pub(super) const CTRL: ModifiersState = ModifiersState::CONTROL;
pub(super) const ALT: ModifiersState = ModifiersState::ALT;

/// A steady sine in both channels, not to be mistaken for a tone.
fn song(rate: u32, ms: usize) -> Vec<u8> {
    let frames = rate as usize / 1000 * ms;
    let mut samples = Vec::with_capacity(4 * frames);
    for frame in 0..frames {
        let phase = std::f64::consts::TAU * SONG_HZ * frame as f64 / f64::from(rate);
        let sample = ((phase.sin() * 16_000.0) as i16).to_le_bytes();
        samples.extend([sample, sample].concat());
    }
    let mut file = b"RIFF".to_vec();
    file.extend((36 + samples.len() as u32).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
    file.extend(rate.to_le_bytes());
    file.extend((4 * rate).to_le_bytes());
    file.extend(b"\x04\0\x10\0data");
    file.extend((samples.len() as u32).to_le_bytes());
    file.extend(samples);
    file
}

/// Strength of one frequency, 1 for a sine at full level.
fn strength(samples: &[f32], hz: f64) -> f64 {
    let (mut re, mut im) = (0.0, 0.0);
    for (i, sample) in samples.iter().enumerate() {
        let phase = std::f64::consts::TAU * hz * i as f64 / f64::from(RATE);
        re += f64::from(*sample) * phase.cos();
        im += f64::from(*sample) * phase.sin();
    }
    2.0 * f64::hypot(re, im) / samples.len() as f64
}

/// Whether a frequency is heard. Songs are brought to the same loudness, so this
/// one is quiet at half volume.
fn sounds(samples: &[f32], hz: f64) -> bool {
    let strength = strength(samples, hz);
    let unclear = (0.007..0.014).contains(&strength);
    assert!(!unclear, "{strength} at {hz} Hz");
    strength > 0.01
}

/// The frequency of a note; 0 is C4.
pub(super) fn hz(pitch: i32) -> f64 {
    440.0 * 2f64.powf(f64::from(pitch - 9) / 12.0)
}

/// An open song and its loudspeaker.
pub(super) struct Studio {
    pub(super) home: Home,
    pub(super) bench: Bench,
    stream: usize,
}

impl std::ops::Deref for Studio {
    type Target = Home;
    fn deref(&self) -> &Home {
        &self.home
    }
}

impl std::ops::DerefMut for Studio {
    fn deref_mut(&mut self) -> &mut Home {
        &mut self.home
    }
}

pub(super) fn studio(chart: &str) -> Studio {
    studio_with(chart, SONG_MS)
}

pub(super) fn studio_with(chart: &str, song_ms: usize) -> Studio {
    let mut home = home(&[("one", chart)]);
    let song = song(32_000, song_ms);
    fs::write(home.chart("one").with_file_name("a.wav"), song).unwrap();
    let bench = home.app.editor_setup.bench.clone();
    // The piano would come in whenever it is decoded.
    home.app.settings.singing.editor_piano = false;
    Studio {
        home,
        bench,
        stream: 0,
    }
}

/// Open and decoded.
pub(super) fn ready(chart: &str) -> Studio {
    let mut studio = studio(chart);
    studio.get_ready();
    studio
}

impl Studio {
    pub(super) fn get_ready(&mut self) {
        self.open();
        self.await_song();
        self.await_output(0);
    }

    fn await_song(&mut self) {
        self.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    }

    fn await_output(&mut self, stream: usize) {
        let (bench, open) = (self.bench.clone(), format!("open {stream}"));
        self.wait("the output", |_| bench.events().contains(&open));
        self.stream = stream;
    }

    pub(super) fn await_silence(&mut self) {
        self.wait("the end", |app| !app.editor.as_ref().unwrap().plays());
    }

    /// What the loudspeaker plays in the next `ms`, from its left side.
    pub(super) fn render(&self, ms: f64) -> Vec<f32> {
        let frames = (ms * f64::from(RATE) / 1000.0).round() as usize;
        let both = self.bench.render(self.stream, frames, RATE, 2);
        both.chunks(2).map(|frame| frame[0]).collect()
    }

    /// The same, and the pictures until it was heard.
    pub(super) fn hear(&mut self, ms: f64) -> Vec<f32> {
        let heard = self.render(ms);
        let clock = self.clock();
        self.wait("the loudspeaker", |_| {
            clock.display_ms() >= clock.position_ms()
        });
        self.app.update_editor();
        heard
    }

    pub(super) fn clock(&self) -> Arc<SongClock> {
        self.session().sound.clock().clone()
    }

    pub(super) fn chord(&mut self, held: &[ModifiersState], code: KeyCode) {
        let held = held.iter().fold(ModifiersState::empty(), |a, b| a | *b);
        self.press(held, code, None);
    }

    pub(super) fn plays(&self) -> bool {
        self.session().plays()
    }
}

#[test]
fn a_line_is_heard_while_the_cursor_goes_along_and_comes_back() {
    let mut studio = ready(CHART);
    studio.app.editor_click(Target::Note(at(1, 1)));
    studio.key(KeyCode::KeyP);
    assert_eq!(studio.cursor(), (1, 0));
    for (ms, note) in [(100.0, 0), (150.0, 0), (100.0, 1), (300.0, 2)] {
        let heard = studio.hear(ms);
        assert!(sounds(&heard, SONG_HZ));
        assert_eq!(studio.cursor(), (1, note));
    }
    // To its end and no further.
    studio.hear(500.0);
    assert!(!studio.plays());
    assert_eq!(studio.cursor(), (1, 1));
    assert!(studio.hear(50.0).iter().all(|sample| *sample == 0.0));
    assert_eq!(studio.cursor(), (1, 1));
    assert_eq!(studio.message(), "");
    assert_eq!(studio.read("one"), CHART);
}

#[test]
fn the_settings_choose_the_piano_or_the_even_tone() {
    for piano in [true, false] {
        let mut studio = studio(CHART);
        studio.app.settings.singing.editor_piano = piano;
        studio.get_ready();
        assert_eq!(studio.session().sound.is_piano(), piano);
    }
}

#[test]
fn the_song_plays_to_its_end_and_leaves_the_cursor_there() {
    let mut studio = ready(CHART);
    studio.chord(&[ALT], KeyCode::KeyP);
    for (ms, place) in [
        (350.0, (0, 1)),
        // The break at 800 ms is over, the next note begins at 1000 ms.
        (500.0, (1, 0)),
        (800.0, (1, 2)),
        (900.0, (2, 0)),
    ] {
        studio.hear(ms);
        assert_eq!(studio.cursor(), place);
        assert!(studio.plays());
    }
    studio.hear(SONG_MS as f64);
    assert!(!studio.plays());
    assert_eq!(studio.cursor(), (2, 0));
    assert_eq!(studio.clock().position_ms(), SONG_MS as f64);
}

/// Both voices sing during the first 400 ms, on different pitches. The next line
/// begins at 900 ms in part 1 and at 1400 ms in part 2.
const DUET: &str = "#TITLE:Two\n#ARTIST:Synthetic\n#BPM:300\n#GAP:0\n#AUDIO:a.wav\n\
    P1\n: 0 4 0 La\n: 4 4 2  li\n- 18\n: 20 4 0 Lo\n\
    P2\n: 2 6 9 Hey\n- 28\n: 30 4 11 Ho\nE\n";

#[test]
fn only_the_active_voice_is_heard_and_both_cursors_follow_the_song() {
    let mut studio = ready(DUET);
    let line = |studio: &Studio, voice: usize| studio.editor().cursor(voice).line;
    for (voice, key, own, other, from_ms) in [
        (0, KeyCode::ArrowUp, 0, 9, 0.0),
        (1, KeyCode::ArrowDown, 9, 0, 100.0),
    ] {
        studio.chord(&[SHIFT], key);
        assert_eq!(studio.editor().voice(), voice);
        // One line: its clicks and tones begin with its own first note.
        studio.chord(&[CTRL, SHIFT], KeyCode::KeyP);
        let take = studio.editor().playing().unwrap().take();
        assert_eq!(take.from_ms, from_ms);
        assert!(strength(&studio.render(10.0), CLICK_HZ) > 0.05);
        let heard = studio.render(80.0);
        assert!(sounds(&heard, SONG_HZ));
        assert!(sounds(&heard, hz(own)) && !sounds(&heard, hz(other)));
        studio.hear(400.0);
        assert!(!studio.plays());
        assert_eq!([line(&studio, 0), line(&studio, 1)], [0, 0]);

        // To the end of the song: the other voice goes along without a sound.
        studio.chord(&[ALT, SHIFT], KeyCode::KeyP);
        for (until_ms, lines) in [(700.0, [0, 0]), (1_100.0, [1, 0]), (1_600.0, [1, 1])] {
            let position = studio.clock().position_ms();
            studio.hear(until_ms - position);
            assert_eq!([line(&studio, 0), line(&studio, 1)], lines, "{until_ms}");
            assert_eq!(studio.editor().voice(), voice);
        }
        let heard = studio.render(50.0);
        assert_eq!(sounds(&heard, hz(11)), voice == 1);
        studio.hear(SONG_MS as f64);
        assert!(!studio.plays());
        // Back to the beginning in both of them.
        studio.app.editor_click(Target::Line {
            voice: 1 - voice,
            line: 0,
        });
        studio.app.editor_click(Target::Line { voice, line: 0 });
    }
}

/// A new duet and one that is dissolved are heard at once.
#[test]
fn the_voice_of_a_new_duet_can_be_played() {
    let mut studio = ready(CHART);
    let both = ModifiersState::CONTROL | SHIFT;
    studio.press(both, KeyCode::KeyD, None);
    studio.chord(&[SHIFT], KeyCode::ArrowDown);
    (0..7).for_each(|_| studio.ctrl(KeyCode::ArrowUp));
    studio.chord(&[SHIFT], KeyCode::Space);
    studio.render(10.0);
    assert!(sounds(&studio.render(80.0), hz(7)));
    studio.press(both, KeyCode::KeyD, None);
    assert!(!studio.plays());
    studio.chord(&[SHIFT], KeyCode::Space);
    studio.render(10.0);
    let heard = studio.render(80.0);
    assert!(strength(&heard, hz(0)) > 10.0 * strength(&heard, hz(7)));
}

#[test]
fn every_way_to_play_reaches_the_loudspeaker() {
    let medley = "#MEDLEYSTARTBEAT:26\n#MEDLEYENDBEAT:40\n#AUDIO";
    let mut studio = ready(&CHART.replace("#AUDIO", medley));
    use KeyCode::{KeyJ, KeyN, KeyP, KeyV, Space};
    for (held, code, from_beat, range, song, tone, click) in [
        (&[][..], Space, 26, Range::Note, true, false, false),
        (&[SHIFT], Space, 26, Range::Note, false, true, false),
        (&[CTRL, SHIFT], Space, 26, Range::Note, true, true, false),
        (&[], KeyP, 20, Range::Line, true, false, true),
        (&[SHIFT], KeyP, 20, Range::Line, false, true, true),
        (&[CTRL, SHIFT], KeyP, 20, Range::Line, true, true, true),
        (&[ALT], KeyP, 20, Range::Rest, true, false, true),
        (&[ALT, SHIFT], KeyP, 20, Range::Rest, false, true, true),
        (&[CTRL, ALT, SHIFT], KeyP, 20, Range::Rest, true, true, true),
        (&[ALT], KeyJ, 26, Range::Medley, true, false, false),
        // Without a video the song is heard all the same.
        (&[], KeyV, 20, Range::Rest, true, false, false),
        (&[SHIFT], KeyV, 20, Range::Rest, true, false, true),
        (&[SHIFT], KeyN, 20, Range::Line, true, false, false),
        (&[ALT], KeyN, 20, Range::Rest, true, false, false),
    ] {
        studio.app.editor_click(Target::Note(at(1, 1)));
        studio.chord(held, code);
        let name = format!("{held:?} {code:?} {}", studio.message());
        let playing = studio.editor().playing().expect(&name);
        assert_eq!(playing.range(), range, "{name}");
        let from_ms = playing.take().from_ms;
        assert_eq!(from_ms, f64::from(from_beat) * BEAT, "{name}");
        // The fade of the take before is over after 5 ms.
        let begin = studio.render(10.0);
        let heard = studio.render(80.0);
        let pitch = if from_beat == 26 { 2 } else { 0 };
        assert_eq!(sounds(&heard, SONG_HZ), song, "{name}");
        assert_eq!(sounds(&heard, hz(pitch)), tone, "{name}");
        assert_eq!(strength(&begin, CLICK_HZ) > 0.05, click, "{name}");
    }
}

#[test]
fn a_changed_note_is_heard_with_the_next_press() {
    let mut studio = ready(CHART);
    studio.chord(&[SHIFT], KeyCode::KeyP);
    assert!(strength(&studio.render(150.0), hz(0)) > 0.1);
    studio.ctrl(KeyCode::ArrowUp);
    assert_eq!(studio.pitch(), 1);
    assert!(!studio.plays());
    studio.chord(&[SHIFT], KeyCode::KeyP);
    assert_eq!(studio.editor().playing().unwrap().at_ms(), 0.0);
    // The old tone fades for 5 ms, then only the new one is there.
    studio.render(10.0);
    let heard = studio.render(180.0);
    assert!(strength(&heard, hz(1)) > 0.1);
    assert!(strength(&heard, hz(0)) < 0.1 * strength(&heard, hz(1)));
}

#[test]
fn marks_and_times_change_while_the_take_goes_on() {
    let mut studio = ready(CHART);
    studio.chord(&[CTRL, SHIFT], KeyCode::KeyP);
    studio.hear(110.0);
    let before = studio.clock().position_ms();
    // The gap grows by 50 ms: the second note begins at 250 instead of 200 ms.
    for _ in 0..5 {
        studio.key(KeyCode::Digit0);
    }
    assert_eq!(studio.editor().doc().gap_ms(), 50.0);
    assert_eq!(studio.clock().position_ms(), before);
    let heard = studio.render(180.0);
    let part = |from: f64, to: f64| {
        let frame = |ms: f64| ((ms - before) * f64::from(RATE) / 1000.0) as usize;
        &heard[frame(from)..frame(to)]
    };
    assert!(strength(part(190.0, 240.0), hz(0)) > 0.08);
    assert!(strength(part(200.0, 210.0), CLICK_HZ) < 0.03);
    assert!(strength(part(250.0, 260.0), CLICK_HZ) > 0.08);
    assert!(strength(part(255.0, 285.0), hz(2)) > 0.08);
    // The song itself goes on evenly.
    let level = strength(part(120.0, 180.0), SONG_HZ);
    let after = strength(part(190.0, 240.0), SONG_HZ);
    assert!((after / level - 1.0).abs() < 0.05, "{after} after {level}");
    studio.hear(1.0);
    assert_eq!(studio.cursor(), (0, 1));
    // The note that is heard gets the mark.
    studio.key(KeyCode::KeyG);
    assert!(studio.plays());
    let kind = studio.editor().doc().voices[0].lines[0].notes[1].kind;
    assert!(kind.golden());
}

#[test]
fn the_song_starts_at_half_volume_and_only_its_volume_changes() {
    let mut studio = ready(CHART);
    let level = |studio: &mut Studio| {
        studio.chord(&[CTRL, SHIFT], KeyCode::KeyP);
        studio.render(40.0);
        let heard = studio.render(100.0);
        (strength(&heard, SONG_HZ), strength(&heard, hz(0)))
    };
    assert_eq!(studio.editor().volume(), 50);
    let (song, tone) = level(&mut studio);
    // While it plays, too.
    studio.key(KeyCode::PageUp);
    assert_eq!(studio.message(), "Song volume: 55 %");
    assert!(studio.plays());
    studio.render(30.0);
    let louder = strength(&studio.render(20.0), SONG_HZ);
    assert!((louder / song - 1.1).abs() < 0.03, "{louder} after {song}");
    for _ in 0..9 {
        studio.key(KeyCode::PageUp);
    }
    assert_eq!(studio.editor().volume(), 100);
    let (whole, same) = level(&mut studio);
    assert!((whole / song - 2.0).abs() < 0.02, "{whole} after {song}");
    assert!((same / tone - 1.0).abs() < 0.02, "{same} after {tone}");
}

#[test]
fn the_first_arrow_silences_the_line_and_the_clock_means_nothing_then() {
    let mut studio = ready(CHART);
    studio.app.editor_click(Target::Note(at(1, 1)));
    studio.key(KeyCode::KeyP);
    studio.hear(700.0);
    assert_eq!(studio.cursor(), (1, 2));
    studio.key(KeyCode::ArrowRight);
    assert_eq!(studio.cursor(), (1, 1));
    studio.render(5.1);
    assert!(studio.render(100.0).iter().all(|sample| *sample == 0.0));
    for _ in 0..3 {
        studio.app.update_editor();
    }
    assert_eq!(studio.cursor(), (1, 1));
    studio.key(KeyCode::ArrowRight);
    assert_eq!(studio.cursor(), (1, 2));
    // A click elsewhere stops as well.
    studio.key(KeyCode::KeyP);
    let last = Target::Line { voice: 0, line: 2 };
    studio.app.editor_click(last);
    assert!(!studio.plays());
    studio.render(5.1);
    assert!(studio.render(20.0).iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_cursor_runs_ahead_of_the_sound_for_a_late_television() {
    for (offset, place) in [(0, (0, 0)), (120, (0, 1)), (-120, (0, 0))] {
        let mut studio = ready(CHART);
        studio.app.settings.picture_offset_ms = offset;
        studio.key(KeyCode::KeyP);
        studio.hear(150.0);
        assert_eq!(studio.cursor(), place, "{offset}");
        let expected = 150.0 + offset as f64;
        let shown = studio.editor().playing().unwrap().at_ms();
        assert!((shown - expected).abs() < 1.0, "{shown}");
        studio.hear(600.0);
        assert!(!studio.plays());
    }
}

/// Alt+P in the second note, until the player has heard so much of the song.
fn heard_with(offset: i64, heard_ms: f64) -> Studio {
    let mut studio = ready(CHART);
    studio.app.settings.picture_offset_ms = offset;
    studio.app.editor_click(Target::Note(at(0, 1)));
    studio.chord(&[ALT], KeyCode::KeyP);
    // With a negative offset the sound comes late, not the picture.
    studio.hear(heard_ms - offset.min(0) as f64);
    studio
}

#[test]
fn whatever_the_picture_shows_the_player_answers_to_the_sound() {
    // The picture is at another note here, or even in another line.
    let shown = [
        (-120, [(0, 0), (0, 2), (1, 0)]),
        (0, [(0, 0), (0, 2), (1, 0)]),
        (120, [(0, 1), (1, 0), (1, 1)]),
        (300, [(0, 2), (1, 0), (1, 1)]),
    ];
    for (offset, [first, second, third]) in shown {
        let mut studio = heard_with(offset, 150.0);
        assert_eq!(studio.cursor(), first, "{offset}");
        studio.key(KeyCode::KeyG);
        assert!(studio.plays());
        let notes = &studio.editor().doc().voices[0].lines[0].notes;
        let golden: Vec<_> = notes.iter().map(|note| note.kind.golden()).collect();
        assert_eq!(golden, [true, false, true], "{offset}");
        // The picture goes on where it was.
        studio.app.update_editor();
        assert_eq!(studio.cursor(), first, "{offset}");

        // Before the break is heard the line is not over.
        let mut studio = heard_with(offset, 750.0);
        assert_eq!(studio.cursor(), second, "{offset}");
        studio.key(KeyCode::ArrowRight);
        assert_eq!(studio.cursor(), (0, 1), "{offset}");
        let mut studio = heard_with(offset, 750.0);
        studio.app.editor_wheel(1);
        assert_eq!(studio.cursor(), (1, 0), "{offset}");

        let mut studio = heard_with(offset, 1_250.0);
        assert_eq!(studio.cursor(), third, "{offset}");
        studio.key(KeyCode::ArrowRight);
        studio.key(KeyCode::Space);
        let from_ms = studio.editor().playing().unwrap().take().from_ms;
        assert_eq!(from_ms, 1_000.0, "{offset}");
    }
}

#[test]
fn a_late_television_does_not_see_the_song_before_it_begins() {
    let mut studio = ready(CHART);
    studio.app.settings.picture_offset_ms = 300;
    studio.key(KeyCode::KeyP);
    // The device has not asked for a sample yet.
    studio.app.update_editor();
    assert_eq!(studio.editor().playing().unwrap().at_ms(), 0.0);
    assert_eq!(studio.cursor(), (0, 0));
    studio.hear(10.0);
    assert_eq!(studio.cursor(), (0, 1));
}

#[test]
fn what_the_device_has_taken_is_not_heard_yet() {
    let mut studio = ready(CHART);
    studio.key(KeyCode::KeyP);
    // Two notes at once. The second one is heard in 200 ms; the computer may be
    // slow, so compare with the clock afterwards.
    studio.render(240.0);
    assert_eq!(studio.clock().position_ms(), 240.0);
    studio.app.update_editor();
    let shown_ms = studio.editor().playing().unwrap().at_ms();
    assert!(shown_ms <= studio.clock().display_ms(), "{shown_ms}");
    studio.key(KeyCode::KeyF);
    let heard_ms = studio.clock().display_ms();
    let notes = &studio.editor().doc().voices[0].lines[0].notes;
    let marked = notes.iter().find(|note| note.kind == NoteType::Freestyle);
    let begins_ms = marked.unwrap().start as f64 * BEAT;
    assert!(begins_ms <= heard_ms, "{begins_ms} at {heard_ms}");
}

#[test]
fn the_last_note_is_reached_however_late_the_sound_is() {
    // The last line begins 250 ms before the end of the song.
    let chart = CHART.replace("E\n", "- 55\n: 56 2 7 Bye\nE\n");
    let mut studio = ready(&chart);
    studio.app.settings.picture_offset_ms = -300;
    studio.chord(&[ALT], KeyCode::KeyP);
    studio.hear(SONG_MS as f64 - 1.0);
    assert_eq!(studio.cursor(), (2, 0));
    studio.hear(1.0);
    assert!(!studio.plays());
    assert_eq!(studio.cursor(), (3, 0));
}

#[test]
fn the_output_rests_when_nothing_was_heard_for_a_while() {
    let mut studio = ready(CHART);
    studio.chord(&[ALT], KeyCode::KeyP);
    studio.hear(100.0);
    studio.key(KeyCode::ArrowRight);
    studio.app.editor.as_mut().unwrap().sound.idle();
    studio.app.update_editor();
    studio.bench.await_event("pause 0");
    studio.key(KeyCode::KeyP);
    studio.bench.await_event("resume 0");
    assert!(sounds(&studio.hear(100.0), SONG_HZ));
}

#[test]
fn notes_and_lines_can_be_played_with_the_mouse() {
    let mut studio = ready(CHART);
    let note = Target::Note(at(1, 1));
    studio.app.editor_click(note);
    assert!(!studio.plays());
    studio.app.editor_click(note);
    let range = |studio: &Studio| {
        let playing = studio.editor().playing()?;
        Some((playing.range(), playing.take().from_ms))
    };
    assert_eq!(range(&studio), Some((Range::Note, 1_300.0)));
    // The button plays the line, also instead of the note, and again.
    for _ in 0..2 {
        let button = Action::EditorCommand(Edit::PlayLineSong);
        studio.app.mouse_action(button);
        assert_eq!(range(&studio), Some((Range::Line, 1_000.0)));
        studio.hear(50.0);
    }
    // While the song is about to be closed the buttons do nothing.
    studio.app.editor.as_mut().unwrap().leaving = true;
    let button = Action::EditorCommand(Edit::VolumeUp);
    studio.app.mouse_action(button);
    assert_eq!(studio.editor().volume(), 50);
}

#[test]
fn a_question_does_not_interrupt_and_leaving_fades_out() {
    let mut studio = ready(CHART);
    studio.chord(&[ALT], KeyCode::KeyP);
    studio.hear(100.0);
    studio.key(KeyCode::Escape);
    assert_eq!(studio.app.game.state, AppState::ConfirmEditor);
    studio.hear(150.0);
    assert_eq!(studio.cursor(), (0, 1));
    studio.key(KeyCode::Escape);
    assert!(studio.plays());
    let clock = studio.clock();
    studio.leave();
    let heard = studio.render(30.0);
    let loudest = |samples: &[f32]| samples.iter().fold(0f32, |a, b| a.max(b.abs()));
    assert!(loudest(&heard[..100]) > 0.01, "it fades");
    assert_eq!(loudest(&heard[300..]), 0.0);
    assert_eq!(clock.position_ms(), 250.0);
    studio.bench.await_event("close 0");
}

#[test]
fn quitting_is_silent_also_when_the_results_cannot_be_saved() {
    use rsing_library::stats::worker::{Worker as Database, Write};
    let mut studio = ready(CHART);
    // A folder is no database: the record waits for ever.
    let folder = studio.dir.path().to_path_buf();
    studio.app.statistics.worker = Some(Database::open(Some(folder)));
    studio.app.statistics.write(Write::Leave("one".into(), 0));
    studio.chord(&[ALT], KeyCode::KeyP);
    studio.hear(100.0);
    studio.app.request_statistics_quit();
    assert!(!studio.app.quit_requested && !studio.plays());
    studio.render(5.1);
    let silent = |studio: &Studio| studio.render(50.0).iter().all(|sample| *sample == 0.0);
    assert!(silent(&studio));
    // The editor still takes keys, until the wait is given up.
    studio.chord(&[ALT], KeyCode::KeyP);
    assert!(sounds(&studio.hear(100.0), SONG_HZ));
    studio.app.statistics.closing = Instant::now().checked_sub(Duration::from_secs(4));
    studio.app.poll_statistics();
    assert_eq!(studio.app.game.state, AppState::Stats);
    studio.app.update_editor();
    assert!(!studio.plays());
    studio.render(5.1);
    assert!(silent(&studio));
}

// When something is missing

#[test]
fn a_song_that_is_still_decoded_does_not_hold_up_the_editor() {
    let mut studio = studio(CHART);
    let (release, gate) = std::sync::mpsc::channel::<()>();
    studio.app.song_audio = song_audio::SongAudio::with_decoder(move |path| {
        gate.recv().ok();
        rsing_audio::decode_song(path).map(Arc::new)
    });
    studio.open();
    // The output of the song is there long before the song.
    studio.await_output(0);
    studio.key(KeyCode::KeyP);
    assert_eq!(studio.message(), "The song is still loading.");
    assert!(!studio.plays());
    studio.ctrl(KeyCode::ArrowUp);
    assert_eq!(studio.pitch(), 1);
    // The tones play already, and go on when the song is there.
    studio.chord(&[ALT, SHIFT], KeyCode::KeyP);
    assert!(strength(&studio.hear(150.0), hz(1)) > 0.1);
    release.send(()).unwrap();
    studio.await_song();
    assert!(studio.plays());
    let heard = studio.hear(200.0);
    assert!(strength(&heard[4_800..], hz(2)) > 0.1);
    assert!(!sounds(&heard, SONG_HZ));
    assert_eq!(studio.cursor(), (0, 1));
    studio.key(KeyCode::KeyP);
    studio.render(10.0);
    assert!(sounds(&studio.render(100.0), SONG_HZ));
    assert_eq!(studio.bench.events(), ["open 0"]);
}

#[test]
fn a_song_that_cannot_be_decoded_leaves_the_tones() {
    let mut studio = studio(CHART);
    fs::write(studio.chart("one").with_file_name("a.wav"), "no sound").unwrap();
    studio.open();
    studio.await_song();
    studio.await_output(0);
    for held in [&[][..], &[CTRL, SHIFT], &[ALT]] {
        studio.chord(held, KeyCode::KeyP);
        assert_eq!(studio.message(), "The song cannot be played.");
        assert!(!studio.plays());
    }
    studio.chord(&[SHIFT], KeyCode::KeyP);
    assert!(strength(&studio.hear(150.0), hz(0)) > 0.1);
    studio.ctrl(KeyCode::ArrowUp);
    assert_eq!(studio.pitch(), 1);
}

#[test]
fn without_a_loudspeaker_it_is_said_and_editing_goes_on() {
    let mut studio = studio(CHART);
    studio.bench.refuse(true);
    studio.open();
    studio.await_song();
    studio.app.editor_click(Target::Note(at(1, 2)));
    for _ in 0..2 {
        studio.key(KeyCode::KeyP);
        studio.await_silence();
        let text = "There is no sound output.";
        assert!(studio.message().starts_with(text), "{}", studio.message());
        assert_eq!(studio.cursor(), (1, 2));
    }
    studio.ctrl(KeyCode::ArrowUp);
    assert_eq!(studio.pitch(), 6);
    assert_eq!(studio.message(), "");
    studio.leave();
}

#[test]
fn a_take_goes_on_when_the_headphones_are_pulled_out() {
    let mut studio = ready(CHART);
    studio.key(KeyCode::KeyP);
    studio.hear(150.0);
    studio.bench.lose(0);
    studio.app.update_editor();
    studio.await_output(1);
    assert!(studio.plays());
    assert!(sounds(&studio.hear(100.0), SONG_HZ));
    assert_eq!(studio.cursor(), (0, 1));
    assert_eq!(studio.clock().position_ms(), 250.0);
    // If there is nothing else to play on, the line is over.
    studio.bench.refuse(true);
    studio.bench.lose(1);
    studio.await_silence();
    assert_eq!(studio.cursor(), (0, 0));
    assert!(studio.message().starts_with("There is no sound output."));
}

/// As many notes as the largest songs have.
fn large() -> String {
    let mut chart = CHART.split(": 0 4").next().unwrap().to_string();
    for note in 0..1_300 {
        let beat = 4 * note;
        if note > 0 && note % 12 == 0 {
            chart += &format!("- {beat}\n");
        }
        chart += &format!(": {beat} 4 {} la\n", note % 9);
    }
    chart + "E\n"
}

#[test]
fn a_press_is_heard_far_within_one_frame_also_in_the_largest_song() {
    // The device is slow to open. Nobody waits for it, not even the first press.
    let mut studio = studio(&large());
    studio.bench.open_takes(Duration::from_millis(400));
    let calm = Duration::from_millis(200);
    let started = Instant::now();
    studio.ctrl(KeyCode::KeyE);
    assert!(started.elapsed() < calm, "{:?}", started.elapsed());
    studio.await_open();
    let started = Instant::now();
    studio.chord(&[ALT, SHIFT], KeyCode::KeyP);
    assert!(started.elapsed() < calm, "{:?}", started.elapsed());
    studio.await_song();
    studio.await_output(0);

    // From the press to the call that starts the sound: the least of many, as
    // other programs may take the time away.
    let mut least = |name: &str, limit_ms, act: &dyn Fn(&mut Studio)| {
        let times = (0..40).map(|_| {
            let started = Instant::now();
            act(&mut studio);
            let time = started.elapsed();
            assert!(studio.plays(), "{name}");
            studio.render(2.0);
            time
        });
        let least = times.min().unwrap();
        println!("{name}: {least:?}");
        let limit = Duration::from_millis(limit_ms);
        assert!(least < limit, "{name}: {least:?}");
    };
    // A frame lasts 16 ms. Tests are not optimized; the game is far faster.
    least("P", 2, &|studio| studio.key(KeyCode::KeyP));
    least("Ctrl+Up P", 4, &|studio| {
        studio.ctrl(KeyCode::ArrowUp);
        studio.key(KeyCode::KeyP);
    });
    least("Ctrl+Alt+Shift+P", 12, &|studio| {
        studio.chord(&[CTRL, ALT, SHIFT], KeyCode::KeyP);
    });
    // Every click and every tone that is still to come gets another time.
    least("0 while it plays", 12, &|studio| {
        studio.key(KeyCode::Digit0)
    });
    least("a frame", 2, &|studio| studio.app.update_editor());
}
