//! Game controllers in the application. Every button becomes the key that does
//! the same on the screen that is open, so a screen needs no code of its own.
//!
//! [`meaning`] is the table. A screen that is not in it works all the same: the
//! cross and the left stick are the arrows, the lower button is Enter and the right
//! one Escape. The hints in `rsing-ui/src/pad.rs` name the buttons the other way
//! round and have to fit.

use rsing_platform::gamepad::{Button, Event, Gamepads, PadId, PadKind};
use rsing_render::PadStyle;
use rsing_ui::pad::{self, Look};
use rsing_ui::screen_keyboard::ScreenKeyboard;

use super::*;

/// A key without a meaning of its own; it only carries a letter.
const LETTER: KeyCode = KeyCode::NonConvert;

/// What a button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Meaning {
    Key(KeyCode),
    /// Shift and Tab.
    TabBack,
    /// Shift and this arrow: the next or previous letter of the song list.
    Letter(KeyCode),
    /// The next or previous player of the microphone test.
    Player(i32),
    /// Letters to write with.
    Letters,
    Nothing,
}

/// Where a button is pressed.
#[derive(Clone, Copy, Debug)]
struct Place {
    state: AppState,
    paused: bool,
    /// The song selection fills the queue of a medley.
    medley: bool,
    /// The songs are grouped by artist: there are too many groups to go one by one.
    artists: bool,
    /// The screen says that results could not be saved, and two keys say what to
    /// do about it.
    unsaved: bool,
    /// The help is open.
    help: bool,
    /// A list lies over the screen, see [`panels`].
    list: bool,
}

/// The usual meaning, on every screen that does not say something else.
fn usual(button: Button) -> Meaning {
    use Meaning::*;
    match button {
        Button::Up => Key(KeyCode::ArrowUp),
        Button::Down => Key(KeyCode::ArrowDown),
        Button::Left => Key(KeyCode::ArrowLeft),
        Button::Right => Key(KeyCode::ArrowRight),
        Button::South | Button::Start => Key(KeyCode::Enter),
        Button::East => Key(KeyCode::Escape),
        Button::LeftShoulder => TabBack,
        Button::RightShoulder => Key(KeyCode::Tab),
        Button::LeftTrigger => Key(KeyCode::PageUp),
        Button::RightTrigger => Key(KeyCode::PageDown),
        Button::View => Key(KeyCode::F1),
        Button::West | Button::North | Button::LeftStick | Button::RightStick => Nothing,
    }
}

