//! Exported pictures of a song's start, pause and continuation. They extend
//! `motion_scenes`, which `tools/motion-scenes.py` runs.
use super::*;
use rsing_platform::mic::MicState;
use rsing_render::image::ImageData;
use rsing_ui::count_in::Singer;
use rsing_ui::{motion::*, stage::*, MAX_PLAYERS};

pub(super) const CASES: [&str; 23] = [
    "countdown",
    "countdown-long",
    "countdown-bare",
    "medley-countdown",
    "medley-loading",
    "medley-next",
    "medley-lead",
    "pause",
    "pause-long",
    "pause-medley",
    "pause-muted",
    "pause-phone",
    "run-up",
    "duet-countdown",
    "duet-named",
    "duet-paused",
    "duet-run-up",
    "countdown-retro",
    "countdown-intro",
    "countdown-intro-retro",
    "duet-countdown-retro",
    "medley-next-retro",
    "pause-retro",
];

/// Notes and words from 0.8 to 11.3 s; nothing real is quoted.
pub(super) fn song() -> rsing_format::Song {
    rsing_format::parse_song(
        "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#YEAR:2024\n#BPM:120\n#GAP:800\n#AUDIO:test.wav\n\
         : 0 4 0 We\n: 4 4 2  light\n: 8 6 2  up\n* 14 6 5  the\n: 20 4 4  mid\n: 24 4 2 night\n- 30\n\
         : 32 4 2 Let\n: 36 4 3  it\n: 40 8 4  shine\n- 50\n: 54 6 0 A\n: 60 8 4 gain\n: 70 14 2  tonight\nE\n",
    )
}

/// The same song with a second part. RSING_SCENE_PARTS ("1112") tells who sings
/// which one, otherwise the singers take turns.
fn duet(named: bool) -> rsing_format::Song {
    let names = if named {
        "#P1:Ember\n#P2:The Northern Lighthouse Choir\n"
    } else {
        ""
    };
    rsing_format::parse_song(&format!(
        "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#YEAR:2024\n{names}#BPM:120\n#GAP:800\n#AUDIO:test.wav\n\
         P1\n: 0 4 0 We\n: 4 4 2  light\n: 8 6 2  up\n* 14 6 5  the\n: 20 4 4  mid\n: 24 4 2 night\n- 30\n\
         : 32 4 2 Let\n: 36 4 3  it\n: 40 8 4  shine\n- 50\n: 54 6 0 A\n: 60 8 4 gain\n: 70 14 2  tonight\n\
         P2\n: 2 4 -3 You\n: 6 8 -1  hold\n* 14 6 2  the\n: 20 8 0  dark\n- 30\n\
         : 34 6 -1 Let\n: 40 8 0  go\n- 50\n: 60 8 2 And\n: 70 14 -1  fly\nE\n",
    ))
}

pub(super) fn parts(players: usize) -> Vec<rsing_format::Part> {
    let usual = (0..players).map(rsing_ui::usual_part).collect();
    let chosen = std::env::var("RSING_SCENE_PARTS").ok();
    chosen.map_or(usual, |digits| sing_scenes::parts(&digits))
}

/// A bright coast at noon: the hardest case for light text and notes.
pub(super) fn photo(w: u32, h: u32) -> ImageData {
    let rgba = (0..w * h)
        .flat_map(|i| {
            let (x, y) = ((i % w) as f32 / w as f32, (i / w) as f32 / h as f32);
            let wave = ((x * 23.0 + (y * 40.0).sin() * 1.5).sin() * 0.5 + 0.5) * 30.0;
            let sun = 1.0 - ((x - 0.7).powi(2) * 3.0 + (y - 0.25).powi(2)).sqrt() * 2.6;
            let [r, g, b] = if y < 0.55 {
                [150.0 + 90.0 * y, 200.0 + 40.0 * y, 250.0]
            } else {
                [230.0 - wave, 205.0 - wave, 150.0 - wave]
            };
            let light = sun.clamp(0.0, 1.0) * 120.0;
            let level = |v: f32| (v + light).clamp(0.0, 255.0) as u8;
            [level(r), level(g), level(b), 255]
        })
        .collect();
    ImageData {
        width: w,
        height: h,
        rgba,
    }
}

