//! Synthetic singers on a synthetic chart: the real engine, feedback and show
//! state run up to any moment, so exported scenes look like a real round.

use super::*;
use rsing_library::{NoteSize, SheetMode};
use rsing_platform::mic::MicState;
use rsing_ui::gameplay::GameplayView;
use rsing_ui::sheet::NoteTiming;
use rsing_ui::show::{Show, SongRecord};
use rsing_ui::{SongVoice, MAX_PLAYERS};

/// Two verses, a repeated chorus with golden notes, rap, freestyle, a long
/// line, held notes and a solo of eighteen seconds.
pub(super) const CHART: &str = "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:240\n#GAP:9000\n\
: 0 6 0 Lan\n: 6 6 2 terns \n: 12 10 4 float \n: 24 6 5 a\n: 30 14 4 bove\n- 46\n\
: 52 6 2 Riv\n: 58 6 0 ers \n: 64 10 -3 glow \n: 76 6 0 be\n: 82 16 2 low\n- 100\n\
* 108 8 7 Shine \n* 116 8 9 on \n: 126 20 7 through\n: 146 12 5 ~\n- 160\n\
: 166 8 4 Shine \n: 174 8 5 on \n* 184 30 12 home\n- 216\n\
R 224 4 0 Tick \nR 228 4 0 tock \nR 232 4 0 clock \nR 236 6 0 stops \nF 244 8 0 hey\n- 254\n\
: 262 5 0 Eve\n: 267 5 2 ry \n: 272 5 4 sin\n: 277 5 5 gle \n: 282 5 7 win\n: 287 5 5 dow \n\
: 292 5 4 in \n: 297 5 2 the \n: 302 5 0 sleep\n: 307 5 2 ing \n: 312 5 4 har\n: 317 5 5 bour \n\
: 322 5 7 waits \n: 327 5 9 for \n: 332 5 7 some\n: 337 5 5 bo\n: 342 5 4 dy \n: 347 5 2 to \n: 352 12 0 sing\n- 366\n\
* 654 8 7 Shine \n* 662 8 9 on \n: 672 20 7 through\n: 692 12 5 ~\n- 706\n\
: 712 8 4 Shine \n: 720 8 5 on \n* 730 30 12 home\n- 762\n\
: 770 6 0 Good\n: 776 6 2  night \n: 784 24 4 all\nE\n";

/// Two parts to the same beat. Together at 9 to 22 s, then part 2 rests until
/// 35 s, part 1 rests from 32 to 50 s, and from 38 to 50 s nobody sings. Part 1
/// ends at 57 s, part 2 already at 53 s.
pub(super) const DUET: &str = "#TITLE:Two Candles\n#ARTIST:Canti & the Embers\n#BPM:240\n#GAP:9000\n\
P1\n: 0 6 0 Light\n: 6 6 2  the \n: 12 10 4 can\n: 24 6 5 dle\n: 30 14 4  now\n- 46\n\
: 52 6 2 Hold\n: 58 6 0  it \n: 64 10 -3 up \n: 76 6 0 and\n: 82 16 2  high\n- 100\n\
* 108 8 7 Shine \n* 116 8 9 on \n: 126 20 7 with\n: 146 12 5  me\n- 160\n\
: 166 8 4 Shine \n: 174 8 5 on \n* 184 30 12 home\n- 216\n\
R 224 4 0 Tick \nR 228 4 0 tock \nR 232 4 0 clock \nR 236 6 0 stops \nF 244 8 0 hey\n- 254\n\
: 262 5 0 Eve\n: 267 5 2 ry \n: 272 5 4 sin\n: 277 5 5 gle \n: 282 5 7 win\n: 287 5 5 dow \n\
: 292 5 4 in \n: 297 5 2 the \n: 302 5 0 sleep\n: 307 5 2 ing \n: 312 5 4 har\n: 317 5 5 bour \n\
: 322 5 7 waits \n: 327 5 9 for \n: 332 5 7 some\n: 337 5 5 bo\n: 342 5 4 dy \n: 347 5 2 to \n: 352 12 0 sing\n- 366\n\
* 654 8 7 Shine \n* 662 8 9 on \n: 672 20 7 with\n: 692 12 5  me\n- 706\n\
: 712 8 4 Shine \n: 720 8 5 on \n* 730 30 12 home\n- 762\n\
P2\n: 4 6 -3 Watch\n: 10 8 -1  the \n: 20 8 0 flame\n: 30 14 0  grow\n- 46\n\
: 58 6 -5 Far \n: 66 8 -3 a\n: 76 8 -5 bove \n: 86 12 -1 us\n- 100\n\
* 108 8 4 Shine \n* 116 8 5 on \n: 126 20 4 for\n: 146 12 2  you\n- 160\n\
: 166 8 0 Burn \n: 174 8 2 on \n: 184 30 7 bright\n- 216\n\
: 420 8 0 Now \n: 430 8 2 the \n: 440 10 4 night \n: 452 18 5 answers\n- 472\n\
* 654 8 4 Shine \n* 662 8 5 on \n: 672 20 4 for\n: 692 12 2  you\n- 706\nE\n";

