//! The results screen in the app: opening the show, the next step, and the hint
//! that another microphone delay would fit better.

use super::*;
use rsing_ui::results::{BetterDelay, DelayOffer, NextStep};
use std::sync::mpsc::{channel, Receiver, TryRecvError};

#[derive(Default)]
pub(super) struct ResultsScreen {
    pub round: Option<rsing_ui::results::RoundResult>,
    pub review: rsing_ui::performance::Review,
    pub focus: NextStep,
    pub delay: DelayHint,
    pub pages: results_pages::Pages,
}

/// Device name and channel of a microphone.
type Input = (String, i64);

/// Compares the finished singing with other microphone delays, off the UI
/// thread. It only ever suggests.
#[derive(Default)]
pub(super) struct DelayHint {
    pub offer: Option<DelayOffer>,
    /// The microphones of the offer.
    inputs: Vec<Input>,
    pending: Option<Receiver<Vec<(Input, BetterDelay)>>>,
    /// Whoever leaves an offer alone is not asked again in this session.
    refused: bool,
}

impl DelayHint {
    /// The previous results are gone, and with them what was offered there.
    fn close(&mut self) {
        self.refused |= self.offer.take().is_some_and(|offer| !offer.applied);
        self.pending = None;
    }

    /// `inputs` has the microphone of every player, as far as it is known.
    fn examine(&mut self, session: GameplaySession, inputs: Vec<Option<Input>>) {
        if self.refused {
            return;
        }
        let GameplaySession {
            voices,
            engine,
            names,
            ..
        } = session;
        // Those who sang into the same microphone share its delay.
        let mut mics: Vec<(Input, Vec<usize>)> = Vec::new();
        for (player, input) in inputs.into_iter().enumerate() {
            let Some(input) = input else { continue };
            match mics.iter_mut().find(|(known, _)| *known == input) {
                Some((_, players)) => players.push(player),
                None => mics.push((input, vec![player])),
            }
        }
        let (send, receive) = channel();
        let worker = std::thread::Builder::new().name("delay-fit".into());
        let spawned = worker.spawn(move || {
            let several = mics.len() > 1;
            let better = mics.into_iter().filter_map(|(input, players)| {
                let counted = players.iter().filter(|&&player| !engine.uncounted[player]);
                let singers: Vec<_> = counted
                    .map(|&player| rsing_scoring::delay_fit::Singer {
                        song: &voices[engine.voice_of()[player]].song,
                        samples: &engine.samples[player],
                        difficulty: engine.difficulties()[player],
                        behind_ms: engine.behind_ms(player),
                    })
                    .collect();
                let change = rsing_scoring::delay_fit::fit_delay(&singers)?;
                let old_ms = engine.mic_delay_of(players[0]).round() as i64;
                let new_ms = old_ms + change;
                // A delay that cannot be set must have another reason.
                if !(0..=rsing_library::MIC_DELAY_MAX_MS).contains(&new_ms) {
                    return None;
                }
                let names = players.iter().filter_map(|&player| names.get(player));
                let names: Vec<_> = names.filter(|_| several).map(String::as_str).collect();
                let better = BetterDelay {
                    singers: names.join(", "),
                    old_ms,
                    new_ms,
                };
                Some((input, better))
            });
            let _ = send.send(better.collect());
        });
        if spawned.is_ok() {
            self.pending = Some(receive);
        }
    }

    pub fn poll(&mut self) {
        let Some(receive) = &self.pending else {
            return;
        };
        let better = match receive.try_recv() {
            Ok(better) => better,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.pending = None;
        let (inputs, mics): (Vec<_>, Vec<_>) = better.into_iter().unzip();
        self.inputs = inputs;
        self.offer = (!mics.is_empty()).then_some(DelayOffer {
            mics,
            applied: false,
        });
    }
}

impl App {
    /// Start the show for `self.results`.
    pub(super) fn open_results(&mut self) {
        self.statistics.song_records.clear();
        self.results_screen.round = self.contest.game.as_ref().and_then(|game| {
            rsing_ui::results::RoundResult::new(game, self.contest.recorded?, &mut self.results)
        });
        let parts: Vec<_> = self
            .results
            .iter()
            .enumerate()
            .map(|(i, row)| {
                self.results_screen
                    .round
                    .as_ref()
                    .map_or_else(|| row.counted_parts(), |round| round.parts(i, row))
            })
            .collect();
        self.ui_motion.results = rsing_ui::results_motion::ResultsMotion::open(&parts);
        self.results_screen.review = rsing_ui::performance::Review::new(&self.results);
        if self
            .results_screen
            .round
            .as_ref()
            .is_some_and(|round| round.adjusted())
        {
            // The line-by-line history contains the original singing points.
            self.results_screen.review.race = None;
        }
        self.results_screen.focus = NextStep::default();
        self.results_screen.delay.close();
        self.results_screen.pages.close();
    }

