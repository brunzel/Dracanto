//! End-to-end gameplay smoke tests: synthetic song + FakeMic -> pitch ->
//! scoring. Logic tests are headless; rendering tests require a GPU.

use std::sync::Arc;

use rsing_audio::SongClock;
use rsing_format::parse_song;
use rsing_platform::mic::{FakeMic, RemotePitch};
use rsing_ui::gameplay::GameplayView;
use rsing_ui::show::Show;
use rsing_ui::{AppState, Game, GameplayEngine, SongVoice};

const SONG: &str = "\
#TITLE:Smoke
#ARTIST:Test
#BPM:120
#GAP:0
#AUDIO:test.mp3
: 0 4 0 la
: 4 4 2 la
: 8 4 4 la
: 12 4 5 la
- 16
E
";

const SAMPLE_RATE: u32 = 44100;
const BLOCK: usize = 2048;

/// Pitch number (0 = C4) -> frequency.
fn pitch_hz(pitch: f64) -> f64 {
    261.6255653005986 * 2.0f64.powf(pitch / 12.0)
}

/// Build a FakeMic whose blocks sing the given pitches with a semitone
/// deviation, timed to the note windows (BPM 120 -> 125 ms/beat, GAP 0).
fn mic_for(pitches: &[i32], deviation: f64) -> FakeMic {
    let beat_ms = 125.0;
    let mut blocks: Vec<Vec<Vec<f32>>> = Vec::new();
    let mut t = 0.0f64;
    // Trace the whole 4-note song (16 beats = 2 s) in block-sized steps.
    let total_s = 2.4;
    while t < total_s * 1000.0 {
        let beat = (t / beat_ms).floor() as usize;
        let note_idx = (beat / 4).min(pitches.len() - 1);
        let freq = pitch_hz(pitches[note_idx] as f64 + deviation);
        // One block of a sine at the target pitch.
        let mut block = Vec::with_capacity(BLOCK);
        for i in 0..BLOCK {
            let tt = t + i as f64 / SAMPLE_RATE as f64 * 1000.0;
            block.push((0.3 * (2.0 * std::f64::consts::PI * freq * tt / 1000.0).sin()) as f32);
        }
        blocks.push(vec![block]);
        t += BLOCK as f64 / SAMPLE_RATE as f64 * 1000.0;
    }
    FakeMic::new(1, BLOCK, blocks)
}

fn run_song(mic: FakeMic) -> Vec<i64> {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        1,
        SAMPLE_RATE,
        BLOCK,
        clock,
        rsing_scoring::Difficulty::Hard,
    );
    // The synthetic mic sings in absolute song time; the 200 ms pipeline
    // delay would shift every stamp — neutralize it for the trace.
    engine.set_mic_delays(&[0.0; rsing_ui::MAX_PLAYERS]);
    let mut mic = mic;
    let block_ms = engine.block_duration_ms();
    let mut guard = 0;
    while !engine.finished && guard < 500 {
        let blocks = mic.read();
        engine.process_block(&blocks);
        engine.advance(block_ms);
        guard += 1;
    }
    engine
        .results(&SongVoice::all(&song))
        .iter()
        .map(|r| r.score)
        .collect()
}

#[test]
fn perfect_performance_scores_exact_maximum() {
    let scores = run_song(mic_for(&[0, 2, 4, 5], 0.0));
    assert!(!scores.is_empty());
    assert_eq!(scores[0], 10000);
}

#[test]
fn octave_off_scores_full() {
    let scores = run_song(mic_for(&[0, 2, 4, 5], -12.0));
    assert_eq!(scores[0], 10000, "octave-free scoring");
}

#[test]
fn silence_scores_zero() {
    let scores = run_song(FakeMic::new(1, BLOCK, vec![]));
    assert_eq!(scores[0], 0);
}

#[test]
fn state_machine_flow() {
    let mut game = Game::new(Vec::new());
    // Startup goes through the splash/main-menu shell; the executable wires
    // those transitions, the state machine starts on Splash.
    assert_eq!(game.state, AppState::Splash);
    game.state = AppState::PlayerSelect;
    game.confirm_players(vec!["A".into(), "B".into()]);
    assert_eq!(game.state, AppState::SongSelect);
    assert_eq!(game.session.num_players, 2);

    // Countdown requires a valid song.
    game.select_song(9);
    assert_eq!(game.state, AppState::SongSelect);
    // With a song: countdown -> gameplay -> results -> song select.
    game.library.push(dummy_entry());
    game.select_song(0);
    assert_eq!(game.state, AppState::Countdown);
    game.tick_countdown(2999.0);
    assert_eq!(game.state, AppState::Countdown);
    game.tick_countdown(2.0);
    assert_eq!(game.state, AppState::Gameplay);
    game.finish_song();
    assert_eq!(game.state, AppState::Results);
    game.back_to_song_select();
    assert_eq!(game.state, AppState::SongSelect);
}

fn dummy_entry() -> rsing_library::SongIndexEntry {
    let txt = "#TITLE:X\n#ARTIST:Y\n#BPM:120\n#AUDIO:a.mp3\n: 0 1 0 la\n- 2\nE\n";
    let song = parse_song(txt);
    rsing_library::SongIndexEntry {
        medley: None,
        title: song.metadata.title.clone(),
        lyrics: Default::default(),
        artist: song.metadata.artist.clone(),
        txt_path: "x.txt".into(),
        folder: ".".into(),
        metadata: song.metadata,
        category: "Test".into(),
        audio: Some("a.mp3".into()),
        video: None,
        cover: None,
        background: None,
        facts: Default::default(),
    }
}

