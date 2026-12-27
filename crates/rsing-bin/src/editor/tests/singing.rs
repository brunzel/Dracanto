//! Singing notes in, in the whole program. The blocks of the microphone are
//! made here and go through the real recognition; no device is ever opened.

use super::playing::{hz, ready, studio, Studio, ALT, BEAT, CTRL, SHIFT};
use super::*;
use rsing_platform::mic::{Assignments, MicState};
use singer::Asked;

/// One block of the microphone.
const BLOCK_MS: f64 = 1000.0 * microphones::BLOCK_SIZE as f64 / microphones::SAMPLE_RATE as f64;

/// A voice at this pitch, or silence.
fn block(pitch: Option<f64>, level: f64) -> Vec<f32> {
    let hz = pitch.map_or(0.0, |pitch| hz(0) * 2f64.powf(pitch / 12.0));
    let step = std::f64::consts::TAU * hz / f64::from(microphones::SAMPLE_RATE);
    let samples = 0..microphones::BLOCK_SIZE;
    samples
        .map(|i| (level * (step * i as f64).sin()) as f32)
        .collect()
}

impl Studio {
    fn stand_in(&mut self) -> &mut singer::Input {
        &mut self.app.editor.as_mut().unwrap().singer.mic
    }

    /// What the program does with the microphone, each time since the last
    /// question, also after the song was closed.
    fn asked(&mut self) -> impl Fn() -> Vec<Asked> {
        let asked = self.stand_in().asked.clone();
        move || std::mem::take(&mut *asked.lock().unwrap())
    }

    /// One block while nothing plays.
    fn hum(&mut self, pitch: Option<f64>, level: f64) {
        self.stand_in().block = block(pitch, level);
        self.app.update_editor();
    }

    /// Sing along for so long. `melody` has a pitch for every beat of the song;
    /// it reaches the program as late as the settings say.
    fn sing(&mut self, ms: f64, melody: impl Fn(f64) -> Option<f64>) {
        let settings = &self.app.settings;
        let delay = settings.mic_delay_of(settings.channel_map.get(&0)) as f64;
        for _ in 0..(ms / BLOCK_MS).ceil() as usize {
            let arrives = self.clock().position_ms() + BLOCK_MS;
            let pitch = melody((arrives - delay) / BEAT);
            self.stand_in().block = block(pitch, 0.3);
            self.hear(BLOCK_MS);
        }
    }

    /// The recorded beats of a line with their pitches as whole numbers.
    fn recorded(&self, line: usize) -> Vec<(i64, i32)> {
        let track = self.editor().recorded(0, line);
        let whole = |(beat, pitch): (i64, f64)| (beat, pitch.round() as i32);
        track.into_iter().map(whole).collect()
    }

    fn mic(&mut self, state: MicState) {
        self.stand_in().state = state;
        self.app.update_editor();
    }
}

/// The second line of the chart, an octave too low, with a breath.
fn melody(beat: f64) -> Option<f64> {
    match beat {
        b if (20.0..24.0).contains(&b) => Some(-12.0),
        b if (26.0..30.0).contains(&b) => Some(-10.0),
        b if (32.0..40.0).contains(&b) => Some(-7.0),
        _ => None,
    }
}

/// What is recorded of it.
fn expected() -> Vec<(i64, i32)> {
    let notes = [(20..24, 0), (26..30, 2), (32..40, 5)];
    let beats = notes.map(|(beats, pitch)| beats.map(move |beat| (beat, pitch)));
    beats.into_iter().flatten().collect()
}

