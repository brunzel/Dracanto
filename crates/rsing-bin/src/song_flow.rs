//! Leaving, pausing and resuming a song.
use super::*;
use rsing_format::Part;
use rsing_library::SingingPrefs;
use rsing_ui::trim;

/// Only sound and video replay these seconds before the frozen playhead.
const RUN_UP_MS: f64 = 3_000.0;
const PAUSE_FADE_MS: f32 = 160.0;
const RESUME_FADE_MS: f32 = 300.0;

impl Playback {
    /// Keep notes, lyrics and progress at the cut until the output catches up.
    /// Apply any display calibration to this time, never to the scoring boundary.
    pub(super) fn stage_ms(&self, media_ms: f64) -> f64 {
        self.paused_at_ms.map_or(media_ms, |at| at.max(media_ms))
    }
}

impl GameplaySession {
    pub(super) fn toggle_pause(&mut self, videos: &song_video::Worker) {
        self.paused = !self.paused;
        if self.paused {
            self.freeze(videos);
        } else {
            self.resume(videos);
        }
    }

    pub(super) fn pause_for_exit_confirmation(&mut self, videos: &song_video::Worker) {
        if !self.paused {
            self.freeze(videos);
        }
    }

    /// Return to an existing user pause, or continue the song.
    pub(super) fn resume_from_exit_confirmation(&mut self, videos: &song_video::Worker) {
        if !self.paused {
            self.resume(videos);
        }
    }

    fn freeze(&mut self, videos: &song_video::Worker) {
        // Only the sound fades out. Neither the song clock nor the score
        // advances through the tail.
        self.audio.pause_faded(PAUSE_FADE_MS);
        let at = self.audio.position_ms();
        if !self.resuming() {
            let captured = rsing_platform::mic::clock_ms();
            let sound = self.mic.read_blocks();
            self.hear_inputs(&sound);
            self.engine.pause_at(at, captured);
            self.playback.paused_at_ms = Some(at);
        }
        self.playback.lead_in = false;
        // A medley can still be counting down to its first note.
        let goal = self.playback.continues_at_ms.map_or(at, |old| old.max(at));
        self.playback.continues_at_ms = Some(goal);
        self.prepare_run_up(videos);
    }

    fn rewind_ms(&self) -> Option<f64> {
        let start = (self.playback.continues_at_ms? - RUN_UP_MS).max(self.playback.start_ms);
        (start < self.audio.position_ms() && !self.engine.all_decided()).then_some(start)
    }

    /// Keep the last picture on the pause screen and use the decoder for
    /// the first frames of the run-up, even if video settings change.
    pub(super) fn prepare_run_up(&mut self, videos: &song_video::Worker) -> bool {
        let (Some(start), Some(path)) = (self.rewind_ms(), &self.playback.video_path) else {
            return false;
        };
        let prepared =
            song_video::Prepared::new(videos, path.clone(), self.playback.video_gap_ms, start);
        self.video = Some(prepared.slot);
        self.playback.resume_video = true;
        true
    }

    pub(super) fn video_layer(
        &mut self,
        clock_ms: f64,
        playing: bool,
    ) -> Option<song_video::Layer> {
        if self.playback.resume_video {
            if !playing || self.video.as_mut().is_some_and(song_video::Slot::opening) {
                return self.playback.picture.last();
            }
            if let Some(video) = self.video.as_mut().and_then(song_video::Slot::ready) {
                video.follow_clock(self.audio.clock().clone());
            }
            self.playback.resume_video = false;
        }
        self.playback.picture.layer(&mut self.video, clock_ms)
    }

    /// The count and video follow the actual sound. No seek, flush or
    /// detector reset is needed when the singers reach the entry.
    fn resume(&mut self, videos: &song_video::Worker) {
        self.drain_pause();
        self.engine.interrupt();
        if let Some(start) = self.rewind_ms() {
            if !self.playback.resume_video {
                self.prepare_run_up(videos);
            }
            self.audio.seek(start);
            self.playback.picture.skip(start);
        }
        if let Some(at) = self.playback.paused_at_ms {
            self.engine.resume_at(at);
        }
        if self.playback.karaoke_wait_ms.is_none() {
            self.audio.resume_faded(RESUME_FADE_MS);
        }
    }

