//! Screens and game state machine (player select -> song select ->
//! countdown -> gameplay -> results). Timing/scoring logic is pure and
//! headless-testable; rendering targets `rsing-render` draw lists.

/// Name of the game. Crates, settings and saved results use the name `rsing` instead.
pub const GAME_NAME: &str = "Dracanto";

pub mod backdrop;
pub mod background;
pub mod challenge;
pub mod challenge_screen;
pub mod collage;
pub mod count_in;
pub mod difficulty;
pub mod editor;
pub mod equalizer;
pub mod feedback;
pub mod gameplay;
pub mod lyrics;
pub mod menu;
pub mod mic_test;
pub mod navigation;
pub mod pause;
pub mod performance;
pub mod pointer;
pub mod preview;
pub mod results;
mod rng;
pub mod run_up;
pub mod screens;
pub mod shapes;
pub mod sheet;
pub mod show;
pub mod singing;
pub mod song_list;
pub mod song_model;
pub mod starlight;
pub mod state;
pub mod voices;

pub use background::{advance_bubble, resolve_collisions, BackgroundLayers, Bubble};
pub use collage::{CollageAction, CollageModel, CollageSlot};
pub use equalizer::{compute_bands, EqualizerBars};
pub use gameplay::{note_spans, playback_range, GameplayEngine, Skip, MIC_DELAY_MS};
pub use lyrics::{build_line_lyric, current_line_index, entry_cue};
pub use menu::{
    main_menu, ConfirmChoice, MenuList, SettingsMenu, SplashState, SPLASH_DURATION_MS,
    SPLASH_FADE_MS,
};
pub use mic_test::{cents_bucket, MicField, PitchTestState};
pub use preview::{compute_preview_window, PreviewRequests, PreviewTimeline};
pub use screens::{
    carousel_items, carousel_metrics, carousel_wraps, category_window, duet_average,
    ease_out_cubic, is_contest, new_records, result_winners, shared_record, star_count, verdict,
    CarouselItem, CarouselState, PlayerSelectState, ResultRow, CAROUSEL_MOVE_TAU_MS,
    CAROUSEL_RANDOM_TAU_MS, MAX_PLAYERS, STAR_POINTS,
};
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
pub mod motion;
pub mod results_motion;
pub mod stage;
pub mod stage_layout;
