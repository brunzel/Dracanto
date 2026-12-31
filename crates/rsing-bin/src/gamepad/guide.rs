//! Reverse the live controller mapping for the screen's help. Read it once,
//! before opening help changes the focus or pauses the song.
use super::*;
use actions::Run;
use rsing_render::PadSign;
use rsing_ui::list_panel::Press;

pub(crate) struct Bindings {
    direct: Vec<(String, PadSign)>,
    menu: Vec<String>,
    song_menu: Vec<&'static str>,
    looks: Vec<Look>,
    pub(crate) extras: Vec<String>,
}

fn key_name(code: KeyCode, mods: ModifiersState) -> String {
    let name = match code {
        KeyCode::ArrowUp => "↑",
        KeyCode::ArrowDown => "↓",
        KeyCode::ArrowLeft => "←",
        KeyCode::ArrowRight => "→",
        KeyCode::Escape => "Esc",
        _ => crate::editor::key_of(code).map_or("", |key| key.name()),
    };
    let prefix = if mods.shift_key() {
        "Shift+"
    } else if mods.control_key() {
        "Ctrl+"
    } else {
        ""
    };
    format!("{prefix}{name}")
}

pub(super) fn sign(button: Button) -> PadSign {
    use Button::*;
    match button {
        Up | Down => PadSign::Vertical,
        Left | Right => PadSign::Horizontal,
        South => PadSign::South,
        East => PadSign::East,
        West => PadSign::West,
        North => PadSign::North,
        LeftShoulder => PadSign::LeftShoulder,
        RightShoulder => PadSign::RightShoulder,
        LeftTrigger => PadSign::LeftTrigger,
        RightTrigger => PadSign::RightTrigger,
        LeftStick => PadSign::LeftStick,
        RightStick => PadSign::RightStick,
        Start => PadSign::Start,
        View => PadSign::View,
    }
}

impl App {
    pub(crate) fn help_bindings(&self) -> Bindings {
        let place = self.pad_place();
        let invite = self.phone_desk.invitation().is_some();
        let card = self.phone_desk.card().is_some();
        let direct = Button::ALL
            .into_iter()
            .filter_map(|button| {
                if button == Button::View && !invite {
                    return None;
                }
                let mapped = match place.state {
                    _ if invite && button == Button::North => Meaning::Key(phones::KEY),
                    _ if invite
                        || card && matches!(button, Button::LeftTrigger | Button::RightTrigger) =>
                    {
                        usual(button)
                    }
                    AppState::Results
                        if self.open_mic.page.running && button == Button::RightTrigger =>
                    {
                        Meaning::Key(KeyCode::KeyA)
                    }
                    AppState::Converter => self
                        .converter_meaning(button)
                        .unwrap_or_else(|| meaning(place, button)),
                    _ => meaning(place, button),
                };
                let name = match mapped {
                    Meaning::Key(key) => key_name(key, ModifiersState::empty()),
                    Meaning::TabBack => "Shift+Tab".into(),
                    Meaning::Letter(key) if !self.jukebox.on() => {
                        key_name(key, ModifiersState::SHIFT)
                    }
                    Meaning::Player(_) => "1–6".into(),
                    Meaning::Letters => "A–Z".into(),
                    _ => return None,
                };
                Some((name, sign(button)))
            })
            .collect();
        let mut menu = Vec::new();
        let mut extras = Vec::new();
        let actions = if invite {
            actions::Rows::default()
        } else {
            self.actions_here()
        };
        for (label, action) in actions.0 {
            match action {
                Run::Key(code, mods) => menu.push(key_name(code, mods)),
                Run::Panel(press) => menu.push(panel_key(press).into()),
                Run::Letters | Run::SearchProfiles => menu.push("A–Z".into()),
                Run::Fullscreen => menu.push(
                    if cfg!(target_os = "macos") {
                        "Cmd+F"
                    } else {
                        "F11"
                    }
                    .into(),
                ),
                Run::Standings | Run::Queue(1) => extras.push(label),
                Run::Queue(2) => extras.push(format!("{} · {}", tr("Remove"), tr("Song"))),
                Run::Edit(_) | Run::Queue(_) => {}
            }
        }
        let mut song_menu = Vec::new();
        if place.state == AppState::SongSelect && !place.list && !card && !self.jukebox.on() {
            if let Some(songs) = self.song_menu() {
                use rsing_ui::song_menu::Entry;
                for entry in songs.entries() {
                    song_menu.push(match entry {
                        Entry::Editor => "Ctrl+E",
                        Entry::QuickMedley => "F2",
                        Entry::Medley => "F9",
                        Entry::Playback => "F7",
                        _ => continue,
                    });
                }
            }
        }
        Bindings {
            song_menu,
            direct,
            menu,
            looks: self.guide_looks(),
            extras,
        }
    }

