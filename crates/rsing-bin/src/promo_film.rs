//! The game films itself: the real `App`, in real time, with synthetic singers.
//!
//! `promo/make_film.sh` runs this. The picture goes to an offscreen canvas, gets
//! a frame and a caption, and is written to FFmpeg. The cuts follow the bars of
//! the demo song "Dragonlight", which becomes the sound of the film: whatever is
//! shown of its singing was sung at that moment of the song.
use super::*;
use rsing_library::Language;
use rsing_render::{readback_rgba8, ImageDraw, ImageRenderer, ImageTexture, SURFACE, TEXT};
use rsing_ui::mascot::{Antic, Visit};
use rsing_ui::sheet::NoteTiming;
use std::cell::{Cell, RefCell};
use std::io::Write;
use std::time::{Duration, Instant};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
const FPS: f64 = 60.0;
const SONG: &str = "Dragonlight";
const BEAT: f64 = 0.5;
const NAMES: [&str; 4] = ["Mia", "Noah", "Lena", "Sam"];
const LEVELS: [&str; 4] = ["hard", "medium", "medium", "easy"];

/// Said at the beginning and at the end of the film.
const MADE_WITH_AI: (&str, &str) = (
    "Program, music, voices, pictures and film made with AI",
    "Programm, Musik, Stimmen, Bilder und Film mit KI erstellt",
);

type Singers = fn(usize, f64, Option<&NoteTiming>) -> Option<f64>;

thread_local! {
    static CANVAS: RefCell<Option<wgpu::Texture>> = const { RefCell::new(None) };
    static SINGERS: Cell<Option<Singers>> = const { Cell::new(None) };
    static SUNG_MS: Cell<f64> = const { Cell::new(0.0) };
}

/// What the game draws on instead of a window.
pub(super) fn canvas() -> Option<wgpu::Texture> {
    CANVAS.with_borrow(Clone::clone)
}

/// One microphone block per singer, whenever a real microphone would have one.
pub(super) fn sung(session: &GameplaySession) -> Option<Vec<Vec<f32>>> {
    let sing = SINGERS.get()?;
    let now = session.audio.position_ms();
    let block_ms = session.engine.block_duration_ms();
    if (0.0..block_ms).contains(&(now - SUNG_MS.get())) {
        return Some(Vec::new());
    }
    SUNG_MS.set(now);
    let heard = now - session.engine.mic_delay_ms;
    let is_heard = |note: &&NoteTiming| note.start_ms <= heard && heard < note.end_ms;
    let note = session.model.notes.iter().find(is_heard);
    let block = |player| match sing(player, heard, note) {
        Some(pitch) => tone(pitch),
        None => vec![0.0; 2048],
    };
    Some((0..session.num_players).map(block).collect())
}

/// A sung vowel: pitch 0 is middle C.
fn tone(pitch: f64) -> Vec<f32> {
    let hz = 440.0 * 2f64.powf((pitch - 9.0) / 12.0);
    let sample = |i: usize| {
        let phase = i as f64 / 44_100.0 * hz * std::f64::consts::TAU;
        (0.20 * phase.sin() + 0.10 * (2.0 * phase).sin() + 0.05 * (3.0 * phase).sin()) as f32
    };
    (0..2048).map(sample).collect()
}

/// Four good singers. Everybody but the first misses a note now and then.
fn voice(player: usize, ms: f64, note: Option<&NoteTiming>) -> Option<f64> {
    let note = note?;
    let into = ms - note.start_ms;
    if into < 30.0 * player as f64 || note.end_ms - ms < 40.0 {
        return None;
    }
    let vibrato = if note.end_ms - note.start_ms > 900.0 && into > 500.0 {
        0.45 * (into / 1000.0 * 5.8 * std::f64::consts::TAU).sin()
    } else {
        0.05 * (ms / 90.0).sin()
    };
    let number = (note.start_ms / 125.0) as usize + 5 * player;
    let missed = player > 0 && number.is_multiple_of([0, 9, 7, 5][player]);
    Some(note.pitch + vibrato + if missed { -2.7 } else { 0.0 })
}

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}