#[test]
fn gameplay_draw_produces_pixels() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let song = parse_song(SONG);
    let mut text = rsing_render::TextRenderer::new();
    let mut list = rsing_render::DrawList::new();
    let voices = SongVoice::all(&song);
    let mut show = Show::default();
    let view = GameplayView::new(&voices);
    rsing_ui::gameplay::draw_gameplay(
        &mut text, &gpu, &mut list, 300.0, &view, &mut show, 1280.0, 720.0,
    );
    assert!(
        list.items.len() > 10,
        "draw list items {}",
        list.items.len()
    );

    // Render offscreen and verify non-background pixels exist.
    let (width, height) = (1280u32, 720u32);
    let (texture, target_view) = rsing_render::offscreen_target(&gpu.device, width, height);
    let target = rsing_render::Target {
        view: &target_view,
        width,
        height,
    };
    text.atlas.prepare(&gpu.device, &gpu.queue);
    let mut renderer = rsing_render::Renderer::new(rsing_render::Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    renderer.render(&mut text.atlas, &target, Some(rsing_render::BG), &list);
    let img = rsing_render::readback_rgba8(&gpu, &texture, width, height);
    let bg = [0xF0u8, 0xE8, 0xDD];
    let differing = img
        .chunks_exact(4)
        .filter(|p| {
            (p[0] as i32 - bg[0] as i32).abs() > 24 || (p[1] as i32 - bg[1] as i32).abs() > 24
        })
        .count();
    assert!(
        differing > 200,
        "drawn pixels differing from bg: {differing}"
    );
    // The lyric band (centered current line around y=540) must contain
    // actual glyphs, not just scrims elsewhere.
    let lyric_pixels = (505..555)
        .flat_map(|y| (400..880).map(move |x| ((y * width + x) * 4) as usize))
        .filter(|&i| {
            (img[i] as i32 - bg[0] as i32).abs() > 24
                || (img[i + 1] as i32 - bg[1] as i32).abs() > 24
                || (img[i + 2] as i32 - bg[2] as i32).abs() > 24
        })
        .count();
    assert!(lyric_pixels > 100, "visible lyric pixels: {lyric_pixels}");
}

/// Stars lie on a golden note from the start. Whoever sings it throws sparks, and the voice
/// takes the stars with it. The setting switches all of that off, on both screens.
#[test]
fn a_sung_golden_note_throws_sparks_and_loses_its_stars() {
    use rsing_library::{SingScreen, StageView};
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    // One golden note from 0 to 2,000 ms.
    let song = parse_song("#TITLE:T\n#ARTIST:A\n#BPM:120\n#GAP:0\n* 0 16 4 Shine\n- 16\nE\n");
    let voices = SongVoice::all(&song);
    let mut text = rsing_render::TextRenderer::new();
    let sung: Vec<_> = (0..45)
        .map(|i| rsing_scoring::PitchSample {
            time_ms: f64::from(i) * 23.0,
            pitch: Some(4.0),
        })
        .collect();
    for screen in [SingScreen::Normal, SingScreen::Retro] {
        // Stars and sparks on the sheet, left of the playhead.
        let mut drawn = |samples: &[rsing_scoring::PitchSample], effects: bool| {
            let mut show = Show::new(StageView::Full);
            let options = rsing_ui::stage_extras::StageOptions {
                screen,
                effects,
                ..*show.options()
            };
            show.set_options(options);
            let mut list = rsing_render::DrawList::new();
            rsing_ui::gameplay::draw_gameplay(
                &mut text,
                &gpu,
                &mut list,
                1_000.0,
                &GameplayView {
                    samples: &[samples.to_vec()],
                    ..GameplayView::new(&voices)
                },
                &mut show,
                1280.0,
                720.0,
            );
            let count = |fits: &dyn Fn(&rsing_render::Instance) -> bool| {
                let near = list.items.iter().filter(|item| {
                    let [x, y, d, _] = item.pos_size;
                    (214.0..590.0).contains(&(y + d / 2.0)) && x < 1_000.0
                });
                near.filter(|item| fits(item)).count()
            };
            // The dust of the background and the mark on the note have thicker rays.
            let stars = count(&|item| {
                item.params[0] == rsing_render::draw::KIND_STAR && item.params[1] < 0.12
            });
            let lines = count(&|item| item.params[0] == rsing_render::draw::KIND_LINE);
            (stars, lines)
        };
        let ((resting, still), (left, flying)) = (drawn(&[], true), drawn(&sung, true));
        assert!(
            resting > 0,
            "{screen:?}: golden notes have stars before they are sung"
        );
        assert!(left < resting, "{screen:?}: {left} of {resting} stars left");
        assert!(
            flying > still + 30,
            "{screen:?}: {flying} and {still} lines"
        );
        assert_eq!(drawn(&sung, false), (0, still), "{screen:?}: no effects");
    }
}

