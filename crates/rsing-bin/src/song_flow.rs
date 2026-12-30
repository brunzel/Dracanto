//! Leaving, pausing and resuming a song.
use super::*;
use rsing_format::Part;
use rsing_library::SingingPrefs;
use rsing_ui::trim;

/// How far a song goes back when it continues after a pause, so that nobody has
/// to enter in the middle of a word.
const RUN_UP_MS: f64 = 3_000.0;
/// How long a number counts after a pause, while the song still stands.
const COUNT_MS: f64 = 3_000.0;

impl GameplaySession {
    pub(super) fn toggle_pause(&mut self, videos: &song_video::Worker) {
        self.paused = !self.paused;
        if self.paused {
            self.freeze();
        } else {
            self.resume(videos);
        }
    }

    pub(super) fn pause_for_exit_confirmation(&mut self) {
        if !self.paused {
            self.freeze();
        }
    }

    /// Return to an existing user pause, or continue the song.
    pub(super) fn resume_from_exit_confirmation(&mut self, videos: &song_video::Worker) {
        // Input captured while frozen is never scored.
        let _ = self.mic.read_available();
        if !self.paused {
            self.resume(videos);
        }
    }

    fn freeze(&mut self) {
        // Account for the freshest input before freezing the shared audio
        // clock.
        let sound = self.mic.read_blocks();
        self.hear_phones();
        self.engine.process_sound(&sound);
        let delay_ms = self.engine.mic_delay_ms();
        self.engine.interrupt();
        self.audio.pause();
        self.playback.count_ms = None;
        self.playback.lead_in = false;
        // What was sung last is still on its way through the microphones and
        // has to be sung again. A pause during the run-up does not add to it.
        let decided = self.audio.position_ms() - delay_ms - self.engine.block_duration_ms();
        self.playback.continues_at_ms = Some(self.run_up().unwrap_or(decided));
    }

    /// Go back for a run-up and count, while the song stands there. Beats that were
    /// decided before the pause stay decided: the engine ignores input until the
    /// song is past them again.
    fn resume(&mut self, videos: &song_video::Worker) {
        let _ = self.mic.read_available();
        let goal = self.playback.continues_at_ms.unwrap_or(f64::INFINITY);
        let start = (goal - RUN_UP_MS).max(self.playback.start_ms);
        if start < self.audio.position_ms() && !self.engine.all_decided() {
            self.jump_to(start, videos);
        }
        if self.num_players == 0 {
            // Karaoke: nobody loses points, so no number holds up the song.
            self.play_with_lead();
        } else if self.waits_for_singers() {
            self.playback.count_ms = Some(COUNT_MS);
        } else {
            self.audio.resume();
        }
    }

    /// Nobody has to get ready in the outro or in a long rest.
    fn waits_for_singers(&self) -> bool {
        let sung = self.engine.sung(&self.voices).map(|voice| &voice.model);
        let (now_ms, delay_ms) = (self.audio.position_ms(), self.engine.mic_delay_ms());
        let shown = rsing_ui::song_model::common_presence(sung, now_ms, delay_ms);
        self.audio_started && !self.engine.all_decided() && shown > 0.5
    }

    /// Count on after a pause, once per frame. The song starts at the end.
    pub(super) fn count(&mut self, dt_ms: f64) {
        let Some(left) = self.playback.count_ms else {
            return;
        };
        let left = left - dt_ms.clamp(0.0, 100.0);
        self.playback.count_ms = Some(left).filter(|left| *left > 0.0);
        if self.playback.count_ms.is_none() {
            // What was heard during the count belongs to no place in the song.
            let _ = (self.mic.read_available(), self.mic.read_remote());
            self.audio.resume();
        }
    }

    /// The song moves on: it is neither paused nor counted in again.
    pub(super) fn runs(&self) -> bool {
        !self.paused && self.playback.count_ms.is_none()
    }