fn gpu_handles(gpu: &Gpu) -> Gpu {
    Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    }
}

fn entry(case: &str) -> rsing_library::SongIndexEntry {
    let long = case.ends_with("-long");
    let (title, artist) = if long {
        (
            "Lighthousekeepersgranddaughtersseasidecafé by Moonlight (Extended Version)",
            "The Orchestra of the Long Forgotten Seasons feat. Maximiliana of the Mornings",
        )
    } else {
        ("Dragonlight", "Canti & the Embers")
    };
    let mut metadata = song().metadata;
    metadata.year = metadata.year.filter(|_| case != "countdown-bare");
    let picture = |wanted: bool, name: &str| wanted.then(|| PathBuf::from(name));
    rsing_library::SongIndexEntry {
        facts: Default::default(),
        title: title.into(),
        artist: artist.into(),
        medley: None,
        txt_path: case.into(),
        folder: ".".into(),
        category: String::new(),
        metadata,
        lyrics: Default::default(),
        audio: None,
        video: None,
        cover: picture(case != "countdown-bare", "cover.png"),
        background: picture(!long, "background.png"),
    }
}

struct Scene<'a> {
    case: &'a str,
    song: rsing_format::Song,
    entry: rsing_library::SongIndexEntry,
    names: Vec<String>,
    counting: song_start::Counting,
    cue: rsing_ui::countdown_motion::CountdownMotion,
    gpu: Gpu,
}