/// On-pitch samples draw a player-colored trace inside the sheet, hit
/// notes turn sage (SUCCESS) and a HUD panel appears top-right.
#[test]
fn gameplay_draws_trace_hud_and_hit_colors() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let song = parse_song(SONG); // 4 notes, 0..2000 ms, pitch 0,2,4,5
    let mut text = rsing_render::TextRenderer::new();

    // Pitch history singing the first note on-pitch (0 semitones = C4).
    // Engine-like stamps: clock - 200 ms mic delay, one sample every ~46 ms.
    let mut samples = Vec::new();
    let mut t = 100.0;
    while t <= 400.0 {
        samples.push(rsing_scoring::PitchSample {
            time_ms: t,
            pitch: Some(0.2),
        });
        t += 46.4;
    }
    // First note evaluated as hit (all players: 1).
    let note_hits = vec![vec![Some(true), None, None, None]];

    let names = vec!["Anna".to_string()];
    let scores = vec![4207i64];
    let voices = SongVoice::all(&song);
    let view = GameplayView {
        names: &names,
        scores: &scores,
        samples: std::slice::from_ref(&samples),
        note_hits: &note_hits,
        audio_duration_ms: Some(30_000.0),
        ..GameplayView::new(&voices)
    };
    let mut show = Show::default();
    let mut list = rsing_render::DrawList::new();
    rsing_ui::gameplay::draw_gameplay(
        &mut text, &gpu, &mut list, 600.0, &view, &mut show, 1280.0, 720.0,
    );

    let (width, height) = (1280u32, 720u32);
    let (texture, view) = rsing_render::offscreen_target(&gpu.device, width, height);
    let target = rsing_render::Target {
        view: &view,
        width,
        height,
    };
    text.atlas.prepare(&gpu.device, &gpu.queue);
    let mut renderer = rsing_render::Renderer::new(rsing_render::Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    renderer.render(&mut text.atlas, &target, Some(rsing_render::BG), &list);
    let img = rsing_render::readback_rgba8(&gpu, &texture, width, height);
    let px = |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2]]
    };

    // SUCCESS (#7BA88F sage) frames the completed first note bar. At now=600 ms
    // the first note (0..500 ms) sits left of the playhead (x=352) at 250 px
    // per second; it spans x 202..327 and is unsung after 302.
    let expected = [123u8, 168, 143];
    let mut hit_pixels = 0;
    for x in 306..325u32 {
        // Scan a vertical range around the note's y for the sage color.
        for y in 200..485u32 {
            let p = px(x, y);
            if p.iter()
                .zip(expected.iter())
                .all(|(a, b)| a.abs_diff(*b) <= 12)
            {
                hit_pixels += 1;
            }
        }
    }
    assert!(hit_pixels >= 8, "sage hit-bar pixels: {hit_pixels}");

    // Player 1's trace in its fixed light-theme blue (#2F6FD6) left of the
    // playhead (samples 100..400 ms map to x ~227..302 at now=600).
    let accent = [47u8, 111, 214];
    let mut trace_pixels = 0;
    for x in 230..298u32 {
        for y in 200..485u32 {
            let p = px(x, y);
            if p.iter()
                .zip(accent.iter())
                .all(|(a, b)| a.abs_diff(*b) <= 14)
            {
                trace_pixels += 1;
            }
        }
    }
    assert!(trace_pixels >= 6, "trace pixels: {trace_pixels}");

    // The score card sits at (976, 70), with the name above the score.
    // Check its opaque light-theme interior away from text and accents.
    let p = px(1200, 125);
    assert!(p[0] > 0xE8 && p[1] > 0xE0, "panel fill {p:?}");
}

#[test]
fn full_note_celebration_waits_for_last_compensated_beat_and_never_changes_score() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        1,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Hard,
    );
    let voices = SongVoice::all(&song);
    let hits = |engine: &mut GameplayEngine| {
        engine.update(&voices);
        engine.note_hits().to_vec()
    };
    for beat in 0..3 {
        clock.set_position_ms(engine.mic_delay_ms() + (beat as f64 + 0.5) * 125.0);
        engine.record_pitch(0, Some(0.0));
        assert_eq!(hits(&mut engine)[0][0], None);
        assert!(engine.feedback.events().is_empty());
    }
    let score_before = engine.live_scores()[0];
    clock.set_position_ms(engine.mic_delay_ms() + 3.5 * 125.0);
    engine.record_pitch(0, Some(0.0));
    assert_eq!(hits(&mut engine)[0][0], Some(true));
    assert!(engine.live_scores()[0] > score_before);
    let score_after = engine.live_scores()[0];
    assert_eq!(engine.feedback.events().len(), 1);
    assert_eq!(
        engine.feedback.events()[0].kind,
        rsing_ui::feedback::HitKind::Perfect
    );
    engine.update(&voices);
    assert_eq!(engine.feedback.events().len(), 1);
    assert_eq!(engine.results(&SongVoice::all(&song))[0].score, score_after);
}

#[test]
fn a_failed_microphone_marks_only_its_player_for_the_whole_song() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        2,
        SAMPLE_RATE,
        BLOCK,
        clock,
        rsing_scoring::Difficulty::Hard,
    );
    use rsing_platform::mic::MicState::{Failed, Muted, Works};
    engine.observe_mics(&[Works, Works]);
    assert_eq!(engine.uncounted, [false, false]);
    // Nothing but zeros: shown, but a muted microphone may count.
    engine.observe_mics(&[Works, Muted]);
    assert_eq!(engine.mics, [Works, Muted]);
    assert_eq!(engine.uncounted, [false, false]);
    engine.observe_mics(&[Failed, Works]);
    assert_eq!(engine.mics, [Failed, Works]);
    // Audio that comes back clears the notice, but part of the song is lost.
    engine.observe_mics(&[Works, Works]);
    assert_eq!(engine.mics, [Works, Works]);
    assert_eq!(engine.uncounted, [true, false]);
}

