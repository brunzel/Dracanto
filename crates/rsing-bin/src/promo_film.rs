//! The game films itself: the real `App`, in real time, with synthetic singers.
//!
//! `promo/make_film.sh` runs this. The picture goes to an offscreen canvas, gets
//! a frame and a caption, and is written to FFmpeg. The cuts follow the bars of
//! the demo song "Dragonlight", which becomes the sound of the film: whatever is
//! shown of its singing was sung at that moment of the song.
//!
//! The film about the song editor and duets has its own script in
//! `editor/promo.rs` and uses the camera from here.
use super::*;
use rsing_library::Language;
use rsing_platform::mic::Block;
use rsing_render::{
    icons::draw_icon, readback_rgba8, ImageDraw, ImageRenderer, ImageTexture, BORDER, SURFACE,
    SURFACE_SOFT, TEXT,
};
use rsing_ui::editor::Cap;
use rsing_ui::mascot::{Antic, Visit};
use rsing_ui::sheet::NoteTiming;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};

const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;
pub(super) const FPS: f64 = 60.0;
/// Of the sounds that a film records, in stereo.
pub(super) const RATE: usize = 48_000;
const SONG: &str = "Dragonlight";
const BEAT: f64 = 0.5;
pub(super) const NAMES: [&str; 6] = ["Mia", "Noah", "Lena", "Sam", "Ida", "Theo"];
pub(super) const LEVELS: [&str; 6] = ["hard", "medium", "medium", "easy", "medium", "easy"];

/// Said at the beginning and at the end of the film.
pub(super) const MADE_WITH_AI: (&str, &str) = (
    "Program, music, voices, pictures and film made with AI",
    "Programm, Musik, Stimmen, Bilder und Film mit KI erstellt",
);

pub(super) type Singers = fn(usize, f64, Option<&NoteTiming>) -> Option<f64>;

thread_local! {
    static CANVAS: RefCell<Option<wgpu::Texture>> = const { RefCell::new(None) };
    static SINGERS: Cell<Option<Singers>> = const { Cell::new(None) };
    static SUNG_MS: Cell<f64> = const { Cell::new(0.0) };
}

/// What the game draws on instead of a window.
pub(super) fn canvas() -> Option<wgpu::Texture> {
    CANVAS.with_borrow(Clone::clone)
}

/// These sing into the microphones of the stage while this thread films.
pub(super) fn sing_with(singers: Singers) {
    SINGERS.set(Some(singers));
}

/// One microphone block per singer, whenever a real microphone would have one.
pub(super) fn sung(session: &GameplaySession) -> Option<Vec<Vec<Block>>> {
    let sing = SINGERS.get()?;
    let now = session.audio.position_ms();
    let block_ms = session.engine.block_duration_ms();
    if (0.0..block_ms).contains(&(now - SUNG_MS.get())) {
        return Some(Vec::new());
    }
    SUNG_MS.set(now);
    let block = |player| {
        let heard = now - session.engine.mic_delay_of(player);
        let is_heard = |note: &&NoteTiming| note.start_ms <= heard && heard < note.end_ms;
        let note = session.voice(player).model.notes.iter().find(is_heard);
        let sound = sing(player, heard, note).map_or_else(|| vec![0.0; 2048], tone);
        vec![Block { sound, age_ms: 0.0 }]
    };
    Some((0..session.num_players).map(block).collect())
}

/// A sung vowel: pitch 0 is middle C.
pub(super) fn tone(pitch: f64) -> Vec<f32> {
    let hz = 440.0 * 2f64.powf((pitch - 9.0) / 12.0);
    let sample = |i: usize| {
        let phase = i as f64 / 44_100.0 * hz * std::f64::consts::TAU;
        (0.20 * phase.sin() + 0.10 * (2.0 * phase).sin() + 0.05 * (3.0 * phase).sin()) as f32
    };
    (0..2048).map(sample).collect()
}

/// Four good singers. Everybody but the first misses a note now and then.
pub(super) fn voice(player: usize, ms: f64, note: Option<&NoteTiming>) -> Option<f64> {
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
    let missed = player > 0 && number.is_multiple_of([0, 9, 7, 5, 11, 6][player]);
    Some(note.pitch + vibrato + if missed { -2.7 } else { 0.0 })
}

pub(super) fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0) as f32;
    t * t * (3.0 - 2.0 * t)
}