/// The table: a new screen gets an arm here if it needs more than [`usual`].
fn meaning(place: Place, button: Button) -> Meaning {
    use Button::*;
    use Meaning::{Key, Letter, Letters, Nothing, Player, TabBack};
    let on_stage = matches!(
        place.state,
        AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit
    );
    if place.help {
        return match button {
            LeftStick | RightStick => Letters,
            button => usual(button),
        };
    }
    if place.list {
        return match button {
            West => Key(KeyCode::Delete),
            North => Key(KeyCode::F3),
            Start => Key(KeyCode::F9),
            LeftStick | RightStick => Letters,
            button => usual(button),
        };
    }
    if place.unsaved && !on_stage {
        match button {
            West => return Key(KeyCode::F5),
            North => return Key(KeyCode::F6),
            _ => {}
        }
    }
    match (place.state, button) {
        // Every button skips it.
        (AppState::Splash, _) => Key(KeyCode::Enter),
        (AppState::SongSelect, West) => Key(KeyCode::Tab),
        (AppState::SongSelect, North) => Key(KeyCode::F3),
        (AppState::SongSelect, LeftShoulder) if place.artists => Letter(KeyCode::ArrowUp),
        (AppState::SongSelect, RightShoulder) if place.artists => Letter(KeyCode::ArrowDown),
        (AppState::SongSelect, LeftShoulder) => Key(KeyCode::ArrowUp),
        (AppState::SongSelect, RightShoulder) => Key(KeyCode::ArrowDown),
        (AppState::SongSelect, Start) if place.medley => Key(KeyCode::F9),
        (AppState::SongSelect, Start) => Key(KeyCode::F8),
        (AppState::SongSelect, LeftTrigger) => Letter(KeyCode::ArrowLeft),
        (AppState::SongSelect, RightTrigger) => Letter(KeyCode::ArrowRight),
        // Beside the letters, which the left stick opens.
        (AppState::SongSelect, RightStick) => Key(KeyCode::F5),
        (AppState::SongSelect | AppState::Profiles | AppState::Stats, LeftStick | RightStick) => {
            Letters
        }
        (AppState::Profiles, West) => Key(KeyCode::F3),
        (AppState::Profiles, North) => Key(KeyCode::F4),
        (AppState::PlayerSelect, West) => Key(KeyCode::KeyD),
        (AppState::Settings, West) => Key(KeyCode::Delete),
        (AppState::Settings, LeftTrigger) => TabBack,
        (AppState::Settings, RightTrigger) => Key(KeyCode::Tab),
        (AppState::Results, LeftTrigger) => Key(KeyCode::ArrowUp),
        (AppState::Results, RightTrigger) => Key(KeyCode::ArrowDown),
        (AppState::ChallengeRound | AppState::Party, West) => Key(KeyCode::KeyR),
        // The song editor is not for controllers.
        (AppState::ChartCheck, South | Start) => Nothing,
        (AppState::Results, West) => Key(KeyCode::KeyR),
        (AppState::Results, North) => Key(KeyCode::F7),
        // Nothing is written there.
        (AppState::Results, LeftStick | RightStick) => Key(KeyCode::KeyV),
        (AppState::PitchTest, West) => Key(KeyCode::Tab),
        (AppState::OpenMic, North) => Key(KeyCode::Space),
        (AppState::OpenMic, West) => Key(KeyCode::Delete),
        (AppState::OpenMic, LeftStick | RightStick) => Key(KeyCode::F2),
        (AppState::OpenMic, LeftTrigger) => Key(KeyCode::KeyL),
        (AppState::OpenMic, RightTrigger) => Key(KeyCode::KeyA),
        (AppState::PitchTest, North) => Key(phones::KEY),
        (AppState::PitchTest, LeftStick | RightStick) => Key(KeyCode::Delete),
        (AppState::PitchTest, LeftShoulder) => Player(-1),
        (AppState::PitchTest, RightShoulder) => Player(1),
        // A duet is counted in: who sings which part.
        (AppState::Countdown, West) => Key(KeyCode::Tab),
        (AppState::Countdown, Start) => Key(KeyCode::Space),
        // Karaoke: the next song.
        (AppState::Countdown, North) => Key(KeyCode::KeyN),
        (AppState::Countdown, LeftShoulder) => Key(KeyCode::Digit1),
        (AppState::Countdown, RightShoulder) => Key(KeyCode::Digit2),
        (AppState::Countdown, LeftTrigger) => Key(KeyCode::Digit3),
        (AppState::Countdown, RightTrigger) => Key(KeyCode::Digit4),
        // Pages, where no music plays. Elsewhere these keys change the volume, and
        // nobody would look for "louder" on the left.
        (AppState::Profiles | AppState::Stats | AppState::ChartCheck, _) => usual(button),
        (_, LeftTrigger | RightTrigger) => Nothing,
        (AppState::Gameplay, Start) => Key(KeyCode::KeyP),
        (AppState::Gameplay, _) if place.paused => usual(button),
        (AppState::Gameplay, West) => Key(KeyCode::KeyS),
        (AppState::Gameplay, North) => Key(KeyCode::KeyN),
        (AppState::Gameplay, East | View) => usual(button),
        // A thumb that slips must not do anything to a song.
        (AppState::Gameplay, _) => Nothing,
        _ => usual(button),
    }
}

/// The controllers and what the game has to remember about them.
#[derive(Default)]
pub(super) struct PadInput {
    /// Listens from the first moment on that it is wanted, until the end.
    pads: Option<Gamepads>,
    #[cfg_attr(test, allow(dead_code))]
    started: bool,
    /// The controller that was used last. `None` once somebody uses the
    /// keyboard or the mouse.
    used: Option<(PadId, PadKind)>,
    /// Where the button went down that is held now.
    held_on: Option<(AppState, bool)>,
    /// Letters on the screen, while they are open.
    keyboard: Option<ScreenKeyboard>,
    /// The controller of this song is gone, and the song has to pause.
    pause_due: bool,
    /// The song is paused for that reason.
    lost: bool,
}

impl PadInput {
    /// The keyboard or the mouse is used now.
    pub(super) fn leave(&mut self) {
        self.used = None;
        self.keyboard = None;
        self.held_on = None;
    }

