//! Rounds in which the singers have different voices, from the count-in to the
//! results. The list offers no duets yet, so only tests get here.
use super::*;
use crate::tests::app_with;
use rsing_format::{parse_song, Part};
use rsing_library::stats::{fingerprint, Person};
use rsing_ui::results::NextStep;
use std::time::{Duration, Instant};
use Part::{One, Two};

/// 62.5 ms per beat. Together at 20-21 s, then part 2 alone at 30-31 s and at
/// 50-51 s, and part 1 alone at 40-41 s.
const DUET: &str = "#TITLE:Both\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
P1\n: 0 16 0 la\n- 16\n: 320 16 0 lo\n- 336\nP2\n: 0 16 4 li\n- 16\n: 160 16 2 lu\n- 176\n: 480 16 5 le\n- 496\nE\n";

/// An application with statistics in memory that counts the duet in.
fn counting(name: &str, singers: &[&str]) -> App {
    counting_in(DUET, name, singers)
}

fn counting_in(chart: &str, name: &str, singers: &[&str]) -> App {
    let path = std::env::temp_dir().join(format!("rsing-duet-{name}-{}.txt", std::process::id()));
    std::fs::write(&path, chart).unwrap();
    let mut app = app_with(&parse_song(chart));
    app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(None));
    app.statistics.roster = singers.iter().map(|n| Person::guest((*n).into())).collect();
    app.game.library[0].txt_path = path;
    app.game.library[0].audio = None;
    app.game
        .confirm_players(singers.iter().map(|n| n.to_string()).collect());
    app.game.select_song(0);
    app
}

fn silence(ms: usize) -> Arc<rsing_audio::DecodedAudio> {
    Arc::new(rsing_audio::DecodedAudio {
        samples: vec![0.0; ms],
        channels: 1,
        sample_rate: 1_000,
    })
}

fn until(app: &mut App, done: impl Fn(&App) -> bool) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while !done(app) {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
        app.poll_statistics();
    }
}

/// Let the countdown read the chart. It does not wait for other files.
fn read_chart(app: &mut App) {
    let deadline = Instant::now() + Duration::from_secs(5);
    app.tick_start(10.0);
    while app.game.state == AppState::Countdown && app.song_files.chart().is_none() {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
        app.tick_start(0.1);
    }
}

/// Wait until everything that was sung is stored.
fn save(app: &mut App) {
    until(app, |app| app.statistics.worker.as_ref().unwrap().saved());
}

fn begin(app: &mut App) {
    // A song only starts with statistics that can be written.
    save(app);
    read_chart(app);
    app.game.countdown_ms = 1.0;
    app.tick_start(10.0);
    assert_eq!(app.game.state, AppState::Gameplay);
}

fn start(app: &mut App) {
    begin(app);
    // A minute of silence instead of a file with sound.
    let session = singing(app);
    session.audio.load_decoded(silence(60_000));
    session.audio_started = true;
    session.playback.skippable = true;
    session.playback.restartable = true;
}

fn singing(app: &mut App) -> &mut GameplaySession {
    match &mut app.screen {
        Screen::Gameplay(session) => session,
        Screen::None => panic!("no song"),
    }
}

/// Everybody sings their own voice up to this moment of the song, except for
/// those who are `silent`.
fn sing(app: &mut App, until_ms: f64, silent: &[usize]) {
    use rsing_ui::sheet::active_pitch;
    let session = singing(app);
    let clock = session.audio.clock().clone();
    let block = session.engine.block_duration_ms();
    while clock.position_ms() < until_ms {
        clock.advance_ms(block);
        let heard = clock.position_ms() - session.engine.mic_delay_ms;
        for player in 0..session.num_players {
            let notes = &session.voice(player).model.notes;
            // One block longer, or the phase of the blocks would matter.
            let pitch = active_pitch(heard, notes).or_else(|| active_pitch(heard - 50.0, notes));
            let pitch = pitch.filter(|_| !silent.contains(&player));
            session.engine.record_pitch(player, pitch);
        }
        let scores = session.engine.live_scores();
        session.present(block, &scores, false);
    }
}