fn texture(gpu: &Gpu) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("film"),
        size: wgpu::Extent3d {
            width: WIDTH,
            height: HEIGHT,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    })
}

/// Let the whole program draw into a texture instead of a window. It stays so
/// for this thread.
pub(super) fn offscreen(app: &mut App, gpu: Gpu) -> (Gpu, wgpu::Texture) {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    app.surface_format = format;
    app.renderer = Some(Renderer::new_with_format(gpu, format));
    let handles = || renderer_gpu_of(&app.renderer);
    let (gpu, for_images) = (handles(), handles());
    app.image_renderer = Some(ImageRenderer::new_with_format(for_images, format));
    app.video_renderer = Some(VideoRenderer::new_with_format(&gpu, format));
    app.text = Some(TextRenderer::new());
    let canvas = texture(&gpu);
    CANVAS.set(Some(canvas.clone()));
    (gpu, canvas)
}

/// How a shot is shown.
#[derive(Clone, Copy, PartialEq)]
enum Look {
    /// The game in a frame, with a caption below.
    Framed,
    /// The game alone.
    Full,
    /// The last picture: the name of the game, with Canti.
    End,
}

struct Film {
    app: App,
    gpu: Gpu,
    game: wgpu::Texture,
    game_picture: ImageTexture,
    /// The last picture of the previous shot, for the change to the next one.
    before: wgpu::Texture,
    before_picture: ImageTexture,
    film: wgpu::Texture,
    paint: Renderer,
    images: ImageRenderer,
    text: TextRenderer,
    frames: std::sync::mpsc::SyncSender<Vec<u8>>,
    writer: std::thread::JoinHandle<()>,
    /// Number of the next frame of the film.
    next: u64,
    /// Frames that had to be shown twice because drawing took too long.
    repeated: u64,
    shot_start: f64,
    look: Look,
    /// 0 framed, 1 full.
    zoom: f32,
    captions: Vec<(f64, &'static str)>,
    /// What the game and the captions speak.
    language: Language,
}

impl Film {
    fn new(library: &std::path::Path, output: &str, language: Language) -> Self {
        let songs = rsing_library::scan_library(library).songs;
        assert!(songs.iter().any(|song| song.metadata.title == SONG));
        let settings = rsing_library::Settings {
            sound_volume: 0,
            collage_volume: 0,
            player_names: NAMES.map(String::from).to_vec(),
            language,
            ..Default::default()
        };
        let mut app = App::from_library(songs, settings, theme_catalog());
        let gpu = create_gpu().expect("the film needs a GPU");
        let (gpu, game) = offscreen(&mut app, gpu);
        let handles = || renderer_gpu_of(&app.renderer);
        let (for_paint, for_images) = (handles(), handles());
        app.game.state = AppState::MainMenu;
        let before = texture(&gpu);
        let (frames, pictures) = std::sync::mpsc::sync_channel::<Vec<u8>>(12);
        let mut encoder = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{WIDTH}x{HEIGHT}"), "-r", &FPS.to_string()])
            .args(["-i", "-", "-c:v", "libx264", "-preset", "ultrafast"])
            .args(["-crf", "10", "-pix_fmt", "yuv444p", output])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("the film needs the ffmpeg program");
        let writer = std::thread::spawn(move || {
            let mut input = encoder.stdin.take().expect("input of ffmpeg");
            for picture in pictures {
                input.write_all(&picture).expect("write a frame");
            }
            drop(input);
            assert!(encoder.wait().expect("wait for ffmpeg").success());
        });
        Self {
            app,
            game_picture: ImageTexture::from_texture(&gpu, game.clone()),
            game,
            before_picture: ImageTexture::from_texture(&gpu, before.clone()),
            before,
            film: texture(&gpu),
            paint: Renderer::new(for_paint),
            images: ImageRenderer::new(for_images),
            text: TextRenderer::new(),
            gpu,
            frames,
            writer,
            next: 0,
            repeated: 0,
            shot_start: 0.0,
            look: Look::Framed,
            zoom: 0.0,
            captions: Vec::new(),
            language,
        }
    }

