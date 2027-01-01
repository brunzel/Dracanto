//! Exports repeatable pictures of the screens and their motion. Everything in
//! them is synthetic; no song library or audio device is used.
use super::*;
use rsing_ui::{motion::*, stage::*, MAX_PLAYERS};

const NAMES: [&str; MAX_PLAYERS] = ["Alexandra", "Sam", "Kim", "Robin", "Nele", "Charlotte"];
/// Cases that show the results screen.
const RESULTS: [&str; 15] = [
    "results1",
    "results2",
    "results3",
    "results4",
    "results5",
    "results6",
    "results-long",
    "results-zero",
    "results-perfect",
    "results-delay",
    "results-video",
    "medley",
    "canti",
    "duet-results",
    "duet-results-named",
];

/// The results case at `time`. RSING_SCENE_PARTS tells who sang which part of a
/// duet.
fn results(case: &str, time: f64, players: usize) -> results::fixtures::Scene<'static> {
    use results::fixtures::{duet_rows, extreme, rows, Scene};
    let mut scene = Scene {
        rows: match case {
            "results1" | "canti" => rows(&NAMES[..1], 46),
            "results2" => rows(&NAMES[..2], 46),
            "results3" => rows(&NAMES[..3], 46),
            "results-zero" => vec![extreme("Alexandra", false), extreme("Sam", false)],
            "results-perfect" => vec![extreme("Alexandra", true)],
            "results5" => rows(&NAMES[..5], 46),
            "results6" => rows(&NAMES, 46),
            "medley" => rows(&NAMES[..players], 130),
            // The widest letters in the longest name that can be entered.
            "results-long" => rows(&["Maximiliana-Wilhelmine", "MWMWMWMWMWMW", "Jo", "Åsa"], 95),
            "duet-results" => {
                let called = [1, 2].map(|n| rsing_ui::i18n::numbered("Part {n}", n));
                let called = [&*called[0], &*called[1]];
                duet_rows(&NAMES[..players], &flow_scenes::parts(players), called)
            }
            "duet-results-named" => {
                let names = [
                    "Maximiliana-Wilhelmine",
                    "Sam",
                    "Kim",
                    "MWMWMWMWMWMW",
                    "Nele",
                    "Robin",
                ];
                let called = ["Ember", "The Northern Lighthouse Choir"];
                duet_rows(&names[..players], &flow_scenes::parts(players), called)
            }
            _ => rows(&NAMES[..4], 46),
        },
        age_ms: time,
        over_video: case == "results-video",
        single: case != "medley",
        record: if case.starts_with("duet") {
            [Some(6_900), Some(8_240)]
        } else {
            [Some(7100); 2]
        },
        ..Default::default()
    };
    match case {
        "medley" => {
            scene.song_label = "Synthetic medley · 10 songs";
            scene.record = [None; 2];
        }
        "results-long" => {
            scene.song_label = "A synthetic title that is far too long for one line of the results, even when it shrinks (Extended Anniversary Version) · The Synthetic Artists feat. Somebody Else";
        }
        "results-video" => scene.rows[1].mic_failed = true,
        "results-delay" => {
            scene.delay = Some(rsing_ui::results::DelayOffer {
                mics: vec![rsing_ui::results::BetterDelay {
                    singers: scene.rows[0].name.clone(),
                    old_ms: 200,
                    new_ms: 320,
                }],
                applied: time > 5000.,
            });
        }
        _ => {}
    }
    scene
}