/// Parts as digits, one per singer: "1112" for three on part 1.
pub(super) fn parts(digits: &str) -> Vec<rsing_format::Part> {
    let part = |digit| match digit {
        '1' => rsing_format::Part::One,
        '2' => rsing_format::Part::Two,
        other => panic!("part {other}"),
    };
    digits.chars().map(part).collect()
}

/// How well each of the singers follows the melody.
pub(super) fn voice(player: usize, ms: f64, note: Option<&NoteTiming>) -> Option<f64> {
    let note = note?;
    let into = ms - note.start_ms;
    // Everybody breathes, and the later ones come in too late.
    if into < 25.0 * player as f64 || note.end_ms - ms < 40.0 {
        return None;
    }
    let vibrato = if note.end_ms - note.start_ms > 900.0 && into > 500.0 {
        0.45 * (ms / 1000.0 * 5.8 * std::f64::consts::TAU).sin()
    } else {
        0.05 * (ms / 90.0).sin()
    };
    let wrong = match player {
        0 => false,
        1 => (note.start_ms as u64 / 125).is_multiple_of(7),
        2 => (note.start_ms as u64 / 125).is_multiple_of(4),
        _ => (note.start_ms as u64 / 125).is_multiple_of(3),
    };
    Some(note.pitch + vibrato + if wrong { 3.6 } else { 0.0 } + 0.1 * player as f64)
}

pub(super) struct Simulation {
    pub voices: Vec<SongVoice>,
    pub engine: rsing_ui::GameplayEngine,
    pub show: Show,
    clock: Arc<SongClock>,
    pub now_ms: f64,
}

impl Simulation {
    pub fn new(song: rsing_format::Song, players: usize) -> Self {
        let parts: Vec<_> = (0..players).map(rsing_ui::usual_part).collect();
        Self::with_parts(song, &parts)
    }

    pub fn with_parts(song: rsing_format::Song, parts: &[rsing_format::Part]) -> Self {
        let clock = Arc::new(SongClock::new());
        let voices = SongVoice::all(&song);
        let engine = rsing_ui::GameplayEngine::with_voices(
            &song,
            &voices,
            parts,
            44_100,
            2_048,
            clock.clone(),
            rsing_scoring::Difficulty::Medium,
        );
        Self {
            voices,
            engine,
            show: Show::default(),
            clock,
            now_ms: 0.0,
        }
    }

    /// Sing until this moment, one microphone block and three frames at a time.
    pub fn run_to(
        &mut self,
        until_ms: f64,
        voice: impl Fn(usize, f64, Option<&NoteTiming>) -> Option<f64>,
    ) {
        let block = self.engine.block_duration_ms();
        let policy = rsing_ui::motion::policy();
        while self.now_ms < until_ms {
            let step = block.min(until_ms - self.now_ms).max(0.01);
            self.now_ms += step;
            self.clock.set_position_ms(self.now_ms);
            let heard = self.now_ms - self.engine.mic_delay_ms();
            let note = |n: &&NoteTiming| n.start_ms <= heard && heard < n.end_ms;
            for player in 0..self.engine.num_players {
                let own = &self.voices[self.engine.voice_of()[player]].model;
                let sung = voice(player, heard, own.notes.iter().find(note));
                self.engine
                    .hear(player, if sung.is_some() { 0.7 } else { 0.02 });
                self.engine.record_pitch(player, sung);
            }
            let finished = self.engine.update(&self.voices);
            let scores = self.engine.live_scores();
            for frame in 0..3 {
                let dt = step / 3.0;
                self.engine.feedback.advance(dt, &scores);
                if policy.reduced() {
                    self.engine.feedback.reduce_motion(&scores);
                }
                let now = self.now_ms - step + dt * (frame + 1) as f64;
                let lines = if frame == 0 { &finished[..] } else { &[] };
                self.show
                    .advance(dt, now, &mut self.engine, &self.voices, lines);
            }
        }
    }

