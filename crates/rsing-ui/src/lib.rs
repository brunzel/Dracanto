//! Screens and game state machine (player select -> song select ->
//! countdown -> gameplay -> results). Timing/scoring logic is pure and
//! headless-testable; rendering targets `rsing-render` draw lists.

/// Name of the game. Crates, settings and saved results use the name `rsing` instead.
pub const GAME_NAME: &str = "Dracanto";
/// Version of the game as players see it.
pub const VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

pub mod backdrop;
pub mod background;
pub mod board_screen;
pub mod challenge;
pub mod challenge_screen;
pub mod chart_check;
pub mod collage;
pub mod contest;
pub mod contest_screen;
pub mod converter;
pub mod count_in;
pub mod difficulty;
pub mod editor;
pub mod equalizer;
pub mod erase_panel;
pub mod feedback;
pub mod file_browser;
pub mod gameplay;
pub mod help;
mod ink_blots;
pub mod inks;
pub mod karaoke;
pub mod list_panel;
pub mod lyric_look;
pub mod lyrics;
pub mod medley_queue;
pub mod menu;
pub mod mic_test;
pub mod mode_cards;
pub mod navigation;
pub mod notice;
pub mod open_mic;
pub mod pad;
pub mod party;
pub mod party_screen;
pub mod pause;
pub mod people;
pub mod performance;
pub mod playlist_panel;
pub mod pointer;
pub mod preview;
pub mod profile_picker;
pub mod profile_target;
pub mod ranking;
pub mod results;
mod rng;
pub mod rules;
pub mod rules_screen;
pub mod run_up;
pub mod saved_page;
pub mod screen_keyboard;
pub mod screens;
pub mod scroll_bar;
pub mod setting_list;
pub mod settings_page;
pub mod shapes;
pub mod sheet;
pub mod show;
pub mod shuffle;
pub mod silence;
pub mod singing;
pub mod song_list;
pub mod song_menu;
pub mod song_model;
pub mod song_reports;
pub mod stage_extras;
pub mod star_effects;
pub mod starlight;
pub mod state;
pub mod trim;
pub mod ultrastar_panel;
pub mod voices;

pub use background::{advance_bubble, resolve_collisions, BackgroundLayers, Bubble};
pub use collage::{CollageAction, CollageModel, CollageSlot};
pub use equalizer::{compute_bands, EqualizerBars};
pub use gameplay::{note_spans, playback_range, GameplayEngine, Skip, MIC_DELAY_MS};
pub use lyrics::{build_line_lyric, current_line_index, entry_cue};
pub use menu::{
    main_menu, ConfirmChoice, Entry, MenuList, SplashState, SPLASH_DURATION_MS, SPLASH_FADE_MS,
};
pub use mic_test::{cents_bucket, MicField, PitchTestState};
pub use preview::{compute_preview_window, PreviewRequests, PreviewTimeline};
pub use profile_target::ProfileTarget;
pub use screens::{
    carousel_items, carousel_metrics, carousel_wraps, category_window, duet_average,
    ease_out_cubic, is_contest, measured_category_window, new_records, result_winners,
    shared_record, star_count, verdict, CarouselItem, CarouselState, PlayerSelectState, ResultRow,
    CAROUSEL_MOVE_TAU_MS, CAROUSEL_RANDOM_TAU_MS, MAX_PLAYERS, STAR_POINTS,
};
pub use settings_page::SettingsPage;
pub use sheet::viewport_scale;
pub use song_list::{Group, HeldBrowse, ListContext, SongSelectState};
pub use state::{AppState, Game, PlayerSetup, Session};
pub use voices::{duet_sign, listed_part_name, part_name, usual_part, voice_index, SongVoice};

pub mod i18n;

pub mod stats;

pub mod model_test;

pub mod mascot;

pub mod carousel_motion;
pub mod countdown_motion;
pub mod demucs_panel;
pub mod motion;
pub mod results_motion;
pub mod stage;
pub mod stage_layout;
