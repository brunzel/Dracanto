//! Splash and menu models: timers, cursor state and the choices of dialogs.

/// Splash title card: fades in over 700 ms, auto-advances after 3 s, any key
/// skips ahead.
pub const SPLASH_FADE_MS: f64 = 700.0;
pub const SPLASH_DURATION_MS: f64 = 3000.0;

#[derive(Debug, Default)]
pub struct SplashState {
    pub elapsed_ms: f64,
    pub done: bool,
}

impl SplashState {
    pub fn tick(&mut self, dt_ms: f64) {
        if self.done {
            return;
        }
        self.elapsed_ms += dt_ms.max(0.0);
        if self.elapsed_ms >= SPLASH_DURATION_MS {
            self.done = true;
        }
    }

    pub fn skip(&mut self) {
        self.done = true;
    }

    /// 0..1 fade-in progress (ease-out cubic over the fade window).
    pub fn fade(&self) -> f64 {
        crate::screens::ease_out_cubic(self.elapsed_ms / SPLASH_FADE_MS)
    }
}

/// Everything that the menus open. The first four stand in the main menu, the
/// others are cards of the pages behind Sing and Party.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Entry {
    Sing,
    Party,
    Statistics,
    Settings,
    Normal,
    Medley,
    Karaoke,
    Challenge,
    Teams,
    TicTacToe,
    Tournament,
    OpenMic,
}

impl Entry {
    pub const ALL: [Self; 12] = [
        Self::Sing,
        Self::Party,
        Self::Statistics,
        Self::Settings,
        Self::Normal,
        Self::Medley,
        Self::Karaoke,
        Self::Challenge,
        Self::Teams,
        Self::TicTacToe,
        Self::Tournament,
        Self::OpenMic,
    ];

    /// The name in English, which is its key in the catalog.
    pub fn title(self) -> &'static str {
        match self {
            Self::Sing => "Sing",
            Self::Party => "Party",
            Self::Statistics => "Statistics",
            Self::Settings => "Settings",
            Self::Normal => "Normal",
            Self::Medley => "Medley",
            Self::Karaoke => "Karaoke",
            Self::Challenge => "Challenge",
            Self::Teams => "Teams",
            Self::TicTacToe => "Tic Tac Toe",
            Self::Tournament => "Tournament",
            Self::OpenMic => "Open Mic",
        }
    }

    /// What the settings remember. It stays the same when a title changes.
    pub fn code(self) -> &'static str {
        match self {
            Self::Sing => "sing",
            Self::Party => "party",
            Self::Statistics => "statistics",
            Self::Settings => "settings",
            Self::Normal => "normal",
            Self::Medley => "medley",
            Self::Karaoke => "karaoke",
            Self::Challenge => "challenge",
            Self::Teams => "teams",
            Self::TicTacToe => "tic_tac_toe",
            Self::Tournament => "tournament",
            Self::OpenMic => "open_mic",
        }
    }
}

/// Cursor state of the main menu; `items` are rows with their icon. The button
/// that quits stands apart on the right.
#[derive(Clone, Debug)]
pub struct MenuList {
    pub items: Vec<(Entry, &'static str)>,
    /// The row that is selected, or was before the button.
    pub cursor: usize,
    quits: bool,
}

impl MenuList {
    /// Up and down go around the rows and never reach the button that quits.
    pub fn move_cursor(&mut self, delta: i32) {
        // From the button they lead back to the row that was selected before.
        if std::mem::take(&mut self.quits) || self.items.is_empty() {
            return;
        }
        self.cursor =
            (self.cursor as i64 + delta as i64).rem_euclid(self.items.len() as i64) as usize;
    }

    /// The button that quits is on the right, and the rows are on the left.
    pub fn move_sideways(&mut self, right: bool) {
        self.quits = right;
    }

    pub fn focus_row(&mut self, row: usize) {
        (self.cursor, self.quits) = (row, false);
    }

    pub fn quits(&self) -> bool {
        self.quits
    }

    /// The selected row, unless the button is.
    pub fn selected(&self) -> Option<Entry> {
        let row = self.items.get(self.cursor).filter(|_| !self.quits);
        row.map(|(entry, _)| *entry)
    }
}

/// The main menu. The ways to sing and the party modes are one level below.
pub fn main_menu() -> MenuList {
    MenuList {
        items: vec![
            (Entry::Sing, "mic"),
            (Entry::Party, "star"),
            (Entry::Statistics, "trophy"),
            (Entry::Settings, "gear"),
        ],
        cursor: 0,
        quits: false,
    }
}

/// Height of a dialog that has nothing but a title and buttons, at scale 1.
pub const DIALOG_HEIGHT: f32 = 172.0;

/// Focus for dialogs. Cancel/resume is selected whenever one opens.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum ConfirmChoice {
    Abort,
    #[default]
    Resume,
    /// The button between the others: the pause menu of a single song has it,
    /// and Canti may go "only while singing".
    Restart,
    /// The next song of Karaoke, without the way through the list.
    NextSong,
    /// The settings, while the song waits.
    Settings,
}