/// An RGBA picture with even sides as BT.709 video: all of the brightness, then
/// a quarter of the blue and of the red. FFmpeg could do this too, but it would
/// have to read almost three times as much, and that is too slow for real time
/// when the computer has something else to do.
fn yuv420(rgba: &[u8], width: usize) -> Vec<u8> {
    /// Parts of red, green and blue in 65,536ths, and the value of black.
    type Mix = ([i32; 3], i32);
    const Y: Mix = ([11_966, 40_254, 4_064], 16);
    const U: Mix = ([-6_596, -22_189, 28_784], 128);
    const V: Mix = ([28_784, -26_145, -2_639], 128);
    fn mixed((parts, black): Mix, [r, g, b]: [i32; 3], shift: u32) -> u8 {
        let sum = parts[0] * r + parts[1] * g + parts[2] * b;
        (black + ((sum + (1 << (shift - 1))) >> shift)) as u8
    }
    let row = width * 4;
    let brightness = rgba.chunks_exact(4);
    let mut yuv: Vec<u8> = Vec::with_capacity(rgba.len() / 8 * 3);
    yuv.extend(brightness.map(|p| mixed(Y, [p[0].into(), p[1].into(), p[2].into()], 16)));
    for color in [U, V] {
        for rows in rgba.chunks_exact(2 * row) {
            let (upper, lower) = rows.split_at(row);
            let squares = upper.chunks_exact(8).zip(lower.chunks_exact(8));
            yuv.extend(squares.map(|(a, b)| {
                let sum = |i: usize| [a[i], a[i + 4], b[i], b[i + 4]].map(i32::from).iter().sum();
                mixed(color, [sum(0), sum(1), sum(2)], 18)
            }));
        }
    }
    yuv
}

#[test]
fn the_colors_of_the_film_are_those_of_bt709() {
    for (rgb, yuv) in [
        ([255, 255, 255], [235, 128, 128]),
        ([0, 0, 0], [16, 128, 128]),
        ([255, 0, 0], [63, 102, 240]),
        ([0, 255, 0], [173, 42, 26]),
        ([0, 0, 255], [32, 240, 118]),
    ] {
        let picture = [rgb[0], rgb[1], rgb[2], 255].repeat(4 * 2);
        let [y, u, v] = yuv;
        let expected = [vec![y; 8], vec![u; 2], vec![v; 2]].concat();
        assert_eq!(yuv420(&picture, 4), expected, "{rgb:?}");
    }
}

fn texture(gpu: &Gpu, [width, height]: [u32; 2]) -> wgpu::Texture {
    gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("film"),
        size: wgpu::Extent3d {
            width,
            height,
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
    offscreen_at(app, gpu, [WIDTH, HEIGHT])
}

/// The same with a size. Large pictures stay sharp when the camera is near.
pub(super) fn offscreen_at(app: &mut App, gpu: Gpu, size: [u32; 2]) -> (Gpu, wgpu::Texture) {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    app.surface_format = format;
    app.renderer = Some(Renderer::new_with_format(gpu, format));
    let handles = || renderer_gpu_of(&app.renderer);
    let (gpu, for_images) = (handles(), handles());
    app.image_renderer = Some(ImageRenderer::new_with_format(for_images, format));
    app.video_renderer = Some(VideoRenderer::new_with_format(&gpu, format));
    app.text = Some(TextRenderer::new());
    let canvas = texture(&gpu, size);
    CANVAS.set(Some(canvas.clone()));
    (gpu, canvas)
}

/// How a shot is shown.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Look {
    /// The game in a frame, with a caption below.
    Framed,
    /// The game alone.
    Full,
    /// A part of the game so many times as large as in the frame. Its middle is at
    /// this place, in parts of the picture. The caption lies over it.
    Near([f32; 2], f32),
    /// The game far in the background, for large words.
    Veiled,
    /// Large words with Canti.
    Card,
}

/// Where the picture of the game lies in the film, and what lies over it.
#[derive(Clone, Copy)]
struct View {
    rect: [f32; 4],
    radius: f32,
    /// Strength of the captions, of the shadow behind them, and of the veil over
    /// the whole picture.
    words: f32,
    shadow: f32,
    veil: f32,
}

impl Look {
    /// Whether the film shows large words instead of the game.
    fn is_words(self) -> bool {
        matches!(self, Look::Card | Look::Veiled)
    }

    fn view(self) -> View {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let framed = View {
            rect: [160.0, 34.0, 1600.0, 900.0],
            radius: 26.0,
            words: 1.0,
            shadow: 0.0,
            veil: 0.0,
        };
        match self {
            Look::Framed => framed,
            Look::Full | Look::Card => View {
                rect: [0.0, 0.0, w, h],
                radius: 0.0,
                words: 0.0,
                ..framed
            },
            Look::Near([x, y], scale) => {
                let [_, _, width, height] = framed.rect.map(|side| side * scale);
                // Beside a picture that is wider than the film there is nothing to see.
                let spare = (w - width).max(0.0) / 2.0;
                let left = (0.5 * w - x * width).clamp((w - width).min(spare), spare);
                let top = (430.0 - y * height).clamp(860.0 - height, 34.0);
                View {
                    rect: [left, top, width, height],
                    radius: 0.0,
                    shadow: 1.0,
                    ..framed
                }
            }
            Look::Veiled => View {
                rect: [-0.05 * w, -0.05 * h, 1.1 * w, 1.1 * h],
                radius: 0.0,
                words: 0.0,
                veil: 0.84,
                ..framed
            },
        }
    }
}

