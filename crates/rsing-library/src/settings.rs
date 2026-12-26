//! Persistent game settings (JSON file in the user config directory).
//!
//! Public interface: [`Settings`], [`load_settings`], [`save_settings`].
//!
//! Loading is tolerant: a missing or corrupt file yields defaults, never an
//! error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rsing_platform::config::settings_path as default_path;

use crate::files::{read_json, replace};

/// Difficulty labels (semantics live in `rsing-scoring`).
pub const DIFFICULTIES: [&str; 3] = ["easy", "medium", "hard"];
pub const DEFAULT_DIFFICULTY: &str = "easy";

/// Upper bound for [`Settings::collage_count`].
pub const COLLAGE_COUNT_MAX: i64 = 6;

/// Bounds/step for [`Settings::collage_tenure`] in seconds (the UI changes it
/// in `COLLAGE_TENURE_STEP` increments and wraps at the bounds).
pub const COLLAGE_TENURE_MIN: i64 = 5;
pub const COLLAGE_TENURE_MAX: i64 = 60;
pub const COLLAGE_TENURE_STEP: i64 = 5;

/// Bounds of [`Settings::medley_lead`] in seconds. The shortest one still lets
/// the applause for the song before end in time, unless the intro is shorter.
pub const MEDLEY_LEAD_MIN: i64 = 3;
pub const MEDLEY_LEAD_MAX: i64 = 15;

/// Bounds and step of [`Settings::mic_delay_ms`].
pub const MIC_DELAY_MAX_MS: i64 = 500;
pub const MIC_DELAY_STEP_MS: i64 = 10;

/// Bounds and step of [`Settings::mic_gate_db`].
pub const MIC_GATE_MIN_DB: i64 = -60;
pub const MIC_GATE_MAX_DB: i64 = -20;
pub const MIC_GATE_STEP_DB: i64 = 2;

/// Bounds and step of [`Settings::picture_offset_ms`].
pub const PICTURE_OFFSET_MIN_MS: i64 = -300;
pub const PICTURE_OFFSET_MAX_MS: i64 = 300;
pub const PICTURE_OFFSET_STEP_MS: i64 = 10;

/// Upper bound for [`Settings::favourites`], so a damaged file stays harmless.
const FAVOURITES_MAX: usize = 10_000;

/// Menu background modes.
pub const BACKGROUND_MODES: [&str; 2] = ["animation", "collage"];

/// Fallback theme name (also the shipped default look). The UI validates the
/// value against the discovered `Themes/` folders at startup.
pub const DEFAULT_THEME: &str = "starlight";

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub motion_mode: crate::MotionMode,
    pub language: crate::Language,
    /// Player index (0-based) -> (input device name, channel index). Device
    /// names (not indices) are stored so the assignment survives device
    /// renumbering between sessions; resolved against current devices on load.
    pub channel_map: BTreeMap<i64, (String, i64)>,
    /// How late a sung note arrives, from the loudspeaker to the finished
    /// microphone block.
    pub mic_delay_ms: i64,
    /// Quieter input than this (dB below full scale) is silence.
    pub mic_gate_db: i64,
    pub player_names: Vec<String>,
    pub player_ids: Vec<Option<String>>,
    /// Challenge keeps its own roster (up to nine players). Empty uses Sing's
    /// saved roster until the first Challenge selection is saved.
    pub challenge_player_names: Vec<String>,
    pub challenge_player_ids: Vec<Option<String>>,
    pub difficulty: String,
    /// Menu background: "animation" (drifting dots) or "collage" (a few
    /// library music videos wandering slowly behind the UI).
    pub background_mode: String,
    /// Number of videos in the background collage (1..COLLAGE_COUNT_MAX).
    pub collage_count: i64,
    /// Volume (0..100) of the foreground collage video's audio.
    pub collage_volume: i64,
    /// How long one song stays in the collage foreground (5..60 seconds).
    pub collage_tenure: i64,
    /// Visual theme (subfolder name under Themes/, YAML-based).
    pub theme: String,
    /// Lyrics one size larger, for singers far away from the screen.
    pub lyrics_large: bool,
    /// Volume (0..100) of the short menu, countdown and result sounds.
    pub sound_volume: i64,
    /// Seconds from the beginning of a medley excerpt to its first note.
    pub medley_lead: i64,
    /// People clap after every excerpt of a medley.
    pub medley_applause: bool,
    pub canti: crate::CantiPlace,
    /// How much later (or earlier) the television shows the picture than the
    /// loudspeaker plays the sound. It moves drawings and the song video, never
    /// the scoring.
    pub picture_offset_ms: i64,
    /// What the singing screen shows besides the lyrics.
    pub stage_view: crate::StageView,
    /// Own difficulty per player position; a missing or empty entry uses
    /// [`Settings::difficulty`].
    pub player_difficulties: Vec<String>,
    /// Song keys marked as favourites.
    pub favourites: BTreeSet<String>,
    /// Order of the songs inside a category.
    pub song_sort: crate::SongSort,
    /// Where the song selection was left: category name and song key.
    pub last_category: String,
    pub last_song: String,
}

