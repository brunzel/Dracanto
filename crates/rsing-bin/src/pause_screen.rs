//! The pause screen in the application: its keys, its quick settings and how it
//! leaves.
use super::*;
use rsing_ui::pause::{self, PauseRow, PauseScene, EXIT_MS};
use rsing_ui::ConfirmChoice;

#[derive(Default)]
pub(super) struct PauseScreen {
    pub row: PauseRow,
    /// What was shown last: it leaves softly while the song already goes on.
    last: Option<PauseScene>,
    leaving_ms: f64,
}

impl PauseScreen {
    /// The scene to draw and its opacity; `shown` while the song is paused.
    fn update(
        &mut self,
        shown: Option<PauseScene>,
        singing: bool,
        dt_ms: f64,
    ) -> Option<(PauseScene, f32)> {
        if let Some(scene) = shown {
            self.leaving_ms = 0.0;
            self.last = Some(scene.clone());
            return Some((scene, 1.0));
        }
        self.leaving_ms += dt_ms.clamp(0.0, 100.0);
        if !singing || self.leaving_ms >= EXIT_MS || rsing_ui::motion::policy().reduced() {
            self.last = None;
        }
        let left = 1.0 - self.leaving_ms / EXIT_MS;
        self.last.clone().map(|scene| (scene, left as f32))
    }
}

impl App {
    /// Every dialog opens on the choice that changes nothing.
    pub(super) fn reset_dialog_focus(&mut self) {
        self.dialog_focus = Default::default();
        self.pause.row = Default::default();
    }

    /// Keys that only the pause screen knows; true if this was one.
    pub(super) fn pause_key(&mut self, key: KeyCode) -> bool {
        let row = self.pause.row;
        let singers = match &self.screen {
            Screen::Gameplay(session) => session.num_players,
            Screen::None => 1,
        };
        match key {
            KeyCode::ArrowUp => self.pause.row = row.step(-1, singers),
            KeyCode::ArrowDown => self.pause.row = row.step(1, singers),
            KeyCode::ArrowLeft if row != PauseRow::Buttons => self.change_pause_setting(row, -1),
            KeyCode::ArrowRight if row != PauseRow::Buttons => self.change_pause_setting(row, 1),
            // Goes on behind the last button and returns to the first one.
            KeyCode::Tab if row == PauseRow::Vocals => self.reset_dialog_focus(),
            KeyCode::Tab
                if row != PauseRow::Buttons || self.dialog_focus == ConfirmChoice::Abort =>
            {
                self.pause.row = row.step(1, singers);
            }
            KeyCode::KeyE => self.open_song_settings(),
            KeyCode::KeyK => return self.stage_key(key),
            // Behind the last song of a list there is none, and it does not mean "No".
            KeyCode::KeyN if self.game.session.karaoke => {
                return self.karaoke.queue.next().is_none();
            }
            // There is nothing to confirm: values apply at once.
            KeyCode::Enter | KeyCode::NumpadEnter => return row != PauseRow::Buttons,
            _ => return false,
        }
        true
    }

    /// Change a setting without losing the song. It applies at once and stays.
    pub(super) fn change_pause_setting(&mut self, row: PauseRow, delta: i32) {
        self.pause.row = row;
        if delta == 0 {
            return;
        }
        match row {
            PauseRow::Buttons => return,
            PauseRow::Vocals => {
                return self.adjust_vocals(i64::from(delta) * rsing_library::SONG_VOLUME_STEP)
            }
            PauseRow::MicDelay(player) => {
                let Some(input) = self.player_inputs.of(player) else {
                    return;
                };
                let old = phones::delay_of(&self.settings, Some(input));
                let new = old + i64::from(delta) * rsing_library::MIC_DELAY_STEP_MS;
                phones::set_delay(&mut self.settings, input, new);
                self.follow_song_mics();
            }
            PauseRow::LyricsSize => self.settings.lyrics_large = !self.settings.lyrics_large,
        }
        self.save_settings();
    }