impl View {
    fn between(self, other: Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        // The shadow is there before the picture grows below the caption, and goes
        // when the picture has left that place.
        let shadow = if other.shadow > self.shadow {
            (3.0 * t).min(1.0)
        } else {
            ((t - 0.85) / 0.15).max(0.0)
        };
        Self {
            rect: std::array::from_fn(|i| mix(self.rect[i], other.rect[i])),
            radius: mix(self.radius, other.radius),
            words: mix(self.words, other.words),
            shadow: self.shadow + (other.shadow - self.shadow) * shadow,
            veil: mix(self.veil, other.veil),
        }
    }
}

/// Large words of a card.
pub(super) struct Line {
    /// They appear so many seconds after the cut.
    pub after: f64,
    /// Left and upper edge. Without a left edge they stand in the middle.
    pub place: (Option<f32>, f32),
    pub size: f32,
    pub color: Color,
    pub text: String,
}

/// Keys that were pressed, and what they do.
struct Keys {
    caps: Vec<Cap>,
    does: &'static str,
    pressed: f64,
}

/// What a film shows beside the game, and what it records.
#[derive(Default)]
pub(super) struct Props {
    keys: Option<Keys>,
    /// Where the pointer is, in parts of the game's picture, and whether its
    /// button is down.
    pub pointer: Option<([f32; 2], bool)>,
    /// The sounds of the editor, both sides in turn.
    pub sound: Vec<f32>,
}

impl Props {
    /// Show the keys that are pressed now, with the quiet sound of a keyboard.
    pub fn press(&mut self, caps: Vec<Cap>, does: &'static str, now: f64) {
        let mut noise = 0x02f6_e2b1u32.wrapping_add((now * FPS) as u32);
        let tick: Vec<f32> = (0..RATE / 40)
            .map(|i| {
                noise ^= noise << 13;
                noise ^= noise >> 17;
                noise ^= noise << 5;
                let t = i as f32 / RATE as f32;
                let click = (noise as f32 / u32::MAX as f32 - 0.5) * (-t * 900.0).exp();
                let body = (t * 170.0 * std::f32::consts::TAU).sin() * (-t * 160.0).exp();
                0.10 * click + 0.05 * body
            })
            .collect();
        self.add(now, tick.iter().flat_map(|sample| [*sample; 2]));
        let pressed = now;
        self.keys = Some(Keys {
            caps,
            does,
            pressed,
        });
    }

    /// Mix samples of both sides into the sound, from this second of the film on.
    pub fn add(&mut self, second: f64, samples: impl Iterator<Item = f32>) {
        let from = 2 * (second * RATE as f64).round() as usize;
        for (i, sample) in samples.enumerate() {
            if self.sound.len() <= from + i {
                self.sound.resize(from + i + 1, 0.0);
            }
            self.sound[from + i] += sample;
        }
    }
}

/// A picture on its way to ffmpeg. The buffer can be read as soon as it is copied.
struct Picture {
    buffer: wgpu::Buffer,
    copied: std::sync::mpsc::Receiver<()>,
    /// For so many frames of the film; more than one if the next picture is late.
    times: u64,
}

pub(super) struct Film {
    pub app: App,
    gpu: Gpu,
    game: wgpu::Texture,
    game_picture: ImageTexture,
    /// The last picture of the previous shot, for the change to the next one.
    /// The last picture of the shot before, and whether it ended in the dark.
    before_picture: ImageTexture,
    left_dark: bool,
    film: wgpu::Texture,
    paint: Renderer,
    images: ImageRenderer,
    text: TextRenderer,
    frames: std::sync::mpsc::SyncSender<Picture>,
    /// The pictures that the GPU still draws or copies, the oldest first.
    drawing: VecDeque<wgpu::SubmissionIndex>,
    writer: std::thread::JoinHandle<()>,
    /// Number of the next frame of the film.
    next: u64,
    /// The film would have begun then if the game had been filmed all the time.
    began: Instant,
    /// Frames that had to be shown twice because drawing took too long.
    repeated: u64,
    shot_start: f64,
    look: Look,
    /// The camera goes from the first view to the one of `look` since this second.
    camera: (View, f64),
    /// Each has its first second, the text and smaller words below.
    captions: Vec<(f64, &'static str, &'static str)>,
    /// The captions begin here, or they stand in the middle.
    pub margin: Option<f32>,
    /// The large words of a card.
    pub lines: Vec<Line>,
    /// The picture gets dark from this second on.
    pub dark: f64,
    /// Until then the notice about AI stands below the captions.
    pub opening: f64,
    pub props: Props,
    /// What the game and the captions speak.
    pub language: Language,
}

/// The program that is filmed, with the songs of this folder.
pub(super) fn program(library: &std::path::Path, language: Language) -> App {
    let songs = rsing_library::scan_library(library).songs;
    let settings = rsing_library::Settings {
        sound_volume: 0,
        collage_volume: 0,
        player_names: NAMES.map(String::from).to_vec(),
        language,
        ..Default::default()
    };
    App::from_library(songs, settings, theme_catalog())
}

