//! The video of `V` in the whole program. The videos are written here as well, so
//! nothing depends on a codec: ten pictures per second, each brighter than the
//! one before it.

use super::playing::{ready, Studio, ALT, CTRL, SHIFT};
use super::*;
use crate::song_video::Slot;

/// The lines begin at 0, 1000 and 9000 ms.
const LONG: &str = "#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:300\n#GAP:0\n\
    #AUDIO:a.wav\n#VIDEO:a.mp4\n#VIDEOGAP:0.5\n: 0 4 0 Drag\n: 4 4 2 on\n- 16\n\
    : 20 4 0 Fills\n: 26 4 2  the\n- 44\n: 180 6 7 End\nE\n";
const PICTURE_MS: f64 = 100.0;

/// A video without any compression. FFmpeg looks at the content, not at the name.
fn video(seconds: usize) -> Vec<u8> {
    let mut file = b"YUV4MPEG2 W32 H18 F10:1 Ip A1:1 C420jpeg\n".to_vec();
    for picture in 0..10 * seconds {
        file.extend(b"FRAME\n");
        file.extend([60 + (picture % 180) as u8; 32 * 18]);
        file.extend([128; 2 * 16 * 9]);
    }
    file
}

/// Twelve seconds of song with so much video, or with a file that is none.
fn with_video(file: Option<Vec<u8>>) -> Studio {
    let mut studio = playing::studio_with(LONG, 12_000);
    if let Some(file) = file {
        fs::write(studio.chart("one").with_file_name("a.mp4"), file).unwrap();
    }
    studio.get_ready();
    studio
}

impl Studio {
    fn film(&self) -> &Film {
        &self.session().film
    }

    /// The place of the visible picture in the video.
    fn picture(&self) -> Option<f64> {
        self.film().layer().map(|layer| layer.frame.ts_ms)
    }

    /// The place that belongs to the song now.
    fn wanted(&self) -> f64 {
        let editor = self.editor();
        editor.playing().unwrap().at_ms() + 1000.0 * editor.doc().video_gap()
    }

    fn in_place(&self) -> bool {
        let wanted = self.wanted();
        let near = |ms: f64| (ms - wanted).abs() <= 0.5 * PICTURE_MS + 1.0;
        self.picture().is_some_and(near)
    }

