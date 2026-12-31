//! Which sound the app makes, and when.
//!
//! No screen plays sounds itself. An input is answered by what it changed, and
//! countdown and results are watched while they run, so sounds cannot disagree
//! with the picture. While a song is on, everything is silent: microphones
//! would hear it. Only the applause of a medley begins in it, behind the last
//! note, and the bell of Pitch Perfect rings after a line.

use super::*;
use rsing_audio::{Effects, Sound};
use rsing_ui::results_motion::ResultsMotion;

#[derive(Default)]
pub(super) struct Sounds {
    effects: Effects,
    /// The number that the countdown shows.
    number: Option<u8>,
    reveal: Option<Reveal>,
    #[cfg(test)]
    played: Vec<Sound>,
    #[cfg(test)]
    applauded: usize,
    #[cfg(test)]
    hushed: usize,
}

impl Sounds {
    fn set_volumes(&mut self, settings: &rsing_library::Settings) {
        // Tests must not open an audio device.
        let share = |percent: i64| {
            if cfg!(test) {
                0.0
            } else {
                percent as f32 / 100.0
            }
        };
        let (sounds, applause) = (settings.sound_volume, settings.applause_volume);
        self.effects.set_volumes(share(sounds), share(applause));
    }

    fn play(&mut self, sound: Sound) {
        #[cfg(test)]
        self.played.push(sound);
        self.effects.play(sound);
    }

    /// Get the output ready for [`Self::applaud`].
    pub(super) fn wake(&mut self) {
        self.effects.wake();
    }

    pub(super) fn applaud(&mut self) {
        #[cfg(test)]
        {
            self.applauded += 1;
        }
        self.effects.applaud();
    }

    pub(super) fn hush(&mut self) {
        #[cfg(test)]
        {
            self.hushed += 1;
        }
        self.effects.hush();
    }

    #[cfg(test)]
    pub(super) fn hushed(&self) -> usize {
        self.hushed
    }

    #[cfg(test)]
    pub(super) fn applauded(&self) -> usize {
        self.applauded
    }

    /// What was played since the last call.
    #[cfg(test)]
    pub(super) fn take_played(&mut self) -> Vec<Sound> {
        std::mem::take(&mut self.played)
    }

    #[cfg(test)]
    pub(super) fn count(&self) -> usize {
        self.played.len()
    }
}

/// A full bar in Pitch Perfect: the highest star, which rings like a bell.
const BELL: Sound = Sound::Star(4);

/// How an input asks for something.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Input {
    /// The pointer only passes by.
    Hover,
    Press,
    /// Enter: also a change on the same screen is a decision.
    Confirm,
}

impl Input {
    pub(super) fn key(code: KeyCode) -> Self {
        match code {
            KeyCode::Enter | KeyCode::NumpadEnter => Self::Confirm,
            _ => Self::Press,
        }
    }
}

/// Everything on the screens that an input can change.
#[derive(PartialEq)]
struct Seen {
    state: AppState,
    dialog: bool,
    /// Length of all texts that can be typed.
    typed: usize,
    /// Focus, choices and pages of all screens.
    focus: u64,
    /// Not looked at while the pointer moves.
    settings: Option<rsing_library::Settings>,
}

/// The sounds of the results screen so far.
#[derive(Default)]
struct Reveal {
    age_ms: f64,
    since_count_ms: f64,
    since_verdict_ms: f64,
    shown: i64,
    stars: usize,
    record: bool,
}