impl Scene<'_> {
    fn retro(&self) -> bool {
        self.case.ends_with("-retro")
    }

    /// Milliseconds after the beginning of the case.
    fn times(&self) -> &'static [f64] {
        match self.case {
            "duet-countdown" => &[60.0, 700.0, 2_600.0, 2_800.0, 2_920.0],
            "duet-named" | "duet-paused" => &[700.0],
            "duet-run-up" => &[700.0],
            "countdown" => &[60.0, 700.0, 1_700.0, 2_600.0, 2_800.0, 2_920.0, 3_010.0],
            // Its files take longer than the countdown.
            "countdown-long" => &[1_200.0, 3_400.0],
            // A long intro follows, so the notes come much later.
            "countdown-intro" | "countdown-intro-retro" => &[1_700.0, 2_880.0, 3_200.0],
            "medley-loading" => &[600.0],
            "countdown-retro" | "duet-countdown-retro" => &[700.0, 1_700.0, 2_800.0, 3_010.0],
            "medley-next-retro" => &[800.0],
            "medley-next" => &[60.0, 800.0, 1_650.0],
            "medley-lead" => &[100.0, 2_000.0, 3_800.0, 4_600.0, 6_500.0],
            "run-up" => &[0.0, 60.0, 700.0, 1_500.0, 2_600.0, 4_000.0],
            // The panel comes, a setting is chosen, and the panel leaves.
            "pause" => &[40.0, 400.0, 1_400.0, 2_040.0],
            "pause-long" | "pause-medley" | "pause-muted" | "pause-phone" | "pause-retro" => {
                &[1_400.0]
            }
            _ => &[1_700.0],
        }
    }

    fn counted(&self, time: f64) -> bool {
        let counted = match self.case {
            "duet-run-up" => false,
            case => case.starts_with("countdown") || case.starts_with("duet"),
        };
        (counted && time < 3_000.0) || self.case.starts_with("medley-c")
    }

    fn state(&self, time: f64) -> AppState {
        if self.counted(time) || self.case == "medley-loading" {
            AppState::Countdown
        } else {
            AppState::Gameplay
        }
    }

    /// Countdown time that is left. It stops short of the start while files are
    /// missing.
    fn remaining(&self, time: f64) -> f64 {
        match self.case {
            "medley-loading" => 0.0,
            _ => (3_000.0 - time).max(if self.case == "countdown-long" {
                rsing_ui::count_in::HANDOVER_MS
            } else {
                0.0
            }),
        }
    }

    fn step(&mut self, time: f64, dt: f64) {
        let waiting = match self.case {
            "medley-loading" => Some(time),
            "countdown-long" => Some(time - 2_700.0).filter(|ms| *ms > 0.0),
            _ => None,
        };
        self.counting.pose(time, waiting);
        let remaining = self.remaining(time);
        self.cue
            .observe((remaining > 0.0).then_some(remaining), None);
        self.cue.advance(dt);
    }

    /// Draw the interface, and return the place of the cover.
    fn draw(
        &self,
        time: f64,
        over_picture: bool,
        cover: bool,
        text: &mut TextRenderer,
        list: &mut DrawList,
        (w, h): (f32, f32),
    ) -> Option<(Rect, f32)> {
        if self.state(time) == AppState::Countdown {
            let view = rsing_library::StageView::Full;
            let mut stage = song_start::Stage::new(&self.song, view);
            stage.show = sing_scenes::show(view, self.retro());
            let parts = parts(self.names.len());
            let part_names = stage.part_names(&parts);
            let voice_of = stage.voice_of(&parts);
            let mut singers = Vec::new();
            for (i, name) in self.names.iter().enumerate() {
                singers.push(Singer {
                    name,
                    level: [0.7, 0.0, 0.25, 0.0, 0.5, 0.1][i],
                    mic: [
                        MicState::Works,
                        MicState::Muted,
                        MicState::Works,
                        MicState::Failed,
                        MicState::Works,
                        MicState::Works,
                    ][i],
                    part: part_names.get(i).map(String::as_str),
                    record: self.counting.own_record(i),
                });
            }
            let medley = self.case.starts_with("medley");
            let song = song_start::CountedSong::new(Some(&self.entry), medley.then_some((2, 5)));
            let settings = rsing_library::Settings {
                sheet_mode: sing_scenes::sheet_mode(),
                ..Default::default()
            };
            let left = self.remaining(time);
            let scene = self
                .counting
                .scene(&song, &singers, false, cover, left, &self.cue);
            let duet = self.counting.duet(&stage, &voice_of);
            let scene = rsing_ui::count_in::CountIn {
                duet,
                own_sheets: song_start::own_sheets(settings.sheet_mode, &voice_of),
                retro: song_start::retro(stage.show.options().screen, singers.len(), &voice_of),
                ..scene
            };
            let levels = [rsing_scoring::Difficulty::Medium; MAX_PLAYERS];
            let look = song_start::StageLook {
                voice_of: &voice_of,
                range: Range {
                    start_ms: 0.0,
                    end_ms: Some(180_000.0),
                    ..Default::default()
                },
                age_ms: self.counting.stage_ms(),
                difficulties: &levels[..singers.len()],
                difficulty: "medium",
                mic_delay_ms: 200.0,
                settings: &settings,
                sheet_mode: settings.sheet_mode,
            };
            let stage = (self.case != "medley-loading").then_some((&mut stage, look));
            let hits = &mut Vec::new();
            let gpu = &self.gpu;
            song_start::draw(&scene, stage, over_picture, gpu, text, list, w, h, hits);
            let n = singers.len();
            let (remaining, age) = (scene.remaining_ms, scene.age_ms);
            return Some(rsing_ui::count_in::cover(n, remaining, age, w, h));
        }
        match self.case {
            "run-up" | "duet-run-up" => {
                // Paused in the second line; the notes before it are sung.
                const GOAL_MS: f64 = 5_400.0;
                // The number counts first, and then the song runs up to that place.
                let clock = GOAL_MS - 3_000.0 + (time - 3_000.0).max(0.0);
                self.gameplay(
                    clock,
                    GOAL_MS,
                    3_000.0 - time,
                    over_picture,
                    text,
                    list,
                    w,
                    h,
                );
                None
            }
            "pause" | "pause-long" | "pause-medley" | "pause-muted" | "pause-phone"
            | "pause-retro" => {
                self.gameplay(5_600.0, 5_600.0, 0.0, over_picture, text, list, w, h);
                None
            }
            "medley-next" | "medley-next-retro" | "medley-lead" => {
                // The excerpt lies late in its song, 8 s before its first note.
                let shown_ms = if self.case == "medley-lead" {
                    let first_note_ms = self.song.metadata.gap_ms as f64;
                    let clock = first_note_ms - 8_000.0 + time;
                    let goal = if time < 4_000.0 { 0.0 } else { first_note_ms };
                    self.gameplay(clock, goal, goal - clock, over_picture, text, list, w, h);
                    4_000.0
                } else {
                    self.gameplay(time - 1_200.0, 0.0, 0.0, over_picture, text, list, w, h);
                    1_800.0
                };
                let (title, artist) = (&self.entry.title, &self.entry.artist);
                let gpu = &self.gpu;
                rsing_ui::count_in::draw_next_title(
                    title,
                    artist,
                    cover,
                    (time, shown_ms),
                    self.retro(),
                    text,
                    gpu,
                    list,
                    w,
                    h,
                )
            }
            _ => {
                self.gameplay(time - 3_000.0, 0.0, 0.0, over_picture, text, list, w, h);
                None
            }
        }
    }

    /// The pause screen over it, whether it is open and how visible it is.
    fn pause(&self, time: f64, cover: bool) -> Option<(rsing_ui::pause::PauseScene, bool, f32)> {
        use rsing_ui::pause::{PauseRow, EXIT_MS};
        if !self.case.starts_with("pause") {
            return None;
        }
        let medley = self.case == "pause-medley";
        let singers = self.names.iter().cloned();
        let scene = rsing_ui::pause::PauseScene {
            title: self.entry.title.clone(),
            artist: self.entry.artist.clone(),
            note: if medley {
                song_start::medley_place(2, 5, self.entry.metadata.year)
            } else {
                String::new()
            },
            has_cover: cover,
            elapsed_ms: 65_600.0,
            total_ms: 180_000.0,
            singers: singers.zip([10_000, 7_890, 2_760, 990].map(Some)).collect(),
            mics: match self.case {
                "pause-muted" => vec![MicState::Works, MicState::Muted],
                "pause-phone" => vec![MicState::Works, MicState::Away],
                _ => Vec::new(),
            },
            mic_delays: vec![Some(120), Some(200), Some(90), Some(200)],
            lyrics_large: medley,
            vocals: Default::default(),
            row: if time < 1_000.0 {
                PauseRow::Buttons
            } else if medley {
                PauseRow::LyricsSize
            } else {
                PauseRow::MicDelay(0)
            },
        };
        let left = 1.0 - (time - 2_000.0).max(0.0) / EXIT_MS;
        Some((scene, time < 2_000.0, left as f32))
    }

    /// The singing screen with everything sung until `sung_ms`.
    #[allow(clippy::too_many_arguments)]
    fn gameplay(
        &self,
        clock: f64,
        sung_ms: f64,
        counted_ms: f64,
        over_picture: bool,
        text: &mut TextRenderer,
        list: &mut DrawList,
        w: f32,
        h: f32,
    ) {
        let players = self.names.len();
        let song = self.song.clone();
        let mut round = sing_scenes::Simulation::with_parts(song, &parts(players));
        round.show = sing_scenes::show(rsing_library::StageView::Full, self.retro());
        round.run_to(sung_ms, sing_scenes::voice);
        round.now_ms = clock;
        round.draw(text, &self.gpu, list, &self.names, (w, h), |view| {
            view.audio_duration_ms = Some(180_000.0);
            view.has_video = over_picture;
            view.sheet_mode = sing_scenes::sheet_mode();
            view.continues_at_ms = Some(sung_ms).filter(|goal| *goal > clock);
            view.counted_ms = Some(counted_ms).filter(|left| *left > 0.0);
        });
    }
}

