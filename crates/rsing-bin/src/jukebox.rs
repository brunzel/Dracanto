//! Playback without singing: the songs of the group play one after another in
//! random order, from beginning to end. Only the video, or the cover, and the
//! name of the song are on the screen.
use super::song_select::{Pen, SongSelectCardLayer};
use super::*;
use rsing_library::{ShuffleTime, SongIndexEntry};
use rsing_render::{ImageDraw, SURFACE, TEXT, TEXT_DIM};

/// How long the name stays over a video after the song has begun or somebody
/// has moved the mouse.
const NAME_MS: f64 = 6_000.0;
const FADE_MS: f64 = 500.0;

#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Jukebox {
    on: bool,
    song: Option<usize>,
    /// Since the song has begun or somebody did something.
    rested_ms: f64,
}

impl Jukebox {
    pub fn on(&self) -> bool {
        self.on
    }

    pub fn wake(&mut self) {
        self.rested_ms = 0.0;
    }

    /// Visibility of the keys, and of the name over a video.
    fn awake(&self) -> f32 {
        ((NAME_MS + FADE_MS - self.rested_ms) / FADE_MS).clamp(0.0, 1.0) as f32
    }

    fn advance(&mut self, song: Option<usize>, dt_ms: f64) {
        self.rested_ms += dt_ms;
        if self.song != song {
            self.song = song;
            self.wake();
        }
    }

    /// Until when the selected song plays.
    pub fn time(&self, setting: ShuffleTime) -> ShuffleTime {
        if self.on {
            ShuffleTime::SongEnd
        } else {
            setting
        }
    }
}

impl App {
    /// F7 in the song selection. The selected song is the first one.
    pub(super) fn start_jukebox(&mut self) {
        let song = self.song_select.selected(&self.game.library);
        let alone = !self.medley.enabled && !self.song_select.challenge_only;
        if self.game.state != AppState::SongSelect || !alone || song.is_none() {
            return;
        }
        self.browsing.held.stop();
        self.shuffle.touch();
        self.jukebox = Jukebox {
            on: true,
            song,
            rested_ms: 0.0,
        };
        self.song_preview.begin_again();
    }

    /// Playback has its own few keys. All others only show the name again.
    pub(super) fn jukebox_key(&mut self, key: KeyCode) -> bool {
        if !self.jukebox.on {
            return false;
        }
        self.jukebox.wake();
        match key {
            KeyCode::Escape | KeyCode::F7 => self.jukebox = Jukebox::default(),
            KeyCode::Tab | KeyCode::ArrowRight => self.next_jukebox_song(),
            KeyCode::Enter | KeyCode::NumpadEnter => {
                self.jukebox = Jukebox::default();
                self.choose_song();
            }
            _ => {}
        }
        true
    }

    /// Called in every frame of the song selection.
    pub(super) fn update_jukebox(&mut self, dt_ms: f64) {
        if self.jukebox.on {
            let song = self.song_select.selected(&self.game.library);
            self.jukebox.on = song.is_some();
            self.jukebox.advance(song, dt_ms);
        }
    }

    /// A group with one song plays it again.
    pub(super) fn next_jukebox_song(&mut self) {
        if self.song_select.visible_indices().len() < 2 {
            self.jukebox.wake();
            self.song_preview.begin_again();
        } else {
            self.random_song();
        }
    }
}