impl Settings {
    /// Difficulty of one player position.
    pub fn difficulty_of(&self, player: usize) -> &str {
        self.player_difficulties
            .get(player)
            .filter(|own| DIFFICULTIES.contains(&own.as_str()))
            .unwrap_or(&self.difficulty)
    }

    /// An edit gave a chart another key: its mark and the place in the song
    /// selection go with it.
    pub fn move_song(&mut self, old: &str, new: &str) {
        self.copy_favourite(old, new);
        if !new.is_empty() && old != new {
            self.favourites.remove(old);
        }
    }

    /// The same if another chart of the library still has the old key. It keeps
    /// its mark, and the edited one gets the same.
    pub fn copy_favourite(&mut self, old: &str, new: &str) {
        // Charts without a key cannot be marked.
        if old.is_empty() || new.is_empty() {
            return;
        }
        if self.favourites.contains(old) {
            self.favourites.insert(new.into());
        }
        if self.last_song == old {
            self.last_song = new.into();
        }
    }

    /// Give one player position an own difficulty.
    pub fn set_difficulty_of(&mut self, player: usize, difficulty: &str) {
        if self.player_difficulties.len() <= player {
            self.player_difficulties.resize(player + 1, String::new());
        }
        self.player_difficulties[player] = difficulty.to_string();
    }
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            motion_mode: crate::MotionMode::Normal,
            language: crate::Language::default(),
            channel_map: BTreeMap::new(),
            mic_delay_ms: 200,
            mic_gate_db: -40,
            player_names: Vec::new(),
            player_ids: Vec::new(),
            challenge_player_names: Vec::new(),
            challenge_player_ids: Vec::new(),
            difficulty: DEFAULT_DIFFICULTY.to_string(),
            background_mode: "animation".to_string(),
            collage_count: 3,
            collage_volume: 60,
            collage_tenure: 10,
            theme: DEFAULT_THEME.to_string(),
            lyrics_large: false,
            sound_volume: 60,
            medley_lead: 8,
            medley_applause: true,
            canti: crate::CantiPlace::Everywhere,
            picture_offset_ms: 0,
            stage_view: crate::StageView::Full,
            player_difficulties: Vec::new(),
            favourites: BTreeSet::new(),
            song_sort: crate::SongSort::default(),
            last_category: String::new(),
            last_song: String::new(),
        }
    }
}

/// Load settings from `path` (or the default), tolerating any problem.
pub fn load_settings(path: Option<&Path>) -> Settings {
    load_settings_reported(path).0
}

/// Like [`load_settings`], and describe an unusable file. Such a file is moved
/// to `<name>.bak` so that the next save cannot destroy it. A missing file is
/// the normal first start and is not reported.
pub fn load_settings_reported(path: Option<&Path>) -> (Settings, Option<String>) {
    let path: PathBuf = path.map_or_else(default_path, Path::to_path_buf);
    match read_json(&path, |data| Ok(from_json(data))) {
        Ok(settings) => (settings.unwrap_or_default(), None),
        Err(report) => (Settings::default(), Some(report)),
    }
}