#[test]
#[ignore = "explicit GPU motion acceptance; use tools/motion-scenes.py"]
fn export_motion_scenes() {
    let out = PathBuf::from(std::env::var_os("RSING_MOTION_OUTPUT").expect("RSING_MOTION_OUTPUT"));
    std::fs::create_dir_all(&out).unwrap();
    let case = std::env::var("RSING_MOTION_CASE").unwrap_or_else(|_| "results4".into());
    assert!(
        [
            "focus",
            "buttons",
            "modal",
            "covers",
            "carousel",
            "browse",
            "stage",
            "gameplay",
            "profile",
            "settings",
            "canti-icons",
            "canti-ask",
            "alone"
        ]
        .contains(&case.as_str())
            || RESULTS.contains(&case.as_str())
            || flow_scenes::CASES.contains(&case.as_str()),
        "unknown motion case: {case}"
    );
    let mode = std::env::var("RSING_MOTION_MODE").unwrap_or_else(|_| "normal".into());
    assert!(
        ["reduced", "normal", "vivid"].contains(&mode.as_str()),
        "unknown motion mode: {mode}"
    );
    let policy = MotionPolicy {
        mode: rsing_library::MotionMode::from_code(&mode),
    };
    set_policy(policy);
    let language = rsing_library::Language::from_code(
        &std::env::var("RSING_SCENE_LANGUAGE").unwrap_or_else(|_| "en".into()),
    );
    rsing_ui::i18n::set_language(language);
    let sizes = std::env::var("RSING_MOTION_SIZES")
        .unwrap_or_else(|_| "1280x720,1920x1080,2560x1440".into());
    let theme = std::env::var("RSING_MOTION_THEME").unwrap_or_else(|_| "starlight".into());
    // Gameplay singer count (1–6); four by default for the dense layout.
    let players: usize = std::env::var("RSING_SCENE_PLAYERS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(4)
        .clamp(1, MAX_PLAYERS);
    if flow_scenes::CASES.contains(&case.as_str()) {
        flow_scenes::export(flow_scenes::Export {
            out: &out,
            case: &case,
            mode: &mode,
            policy,
            language,
            sizes: &sizes,
            theme: &theme,
            players,
        });
        return;
    }
    // Only the built-in themes, with the palette lookup of the application.
    let catalog =
        rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-motion-themes"));
    let gpu = rsing_render::create_gpu().expect("GPU required; acceptance must not silently skip");
    let backend = format!("{:?}", gpu.adapter.get_info().backend);
    let mut renderer = Renderer::new(Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let mut manifest = String::new();
    let times: Vec<f64> = match case.as_str() {
        "stage" => vec![0., 2000., 4000., 8000., 12000.],
        case if RESULTS.contains(&case) => vec![
            0., 240., 700., 1500., 2200., 2700., 3000., 3400., 3760., 3900., 4300., 6000.,
        ],
        "settings" | "alone" => vec![0.],
        "canti-icons" => vec![0., 650., 1750.],
        "canti-ask" => vec![120., 500., 2900.],
        // The arrow key goes down at 0 ms and up at 3000 ms.
        "browse" => vec![0., 280., 500., 900., 1600., 2600., 3000., 3300., 3700.],
        // Pointer to the second row, then a click held from 250 to 320 ms.
        "buttons" => vec![0., 16., 32., 64., 140., 240., 270., 310., 340., 420.],
        _ => vec![0., 50., 100., 160., 220., 355.],
    };
    for size in sizes.split(',') {
        let (w, h) = size.split_once('x').expect("WIDTHxHEIGHT");
        let (w, h): (u32, u32) = (w.parse().unwrap(), h.parse().unwrap());
        assert!((320..=4096).contains(&w) && (240..=4096).contains(&h));
        let (wf, hf) = (w as f32, h as f32);
        let mut text = TextRenderer::new();
        let (texture, view) = rsing_render::offscreen_target(&gpu.device, w, h);
        let target = Target {
            view: &view,
            width: w,
            height: h,
        };
        let mut motion = ui_motion::UiMotion::default();
        let state = match case.as_str() {
            "modal" => AppState::ConfirmQuit,
            "covers" | "carousel" | "browse" => AppState::SongSelect,
            "gameplay" => AppState::Gameplay,
            case if RESULTS.contains(&case) => AppState::Results,
            "profile" => AppState::PlayerSelect,
            "settings" | "canti-icons" => AppState::Settings,
            "canti-ask" => AppState::ConfirmCanti,
            _ => AppState::MainMenu,
        };
        motion.update(state, false, 0, 0., false, policy);
        if ["stage", "settings", "canti-icons", "buttons"].contains(&case.as_str()) {
            motion.entry.settle();
        }
        let mut mascot = rsing_ui::mascot::Mascot::new(7);
        rsing_ui::mascot::set_gone(case == "alone");
        let mut model = model_test::ModelTest::ambient_fixture();
        let mut last = 0.;
        // Three songs lie side by side, many of them form a ring.
        let songs = song_scenes::Fixture::new(&gpu, if case == "browse" { 300 } else { 3 });
        let mut image_renderer = rsing_render::ImageRenderer::new(Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        });
        let mut selection = rsing_ui::SongSelectState::new(&songs.library);
        songs.refresh(&mut selection);
        let mut browsing = song_select::Browsing::default();
        browsing.held.press(1, false);
        for &time in &times {
            let mut remaining = time - last;
            while remaining > 0. {
                let dt = remaining.min(100.);
                motion.update(state, false, 0, dt, false, policy);
                if case == "browse" {
                    if time - remaining >= 3000. {
                        browsing.held.release(1, false);
                    }
                    selection.browse(browsing.held.advance(dt));
                }
                browsing.rest(selection.selected(&songs.library), dt);
                {
                    let step_time = time - remaining + dt;
                    mascot.tick_context(
                        state,
                        (dt / 1000.) as f32,
                        false,
                        rsing_ui::mascot::Context {
                            results_ready: step_time >= 3700.,
                            result_score: Some(9000),
                            profile_confirmation: (case == "profile").then_some(1),
                            motion_mode: policy.mode,
                            place: if case == "alone" {
                                rsing_library::CantiPlace::Nowhere
                            } else {
                                Default::default()
                            },
                            players: if state == AppState::Gameplay {
                                players
                            } else {
                                0
                            },
                            ..Default::default()
                        },
                    );
                    let frame = mascot.frame(wf, hf);
                    model.tick_ambient(frame.as_ref(), (dt / 1000.) as f32);
                }
                remaining -= dt;
            }
            last = time;
            begin_frame();
            let role = match state {
                AppState::Gameplay => StageRole::Singing,
                AppState::Results => StageRole::Results,
                AppState::Settings | AppState::ConfirmCanti => StageRole::Data,
                _ => StageRole::Menu,
            };
            publish(StageFrame {
                time_ms: time,
                opening_ms: None,
                role,
                policy,
                song: None,
            });
            rsing_render::theme::set_active_palette(
                catalog.palette_for(&theme, theme_screen(state)),
            );
            model.costume.clone_from(&theme);
            let start = std::time::Instant::now();
            let mut list = DrawList::new();
            let mut settings_icons = rsing_ui::settings_page::CantiIcons::default();
            let mut hits = Vec::new();
            let mut background = DrawList::new();
            rsing_ui::background::draw_background(&mut background, wf, hf, time);
            rsing_ui::starlight::screen_decoration(&mut background, state, 1, wf, hf);
            let mut layers = Vec::new();
            match case.as_str() {
                "focus" | "buttons" | "stage" | "modal" | "alone" => {
                    let mut menu = rsing_ui::main_menu();
                    if case == "buttons" {
                        menu.cursor = usize::from(time > 0.);
                    }
                    if case == "focus" {
                        menu.cursor = if time < 100. { 1 } else { 0 };
                    }
                    rsing_ui::starlight::menu(
                        &menu, "", &gpu, &mut text, &mut list, wf, hf, &mut hits,
                    );
                    if case == "modal" {
                        draw_confirmation(
                            AppState::ConfirmQuit,
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                        );
                    }
                }
                "settings" | "canti-icons" | "canti-ask" => {
                    use rsing_ui::settings_page::Row;
                    let mut page = rsing_ui::SettingsPage::default();
                    page.focus(if case == "settings" {
                        Row::Motion
                    } else {
                        Row::Canti
                    });
                    let settings = rsing_library::Settings {
                        language,
                        theme: theme.clone(),
                        motion_mode: policy.mode,
                        ..Default::default()
                    };
                    settings_icons = rsing_ui::settings_page::draw(
                        &page, &settings, &gpu, &mut text, &mut list, wf, hf, &mut hits,
                    );
                    if case == "canti-ask" {
                        draw_confirmation(state, &gpu, &mut text, &mut list, wf, hf);
                    }
                }
                "covers" | "carousel" | "browse" => {
                    if case != "browse" {
                        selection.cursor = if time < 100. { 1 } else { 2 };
                    }
                    let count = selection.visible_indices().len();
                    let wraps = rsing_ui::carousel_wraps(count, wf, hf);
                    selection
                        .carousel
                        .tick(time, selection.cursor, count, wraps);
                    if policy.reduced() {
                        selection.carousel.scroll = selection.cursor as f64;
                    }
                    let selected = selection.selected(&songs.library);
                    browsing.rest(selected, 0.);
                    motion
                        .captions
                        .update(selected.map(|i| &songs.library[i]), &selection);
                    motion
                        .carousel
                        .select(motion.captions.revision(), selection.cursor);
                    if browsing.held.flying() {
                        motion.carousel.show_at_once();
                    }
                    motion.carousel.advance(
                        if time == 0. { 0. } else { 50. },
                        selection.cursor as f64 - selection.carousel.scroll,
                        policy,
                    );
                    let mut view = songs.view(&selection, &browsing);
                    view.motion = Some((&motion.captions, &motion.carousel));
                    layers = song_select::draw_song_select(
                        &view,
                        &songs.covers,
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                        &mut hits,
                    );
                }
                "gameplay" => {
                    let chart = rsing_format::parse_song(sing_scenes::CHART);
                    let mut round = sing_scenes::Simulation::new(chart, players);
                    round.run_to(21_000. + time, sing_scenes::voice);
                    let names = NAMES.map(String::from);
                    round.draw(&mut text, &gpu, &mut list, &names, (wf, hf), |view| {
                        view.sheet_mode = sing_scenes::sheet_mode();
                    });
                }
                "profile" => {
                    player_setup::draw_player_select(
                        &rsing_ui::PlayerSelectState::default(),
                        false,
                        &[rsing_scoring::Difficulty::Easy],
                        None,
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                        &mut hits,
                    );
                }
                _ => {
                    if case == "results-video" {
                        // The brightest picture next to the darkest one.
                        background.rrect(0., 0., wf, hf, 0., Color::WHITE);
                        background.rrect(wf / 2., 0., wf / 2., hf, 0., Color::BLACK);
                    }
                    results(&case, time, players)
                        .draw(&gpu, &mut text, &mut list, wf, hf, &mut hits);
                    let ink = rsing_ui::results::outside_inks(case == "results-video").1;
                    let status = "F5: retry saving · F6: continue without recording";
                    stats::draw_save_status(status, ink, &gpu, &mut text, &mut list, wf, hf);
                }
            }
            mouse::draw_controls(
                state,
                Default::default(),
                false,
                Default::default(),
                "medium",
                &gpu,
                &mut text,
                &mut list,
                wf,
                hf,
                &mut hits,
            );
            let mut pointer = rsing_ui::pointer::PointerState::default();
            if case == "buttons" && time > 0. {
                let row = hits.iter().find(|h| h.action == Action::Menu(1)).unwrap();
                pointer.position = Some([row.rect.x + row.rect.w * 0.8, row.rect.centery()]);
                if (250. ..320.).contains(&time) {
                    pointer.press(Some(Action::Menu(1)));
                }
            }
            let hovered = mouse::hovered(&pointer, Default::default(), &hits, wf, hf);
            let dialog = motion.finish(&mut list, &mut hits, hovered, pointer.pressed(), wf, hf);
            let pose = motion.entry.pose(0, policy);
            let scale = rsing_ui::viewport_scale(wf, hf);
            for layer in &mut layers {
                if let Some(image) = &mut layer.image {
                    image.rect[0] += (pose.offset[0] * scale).round();
                    image.rect[1] += (pose.offset[1] * scale).round();
                    image.alpha *= pose.alpha;
                }
                layer
                    .chrome
                    .present_since(0, pose.offset.map(|v| (v * scale).round()), pose.alpha);
            }
            let prepare_us = start.elapsed().as_micros();
            let count = list.items.len()
                + background.items.len()
                + layers.iter().map(|l| l.chrome.items.len()).sum::<usize>();
            let submit = std::time::Instant::now();
            renderer.render(&mut text.atlas, &target, Some(BG), &background);
            for layer in &layers {
                if let Some(image) = &layer.image {
                    image_renderer.draw(&target, None, std::slice::from_ref(image));
                }
                renderer.render(&mut text.atlas, &target, None, &layer.chrome);
            }
            renderer.render(&mut text.atlas, &target, None, &list);
            let icons = settings_icons.frames(&list, time);
            if case == "canti-icons" {
                assert!(icons.iter().all(Option::is_some));
            }
            model.draw_setting_icons(&gpu, wgpu::TextureFormat::Rgba8Unorm, &target, icons);
            let submit_us = submit.elapsed().as_micros();
            {
                let frame = mascot.frame(wf, hf);
                if case == "canti-ask" {
                    renderer.render(&mut text.atlas, &target, None, &dialog);
                }
                model.tick(Some(&gpu), wgpu::TextureFormat::Rgba8Unorm, 0.);
                if let Some(frame) = frame {
                    let mut props = DrawList::new();
                    frame.draw_props(&mut props);
                    renderer.render(&mut text.atlas, &target, None, &props);
                    model.draw_ambient(&gpu, &target, &frame);
                }
                if case != "canti-ask" {
                    renderer.render(&mut text.atlas, &target, None, &dialog);
                }
            }
            let rgba = rsing_render::readback_rgba8(&gpu, &texture, w, h);
            let filename = format!(
                "{case}-{mode}-{}-{w}x{h}-{time:05.0}ms.png",
                language.code()
            );
            rsing_render::save_rgba8_png(&out.join(&filename), w, h, &rgba).unwrap();
            manifest.push_str(&format!("{{\"file\":\"{filename}\",\"case\":\"{case}\",\"mode\":\"{mode}\",\"language\":\"{}\",\"width\":{w},\"height\":{h},\"time_ms\":{time},\"backend\":\"{backend}\",\"instances\":{count},\"prepare_us\":{prepare_us},\"submit_us\":{submit_us}}}\n",language.code()));
        }
    }
    std::fs::write(
        out.join(format!("{case}-{mode}-{}.jsonl", language.code())),
        manifest,
    )
    .unwrap();
    set_policy(MotionPolicy::default());
}