    /// The finished round is saved and shown; its singing may still tell
    /// something about the microphone. After a correction during the song it
    /// would find the same difference again.
    pub(super) fn examine_delay(&mut self, session: GameplaySession) {
        if session.playback.delay_changed {
            return;
        }
        let inputs = (0..session.num_players).map(|player| self.player_inputs.of(player).cloned());
        let inputs = inputs.collect();
        self.results_screen.delay.examine(session, inputs);
    }

    pub(super) fn results_steps(&self) -> &'static [NextStep] {
        // The next song of an open mic comes from the queue.
        NextStep::available(
            !self.medley.enabled && !self.open_mic.page.running && !self.in_contest(),
        )
    }

    pub(super) fn results_destination(&self) -> Option<&'static str> {
        if let Some(round) = &self.results_screen.round {
            if self.settings.top_list && self.results_screen.pages.top_pending() {
                return Some("The best results");
            }
            return Some(round.destination);
        }
        self.open_mic.page.running.then_some("Open Mic")
    }

    /// Only keys that mean something here complete the reveal, so that turning
    /// up the volume does not.
    pub(super) fn results_key(&mut self, key: KeyCode) {
        let evening = &self.open_mic.page;
        if key == KeyCode::KeyA && evening.running {
            return self.open_mic_target(rsing_ui::open_mic::Target::Automatic);
        }
        // Whoever presses a key wants to see them longer.
        self.open_mic.page.automatic.stay();
        let known = matches!(
            key,
            KeyCode::Enter
                | KeyCode::NumpadEnter
                | KeyCode::Escape
                | KeyCode::Space
                | KeyCode::Tab
                | KeyCode::ArrowLeft
                | KeyCode::ArrowRight
                | KeyCode::ArrowUp
                | KeyCode::ArrowDown
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::KeyR
                | KeyCode::KeyV
                | KeyCode::F7
        );
        let policy = rsing_ui::motion::policy();
        if !known || !self.ui_motion.results.press(policy) {
            return;
        }
        let leaves = matches!(key, KeyCode::Enter | KeyCode::NumpadEnter | KeyCode::Escape);
        if leaves && self.top_list_first() {
            return;
        }
        let steps = self.results_steps();
        let focus = &mut self.results_screen.focus;
        match key {
            KeyCode::ArrowUp | KeyCode::PageUp => self.turn_results(-1),
            KeyCode::ArrowDown | KeyCode::PageDown => self.turn_results(1),
            KeyCode::ArrowLeft => *focus = focus.moved(-1, steps),
            KeyCode::ArrowRight => *focus = focus.moved(1, steps),
            KeyCode::Tab => {
                let next = focus.moved(1, steps);
                *focus = if next == *focus { steps[0] } else { next };
            }
            KeyCode::Enter | KeyCode::NumpadEnter => {
                let step = *focus;
                self.leave_results(step);
            }
            KeyCode::Escape => self.leave_results(NextStep::Songs),
            KeyCode::KeyR if steps.contains(&NextStep::Restart) => {
                self.leave_results(NextStep::Restart)
            }
            KeyCode::F7 => self.apply_mic_delay(),
            KeyCode::KeyV => self.listen_to_voices(),
            _ => {}
        }
    }

    /// A click on one of the buttons, which are there once the reveal is over.
    pub(super) fn results_step(&mut self, step: NextStep) {
        self.results_screen.focus = step;
        self.results_key(KeyCode::Enter);
    }

    pub(super) fn leave_results(&mut self, step: NextStep) {
        self.results.clear();
        self.results_screen.delay.close();
        self.results_screen.pages.close();
        // The same song again does not have to be decoded again.
        let decoded = self
            .results_media
            .as_ref()
            .and_then(|media| media.audio.as_ref())
            .and_then(|audio| audio.decoded());
        self.stop_results_media();
        // Nobody listens to the last round while the next one is counted in.
        self.stage_extras.voices = super::voice_recording::Voices::None;
        self.results_screen.round = None;
        if self.in_contest() {
            self.medley.enabled = false;
            self.show_contest(rsing_ui::party_screen::Page::Table);
            return;
        }
        self.game.back_to_song_select();
        match step {
            _ if self.return_to_open_mic() => self.open_mic.page.automatic.go_on(),
            _ if self.medley.end_quick() => {}
            _ if self.medley.enabled => self.game.state = AppState::Medley,
            NextStep::Restart => {
                self.game.sing_again();
                if let (Some(path), Some(decoded)) = (self.selected_audio_path(), decoded) {
                    self.reuse_audio(path, decoded);
                }
            }
            NextStep::Songs => {}
            NextStep::Players => {
                self.player_select.reset_entry();
                self.game.state = AppState::PlayerSelect;
            }
        }
    }

    pub(super) fn apply_mic_delay(&mut self) {
        let DelayHint { offer, inputs, .. } = &mut self.results_screen.delay;
        let Some(offer) = offer else {
            return;
        };
        if !offer.applied {
            offer.applied = true;
            for (input, mic) in inputs.iter().zip(&offer.mics) {
                phones::set_delay(&mut self.settings, input, mic.new_ms);
            }
            self.save_settings();
        }
    }
}