    pub(super) fn drain_pause(&mut self) {
        let blocks = self.mic.read_blocks();
        let now = rsing_platform::mic::clock_ms();
        self.engine
            .pending_input(now, &blocks, &self.mic.read_remote());
    }

    /// The transport also runs during the count. The contest, recording
    /// and skip controls wait until the entry.
    pub(super) fn resuming(&self) -> bool {
        self.playback
            .paused_at_ms
            .is_some_and(|at| self.audio.position_ms() < at)
    }

    /// The number follows the moving media while the words stay in place.
    pub(super) fn entry(&self, shown_ms: f64, visible: bool) -> (Option<f64>, Option<f64>) {
        let goal = self
            .playback
            .continues_at_ms
            .filter(|&ms| visible && ms > shown_ms);
        // A pause early in a medley intro can leave more than three
        // seconds until the first note. Never hold a number on screen.
        // Allow one millisecond for rounding the seek to a sample boundary.
        let left = goal.map(|ms| ms - shown_ms).and_then(|left| {
            if self.playback.lead_in {
                Some(left)
            } else {
                (left <= RUN_UP_MS + 1.0).then_some(left.min(RUN_UP_MS))
            }
        });
        (goal, left)
    }

    /// Only the initial karaoke lyrics can hold up the start of playback.
    pub(super) fn wait_for_words(&mut self, dt_ms: f64) {
        let Some(left) = self.playback.karaoke_wait_ms else {
            return;
        };
        let left = left - dt_ms.clamp(0.0, 100.0);
        self.playback.karaoke_wait_ms = Some(left).filter(|left| *left > 0.0);
        if self.playback.karaoke_wait_ms.is_none() {
            self.audio.resume();
        }
    }

