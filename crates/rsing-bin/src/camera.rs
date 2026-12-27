//! The camera behind the notes. It takes the place of the song video while it is
//! on, and it is released as soon as nobody sings any more.
use super::*;
use rsing_library::Settings;
use rsing_platform::camera::{refresh, Camera, CameraRequest, CameraState};
use rsing_ui::settings_page::Category;
use rsing_video::{CameraPictures, VideoFrame};
use song_video::Layer;

/// The list of cameras on the settings page is not older than this.
const LIST_AGE: std::time::Duration = std::time::Duration::from_secs(5);
const NOTICE_MS: f64 = 6_000.0;
const NOTICE_FADE_MS: f64 = 400.0;

struct Notice {
    /// English, for [`tr`].
    message: &'static str,
    /// `None` stays until the camera runs.
    left_ms: Option<f64>,
}

pub(crate) struct SongCamera {
    open: fn(&Settings) -> Camera<VideoFrame>,
    camera: Option<Camera<VideoFrame>>,
    /// What the key W asked for. It holds until the song or the medley is over.
    wish: Option<bool>,
    /// The wish before the camera of this song failed.
    failed: Option<Option<bool>>,
    /// A camera that comes by itself complains only once.
    complained: bool,
    notice: Option<Notice>,
}

impl Default for SongCamera {
    fn default() -> Self {
        Self {
            open,
            camera: None,
            wish: None,
            failed: None,
            complained: false,
            notice: None,
        }
    }
}

fn open(settings: &Settings) -> Camera<VideoFrame> {
    let mut pictures = CameraPictures::new(settings.camera_mirror);
    let request = CameraRequest {
        name: Some(settings.camera.clone()).filter(|name| !name.is_empty()),
        size: settings.camera_size.pixels(),
    };
    // No test may film anybody, or make the system ask for it.
    #[cfg(test)]
    return Camera::open_with(
        move |_| {
            use rsing_platform::camera::{Layout, TestPattern};
            let (w, h) = request.size;
            Ok(Box::new(TestPattern::new(w, h, Layout::Yuyv)))
        },
        move |raw| pictures.convert(raw),
    );
    #[cfg(not(test))]
    Camera::open(request, move |raw| pictures.convert(raw))
}

/// What to say about a camera that shows nothing.
fn message(state: CameraState, chosen: bool) -> Option<&'static str> {
    Some(match state {
        CameraState::Running => return None,
        CameraState::Starting => "The camera is starting",
        CameraState::Asking => "Your system asks whether the game may use the camera",
        CameraState::Refused => {
            "The camera is not allowed. You can change that in the privacy settings of your system."
        }
        CameraState::Missing if chosen => "The chosen camera is not connected.",
        CameraState::Missing => "No camera was found.",
        CameraState::Failed => "The camera cannot be used. Perhaps another program is using it.",
        CameraState::Lost => "The camera sends no more pictures.",
        CameraState::Unsupported => {
            "The camera needs the Media Feature Pack, which this Windows does not have."
        }
    })
}

impl SongCamera {
    fn wanted(&self, settings: &Settings, has_video: bool) -> bool {
        self.wish.unwrap_or(settings.camera_auto && !has_video)
    }

    /// The key W: on or off, whatever the settings say.
    fn switch(&mut self, settings: &Settings, has_video: bool) {
        self.wish = Some(!self.wanted(settings, has_video));
        self.failed = None;
    }

    /// Close the camera. If the song still wants one, it opens with the settings
    /// of that moment.
    pub(super) fn close(&mut self) {
        self.camera = None;
        self.complained = false;
        // Another camera may do what the first one could not.
        if let Some(wish) = self.failed.take() {
            self.wish = wish;
        }
    }

