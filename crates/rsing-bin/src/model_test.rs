//! Shared dragon resources for the inspection screen and occasional UI visits.
use super::*;
use rsing_render::scene3d::{Asset, ClipMetadata, Playback, SceneRenderer};
use rsing_ui::model_test::{ModelTestState, LABELS};
use std::sync::mpsc::{self, Receiver};
type Prepared = Result<(Asset, ClipMetadata), String>;
const MODEL: &[u8] = include_bytes!("../../../assets/models/plush_dragon/dragon.glb");
const METADATA: &[u8] = include_bytes!("../../../assets/models/plush_dragon/clips.json");
#[derive(Default)]
pub(super) struct ModelTest {
    pub state: ModelTestState,
    ambient_playback: Option<Playback>,
    icon_playback: Option<Playback>,
    ambient_clip: Option<&'static str>,
    ambient_visible: bool,
    asset: Option<Asset>,
    renderer: Option<SceneRenderer>,
    pending: Option<Receiver<Prepared>>,
    worker: Option<std::thread::JoinHandle<()>>,
    pub error: Option<String>,
    pub active: bool,
    pub suspended: bool,
    pub occluded: bool,
    pub frame_ms: f32,
    /// Active theme name; selects the matching `costume_<theme>` node, if any.
    pub costume: String,
}
impl ModelTest {
    fn model_label_layout(
        text: &mut TextRenderer,
        content: &str,
        rect: Rect,
        scale: f32,
    ) -> (FontSpec, f32, f32) {
        let mut font = FontSpec::body(18. * scale);
        let available = rect.w - 12. * scale;
        while text.measure(content, font, Some(available)).1 > rect.h - 6. * scale
            && font.size > 13. * scale
        {
            font.size -= scale;
        }
        let (width, height) = text.measure(content, font, Some(available));
        (font, width, height)
    }

    #[cfg(test)]
    pub(super) fn ambient_fixture() -> Self {
        Self {
            asset: Some(Asset::load(MODEL).unwrap()),
            ..Self::default()
        }
    }

    #[cfg(test)]
    pub(super) fn draw_export_sample(
        gpu: &Gpu,
        renderer: &mut Renderer,
        text: &mut TextRenderer,
        target: &Target,
        state: AppState,
    ) {
        if let Ok(time) = std::env::var("RSING_SCENE_MASCOT") {
            let time: f32 = time.parse().expect("Mascot visit time in seconds");
            let visit = rsing_ui::mascot::Visit {
                antic: match std::env::var("RSING_SCENE_ANTIC").as_deref() {
                    Ok("fly") => rsing_ui::mascot::Antic::FlyBy,
                    Ok("walk") => rsing_ui::mascot::Antic::WalkBy,
                    Ok("swoop") => rsing_ui::mascot::Antic::Swoop,
                    Ok("bob") => rsing_ui::mascot::Antic::Bob,
                    Ok("count") => rsing_ui::mascot::Antic::Count,
                    Ok("jump") => rsing_ui::mascot::Antic::Jump,
                    Ok("bow") => rsing_ui::mascot::Antic::Bow,
                    Ok("nod") => rsing_ui::mascot::Antic::Nod,
                    Ok("peek") => rsing_ui::mascot::Antic::Peek,
                    Ok("stumble") => rsing_ui::mascot::Antic::Stumble,
                    Ok("sneeze") => rsing_ui::mascot::Antic::Sneeze,
                    Ok("chase") => rsing_ui::mascot::Antic::Chase,
                    Ok("sleep") => rsing_ui::mascot::Antic::Sleep,
                    Ok("wake") => rsing_ui::mascot::Antic::Wake,
                    Ok("guitar") => rsing_ui::mascot::Antic::Guitar,
                    Ok("lap") => rsing_ui::mascot::Antic::Lap,
                    _ => rsing_ui::mascot::Antic::Toast,
                },
                time,
                from_right: std::env::var("RSING_SCENE_MASCOT_LEFT").is_err(),
            };
            let ambient = visit.frame(state, target.width as f32, target.height as f32);
            let mut mascot = Self::ambient_fixture();
            mascot.costume =
                std::env::var("RSING_SCENE_THEME").unwrap_or_else(|_| "starlight".into());
            for i in 0..(time * 120.) as usize {
                let step = rsing_ui::mascot::Visit {
                    time: i as f32 / 120.,
                    ..visit
                }
                .frame(state, target.width as f32, target.height as f32);
                mascot.tick_ambient(Some(&step), 1. / 120.);
            }
            mascot.tick(Some(gpu), wgpu::TextureFormat::Rgba8Unorm, 0.);
            let mut props = DrawList::new();
            ambient.draw_props(&mut props);
            renderer.render(&mut text.atlas, target, None, &props);
            mascot.draw_ambient(gpu, target, &ambient);
        }
    }