    /// Let the game run without filming it.
    fn wait(&mut self, mut done: impl FnMut(&mut App) -> bool) {
        let started = Instant::now();
        while !done(&mut self.app) {
            assert!(
                started.elapsed() < Duration::from_secs(90),
                "nothing happens"
            );
            self.app.draw();
            readback_rgba8(&self.gpu, &self.game, 1, 1);
            std::thread::sleep(Duration::from_millis(8));
        }
    }

    fn wait_ms(&mut self, ms: u64) {
        let started = Instant::now();
        self.wait(|_| started.elapsed() >= Duration::from_millis(ms));
    }

    /// Begin a new shot: the picture so far moves out of the way.
    fn cut(&mut self, look: Look) {
        self.shot_start = self.next as f64 / FPS;
        self.look = look;
        self.captions.clear();
    }

    /// Say this from now on, in English or German.
    fn caption(&mut self, english: &'static str, german: &'static str) {
        let text = self.said(english, german);
        self.captions.push((self.next as f64 / FPS, text));
    }

    fn said(&self, english: &'static str, german: &'static str) -> &'static str {
        match self.language {
            Language::German => german,
            _ => english,
        }
    }

    /// Film until this second of the film. `direct` acts before every frame.
    fn shoot(&mut self, until: f64, mut direct: impl FnMut(&mut App, f64)) {
        let (started, first) = (Instant::now(), self.next);
        let last = (until * FPS).round() as u64;
        while self.next < last {
            let due = Duration::from_secs_f64((self.next - first) as f64 / FPS);
            std::thread::sleep(due.saturating_sub(started.elapsed()));
            let now = self.next as f64 / FPS;
            direct(&mut self.app, now);
            self.app.draw();
            self.compose(now);
            let picture = readback_rgba8(&self.gpu, &self.film, WIDTH, HEIGHT);
            let passed = first + (started.elapsed().as_secs_f64() * FPS) as u64;
            let shown = (passed.max(self.next) + 1).min(last);
            self.repeated += shown - self.next - 1;
            while self.next < shown {
                self.frames.send(picture.clone()).expect("ffmpeg stopped");
                self.next += 1;
            }
        }
        // Keep the last picture for the next cut.
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(
            self.game.as_image_copy(),
            self.before.as_image_copy(),
            self.game.size(),
        );
        self.gpu.queue.submit([encoder.finish()]);
    }

