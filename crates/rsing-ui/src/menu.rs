//! Splash and menu models: timers, cursor state and settings-row semantics.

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

/// Cursor state for a vertical menu; `items` are `(label, icon)` rows.
#[derive(Clone, Debug, Default)]
pub struct MenuList {
    pub items: Vec<(String, String)>,
    pub cursor: usize,
}

impl MenuList {
    pub fn new(items: &[(&str, &str)]) -> Self {
        MenuList {
            items: items
                .iter()
                .map(|(l, i)| (l.to_string(), i.to_string()))
                .collect(),
            cursor: 0,
        }
    }

    pub fn move_cursor(&mut self, delta: i32) {
        if self.items.is_empty() {
            return;
        }
        self.cursor =
            (self.cursor as i64 + delta as i64).rem_euclid(self.items.len() as i64) as usize;
    }

    pub fn selected(&self) -> Option<&(String, String)> {
        self.items.get(self.cursor)
    }
}

/// Main menu rows, with Challenge next to the regular singing entry.
pub fn main_menu() -> MenuList {
    MenuList::new(&[
        ("Sing", "mic"),
        ("Challenge", "users"),
        ("Medley", "music_note"),
        ("Stats", "trophy"),
        ("Settings", "gear"),
    ])
}

/// Settings menu rows with stable row indices.
pub struct SettingsMenu {
    pub list: MenuList,
}

impl SettingsMenu {
    pub const ROW_MICROPHONES: usize = 0;
    pub const ROW_LANGUAGE: usize = 1;
    pub const ROW_LYRICS_SIZE: usize = 2;
    pub const ROW_SOUNDS: usize = 3;
    pub const ROW_MOTION: usize = 4;
    pub const ROW_THEME: usize = 5;
    pub const ROW_BACKGROUND: usize = 6;
    pub const ROW_COLLAGE_COUNT: usize = 7;
    pub const ROW_COLLAGE_VOLUME: usize = 8;
    pub const ROW_COLLAGE_TENURE: usize = 9;
    pub const ROW_CANTI: usize = 10;
    pub const ROW_MODEL_TEST: usize = 11;
    pub const ROWS: usize = 12;

    pub fn new() -> Self {
        SettingsMenu {
            list: MenuList::new(&[
                ("Microphones", "waveform"),
                ("Language", "gear"),
                ("Lyrics size", "gear"),
                ("Sound effects", "waveform"),
                ("Motion", "star"),
                ("Theme", "gear"),
                ("Background", "gear"),
                ("Collage count", "users"),
                ("Collage volume", "waveform"),
                ("Collage song length", "waveform"),
                ("Canti", "star"),
                ("Meet Canti", "star"),
            ]),
        }
    }

    /// The action id of the highlighted item (`"microphones"` opens the mic
    /// test screen; other rows change value via Left/Right).
    pub fn selected(&self) -> Option<&str> {
        self.list.selected().map(|(label, _)| match label.as_str() {
            "Microphones" => "microphones",
            other => other,
        })
    }
}

impl Default for SettingsMenu {
    fn default() -> Self {
        Self::new()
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
}

impl ConfirmChoice {
    /// Keys of a dialog that may have a third button between the others.
    pub fn pause_key(&mut self, key: KeyCode, can_restart: bool) -> Option<Self> {
        if !can_restart {
            return self.key(key);
        }
        const ORDER: [ConfirmChoice; 3] = [
            ConfirmChoice::Resume,
            ConfirmChoice::Restart,
            ConfirmChoice::Abort,
        ];
        let at = ORDER.iter().position(|choice| choice == self).unwrap_or(0);
        match key {
            KeyCode::KeyR => return Some(Self::Restart),
            KeyCode::ArrowLeft | KeyCode::ArrowUp => *self = ORDER[at.saturating_sub(1)],
            KeyCode::ArrowRight | KeyCode::ArrowDown => *self = ORDER[(at + 1).min(2)],
            KeyCode::Tab => *self = ORDER[(at + 1) % 3],
            _ => return self.key(key),
        }
        None
    }

    /// Navigation only changes focus; Enter activates it and Esc always cancels.
    pub fn key(&mut self, key: KeyCode) -> Option<Self> {
        match key {
            KeyCode::Enter | KeyCode::NumpadEnter => return Some(*self),
            KeyCode::KeyY => return Some(Self::Abort),
            KeyCode::Escape | KeyCode::KeyN => return Some(Self::Resume),
            KeyCode::ArrowLeft | KeyCode::ArrowUp => *self = Self::Resume,
            KeyCode::ArrowRight | KeyCode::ArrowDown => *self = Self::Abort,
            KeyCode::Tab => {
                *self = match self {
                    Self::Resume => Self::Abort,
                    Self::Abort | Self::Restart => Self::Resume,
                };
            }
            KeyCode::KeyR => {}
        }
        None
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
    fn menu_cursor_wraps() {
        let mut m = main_menu();
        assert_eq!(m.cursor, 0);
        m.move_cursor(-1);
        assert_eq!(m.cursor, m.items.len() - 1);
        m.move_cursor(1);
        assert_eq!(m.cursor, 0);
    }

    #[test]
    fn settings_rows_and_selection() {
        let sm = SettingsMenu::new();
        assert_eq!(sm.list.items.len(), SettingsMenu::ROWS);
        for (row, label) in [
            (SettingsMenu::ROW_MICROPHONES, "Microphones"),
            (SettingsMenu::ROW_LANGUAGE, "Language"),
            (SettingsMenu::ROW_LYRICS_SIZE, "Lyrics size"),
            (SettingsMenu::ROW_SOUNDS, "Sound effects"),
            (SettingsMenu::ROW_MOTION, "Motion"),
            (SettingsMenu::ROW_THEME, "Theme"),
            (SettingsMenu::ROW_BACKGROUND, "Background"),
            (SettingsMenu::ROW_COLLAGE_COUNT, "Collage count"),
            (SettingsMenu::ROW_COLLAGE_VOLUME, "Collage volume"),
            (SettingsMenu::ROW_COLLAGE_TENURE, "Collage song length"),
            (SettingsMenu::ROW_CANTI, "Canti"),
            (SettingsMenu::ROW_MODEL_TEST, "Meet Canti"),
        ] {
            assert_eq!(sm.list.items[row].0, label);
        }
        assert_eq!(sm.selected(), Some("microphones"));
        let mut sm = SettingsMenu::new();
        sm.list.move_cursor(1);
        assert_eq!(sm.selected(), Some("Language"));
    }

    #[test]
    fn the_pause_menu_walks_through_three_buttons() {
        use ConfirmChoice::{Abort, Restart, Resume};
        let mut focus = ConfirmChoice::default();
        for expected in [Restart, Abort, Abort] {
            assert_eq!(focus.pause_key(KeyCode::ArrowRight, true), None);
            assert_eq!(focus, expected);
        }
        for expected in [Resume, Restart, Abort] {
            focus.pause_key(KeyCode::Tab, true);
            assert_eq!(focus, expected);
        }
        focus.pause_key(KeyCode::ArrowLeft, true);
        assert_eq!(focus.pause_key(KeyCode::Enter, true), Some(Restart));
        assert_eq!(focus.pause_key(KeyCode::KeyR, true), Some(Restart));
        assert_eq!(focus.pause_key(KeyCode::Escape, true), Some(Resume));
        // Challenge and Medley have two buttons and ignore R.
        focus = Resume;
        assert_eq!(focus.pause_key(KeyCode::KeyR, false), None);
        focus.pause_key(KeyCode::ArrowRight, false);
        assert_eq!(focus, Abort);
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