/// The name of the song, its cover without a video, and the keys. `video` is the
/// visibility of the video.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw<'a>(
    jukebox: &Jukebox,
    song: &SongIndexEntry,
    video: f32,
    covers: &'a covers::Covers,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Vec<SongSelectCardLayer<'a>> {
    let s = rsing_ui::viewport_scale(w, h);
    let mut pen = Pen::new(gpu, text, list, hits, w, h);
    let awake = jukebox.awake();
    let name = awake.max(1.0 - video);
    let start = pen.list.items.len();
    // Readable over every video.
    let title_font = FontSpec::heading(38.0 * s);
    let artist_font = FontSpec::body(23.0 * s);
    let max_w = w * 0.8;
    let (title, title_font) = pen.fit(&song.title, title_font, max_w, 0.65);
    let (artist, artist_font) = pen.fit(&song.artist, artist_font, max_w, 0.65);
    let (title_w, artist_w) = (
        pen.width(&title, title_font),
        pen.width(&artist, artist_font),
    );
    let panel_w = title_w.max(artist_w) + 72.0 * s;
    let panel = Rect::new((w - panel_w) / 2.0, h * 0.735, panel_w, 104.0 * s);
    let radius = 18.0 * s;
    let shade = SURFACE.with_alpha(0.86 * video);
    pen.list
        .rrect(panel.x, panel.y, panel.w, panel.h, radius, shade);
    let (x, y) = ((w - title_w) / 2.0, panel.y + 38.0 * s);
    pen.line(&title, x, y, title_font, TEXT, title_w + 0.5);
    let (x, y) = ((w - artist_w) / 2.0, panel.y + 78.0 * s);
    pen.line(&artist, x, y, artist_font, TEXT_DIM, artist_w + 0.5);
    pen.list.present_since(start, [0.0; 2], name);
    draw_keys(&mut pen, awake);

    let picture = song.cover.as_deref().and_then(|path| {
        covers.want([path]);
        covers.get(path)
    });
    let size = h * 0.52;
    let image = picture.map(|(texture, alpha)| ImageDraw {
        texture,
        rect: [(w - size) / 2.0, h * 0.12, size, size],
        radius: 14.0 * s,
        alpha: alpha * (1.0 - video),
    });
    let layer = |image| SongSelectCardLayer {
        image: Some(image),
        chrome: DrawList::new(),
    };
    image.map(layer).into_iter().collect()
}

fn draw_keys(pen: &mut Pen, alpha: f32) {
    if alpha <= 0.0 {
        return;
    }
    let (w, h, s) = (pen.w, pen.h, pen.scale);
    let start = pen.list.items.len();
    let keys = [
        ("Tab", "Random song", Command::Random),
        ("Enter", "Sing", Command::Confirm),
        ("Esc", "Back", Command::Back),
    ]
    .map(|(key, words, command)| (pad::caption(key, tr(words)), command));
    let font = FontSpec::body(17.0 * s);
    let (pad_x, gap, height) = (18.0 * s, 12.0 * s, 36.0 * s);
    let widths = keys
        .each_ref()
        .map(|(key, _)| pen.width(key, font) + 2.0 * pad_x);
    let mut x = (w - widths.iter().sum::<f32>() - gap * 2.0) / 2.0;
    for ((key, command), width) in keys.iter().zip(widths) {
        let rect = Rect::new(x, h * 0.925 - height / 2.0, width, height);
        pen.pill(
            rect,
            SURFACE.with_alpha(0.86),
            None,
            Action::Command(*command),
        );
        let text_w = width - 2.0 * pad_x;
        pen.line(key, x + pad_x, h * 0.925, font, TEXT_DIM, text_w + 0.5);
        x += width + gap;
    }
    pen.list.present_since(start, [0.0; 2], alpha);
}