    /// What the pause screen shows in this frame, if it is there.
    pub(super) fn update_pause(&mut self, dt_ms: f64) -> Option<(PauseScene, f32)> {
        let singing = self.game.state == AppState::Gameplay;
        let shown = match &self.screen {
            Screen::Gameplay(session) if singing && session.paused => {
                Some(self.pause_scene(session))
            }
            _ => None,
        };
        self.pause.update(shown, singing, dt_ms)
    }

    fn pause_scene(&self, session: &GameplaySession) -> PauseScene {
        let start = session.playback.start_ms;
        let end = (session.playback.end_ms)
            .or(session.audio_duration_ms)
            .unwrap_or_else(|| session.audio.duration_ms());
        let medley = &self.medley;
        // The same points as on the cards, and only where those show them.
        let referee = self.contest.referee();
        let points = referee.map_or_else(|| session.engine.live_scores(), |r| r.points());
        let hidden = self.hidden_parts().scores;
        let points = points.into_iter().map(|score| (!hidden).then_some(score));
        let names = session.names.iter().cloned();
        PauseScene {
            title: session.song.metadata.title.clone(),
            artist: session.song.metadata.artist.clone(),
            note: if let Some(note) = self.gamepad.pause_note() {
                note.into()
            } else if let Some(place) = self.karaoke.queue.place() {
                rsing_ui::karaoke::place_label(place)
            } else if medley.enabled {
                let year = session.song.metadata.year;
                song_start::medley_place(medley.played, medley.total, year)
            } else {
                String::new()
            },
            has_cover: self.song_pictures.has_cover(),
            elapsed_ms: session.playback.stage_ms(session.audio.position_ms()) - start,
            total_ms: end - start,
            singers: names.zip(points).collect(),
            // Not those of the stopped stage: the notice goes when it is solved.
            mics: session.mic.states(),
            mic_delays: (0..session.num_players)
                .map(|player| self.player_inputs.of(player))
                .map(|input| input.map(|input| phones::delay_of(&self.settings, Some(input))))
                .collect(),
            lyrics_large: self.settings.lyrics_large,
            vocals: session.audio.vocal_status(),
            row: self.pause.row,
        }
    }
}

/// Draw the pause screen over the frozen stage, and return the place of the
/// cover. With an `alpha` below one it is leaving and takes no input.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    scene: &PauseScene,
    alpha: f32,
    focus: ConfirmChoice,
    controls: mouse::GameplayControls,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Option<(Rect, f32)> {
    let targets = hits.len();
    let start = list.items.len();
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(pause::DARKNESS));
    rsing_ui::motion::mark_dialog(list.items.len());
    pause::draw(scene, text, gpu, list, w, h, hits);
    let selected = (scene.row == PauseRow::Buttons).then_some(focus);
    let resume = rsing_ui::pad::caption("P", tr("Resume"));
    let buttons: Vec<_> = choices(controls)
        .into_iter()
        .map(|choice| match choice {
            ConfirmChoice::Resume => (resume.as_str(), Command::Pause, choice),
            ConfirmChoice::Restart => (tr("Restart"), Command::Restart, choice),
            ConfirmChoice::NextSong => (tr("Next song"), Command::NextSong, choice),
            ConfirmChoice::Settings => (tr("Settings"), Command::Settings, choice),
            // There is no question behind it, so it says where it leads.
            ConfirmChoice::Abort if controls.karaoke => {
                (tr("Song selection"), Command::Back, choice)
            }
            ConfirmChoice::Abort => (tr("Leave"), Command::Back, choice),
        })
        .collect();
    let singers = scene.singers.len();
    let rects = pause::buttons(buttons.len(), singers, w, h);
    mouse::draw_buttons(rects, &buttons, selected, gpu, text, list, w, h, hits);
    if alpha < 1.0 {
        hits.truncate(targets);
        rsing_ui::motion::take_focus();
        list.present_since(start, [0.0; 2], alpha);
    }
    (scene.has_cover).then(|| (pause::cover(singers, w, h), alpha))
}

