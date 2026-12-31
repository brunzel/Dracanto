//! Karaoke in the application: the songs that follow each other, the title before
//! each of them, and how a song starts and ends that nobody sings for points.
use super::*;
use rsing_ui::count_in::HANDOVER_MS;
use rsing_ui::i18n::message;
use rsing_ui::karaoke::{Queue, TitleCard};
use rsing_ui::song_list::Group;
use rsing_ui::ConfirmChoice;

/// How long the first words stand there before somebody has to sing them.
const LEAD_MS: f64 = 3_000.0;
/// The words come up softly after the title.
const ENTRY_MS: f64 = 260.0;

#[derive(Default)]
pub(super) struct Karaoke {
    pub queue: Queue,
    /// Time since the words of the song took the place of its title.
    pub shown_ms: f64,
}

impl Karaoke {
    /// Opacity of the stage.
    pub(super) fn entered(&self) -> f32 {
        rsing_ui::motion::ease(self.shown_ms / ENTRY_MS)
    }
}

impl GameplaySession {
    /// How long the song has to wait at its start, or where it goes on, until the first
    /// words may be sung.
    fn lead_ms(&self) -> Option<f64> {
        let voices = self.engine.sung(&self.voices);
        let first = voices.filter_map(|voice| voice.model.notes.first());
        let first = first.map(|note| note.start_ms).reduce(f64::min)?;
        let left = first - self.audio.position_ms();
        (0.0..LEAD_MS).contains(&left).then_some(LEAD_MS - left)
    }

    /// Let the song play as soon as its first words have stood there long enough.
    pub(super) fn play_with_lead(&mut self) {
        self.playback.karaoke_wait_ms = self.lead_ms();
        if self.playback.karaoke_wait_ms.is_some() {
            self.audio.pause();
        } else {
            self.audio.resume();
        }
    }
}

impl App {
    /// Nobody is a player here, so the mode begins with the songs.
    pub(super) fn open_karaoke(&mut self) {
        self.leave_modes();
        self.song_select = rsing_ui::SongSelectState::new(&self.game.library);
        self.game.players.names.clear();
        self.game.session.num_players = 0;
        self.game.session.karaoke = true;
        self.game.state = AppState::SongSelect;
    }

    /// The songs that are shown follow the one that was chosen.
    pub(super) fn queue_songs(&mut self) {
        let list = &self.song_select;
        // A search in a playlist finds songs that do not belong together.
        let playlist = list.filter.is_empty() && list.group().is_some_and(Group::is_playlist);
        self.karaoke.queue = Queue::new(list.visible_indices(), list.cursor, playlist);
    }

    /// Keys that mean something else in Karaoke, or nothing; true if this was one.
    pub(super) fn karaoke_key(&mut self, key: KeyCode) -> bool {
        if !self.game.session.karaoke {
            return false;
        }
        match (self.game.state, key) {
            (AppState::Countdown | AppState::Gameplay, KeyCode::KeyN) => self.next_queued_song(),
            (AppState::Countdown, KeyCode::Escape) => self.leave_karaoke_song(),
            (AppState::Countdown, KeyCode::Enter | KeyCode::NumpadEnter) => {
                self.counting.paused = false;
                self.game.countdown_ms = self.game.countdown_ms.min(HANDOVER_MS);
            }
            (AppState::Countdown, KeyCode::Space | KeyCode::KeyP) => {
                self.counting.paused ^= true;
                // Who holds it at the last moment wants to read it.
                self.game.countdown_ms = self.game.countdown_ms.max(HANDOVER_MS);
            }
            (AppState::Countdown, _) => {}
            // Nothing is lost, so there is a choice instead of a question. The way out
            // is selected: Esc and Enter lead back to the songs.
            (AppState::Gameplay, KeyCode::Escape) => {
                self.key_down(KeyCode::KeyP, None);
                self.dialog_focus = ConfirmChoice::Abort;
            }
            // There are no views, no levels, and nothing without the lyrics.
            (AppState::Gameplay, KeyCode::KeyV | KeyCode::KeyD | KeyCode::KeyL) => {}
            _ => return false,
        }
        true
    }