impl Film {
    fn new(library: &std::path::Path, output: &str, language: Language) -> Self {
        let app = program(library, language);
        let mut songs = app.game.library.iter();
        assert!(songs.any(|song| song.metadata.title == SONG));
        let mut film = Self::of(app, output, [WIDTH, HEIGHT]);
        film.opening = 4.0;
        film
    }

    /// A film of this program, whose picture has this `size`.
    pub fn of(mut app: App, output: &str, size: [u32; 2]) -> Self {
        let language = app.settings.language;
        let gpu = create_gpu().expect("the film needs a GPU");
        let (gpu, game) = offscreen_at(&mut app, gpu, size);
        let handles = || renderer_gpu_of(&app.renderer);
        let (for_paint, for_images) = (handles(), handles());
        app.game.state = AppState::MainMenu;
        let before = ImageTexture::from_texture(&gpu, texture(&gpu, size));
        // One second of pictures, about 500 MB, for moments in which ffmpeg is slow.
        let (frames, pictures) = std::sync::mpsc::sync_channel::<Picture>(60);
        let mut encoder = std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "rawvideo", "-pix_fmt", "yuv420p"])
            .args(["-s", &format!("{WIDTH}x{HEIGHT}"), "-r", &FPS.to_string()])
            .args(["-colorspace", "bt709", "-color_range", "tv"])
            .args(["-i", "-", "-c:v", "libx264", "-preset", "ultrafast"])
            .args(["-colorspace", "bt709", "-color_range", "tv"])
            .args(["-crf", "10", output])
            .stdin(std::process::Stdio::piped())
            .spawn()
            .expect("the film needs the ffmpeg program");
        let writer = std::thread::spawn(move || {
            let mut input = encoder.stdin.take().expect("input of ffmpeg");
            for picture in pictures {
                picture.copied.recv().expect("the GPU copies the picture");
                let rgba = picture.buffer.slice(..).get_mapped_range();
                let yuv = yuv420(&rgba, WIDTH as usize);
                for _ in 0..picture.times {
                    input.write_all(&yuv).expect("write a frame");
                }
            }
            drop(input);
            assert!(encoder.wait().expect("wait for ffmpeg").success());
        });
        Self {
            app,
            game_picture: ImageTexture::from_texture(&gpu, game.clone()),
            game,
            before_picture: before,
            left_dark: false,
            film: texture(&gpu, [WIDTH, HEIGHT]),
            paint: Renderer::new(for_paint),
            images: ImageRenderer::new(for_images),
            text: TextRenderer::new(),
            gpu,
            frames,
            drawing: VecDeque::new(),
            writer,
            next: 0,
            began: Instant::now(),
            repeated: 0,
            shot_start: 0.0,
            look: Look::Framed,
            camera: (Look::Framed.view(), 0.0),
            captions: Vec::new(),
            margin: None,
            lines: Vec::new(),
            dark: f64::INFINITY,
            opening: 0.0,
            props: Props::default(),
            language,
        }
    }

    /// Let the game run without filming it.
    pub fn wait(&mut self, mut done: impl FnMut(&mut App) -> bool) {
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

    pub fn wait_ms(&mut self, ms: u64) {
        let started = Instant::now();
        self.wait(|_| started.elapsed() >= Duration::from_millis(ms));
    }

    /// The second of the film that is filmed next.
    pub fn now(&self) -> f64 {
        self.next as f64 / FPS
    }

    /// The second in which this shot began.
    pub fn shot_second(&self) -> f64 {
        self.shot_start
    }

    /// Begin a new shot: the picture so far moves out of the way.
    pub fn cut(&mut self, look: Look) {
        self.shot_start = self.now();
        self.left_dark = self.now() >= self.dark;
        self.dark = f64::INFINITY;
        self.captions.clear();
        self.lines.clear();
        self.props.keys = None;
        self.props.pointer = None;
        let words = self.look.is_words();
        self.go(look);
        if words {
            // They go away with their whole picture.
            self.camera.0 = Look::Full.view();
        }
    }

    /// Take the caption and the keys away.
    pub fn hush(&mut self) {
        self.caption("", "");
        self.props.keys = None;
    }

    /// Nothing is to be seen of the game from now on until the next cut.
    pub fn go_dark(&mut self) {
        self.dark = self.now();
        self.hush();
    }

    /// Move the camera.
    pub fn go(&mut self, look: Look) {
        self.camera = (self.view(self.now()), self.now());
        self.look = look;
    }

    fn view(&self, now: f64) -> View {
        /// Seconds for the way between two views; to a detail and back it is
        /// longer, so that the eye can follow.
        const WAY: f64 = 0.45;
        const LONG_WAY: f64 = 0.8;
        let (from, since) = self.camera;
        let near = matches!(self.look, Look::Near(..)) || from.shadow > 0.0;
        let way = if near { LONG_WAY } else { WAY };
        from.between(self.look.view(), smooth((now - since) / way))
    }

    /// Say this from now on, in English or German.
    pub fn caption(&mut self, english: &'static str, german: &'static str) {
        self.caption_with(english, german, "");
    }

    /// The same with smaller words below.
    pub fn caption_with(
        &mut self,
        english: &'static str,
        german: &'static str,
        below: &'static str,
    ) {
        let text = self.said(english, german);
        self.captions.push((self.now(), text, below));
    }

    pub fn said(&self, english: &'static str, german: &'static str) -> &'static str {
        match self.language {
            Language::German => german,
            _ => english,
        }
    }

    /// Film until this second of the film. `direct` acts before every frame.
    fn shoot(&mut self, until: f64, mut direct: impl FnMut(&mut App, f64)) {
        self.act(until, |app, _, now| direct(app, now));
    }

    /// The same for scenes with keys, a pointer or sounds.
    pub fn act(&mut self, until: f64, mut direct: impl FnMut(&mut App, &mut Props, f64)) {
        let last = (until * FPS).round() as u64;
        let place = Duration::from_secs_f64(self.now());
        if self.began.elapsed() > place + Duration::from_millis(50) {
            // The game has run without being filmed.
            self.began = Instant::now() - place;
        }
        while self.next < last {
            let now = self.now();
            let due = Duration::from_secs_f64(now);
            std::thread::sleep(due.saturating_sub(self.began.elapsed()));
            direct(&mut self.app, &mut self.props, now);
            self.app.draw();
            self.compose(now);
            let mut picture = self.copy_picture();
            // The next pictures make up for one that is a little late. Only when the
            // film falls behind by more than a frame, this one has to fill the time.
            let passed = (self.began.elapsed().as_secs_f64() * FPS) as u64;
            let left = last - self.next;
            picture.times = passed.saturating_sub(self.next).clamp(1, left);
            self.next += picture.times;
            self.repeated += picture.times - 1;
            self.frames.send(picture).expect("ffmpeg stopped");
        }
        // Keep the last picture for the next cut.
        let last = if self.look.is_words() {
            &self.film
        } else {
            &self.game
        };
        let before = texture(&self.gpu, [last.width(), last.height()]);
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_texture(last.as_image_copy(), before.as_image_copy(), last.size());
        self.gpu.queue.submit([encoder.finish()]);
        self.before_picture = ImageTexture::from_texture(&self.gpu, before);
    }

    /// Fetch the picture from the GPU. It draws while the program goes on with the
    /// next picture, but it may not fall behind by more than two.
    fn copy_picture(&mut self) -> Picture {
        let row = WIDTH * 4;
        let buffer = self.gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("picture of the film"),
            size: u64::from(row * HEIGHT),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let layout = wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row),
            rows_per_image: None,
        };
        let copy = wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout,
        };
        let mut encoder = self
            .gpu
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        encoder.copy_texture_to_buffer(self.film.as_image_copy(), copy, self.film.size());
        self.drawing
            .push_back(self.gpu.queue.submit([encoder.finish()]));
        let (done, copied) = std::sync::mpsc::channel();
        buffer
            .slice(..)
            .map_async(wgpu::MapMode::Read, move |result| {
                result.expect("the GPU copies the picture");
                // Nobody waits for it when the film has already failed.
                let _ = done.send(());
            });
        if self.drawing.len() > 2 {
            let oldest = self.drawing.pop_front().expect("three of them");
            let wait = wgpu::PollType::WaitForSubmissionIndex(oldest);
            self.gpu.device.poll(wait).expect("the GPU works");
        }
        Picture {
            buffer,
            copied,
            times: 1,
        }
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
        if self.look == Look::Card {
            self.card(&target, now);
            return;
        }
        let into = now - self.shot_start;
        let view = self.view(now);

        // A quiet stage around the screen that breathes with the beat.
        let pulse = (1.0 - (now / BEAT).fract() as f32).powi(3);
        let mut list = DrawList::new();
        list.gradient(0.0, 0.0, w, h, 0.0, SURFACE, BG, true);
        for (x, color) in [(-0.1, ACCENT), (0.55, ACCENT2)] {
            let alpha = 0.20 + 0.10 * pulse;
            list.soft_light(x * w, 0.45 * h, 0.6 * w, 0.9 * h, color.with_alpha(alpha));
        }
        let change = if self.shot_start > 0.0 {
            smooth(into / 0.42)
        } else {
            1.0
        };
        let radius = view.radius;
        let glow = ACCENT.with_alpha(0.55);
        let [gx, gy, gw, gh] = view.rect;
        list.glow_rrect(gx, gy, gw, gh, radius, glow, 0.6 + 0.4 * pulse);
        let leaving = 1.0 - 0.6 * change;
        if change < 1.0 && self.left_dark {
            let black = BG.with_alpha(leaving);
            list.rrect(gx - change * w, gy, gw, gh, radius, black);
        }
        self.paint
            .render(&mut self.text.atlas, &target, Some(BG), &list);

        let moved = |shift: f32, alpha: f32| ([gx + shift * w, gy, gw, gh], alpha);
        let mut pictures = Vec::new();
        if change < 1.0 && !self.left_dark {
            pictures.push((&self.before_picture, moved(-change, leaving)));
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
        if view.shadow > 0.0 {
            // The caption has to be read over whatever the game shows there.
            let shade = BG.with_alpha(view.shadow);
            // The soft edge of the lower part lies in the upper one or outside.
            list.vfade_up(0.0, 760.0, w, 135.0, shade, 0.0);
            list.rrect(-4.0, 893.0, w + 8.0, h - 889.0, 0.0, shade);
        }
        let dark = smooth((now - self.dark) / 0.12);
        if dark > 0.0 {
            list.rrect(gx, gy, gw, gh, radius, BG.with_alpha(dark));
        }
        if view.veil > 0.0 {
            let veil = BG.with_alpha(view.veil);
            list.rrect(-4.0, -4.0, w + 8.0, h + 8.0, 0.0, veil);
        }
        if let Some(([x, y], down)) = self.props.pointer {
            // It comes with its picture.
            let x = gx + (1.0 - change) * w + x * gw;
            draw_pointer(&mut list, x, gy + y * gh, down);
        }
        let opening = now < self.opening;
        self.draw_captions(&mut list, now, view.words, opening);
        self.draw_keys(&mut list, now, view.words);
        self.draw_lines(&mut list, into);
        if opening {
            let shown = smooth((now - 0.3) / 0.4) * (1.0 - smooth((now - 3.7) / 0.3));
            let font = FontSpec::body(27.0);
            let notice = self.said(MADE_WITH_AI.0, MADE_WITH_AI.1);
            let (width, _) = self.text.measure(notice, font, None);
            let x = ((w - width) / 2.0).round();
            self.write(&mut list, x, 1036.0, notice, font, TEXT.with_alpha(shown));
        }
        self.paint
            .render(&mut self.text.atlas, &target, None, &list);
    }

    fn write(
        &mut self,
        list: &mut DrawList,
        x: f32,
        y: f32,
        text: &str,
        font: FontSpec,
        color: Color,
    ) {
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        self.text
            .draw(device, queue, list, x, y, text, font, color, None);
    }

    fn draw_captions(&mut self, list: &mut DrawList, now: f64, words: f32, opening: bool) {
        for i in 0..self.captions.len() {
            let (start, text, below) = self.captions[i];
            let end = self.captions.get(i + 1).map_or(f64::INFINITY, |c| c.0);
            let shown = smooth((now - start - 0.12) / 0.3) * (1.0 - smooth((now - end) / 0.18));
            // They go before a picture that grows is below them.
            let words = words.powi(3);
            if shown <= 0.0 {
                continue;
            }
            // The notice about AI and smaller words need room below the caption.
            let base = if opening || !below.is_empty() {
                944.0
            } else {
                968.0
            };
            let base = base + 26.0 * (1.0 - shown);
            for (text, font, y, color) in [
                (text, FontSpec::heading(60.0), base, TEXT),
                (below, FontSpec::body(27.0), base + 88.0, ACCENT),
            ] {
                let (width, _) = self.text.measure(text, font, None);
                let middle = ((WIDTH as f32 - width) / 2.0).round();
                let x = self.margin.unwrap_or(middle);
                self.write(list, x, y, text, font, color.with_alpha(shown * words));
            }
        }
    }

    /// The keys that were pressed, at the right of the caption.
    fn draw_keys(&mut self, list: &mut DrawList, now: f64, words: f32) {
        /// They stay so long after the last press.
        const STAY: f64 = 1.3;
        const CAP: f32 = 68.0;
        const GAP: f32 = 12.0;
        let Some(keys) = self.props.keys.take() else {
            return;
        };
        let age = now - keys.pressed;
        let shown = words * (1.0 - smooth((age - STAY) / 0.3));
        if shown > 0.0 {
            // A press goes down, and its light fades.
            let light = (-age * 7.0).exp() as f32;
            let font = FontSpec::body(33.0);
            let mut right = WIDTH as f32 - 160.0;
            let start = list.items.len();
            let top = 948.0 + 5.0 * light;
            for cap in keys.caps.iter().rev() {
                let inner = match cap {
                    Cap::Name(name) => self.text.measure(name, font, None).0,
                    Cap::Icon(_) => 34.0,
                };
                let width = (inner + 40.0).max(CAP);
                let left = right - width;
                let glow = ACCENT.with_alpha(0.8 * light);
                list.glow_rrect(left, top, width, CAP, 14.0, glow, light);
                list.rrect(left, top + 6.0 - 5.0 * light, width, CAP, 14.0, BORDER);
                let face = SURFACE_SOFT.lerp(ACCENT, 0.55 * light);
                list.rrect(left, top, width, CAP, 14.0, face);
                let edge = BORDER.lerp(ACCENT, light);
                list.rrect_stroke(left, top, width, CAP, 14.0, 2.0, edge);
                let x = left + (width - inner) / 2.0;
                match cap {
                    Cap::Icon(name) => {
                        let rect = Rect::new(x, top + (CAP - inner) / 2.0, inner, inner);
                        draw_icon(list, name, rect, TEXT);
                    }
                    Cap::Name(name) => self.write(list, x, top + 12.0, name, font, TEXT),
                }
                right = left - GAP;
            }
            let font = FontSpec::body(27.0);
            let (width, _) = self.text.measure(keys.does, font, None);
            let x = WIDTH as f32 - 160.0 - width;
            self.write(list, x, 1031.0, keys.does, font, ACCENT);
            list.present_since(start, [0.0, 0.0], shown);
        }
        self.props.keys = Some(keys);
    }

    fn draw_lines(&mut self, list: &mut DrawList, into: f64) {
        for line in std::mem::take(&mut self.lines) {
            let shown = smooth((into - line.after) / 0.4);
            let font = if line.size > 50.0 {
                FontSpec::heading(line.size)
            } else {
                FontSpec::body(line.size)
            };
            let (left, y) = line.place;
            let x = left.unwrap_or_else(|| {
                let (width, _) = self.text.measure(&line.text, font, None);
                ((WIDTH as f32 - width) / 2.0).round()
            });
            let y = y + 30.0 * (1.0 - shown);
            self.write(list, x, y, &line.text, font, line.color.with_alpha(shown));
            self.lines.push(line);
        }
    }

    /// The last picture of a film: the name of the game, and more below it.
    pub fn end_card(&mut self, more: impl IntoIterator<Item = Line>) {
        self.cut(Look::Card);
        let left = Some(150.0);
        let line = |after, y, size, color, text: &str| Line {
            after,
            place: (left, y),
            size,
            color,
            text: text.into(),
        };
        self.lines = vec![
            line(0.0, 300.0, 190.0, TEXT, "Dracanto"),
            line(
                2.5,
                930.0,
                34.0,
                TEXT,
                self.said(MADE_WITH_AI.0, MADE_WITH_AI.1),
            ),
        ];
        self.lines.extend(more);
    }

    fn card(&mut self, target: &Target<'_>, now: f64) {
        let (w, h) = (WIDTH as f32, HEIGHT as f32);
        let into = now - self.shot_start;
        let mut list = DrawList::new();
        rsing_ui::background::draw_background(&mut list, w, h, now * 1000.0);
        rsing_ui::starlight::screen_decoration(&mut list, AppState::MainMenu, 1, w, h);
        self.draw_lines(&mut list, into);
        self.paint
            .render(&mut self.text.atlas, target, Some(BG), &list);
        if let Some(canti) = self.app.mascot.frame(w, h) {
            self.app.model_test.draw_ambient(&self.gpu, target, &canti);
        }
        // From the last game picture, and at the very end to black.
        let mut list = DrawList::new();
        let veil = 1.0 - smooth(into / 0.35) + smooth((now - self.dark) / 0.7);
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
        // Two, three and two pictures in rows, centered on the color between them.
        self.save(
            "themes.jpg",
            "scale=640:-1,tile=7x1,split=3[a][b][c];\
             [a]crop=1280:360:0:0,pad=1920:360:320:0:0x0E0C1C[top];\
             [b]crop=1920:360:1280:0[middle];\
             [c]crop=1280:360:3200:0,pad=1920:360:320:0:0x0E0C1C[bottom];\
             [top][middle][bottom]vstack=3",
            &pictures,
        );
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

    pub fn finish(self) -> u64 {
        let wait = self.gpu.device.poll(wgpu::PollType::Wait);
        wait.expect("the GPU works");
        drop(self.frames);
        self.writer.join().expect("write the film");
        CANVAS.set(None);
        SINGERS.set(None);
        self.repeated
    }
}

