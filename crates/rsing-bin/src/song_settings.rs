//! The settings in the middle of a song. The song rests meanwhile: it stays
//! paused and keeps its place, its points and its microphones, and takes over
//! what was changed as soon as the singers come back to it.

use super::*;
use rsing_ui::settings_page::Row;

impl App {
    /// Whether a paused song waits behind the settings.
    pub(super) fn song_rests(&self) -> bool {
        matches!(self.screen, Screen::Gameplay(_))
            && matches!(
                self.game.state,
                AppState::Settings
                    | AppState::ConfirmCanti
                    | AppState::ConfirmReset
                    | AppState::PitchTest
            )
    }

    /// From the running or paused song into the settings.
    pub(super) fn open_song_settings(&mut self) {
        let Screen::Gameplay(session) = &mut self.screen else {
            return;
        };
        if self.game.state != AppState::Gameplay {
            return;
        }
        if !session.paused {
            session.toggle_pause(&self.song_videos);
        }
        self.settings_page.song = Some(session.song.metadata.title.clone());
        self.settings_page.inside = false;
        self.settings_page.list = None;
        self.before_song_settings = Some(Box::new(self.settings.clone()));
        self.game.state = AppState::Settings;
    }

    /// Out of the settings: to the song that waits, or to the main menu.
    pub(super) fn leave_settings(&mut self) {
        let before = self.forget_song_settings();
        if !self.song_rests() {
            self.game.state = AppState::MainMenu;
            return;
        }
        // The pause screen gives everybody the time to get ready again.
        self.reset_dialog_focus();
        self.game.state = AppState::Gameplay;
        if let Some(before) = before {
            self.apply_to_song(&before);
        }
    }

    /// No song waits any more.
    pub(super) fn forget_song_settings(&mut self) -> Option<Box<rsing_library::Settings>> {
        self.settings_page.song = None;
        self.before_song_settings.take()
    }

    /// Rows that would pull the ground from under a song or a contest.
    pub(super) fn waits_for_song_end(&self, row: Row) -> bool {
        self.song_rests()
            && matches!(
                row,
                // The songs, their records, the page of Teams, and a screen of its own.
                Row::SongFolders
                    | Row::ReadSongs
                    | Row::Demucs
                    | Row::UltraStar
                    | Row::ChallengeModes
                    | Row::PartyModes
                    | Row::MeetCanti
            )
    }

    pub(super) fn say_after_the_song(&mut self) {
        let text = tr("That is possible after the song.");
        self.tools.say(text.into(), false);
    }

    /// Points stay comparable within a song, and what is loaded stays as it is:
    /// say so if one of these is not what it was `before`.
    pub(super) fn say_when_it_counts(&mut self, before: &rsing_library::Settings) {
        let (old, new) = (&before.singing, &self.settings.singing);
        // Switched off, a recording ends at once.
        let records = new.record_voices && self.stage_extras.recording.is_none();
        let later = old.line_bonus != new.line_bonus
            || old.sing_together != new.sing_together
            || old.match_loudness != new.match_loudness
            || before.hardware_decoding != self.settings.hardware_decoding
            || (old.record_voices != new.record_voices && records);
        if later && self.song_rests() {
            let text = tr("This counts from the next song on.");
            self.tools.say(text.into(), false);
        }
    }

    /// The microphone page opens the same devices, and some systems allow that
    /// only once.
    pub(super) fn rest_song_mics(&mut self) {
        if let (true, Screen::Gameplay(session)) = (self.song_rests(), &mut self.screen) {
            session.mic.stop();
        }
    }

    /// Hear the singers again, with the inputs that they may have changed.
    pub(super) fn wake_song_mics(&mut self) {
        if self.game.session.karaoke {
            return;
        }
        let inputs = self.song_inputs();
        if let (true, Screen::Gameplay(session)) = (self.song_rests(), &mut self.screen) {
            microphones::listen(&mut session.mic, session.num_players, &inputs);
        }
    }

    /// Give the resting song everything that is not what it was `before`.
    fn apply_to_song(&mut self, before: &rsing_library::Settings) {
        self.follow_song_mics();
        let Screen::Gameplay(mut session) = std::mem::replace(&mut self.screen, Screen::None)
        else {
            return;
        };
        let now = &self.settings;
        session.engine.set_mic_gate(now.mic_gate_db as f64);
        session.mic.set_gain_db(now.singing.mic_gain_db as f64);
        session.engine.feedback.praise = now.singing.line_praise;
        session.engine.feedback.say_streaks = now.show_streaks;

        let levels = self.levels_of(now, session.num_players);
        if levels != self.levels_of(before, session.num_players) {
            session.engine.set_player_difficulties(&levels);
            session.forget_records();
        }
        let length_ms = session
            .audio_duration_ms
            .unwrap_or_else(|| session.audio.duration_ms());
        let GameplaySession {
            audio,
            engine,
            voices,
            show,
            ..
        } = &mut *session;
        if self.vocal_level_of(before) != self.vocal_level_of(now) {
            self.stage_extras.without_voice = false;
        }
        self.set_the_stage(audio, engine, voices, show, length_ms);
        if before.singing.outro_s != now.singing.outro_s && !self.medley.enabled {
            session.set_end(&self.game.session.parts(), &now.singing);
        }

        let camera = |s: &rsing_library::Settings| (s.camera.clone(), s.camera_size);
        if camera(now) != camera(before) || now.camera_mirror != before.camera_mirror {
            self.song_camera.close();
        }
        if before.singing.record_voices && !now.singing.record_voices {
            self.stop_voice_recording(&session.mic);
        }
        let video =
            |s: &rsing_library::Settings| (s.singing.video.while_singing(), s.picture_offset_ms);
        if video(&self.settings) != video(before) {
            self.renew_song_video(&mut session);
        }
        let excerpt =
            |s: &rsing_library::Settings| (video(s), s.medley_lead, s.singing.match_loudness);
        if excerpt(&self.settings) != excerpt(before) {
            self.medley.renew_next();
        }
        self.screen = Screen::Gameplay(session);
    }