fn parts(app: &mut App) -> Vec<Option<Part>> {
    let session = singing(app);
    let part = |player| session.engine.part(player);
    (0..session.num_players).map(part).collect()
}

#[test]
fn a_duet_is_scored_shown_and_stored_part_by_part() {
    let mut app = counting("round", &["Ann", "Ben", "Cem"]);
    start(&mut app);
    let sung = [Some(One), Some(Two), Some(One)];
    assert_eq!(parts(&mut app), sung);
    // The third one stops after the first line.
    sing(&mut app, 25_000.0, &[]);
    sing(&mut app, 45_000.0, &[2]);
    // Everybody waits for the last line of part 2, also with the Esc key.
    assert!(!singing(&mut app).engine.all_decided());
    app.key_down(KeyCode::Escape, None);
    assert_eq!(app.game.state, AppState::ConfirmExit);
    app.key_down(KeyCode::KeyN, None);
    assert_eq!(app.game.state, AppState::Gameplay);
    singing(&mut app).playback.continues_at_ms = None;
    sing(&mut app, 53_000.0, &[]);
    assert!(singing(&mut app).engine.all_decided());
    app.key_down(KeyCode::Escape, None);
    assert!(singing(&mut app).reached_end());
    app.finish_song();
    assert_eq!(app.game.state, AppState::Results);

    let rows = &app.results;
    let scores: Vec<_> = rows.iter().map(|row| row.score).collect();
    assert_eq!(scores, [10_000, 10_000, 5_000]);
    let part: Vec<_> = rows.iter().map(|row| row.part).collect();
    assert_eq!(part, sung);
    assert_eq!(rsing_ui::result_winners(rows), [false; 3]);
    let strips = rsing_ui::performance::Review::new(rows).strips;
    let lines: Vec<_> = strips.iter().map(|strip| strip.blocks.len()).collect();
    assert_eq!(lines, [2, 3, 2]);

    // The statistics keep one song with the best result of each part.
    let key = fingerprint(&parse_song(DUET)).unwrap();
    let past = |app: &App| Some(app.statistics.songs.as_ref()?.get(&key)?.best.clone());
    until(&mut app, |app| past(app).is_some());
    let best = past(&app).unwrap().map(|levels| {
        let best = levels.into_iter().flatten().next();
        best.map(|best| (best.name, best.score, best.part))
    });
    let holder = |name: &str, part| Some((name.to_string(), 10_000, part));
    assert_eq!(best, [None, holder("Ann", 1), holder("Ben", 2)]);
}

#[test]
fn one_singer_alone_skips_the_solos_of_the_partner() {
    let mut app = counting("alone", &["Ann"]);
    app.game.session.chosen_parts = vec![One];
    start(&mut app);
    sing(&mut app, 22_000.0, &[]);
    app.key_down(KeyCode::KeyS, None);
    assert_eq!(singing(&mut app).audio.position_ms(), 36_000.0);
    sing(&mut app, 43_000.0, &[]);
    // Part 2 still has a line, but nobody sings it.
    app.key_down(KeyCode::KeyS, None);
    assert!(singing(&mut app).reached_end());
    app.finish_song();
    assert_eq!(app.results[0].score, 10_000);
}

#[test]
fn starting_again_keeps_the_parts_and_the_list_does_not() {
    let mut app = counting("again", &["Ann", "Ben"]);
    app.game.session.chosen_parts = vec![Two, Two];
    start(&mut app);
    let both = [Some(Two), Some(Two)];
    assert_eq!(parts(&mut app), both);

    app.key_down(KeyCode::KeyP, None);
    app.key_down(KeyCode::KeyR, None);
    assert_eq!(app.game.state, AppState::Countdown);
    let chart = app.song_files.chart().expect("the paused song is reused");
    assert!(chart.is_duet(), "the whole chart, not one voice");
    start(&mut app);
    assert_eq!(parts(&mut app), both);

    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Restart);
    assert_eq!(app.game.state, AppState::Countdown);
    start(&mut app);
    assert_eq!(parts(&mut app), both);

    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Songs);
    app.game.select_song(0);
    start(&mut app);
    assert_eq!(parts(&mut app), [Some(One), Some(Two)]);
}