    pub fn draw(
        &mut self,
        text: &mut TextRenderer,
        gpu: &Gpu,
        list: &mut DrawList,
        names: &[String],
        (w, h): (f32, f32),
        adjust: impl Fn(&mut GameplayView<'_>),
    ) {
        let scores = self.engine.live_scores();
        let attainable = self.engine.attainable_scores();
        let sung = self.engine.sung(&self.voices);
        let end = sung.map(|voice| voice.model.end_ms()).fold(0.0, f64::max);
        let mut view = GameplayView {
            voice_of: self.engine.voice_of(),
            feedback: Some(&self.engine.feedback),
            names: &names[..self.engine.num_players],
            mics: &self.engine.mics,
            scores: &scores,
            attainable: &attainable,
            samples: &self.engine.judged,
            note_hits: self.engine.note_hits(),
            difficulty: "medium",
            difficulties: self.engine.difficulties(),
            mic_delay_ms: self.engine.mic_delay_ms(),
            audio_duration_ms: Some(end + 6_000.0),
            ..GameplayView::new(&self.voices)
        };
        adjust(&mut view);
        rsing_ui::gameplay::draw_gameplay(
            text,
            gpu,
            list,
            self.now_ms,
            &view,
            &mut self.show,
            w,
            h,
        );
    }

    fn publish(&self) {
        rsing_ui::stage::publish(rsing_ui::stage::StageFrame {
            time_ms: self.now_ms,
            role: rsing_ui::stage::StageRole::Singing,
            policy: rsing_ui::motion::policy(),
            song: Some(rsing_ui::singing::stage_show(
                self.engine.sung(&self.voices),
                &self.show,
                self.engine.num_players,
                self.now_ms,
            )),
            ..Default::default()
        });
    }
}

/// The show of a song in this view, on the normal screen or on "Retro".
pub(super) fn show(view: rsing_library::StageView, retro: bool) -> Show {
    let mut show = Show::new(view);
    let mut options = *show.options();
    if retro {
        options.screen = rsing_library::SingScreen::Retro;
    }
    show.set_options(options);
    show
}

fn names() -> [String; MAX_PLAYERS] {
    ["Alex", "Samantha", "Kim", "Robin", "Nele", "Charlotte"].map(String::from)
}

/// RSING_SCENE_SHEETS=own gives every singer a note sheet in the exported scenes.
pub(super) fn sheet_mode() -> SheetMode {
    let code = std::env::var("RSING_SCENE_SHEETS").unwrap_or_default();
    SheetMode::from_code(&code)
}

/// A bright, busy picture instead of a video: the worst case for all text.
fn bright_picture(list: &mut DrawList, w: f32, h: f32) {
    let white = rsing_render::Color::WHITE;
    list.gradient(
        0.0,
        0.0,
        w,
        h,
        0.0,
        white,
        rsing_render::Color::rgb8(214, 232, 250),
        false,
    );
    for i in 0..9 {
        let d = h * (0.16 + 0.05 * (i % 4) as f32);
        let (x, y) = (
            w * (0.05 + 0.11 * i as f32),
            h * (0.1 + 0.27 * (i % 3) as f32),
        );
        let shade = [
            rsing_render::Color::rgb8(255, 214, 120),
            rsing_render::Color::rgb8(120, 200, 220),
            rsing_render::Color::rgb8(240, 150, 160),
        ][i % 3];
        list.circle(x, y, d, shade.with_alpha(0.75));
    }
}

#[test]
fn the_stage_is_drawn_in_windows_of_every_shape() {
    use rsing_library::StageView;
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    for (players, view, retro) in [
        (1, StageView::Full),
        (2, StageView::Focus),
        (4, StageView::Full),
        (6, StageView::Full),
        (6, StageView::Focus),
        (1, StageView::Lyrics),
    ]
    .into_iter()
    .flat_map(|(players, view)| [(players, view, false), (players, view, true)])
    {
        let mut sim = Simulation::new(rsing_format::parse_song(CHART), players);
        sim.show = show(view, retro);
        sim.run_to(21_600.0, voice);
        for size in [
            (1280.0, 230.0),
            (1280.0, 90.0),
            (120.0, 900.0),
            (60.0, 40.0),
        ] {
            for (large, sheet_mode) in [
                (false, SheetMode::Shared),
                (true, SheetMode::Shared),
                (false, SheetMode::Own),
                (true, SheetMode::Own),
            ] {
                let mut list = DrawList::new();
                sim.draw(&mut text, &gpu, &mut list, &names(), size, |view| {
                    view.large_lyrics = large;
                    view.sheet_mode = sheet_mode;
                });
                assert!(!list.items.is_empty());
            }
        }
    }
}

/// Sung stretches, chorus and the results of the lines were missing on "Retro".
#[test]
fn the_time_bar_tells_the_same_on_both_screens() {
    use rsing_library::StageView;
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    for (chart, singers, heights) in [(CHART, "11", [6.0, 8.0]), (DUET, "12", [5.0, 5.0])] {
        // Everything on the bar: where it stands, as a share of it, and its color.
        let mut stretches = |retro: bool, height: f32| {
            let song = rsing_format::parse_song(chart);
            let mut sim = Simulation::with_parts(song, &parts(singers));
            sim.show = show(StageView::Full, retro);
            sim.run_to(21_600.0, voice);
            let mut list = DrawList::new();
            let size = (1280.0, 720.0);
            sim.draw(&mut text, &gpu, &mut list, &names(), size, |_| {});
            let on_bar = |item: &&rsing_render::Instance| {
                let [_, y, w, h] = item.pos_size;
                y > 650.0 && w > 5.0 && (h - height).abs() < 0.01
            };
            let bar: Vec<_> = list.items.iter().filter(on_bar).copied().collect();
            let [x, _, w, _] = bar.first().expect("the bar").pos_size;
            let share = |item: &rsing_render::Instance| {
                let [from, _, wide, _] = item.pos_size;
                ((from - x) / w, wide / w, item.color)
            };
            bar.iter().map(share).collect::<Vec<_>>()
        };
        let (new, old) = (stretches(false, heights[0]), stretches(true, heights[1]));
        // The whole song, two sung stretches and three lines.
        assert!(new.len() >= 6, "{singers}: {}", new.len());
        assert_eq!(new.len(), old.len(), "{singers}");
        for (a, b) in new.iter().zip(&old) {
            let near = (a.0 - b.0).abs() < 0.002 && (a.1 - b.1).abs() < 0.002;
            assert!(near && a.2 == b.2, "{singers}: {a:?} {b:?}");
        }
    }
}

/// Before a long intro, the notes and the words stood there until the last number,
/// and left right after it.
#[test]
fn the_count_in_shows_only_what_stays_when_the_song_starts() {
    use rsing_library::StageView;
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    for (chart, singers) in [(CHART, "11"), (DUET, "12")] {
        for (gap_ms, stays) in [(3_000, true), (7_000, true), (20_000, false)] {
            for retro in [false, true] {
                let mut song = rsing_format::parse_song(chart);
                song.metadata.gap_ms = gap_ms;
                let mut sim = Simulation::with_parts(song, &parts(singers));
                sim.show = show(StageView::Full, retro);
                // Before the number leaves, all that can be read here are the words.
                for left_ms in [3_000.0, 1_000.0, 300.0] {
                    sim.now_ms = -left_ms;
                    let mut list = DrawList::new();
                    let size = (1280.0, 720.0);
                    sim.draw(&mut text, &gpu, &mut list, &names(), size, |view| {
                        view.playback_start_ms = Some(0.0);
                        view.count_in_ms = Some(left_ms);
                    });
                    let read = |item: &&rsing_render::Instance| {
                        item.params[0] == rsing_render::draw::KIND_TEXT && item.color[3] > 0.0
                    };
                    let words = list.items.iter().filter(read).count();
                    let place = format!("{singers}, {gap_ms} ms, retro {retro}, {left_ms} left");
                    assert_eq!(words > 0, stays, "{place}: {words}");
                }
            }
        }
    }
}

#[test]
fn a_run_up_shows_only_where_somebody_sings() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    // A verse, and the middle of the long break.
    for (now, shown) in [(15_300.0, true), (36_000.0, false)] {
        let mut sim = Simulation::new(rsing_format::parse_song(CHART), 1);
        sim.run_to(now, voice);
        let mut items = |goal: Option<f64>| {
            let mut list = DrawList::new();
            let size = (1280.0, 720.0);
            sim.draw(&mut text, &gpu, &mut list, &names(), size, |view| {
                view.continues_at_ms = goal;
                view.counted_ms = goal.map(|goal| goal - now);
            });
            list.items.len()
        };
        assert_eq!(items(Some(now + 2_000.0)) > items(None), shown, "{now}");
    }
}