    /// A controller was used last. The hints on the screen follow a little later.
    pub(super) fn in_use(&self) -> bool {
        self.used.is_some()
    }

    /// Why the song is paused, if a lost controller is the reason.
    pub(super) fn pause_note(&self) -> Option<&'static str> {
        self.lost.then(|| tr("Controller disconnected"))
    }

    pub(super) fn letters(&self) -> Option<&ScreenKeyboard> {
        self.keyboard.as_ref()
    }

    fn look(&self, settings: &rsing_library::Settings) -> Option<Look> {
        use rsing_library::PadSigns;
        let (_, kind) = self.used?;
        let style = match (settings.pad_signs, kind) {
            (PadSigns::Xbox, _) | (PadSigns::Automatic, PadKind::Xbox) => PadStyle::Xbox,
            (PadSigns::PlayStation, _) | (PadSigns::Automatic, PadKind::PlayStation) => {
                PadStyle::PlayStation
            }
            (PadSigns::Automatic, PadKind::Other) => PadStyle::Plain,
        };
        Some(Look {
            style,
            swapped: settings.pad_swapped,
        })
    }
}

impl App {
    /// Once per frame, before anything is drawn. The loop draws all the time, so
    /// nobody has to wake it up for a button.
    pub(super) fn update_gamepads(&mut self) {
        let wanted = self.settings.gamepad;
        #[cfg(not(test))]
        if wanted && !self.gamepad.started {
            self.gamepad.started = true;
            self.gamepad.pads = Gamepads::listen();
        }
        // Controllers are also heard while another program has the focus. The
        // song editor belongs to the keyboard and the mouse.
        let listening = wanted && !self.model_test.suspended && !self.game.state.is_editor();
        let mut events = Vec::new();
        if let Some(pads) = &mut self.gamepad.pads {
            pads.set_sensitivity(self.settings.stick_sensitivity as u8);
            for event in pads.poll(listening) {
                let kind = match event {
                    Event::Press { pad, .. } => pads.kind(pad),
                    _ => None,
                };
                events.push((event, kind.unwrap_or_default()));
            }
        }
        for (event, kind) in events {
            self.pad_event(event, kind);
        }
        if !wanted {
            self.gamepad.leave();
        }
        self.settle_gamepads();
    }

    /// Bring everything into line with what the events have changed.
    fn settle_gamepads(&mut self) {
        if !self.user_paused() {
            self.gamepad.lost = false;
        }
        if self.gamepad.pause_due {
            if !self.on_stage() {
                self.gamepad.pause_due = false;
            } else if self.game.state == AppState::Gameplay {
                if !self.user_paused() {
                    self.key_down(KeyCode::KeyP, None);
                }
                self.gamepad.pause_due = false;
                self.gamepad.lost = self.user_paused();
            }
        }
        if self.typed_text().is_none() {
            self.gamepad.keyboard = None;
        }
        pad::set_look(self.gamepad.look(&self.settings));
    }

    fn pad_event(&mut self, event: Event, kind: PadKind) {
        match event {
            Event::Press {
                pad,
                button,
                repeat,
            } => {
                let button = self.confirming(button);
                let here = (self.game.state, self.gamepad.keyboard.is_some());
                if repeat {
                    if self.gamepad.held_on != Some(here) {
                        // What was held for the screen before means nothing here.
                        if let Some(pads) = &mut self.gamepad.pads {
                            pads.stop_repeating();
                        }
                        return;
                    }
                } else {
                    self.gamepad.used = Some((pad, kind));
                    self.gamepad.held_on = Some(here);
                    // Shows the buttons over the song, with their signs.
                    self.wake_controls();
                }
                if here.1 {
                    self.letters_button(button, repeat);
                } else {
                    self.pad_button(button, repeat);
                }
            }
            Event::Release { button, .. } => match button {
                Button::Left => self.key_up(KeyCode::ArrowLeft),
                Button::Right => self.key_up(KeyCode::ArrowRight),
                Button::Up | Button::LeftShoulder => self.key_up(KeyCode::ArrowUp),
                Button::Down | Button::RightShoulder => self.key_up(KeyCode::ArrowDown),
                _ => {}
            },
            Event::Lost(pad) => {
                if self.gamepad.used.is_some_and(|(used, _)| used == pad) {
                    self.gamepad.leave();
                    self.gamepad.pause_due = self.on_stage();
                }
            }
        }
    }