    /// When no controller was used last, show both layouts unless the
    /// player has chosen one in settings.
    pub(crate) fn guide_looks(&self) -> Vec<Look> {
        use rsing_library::PadSigns;
        let look = |style| Look {
            style,
            swapped: self.settings.pad_swapped,
        };
        match self.settings.pad_signs {
            PadSigns::Xbox => vec![look(PadStyle::Xbox)],
            PadSigns::PlayStation => vec![look(PadStyle::PlayStation)],
            PadSigns::Automatic => match self.gamepad.look(&self.settings) {
                Some(active) => vec![active],
                None => vec![look(PadStyle::Xbox), look(PadStyle::PlayStation)],
            },
        }
    }
}

pub(crate) fn panel_key(press: Press) -> &'static str {
    match press {
        Press::Enter => "Enter",
        Press::Back => "Esc",
        Press::Up => "↑",
        Press::Down => "↓",
        Press::Out => "←",
        Press::Into => "→",
        Press::PageUp => "PageUp",
        Press::PageDown => "PageDown",
        Press::First => "Home",
        Press::Last => "End",
        Press::Earlier => "Alt+↑",
        Press::Later => "Alt+↓",
        Press::Remove => "Delete",
        Press::Erase => "Backspace",
        Press::Rename => "F2",
        Press::New => "F3",
        Press::Import => "F4",
        Press::Export => "F7",
        Press::Medley => "F9",
    }
}

impl Bindings {
    pub(crate) fn title(&self) -> String {
        match self.looks.as_slice() {
            [one] => match one.style {
                PadStyle::Xbox => "Xbox",
                PadStyle::PlayStation => "PlayStation",
                PadStyle::Plain => tr("Gamepad"),
            },
            _ => "Xbox / PlayStation",
        }
        .into()
    }

    pub(crate) fn actions(&self) -> String {
        format!(
            "{}  {}",
            buttons(&self.looks, &[PadSign::View]),
            tr("Actions")
        )
    }

    pub(crate) fn for_keys(&self, keys: &[String]) -> String {
        let mut signs = Vec::new();
        for (name, button) in &self.direct {
            if keys.contains(name) && !signs.contains(button) {
                signs.push(*button);
            }
        }
        if signs.contains(&PadSign::Horizontal) && signs.contains(&PadSign::Vertical) {
            signs.retain(|b| !matches!(b, PadSign::Horizontal | PadSign::Vertical));
            signs.insert(0, PadSign::Cross);
        }
        if signs.is_empty() && keys.iter().any(|key| self.menu.contains(key)) {
            return self.actions();
        }
        if signs.is_empty()
            && keys
                .iter()
                .any(|key| self.song_menu.contains(&key.as_str()))
        {
            return format!(
                "{}  {}",
                buttons(&self.looks, &[PadSign::Start]),
                tr("Song menu")
            );
        }
        buttons(&self.looks, &signs)
    }
}

pub(super) fn buttons(looks: &[Look], signs: &[PadSign]) -> String {
    let shared = signs
        .iter()
        .all(|s| matches!(s, PadSign::Cross | PadSign::Horizontal | PadSign::Vertical));
    let group = |look: &Look| {
        signs
            .iter()
            .map(|&s| look.sign(s))
            .collect::<Vec<_>>()
            .join("\u{a0}")
    };
    if shared {
        group(&looks[0])
    } else {
        looks.iter().map(group).collect::<Vec<_>>().join(" / ")
    }
}