impl Reveal {
    /// The best singer is heard; the others follow within a blink and would
    /// only blur it.
    fn advance(
        &mut self,
        dt_ms: f64,
        rows: &[rsing_ui::ResultRow],
        record: bool,
        motion: &ResultsMotion,
        policy: rsing_ui::motion::MotionPolicy,
    ) -> Option<Sound> {
        /// Without motion everything is there at once, and one sound says so,
        /// after the song has faded and the old record is known.
        const PAUSE_MS: f64 = 300.0;
        /// A record that gets known later does not match the picture any more.
        const RECORD_MS: f64 = 700.0;

        self.age_ms += dt_ms;
        self.since_count_ms += dt_ms;
        if policy.reduced() && self.age_ms < PAUSE_MS {
            return None;
        }
        let best = rows
            .iter()
            .filter(|row| !row.mic_failed)
            .max_by_key(|row| row.score)?;
        let parts = best.counted_parts();
        let stars = rsing_ui::STAR_POINTS
            .iter()
            .take_while(|points| motion.passed_ms(&parts, **points, policy).is_some())
            .count();
        let new_star = stars > self.stars;
        self.stars = stars;
        if motion.decided(policy) {
            if record && !self.record && self.since_verdict_ms < RECORD_MS {
                self.record = true;
                return Some(Sound::Record);
            }
            self.since_verdict_ms += dt_ms;
        }
        if new_star {
            return Some(Sound::Star(stars as u8 - 1));
        }
        // The counter slows down, and so do its ticks.
        let shown = motion.score(&parts, policy);
        let progress = shown as f64 / best.score.max(1) as f64;
        let spacing_ms = 25.0 + 175.0 * progress.powi(4);
        if shown > self.shown && shown < best.score && self.since_count_ms >= spacing_ms {
            self.shown = shown;
            self.since_count_ms = 0.0;
            return Some(Sound::Count);
        }
        None
    }
}

impl App {
    /// Let `act` handle an input and answer it with the sound of what it did.
    pub(super) fn with_sound(&mut self, input: Input, act: impl FnOnce(&mut Self)) {
        let before = self.seen(input);
        act(self);
        let after = self.seen(input);
        self.sounds.set_volumes(&self.settings);
        if self.settings.sound_volume == 0
            || matches!(self.screen, Screen::Gameplay(_))
            || self.pitch_test.is_some()
            // The editor sounds like the song and nothing else.
            || after.state.is_editor()
            || before.state.is_editor()
            // The first number of the countdown answers the start of a song.
            || after.state == AppState::Countdown
            // Typing is its own answer.
            || before.typed != after.typed
            || before == after
        {
            return;
        }
        let volume = |seen: &Seen| {
            let settings = seen.settings.as_ref();
            settings.map(|s| (s.sound_volume, s.applause_volume))
        };
        let went = before.state != after.state || before.dialog != after.dialog;
        let back = input != Input::Hover && self.ui_motion.back;
        self.sounds.play(if back {
            Sound::Back
        } else if went || input == Input::Confirm || volume(&before) != volume(&after) {
            Sound::Select
        } else {
            Sound::Move
        });
    }

