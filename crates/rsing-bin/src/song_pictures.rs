//! Cover and backdrop of the song that is sung, and what fills the stage behind
//! the singers: animated background, still picture, or video.
use super::*;
use rsing_library::SongIndexEntry;
use rsing_render::backdrop::{backdrop, load_song_picture};
use rsing_render::image::ImageData;
use rsing_render::{ImageDraw, ImageRenderer, ImageTexture};
use rsing_ui::backdrop::{rect, shade, Fade};
use song_video::Layer;

const COVER_SIZE: u32 = 512;

/// Decoded and scaled to what the screen needs.
#[derive(Default)]
pub(crate) struct Pictures {
    cover: Option<ImageData>,
    backdrop: Option<ImageData>,
}

/// Slow for large files: only for worker threads. No file may take the thread
/// down, because it also reads the charts of all later songs.
pub(crate) fn load(entry: &SongIndexEntry) -> Pictures {
    let read = |path: &Option<PathBuf>| path.as_deref().and_then(load_song_picture);
    let pictures = || Pictures::new(read(&entry.cover), read(&entry.background));
    std::panic::catch_unwind(pictures).unwrap_or_default()
}

impl Pictures {
    /// The backdrop is the song's background, and its cover if there is none.
    pub(crate) fn new(cover: Option<ImageData>, background: Option<ImageData>) -> Self {
        let background = background.map(|picture| backdrop(picture, true));
        Self {
            backdrop: background.or_else(|| cover.clone().map(|cover| backdrop(cover, false))),
            cover: cover.map(|cover| rsing_render::to_square(cover, COVER_SIZE)),
        }
    }
}

struct Still {
    texture: ImageTexture,
    size: [u32; 2],
}

#[derive(Default)]
pub(crate) struct SongPictures {
    /// Whose pictures these are.
    song: Option<PathBuf>,
    /// They are still being read.
    expected: bool,
    fresh: Option<Pictures>,
    cover: Option<ImageTexture>,
    still: Option<Still>,
    still_fade: Fade,
    /// Last picture of the video. It fades away when the video ends early.
    video: Option<Layer>,
    video_fade: Fade,
    /// The song had a picture. The shade that the scene lays over it stays, so
    /// the brightness does not jump when a video is over.
    had_video: bool,
    /// Size and shape of the video. The screens set it in every frame.
    pub(crate) look: stage_settings::VideoLook,
    /// The look of the last picture. It keeps it while it fades away.
    drawn: stage_settings::VideoLook,
}

/// Everything that draws a layer behind the singers.
pub(crate) struct Layers<'a> {
    pub renderer: &'a mut Renderer,
    pub images: Option<&'a mut ImageRenderer>,
    pub videos: Option<&'a mut VideoRenderer>,
    pub text: &'a mut TextRenderer,
    pub target: &'a Target<'a>,
}

impl SongPictures {
    /// Pictures of `entry` are on their way. Those of another song disappear;
    /// a song that is started again keeps its own.
    pub(crate) fn expect(&mut self, entry: &SongIndexEntry) {
        if self.song.as_deref() != Some(&*entry.txt_path) {
            *self = Self {
                song: Some(entry.txt_path.clone()),
                expected: entry.cover.is_some() || entry.background.is_some(),
                ..Default::default()
            };
        }
    }

    pub(crate) fn accept(&mut self, pictures: Pictures) {
        self.fresh = Some(pictures);
        self.expected = false;
    }

    /// Free everything after the song.
    pub(crate) fn clear(&mut self) {
        if self.song.is_some() {
            *self = Self::default();
        }
    }

    fn upload(&mut self, gpu: &Gpu) {
        if let Some(pictures) = self.fresh.take() {
            self.cover = pictures
                .cover
                .map(|cover| ImageTexture::from_rgba8(gpu, &cover));
            self.still = pictures.backdrop.map(|backdrop| Still {
                texture: ImageTexture::from_rgba8(gpu, &backdrop),
                size: [backdrop.width, backdrop.height],
            });
        }
    }

    pub(crate) fn has_cover(&self) -> bool {
        self.cover.is_some()
    }