    /// The picture of the film at this second.
    fn compose(&mut self, now: f64) {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let view = self
            .film
            .create_view(&wgpu::TextureViewDescriptor::default());
        let target = Target::from_texture(&view, &self.film);
        self.text
            .atlas
            .begin_frame(&self.gpu.device, &self.gpu.queue);
        if self.look == Look::End {
            self.end_card(&target, now);
            return;
        }
        let into = now - self.shot_start;
        let step = (1.0 / FPS / 0.45) as f32;
        self.zoom = match self.look {
            Look::Full => (self.zoom + step).min(1.0),
            _ => (self.zoom - step).max(0.0),
        };
        let zoom = smooth(self.zoom as f64);

        // A quiet stage around the screen that breathes with the beat.
        let pulse = (1.0 - (now / BEAT).fract() as f32).powi(3);
        let mut list = DrawList::new();
        list.gradient(0.0, 0.0, w, h, 0.0, SURFACE, BG, true);
        for (x, color) in [(-0.1, ACCENT), (0.55, ACCENT2)] {
            let alpha = 0.20 + 0.10 * pulse;
            list.soft_light(x * w, 0.45 * h, 0.6 * w, 0.9 * h, color.with_alpha(alpha));
        }
        let [x, y, width, height] = [160.0, 34.0, 1600.0, 900.0];
        let rect = [
            x * (1.0 - zoom),
            y * (1.0 - zoom),
            width + (w - width) * zoom,
            height + (h - height) * zoom,
        ];
        let change = if self.shot_start > 0.0 {
            smooth(into / 0.42)
        } else {
            1.0
        };
        let radius = 26.0 * (1.0 - zoom);
        let glow = ACCENT.with_alpha(0.55);
        let [gx, gy, gw, gh] = rect;
        list.glow_rrect(gx, gy, gw, gh, radius, glow, 0.6 + 0.4 * pulse);
        self.paint
            .render(&mut self.text.atlas, &target, Some(BG), &list);

        let moved = |shift: f32, alpha: f32| ([gx + shift * w, gy, gw, gh], alpha);
        let mut pictures = Vec::new();
        if change < 1.0 {
            pictures.push((&self.before_picture, moved(-change, 1.0 - 0.6 * change)));
        }
        pictures.push((&self.game_picture, moved(1.0 - change, 1.0)));
        for (texture, (rect, alpha)) in pictures {
            let picture = ImageDraw {
                texture,
                rect,
                radius,
                alpha,
            };
            self.images.draw(&target, None, &[picture]);
        }

        let mut list = DrawList::new();
        // At the beginning, the notice needs room below the caption.
        let opening = now < 4.0;
        let base = if opening { 944.0 } else { 968.0 };
        for (i, (start, text)) in self.captions.iter().enumerate() {
            let end = self.captions.get(i + 1).map_or(f64::INFINITY, |c| c.0);
            let shown = smooth((now - start - 0.12) / 0.3) * (1.0 - smooth((now - end) / 0.18));
            if shown > 0.0 {
                let font = FontSpec::heading(60.0);
                let (width, _) = self.text.measure(text, font, None);
                let color = TEXT.with_alpha(shown * (1.0 - zoom));
                self.text.draw(
                    &self.gpu.device,
                    &self.gpu.queue,
                    &mut list,
                    ((w - width) / 2.0).round(),
                    base + 26.0 * (1.0 - shown),
                    text,
                    font,
                    color,
                    None,
                );
            }
        }
        if opening {
            let shown = smooth((now - 0.3) / 0.4) * (1.0 - smooth((now - 3.7) / 0.3));
            let font = FontSpec::body(27.0);
            let notice = self.said(MADE_WITH_AI.0, MADE_WITH_AI.1);
            let (width, _) = self.text.measure(notice, font, None);
            self.text.draw(
                &self.gpu.device,
                &self.gpu.queue,
                &mut list,
                ((w - width) / 2.0).round(),
                1036.0,
                notice,
                font,
                TEXT.with_alpha(shown),
                None,
            );
        }
        self.paint
            .render(&mut self.text.atlas, &target, None, &list);
    }

    fn end_card(&mut self, target: &Target<'_>, now: f64) {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let into = now - self.shot_start;
        let mut list = DrawList::new();
        rsing_ui::background::draw_background(&mut list, w, h, now * 1000.0);
        rsing_ui::starlight::screen_decoration(&mut list, AppState::MainMenu, 1, w, h);
        let version = env!("CARGO_PKG_VERSION");
        let version = version.strip_suffix(".0").unwrap_or(version);
        let lines = [
            (0.0, 300.0, "Dracanto".to_string(), 190.0, TEXT),
            (
                0.5,
                545.0,
                self.said("Karaoke with a dragon.", "Karaoke mit Drache.")
                    .into(),
                66.0,
                ACCENT,
            ),
            (1.5, 680.0, format!("Version {version}"), 44.0, TEXT),
            (
                1.5,
                742.0,
                self.said("Free and open source", "Kostenlos und quelloffen")
                    .into(),
                44.0,
                TEXT,
            ),
            (1.5, 804.0, "macOS · Windows · Linux".into(), 44.0, TEXT),
            (
                2.5,
                930.0,
                self.said(MADE_WITH_AI.0, MADE_WITH_AI.1).into(),
                34.0,
                TEXT,
            ),
        ];
        for (start, y, line, size, color) in lines {
            let shown = smooth((into - start) / 0.4);
            let font = if size > 50.0 {
                FontSpec::heading(size)
            } else {
                FontSpec::body(size)
            };
            self.text.draw(
                &self.gpu.device,
                &self.gpu.queue,
                &mut list,
                150.0,
                y + 30.0 * (1.0 - shown),
                &line,
                font,
                color.with_alpha(shown),
                None,
            );
        }
        self.paint
            .render(&mut self.text.atlas, target, Some(BG), &list);
        if let Some(canti) = self.app.mascot.frame(w, h) {
            self.app.model_test.draw_ambient(&self.gpu, target, &canti);
        }
        // From the last game picture, and at the very end to black.
        let mut list = DrawList::new();
        let veil = 1.0 - smooth(into / 0.35) + smooth((into - 8.2) / 0.7);
        list.rrect(0.0, 0.0, w, h, 0.0, BG.with_alpha(veil));
        self.paint.render(&mut self.text.atlas, target, None, &list);
    }