    /// N: the next song of the list, whether it is a playlist or not. The last song
    /// has none.
    pub(super) fn next_queued_song(&mut self) {
        if self.karaoke.queue.next().is_some() {
            self.reset_dialog_focus();
            self.follow_queue(true);
        }
    }

    /// The song is over. Without sound it ended at once, and so would all others.
    pub(super) fn finish_karaoke_song(&mut self, session: &GameplaySession) {
        if session.audio.reached_eof() || session.reached_end() {
            self.follow_queue(self.karaoke.queue.plays_on());
        } else {
            let text = tr("The song has stopped, because there is no sound.");
            self.tools.say(text.into(), true);
            self.leave_karaoke_song();
        }
    }

    /// Say that a song cannot be played, and go on without it.
    pub(super) fn skip_broken_song(&mut self) {
        let title = self.game.selected_song().map(|song| song.title.clone());
        let title = [("title", title.unwrap_or_default())];
        let text = message("{title} can't be played and was skipped.", &title);
        self.tools.say(text, true);
        self.follow_queue(self.karaoke.queue.skips());
    }

    /// Back to the songs, on the one that was sung.
    pub(super) fn leave_karaoke_song(&mut self) {
        self.return_to_songs(self.karaoke.queue.current());
    }

    /// Go on with the next song, or show it in the list. Behind the last one the list
    /// is shown as it was.
    fn follow_queue(&mut self, plays: bool) {
        // The song fades out by itself.
        self.screen = Screen::None;
        let queue = &mut self.karaoke.queue;
        let next = if plays { queue.advance() } else { queue.next() };
        match next {
            Some(song) if plays => {
                self.counting = Default::default();
                self.game.select_song(song);
            }
            next => self.return_to_songs(next.or(self.karaoke.queue.current())),
        }
    }

    fn return_to_songs(&mut self, song: Option<usize>) {
        self.screen = Screen::None;
        self.karaoke = Default::default();
        self.game.state = AppState::SongSelect;
        let list = &mut self.song_select;
        let place = list.visible_indices().iter().position(|&i| Some(i) == song);
        if let Some(place) = place {
            list.browse(place as i32 - list.cursor as i32);
        }
    }

    /// Leave the mode for the page that it was opened from.
    pub(super) fn close_karaoke(&mut self) {
        self.game.session.karaoke = false;
        self.karaoke = Default::default();
        self.game.state = AppState::SingMenu;
    }
}