#[cfg(test)]
impl App {
    /// Let the current screen be visible for a while without drawing it.
    pub(super) fn show_for(&mut self, ms: f64) {
        let policy = rsing_ui::motion::policy();
        let state = self.game.state;
        self.ui_motion.update(state, false, 0, 0.0, false, policy);
        let mut left = ms;
        while left > 0.0 {
            let dt = left.min(50.0);
            self.ui_motion.update(state, false, 0, dt, false, policy);
            left -= dt;
        }
    }
}

/// Synthetic rounds for the scene exporters.
#[cfg(test)]
pub(super) mod fixtures {
    use super::*;
    use rsing_scoring::{Difficulty, PitchSample, ScoringEngine};

    const WORDS: [&str; 8] = [
        "Neon", "light", "over", "water", "carry", "every", "morning", "home",
    ];

    /// A song of `lines` lines. Every `tune` has other words and notes.
    fn song(lines: usize, tune: usize) -> rsing_format::Song {
        let mut text = String::from("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n");
        let mut beat = 0;
        for line in 0..lines {
            for note in 0..5 {
                let kind = if line % 5 == 2 && note > 2 { '*' } else { ':' };
                let length = 3 + (line + note) % 3;
                let space = if note > 0 { " " } else { "" };
                let word = WORDS[(line * 3 + note + tune * 5) % WORDS.len()];
                let pitch = (line * 2 + note * 3 + tune) % 9;
                text += &format!("{kind} {beat} {length} {pitch} {space}{word}\n");
                beat += length;
            }
            text += &format!("- {beat}\n");
            beat += 4;
        }
        rsing_format::parse_song(&(text + "E\n"))
    }

    /// A singer with ups and downs, scored for real.
    fn row(song: &rsing_format::Song, player: usize, name: &str) -> rsing_ui::ResultRow {
        let mut engine = ScoringEngine::new(song, Difficulty::Medium);
        for (line, content) in song.lines.iter().enumerate() {
            let course = (line as f64 / song.lines.len() as f64 + player as f64 * 0.31) * 6.3;
            let skill = 0.74 - player as f64 * 0.06 + 0.32 * course.sin();
            for note in &content.notes {
                for beat in 0..note.length as usize {
                    let at = note.start_beat + beat as f64;
                    let luck = (at as usize * 37 + player * 53 + line * 11) % 100;
                    let hit = (luck as f64) < skill * 100.0;
                    engine.process_sample(PitchSample {
                        time_ms: (at + 0.5) * 125.0,
                        pitch: Some(note.pitch as f64 + if hit { 0.2 } else { 5.0 }),
                    });
                }
            }
        }
        rsing_ui::ResultRow::new(name.to_string(), song, &engine.results(song))
    }

    /// Everybody sings the same song.
    pub fn rows(names: &[&str], lines: usize) -> Vec<rsing_ui::ResultRow> {
        let song = song(lines, 0);
        let row = |(player, name): (usize, &&str)| row(&song, player, name);
        names.iter().enumerate().map(row).collect()
    }