#[test]
fn input_levels_start_at_the_noise_gate() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        2,
        SAMPLE_RATE,
        BLOCK,
        clock,
        rsing_scoring::Difficulty::Easy,
    );
    let block = |db: f64| vec![10f32.powf(db as f32 / 20.0); BLOCK];
    assert_eq!(engine.levels(), [0.0, 0.0]);
    engine.set_mic_gate(-40.0);
    engine.process_block(&[block(-41.0), block(-25.0)]);
    assert_eq!(engine.levels()[0], 0.0);
    assert!((engine.levels()[1] - 0.5).abs() < 0.01);
    // The same voice at a lower gate, and no fresh block for player 2.
    engine.set_mic_gate(-60.0);
    engine.process_block(&[block(-41.0), vec![]]);
    assert!(engine.levels()[0] > 0.3 && engine.levels()[1] > 0.4);
    engine.process_block(&[block(0.0), vec![]]);
    assert_eq!(engine.levels()[0], 1.0);
    use rsing_platform::mic::MicState::{Failed, Muted};
    engine.observe_mics(&[Failed, Muted]);
    assert_eq!(engine.levels(), [0.0, 0.0]);
}

#[test]
fn missing_callbacks_are_not_silence_and_real_silence_is_not_held() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        1,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Hard,
    );
    engine.set_mic_delays(&[0.0; rsing_ui::MAX_PLAYERS]);
    clock.set_position_ms(70.0);
    engine.process_block(&[vec![]]);
    assert!(engine.samples[0].is_empty());
    clock.set_position_ms(90.0);
    engine.record_pitch(0, Some(0.0));
    let score = engine.live_scores()[0];
    assert!(score > 0);
    clock.set_position_ms(190.0);
    engine.process_block(&[vec![0.0; BLOCK]]);
    assert_eq!(engine.samples[0].last().unwrap().pitch, None);
    assert_eq!(engine.live_scores()[0], score);
}

#[test]
fn difficulty_changes_do_not_recalculate_history_and_players_score_independently() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        2,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Easy,
    );
    clock.set_position_ms(engine.mic_delay_ms() + 62.5);
    engine.record_pitch(0, Some(2.0));
    engine.record_pitch(1, None);
    let scores = engine.live_scores();
    assert!(scores[0] > 0);
    assert_eq!(scores[1], 0);
    engine.set_difficulty(rsing_scoring::Difficulty::Hard);
    assert_eq!(engine.live_scores(), scores);
    clock.advance_ms(125.0);
    engine.record_pitch(0, Some(2.0));
    assert_eq!(engine.live_scores(), scores);
}

/// Sing a chart perfectly through the real chain: continuous audio, fixed
/// capture blocks, 60 fps reads and a clock that steps in 512-sample buffers.
/// `phase_ms` shifts the capture blocks against the beats.
fn sing_perfectly(bpm: u32, melody: &[i32], phase_ms: f64) -> i64 {
    let mut chart = format!("#TITLE:Fast\n#ARTIST:Test\n#BPM:{bpm}\n#GAP:500\n#AUDIO:t.mp3\n");
    let mut pitches = Vec::new(); // per beat
    for (i, pitch) in melody.iter().cycle().take(24).enumerate() {
        let length = [4, 2, 6, 3, 8][i % 5];
        chart += &format!(": {} {length} {pitch} la\n", pitches.len());
        pitches.extend(vec![*pitch; length]);
        if i % 8 == 7 {
            chart += &format!("- {}\n", pitches.len());
        }
    }
    chart += "E\n";
    let song = parse_song(&chart);
    let beat_ms = 15000.0 / bpm as f64;
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        1,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Easy,
    );
    // Average age of a block when it is read: half a frame and buffer step.
    engine.set_mic_delays(&[15.0; rsing_ui::MAX_PLAYERS]);
    let rate = SAMPLE_RATE as f64;
    let end_ms = 500.0 + pitches.len() as f64 * beat_ms + 300.0;
    let mut angle = 0.0f64;
    let mut captured = 0usize; // samples
    let mut frame = 0;
    loop {
        let now = frame as f64 * 1000.0 / 60.0;
        frame += 1;
        if now > end_ms {
            return engine.results(&SongVoice::all(&song))[0].score;
        }
        let mut fresh = Vec::new();
        while (captured + BLOCK) as f64 / rate * 1000.0 + phase_ms <= now {
            fresh = (0..BLOCK)
                .map(|i| {
                    let ms = (captured + i) as f64 / rate * 1000.0 + phase_ms - 500.0;
                    let beat = (ms / beat_ms)
                        .floor()
                        .clamp(0.0, (pitches.len() - 1) as f64);
                    angle += std::f64::consts::TAU * pitch_hz(pitches[beat as usize] as f64) / rate;
                    (0.3 * angle.sin()) as f32
                })
                .collect();
            captured += BLOCK;
        }
        let step = 512.0 / rate * 1000.0;
        clock.set_position_ms((now / step).floor() * step);
        engine.process_block(&[fresh]);
    }
}

