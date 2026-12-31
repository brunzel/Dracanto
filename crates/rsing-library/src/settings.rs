//! Persistent game settings (JSON file in the user config directory).
//!
//! Public interface: [`Settings`], [`load_settings`], [`save_settings`].
//!
//! Loading is tolerant: a missing or corrupt file yields defaults, never an
//! error.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use rsing_platform::config::settings_path as default_path;
use rsing_platform::mic::MAX_PLAYERS;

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

/// Upper bound of [`Settings::medley_pause`] in seconds.
pub const MEDLEY_PAUSE_MAX: i64 = 10;

/// Bounds and step of [`Settings::preview_fade_ms`].
pub const PREVIEW_FADE_MAX_MS: i64 = 5000;
pub const PREVIEW_FADE_STEP_MS: i64 = 250;

/// Standard of [`Settings::applause_volume`]: about 8 dB below the song.
pub const APPLAUSE_VOLUME: i64 = 40;

/// Step of [`Settings::duel_share`] in percent.
pub const DUEL_SHARE_STEP: i64 = 10;

/// Step and lower bound of [`Settings::music_off_share`] in percent. Without any
/// silent line the mode would be a normal duel.
pub const MUSIC_OFF_STEP: i64 = 5;

/// Upper bound and standard of [`Settings::challenge_jokers`].
pub const CHALLENGE_JOKERS_MAX: i64 = 5;

/// Bounds of a team party.
pub const PARTY_TEAMS_MIN: usize = 2;
pub const PARTY_TEAMS_MAX: usize = 3;
pub const PARTY_TEAM_SIZE_MAX: i64 = 10;
pub const PARTY_ROUNDS_MIN: i64 = 2;
pub const PARTY_ROUNDS_MAX: i64 = 32;
/// Standard of [`Settings::party_rounds`].
pub const PARTY_ROUNDS: i64 = 10;

/// Bounds and step of the delays in [`Settings::mic_delays`].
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

/// Bounds of [`Settings::stick_sensitivity`].
pub const STICK_SENSITIVITY_MIN: i64 = 1;
pub const STICK_SENSITIVITY_MAX: i64 = 5;

/// Upper bound for [`Settings::mic_delays`], so a damaged file stays harmless.
const MIC_DELAYS_MAX: usize = 1_000;

/// The delay of a phone as long as none was measured, about that of an iPhone.
pub const PHONE_DELAY_MS: i64 = 120;

/// Upper bound for [`Settings::favourites`], so a damaged file stays harmless.
const FAVOURITES_MAX: usize = 10_000;

/// Upper bound for [`Settings::challenge_modes`] and the ones of Teams, so a damaged file stays harmless.
const CONTEST_MODES_MAX: usize = 100;

/// Menu background modes.
pub const BACKGROUND_MODES: [&str; 2] = ["animation", "collage"];

/// Fallback theme name (also the shipped default look). The UI validates the
/// value against the discovered `Themes/` folders at startup.
pub const DEFAULT_THEME: &str = "starlight";

/// Last completed local separation benchmark. Speed excludes model loading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DemucsBenchmark {
    pub speed: f64,
    pub load_seconds: f64,
}

/// The people move between contests. The rules stay with their kind.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ContestSetups {
    pub names: Vec<String>,
    pub ids: Vec<Option<String>>,
    pub teams: Vec<usize>,
    pub kinds: BTreeMap<String, ContestSetup>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ContestSetup {
    pub teams: Vec<usize>,
    /// By team index, independent of the people currently on each team.
    /// Empty and missing entries use the localized team number.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub team_names: Vec<String>,
    pub rounds: Option<usize>,
    pub singers: Option<usize>,
    pub choose_singers: bool,
    pub jokers: Option<usize>,
    pub handicap: Option<bool>,
    pub difficulty: Option<String>,
    pub modes: Option<Vec<String>>,
    pub board_size: Option<usize>,
    pub hidden_modes: bool,
    /// Use new groups at each stage instead of the knockout bracket.
    pub groups: bool,
    pub third_place: Option<bool>,
    pub best_of_three: bool,
    pub consolation: bool,
    pub folder: Option<String>,
    pub playlist: Option<String>,
}

impl ContestSetups {
    /// Before there was one roster, Teams and Challenge had separate
    /// lists and no date. Prefer a named team roster so the teams survive;
    /// otherwise use the individual players. Keep the old fields for 1.4.2.
    fn from_legacy(settings: &Settings) -> Self {
        use crate::ContestKind;
        let mut setups = Self::default();
        let teams: Vec<_> = settings.party_teams.iter().map(|&n| n as usize).collect();
        let use_teams = !settings.party_player_names.is_empty()
            && (settings
                .party_player_names
                .iter()
                .any(|name| !name.trim().is_empty())
                || settings.challenge_player_names.is_empty());
        if use_teams {
            setups.names.clone_from(&settings.party_player_names);
            setups.ids.clone_from(&settings.party_player_ids);
            setups.teams.clone_from(&teams);
        } else {
            setups.names.clone_from(&settings.challenge_player_names);
            setups.ids.clone_from(&settings.challenge_player_ids);
        }
        setups.ids.resize(setups.names.len(), None);
        let single = ContestSetup {
            modes: Some(settings.challenge_modes.clone()),
            jokers: Some(settings.challenge_jokers as usize),
            handicap: Some(settings.contest_handicap),
            difficulty: Some(settings.difficulty.clone()),
            ..Default::default()
        };
        let party = ContestSetup {
            teams,
            rounds: Some(settings.party_rounds as usize),
            modes: settings.party_modes.clone(),
            handicap: Some(settings.contest_handicap),
            difficulty: Some(settings.difficulty.clone()),
            ..Default::default()
        };
        setups
            .kinds
            .insert(ContestKind::Single.code().into(), single);
        setups.kinds.insert(ContestKind::Teams.code().into(), party);
        setups
    }