    fn seen(&self, input: Input) -> Seen {
        fn players(p: &rsing_ui::PlayerSelectState) -> impl std::hash::Hash + '_ {
            (
                (p.num_players, p.focus, p.editing, p.adjusting),
                &p.profile_ids,
            )
        }
        let songs = &self.song_select;
        let medley = &self.medley;
        let (typed, panels) = self.panels.seen();
        let stats = &self.statistics;
        let page = &stats.ui;
        let round = self.contest.challenge().map(|c| {
            let round = c.current().map(|r| (r.song(), r.choice, r.jokers));
            (c.focus as u8, c.completed, round)
        });
        let hasher = std::hash::BuildHasherDefault::<std::hash::DefaultHasher>::default();
        let focus = hasher.hash_one((
            (
                self.main_menu.cursor,
                self.main_menu.quits(),
                (self.sing_menu.cursor, self.sing_menu.on_back()),
                (self.party_menu.cursor, self.party_menu.on_back()),
                &self.settings_page,
            ),
            (self.dialog_focus as u8, self.results_screen.focus as u8),
            (
                (songs.group_index, songs.cursor, songs.sort as u8),
                self.model_test.state.focus,
            ),
            (medley.cursor, medley.browser_focus, &medley.queue),
            players(&self.player_select),
            (
                players(&self.challenge_setup.players),
                self.challenge_setup.rounds,
            ),
            (round, self.contest.seen(), self.intermission.page.focus),
            (page.tab, page.focus, page.selected, page.days),
            (page.filters_open, page.adjusting, page.sort_focus),
            (page.history.len(), page.top),
            (stats.profile_cursor, stats.profile_page),
            (
                stats.profile_creating,
                stats.profile_delete_target.is_some(),
                panels,
            ),
        ));
        Seen {
            state: self.game.state,
            dialog: self.dialog_open() || self.panel_open() || self.setting_list_open(),
            typed: typed
                + songs.filter.len()
                + stats.profile_search.len()
                + stats.profile_name.len()
                + page.query.search.len(),
            focus,
            settings: (input != Input::Hover).then(|| self.settings.clone()),
        }
    }

    /// Sounds of what goes on by itself. Called once per frame.
    pub(super) fn observe_sounds(&mut self) {
        let state = self.game.state;
        let audible = self.settings.sound_volume > 0;
        self.sounds.set_volumes(&self.settings);
        // A device that has to start first would be too late for the bell.
        let bell = self.contest.take_bell();
        let referee = self.contest.referee();
        let may_ring = audible
            && matches!(&self.screen, Screen::Gameplay(session) if !session.paused)
            && referee.is_some_and(|r| r.mode() == rsing_ui::rules::Mode::PitchPerfect);
        if may_ring || matches!(state, AppState::Splash | AppState::Countdown) {
            self.sounds.effects.wake();
        } else {
            self.sounds.effects.rest();
        }

        self.applaud_medley();
        if audible && bell {
            self.sounds.play(BELL);
        }

        // The title of a song in Karaoke has no number.
        let counts = state == AppState::Countdown && !self.game.session.karaoke;
        let number = (counts && self.game.countdown_ms > 0.0)
            .then(|| (self.game.countdown_ms / 1000.0).ceil().clamp(1.0, 3.0) as u8);
        let before = std::mem::replace(&mut self.sounds.number, number);
        if audible && number.is_some() && number != before {
            self.sounds.play(Sound::Tick);
        }
        if let (true, Some(_), Screen::Gameplay(session)) = (audible, before, &self.screen) {
            if session.starts_without_notes() {
                self.sounds.play(Sound::Go);
            }
        }

        if state != AppState::Results {
            self.sounds.reveal = None;
            return;
        }
        let record = !self.medley.enabled
            && rsing_ui::new_records(&self.results, &self.statistics.song_records).contains(&true);
        let sound = self.sounds.reveal.get_or_insert_default().advance(
            self.ui_motion.dt,
            &self.results,
            record,
            &self.ui_motion.results,
            rsing_ui::motion::policy(),
        );
        if let Some(sound) = sound.filter(|_| audible) {
            self.sounds.play(sound);
        }
    }
}

