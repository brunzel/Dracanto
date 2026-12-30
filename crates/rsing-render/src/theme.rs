//! Design system: colors, fonts, spacing.
//!
//! Fonts are "Fraunces" (headings) and "Dracanto Sans" (body), embedded from
//! `assets/fonts` (OFL-licensed).

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::draw::Color;

/// Stable identities for colors authored as design-system tokens. Draw calls
/// resolve them through the palette active on the current render thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ThemeToken {
    Bg,
    Surface,
    SurfaceSoft,
    Text,
    TextDim,
    TextMuted,
    Accent,
    Accent2,
    AccentHot,
    Success,
    Gold,
    Danger,
    Info,
    Panel,
    PanelSoft,
    PanelBorder,
    Border,
    Scrim,
    OnScrim,
    LyricsNext,
    CantiGlow,
    /// Player 1's microphone color: always blue, whatever the theme.
    Player1,
    /// Player 2's microphone color: always red, whatever the theme.
    Player2,
    Player3,
    Player4,
    Player5,
    Player6,
}

/// What the background behind the screens shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Scenery {
    /// Soft lights, drifting bubbles and stars everywhere.
    #[default]
    Stage,
    /// A blue gradient with bright bars and stars near the lower edge.
    StarBand,
}

/// Complete runtime palette. It is `Copy`, so selecting a palette once per
/// frame is cheap and every draw primitive sees a coherent theme.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemePalette {
    pub bg: Color,
    pub surface: Color,
    pub surface_soft: Color,
    pub text: Color,
    pub text_dim: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent2: Color,
    pub accent_hot: Color,
    pub success: Color,
    pub gold: Color,
    pub danger: Color,
    pub info: Color,
    pub panel: Color,
    pub panel_soft: Color,
    pub panel_border: Color,
    pub border: Color,
    pub scrim: Color,
    pub on_scrim: Color,
    pub lyrics_next: Color,
    /// Canti's rim light. Custom themes may set `CANTI_GLOW`; otherwise it
    /// follows `ACCENT`. Built-ins pick a hue that separates from his ember fabric.
    pub canti_glow: Color,
    /// Not a color, but it belongs to the look of a built-in theme. A theme from
    /// a file has that of the theme from which it starts.
    pub scenery: Scenery,
}

impl ThemePalette {
    pub(crate) fn color(self, token: ThemeToken) -> Color {
        match token {
            ThemeToken::Bg => self.bg,
            ThemeToken::Surface => self.surface,
            ThemeToken::SurfaceSoft => self.surface_soft,
            ThemeToken::Text => self.text,
            ThemeToken::TextDim => self.text_dim,
            ThemeToken::TextMuted => self.text_muted,
            ThemeToken::Accent => self.accent,
            ThemeToken::Accent2 => self.accent2,
            ThemeToken::AccentHot => self.accent_hot,
            ThemeToken::Success => self.success,
            ThemeToken::Gold => self.gold,
            ThemeToken::Danger => self.danger,
            ThemeToken::Info => self.info,
            ThemeToken::Panel => self.panel,
            ThemeToken::PanelSoft => self.panel_soft,
            ThemeToken::PanelBorder => self.panel_border,
            ThemeToken::Border => self.border,
            ThemeToken::Scrim => self.scrim,
            ThemeToken::OnScrim => self.on_scrim,
            ThemeToken::LyricsNext => self.lyrics_next,
            ThemeToken::CantiGlow => self.canti_glow,
            ThemeToken::Player1 => self.mic_color(PLAYER1_ON_LIGHT, PLAYER1_ON_DARK),
            ThemeToken::Player2 => self.mic_color(PLAYER2_ON_LIGHT, PLAYER2_ON_DARK),
            ThemeToken::Player3 => self.mic_color(PLAYER3_ON_LIGHT, PLAYER3_ON_DARK),
            ThemeToken::Player4 => self.mic_color(PLAYER4_ON_LIGHT, PLAYER4_ON_DARK),
            ThemeToken::Player5 => self.mic_color(PLAYER5_ON_LIGHT, PLAYER5_ON_DARK),
            ThemeToken::Player6 => self.mic_color(PLAYER6_ON_LIGHT, PLAYER6_ON_DARK),
        }
    }

    /// The colors of the microphones on this background.
    pub fn player_colors(self) -> [Color; 6] {
        PLAYER_COLORS.map(|color| color.1.map_or(color, |token| self.color(token)))
    }

    /// The same on the dark shade behind words, which light themes have too.
    pub fn player_colors_on_scrim(self) -> [Color; 6] {
        let bg = self.scrim;
        Self { bg, ..self }.player_colors()
    }

    /// The color for what works, is connected or done. Sage marks sung notes with a warm
    /// color, but beside [`Self::danger`] that would look like a warning.
    pub fn good(self) -> Color {
        let [red, green, _, _] = self.success.0;
        if red > green {
            self.accent
        } else {
            self.success
        }
    }

    /// Black or white, whichever reads better on `ground`.
    pub fn ink_on(self, ground: Color) -> Color {
        // Both have the same contrast there.
        if relative_luminance(ground) > 0.179 {
            Color::BLACK
        } else {
            Color::WHITE
        }
    }