#[test]
fn the_record_of_the_count_in_belongs_to_the_common_part() {
    let mut app = counting("holder", &["Ann", "Ben"]);
    app.game.session.chosen_parts = vec![Two, Two];
    start(&mut app);
    sing(&mut app, 53_000.0, &[1]);
    singing(&mut app).playback.outro_skipped = true;
    app.finish_song();
    app.leave_results(NextStep::Songs);
    // A question that overtakes the round would find no record.
    save(&mut app);
    for (chosen, expected) in [
        ([Two, Two], Some(10_000)),
        ([One, One], None),
        ([Two, One], None),
    ] {
        app.game.select_song(0);
        app.game.session.chosen_parts = chosen.to_vec();
        app.counting = Default::default();
        read_chart(&mut app);
        // The worker answers in the order of the questions: once it has
        // answered the next one, a missing record is an answer too.
        app.statistics.songs = None;
        app.statistics.request_songs(None);
        until(&mut app, |app| app.statistics.songs.is_some());
        let record = app.counting.record.as_ref().map(|record| record.score);
        assert_eq!(record, expected, "{chosen:?}");
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::SongSelect);
    }
}

#[test]
fn a_round_lasts_from_the_first_to_the_last_note_of_both_parts() {
    // Part 1 has only 40-41 s, part 2 begins at 20 s and ends at 51 s. The
    // tags would cut off both ends of part 2.
    let chart = "#TITLE:Late\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:a.wav\n\
#START:38\n#END:45000\nP1\n: 320 16 0 lo\n- 336\n\
P2\n: 0 16 4 li\n- 16\n: 480 16 5 le\n- 496\nE\n";
    for part in Part::ALL {
        let mut app = counting_in(chart, "range", &["Ann"]);
        app.game.session.chosen_parts = vec![part];
        // The file ends together with the last note.
        app.game.library[0].audio = Some("a.wav".into());
        let path = app.selected_audio_path().unwrap();
        app.song_audio.provide(path, silence(51_000));
        let delay_ms = app.settings.mic_delay_ms as f64;
        read_chart(&mut app);
        let counted = app.song_files.range(delay_ms, app.song_audio.duration_ms());
        let counted = counted.map(|range| (range.start_ms, range.end_ms));
        assert_eq!(counted, Some((17_000.0, Some(51_000.0))), "{part:?}");

        begin(&mut app);
        let session = singing(&mut app);
        let range = (session.playback.start_ms, session.playback.end_ms);
        assert_eq!(range, (17_000.0, None), "{part:?}");
        // Silence follows until the microphones have delivered that note.
        assert!(session.audio.duration_ms() >= 51_000.0 + delay_ms);
    }
}

#[test]
fn a_challenge_draws_another_song_instead_of_a_duet() {
    let mut app = counting("challenge", &["Ann", "Ben"]);
    app.challenge = rsing_ui::challenge::Challenge::new(vec!["Ann".into(), "Ben".into()], 1, 0);
    app.challenge.as_mut().unwrap().draw_song(&[0], 0.0);
    read_chart(&mut app);
    assert_ne!(app.game.state, AppState::Countdown);
    assert!(matches!(app.screen, Screen::None));
    assert!(app.challenge_error.is_some());
}

#[test]
fn the_start_signal_is_kept_away_from_the_notes_of_both_parts() {
    let mut app = counting("signal", &["Ann"]);
    app.game.session.chosen_parts = vec![One];
    start(&mut app);
    let session = singing(&mut app);
    for (ms, free) in [(19_000.0, true), (19_800.0, false), (29_800.0, false)] {
        session.audio.seek(ms);
        assert_eq!(session.starts_without_notes(), free, "{ms}");
    }
}