/// For the exported scenes.
#[cfg(test)]
pub(super) fn playing(awake: bool) -> Jukebox {
    Jukebox {
        on: true,
        song: None,
        rested_ms: if awake { 0.0 } else { 60_000.0 },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(title: &str) -> SongIndexEntry {
        SongIndexEntry {
            medley: None,
            title: title.into(),
            lyrics: Default::default(),
            artist: "Band".into(),
            txt_path: format!("{title}.txt").into(),
            folder: ".".into(),
            metadata: Default::default(),
            category: "Pop".into(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: rsing_library::SongFacts {
                key: title.into(),
                ..Default::default()
            },
        }
    }

    fn app(songs: usize) -> App {
        let titles = (0..songs).map(|i| song(&format!("Song {i:02}")));
        let mut app = App::from_library(
            titles.collect(),
            rsing_library::Settings::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent")),
        );
        app.game.confirm_players(vec!["Ann".into()]);
        app.update_song_select(16.0);
        app
    }

    fn chosen(app: &App) -> usize {
        app.song_select.selected(&app.game.library).unwrap()
    }

    /// Nothing can be heard here, so every song is left after 8 seconds.
    fn wait(app: &mut App, seconds: usize) {
        for _ in 0..seconds * 10 {
            app.update_song_select(100.0);
        }
    }

    #[test]
    fn f7_plays_every_song_of_the_group_once_from_its_beginning() {
        let mut app = app(5);
        assert!(!app.preview_wish().from_start);
        app.settings.singing.song_volume = 40;
        app.settings.preview_volume = 0;
        app.settings.preview_video = false;
        let first = chosen(&app);
        app.key_down(KeyCode::F7, None);
        assert!(app.jukebox.on());
        assert_eq!(chosen(&app), first, "it begins with the selected song");
        let wish = app.preview_wish();
        assert!(wish.from_start && wish.video);
        assert_eq!(wish.volume, 0.4, "as loud as a song that is sung");
        let mut heard = vec![first];
        for _ in 0..4 {
            wait(&mut app, 9);
            heard.push(chosen(&app));
        }
        heard.sort_unstable();
        heard.dedup();
        assert_eq!(heard.len(), 5);
        assert!(app.jukebox.on());
        app.key_down(KeyCode::F7, None);
        assert!(!app.jukebox.on() && app.game.state == AppState::SongSelect);
        let last = chosen(&app);
        wait(&mut app, 30);
        assert_eq!(chosen(&app), last, "nothing goes on by itself any more");
    }

    #[test]
    fn playback_has_its_own_keys() {
        let mut app = app(5);
        app.key_down(KeyCode::F7, None);
        let first = chosen(&app);
        // Neither the search nor a list opens, and held arrows do not browse.
        for (key, typed) in [
            (KeyCode::KeyA, Some('a')),
            (KeyCode::F8, None),
            (KeyCode::F5, None),
            (KeyCode::ArrowLeft, None),
        ] {
            app.key_down(key, typed);
            app.hold_key(key);
        }
        wait(&mut app, 2);
        assert_eq!(chosen(&app), first);
        assert!(app.song_select.filter.is_empty() && !app.panel_open());
        app.key_down(KeyCode::Tab, None);
        let second = chosen(&app);
        assert_ne!(second, first);
        app.key_down(KeyCode::Escape, None);
        assert!(!app.jukebox.on() && app.game.state == AppState::SongSelect);
        assert_eq!(chosen(&app), second);
        app.key_down(KeyCode::F7, None);
        app.key_down(KeyCode::Enter, None);
        assert!(!app.jukebox.on() && app.game.state != AppState::SongSelect);
        assert_eq!(app.game.selected_song().map(|song| &*song.title), {
            Some(&*app.game.library[second].title)
        });
    }

    #[test]
    fn playback_needs_a_song_and_no_medley() {
        let mut none = app(0);
        none.key_down(KeyCode::F7, None);
        assert!(!none.jukebox.on());
        let mut app = app(3);
        app.medley.enabled = true;
        app.start_jukebox();
        assert!(!app.jukebox.on());
        app.medley.enabled = false;
        app.start_jukebox();
        // Another screen ends it.
        app.game.state = AppState::MainMenu;
        app.update_song_select(16.0);
        assert!(!app.jukebox.on());
    }

    #[test]
    fn the_name_goes_and_comes_back() {
        let mut jukebox = playing(true);
        jukebox.advance(None, NAME_MS);
        assert_eq!(jukebox.awake(), 1.0);
        jukebox.advance(None, FADE_MS);
        assert_eq!(jukebox.awake(), 0.0);
        jukebox.advance(Some(1), 16.0);
        assert_eq!(jukebox.awake(), 1.0, "another song");
        jukebox.advance(Some(1), NAME_MS + FADE_MS);
        jukebox.wake();
        assert_eq!(jukebox.awake(), 1.0);
    }
}