    /// Pick the shade of a fixed microphone hue that keeps at least 3:1
    /// contrast on this palette's backgrounds, including custom YAML themes.
    fn mic_color(self, on_light: Color, on_dark: Color) -> Color {
        if relative_luminance(self.bg) > 0.25 {
            on_light
        } else {
            on_dark
        }
    }
}

/// Fixed microphone colors (blue = player 1, red = player 2), as on
/// two-channel wireless microphone sets. Players 3 to 6 have an amber, a mint,
/// a magenta and a green that also stay apart from them, and from each other,
/// with a red-green deficiency. Themes cannot override them, so that a theme
/// from a folder has all six as well; only the shade follows the background so
/// they stay readable.
const PLAYER1_ON_LIGHT: Color = rgb(0x2F6FD6);
const PLAYER1_ON_DARK: Color = rgb(0x5E9EFF);
const PLAYER2_ON_LIGHT: Color = rgb(0xD13B3B);
const PLAYER2_ON_DARK: Color = rgb(0xFF6E6E);
const PLAYER3_ON_LIGHT: Color = rgb(0xD9A43B);
const PLAYER3_ON_DARK: Color = rgb(0xFFDB91);
const PLAYER4_ON_LIGHT: Color = rgb(0x7BA88F);
const PLAYER4_ON_DARK: Color = rgb(0x71E9DF);
const PLAYER5_ON_LIGHT: Color = rgb(0xC82A92);
const PLAYER5_ON_DARK: Color = rgb(0xEE4FB4);
const PLAYER6_ON_LIGHT: Color = rgb(0x47806A);
const PLAYER6_ON_DARK: Color = rgb(0x46940F);

fn relative_luminance(color: Color) -> f32 {
    let channel = |c: f32| {
        if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let [r, g, b, _] = color.0;
    0.2126 * channel(r) + 0.7152 * channel(g) + 0.0722 * channel(b)
}

const fn rgb(hex: u32) -> Color {
    Color::rgb8(
        ((hex >> 16) & 0xff) as u8,
        ((hex >> 8) & 0xff) as u8,
        (hex & 0xff) as u8,
    )
}

pub const WARM_SAND_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0xF0E8DD),
    surface: rgb(0xF9F4EC),
    surface_soft: rgb(0xE6DCCD),
    text: rgb(0x3A342E),
    text_dim: rgb(0x8A8178),
    text_muted: rgb(0xB0A79D),
    accent: rgb(0xE07856),
    accent2: rgb(0x7BA88F),
    accent_hot: rgb(0xB85C3F),
    success: rgb(0x7BA88F),
    gold: rgb(0xD9A43B),
    danger: rgb(0xC4534A),
    info: rgb(0x6C8CA8),
    panel: rgb(0xF9F4EC),
    panel_soft: rgb(0xE6DCCD),
    panel_border: rgb(0xDACFC0),
    border: rgb(0xDACFC0),
    scrim: rgb(0x2B2520),
    on_scrim: rgb(0xD0C7BD),
    lyrics_next: rgb(0xD0C7BD),
    canti_glow: rgb(0x7BA88F),
    scenery: Scenery::Stage,
};

pub const SAGE_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0xE8EEE7),
    surface: rgb(0xF4F7F2),
    surface_soft: rgb(0xDBE4D8),
    text: rgb(0x2E352F),
    text_dim: rgb(0x6E7B6F),
    text_muted: rgb(0x9AA79B),
    accent: rgb(0x5F8F74),
    accent2: rgb(0xC97B54),
    accent_hot: rgb(0x4A7A5F),
    success: rgb(0xC97B54),
    gold: rgb(0xC79A3E),
    danger: rgb(0xB8564A),
    info: rgb(0x5E82A0),
    panel: rgb(0xF4F7F2),
    panel_soft: rgb(0xDBE4D8),
    panel_border: rgb(0xC6D2C2),
    border: rgb(0xC6D2C2),
    scrim: rgb(0x22291F),
    on_scrim: rgb(0xD2DCD0),
    lyrics_next: rgb(0x9AA79B),
    canti_glow: rgb(0x5F8F74),
    scenery: Scenery::Stage,
};

pub const MIDNIGHT_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x221C17),
    surface: rgb(0x2E2822),
    surface_soft: rgb(0x262019),
    text: rgb(0xF2EBE1),
    text_dim: rgb(0xB5A996),
    text_muted: rgb(0x8A7F70),
    accent: rgb(0xF08A64),
    accent2: rgb(0x8FC0A6),
    accent_hot: rgb(0xFF7A4D),
    success: rgb(0x8FC0A6),
    gold: rgb(0xE0B15C),
    danger: rgb(0xE06A5C),
    info: rgb(0x7FA3C4),
    panel: rgb(0x2E2822),
    panel_soft: rgb(0x262019),
    panel_border: rgb(0x3E362E),
    border: rgb(0x3E362E),
    scrim: rgb(0x14100C),
    on_scrim: rgb(0xE8E0D4),
    lyrics_next: rgb(0xB5A996),
    canti_glow: rgb(0x8FC0A6),
    scenery: Scenery::Stage,
};

