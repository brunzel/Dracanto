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
    video_of(32, seconds)
}

fn video_of(width: usize, seconds: usize) -> Vec<u8> {
    let mut file = format!("YUV4MPEG2 W{width} H18 F10:1 Ip A1:1 C420jpeg\n").into_bytes();
    for picture in 0..10 * seconds {
        file.extend(b"FRAME\n");
        file.resize(file.len() + width * 18, 60 + (picture % 180) as u8);
        file.resize(file.len() + width * 9, 128);
    }
    file
}

/// A VP8 video whose file is fine, but no picture in it can be read.
fn noise() -> Vec<u8> {
    let mut file = b"DKIF\0\0\x20\0VP80\x20\0\x12\0".to_vec();
    let numbers = [10u32, 1, 300, 0];
    file.extend(numbers.iter().flat_map(|number| number.to_le_bytes()));
    for picture in 0..300u64 {
        file.extend(40u32.to_le_bytes());
        file.extend(picture.to_le_bytes());
        file.extend([0xff; 40]);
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
        let playing = editor.playing().unwrap();
        // The cursor gets the offset with the first sound, the picture before it.
        let offset_ms = self.app.settings.picture_offset_ms as f64;
        let first_ms = playing.take().from_ms + offset_ms;
        playing.at_ms().max(first_ms) + 1000.0 * editor.doc().video_gap()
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
    for offset in [300, -300] {
        let mut studio = with_video(Some(video(30)));
        studio.app.settings.picture_offset_ms = offset;
        studio.watch();
        // The sound begins without a jump of the picture.
        let first = 1_500.0 + offset.max(0) as f64;
        assert_eq!(studio.picture(), Some(first));
        for heard in [0.0, 100.0, 200.0, 300.0, 1_000.0] {
            let now = studio.clock().position_ms() - 1_000.0;
            studio.hear(heard - now);
            studio.await_picture();
            let expected = (1_500.0 + heard + offset as f64).max(first);
            assert_eq!(studio.picture(), Some(expected), "{heard}");
        }
        assert_eq!(studio.film().opened, 1);
    }
}

/// Between two keyframes of a compressed video lie up to ten seconds. The decoder
/// needs a while for them, and the player does not wait for it.
#[test]
fn keys_do_not_send_a_decoder_back_that_is_on_its_way() {
    let mut studio = with_video(Some(Vec::new()));
    let file = studio.chart("one").with_file_name("a.mp4");
    let source = "testsrc2=size=1920x1080:rate=30:duration=14";
    let done = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", source])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-g", "600"])
        .args(["-pix_fmt", "yuv420p"])
        .arg(&file)
        .status();
    if !done.is_ok_and(|status| status.success()) {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    }
    studio.app.editor_click(Target::Note(at(2, 0)));
    studio.key(KeyCode::KeyV);
    let begin = Instant::now();
    let mut presses = 0;
    while !studio.in_place() {
        assert!(begin.elapsed() < Duration::from_secs(20));
        // Each press has the time to settle.
        if begin.elapsed() > 250 * (presses + 1) * Duration::from_millis(1) {
            studio.key(KeyCode::Digit8);
            presses += 1;
        }
        studio.look(1);
        assert_eq!(studio.film().opened, 1, "after {presses} presses");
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
    studio.chord(&[SHIFT], KeyCode::Digit8);
    studio.await_picture();
    for _ in 0..20 {
        studio.chord(&[CTRL], KeyCode::Digit7);
        studio.look(10);
        assert_eq!(studio.film().opened, opened);
        // Not just the oldest one that is left.
        let shown = studio.picture().unwrap();
        assert_eq!(shown % 1_000.0, 800.0, "{shown}");
    }
    studio.await_picture();
    assert_eq!(studio.picture(), Some(1_800.0));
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
    for file in [None, Some(b"no video".to_vec()), Some(half), Some(noise())] {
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

/// It is not the file that fails, but its pictures.
#[test]
fn a_video_without_a_readable_picture_opens_all_the_same() {
    let studio = with_video(Some(noise()));
    let file = studio.chart("one").with_file_name("a.mp4");
    for start_ms in [0.0, 1_500.0] {
        let clock = studio.clock();
        let mut slot = studio
            .app
            .song_videos
            .open(file.clone(), clock, 0.0, start_ms);
        let deadline = Instant::now() + Duration::from_secs(10);
        while !slot
            .ready()
            .is_some_and(rsing_video::VideoPlayer::is_broken)
        {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

/// `R` reads a chart that names another video, and undo turns that back.
#[test]
fn the_video_is_the_one_that_the_chart_names_now() {
    let naming = |tag: &str| LONG.replace("#VIDEO:a.mp4\n", tag);
    let mut studio = playing::studio_with(&naming(""), 12_000);
    let chart = studio.chart("one");
    for (name, width) in [("a.mp4", 32), ("b.mp4", 48)] {
        fs::write(chart.with_file_name(name), video_of(width, 30)).unwrap();
    }
    studio.get_ready();
    let width = |studio: &Studio| studio.film().layer().unwrap().frame.width;
    let without = |studio: &mut Studio| {
        studio.key(KeyCode::KeyV);
        studio.look(20);
        assert_eq!(studio.message(), "The song has no video.");
        assert!(studio.plays() && studio.closed());
    };
    without(&mut studio);
    // The scan finds a name in other letters as well.
    for (tag, expected) in [("#VIDEO:a.mp4\n", 32), ("#VIDEO:B.MP4\n", 48)] {
        fs::write(&chart, naming(tag)).unwrap();
        studio.key(KeyCode::KeyR);
        studio.wait("reading", |app| !app.editor.as_ref().unwrap().reloading);
        assert!(!studio.plays() && studio.closed());
        studio.watch();
        assert_eq!(width(&studio), expected);
        // The next click shall not be the second one of a double click.
        studio.app.editor_click(Target::Note(at(0, 0)));
    }
    // Nothing is drawn between the two keys.
    studio.ctrl(KeyCode::KeyZ);
    studio.watch();
    studio.app.update_editor();
    studio.await_picture();
    assert_eq!(width(&studio), 32);
    fs::write(&chart, naming("#VIDEO:\n")).unwrap();
    studio.key(KeyCode::KeyR);
    studio.wait("reading", |app| !app.editor.as_ref().unwrap().reloading);
    without(&mut studio);
}

/// Undo stops the song, so there is no picture that could follow it.
#[test]
fn an_undone_gap_closes_the_video_and_counts_from_the_next_one_on() {
    let mut studio = with_video(Some(video(30)));
    studio.watch();
    studio.chord(&[SHIFT], KeyCode::Digit8);
    studio.app.update_editor();
    assert_eq!(studio.picture(), Some(1_600.0));
    studio.ctrl(KeyCode::KeyZ);
    studio.app.update_editor();
    assert_eq!(studio.editor().doc().video_gap(), 0.5);
    assert!(!studio.plays() && studio.closed());
    studio.watch();
    assert_eq!(studio.picture(), Some(1_500.0));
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

/// The whole program draws it: in its place, below the edge, below a dialog and
/// below the help.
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
    studio.key(KeyCode::Tab);
    until(&mut studio, middle, 0..=160);
    studio.key(KeyCode::Tab);
    until(&mut studio, middle, 250..=255);
    studio.key(KeyCode::ArrowLeft);
    until(&mut studio, middle, 0..=120);
}
