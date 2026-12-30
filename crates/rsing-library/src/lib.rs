//! Recursive song folder scanning, in-memory song index and lyric search,
//! settings persistence, the local singing statistics, and the files of the song
//! editor.

// All settings are written by one `json!`.
#![recursion_limit = "512"]

pub mod chart_files;
pub mod check;
mod contest_kind;
pub mod facts;
mod files;
pub mod folders;
mod new_places;
pub mod playlists;
pub mod saved_contests;
pub mod saved_evening;
pub mod saved_states;
pub mod scanner;
pub mod search;
pub mod settings;
pub mod shortcuts;
pub mod song_files;
pub mod timed_lyrics;

pub use chart_files::{
    backup_of, continue_recovery, drop_recovery, find_recovery, open_chart, overwrite_chart,
    save_chart, try_saving, write_recovery, ChartFile, Recovery, SaveError, Saved, Stamp,
};
pub use contest_kind::{ContestKind, Limits};
pub use facts::SongFacts;
pub use files::real_path;
pub use new_places::NewPlaces;
pub use playlists::{playlist_songs, Playlist, Playlists};
pub use scanner::{
    chosen_of_its_kind, read_new_song, read_song_entry, resolve_name, scan_folders, scan_library,
    version_name, Library, SkipReason, SkippedSong, SongIndexEntry, UNCATEGORIZED,
};
pub use settings::{
    language_in, load_settings, load_settings_reported, save_settings, Settings, BACKGROUND_MODES,
    COLLAGE_COUNT_MAX, COLLAGE_TENURE_MAX, COLLAGE_TENURE_MIN, COLLAGE_TENURE_STEP,
    DEFAULT_DIFFICULTY, DEFAULT_THEME, DIFFICULTIES, MEDLEY_LEAD_MAX, MEDLEY_LEAD_MIN,
    MEDLEY_PAUSE_MAX, MIC_DELAY_MAX_MS, MIC_DELAY_STEP_MS, MIC_GATE_MAX_DB, MIC_GATE_MIN_DB,
    MIC_GATE_STEP_DB, PICTURE_OFFSET_MAX_MS, PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_STEP_MS,
};
pub use shortcuts::{load_shortcuts, save_shortcuts, Shortcuts};
pub use song_files::SongFiles;

pub mod language;
pub use language::{Language, PERSISTED_LANGUAGE_CODES};

pub mod stats;

pub mod motion;
pub use motion::MotionMode;

pub mod preferences;
pub use preferences::{
    BestList, CameraSize, CantiPlace, GroupBy, NoteSize, PadSigns, SheetMode, ShuffleTime,
    SongSort, StageView,
};

pub mod singing_prefs;
pub use singing_prefs::{
    Clicks, ExtraDisplay, LinePraise, LyricEffect, NoteNames, SingScreen, SingingPrefs, VideoFit,
    VideoShow, MIC_GAIN_MAX_DB, MIC_GAIN_STEP_DB, SONG_VOLUME_STEP, TRIM_MAX_S, TRIM_MIN_S,
};