/// Starlight: the concert-stage palette. All graphics use these
/// runtime tokens so YAML overrides and the alternate colorways remain coherent.
pub const STARLIGHT_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x101022),
    surface: rgb(0x1C1A36),
    surface_soft: rgb(0x25223F),
    text: rgb(0xF5F2FF),
    text_dim: rgb(0xB6B2CF),
    text_muted: rgb(0xAAA5C3),
    accent: rgb(0xAD94FF),
    accent2: rgb(0x71E9DF),
    accent_hot: rgb(0xFF82BD),
    success: rgb(0x71E9DF),
    gold: rgb(0xFFDB91),
    danger: rgb(0xE9859D),
    info: rgb(0x91BFFF),
    panel: rgb(0x1C1A36),
    panel_soft: rgb(0x25223F),
    panel_border: rgb(0x49415F),
    border: rgb(0x49415F),
    scrim: rgb(0x0B0B18),
    on_scrim: rgb(0xF5F2FF),
    lyrics_next: rgb(0xB6B2CF),
    canti_glow: rgb(0xAD94FF),
    scenery: Scenery::Stage,
};
pub const AURORA_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x0C2023),
    surface: rgb(0x142E32),
    panel: rgb(0x142E32),
    surface_soft: rgb(0x1E3A3E),
    panel_soft: rgb(0x1E3A3E),
    accent: rgb(0x71E9CF),
    accent_hot: rgb(0xBD9DF4),
    accent2: rgb(0xA5EADD),
    canti_glow: rgb(0x71E9CF),
    ..STARLIGHT_PALETTE
};
pub const AFTERGLOW_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x231626),
    surface: rgb(0x342237),
    panel: rgb(0x342237),
    surface_soft: rgb(0x432C45),
    panel_soft: rgb(0x432C45),
    accent: rgb(0xFFAC95),
    accent_hot: rgb(0xF17CCA),
    accent2: rgb(0xFFDB91),
    canti_glow: rgb(0xFFDB91),
    ..STARLIGHT_PALETTE
};
/// Retro Blue: the look of the karaoke games of the 2000s, drawn anew. Deep blue
/// behind light blue bars and light text.
pub const RETRO_BLUE_PALETTE: ThemePalette = ThemePalette {
    bg: rgb(0x0A2870),
    surface: rgb(0x0F2F7A),
    surface_soft: rgb(0x12337F),
    text: rgb(0xF4F9FF),
    text_dim: rgb(0xBCD3F8),
    text_muted: rgb(0x9DBBEC),
    accent: rgb(0x7CC4FF),
    accent2: rgb(0xC4E9FF),
    accent_hot: rgb(0x4C9BFF),
    success: rgb(0xC4E9FF),
    gold: rgb(0xFFDB91),
    danger: rgb(0xFF9BA8),
    info: rgb(0x9CCBFF),
    panel: rgb(0x0F2F7A),
    panel_soft: rgb(0x12337F),
    panel_border: rgb(0x3D6CC6),
    border: rgb(0x3D6CC6),
    scrim: rgb(0x06143A),
    on_scrim: rgb(0xF4F9FF),
    lyrics_next: rgb(0xBCD3F8),
    canti_glow: rgb(0x8FD3FF),
    scenery: Scenery::StarBand,
};
pub const BUILTIN_THEME_NAMES: [&str; 7] = [
    "starlight",
    "aurora",
    "afterglow",
    "warm_sand",
    "sage",
    "midnight",
    "retro_blue",
];

const THEME_SCREENS: [&str; 10] = [
    "splash",
    "main_menu",
    "settings",
    "player_select",
    "song_select",
    "gameplay",
    "results",
    "pitch_test",
    "stats",
    "editor",
];

/// Discovered runtime themes. Invalid files/tokens are skipped and recorded
/// as diagnostics. A theme named like a built-in one starts from its palette,
/// every other theme from warm sand.
#[derive(Clone, Debug)]
pub struct ThemeCatalog {
    themes: BTreeMap<String, ThemeDefinition>,
    warnings: Vec<String>,
}

#[derive(Clone, Debug)]
struct ThemeDefinition {
    base: ThemePalette,
    screens: BTreeMap<String, ThemePalette>,
}

impl ThemeCatalog {
    /// Load built-ins and the themes of the first folder that exists. Later
    /// folders are not searched, so a player sees where a theme comes from.
    pub fn from_first_dir(folders: &[PathBuf]) -> Self {
        match folders.iter().find(|folder| folder.is_dir()) {
            Some(folder) => Self::from_dir(folder),
            None => Self::builtins(),
        }
    }