    /// Keep a contest's preferences independent of the legacy settings.
    /// No need to save an empty record when changing back to defaults.
    pub fn edit(&mut self, kind: crate::ContestKind, edit: impl FnOnce(&mut ContestSetup)) {
        let setup = self.kinds.entry(kind.code().into()).or_default();
        edit(setup);
        if *setup == ContestSetup::default() {
            self.kinds.remove(kind.code());
        }
    }

    fn read(value: &serde_json::Value) -> Self {
        let mut setups: Self = serde_json::from_value(value.clone()).unwrap_or_default();
        let limit = crate::ContestKind::ALL
            .iter()
            .map(|kind| *kind.limits().people.end())
            .max()
            .unwrap();
        setups.names.truncate(limit);
        setups.ids.resize(setups.names.len(), None);
        let valid = |sizes: &mut Vec<usize>, limit| {
            if sizes.len() > limit
                || sizes.iter().any(|&v| v == 0 || v > limit)
                || sizes.iter().sum::<usize>() > limit
            {
                sizes.clear();
            }
        };
        // The shared roster also holds the larger group tournament, but
        // the saved team sizes only apply to contests with teams.
        let team_limit = crate::ContestKind::ALL
            .iter()
            .filter(|kind| kind.limits().teams.is_some())
            .map(|kind| *kind.limits().people.end())
            .max()
            .unwrap();
        valid(&mut setups.teams, team_limit);
        setups.kinds.retain(|code, setup| {
            let Some(kind) = crate::ContestKind::from_code(code) else {
                return false;
            };
            let limit = if kind == crate::ContestKind::Tournament && !setup.groups {
                crate::ContestKind::KNOCKOUT_MAX
            } else {
                *kind.limits().people.end()
            };
            valid(&mut setup.teams, limit);
            let teams = kind.limits().teams.map_or(0, |range| *range.end());
            setup.team_names.truncate(teams);
            if let Some(modes) = &mut setup.modes {
                modes.truncate(64);
            }
            setup.difficulty = setup
                .difficulty
                .take()
                .filter(|d| DIFFICULTIES.contains(&d.as_str()));
            true
        });
        setups
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub motion_mode: crate::MotionMode,
    pub language: crate::Language,
    /// Player index (0-based) -> (input device name, channel index). Device
    /// names (not indices) are stored so the assignment survives device
    /// renumbering between sessions; resolved against current devices on load.
    pub channel_map: BTreeMap<i64, (String, i64)>,
    /// How late a sung note arrives, from the loudspeaker to the finished
    /// microphone block: (input device name, channel index) -> milliseconds.
    pub mic_delays: BTreeMap<(String, i64), i64>,
    /// What a microphone begins with that is not in `mic_delays` yet. Up to
    /// version 1.2 this was the value of all microphones.
    pub mic_delay_ms: i64,
    /// The same for phones, by their model: phones of one model are equally late.
    pub phone_delays: BTreeMap<String, i64>,
    /// Names of input devices that nobody sings into, like those of remote desktops.
    pub hidden_mics: BTreeSet<String>,
    /// Quieter input than this (dB below full scale) is silence.
    pub mic_gate_db: i64,
    pub player_names: Vec<String>,
    pub player_ids: Vec<Option<String>>,
    /// Challenge keeps its own roster (up to nine players). Empty uses Sing's
    /// saved roster until the first Challenge selection is saved.
    pub challenge_player_names: Vec<String>,
    pub contest_setups: ContestSetups,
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
    /// Seconds that the points stay on the screen after every excerpt of a
    /// medley, before the next one begins. 0 is no pause.
    pub medley_pause: i64,
    /// Volume (0..100) of the people who clap after every excerpt of a medley.
    /// At 100 they are as loud as a song.
    pub applause_volume: i64,
    /// Codes of the modes that a Challenge draws. Without any, all rounds are
    /// normal duels.
    pub challenge_modes: Vec<String>,
    /// The same for Teams. None means the standard selection.
    pub party_modes: Option<Vec<String>>,
    /// Share (0..100) of normal duels in a contest with modes.
    pub duel_share: i64,
    /// Chance (5..100) of a line to be silent in the modes Music Off.
    pub music_off_share: i64,
    /// Jokers of a Challenge round (0..5).
    pub challenge_jokers: i64,
    /// The better singer gets fewer points in a contest.
    pub contest_handicap: bool,
    /// Pairings of a Challenge are drawn instead of planned.
    pub drawn_pairs: bool,
    /// A contest round that is left counts with the points so far.
    pub aborted_counts: bool,
    /// The higher score wins a contest round, whatever its mode says.
    pub points_by_score: bool,
    /// Singers of a team party, team after team.
    pub party_player_names: Vec<String>,
    pub party_player_ids: Vec<Option<String>>,
    /// How many of them each team has.
    pub party_teams: Vec<i64>,
    pub party_rounds: i64,
    pub canti: crate::CantiPlace,
    /// How much later (or earlier) the television shows the picture than the
    /// loudspeaker plays the sound. It moves drawings and the song video, never
    /// the scoring.
    pub picture_offset_ms: i64,
    /// What the singing screen shows besides the lyrics.
    pub stage_view: crate::StageView,
    /// One note sheet for all, or one per singer.
    pub sheet_mode: crate::SheetMode,
    pub note_size: crate::NoteSize,
    /// The running number of notes hit without a miss is shown.
    pub show_streaks: bool,
    /// Leaving a song and quitting the game need a second answer.
    pub ask_to_leave: bool,
    /// The game window opens in full screen.
    /// `None` until the player chooses: the platform decides.
    pub fullscreen: Option<bool>,
    /// Name of the camera; empty for the first one that works.
    pub camera: String,
    pub camera_size: crate::CameraSize,
    /// The camera picture is shown as in a mirror.
    pub camera_mirror: bool,
    /// The camera comes by itself in a song without a video.
    pub camera_auto: bool,
    /// Game controllers work.
    pub gamepad: bool,
    /// Which signs the hints show for the buttons of a controller.
    pub pad_signs: crate::PadSigns,
    /// The lower button of a controller goes back and the right one confirms.
    pub pad_swapped: bool,
    /// From 1, a far push, to 5, a slight one.
    pub stick_sensitivity: i64,
    /// The best results of the song are listed after it.
    pub top_list: bool,
    /// Every session leaves a text file with the songs and results.
    pub session_log: bool,
    /// Folder for screenshots, recordings and session logs: a choice of
    /// `rsing_platform::folders`, or a path.
    pub output_folder: String,
    /// Videos are decoded by the graphics hardware if it can.
    pub hardware_decoding: bool,
    pub demucs: bool,
    /// An empty address selects the bundled URL, never bundled weights.
    pub demucs_url: String,
    pub demucs_benchmark: Option<DemucsBenchmark>,
    /// Own difficulty per player position; a missing or empty entry uses
    /// [`Settings::difficulty`].
    pub player_difficulties: Vec<String>,
    /// Song keys marked as favourites.
    pub favourites: BTreeSet<String>,
    /// Order of the songs inside a category.
    pub song_sort: crate::SongSort,
    /// What the groups of the song selection stand for.
    pub group_by: crate::GroupBy,
    /// Folders with songs besides the one that the game was started with.
    pub song_folders: Vec<String>,
    /// All different charts of a folder are songs, not only one of each kind.
    pub every_version: bool,
    /// The search looks into the lyrics, too.
    pub search_lyrics: bool,
    /// When the song selection goes on to a random song by itself.
    pub shuffle: crate::ShuffleTime,
    /// What stands beside a song.
    pub best_list: crate::BestList,
    /// Place of the selected song and number of songs.
    pub song_counter: bool,
    /// How hard a song is stands beside it.
    pub song_difficulty: bool,
    /// Volume (0..100) of the preview, how long it takes to get there, and
    /// whether it has a picture.
    pub preview_volume: i64,
    pub preview_fade_ms: i64,
    pub preview_video: bool,
    /// Medleys use only songs whose chart names the excerpt.
    pub medley_tagged: bool,
    /// Open Mic goes on by itself: the next group, its song and the end of the results.
    pub open_mic_autostart: bool,
    /// Where the song selection was left: category name and song key.
    pub last_category: String,
    pub last_song: String,
    /// The mode that was opened last on the page behind Sing and on the page
    /// behind Party, as codes that only the menus know.
    pub last_sing_mode: String,
    pub last_party_mode: String,
    /// Singing screen, song sound, song picture and microphones.
    pub singing: crate::SingingPrefs,
}

impl Settings {
    /// How late sung notes arrive through this microphone (device name and
    /// channel). One that is not known has no value of its own.
    pub fn mic_delay_of(&self, input: Option<&(String, i64)>) -> i64 {
        let own = input.and_then(|input| self.mic_delays.get(input));
        own.copied().unwrap_or(self.mic_delay_ms)
    }