    /// The game alone as a picture for the documents. Between two shots, so
    /// that the film does not wait for it.
    fn still(&self, name: &str) {
        self.save(name, "scale=1600:-1", &[self.game_pixels()]);
    }

    fn game_pixels(&self) -> Vec<u8> {
        readback_rgba8(&self.gpu, &self.game, WIDTH, HEIGHT)
    }

    fn save(&self, name: &str, filter: &str, pictures: &[Vec<u8>]) {
        let Ok(folder) = std::env::var("RSING_FILM_STILLS") else {
            return;
        };
        let mut encoder = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgba"])
            .args(["-s", &format!("{WIDTH}x{HEIGHT}"), "-i", "-"])
            .args(["-vf", filter, "-frames:v", "1", "-q:v", "3"])
            .arg(std::path::Path::new(&folder).join(name))
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("the film needs the ffmpeg program");
        let mut input = encoder.stdin.take().expect("input of ffmpeg");
        for picture in pictures {
            input.write_all(picture).expect("write a still");
        }
        drop(input);
        assert!(encoder.wait().expect("wait for ffmpeg").success());
    }

    /// The main menu in every theme.
    fn themes(&mut self, themes: &[&str]) {
        let mut pictures = Vec::new();
        for theme in themes {
            self.app.settings.theme = theme.to_string();
            self.wait_ms(300);
            pictures.push(self.game_pixels());
        }
        self.save("themes.jpg", "scale=640:-1,tile=3x2", &pictures);
        self.app.settings.theme = themes[0].into();
        self.wait_ms(300);
    }

    /// Canti waits, sings, jumps and breathes fire.
    fn portrait(&mut self) {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let view = self
            .game
            .create_view(&wgpu::TextureViewDescriptor::default());
        let target = Target::from_texture(&view, &self.game);
        let mut list = DrawList::new();
        rsing_ui::background::draw_background(&mut list, w, h, 4_000.0);
        self.paint
            .render(&mut self.text.atlas, &target, Some(BG), &list);
        let size = 570.0;
        for (center, clip, second) in [
            (300.0, "idle", 0.6),
            (690.0, "bob", 0.25),
            (1090.0, "jump", 0.95),
            (1650.0, "fire", 1.4),
        ] {
            let mut frame = Visit {
                antic: Antic::Bob,
                time: 0.0,
                from_right: true,
            }
            .frame(AppState::MainMenu, w, h);
            frame.rect = Rect::new(center - size / 2.0, 785.0 - 0.94 * size, size, size);
            // More from the side than on a screen, to show the star at his tail.
            frame.yaw = -0.5;
            frame.clip = clip;
            frame.sample_time = None;
            let canti = &mut self.app.model_test;
            canti.tick_ambient(None, 0.0);
            // The fire needs the time before the picture.
            for _ in 0..(second * FPS as f32) as u32 {
                canti.tick_ambient(Some(&frame), 1.0 / FPS as f32);
            }
            canti.draw_ambient(&self.gpu, &target, &frame);
        }
        self.save("canti.jpg", "crop=1800:520:60:300", &[self.game_pixels()]);
    }

    fn finish(self) -> u64 {
        drop(self.frames);
        self.writer.join().expect("write the film");
        CANVAS.set(None);
        SINGERS.set(None);
        self.repeated
    }
}

fn song_ms(app: &App) -> f64 {
    match &app.screen {
        Screen::Gameplay(session) => session.audio.display_ms(),
        _ => 0.0,
    }
}

/// Press keys at these seconds of the film, each once.
fn keys<'a>(plan: &'a [(f64, KeyCode)]) -> impl FnMut(&mut App, f64) + 'a {
    let mut done = 0;
    move |app, now| {
        while plan.get(done).is_some_and(|(at, _)| *at <= now) {
            app.key_down(plan[done].1, None);
            done += 1;
        }
    }
}