    /// Load built-ins and the `<name>/base.yaml` themes of one folder.
    pub fn from_dir(root: &Path) -> Self {
        let mut catalog = Self::builtins();
        let Ok(children) = std::fs::read_dir(root) else {
            return catalog;
        };
        let mut dirs: Vec<PathBuf> = children
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.join("base.yaml").is_file())
            .collect();
        dirs.sort();
        for dir in dirs {
            let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
                continue;
            };
            let fallback = catalog
                .themes
                .get(name)
                .map_or(WARM_SAND_PALETTE, |theme| theme.base);
            let (base, applied) =
                load_palette_file(&dir.join("base.yaml"), fallback, &mut catalog.warnings);
            let base = recompute_derived(base, &applied);
            let mut screens = BTreeMap::new();
            for screen in THEME_SCREENS {
                let path = dir.join(format!("{screen}.yaml"));
                if !path.is_file() {
                    continue;
                }
                let (palette, applied) = load_palette_file(&path, base, &mut catalog.warnings);
                screens.insert(screen.to_string(), recompute_derived(palette, &applied));
            }
            catalog
                .themes
                .insert(name.to_string(), ThemeDefinition { base, screens });
        }
        catalog
    }

    pub fn names(&self) -> Vec<&str> {
        self.themes.keys().map(String::as_str).collect()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.themes.contains_key(name)
    }

    pub fn warnings(&self) -> &[String] {
        &self.warnings
    }

    pub fn palette_for(&self, name: &str, screen: &str) -> ThemePalette {
        let theme = self
            .themes
            .get(name)
            .or_else(|| self.themes.get("warm_sand"))
            .expect("built-in warm_sand theme");
        theme.screens.get(screen).copied().unwrap_or(theme.base)
    }

    fn builtins() -> Self {
        let mut themes = BTreeMap::new();
        for (name, base) in [
            ("starlight", STARLIGHT_PALETTE),
            ("aurora", AURORA_PALETTE),
            ("afterglow", AFTERGLOW_PALETTE),
            ("warm_sand", WARM_SAND_PALETTE),
            ("sage", SAGE_PALETTE),
            ("midnight", MIDNIGHT_PALETTE),
            ("retro_blue", RETRO_BLUE_PALETTE),
        ] {
            let screens = THEME_SCREENS
                .iter()
                .map(|screen| ((*screen).to_string(), builtin_palette_for(name, screen)))
                .filter(|(_, palette)| *palette != base)
                .collect();
            themes.insert(name.to_string(), ThemeDefinition { base, screens });
        }
        Self {
            themes,
            warnings: Vec::new(),
        }
    }
}

fn load_palette_file(
    path: &Path,
    mut palette: ThemePalette,
    warnings: &mut Vec<String>,
) -> (ThemePalette, Vec<String>) {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) => {
            warnings.push(format!("{}: {error}", path.display()));
            return (palette, Vec::new());
        }
    };
    let mut applied = Vec::new();
    for (line_index, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((token, value)) = line.split_once(':') else {
            warnings.push(format!(
                "{}:{}: expected TOKEN: color",
                path.display(),
                line_index + 1
            ));
            continue;
        };
        let token = token.trim();
        if !token
            .bytes()
            .all(|byte| byte == b'_' || byte.is_ascii_uppercase() || byte.is_ascii_digit())
        {
            warnings.push(format!(
                "{}:{}: invalid token {token:?}",
                path.display(),
                line_index + 1
            ));
            continue;
        }
        let Some(color) = parse_theme_color(value) else {
            warnings.push(format!(
                "{}:{}: invalid color for {token}",
                path.display(),
                line_index + 1
            ));
            continue;
        };
        if apply_token(&mut palette, token, color) {
            applied.push(token.to_string());
        } else if token != "WHITE" && token != "ON_ACCENT" && token != "PLAYER_COLORS" {
            warnings.push(format!(
                "{}:{}: unknown token {token}",
                path.display(),
                line_index + 1
            ));
        }
    }
    (palette, applied)
}

fn parse_theme_color(value: &str) -> Option<Color> {
    let mut value = value.trim();
    if let Some(comment) = value.find(" #") {
        value = &value[..comment];
    }
    value = value.trim();
    value = value.trim_matches(|c| c == '\'' || c == '"').trim();
    let hex = value.strip_prefix('#')?;
    let expanded;
    let hex = if hex.len() == 3 {
        expanded = hex.chars().flat_map(|c| [c, c]).collect::<String>();
        expanded.as_str()
    } else {
        hex
    };
    if hex.len() != 6 || !hex.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    let value = u32::from_str_radix(hex, 16).ok()?;
    Some(rgb(value))
}

fn apply_token(palette: &mut ThemePalette, token: &str, color: Color) -> bool {
    let target = match token {
        "BG" => &mut palette.bg,
        "SURFACE" => &mut palette.surface,
        "SURFACE_SOFT" => &mut palette.surface_soft,
        "TEXT" => &mut palette.text,
        "TEXT_DIM" => &mut palette.text_dim,
        "TEXT_MUTED" => &mut palette.text_muted,
        "ACCENT" => &mut palette.accent,
        "ACCENT_2" => &mut palette.accent2,
        "ACCENT_HOT" => &mut palette.accent_hot,
        "SUCCESS" => &mut palette.success,
        "GOLD" => &mut palette.gold,
        "DANGER" => &mut palette.danger,
        "INFO" => &mut palette.info,
        "PANEL" => &mut palette.panel,
        "PANEL_SOFT" => &mut palette.panel_soft,
        "PANEL_BORDER" => &mut palette.panel_border,
        "BORDER" => &mut palette.border,
        "SCRIM" | "NEAR_BLACK" => &mut palette.scrim,
        "ON_SCRIM" => &mut palette.on_scrim,
        "LYRICS_NEXT" => &mut palette.lyrics_next,
        "CANTI_GLOW" => &mut palette.canti_glow,
        _ => return false,
    };
    *target = color;
    true
}