/// Stepwise melody: on wide leaps the one block that contains both notes still
/// yields a single pitch, which limits the resolution to the block length.
#[test]
fn full_score_is_reachable_at_every_tempo() {
    let runs: Vec<_> = [280, 300, 400, 600]
        .into_iter()
        .flat_map(|bpm| [0.0, 23.0].map(|phase| (bpm, phase)))
        .map(|(bpm, phase)| {
            std::thread::spawn(move || (bpm, phase, sing_perfectly(bpm, &[0, 2, 4, 2], phase)))
        })
        .collect();
    for run in runs {
        let (bpm, phase, score) = run.join().unwrap();
        assert_eq!(score, 10000, "BPM {bpm}, capture phase {phase} ms");
    }
}

#[test]
fn skipping_is_offered_only_in_real_breaks_and_after_the_last_note() {
    use rsing_ui::Skip;
    // 62.5 ms per beat: notes at 20-21 s, 23-24 s and 44-45 s.
    let song =
        parse_song("#BPM:240\n#GAP:20000\n: 0 16 0 a\n- 16\n: 48 16 0 b\n- 64\nF 384 16 0 c\nE");
    let voices = SongVoice::all(&song);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        1,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Easy,
    );
    assert_eq!(engine.skip(&voices, 0.0), Some(Skip::To(16_000.0)));
    assert_eq!(
        engine.skip(&voices, 13_001.0),
        None,
        "too short to be worth it"
    );
    assert_eq!(engine.skip(&voices, 20_500.0), None, "a note is being sung");
    assert_eq!(engine.skip(&voices, 21_600.0), None, "a breath");
    assert_eq!(
        engine.skip(&voices, 24_400.0),
        None,
        "the last note is not decided"
    );
    // Freestyle earns nothing, but people sing it: it is never skipped.
    assert_eq!(engine.skip(&voices, 24_600.0), Some(Skip::To(40_000.0)));
    assert!(!engine.all_decided());
    clock.set_position_ms(45_300.0);
    engine.process_block(&[Vec::new()]);
    assert_eq!(engine.skip(&voices, 45_300.0), Some(Skip::Finish));
}

#[test]
fn start_and_end_tags_never_cut_off_notes() {
    use rsing_ui::playback_range;
    let song = |tags: &str| {
        parse_song(&format!(
            "#BPM:240\n#GAP:20000\n{tags}\n: 0 16 0 a\n: 48 16 0 b\nE"
        ))
    };
    assert_eq!(playback_range(&song(""), 200.0), (0.0, None));
    assert_eq!(
        playback_range(&song("#START:12,5\n#END:30000"), 200.0),
        (12_500.0, Some(30_000.0))
    );
    // The first note keeps its count-in, the last one the microphone delay.
    assert_eq!(
        playback_range(&song("#START:19\n#END:24000"), 200.0),
        (17_000.0, Some(24_500.0))
    );
    // Values that contradict the chart are ignored.
    assert_eq!(
        playback_range(&song("#START:-5\n#END:22000"), 200.0),
        (0.0, None)
    );
}

/// Two singers of the same song: one sings every note, the other one none.
fn unequal_round(together: bool, bonus: bool) -> GameplayEngine {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let hard = rsing_scoring::Difficulty::Hard;
    let mut engine = GameplayEngine::new(&song, 2, SAMPLE_RATE, BLOCK, Arc::clone(&clock), hard);
    engine.set_mic_delays(&[0.0; rsing_ui::MAX_PLAYERS]);
    engine.set_together(together);
    engine.set_line_bonus(bonus);
    for beat in 0..16 {
        clock.set_position_ms((beat as f64 + 0.5) * 125.0);
        engine.record_pitch(0, Some([0.0, 2.0, 4.0, 5.0][beat / 4]));
        engine.record_pitch(1, None);
    }
    engine
}

#[test]
fn whoever_sings_together_shares_the_average_and_sets_no_record() {
    let voices = SongVoice::all(&parse_song(SONG));
    let alone = unequal_round(false, true);
    assert_eq!(alone.live_scores(), [10_000, 0]);
    assert!(alone.ranked() && !alone.together());

    let mut shared = unequal_round(true, true);
    assert!(shared.together() && !shared.ranked());
    assert_eq!(shared.live_scores(), [5_000, 5_000]);
    let results = shared.results(&voices);
    assert_eq!([results[0].score, results[1].score], [5_000, 5_000]);
    assert_eq!([results[0].hit_count, results[1].hit_count], [4, 0]);
    let parts = results[1].parts();
    assert_eq!(parts.notes + parts.golden + parts.line_bonus, 5_000);
    // A microphone that failed does not pull the others down.
    shared.uncounted[1] = true;
    assert_eq!(shared.live_scores(), [10_000, 10_000]);
}

#[test]
fn a_round_without_line_bonus_sets_no_record() {
    let engine = unequal_round(false, false);
    assert!(!engine.ranked());
    assert_eq!(engine.live_scores(), [10_000, 0]);
}

#[test]
fn a_single_singer_never_sings_together() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let hard = rsing_scoring::Difficulty::Hard;
    let mut engine = GameplayEngine::new(&song, 1, SAMPLE_RATE, BLOCK, clock, hard);
    engine.set_together(true);
    assert!(!engine.together() && engine.ranked());
}

#[test]
fn every_player_is_heard_with_the_delay_of_their_own_microphone() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let difficulty = rsing_scoring::Difficulty::Easy;
    let mut engine = GameplayEngine::new(&song, 3, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
    engine.set_mic_delays(&[80.0, 350.0]);
    assert_eq!(
        [0, 1, 2].map(|p| engine.mic_delay_of(p)),
        [80.0, 350.0, 200.0]
    );
    assert_eq!(
        engine.mic_delay_ms(),
        350.0,
        "everybody has been heard then"
    );
    clock.set_position_ms(1_000.0);
    for player in 0..3 {
        engine.record_pitch(player, Some(0.0));
    }
    let times: Vec<_> = engine.samples.iter().map(|s| s[0].time_ms).collect();
    assert_eq!(times, [920.0, 650.0, 800.0]);
}