    /// Give one microphone its delay. All others keep theirs.
    pub fn set_mic_delay(&mut self, input: &(String, i64), delay_ms: i64) {
        let delay_ms = delay_ms.clamp(0, MIC_DELAY_MAX_MS);
        self.mic_delays.insert(input.clone(), delay_ms);
    }

    /// The delay of a phone of this model: the measured one, or the usual one.
    pub fn phone_delay_of(&self, model: &str) -> i64 {
        let measured = self.phone_delays.get(model).copied();
        measured.unwrap_or(PHONE_DELAY_MS)
    }

    pub fn set_phone_delay(&mut self, model: &str, delay_ms: i64) {
        let delay_ms = delay_ms.clamp(0, MIC_DELAY_MAX_MS);
        self.phone_delays.insert(model.to_string(), delay_ms);
    }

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
            self.singing.song_fits.remove(old);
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
        self.singing.copy_fit(old, new);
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
            mic_delays: BTreeMap::new(),
            phone_delays: BTreeMap::new(),
            hidden_mics: BTreeSet::new(),
            mic_delay_ms: 200,
            mic_gate_db: -40,
            player_names: Vec::new(),
            player_ids: Vec::new(),
            challenge_player_names: Vec::new(),
            contest_setups: ContestSetups::default(),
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
            medley_pause: 3,
            applause_volume: APPLAUSE_VOLUME,
            challenge_modes: Vec::new(),
            party_modes: None,
            duel_share: 0,
            music_off_share: 20,
            challenge_jokers: CHALLENGE_JOKERS_MAX,
            contest_handicap: false,
            drawn_pairs: false,
            aborted_counts: false,
            points_by_score: false,
            party_player_names: Vec::new(),
            party_player_ids: Vec::new(),
            party_teams: vec![2, 2],
            party_rounds: PARTY_ROUNDS,
            canti: crate::CantiPlace::Everywhere,
            picture_offset_ms: 0,
            stage_view: crate::StageView::Full,
            sheet_mode: crate::SheetMode::Shared,
            note_size: crate::NoteSize::Normal,
            show_streaks: true,
            ask_to_leave: true,
            fullscreen: None,
            camera: String::new(),
            camera_size: crate::CameraSize::default(),
            camera_mirror: true,
            camera_auto: false,
            gamepad: true,
            pad_signs: crate::PadSigns::default(),
            pad_swapped: false,
            stick_sensitivity: 3,
            top_list: false,
            session_log: false,
            output_folder: String::new(),
            hardware_decoding: true,
            demucs: false,
            demucs_url: String::new(),
            demucs_benchmark: None,
            player_difficulties: Vec::new(),
            favourites: BTreeSet::new(),
            song_sort: crate::SongSort::default(),
            group_by: crate::GroupBy::default(),
            song_folders: Vec::new(),
            every_version: false,
            search_lyrics: true,
            shuffle: crate::ShuffleTime::default(),
            best_list: crate::BestList::default(),
            song_counter: false,
            song_difficulty: true,
            preview_volume: 100,
            preview_fade_ms: 750,
            preview_video: true,
            medley_tagged: false,
            open_mic_autostart: false,
            last_category: String::new(),
            last_song: String::new(),
            last_sing_mode: String::new(),
            last_party_mode: String::new(),
            singing: crate::SingingPrefs::default(),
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
    match read_json(&path, |data| {
        Ok(from_json(data, rsing_platform::portable::home()))
    }) {
        Ok(settings) => (settings.unwrap_or_default(), None),
        Err(report) => (Settings::default(), Some(report)),
    }
}

/// `home` is the folder of the portable game.
fn from_json(data: &serde_json::Map<String, serde_json::Value>, home: Option<&Path>) -> Settings {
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
            .take(MAX_PLAYERS)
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
    let delays = data.get("mic_delays").and_then(|v| v.as_array());
    for entry in delays.into_iter().flatten().take(MIC_DELAYS_MAX) {
        let field = |i| entry.get(i);
        let name = field(0).and_then(|v| v.as_str());
        let channel = field(1).and_then(|v| v.as_i64());
        let delay = field(2).and_then(|v| v.as_i64());
        if let (Some(name), Some(channel), Some(delay)) = (name, channel, delay) {
            settings.set_mic_delay(&(name.to_string(), channel), delay);
        }
    }
    let phones = data.get("phone_delays").and_then(|v| v.as_object());
    for (model, delay) in phones.into_iter().flatten().take(MIC_DELAYS_MAX) {
        if let Some(delay) = delay.as_i64() {
            settings.set_phone_delay(model, delay);
        }
    }
    let hidden = data.get("hidden_mics").and_then(|v| v.as_array());
    let hidden = hidden.into_iter().flatten().filter_map(|v| v.as_str());
    settings.hidden_mics = hidden.take(MIC_DELAYS_MAX).map(String::from).collect();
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
    if let Some(pause) = int_field(data, "medley_pause") {
        settings.medley_pause = pause.clamp(0, MEDLEY_PAUSE_MAX);
    }
    if let Some(volume) = int_field(data, "applause_volume") {
        settings.applause_volume = volume.clamp(0, 100);
    } else if settings.sound_volume == 0
        || data.get("medley_applause").and_then(|v| v.as_bool()) == Some(false)
    {
        // Up to version 1.1 it had a switch, and was silent without the sounds.
        settings.applause_volume = 0;
    }
    let modes = |name| {
        let codes = data.get(name)?.as_array()?.iter().take(CONTEST_MODES_MAX);
        let codes = codes.filter_map(|v| v.as_str().map(str::to_string));
        Some(codes.collect::<Vec<_>>())
    };
    settings.challenge_modes = modes("challenge_modes").unwrap_or_default();
    settings.party_modes = modes("party_modes");
    if let Some(share) = int_field(data, "duel_share") {
        settings.duel_share = share.clamp(0, 100);
    }
    if let Some(share) = int_field(data, "music_off_share") {
        settings.music_off_share = share.clamp(MUSIC_OFF_STEP, 100);
    }
    if let Some(jokers) = int_field(data, "challenge_jokers") {
        settings.challenge_jokers = jokers.clamp(0, CHALLENGE_JOKERS_MAX);
    }
    let party = PARTY_TEAMS_MAX * PARTY_TEAM_SIZE_MAX as usize;
    if let Some(names) = data.get("party_player_names").and_then(|v| v.as_array()) {
        settings.party_player_names = names
            .iter()
            .take(party)
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .collect();
    }
    if let Some(ids) = data.get("party_player_ids").and_then(|v| v.as_array()) {
        settings.party_player_ids = ids
            .iter()
            .take(party)
            .map(|v| v.as_str().map(str::to_string))
            .collect();
    }
    if let Some(teams) = data.get("party_teams").and_then(|v| v.as_array()) {
        let size = |v: &serde_json::Value| v.as_i64().unwrap_or(1).clamp(1, PARTY_TEAM_SIZE_MAX);
        let teams: Vec<_> = teams.iter().take(PARTY_TEAMS_MAX).map(size).collect();
        if teams.len() >= PARTY_TEAMS_MIN {
            settings.party_teams = teams;
        }
    }
    if let Some(rounds) = int_field(data, "party_rounds") {
        settings.party_rounds = rounds.clamp(PARTY_ROUNDS_MIN, PARTY_ROUNDS_MAX);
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
    if let Some(url) = data
        .get("demucs_url")
        .and_then(|v| v.as_str())
        .filter(|s| s.len() <= 2048)
    {
        settings.demucs_url = url.to_owned();
    }
    settings.demucs_benchmark = data.get("demucs_benchmark").and_then(|b| {
        let speed = b.get("speed")?.as_f64()?;
        let load_seconds = b.get("load_seconds")?.as_f64()?;
        (speed.is_finite() && speed > 0. && load_seconds.is_finite() && load_seconds >= 0.)
            .then_some(DemucsBenchmark {
                speed,
                load_seconds,
            })
    });
    if let Some(mode) = data.get("sheet_mode").and_then(|v| v.as_str()) {
        settings.sheet_mode = crate::SheetMode::from_code(mode);
    }
    if let Some(size) = data.get("note_size").and_then(|v| v.as_str()) {
        settings.note_size = crate::NoteSize::from_code(size);
    }
    for (key, value) in [
        ("show_streaks", &mut settings.show_streaks),
        ("ask_to_leave", &mut settings.ask_to_leave),
        ("camera_mirror", &mut settings.camera_mirror),
        ("camera_auto", &mut settings.camera_auto),
        ("gamepad", &mut settings.gamepad),
        ("pad_swapped", &mut settings.pad_swapped),
        ("top_list", &mut settings.top_list),
        ("session_log", &mut settings.session_log),
        ("hardware_decoding", &mut settings.hardware_decoding),
        ("demucs", &mut settings.demucs),
        ("contest_handicap", &mut settings.contest_handicap),
        ("drawn_pairs", &mut settings.drawn_pairs),
        ("aborted_counts", &mut settings.aborted_counts),
        ("points_by_score", &mut settings.points_by_score),
        ("every_version", &mut settings.every_version),
        ("search_lyrics", &mut settings.search_lyrics),
        ("song_counter", &mut settings.song_counter),
        ("song_difficulty", &mut settings.song_difficulty),
        ("preview_video", &mut settings.preview_video),
        ("medley_tagged", &mut settings.medley_tagged),
        ("open_mic_autostart", &mut settings.open_mic_autostart),
    ] {
        if let Some(saved) = data.get(key).and_then(|v| v.as_bool()) {
            *value = saved;
        }
    }
    settings.fullscreen = data.get("fullscreen").and_then(|v| v.as_bool());
    if let Some(name) = data.get("camera").and_then(|v| v.as_str()) {
        settings.camera = name.to_string();
    }
    if let Some(size) = data.get("camera_size").and_then(|v| v.as_str()) {
        settings.camera_size = crate::CameraSize::from_code(size);
    }
    if let Some(signs) = data.get("pad_signs").and_then(|v| v.as_str()) {
        settings.pad_signs = crate::PadSigns::from_code(signs);
    }
    if let Some(sensitivity) = int_field(data, "stick_sensitivity") {
        settings.stick_sensitivity =
            sensitivity.clamp(STICK_SENSITIVITY_MIN, STICK_SENSITIVITY_MAX);
    }
    if let Some(own) = data.get("player_difficulties").and_then(|v| v.as_array()) {
        settings.player_difficulties = own
            .iter()
            .take(MAX_PLAYERS)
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
    if let Some(by) = data.get("group_by").and_then(|v| v.as_str()) {
        settings.group_by = crate::GroupBy::from_code(by);
    }
    if let Some(folders) = data.get("song_folders").and_then(|v| v.as_array()) {
        let folders = folders.iter().filter_map(|v| v.as_str());
        let folders = folders.filter(|folder| !folder.is_empty());
        settings.song_folders = folders.map(Into::into).collect();
    }
    if let Some(time) = data.get("shuffle").and_then(|v| v.as_str()) {
        settings.shuffle = crate::ShuffleTime::from_code(time);
    }
    if let Some(list) = data.get("best_list").and_then(|v| v.as_str()) {
        settings.best_list = crate::BestList::from_code(list);
    }
    if let Some(volume) = int_field(data, "preview_volume") {
        settings.preview_volume = volume.clamp(0, 100);
    }
    if let Some(fade) = int_field(data, "preview_fade_ms") {
        settings.preview_fade_ms = fade.clamp(0, PREVIEW_FADE_MAX_MS);
    }
    if let Some(folder) = data.get("output_folder").and_then(|v| v.as_str()) {
        settings.output_folder = known_folder(folder).unwrap_or_default().to_string();
    }
    if let Some(category) = data.get("last_category").and_then(|v| v.as_str()) {
        settings.last_category = category.to_string();
    }
    if let Some(song) = data.get("last_song").and_then(|v| v.as_str()) {
        settings.last_song = song.to_string();
    }
    if let Some(mode) = data.get("last_sing_mode").and_then(|v| v.as_str()) {
        settings.last_sing_mode = mode.to_string();
    }
    if let Some(mode) = data.get("last_party_mode").and_then(|v| v.as_str()) {
        settings.last_party_mode = mode.to_string();
    }
    settings.singing = crate::SingingPrefs::from_json(data);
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
    if let Some(setups) = data.get("contest_setups") {
        settings.contest_setups = ContestSetups::read(setups);
    } else if data.keys().any(|key| {
        key.starts_with("challenge_") || key.starts_with("party_") || key == "contest_handicap"
    }) {
        settings.contest_setups = ContestSetups::from_legacy(&settings);
    }
    if let Some(home) = home {
        find_folders(&mut settings, data, home);
    }
    settings
}

/// The portable game remembers how to get to the folders from its own one, because
/// the disk can have another letter or name on the next computer.
fn save_ways(settings: &Settings, data: &mut serde_json::Value, home: &Path) {
    let way = |folder: &String| rsing_platform::portable::way_to(Path::new(folder), home);
    let ways: Vec<_> = settings.song_folders.iter().map(way).collect();
    data["song_folder_ways"] = serde_json::json!(ways);
    let output = Path::new(&settings.output_folder);
    if output.is_absolute() {
        data["output_folder_way"] = serde_json::json!(way(&settings.output_folder));
    }
}

fn find_folders(
    settings: &mut Settings,
    data: &serde_json::Map<String, serde_json::Value>,
    home: &Path,
) {
    let ways = data.get("song_folder_ways").and_then(|v| v.as_array());
    let ways = ways.filter(|ways| ways.len() == settings.song_folders.len());
    for (folder, way) in settings
        .song_folders
        .iter_mut()
        .zip(ways.into_iter().flatten())
    {
        if let Some(way) = way.as_str() {
            *folder = rsing_platform::portable::found_at(folder, way, home);
        }
    }
    if let Some(way) = data.get("output_folder_way").and_then(|v| v.as_str()) {
        let output = &mut settings.output_folder;
        *output = rsing_platform::portable::found_at(output, way, home);
    }
}

/// The language in a settings file, which is only read.
pub fn language_in(path: &Path) -> Option<crate::Language> {
    let data: serde_json::Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    data["language"].as_str().map(crate::Language::from_code)
}

/// A choice of the settings page or an absolute path. A relative one would lead
/// to another place with every start.
fn known_folder(folder: &str) -> Option<&str> {
    use rsing_platform::folders::{DESKTOP, DOCUMENTS, PICTURES};
    let choice = [PICTURES, DESKTOP, DOCUMENTS].contains(&folder);
    (choice || Path::new(folder).is_absolute()).then_some(folder)
}

/// A tolerant integer: floats and numeric strings are accepted, anything else
/// (bools, objects, non-numeric strings) yields None and the default survives.
pub(crate) fn int_field(
    data: &serde_json::Map<String, serde_json::Value>,
    key: &str,
) -> Option<i64> {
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
    let mut data = serde_json::json!({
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
        "mic_delays": settings
            .mic_delays
            .iter()
            .map(|((name, channel), delay)| serde_json::json!([name, channel, delay]))
            .collect::<Vec<_>>(),
        "mic_delay_ms": settings.mic_delay_ms,
        "phone_delays": settings.phone_delays,
        "hidden_mics": settings.hidden_mics,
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
        "medley_pause": settings.medley_pause,
        "applause_volume": settings.applause_volume,
        // For version 1.1, if somebody goes back to it.
        "medley_applause": settings.applause_volume > 0,
        "canti": settings.canti.code(),
        "picture_offset_ms": settings.picture_offset_ms,
        "stage_view": settings.stage_view.code(),
        "sheet_mode": settings.sheet_mode.code(),
        "note_size": settings.note_size.code(),
        "show_streaks": settings.show_streaks,
        "ask_to_leave": settings.ask_to_leave,
        "fullscreen": settings.fullscreen,
        "camera": settings.camera,
        "camera_size": settings.camera_size.code(),
        "camera_mirror": settings.camera_mirror,
        "camera_auto": settings.camera_auto,
        "gamepad": settings.gamepad,
        "pad_signs": settings.pad_signs.code(),
        "pad_swapped": settings.pad_swapped,
        "stick_sensitivity": settings.stick_sensitivity,
        "top_list": settings.top_list,
        "session_log": settings.session_log,
        "output_folder": settings.output_folder,
        "hardware_decoding": settings.hardware_decoding,
        "demucs": settings.demucs,
        "demucs_url": settings.demucs_url,
        "demucs_benchmark": settings.demucs_benchmark.map(|b| serde_json::json!({
            "speed": b.speed, "load_seconds": b.load_seconds
        })),
        "player_difficulties": settings.player_difficulties,
        "favourites": settings.favourites,
        "song_sort": settings.song_sort.code(),
        "group_by": settings.group_by.code(),
        "song_folders": settings.song_folders,
        "every_version": settings.every_version,
        "search_lyrics": settings.search_lyrics,
        "shuffle": settings.shuffle.code(),
        "best_list": settings.best_list.code(),
        "song_counter": settings.song_counter,
        "song_difficulty": settings.song_difficulty,
        "preview_volume": settings.preview_volume,
        "preview_fade_ms": settings.preview_fade_ms,
        "preview_video": settings.preview_video,
        "medley_tagged": settings.medley_tagged,
        "open_mic_autostart": settings.open_mic_autostart,
        "last_category": settings.last_category,
        "last_song": settings.last_song,
        "appearance_version": 1,
    });
    if let Some(data) = data.as_object_mut() {
        settings.singing.write_json(data);
    }
    save_contest(settings, &mut data);
    if let Some(home) = rsing_platform::portable::home() {
        save_ways(settings, &mut data, home);
    }
    // serde_json's Map is a BTreeMap, so the keys are sorted.
    let text = serde_json::to_string_pretty(&data).expect("serializable");
    replace(&path, text.as_bytes())
}

/// The choices of Challenge and Teams, and which mode was opened last. One macro
/// call with all settings would be too deep for the compiler.
fn save_contest(settings: &Settings, data: &mut serde_json::Value) {
    let contest = serde_json::json!({
        "contest_setups": settings.contest_setups,
        "challenge_modes": settings.challenge_modes,
        "party_modes": settings.party_modes,
        "duel_share": settings.duel_share,
        "music_off_share": settings.music_off_share,
        "challenge_jokers": settings.challenge_jokers,
        "contest_handicap": settings.contest_handicap,
        "drawn_pairs": settings.drawn_pairs,
        "aborted_counts": settings.aborted_counts,
        "points_by_score": settings.points_by_score,
        "party_player_names": settings.party_player_names,
        "party_player_ids": settings.party_player_ids,
        "party_teams": settings.party_teams,
        "party_rounds": settings.party_rounds,
        "last_sing_mode": settings.last_sing_mode,
        "last_party_mode": settings.last_party_mode,
    });
    if let (Some(data), serde_json::Value::Object(contest)) = (data.as_object_mut(), contest) {
        data.extend(contest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_contest_settings_are_copied_once_and_survive_new_preferences() {
        let json = serde_json::json!({
            "challenge_player_names": ["Kim", "Robin"],
            "challenge_modes": ["blind"], "challenge_jokers": 3,
            "party_player_names": ["Alex", "Sam", "Jules"],
            "party_player_ids": ["one", null, "three"],
            "party_teams": [1, 2], "party_rounds": 8, "party_modes": [],
            "contest_handicap": true, "difficulty": "hard"
        });
        let mut settings = from_json(json.as_object().unwrap(), None);
        let setups = &mut settings.contest_setups;
        assert_eq!(setups.names, ["Alex", "Sam", "Jules"]);
        assert_eq!(setups.ids, settings.party_player_ids);
        assert_eq!(setups.teams, [1, 2]);
        assert_eq!(setups.kinds["teams"].rounds, Some(8));
        assert!(setups.kinds["teams"].team_names.is_empty());
        assert_eq!(setups.kinds["teams"].modes.as_ref().unwrap().len(), 0);
        assert_eq!(setups.kinds["single"].jokers, Some(3));
        assert_eq!(setups.kinds["single"].handicap, Some(true));
        assert_eq!(setups.kinds["single"].difficulty.as_deref(), Some("hard"));
        setups.names[0] = "Taylor".into();
        setups.edit(crate::ContestKind::Single, |setup| setup.jokers = Some(2));
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("settings.json");
        save_settings(&settings, Some(&path)).unwrap();
        let after = load_settings(Some(&path));
        assert_eq!(after.contest_setups, settings.contest_setups);
        assert_eq!(after.challenge_jokers, 3);
        assert_eq!(after.challenge_player_names, ["Kim", "Robin"]);
        assert_eq!(after.party_player_names, ["Alex", "Sam", "Jules"]);
        let only = serde_json::json!({"challenge_player_names":["Kim", "Robin"]});
        let one = from_json(only.as_object().unwrap(), None);
        assert_eq!(one.contest_setups.names, ["Kim", "Robin"]);
    }

    #[test]
    fn teams_keep_thirty_profiles_while_each_mode_keeps_its_own_limit() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("settings.json");
        let mut settings = Settings::default();
        let saved = &mut settings.contest_setups;
        saved.names = (1..=30).map(|p| format!("Player {p}")).collect();
        saved.ids = (1..=30).map(|p| Some(format!("id{p}"))).collect();
        saved.teams = vec![10; 3];
        saved.edit(crate::ContestKind::Teams, |s| s.teams = vec![10; 3]);
        save_settings(&settings, Some(&path)).unwrap();
        let after = load_settings(Some(&path));
        assert_eq!(after.contest_setups, settings.contest_setups);
        let invalid = serde_json::json!({
            "names": vec!["Guest"; 33],
            "teams": [10, 10, 11],
            "kinds": {"league": {"teams": [10, 10, 5]}}
        });
        let read = ContestSetups::read(&invalid);
        assert_eq!(read.names.len(), 32);
        assert_eq!(read.ids.len(), 32);
        assert!(read.teams.is_empty());
        assert!(read.kinds["league"].teams.is_empty());
    }

    #[test]
    fn a_full_group_tournament_keeps_all_names_and_profile_ids() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("settings.json");
        let mut settings = Settings::default();
        let saved = &mut settings.contest_setups;
        saved.names = (1..=32).map(|p| format!("Player {p}")).collect();
        saved.ids = (1..=32).map(|p| Some(format!("id{p}"))).collect();
        saved.edit(crate::ContestKind::Tournament, |s| {
            s.groups = true;
            s.teams = vec![1; 32];
            s.singers = Some(6);
        });
        save_settings(&settings, Some(&path)).unwrap();
        let after = load_settings(Some(&path));
        assert_eq!(after.contest_setups, settings.contest_setups);
    }

    #[test]
    fn contests_remember_one_roster_and_separate_rules() {
        let home = tempfile::tempdir().unwrap();
        let path = home.path().join("settings.json");
        let mut settings = Settings::default();
        settings.contest_setups.names = (1..=24).map(|p| format!("Person {p}")).collect();
        settings.contest_setups.ids = vec![None; 24];
        settings.contest_setups.teams = vec![3; 8];
        for (i, kind) in crate::ContestKind::ALL.into_iter().enumerate() {
            let setup = ContestSetup {
                team_names: kind
                    .limits()
                    .teams
                    .map_or_else(Vec::new, |_| vec![String::new(), format!("Voices {i}")]),
                rounds: Some(i + 1),
                singers: Some(2),
                choose_singers: i % 2 == 0,
                ..Default::default()
            };
            settings
                .contest_setups
                .kinds
                .insert(kind.code().into(), setup);
        }
        save_settings(&settings, Some(&path)).unwrap();
        assert_eq!(
            settings.contest_setups,
            load_settings(Some(&path)).contest_setups
        );
        let invalid = serde_json::json!({"teams":[1,usize::MAX],"names":["Kim"],"kinds":{"single":{"teams":[0]},"unknown":{}}});
        let read = ContestSetups::read(&invalid);
        assert!(read.teams.is_empty());
        assert_eq!(read.ids, vec![None]);
        assert_eq!(read.kinds.len(), 1);
        assert!(read.kinds["single"].teams.is_empty());
    }
    #[test]
    fn the_portable_game_finds_its_folders_on_a_disk_with_another_name() {
        let disks = tempfile::tempdir().unwrap();
        // With the separators of the system, as the game writes them.
        let at = |place: &str| {
            let place: PathBuf = disks.path().join(place).components().collect();
            place.to_str().unwrap().to_string()
        };
        let settings = |disk: &str| Settings {
            song_folders: vec![at(&format!("{disk}/Songs")), at("gone")],
            output_folder: at(&format!("{disk}/Party")),
            ..Default::default()
        };
        let old = settings("E");
        let mut data = serde_json::json!({
            "song_folders": old.song_folders, "output_folder": old.output_folder,
        });
        save_ways(&old, &mut data, &disks.path().join("E/Dracanto"));
        let data = data.as_object().unwrap();
        for folder in ["F/Dracanto", "F/Songs", "F/Party"] {
            std::fs::create_dir_all(at(folder)).unwrap();
        }
        assert_eq!(from_json(data, None).song_folders, old.song_folders);
        let found = from_json(data, Some(&disks.path().join("F/Dracanto")));
        assert_eq!(found.song_folders, settings("F").song_folders);
        assert_eq!(found.output_folder, settings("F").output_folder);
    }

    #[test]
    fn a_damaged_file_has_no_language() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        assert_eq!(language_in(&file), None);
        std::fs::write(&file, "{").unwrap();
        assert_eq!(language_in(&file), None);
        assert!(file.exists());
        std::fs::write(&file, r#"{"language": "de"}"#).unwrap();
        assert_eq!(language_in(&file), Some(crate::Language::German));
    }
    #[test]
    fn demucs_is_opt_in_and_remembers_a_mirror() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        std::fs::write(&path, "{}").unwrap();
        let mut settings = load_settings(Some(&path));
        assert!(!settings.demucs && settings.demucs_url.is_empty());
        assert_eq!(settings.demucs_benchmark, None);
        settings.demucs_benchmark = Some(DemucsBenchmark {
            speed: 1.75,
            load_seconds: 0.35,
        });
        settings.demucs = true;
        settings.demucs_url = "https://mirror.example.org/model".into();
        save_settings(&settings, Some(&path)).unwrap();
        let after = load_settings(Some(&path));
        assert!(after.demucs);
        assert_eq!(after.demucs_url, settings.demucs_url);
        assert_eq!(after.demucs_benchmark, settings.demucs_benchmark);
        std::fs::write(
            &path,
            r#"{"demucs_benchmark":{"speed":-1,"load_seconds":1}}"#,
        )
        .unwrap();
        assert_eq!(load_settings(Some(&path)).demucs_benchmark, None);
    }
}