#[test]
fn the_points_of_a_medley_song_are_bright_when_everything_is_sung() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("skipped: no GPU");
        return;
    };
    let mut text = TextRenderer::new();
    let mut renderer = Renderer::new(Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let (width, height) = (1280, 720);
    // How much the first score stands out from its card.
    let mut score = |now: f64, points_stay: bool| {
        let mut sim = Simulation::new(rsing_format::parse_song(CHART), 2);
        sim.run_to(now, voice);
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let mut list = DrawList::new();
        let size = (width as f32, height as f32);
        sim.draw(&mut text, &gpu, &mut list, &names(), size, |view| {
            view.points_stay = points_stay;
        });
        let (texture, target) = rsing_render::offscreen_target(&gpu.device, width, height);
        text.atlas.prepare(&gpu.device, &gpu.queue);
        let target = Target {
            view: &target,
            width,
            height,
        };
        renderer.render(&mut text.atlas, &target, Some(rsing_render::BG), &list);
        let pixels = rsing_render::readback_rgba8(&gpu, &texture, width, height);
        let green = |(x, y): (u32, u32)| pixels[((y * width + x) * 4 + 1) as usize];
        let places = (108..136).flat_map(|y| (648..740).map(move |x| (x, y)));
        let shades: Vec<u8> = places.map(green).collect();
        shades.iter().max().unwrap() - shades.iter().min().unwrap()
    };
    let singing = score(21_600.0, false);
    println!(
        "VALUES {singing} {} {}",
        score(63_500.0, false),
        score(63_500.0, true)
    );
    // As in the middle of the pause that follows the song.
    assert!(score(63_500.0, false) < singing - 40, "an outro is calm");
    assert!(score(63_500.0, true).abs_diff(singing) <= 3);
}