impl ConfirmChoice {
    /// Keys of a dialog with these buttons, from left to right. Navigation only
    /// changes focus; Enter activates it and Esc always cancels.
    pub fn key_among(&mut self, key: KeyCode, choices: &[Self]) -> Option<Self> {
        let at = choices.iter().position(|choice| choice == self);
        let (at, last) = (at.unwrap_or(0), choices.len() - 1);
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => return Some(*self),
            KeyCode::KeyY => return Some(Self::Abort),
            // There it is the key for the next song, not for "No".
            KeyCode::KeyN if choices.contains(&Self::NextSong) => return Some(Self::NextSong),
            KeyCode::Escape | KeyCode::KeyN => return Some(Self::Resume),
            KeyCode::KeyR => return choices.contains(&Self::Restart).then_some(Self::Restart),
            KeyCode::ArrowLeft | KeyCode::ArrowUp => *self = choices[at.saturating_sub(1)],
            KeyCode::ArrowRight | KeyCode::ArrowDown => *self = choices[(at + 1).min(last)],
            KeyCode::Tab => *self = choices[(at + 1) % choices.len()],
        }
        None
    }

    /// The usual dialog: cancel or go through with it.
    pub fn key(&mut self, key: KeyCode) -> Option<Self> {
        self.key_among(key, &[Self::Resume, Self::Abort])
    }
}

/// Minimal key subset used by the pure models (mirrors winit's physical keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyCode {
    Enter,
    NumpadEnter,
    Escape,
    KeyY,
    KeyN,
    KeyR,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    ArrowDown,
    Tab,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splash_fades_and_advances() {
        let mut s = SplashState::default();
        assert_eq!(s.fade(), 0.0);
        s.tick(350.0);
        assert!(s.fade() > 0.0 && s.fade() < 1.0);
        s.tick(SPLASH_DURATION_MS);
        assert!(s.done);
        // Ticks after done are ignored.
        let e = s.elapsed_ms;
        s.tick(100.0);
        assert_eq!(s.elapsed_ms, e);
    }

    #[test]
    fn splash_skip_finishes_immediately() {
        let mut s = SplashState::default();
        s.skip();
        assert!(s.done);
    }

    #[test]
    fn main_menu_icons_are_distinct() {
        let icons: std::collections::HashSet<_> = main_menu()
            .items
            .into_iter()
            .map(|(_, icon)| icon)
            .collect();
        assert_eq!(icons.len(), main_menu().items.len());
    }

    #[test]
    fn every_entry_has_a_name_and_a_code_of_its_own() {
        for name in [Entry::title, Entry::code] {
            let names: std::collections::HashSet<_> = Entry::ALL.map(name).into();
            assert_eq!(names.len(), Entry::ALL.len());
        }
        assert_eq!(main_menu().selected(), Some(Entry::Sing));
    }

    #[test]
    fn menu_cursor_wraps() {
        let mut m = main_menu();
        assert_eq!(m.cursor, 0);
        m.move_cursor(-1);
        assert_eq!(m.cursor, m.items.len() - 1);
        m.move_cursor(1);
        assert_eq!(m.cursor, 0);
    }

    #[test]
    fn the_pause_menu_walks_through_all_of_its_buttons() {
        use ConfirmChoice::{Abort, Restart, Resume, Settings};
        let song = [Resume, Restart, Settings, Abort];
        let mut focus = ConfirmChoice::default();
        for expected in [Restart, Settings, Abort, Abort] {
            assert_eq!(focus.key_among(KeyCode::ArrowRight, &song), None);
            assert_eq!(focus, expected);
        }
        for expected in [Resume, Restart, Settings, Abort] {
            focus.key_among(KeyCode::Tab, &song);
            assert_eq!(focus, expected);
        }
        focus.key_among(KeyCode::ArrowLeft, &song);
        assert_eq!(focus.key_among(KeyCode::Enter, &song), Some(Settings));
        assert_eq!(focus.key_among(KeyCode::KeyR, &song), Some(Restart));
        assert_eq!(focus.key_among(KeyCode::Escape, &song), Some(Resume));
        // Challenge and Medley cannot start again and ignore R.
        let round = [Resume, Settings, Abort];
        focus = Resume;
        assert_eq!(focus.key_among(KeyCode::KeyR, &round), None);
        focus.key_among(KeyCode::ArrowRight, &round);
        assert_eq!(focus, Settings);
    }

    #[test]
    fn dialogs_activate_focus_and_always_cancel_on_escape() {
        let mut focus = ConfirmChoice::default();
        assert_eq!(focus.key(KeyCode::Enter), Some(ConfirmChoice::Resume));
        for key in [KeyCode::ArrowRight, KeyCode::ArrowDown, KeyCode::Tab] {
            focus = ConfirmChoice::Resume;
            assert_eq!(focus.key(key), None);
            assert_eq!(focus.key(KeyCode::Enter), Some(ConfirmChoice::Abort));
            assert_eq!(focus.key(KeyCode::NumpadEnter), Some(ConfirmChoice::Abort));
            assert_eq!(focus.key(KeyCode::Escape), Some(ConfirmChoice::Resume));
        }
        for key in [KeyCode::ArrowLeft, KeyCode::ArrowUp, KeyCode::Tab] {
            focus = ConfirmChoice::Abort;
            assert_eq!(focus.key(key), None);
            assert_eq!(focus.key(KeyCode::Enter), Some(ConfirmChoice::Resume));
        }
        assert_eq!(focus.key(KeyCode::KeyY), Some(ConfirmChoice::Abort));
        assert_eq!(focus.key(KeyCode::KeyN), Some(ConfirmChoice::Resume));
    }
}