    /// Everybody sings a part of a duet, which has the names `called`.
    pub fn duet_rows(
        names: &[&str],
        parts: &[rsing_format::Part],
        called: [&str; 2],
    ) -> Vec<rsing_ui::ResultRow> {
        let voices = [song(46, 0), song(38, 1)];
        let row = |(player, (name, part)): (usize, (&&str, &rsing_format::Part))| {
            let mut row = row(&voices[part.index()], player, name);
            row.part = Some(*part);
            row.part_name = called[part.index()].to_string();
            row
        };
        names.iter().zip(parts).enumerate().map(row).collect()
    }

    /// Everything right, or not a sound.
    pub fn extreme(name: &str, sung: bool) -> rsing_ui::ResultRow {
        let song = rsing_format::parse_song(
            "#BPM:120\n: 0 8 0 Neon\n* 8 8 2  light\n- 16\n: 20 8 4 Again\nE\n",
        );
        let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
        for note in song.all_notes() {
            for beat in 0..note.length as usize {
                engine.process_sample(PitchSample {
                    time_ms: (note.start_beat + beat as f64 + 0.5) * 125.0,
                    pitch: sung.then_some(note.pitch as f64),
                });
            }
        }
        rsing_ui::ResultRow::new(name.into(), &song, &engine.results(&song))
    }