pub(super) struct Export<'a> {
    pub out: &'a std::path::Path,
    pub case: &'a str,
    pub mode: &'a str,
    pub policy: MotionPolicy,
    pub language: rsing_library::Language,
    pub sizes: &'a str,
    pub theme: &'a str,
    pub players: usize,
}

pub(super) fn export(settings: Export<'_>) {
    const STEP_MS: f64 = 20.0;
    let Export {
        out, case, mode, ..
    } = settings;
    let gpu = create_gpu().expect("GPU required; acceptance must not silently skip");
    let mut renderer = Renderer::new(gpu_handles(&gpu));
    let mut images = rsing_render::ImageRenderer::new(gpu_handles(&gpu));
    let catalog = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-themes"));
    rsing_render::set_active_palette(catalog.palette_for(settings.theme, "gameplay"));
    let names = [
        "Alexandra",
        "Sam",
        "Kim",
        "Maximiliane-Charlotte",
        "Nele",
        "Robin",
    ];
    let mut manifest = String::new();
    for size in settings.sizes.split(',') {
        let (w, h) = size.split_once('x').expect("WIDTHxHEIGHT");
        let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
        let (wf, hf) = (w as f32, h as f32);
        let (texture, view) = rsing_render::offscreen_target(&gpu.device, w, h);
        let target = Target {
            view: &view,
            width: w,
            height: h,
        };
        let mut scene = Scene {
            case,
            song: if case.starts_with("duet") {
                duet(case == "duet-named")
            } else {
                let mut song = song();
                if case == "medley-lead" {
                    song.metadata.gap_ms += 40_000;
                } else if case.starts_with("countdown-intro") {
                    song.metadata.gap_ms += 15_000;
                }
                song
            },
            entry: entry(case),
            names: names[..settings.players]
                .iter()
                .map(|n| n.to_string())
                .collect(),
            counting: Default::default(),
            cue: Default::default(),
            gpu: gpu_handles(&gpu),
        };
        if !case.starts_with("medley") && case != "countdown-bare" {
            let record = |score| rsing_ui::show::SongRecord {
                score,
                holder: "Alexandra".into(),
            };
            let parts = parts(settings.players);
            scene.counting.common_record =
                !scene.song.is_duet() || parts.windows(2).all(|pair| pair[0] == pair[1]);
            let own = parts.iter().map(|part| match part {
                rsing_format::Part::Two if scene.song.is_duet() => 10_000,
                _ => 9_120,
            });
            scene.counting.records = own.map(record).map(Some).collect();
            scene.counting.paused = case == "duet-paused";
        }
        let mut pictures = song_pictures::SongPictures::default();
        pictures.expect(&scene.entry);
        let cover = scene.entry.cover.is_some().then(|| photo(600, 600));
        let background = scene.entry.background.is_some();
        let background = (background && case != "countdown-bare").then(|| photo(1_920, 1_080));
        pictures.accept(song_pictures::Pictures::new(cover, background));
        let mut mascot = rsing_ui::mascot::Mascot::new(7);
        let mut model = model_test::ModelTest::ambient_fixture();
        let mut motion = ui_motion::UiMotion::default();
        let mut text = TextRenderer::new();
        // The song has been running for a while when it is paused.
        let mut stage_ms = if scene.counted(0.0) && !case.starts_with("medley") {
            0.0
        } else {
            20_000.0
        };
        let mut over_picture = false;
        for steps in std::iter::once(0.0).chain(scene.times().iter().copied()) {
            // Reach the time in small steps, so that every fade runs.
            let first = steps == 0.0 && !scene.times().contains(&0.0);
            let from = scene
                .times()
                .iter()
                .copied()
                .filter(|t| *t < steps)
                .fold(0.0, f64::max);
            let mut time = from;
            while time < steps || (time == 0.0 && steps == 0.0) {
                let dt = STEP_MS.min((steps - time).max(0.0));
                time += dt;
                stage_ms += dt;
                scene.step(time, dt);
                mascot.tick_context(
                    scene.state(time),
                    (dt / 1_000.0) as f32,
                    false,
                    rsing_ui::mascot::Context {
                        countdown_elapsed: match scene.remaining(time) {
                            left if left > 0.0 => Some(((3_000.0 - left) / 1e3) as f32),
                            _ => Some(0.0),
                        },
                        motion_mode: settings.policy.mode,
                        players: settings.players,
                        ..Default::default()
                    },
                );
                model.tick_ambient(mascot.frame(wf, hf).as_ref(), (dt / 1_000.0) as f32);
                begin_frame();
                publish(StageFrame {
                    time_ms: stage_ms,
                    opening_ms: None,
                    role: StageRole::Singing,
                    policy: settings.policy,
                    song: None,
                });
                let layers = song_pictures::Layers {
                    renderer: &mut renderer,
                    images: Some(&mut images),
                    videos: None,
                    text: &mut text,
                    target: &target,
                };
                let fade = if scene.counted(0.0) && !case.starts_with("medley") {
                    dt
                } else {
                    100.0
                };
                over_picture = pictures.draw_behind(None, fade, stage_ms, layers);
                if steps == 0.0 {
                    break;
                }
            }
            if first {
                continue;
            }
            let mut list = DrawList::new();
            let cover = scene.draw(
                time,
                over_picture,
                pictures.has_cover(),
                &mut text,
                &mut list,
                (wf, hf),
            );
            if !over_picture {
                let mut background = DrawList::new();
                rsing_ui::background::draw_background(&mut background, wf, hf, stage_ms);
                renderer.render(&mut text.atlas, &target, Some(BG), &background);
            }
            let mut dialog = None;
            if let Some((paused, open, alpha)) = scene.pause(time, pictures.has_cover()) {
                let controls = mouse::GameplayControls {
                    restart: !case.ends_with("medley"),
                    ..Default::default()
                };
                let focus = Default::default();
                let hits = &mut Vec::new();
                let place = pause_screen::draw(
                    &paused, alpha, focus, controls, &gpu, &mut text, &mut list, wf, hf, hits,
                );
                let state = AppState::Gameplay;
                motion.update(state, open, 0, 0.0, false, settings.policy);
                motion.update(state, open, 0, time.min(200.0), false, settings.policy);
                let above = motion.finish(&mut list, hits, None, None, wf, hf);
                let pose = motion.dialog.pose(0, settings.policy);
                dialog = Some((above, place, pose));
            }
            renderer.render(&mut text.atlas, &target, None, &list);
            if let Some((place, alpha)) = cover {
                let radius = 16.0 * rsing_ui::viewport_scale(wf, hf);
                if let Some(cover) = pictures.cover(place, radius, alpha) {
                    images.draw(&target, None, &[cover]);
                }
            }
            model.tick(Some(&gpu), wgpu::TextureFormat::Rgba8Unorm, 0.0);
            if let Some(frame) = mascot.frame(wf, hf) {
                let mut props = DrawList::new();
                frame.draw_props(&mut props);
                renderer.render(&mut text.atlas, &target, None, &props);
                model.draw_ambient(&gpu, &target, &frame);
            }
            if let Some((dialog, place, pose)) = dialog {
                renderer.render(&mut text.atlas, &target, None, &dialog);
                let s = rsing_ui::viewport_scale(wf, hf);
                if let Some((mut place, alpha)) = place {
                    place.y += (pose.offset[1] * s).round();
                    let cover = pictures.cover(place, 12.0 * s, alpha * pose.alpha);
                    images.draw(&target, None, &[cover.expect("a cover")]);
                }
            }
            let rgba = rsing_render::readback_rgba8(&gpu, &texture, w, h);
            let code = settings.language.code();
            let file = format!("{case}-{mode}-{code}-{w}x{h}-{time:05.0}ms.png");
            rsing_render::save_rgba8_png(&out.join(&file), w, h, &rgba).unwrap();
            manifest.push_str(&format!(
                "{{\"file\":\"{file}\",\"case\":\"{case}\",\"mode\":\"{mode}\",\"language\":\"{code}\",\"width\":{w},\"height\":{h},\"time_ms\":{time}}}\n"
            ));
        }
    }
    let name = format!("{case}-{mode}-{}.jsonl", settings.language.code());
    std::fs::write(out.join(name), manifest).unwrap();
    set_policy(MotionPolicy::default());
}