fn recompute_derived(mut palette: ThemePalette, applied: &[String]) -> ThemePalette {
    let has = |token: &str| applied.iter().any(|value| value == token);
    if !has("PANEL") {
        palette.panel = palette.surface;
    }
    if !has("PANEL_SOFT") {
        palette.panel_soft = palette.surface_soft;
    }
    if !has("BORDER") {
        palette.border = palette.panel_border;
    }
    if !has("SUCCESS") {
        palette.success = palette.accent2;
    }
    if !has("CANTI_GLOW") && has("ACCENT") {
        palette.canti_glow = palette.accent;
    }
    palette
}

/// Palette of a built-in theme with its overrides for one screen.
/// Unknown names deliberately fall back to warm sand.
pub fn palette_for(name: &str, screen: &str) -> ThemePalette {
    builtin_palette_for(name, screen)
}

fn builtin_palette_for(name: &str, screen: &str) -> ThemePalette {
    let mut palette = match name {
        "starlight" => STARLIGHT_PALETTE,
        "aurora" => AURORA_PALETTE,
        "afterglow" => AFTERGLOW_PALETTE,
        "sage" => SAGE_PALETTE,
        "midnight" => MIDNIGHT_PALETTE,
        "retro_blue" => RETRO_BLUE_PALETTE,
        _ => WARM_SAND_PALETTE,
    };
    match (name, screen) {
        ("sage", "gameplay") => palette.scrim = rgb(0x1A2117),
        ("midnight", "main_menu") => {
            palette.surface_soft = rgb(0x2B241D);
            palette.panel_soft = palette.surface_soft;
        }
        ("midnight", "song_select" | "player_select") => {
            palette.panel_border = rgb(0x4A4138);
            palette.border = palette.panel_border;
        }
        ("midnight", "gameplay") => {
            palette.scrim = rgb(0x0E0B08);
            palette.on_scrim = rgb(0xEFE8DC);
        }
        ("midnight", "results") => palette.gold = rgb(0xE8BC68),
        _ => {}
    }
    palette
}

thread_local! {
    static ACTIVE_PALETTE: Cell<ThemePalette> = const { Cell::new(WARM_SAND_PALETTE) };
}

pub fn set_active_palette(palette: ThemePalette) {
    ACTIVE_PALETTE.set(palette);
}

pub fn active_palette() -> ThemePalette {
    ACTIVE_PALETTE.get()
}

pub const BG: Color = Color::themed(0xF0, 0xE8, 0xDD, ThemeToken::Bg);
pub const SURFACE: Color = Color::themed(0xF9, 0xF4, 0xEC, ThemeToken::Surface);
pub const SURFACE_SOFT: Color = Color::themed(0xE6, 0xDC, 0xCD, ThemeToken::SurfaceSoft);
pub const TEXT: Color = Color::themed(0x3A, 0x34, 0x2E, ThemeToken::Text);
pub const TEXT_DIM: Color = Color::themed(0x8A, 0x81, 0x78, ThemeToken::TextDim);
pub const TEXT_MUTED: Color = Color::themed(0xB0, 0xA7, 0x9D, ThemeToken::TextMuted);
pub const TEXT_SECONDARY: Color = TEXT_DIM;
pub const ACCENT: Color = Color::themed(0xE0, 0x78, 0x56, ThemeToken::Accent);
pub const ACCENT2: Color = Color::themed(0x7B, 0xA8, 0x8F, ThemeToken::Accent2);
pub const ACCENT_HOT: Color = Color::themed(0xB8, 0x5C, 0x3F, ThemeToken::AccentHot);
pub const SUCCESS: Color = Color::themed(0x7B, 0xA8, 0x8F, ThemeToken::Success);
pub const GOLD: Color = Color::themed(0xD9, 0xA4, 0x3B, ThemeToken::Gold);
pub const DANGER: Color = Color::themed(0xC4, 0x53, 0x4A, ThemeToken::Danger);
pub const INFO: Color = Color::themed(0x6C, 0x8C, 0xA8, ThemeToken::Info);
pub const PANEL: Color = Color::themed(0xF9, 0xF4, 0xEC, ThemeToken::Panel);
pub const PANEL_SOFT: Color = Color::themed(0xE6, 0xDC, 0xCD, ThemeToken::PanelSoft);
pub const PANEL_BORDER: Color = Color::themed(0xDA, 0xCF, 0xC0, ThemeToken::PanelBorder);
pub const BORDER: Color = Color::themed(0xDA, 0xCF, 0xC0, ThemeToken::Border);
pub const SCRIM: Color = Color::themed(0x2B, 0x25, 0x20, ThemeToken::Scrim);
pub const ON_SCRIM: Color = Color::themed(0xD0, 0xC7, 0xBD, ThemeToken::OnScrim);
pub const LYRICS_NEXT: Color = Color::themed(0xD0, 0xC7, 0xBD, ThemeToken::LyricsNext);
pub const CANTI_GLOW: Color = Color::themed(0x7B, 0xA8, 0x8F, ThemeToken::CantiGlow);