#[test]
fn a_note_gets_the_pitch_that_is_sung() {
    let mut studio = ready(CHART);
    studio.key(KeyCode::KeyN);
    assert_eq!(studio.message(), "Nothing was sung yet.");
    // The octave does not matter, so this deep voice sings a third below.
    studio.hum(Some(-15.0), 0.3);
    let pitch = studio.editor().pitch().unwrap();
    assert!((pitch + 15.0).abs() < 0.1, "{pitch}");
    assert!(studio.editor().sings());
    // Between two blocks nobody has stopped.
    studio.app.update_editor();
    assert!(studio.editor().sings());
    // The last pitch stays while the hand goes to the keyboard.
    for _ in 0..5 {
        studio.hum(None, 0.0);
    }
    assert!(!studio.editor().sings());
    studio.key(KeyCode::KeyN);
    assert_eq!((studio.pitch(), studio.message().as_str()), (-3, ""));
    assert!(!studio.plays(), "one goes on singing");
    studio.save();
    assert!(studio.read("one").contains(": 0 4 -3 Drag"));
}

#[test]
fn only_what_is_louder_than_the_noise_gate_counts() {
    let mut studio = ready(CHART);
    for (gate, level, sings) in [(-50, 0.02, true), (-20, 0.02, false), (-20, 0.3, true)] {
        // As the microphone page leaves it, also while a song is open.
        studio.app.settings.mic_gate_db = gate;
        studio.hum(Some(4.0), level);
        assert_eq!(studio.editor().sings(), sings, "{level} at {gate} dB");
    }
}

#[test]
fn a_line_is_recorded_until_its_last_sound_has_arrived() {
    for delay in [0, 200, 350] {
        let mut studio = ready(CHART);
        let radio = ("Radio".to_string(), 0);
        studio.app.settings.set_mic_delay(&radio, delay);
        studio.app.settings.channel_map.insert(0, radio);
        // The settings reach the editor with the next picture.
        studio.app.update_editor();
        studio.app.editor_click(Target::Note(at(1, 1)));
        studio.chord(&[SHIFT], KeyCode::KeyN);
        assert!(studio.editor().records());
        studio.sing(1_000.0, melody);
        // The line is over, but its end is still on its way.
        assert!(studio.plays(), "{delay}");
        studio.sing(delay as f64 + 100.0, melody);
        assert!(!studio.plays(), "{delay}");
        assert_eq!(studio.cursor(), (1, 1));
        assert_eq!(studio.recorded(1), expected(), "{delay}");
        assert!(studio.recorded(0).is_empty() && studio.recorded(2).is_empty());
        assert_eq!(studio.read("one"), CHART, "only N changes notes");
    }
}

#[test]
fn the_rest_of_the_song_is_recorded_and_any_key_ends_it() {
    let mut studio = ready(CHART);
    studio.app.editor_click(Target::Note(at(1, 0)));
    studio.chord(&[ALT], KeyCode::KeyN);
    // The last line begins at 2400 ms and arrives 200 ms later.
    studio.sing(1_700.0, |beat| {
        melody(beat).or((beat >= 48.0).then_some(7.0))
    });
    assert_eq!(studio.recorded(1), expected());
    assert_eq!(studio.recorded(2)[0], (48, 7));
    assert!(studio.editor().records());
    let before = studio.recorded(2);
    studio.key(KeyCode::ArrowLeft);
    assert!(!studio.plays() && !studio.editor().records());
    // The voice goes on, but nobody records it.
    studio.hum(Some(9.0), 0.3);
    assert_eq!(studio.recorded(2), before);
    assert!((studio.editor().pitch().unwrap() - 9.0).abs() < 0.1);
    // The song may go on, but not the recording.
    for (held, code) in [(&[][..], KeyCode::KeyQ), (&[CTRL, SHIFT], KeyCode::KeyD)] {
        studio.chord(&[ALT], KeyCode::KeyN);
        assert!(studio.editor().records());
        studio.chord(held, code);
        assert!(!studio.editor().records(), "{code:?}");
    }
}