    /// The cover as an image of the given place and visibility.
    pub(crate) fn cover(&self, place: Rect, radius: f32, alpha: f32) -> Option<ImageDraw<'_>> {
        let texture = self.cover.as_ref().filter(|_| alpha > 0.0)?;
        Some(ImageDraw {
            texture,
            rect: [place.x, place.y, place.w, place.h],
            radius,
            alpha,
        })
    }

    /// Fill the stage with the video, or with the still picture while there is
    /// none. False if only the animated background is there, which the screens
    /// draw themselves.
    pub(crate) fn draw_behind(
        &mut self,
        video: Option<Layer>,
        dt_ms: f64,
        time_ms: f64,
        layers: Layers<'_>,
    ) -> bool {
        let Layers {
            renderer,
            images,
            mut videos,
            text,
            target,
        } = layers;
        self.upload(renderer.gpu());
        self.video_fade.advance(dt_ms, video.is_some());
        self.still_fade.advance(dt_ms, self.still.is_some());
        self.had_video |= video.is_some();
        if video.is_some() {
            self.drawn = self.look;
        }
        if video.is_some() || self.video_fade.alpha() == 0.0 {
            self.video = video;
        }
        // A video that is over fades by itself.
        let video_alpha = self
            .video
            .as_ref()
            .map_or(0.0, |video| video.alpha * self.video_fade.alpha());
        let (w, h) = (target.width as f32, target.height as f32);
        let full = [0.0, 0.0, w, h];
        if let (Some(Layer { frame, .. }), Some(videos)) = (&self.video, videos.as_mut()) {
            if video_alpha == 1.0 && self.drawn == Default::default() {
                // Fills the screen, keeps the proportions and crops the rest.
                videos.draw_cover(renderer.gpu(), target, BG, frame, full);
                return true;
            }
        }
        if !self.had_video && self.still.is_none() && !self.expected {
            return false;
        }
        let mut base = DrawList::new();
        rsing_ui::background::draw_background(&mut base, w, h, time_ms);
        // The scene adds its own light above a picture.
        base.items
            .retain(|i| i.params[0] != rsing_render::draw::KIND_SOFT_BEAM);
        renderer.render(&mut text.atlas, target, Some(BG), &base);
        if let Some((still, images)) = self.still.as_ref().zip(images) {
            let alpha = self.still_fade.alpha();
            let policy = rsing_ui::motion::policy();
            let picture = ImageDraw {
                texture: &still.texture,
                rect: rect(still.size, w, h, time_ms, policy),
                radius: 0.0,
                alpha,
            };
            images.draw(target, None, &[picture]);
            let mut dark = DrawList::new();
            shade(&mut dark, alpha, w, h);
            renderer.render(&mut text.atlas, target, None, &dark);
        }
        if let (Some(Layer { frame, .. }), Some(videos)) = (&self.video, videos) {
            let (gpu, place, fit) = (renderer.gpu(), self.drawn.place(w, h), self.drawn.fit);
            videos.draw_fitted(gpu, target, frame, place, fit, video_alpha);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_render::{offscreen_target, readback_rgba8, BUILTIN_THEME_NAMES, ON_SCRIM};

    const SIZE: (u32, u32) = (1_280, 720);

    struct Stage {
        renderer: Renderer,
        images: ImageRenderer,
        videos: VideoRenderer,
        text: TextRenderer,
        texture: wgpu::Texture,
        view: wgpu::TextureView,
    }

    impl Stage {
        fn new() -> Option<Self> {
            let handles = |gpu: &Gpu| Gpu {
                instance: gpu.instance.clone(),
                adapter: gpu.adapter.clone(),
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
            };
            let Some(gpu) = create_gpu() else {
                eprintln!("no GPU adapter - skipping");
                return None;
            };
            let (texture, view) = offscreen_target(&gpu.device, SIZE.0, SIZE.1);
            Some(Self {
                images: ImageRenderer::new(handles(&gpu)),
                videos: VideoRenderer::new(&gpu),
                renderer: Renderer::new(gpu),
                text: TextRenderer::new(),
                texture,
                view,
            })
        }

        fn draw(
            &mut self,
            pictures: &mut SongPictures,
            video: Option<Layer>,
            dt_ms: f64,
            list: impl FnOnce(&mut TextRenderer, &Gpu, bool) -> DrawList,
        ) -> (bool, Vec<u8>) {
            let target = Target {
                view: &self.view,
                width: SIZE.0,
                height: SIZE.1,
            };
            let layers = Layers {
                renderer: &mut self.renderer,
                images: Some(&mut self.images),
                videos: Some(&mut self.videos),
                text: &mut self.text,
                target: &target,
            };
            let covered = pictures.draw_behind(video, dt_ms, 0.0, layers);
            let list = list(&mut self.text, self.renderer.gpu(), covered);
            let clear = (!covered).then_some(BG);
            self.renderer
                .render(&mut self.text.atlas, &target, clear, &list);
            let gpu = self.renderer.gpu();
            (covered, readback_rgba8(gpu, &self.texture, SIZE.0, SIZE.1))
        }
    }

    fn white(w: u32, h: u32) -> ImageData {
        ImageData {
            width: w,
            height: h,
            rgba: vec![255; (w * h * 4) as usize],
        }
    }

    fn song() -> SongPictures {
        SongPictures {
            song: Some("song.txt".into()),
            ..Default::default()
        }
    }

    fn pixel(rgba: &[u8], x: u32, y: u32) -> [f32; 3] {
        let i = ((y * SIZE.0 + x) * 4) as usize;
        [0, 1, 2].map(|c| f32::from(rgba[i + c]) / 255.0)
    }

    fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
        let light = |color: [f32; 3]| {
            let [r, g, b] = color.map(|c| {
                if c <= 0.039_28 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05
        };
        light(a).max(light(b)) / light(a).min(light(b))
    }

    #[test]
    fn title_words_and_times_stay_readable_over_a_white_picture() {
        let Some(mut stage) = Stage::new() else {
            return;
        };
        let catalog = rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/none"));
        let chart = rsing_format::parse_song(
            "#TITLE:Snow\n#ARTIST:White\n#BPM:120\n#AUDIO:a.wav\n: 0 4 0 la\n- 8\nE\n",
        );
        for theme in BUILTIN_THEME_NAMES {
            rsing_render::set_active_palette(catalog.palette_for(theme, "gameplay"));
            let [r, g, b, _] = ON_SCRIM.resolved().0;
            for (cover, background) in [
                (Some(white(500, 500)), None),
                (None, Some(white(1_600, 900))),
            ] {
                let sharp = background.is_some();
                let mut pictures = song();
                pictures.accept(Pictures::new(cover, background));
                pictures.still_fade.advance(100.0, true);
                for _ in 0..8 {
                    pictures.still_fade.advance(100.0, true);
                }
                let (_, rgba) = stage.draw(&mut pictures, None, 0.0, |text, gpu, covered| {
                    assert!(covered);
                    let voices = rsing_ui::SongVoice::all(&chart);
                    let view = rsing_ui::gameplay::GameplayView {
                        names: &["Sam".into()],
                        scores: &[0],
                        attainable: &[10_000],
                        samples: &[Vec::new()],
                        note_hits: &[Vec::new()],
                        has_video: covered,
                        ..rsing_ui::gameplay::GameplayView::new(&voices)
                    };
                    let mut list = DrawList::new();
                    let show = &mut rsing_ui::show::Show::default();
                    let (w, h) = (SIZE.0 as f32, SIZE.1 as f32);
                    rsing_ui::gameplay::draw_gameplay(text, gpu, &mut list, 0.0, &view, show, w, h);
                    list
                });
                // Beside the title, the artist, the words and the time.
                for (what, x, y, least) in [
                    ("title", 300, 34, 4.5),
                    ("artist", 300, 58, 4.0),
                    ("words", 600, 555, 4.5),
                    ("time", 300, 698, 4.5),
                ] {
                    let ratio = contrast(pixel(&rgba, x, y), [r, g, b]);
                    assert!(ratio >= least, "{theme}, sharp {sharp}: {what} {ratio}");
                }
            }
        }
        rsing_render::set_active_palette(catalog.palette_for("starlight", "gameplay"));
    }

    #[test]
    fn a_video_fades_in_over_the_picture_and_back_when_it_ends() {
        let Some(mut stage) = Stage::new() else {
            return;
        };
        let frame = Arc::new(rsing_video::VideoFrame {
            width: 64,
            height: 36,
            nv12: true,
            // Bright red.
            planes: vec![vec![126; 64 * 36], [90, 230].repeat(32 * 18)],
            ..Default::default()
        });
        let red = |rgba: &[u8]| {
            let [r, g, _] = pixel(rgba, 640, 200);
            r - g
        };
        let mut pictures = song();
        let nothing = |_: &mut TextRenderer, _: &Gpu, _: bool| DrawList::new();
        assert!(!stage.draw(&mut pictures, None, 100.0, nothing).0);
        pictures.accept(Pictures::new(None, Some(white(1_300, 730))));
        let mut shown = Vec::new();
        for step in 0..30 {
            let playing = (8..18).contains(&step).then(|| Layer {
                frame: frame.clone(),
                alpha: 1.0,
            });
            let (covered, rgba) = stage.draw(&mut pictures, playing, 100.0, nothing);
            assert!(covered);
            shown.push(red(&rgba));
        }
        assert!(shown[7] < 0.05, "only the still picture");
        assert!(shown[8] < 0.1 && shown[17] > 0.4, "{shown:?}");
        assert!(shown[18] > 0.3, "the last picture stays while it fades");
        assert!(shown[29] < 0.05);
        let steps = shown.windows(2).map(|s| (s[1] - s[0]).abs());
        assert!(steps.fold(0.0, f32::max) < shown[17] * 0.4, "{shown:?}");
        assert!(pictures.video.is_none(), "no picture of the video is kept");
    }

    #[test]
    fn half_a_video_leaves_the_background_around_it() {
        let Some(mut stage) = Stage::new() else {
            return;
        };
        let frame = Arc::new(rsing_video::VideoFrame {
            width: 64,
            height: 36,
            nv12: true,
            planes: vec![vec![126; 64 * 36], [90, 230].repeat(32 * 18)],
            ..Default::default()
        });
        let mut pictures = song();
        let nothing = |_: &mut TextRenderer, _: &Gpu, _: bool| DrawList::new();
        let mut red = |half: bool| {
            pictures.look = stage_settings::VideoLook {
                half,
                ..Default::default()
            };
            let playing = || {
                Some(Layer {
                    frame: frame.clone(),
                    alpha: 1.0,
                })
            };
            stage.draw(&mut pictures, playing(), 10_000.0, nothing);
            let (covered, rgba) = stage.draw(&mut pictures, playing(), 10_000.0, nothing);
            assert!(covered);
            [(640, 360), (100, 360)].map(|(x, y)| {
                let [r, g, _] = pixel(&rgba, x, y);
                eprintln!("{x} {r} {g}");
                r - g > 0.15
            })
        };
        assert_eq!(red(false), [true, true]);
        assert_eq!(red(true), [true, false]);
    }

    #[test]
    fn a_picture_that_fades_away_keeps_its_place() {
        let Some(mut stage) = Stage::new() else {
            return;
        };
        let frame = Arc::new(rsing_video::VideoFrame {
            width: 64,
            height: 36,
            nv12: true,
            planes: vec![vec![126; 64 * 36], [90, 230].repeat(32 * 18)],
            ..Default::default()
        });
        let mut pictures = song();
        let nothing = |_: &mut TextRenderer, _: &Gpu, _: bool| DrawList::new();
        for _ in 0..8 {
            let camera = Layer {
                frame: frame.clone(),
                alpha: 1.0,
            };
            stage.draw(&mut pictures, Some(camera), 100.0, nothing);
        }
        // Without the camera the settings of the video count again.
        pictures.look.half = true;
        let (_, rgba) = stage.draw(&mut pictures, None, 10.0, nothing);
        let [r, g, _] = pixel(&rgba, 100, 360);
        assert!(r - g > 0.15, "{r} {g}");
    }

    #[test]
    fn a_new_song_drops_the_pictures_and_a_restart_keeps_them() {
        let chart = "#TITLE:A\n#ARTIST:B\n#BPM:120\n#AUDIO:a.wav\n: 0 4 0 la\nE\n";
        let app = crate::tests::app_with(&rsing_format::parse_song(chart));
        let mut entry = app.game.library[0].clone();
        entry.cover = Some("cover.png".into());
        let mut pictures = SongPictures::default();
        pictures.expect(&entry);
        assert!(pictures.expected);
        pictures.accept(Pictures::new(Some(white(8, 8)), None));
        pictures.expect(&entry);
        assert!(!pictures.expected && pictures.fresh.is_some());
        entry.txt_path = "other.txt".into();
        pictures.expect(&entry);
        assert!(pictures.expected && pictures.fresh.is_none());
        pictures.clear();
        assert!(pictures.song.is_none());
    }

    #[test]
    fn the_background_goes_before_the_cover_and_a_damaged_file_is_no_picture() {
        let folder = std::env::temp_dir().join(format!("rsing-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let write = |name: &str, w: u32, h: u32| {
            let path = folder.join(name);
            rsing_render::save_rgba8_png(&path, w, h, &white(w, h).rgba).unwrap();
            path
        };
        let chart = "#TITLE:A\n#ARTIST:B\n#BPM:120\n#AUDIO:a.wav\n: 0 4 0 la\nE\n";
        let app = crate::tests::app_with(&rsing_format::parse_song(chart));
        let mut entry = app.game.library[0].clone();
        entry.cover = Some(write("cover.png", 300, 300));
        entry.background = Some(write("background.png", 1_400, 800));
        let pictures = load(&entry);
        let cover = pictures.cover.unwrap();
        assert_eq!((cover.width, cover.height), (COVER_SIZE, COVER_SIZE));
        assert_eq!(pictures.backdrop.unwrap().width, 1_400);

        let damaged = folder.join("damaged.png");
        std::fs::write(&damaged, b"no picture").unwrap();
        entry.background = Some(damaged);
        let blurred = load(&entry).backdrop.expect("the cover stands in");
        assert!(blurred.width < 1_000);
        entry.cover = None;
        let pictures = load(&entry);
        assert!(pictures.cover.is_none() && pictures.backdrop.is_none());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