#[test]
fn canti_has_a_solo_only_while_all_sung_voices_rest() {
    let mut app = counting("mood", &["Ann", "Ben"]);
    // Part 1 rests from 21 s to 40 s, part 2 until 30 s and again from 31 s.
    let left = |app: &mut App, ms: f64| {
        let session = singing(app);
        session.audio.seek(ms);
        session.mood().rest_left.map(f32::round)
    };
    start(&mut app);
    assert_eq!(left(&mut app, 24_000.0), Some(6.0));
    assert_eq!(left(&mut app, 30_600.0), None);
    assert_eq!(left(&mut app, 33_000.0), Some(7.0));
    app.game.session.chosen_parts = vec![One, One];
    app.abort_song();
    app.game.sing_again();
    start(&mut app);
    assert_eq!(left(&mut app, 30_600.0), Some(9.0));
}

/// What the stage shows at one moment of a round. The last one of `drawn` is
/// returned; without any it is the voice of the first singer.
fn picture(
    (gpu, text): (&Gpu, &mut TextRenderer),
    song: &rsing_format::Song,
    parts: &[Part],
    now_ms: f64,
    drawn: &[usize],
) -> String {
    let names = ["Ann", "Ben", "Cem", "Dan"].map(String::from);
    let mut round = sing_scenes::Simulation::with_parts(song.clone(), parts);
    round.run_to(now_ms, |_, _, note| note.map(|note| note.pitch));
    let first = [round.engine.voice_of()[0]];
    let drawn = if drawn.is_empty() { &first } else { drawn };
    let mut list = DrawList::new();
    for &voice in drawn {
        list.clear();
        let size = (1280.0, 720.0);
        round.draw_voice(voice, text, gpu, &mut list, &names, size, |_| {});
    }
    format!("{:?}", list.items)
}

/// Until the stage has room for two voices, it shows that of the first singer:
/// notes, lyrics and time bar as in a solo song with these notes.
#[test]
fn the_stage_shows_the_voice_of_the_first_singer() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    let song = parse_song(DUET);
    let mut picture =
        |song: &_, parts: &[Part], now| picture((&gpu, &mut text), song, parts, now, &[]);
    for now in [0.0, 20_600.0, 30_700.0, 40_800.0, 52_000.0] {
        for (part, players) in [(One, 1), (Two, 1), (One, 2), (Two, 2), (Two, 4)] {
            let parts = vec![part; players];
            let solo = picture(&song.voice(part), &parts, now);
            assert!(picture(&song, &parts, now) == solo, "{parts:?} at {now}");
        }
    }
    // Bars and notes of partners with the other voice are missing, but not
    // their cards.
    for (first, now) in [(One, 40_800.0), (Two, 30_700.0)] {
        let alone = picture(&song, &[first], now).len();
        for players in 2..=4 {
            let mixed: Vec<_> = [first, first.other()].repeat(2)[..players].to_vec();
            let mixed = picture(&song, &mixed, now).len();
            let together = picture(&song, &vec![first; players], now).len();
            assert!(together > mixed && mixed > alone, "{first:?} {players}");
        }
    }
}

/// The stage can change its voice, also between parts with as many lines.
#[test]
fn the_lyrics_of_two_voices_do_not_mix() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    let song = parse_song(&DUET.replace(": 480 16 5 le\n- 496\n", ""));
    assert_eq!(song.p1_lines.len(), song.p2_lines.len());
    let mut picture = |drawn: &[usize]| {
        let parts = [One, Two];
        picture((&gpu, &mut text), &song, &parts, 20_600.0, drawn)
    };
    assert!(picture(&[0, 1]) == picture(&[1]));
    assert!(picture(&[1, 0]) == picture(&[0]));
}