    /// Open the video of the song again where the song is, or close it.
    fn renew_song_video(&self, session: &mut GameplaySession) {
        let shown = self.settings.singing.video.while_singing();
        let path = session.playback.video_file.clone().filter(|_| shown);
        let gap_ms = self.video_gap_ms(&session.song.metadata);
        let at_ms = session.audio.position_ms();
        session.playback.video_gap_ms = gap_ms;
        session.playback.video_path = path.clone();
        session.playback.resume_video = false;
        if session.prepare_run_up(&self.song_videos) {
            return;
        }
        session.video = path.map(|path| {
            session.playback.picture.skip(at_ms);
            let clock = session.audio.clock().clone();
            self.song_videos.open(path, clock, gap_ms, at_ms)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};
    use rsing_ui::ConfirmChoice;

    fn singing() -> App {
        let session = long_session();
        let mut app = app_with(&session.song);
        session.audio.seek(20_500.0);
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        app
    }

    fn session(app: &App) -> &GameplaySession {
        match &app.screen {
            Screen::Gameplay(session) => session,
            Screen::None => panic!("the song is gone"),
        }
    }

    fn press(app: &mut App, keys: &[KeyCode]) {
        for key in keys {
            app.key_down(*key, None);
        }
    }

    #[test]
    fn a_song_waits_behind_the_settings_and_goes_on_where_it_was() {
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyE]);
        assert_eq!(app.game.state, AppState::Settings);
        assert!(app.song_rests() && session(&app).paused);
        assert!(app.on_stage(), "recording, camera and hidden parts stay");
        assert!(app.settings_page.song.is_some());
        let place = session(&app).audio.position_ms();
        let goal = session(&app).playback.continues_at_ms;

        // Change something, go out of the row and back to the song.
        app.settings_page.focus(Row::NoteSize);
        press(&mut app, &[KeyCode::ArrowRight]);
        let size = app.settings.note_size;
        assert_ne!(size, Default::default());
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::Settings);
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::Gameplay);
        assert!(app.user_paused() && app.settings_page.song.is_none());
        assert_eq!(app.dialog_focus, ConfirmChoice::Resume);
        assert_eq!(session(&app).audio.position_ms(), place);
        assert_eq!(session(&app).playback.continues_at_ms, goal);
        press(&mut app, &[KeyCode::Enter]);
        assert!(!app.user_paused());
        assert_eq!(app.settings.note_size, size);
        // Afterwards the settings lead to the main menu again.
        app.screen = Screen::None;
        app.game.state = AppState::Settings;
        press(&mut app, &[KeyCode::Escape]);
        assert_eq!(app.game.state, AppState::MainMenu);
    }

    #[test]
    fn the_pause_screen_has_a_button_for_the_settings() {
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyP]);
        press(&mut app, &[KeyCode::ArrowRight, KeyCode::ArrowRight]);
        assert_eq!(app.dialog_focus, ConfirmChoice::Settings);
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.song_rests());
        // One right click leads back, as it leads to the main menu elsewhere.
        app.settings_page.inside = true;
        app.mouse_button(winit::event::MouseButton::Right, true);
        assert_eq!(app.game.state, AppState::Gameplay);
        app.mouse_action(Action::Command(Command::Settings));
        assert!(app.song_rests());
    }

    #[test]
    fn the_song_takes_over_what_was_changed() {
        use rsing_scoring::Difficulty;
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyE]);
        let radio = ("Radio".to_string(), 0);
        app.player_inputs.note(vec![Some(radio.clone())]);
        app.settings.set_mic_delay(&radio, 250);
        app.settings.mic_gate_db += 3;
        app.settings.show_streaks = false;
        app.settings.difficulty = Difficulty::Hard.as_str().into();
        app.settings.singing.line_bonus = false;
        let scores = session(&app).engine.live_scores();
        app.leave_settings();
        let session = session(&app);
        assert_eq!(session.engine.mic_delay_of(0), 250.0);
        assert!(session.playback.delay_changed);
        assert!(!session.engine.feedback.say_streaks);
        let levels = session.engine.difficulties();
        assert!(levels.iter().all(|level| *level == Difficulty::Hard));
        assert_eq!(session.engine.live_scores(), scores);
        assert!(
            session.engine.ranked(),
            "the rules of the points stay until the end of the song"
        );
    }

    #[test]
    fn a_level_that_was_changed_with_the_key_survives_the_settings() {
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyD]);
        let levels = session(&app).engine.difficulties().to_vec();
        press(&mut app, &[KeyCode::KeyE, KeyCode::Escape]);
        assert_eq!(session(&app).engine.difficulties(), levels);
    }

    #[test]
    fn the_video_can_be_switched_off_and_on() {
        let mut app = singing();
        if let Screen::Gameplay(session) = &mut app.screen {
            session.playback.video_file = Some("missing.mp4".into());
        }
        let change = |app: &mut App, video| {
            press(app, &[KeyCode::KeyE]);
            app.settings.singing.video = video;
            app.leave_settings();
        };
        change(&mut app, rsing_library::VideoShow::Off);
        assert!(session(&app).video.is_none());
        assert!(session(&app).playback.video_path.is_none());
        change(&mut app, rsing_library::VideoShow::Full);
        assert!(session(&app).video.is_some());
        assert!(session(&app).playback.video_path.is_some());
        // Television: the picture moves, so its video is opened anew.
        let gap = session(&app).playback.video_gap_ms;
        press(&mut app, &[KeyCode::KeyE]);
        app.settings.picture_offset_ms += 40;
        app.leave_settings();
        assert_eq!(session(&app).playback.video_gap_ms, gap + 40.0);
    }

    #[test]
    fn what_would_disturb_a_song_waits_until_its_end() {
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyE]);
        for row in [
            Row::SongFolders,
            Row::ChallengeModes,
            Row::PartyModes,
            Row::MeetCanti,
        ] {
            app.settings_page.focus(row);
            press(&mut app, &[KeyCode::Enter]);
            assert_eq!(app.game.state, AppState::Settings, "{row:?}");
            assert!(!app.panel_open());
        }
        // Folders that were read in the meantime wait, too.
        let (sent, reading) = std::sync::mpsc::channel();
        app.library_reading = Some(reading);
        sent.send(Default::default()).unwrap();
        let songs = app.game.library.len();
        app.poll_library();
        assert_eq!(app.game.library.len(), songs);
        // The questions of the settings lead back into them.
        app.settings_page.focus(Row::ResetAll);
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.game.state == AppState::ConfirmReset && app.song_rests());
        press(&mut app, &[KeyCode::Escape]);
        assert!(app.game.state == AppState::Settings && app.song_rests());
        // The microphones can be assigned right now.
        app.settings_page.focus(Row::Microphones);
        press(&mut app, &[KeyCode::Enter]);
        assert!(app.game.state == AppState::PitchTest && app.song_rests());
        press(
            &mut app,
            &[KeyCode::Escape, KeyCode::Escape, KeyCode::Escape],
        );
        assert_eq!(app.game.state, AppState::Gameplay);
        assert!(app.user_paused());
    }

    #[test]
    fn what_counts_later_says_so_however_it_was_changed() {
        let mut app = singing();
        app.settings.singing.line_bonus = false;
        let said = |app: &mut App| app.tools.toast.take().is_some();
        press(&mut app, &[KeyCode::KeyE]);
        app.settings_page.focus(Row::LineBonus);
        press(&mut app, &[KeyCode::Delete]);
        assert!(app.settings.singing.line_bonus && said(&mut app));
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(said(&mut app));
        app.settings_page.focus(Row::NoteSize);
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(!said(&mut app));
        app.settings_page.focus(Row::RecordVoices);
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(app.settings.singing.record_voices && said(&mut app));
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(!said(&mut app), "off counts at once");
        // Without a song there is nothing to wait for.
        app.screen = Screen::None;
        app.settings_page.focus(Row::LineBonus);
        press(&mut app, &[KeyCode::ArrowRight]);
        assert!(!said(&mut app));
    }

    #[test]
    fn a_song_that_starts_again_has_the_new_loudness() {
        let mut app = singing();
        let audio = std::sync::Arc::new(rsing_audio::DecodedAudio {
            samples: vec![0.0; 10],
            channels: 1,
            sample_rate: 1000,
        });
        let path = std::path::Path::new("song.wav");
        app.song_matched = app.settings.singing.match_loudness;
        app.reuse_audio(path.into(), audio.clone());
        assert!(app.song_audio.take(path).is_some());
        app.settings.singing.match_loudness ^= true;
        app.reuse_audio(path.into(), audio);
        assert!(app.song_audio.take(path).is_none(), "decoded anew");
    }

    #[test]
    fn closing_the_window_from_there_leaves_the_song() {
        let mut app = singing();
        press(&mut app, &[KeyCode::KeyE]);
        app.request_statistics_quit();
        assert!(app.settings_page.song.is_none() && app.before_song_settings.is_none());
        assert!(matches!(app.screen, Screen::None));
        assert!(app.quit_requested || app.statistics.closing.is_some());
    }
}