    /// Decide where the song ends for singers of these `parts`.
    pub(super) fn set_end(&mut self, parts: &[Part], prefs: &SingingPrefs) {
        let delay_ms = self.engine.mic_delay_ms();
        let range = Range::of(&self.song, parts, prefs, delay_ms, self.audio_duration_ms);
        (self.playback.end_ms, self.playback.fades_out) = (range.end_ms, range.fades_out);
    }

    /// Leave out what the players do not want to hear, once per frame of the running
    /// song. Only the volume changes there: the song never moves without a jump. `loud`
    /// is the share that the rules of a round leave of it.
    pub(super) fn trim(&mut self, prefs: &SingingPrefs, videos: &song_video::Worker, loud: f64) {
        let clock_ms = self.audio.position_ms();
        let leaves = self.playback.skippable && self.audio_started;
        let rest = leaves.then(|| {
            self.engine
                .long_break(&self.voices, clock_ms, prefs.break_s)
        });
        let rest = rest.flatten();
        if let Some(rest) = rest.filter(|rest| clock_ms >= rest.from_ms) {
            self.jump_to(rest.to_ms, videos);
            self.playback.came_in_ms = Some(rest.to_ms);
            self.fade(0.0, prefs);
            return;
        }
        let playback = &self.playback;
        let end = Range {
            end_ms: playback.end_ms,
            fades_out: playback.fades_out,
            ..Default::default()
        };
        let share = end.volume(clock_ms)
            * rest.map_or(1.0, |rest| rest.volume(clock_ms))
            * (playback.came_in_ms).map_or(1.0, |cut| trim::volume_behind(cut, clock_ms));
        if share >= 1.0 {
            self.playback.came_in_ms = None;
        }
        self.fade(share * loud, prefs);
    }

    /// The song has this share of its volume.
    fn fade(&mut self, share: f64, prefs: &SingingPrefs) {
        // The keys and the settings change the volume themselves.
        if share < 1.0 || self.playback.faded {
            let volume = prefs.song_volume as f64 / 100.0 * share;
            self.audio.set_volume(volume as f32);
            self.playback.faded = share < 1.0;
        }
    }

    /// Where singing goes on, while the song still runs up to it.
    pub(super) fn run_up(&self) -> Option<f64> {
        self.playback
            .continues_at_ms
            .filter(|&goal| self.audio.position_ms() < goal)
    }
}

impl App {
    /// Confirmed leaving, also by closing the window. Everything that could be
    /// scored is sung in the outro, so the result stays.
    /// The question can be switched off, but a contest always asks.
    pub(super) fn ask_or_leave_song(&mut self) {
        // Karaoke has nothing to lose.
        if (self.settings.ask_to_leave || self.in_contest()) && !self.game.session.karaoke {
            self.open_confirmation(AppState::ConfirmExit);
        } else {
            self.leave_song();
        }
    }