impl GameplaySession {
    /// Whether the start signal is over before anybody sings. Microphones hear
    /// it, and its echo must not reach a note.
    pub(super) fn starts_without_notes(&self) -> bool {
        const SIGNAL_MS: f64 = 600.0;
        let now = self.audio.position_ms();
        rsing_ui::gameplay::note_spans(&self.song)
            .all(|(start, end)| end <= now || start >= now + SIGNAL_MS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};
    use rsing_library::MotionMode;
    use rsing_ui::motion::MotionPolicy;

    fn app() -> App {
        let mut app = app_with(&long_session().song);
        app.game.state = AppState::MainMenu;
        app
    }

    fn press(app: &mut App, key: KeyCode) -> Vec<Sound> {
        app.with_sound(Input::key(key), |app| app.key_down(key, None));
        std::mem::take(&mut app.sounds.played)
    }

    fn frame(app: &mut App) -> Vec<Sound> {
        app.observe_sounds();
        std::mem::take(&mut app.sounds.played)
    }

    #[test]
    fn inputs_are_answered_by_what_they_did() {
        let mut app = app();
        assert_eq!(press(&mut app, KeyCode::ArrowDown), [Sound::Move]);
        assert_eq!(press(&mut app, KeyCode::KeyX), []);
        app.main_menu.cursor = app
            .main_menu
            .items
            .iter()
            .position(|(entry, _)| *entry == Entry::Settings)
            .unwrap();
        assert_eq!(press(&mut app, KeyCode::Enter), [Sound::Select]);
        assert_eq!(app.game.state, AppState::Settings);
        assert_eq!(press(&mut app, KeyCode::Escape), [Sound::Back]);
        assert_eq!(press(&mut app, KeyCode::Escape), [Sound::Back], "dialog");
        assert_eq!(press(&mut app, KeyCode::ArrowRight), [Sound::Move]);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
    }

    #[test]
    fn the_pointer_sounds_only_when_it_reaches_something_else() {
        let mut app = app();
        let hover = |app: &mut App, row: usize| {
            app.with_sound(Input::Hover, |app| app.main_menu.focus_row(row));
            std::mem::take(&mut app.sounds.played)
        };
        assert_eq!(hover(&mut app, 2), [Sound::Move]);
        assert_eq!(hover(&mut app, 2), []);
        // An older "back" does not colour what the pointer does.
        app.ui_motion.back = true;
        assert_eq!(hover(&mut app, 1), [Sound::Move]);
    }

    #[test]
    fn typing_and_a_muted_app_are_silent() {
        let mut app = app();
        app.game.state = AppState::SongSelect;
        app.with_sound(Input::Press, |app| app.key_down(KeyCode::KeyB, Some('b')));
        assert_eq!(app.song_select.filter, "b");
        assert_eq!(app.sounds.played, []);
        app.settings.sound_volume = 0;
        assert_eq!(press(&mut app, KeyCode::Escape), []);
        app.game.state = AppState::Countdown;
        app.game.countdown_ms = 3_000.0;
        assert_eq!(frame(&mut app), []);
    }

    #[test]
    fn nothing_sounds_while_a_song_is_on_or_microphones_are_tested() {
        let mut app = app();
        let mut session = long_session();
        session.paused = true;
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        for key in [KeyCode::ArrowRight, KeyCode::ArrowLeft, KeyCode::Enter] {
            app.dialog_focus = Default::default();
            assert_eq!(press(&mut app, key), [], "{key:?}");
            assert_eq!(frame(&mut app), []);
        }
        // Leaving the song ends the silence.
        app.game.state = AppState::ConfirmExit;
        app.dialog_focus = rsing_ui::ConfirmChoice::Abort;
        assert_eq!(press(&mut app, KeyCode::Enter), [Sound::Select]);
        assert!(matches!(app.screen, Screen::None));
    }

    #[test]
    fn the_countdown_ticks_and_the_start_sounds_only_well_before_the_first_note() {
        for (gap, expected) in [(20_000, vec![Sound::Go]), (400, vec![])] {
            let mut app = app();
            app.game.state = AppState::SongSelect;
            app.with_sound(Input::Confirm, |app| app.game.select_song(0));
            assert_eq!(app.game.state, AppState::Countdown);
            assert_eq!(app.sounds.played, [], "the first number answers");
            let mut ticks = Vec::new();
            for step in 0..30 {
                app.game.countdown_ms = 3_000.0 - 100.0 * step as f64;
                ticks.extend(frame(&mut app).into_iter().map(|sound| (step, sound)));
            }
            let tick = |step| (step, Sound::Tick);
            assert_eq!(ticks, [tick(0), tick(10), tick(20)]);

            app.game.countdown_ms = 0.0;
            app.game.state = AppState::Gameplay;
            let mut session = long_session();
            session.song.metadata.gap_ms = gap;
            app.screen = Screen::Gameplay(Box::new(session));
            assert_eq!(frame(&mut app), expected, "gap {gap}");
            assert_eq!(frame(&mut app), []);
        }
        // The later excerpts of a medley follow without numbers, and a start
        // that is taken back has no signal.
        let mut app = app();
        app.game.state = AppState::Countdown;
        app.game.countdown_ms = 0.0;
        assert_eq!(frame(&mut app), []);
        app.game.state = AppState::Gameplay;
        app.screen = Screen::Gameplay(Box::new(long_session()));
        assert_eq!(frame(&mut app), []);
        app.screen = Screen::None;
        app.game.state = AppState::Countdown;
        app.game.countdown_ms = 900.0;
        assert_eq!(frame(&mut app), [Sound::Tick]);
        app.game.state = AppState::SongSelect;
        assert_eq!(frame(&mut app), []);
    }

    fn row(score: i64) -> rsing_ui::ResultRow {
        rsing_ui::ResultRow {
            score,
            parts: Some(rsing_scoring::ScoreParts {
                notes: score / 2,
                golden: score / 4,
                line_bonus: score - score / 2 - score / 4,
            }),
            ..Default::default()
        }
    }

    fn show(rows: &[rsing_ui::ResultRow]) -> ResultsMotion {
        let parts: Vec<_> = rows.iter().map(|row| row.counted_parts()).collect();
        ResultsMotion::open(&parts)
    }

    /// What is heard at which time of a results screen drawn at 60 Hz.
    fn reveal(rows: &[rsing_ui::ResultRow], record: bool, mode: MotionMode) -> Vec<(f64, Sound)> {
        let policy = MotionPolicy { mode };
        let mut reveal = Reveal::default();
        let mut motion = show(rows);
        let dt = 1000.0 / 60.0;
        let mut heard = Vec::new();
        for frame in 0..360 {
            if let Some(sound) = reveal.advance(dt, rows, record, &motion, policy) {
                heard.push((frame as f64 * dt, sound));
            }
            motion.advance(dt);
        }
        heard
    }

    #[test]
    fn the_results_count_up_light_their_stars_and_end_with_a_record() {
        // The best singer is the second one.
        let rows = [row(3_000), row(8_000)];
        let heard = reveal(&rows, true, MotionMode::Normal);
        let counts: Vec<f64> = heard
            .iter()
            .filter(|(_, sound)| *sound == Sound::Count)
            .map(|(time, _)| *time)
            .collect();
        assert!((12..=60).contains(&counts.len()), "{counts:?}");
        assert!(counts.windows(2).all(|w| w[1] - w[0] >= 25.0), "{counts:?}");
        assert!((500.0..3_000.0).contains(&counts[0]) && *counts.last().unwrap() < 3_000.0);

        // Every star sounds in the frame that lights it, higher each time.
        let policy = MotionPolicy::default();
        let mut motion = show(&rows);
        motion.advance(3_000.0);
        let stars: Vec<_> = heard
            .iter()
            .filter(|(_, sound)| matches!(sound, Sound::Star(_)))
            .collect();
        assert_eq!(stars.len(), rsing_ui::star_count(8_000));
        for (star, (time, sound)) in stars.into_iter().enumerate() {
            assert_eq!(*sound, Sound::Star(star as u8));
            let points = rsing_ui::STAR_POINTS[star];
            let age = motion.passed_ms(&rows[1].counted_parts(), points, policy);
            let lit = 3_000.0 - age.unwrap();
            assert!((-0.1..18.0).contains(&(time - lit)), "{time} {lit}");
        }

        let (time, sound) = *heard.last().unwrap();
        assert_eq!(sound, Sound::Record);
        assert!((3_699.0..3_720.0).contains(&time), "{time}");

        let without = reveal(&rows, false, MotionMode::Vivid);
        assert_eq!(without, heard[..heard.len() - 1]);
    }

    #[test]
    fn a_reveal_that_is_cut_short_ends_with_one_sound() {
        let rows = [row(8_000)];
        for (record, expected) in [(false, Sound::Star(3)), (true, Sound::Record)] {
            let mut reveal = Reveal::default();
            let mut motion = show(&rows);
            let mut heard = Vec::new();
            for frame in 0..200 {
                if frame == 40 {
                    motion.settle();
                    heard.clear();
                }
                heard.extend(reveal.advance(16.0, &rows, record, &motion, Default::default()));
                motion.advance(16.0);
            }
            assert_eq!(heard, [expected]);
        }
    }

    #[test]
    fn a_reveal_without_motion_is_one_sound() {
        let heard = |rows: &[_], record| -> Vec<Sound> {
            let heard = reveal(rows, record, MotionMode::Reduced);
            assert!(heard.iter().all(|(time, _)| (250.0..320.0).contains(time)));
            heard.into_iter().map(|(_, sound)| sound).collect()
        };
        let stars = rsing_ui::star_count(8_000) as u8;
        assert_eq!(heard(&[row(8_000)], false), [Sound::Star(stars - 1)]);
        assert_eq!(heard(&[row(8_000)], true), [Sound::Record]);
        assert_eq!(heard(&[row(0)], false), []);
        let mut failed = row(8_000);
        failed.mic_failed = true;
        assert_eq!(heard(&[failed], false), []);
    }

    #[test]
    fn a_record_that_is_known_too_late_stays_silent() {
        let mut motion = ResultsMotion::default();
        motion.settle();
        for (known_after, expected) in [(30, Some(Sound::Record)), (60, None)] {
            let mut reveal = Reveal::default();
            let last = (0..90).filter_map(|frame| {
                let record = frame >= known_after;
                let policy = MotionPolicy::default();
                reveal.advance(16.0, &[row(5_000)], record, &motion, policy)
            });
            let record = last.filter(|sound| *sound == Sound::Record).last();
            assert_eq!(record, expected, "after {known_after} frames");
        }
    }
}