    pub struct Scene<'a> {
        pub rows: Vec<rsing_ui::ResultRow>,
        pub round: Option<rsing_ui::results::RoundResult>,
        pub song_label: &'a str,
        /// The same for everybody, or one per part of a duet.
        pub record: [Option<i64>; 2],
        pub age_ms: f64,
        pub over_video: bool,
        pub single: bool,
        pub open_mic: bool,
        pub delay: Option<DelayOffer>,
    }

    impl Default for Scene<'_> {
        fn default() -> Self {
            Self {
                rows: Vec::new(),
                round: None,
                song_label: "Dragonlight · Canti & the Embers",
                record: [None; 2],
                age_ms: 6000.0,
                over_video: false,
                single: true,
                open_mic: false,
                delay: None,
            }
        }
    }

    impl Scene<'_> {
        #[allow(clippy::too_many_arguments)]
        pub fn draw(
            &self,
            gpu: &Gpu,
            text: &mut TextRenderer,
            list: &mut DrawList,
            w: f32,
            h: f32,
            hits: &mut Vec<HitRegion>,
        ) {
            let parts: Vec<_> = self.rows.iter().map(|r| r.counted_parts()).collect();
            let mut motion = rsing_ui::results_motion::ResultsMotion::open(&parts);
            motion.advance(self.age_ms);
            let record = |row: &rsing_ui::ResultRow| {
                let part = row.part.map_or(0, rsing_format::Part::index);
                self.record[part]
            };
            let view = rsing_ui::results::ResultsView {
                rows: &self.rows,
                review: &rsing_ui::performance::Review::new(&self.rows),
                song_label: self.song_label,
                records: &self.rows.iter().map(record).collect::<Vec<_>>(),
                motion: &motion,
                over_video: self.over_video,
                round: self.round.as_ref(),
                destination: self
                    .round
                    .as_ref()
                    .map(|r| r.destination)
                    .or(self.open_mic.then_some("Open Mic")),
                steps: NextStep::available(self.single && self.round.is_none()),
                focus: NextStep::default(),
                delay: self.delay.as_ref(),
            };
            rsing_ui::results::draw(&view, gpu, text, list, w, h, hits);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::Part::{self, One, Two};
    use rsing_scoring::Difficulty;

    const HEAD: &str = "#TITLE:Hints\n#ARTIST:Synthetic\n#BPM:120\n#GAP:1000\n";

    /// A minute of melody in 125 ms beats, different for every `seed`.
    fn melody(seed: usize) -> String {
        let mut text = String::new();
        for line in 0..20 {
            for note in 0..6 {
                let pitch = (line * (5 + seed) + note * (4 - seed)) % 11;
                text += &format!(": {} 4 {pitch} la\n", (line * 6 + note) * 4);
            }
            text += &format!("- {}\n", (line + 1) * 24);
        }
        text
    }

    fn song() -> rsing_format::Song {
        rsing_format::parse_song(&format!("{HEAD}{}E\n", melody(0)))
    }

    fn app() -> App {
        let song = song();
        let library = (0..2)
            .map(|i| rsing_library::SongIndexEntry {
                facts: Default::default(),
                medley: None,
                title: format!("Hints {i}"),
                lyrics: Default::default(),
                artist: "Synthetic".into(),
                txt_path: format!("song{i}.txt").into(),
                folder: "synthetic".into(),
                metadata: song.metadata.clone(),
                category: "Test".into(),
                audio: Some("song.wav".into()),
                video: None,
                cover: None,
                background: None,
            })
            .collect();
        App::from_library(
            library,
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        )
    }

    #[test]
    fn recorded_voices_end_when_the_song_is_sung_again() {
        use super::super::voice_recording::{Listening, Voices};
        let mut app = app();
        finish(&mut app, 0.0);
        let playing = Listening::Playing(AudioPlayer::new(None));
        app.stage_extras.voices = Voices::Saved(Vec::new(), playing);
        app.leave_results(NextStep::Restart);
        assert_eq!(app.game.state, AppState::Countdown);
        assert!(matches!(app.stage_extras.voices, Voices::None));
    }

    fn radio(channel: i64) -> Input {
        ("Radio".into(), channel)
    }

    /// Finish the second song of the list, sung `late_ms` behind the notes.
    fn finish(app: &mut App, late_ms: f64) {
        app.player_inputs.note(vec![Some(radio(0))]);
        finish_song(app, song(), &[One], &[], &[late_ms]);
    }

    /// The same with any song, in which everybody sings their own voice, except
    /// for those who are `silent`. There is one `late_ms` for each of them.
    fn finish_song(
        app: &mut App,
        song: rsing_format::Song,
        parts: &[Part],
        silent: &[usize],
        late_ms: &[f64],
    ) {
        let names = &["Alex", "Kim"][..parts.len()];
        app.game.session.num_players = names.len();
        app.song_select.move_cursor(1, &app.game.library);
        app.game.select_song(1);
        app.game.session.chosen_parts = parts.into();
        app.game.state = AppState::Gameplay;
        let clock = Arc::new(SongClock::new());
        let voices = rsing_ui::SongVoice::all(&song);
        let parts = app.game.session.parts();
        let mut engine = rsing_ui::GameplayEngine::with_voices(
            &song,
            &voices,
            &parts,
            44100,
            2048,
            clock.clone(),
            Difficulty::Easy,
        );
        app.configure_engine(&mut engine);
        for block in 0..1500 {
            let heard = block as f64 * engine.block_duration_ms();
            for (player, late_ms) in late_ms.iter().enumerate() {
                let delay_ms = engine.mic_delay_of(player) + late_ms;
                clock.set_position_ms(heard + engine.block_duration_ms() / 2.0 + delay_ms);
                let notes = &voices[engine.voice_of()[player]].model.notes;
                let pitch = rsing_ui::sheet::active_pitch(heard, notes);
                engine.record_pitch(player, pitch.filter(|_| !silent.contains(&player)));
            }
        }
        let mut audio = AudioPlayer::new(Some(clock));
        audio.load_decoded(Arc::new(rsing_audio::DecodedAudio {
            samples: vec![0.0; 70_000],
            channels: 1,
            sample_rate: 1000,
        }));
        app.screen = Screen::Gameplay(Box::new(GameplaySession {
            voices,
            song,
            engine,
            audio,
            video: None,
            mic: rsing_platform::mic::MicCapture::new(44100, 2048, names.len()),
            num_players: names.len(),
            names: names.iter().map(|name| name.to_string()).collect(),
            recording: None,
            show: Default::default(),
            audio_duration_ms: Some(70_000.0),
            audio_started: true,
            paused: false,
            playback: Default::default(),
        }));
        app.finish_song();
        assert_eq!(app.game.state, AppState::Results);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while app.results_screen.delay.pending.is_some() {
            app.results_screen.delay.poll();
            assert!(std::time::Instant::now() < deadline);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }

    #[test]
    fn a_muted_microphone_is_named_but_its_result_counts() {
        use rsing_platform::mic::MicState::{Failed, Muted, Works};
        let mut session = crate::tests::long_session();
        let row = |session: &GameplaySession| session.result_rows().remove(0);
        session.engine.observe_mics(&[Muted]);
        let muted = row(&session);
        assert!(muted.mic_muted && !muted.mic_failed);
        session.engine.observe_mics(&[Works]);
        assert!(!row(&session).mic_muted, "it was heard again");
        session.engine.observe_mics(&[Failed]);
        assert!(row(&session).mic_failed);
    }

    #[test]
    fn a_queued_press_never_closes_results_that_nobody_has_seen() {
        let mut app = app();
        finish(&mut app, 0.0);
        // Both arrive before the first frame, then one during the reveal.
        for key in [KeyCode::Escape, KeyCode::Enter] {
            app.key_down(key, None);
            assert_eq!(app.game.state, AppState::Results);
        }
        assert!(!app.ui_motion.results.reveal_complete(Default::default()));
        app.show_for(400.0);
        // Loud music is no reason to end the show.
        app.key_down(KeyCode::AudioVolumeUp, None);
        assert!(!app.ui_motion.results.reveal_complete(Default::default()));
        app.key_down(KeyCode::Enter, None);
        assert!(app.ui_motion.results.reveal_complete(Default::default()));
        assert_eq!(app.game.state, AppState::Results);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        // The list stays at the song that was just sung.
        assert_eq!(app.song_select.selected(&app.game.library), Some(1));
        assert!(app.results.is_empty() && app.results_media.is_none());
    }

    #[test]
    fn a_restart_reuses_the_audio_and_players_come_back_to_the_song() {
        let mut app = app();
        finish(&mut app, 0.0);
        app.show_for(5000.0);
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.game.state, AppState::Countdown);
        assert_eq!(app.game.session.song_index, Some(1));
        assert_eq!(app.game.countdown_ms, 3000.0);
        assert!(app.results_media.is_none());
        let path = app.selected_audio_path().unwrap();
        assert!(app.song_audio.settled(&path));
        assert!(app.song_audio.take(&path).unwrap().is_ok());

        finish(&mut app, 0.0);
        app.show_for(5000.0);
        // Focus starts in the middle and stops at both ends.
        for (key, focus) in [
            (KeyCode::ArrowLeft, NextStep::Restart),
            (KeyCode::ArrowLeft, NextStep::Restart),
            (KeyCode::ArrowRight, NextStep::Songs),
            (KeyCode::ArrowRight, NextStep::Players),
            (KeyCode::Tab, NextStep::Restart),
            (KeyCode::ArrowRight, NextStep::Songs),
            (KeyCode::ArrowRight, NextStep::Players),
        ] {
            app.key_down(key, None);
            assert_eq!(app.results_screen.focus, focus);
        }
        let selected = app.song_select.selected(&app.game.library);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::PlayerSelect);
        app.player_select.focus = app.player_select.start_focus();
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(app.song_select.selected(&app.game.library), selected);
    }

    #[test]
    fn buttons_answer_the_mouse_like_the_keyboard() {
        use rsing_ui::pointer::HitRegion;
        let mut app = app();
        finish(&mut app, 0.0);
        let click = |app: &mut App, action| {
            app.hit_screen = Some(app.game.state);
            app.hit_regions = vec![HitRegion::new(Rect::new(0., 0., 100., 40.), action)];
            app.mouse_move([-1.0, -1.0]);
            app.mouse_move([20.0, 20.0]);
            let focus = app.results_screen.focus;
            app.mouse_button(winit::event::MouseButton::Left, true);
            app.mouse_button(winit::event::MouseButton::Left, false);
            focus
        };
        app.show_for(400.0);
        click(&mut app, Action::Command(Command::Confirm));
        assert_eq!(app.game.state, AppState::Results);
        assert!(app.ui_motion.results.reveal_complete(Default::default()));
        let restart = Action::NextStep(NextStep::Restart);
        assert_eq!(click(&mut app, restart), NextStep::Restart);
        assert_eq!(app.game.state, AppState::Countdown);
    }

    #[test]
    fn a_better_delay_is_offered_applied_on_request_and_never_twice_after_no() {
        let mut app = app();
        let set = |app: &App| app.settings.mic_delay_of(Some(&radio(0)));
        let used = set(&app);
        finish(&mut app, 0.0);
        assert_eq!(app.results_screen.delay.offer, None);
        app.leave_results(NextStep::Songs);

        finish(&mut app, 150.0);
        let score = app.results[0].score;
        let offer = app.results_screen.delay.offer.clone().unwrap();
        assert_eq!(offer.mics.len(), 1);
        let offer = offer.mics[0].clone();
        assert_eq!((offer.old_ms, offer.singers.as_str()), (used, ""));
        assert!((offer.new_ms - used - 150).abs() <= 20, "{offer:?}");
        assert_eq!(set(&app), used, "only a suggestion");
        app.show_for(5000.0);
        app.key_down(KeyCode::F7, None);
        app.key_down(KeyCode::F7, None);
        assert_eq!(set(&app), offer.new_ms);
        assert!(app.results_screen.delay.offer.as_ref().unwrap().applied);
        assert_eq!(app.results[0].score, score, "the round is over");
        app.key_down(KeyCode::Escape, None);

        // Somebody who accepted one is asked again, whoever did not is not.
        finish(&mut app, -100.0);
        assert!(app.results_screen.delay.offer.is_some());
        app.leave_results(NextStep::Songs);
        finish(&mut app, -100.0);
        assert_eq!(app.results_screen.delay.offer, None);
        assert_eq!(set(&app), offer.new_ms);
    }

    #[test]
    fn the_delay_of_a_duet_is_measured_on_the_voice_of_every_singer() {
        let duet = format!("{HEAD}P1\n{}P2\n{}E\n", melody(0), melody(2));
        let duet = rsing_format::parse_song(&duet);
        assert!(duet.is_duet());
        for parts in [[One, Two], [Two, One]] {
            let mut app = app();
            // Both sing into one microphone.
            app.player_inputs.note(vec![Some(radio(0)), Some(radio(0))]);
            let used = app.settings.mic_delay_ms;
            finish_song(&mut app, duet.clone(), &parts, &[], &[0.0; 2]);
            let scores: Vec<_> = app.results.iter().map(|row| row.score).collect();
            assert_eq!(scores, [10_000, 10_000]);
            assert_eq!(app.results_screen.delay.offer, None);
            // Whoever does not hit the melody has no say. So the partner has to
            // be silent, or a comparison with the wrong voice would not show.
            for silent in [&[][..], &[0], &[1]] {
                app.leave_results(NextStep::Songs);
                app.results_screen.delay = Default::default();
                finish_song(&mut app, duet.clone(), &parts, silent, &[150.0; 2]);
                let at = format!("{parts:?} without {silent:?}");
                let offer = app.results_screen.delay.offer.take().expect(&at);
                assert_eq!(offer.mics.len(), 1, "{at}");
                let offer = &offer.mics[0];
                assert!((offer.new_ms - used - 150).abs() <= 20, "{at}: {offer:?}");
            }
        }
    }

    #[test]
    fn a_delay_that_cannot_be_set_is_not_offered() {
        let mut app = app();
        app.settings.set_mic_delay(&radio(0), 50);
        finish(&mut app, -150.0);
        assert_eq!(app.results_screen.delay.offer, None);
    }

    #[test]
    fn every_microphone_gets_its_own_offer() {
        let mut app = app();
        app.settings.set_mic_delay(&radio(1), 300);
        let inputs = |b: i64| vec![Some(radio(0)), Some(radio(b))];
        app.player_inputs.note(inputs(1));
        finish_song(&mut app, song(), &[One; 2], &[], &[150.0, -120.0]);
        let offer = app.results_screen.delay.offer.clone().unwrap();
        let singers: Vec<_> = offer.mics.iter().map(|mic| mic.singers.as_str()).collect();
        assert_eq!(singers, ["Alex", "Kim"]);
        for (mic, (old, new)) in offer.mics.iter().zip([(200, 350), (300, 180)]) {
            assert_eq!(mic.old_ms, old);
            assert!((mic.new_ms - new).abs() <= 20, "{mic:?}");
        }
        app.show_for(5000.0);
        app.key_down(KeyCode::F7, None);
        for (channel, mic) in offer.mics.iter().enumerate() {
            let set = app.settings.mic_delay_of(Some(&radio(channel as i64)));
            assert_eq!(set, mic.new_ms);
        }
        assert_eq!(
            app.settings.mic_delay_ms, 200,
            "no other microphone changes"
        );
        app.leave_results(NextStep::Songs);

        // Only the slow one is mentioned.
        app.settings.mic_delays.clear();
        finish_song(&mut app, song(), &[One; 2], &[], &[0.0, 150.0]);
        let offer = app.results_screen.delay.offer.clone().unwrap();
        assert_eq!(offer.mics.len(), 1);
        assert_eq!(offer.mics[0].singers, "Kim");
        app.apply_mic_delay();
        app.leave_results(NextStep::Songs);

        // Two at one microphone who do not agree say nothing about it.
        app.player_inputs.note(inputs(0));
        finish_song(&mut app, song(), &[One; 2], &[], &[0.0, 150.0]);
        assert_eq!(app.results_screen.delay.offer, None);
    }
}