/// The buttons of the pause screen, from left to right.
pub(super) fn choices(controls: mouse::GameplayControls) -> Vec<ConfirmChoice> {
    use ConfirmChoice::{Abort, NextSong, Restart, Resume, Settings};
    let mut choices = vec![Resume, Restart, NextSong, Settings, Abort];
    choices.retain(|choice| match choice {
        Restart => controls.restart,
        NextSong => controls.next,
        _ => true,
    });
    choices
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};

    fn paused() -> App {
        let session = long_session();
        let mut app = app_with(&session.song);
        session.audio.seek(20_500.0);
        app.screen = Screen::Gameplay(Box::new(session));
        app.key_down(KeyCode::KeyP, None);
        assert!(app.user_paused());
        app
    }

    fn session(app: &App) -> &GameplaySession {
        match &app.screen {
            Screen::Gameplay(session) => session,
            Screen::None => panic!("no song"),
        }
    }

    #[test]
    fn rows_are_reached_with_up_and_down_and_the_buttons_keep_their_keys() {
        let mut app = paused();
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.pause.row, PauseRow::MicDelay(0));
        // Enter confirms nothing here, and the song stays paused.
        app.key_down(KeyCode::Enter, None);
        assert!(app.user_paused());
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.pause.row, PauseRow::LyricsSize);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.pause.row, PauseRow::Vocals);
        app.key_down(KeyCode::ArrowDown, None);
        assert_eq!(app.pause.row, PauseRow::Vocals);
        app.key_down(KeyCode::ArrowUp, None);
        app.key_down(KeyCode::ArrowUp, None);
        app.key_down(KeyCode::ArrowUp, None);
        assert_eq!(app.pause.row, PauseRow::Buttons);
        assert_eq!(app.dialog_focus, ConfirmChoice::Resume);
        app.key_down(KeyCode::ArrowRight, None);
        assert_ne!(app.dialog_focus, ConfirmChoice::Resume);

        // Tab visits everything once.
        app.reset_dialog_focus();
        let mut seen = Vec::new();
        for _ in 0..7 {
            seen.push((app.pause.row, app.dialog_focus));
            app.key_down(KeyCode::Tab, None);
        }
        assert_eq!((app.pause.row, app.dialog_focus), seen[0]);
        assert_eq!(seen[1], (PauseRow::Buttons, ConfirmChoice::Restart));
        assert_eq!(seen[2], (PauseRow::Buttons, ConfirmChoice::Settings));
        assert_eq!(seen[3], (PauseRow::Buttons, ConfirmChoice::Abort));
        assert_eq!(seen[4].0, PauseRow::MicDelay(0));
        assert_eq!(seen[5].0, PauseRow::LyricsSize);
        assert_eq!(seen[6].0, PauseRow::Vocals);

        // Resuming works from every row, and the next pause starts afresh.
        app.key_down(KeyCode::ArrowDown, None);
        app.key_down(KeyCode::Escape, None);
        assert!(!app.user_paused());
        app.key_down(KeyCode::KeyP, None);
        assert_eq!(app.pause.row, PauseRow::Buttons);
        assert_eq!(app.dialog_focus, ConfirmChoice::Resume);
    }

    #[test]
    fn vocal_row_shares_storage_and_live_state_with_shortcuts() {
        let mut app = paused();
        let master = app.settings.singing.song_volume;
        let track = session(&app).audio.attach_backing().unwrap();
        app.change_pause_setting(PauseRow::Vocals, -1);
        let state = app.update_pause(16.).unwrap().0;
        assert_eq!(state.vocals.source, rsing_audio::VocalSource::Preparing);
        assert_eq!(state.vocals.level, 95);
        assert_eq!(state.row, PauseRow::Vocals);
        app.key_down(KeyCode::KeyK, None);
        assert_eq!(app.update_pause(16.).unwrap().0.vocals.level, 0);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.settings.singing.vocal_level, 5);
        assert_eq!(session(&app).audio.vocal_status().level, 5);
        app.change_pause_setting(PauseRow::Vocals, 25);
        assert_eq!(app.settings.singing.vocal_level, 100);
        assert_eq!(app.settings.singing.song_volume, master);
        assert!(app.user_paused());
        drop(track);
    }

    #[test]
    fn quick_settings_apply_at_once_and_have_limits() {
        let mut app = paused();
        let radio = ("Radio".to_string(), 0);
        app.player_inputs.note(vec![Some(radio.clone())]);
        app.settings.set_mic_delay(&radio, 20);
        app.follow_song_mics();
        if let Screen::Gameplay(session) = &mut app.screen {
            session.playback.delay_changed = false;
        }
        app.key_down(KeyCode::ArrowDown, None);
        assert!(!session(&app).playback.delay_changed);
        for expected in [10, 0, 0] {
            app.key_down(KeyCode::ArrowLeft, None);
            assert_eq!(app.settings.mic_delay_of(Some(&radio)), expected);
            assert_eq!(session(&app).engine.mic_delay_of(0), expected as f64);
            assert!(session(&app).playback.delay_changed);
        }
        for _ in 0..60 {
            app.key_down(KeyCode::ArrowRight, None);
        }
        let delay = app.settings.mic_delay_of(Some(&radio));
        assert_eq!(delay, rsing_library::MIC_DELAY_MAX_MS);
        app.key_down(KeyCode::ArrowDown, None);
        let large = app.settings.lyrics_large;
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.settings.lyrics_large, !large);
        app.key_down(KeyCode::ArrowLeft, None);
        assert_eq!(app.settings.lyrics_large, large);
        assert!(app.user_paused());
    }

    #[test]
    fn the_pause_changes_the_microphone_of_one_singer_only() {
        let mut app = paused();
        // Nobody knows yet what could be changed.
        app.change_pause_setting(PauseRow::MicDelay(0), 1);
        assert!(app.settings.mic_delays.is_empty());
        let inputs = [0, 1].map(|channel| ("Radio".to_string(), channel));
        app.player_inputs.note(inputs.clone().map(Some).to_vec());
        app.change_pause_setting(PauseRow::MicDelay(1), 3);
        let delays = inputs.map(|input| app.settings.mic_delay_of(Some(&input)));
        assert_eq!(delays, [200, 230]);
        assert_eq!(session(&app).engine.mic_delay_of(0), 200.0);
    }

    #[test]
    fn a_new_delay_moves_the_end_but_not_the_place_where_singing_goes_on() {
        let mut app = paused();
        app.player_inputs.note(vec![Some(("Radio".into(), 0))]);
        app.change_pause_setting(PauseRow::MicDelay(0), 1);
        let place = session(&app).playback.continues_at_ms;
        if let Screen::Gameplay(session) = &mut app.screen {
            // Ends right behind the last note.
            let last = rsing_ui::sheet::note_timings(&session.song)
                .iter()
                .fold(0.0, |end: f64, n| end.max(n.end_ms));
            session.song.metadata.end_ms = Some(last.ceil() as i64);
        }
        app.change_pause_setting(PauseRow::MicDelay(0), 1);
        let end = session(&app).playback.end_ms.unwrap();
        app.change_pause_setting(PauseRow::MicDelay(0), 5);
        assert_eq!(session(&app).playback.end_ms, Some(end + 50.0));
        assert_eq!(session(&app).playback.continues_at_ms, place);

        // A Medley excerpt fades away for longer than any delay.
        app.medley.enabled = true;
        app.medley.end_ms = Some(30_000.0);
        app.change_pause_setting(PauseRow::MicDelay(0), -2);
        assert_eq!(app.medley.end_ms, Some(30_000.0));
    }

    #[test]
    fn the_screen_tells_song_place_and_scores_and_leaves_softly() {
        let mut app = paused();
        if let Screen::Gameplay(session) = &mut app.screen {
            session.playback.start_ms = 500.0;
        }
        let (scene, alpha) = app.update_pause(16.0).unwrap();
        assert_eq!(alpha, 1.0);
        assert_eq!(scene.title, session(&app).song.metadata.title);
        assert_eq!(scene.elapsed_ms, 20_000.0);
        assert_eq!(scene.singers.len(), session(&app).num_players);
        assert!(scene.note.is_empty());
        assert!(scene.singers.iter().all(|(_, score)| score.is_some()));
        app.hidden.scores = true;
        let (secret, _) = app.update_pause(16.0).unwrap();
        assert!(secret.singers.iter().all(|(_, score)| score.is_none()));
        app.hidden.scores = false;
        app.update_pause(16.0);

        app.key_down(KeyCode::Escape, None);
        let (leaving, alpha) = app.update_pause(40.0).unwrap();
        assert!(alpha > 0.5 && alpha < 0.8);
        assert_eq!(
            leaving.elapsed_ms, scene.elapsed_ms,
            "it does not jump back"
        );
        assert!(app.update_pause(40.0).unwrap().1 < alpha);
        assert!(app.update_pause(40.0).is_none());

        // Asking for the way out replaces it at once.
        app.key_down(KeyCode::KeyP, None);
        assert!(app.update_pause(16.0).is_some());
        app.key_down(KeyCode::KeyY, None);
        assert_eq!(app.game.state, AppState::ConfirmExit);
        assert!(app.update_pause(16.0).is_none());
    }

    #[test]
    fn a_contest_always_shows_the_notes_and_keeps_the_setting() {
        use rsing_library::StageView::{Focus, Full, Lyrics};
        let mut app = paused();
        app.key_down(KeyCode::Escape, None);
        app.settings.stage_view = Lyrics;
        assert_eq!(app.stage_view(), Lyrics);
        let names = vec!["A".into(), "B".into()];
        app.contest.game = rsing_ui::challenge::Challenge::new(names, 1, 0).map(Into::into);
        assert_eq!(app.stage_view(), Focus);
        assert_eq!(app.settings.stage_view, Lyrics, "for the next song");
        for expected in [Full, Focus, Full] {
            app.key_down(KeyCode::KeyV, None);
            assert_eq!(app.stage_view(), expected);
        }
        app.contest.game = None;
        app.settings.stage_view = Focus;
        app.key_down(KeyCode::KeyV, None);
        assert_eq!(app.stage_view(), Lyrics);
    }

    #[test]
    fn medley_and_challenge_pause_like_a_single_song_but_cannot_start_again() {
        for medley in [true, false] {
            let mut app = paused();
            if medley {
                (app.medley.enabled, app.medley.played, app.medley.total) = (true, 1, 5);
            } else {
                let names = vec!["A".into(), "B".into()];
                app.contest.game = rsing_ui::challenge::Challenge::new(names, 1, 0).map(Into::into);
            }
            if let Screen::Gameplay(session) = &mut app.screen {
                session.playback.restartable = false;
                session.playback.start_ms = 18_500.0;
            }
            let note = app.update_pause(16.0).unwrap().0.note;
            assert_eq!(note, if medley { "Medley 2/5" } else { "" });
            app.key_down(KeyCode::KeyR, None);
            assert!(app.user_paused());
            for next in [ConfirmChoice::Settings, ConfirmChoice::Abort] {
                app.key_down(KeyCode::ArrowRight, None);
                assert_eq!(app.dialog_focus, next);
            }
            app.key_down(KeyCode::Escape, None);
            // The run-up never leaves the excerpt.
            assert_eq!(session(&app).audio.position_ms(), 18_500.0);
            assert!(session(&app).run_up().is_some());
        }
    }

    #[test]
    fn the_mouse_selects_and_changes_the_quick_settings() {
        let mut app = paused();
        let radio = ("Radio".to_string(), 0);
        app.player_inputs.note(vec![Some(radio.clone())]);
        app.settings.set_mic_delay(&radio, 100);
        app.hit_screen = Some(AppState::Gameplay);
        let place = Rect::new(0.0, 0.0, 40.0, 40.0);
        app.hit_regions = vec![HitRegion::new(
            place,
            Action::PauseSetting(PauseRow::MicDelay(0), 1),
        )];
        app.mouse_move([20.0, 20.0]);
        assert_eq!(app.pause.row, PauseRow::MicDelay(0));
        app.mouse_button(winit::event::MouseButton::Left, true);
        app.mouse_button(winit::event::MouseButton::Left, false);
        assert_eq!(app.settings.mic_delay_of(Some(&radio)), 110);
        app.hit_screen = Some(AppState::Gameplay);
        app.hit_regions = vec![HitRegion::new(place, Action::Command(Command::Pause))];
        app.mouse_move([21.0, 20.0]);
        assert_eq!(app.pause.row, PauseRow::Buttons);
        assert_eq!(app.dialog_focus, ConfirmChoice::Resume);
    }
}