    pub(super) fn leave_song(&mut self) {
        match &mut self.screen {
            _ if self.game.session.karaoke => self.leave_karaoke_song(),
            // Only the pause for the points of the last song is left.
            Screen::Gameplay(session) if self.medley.is_done(session.audio.position_ms()) => {
                self.game.state = AppState::Gameplay;
                self.finish_song();
            }
            Screen::Gameplay(session)
                if session.playback.skippable && session.engine.all_decided() =>
            {
                session.playback.outro_skipped = true;
                self.game.state = AppState::Gameplay;
                self.finish_song();
            }
            _ => self.abort_song(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};

    #[test]
    fn singers_hide_notes_and_lyrics_until_the_song_ends() {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        let saved = app.settings.clone();
        app.key_down(KeyCode::KeyL, None);
        let hidden = app.hidden_parts();
        assert!(hidden.lyrics && !hidden.notes);
        app.key_down(KeyCode::KeyL, None);
        app.key_down(KeyCode::KeyN, None);
        let hidden = app.hidden_parts();
        assert!(hidden.notes && !hidden.lyrics);
        assert_eq!(app.settings, saved, "nothing is kept");
        // The question whether to leave can be switched off.
        app.settings.ask_to_leave = false;
        app.key_down(KeyCode::Escape, None);
        assert!(!app.on_stage());
    }

    #[test]
    fn the_pause_leaves_without_a_question_if_that_is_switched_off() {
        for (ask, by_mouse) in [(true, false), (true, true), (false, false), (false, true)] {
            let session = long_session();
            let mut app = app_with(&session.song);
            app.settings.ask_to_leave = ask;
            app.screen = Screen::Gameplay(Box::new(session));
            app.game.state = AppState::Gameplay;
            app.key_down(KeyCode::KeyP, None);
            assert!(app.user_paused());
            if by_mouse {
                app.mouse_action(rsing_ui::pointer::Action::Command(
                    rsing_ui::pointer::Command::Back,
                ));
            } else {
                app.key_down(KeyCode::KeyY, None);
            }
            assert_eq!(app.game.state == AppState::ConfirmExit, ask, "{by_mouse}");
            assert_eq!(app.on_stage(), ask);
        }
    }

    /// A song whose last note is behind the singers, but which still plays.
    fn sung_to_the_end() -> App {
        let session = long_session();
        let mut app = app_with(&session.song);
        session.audio.seek(45_000.0);
        app.screen = Screen::Gameplay(Box::new(session));
        if let Screen::Gameplay(session) = &mut app.screen {
            session.engine.process_block(&[Vec::new()]);
            assert!(session.engine.all_decided());
        }
        app
    }

    #[test]
    fn leaving_a_completely_sung_song_from_the_pause_keeps_its_result() {
        let mut app = sung_to_the_end();
        app.key_down(KeyCode::KeyP, None);
        app.key_down(KeyCode::KeyY, None);
        assert_eq!(app.game.state, AppState::ConfirmExit);
        app.key_down(KeyCode::KeyY, None);
        assert_eq!(app.game.state, AppState::Results);
        assert_eq!(app.results.len(), 1);

        // Before the last note there is no result to keep.
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::KeyY, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(app.results.is_empty());

        // Starting again asks for another attempt, not for the result.
        let mut app = sung_to_the_end();
        app.key_down(KeyCode::KeyP, None);
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.game.state, AppState::Countdown);
        assert!(app.results.is_empty());
    }

    #[test]
    fn closing_the_window_in_the_outro_keeps_the_result_and_the_silence() {
        let mut app = sung_to_the_end();
        app.request_statistics_quit();
        assert!(app.quit_requested);
        assert_eq!(app.results.len(), 1);
        assert!(app.results_media.is_none());
    }

    #[test]
    fn the_quit_command_of_the_system_saves_like_closing_the_window() {
        let mut app = sung_to_the_end();
        app.statistics.worker = Some(rsing_library::stats::worker::Worker::open(None));
        app.finish_before_exit();
        assert!(app.quit_requested);
        assert_eq!(app.results.len(), 1);
        let worker = app.statistics.worker.as_ref().unwrap();
        assert_eq!(worker.pending(), 0);
        // After the window was closed there is nothing left to do.
        app.finish_before_exit();
        assert_eq!(app.results.len(), 1);
    }

    /// Sing the song on a simulated clock with `voice` (song time to pitch, and
    /// whether the run-up is on), pausing at the given positions.
    fn perform(
        mut session: GameplaySession,
        pauses: &[f64],
        voice: impl Fn(f64, bool) -> Option<f64>,
    ) -> (GameplaySession, usize) {
        const FRAME_MS: f64 = 1_000.0 / 60.0;
        let videos = song_video::Worker::new();
        let clock = session.audio.clock().clone();
        let block_ms = session.engine.block_duration_ms();
        let mut pauses = pauses.iter().copied().peekable();
        let (mut now, mut captured) = (0.0, 0.0);
        let mut announced = 0;
        while clock.position_ms() < 45_000.0 {
            // The output moves on in its own buffers, the microphone in its
            // blocks, whatever the song position is.
            now += FRAME_MS;
            clock.advance_ms(FRAME_MS);
            if now - captured >= block_ms {
                captured += block_ms;
                let heard = clock.position_ms() - session.engine.mic_delay_ms();
                let run_up = session
                    .playback
                    .continues_at_ms
                    .is_some_and(|goal| heard < goal);
                session.engine.record_pitch(0, voice(heard, run_up));
            }
            session.engine.update(&session.voices);
            let live = session.engine.live_scores();
            session.engine.feedback.advance(FRAME_MS, &live);
            announced += session
                .engine
                .feedback
                .events()
                .iter()
                .filter(|event| event.age_ms == FRAME_MS)
                .count();
            if pauses.next_if(|at| clock.position_ms() >= *at).is_some() {
                session.toggle_pause(&videos);
                assert!(session.paused);
                session.toggle_pause(&videos);
            }
        }
        (session, announced)
    }

    /// Holds every note one block longer, so that the phase of the blocks does
    /// not matter.
    fn singer(song: &rsing_format::Song) -> impl Fn(f64, bool) -> Option<f64> {
        use rsing_ui::sheet::{active_pitch, note_timings};
        let notes = note_timings(song);
        move |ms, _| active_pitch(ms, &notes).or_else(|| active_pitch(ms - 50.0, &notes))
    }

    #[test]
    fn a_pause_neither_scores_twice_nor_costs_points() {
        let beats = |result: &rsing_scoring::PlayerResult| -> Vec<_> {
            let notes = result.note_results.iter();
            notes.map(|n| (n.coverage, n.hit, n.complete)).collect()
        };
        let song = long_session().song;
        let (whole, comments) = perform(long_session(), &[], singer(&song));
        let expected = whole.engine.results(&whole.voices).remove(0);
        assert_eq!(expected.score, 10_000);
        assert!(comments > 0);
        for pauses in [
            vec![20_100.0],
            vec![20_500.0, 40_300.0],
            // Again during the run-up, and right behind a note.
            vec![20_500.0, 18_500.0, 20_100.0, 41_150.0],
        ] {
            let (session, repeated) = perform(long_session(), &pauses, singer(&song));
            let result = session.engine.results(&session.voices).remove(0);
            assert_eq!(result.score, expected.score, "{pauses:?}");
            assert_eq!(beats(&result), beats(&expected), "{pauses:?}");
            assert_eq!(repeated, comments, "{pauses:?}");

            // Silence during the run-up costs nothing either.
            let sing = singer(&song);
            let (session, _) = perform(long_session(), &pauses, |ms, run_up| {
                sing(ms, run_up).filter(|_| !run_up)
            });
            assert_eq!(session.engine.live_scores(), [10_000], "{pauses:?}");
        }
        // Whoever missed a note cannot repair it with a pause.
        let sing = singer(&song);
        let late = |ms: f64, _: bool| sing(ms, false).filter(|_| ms >= 20_500.0);
        let (session, _) = perform(long_session(), &[], late);
        let once = session.engine.live_scores();
        let caught_up = std::cell::Cell::new(false);
        let (session, _) = perform(long_session(), &[20_800.0], |ms, run_up| {
            caught_up.set(caught_up.get() || run_up);
            sing(ms, false).filter(|_| ms >= 20_500.0 || caught_up.get())
        });
        assert!(caught_up.get());
        assert_eq!(session.engine.live_scores(), once);
    }

    #[test]
    fn the_song_stands_still_while_the_number_counts_after_a_pause() {
        let mut session = long_session();
        session.audio_started = true;
        let videos = song_video::Worker::new();
        session.audio.seek(20_500.0);
        session.toggle_pause(&videos);
        assert!(!session.runs());
        session.count(100.0);
        assert_eq!(session.playback.count_ms, None, "a pause counts nothing");
        session.toggle_pause(&videos);
        let start = session.audio.position_ms();
        assert!(!session.paused && !session.runs());
        assert!(!session.audio.is_playing());
        for _ in 0..29 {
            session.count(100.0);
        }
        assert!(!session.runs() && !session.audio.is_playing());
        assert_eq!(session.audio.position_ms(), start);
        // Another pause in the middle of it: the count begins again at the same place.
        session.toggle_pause(&videos);
        session.toggle_pause(&videos);
        assert_eq!(session.playback.count_ms, Some(COUNT_MS));
        assert_eq!(session.audio.position_ms(), start);
        // A picture that comes late does not swallow the number.
        session.count(60_000.0);
        assert!(!session.runs());
        for _ in 0..29 {
            session.count(100.0);
        }
        assert!(session.runs(), "now the song goes on");
        assert!(session.run_up().is_some(), "and runs up to the old place");

        // After the last note nobody has to get ready.
        let mut app = sung_to_the_end();
        if let Screen::Gameplay(session) = &mut app.screen {
            session.audio_started = true;
            session.toggle_pause(&videos);
            session.toggle_pause(&videos);
            assert!(session.runs());
        }
    }

    #[test]
    fn a_song_continues_three_seconds_before_the_place_where_singing_goes_on() {
        let mut app = app_with(&long_session().song);
        app.screen = Screen::Gameplay(Box::new(long_session()));
        let run_up = |app: &App| match &app.screen {
            Screen::Gameplay(s) => (s.audio.position_ms(), s.run_up()),
            Screen::None => panic!("no song"),
        };
        let seek = |app: &App, ms| match &app.screen {
            Screen::Gameplay(s) => s.audio.seek(ms),
            Screen::None => panic!("no song"),
        };
        seek(&app, 20_500.0);
        app.key_down(KeyCode::Space, None);
        assert_eq!(run_up(&app), (20_500.0, None));
        app.key_down(KeyCode::Space, None);
        let (start, goal) = run_up(&app);
        let goal = goal.unwrap();
        // One microphone delay and one block before the pause.
        assert!((20_250.0..20_260.0).contains(&goal));
        assert_eq!(start, (goal - 3_000.0).floor());
        // The leave dialog does the same, but not once more.
        seek(&app, 19_000.0);
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(run_up(&app), (start, Some(goal)));
        // The run-up is over at its goal.
        seek(&app, 20_300.0);
        assert_eq!(run_up(&app).1, None);

        // Never before the place where the song or Medley excerpt began ...
        if let Screen::Gameplay(session) = &mut app.screen {
            session.playback.start_ms = 19_000.0;
        }
        app.key_down(KeyCode::Space, None);
        app.key_down(KeyCode::Space, None);
        assert_eq!(run_up(&app).0, 19_000.0);
        seek(&app, 19_100.0);
        app.key_down(KeyCode::Space, None);
        app.key_down(KeyCode::Space, None);
        assert_eq!(run_up(&app).0, 19_000.0);
        // ... and not in the outro, where nothing is left to sing.
        let mut app = sung_to_the_end();
        app.key_down(KeyCode::Space, None);
        app.key_down(KeyCode::Space, None);
        assert_eq!(run_up(&app), (45_000.0, None));
    }

    #[test]
    fn shortcuts_of_the_system_are_not_game_keys() {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.game.state = AppState::SongSelect;
        app.modifiers = ModifiersState::SUPER;
        app.keyboard(KeyCode::KeyM, Some('m'));
        assert_eq!(app.song_select.filter, "");
        app.modifiers = ModifiersState::empty();
        app.keyboard(KeyCode::KeyM, Some('m'));
        assert_eq!(app.song_select.filter, "m");

        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        app.modifiers = ModifiersState::SUPER;
        let difficulty = app.settings.difficulty.clone();
        app.keyboard(KeyCode::KeyD, Some('d'));
        app.keyboard(KeyCode::KeyS, Some('s'));
        assert_eq!(app.settings.difficulty, difficulty);
        assert!(matches!(&app.screen, Screen::Gameplay(s) if s.audio.position_ms() == 0.0));
    }
}
