//! Songs that leave out most of their intro, long breaks and their ending.
use crate::duet_rounds::{begin, counting_in, read_chart, save, silence, singing};
use crate::*;
use rsing_ui::sheet::active_pitch;

/// Notes at 20-21 s, 45-46 s and 48-49 s of 90 s.
const SONG: &str = "#TITLE:Long\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
: 0 16 0 la\n- 16\n: 400 16 0 lo\n- 416\n: 448 16 4 le\nE\n";
const FRAME_MS: f64 = 1_000.0 / 60.0;

fn app(name: &str, [intro_s, break_s, outro_s]: [i64; 3]) -> App {
    let mut app = counting_in(SONG, &format!("trim-{name}"), &["Ann"]);
    let prefs = &mut app.settings.singing;
    (prefs.intro_s, prefs.break_s, prefs.outro_s) = (intro_s, break_s, outro_s);
    prefs.song_volume = 80;
    app.game.library[0].audio = Some("a.wav".into());
    let path = app.selected_audio_path().unwrap();
    app.song_audio.provide(path, silence(90_000));
    app
}

fn start(app: &mut App) {
    begin(app);
    singing(app).audio_started = true;
}

/// Sing every note until the song is over or has reached this place. Returns the jumps.
fn sing(app: &mut App, until_ms: f64) -> Vec<(f64, f64)> {
    let prefs = app.settings.singing.clone();
    let videos = song_video::Worker::new();
    let session = singing(app);
    let clock = session.audio.clock().clone();
    let block_ms = session.engine.block_duration_ms();
    let (mut now, mut captured, mut jumps) = (0.0, 0.0, Vec::new());
    while !session.reached_end() && clock.position_ms() < until_ms {
        now += FRAME_MS;
        clock.advance_ms(FRAME_MS);
        if now - captured >= block_ms {
            captured += block_ms;
            let heard = clock.position_ms() - session.engine.mic_delay_ms();
            let notes = &session.voice(0).model.notes;
            let pitch = active_pitch(heard, notes).or_else(|| active_pitch(heard - 50.0, notes));
            session.engine.record_pitch(0, pitch);
        }
        let before = clock.position_ms();
        session.trim(&prefs, &videos, 1.0);
        session.engine.update(&session.voices);
        if clock.position_ms() != before {
            jumps.push((before, clock.position_ms()));
        }
    }
    jumps
}

fn volume(app: &mut App) -> f32 {
    singing(app).audio.volume()
}

#[test]
fn a_song_without_these_settings_is_played_as_before() {
    let mut app = app("off", [0, 0, 0]);
    start(&mut app);
    assert_eq!(singing(&mut app).audio.position_ms(), 0.0);
    assert_eq!(volume(&mut app), 0.8);
    assert_eq!(sing(&mut app, 89_000.0), []);
    assert_eq!(volume(&mut app), 0.8);
    assert_eq!(singing(&mut app).playback.end_ms, None);
    assert_eq!(singing(&mut app).engine.live_scores(), [10_000]);
}

#[test]
fn the_whole_song_is_scored_although_parts_of_it_are_left_out() {
    let mut app = app("all", [5, 4, 6]);
    // The count-in shows the place where the song will begin.
    save(&mut app);
    read_chart(&mut app);
    let (parts, audio_ms) = (app.game.session.parts(), app.song_audio.duration_ms());
    let delay_ms = app.slowest_mic_ms();
    let counted = app
        .song_files
        .range(&parts, &app.settings.singing, delay_ms, audio_ms);
    let counted = counted.unwrap();
    assert_eq!(
        (counted.start_ms, counted.end_ms),
        (15_000.0, Some(55_000.0))
    );

    start(&mut app);
    assert_eq!(singing(&mut app).audio.position_ms(), 15_000.0);
    assert_eq!(volume(&mut app), 0.0, "it comes in softly");
    assert_eq!(sing(&mut app, 16_000.0), []);
    assert_eq!(volume(&mut app), 0.8);

    let jumps = sing(&mut app, 41_000.5);
    assert_eq!(jumps.len(), 1, "{jumps:?}");
    let (from, to) = jumps[0];
    assert!((24_000.0..24_020.0).contains(&from), "{from}");
    assert_eq!(to, 41_000.0);
    assert!(volume(&mut app) < 0.1);
    assert_eq!(sing(&mut app, 53_500.0), [], "the short break stays");
    assert!((0.38..0.41).contains(&volume(&mut app)), "it fades out");

    sing(&mut app, 90_000.0);
    let session = singing(&mut app);
    assert!((55_000.0..55_020.0).contains(&session.audio.position_ms()));
    assert!(session.reached_end());
    app.finish_song();
    assert_eq!(app.game.state, AppState::Results);
    assert_eq!(app.results[0].score, 10_000);
}

#[test]
fn every_part_of_the_song_has_its_own_setting() {
    for (settings, start_ms, jumps, end_ms) in [
        ([7, 0, 0], 13_000.0, 0, None),
        ([0, 6, 0], 0.0, 1, None),
        ([0, 0, 9], 0.0, 0, Some(58_000.0)),
    ] {
        let name = format!("own{settings:?}").replace([' ', '[', ']', ','], "");
        let mut app = app(&name, settings);
        start(&mut app);
        assert_eq!(singing(&mut app).audio.position_ms(), start_ms);
        let made = sing(&mut app, 60_000.0);
        assert_eq!(made.len(), jumps, "{settings:?}");
        assert!(made.iter().all(|(_, to)| *to == 39_000.0));
        assert_eq!(singing(&mut app).playback.end_ms, end_ms);
    }
}

#[test]
fn a_pause_right_behind_a_cut_brings_the_sound_back() {
    let mut app = app("pause", [0, 4, 0]);
    start(&mut app);
    sing(&mut app, 41_100.0);
    assert!(volume(&mut app) < 0.8);
    app.key_down(KeyCode::KeyP, None);
    app.key_down(KeyCode::KeyP, None);
    let session = singing(&mut app);
    session.playback.count_ms = None;
    let back = session.audio.position_ms();
    assert!((37_000.0..39_000.0).contains(&back), "{back}");
    assert_eq!(
        sing(&mut app, 39_500.0),
        [],
        "what is repeated is not cut again"
    );
    assert_eq!(volume(&mut app), 0.8);
}

#[test]
fn another_ending_counts_in_the_middle_of_the_song() {
    let mut app = app("settings", [0, 0, 0]);
    start(&mut app);
    let end = |app: &mut App| singing(app).playback.end_ms;
    app.key_down(KeyCode::KeyE, None);
    app.settings.singing.outro_s = 10;
    app.key_down(KeyCode::Escape, None);
    assert_eq!(end(&mut app), Some(59_000.0));
    app.key_down(KeyCode::KeyE, None);
    app.settings.singing.outro_s = 0;
    app.key_down(KeyCode::Escape, None);
    assert_eq!(end(&mut app), None);
}