fn from_json(data: &serde_json::Map<String, serde_json::Value>) -> Settings {
    let mut settings = Settings::default();

    if let Some(code) = data.get("language").and_then(|v| v.as_str()) {
        settings.language = crate::Language::from_code(code);
    }
    if let Some(names) = data.get("player_names").and_then(|v| v.as_array()) {
        settings.player_names = names
            .iter()
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
    }
    if let Some(ids) = data.get("player_ids").and_then(|v| v.as_array()) {
        settings.player_ids = ids
            .iter()
            .take(4)
            .map(|v| v.as_str().map(str::to_string))
            .collect();
    }
    if let Some(names) = data
        .get("challenge_player_names")
        .and_then(|v| v.as_array())
    {
        settings.challenge_player_names = names
            .iter()
            .take(9)
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect();
    }
    if let Some(ids) = data.get("challenge_player_ids").and_then(|v| v.as_array()) {
        settings.challenge_player_ids = ids
            .iter()
            .take(9)
            .map(|v| v.as_str().map(str::to_string))
            .collect();
    }
    if let Some(raw) = data.get("channel_map").and_then(|v| v.as_object()) {
        for (k, v) in raw {
            let Ok(idx) = k.parse::<i64>() else { continue };
            let Some(pair) = v.as_array() else { continue };
            let (Some(name), Some(ch)) = (pair.first(), pair.get(1)) else {
                continue;
            };
            let (Some(name), Some(ch)) = (name.as_str(), ch.as_i64()) else {
                continue;
            };
            settings.channel_map.insert(idx, (name.to_string(), ch));
        }
    }
    if let Some(delay) = int_field(data, "mic_delay_ms") {
        settings.mic_delay_ms = delay.clamp(0, MIC_DELAY_MAX_MS);
    }
    if let Some(gate) = int_field(data, "mic_gate_db") {
        settings.mic_gate_db = gate.clamp(MIC_GATE_MIN_DB, MIC_GATE_MAX_DB);
    }
    if let Some(diff) = data.get("difficulty").and_then(|v| v.as_str()) {
        if DIFFICULTIES.contains(&diff) {
            settings.difficulty = diff.to_string();
        }
    }
    if let Some(mode) = data.get("motion_mode").and_then(|v| v.as_str()) {
        settings.motion_mode = crate::MotionMode::from_code(mode);
    }
    if let Some(mode) = data.get("background_mode").and_then(|v| v.as_str()) {
        if BACKGROUND_MODES.contains(&mode) {
            settings.background_mode = mode.to_string();
        }
    }
    if let Some(count) = int_field(data, "collage_count") {
        settings.collage_count = count.clamp(1, COLLAGE_COUNT_MAX);
    }
    if let Some(volume) = int_field(data, "collage_volume") {
        settings.collage_volume = volume.clamp(0, 100);
    }
    if let Some(tenure) = int_field(data, "collage_tenure") {
        settings.collage_tenure = tenure.clamp(COLLAGE_TENURE_MIN, COLLAGE_TENURE_MAX);
    }
    if let Some(theme) = data.get("theme").and_then(|v| v.as_str()) {
        // The name selects a folder below Themes/, so it must not be a path.
        if !theme.is_empty() && theme != "." && theme != ".." && !theme.contains('/') {
            settings.theme = theme.to_string();
        }
    }
    if let Some(size) = data.get("lyrics_size").and_then(|v| v.as_str()) {
        settings.lyrics_large = size == "large";
    }
    if let Some(volume) = int_field(data, "sound_volume") {
        settings.sound_volume = volume.clamp(0, 100);
    }
    if let Some(lead) = int_field(data, "medley_lead") {
        settings.medley_lead = lead.clamp(MEDLEY_LEAD_MIN, MEDLEY_LEAD_MAX);
    }
    if let Some(applause) = data.get("medley_applause").and_then(|v| v.as_bool()) {
        settings.medley_applause = applause;
    }
    if let Some(place) = data.get("canti").and_then(|v| v.as_str()) {
        settings.canti = crate::CantiPlace::from_code(place);
    }
    if let Some(offset) = int_field(data, "picture_offset_ms") {
        settings.picture_offset_ms = offset.clamp(PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_MAX_MS);
    }
    if let Some(view) = data.get("stage_view").and_then(|v| v.as_str()) {
        settings.stage_view = crate::StageView::from_code(view);
    }
    if let Some(own) = data.get("player_difficulties").and_then(|v| v.as_array()) {
        settings.player_difficulties = own
            .iter()
            .take(4)
            .map(|v| {
                let own = v.as_str().unwrap_or_default();
                let known = DIFFICULTIES.contains(&own);
                if known { own } else { "" }.to_string()
            })
            .collect();
    }
    if let Some(songs) = data.get("favourites").and_then(|v| v.as_array()) {
        settings.favourites = songs
            .iter()
            .take(FAVOURITES_MAX)
            .filter_map(|v| v.as_str().map(str::to_string))
            .collect();
    }
    if let Some(sort) = data.get("song_sort").and_then(|v| v.as_str()) {
        settings.song_sort = crate::SongSort::from_code(sort);
    }
    if let Some(category) = data.get("last_category").and_then(|v| v.as_str()) {
        settings.last_category = category.to_string();
    }
    if let Some(song) = data.get("last_song").and_then(|v| v.as_str()) {
        settings.last_song = song.to_string();
    }
    // A file without `appearance_version` moves from one of these built-in
    // themes to the default theme once. Every save writes the version, so a
    // later choice stays, and so does a custom theme.
    if data
        .get("appearance_version")
        .and_then(|v| v.as_u64())
        .unwrap_or(0)
        < 1
        && ["warm_sand", "sage", "midnight"].contains(&settings.theme.as_str())
    {
        settings.theme = DEFAULT_THEME.into();
    }
    settings
}

