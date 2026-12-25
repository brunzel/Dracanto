//! Recursive song folder scanning, in-memory song index and lyric search,
//! settings persistence, and the local singing statistics.

pub mod facts;
pub mod scanner;
pub mod search;
pub mod settings;
pub mod timed_lyrics;

pub use facts::SongFacts;
pub use scanner::{
    read_song_entry, resolve_name, scan_library, Library, SongIndexEntry, UNCATEGORIZED,
};
pub use settings::{
    load_settings, load_settings_reported, save_settings, Settings, BACKGROUND_MODES,
    COLLAGE_COUNT_MAX, COLLAGE_TENURE_MAX, COLLAGE_TENURE_MIN, COLLAGE_TENURE_STEP,
    DEFAULT_DIFFICULTY, DEFAULT_THEME, DIFFICULTIES, MIC_DELAY_MAX_MS, MIC_DELAY_STEP_MS,
    MIC_GATE_MAX_DB, MIC_GATE_MIN_DB, MIC_GATE_STEP_DB, PICTURE_OFFSET_MAX_MS,
    PICTURE_OFFSET_MIN_MS, PICTURE_OFFSET_STEP_MS,
};

pub mod language;
pub use language::{Language, PERSISTED_LANGUAGE_CODES};

pub mod stats;

pub mod motion;
pub use motion::MotionMode;

pub mod preferences;
pub use preferences::{SongSort, StageView};