pub const PLAYER1: Color = Color::themed(0x2F, 0x6F, 0xD6, ThemeToken::Player1);
pub const PLAYER2: Color = Color::themed(0xD1, 0x3B, 0x3B, ThemeToken::Player2);
pub const PLAYER3: Color = Color::themed(0xD9, 0xA4, 0x3B, ThemeToken::Player3);
pub const PLAYER4: Color = Color::themed(0x7B, 0xA8, 0x8F, ThemeToken::Player4);
pub const PLAYER5: Color = Color::themed(0xC8, 0x2A, 0x92, ThemeToken::Player5);
pub const PLAYER6: Color = Color::themed(0x47, 0x80, 0x6A, ThemeToken::Player6);

/// Player 1 is blue and player 2 red in every theme, matching the
/// microphones; players 3 to 6 are amber, mint, magenta and green.
pub const PLAYER_COLORS: [Color; 6] = [PLAYER1, PLAYER2, PLAYER3, PLAYER4, PLAYER5, PLAYER6];

/// Fonts available in the design system (embedded OFL TTFs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FontFamily {
    /// "Fraunces" — headings.
    Heading,
    /// "Dracanto Sans" (a renamed subset of Source Sans 3) — body.
    Body,
}

impl FontFamily {
    pub fn family_name(self) -> &'static str {
        match self {
            FontFamily::Heading => "Fraunces",
            FontFamily::Body => "Dracanto Sans",
        }
    }
}

/// Embedded font files: (family, weight, bytes).
pub const EMBEDDED_FONTS: &[(FontFamily, u16, &[u8])] = &[
    (
        FontFamily::Heading,
        400,
        include_bytes!("../assets/fonts/Fraunces-400.ttf"),
    ),
    (
        FontFamily::Heading,
        600,
        include_bytes!("../assets/fonts/Fraunces-600.ttf"),
    ),
    (
        FontFamily::Heading,
        700,
        include_bytes!("../assets/fonts/Fraunces-700.ttf"),
    ),
    (
        FontFamily::Body,
        400,
        include_bytes!("../assets/fonts/DracantoSans-400.ttf"),
    ),
    (
        FontFamily::Body,
        600,
        include_bytes!("../assets/fonts/DracantoSans-600.ttf"),
    ),
    (
        FontFamily::Body,
        700,
        include_bytes!("../assets/fonts/DracantoSans-700.ttf"),
    ),
];

/// Weight for the design system: normal body or heavier headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}