    /// The setting exchanges the two buttons that say yes and no.
    fn confirming(&self, button: Button) -> Button {
        match button {
            Button::South if self.settings.pad_swapped => Button::East,
            Button::East if self.settings.pad_swapped => Button::South,
            button => button,
        }
    }

    fn pad_button(&mut self, button: Button, repeat: bool) {
        let place = Place {
            state: self.game.state,
            paused: self.user_paused(),
            medley: self.medley.enabled,
            artists: self.song_select.group_by == rsing_library::GroupBy::Artist,
            unsaved: self.statistics.asks()
                && stats::shows_save_status(self.game.state, self.medley.enabled),
            help: self.help.is_some(),
            list: self.panel_open() || self.setting_list_open(),
        };
        let meaning = meaning(place, button);
        if repeat && !self.pad_repeats(meaning) {
            return;
        }
        let naming = self.names_something();
        match meaning {
            Meaning::Key(key) => self.pad_key(key, None, ModifiersState::empty()),
            // Playback has no letters.
            Meaning::Letter(_) if self.jukebox.on() => {}
            Meaning::Letter(key) => self.pad_key(key, None, ModifiersState::SHIFT),
            Meaning::TabBack => self.pad_key(KeyCode::Tab, None, ModifiersState::SHIFT),
            Meaning::Player(by) => {
                if let Some(test) = &mut self.pitch_test {
                    let players = rsing_ui::MAX_PLAYERS as i32;
                    let next = (test.state.current as i32 + by).rem_euclid(players);
                    test.state.select_player(next as usize);
                }
            }
            Meaning::Letters => self.open_letters(),
            Meaning::Nothing => {}
        }
        // A new profile or playlist needs a name first of all.
        if self.names_something() && !naming {
            self.open_letters();
        }
    }

    /// Whether a held button goes on. Songs pass by with their own speed.
    fn pad_repeats(&self, meaning: Meaning) -> bool {
        if let Meaning::Letter(_) = meaning {
            return true;
        }
        let Meaning::Key(key) = meaning else {
            return false;
        };
        match key {
            KeyCode::ArrowLeft | KeyCode::ArrowRight => match self.game.state {
                _ if self.help.is_some() => true,
                AppState::SongSelect => false,
                AppState::Settings if self.setting_list_open() => false,
                AppState::Settings => {
                    let row = self.settings_page.focused();
                    row.is_some_and(rsing_ui::settings_page::Row::counts)
                }
                _ => true,
            },
            KeyCode::ArrowUp | KeyCode::ArrowDown
                if self.game.state == AppState::SongSelect
                    && self.help.is_none()
                    && !self.panel_open() =>
            {
                false
            }
            KeyCode::ArrowUp | KeyCode::ArrowDown | KeyCode::PageUp | KeyCode::PageDown => true,
            _ => false,
        }
    }

    /// Do what this key does on the keyboard, whatever is held down there.
    fn pad_key(&mut self, key: KeyCode, typed: Option<char>, modifiers: ModifiersState) {
        let real = std::mem::replace(&mut self.modifiers, modifiers);
        self.with_sound(sounds::Input::key(key), |app| app.key_down(key, typed));
        self.hold_key(key);
        self.modifiers = real;
    }

    /// Whether a new name is being written.
    fn names_something(&self) -> bool {
        self.panels.name().is_some()
            || (self.game.state == AppState::Profiles && self.statistics.profile_creating)
    }

    /// The text that letters would go to now. A new screen with a text to write
    /// belongs here, and its stick into [`meaning`].
    fn typed_text(&self) -> Option<&str> {
        if let Some(open) = &self.help {
            return Some(open.query());
        }
        if self.panel_open() {
            return self.panels.name();
        }
        let statistics = &self.statistics;
        match self.game.state {
            AppState::SongSelect if self.jukebox.on() => None,
            AppState::SongSelect => Some(&self.song_select.filter),
            AppState::Stats if statistics.ui.focus == 2 => Some(&statistics.ui.query.category),
            AppState::Stats => Some(&statistics.ui.query.search),
            AppState::Profiles if statistics.profile_delete_target.is_some() => None,
            AppState::Profiles if statistics.profile_creating => Some(&statistics.profile_name),
            AppState::Profiles => Some(&statistics.profile_search),
            _ => None,
        }
    }