/// The arrow of the mouse, with its tip at this place.
fn draw_pointer(list: &mut DrawList, x: f32, y: f32, down: bool) {
    let size = if down { 40.0 } else { 46.0 };
    if down {
        list.circle_glow(x - 26.0, y - 26.0, 52.0, ACCENT.with_alpha(0.9), 1.0);
    }
    let at = |(a, b): (f32, f32), grow: f32| {
        // Around the middle of the arrow, so that the edge is even.
        let (cx, cy) = (0.26, 0.48);
        let a = cx + (a - cx) * grow;
        let b = cy + (b - cy) * grow;
        (x + a * size, y + b * size)
    };
    for (grow, color) in [(1.28, BG), (1.0, TEXT)] {
        let [tip, left, notch, right] =
            [(0.0, 0.0), (0.0, 1.0), (0.26, 0.76), (0.72, 0.72)].map(|corner| at(corner, grow));
        list.tri(tip, left, notch, color);
        list.tri(tip, notch, right, color);
    }
}

pub(super) fn song_ms(app: &App) -> f64 {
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

/// Which of the seven themes is on after so many seconds. The first two, known
/// from the shots before, stay for one beat and the others for two: that fills
/// six seconds, and the cut to the languages stays on its bar.
fn theme_at(seconds: f64) -> usize {
    let beats = (seconds / BEAT) as usize;
    if beats < 2 { beats } else { beats / 2 + 1 }.min(6)
}

#[test]
fn seven_themes_fill_three_bars_on_the_beat() {
    let shown: Vec<_> = (0..12)
        .map(|beat| theme_at(f64::from(beat) * BEAT))
        .collect();
    assert_eq!(shown, [0, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6]);
    assert_eq!(theme_at(6.01), 6);
}

#[test]
#[ignore = "films for several minutes; run promo/make_film.sh"]
fn the_game_films_itself() {
    let library = std::env::var("RSING_FILM_LIBRARY").expect("RSING_FILM_LIBRARY");
    let output = std::env::var("RSING_FILM_OUTPUT").expect("RSING_FILM_OUTPUT");
    sing_with(voice);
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
    film.go(Look::Full);
    film.shoot(28.0, |_, _| {});
    eprintln!("song at 28 s: {:.0} ms", song_ms(&film.app));
    // In the middle of the next line, not between two.
    film.wait(|app| song_ms(app) >= 29_600.0);
    film.still("gameplay.jpg");
    film.app.leave_song();

    // 28-36: the chorus for six.
    sing(&mut film, &NAMES, &LEVELS, 28.0);
    film.cut(Look::Framed);
    film.caption(
        "Up to six singers at once.",
        "Bis zu sechs singen gleichzeitig.",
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
    // The text beside this picture in the READMEs says how many sang.
    film.still("results.jpg");

    // 40-44: other ways to play.
    let app = &mut film.app;
    let roster = NAMES.map(String::from);
    let mut challenge =
        rsing_ui::challenge::Challenge::new(roster.to_vec(), 15, 0).expect("a Challenge");
    let songs = app.game.library.len();
    for (round, scores) in [[8_120, 7_340], [6_910, 9_050], [7_770, 7_410]]
        .into_iter()
        .enumerate()
    {
        let pool: Vec<usize> = (round..songs).collect();
        assert!(challenge.draw_song(&pool, 0.0));
        let verdict = rsing_ui::rules::Verdict::of_scores(Default::default(), &scores);
        challenge.record(round, verdict).unwrap();
    }
    challenge.draw_song(&(4..songs).collect::<Vec<_>>(), 0.3);
    app.contest.game = Some(challenge.into());
    app.game.state = AppState::ChallengeRound;
    film.wait_ms(900);
    film.cut(Look::Framed);
    film.caption("Challenge your friends.", "Fordere deine Freunde heraus.");
    film.shoot(41.0, |_, _| {});
    film.app.game.state = AppState::ChallengeTable;
    film.shoot(42.0, |_, _| {});
    film.app.contest.game = None;
    film.app.medley.enabled = true;
    film.app.medley.queue = (0..5).collect();
    film.app.game.state = AppState::Medley;
    film.wait_ms(500);
    film.cut(Look::Framed);
    film.caption("Mix a medley.", "Mix dir ein Medley.");
    film.shoot(44.0, keys(&[(42.75, ArrowDown), (43.25, ArrowRight)]));

    // 44-52: the themes, then languages on every beat.
    film.app.medley.enabled = false;
    film.app.game.state = AppState::MainMenu;
    film.wait_ms(900);
    film.cut(Look::Framed);
    film.caption(
        "Seven themes. Seven outfits.",
        "Sieben Themes. Sieben Outfits.",
    );
    let themes = [
        "starlight",
        "aurora",
        "afterglow",
        "midnight",
        "warm_sand",
        "sage",
        "retro_blue",
    ];
    film.shoot(50.0, |app, now| {
        app.settings.theme = themes[theme_at(now - 44.0)].into();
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
    let version = rsing_ui::VERSION.trim_start_matches('v');
    let version = version.strip_suffix(".0").unwrap_or(version);
    let said = film.said("Karaoke with a dragon.", "Karaoke mit Drache.");
    let free = film.said("Free and open source", "Kostenlos und quelloffen");
    let line = |after, y, size, color, text: String| Line {
        after,
        place: (Some(150.0), y),
        size,
        color,
        text,
    };
    film.end_card([
        line(0.5, 545.0, 66.0, ACCENT, said.into()),
        line(1.5, 680.0, 44.0, TEXT, format!("Version {version}")),
        line(1.5, 742.0, 44.0, TEXT, free.into()),
        line(1.5, 804.0, 44.0, TEXT, "macOS · Windows · Linux".into()),
    ]);
    film.dark = 60.2;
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