    pub fn reset_gpu(&mut self) {
        self.renderer = None;
        if self.asset.is_some() {
            self.error = None;
        }
    }
    pub fn enter(&mut self) {
        self.active = true;
        self.suspended = false;
        self.state = ModelTestState::default();
        if let Some(asset) = &self.asset {
            match ClipMetadata::load(METADATA, asset) {
                Ok(m) => self.state.playback = Some(Playback::new(asset, m)),
                Err(e) => self.error = Some(e),
            };
        } else {
            self.prepare_asset();
        }
    }
    fn prepare_asset(&mut self) {
        if self.asset.is_none() && self.pending.is_none() && self.error.is_none() {
            let (tx, rx) = mpsc::sync_channel(1);
            match std::thread::Builder::new()
                .name("rsing-model-prepare".into())
                .spawn(move || {
                    let result = Asset::load(MODEL).and_then(|a| {
                        for name in rsing_render::scene3d::CLIPS {
                            if !a.clips.iter().any(|c| c.name == name) {
                                return Err(format!("Missing {name} clip"));
                            }
                        }
                        let m = ClipMetadata::load(METADATA, &a)?;
                        Ok((a, m))
                    });
                    let _ = tx.send(result);
                }) {
                Ok(worker) => {
                    self.worker = Some(worker);
                    self.pending = Some(rx)
                }
                Err(e) => self.error = Some(e.to_string()),
            }
        }
    }
    pub fn leave(&mut self) {
        self.active = false;
        self.state.playback = None;
    }
    pub fn tick(&mut self, gpu: Option<&Gpu>, format: wgpu::TextureFormat, dt: f32) {
        if self.pending.is_some() {
            let result = self.pending.as_ref().unwrap().try_recv();
            match result {
                Ok(result) => {
                    self.pending = None;
                    match result {
                        Ok((asset, metadata)) => {
                            if self.active {
                                self.state.playback = Some(Playback::new(&asset, metadata));
                            }
                            self.asset = Some(asset);
                        }
                        Err(e) => self.error = Some(e),
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.error = Some("Model worker disconnected".into());
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if self.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let _ = self.worker.take().unwrap().join();
        }
        if !self.active && !self.ambient_visible {
            return;
        }
        if let Some(gpu) = gpu {
            self.prepare_renderer(gpu, format);
            let Some(asset) = &self.asset else { return };
            if self.active && !self.suspended && !self.occluded {
                if let Some(p) = &mut self.state.playback {
                    p.advance(asset, dt);
                }
            }
        }
    }

    fn prepare_renderer(&mut self, gpu: &Gpu, format: wgpu::TextureFormat) {
        let Some(asset) = &self.asset else {
            self.prepare_asset();
            return;
        };
        if self.renderer.is_none() && self.error.is_none() {
            match SceneRenderer::new(gpu, format, asset) {
                Ok(renderer) => self.renderer = Some(renderer),
                Err(error) => {
                    eprintln!("[rsing] 3D renderer: {error}");
                    self.error = Some(error);
                }
            }
        }
    }

    /// Share the meshes and costume with visits, but never seek their playback.
    pub fn draw_setting_icons(
        &mut self,
        gpu: &Gpu,
        format: wgpu::TextureFormat,
        target: &Target,
        icons: [Option<rsing_ui::settings_page::CantiIcon>; 2],
    ) {
        if icons.iter().all(Option::is_none) {
            return;
        }
        self.prepare_renderer(gpu, format);
        let (Some(asset), Some(renderer)) = (&self.asset, &mut self.renderer) else {
            return;
        };
        if self.icon_playback.is_none() {
            let Ok(metadata) = ClipMetadata::load(METADATA, asset) else {
                return;
            };
            self.icon_playback = Some(Playback::new(asset, metadata));
        }
        let player = self.icon_playback.as_mut().unwrap();
        for icon in icons.into_iter().flatten() {
            player.synchronize(asset, icon.seconds);
            renderer.draw_mascot(
                gpu,
                target,
                icon.rect,
                asset,
                player,
                icon.yaw,
                Some(&self.costume),
            );
        }
    }

    pub fn tick_ambient(&mut self, frame: Option<&rsing_ui::mascot::MascotFrame>, dt: f32) {
        self.ambient_visible = frame.is_some() && !self.active;
        if !self.ambient_visible {
            self.ambient_playback = None;
            self.ambient_clip = None;
            return;
        }
        self.prepare_asset();
        let Some(asset) = &self.asset else { return };
        if self.ambient_playback.is_none() {
            let Ok(metadata) = ClipMetadata::load(METADATA, asset) else {
                return;
            };
            self.ambient_playback = Some(Playback::new(asset, metadata));
        }
        let player = self.ambient_playback.as_mut().unwrap();
        let clip = frame.unwrap().clip;
        // A one-shot's automatic return to idle must not trigger a restart.
        if self.ambient_clip != Some(clip) {
            if let Some(index) = asset.clips.iter().position(|c| c.name == clip) {
                player.select(asset, index);
            }
            self.ambient_clip = Some(clip);
        }
        // Without the focus the window is still seen, as on a second screen.
        if !self.occluded {
            if let Some(seconds) = frame.and_then(|f| f.sample_time) {
                player.synchronize(asset, seconds);
            } else {
                player.advance(asset, dt);
            }
        }
    }

    pub fn draw_ambient(
        &mut self,
        gpu: &Gpu,
        target: &Target,
        frame: &rsing_ui::mascot::MascotFrame,
    ) {
        if let (Some(asset), Some(renderer), Some(player)) =
            (&self.asset, &mut self.renderer, &self.ambient_playback)
        {
            renderer.draw_mascot(
                gpu,
                target,
                frame.rect,
                asset,
                player,
                frame.yaw,
                Some(&self.costume),
            );
        }
    }

    pub fn activate(&mut self, index: usize) {
        if let Some(asset) = &self.asset {
            self.state.activate(index, asset);
        }
    }
    pub fn draw_3d(&mut self, gpu: &Gpu, target: &Target) {
        if let (Some(asset), Some(renderer), Some(player)) =
            (&self.asset, &mut self.renderer, &self.state.playback)
        {
            renderer.draw(
                gpu,
                target,
                rsing_ui::model_test::stage(target.width as f32, target.height as f32),
                asset,
                player,
                self.state.yaw,
                self.state.distance,
                rsing_render::SURFACE,
                rsing_render::GOLD,
                Some(&self.costume),
            );
        }
    }
    /// The name of the animation. `figures` adds its time, the triangles and
    /// the CPU time of a frame.
    fn subtitle(&self, figures: bool) -> String {
        if self.error.is_some() {
            return tr("Model could not be loaded").into();
        }
        let (Some(asset), Some(playback)) = (&self.asset, &self.state.playback) else {
            return tr("Loading model…").into();
        };
        let name = tr(rsing_ui::model_test::clip_label(
            &asset.clips[playback.clip].name,
        ));
        if !figures {
            return name.into();
        }
        format!(
            "{name} · {:.2} s · {} triangles · CPU {:.1} ms",
            playback.time, asset.triangles, self.frame_ms
        )
    }
    #[allow(clippy::too_many_arguments)]
    pub fn draw_ui(
        &self,
        gpu: &Gpu,
        text: &mut TextRenderer,
        list: &mut DrawList,
        w: f32,
        h: f32,
        hits: &mut Vec<HitRegion>,
    ) {
        let s = rsing_ui::viewport_scale(w, h);
        text_draw(
            gpu,
            text,
            list,
            32. * s,
            22. * s,
            tr("Meet Canti"),
            FontSpec::heading(40. * s),
            rsing_render::TEXT,
            Some(w - 64. * s),
        );
        let subtitle = self.subtitle(frame_stats::enabled_by_env());
        text_draw(
            gpu,
            text,
            list,
            34. * s,
            76. * s,
            &subtitle,
            FontSpec::body(17. * s),
            rsing_render::TEXT_DIM,
            Some(w - 68. * s),
        );
        for (i, rect) in rsing_ui::model_test::buttons(w, h).into_iter().enumerate() {
            let selected = self
                .asset
                .as_ref()
                .is_some_and(|a| self.state.selected(i, a));
            let label = if i == rsing_ui::model_test::PAUSE && selected {
                "Resume"
            } else {
                LABELS[i]
            };
            list.rrect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                10. * s,
                if selected {
                    ACCENT2
                } else {
                    rsing_render::SURFACE
                },
            );
            if self.state.focus == i {
                list.rrect_stroke(
                    rect.x - 2. * s,
                    rect.y - 2. * s,
                    rect.w + 4. * s,
                    rect.h + 4. * s,
                    12. * s,
                    2. * s,
                    ACCENT,
                );
            }
            let content = match i {
                rsing_ui::model_test::PAUSE => pad::caption("P", tr(label)),
                rsing_ui::model_test::RESTART => pad::caption("R", tr(label)),
                _ => tr(label).into(),
            };
            let content = content.as_str();
            let (font, tw, th) = ModelTest::model_label_layout(text, content, rect, s);
            let available = rect.w - 12. * s;
            text.draw(
                &gpu.device,
                &gpu.queue,
                list,
                rect.x + (rect.w - tw) / 2.,
                rect.y + (rect.h - th) / 2.,
                content,
                font,
                if selected { SCRIM } else { rsing_render::TEXT },
                Some(available),
            );
            hits.push(HitRegion::new(rect, Action::ModelTest(i)));
        }
        text_draw(
            gpu,
            text,
            list,
            34. * s,
            h - 40. * s,
            &pad::hint_with(
                "Tab / arrows: select · Enter: activate · Esc / right-click: settings",
                &[(
                    "Tab",
                    &[
                        rsing_render::PadSign::LeftShoulder,
                        rsing_render::PadSign::RightShoulder,
                    ],
                )],
            ),
            FontSpec::body(16. * s),
            rsing_render::TEXT_DIM,
            Some(w - 68. * s),
        );
    }
}

impl App {
    pub(super) fn update_mascot(
        &mut self,
        dt_ms: f64,
        preview: Option<&rsing_library::SongIndexEntry>,
    ) {
        let phase = preview.and_then(|entry| {
            let audio_ms = self.song_preview.audio_position_ms(&entry.txt_path)?;
            let (bpm, gap_ms) = (entry.metadata.bpm, entry.metadata.gap_ms as f64);
            rsing_ui::song_model::preview_bob_phase(audio_ms, bpm, gap_ms)
        });
        let paused =
            (self.user_paused() && !self.song_rests()) || self.game.state == AppState::ConfirmExit;
        let streak = if self.game.state == AppState::Gameplay {
            if let Screen::Gameplay(session) = &self.screen {
                session
                    .engine
                    .feedback
                    .events()
                    .iter()
                    .rev()
                    .find(|e| e.kind == rsing_ui::feedback::HitKind::Streak)
                    .map(|e| (e.player, e.note))
            } else {
                None
            }
        } else {
            None
        };
        let song = match &self.screen {
            Screen::Gameplay(session) if self.game.state == AppState::Gameplay => session.mood(),
            _ if self.game.state == AppState::Countdown => rsing_ui::mascot::SongMood {
                hidden: self.settings.stage_view != rsing_library::StageView::Full,
                ..Default::default()
            },
            _ => Default::default(),
        };
        // The title of a song in Karaoke stands where he would.
        let titled = self.game.state == AppState::Countdown && self.game.session.karaoke;
        let place = if self.jukebox.on() || titled {
            rsing_library::CantiPlace::Nowhere
        } else {
            self.settings.canti
        };
        rsing_ui::mascot::set_gone(place == rsing_library::CantiPlace::Nowhere);
        let context = rsing_ui::mascot::Context {
            song,
            place,
            preview_phase: phase,
            // Nothing is counted while the next excerpt of a Medley loads.
            countdown_elapsed: (self.game.state == AppState::Countdown).then(|| {
                match self.game.countdown_ms {
                    left if left > 0. => ((3000. - left) / 1000.) as f32,
                    _ => 0.,
                }
            }),
            result_score: self.results.iter().map(|r| r.score).max(),
            results_ready: self.ui_motion.results.decided(rsing_ui::motion::policy()),
            profile_confirmation: self.ui_motion.take_profile(
                self.game.state,
                self.app_time_ms,
                paused || self.model_test.occluded,
            ),
            motion_mode: self.settings.motion_mode,
            contest_won: self.shows_contest_winner(),
            streak,
            players: match &self.screen {
                Screen::Gameplay(session) => session.num_players,
                _ if self.game.state == AppState::Countdown => self.game.session.num_players,
                _ => 0,
            },
        };
        self.mascot.tick_context(
            self.game.state,
            (dt_ms / 1000.) as f32,
            paused || self.model_test.occluded,
            context,
        );
        let ambient = self.mascot.frame(1280., 720.);
        self.model_test.tick_ambient(
            ambient.as_ref(),
            if paused { 0. } else { (dt_ms / 1000.) as f32 },
        );
        self.model_test.tick(
            self.renderer.as_ref().map(|r| r.gpu()),
            self.surface_format,
            (dt_ms / 1000.) as f32,
        );
    }

    pub(super) fn model_test_key(&mut self, key: KeyCode) {
        match key {
            KeyCode::Escape | KeyCode::Backspace => {
                self.model_test.leave();
                self.game.state = AppState::Settings;
            }
            KeyCode::Tab => self
                .model_test
                .state
                .navigate(if self.modifiers.shift_key() { -1 } else { 1 }),
            KeyCode::ArrowLeft => self
                .model_test
                .state
                .arrow(rsing_ui::navigation::Direction::Left),
            KeyCode::ArrowRight => self
                .model_test
                .state
                .arrow(rsing_ui::navigation::Direction::Right),
            KeyCode::ArrowUp => self
                .model_test
                .state
                .arrow(rsing_ui::navigation::Direction::Up),
            KeyCode::ArrowDown => self
                .model_test
                .state
                .arrow(rsing_ui::navigation::Direction::Down),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.model_test.activate(self.model_test.state.focus)
            }
            KeyCode::Space | KeyCode::KeyP => self.model_test.activate(rsing_ui::model_test::PAUSE),
            KeyCode::KeyR => self.model_test.activate(rsing_ui::model_test::RESTART),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_translated_model_control_fits_without_elision() {
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            rsing_ui::i18n::set_language(language);
            for (w, h) in super::ACCEPTANCE_RESOLUTIONS {
                let scale = rsing_ui::viewport_scale(w as f32, h as f32);
                for (label, rect) in LABELS
                    .iter()
                    .zip(rsing_ui::model_test::buttons(w as f32, h as f32))
                {
                    let (_, tw, th) =
                        ModelTest::model_label_layout(&mut text, tr(label), rect, scale);
                    assert!(
                        tw <= rect.w - 12. * scale + 0.1 && th <= rect.h - 6. * scale + 0.1,
                        "{language:?}: {label} ({tw}x{th}) in {rect:?}"
                    );
                }
            }
        }
        rsing_ui::i18n::set_language(rsing_library::Language::default());
    }

    #[test]
    fn figures_beside_the_animation_name_are_only_for_measuring() {
        let mut test = ModelTest::ambient_fixture();
        assert_eq!(test.subtitle(false), tr("Loading model…"));
        test.enter();
        let name = tr(rsing_ui::model_test::clip_label("idle"));
        assert_eq!(test.subtitle(false), name);
        let figures = test.subtitle(true);
        assert!(figures.starts_with(name) && figures.contains("triangles"));
        test.error = Some("Synthetic model load failure".into());
        assert_eq!(test.subtitle(true), tr("Model could not be loaded"));
    }

    #[test]
    fn empty_library_navigation_and_controls() {
        let mut app = App::from_library(Vec::new(), Default::default(), theme_catalog());
        app.game.state = AppState::Settings;
        app.settings_page
            .focus(rsing_ui::settings_page::Row::MeetCanti);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ModelTest);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Settings);
        assert!(!app.model_test.active);
    }
    /// Explicit GPU acceptance/export; absence of a GPU is a failure, not a pass.
    #[test]
    #[ignore]
    fn export_model_test_scenes() {
        let theme = std::env::var("RSING_MODEL_THEME").unwrap_or_else(|_| "starlight".into());
        rsing_render::set_active_palette(rsing_render::palette_for(&theme, "settings"));
        let gpu = create_gpu().expect("GPU required for model acceptance");
        eprintln!("Model GPU: {:?}", gpu.adapter.get_info());
        let mut renderer = Renderer::new(gpu);
        let mut text = TextRenderer::new();
        let mut test = ModelTest {
            costume: theme.clone(),
            ..ModelTest::default()
        };
        let asset = Asset::load(MODEL).unwrap();
        let metadata = ClipMetadata::load(METADATA, &asset).unwrap();
        test.state.playback = Some(Playback::new(&asset, metadata));
        test.renderer = Some(
            SceneRenderer::new(renderer.gpu(), wgpu::TextureFormat::Rgba8Unorm, &asset).unwrap(),
        );
        test.asset = Some(asset);
        test.active = true;
        let output = std::env::var_os("RSING_MODEL_OUTPUT")
            .map_or_else(|| std::env::temp_dir().join("rsing-model"), PathBuf::from);
        std::fs::create_dir_all(&output).unwrap();
        for (w, h) in super::ACCEPTANCE_RESOLUTIONS {
            let (texture, view) = rsing_render::offscreen_target(&renderer.gpu().device, w, h);
            let target = Target {
                view: &view,
                width: w,
                height: h,
            };
            let mut cases: Vec<(String, usize, f32, f32, rsing_library::Language)> = test
                .asset
                .as_ref()
                .unwrap()
                .clips
                .iter()
                .enumerate()
                .map(|(i, c)| {
                    (
                        c.name.clone(),
                        i,
                        c.duration * 0.45,
                        -0.8,
                        rsing_library::Language::English,
                    )
                })
                .collect();
            for language in rsing_library::Language::ALL {
                for state in ["loading", "error"] {
                    cases.push((format!("{state}-{}", language.code()), 0, 0., 0., language));
                }
                cases.push((
                    format!("language-{}", language.code()),
                    3,
                    1.3,
                    -0.8,
                    language,
                ));
            }
            if w == 1280 {
                for i in 0..8 {
                    cases.push((
                        format!("view-{i}"),
                        0,
                        0.5,
                        i as f32 * std::f32::consts::TAU / 8.,
                        rsing_library::Language::English,
                    ));
                }
                for (c, clip) in test
                    .asset
                    .as_ref()
                    .unwrap()
                    .clips
                    .iter()
                    .enumerate()
                    .skip(1)
                {
                    for frame in 0..12 {
                        cases.push((
                            format!("{}-frame{frame:02}", clip.name),
                            c,
                            clip.duration * frame as f32 / 12.,
                            -0.8,
                            rsing_library::Language::English,
                        ));
                    }
                }
            }
            for (label, clip, time, yaw, language) in cases {
                if std::env::var("RSING_MODEL_CLIP").is_ok_and(|filter| !label.starts_with(&filter))
                {
                    continue;
                }
                test.state.yaw = yaw;
                rsing_ui::i18n::set_language(language);
                let asset = test.asset.as_ref().unwrap();
                let metadata = ClipMetadata::load(METADATA, asset).unwrap();
                test.state.playback = Some(Playback::new(asset, metadata));
                let p = test.state.playback.as_mut().unwrap();
                p.select(asset, clip);
                for _ in 0..(time * 120.) as usize {
                    p.advance(asset, 1. / 120.);
                }
                let gpu = renderer.gpu();
                // Isolate each snapshot from earlier scenes and resolutions.
                text.atlas = rsing_render::text::GlyphAtlas::new();
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                let mut list = DrawList::new();
                let mut hits = Vec::new();
                let unavailable = label.starts_with("loading-") || label.starts_with("error-");
                let fixture = ModelTest {
                    active: true,
                    error: label
                        .starts_with("error-")
                        .then(|| "Synthetic model load failure".into()),
                    ..ModelTest::default()
                };
                let scene = if unavailable { &fixture } else { &test };
                scene.draw_ui(gpu, &mut text, &mut list, w as f32, h as f32, &mut hits);
                assert_eq!(hits.len(), LABELS.len());
                renderer.render(&mut text.atlas, &target, Some(BG), &DrawList::new());
                if !unavailable {
                    test.draw_3d(renderer.gpu(), &target);
                }
                renderer.render(&mut text.atlas, &target, None, &list);
                let pixels = rsing_render::readback_rgba8(renderer.gpu(), &texture, w, h);
                // Model occupies the stage and must contain a substantial ember silhouette.
                let ember = pixels
                    .chunks_exact(4)
                    .filter(|p| p[0] > p[1].saturating_add(60) && p[0] > p[2].saturating_add(60))
                    .count();
                if unavailable {
                    assert!(
                        pixels
                            .chunks_exact(4)
                            .filter(|p| p[0] > 180 && p[1] > 180)
                            .count()
                            > 1000,
                        "Missing loading/error interface: {label}"
                    );
                } else {
                    assert!(ember > 1000, "Missing ember model: {label}");
                }
                rsing_render::save_rgba8_png(
                    &output.join(format!("{label}-{w}x{h}.png")),
                    w,
                    h,
                    &pixels,
                )
                .unwrap();
            }
        }
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    #[test]
    fn ambient_clock_seeks_sleep_holds_and_wake_clears_effects() {
        use rsing_ui::mascot::{Antic, Visit};
        let mut model = ModelTest::ambient_fixture();
        let mut frame = Visit {
            antic: Antic::Bob,
            time: 0.,
            from_right: true,
        }
        .frame(AppState::SongSelect, 1280., 720.);
        for time in [0.75, 0.25, 0.99, 0.] {
            frame.sample_time = Some(time);
            model.tick_ambient(Some(&frame), 0.1);
            assert_eq!(model.ambient_playback.as_ref().unwrap().time, time);
        }
        model.occluded = true;
        frame.sample_time = Some(0.4);
        model.tick_ambient(Some(&frame), 0.1);
        assert_eq!(model.ambient_playback.as_ref().unwrap().time, 0.);
        model.occluded = false;
        // Another window has the focus.
        model.suspended = true;
        frame.sample_time = Some(0.5);
        model.tick_ambient(Some(&frame), 0.1);
        assert_eq!(model.ambient_playback.as_ref().unwrap().time, 0.5);
        frame.sample_time = None;
        for clip in ["sneeze", "chase", "sleep", "wake"] {
            frame.clip = clip;
            model.tick_ambient(Some(&frame), 0.);
            assert!(model
                .ambient_playback
                .as_ref()
                .unwrap()
                .particles
                .is_empty());
            for _ in 0..720 {
                model.tick_ambient(Some(&frame), 1. / 120.);
            }
            let p = model.ambient_playback.as_ref().unwrap();
            let actual = &model.asset.as_ref().unwrap().clips[p.clip].name;
            assert_eq!(
                actual,
                if matches!(clip, "sleep" | "chase") {
                    clip
                } else {
                    "idle"
                }
            );
            assert!(p.particles.len() <= 1);
            assert!(model.pending.is_none() && model.worker.is_none());
        }
        model.tick_ambient(None, 0.);
        assert!(model.ambient_playback.is_none());
    }

    #[test]
    fn ambient_visits_share_asset_and_clear_one_shot_effects() {
        let mut model = ModelTest::ambient_fixture();
        let visit = rsing_ui::mascot::Visit {
            antic: rsing_ui::mascot::Antic::Toast,
            time: 4.,
            from_right: true,
        };
        let frame = visit.frame(AppState::MainMenu, 1280., 720.);
        model.tick_ambient(Some(&frame), 0.);
        for _ in 0..180 {
            model.tick_ambient(Some(&frame), 1. / 120.);
        }
        assert!(!model
            .ambient_playback
            .as_ref()
            .unwrap()
            .particles
            .is_empty());
        for _ in 0..300 {
            model.tick_ambient(Some(&frame), 1. / 120.);
        }
        assert_eq!(
            model.asset.as_ref().unwrap().clips[model.ambient_playback.as_ref().unwrap().clip].name,
            "idle"
        );
        assert!(model
            .ambient_playback
            .as_ref()
            .unwrap()
            .particles
            .is_empty());
        model.tick_ambient(None, 0.);
        assert!(model.ambient_playback.is_none());
        for _ in 0..100 {
            model.tick_ambient(Some(&frame), 0.);
            assert!(model.worker.is_none());
            model.enter();
            model.tick_ambient(Some(&frame), 0.);
            assert!(model.ambient_playback.is_none());
            assert!(model.state.playback.is_some());
            model.leave();
        }
        model.tick_ambient(None, 0.);
        assert!(model.asset.is_some());
        assert!(model.state.playback.is_none());
    }

    #[test]
    fn preparation_after_leave_does_not_restore_playback() {
        let mut test = ModelTest::default();
        let (tx, rx) = mpsc::sync_channel(1);
        test.pending = Some(rx);
        test.active = true;
        test.leave();
        let asset = Asset::load(MODEL).unwrap();
        let metadata = ClipMetadata::load(METADATA, &asset).unwrap();
        tx.send(Ok((asset, metadata))).unwrap();
        test.tick(None, wgpu::TextureFormat::Rgba8Unorm, 0.);
        assert!(!test.active && test.state.playback.is_none());
        assert!(test.pending.is_none());
        for _ in 0..50 {
            test.enter();
            assert!(test.state.playback.is_some());
            assert!(test.pending.is_none());
            test.leave();
        }
        assert!(test.worker.is_none());
    }
    #[test]
    #[ignore]
    fn model_test_soak() {
        let gpu = create_gpu().expect("GPU required");
        eprintln!(
            "Soak PID {} GPU {:?}",
            std::process::id(),
            gpu.adapter.get_info()
        );
        rsing_render::set_active_palette(rsing_render::palette_for("starlight", "settings"));
        let mut renderer = Renderer::new(gpu);
        let mut text = TextRenderer::new();
        let mut test = ModelTest::default();
        let asset = Asset::load(MODEL).unwrap();
        let metadata = ClipMetadata::load(METADATA, &asset).unwrap();
        test.state.playback = Some(Playback::new(&asset, metadata));
        test.asset = Some(asset);
        test.active = true;
        test.tick(Some(renderer.gpu()), wgpu::TextureFormat::Rgba8Unorm, 0.);
        for _ in 0..50 {
            test.leave();
            test.enter();
            assert!(test.pending.is_none());
        }
        for i in 0..100 {
            test.activate(i % rsing_render::scene3d::CLIPS.len());
            test.tick(
                Some(renderer.gpu()),
                wgpu::TextureFormat::Rgba8Unorm,
                1. / 60.,
            );
        }
        let (_texture, view) = rsing_render::offscreen_target(&renderer.gpu().device, 1920, 1080);
        let target = Target {
            view: &view,
            width: 1920,
            height: 1080,
        };
        let seconds: u64 = std::env::var("RSING_MODEL_SOAK_SECONDS")
            .ok()
            .and_then(|s| s.parse().ok())
            .unwrap_or(10)
            .clamp(1, 600);
        let frames = seconds * 60;
        let mut complete = Vec::new();
        let mut cpu = Vec::new();
        let mut peak_particles = 0;
        let started = std::time::Instant::now();
        for i in 0..frames {
            let frame_start = std::time::Instant::now();
            if i % 180 == 0 {
                test.activate(((i / 180) as usize) % rsing_render::scene3d::CLIPS.len());
            }
            test.tick(
                Some(renderer.gpu()),
                wgpu::TextureFormat::Rgba8Unorm,
                1. / 60.,
            );
            text.atlas
                .begin_frame(&renderer.gpu().device, &renderer.gpu().queue);
            let mut list = DrawList::new();
            test.draw_ui(
                renderer.gpu(),
                &mut text,
                &mut list,
                1920.,
                1080.,
                &mut Vec::new(),
            );
            renderer.render(&mut text.atlas, &target, Some(BG), &DrawList::new());
            test.draw_3d(renderer.gpu(), &target);
            renderer.render(&mut text.atlas, &target, None, &list);
            let submit_ms = frame_start.elapsed().as_secs_f64() * 1000.;
            renderer.gpu().device.poll(wgpu::PollType::Wait).unwrap();
            if i > 60 {
                cpu.push(submit_ms);
                complete.push(frame_start.elapsed().as_secs_f64() * 1000.);
            }
            peak_particles =
                peak_particles.max(test.state.playback.as_ref().unwrap().particles.len());
            assert!(peak_particles <= 128);
            assert!(test.pending.is_none() && test.worker.is_none());
            std::thread::sleep(
                std::time::Duration::from_secs_f64(1. / 60.).saturating_sub(frame_start.elapsed()),
            );
        }
        cpu.sort_by(f64::total_cmp);
        complete.sort_by(f64::total_cmp);
        let p95 = complete[complete.len() * 95 / 100];
        eprintln!("Soak {} frames / {:.1}s: CPU submit p95 {:.3}ms, CPU+GPU completion p95 {:.3}ms, peak particles {}. GPU-only timestamps not enabled.",frames,started.elapsed().as_secs_f64(),cpu[cpu.len()*95/100],p95,peak_particles);
        assert!(p95 < 16.7, "1080p 60 FPS frame-work target exceeded");
    }
}