#[test]
fn the_microphone_is_open_as_long_as_the_song_is() {
    let input = |player, name: &str| (player, (name.to_string(), 1));
    let choice = Assignments::from([input(0, "Own"), input(1, "Guest")]);
    let start = [Asked::Start(1, choice.clone())];
    let mut studio = studio(CHART);
    studio.app.settings.channel_map = choice;
    studio.ctrl(KeyCode::KeyE);
    let asked = studio.asked();
    // While the file is read there is nothing to sing for.
    assert_eq!(asked(), []);
    studio.await_open();
    studio.app.update_editor();
    // Player 1 alone, with the saved choice.
    assert_eq!(asked(), start);
    // It listens on while the song plays and while something is asked.
    studio.chord(&[ALT], KeyCode::KeyN);
    for _ in 0..20 {
        studio.hum(Some(2.0), 0.3);
    }
    studio.key(KeyCode::Escape);
    assert_eq!(studio.app.game.state, AppState::ConfirmEditor);
    studio.hum(None, 0.0);
    assert!(!studio.editor().sings());
    studio.hum(Some(2.0), 0.3);
    assert!(studio.editor().sings());
    assert_eq!(asked(), []);
    // But not when quitting has led out of the editor.
    studio.app.game.state = AppState::Stats;
    for _ in 0..3 {
        studio.app.update_editor();
    }
    assert_eq!(asked(), [Asked::Stop]);
    studio.app.game.state = AppState::Editor;
    studio.app.update_editor();
    assert_eq!(asked(), start);
    studio.leave();
    assert_eq!(asked(), [Asked::Stop]);
}

#[test]
fn a_song_that_cannot_be_opened_needs_no_microphone() {
    let mut studio = studio(CHART);
    fs::write(studio.chart("one"), "#TITLE:Dragonlight\nE\n").unwrap();
    studio.open();
    studio.app.update_editor();
    assert!(studio.session().editor().is_none());
    assert_eq!(studio.asked()(), []);
}

#[test]
fn a_silent_or_missing_microphone_is_named_and_the_rest_goes_on() {
    for (state, start) in [
        (MicState::Muted, "Only silence arrives."),
        (MicState::Failed, "Microphone not working"),
    ] {
        let mut studio = ready(CHART);
        studio.mic(state);
        assert_eq!(studio.message(), "", "nobody has asked for it yet");
        for held in [&[][..], &[SHIFT], &[ALT]] {
            studio.chord(held, KeyCode::KeyN);
            let message = studio.message();
            assert!(message.starts_with(start), "{held:?}: {message}");
        }
        assert!(studio.plays());
        studio.hear(100.0);
        assert!(studio.recorded(0).is_empty());
        studio.ctrl(KeyCode::ArrowUp);
        assert_eq!((studio.pitch(), studio.message().as_str()), (1, ""));

        // It is there again, and nothing has to be opened anew.
        studio.mic(MicState::Works);
        studio.chord(&[SHIFT], KeyCode::KeyN);
        assert_eq!(studio.message(), "");
        studio.sing(400.0, |_| Some(1.0));
        assert!(studio.recorded(0).len() > 1);
        // The cable is pulled out in the middle: the song goes on.
        studio.mic(state);
        assert!(studio.message().starts_with(start));
        assert!(studio.plays() && !studio.editor().sings());
        studio.save();
        assert!(studio.read("one").contains(": 0 4 1 Drag"));
    }
}

#[test]
fn without_a_loudspeaker_nothing_is_recorded() {
    let mut studio = studio(CHART);
    studio.bench.refuse(true);
    studio.open();
    studio.wait("audio", |app| app.editor.as_ref().unwrap().song.is_none());
    studio.app.settings.mic_delay_ms = 0;
    studio.chord(&[SHIFT], KeyCode::KeyN);
    // The clock stands at the first note.
    for _ in 0..20 {
        studio.hum(Some(4.0), 0.3);
    }
    studio.await_silence();
    assert!(studio.message().starts_with("There is no sound output."));
    assert!(studio.recorded(0).is_empty());
    assert!(studio.editor().sings(), "N still works");
}