/// How late a pitch arrives beyond the delay, for the `i`th packet of a phone.
type Network = fn(usize) -> f64;

/// Mostly fast, now and then as slow as the slowest one of a real phone.
fn wifi(i: usize) -> f64 {
    match i % 23 {
        5 => 107.0,
        11 | 12 => 80.0,
        _ => 36.0 + (i * 7 % 5) as f64,
    }
}

/// Sing `melody` perfectly into a phone with a delay of 124 ms: 50 pitches a second.
/// `by_stamp` decides whether the time of the recording or of the arrival counts.
fn sing_into_a_phone(bpm: u32, by_stamp: bool, network: Network) -> GameplayEngine {
    const DELAY_MS: f64 = 124.0;
    /// The clock of the computer runs since long before the song.
    const BEGAN_MS: f64 = 50_000.0;
    /// On average, the song clock lags by half a buffer.
    const BUFFER_MS: f64 = 512.0 / 44.1;
    let melody = |beat: usize| [0.0, 4.0, 9.0, 2.0][beat / 2 % 4];
    let mut chart = format!("#TITLE:T\n#ARTIST:A\n#BPM:{bpm}\n#GAP:500\n");
    for beat in (0..200).step_by(2) {
        chart += &format!(": {beat} 2 {} la\n", melody(beat));
    }
    chart += "E\n";
    let song = parse_song(&chart);
    let beat_ms = 15000.0 / bpm as f64;
    let clock = Arc::new(SongClock::new());
    // Easier levels forgive a part of what the network does.
    let difficulty = rsing_scoring::Difficulty::Hard;
    let mut engine = GameplayEngine::new(&song, 1, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
    engine.set_stamped(&[by_stamp]);
    engine.set_mic_delays(&[DELAY_MS]);
    let mut packets = Vec::new();
    let mut arrival: f64 = 0.0;
    for i in 0.. {
        let recorded = i as f64 * 20.0;
        let sung = recorded - DELAY_MS - BUFFER_MS / 2.0 - 500.0;
        if sung > 201.0 * beat_ms {
            break;
        }
        let pitch = (sung >= 0.0).then(|| melody((sung / beat_ms) as usize));
        // The connection keeps the order: behind a late packet, the others wait.
        arrival = arrival.max(recorded + network(i));
        packets.push((arrival, recorded, pitch));
    }
    let mut packets = packets.into_iter().peekable();
    for frame in 0.. {
        let now = frame as f64 * 1000.0 / 60.0;
        clock.set_position_ms((now / BUFFER_MS).floor() * BUFFER_MS);
        engine.follow_clock(BEGAN_MS + now);
        while let Some((_, recorded, pitch)) = packets.next_if(|(arrival, ..)| *arrival <= now) {
            if by_stamp {
                let stamped = RemotePitch {
                    recorded_ms: BEGAN_MS + recorded,
                    pitch,
                    level_db: -20.0,
                };
                engine.process_stamped(0, &[stamped]);
            } else {
                engine.record_pitch(0, pitch);
            }
        }
        engine.process_block(&[Vec::new()]);
        if packets.peek().is_none() && engine.all_decided() {
            return engine;
        }
    }
    unreachable!()
}

fn phone_score(engine: &GameplayEngine) -> i64 {
    engine.live_scores()[0]
}

#[test]
fn late_packets_of_a_phone_cost_nothing() {
    let score = |bpm, by_stamp, network| phone_score(&sing_into_a_phone(bpm, by_stamp, network));
    for bpm in [120, 280, 360] {
        assert_eq!(score(bpm, true, wifi), 10_000, "BPM {bpm}");
    }
    // A beat of 37.5 ms is too short for a pitch every 20 ms. That is not the network.
    assert_eq!(score(400, true, wifi), score(400, true, |_| 0.0));
    // The same song by the time of the arrival.
    let by_arrival = score(280, false, wifi);
    assert!(by_arrival < 7_000, "{by_arrival}");
}

#[test]
fn a_gap_in_the_network_costs_only_what_was_sung_in_it() {
    // One second of 25 is stuck and comes at once. The 150 ms at its end are in time.
    let stuck = |i: usize| match i {
        400..450 => (450 - i) as f64 * 20.0 + 36.0,
        _ => 36.0,
    };
    let engine = sing_into_a_phone(120, true, stuck);
    let score = phone_score(&engine);
    assert!((9_500..9_750).contains(&score), "{score}");
    // What came too late is not drawn as a hit either.
    let times: Vec<_> = engine.samples[0].iter().map(|s| s.time_ms).collect();
    let gap = times.windows(2).map(|t| t[1] - t[0]).fold(0.0, f64::max);
    assert!((850.0..950.0).contains(&gap), "{gap}");
}

#[test]
fn only_a_stamped_player_waits_for_late_pitches() {
    use rsing_ui::gameplay::LATE_PITCH_MS;
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let difficulty = rsing_scoring::Difficulty::Easy;
    let mut engine = GameplayEngine::new(&song, 2, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
    engine.set_mic_delays(&[100.0, 100.0]);
    assert_eq!(engine.mic_delay_ms(), 100.0);
    engine.set_stamped(&[false, true]);
    assert_eq!(engine.mic_delay_ms(), 100.0 + LATE_PITCH_MS);

    // The song began at 0 of the other clock.
    clock.set_position_ms(500.0);
    engine.follow_clock(500.0);
    clock.set_position_ms(1_000.0);
    let at = |recorded_ms, level_db| RemotePitch {
        recorded_ms,
        pitch: Some(0.0),
        level_db,
    };
    // Too late, just in time, too quiet, and from the future.
    let heard = [
        at(849.0, -20.0),
        at(850.0, -20.0),
        at(900.0, -80.0),
        at(1_200.0, -20.0),
    ];
    engine.process_stamped(0, &heard);
    assert!(engine.samples[0].is_empty(), "this one has a microphone");
    engine.process_stamped(1, &heard);
    let taken: Vec<_> = engine.samples[1]
        .iter()
        .map(|s| (s.time_ms, s.pitch))
        .collect();
    assert_eq!(taken, [(750.0, Some(0.0)), (800.0, None)]);
    // After a pause, what was recorded in it does not count.
    engine.interrupt();
    engine.process_stamped(1, &[at(990.0, -20.0)]);
    engine.follow_clock(5_000.0);
    engine.process_stamped(1, &[at(4_990.0, -20.0)]);
    assert_eq!(engine.samples[1].len(), 2);
}

#[test]
fn delayed_phone_input_belongs_to_the_old_take_only_before_the_cut() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let difficulty = rsing_scoring::Difficulty::Easy;
    let mut engine = GameplayEngine::new(&song, 1, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
    engine.set_stamped(&[true]);
    engine.set_mic_delays(&[100.0]);
    clock.set_position_ms(300.0);
    engine.follow_clock(8_300.0);
    clock.set_position_ms(500.0);
    engine.pause_at(500.0, 8_500.0);
    let at = |recorded_ms, pitch| RemotePitch {
        recorded_ms,
        pitch: Some(pitch),
        level_db: -12.0,
    };
    engine.set_mic_delays(&[30.0]);
    engine.pending_input(
        8_610.0,
        &[],
        &[vec![at(8_550.0, 0.0), at(8_600.0, 7.0), at(8_610.0, 7.0)]],
    );
    engine.interrupt();
    clock.set_position_ms(0.0);
    engine.resume_at(500.0);
    engine.follow_clock(10_000.0);
    clock.set_position_ms(499.0);
    engine.process_stamped(0, &[at(10_480.0, 3.0)]);
    engine.process_sound(&[]);
    assert!(engine.samples[0].is_empty());
    assert_eq!(engine.live_scores(), [0]);
    clock.set_position_ms(530.0);
    engine.process_stamped(0, &[at(10_529.0, 6.0), at(10_530.0, 2.0)]);
    let heard: Vec<_> = engine.samples[0]
        .iter()
        .map(|s| (s.time_ms, s.pitch))
        .collect();
    assert_eq!(heard, [(450.0, Some(0.0)), (500.0, Some(2.0))]);
    assert!(engine.live_scores()[0] > 0);
}

#[test]
fn local_and_phone_mics_are_ready_at_the_first_beat_after_a_pause() {
    use rsing_platform::mic::Block;
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let difficulty = rsing_scoring::Difficulty::Easy;
    let mut engine = GameplayEngine::new(&song, 2, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
    engine.set_mic_delays(&[100.0, 20.0]);
    engine.set_stamped(&[false, true]);
    engine.interrupt();
    engine.resume_at(1_000.0);
    let at = |recorded_ms| RemotePitch {
        recorded_ms,
        pitch: Some(4.0),
        level_db: -20.0,
    };
    let block = |age_ms| Block {
        sound: (0..BLOCK)
            .map(|i| {
                (0.3 * (std::f64::consts::TAU * pitch_hz(4.0) * i as f64 / SAMPLE_RATE as f64)
                    .sin()) as f32
            })
            .collect(),
        age_ms,
    };
    clock.set_position_ms(500.0);
    engine.follow_clock(500.0);
    clock.set_position_ms(990.0);
    engine.process_sound(&[]);
    engine.process_stamped(1, &[at(980.0), at(1_020.0)]);
    engine.process_sound(&[vec![block(0.0)]]);
    assert!(engine.levels().iter().all(|level| *level > 0.0));
    assert!(engine.samples.iter().all(Vec::is_empty));
    assert!(engine.update(&SongVoice::all(&song)).is_empty());
    assert!(engine.note_hits().iter().flatten().all(Option::is_none));

    // Both queues cross the entry in one frame. Their delays are different.
    clock.set_position_ms(1_100.0);
    engine.follow_clock(1_100.0);
    engine.process_stamped(1, &[at(1_019.0), at(1_020.0)]);
    engine.process_sound(&[vec![block(45.0), block(0.0)]]);
    for samples in &engine.samples {
        assert_eq!(samples.len(), 1);
        assert_eq!(samples[0].time_ms, 1_000.0);
        assert!(samples[0].pitch.is_some());
    }
}

/// A voice from the sound to the points: syllables with consonants, glides and vibrato, read
/// by a picture that hangs now and then, from a device that delivers two blocks at once.
#[test]
fn a_sung_song_with_consonants_and_a_hanging_picture_loses_nothing() {
    use rsing_platform::mic::Block;
    use rsing_scoring::Difficulty::{Easy, Hard, Medium};
    const DELAY_MS: f64 = 130.0;
    let rate = f64::from(SAMPLE_RATE);
    let tone = |note: usize| [0.0, 3.0, 7.0, 5.0][note % 4] - 5.0;
    let notes: String = (0..16)
        .map(|n| format!(": {} 6 {} la\n", n * 6, tone(n)))
        .collect();
    let song = parse_song(&format!(
        "#TITLE:T\n#ARTIST:A\n#BPM:300\n#GAP:1000\n{notes}E\n"
    ));
    let (mut phase, mut height, mut noise) = (0.0, tone(0), 1u32);
    let sound: Vec<f32> = (0..(6.5 * rate) as usize)
        .map(|i| {
            let ms = i as f64 * 1000.0 / rate - 1000.0;
            let note = (ms / 300.0).max(0.0) as usize;
            let sings = ms >= 0.0 && note < 16;
            height += (tone(note.min(15)) - height) * 0.0008;
            phase += rsing_pitch::pitch_to_hz(height + 0.3 * (ms / 30.0).sin()) / rate;
            noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let hiss = f64::from(noise) / f64::from(u32::MAX) - 0.5;
            let vowel = |h: i32| (phase * f64::from(h) * std::f64::consts::TAU).sin();
            // An s of 60 ms begins every second syllable.
            (match sings {
                false => hiss * 0.002,
                true if note % 2 == 1 && ms % 300.0 < 60.0 => hiss * 0.1,
                true => (1..7).map(|h| vowel(h) / f64::from(h)).sum::<f64>() * 0.1,
            }) as f32
        })
        .collect();
    let block_ms = BLOCK as f64 * 1000.0 / rate;
    // Hard wants every tone exactly, so the glides cost something there.
    for (difficulty, least) in [(Easy, 9_990), (Medium, 9_900), (Hard, 8_500)] {
        let clock = Arc::new(SongClock::new());
        let mut engine =
            GameplayEngine::new(&song, 1, SAMPLE_RATE, BLOCK, clock.clone(), difficulty);
        engine.set_mic_delays(&[DELAY_MS]);
        let (mut now, mut read) = (0.0, 0);
        for frame in 0.. {
            // Every fortieth picture takes 150 ms.
            now += if frame % 40 == 39 { 150.0 } else { 16.7 };
            clock.set_position_ms(now);
            let there =
                (((now - DELAY_MS) / block_ms).max(0.0) as usize / 2 * 2).min(sound.len() / BLOCK);
            let blocks = (read..there).map(|b| Block {
                sound: sound[b * BLOCK..(b + 1) * BLOCK].to_vec(),
                age_ms: now - DELAY_MS - (b + 1) as f64 * block_ms,
            });
            engine.process_sound(&[blocks.collect()]);
            read = there;
            if engine.all_decided() {
                break;
            }
            assert!(now < 15_000.0);
        }
        let score = engine.live_scores()[0];
        assert!(score >= least, "{difficulty:?}: {score}");
        // The picture has a bar wherever there are points.
        let silent = engine.judged[0]
            .iter()
            .filter(|s| (1_050.0..5_750.0).contains(&s.time_ms) && s.pitch.is_none());
        assert_eq!(silent.count(), 0, "{difficulty:?}");
    }
}

#[test]
fn loudspeaker_delay_is_individual_and_never_overwrites_the_saved_values() {
    let song = parse_song(SONG);
    let clock = Arc::new(SongClock::new());
    let mut engine = GameplayEngine::new(
        &song,
        2,
        SAMPLE_RATE,
        BLOCK,
        clock.clone(),
        rsing_scoring::Difficulty::Hard,
    );
    engine.set_mic_delays(&[240., 130.]);
    let mut seed = 42u32;
    let mut smooth = 0.;
    let playback: Vec<_> = (0..48000)
        .map(|_| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            smooth += 0.18 * ((seed >> 16) as i16 as f32 - smooth);
            [smooth as i16; 2]
        })
        .collect();
    let mut first = 0;
    for block in 0..60 {
        let start = block * BLOCK;
        let end = (start + BLOCK) * 16000 / SAMPLE_RATE as usize;
        clock.set_position_ms((start + BLOCK) as f64 * 1000. / SAMPLE_RATE as f64);
        engine.reference(&rsing_audio::PlaybackReference {
            epoch: 1,
            first: first as i64,
            frames: playback[first..end].to_vec(),
        });
        first = end;
        let signals = [80, 265].map(|ms| {
            (start..start + BLOCK)
                .map(|i| {
                    let x = i as f64 * 16000. / SAMPLE_RATE as f64 - (ms * 16) as f64;
                    if x < 0. {
                        return 0.;
                    }
                    let k = x as usize;
                    let (a, b) = (playback[k][0] as f32, playback[k + 1][0] as f32);
                    (a + (b - a) * x.fract() as f32) / 32768.
                })
                .collect()
        });
        engine.process_block(&signals);
    }
    for (p, expected) in [80., 265.].into_iter().enumerate() {
        assert!(
            (engine.mic_delay_of(p) - expected).abs() < 1.,
            "{}",
            engine.mic_delay_of(p)
        );
        assert_eq!(engine.samples[p].len(), 60);
    }
    engine.interrupt();
    assert_eq!(
        [engine.mic_delay_of(0), engine.mic_delay_of(1)],
        [240., 130.]
    );
}