impl Weight {
    pub fn value(self) -> u16 {
        match self {
            Weight::Regular => 400,
            Weight::SemiBold => 600,
            Weight::Bold => 700,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{create_gpu, offscreen_target, readback_rgba8, DrawList, Renderer, Target};

    #[test]
    fn builtin_palettes_and_screen_overrides_have_expected_colors() {
        assert_eq!(palette_for("warm_sand", "settings"), WARM_SAND_PALETTE);
        assert_eq!(palette_for("sage", "settings"), SAGE_PALETTE);
        assert_eq!(palette_for("midnight", "settings"), MIDNIGHT_PALETTE);
        assert_eq!(palette_for("retro_blue", "settings"), RETRO_BLUE_PALETTE);
        assert_eq!(palette_for("sage", "gameplay").scrim, rgb(0x1A2117));
        assert_eq!(
            palette_for("midnight", "main_menu").surface_soft,
            rgb(0x2B241D)
        );
        assert_eq!(
            palette_for("midnight", "main_menu").panel_soft,
            rgb(0x2B241D)
        );
        assert_eq!(palette_for("midnight", "song_select").border, rgb(0x4A4138));
        assert_eq!(palette_for("missing", "settings"), WARM_SAND_PALETTE);
    }

    #[test]
    fn player_one_is_blue_and_player_two_red_in_every_theme() {
        let contrast = |a: Color, b: Color| {
            let (a, b) = (relative_luminance(a), relative_luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        for name in BUILTIN_THEME_NAMES {
            for screen in THEME_SCREENS {
                let palette = palette_for(name, screen);
                let blue = palette.color(ThemeToken::Player1);
                let red = palette.color(ThemeToken::Player2);
                assert!(blue.0[2] > blue.0[0] && blue.0[2] > blue.0[1], "{name}");
                assert!(red.0[0] > red.0[1] && red.0[0] > red.0[2], "{name}");
                let last = [ThemeToken::Player5, ThemeToken::Player6];
                let [magenta, green] = last.map(|token| palette.color(token));
                for surface in [palette.bg, palette.panel, palette.surface_soft] {
                    for color in [blue, red, magenta, green] {
                        assert!(contrast(color, surface) >= 3.0, "{name}/{screen}");
                    }
                }
            }
        }
        assert_eq!(PLAYER_COLORS[0], PLAYER1);
        assert_eq!(PLAYER_COLORS[1], PLAYER2);
    }

    #[test]
    fn every_name_has_its_own_palette_and_text_that_can_be_read() {
        let contrast = |a: Color, b: Color| {
            let (a, b) = (relative_luminance(a), relative_luminance(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        };
        let catalog = ThemeCatalog::builtins();
        assert_eq!(catalog.names().len(), BUILTIN_THEME_NAMES.len());
        for name in BUILTIN_THEME_NAMES {
            assert!(catalog.contains(name));
            let warm = palette_for(name, "settings") == WARM_SAND_PALETTE;
            assert_eq!(warm, name == "warm_sand", "{name} has no palette");
            for screen in THEME_SCREENS {
                let palette = catalog.palette_for(name, screen);
                assert_eq!(palette, palette_for(name, screen), "{name}/{screen}");
                for ground in [palette.bg, palette.panel, palette.surface_soft] {
                    assert!(contrast(palette.text, ground) >= 7.0, "{name}/{screen}");
                }
                assert!(contrast(palette.on_scrim, palette.scrim) >= 7.0, "{name}");
            }
        }
        // The blue theme has blue behind all of its text, also the quiet one.
        let blue = RETRO_BLUE_PALETTE;
        for ground in [blue.bg, blue.panel, blue.surface_soft] {
            for ink in [
                blue.text_dim,
                blue.text_muted,
                blue.accent,
                blue.gold,
                blue.danger,
            ] {
                assert!(contrast(ink, ground) >= 4.5);
            }
            assert!(ground.0[2] > ground.0[1] && ground.0[1] > ground.0[0]);
        }
        assert!(contrast(blue.scrim, blue.accent) >= 4.5, "a selected row");
    }

    #[test]
    fn a_theme_from_a_file_keeps_the_scenery_of_the_one_it_starts_from() {
        let root = std::env::temp_dir().join(format!("rsing-scenery-{}", std::process::id()));
        for theme in ["retro_blue", "ocean"] {
            let folder = root.join(theme);
            std::fs::create_dir_all(&folder).expect("create theme fixture");
            std::fs::write(folder.join("base.yaml"), "BG: \"#123\"\n").expect("write base");
        }
        let catalog = ThemeCatalog::from_dir(&root);
        for (theme, scenery) in [("retro_blue", Scenery::StarBand), ("ocean", Scenery::Stage)] {
            let palette = catalog.palette_for(theme, "main_menu");
            assert_eq!((palette.bg, palette.scenery), (rgb(0x112233), scenery));
        }
        std::fs::remove_dir_all(root).expect("remove theme fixture");
    }

    /// CIELAB as seen with a color vision matrix (Machado et al. 2009).
    fn lab(color: Color, sight: [[f32; 3]; 3]) -> [f32; 3] {
        let linear = |c: f32| {
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        let raw = [linear(color.0[0]), linear(color.0[1]), linear(color.0[2])];
        let [r, g, b] =
            sight.map(|row| (0..3).map(|i| row[i] * raw[i]).sum::<f32>().clamp(0.0, 1.0));
        let f = |t: f32| {
            if t > 0.008_856 {
                t.cbrt()
            } else {
                7.787 * t + 16.0 / 116.0
            }
        };
        let x = f((0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.950_47);
        let y = f(0.2126 * r + 0.7152 * g + 0.0722 * b);
        let z = f((0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.088_83);
        [116.0 * y - 16.0, 500.0 * (x - y), 200.0 * (y - z)]
    }

    /// CIEDE2000.
    fn difference(one: [f32; 3], two: [f32; 3]) -> f32 {
        let pow7 = |c: f32| (c.powi(7) / (c.powi(7) + 25.0_f32.powi(7))).sqrt();
        let g = 0.5 * (1.0 - pow7((one[1].hypot(one[2]) + two[1].hypot(two[2])) / 2.0));
        let polar = |[_, a, b]: [f32; 3]| {
            let a = a * (1.0 + g);
            (a.hypot(b), b.atan2(a).to_degrees().rem_euclid(360.0))
        };
        let ((c1, h1), (c2, h2)) = (polar(one), polar(two));
        let turn = (h2 - h1 + 540.0).rem_euclid(360.0) - 180.0;
        let hue = 2.0 * (c1 * c2).sqrt() * (turn / 2.0).to_radians().sin();
        let (l, c, h) = ((one[0] + two[0]) / 2.0, (c1 + c2) / 2.0, h1 + turn / 2.0);
        let cos = |degrees: f32| degrees.to_radians().cos();
        let t = 1.0 - 0.17 * cos(h - 30.0) + 0.24 * cos(2.0 * h) + 0.32 * cos(3.0 * h + 6.0)
            - 0.2 * cos(4.0 * h - 63.0);
        let bend = (-((h.rem_euclid(360.0) - 275.0) / 25.0).powi(2)).exp();
        let rt = -(60.0 * bend).to_radians().sin() * 2.0 * pow7(c);
        let middle = (l - 50.0).powi(2);
        let dl = (two[0] - one[0]) / (1.0 + 0.015 * middle / (20.0 + middle).sqrt());
        let dc = (c2 - c1) / (1.0 + 0.045 * c);
        let dh = hue / (1.0 + 0.015 * c * t);
        (dl * dl + dc * dc + dh * dh + rt * dc * dh).sqrt()
    }

    #[test]
    fn six_singers_are_told_apart_with_a_red_green_deficiency_too() {
        // A published pair of the CIEDE2000 test data.
        let known = difference([50.0, 2.6772, -79.7751], [50.0, 0.0, -82.7485]);
        assert!((known - 2.0425).abs() < 0.001, "{known}");
        let sights = [
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [
                [0.367_322, 0.860_646, -0.227_968],
                [0.280_085, 0.672_501, 0.047_413],
                [-0.011_82, 0.042_94, 0.968_881],
            ],
            [
                [0.152_286, 1.052_583, -0.204_868],
                [0.114_503, 0.786_281, 0.099_216],
                [-0.003_882, -0.048_116, 1.051_998],
            ],
        ];
        let tokens = [
            ThemeToken::Player1,
            ThemeToken::Player2,
            ThemeToken::Player3,
            ThemeToken::Player4,
            ThemeToken::Player5,
            ThemeToken::Player6,
        ];
        assert_eq!(tokens.len(), PLAYER_COLORS.len());
        for name in BUILTIN_THEME_NAMES {
            let colors = tokens.map(|token| palette_for(name, "gameplay").color(token));
            for (sight, matrix) in sights.iter().enumerate() {
                for a in 0..colors.len() {
                    for b in a + 1..colors.len() {
                        let gap = difference(lab(colors[a], *matrix), lab(colors[b], *matrix));
                        assert!(gap >= 12.0, "{name}, sight {sight}: {a}/{b} {gap:.1}");
                    }
                }
            }
        }
    }

    #[test]
    fn discovers_yaml_theme_and_layers_screen_overrides() {
        let root = std::env::temp_dir().join(format!(
            "rsing-theme-catalog-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let theme_dir = root.join("ocean");
        std::fs::create_dir_all(&theme_dir).expect("create theme fixture");
        std::fs::write(
            theme_dir.join("base.yaml"),
            "BG: \"#123\"  # inline comment\nSURFACE: \"#203040\"\nACCENT_2: \"#506070\"\nUNKNOWN: \"#ffffff\"\n",
        )
        .expect("write base theme");
        std::fs::write(theme_dir.join("gameplay.yaml"), "SCRIM: \"#010203\"\n")
            .expect("write screen theme");

        let catalog = ThemeCatalog::from_dir(&root);
        assert!(catalog.contains("ocean"));
        assert!(catalog.names().contains(&"warm_sand"));
        let base = catalog.palette_for("ocean", "settings");
        assert_eq!(base.bg, rgb(0x112233));
        assert_eq!(base.panel, rgb(0x203040));
        assert_eq!(base.success, rgb(0x506070));
        assert_eq!(
            catalog.palette_for("ocean", "gameplay").scrim,
            rgb(0x010203)
        );
        assert!(catalog
            .warnings()
            .iter()
            .any(|warning| warning.contains("UNKNOWN")));

        std::fs::remove_dir_all(root).expect("remove theme fixture");
    }

    #[test]
    fn the_first_existing_theme_folder_counts_and_statistics_have_own_colors() {
        let root = std::env::temp_dir().join(format!("rsing-theme-dirs-{}", std::process::id()));
        let folders = ["missing", "first", "second"].map(|name| root.join(name));
        for (folder, theme) in folders[1..].iter().zip(["ocean", "forest"]) {
            let theme_dir = folder.join(theme);
            std::fs::create_dir_all(&theme_dir).expect("create theme fixture");
            std::fs::write(theme_dir.join("base.yaml"), "BG: \"#123\"\n").expect("write base");
            std::fs::write(theme_dir.join("stats.yaml"), "BG: \"#456\"\n").expect("write stats");
        }

        let catalog = ThemeCatalog::from_first_dir(&folders);
        assert!(catalog.contains("ocean") && !catalog.contains("forest"));
        assert_eq!(catalog.palette_for("ocean", "settings").bg, rgb(0x112233));
        assert_eq!(catalog.palette_for("ocean", "stats").bg, rgb(0x445566));
        let builtins = ThemeCatalog::from_first_dir(&folders[..1]);
        assert_eq!(builtins.names().len(), BUILTIN_THEME_NAMES.len());

        std::fs::remove_dir_all(root).expect("remove theme fixture");
    }

    #[test]
    fn draw_tokens_resolve_through_active_palette_with_alpha() {
        set_active_palette(palette_for("midnight", "main_menu"));
        let mut list = DrawList::new();
        list.rrect(0.0, 0.0, 10.0, 10.0, 0.0, BG.with_alpha(0.4));
        list.rrect(0.0, 0.0, 10.0, 10.0, 0.0, SURFACE_SOFT);

        let bg = MIDNIGHT_PALETTE.bg;
        assert_eq!(list.items[0].color[..3], bg.0[..3]);
        assert_eq!(list.items[0].color[3], 0.4);
        assert_eq!(list.items[1].color, rgb(0x2B241D).0);

        set_active_palette(WARM_SAND_PALETTE);
    }

    #[test]
    fn active_background_token_reaches_gpu_clear() {
        let Some(gpu) = create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        set_active_palette(MIDNIGHT_PALETTE);
        let (texture, view) = offscreen_target(&gpu.device, 4, 4);
        let target = Target {
            view: &view,
            width: 4,
            height: 4,
        };
        let mut renderer = Renderer::new(gpu);
        let mut atlas = crate::text::GlyphAtlas::new();
        renderer.render(&mut atlas, &target, Some(BG), &DrawList::new());
        let pixels = readback_rgba8(renderer.gpu(), &texture, 4, 4);
        assert_eq!(&pixels[..4], &[0x22, 0x1C, 0x17, 0xFF]);
        set_active_palette(WARM_SAND_PALETTE);
    }
}