    pub(super) fn runs(&self) -> bool {
        !self.paused && self.playback.karaoke_wait_ms.is_none()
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
        let leaves = self.playback.skippable && self.audio_started && !self.resuming();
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
                let during_count = session.resuming();
                let captured_ms = rsing_platform::mic::clock_ms();
                session.toggle_pause(&videos);
                assert!(session.paused);
                if !during_count {
                    // Finish delivering the sound sung before Pause. These
                    // blocks are still in flight when the output clock stops.
                    let delay = session.engine.mic_delay_of(0);
                    let mut blocks = Vec::new();
                    let mut age_ms = 0.1;
                    while age_ms < delay {
                        let pitch = voice(clock.position_ms() - age_ms, false);
                        let sound = (0..session.engine.block_size)
                            .map(|i| {
                                let Some(p) = pitch else { return 0.0 };
                                let hz = 261.625565 * 2.0_f64.powf(p / 12.0);
                                (0.3 * (std::f64::consts::TAU * hz * i as f64 / 44_100.0).sin())
                                    as f32
                            })
                            .collect();
                        blocks.push(rsing_platform::mic::Block { sound, age_ms });
                        age_ms += block_ms;
                    }
                    blocks.reverse();
                    session
                        .engine
                        .pending_input(captured_ms + delay, &[blocks], &[]);
                }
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
    fn lyrics_and_note_progress_stay_at_the_cut_even_on_another_pause() {
        use rsing_ui::lyrics::{build_line_lyric, current_line_index};
        let videos = song_video::Worker::new();
        let mut session = long_session();
        let chart = rsing_format::parse_song(
            "#BPM:120\n#GAP:0\n: 0 16 0 one\n- 16\n: 16 16 2 two\n- 32\n: 32 16 3 three\nE\n",
        );
        let lines = &chart.lines;
        let (_, notes) = build_line_lyric(&lines[2], 120.0, 0.0, false);
        let at = |ms| {
            (
                current_line_index(lines, 120.0, 0.0, ms),
                notes[0].progress_at(ms),
            )
        };
        let clock = session.audio.clock().clone();
        session.audio.seek(4_500.0);
        assert_eq!(at(clock.position_ms()), (2, 0.25));
        for _ in 0..2 {
            session.toggle_pause(&videos);
            assert_eq!(session.playback.paused_at_ms, Some(4_500.0));
            session.toggle_pause(&videos);
            assert_eq!(clock.position_ms(), 1_500.0);
            for now in [1_500.0, 2_500.0, 3_999.0, 4_499.0] {
                clock.set_position_ms(now);
                assert_eq!(at(session.playback.stage_ms(now)), (2, 0.25));
                assert_eq!(session.entry(now, true).1, Some(4_500.0 - now));
            }
        }
        assert_eq!(at(session.playback.stage_ms(4_500.0)), (2, 0.25));
        assert_eq!(at(session.playback.stage_ms(5_000.0)), (2, 0.5));
    }

    #[test]
    fn the_count_after_a_pause_follows_the_sound_and_never_holds_it_up() {
        let mut session = long_session();
        let videos = song_video::Worker::new();
        let clock = session.audio.clock().clone();
        session.audio.seek(20_500.0);
        session.toggle_pause(&videos);
        assert!(!session.runs());
        session.toggle_pause(&videos);
        let start = clock.position_ms();
        let goal = session.run_up().unwrap();
        assert!(session.runs() && session.resuming());
        assert_eq!(session.entry(start, true), (Some(goal), Some(RUN_UP_MS)));
        assert_eq!(session.entry(start, false), (None, None));

        // A slow frame cannot advance the number. The audio buffers do.
        session.wait_for_words(60_000.0);
        assert_eq!(session.audio.position_ms(), start);
        clock.advance_ms(1_200.0);
        let (_, remaining) = session.entry(clock.display_ms(), true);
        assert!((1_800.0..1_801.0).contains(&remaining.unwrap()));
        // A second pause in the count starts at the same place.
        session.toggle_pause(&videos);
        session.toggle_pause(&videos);
        assert_eq!(clock.position_ms(), start);
        assert_eq!(session.run_up(), Some(goal));
        clock.set_position_ms(goal);
        assert_eq!(session.entry(clock.display_ms(), true), (None, None));
        assert!(session.runs() && !session.resuming());

        // A short intro only counts the part that can actually be replayed.
        let mut early = long_session();
        early.audio.seek(1_200.0);
        early.toggle_pause(&videos);
        early.toggle_pause(&videos);
        assert_eq!(early.audio.position_ms(), 0.0);
        assert_eq!(early.entry(0.0, true).1, Some(1_200.0));
        assert!(early.skip_target().is_none());
        early.audio.clock().advance_ms(1_200.0);
        assert!(early.skip_target().is_some());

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
    fn pausing_in_a_long_medley_intro_neither_jumps_forward_nor_holds_the_three() {
        let mut session = long_session();
        let videos = song_video::Worker::new();
        session.playback.start_ms = 12_000.0;
        session.playback.lead_in = true;
        session.playback.continues_at_ms = Some(20_000.0);
        session.audio.seek(13_000.0);
        session.toggle_pause(&videos);
        session.toggle_pause(&videos);
        assert_eq!(session.audio.position_ms(), 13_000.0);
        assert_eq!(session.entry(13_000.0, true), (Some(20_000.0), None));
        assert_eq!(session.entry(17_000.0, true).1, Some(3_000.0));
        assert_eq!(session.entry(18_000.0, true).1, Some(2_000.0));
        assert_eq!(session.entry(20_000.0, true), (None, None));
    }

    fn test_clip(folder: &std::path::Path) -> PathBuf {
        let path = folder.join("frames.y4m");
        let mut clip = b"YUV4MPEG2 W32 H24 F25:1 Ip A1:1 C420jpeg\n".to_vec();
        for n in 0..750 {
            clip.extend(b"FRAME\n");
            clip.extend([n as u8; 32 * 24 * 3 / 2]);
        }
        std::fs::write(&path, clip).unwrap();
        path
    }

    #[test]
    fn video_decodes_the_rewind_during_pause_and_follows_audio_through_the_count() {
        use std::time::{Duration, Instant};
        let folder = tempfile::tempdir().unwrap();
        let path = test_clip(folder.path());
        let videos = song_video::Worker::new();
        let mut session = long_session();
        let clock = session.audio.clock().clone();
        let gap = 240.0;
        session.playback.video_path = Some(path.clone());
        session.playback.video_gap_ms = gap;
        session.audio.seek(20_500.0);
        session.video = Some(videos.open(path, clock.clone(), gap, clock.position_ms()));
        let wait_for = |ready: &mut dyn FnMut() -> bool| {
            let deadline = Instant::now() + Duration::from_secs(5);
            while !ready() {
                assert!(Instant::now() < deadline, "video did not reach the song");
                std::thread::sleep(Duration::from_millis(2));
            }
        };
        let close = |ts: f64, song: f64| (ts - song - gap).abs() <= 40.0;
        let frame = |s: &mut GameplaySession, playing| {
            s.video_layer(clock.display_ms(), playing)
                .map(|p| p.frame.ts_ms)
        };
        wait_for(&mut || frame(&mut session, true).is_some_and(|ts| close(ts, clock.display_ms())));
        let still = session.playback.picture.last().unwrap().frame.ts_ms;
        session.toggle_pause(&videos);
        let start = session.rewind_ms().unwrap();
        wait_for(&mut || {
            session
                .video
                .as_mut()
                .unwrap()
                .ready()
                .and_then(|video| video.frame_for(start))
                .is_some_and(|f| close(f.ts_ms, start))
        });
        assert_eq!(frame(&mut session, false), Some(still));
        session.toggle_pause(&videos);
        assert!(close(
            frame(&mut session, true).unwrap(),
            clock.display_ms()
        ));
        // Continue beyond the initial five seconds of decoded pictures.
        for _ in 0..7 {
            clock.advance_ms(1_000.0);
            wait_for(&mut || {
                frame(&mut session, true).is_some_and(|ts| close(ts, clock.display_ms()))
            });
        }
        assert!(!session.resuming());
    }

    #[test]
    #[ignore = "needs an audio output device"]
    fn the_output_device_drives_the_video_and_count_after_a_pause() {
        use std::time::{Duration, Instant};
        let folder = tempfile::tempdir().unwrap();
        let videos = song_video::Worker::new();
        let mut session = long_session();
        session.playback.video_path = Some(test_clip(folder.path()));
        session
            .audio
            .load_decoded(Arc::new(rsing_audio::DecodedAudio {
                samples: vec![0.0; 30 * 44_100],
                channels: 1,
                sample_rate: 44_100,
            }));
        session.audio.seek(20_000.0);
        session.audio.start();
        let clock = session.audio.clock().clone();
        let deadline = Instant::now() + Duration::from_secs(12);
        let next = || {
            assert!(Instant::now() < deadline, "output device did not advance");
            std::thread::sleep(Duration::from_millis(10));
        };
        while clock.position_ms() < 20_500.0 {
            assert!(session.audio.is_playing(), "audio device unavailable");
            next();
        }
        session.toggle_pause(&videos);
        let paused = clock.position_ms();
        std::thread::sleep(Duration::from_millis(800));
        assert_eq!(clock.position_ms(), paused);
        session.toggle_pause(&videos);
        let goal = session.run_up().unwrap();
        let mut numbers = Vec::new();
        let mut worst_ms = 0.0_f64;
        while clock.display_ms() < goal + 350.0 {
            next();
            let now = clock.display_ms();
            let layer = session.video_layer(now, true).expect("preloaded picture");
            assert_eq!(session.playback.stage_ms(now), now.max(paused));
            worst_ms = worst_ms.max((layer.frame.ts_ms - now).abs());
            if let Some(left) = session.entry(now, true).1 {
                let number = rsing_ui::run_up::number(left);
                if numbers.last() != Some(&number) {
                    numbers.push(number);
                }
            }
        }
        eprintln!("Largest frame time difference from audio display clock: {worst_ms:.2} ms");
        assert!(worst_ms <= 40.0);
        assert_eq!(numbers, [3, 2, 1]);
        assert!(session.runs() && !session.resuming());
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
        assert_eq!(goal, 20_500.0);
        assert_eq!(start, (goal - 3_000.0).floor());
        // The leave dialog does the same, but not once more.
        seek(&app, 19_000.0);
        app.key_down(KeyCode::Escape, None);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(run_up(&app), (start, Some(goal)));
        // The run-up is over at its goal.
        seek(&app, 20_500.0);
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