    /// What the keyboard on the screen shows of the open field.
    pub(super) fn letters_text(&self) -> String {
        let open = self.gamepad.keyboard.is_some();
        let text = self.typed_text().filter(|_| open);
        text.unwrap_or_default().to_string()
    }

    fn open_letters(&mut self) {
        if self.typed_text().is_some() {
            self.gamepad.keyboard = Some(ScreenKeyboard::new(self.settings.language));
        }
    }

    /// A button while the letters are open.
    fn letters_button(&mut self, button: Button, repeat: bool) {
        let moves = matches!(
            button,
            Button::Up | Button::Down | Button::Left | Button::Right | Button::West
        );
        if repeat && !moves {
            return;
        }
        let last = self.typed_text().and_then(|text| text.chars().last());
        let Some(keyboard) = &mut self.gamepad.keyboard else {
            return;
        };
        let write = |app: &mut App, letter: char| {
            app.pad_key(LETTER, Some(letter), ModifiersState::empty());
        };
        let erase = |app: &mut App| {
            app.pad_key(KeyCode::Backspace, None, ModifiersState::empty());
        };
        match button {
            Button::Up => keyboard.go(0, -1),
            Button::Down => keyboard.go(0, 1),
            Button::Left => keyboard.go(-1, 0),
            Button::Right => keyboard.go(1, 0),
            Button::LeftShoulder => keyboard.change_page(-1),
            Button::RightShoulder => keyboard.change_page(1),
            Button::LeftTrigger | Button::RightTrigger => keyboard.change_case(),
            Button::South => {
                if let Some(written) = keyboard.press(last) {
                    if written.replaces {
                        erase(self);
                    }
                    write(self, written.letter);
                }
            }
            Button::West => erase(self),
            Button::North => write(self, ' '),
            Button::Start => {
                self.gamepad.keyboard = None;
                // The name is complete, and nothing else is asked for.
                if self.help.is_none() && self.names_something() {
                    self.pad_key(KeyCode::Enter, None, ModifiersState::empty());
                }
            }
            Button::East | Button::LeftStick | Button::RightStick => {
                self.gamepad.keyboard = None;
            }
            Button::View => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};

    const PAD: PadId = 3;

    /// The next test on this thread begins with the names of keys again.
    struct KeysAgain;
    impl Drop for KeysAgain {
        fn drop(&mut self) {
            pad::set_look(None);
        }
    }

    fn press(app: &mut App, button: Button) {
        for event in [
            Event::Press {
                pad: PAD,
                button,
                repeat: false,
            },
            Event::Release { pad: PAD, button },
        ] {
            app.pad_event(event, PadKind::PlayStation);
        }
        app.update_gamepads();
    }

    fn repeat(app: &mut App, button: Button) {
        let event = Event::Press {
            pad: PAD,
            button,
            repeat: true,
        };
        app.pad_event(event, PadKind::PlayStation);
    }

    fn app(state: AppState) -> App {
        let song = long_session().song;
        let mut app = app_with(&song);
        app.game.state = state;
        app
    }

    fn singing() -> App {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        app
    }

    fn place(state: AppState) -> Place {
        Place {
            state,
            paused: false,
            medley: false,
            artists: false,
            unsaved: false,
            help: false,
            list: false,
        }
    }

    #[test]
    fn screens_without_an_entry_are_walked_and_left_as_usual() {
        for state in [
            AppState::MainMenu,
            AppState::SingMenu,
            AppState::PartyMenu,
            AppState::SavedGame,
            AppState::Medley,
            AppState::Settings,
            AppState::PlayerSelect,
            AppState::ConfirmQuit,
            AppState::ChallengeTable,
        ] {
            let key = |button| meaning(place(state), button);
            assert_eq!(key(Button::Up), Meaning::Key(KeyCode::ArrowUp));
            assert_eq!(key(Button::Left), Meaning::Key(KeyCode::ArrowLeft));
            assert_eq!(key(Button::South), Meaning::Key(KeyCode::Enter));
            assert_eq!(key(Button::East), Meaning::Key(KeyCode::Escape));
            assert_eq!(key(Button::View), Meaning::Key(KeyCode::F1));
        }
    }

    #[test]
    fn a_running_song_only_hears_the_buttons_that_mean_something() {
        let running = place(AppState::Gameplay);
        let paused = Place {
            paused: true,
            ..running
        };
        let heard: Vec<_> = Button::ALL
            .into_iter()
            .filter(|button| meaning(running, *button) != Meaning::Nothing)
            .collect();
        use Button::*;
        assert_eq!(heard, [East, West, North, Start, View]);
        assert_eq!(meaning(running, North), Meaning::Key(KeyCode::KeyN));
        assert_eq!(meaning(paused, South), Meaning::Key(KeyCode::Enter));
        // N would answer the question of the pause screen.
        assert_eq!(meaning(paused, North), Meaning::Nothing);
        assert_eq!(meaning(paused, Start), Meaning::Key(KeyCode::KeyP));
        // The page keys are the volume there.
        assert_eq!(meaning(paused, LeftTrigger), Meaning::Nothing);
        let menu = place(AppState::MainMenu);
        assert_eq!(meaning(menu, RightTrigger), Meaning::Nothing);
        let profiles = place(AppState::Profiles);
        let page = Meaning::Key(KeyCode::PageDown);
        assert_eq!(meaning(profiles, RightTrigger), page);
        let songs = place(AppState::SongSelect);
        let letter = Meaning::Letter(KeyCode::ArrowRight);
        assert_eq!(meaning(songs, RightTrigger), letter);
        let group = Meaning::Key(KeyCode::ArrowDown);
        assert_eq!(meaning(songs, RightShoulder), group);
        let artists = Place {
            artists: true,
            ..songs
        };
        let letter = Meaning::Letter(KeyCode::ArrowDown);
        assert_eq!(meaning(artists, RightShoulder), letter);
        assert_eq!(meaning(artists, Down), group);
    }

    #[test]
    fn the_title_of_a_song_in_karaoke_has_a_button_for_every_key() {
        for (button, key) in [
            (Button::South, KeyCode::Enter),
            (Button::Start, KeyCode::Space),
            (Button::North, KeyCode::KeyN),
            (Button::East, KeyCode::Escape),
        ] {
            let meant = meaning(place(AppState::Countdown), button);
            assert_eq!(meant, Meaning::Key(key));
        }
    }

    #[test]
    fn unsaved_results_can_be_answered_but_never_during_a_song() {
        let ask = |state| Place {
            unsaved: true,
            ..place(state)
        };
        let key = |state, button| meaning(ask(state), button);
        assert_eq!(
            key(AppState::MainMenu, Button::West),
            Meaning::Key(KeyCode::F5)
        );
        assert_eq!(
            key(AppState::Results, Button::North),
            Meaning::Key(KeyCode::F6)
        );
        assert_eq!(
            key(AppState::Gameplay, Button::West),
            Meaning::Key(KeyCode::KeyS)
        );
    }

    #[test]
    fn only_a_screen_with_the_question_about_unsaved_results_takes_the_answer() {
        let _end = KeysAgain;
        let mut app = app(AppState::SongSelect);
        let mut worker = rsing_library::stats::worker::Worker::open(None);
        worker.error = Some("disk full".into());
        app.statistics.worker = Some(worker);
        app.game.library[0].facts.key = "song".into();
        app.medley.enabled = true;
        press(&mut app, Button::North);
        assert!(!app.statistics.suspended, "the queue stands there instead");
        assert_eq!(app.settings.favourites.len(), 1);
        let order = app.settings.song_sort;
        app.key_down(KeyCode::F6, None);
        assert!(!app.statistics.suspended, "F6 on the keyboard sorts there");
        assert_ne!(app.settings.song_sort, order);
        // The left button of the four takes a value back, as always.
        app.game.state = AppState::Settings;
        app.settings_page
            .focus(rsing_ui::settings_page::Row::Streaks);
        app.settings.show_streaks = false;
        press(&mut app, Button::West);
        assert!(app.settings.show_streaks);
        app.medley.enabled = false;
        app.game.state = AppState::SongSelect;
        press(&mut app, Button::North);
        assert!(app.statistics.suspended);
        assert_eq!(app.settings.favourites.len(), 1);
    }

    #[test]
    fn a_controller_does_not_open_the_editor() {
        let _end = KeysAgain;
        use rsing_ui::song_menu::Entry;
        let mut app = app(AppState::SongSelect);
        press(&mut app, Button::Start);
        assert!(app.panel_open());
        assert!(!app.panels.menu_entries().contains(&Entry::Editor));
        press(&mut app, Button::East);
        // The menu of the keyboard has the row, and it is the last one.
        app.gamepad.leave();
        app.key_down(KeyCode::F8, None);
        assert_eq!(app.panels.menu_entries().last(), Some(&Entry::Editor));
        app.key_down(KeyCode::ArrowUp, None);
        press(&mut app, Button::South);
        assert_eq!(app.game.state, AppState::SongSelect);
        assert!(app.editor.is_none());
    }

    #[test]
    fn the_swap_exchanges_yes_and_no() {
        let _end = KeysAgain;
        let mut app = app(AppState::MainMenu);
        app.settings.pad_swapped = true;
        press(&mut app, Button::South);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
        press(&mut app, Button::South);
        assert_eq!(app.game.state, AppState::MainMenu);
        app.settings.pad_swapped = false;
        press(&mut app, Button::East);
        assert_eq!(app.game.state, AppState::ConfirmQuit);
    }

    #[test]
    fn hints_follow_the_device_that_was_used_last() {
        let _end = KeysAgain;
        let mut app = app(AppState::MainMenu);
        app.update_gamepads();
        assert!(!pad::active());
        press(&mut app, Button::Down);
        assert_eq!(app.main_menu.cursor, 1);
        assert!(pad::active());
        let circle = rsing_render::PadSign::East;
        assert_eq!(pad::sign(circle), Some(circle.text(PadStyle::PlayStation)));
        app.settings.pad_signs = rsing_library::PadSigns::Xbox;
        app.update_gamepads();
        assert_eq!(pad::sign(circle), Some(circle.text(PadStyle::Xbox)));

        app.gamepad.leave();
        app.update_gamepads();
        assert!(!pad::active());
        press(&mut app, Button::Down);
        app.settings.gamepad = false;
        app.update_gamepads();
        assert!(!pad::active());
    }

    #[test]
    fn a_held_button_ends_with_its_screen() {
        let _end = KeysAgain;
        let mut app = app(AppState::MainMenu);
        press(&mut app, Button::Down);
        repeat(&mut app, Button::Down);
        assert_eq!(app.main_menu.cursor, 2);
        app.game.state = AppState::Settings;
        repeat(&mut app, Button::Down);
        assert_eq!(app.settings_page.category, 0);
    }

    #[test]
    fn a_held_arrow_turns_numbers_but_no_switches() {
        let _end = KeysAgain;
        use rsing_ui::settings_page::Row;
        let mut app = app(AppState::Settings);
        app.settings_page.focus(Row::MicGate);
        press(&mut app, Button::Right);
        let once = app.settings.mic_gate_db;
        repeat(&mut app, Button::Right);
        assert!(app.settings.mic_gate_db > once);
        app.settings_page.focus(Row::Streaks);
        press(&mut app, Button::Right);
        repeat(&mut app, Button::Right);
        assert!(!app.settings.show_streaks);
        // The left button of the four takes a value back.
        press(&mut app, Button::West);
        assert!(app.settings.show_streaks);
    }

    #[test]
    fn losing_the_controller_pauses_the_song() {
        let _end = KeysAgain;
        let mut app = singing();
        press(&mut app, Button::North);
        app.pad_event(Event::Lost(PAD + 1), PadKind::Other);
        app.update_gamepads();
        assert!(!app.user_paused(), "that one was not used");
        app.pad_event(Event::Lost(PAD), PadKind::Other);
        app.update_gamepads();
        assert!(app.user_paused());
        assert_eq!(
            app.gamepad.pause_note(),
            Some(tr("Controller disconnected"))
        );
        // Another controller goes on.
        press(&mut app, Button::Start);
        assert!(!app.user_paused());
        assert_eq!(app.gamepad.pause_note(), None);
        // The keyboard has taken over.
        app.gamepad.leave();
        app.pad_event(Event::Lost(PAD), PadKind::Other);
        app.update_gamepads();
        assert!(!app.user_paused());
    }

    #[test]
    fn a_controller_lost_before_the_song_pauses_its_beginning() {
        let _end = KeysAgain;
        let mut app = singing();
        app.game.state = AppState::ConfirmExit;
        press(&mut app, Button::Up);
        app.pad_event(Event::Lost(PAD), PadKind::Other);
        app.update_gamepads();
        assert!(!app.user_paused() && app.gamepad.pause_due);
        app.game.state = AppState::Gameplay;
        app.update_gamepads();
        assert!(app.user_paused());
        // In a menu there is nothing to pause.
        let mut app = self::app(AppState::MainMenu);
        press(&mut app, Button::Up);
        app.pad_event(Event::Lost(PAD), PadKind::Other);
        app.update_gamepads();
        assert!(!app.gamepad.pause_due);
    }

    #[test]
    fn the_right_stick_puts_a_song_into_the_playlist() {
        let _end = KeysAgain;
        let mut app = app(AppState::SongSelect);
        press(&mut app, Button::RightStick);
        // The first list needs a name, so letters appear.
        assert!(app.gamepad.letters().is_some() && app.panels.name().is_some());
        press(&mut app, Button::South);
        press(&mut app, Button::Start);
        if app.panels.name().is_some() {
            press(&mut app, Button::South);
        }
        assert_eq!(app.panels.lists.all()[0].songs.len(), 1);
        press(&mut app, Button::RightStick);
        assert!(app.panels.lists.all()[0].songs.is_empty());
        assert!(app.gamepad.letters().is_none() && !app.panel_open());
    }

    #[test]
    fn the_search_is_written_with_buttons() {
        let _end = KeysAgain;
        let mut app = app(AppState::SongSelect);
        press(&mut app, Button::LeftStick);
        assert!(app.gamepad.letters().is_some());
        // It begins on the q; the w stands beside it.
        press(&mut app, Button::South);
        press(&mut app, Button::Right);
        press(&mut app, Button::South);
        press(&mut app, Button::North);
        assert_eq!(app.song_select.filter, "qw ");
        assert_eq!(app.letters_text(), "qw ");
        press(&mut app, Button::West);
        repeat(&mut app, Button::West);
        assert_eq!(app.song_select.filter, "q");
        // Going back closes the letters first and keeps the search.
        press(&mut app, Button::East);
        assert!(app.gamepad.letters().is_none());
        assert_eq!(app.song_select.filter, "q");
        press(&mut app, Button::East);
        assert_eq!(app.song_select.filter, "");
        assert_eq!(app.game.state, AppState::SongSelect);
    }

    /// The recorded voices have a button of their own on the results.
    #[test]
    fn a_stick_plays_the_recorded_voices() {
        let _end = KeysAgain;
        for stick in [Button::LeftStick, Button::RightStick] {
            let listens = meaning(place(AppState::Results), stick);
            assert_eq!(listens, Meaning::Key(KeyCode::KeyV));
        }
        assert!(crate::stage_settings::voices_caption("Listen").starts_with("V "));
        let mut app = app(AppState::Results);
        press(&mut app, Button::Down);
        let sign = pad::sign(rsing_render::PadSign::Stick).unwrap();
        let shown = crate::stage_settings::voices_caption("Listen");
        assert_eq!(shown, format!("{sign} Listen"));
    }

    #[test]
    fn the_letters_and_messages_lie_over_the_help() {
        let _end = KeysAgain;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut app = app(AppState::MainMenu);
        let (gpu, canvas) = promo_film::offscreen(&mut app, gpu);
        let (w, h) = (canvas.width(), canvas.height());
        let shown = |app: &mut App| {
            app.draw();
            rsing_render::readback_rgba8(&gpu, &canvas, w, h)
        };
        press(&mut app, Button::View);
        assert!(app.help.is_some());
        shown(&mut app);
        let help = shown(&mut app);
        assert!(help == shown(&mut app), "the help stands still");
        app.tools.say("Picture saved".into(), false);
        assert!(help != shown(&mut app), "the message is not seen");
        app.tools.toast = None;
        assert!(help == shown(&mut app));
        press(&mut app, Button::LeftStick);
        assert!(app.gamepad.letters().is_some());
        assert!(help != shown(&mut app), "the letters are not seen");
    }

    #[test]
    fn a_new_profile_asks_for_its_name_at_once() {
        let _end = KeysAgain;
        let mut app = app(AppState::PlayerSelect);
        app.open_profiles();
        assert_eq!(app.game.state, AppState::Profiles);
        press(&mut app, Button::West);
        assert!(app.statistics.profile_creating);
        assert!(app.gamepad.letters().is_some());
        press(&mut app, Button::LeftTrigger);
        press(&mut app, Button::South);
        assert_eq!(app.statistics.profile_name, "Q");
        // Without the screen there are no letters.
        app.game.state = AppState::MainMenu;
        app.update_gamepads();
        assert!(app.gamepad.letters().is_none());
    }
}