    /// Until the right picture is there. The song stands still in the meantime.
    fn await_picture(&mut self) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !self.in_place() {
            let (picture, wanted) = (self.picture(), self.wanted());
            assert!(Instant::now() < deadline, "{picture:?} at {wanted}");
            std::thread::sleep(Duration::from_millis(1));
            self.app.update_editor();
        }
    }

    /// Draw for so long, with a song that stands still.
    fn look(&mut self, ms: u64) {
        let until = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < until {
            self.app.update_editor();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// The decoder is as far ahead as it wants to be.
    fn await_decoder(&mut self) {
        let wanted = self.wanted() + 4_900.0;
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let film = &mut self.app.editor.as_mut().unwrap().film;
            let video = film.slot.as_mut().and_then(Slot::ready).unwrap();
            let newest = video.frame_for(1e9).map(|frame| frame.ts_ms);
            if newest.is_some_and(|ms| ms >= wanted) {
                break;
            }
            assert!(Instant::now() < deadline, "{newest:?}");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// `V` in the second line.
    fn watch(&mut self) {
        self.app.editor_click(Target::Note(at(1, 1)));
        self.key(KeyCode::KeyV);
        assert_eq!(self.cursor(), (1, 0));
        self.await_picture();
    }

    fn closed(&self) -> bool {
        let film = self.film();
        film.slot.is_none() && film.layer().is_none() && film.picture.last().is_none()
    }
}

#[test]
fn the_video_goes_along_with_the_song() {
    let mut studio = with_video(Some(video(30)));
    assert_eq!(studio.film().opened, 0);
    studio.watch();
    assert_eq!(studio.picture(), Some(1_500.0));
    for ms in [100.0, 230.0, 900.0, 2_000.0, 4_000.0] {
        studio.hear(ms);
        studio.await_picture();
        assert_eq!(studio.message(), "");
    }
    assert_eq!(studio.film().opened, 1);
    // With the song it is over. Its memory is free then, and the bar is back.
    studio.hear(12_000.0);
    assert!(!studio.plays() && studio.closed());
}

#[test]
fn the_video_is_as_early_as_the_television_is_late() {
    for offset in [200, -200] {
        let mut studio = with_video(Some(video(30)));
        studio.app.settings.picture_offset_ms = offset;
        studio.watch();
        studio.hear(1_000.0);
        studio.await_picture();
        // The cursor has the offset already.
        assert_eq!(studio.picture(), Some(2_500.0 + offset as f64));
        assert_eq!(studio.film().opened, 1);
    }
}

#[test]
fn a_new_gap_shows_at_once_and_far_away_after_a_moment() {
    let mut studio = with_video(Some(video(60)));
    studio.watch();
    studio.hear(1_000.0);
    studio.await_decoder();
    // What is decoded already needs no waiting.
    for (held, code, ms) in [
        (&[SHIFT][..], KeyCode::Digit8, 2_600.0),
        (&[SHIFT], KeyCode::Digit8, 2_700.0),
        (&[CTRL], KeyCode::Digit8, 3_700.0),
        (&[CTRL], KeyCode::Digit7, 2_700.0),
        (&[CTRL], KeyCode::Digit7, 1_700.0),
    ] {
        studio.chord(held, code);
        studio.app.update_editor();
        assert_eq!(studio.picture(), Some(ms));
    }
    assert_eq!(studio.film().opened, 1);
    // Far away the last picture stays until the player lets go of the key.
    for _ in 0..20 {
        studio.chord(&[CTRL], KeyCode::Digit8);
        studio.app.update_editor();
        assert!(studio.picture().is_some());
        assert_eq!(studio.film().opened, 1);
    }
    studio.await_picture();
    assert_eq!(studio.picture(), Some(21_700.0));
    // The decoder may have got there first, for this clip is small. There is no
    // such way back.
    let opened = studio.film().opened;
    assert!(opened <= 2);
    for _ in 0..3 {
        studio.chord(&[SHIFT], KeyCode::Digit7);
    }
    for _ in 0..20 {
        studio.chord(&[CTRL], KeyCode::Digit7);
        studio.look(10);
        assert_eq!(studio.film().opened, opened);
        // Not just the oldest one that is left.
        let shown = studio.picture().unwrap();
        assert_eq!(shown % 1_000.0, 400.0, "{shown}");
    }
    studio.await_picture();
    assert_eq!(studio.picture(), Some(1_400.0));
    assert_eq!(studio.film().opened, opened + 1);
    // Nothing of this was heard, and the song stands where it was.
    assert_eq!(studio.clock().position_ms(), 2_000.0);
    assert!(studio.plays());
    // Before its beginning a video shows its first picture.
    for _ in 0..5 {
        studio.chord(&[CTRL], KeyCode::Digit7);
    }
    let first = |app: &App| {
        app.editor
            .as_ref()
            .unwrap()
            .film
            .layer()
            .unwrap()
            .frame
            .ts_ms
    };
    studio.wait("the first picture", |app| first(app) == 0.0);
    studio.chord(&[CTRL], KeyCode::Digit7);
    studio.look(300);
    assert_eq!(studio.picture(), Some(0.0));
    assert_eq!(studio.film().opened, opened + 2);
}

#[test]
fn v_again_goes_back_to_where_it_started() {
    let mut studio = with_video(Some(video(30)));
    studio.watch();
    studio.hear(1_500.0);
    studio.await_picture();
    // A short way back is still in memory.
    studio.key(KeyCode::KeyV);
    studio.app.update_editor();
    assert_eq!((studio.cursor(), studio.picture()), ((1, 0), Some(1_500.0)));
    assert_eq!(studio.film().opened, 1);
    studio.hear(9_000.0);
    studio.await_decoder();
    assert_eq!(studio.cursor(), (2, 0));
    studio.chord(&[SHIFT], KeyCode::KeyV);
    studio.app.update_editor();
    // The last picture stays until the first one is there again.
    assert_eq!(
        (studio.cursor(), studio.picture()),
        ((1, 0), Some(10_500.0))
    );
    studio.await_picture();
    assert_eq!((studio.picture(), studio.film().opened), (Some(1_500.0), 2));
}

#[test]
fn everything_else_closes_the_video() {
    let mut studio = with_video(Some(video(30)));
    use KeyCode::{ArrowDown, ArrowLeft, KeyN, KeyP, Space};
    for (held, code, plays) in [
        (&[][..], KeyN, true),
        (&[SHIFT], KeyN, true),
        (&[], KeyP, true),
        (&[ALT], KeyP, true),
        (&[], Space, true),
        (&[], ArrowLeft, false),
        (&[], ArrowDown, false),
    ] {
        studio.watch();
        studio.chord(held, code);
        studio.app.update_editor();
        assert!(studio.closed(), "{held:?} {code:?}");
        assert_eq!(studio.plays(), plays, "{held:?} {code:?}");
        studio.app.editor_click(Target::Note(at(0, 0)));
    }
    // Behind a question it goes on like the song.
    studio.watch();
    studio.key(KeyCode::Escape);
    assert_eq!(studio.app.game.state, AppState::ConfirmEditor);
    studio.hear(500.0);
    studio.await_picture();
    studio.key(KeyCode::Escape);
    assert_eq!(studio.app.game.state, AppState::Editor);
    studio.app.request_statistics_quit();
    studio.app.update_editor();
    assert!(studio.closed());
}

#[test]
fn a_song_without_a_usable_video_plays_without_it() {
    let half = video(30)[..200].to_vec();
    for file in [None, Some(b"no video".to_vec()), Some(half)] {
        let mut studio = with_video(file);
        for tries in 1..=2 {
            studio.app.editor_click(Target::Note(at(1, 1)));
            studio.key(KeyCode::KeyV);
            assert_eq!(studio.message(), "");
            studio.wait("the message", |app| {
                let editor = app.editor.as_ref().unwrap().editor().unwrap();
                editor.notice().is_some()
            });
            assert_eq!(studio.message(), "The video cannot be played.");
            assert!(studio.closed() && studio.plays());
            studio.hear(300.0);
            studio.look(20);
            assert_eq!(studio.film().opened, tries, "each press tries it once");
            studio.key(KeyCode::ArrowLeft);
        }
    }
    // The chart does not name one.
    let mut studio = ready(CHART);
    studio.key(KeyCode::KeyV);
    studio.hear(100.0);
    assert_eq!(studio.message(), "The song has no video.");
    assert!(studio.plays() && studio.film().opened == 0);
}

#[test]
fn nobody_waits_for_a_slow_disk() {
    let mut studio = with_video(Some(video(30)));
    let (release, gate) = std::sync::mpsc::channel::<()>();
    let slow = studio.app.song_videos.open_with(Box::new(move || {
        gate.recv().unwrap();
        None
    }));
    studio.app.editor_click(Target::Note(at(1, 1)));
    let begin = Instant::now();
    for _ in 0..5 {
        studio.key(KeyCode::KeyV);
        studio.app.update_editor();
        studio.chord(&[CTRL], KeyCode::Digit8);
        studio.app.update_editor();
        assert!(studio.plays() && studio.picture().is_none());
        studio.key(KeyCode::ArrowLeft);
        studio.app.update_editor();
    }
    assert!(begin.elapsed() < Duration::from_secs(1));
    studio.key(KeyCode::KeyV);
    studio.hear(1_000.0);
    release.send(()).unwrap();
    // It comes where the song is by now.
    studio.await_picture();
    assert_eq!(studio.picture(), Some(7_500.0));
    drop(slow);
}

#[test]
fn a_video_that_is_over_leaves_the_bar_and_comes_back_with_its_gap() {
    let mut studio = with_video(Some(video(4)));
    studio.watch();
    studio.hear(2_600.0);
    // It stands still for a moment and fades.
    studio.look(20);
    assert_eq!(studio.picture(), Some(3_900.0));
    studio.hear(2_000.0);
    studio.look(20);
    assert!(studio.closed() && studio.plays());
    assert_eq!(studio.message(), "");
    for _ in 0..4 {
        studio.chord(&[CTRL], KeyCode::Digit7);
    }
    studio.await_picture();
    assert_eq!((studio.picture(), studio.film().opened), (Some(2_100.0), 2));
    // Far behind its end there is nothing to complain about.
    for _ in 0..30 {
        studio.chord(&[CTRL], KeyCode::Digit8);
    }
    studio.look(400);
    assert!(studio.film().layer().is_none() && studio.plays());
    assert_eq!(studio.message(), "");
    studio.key(KeyCode::KeyV);
    studio.look(100);
    assert!(studio.film().layer().is_none() && studio.plays());
    assert_eq!(studio.message(), "");
}

/// The whole program draws it: in its place, below the edge and below a dialog.
#[test]
fn the_video_is_on_the_screen() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let mut white = video(30);
    // Every picture the same, so nothing depends on the moment.
    let size = b"FRAME\n".len() + 32 * 18 + 2 * 16 * 9;
    let head = white.len() - 300 * size;
    for picture in white[head..].chunks_mut(size) {
        picture[6..6 + 32 * 18].fill(235);
    }
    let mut studio = with_video(Some(white));
    let (gpu, canvas) = promo_film::offscreen(&mut studio.app, gpu);
    let (w, h) = (canvas.width(), canvas.height());
    let layout = rsing_ui::editor::layout::EditorLayout::new(w as f32, h as f32, false);
    let (middle, edge) = (layout.video.centerx(), layout.video.x);
    // How bright the video is there. Dialogs and pictures take a moment to come.
    let until = |studio: &mut Studio, x: f32, light: std::ops::RangeInclusive<u8>| {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            studio.app.draw();
            let pixels = rsing_render::readback_rgba8(&gpu, &canvas, w, h);
            let y = layout.video.centery() as usize;
            let seen = pixels[4 * (y * w as usize + x as usize) + 1];
            if light.contains(&seen) {
                break;
            }
            assert!(Instant::now() < deadline, "{seen}, not {light:?}");
        }
    };
    until(&mut studio, middle, 0..=120);
    studio.watch();
    until(&mut studio, middle, 250..=255);
    until(&mut studio, edge, 40..=150);
    studio.key(KeyCode::Escape);
    until(&mut studio, middle, 20..=160);
    studio.key(KeyCode::Escape);
    until(&mut studio, middle, 250..=255);
    studio.key(KeyCode::ArrowLeft);
    until(&mut studio, middle, 0..=120);
}