fn demo_song(app: &App) -> usize {
    let mut songs = app.game.library.iter();
    let found = songs.position(|song| song.metadata.title == SONG);
    found.expect("the demo song")
}

/// Everybody sings the demo song from its start; returns at that second.
fn sing(film: &mut Film, names: &[&str], levels: &[&str], second: f64) {
    let app = &mut film.app;
    let song = demo_song(app);
    app.settings.player_difficulties = levels.iter().map(|level| level.to_string()).collect();
    app.game
        .confirm_players(names.iter().map(|name| name.to_string()).collect());
    app.game.select_song(song);
    film.wait(|app| song_ms(app) >= second * 1000.0);
}

#[test]
#[ignore = "films for several minutes; run promo/make_film.sh"]
fn the_game_films_itself() {
    let library = std::env::var("RSING_FILM_LIBRARY").expect("RSING_FILM_LIBRARY");
    let output = std::env::var("RSING_FILM_OUTPUT").expect("RSING_FILM_OUTPUT");
    SINGERS.set(Some(voice));
    let language = std::env::var("RSING_FILM_LANGUAGE").unwrap_or_default();
    let language = Language::from_code(&language);
    let mut film = Film::new(library.as_ref(), &output, language);
    use KeyCode::{ArrowDown, ArrowRight};

    // 0-4: the main menu.
    film.wait_ms(1_500);
    film.caption(
        "Karaoke, hosted by a dragon.",
        "Ein Drache lädt zum Karaoke.",
    );
    film.shoot(4.0, |app, now| {
        if (0.9..1.0).contains(&now) && app.mascot.visit.is_none() {
            app.mascot.visit = Some(Visit {
                antic: Antic::Jump,
                time: 0.0,
                from_right: true,
            });
        }
    });

    // 4-8: the songs.
    let app = &mut film.app;
    app.settings.player_difficulties = LEVELS.map(String::from).to_vec();
    app.game
        .confirm_players(NAMES[..2].iter().map(|name| name.to_string()).collect());
    let demo = demo_song(app);
    // The list is made when the screen is drawn for the first time.
    film.wait(|app| app.song_select.visible_indices().contains(&demo));
    let app = &mut film.app;
    app.song_select.go_to_end(false);
    while app.song_select.selected(&app.game.library) != Some(demo) {
        app.song_select.move_cursor(1, &app.game.library);
    }
    app.song_select.move_cursor(-4, &app.game.library);
    film.wait_ms(1_800);
    film.cut(Look::Framed);
    film.caption(
        "Your songs, in the UltraStar format.",
        "Deine Songs im UltraStar-Format.",
    );
    let plan = [5.0, 5.5, 6.0, 6.5].map(|at| (at, ArrowRight));
    film.shoot(8.0, keys(&plan));
    film.still("song-select.jpg");

    // 8-10: the singers.
    film.app.start_sing();
    film.app.player_select.num_players = 1;
    film.wait_ms(700);
    film.cut(Look::Framed);
    film.caption("Grab a microphone.", "Schnapp dir ein Mikrofon.");
    film.shoot(10.0, |app, now| {
        app.player_select.num_players = 1 + ((now - 8.0) / BEAT) as usize;
        if let Some(mic) = &mut app.setup_mic {
            for (player, level) in mic.levels.iter_mut().enumerate() {
                let wave = (now * (7.0 + 2.0 * player as f64)).sin().abs() as f32;
                *level = 0.25 + 0.6 * wave;
            }
        }
    });

    // 10-28: a verse and a chorus for two.
    sing(&mut film, &NAMES[..2], &["medium"; 2], 10.0);
    film.cut(Look::Framed);
    film.caption("Sing what you see.", "Sing, was du siehst.");
    film.shoot(15.0, |_, _| {});
    film.caption("Any octave counts.", "Jede Oktave zählt.");
    film.shoot(19.6, |_, _| {});
    film.look = Look::Full;
    film.shoot(28.0, |_, _| {});
    eprintln!("song at 28 s: {:.0} ms", song_ms(&film.app));
    // In the middle of the next line, not between two.
    film.wait(|app| song_ms(app) >= 29_600.0);
    film.still("gameplay.jpg");
    film.app.leave_song();

    // 28-36: the chorus for four.
    sing(&mut film, &NAMES, &LEVELS, 28.0);
    film.cut(Look::Framed);
    film.caption(
        "Up to four singers at once.",
        "Bis zu vier singen gleichzeitig.",
    );
    film.shoot(32.0, |_, _| {});
    film.caption(
        "Everybody at their own level.",
        "Alle auf ihrer eigenen Stufe.",
    );
    film.shoot(36.0, |_, _| {});

    // 36-40: the results of the whole song.
    film.wait(|app| app.game.state == AppState::Results);
    film.wait_ms(1_200);
    film.cut(Look::Framed);
    film.caption("Every note counts.", "Jede Note zählt.");
    film.shoot(40.0, |_, _| {});
    film.still("results.jpg");

    // 40-44: other ways to play.
    let app = &mut film.app;
    let roster = ["Mia", "Noah", "Lena", "Sam", "Ida", "Theo"].map(String::from);
    let mut challenge =
        rsing_ui::challenge::Challenge::new(roster.to_vec(), 15, 0).expect("a Challenge");
    let songs = app.game.library.len();
    for (round, scores) in [[8_120, 7_340], [6_910, 9_050], [7_770, 7_410]]
        .into_iter()
        .enumerate()
    {
        let pool: Vec<usize> = (round..songs).collect();
        assert!(challenge.draw_song(&pool, 0.0));
        assert!(challenge.record(round, scores));
    }
    challenge.draw_song(&(4..songs).collect::<Vec<_>>(), 0.3);
    app.challenge = Some(challenge);
    app.game.state = AppState::ChallengeRound;
    film.wait_ms(900);
    film.cut(Look::Framed);
    film.caption("Challenge your friends.", "Fordere deine Freunde heraus.");
    film.shoot(41.0, |_, _| {});
    film.app.game.state = AppState::ChallengeTable;
    film.shoot(42.0, |_, _| {});
    film.app.challenge = None;
    film.app.medley.enabled = true;
    film.app.medley.queue = (0..5).collect();
    film.app.game.state = AppState::Medley;
    film.wait_ms(500);
    film.cut(Look::Framed);
    film.caption("Mix a medley.", "Mix dir ein Medley.");
    film.shoot(44.0, keys(&[(42.75, ArrowDown), (43.25, ArrowRight)]));

    // 44-52: themes on every other beat, then languages on every beat.
    film.app.medley.enabled = false;
    film.app.game.state = AppState::MainMenu;
    film.wait_ms(900);
    film.cut(Look::Framed);
    film.caption("Six themes. Six outfits.", "Sechs Themes. Sechs Outfits.");
    let themes = [
        "starlight",
        "aurora",
        "afterglow",
        "midnight",
        "warm_sand",
        "sage",
    ];
    film.shoot(50.0, |app, now| {
        app.settings.theme = themes[((now - 44.0) as usize).min(5)].into();
    });
    film.app.settings.theme = themes[0].into();
    film.caption("21 languages.", "21 Sprachen.");
    let languages = [film.said("de", "en"), "es", "ja", "hi"];
    film.shoot(52.0, |app, now| {
        let code = languages[((now - 50.0) / BEAT) as usize % 4];
        app.settings.language = rsing_library::Language::from_code(code);
    });

    // 52-61: the end, while the song fades.
    film.app.settings.language = language;
    film.wait_ms(300);
    film.themes(&themes);
    if language == Language::default() {
        film.portrait();
        film.wait_ms(300);
    }
    film.cut(Look::End);
    film.shoot(61.0, |app, now| {
        if (52.5..52.55).contains(&now) || (56.0..56.05).contains(&now) {
            app.mascot.visit = Some(Visit {
                antic: if now < 55.0 { Antic::Jump } else { Antic::Bow },
                time: 0.0,
                from_right: true,
            });
        }
    });
    let repeated = film.finish();
    eprintln!("film written, {repeated} frames shown twice");
}