/// Draw the title over the picture of the song, and return the place of its cover.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_title(
    card: &TitleCard<'_>,
    over_picture: bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Option<(Rect, f32)> {
    if over_picture {
        let dark = SCRIM.with_alpha(rsing_ui::backdrop::SCREEN_SCRIM);
        list.rrect(-2.0, -2.0, w + 4.0, h + 4.0, 0.0, dark);
    }
    hits.extend(card.draw(text, gpu, list, w, h));
    card.cover(w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};
    use rsing_ui::pointer::{Action, Command};

    /// Karaoke with five songs, "Song 0" to "Song 4".
    fn app() -> App {
        let mut app = app_with(&long_session().song);
        let song = app.game.library.remove(0);
        app.game.library = (0..5)
            .map(|i| {
                let mut song = song.clone();
                song.title = format!("Song {i}");
                song.txt_path = format!("{i}.txt").into();
                song.facts.key = format!("key {i}");
                song
            })
            .collect();
        app.settings.player_names = vec!["Mia".into(), "Noah".into()];
        app.open_karaoke();
        app.update_song_select(16.0);
        app
    }

    /// The song of the queue plays. It is silent, and nobody has to load anything.
    fn play(app: &mut App) {
        let mut session = long_session();
        let parts = app.game.session.parts();
        let clock = session.audio.clock().clone();
        session.engine = rsing_ui::GameplayEngine::with_voices(
            &session.song,
            &session.voices,
            &parts,
            44_100,
            2_048,
            clock,
            rsing_scoring::Difficulty::Easy,
        );
        app.configure_engine(&mut session.engine);
        session.num_players = 0;
        session.names.clear();
        session.mic = rsing_platform::mic::MicCapture::new(44_100, 2_048, 0);
        app.set_the_stage(
            &session.audio,
            &session.engine,
            &session.voices,
            &mut session.show,
            60_000.0,
        );
        app.karaoke.queue.arrive();
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
    }

    fn song(app: &mut App) -> &mut GameplaySession {
        match &mut app.screen {
            Screen::Gameplay(session) => session,
            Screen::None => panic!("no song"),
        }
    }

    /// Whether a title is shown, and which song it is about.
    fn titled(app: &App) -> Option<usize> {
        let countdown = app.game.state == AppState::Countdown;
        countdown.then_some(app.game.session.song_index?)
    }

    /// The song that is selected in the list, if this is shown.
    fn listed(app: &App) -> Option<usize> {
        let list = app.game.state == AppState::SongSelect;
        list.then(|| app.song_select.selected(&app.game.library))?
    }

    fn press(app: &mut App, key: KeyCode) {
        app.key_down(key, None);
    }

    fn end(app: &mut App) {
        song(app).audio.seek(f64::MAX);
        app.finish_song();
    }

    fn open_playlist(app: &mut App, songs: std::ops::Range<usize>) {
        let list = app.panels.lists.create("Evening").unwrap();
        for song in songs {
            app.panels.lists.add(list, &app.game.library[song]);
        }
        app.browsing.open = false;
        app.update_song_select(16.0);
        assert!((app.song_select).show_group(&app.game.library, "/playlist/Evening"));
        press(app, KeyCode::Home);
    }

    #[test]
    fn the_songs_come_first_and_lead_back_to_the_page_of_sing() {
        let mut app = app();
        assert_eq!(app.game.state, AppState::SongSelect);
        assert_eq!(app.game.session.num_players, 0);
        assert!(app.game.players.names.is_empty());
        press(&mut app, KeyCode::Escape);
        assert_eq!(app.game.state, AppState::SingMenu);
        assert!(!app.game.session.karaoke);
        // Every other mode ends it as well.
        app.open_karaoke();
        app.open_entry(Entry::Normal);
        assert!(!app.game.session.karaoke);
    }

    #[test]
    fn songs_of_a_playlist_follow_each_other() {
        let mut app = app();
        open_playlist(&mut app, 1..4);
        press(&mut app, KeyCode::Enter);
        assert_eq!(titled(&app), Some(1));
        assert_eq!(app.karaoke.queue.place(), Some((1, 3)));
        assert!(
            app.game.countdown_ms > 4_900.0,
            "five seconds for the title"
        );
        play(&mut app);
        end(&mut app);
        assert_eq!(titled(&app), Some(2));
        assert_eq!(app.karaoke.queue.place(), Some((2, 3)));
        play(&mut app);
        end(&mut app);
        play(&mut app);
        assert!(!app.gameplay_controls().next, "it is the last one");
        end(&mut app);
        // After the last one the songs are shown again.
        assert_eq!(listed(&app), Some(3));
        assert!(app.karaoke.queue.is_empty() && app.results.is_empty());
    }

    #[test]
    fn other_groups_and_searches_return_to_the_songs_on_the_next_one() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        assert_eq!((titled(&app), app.karaoke.queue.place()), (Some(0), None));
        play(&mut app);
        end(&mut app);
        assert_eq!(listed(&app), Some(1));
        // The list is entered again without losing the place.
        app.browsing.open = false;
        app.update_song_select(16.0);
        assert_eq!(listed(&app), Some(1));

        // What a search finds in a playlist is no playlist.
        open_playlist(&mut app, 1..4);
        app.song_select.set_filter("song".into(), &app.game.library);
        press(&mut app, KeyCode::Enter);
        assert_eq!(app.karaoke.queue.place(), None);
    }

    #[test]
    fn n_goes_to_the_next_song_from_everywhere() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::KeyN);
        assert_eq!(titled(&app), Some(1), "from the title");
        play(&mut app);
        press(&mut app, KeyCode::KeyN);
        assert_eq!(titled(&app), Some(2), "from the song");
        assert!(matches!(app.screen, Screen::None));
        play(&mut app);
        press(&mut app, KeyCode::KeyP);
        press(&mut app, KeyCode::KeyN);
        assert_eq!(titled(&app), Some(3), "from the pause");
        app.mouse_action(Action::Command(Command::NextSong));
        assert_eq!(titled(&app), Some(4), "with the mouse");
        // There is no other after the last, so the key is no way out.
        press(&mut app, KeyCode::KeyN);
        assert_eq!(titled(&app), Some(4));
        play(&mut app);
        press(&mut app, KeyCode::KeyN);
        assert!(app.on_stage());
        press(&mut app, KeyCode::KeyP);
        press(&mut app, KeyCode::KeyN);
        assert!(app.user_paused());
    }

    #[test]
    fn a_song_that_cannot_be_played_is_skipped_with_a_notice() {
        let mut app = app();
        // Alone it leads back to the songs, on the next one.
        press(&mut app, KeyCode::Enter);
        app.begin_gameplay();
        assert_eq!(listed(&app), Some(1));
        let said = |app: &mut App| app.tools.toast.take().map(|toast| toast.text);
        let skipped = |i| Some(format!("Song {i} can't be played and was skipped."));
        assert_eq!(said(&mut app), skipped(0));
        // Whoever wanted the next song gets the one after it.
        press(&mut app, KeyCode::Enter);
        press(&mut app, KeyCode::KeyN);
        app.begin_gameplay();
        assert_eq!((titled(&app), said(&mut app)), (Some(3), skipped(2)));
        press(&mut app, KeyCode::Escape);

        // A playlist goes on by itself, and ends even if nothing in it can be played.
        open_playlist(&mut app, 0..3);
        press(&mut app, KeyCode::Enter);
        for i in 0..3 {
            assert_eq!(titled(&app), Some(i));
            app.begin_gameplay();
            assert_eq!(said(&mut app), skipped(i));
        }
        assert_eq!(listed(&app), Some(2));
    }

    #[test]
    fn the_title_can_be_skipped_and_held() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        for key in [KeyCode::Space, KeyCode::KeyP] {
            press(&mut app, key);
            assert!(app.counting.paused);
            press(&mut app, key);
            assert!(!app.counting.paused);
        }
        // There are no parts, singers or levels to choose.
        press(&mut app, KeyCode::Space);
        for key in [KeyCode::Tab, KeyCode::Digit1, KeyCode::KeyD, KeyCode::KeyV] {
            press(&mut app, key);
        }
        assert!(app.counting.paused && titled(&app) == Some(0));
        press(&mut app, KeyCode::Enter);
        assert!(!app.counting.paused);
        assert!(app.game.countdown_ms <= HANDOVER_MS);
        press(&mut app, KeyCode::Escape);
        assert_eq!(listed(&app), Some(0));
        assert!(app.karaoke.queue.is_empty());
    }

    #[test]
    fn nothing_counts_and_no_microphone_listens() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        // Neither the title nor the song asks for microphones, which would be opened here.
        app.update_microphones(16.0);
        assert!(app.setup_mic.is_none());
        play(&mut app);
        app.update_microphones(16.0);
        assert!(app.setup_mic.is_none() && song(&mut app).mic.inputs().is_empty());
        assert_eq!(app.slowest_mic_ms(), 0.0);
        assert_eq!(song(&mut app).engine.mic_delay_ms(), 0.0);
        assert!(song(&mut app).recording.is_none());
        song(&mut app).audio.seek(45_000.0);
        song(&mut app).engine.process_sound(&[]);
        assert!(
            song(&mut app).engine.all_decided(),
            "the end can be skipped"
        );
        end(&mut app);
        assert!(app.results.is_empty() && app.game.state != AppState::Results);
    }

    #[test]
    fn a_line_that_is_over_was_not_missed() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        let session = song(&mut app);
        session.audio.seek(45_000.0);
        session.engine.process_sound(&[]);
        session.present(16.0, &[], false);
        assert!(session.engine.all_decided());
        // The time bar would show it in red.
        assert_eq!(session.show.line_result(0, 0), None);
    }

    #[test]
    fn keys_of_the_stage_do_nothing_and_the_others_stay() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        let before = app.settings.clone();
        for key in [KeyCode::KeyV, KeyCode::KeyD, KeyCode::KeyL] {
            press(&mut app, key);
        }
        assert_eq!(app.settings, before);
        let hidden = app.hidden_parts();
        assert!(!hidden.lyrics && !hidden.notes);
        press(&mut app, KeyCode::KeyS);
        assert_eq!(song(&mut app).audio.position_ms(), 16_000.0);
        press(&mut app, KeyCode::KeyE);
        assert_eq!(app.game.state, AppState::Settings);
        press(&mut app, KeyCode::Escape);
        assert!(app.user_paused());
    }

    #[test]
    fn the_original_voice_has_a_level_of_its_own() {
        let mut app = app();
        assert_eq!(app.settings.singing.karaoke_vocals, 0);
        app.settings.singing.vocal_level = 80;
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        press(&mut app, KeyCode::KeyI);
        press(&mut app, KeyCode::KeyI);
        press(&mut app, KeyCode::KeyU);
        let level = |app: &App| {
            let prefs = &app.settings.singing;
            (prefs.karaoke_vocals, prefs.vocal_level)
        };
        assert_eq!(level(&app), (5, 80));
        play(&mut app);
        assert_eq!(song(&mut app).audio.vocal_status().level, 5);
        app.close_karaoke();
        play(&mut app);
        assert_eq!(song(&mut app).audio.vocal_status().level, 80);
        press(&mut app, KeyCode::KeyI);
        assert_eq!(level(&app), (5, 85));
    }

    #[test]
    fn esc_and_enter_lead_from_the_song_to_the_list() {
        let mut app = app();
        press(&mut app, KeyCode::ArrowRight);
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        press(&mut app, KeyCode::Escape);
        assert!(app.user_paused());
        // A second Esc closes the pause, as everywhere.
        press(&mut app, KeyCode::Escape);
        assert!(app.on_stage() && !app.user_paused());
        press(&mut app, KeyCode::Escape);
        press(&mut app, KeyCode::Enter);
        assert_eq!(listed(&app), Some(1), "without a question, on this song");
        assert!(app.karaoke.queue.is_empty());
        // The way out does not start the next song of a playlist either, not even
        // after the last word.
        open_playlist(&mut app, 1..4);
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        song(&mut app).audio.seek(45_000.0);
        song(&mut app).engine.process_sound(&[]);
        press(&mut app, KeyCode::Escape);
        press(&mut app, KeyCode::Enter);
        assert_eq!(listed(&app), Some(1));
    }

    #[test]
    fn closing_the_window_ends_the_song_and_the_queue() {
        let mut app = app();
        open_playlist(&mut app, 1..4);
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        app.request_statistics_quit();
        assert_eq!(listed(&app), Some(1));
        assert!(app.karaoke.queue.is_empty() && app.results.is_empty());
    }

    #[test]
    fn the_pause_starts_the_song_again_without_its_title() {
        let mut app = app();
        open_playlist(&mut app, 1..4);
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        let choices = |app: &App| pause_screen::choices(app.gameplay_controls());
        press(&mut app, KeyCode::KeyP);
        use ConfirmChoice::{Abort, NextSong, Restart, Resume, Settings};
        assert_eq!(choices(&app), [Resume, Restart, NextSong, Settings, Abort]);
        press(&mut app, KeyCode::KeyR);
        assert_eq!(titled(&app), Some(1));
        assert_eq!(app.game.countdown_ms, 0.0);
        assert_eq!(app.karaoke.queue.place(), Some((1, 3)), "the list goes on");
    }

    #[test]
    fn a_song_that_begins_with_words_waits_for_them() {
        let mut app = app();
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        // The first word is sung after 20 s.
        let session = song(&mut app);
        session.play_with_lead();
        assert_eq!(session.playback.karaoke_wait_ms, None);
        session.audio.seek(19_000.0);
        session.play_with_lead();
        assert_eq!(session.playback.karaoke_wait_ms, Some(2_000.0));
        assert!(!session.runs());
        session.wait_for_words(100.0);
        assert_eq!(session.playback.karaoke_wait_ms, Some(1_900.0));
        // A pause in the middle of the song waits for nothing.
        session.audio.seek(30_000.0);
        session.play_with_lead();
        assert!(session.runs());
    }

    #[test]
    fn the_library_waits_for_the_queue_only() {
        let mut app = app();
        assert!(app.library_may_change(), "in the list of the songs");
        press(&mut app, KeyCode::Enter);
        play(&mut app);
        press(&mut app, KeyCode::KeyE);
        assert!(!app.library_may_change());
        press(&mut app, KeyCode::Escape);
        end(&mut app);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(app.library_may_change());
    }

    #[test]
    fn no_medley_begins_in_karaoke() {
        let mut app = app();
        for key in [KeyCode::F2, KeyCode::F9] {
            press(&mut app, key);
            assert!(!app.medley.enabled && app.game.state == AppState::SongSelect);
        }
        open_playlist(&mut app, 0..5);
        app.modifiers = winit::keyboard::ModifiersState::SHIFT;
        press(&mut app, KeyCode::F5);
        app.modifiers = Default::default();
        assert!(app.panel_open());
        press(&mut app, KeyCode::F9);
        assert!(!app.medley.enabled && app.panel_open());
    }

    /// The whole way with an output device: title, song and the next title.
    #[test]
    fn a_song_from_a_file_is_played_without_players() {
        let folder = std::env::temp_dir().join(format!("rsing-karaoke-{}", std::process::id()));
        let songs = ["a", "b"].map(|name| folder.join(name));
        for (i, song) in songs.iter().enumerate() {
            std::fs::create_dir_all(song).unwrap();
            let duet = ["", "P2\n: 32 4 0 Two\n"][i];
            let part = ["", "P1\n"][i];
            let chart = format!("#TITLE:Song {i}\n#ARTIST:Test\n#BPM:120\n#AUDIO:song.wav\n{part}: 8 4 0 One\n{duet}E\n");
            std::fs::write(song.join("notes.txt"), chart).unwrap();
            std::fs::write(song.join("song.wav"), crate::tests::silent_wav(20_000)).unwrap();
        }
        let library = rsing_library::scan_library(&folder).songs;
        assert_eq!(library.len(), 2);
        let mut app = App::from_library(library, Default::default(), theme_catalog());
        app.open_karaoke();
        app.update_song_select(16.0);
        for i in 0..2 {
            app.karaoke.queue = Queue::new(&[0, 1], i, true);
            app.game.select_song(i);
            app.begin_gameplay();
            let session = song(&mut app);
            assert_eq!((session.num_players, session.names.len()), (0, 0));
            assert_eq!(session.voices.len(), i + 1);
            // The first word comes after a second, so it is shown before the song starts.
            assert_eq!(session.playback.karaoke_wait_ms, Some(2_000.0));
            assert!(session.recording.is_none());
        }
        app.leave_karaoke_song();
        std::fs::remove_dir_all(folder).unwrap();
    }
}