    /// Follow the song. `song` tells whether the running one has a video; before
    /// its first moment it is `None`, so that opening never delays a start.
    fn update(&mut self, on_stage: bool, song: Option<bool>, settings: &Settings, dt_ms: f64) {
        if !on_stage {
            self.camera = None;
            self.wish = None;
            self.failed = None;
            self.notice = None;
            return;
        }
        if let Some(Notice {
            left_ms: Some(left),
            ..
        }) = &mut self.notice
        {
            *left -= dt_ms;
            if *left <= 0.0 {
                self.notice = None;
            }
        }
        let Some(has_video) = song else { return };
        if !self.wanted(settings, has_video) {
            self.camera = None;
            self.notice.take_if(|notice| notice.left_ms.is_none());
            return;
        }
        let open = self.open;
        let state = self.camera.get_or_insert_with(|| open(settings)).state();
        let chosen = !settings.camera.is_empty();
        if state.alive() {
            self.notice = message(state, chosen).map(|message| Notice {
                message,
                left_ms: None,
            });
            return;
        }
        // It is over for this song, but W tries again.
        self.camera = None;
        let wish = self.wish.replace(false);
        self.failed = Some(wish);
        let by_hand = wish.is_some();
        self.notice = message(state, chosen)
            .filter(|_| by_hand || !self.complained)
            .map(|message| Notice {
                message,
                left_ms: Some(NOTICE_MS),
            });
        self.complained = true;
    }

    /// The newest picture, in the place of the song video.
    pub(crate) fn layer(&self) -> Option<Layer> {
        let frame = self.camera.as_ref()?.newest()?;
        Some(Layer { frame, alpha: 1.0 })
    }

    /// The translated message for the singers, and how visible it is.
    pub(crate) fn notice(&self) -> Option<(&'static str, f32)> {
        let notice = self.notice.as_ref()?;
        let left = notice.left_ms.unwrap_or(NOTICE_FADE_MS);
        let alpha = (left / NOTICE_FADE_MS).clamp(0.0, 1.0) as f32;
        Some((tr(notice.message), alpha))
    }
}

impl App {
    /// Whether the song that is sung has a video.
    fn song_has_video(&self) -> Option<bool> {
        match (&self.screen, self.game.state) {
            (Screen::Gameplay(session), AppState::Gameplay | AppState::ConfirmExit) => {
                Some(session.playback.video_path.is_some())
            }
            _ => None,
        }
    }

    pub(super) fn switch_camera(&mut self) {
        if let Some(has_video) = self.song_has_video() {
            self.song_camera.switch(&self.settings, has_video);
        }
    }

    pub(super) fn update_camera(&mut self, dt_ms: f64) {
        let page = &self.settings_page;
        if self.game.state == AppState::Settings && page.category() == Category::Camera {
            refresh(LIST_AGE);
        }
        let (on_stage, song) = (self.on_stage(), self.song_has_video());
        self.song_camera
            .update(on_stage, song, &self.settings, dt_ms);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};