/// A tolerant integer: floats and numeric strings are accepted, anything else
/// (bools, objects, non-numeric strings) yields None and the default survives.
fn int_field(data: &serde_json::Map<String, serde_json::Value>, key: &str) -> Option<i64> {
    let v = data.get(key)?;
    if let Some(i) = v.as_i64() {
        return Some(i);
    }
    if let Some(f) = v.as_f64() {
        return Some(f as i64);
    }
    v.as_str()?.trim().parse::<i64>().ok()
}

/// Write `settings` to `path` (or the default), creating parent dirs. The file
/// is replaced in one step, so an interrupted save keeps the previous one.
pub fn save_settings(settings: &Settings, path: Option<&Path>) -> std::io::Result<()> {
    let path: PathBuf = path.map_or_else(default_path, Path::to_path_buf);
    let data = serde_json::json!({
        "motion_mode": settings.motion_mode.code(),
        "language": settings.language.code(),
        "player_names": settings.player_names,
        "player_ids": settings.player_ids,
        "challenge_player_names": settings.challenge_player_names,
        "challenge_player_ids": settings.challenge_player_ids,
        "channel_map": settings
            .channel_map
            .iter()
            .map(|(k, (name, ch))| (k.to_string(), serde_json::json!([name, ch])))
            .collect::<serde_json::Map<String, serde_json::Value>>(),
        "mic_delay_ms": settings.mic_delay_ms,
        "mic_gate_db": settings.mic_gate_db,
        "difficulty": settings.difficulty,
        "background_mode": settings.background_mode,
        "collage_count": settings.collage_count,
        "collage_volume": settings.collage_volume,
        "collage_tenure": settings.collage_tenure,
        "theme": settings.theme,
        "lyrics_size": if settings.lyrics_large { "large" } else { "normal" },
        "sound_volume": settings.sound_volume,
        "medley_lead": settings.medley_lead,
        "medley_applause": settings.medley_applause,
        "canti": settings.canti.code(),
        "picture_offset_ms": settings.picture_offset_ms,
        "stage_view": settings.stage_view.code(),
        "player_difficulties": settings.player_difficulties,
        "favourites": settings.favourites,
        "song_sort": settings.song_sort.code(),
        "last_category": settings.last_category,
        "last_song": settings.last_song,
        "appearance_version": 1,
    });
    // serde_json's Map is a BTreeMap, so the keys are sorted.
    let text = serde_json::to_string_pretty(&data).expect("serializable");
    replace(&path, text.as_bytes())
}