/// `RSING_SING_OUTPUT=dir cargo test -p rsing-bin export_singing_scenes -- --ignored`
/// Optional: RSING_SCENE_FILTER, RSING_SCENE_THEME, RSING_SCENE_LANGUAGE,
/// RSING_SCENE_SIZES ("1280x720,1920x1080") and RSING_SCENE_SHEETS ("own").
#[test]
#[ignore = "manual GPU scene export; set RSING_SING_OUTPUT"]
fn export_singing_scenes() {
    use rsing_library::StageView;
    let out = PathBuf::from(std::env::var_os("RSING_SING_OUTPUT").expect("RSING_SING_OUTPUT"));
    std::fs::create_dir_all(&out).unwrap();
    let setting = |key: &str, default: &str| std::env::var(key).unwrap_or_else(|_| default.into());
    let filter = setting("RSING_SCENE_FILTER", "");
    let theme = setting("RSING_SCENE_THEME", "starlight");
    let code = setting("RSING_SCENE_LANGUAGE", "en");
    rsing_ui::i18n::set_language(rsing_library::Language::from_code(&code));
    rsing_render::set_active_palette(rsing_render::palette_for(&theme, "gameplay"));
    let sizes: Vec<(u32, u32)> = setting("RSING_SCENE_SIZES", "1280x720")
        .split(',')
        .map(|size| {
            let (w, h) = size.split_once('x').expect("WIDTHxHEIGHT");
            (w.parse().unwrap(), h.parse().unwrap())
        })
        .collect();
    let gpu = rsing_render::create_gpu().expect("GPU required for visual acceptance");
    let mut renderer = Renderer::new(Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let mut text = TextRenderer::new();
    // Name, parts of a duet, moment, view, bright video.
    let duets = [
        ("duet-intro", "12", 6_400.0, StageView::Full, true),
        ("duet-verse", "12", 13_400.0, StageView::Full, false),
        ("duet-letters", "12", 13_400.0, StageView::Full, false),
        ("duet-verse-three", "121", 13_400.0, StageView::Full, true),
        ("duet-verse-four", "1212", 15_300.0, StageView::Full, false),
        (
            "duet-golden-uneven",
            "1112",
            21_600.0,
            StageView::Full,
            false,
        ),
        ("duet-golden-two", "12", 16_300.0, StageView::Full, true),
        ("duet-line", "12", 18_900.0, StageView::Full, false),
        ("duet-rest", "12", 28_500.0, StageView::Full, false),
        ("duet-rest-bright", "1212", 28_500.0, StageView::Full, true),
        ("duet-return", "12", 32_600.0, StageView::Full, true),
        ("duet-solo", "12", 36_500.0, StageView::Full, false),
        ("duet-break", "12", 43_000.0, StageView::Full, true),
        ("duet-over", "12", 55_000.0, StageView::Full, false),
        ("duet-focus", "12", 21_600.0, StageView::Focus, true),
        ("duet-focus-four", "1212", 21_600.0, StageView::Focus, false),
        ("duet-lyrics", "12", 18_900.0, StageView::Lyrics, true),
        (
            "duet-lyrics-uneven",
            "1112",
            28_500.0,
            StageView::Lyrics,
            false,
        ),
        (
            "duet-lyrics-four",
            "1212",
            13_400.0,
            StageView::Lyrics,
            true,
        ),
        ("duet-large", "12", 28_500.0, StageView::Full, true),
        ("duet-large-verse", "121", 13_400.0, StageView::Full, false),
        ("duet-named", "12", 28_500.0, StageView::Full, false),
        (
            "duet-named-lyrics",
            "12",
            13_400.0,
            StageView::Lyrics,
            false,
        ),
        ("duet-mixed", "1212", 13_400.0, StageView::Full, false),
        ("duet-failed", "12", 13_400.0, StageView::Full, false),
        ("duet-long-names", "2111", 13_400.0, StageView::Full, false),
        ("duet-run-up", "12", 13_400.0, StageView::Full, true),
        (
            "duet-run-up-lyrics",
            "2112",
            28_500.0,
            StageView::Lyrics,
            false,
        ),
        ("duet-long-lines", "12", 14_000.0, StageView::Full, false),
        ("duet-aside", "1", 36_500.0, StageView::Full, true),
        ("duet-aside-both", "22", 28_500.0, StageView::Full, false),
        ("duet-aside-lyrics", "2", 28_500.0, StageView::Lyrics, false),
        ("duet-aside-large", "1", 36_500.0, StageView::Full, false),
        ("duet-alone", "1", 13_400.0, StageView::Full, false),
        ("duet-together", "11", 21_600.0, StageView::Full, false),
        ("duet-verse-five", "12121", 15_300.0, StageView::Full, true),
        ("duet-verse-six", "121212", 13_400.0, StageView::Full, false),
        ("duet-six-uneven", "111112", 21_600.0, StageView::Full, true),
        (
            "duet-six-run-up",
            "121212",
            13_400.0,
            StageView::Full,
            false,
        ),
        ("duet-own-two", "12", 13_400.0, StageView::Full, false),
        ("duet-own-three", "121", 13_400.0, StageView::Full, true),
        ("duet-own-four", "1212", 15_300.0, StageView::Full, false),
        ("duet-own-six", "121212", 21_600.0, StageView::Full, true),
        (
            "duet-own-uneven",
            "111112",
            21_600.0,
            StageView::Full,
            false,
        ),
        ("duet-own-aside", "111", 36_500.0, StageView::Full, false),
        ("duet-own-large", "121212", 28_500.0, StageView::Full, false),
        ("duet-retro", "12", 13_400.0, StageView::Full, false),
        ("duet-retro-rest", "12", 28_500.0, StageView::Full, true),
        ("duet-retro-break", "12", 43_000.0, StageView::Full, false),
        ("duet-retro-three", "121", 15_300.0, StageView::Full, true),
        ("duet-retro-four", "1212", 21_600.0, StageView::Full, false),
        ("duet-retro-six", "121212", 15_300.0, StageView::Full, false),
    ];
    // Name, players, moment, view, bright video.
    let scenes = [
        ("intro-solo", 1, 2_000.0, StageView::Full, true),
        ("entry-solo", 1, 8_300.0, StageView::Full, false),
        ("verse-solo", 1, 10_900.0, StageView::Full, false),
        ("handover-solo", 1, 11_970.0, StageView::Full, false),
        ("chorus-solo", 1, 17_600.0, StageView::Full, false),
        ("golden-solo", 1, 21_900.0, StageView::Full, true),
        ("line-solo", 1, 22_800.0, StageView::Full, false),
        ("flight-solo", 1, 24_050.0, StageView::Full, false),
        ("rap-solo", 1, 23_900.0, StageView::Full, true),
        ("long-solo", 1, 28_500.0, StageView::Full, true),
        ("break-solo", 1, 38_000.0, StageView::Full, true),
        ("outro-solo", 1, 60_500.0, StageView::Full, true),
        ("points-duel", 2, 63_500.0, StageView::Full, false),
        ("points-four", 4, 63_500.0, StageView::Full, true),
        ("verse-duel", 2, 15_300.0, StageView::Full, false),
        ("golden-duel", 2, 21_600.0, StageView::Full, true),
        ("line-duel", 2, 25_500.0, StageView::Full, false),
        ("verse-three", 3, 15_300.0, StageView::Full, false),
        ("golden-four", 4, 21_600.0, StageView::Full, false),
        ("long-four", 4, 28_500.0, StageView::Full, true),
        ("focus-duel", 2, 21_600.0, StageView::Focus, true),
        ("lyrics-solo", 1, 28_500.0, StageView::Lyrics, true),
        ("large-solo", 1, 28_500.0, StageView::Full, true),
        ("large-duel", 2, 10_900.0, StageView::Full, false),
        ("failed-duel", 2, 15_300.0, StageView::Full, false),
        ("mixed-duel", 2, 15_300.0, StageView::Full, false),
        ("verse-five", 5, 15_300.0, StageView::Full, true),
        ("verse-six", 6, 15_300.0, StageView::Full, false),
        ("golden-six", 6, 21_600.0, StageView::Full, true),
        ("artist-six", 6, 21_600.0, StageView::Full, true),
        ("line-six", 6, 25_500.0, StageView::Full, false),
        ("large-six", 6, 28_500.0, StageView::Full, false),
        ("mixed-six", 6, 15_300.0, StageView::Full, false),
        ("focus-six", 6, 21_600.0, StageView::Focus, true),
        ("lyrics-six", 6, 28_500.0, StageView::Lyrics, true),
        ("own-duel", 2, 21_600.0, StageView::Full, false),
        ("own-three", 3, 15_300.0, StageView::Full, true),
        ("own-four", 4, 21_600.0, StageView::Full, false),
        ("own-five", 5, 25_500.0, StageView::Full, true),
        ("own-six", 6, 21_600.0, StageView::Full, false),
        ("own-ink", 2, 21_600.0, StageView::Full, false),
        ("own-ink-later", 2, 22_300.0, StageView::Full, false),
        ("own-ink-three", 3, 15_300.0, StageView::Full, true),
        ("retro-ink", 2, 21_600.0, StageView::Full, true),
        ("own-six-run-up", 6, 15_300.0, StageView::Full, false),
        ("own-large", 6, 28_500.0, StageView::Full, true),
        ("notes-small", 2, 21_600.0, StageView::Full, false),
        ("notes-large", 2, 21_600.0, StageView::Full, false),
        ("notes-large-six", 6, 21_600.0, StageView::Full, false),
        ("tildes-solo", 1, 17_600.0, StageView::Full, false),
        ("retro-tildes", 2, 17_600.0, StageView::Full, true),
        ("letters-solo", 1, 10_900.0, StageView::Full, false),
        ("letters-three", 3, 15_300.0, StageView::Full, true),
        ("own-letters-four", 4, 21_600.0, StageView::Full, false),
        ("own-letters-six", 6, 21_600.0, StageView::Full, true),
        ("retro-letters", 1, 10_900.0, StageView::Full, false),
        ("retro-letters-six", 6, 15_300.0, StageView::Full, true),
        ("stars-pop", 1, 17_130.0, StageView::Full, false),
        ("stars-hit", 1, 10_900.0, StageView::Full, false),
        ("stars-golden", 1, 16_300.0, StageView::Full, true),
        ("stars-line", 1, 19_250.0, StageView::Full, false),
        ("stars-line-late", 1, 19_600.0, StageView::Full, true),
        ("stars-duel", 2, 19_400.0, StageView::Full, false),
        ("stars-own-four", 4, 19_400.0, StageView::Full, false),
        ("retro-intro", 1, 5_500.0, StageView::Full, false),
        ("retro-entry", 1, 8_000.0, StageView::Full, true),
        ("retro-solo", 1, 10_900.0, StageView::Full, false),
        ("retro-stars-golden", 1, 16_300.0, StageView::Full, true),
        ("retro-stars-pop", 1, 17_130.0, StageView::Full, false),
        ("retro-stars-hit", 1, 10_900.0, StageView::Full, false),
        ("retro-stars-line", 1, 19_250.0, StageView::Full, false),
        ("retro-rap", 1, 23_900.0, StageView::Full, true),
        ("retro-long", 1, 28_500.0, StageView::Full, false),
        ("retro-break", 1, 38_000.0, StageView::Full, true),
        ("retro-duel", 2, 21_600.0, StageView::Full, false),
        ("retro-three", 3, 15_300.0, StageView::Full, true),
        ("retro-stars-four", 4, 19_400.0, StageView::Full, false),
        ("retro-five", 5, 21_600.0, StageView::Full, true),
        ("retro-six", 6, 15_300.0, StageView::Full, false),
        ("retro-large-six", 6, 28_500.0, StageView::Full, true),
        ("retro-failed", 2, 15_300.0, StageView::Full, false),
        ("retro-focus", 2, 21_600.0, StageView::Focus, false),
        ("retro-controls", 2, 21_600.0, StageView::Full, false),
        ("retro-controls-focus", 2, 21_600.0, StageView::Focus, false),
        (
            "normal-controls-focus",
            2,
            21_600.0,
            StageView::Focus,
            false,
        ),
        ("retro-lyrics", 2, 21_600.0, StageView::Lyrics, true),
        ("retro-run-up", 2, 15_300.0, StageView::Full, false),
        ("vocals-solo", 1, 10_900.0, StageView::Full, true),
        ("vocals-late-six", 6, 15_300.0, StageView::Full, false),
        ("retro-vocals", 2, 21_600.0, StageView::Full, true),
    ];
    let solos = scenes.map(|(name, players, ..)| (name, &"111111"[..players]));
    let solos = solos.into_iter().zip(scenes);
    let solos = solos.map(|((name, parts), (.., now, view, bright))| {
        let long = "#ARTIST:The Extraordinarily Verbose Orchestra feat. Somebody Else";
        let chart = match name {
            "artist-six" => CHART.replace("#ARTIST:Canti & the Embers", long),
            _ if name.contains("tildes") => CHART.replace(
                "on \n: 126 20 7 through\n: 146 12 5 ~",
                "on \n: 126 6 7 through\n: 132 6 9 ~\n: 138 8 7 ~ \n: 146 4 5 oh\n: 150 8 4 ~h",
            ),
            _ => CHART.to_string(),
        };
        (name, chart, parts, now, view, bright)
    });
    let duets = duets.map(|(name, parts, now, view, bright)| {
        let chart = match name {
            _ if name.starts_with("duet-named") || name == "duet-long-names" => {
                format!("#P1:The Northern Lighthouse Choir\n#P2:Ember\n{DUET}")
            }
            // Every line of the first chorus is as long as three.
            "duet-long-lines" => DUET
                .replace(": 82 16 2  high", &": 82 1 2  higher".repeat(15))
                .replace(": 86 12 -1 us", &": 86 1 -1  forever".repeat(11))
                .replace("higher:", "higher\n:")
                .replace("forever:", "forever\n:"),
            _ => DUET.to_string(),
        };
        (name, chart, parts, now, view, bright)
    });
    for (name, chart, digits, now, stage_view, bright) in solos.chain(duets) {
        if !filter.is_empty() && !filter.split(',').any(|part| name.contains(part)) {
            continue;
        }
        let song = rsing_format::parse_song(&chart);
        let mut sim = Simulation::with_parts(song, &parts(digits));
        sim.show = show(stage_view, name.contains("retro"));
        let record = |score, holder: &str| {
            let holder = holder.to_string();
            Some(SongRecord { score, holder })
        };
        // The parts of a duet have records of their own.
        let own = |part| match part {
            Some(rsing_format::Part::Two) => record(5_200, "Samantha"),
            _ => record(7_450, "Robin"),
        };
        let players = 0..sim.engine.num_players;
        let records: Vec<_> = players.map(|p| own(sim.engine.part(p))).collect();
        sim.show.set_records(records);
        if name.contains("ink") {
            sim.show.start_inked(Some(0));
        }
        if name.contains("mixed") {
            use rsing_scoring::Difficulty::{Easy, Hard};
            let levels = [Easy, Hard, Hard, Easy, Hard, Easy];
            let players = sim.engine.num_players;
            sim.engine.set_player_difficulties(&levels[..players]);
        }
        if name.contains("failed") {
            sim.engine
                .observe_mics(&[MicState::Muted, MicState::Failed]);
        }
        if name.contains("stars") {
            // Somebody who hits every note and never breathes.
            let model = |player: usize| &sim.voices[sim.engine.voice_of()[player]].model;
            let notes: Vec<_> = (0..sim.engine.num_players)
                .map(|player| model(player).notes.clone())
                .collect();
            sim.run_to(now, |player, ms, _| {
                rsing_ui::sheet::nearest_pitch(ms, &notes[player])
            });
        } else {
            if name.contains("controls") {
                sim.run_to(now - 300.0, voice);
                sim.show.wake_controls();
            }
            sim.run_to(now, voice);
        }
        let can_skip = sim.engine.skip(&sim.voices, now).is_some();
        for &(width, height) in &sizes {
            let (w, h) = (width as f32, height as f32);
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            sim.publish();
            let mut list = DrawList::new();
            if bright {
                bright_picture(&mut list, w, h);
            }
            let singers = if name == "duet-long-names" {
                let mut long = names();
                long[1] = "Maximiliane-Charlotte".into();
                long[2] = "Bartholomew".into();
                long[3] = "Samantha".into();
                long
            } else {
                names()
            };
            sim.draw(&mut text, &gpu, &mut list, &singers, (w, h), |view| {
                view.has_video = bright;
                view.can_skip = can_skip;
                view.large_lyrics = name.contains("large") && !name.contains("notes");
                view.sheet_mode = if name.contains("own-") {
                    SheetMode::Own
                } else {
                    sheet_mode()
                };
                view.note_size = match name {
                    _ if name.contains("notes-small") => NoteSize::Small,
                    _ if name.contains("notes-large") => NoteSize::Large,
                    _ => NoteSize::Normal,
                };
                view.pitch_letters = name.contains("letters");
                view.points_stay = name.starts_with("points");
                view.continues_at_ms = name.contains("run-up").then_some(now + 1_700.0);
                view.counted_ms = name.contains("run-up").then_some(1_700.0);
                if name.contains("controls-focus") {
                    view.vocal_level = 0;
                }
                if name.contains("vocals") {
                    let late = name.contains("late");
                    view.vocal_level = if late { 100 } else { 30 };
                    view.vocal_hint = rsing_audio::VocalStatus {
                        source: if late {
                            rsing_audio::VocalSource::Preparing
                        } else {
                            rsing_audio::VocalSource::Separated
                        },
                        level: view.vocal_level,
                    };
                }
            });
            let (texture, target) = rsing_render::offscreen_target(&gpu.device, width, height);
            text.atlas.prepare(&gpu.device, &gpu.queue);
            renderer.render(
                &mut text.atlas,
                &Target {
                    view: &target,
                    width,
                    height,
                },
                Some(rsing_render::BG),
                &list,
            );
            let pixels = rsing_render::readback_rgba8(&gpu, &texture, width, height);
            let suffix = if height == 720 {
                String::new()
            } else {
                format!("-{height}")
            };
            rsing_render::save_rgba8_png(
                &out.join(format!("{name}{suffix}.png")),
                width,
                height,
                &pixels,
            )
            .unwrap();
        }
    }
}

/// Building the picture must stay far below one frame, at the end of a song as
/// well as at its start.
#[test]
#[ignore = "timing; run in a release build"]
fn measure_gameplay_draw_time() {
    let gpu = rsing_render::create_gpu().expect("GPU");
    let mut text = TextRenderer::new();
    // The chart again and again: six minutes, for one voice and for two.
    let mut notes = String::new();
    for round in 0..80 {
        for i in 0..9 {
            let kind = if i % 4 == 3 { '*' } else { ':' };
            let start = round * 72 + i * 7;
            notes += &format!("{kind} {start} 6 {} la{} \n", (i * 5 + round) % 13, i);
        }
        notes += &format!("- {}\n", round * 72 + 66);
    }
    let header = "#TITLE:Long\n#ARTIST:Synthetic\n#BPM:240\n#GAP:3000\n";
    for (name, chart, parts) in [
        ("one voice", format!("{header}{notes}"), parts("1111")),
        (
            "two voices",
            format!("{header}P1\n{notes}P2\n{notes}"),
            parts("1212"),
        ),
        ("six singers", format!("{header}{notes}"), parts("111111")),
        ("six in Retro", format!("{header}{notes}"), parts("111111")),
    ] {
        let mut sim = Simulation::with_parts(rsing_format::parse_song(&chart), &parts);
        if name.ends_with("Retro") {
            sim.show = show(rsing_library::StageView::Full, true);
        }
        for until in [10_000.0, 180_000.0, 350_000.0] {
            sim.run_to(until, voice);
            sim.publish();
            let mut times: Vec<f64> = (0..200)
                .map(|_| {
                    text.atlas.begin_frame(&gpu.device, &gpu.queue);
                    let mut list = DrawList::new();
                    let start = std::time::Instant::now();
                    let size = (2560.0, 1440.0);
                    sim.draw(&mut text, &gpu, &mut list, &names(), size, |_| {});
                    start.elapsed().as_secs_f64() * 1000.0
                })
                .collect();
            times.sort_by(f64::total_cmp);
            println!(
                "{name} at {until} ms: median {:.2} ms, 95 % {:.2} ms",
                times[100], times[190]
            );
            assert!(times[100] < 2.0, "{name}: median {} ms", times[100]);
        }
    }
}