    fn wait(camera: &mut SongCamera, settings: &Settings, done: impl Fn(&SongCamera) -> bool) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !done(camera) {
            assert!(std::time::Instant::now() < deadline, "timed out");
            std::thread::sleep(std::time::Duration::from_millis(1));
            camera.update(true, Some(false), settings, 1.0);
        }
    }

    fn by_itself() -> Settings {
        Settings {
            camera_auto: true,
            ..Default::default()
        }
    }

    #[test]
    fn out_of_the_box_no_camera_is_opened() {
        let mut camera = SongCamera {
            open: |_| panic!("nobody asked for it"),
            ..Default::default()
        };
        for song in [None, Some(false), Some(true)] {
            camera.update(true, song, &Settings::default(), 16.0);
        }
        assert!(camera.layer().is_none() && camera.notice().is_none());
        // By itself neither beside a video nor before the song has begun.
        camera.update(true, Some(true), &by_itself(), 16.0);
        camera.update(true, None, &by_itself(), 16.0);
    }

    #[test]
    fn it_shows_pictures_and_is_released_with_the_song() {
        let settings = by_itself();
        let mut camera = SongCamera::default();
        camera.update(true, Some(false), &settings, 16.0);
        assert!(camera.notice().is_some(), "it is starting");
        wait(&mut camera, &settings, |camera| camera.layer().is_some());
        camera.update(true, Some(false), &settings, 16.0);
        assert!(camera.notice().is_none());
        let frame = camera.layer().unwrap().frame;
        assert_eq!((frame.width, frame.height), (1280, 720));
        assert!(frame.mirrored);
        // It stays on between two songs of a medley.
        camera.update(true, None, &settings, 16.0);
        assert!(camera.camera.is_some());
        camera.update(false, None, &settings, 16.0);
        assert!(camera.camera.is_none() && camera.layer().is_none());
    }

    #[test]
    fn the_key_goes_before_the_setting_until_the_song_is_over() {
        let mut camera = SongCamera::default();
        let standard = Settings::default();
        camera.switch(&standard, true);
        camera.update(true, Some(true), &standard, 16.0);
        assert!(camera.camera.is_some(), "also over a video");
        camera.switch(&standard, true);
        camera.update(true, Some(true), &standard, 16.0);
        assert!(camera.camera.is_none() && camera.notice().is_none());

        let settings = by_itself();
        camera.update(false, None, &settings, 16.0);
        camera.update(true, Some(false), &settings, 16.0);
        assert!(camera.camera.is_some());
        camera.switch(&settings, false);
        camera.update(true, Some(false), &settings, 16.0);
        assert!(camera.camera.is_none());
        camera.update(false, None, &settings, 16.0);
        camera.update(true, Some(false), &settings, 16.0);
        assert!(camera.camera.is_some(), "the next song starts anew");
    }

    #[test]
    fn a_refusal_is_told_once_and_the_key_tries_again() {
        let mut camera = SongCamera {
            open: |_| Camera::open_with(|_| Err(CameraState::Refused), |_| None),
            ..Default::default()
        };
        let settings = by_itself();
        let ended = |camera: &SongCamera| camera.wish == Some(false);
        camera.update(true, Some(false), &settings, 16.0);
        wait(&mut camera, &settings, ended);
        let refused = message(CameraState::Refused, false).unwrap();
        assert_eq!(camera.notice.as_ref().unwrap().message, refused);
        camera.update(true, Some(false), &settings, NOTICE_MS - 100.0);
        assert!(camera.notice().unwrap().1 < 0.5, "it fades");
        camera.update(true, Some(false), &settings, 200.0);
        assert!(camera.notice().is_none());
        assert!(camera.camera.is_none(), "nobody is asked again");

        // The next song says nothing.
        camera.update(false, None, &settings, 16.0);
        camera.update(true, Some(false), &settings, 16.0);
        wait(&mut camera, &settings, ended);
        assert!(camera.notice().is_none());

        // Who presses the key gets an answer.
        camera.switch(&settings, false);
        camera.update(true, Some(false), &settings, 16.0);
        wait(&mut camera, &settings, ended);
        assert_eq!(camera.notice.as_ref().unwrap().message, refused);
    }

    #[test]
    fn another_camera_is_tried_after_one_that_failed() {
        for by_hand in [false, true] {
            let mut camera = SongCamera {
                open: |_| Camera::open_with(|_| Err(CameraState::Missing), |_| None),
                ..Default::default()
            };
            let mut settings = by_itself();
            if by_hand {
                settings.camera_auto = false;
                camera.switch(&settings, false);
            }
            camera.update(true, Some(false), &settings, 16.0);
            wait(&mut camera, &settings, |camera| camera.failed.is_some());
            camera.update(true, Some(false), &settings, 16.0);
            assert!(camera.camera.is_none());
            // The singers choose another one in the settings.
            camera.open = open;
            camera.close();
            camera.update(true, Some(false), &settings, 16.0);
            assert!(camera.camera.is_some());
            // Who switched it off does not get it back that way.
            camera.switch(&settings, false);
            camera.close();
            camera.update(true, Some(false), &settings, 16.0);
            assert!(camera.camera.is_none());
        }
    }

    #[test]
    fn every_trouble_has_its_own_message() {
        use CameraState::*;
        let states = [
            Starting,
            Asking,
            Refused,
            Missing,
            Failed,
            Lost,
            Unsupported,
        ];
        let mut messages: Vec<_> = states.iter().map(|s| message(*s, false).unwrap()).collect();
        messages.push(message(Missing, true).unwrap());
        messages.sort_unstable();
        messages.dedup();
        assert_eq!(messages.len(), states.len() + 1);
        assert!(message(Running, true).is_none());
    }

    #[test]
    fn the_key_works_only_while_singing_and_stores_nothing() {
        let session = long_session();
        let mut app = app_with(&session.song);
        let saved = app.settings.clone();
        app.game.state = AppState::MainMenu;
        app.key_down(KeyCode::KeyW, None);
        app.update_camera(16.0);
        assert!(app.song_camera.wish.is_none());

        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        app.key_down(KeyCode::KeyW, None);
        app.update_camera(16.0);
        assert!(app.song_camera.camera.is_some());
        // The question whether to leave keeps the picture.
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::ConfirmExit);
        app.update_camera(16.0);
        assert!(app.song_camera.camera.is_some());
        app.abort_song();
        app.update_camera(16.0);
        assert!(app.song_camera.camera.is_none());
        assert_eq!(app.settings, saved);
    }
}
