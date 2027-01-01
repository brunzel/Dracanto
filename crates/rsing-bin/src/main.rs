//! Dracanto executable: the window, the game loop and everything that is live,
//! like audio, video, microphones and worker threads.
//!
//! Splash -> main menu -> player select -> song select -> countdown ->
//! gameplay (audio + video + mic pitch + live score) -> results. The song
//! library is a folder of the command line, `RSING_SONGS`, `~/Music/Dracanto` for the
//! macOS app bundle, `./Songs`, or `Songs` beside the executable, in this order.

// A release starts without a console window; `Dracanto.exe 2> log.txt` still
// writes the messages to a file.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod accompaniment;
#[cfg(test)]
mod app_icon;
mod board_screen;
mod camera;
mod challenge;
mod collage;
mod command_line;
mod contest_break;
mod contest_record;
mod covers;
mod delay_test;
#[cfg(test)]
mod duet_rounds;
mod editor;
#[cfg(test)]
mod editor_scenes;
mod entries;
#[cfg(test)]
mod flow_scenes;
mod frame_pacing;
mod frame_stats;
mod gamepad;
mod help;
mod jukebox;
mod karaoke;
#[cfg(test)]
mod karaoke_scenes;
mod kept_evening;
mod marked;
mod medley;
mod microphones;
mod model_test;
#[cfg(test)]
mod motion_scenes;
mod mouse;
mod open_mic;
mod panels;
mod party;
mod pause_screen;
mod phones;
mod player_setup;
mod preview;
#[cfg(test)]
mod promo_film;
mod read_again;
mod results;
mod results_pages;
mod saved_page;
mod saved_states;
mod settings_page;
#[cfg(test)]
mod sing_scenes;
mod song_audio;
mod song_flow;
mod song_pictures;
#[cfg(test)]
mod song_scenes;
mod song_select;
mod song_settings;
mod song_start;
#[cfg(test)]
mod song_trim_tests;
mod song_video;
mod sounds;
mod stage_settings;
mod stats;
mod tools;
mod ui_motion;
mod voice_recording;
mod whole_frame;

use rsing_render::Rect;
use rsing_ui::mode_cards::CardPage;
use rsing_ui::pad;
use rsing_ui::pointer::{Action, Command, HitRegion};

use rsing_ui::i18n::{message, numbered, tr};
use std::hash::BuildHasher;
use std::path::PathBuf;
use std::sync::Arc;

use rsing_audio::{AudioPlayer, SongClock};
use rsing_render::{
    create_gpu, Color, DrawList, FontSpec, Gpu, Renderer, Target, TextRenderer, ACCENT, ACCENT2,
    ACCENT_HOT, BG, PANEL_BORDER, PLAYER_COLORS, SCRIM,
};
use rsing_ui::trim::Range;
use rsing_ui::{AppState, Entry, Game};
use rsing_video::VideoRenderer;
use winit::application::ApplicationHandler;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, KeyCode, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

fn library_root() -> PathBuf {
    let given = command_line::options().folders.first();
    library_root_from(
        given.map(|folder| folder.clone().into_os_string()),
        std::env::var_os("RSING_SONGS"),
        rsing_platform::portable::songs().or_else(bundle_library),
        std::env::current_exe().ok(),
    )
}

/// A Finder-launched macOS app starts in `/`, so `./Songs` is meaningless.
/// Inside `Dracanto.app` the default library is `~/Music/Dracanto`.
fn bundle_library() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    if !exe.parent()?.ends_with("Contents/MacOS") {
        return None;
    }
    let dir = PathBuf::from(std::env::var_os("HOME")?)
        .join("Music")
        .join("Dracanto");
    // Create it so players can find where to put their songs.
    let _ = std::fs::create_dir_all(&dir);
    Some(dir)
}

fn library_root_from(
    positional: Option<std::ffi::OsString>,
    environment: Option<std::ffi::OsString>,
    bundle: Option<PathBuf>,
    executable: Option<PathBuf>,
) -> PathBuf {
    let local = PathBuf::from("Songs");
    positional
        .or(environment)
        .map(PathBuf::from)
        .or(bundle)
        .or_else(|| local.is_dir().then(|| local.clone()))
        // A file manager may start the program in any folder.
        .or_else(|| Some(executable?.with_file_name("Songs")).filter(|songs| songs.is_dir()))
        .unwrap_or(local)
}

/// The built-in themes and those of the player.
fn theme_catalog() -> rsing_render::ThemeCatalog {
    rsing_render::ThemeCatalog::from_first_dir(&rsing_platform::config::theme_dirs())
}

/// Tell the player why the game cannot start or go on.
fn stop_with_error(reason: &str) -> ! {
    rsing_platform::alert::show(rsing_ui::GAME_NAME, reason);
    std::process::exit(1);
}

/// Without a console a crash would close the window without a word.
fn report_crashes() {
    let main_thread = std::thread::current().id();
    let print = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        print(panic);
        if std::thread::current().id() == main_thread {
            rsing_platform::alert::show(
                rsing_ui::GAME_NAME,
                &format!("Dracanto has to close because of an error.\n\n{panic}"),
            );
        }
    }));
}

/// The slowest microphone, with the wait for pitches from a network.
const LATEST_PITCH_MS: f64 =
    rsing_library::MIC_DELAY_MAX_MS as f64 + rsing_ui::gameplay::LATE_PITCH_MS;
const NO_GRAPHICS: &str =
    "Dracanto needs a graphics driver with Metal, Direct3D 12, Vulkan or OpenGL. \
     Install the current driver of your graphics card and start the game again.";

/// Sizes the surface to the window, also after the system has discarded it.
fn configure_surface(
    surface: &wgpu::Surface,
    device: &wgpu::Device,
    frames: &whole_frame::WholeFrames,
    format: wgpu::TextureFormat,
    alpha_mode: wgpu::CompositeAlphaMode,
    size: winit::dpi::PhysicalSize<u32>,
) {
    surface.configure(device, &frames.window_setup(format, alpha_mode, size));
}

/// What a frame is drawn on.
enum Canvas {
    /// The next image of the window, and the sheet that takes the frame until it is done.
    Window(wgpu::SurfaceTexture, whole_frame::Sheet),
    /// A picture of the screen, and who takes it when it is drawn.
    Picture(wgpu::Texture, std::sync::mpsc::Sender<wgpu::Texture>),
    #[cfg(test)]
    Film(wgpu::Texture),
}

impl Canvas {
    /// Waits for the next picture of the window. Without a window, or while the
    /// system has none to give, there is nothing to draw on.
    fn next(
        window: Option<(&Window, &wgpu::Surface)>,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        frames: &mut whole_frame::WholeFrames,
        stats: &mut frame_stats::FrameStats,
    ) -> Option<Self> {
        #[cfg(test)]
        if let Some(texture) = promo_film::canvas() {
            return Some(Canvas::Film(texture));
        }
        let (window, surface) = window?;
        let started = std::time::Instant::now();
        match surface.get_current_texture() {
            Ok(frame) => {
                stats.acquired(started.elapsed());
                let sheet = frames.sheet(device, &frame.texture);
                Some(Canvas::Window(frame, sheet))
            }
            Err(error) => {
                stats.acquire_failed(started.elapsed(), &error);
                if matches!(
                    error,
                    wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated
                ) {
                    let alpha = wgpu::CompositeAlphaMode::Auto;
                    configure_surface(surface, device, frames, format, alpha, window.inner_size());
                }
                None
            }
        }
    }

    fn texture(&self) -> &wgpu::Texture {
        match self {
            Canvas::Window(_, sheet) => sheet.texture(),
            Canvas::Picture(texture, _) => texture,
            #[cfg(test)]
            Canvas::Film(texture) => texture,
        }
    }

    fn present(self, gpu: &Gpu) {
        match self {
            Canvas::Window(frame, sheet) => {
                sheet.hand_over(gpu, &frame.texture);
                frame.present();
            }
            Canvas::Picture(texture, done) => {
                let _ = done.send(texture);
            }
            #[cfg(test)]
            Canvas::Film(_) => {}
        }
    }
}

fn theme_screen(state: AppState) -> &'static str {
    match state {
        AppState::Splash => "splash",
        AppState::MainMenu
        | AppState::SingMenu
        | AppState::PartyMenu
        | AppState::SavedGame
        | AppState::Medley
        | AppState::ConfirmQuit
        | AppState::ConfirmCopy => "main_menu",
        AppState::Stats => "stats",
        AppState::Profiles | AppState::ContestBreak => "player_select",
        AppState::Settings | AppState::ConfirmCanti | AppState::ConfirmReset => "settings",
        AppState::PitchTest => "pitch_test",
        AppState::ModelTest => "settings",
        AppState::PlayerSelect => "player_select",
        AppState::SongSelect => "song_select",
        AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit => "gameplay",
        AppState::Results => "results",
        AppState::Editor | AppState::ConfirmEditor | AppState::Converter | AppState::ChartCheck => {
            "editor"
        }
        AppState::ChallengeSetup | AppState::Party | AppState::OpenMic => "player_select",
        AppState::ChallengeRound => "song_select",
        AppState::ChallengeTable | AppState::ConfirmChallengeExit | AppState::ConfirmPartyExit => {
            "results"
        }
    }
}

fn collage_visible(state: AppState, contest_song_selected: bool) -> bool {
    matches!(
        state,
        AppState::MainMenu
            | AppState::SingMenu
            | AppState::PartyMenu
            | AppState::SavedGame
            | AppState::Settings
            | AppState::ConfirmCanti
            | AppState::ConfirmReset
            | AppState::PlayerSelect
            | AppState::ConfirmQuit
            | AppState::ConfirmCopy
            | AppState::ChallengeSetup
            | AppState::OpenMic
    ) || (matches!(
        state,
        AppState::ChallengeRound | AppState::ChallengeTable | AppState::Party
    ) && !contest_song_selected)
}

/// Per-gameplay media + engine state (created on countdown end).
struct GameplaySession {
    /// The whole chart: its range, its records and its fingerprint belong to
    /// all voices together.
    song: rsing_format::Song,
    /// The voices of the song, for the points, notes and lyrics of its singers.
    /// The engine knows who sings which one.
    voices: Vec<rsing_ui::SongVoice>,
    engine: rsing_ui::GameplayEngine,
    audio: AudioPlayer,
    video: Option<song_video::Slot>,
    mic: rsing_platform::mic::MicCapture,
    num_players: usize,
    names: Vec<String>,
    recording: Option<stats::Recording>,
    show: rsing_ui::show::Show,
    audio_duration_ms: Option<f64>,
    /// True once the audio stream actually started (drives the clock).
    audio_started: bool,
    /// User-controlled singscreen pause. This is separate from the temporary
    /// audio pause while the leave-song confirmation is open.
    paused: bool,
    playback: Playback,
}

/// Which part of the song is played, and the video that goes with it.
#[derive(Default)]
struct Playback {
    echo_inputs: Vec<Option<(String, i64)>>,
    start_ms: f64,
    /// `#END`; without it the song ends with its audio.
    end_ms: Option<f64>,
    /// The song fades out at its end, and comes in behind the place where it was cut.
    fades_out: bool,
    came_in_ms: Option<f64>,
    /// It is quieter than the settings say.
    faded: bool,
    /// The singers skipped the outro.
    outro_skipped: bool,
    /// Intros and breaks can be skipped; a medley excerpt has none.
    skippable: bool,
    /// A single song can be started again from the pause menu.
    restartable: bool,
    /// The video of the song, whether the players want to see it or not.
    video_file: Option<PathBuf>,
    /// The same while it is shown.
    video_path: Option<PathBuf>,
    video_gap_ms: f64,
    picture: song_video::Picture,
    /// Decode the start of the run-up while the pause still shows the last frame.
    resume_video: bool,
    /// Exact audio position at the last pause, independent of input latency.
    paused_at_ms: Option<f64>,
    /// Where singing begins after the lead-in of a medley excerpt, or goes on
    /// after the run-up that follows a pause.
    continues_at_ms: Option<f64>,
    /// Only karaoke can wait for its opening words before the song starts.
    karaoke_wait_ms: Option<f64>,
    /// The lead-in of a medley excerpt, until somebody pauses: its title is shown, and
    /// a number counts to the first note.
    lead_in: bool,
    /// The microphone delay was changed during the song, so its samples do not
    /// tell anything about the new value.
    delay_changed: bool,
}

impl GameplaySession {
    /// The voice that a player sings.
    fn voice(&self, player: usize) -> &rsing_ui::SongVoice {
        &self.voices[self.engine.voice_of()[player]]
    }

    /// What everybody has sung, one row per player.
    fn result_rows(&self) -> Vec<rsing_ui::ResultRow> {
        let results = self.engine.results(&self.voices);
        let row = |(player, result)| {
            let name = self.names.get(player).cloned();
            let name = name.unwrap_or_else(|| numbered("Player {n}", player + 1));
            self.result_row(player, name, result)
        };
        results.iter().enumerate().map(row).collect()
    }

    fn result_row(
        &self,
        player: usize,
        name: String,
        result: &rsing_scoring::PlayerResult<'_>,
    ) -> rsing_ui::ResultRow {
        let mut row = rsing_ui::ResultRow::new(name, &self.voice(player).song, result);
        row.mic_failed = self.engine.uncounted[player];
        row.mic_muted = self.engine.mics[player] == rsing_platform::mic::MicState::Muted;
        row.difficulty = self.engine.difficulties().get(player).copied();
        row.part = self.engine.part(player);
        row.together = self.engine.together();
        row.old_title = self.show.options().old_titles;
        if let Some(part) = row.part {
            row.part_name = rsing_ui::part_name(&self.song, part);
        }
        row
    }

    fn skip_target(&self) -> Option<rsing_ui::Skip> {
        (self.playback.skippable && self.runs() && self.audio_started && !self.resuming())
            .then(|| self.engine.skip(&self.voices, self.audio.position_ms()))
            .flatten()
    }

    /// What Canti notices of the song. He has a solo only while all voices
    /// rest that somebody sings.
    fn mood(&self) -> rsing_ui::mascot::SongMood {
        let now_ms = self.playback.stage_ms(self.audio.display_ms());
        let sung = || self.engine.sung(&self.voices).map(|voice| &voice.model);
        let rest = rsing_ui::song_model::common_rest(sung(), now_ms);
        let lively = rest.is_some() || sung().any(|voice| voice.chorus_level(now_ms) > 0.5);
        rsing_ui::mascot::SongMood {
            beat: lively
                .then(|| sung().next()?.beat(now_ms))
                .flatten()
                .map(|(phase, _)| phase),
            rest_left: rest.map(|rest| ((rest.to_ms - now_ms) / 1000.0) as f32),
            heat: self.show.stage_heat(self.num_players),
            hidden: self.show.view(rsing_library::StageView::Full) < 0.5 || self.show.retro() > 0.5,
        }
    }

    /// Let the presentation follow what the scoring has decided. A hidden
    /// window takes over the results without the effects nobody saw.
    fn present(&mut self, dt_ms: f64, scores: &[i64], hidden: bool) {
        let policy = rsing_ui::motion::policy();
        let mut finished = self.engine.update(&self.voices);
        if self.num_players == 0 {
            // Karaoke: the lines are over, but nobody has missed them.
            finished.clear();
        }
        if hidden {
            self.engine.feedback.settle(scores);
        } else {
            self.engine.feedback.advance(dt_ms.clamp(0., 100.), scores);
            if policy.reduced() {
                self.engine.feedback.reduce_motion(scores);
            } else if !self.show.options().effects {
                self.engine.feedback.drop_effects();
            }
        }
        // Scoring used the exact position; the picture moves evenly between
        // two audio buffers.
        let now_ms = self.playback.stage_ms(self.audio.display_ms());
        let engine = &mut self.engine;
        self.show.points = Some(scores.to_vec());
        self.show
            .advance(dt_ms, now_ms, engine, &self.voices, &finished);
    }

    fn skip(&mut self, videos: &song_video::Worker) {
        match self.skip_target() {
            Some(rsing_ui::Skip::Finish) => self.playback.outro_skipped = true,
            Some(rsing_ui::Skip::To(ms)) => self.jump_to(ms, videos),
            None => {}
        }
    }

    /// Continue at another position of the song, with the video that belongs
    /// there.
    fn jump_to(&mut self, ms: f64, videos: &song_video::Worker) {
        self.audio.seek_softly(ms);
        // What was captured before the jump belongs to the old position.
        let _ = self.mic.read_available();
        self.engine.interrupt();
        if let Some(path) = &self.playback.video_path {
            self.playback.resume_video = false;
            self.playback.picture.skip(ms);
            self.video = Some(videos.open(
                path.clone(),
                self.audio.clock().clone(),
                self.playback.video_gap_ms,
                ms,
            ));
        }
    }

    /// The song reached the end that its chart defines.
    fn reached_end(&self) -> bool {
        self.playback.outro_skipped
            || self
                .playback
                .end_ms
                .is_some_and(|end| self.audio.position_ms() >= end)
    }
}

enum Screen {
    None,
    Gameplay(Box<GameplaySession>),
}

/// Results-screen background playback of the just-sung song. It has its own
/// players, because those of the gameplay stop when the results screen opens.
struct ResultsMedia {
    video: Option<song_video::Slot>,
    /// Replacement that is being opened to loop a song without audio.
    next_video: Option<(song_video::Slot, Arc<SongClock>)>,
    audio: Option<AudioPlayer>,
    video_path: Option<PathBuf>,
    video_gap_ms: f64,
    /// `#START`: the loop begins where the song began.
    start_ms: f64,
    /// The video layer's own clock (advanced per frame, reset on loop).
    clock: Arc<SongClock>,
    /// 0..1 collage volume the fade-in targets.
    volume: f32,
    /// Wall-clock start of the audio fade (reset when the song loops).
    fade_start: Option<std::time::Instant>,
}

struct App {
    window: Option<Arc<Window>>,
    renderer: Option<Renderer>,
    image_renderer: Option<rsing_render::ImageRenderer>,
    text: Option<TextRenderer>,
    video_renderer: Option<VideoRenderer>,
    surface: Option<wgpu::Surface<'static>>,
    surface_format: wgpu::TextureFormat,
    whole_frames: whole_frame::WholeFrames,
    game: Game,
    /// Persistent settings, loaded once at startup and saved on change.
    settings: rsing_library::Settings,
    /// Where a test wants to see saved settings.
    #[cfg(test)]
    settings_file: Option<PathBuf>,
    /// The settings could not be written the last time.
    settings_unsaved: bool,
    theme_catalog: rsing_render::ThemeCatalog,
    splash: rsing_ui::SplashState,
    main_menu: rsing_ui::MenuList,
    sing_menu: rsing_ui::mode_cards::CardPage,
    party_menu: rsing_ui::mode_cards::CardPage,
    medley: medley::MedleyMode,
    karaoke: karaoke::Karaoke,
    challenge_setup: rsing_ui::challenge::Setup,
    /// The contest that is running, its people and its rules.
    contest: party::Contest,
    statistics: stats::Statistics,
    settings_page: rsing_ui::SettingsPage,
    /// What they were when a singer opened them in the middle of a song.
    before_song_settings: Option<Box<rsing_library::Settings>>,
    /// Whether the last song was brought to the common loudness.
    song_matched: bool,
    /// What the keys N and L have taken off the singing screen.
    hidden: rsing_ui::show::Hidden,
    song_camera: camera::SongCamera,
    model_test: model_test::ModelTest,
    /// The help over whatever is shown.
    help: Option<Box<help::Open>>,
    mascot: rsing_ui::mascot::Mascot,
    player_select: rsing_ui::PlayerSelectState,
    song_select: rsing_ui::SongSelectState,
    browsing: song_select::Browsing,
    panels: panels::Panels,
    /// The song selection goes on by itself.
    shuffle: rsing_ui::shuffle::Shuffle,
    jukebox: jukebox::Jukebox,
    /// What the last reading of the library was about.
    library_wish: song_select::LibraryWish,
    covers: covers::Covers,
    /// The main song folder, and the worker until it has read all folders.
    library_root: PathBuf,
    library_reading: Option<std::sync::mpsc::Receiver<song_select::ReadLibrary>>,
    /// Somebody waits for these songs, see [`read_again`].
    library_asked: bool,
    chart_files: song_select::ChartFiles,
    saved_states: saved_states::SavedStates,
    /// Session-randomized stream shared by song selection and Challenge; advanced per use.
    rng_state: u64,
    screen: Screen,
    /// Live microphone test (Settings -> Microphones).
    pitch_test: Option<microphones::PitchTestSession>,
    /// Microphones that listen before a song starts.
    setup_mic: Option<microphones::SetupMic>,
    player_inputs: microphones::PlayerInputs,
    phone_desk: phones::PhoneDesk,
    open_mic: open_mic::OpenMic,
    /// Behind the card of a mode with a saved game.
    intermission: contest_break::Intermission,
    closing_window: bool,
    saved_page: Option<rsing_ui::saved_page::SavedPage>,
    /// Just-sung song replaying behind the results screen.
    results_media: Option<ResultsMedia>,
    /// Song-select frequency bars fed by the active preview audio.
    equalizer: rsing_ui::EqualizerBars,
    /// Debounced, asynchronously loaded audio/video for the selected song.
    song_preview: preview::SongPreview,
    /// Persistent menu background collage; suspended rather than rebuilt on
    /// screens that own their media.
    background_collage: collage::BackgroundCollage,
    results: Vec<rsing_ui::ResultRow>,
    results_screen: results::ResultsScreen,
    last_draw: Option<std::time::Instant>,
    /// Monotonic application time in ms (drives carousel/blink animation).
    app_time_ms: f64,
    ui_motion: ui_motion::UiMotion,
    sounds: sounds::Sounds,
    quit_requested: bool,
    /// Start the game once more after it has ended.
    start_again: bool,
    dialog_focus: rsing_ui::ConfirmChoice,
    pause: pause_screen::PauseScreen,
    modifiers: ModifiersState,
    /// Keys that were down already when the window got the focus.
    foreign_keys: Vec<PhysicalKey>,
    gamepad: gamepad::PadInput,
    pointer: rsing_ui::pointer::PointerState,
    /// The scroll bar that the mouse holds.
    bar: Option<mouse::Bar>,
    pointer_epoch: std::time::Instant,
    hit_regions: Vec<HitRegion>,
    hit_screen: Option<AppState>,
    frame_stats: frame_stats::FrameStats,
    /// Hints, clicks and recordings of the song that is sung.
    stage_extras: stage_settings::StageExtras,
    accompaniment: accompaniment::Accompaniment,
    /// Decodes the selected song's audio while the countdown runs.
    song_audio: song_audio::SongAudio,
    /// Reads its chart and its pictures.
    song_files: song_start::SongFiles,
    song_pictures: song_pictures::SongPictures,
    counting: song_start::Counting,
    /// The song that is edited.
    editor: Option<Box<editor::Session>>,
    editor_setup: editor::Setup,
    /// Opens and closes song and results videos.
    song_videos: song_video::Worker,
    /// The selected song's video while the countdown runs.
    prepared_video: Option<song_video::Prepared>,
    /// Pictures, session log, chart check and songs from MIDI files.
    tools: tools::Tools,
    /// Keeps the screen on while singing.
    display_awake: rsing_platform::display_sleep::DisplayAwake,
}

impl App {
    fn new() -> Self {
        if std::env::var_os("RSING_MODEL_TEST").is_some() {
            let mut app = Self::from_library(Vec::new(), Default::default(), theme_catalog());
            app.model_test.enter();
            app.game.state = AppState::ModelTest;
            return app;
        }
        let root = library_root();
        let (mut settings, settings_problem) = rsing_library::load_settings_reported(None);
        if let Some(problem) = &settings_problem {
            eprintln!("[rsing] settings: {problem}");
        }
        let own_language = command_line::options().language.map(|given| {
            let saved = std::mem::replace(&mut settings.language, given);
            tools::OwnLanguage { given, saved }
        });
        // The question about the copy comes in the language that somebody has chosen.
        let usual = rsing_platform::portable::asks_for_copy();
        if let Some(language) = usual.as_deref().and_then(rsing_library::language_in) {
            settings.language = language;
        }
        rsing_platform::hwaccel::set_enabled(settings.hardware_decoding);
        rsing_ui::i18n::set_language(settings.language);
        rsing_audio::match_loudness(settings.singing.match_loudness);
        let theme_catalog = theme_catalog();
        for warning in theme_catalog.warnings() {
            eprintln!("[rsing] theme: {warning}");
        }
        if !theme_catalog.contains(&settings.theme) {
            settings.theme = rsing_library::DEFAULT_THEME.to_string();
        }
        // Known by the time somebody opens the setup.
        rsing_platform::mic::hide_inputs(&settings.hidden_mics);
        rsing_platform::mic::refresh_input_devices();
        let mut app = Self::from_library(Vec::new(), settings, theme_catalog);
        app.panels.load(rsing_platform::config::playlists_path());
        app.editor_setup = editor::Setup::load();
        // macOS needs 60 ms for the first answer, which nobody sees here.
        app.editor_setup.labels.read_keyboard();
        app.library_root = root;
        app.chart_files.path = Some(rsing_platform::config::song_files_path());
        app.saved_states =
            saved_states::SavedStates::wait_in(rsing_platform::config::user_config_dir());
        app.tools.own_language = own_language;
        app.read_library_again();
        app.statistics.notice = settings_problem.map(|_| stats::SETTINGS_RESET);
        let selections = app
            .settings
            .player_ids
            .iter()
            .chain(&app.settings.challenge_player_ids)
            .chain(&app.settings.party_player_ids)
            .chain(&app.settings.contest_setups.ids)
            .flatten()
            .cloned()
            .collect();
        app.statistics.worker = Some(rsing_library::stats::worker::Worker::open_with_selections(
            Some(rsing_platform::config::statistics_path()),
            selections,
        ));
        app
    }

    fn from_library(
        library: Vec<rsing_library::SongIndexEntry>,
        settings: rsing_library::Settings,
        theme_catalog: rsing_render::ThemeCatalog,
    ) -> Self {
        let mut player_select = rsing_ui::PlayerSelectState::new(&settings.player_names);
        for (slot, id) in player_select
            .profile_ids
            .iter_mut()
            .zip(&settings.player_ids)
        {
            *slot = id.clone();
        }
        let song_select = rsing_ui::SongSelectState::new(&library);
        let challenge_setup = Self::saved_challenge_setup(&settings);
        let contest = party::Contest::new(&settings);
        let sing_menu = CardPage::new(Entry::Sing, &settings.last_sing_mode);
        let party_menu = CardPage::new(Entry::Party, &settings.last_party_mode);
        App {
            window: None,
            renderer: None,
            image_renderer: None,
            text: None,
            video_renderer: None,
            surface: None,
            surface_format: wgpu::TextureFormat::Rgba8Unorm,
            whole_frames: whole_frame::WholeFrames::new(wgpu::TextureUsages::RENDER_ATTACHMENT),
            game: Game::new(library),
            settings,
            #[cfg(test)]
            settings_file: None,
            settings_unsaved: false,
            theme_catalog,
            splash: rsing_ui::SplashState::default(),
            main_menu: rsing_ui::main_menu(),
            sing_menu,
            party_menu,
            medley: medley::MedleyMode::new(),
            karaoke: Default::default(),
            challenge_setup,
            contest,
            statistics: Default::default(),
            settings_page: Default::default(),
            before_song_settings: None,
            song_matched: true,
            hidden: Default::default(),
            song_camera: Default::default(),
            model_test: Default::default(),
            help: None,
            mascot: rsing_ui::mascot::Mascot::new(
                std::collections::hash_map::RandomState::new().hash_one("Canti"),
            ),
            player_select,
            song_select,
            browsing: Default::default(),
            panels: Default::default(),
            shuffle: Default::default(),
            jukebox: Default::default(),
            library_wish: Default::default(),
            chart_files: Default::default(),
            saved_states: Default::default(),
            covers: covers::Covers::new(),
            library_root: PathBuf::new(),
            library_reading: None,
            library_asked: false,
            // RandomState supplies fresh random keys without another RNG dependency.
            // A fixed startup seed would replay song proposals on every launch.
            rng_state: std::collections::hash_map::RandomState::new().hash_one("songs"),
            screen: Screen::None,
            pitch_test: None,
            setup_mic: None,
            player_inputs: Default::default(),
            phone_desk: Default::default(),
            open_mic: Default::default(),
            intermission: Default::default(),
            closing_window: false,
            saved_page: None,
            results_media: None,
            equalizer: rsing_ui::EqualizerBars::default(),
            song_preview: preview::SongPreview::new(),
            background_collage: collage::BackgroundCollage::new(),
            results: Vec::new(),
            results_screen: Default::default(),
            last_draw: None,
            app_time_ms: 0.0,
            ui_motion: Default::default(),
            sounds: Default::default(),
            quit_requested: false,
            start_again: false,
            dialog_focus: Default::default(),
            pause: Default::default(),
            modifiers: ModifiersState::empty(),
            foreign_keys: Vec::new(),
            gamepad: Default::default(),
            pointer: Default::default(),
            bar: None,
            pointer_epoch: std::time::Instant::now(),
            hit_regions: Vec::new(),
            hit_screen: None,
            frame_stats: frame_stats::FrameStats::from_env(),
            stage_extras: Default::default(),
            accompaniment: Default::default(),
            song_audio: song_audio::SongAudio::new(),
            song_files: song_start::SongFiles::new(),
            song_pictures: Default::default(),
            counting: Default::default(),
            editor: None,
            editor_setup: Default::default(),
            song_videos: song_video::Worker::new(),
            prepared_video: None,
            tools: Default::default(),
            display_awake: Default::default(),
        }
    }

    /// Advance the session's random stream. Tests may inject a fixed seed to
    /// reproduce song draws; runtime initialization must never use that seed.
    fn next_random(&mut self) -> f64 {
        self.rng_state = self
            .rng_state
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.rng_state >> 11) as f64 / (1u64 << 53) as f64
    }

    fn saved_challenge_setup(settings: &rsing_library::Settings) -> rsing_ui::challenge::Setup {
        let shared = &settings.contest_setups;
        let (names, ids) = if !shared.names.is_empty() {
            (&shared.names, &shared.ids)
        } else if settings.challenge_player_names.is_empty() {
            (&settings.player_names, &settings.player_ids)
        } else {
            (
                &settings.challenge_player_names,
                &settings.challenge_player_ids,
            )
        };
        let mut challenge_setup = rsing_ui::challenge::Setup::new(names);
        for (slot, id) in challenge_setup.players.profile_ids.iter_mut().zip(ids) {
            *slot = id.clone();
        }
        if let Some(prefs) = shared.kinds.get(rsing_library::ContestKind::Single.code()) {
            challenge_setup.singers = prefs.singers.unwrap_or(2).clamp(2, 6);
            challenge_setup.reset_rounds();
            if prefs.teams.len() == challenge_setup.players.num_players {
                challenge_setup.rounds =
                    prefs.rounds.unwrap_or(challenge_setup.rounds).clamp(1, 99);
            }
        }
        challenge_setup
    }

    fn save_settings(&mut self) {
        let saved = self.write_settings();
        // Once, not after every change.
        let known = std::mem::replace(&mut self.settings_unsaved, saved.is_err());
        if let Err(e) = saved {
            eprintln!("[rsing] settings save failed: {e}");
            if !known {
                let text = rsing_ui::i18n::tr("The settings could not be saved.");
                self.tools.say(text.into(), true);
            }
        }
    }

    #[cfg(test)]
    fn write_settings(&self) -> std::io::Result<()> {
        let Some(path) = &self.settings_file else {
            return Ok(());
        };
        rsing_library::save_settings(&self.settings, Some(path))
    }

    /// Headless and isolated model tests never overwrite personal settings.
    #[cfg(not(test))]
    fn write_settings(&self) -> std::io::Result<()> {
        if std::env::var_os("RSING_MODEL_TEST").is_some() {
            return Ok(());
        }
        let mut settings = std::borrow::Cow::Borrowed(&self.settings);
        if let Some(own) = self.tools.own_language {
            settings.to_mut().language = own.to_save(self.settings.language);
        }
        rsing_library::save_settings(&settings, None)
    }

    /// Start a fresh player-select round (Normal): the state is rebuilt from the
    /// saved names each time.
    fn start_sing(&mut self) {
        self.leave_modes();
        self.song_select = rsing_ui::SongSelectState::new(&self.game.library);
        self.player_select = rsing_ui::PlayerSelectState::new(&self.settings.player_names);
        for (slot, id) in self
            .player_select
            .profile_ids
            .iter_mut()
            .zip(&self.settings.player_ids)
        {
            *slot = id.clone();
        }
        self.player_select.reset_entry();
        self.game.state = AppState::PlayerSelect;
    }

    fn is_fullscreen_toggle(&self, key: KeyCode) -> bool {
        if cfg!(target_os = "macos") {
            key == KeyCode::KeyF && self.modifiers.super_key()
        } else {
            key == KeyCode::F11
        }
    }

    fn toggle_fullscreen(&self) {
        if let Some(window) = &self.window {
            if window.fullscreen().is_some() {
                window.set_fullscreen(None);
                let _ = window.request_inner_size(WINDOWED_SIZE);
            } else {
                enter_fullscreen(window);
            }
        }
    }

    /// Size of the picture in pixels, once there is something to draw on.
    fn view_size(&self) -> Option<winit::dpi::PhysicalSize<u32>> {
        #[cfg(test)]
        if let Some(size) = promo_film::canvas().map(|canvas| canvas.size()) {
            return Some(winit::dpi::PhysicalSize::new(size.width, size.height));
        }
        self.window.as_ref().map(|window| window.inner_size())
    }

    /// The window reports that a key went down or came up. When it gets the
    /// focus, Windows and X11 also report every key that is down already, as
    /// after Alt+Tab. Such a `synthetic` press was meant for another program, and
    /// so is what follows until the key comes up: X11 reports its first repeat as
    /// a new press. A synthetic release is one, because the real one goes elsewhere.
    fn key_change(
        &mut self,
        (state, synthetic): (ElementState, bool),
        key: PhysicalKey,
        meaning: &Key,
        text: &str,
        repeat: bool,
    ) {
        if state == ElementState::Released {
            self.foreign_keys.retain(|foreign| *foreign != key);
            if let PhysicalKey::Code(code) = key {
                self.key_up(code);
            }
        } else if synthetic {
            self.foreign_keys.push(key);
        } else if !self.foreign_keys.contains(&key) {
            self.key_event(key, meaning, text, repeat);
        }
    }

    /// The window lost the focus. The release of a held key goes to another one.
    fn keys_leave(&mut self) {
        self.foreign_keys.clear();
        self.browsing.held.stop();
        self.release_editor_keys();
    }

    /// The window reports a press and the text that it writes.
    fn key_event(&mut self, key: PhysicalKey, meaning: &Key, text: &str, repeat: bool) {
        // An input method has taken it already. Windows reports it all the same.
        if *meaning == Key::Named(NamedKey::Process) {
            return;
        }
        if self.gamepad.actions_open() {
            self.gamepad.leave();
            return;
        }
        self.gamepad.leave();
        let mut text = text.chars();
        match key {
            PhysicalKey::Code(code) if !repeat || self.repeats(code) => {
                // One printable char per event.
                let typed = text.next();
                self.with_sound(sounds::Input::key(code), |app| app.keyboard(code, typed));
                // An accent that fits no letter comes together with it.
                self.editor_text(text);
                self.hold_key(code);
            }
            PhysicalKey::Unidentified(_) if !repeat => self.unnamed_key(text),
            _ => {}
        }
    }

    /// A key press on the keyboard. Combinations with Command or the Windows
    /// key belong to the system, like minimizing the window.
    fn keyboard(&mut self, key: KeyCode, typed: Option<char>) {
        if key == KeyCode::KeyV
            && (self.modifiers.super_key() || self.modifiers.control_key())
            && self.paste_demucs_url()
        {
            return;
        }
        if !self.modifiers.super_key()
            || self.is_fullscreen_toggle(key)
            || self.editor_takes_command(key)
            || self.reads_songs(key)
        {
            self.key_down(key, typed);
            self.hold_editor_key();
        }
    }

    fn key_down(&mut self, key: KeyCode, typed: Option<char>) {
        // Even a global key such as help keeps Open Mic results on the screen.
        if self.game.state == AppState::Results
            && self.open_mic.page.running
            && key != KeyCode::KeyA
        {
            self.open_mic.page.automatic.stay();
        }
        // Before anything on the screen changes.
        if self.tools_key(key) {
            return;
        }
        self.mascot.activity();
        self.wake_controls();
        self.ui_motion.back = key == KeyCode::Escape;
        if matches!(key, KeyCode::Enter | KeyCode::NumpadEnter) {
            if let Some(a) = self.ui_motion.action {
                self.ui_motion.controls.activate(a);
            }
        }
        self.pointer.cancel();
        self.hit_screen = None;
        if self.mic_transfer_open() {
            return self.mic_transfer_key(key);
        }
        if self.phones_key(key) {
            return;
        }
        // Global shortcuts come before screen input.
        if self.is_fullscreen_toggle(key) && !self.help_listens() {
            self.toggle_fullscreen();
            return;
        }
        self.shuffle.touch();
        if self.pages_key(key, typed)
            || self.volume_key(key)
            || self.jukebox_key(key)
            || self.panel_key(key, typed)
            || self.editor_key(key, typed)
        {
            return;
        }
        match self.game.state {
            AppState::Converter => return self.converter_key(key, typed),
            AppState::ChartCheck => return self.chart_check_key(key),
            // No search needs it, and the editor may have taken it already.
            AppState::SongSelect if key == KeyCode::KeyM && self.modifiers.control_key() => {
                return self.open_midi_converter(None);
            }
            _ if self.reads_songs(key) => return self.ask_for_songs(),
            _ => {}
        }
        let with_profiles = matches!(
            self.game.state,
            AppState::PlayerSelect | AppState::ChallengeSetup | AppState::Stats
        );
        if key == KeyCode::F2 && (with_profiles || self.party_setup_open()) {
            self.open_profiles();
            return;
        }
        // Only where the question stands on the screen; elsewhere F6 has other meanings.
        if key == KeyCode::F6
            && stats::shows_save_status(self.game.state, self.medley.enabled)
            && self
                .statistics
                .worker
                .as_ref()
                .is_some_and(|w| w.error.is_some())
            // Once recording is off, the key is free for its other meaning.
            && !self.statistics.suspended
        {
            self.statistics.suspended = true;
            self.statistics.notice = None;
            return;
        }
        // In the song selection the key is free as long as everything is saved.
        let unsaved = self.statistics.suspended
            || self
                .statistics
                .worker
                .as_ref()
                .is_some_and(|w| w.error.is_some());
        if key == KeyCode::F5
            && self.game.state != AppState::Stats
            && self.game.state != AppState::Profiles
            && (self.game.state != AppState::SongSelect || unsaved)
        {
            if let Some(w) = &mut self.statistics.worker {
                w.retry();
            }
            self.statistics.notice = None;
            self.statistics.suspended = false;
            return;
        }
        if (self.game.state == AppState::ChallengeSetup || self.party_setup_open())
            && typed.is_some_and(|c| !c.is_control())
        {
            if self.game.state == AppState::ChallengeSetup {
                let players = &self.challenge_setup.players;
                if players.focus < players.num_players {
                    self.open_profiles();
                    self.profiles_key(key, typed);
                    return;
                }
            } else if matches!(
                self.contest.setup.focus(),
                rsing_ui::party::Control::Player(_)
            ) {
                self.open_profiles();
                self.profiles_key(key, typed);
                return;
            }
        }
        if self.medley_browser_key(key) {
            return;
        }
        if matches!(
            self.game.state,
            AppState::PlayerSelect | AppState::ChallengeSetup
        ) && self.setup_navigation(key)
        {
            return;
        }
        if self.game.state == AppState::Gameplay
            && self.user_paused()
            && !matches!(key, KeyCode::KeyP | KeyCode::Space)
        {
            if self.pause_key(key) {
                return;
            }
            match self.confirm_choice(key) {
                Some(rsing_ui::ConfirmChoice::Abort) => self.ask_or_leave_song(),
                Some(rsing_ui::ConfirmChoice::Resume) => {
                    if let Screen::Gameplay(session) = &mut self.screen {
                        session.toggle_pause(&self.song_videos);
                    }
                }
                Some(rsing_ui::ConfirmChoice::Restart) => self.restart_song(),
                Some(rsing_ui::ConfirmChoice::NextSong) => self.next_queued_song(),
                Some(rsing_ui::ConfirmChoice::Settings) => self.open_song_settings(),
                None => {}
            }
            return;
        }
        if self.karaoke_key(key) {
            return;
        }
        match self.game.state {
            AppState::Medley => self.medley_key(key),
            AppState::Stats => self.stats_key(key, typed),
            AppState::OpenMic => self.open_mic_key(key),
            AppState::Profiles => self.profiles_key(key, typed),
            AppState::Splash => {
                self.splash.skip();
                self.enter_main_menu();
            }
            AppState::MainMenu => match key {
                KeyCode::Escape if !self.settings.ask_to_leave => self.request_statistics_quit(),
                KeyCode::Escape => self.open_confirmation(AppState::ConfirmQuit),
                KeyCode::ArrowUp => self.main_menu.move_cursor(-1),
                KeyCode::ArrowDown => self.main_menu.move_cursor(1),
                KeyCode::ArrowLeft => self.main_menu.move_sideways(false),
                KeyCode::ArrowRight => self.main_menu.move_sideways(true),
                KeyCode::Enter | KeyCode::NumpadEnter if self.main_menu.quits() => {
                    self.key_down(KeyCode::Escape, None);
                }
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if let Some(entry) = self.main_menu.selected() {
                        self.open_entry(entry);
                    }
                }
                _ => {}
            },
            AppState::SingMenu | AppState::PartyMenu => self.card_key(key),
            AppState::SavedGame => self.saved_page_key(key),
            AppState::ContestBreak => self.intermission_key(key, typed),
            AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit => self.leave_key(key),
            AppState::ChallengeSetup | AppState::ChallengeRound | AppState::ChallengeTable => {
                self.challenge_key(key)
            }
            AppState::Party => self.party_key(key),
            AppState::ModelTest => self.model_test_key(key),
            AppState::Settings => self.settings_key(key),
            AppState::ConfirmReset => self.confirm_reset_key(key),
            AppState::PlayerSelect => match key {
                KeyCode::Enter | KeyCode::NumpadEnter => {
                    if !self.resolve_roster() {
                        return;
                    }
                    self.player_select.confirm();
                    let names = self.player_select.result();
                    self.save_setup_profiles();
                    self.game.confirm_players(names);
                    if self.medley.enabled {
                        self.game.state = AppState::Medley;
                    } else {
                        self.sing_chosen_song();
                    }
                }
                _ => {}
            },
            AppState::SongSelect => self.song_select_key(key, typed),
            AppState::Countdown => {
                // Cancel the start immediately — no confirm dialog mid-countdown.
                if key == KeyCode::Escape {
                    self.medley.cancel();
                    self.medley.end_quick();
                    self.song_audio.cancel();
                    self.put_group_back();
                    self.game.state = self.song_selection_state();
                } else {
                    self.duet_key(key);
                }
            }
            AppState::Gameplay => match key {
                KeyCode::KeyP | KeyCode::Space => {
                    self.reset_dialog_focus();
                    if let Screen::Gameplay(session) = &mut self.screen {
                        session.toggle_pause(&self.song_videos);
                    }
                }
                KeyCode::KeyS => {
                    if let Screen::Gameplay(session) = &mut self.screen {
                        session.skip(&self.song_videos);
                    }
                }
                KeyCode::Escape => match &mut self.screen {
                    // Everything is sung: leaving must not cost the result.
                    Screen::Gameplay(session)
                        if session.skip_target() == Some(rsing_ui::Skip::Finish) =>
                    {
                        session.skip(&self.song_videos);
                    }
                    _ => self.ask_or_leave_song(),
                },
                // Everything, only notes and lyrics, only lyrics.
                KeyCode::KeyV => {
                    let shown = self.stage_view();
                    self.settings.stage_view = shown.next();
                    // A contest skips the view without notes.
                    if self.stage_view() == shown {
                        self.settings.stage_view = shown.next().next();
                    }
                    self.save_settings();
                }
                KeyCode::KeyD => self.change_round_difficulty(),
                KeyCode::KeyN => self.hidden = self.hidden.next(),
                KeyCode::KeyL => self.hidden.lyrics ^= true,
                KeyCode::KeyW => self.switch_camera(),
                KeyCode::KeyE => self.open_song_settings(),
                _ => {
                    self.stage_key(key);
                }
            },
            AppState::ConfirmExit => {
                if let Some(choice) = self.confirm_choice(key) {
                    match choice {
                        rsing_ui::ConfirmChoice::Abort => self.leave_song(),
                        rsing_ui::ConfirmChoice::Resume => {
                            if let Screen::Gameplay(session) = &mut self.screen {
                                session.resume_from_exit_confirmation(&self.song_videos);
                            }
                            self.reset_dialog_focus();
                            self.game.state = AppState::Gameplay;
                        }
                        _ => {}
                    }
                }
            }
            AppState::ConfirmQuit => {
                if let Some(quit) = self
                    .confirm_choice(key)
                    .map(|c| c == rsing_ui::ConfirmChoice::Abort)
                {
                    if quit {
                        self.request_statistics_quit();
                    } else {
                        self.game.state = AppState::MainMenu;
                    }
                }
            }
            AppState::ConfirmCopy => match self.confirm_choice(key) {
                Some(rsing_ui::ConfirmChoice::Restart) => self.copy_usual_data(false),
                Some(rsing_ui::ConfirmChoice::Abort) => self.copy_usual_data(true),
                // It needs an answer: later there is something to lose.
                _ => {}
            },
            AppState::ConfirmCanti => {
                use rsing_library::CantiPlace;
                if let Some(choice) = self.confirm_choice(key) {
                    self.game.state = AppState::Settings;
                    self.settings.canti = match choice {
                        rsing_ui::ConfirmChoice::Restart => CantiPlace::NotSinging,
                        rsing_ui::ConfirmChoice::Abort => CantiPlace::Nowhere,
                        _ => return self.mascot.rejoice(),
                    };
                    self.save_settings();
                }
            }
            AppState::Results => self.results_key(key),
            // It has taken its keys already.
            AppState::Editor | AppState::ConfirmEditor => {}
            // So have these.
            AppState::Converter | AppState::ChartCheck => {}
            AppState::PitchTest => {
                if let Some(session) = &mut self.pitch_test {
                    match key {
                        KeyCode::Escape => self.stop_pitch_test(),
                        KeyCode::ArrowUp => {
                            if session.state.move_device(-1) {
                                self.save_inputs();
                            }
                        }
                        KeyCode::ArrowDown => {
                            if session.state.move_device(1) {
                                self.save_inputs();
                            }
                        }
                        KeyCode::Tab => session.state.field = session.state.field.next(),
                        KeyCode::Enter => self.measure_mic_delay(),
                        KeyCode::Delete | KeyCode::Backspace => {
                            if let Some(row) = session.state.focused_row() {
                                match session.state.hideable(row) {
                                    Some(_) => self.hide_or_show_mic(row),
                                    None => self.forget_phone(row),
                                }
                            }
                        }
                        KeyCode::ArrowLeft | KeyCode::ArrowRight => {
                            let delta = if key == KeyCode::ArrowLeft { -1 } else { 1 };
                            let field = session.state.field;
                            self.change_mic_setting(field, delta);
                        }
                        KeyCode::Digit1
                        | KeyCode::Digit2
                        | KeyCode::Digit3
                        | KeyCode::Digit4
                        | KeyCode::Digit5
                        | KeyCode::Digit6 => {
                            session
                                .state
                                .select_player(key as usize - KeyCode::Digit1 as usize);
                        }
                        _ => {}
                    }
                } else {
                    self.game.state = AppState::Settings;
                }
            }
        }
    }

    fn dialog_open(&self) -> bool {
        matches!(
            self.game.state,
            AppState::ConfirmExit
                | AppState::ConfirmQuit
                | AppState::ConfirmCopy
                | AppState::ConfirmCanti
                | AppState::ConfirmReset
                | AppState::ConfirmChallengeExit
                | AppState::ConfirmPartyExit
                | AppState::ConfirmEditor
        ) || self.mic_transfer_open()
            || (self.game.state == AppState::Gameplay && self.user_paused())
    }

    fn user_paused(&self) -> bool {
        matches!(&self.screen, Screen::Gameplay(session) if session.paused)
    }

    fn open_confirmation(&mut self, state: AppState) {
        if state == AppState::ConfirmExit {
            if let Screen::Gameplay(session) = &mut self.screen {
                session.pause_for_exit_confirmation(&self.song_videos);
            }
        }
        self.reset_dialog_focus();
        if matches!(
            state,
            AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit
        ) {
            self.dialog_focus = rsing_ui::ConfirmChoice::Abort;
        }
        if state == AppState::ConfirmCopy {
            self.dialog_focus = rsing_ui::ConfirmChoice::Abort;
        }
        self.game.state = state;
    }

    /// After the first screen.
    fn enter_main_menu(&mut self) {
        self.game.state = AppState::MainMenu;
        if rsing_platform::portable::asks_for_copy().is_some() {
            self.open_confirmation(AppState::ConfirmCopy);
        }
    }

    /// The answer to the first question of the portable game.
    fn copy_usual_data(&mut self, copy: bool) {
        self.game.state = AppState::MainMenu;
        if let Err(error) = rsing_platform::portable::answer(copy) {
            eprintln!("[rsing] portable data: {error}");
            return;
        }
        if copy {
            self.start_again = true;
            self.request_statistics_quit();
        }
    }

    /// Leave-confirmation key mapping via the shared pure model.
    fn confirm_choice(&mut self, key: KeyCode) -> Option<rsing_ui::ConfirmChoice> {
        let k = match key {
            KeyCode::Enter => rsing_ui::menu::KeyCode::Enter,
            KeyCode::NumpadEnter => rsing_ui::menu::KeyCode::NumpadEnter,
            KeyCode::Escape => rsing_ui::menu::KeyCode::Escape,
            KeyCode::KeyY => rsing_ui::menu::KeyCode::KeyY,
            KeyCode::KeyN => rsing_ui::menu::KeyCode::KeyN,
            KeyCode::ArrowLeft => rsing_ui::menu::KeyCode::ArrowLeft,
            KeyCode::ArrowRight => rsing_ui::menu::KeyCode::ArrowRight,
            KeyCode::ArrowUp => rsing_ui::menu::KeyCode::ArrowUp,
            KeyCode::ArrowDown => rsing_ui::menu::KeyCode::ArrowDown,
            KeyCode::Tab => rsing_ui::menu::KeyCode::Tab,
            KeyCode::KeyR => rsing_ui::menu::KeyCode::KeyR,
            _ => return None,
        };
        use rsing_ui::ConfirmChoice::{Abort, Restart, Resume};
        let choices = match self.game.state {
            AppState::ConfirmPartyExit | AppState::ConfirmChallengeExit => {
                vec![Abort, Restart, Resume]
            }
            AppState::ConfirmCanti => vec![Resume, Restart, Abort],
            AppState::ConfirmCopy => vec![Restart, Abort],
            AppState::Gameplay => pause_screen::choices(self.gameplay_controls()),
            _ => vec![Resume, Abort],
        };
        self.dialog_focus.key_among(k, &choices)
    }

    /// The buttons over a running song rest until somebody reaches for them.
    fn wake_controls(&mut self) {
        if let Screen::Gameplay(session) = &mut self.screen {
            session.show.wake_controls();
        }
    }

    /// Which gameplay buttons exist right now.
    fn gameplay_controls(&self) -> mouse::GameplayControls {
        match &self.screen {
            Screen::Gameplay(session) if self.game.state == AppState::Gameplay => {
                mouse::GameplayControls {
                    paused: session.paused,
                    skip: session.skip_target().is_some(),
                    visible: session.show.controls_alpha() > 0.0,
                    view: session.show.selected_view(),
                    vocals: session.audio.vocal_status(),
                    restart: session.paused && session.playback.restartable,
                    karaoke: self.game.session.karaoke,
                    next: self.karaoke.queue.next().is_some(),
                }
            }
            _ => Default::default(),
        }
    }

    /// Apply the settings of the microphone page and the singers' own
    /// difficulties to a new song.
    fn configure_engine(&self, engine: &mut rsing_ui::GameplayEngine) {
        if self.game.session.karaoke {
            // Nobody is heard, so nothing arrives late.
            return engine.set_mic_delays(&vec![0.0; engine.difficulties().len()]);
        }
        engine.set_player_difficulties(&self.round_difficulties(engine.difficulties().len()));
        engine.set_mic_delays(&self.player_inputs.delays_ms(&self.settings));
        engine.set_mic_gate(self.settings.mic_gate_db as f64);
        engine.set_line_bonus(self.settings.singing.line_bonus);
        engine.set_together(self.sings_together());
        engine.feedback.praise = self.settings.singing.line_praise;
        engine.feedback.say_streaks = self.settings.show_streaks;
    }

    /// Audio file of the song chosen for the next start, if any.
    fn selected_audio_path(&self) -> Option<std::path::PathBuf> {
        let entry = self.game.library.get(self.game.session.song_index?)?;
        Some(entry.folder.join(entry.audio.as_ref()?))
    }

    /// Open the selected song's video ahead of its start. The countdown does
    /// not wait for it: a slow or broken video never delays the song.
    fn prepare_song_video(&mut self) {
        let entry = self
            .game
            .session
            .song_index
            .and_then(|i| self.game.library.get(i))
            .filter(|_| self.settings.singing.video.while_singing());
        let Some((entry, video)) = entry.and_then(|e| Some((e, e.video.as_ref()?))) else {
            self.prepared_video = None;
            return;
        };
        let path = entry.folder.join(video);
        let gap_ms = self.video_gap_ms(&entry.metadata);
        let prefs = &self.settings.singing;
        let start_ms = if prefs.intro_s > 0 {
            // Only the chart says where the song begins.
            let Some(song) = self.song_files.chart_of(&entry.txt_path) else {
                return;
            };
            let parts = self.game.session.parts();
            Range::of(song, &parts, prefs, self.slowest_mic_ms(), None).start_ms
        } else {
            // The chart is not read yet; `begin_gameplay` opens the video again in
            // the rare case that `#START` would cut off the first notes.
            (entry.metadata.start_sec.unwrap_or(0.0) * 1000.0).max(0.0)
        };
        if !self
            .prepared_video
            .as_ref()
            .is_some_and(|prepared| prepared.is_for(&path, gap_ms, start_ms))
        {
            let prepared = song_video::Prepared::new(&self.song_videos, path, gap_ms, start_ms);
            self.prepared_video = Some(prepared);
        }
    }

    /// The view of the settings. A contest needs the notes.
    fn stage_view(&self) -> rsing_library::StageView {
        use rsing_library::StageView;
        match self.settings.stage_view {
            StageView::Lyrics if self.in_contest() => StageView::Focus,
            view => view,
        }
    }

    /// The video collage, whose song is heard, plays behind this screen.
    fn shows_collage(&self) -> bool {
        self.settings.background_mode == "collage"
            && collage_visible(self.game.state, self.contest_preview().is_some())
            && !self.song_rests()
    }

    /// From the count-in until the song is left. The excerpts of a Medley follow
    /// each other without an end.
    fn on_stage(&self) -> bool {
        matches!(
            self.game.state,
            AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit
        ) || self.song_rests()
    }

    /// What the singers do without. In a contest the mode of the round decides
    /// it, and nobody may change it.
    fn hidden_parts(&self) -> rsing_ui::show::Hidden {
        match self.round_mode() {
            Some(mode) => mode.sight().hidden(),
            None if self.in_contest() => Default::default(),
            None => self.hidden,
        }
    }

    /// Distance between a song and the picture of its video. The picture runs
    /// ahead for a television that shows it late.
    fn video_gap_ms(&self, metadata: &rsing_format::SongMetadata) -> f64 {
        metadata.video_gap * 1000.0 + self.settings.picture_offset_ms as f64
    }

    fn begin_gameplay(&mut self) {
        if self.medley.enabled {
            self.begin_medley();
            return;
        }
        // In Karaoke nobody is a player: nobody is heard, and nothing is written down.
        let karaoke = self.game.session.karaoke;
        if !karaoke && !self.statistics.can_start() {
            self.game.state = self.song_selection_state();
            return;
        }
        let Some(index) = self.game.session.song_index else {
            return;
        };
        let mut phases = frame_stats::Phases::start("song start");
        let entry = self.game.library[index].clone();
        let folder = entry.folder.clone();
        let audio_path = entry.audio.as_ref().map(|a| folder.join(a));
        let shown = self.settings.singing.video.while_singing();
        let video_file = entry.video.as_ref().map(|v| folder.join(v));
        let video_path = video_file.clone().filter(|_| shown);

        // Normally read during the countdown.
        let Some(song) = self.song_files.take_chart(&entry.txt_path) else {
            self.refuse_song("This song can't be played. Choose another song.");
            return;
        };
        phases.mark("chart");

        // Normally opened during the countdown; opened here otherwise.
        let video_gap_ms = self.video_gap_ms(&song.metadata);
        let parts = self.game.session.parts();
        let delay_ms = self.slowest_mic_ms();
        let Range {
            start_ms, fades_in, ..
        } = Range::of(&song, &parts, &self.settings.singing, delay_ms, None);
        let prepared = self.prepared_video.take().filter(|prepared| {
            video_path
                .as_ref()
                .is_some_and(|path| prepared.is_for(path, video_gap_ms, start_ms))
        });
        let clock = prepared
            .as_ref()
            .map_or_else(|| Arc::new(SongClock::new()), |p| p.clock.clone());
        let mut audio = AudioPlayer::new(Some(clock.clone()));
        let mut audio_started = false;
        let mut audio_failed = false;
        self.song_matched = self.settings.singing.match_loudness;
        match audio_path {
            // Normally decoded during the countdown; decode here otherwise.
            Some(path) => match self
                .song_audio
                .take(&path)
                .unwrap_or_else(|| rsing_audio::decode_song(&path).map(Arc::new))
            {
                Ok(mut decoded) => {
                    let last_note_ms = rsing_ui::gameplay::last_note_ms(&song);
                    // The delay may still be raised in the middle of the song.
                    song_audio::sing_out(&mut decoded, last_note_ms, LATEST_PITCH_MS);
                    audio.load_decoded(decoded);
                    self.accompaniment
                        .attach(&audio, &entry, None, self.settings.demucs);
                    if start_ms > 0.0 && start_ms < audio.duration_ms() {
                        audio.seek_softly(start_ms);
                    }
                    audio_started = true;
                }
                Err(e) => {
                    eprintln!("[rsing] audio load failed: {e}");
                    audio_failed = true;
                }
            },
            None => eprintln!("[rsing] song has no audio; no clock driver"),
        }
        phases.mark("audio");

        if audio_failed || ((self.in_contest() || karaoke) && !audio_started) {
            self.refuse_song("This song's audio can't be played. Choose another song.");
            return;
        }
        let video = match prepared {
            Some(prepared) => Some(prepared.slot),
            None => video_path.clone().map(|p| {
                self.song_videos
                    .open(p, clock.clone(), video_gap_ms, start_ms)
            }),
        };
        phases.mark("video open");
        let num_players = match karaoke {
            true => 0,
            false => self.game.session.num_players.max(1),
        };
        let mut mic = match karaoke {
            // It never listens.
            true => rsing_platform::mic::MicCapture::new(44100, 2048, 0),
            false => self.take_mic(num_players),
        };
        phases.mark("mic");
        let view = self.stage_view();
        let song_start::Stage { voices, mut show } = self.counting.take_stage(&song, view);
        show.start_hidden(self.hidden_parts());
        let difficulties = self.round_difficulties(parts.len());
        let mut engine = rsing_ui::GameplayEngine::with_voices(
            &song,
            &voices,
            &parts,
            44100,
            2048,
            clock,
            difficulties[0],
        );
        self.configure_engine(&mut engine);
        self.appoint_referee(&engine, &voices[0].model, &mut show);
        phases.mark("engine");
        let audio_duration_ms = if audio.duration_ms() > 0.0 {
            Some(audio.duration_ms())
        } else {
            None
        };
        let Range {
            end_ms, fades_out, ..
        } = Range::of(
            &song,
            &parts,
            &self.settings.singing,
            delay_ms,
            audio_duration_ms,
        );
        let names = self.game.players.names.clone();
        let length_ms = audio.duration_ms();
        self.stage_extras.reset_vocal_hint();
        self.set_the_stage(&audio, &engine, &voices, &mut show, length_ms);
        if fades_in {
            audio.set_volume(0.0);
        }

        // Only start the master clock once all gameplay consumers are ready.
        if audio_started {
            audio.start();
        }
        phases.mark("audio start");
        if self.in_contest() && !audio.is_playing() {
            mic.stop();
            self.contest_problem(party::NO_AUDIO, true);
            return;
        }
        self.ui_motion.start_revision = self.ui_motion.start_revision.wrapping_add(1);
        let mut recording = None;
        if !karaoke {
            recording = self.record_start(&song, &entry.category, &engine);
            self.start_voice_recording(&mic, &song, &names);
        }
        let mut session = Box::new(GameplaySession {
            song,
            voices,
            engine,
            audio,
            video,
            mic,
            num_players,
            names,
            recording,
            show,
            audio_duration_ms,
            audio_started,
            paused: false,
            playback: Playback {
                start_ms,
                end_ms,
                fades_out,
                came_in_ms: fades_in.then_some(start_ms),
                skippable: true,
                restartable: !self.in_contest(),
                video_file,
                video_path,
                video_gap_ms,
                ..Default::default()
            },
        });
        if karaoke {
            self.karaoke.queue.arrive();
            self.karaoke.shown_ms = 0.0;
            session.play_with_lead();
        }
        self.screen = Screen::Gameplay(session);
    }

    /// Natural completion: compute results and show the results screen.
    fn finish_song(&mut self) {
        let Screen::Gameplay(mut session) = std::mem::replace(&mut self.screen, Screen::None)
        else {
            return;
        };
        if self.game.session.karaoke {
            return self.finish_karaoke_song(&session);
        }
        session.engine.settle();
        if self.in_contest() && session.audio_started {
            if let Some(names) = self.unheard(&session) {
                self.ask_about_silence(session, names);
                return;
            }
        }
        self.accept_song(session);
    }

    fn accept_song(&mut self, mut session: Box<GameplaySession>) {
        if self.medley.enabled {
            self.finish_medley(session);
            return;
        }
        let completed =
            session.recording.is_none() || session.audio.reached_eof() || session.reached_end();
        // The last line may have ended since the last frame.
        let now_ms = session.audio.position_ms();
        let mut scores = session.engine.live_scores();
        self.contest.judge(&mut session, now_ms, &mut scores, true);
        // The results replay the decoded song instead of decoding it again.
        let decoded = session.audio.decoded();
        // The rest of the outro fades out below the start of that replay.
        session.audio.stop(Some(rsing_audio::FADE_OUT_MS));
        session.video.take();
        self.results = session.result_rows();
        self.finish_voice_recording(completed);
        if completed {
            self.log_round(&session);
        }
        self.game.finish_song();
        if self.in_contest() {
            if completed {
                self.finish_contest_round();
            } else {
                self.contest_problem(party::NO_AUDIO, true);
            }
        } else {
            if completed {
                self.record_open_round();
            }
            self.open_results();
        }
        // A failed contest song goes back to the round without a replay.
        self.results_media = (self.game.state == AppState::Results).then(|| {
            let video_path = self
                .game
                .selected_song()
                .filter(|_| self.settings.singing.video.while_singing())
                .and_then(|e| e.video.as_ref().map(|video| e.folder.join(video)))
                .filter(|p| p.is_file());
            self.open_results_media(
                video_path,
                session.playback.video_gap_ms,
                session.playback.start_ms,
                decoded,
                self.settings.collage_volume as f32 / 100.0,
            )
        });
        self.record_finish(&session, if completed { "completed" } else { "failed" });
        if !self.in_contest() {
            self.examine_delay(*session);
        }
    }

    /// Build the results background players; both are best-effort (a failed
    /// file/device just leaves that layer out).
    fn open_results_media(
        &self,
        video_path: Option<PathBuf>,
        video_gap_ms: f64,
        start_ms: f64,
        decoded: Option<Arc<rsing_audio::DecodedAudio>>,
        volume: f32,
    ) -> ResultsMedia {
        let clock = Arc::new(SongClock::new());
        clock.set_position_ms(start_ms);
        let video = video_path.as_ref().map(|p| {
            self.song_videos
                .open(p.clone(), clock.clone(), video_gap_ms, start_ms)
        });
        let audio = decoded.map(|decoded| {
            let mut player = AudioPlayer::new(Some(Arc::new(SongClock::new())));
            player.load_decoded(decoded);
            player.set_volume(0.0);
            player.seek_softly(start_ms);
            player.start();
            player
        });
        ResultsMedia {
            video,
            next_video: None,
            audio,
            video_path,
            video_gap_ms,
            start_ms,
            clock,
            volume,
            fade_start: None,
        }
    }

    /// Countdown or a running song, including Medley and Challenge. Pausing or
    /// leaving hands the display back to the system's idle settings.
    fn singing(&self) -> bool {
        match self.game.state {
            AppState::Countdown => true,
            AppState::Gameplay => {
                matches!(&self.screen, Screen::Gameplay(session) if !session.paused)
            }
            _ => false,
        }
    }

    /// Advance the results playback: fade the audio to the collage volume
    /// over 1500 ms; on audio end loop both layers from the top (no re-fade).
    /// Video-only songs loop by reopening when the buffer is done.
    fn tick_results_media(&mut self, dt_ms: f64) {
        let Some(media) = &mut self.results_media else {
            return;
        };
        let mut reopen = false;
        if let Some(audio) = &mut media.audio {
            let started = media.fade_start.get_or_insert_with(std::time::Instant::now);
            let frac = ((started.elapsed().as_secs_f64() * 1000.0) / 1500.0).min(1.0);
            audio.set_volume(media.volume * frac as f32);
            if audio.reached_eof() {
                // Audio finished → loop both from the top, in sync.
                audio.seek_softly(media.start_ms);
                audio.start();
                reopen = true;
            } else if !audio.is_playing() && !audio.recover() {
                // No output device: the video goes on alone.
                media.audio = None;
            }
        }
        media.clock.advance_ms(dt_ms);
        // A video plays forward only: loop it by reopening, and keep the last
        // picture until the new player is ready.
        if let Some((video, clock)) = &mut media.next_video {
            if !video.opening() {
                std::mem::swap(video, media.video.as_mut().expect("video that ended"));
                // The song went on while the video was opening.
                if let Some(audio) = &media.audio {
                    clock.set_position_ms(audio.position_ms());
                }
                media.clock = clock.clone();
                media.next_video = None;
            }
            return;
        }
        let ended = media
            .video
            .as_mut()
            .and_then(|v| v.ready())
            .is_some_and(|v| {
                !v.is_playing()
                    || (v.duration_ms > 0.0
                        && media.clock.position_ms() + media.video_gap_ms >= v.duration_ms)
            });
        // With audio, a shorter video waits for the song.
        reopen |= ended && media.audio.is_none();
        if let (true, Some(path)) = (reopen, media.video_path.clone()) {
            let clock = Arc::new(SongClock::new());
            clock.set_position_ms(media.start_ms);
            let video =
                self.song_videos
                    .open(path, clock.clone(), media.video_gap_ms, media.start_ms);
            media.next_video = Some((video, clock));
        }
    }

    /// Drop the results media (leaving the results screen); the audio fades out
    /// by itself.
    fn stop_results_media(&mut self) {
        self.results_media = None;
    }

    /// Start the paused song again. The interrupted attempt is recorded like a
    /// cancelled song.
    fn restart_song(&mut self) {
        let Some(entry) = self.game.selected_song() else {
            return;
        };
        let path = entry.txt_path.clone();
        let (decoded, song) = match &self.screen {
            Screen::Gameplay(session) if session.playback.restartable => {
                (session.audio.decoded(), session.song.clone())
            }
            _ => return,
        };
        self.reset_dialog_focus();
        let queue = std::mem::take(&mut self.karaoke.queue);
        self.abort_song();
        self.karaoke.queue = queue;
        self.game.sing_again();
        if let (Some(path), Some(decoded)) = (self.selected_audio_path(), decoded) {
            self.reuse_audio(path, decoded);
        }
        self.song_files.provide(path, song);
        if self.game.session.karaoke && self.song_audio.is_ready() {
            // Everybody knows what is sung, so its title does not come again.
            self.game.countdown_ms = 0.0;
        }
    }

    /// Spare a song that starts again the decoding, unless it has to become
    /// louder or quieter: the samples contain that already.
    fn reuse_audio(&mut self, path: PathBuf, decoded: Arc<rsing_audio::DecodedAudio>) {
        if self.song_matched == self.settings.singing.match_loudness {
            self.song_audio.provide(path, decoded);
        }
    }

    /// Confirmed abort (leave dialog): stop media and return to the screen
    /// where the song was chosen, without results.
    fn abort_song(&mut self) {
        if self.game.session.karaoke {
            return self.leave_karaoke_song();
        }
        if let Screen::Gameplay(mut session) = std::mem::replace(&mut self.screen, Screen::None) {
            if self.medley.enabled {
                session.mic.stop();
                self.leave_medley(None, false);
                return;
            }
            if !self.closing_window && self.abandoned_round_counts(&session) {
                self.record_finish(&session, "completed");
                self.finish_voice_recording(false);
                session.mic.stop();
                return;
            }
            self.record_finish(&session, "aborted");
            self.finish_voice_recording(false);
            session.mic.stop();
        }
        if !self.return_to_open_mic() {
            self.game.state = self.song_selection_state();
        }
    }

    fn draw(&mut self) {
        let draw_started = std::time::Instant::now();
        self.update_gamepads();
        self.prepare_medley();
        self.poll_library();
        self.poll_statistics();
        self.poll_tools();
        self.update_editor();
        self.update_pointer_cursor();
        self.hit_regions.clear();
        self.hit_screen = None;
        // Real elapsed time drives the countdown (and other animation), not a
        // fixed per-redraw increment.
        let dt_ms = self
            .last_draw
            .replace(std::time::Instant::now())
            .map_or(16.6, |t| t.elapsed().as_secs_f64() * 1000.0);
        self.app_time_ms += dt_ms;
        self.statistics.ui.wait(dt_ms);
        self.follow_stats();
        if self.game.state == AppState::ModelTest && self.model_test.occluded {
            return;
        }

        if self.game.state == AppState::Splash {
            self.splash.tick(dt_ms);
            if self.splash.done {
                self.enter_main_menu();
            }
        }
        self.song_audio.poll();
        self.tick_start(dt_ms);

        // Every authored color constant is a stable design token. Resolve it
        // through the selected base palette plus the current screen override
        // before emitting this frame's draw lists.
        let screen = match self.help {
            Some(_) => "settings",
            None => theme_screen(self.game.state),
        };
        rsing_render::set_active_palette(
            self.theme_catalog.palette_for(&self.settings.theme, screen),
        );
        if self.model_test.costume != self.settings.theme {
            self.model_test.costume.clone_from(&self.settings.theme);
        }

        // --- gameplay update (mic + finish detection), no renderer borrows ---
        // Frozen while user-paused or while the leave dialog is open.
        let gameplay_screen_active = self.game.state == AppState::Gameplay;
        let stage_view = self.stage_view();
        if !self.on_stage() {
            self.hidden = Default::default();
        }
        let hidden_parts = self.hidden_parts();
        let sheet_mode = self.sheet_mode();
        let medley_pause_ms = self.medley_pause_ms();
        self.follow_phones(dt_ms);
        self.follow_open_mic(dt_ms);
        self.follow_saved_page();
        self.keep_contest();
        self.contest_devices();
        self.follow_song_mics();
        if let Some(room) = self.phone_desk.room() {
            if !gameplay_screen_active
                || !matches!(&self.screen,Screen::Gameplay(s) if !s.paused && s.runs())
            {
                room.stop_reference();
            }
        }
        let (video_ms, live_scores, should_finish) =
            if matches!(self.game.state, AppState::Gameplay | AppState::ConfirmExit)
                || self.song_rests()
            {
                if let Screen::Gameplay(session) = &mut self.screen {
                    let on_stage = gameplay_screen_active && !session.paused;
                    if on_stage {
                        session.wait_for_words(dt_ms);
                        session.engine.observe_mics(&session.mic.states());
                    }
                    let gameplay_running = on_stage && session.runs();
                    if gameplay_running {
                        let packet = session.audio.take_reference();
                        session.engine.reference(&packet);
                        if let Some(room) = self.phone_desk.room() {
                            let remote = session.mic.remote();
                            let assigned =
                                session.playback.echo_inputs.iter().zip(remote).filter_map(
                                    |(input, phone)| {
                                        input
                                            .as_ref()
                                            .filter(|_| phone)
                                            .map(|(name, _)| name.as_str())
                                    },
                                );
                            room.publish_reference(&packet, session.audio.position_ms(), assigned);
                        }
                        let sound = session.mic.read_blocks();
                        #[cfg(test)]
                        let sound = promo_film::sung(session).unwrap_or(sound);
                        session.hear_inputs(&sound);
                    } else {
                        session.drain_pause();
                    }
                    if gameplay_running {
                        let clock_ms = session.audio.position_ms();
                        let loud = self.contest.silence.volume(clock_ms);
                        session.trim(&self.settings.singing, &self.song_videos, loud);
                        session.audio.recover();
                    }
                    let clock_ms = session.audio.position_ms();
                    let mut live = session.engine.live_scores();
                    let judging = gameplay_running && !session.resuming();
                    let decided = self.contest.judge(session, clock_ms, &mut live, judging);
                    // Natural end: play the outro — the song ends only once the
                    // audio finished (or died early); no-audio songs finish
                    // immediately instead of hanging without a clock driver.
                    let done = if !gameplay_running {
                        false
                    } else if decided {
                        // By the rule of the mode, before the song is over.
                        session.playback.outro_skipped = true;
                        true
                    } else if session.audio_started {
                        !session.audio.is_playing()
                            || session.reached_end()
                            || self.medley.is_over(clock_ms, medley_pause_ms)
                    } else {
                        true
                    };
                    if on_stage {
                        // A window without the focus is still seen, as on a second screen.
                        let hidden = self.model_test.occluded;
                        session.show.set_view(stage_view);
                        session.show.set_hidden(hidden_parts);
                        let offset_ms = self.settings.picture_offset_ms;
                        session.show.set_picture_offset(offset_ms);
                        session.show.streaks = self.settings.show_streaks;
                        if !session.resuming() {
                            session.present(dt_ms, &live, hidden);
                        }
                    }
                    // Scoring used the exact position; pictures and lyrics move
                    // evenly between two audio buffers.
                    (Some(session.audio.display_ms()), Some(live), done)
                } else {
                    (None, None, false)
                }
            } else {
                (None, None, false)
            };
        // Notes, lyrics and lights may run ahead of a television that shows the
        // picture late. The video has the same offset in its gap.
        let offset_ms = self.settings.picture_offset_ms;
        let clock_ms = video_ms.map(|ms| {
            let stage_ms = match &self.screen {
                Screen::Gameplay(session) => session.playback.stage_ms(ms),
                Screen::None => ms,
            };
            rsing_ui::mic_test::picture_time_ms(stage_ms, offset_ms)
        });
        if should_finish {
            self.finish_song();
        }
        let listening = self.editor.as_ref().is_some_and(|editor| editor.plays());
        self.display_awake.set(self.singing() || listening);
        self.update_microphones(dt_ms);
        // The disc takes its time where a song does. Behind the wait for the next picture
        // it would be up to a frame ahead, and the test would find another offset.
        let test_disc = self
            .pitch_test
            .as_ref()
            .and_then(|session| session.flash(&self.settings));
        self.update_camera(dt_ms);
        self.record_voices();
        self.update_stage_extras(dt_ms);

        // --- results background playback ---
        if self.game.state == AppState::Results {
            self.tick_results_media(dt_ms);
        }

        // Song-select preview owns no application state: changing selection
        // increments its epoch, leaving the screen retires media immediately.
        let show_collage = self.shows_collage();
        self.poll_panels();
        self.poll_demucs();
        self.update_song_select(dt_ms.min(100.0));
        self.song_preview.wish = self.preview_wish();
        let preview_entry = if self.browsing.held.flying() {
            None
        } else if self.game.state == AppState::SongSelect {
            self.song_select
                .selected(&self.game.library)
                .and_then(|index| self.game.library.get(index))
                .cloned()
        } else {
            self.contest_preview().cloned()
        };
        let preview_entry = preview_entry.map(|mut entry| {
            if !self.settings.singing.video.in_preview() {
                entry.video = None;
            }
            entry
        });
        self.song_preview.update(preview_entry.as_ref(), dt_ms);
        if let Some(challenge) = self.contest.challenge_mut() {
            let audio_ms = preview_entry
                .as_ref()
                .and_then(|entry| self.song_preview.audio_position_ms(&entry.txt_path));
            challenge.update_preview_position(audio_ms, dt_ms);
        }
        if self.game.state == AppState::SongSelect {
            if let Some((samples, sample_rate)) = self.song_preview.visualizer() {
                self.equalizer.update(Some(&samples), sample_rate);
            } else {
                self.equalizer.update(None, 0);
            }
        }

        let motion_policy = rsing_ui::motion::MotionPolicy {
            mode: self.settings.motion_mode,
        };
        rsing_ui::motion::set_policy(motion_policy);
        let motion_paused = matches!(&self.screen,Screen::Gameplay(s) if s.paused);
        let layout = self.view_size().map_or(0, |size| {
            (u64::from(size.width) << 32) | u64::from(size.height)
        });
        self.ui_motion.update(
            self.game.state,
            (motion_paused && !self.song_rests())
                || self.panel_open()
                || self.setting_list_open()
                || self.mic_transfer_open(),
            layout,
            dt_ms,
            self.model_test.occluded,
            motion_policy,
        );
        // A Challenge moves only on its own pages.
        let moves = self.contest.challenge().is_none()
            || matches!(
                self.game.state,
                AppState::ChallengeRound | AppState::ChallengeTable
            );
        if let Some(game) = self.contest.game.as_mut().filter(|_| moves) {
            let shown_ms = game.presentation_ms();
            if motion_policy.reduced() {
                *shown_ms = 60_000.;
            }
            *shown_ms = (*shown_ms + self.ui_motion.dt).min(60_000.0);
        }

        self.ui_motion.countdown.observe(
            (self.game.state == AppState::Countdown).then_some(self.game.countdown_ms),
            (self.game.state == AppState::Gameplay).then_some(self.ui_motion.start_revision),
        );
        if motion_policy.reduced() {
            self.ui_motion.countdown.settle();
        }
        self.observe_sounds();
        let page_key = match self.game.state {
            // The title and the tabs of the statistics stay, so nothing moves.
            AppState::Profiles => {
                (self.statistics.profile_page as u64) << 2
                    | u64::from(self.statistics.profile_creating) << 1
                    | u64::from(self.statistics.profile_delete_target.is_some())
                    | u64::from(self.statistics.profile_pending_delete.is_some()) << 32
            }
            AppState::ChallengeRound | AppState::ChallengeTable => self
                .contest
                .challenge()
                .map_or(0, |c| (c.rounds.len() as u64) << 32 | c.completed as u64),
            AppState::Party => self.contest.page_key(),
            _ => 0,
        };
        if self.ui_motion.content(page_key) {
            self.pointer.cancel();
        }
        rsing_ui::motion::begin_frame();
        let stage_role = match self.game.state {
            AppState::SongSelect | AppState::ChallengeRound => rsing_ui::stage::StageRole::Preview,
            AppState::Party | AppState::ChallengeTable if self.contest_preview().is_some() => {
                rsing_ui::stage::StageRole::Preview
            }
            // The count-in already shows the stage of the song.
            AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit => {
                rsing_ui::stage::StageRole::Singing
            }
            AppState::Results => rsing_ui::stage::StageRole::Results,
            AppState::Stats
            | AppState::Settings
            | AppState::ConfirmCanti
            | AppState::ConfirmReset
            | AppState::Profiles
            | AppState::PitchTest
            | AppState::Editor
            | AppState::ConfirmEditor
            | AppState::Converter
            | AppState::ChartCheck => rsing_ui::stage::StageRole::Data,
            _ => rsing_ui::stage::StageRole::Menu,
        };
        let song = match (clock_ms, &self.screen) {
            (Some(ms), Screen::Gameplay(session))
                if !motion_paused && self.game.state != AppState::ConfirmExit =>
            {
                Some(rsing_ui::singing::stage_show(
                    session.engine.sung(&session.voices),
                    &session.show,
                    session.num_players,
                    ms,
                ))
            }
            _ => None,
        };
        rsing_ui::stage::publish(rsing_ui::stage::StageFrame {
            time_ms: self.ui_motion.stage_time,
            opening_ms: self.ui_motion.countdown.opening_age_ms(),
            role: stage_role,
            policy: motion_policy,
            song,
        });
        self.update_mascot(self.ui_motion.dt, preview_entry.as_ref());

        rsing_ui::i18n::set_language(self.settings.language);
        let now_ms = self.app_time_ms;

        if let Some(size) = self.view_size() {
            self.background_collage.update(
                &self.game.library,
                self.settings.background_mode == "collage",
                self.settings.collage_count as usize,
                if self.demucs_listening() {
                    0.0
                } else {
                    self.open_mic.music() * self.settings.collage_volume as f32 / 100.0
                },
                self.settings.collage_tenure as f64 * 1_000.0,
                show_collage,
                now_ms,
                dt_ms,
                size.width.max(1) as f64,
                size.height.max(1) as f64,
            );
        }

        // --- disjoint field borrows for rendering ---
        let gameplay_controls = self.gameplay_controls();
        let round_difficulty = match &self.screen {
            Screen::Gameplay(session) => {
                rsing_ui::difficulty::round_label(session.engine.difficulties())
            }
            _ => "",
        };
        let count_in_levels = self.round_difficulties(self.game.session.num_players.max(1));
        let retro = self.settings.singing.screen == rsing_library::SingScreen::Retro;
        let pause = self.update_pause(dt_ms);
        let written = self.letters_text();
        self.song_pictures.look = self.video_look();
        self.update_neighbors();
        let open_mic_party = self.open_mic_party();
        let contest_options = match self.game.state {
            AppState::Party | AppState::ChallengeSetup => self.shown_contest_options(),
            _ => Default::default(),
        };
        let results_steps = self.results_steps();
        let results_destination = self.results_destination();
        let App {
            window,
            renderer,
            image_renderer,
            text,
            surface,
            game,
            screen,
            video_renderer,
            results,
            splash,
            main_menu,
            settings_page,
            model_test,
            song_select,
            covers,
            pitch_test,
            results_media,
            equalizer,
            song_preview,
            background_collage,
            song_files,
            song_pictures,
            counting,
            setup_mic,
            ..
        } = self;
        let around = panels::Surroundings {
            library: &game.library,
            root: &self.library_root,
            folders: &self.settings.song_folders,
            reading: self.library_reading.is_some(),
            imported: self.statistics.imported,
        };
        let panel_view = self
            .panels
            .over(game.state)
            .then(|| self.panels.view(&around))
            .flatten();
        let Some(renderer) = renderer.as_mut() else {
            return;
        };
        let Some(text) = text else { return };
        let size = window.as_ref().map(|window| window.inner_size());
        let picture = size.and_then(|size| {
            let size = [size.width, size.height];
            self.tools
                .picture(renderer.gpu(), self.surface_format, size)
        });
        let window = window.as_deref().zip(surface.as_ref());
        let Some(frame) = picture.or_else(|| {
            Canvas::next(
                window,
                &renderer.gpu().device,
                self.surface_format,
                &mut self.whole_frames,
                &mut self.frame_stats,
            )
        }) else {
            return;
        };
        let view = frame
            .texture()
            .create_view(&wgpu::TextureViewDescriptor::default());
        let target = Target::from_texture(&view, frame.texture());
        let (w, h) = (target.width, target.height);
        let (wf, hf) = (w as f32, h as f32);

        // --- video pass (behind the UI) ---
        {
            let gpu = renderer.gpu();
            text.atlas.begin_frame(&gpu.device, &gpu.queue);
            covers.begin_frame(gpu, dt_ms);
        }
        if let Some(open) = &mut self.help {
            let now = self.pointer_epoch.elapsed();
            let pointer = self.pointer.position.filter(|_| self.pointer.visible(now));
            let images = image_renderer.as_mut();
            self.hit_regions = open.draw(pointer, renderer, images, text, &target);
            self.hit_screen = Some(game.state);
            draw_phones(
                &self.phone_desk,
                renderer,
                text,
                &target,
                &mut self.hit_regions,
            );
            draw_letters(&self.gamepad, &written, renderer, text, &target);
            self.tools.draw(&frame, renderer, text, &target, [wf, hf]);
            frame.present(renderer.gpu());
            return;
        }
        let mut video_drawn = false;
        if show_collage {
            let mut base = DrawList::new();
            rsing_ui::background::draw_background(&mut base, wf, hf, now_ms);
            for decoration in background_collage.decorations(wf, hf) {
                let color = match decoration.color_index {
                    1 => ACCENT2,
                    2 => rsing_render::GOLD,
                    _ => ACCENT,
                };
                base.circle(
                    decoration.rect[0],
                    decoration.rect[1],
                    decoration.rect[2],
                    color.with_alpha(22.0 / 255.0),
                );
            }
            rsing_ui::starlight::screen_decoration(
                &mut base,
                game.state,
                self.player_select.num_players,
                wf,
                hf,
            );
            renderer.render(&mut text.atlas, &target, Some(BG), &base);

            let gpu = renderer.gpu();
            let frames = background_collage.frames(wf, hf);
            let vr = video_renderer.as_mut().expect("video renderer");
            for item in &frames {
                vr.draw_cover_circle_alpha(gpu, &target, &item.frame, item.rect, item.alpha);
            }
            let mut rings = DrawList::new();
            for item in frames.iter().filter(|item| item.foreground) {
                rings.circle_glow(item.rect[0], item.rect[1], item.rect[2], ACCENT, 0.5);
                rings.circle_stroke(item.rect[0], item.rect[1], item.rect[2], 3.0, ACCENT);
            }
            renderer.render(&mut text.atlas, &target, None, &rings);
            video_drawn = true;
        } else if matches!(
            game.state,
            AppState::SongSelect | AppState::ChallengeRound | AppState::Party
        ) {
            if let Some((vframe, alpha)) = song_preview.frame() {
                // Preview fades over the same animated background used while
                // it is loading; this pass precedes both video and covers.
                let mut base = DrawList::new();
                rsing_ui::background::draw_background(&mut base, wf, hf, now_ms);
                base.items
                    .retain(|i| i.params[0] != rsing_render::draw::KIND_SOFT_BEAM);
                renderer.render(&mut text.atlas, &target, Some(BG), &base);
                let gpu = renderer.gpu();
                let vr = video_renderer.as_mut().expect("video renderer");
                vr.draw_cover_alpha(gpu, &target, &vframe, [0.0, 0.0, wf, hf], alpha);
                // Tint only the preview background. This pass must happen
                // before cover images and UI; in the UI list it would also
                // darken the carousel covers. Using the theme background
                // keeps the foreground palette readable in both light and
                // dark themes.
                if !self.jukebox.on() {
                    let mut preview_tint = DrawList::new();
                    let tint = BG.with_alpha(150.0 / 255.0 * alpha);
                    preview_tint.rrect(0.0, 0.0, wf, hf, 0.0, tint);
                    renderer.render(&mut text.atlas, &target, None, &preview_tint);
                }
                video_drawn = true;
            }
        } else if matches!(
            game.state,
            AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit
        ) {
            let video = match (video_ms, &mut *screen) {
                (Some(clock), Screen::Gameplay(session)) => {
                    session.video_layer(clock, game.state == AppState::Gameplay && !session.paused)
                }
                _ => None,
            };
            let video = self.song_camera.layer().or(video);
            let layers = song_pictures::Layers {
                renderer,
                images: image_renderer.as_mut(),
                videos: video_renderer.as_mut(),
                text,
                target: &target,
            };
            let (dt, time) = (self.ui_motion.dt, self.ui_motion.stage_time);
            video_drawn = song_pictures.draw_behind(video, dt, time, layers);
        } else if game.state == AppState::Results {
            let gpu = renderer.gpu();
            if let Some(media) = results_media.as_mut() {
                if let Some(video) = media.video.as_mut().and_then(|v| v.ready()) {
                    if let Some(vframe) = video.frame_for(media.clock.position_ms()) {
                        let vr = video_renderer.as_mut().expect("video renderer");
                        vr.draw_cover(gpu, &target, BG, &vframe, [0.0, 0.0, wf, hf]);
                        video_drawn = true;
                    }
                }
            }
        }

        // --- UI pass ---
        let gpu = renderer.gpu();
        let mut background = DrawList::new();
        if video_drawn
            && !self.jukebox.on()
            && matches!(
                game.state,
                AppState::SongSelect | AppState::ChallengeRound | AppState::Party
            )
        {
            if let Some(stage) = rsing_ui::stage::current() {
                rsing_ui::stage::draw_stage(&mut background, stage, wf, hf);
            }
        }
        // Gameplay owns its fallback background because the same draw model is
        // used by headless/GPU tests. Every other screen without a video
        // shares the same animated background. Keep it separate from the UI
        // list so song covers can be composited between both layers.
        if !video_drawn && !matches!(game.state, AppState::Gameplay | AppState::ConfirmExit) {
            rsing_ui::background::draw_background(&mut background, wf, hf, now_ms);
            rsing_ui::starlight::screen_decoration(
                &mut background,
                game.state,
                self.player_select.num_players,
                wf,
                hf,
            );
        }

        let mut list = DrawList::new();
        // Place and visibility of the song's cover; it lies over the list.
        let mut song_cover: Option<(Rect, f32)> = None;
        let mut pause_cover: Option<(Rect, f32)> = None;
        let mut settings_icons = rsing_ui::settings_page::CantiIcons::default();
        let mut editor_video = None;
        if video_drawn && game.state == AppState::Results {
            if let Some(stage) = rsing_ui::stage::current() {
                rsing_ui::stage::draw_stage(&mut list, stage, wf, hf);
            }
        }
        match game.state {
            AppState::Stats => {
                let hits = &mut self.hit_regions;
                rsing_ui::stats::draw(&self.statistics.ui, gpu, text, &mut list, wf, hf, hits);
                if let Some(view) = &panel_view {
                    rsing_ui::list_panel::draw(view, gpu, text, &mut list, wf, hf, hits);
                }
            }
            AppState::Profiles => stats::draw_profiles(
                &self.statistics,
                gpu,
                text,
                &mut list,
                wf,
                hf,
                &mut self.hit_regions,
            ),
            AppState::Splash => draw_splash(splash, gpu, text, &mut list, wf, hf),
            AppState::Medley => medley::draw(
                &self.medley,
                &self.settings,
                &game.library,
                gpu,
                text,
                &mut list,
                wf,
                hf,
                &mut self.hit_regions,
            ),
            AppState::MainMenu => {
                rsing_ui::starlight::menu(
                    main_menu,
                    &pad::hint("Up/Down = choose   Enter = select   Esc = quit"),
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
                let (s, hits) = (rsing_ui::viewport_scale(wf, hf), &mut self.hit_regions);
                let (right, y) = (wf * 0.93, 30.0 * s);
                rsing_ui::help::draw::opener(right, y, gpu, text, &mut list, s, hits);
            }
            AppState::SingMenu | AppState::PartyMenu => {
                let page = if game.state == AppState::SingMenu {
                    &self.sing_menu
                } else {
                    &self.party_menu
                };
                rsing_ui::mode_cards::draw(
                    page,
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
            }
            AppState::ChallengeSetup => {
                let scale = rsing_ui::viewport_scale(wf, hf);
                let mut canvas = rsing_ui::stats::Canvas {
                    gpu,
                    text,
                    list: &mut list,
                    hits: &mut self.hit_regions,
                    scale,
                    left: (wf - 1280.0 * scale) / 2.0,
                };
                let inactive = !contest_options.modes.is_empty()
                    && contest_options
                        .playable_modes(self.contest.conditions(&contest_options))
                        .is_empty();
                let warning = self
                    .contest
                    .notice
                    .or(inactive.then_some("None of the selected modes are available."));
                rsing_ui::challenge_screen::setup_page(
                    &self.challenge_setup,
                    self.contest.microphones,
                    &self.contest.phones,
                    warning,
                    &mut canvas,
                );
            }
            AppState::ChallengeRound
            | AppState::ChallengeTable
            | AppState::ConfirmChallengeExit => {
                if let Some(contest) = &self.contest.game {
                    let scale = rsing_ui::viewport_scale(wf, hf);
                    let mut canvas = rsing_ui::stats::Canvas {
                        gpu,
                        text,
                        list: &mut list,
                        hits: &mut self.hit_regions,
                        scale,
                        left: (wf - 1280.0 * scale) / 2.0,
                    };
                    let view = self
                        .contest
                        .round_view(contest, &game.library, Some(song_preview));
                    view.draw(game.state != AppState::ChallengeRound, &mut canvas);
                }
                if game.state == AppState::ConfirmChallengeExit {
                    draw_confirmation(AppState::ConfirmChallengeExit, gpu, text, &mut list, wf, hf);
                }
            }
            AppState::ContestBreak => {
                let scale = rsing_ui::viewport_scale(wf, hf);
                if let Some(game) = &self.contest.game {
                    self.intermission.page.draw(
                        game,
                        &mut rsing_ui::stats::Canvas {
                            gpu,
                            text,
                            list: &mut list,
                            hits: &mut self.hit_regions,
                            scale,
                            left: (wf - 1280.0 * scale) / 2.0,
                        },
                    );
                }
            }
            AppState::SavedGame => {
                if let Some(page) = &self.saved_page {
                    let scale = rsing_ui::viewport_scale(wf, hf);
                    let mut canvas = rsing_ui::stats::Canvas {
                        gpu,
                        text,
                        list: &mut list,
                        hits: &mut self.hit_regions,
                        scale,
                        left: (wf - 1280.0 * scale) / 2.0,
                    };
                    rsing_ui::saved_page::draw(page, &mut canvas);
                }
            }
            AppState::OpenMic => {
                let scale = rsing_ui::viewport_scale(wf, hf);
                let scene = rsing_ui::open_mic::Scene {
                    mode: &self.open_mic.page,
                    picture: self.phone_desk.phones().map(|phones| phones.picture()),
                    party: &open_mic_party,
                };
                let mut canvas = rsing_ui::stats::Canvas {
                    gpu,
                    text,
                    list: &mut list,
                    hits: &mut self.hit_regions,
                    scale,
                    left: (wf - 1280.0 * scale) / 2.0,
                };
                rsing_ui::open_mic::draw(&scene, &mut canvas);
            }
            AppState::Party | AppState::ConfirmPartyExit => {
                party::draw(
                    &self.contest,
                    &contest_options,
                    Some(song_preview),
                    &game.library,
                    self.settings.background_mode == "collage",
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
                if game.state == AppState::ConfirmPartyExit {
                    draw_confirmation(AppState::ConfirmPartyExit, gpu, text, &mut list, wf, hf);
                } else if let Some(view) = &panel_view {
                    rsing_ui::list_panel::draw(
                        view,
                        gpu,
                        text,
                        &mut list,
                        wf,
                        hf,
                        &mut self.hit_regions,
                    );
                }
            }
            AppState::ModelTest => {
                model_test.draw_ui(gpu, text, &mut list, wf, hf, &mut self.hit_regions);
            }
            AppState::Settings | AppState::ConfirmCanti | AppState::ConfirmReset => {
                settings_icons = rsing_ui::settings_page::draw(
                    settings_page,
                    &self.settings,
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
                if game.state != AppState::Settings {
                    draw_confirmation(game.state, gpu, text, &mut list, wf, hf);
                } else if let Some(view) = &panel_view {
                    let hits = &mut self.hit_regions;
                    rsing_ui::list_panel::draw(view, gpu, text, &mut list, wf, hf, hits);
                }
            }
            AppState::PitchTest => {
                if let Some(session) = pitch_test {
                    microphones::draw_pitch_test(
                        &session.state,
                        &self.settings,
                        test_disc,
                        session.delay_card().as_ref(),
                        gpu,
                        text,
                        &mut list,
                        wf,
                        hf,
                        &mut self.hit_regions,
                    );
                    if let Some(request) = session.state.transfer() {
                        microphones::draw_transfer(
                            request,
                            self.dialog_focus,
                            gpu,
                            text,
                            &mut list,
                            wf,
                            hf,
                            &mut self.hit_regions,
                        );
                    }
                } else {
                    game.state = AppState::Settings;
                }
            }
            AppState::PlayerSelect => player_setup::draw_player_select(
                &self.player_select,
                self.panels.next_song.is_some(),
                &rsing_ui::difficulty::of_players(&self.settings, self.player_select.num_players),
                self.setup_mic.as_ref(),
                gpu,
                text,
                &mut list,
                wf,
                hf,
                &mut self.hit_regions,
            ),
            AppState::SongSelect => {
                let browser_w = if self.medley.enabled {
                    wf * medley::BROWSER_FRACTION
                } else {
                    wf
                };
                // Advance the carousel easing for the visible set.
                let visible_len = song_select.visible_indices().len();
                let wraps = rsing_ui::carousel_wraps(visible_len, browser_w, hf);
                song_select.carousel.tick(
                    self.ui_motion.clock.now_ms(),
                    song_select.cursor,
                    visible_len,
                    wraps,
                );
                if rsing_ui::motion::policy().reduced() {
                    song_select.carousel.scroll = song_select.cursor as f64;
                }
                let selected = song_select.selected(&game.library);
                self.browsing.rest(selected, self.ui_motion.dt);
                let selected = selected.and_then(|i| game.library.get(i));
                if self.ui_motion.captions.update(selected, song_select) {
                    self.pointer.cancel();
                }
                self.ui_motion
                    .carousel
                    .select(self.ui_motion.captions.revision(), song_select.cursor);
                if self.browsing.held.flying() {
                    self.ui_motion.carousel.show_at_once();
                }
                let mut distance = song_select.cursor as f64 - song_select.carousel.scroll;
                if wraps && visible_len > 0 {
                    distance = (distance + visible_len as f64 / 2.).rem_euclid(visible_len as f64)
                        - visible_len as f64 / 2.;
                }
                self.ui_motion.carousel.advance(
                    self.ui_motion.dt,
                    distance,
                    rsing_ui::motion::policy(),
                );
                if self
                    .ui_motion
                    .carousel
                    .metadata_pose(false, rsing_ui::motion::policy())
                    .alpha
                    == 0.
                {
                    self.ui_motion.captions.previous = None;
                }
                let playing = selected.filter(|_| self.jukebox.on());
                let mut card_layers = if let Some(song) = playing {
                    let video = song_preview.frame().map_or(0.0, |(_, alpha)| alpha);
                    let hits = &mut self.hit_regions;
                    let jukebox = &self.jukebox;
                    jukebox::draw(
                        jukebox, song, video, covers, gpu, text, &mut list, wf, hf, hits,
                    )
                } else {
                    song_select::draw_song_select(
                        &song_select::SongSelectView {
                            library: &game.library,
                            state: song_select,
                            settings: &self.settings,
                            history: self.statistics.songs.as_ref(),
                            browsing: &self.browsing,
                            root: &self.library_root,
                            reading: self.library_reading.is_some(),
                            edit_hint: self.editor_setup.song_list_hint(),
                            leaders: self.statistics.leaders_of(selected, &self.settings),
                            karaoke: game.session.karaoke,
                            eq_levels: &equalizer.levels,
                            motion: Some((&self.ui_motion.captions, &self.ui_motion.carousel)),
                        },
                        covers,
                        gpu,
                        text,
                        &mut list,
                        browser_w,
                        hf,
                        &mut self.hit_regions,
                    )
                };

                if playing.is_none() {
                    mouse::draw_controls(
                        game.state,
                        Default::default(),
                        false,
                        self.dialog_focus,
                        &self.settings.difficulty,
                        gpu,
                        text,
                        &mut list,
                        browser_w,
                        hf,
                        &mut self.hit_regions,
                    );
                }
                if self.medley.enabled {
                    for hit in &mut self.hit_regions {
                        hit.rect.w = hit.rect.w.min((browser_w - hit.rect.x).max(0.0));
                    }
                    medley::draw_queue(
                        &self.medley,
                        &game.library,
                        gpu,
                        text,
                        &mut list,
                        wf,
                        hf,
                        &mut self.hit_regions,
                    );
                } else if playing.is_none() {
                    stats::draw_save_status(
                        self.statistics.status(),
                        rsing_render::TEXT_DIM,
                        gpu,
                        text,
                        &mut list,
                        wf,
                        hf,
                    );
                }
                if let Some(view) = &panel_view {
                    let hits = &mut self.hit_regions;
                    rsing_ui::list_panel::draw(view, gpu, text, &mut list, wf, hf, hits);
                }
                let now = self.pointer_epoch.elapsed();
                let hovered = mouse::hovered(&self.pointer, now, &self.hit_regions, wf, hf);
                let held = self.pointer.pressed();
                let dialog =
                    self.ui_motion
                        .finish(&mut list, &mut self.hit_regions, hovered, held, wf, hf);
                let pose = self.ui_motion.entry.pose(0, rsing_ui::motion::policy());
                for card in &mut card_layers {
                    card.chrome.present_since(
                        0,
                        pose.offset
                            .map(|v| (v * rsing_ui::viewport_scale(wf, hf)).round()),
                        pose.alpha,
                    );
                    if let Some(image) = &mut card.image {
                        image.rect[0] +=
                            (pose.offset[0] * rsing_ui::viewport_scale(wf, hf)).round();
                        image.rect[1] +=
                            (pose.offset[1] * rsing_ui::viewport_scale(wf, hf)).round();
                        image.alpha *= pose.alpha;
                    }
                }
                self.hit_screen = Some(game.state);
                // Compose card by card from back to front. Drawing all covers
                // and then all chrome would let an earlier card's border or
                // shade clip any later overlapping card.
                renderer.render(
                    &mut text.atlas,
                    &target,
                    if video_drawn { None } else { Some(BG) },
                    &background,
                );
                for card in &card_layers {
                    if let (Some(image_renderer), Some(image)) =
                        (image_renderer.as_mut(), card.image.as_ref())
                    {
                        image_renderer.draw(&target, None, std::slice::from_ref(image));
                    }
                    renderer.render(&mut text.atlas, &target, None, &card.chrome);
                }

                let prefs = &self.settings.singing;
                self.stage_extras
                    .draw(prefs, renderer.gpu(), text, &mut list, wf, hf);
                renderer.render(&mut text.atlas, &target, None, &list);
                if game.state != AppState::ModelTest {
                    if let Some(ambient) = self.mascot.frame(wf, hf) {
                        let mut props = DrawList::new();
                        ambient.draw_props(&mut props);
                        renderer.render(&mut text.atlas, &target, None, &props);
                        model_test.draw_ambient(renderer.gpu(), &target, &ambient);
                    }
                }
                if !dialog.items.is_empty() {
                    renderer.render(&mut text.atlas, &target, None, &dialog);
                }
                draw_phones(
                    &self.phone_desk,
                    renderer,
                    text,
                    &target,
                    &mut self.hit_regions,
                );
                draw_letters(&self.gamepad, &written, renderer, text, &target);
                self.tools.draw(&frame, renderer, text, &target, [wf, hf]);
                frame.present(renderer.gpu());
                return;
            }
            AppState::Countdown if game.session.karaoke => {
                let song = game.selected_song();
                let queue = &self.karaoke.queue;
                let card = rsing_ui::karaoke::TitleCard {
                    title: song.map_or("", |song| &song.title),
                    artist: song.map_or("", |song| &song.artist),
                    place: queue.place(),
                    more: queue.next().is_some(),
                    has_cover: song_pictures.has_cover(),
                    remaining_ms: game.countdown_ms,
                    waits: counting.waits(),
                    held: counting.paused,
                    age_ms: counting.age_ms(),
                };
                let hits = &mut self.hit_regions;
                song_cover =
                    karaoke::draw_title(&card, video_drawn, gpu, text, &mut list, wf, hf, hits);
            }
            AppState::Countdown => {
                let medley = self.medley.enabled;
                let range = if medley {
                    self.medley.ready.as_ref().map(medley::Prepared::range)
                } else {
                    let players = game.session.num_players;
                    let delay_ms = self.player_inputs.slowest_ms(&self.settings, players);
                    let (parts, prefs) = (game.session.parts(), &self.settings.singing);
                    song_files.range(&parts, prefs, delay_ms, self.song_audio.duration_ms())
                };
                let mut stage = counting.stage.take();
                let parts = game.session.parts();
                let voice_of = stage.as_ref().map(|s| s.voice_of(&parts));
                let voice_of = voice_of.unwrap_or_default();
                let part_names = stage.as_ref().map(|s| s.part_names(&parts));
                let part_names = part_names.unwrap_or_default();
                let duet = stage.as_ref().and_then(|s| counting.duet(s, &voice_of));
                let song = song_start::CountedSong::new(
                    game.selected_song(),
                    medley.then_some((self.medley.played, self.medley.total)),
                );
                let names = &game.players.names;
                let singers = song_start::singers(names, setup_mic.as_ref(), &part_names, counting);
                let scene = counting.scene(
                    &song,
                    &singers,
                    self.settings.lyrics_large,
                    song_pictures.has_cover(),
                    game.countdown_ms,
                    &self.ui_motion.countdown,
                );
                let scene = rsing_ui::count_in::CountIn {
                    duet,
                    own_sheets: song_start::own_sheets(sheet_mode, &voice_of),
                    retro: song_start::retro(
                        self.settings.singing.screen,
                        singers.len(),
                        &voice_of,
                    ),
                    ..scene
                };
                song_cover = Some(rsing_ui::count_in::cover(
                    singers.len(),
                    scene.remaining_ms,
                    scene.age_ms,
                    wf,
                    hf,
                ));
                song_start::draw(
                    &scene,
                    stage.as_mut().zip(range).map(|(stage, range)| {
                        let look = song_start::StageLook {
                            voice_of: &voice_of,
                            range,
                            age_ms: counting.stage_ms(),
                            difficulties: &count_in_levels,
                            difficulty: rsing_ui::difficulty::round_label(&count_in_levels),
                            mic_delay_ms: self
                                .player_inputs
                                .slowest_ms(&self.settings, voice_of.len()),
                            settings: &self.settings,
                            sheet_mode,
                        };
                        (stage, look)
                    }),
                    video_drawn,
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
                counting.stage = stage;
            }
            AppState::Gameplay | AppState::ConfirmExit => {
                if let Screen::Gameplay(session) = screen {
                    let singing = game.state == AppState::Gameplay && !session.paused;
                    let title_ms = self.medley.title_ms(&session.playback);
                    let age_ms = clock_ms.unwrap_or(0.0) - session.playback.start_ms;
                    // Number and title of a new excerpt would share one place.
                    let titled = singing && age_ms < title_ms;
                    let countdown = if session.playback.paused_at_ms.is_some() {
                        video_ms
                    } else {
                        clock_ms
                    };
                    let (run_up, lead_ms) =
                        session.entry(countdown.unwrap_or(0.0), singing && !titled);
                    let GameplaySession {
                        audio,
                        voices,
                        engine,
                        names,
                        show,
                        audio_duration_ms,
                        playback,
                        ..
                    } = &mut **session;
                    let view = rsing_ui::gameplay::GameplayView {
                        voice_of: engine.voice_of(),
                        feedback: Some(&engine.feedback),
                        mics: &engine.mics,
                        names,
                        scores: live_scores.as_deref().unwrap_or(&[]),
                        attainable: &self.contest.attainable(engine),
                        samples: &engine.judged,
                        note_hits: engine.note_hits(),
                        difficulties: engine.difficulties(),
                        mic_delay_ms: engine.mic_delay_ms(),
                        difficulty: round_difficulty,
                        audio_duration_ms: playback.end_ms.or(*audio_duration_ms),
                        playback_start_ms: Some(playback.start_ms),
                        // Animated fallback depends on an actually drawn
                        // frame, not merely an existing video object.
                        has_video: video_drawn,
                        can_skip: gameplay_controls.skip,
                        large_lyrics: self.settings.lyrics_large,
                        sheet_mode,
                        note_size: self.settings.note_size,
                        pitch_letters: self.settings.singing.pitch_letters,
                        continues_at_ms: run_up.filter(|_| playback.lead_in),
                        counted_ms: lead_ms,
                        points_stay: self.medley.is_sung(clock_ms.unwrap_or(0.0)),
                        vocal_level: gameplay_controls.vocals.level,
                        vocal_hint: if singing {
                            self.stage_extras
                                .vocal_hint(audio.active_vocal_status(), std::time::Instant::now())
                        } else {
                            Default::default()
                        },
                        ..rsing_ui::gameplay::GameplayView::new(voices)
                    };
                    let clock_ms = clock_ms.unwrap_or(0.0);
                    if gameplay_controls.karaoke {
                        self.karaoke.shown_ms += self.ui_motion.dt;
                        let mouse::GameplayControls { skip, next, .. } = gameplay_controls;
                        let buttons = rsing_ui::singing::karaoke_controls(
                            text,
                            skip,
                            next,
                            view.vocal_level,
                            wf,
                            hf,
                        );
                        rsing_ui::singing::draw_karaoke(
                            text,
                            gpu,
                            &mut list,
                            // The words are ahead of a song that waits for them.
                            clock_ms - playback.karaoke_wait_ms.unwrap_or(0.0),
                            &view,
                            buttons,
                            self.karaoke.entered(),
                            show,
                            wf,
                            hf,
                        );
                    } else {
                        rsing_ui::gameplay::draw_gameplay(
                            text, gpu, &mut list, clock_ms, &view, show, wf, hf,
                        );
                    }
                    if let Some(referee) = self.contest.referee() {
                        let overlay = rsing_ui::rules_screen::Overlay {
                            referee,
                            names,
                            next: &self.contest.next_singers(),
                            retro,
                        };
                        let large = self.settings.lyrics_large;
                        rsing_ui::rules_screen::draw_overlay(
                            &overlay, large, gpu, text, &mut list, wf, hf,
                        );
                    }
                    if titled {
                        let song = &voices[0].song;
                        song_cover = rsing_ui::count_in::draw_next_title(
                            &song.metadata.title,
                            &song.metadata.artist,
                            song_pictures.has_cover(),
                            (age_ms, title_ms),
                            retro,
                            text,
                            gpu,
                            &mut list,
                            wf,
                            hf,
                        );
                    }
                    if let Some((message, alpha)) = self.song_camera.notice() {
                        rsing_ui::notice::draw(
                            "camera", message, alpha, text, gpu, &mut list, wf, hf,
                        );
                    }
                    if game.state == AppState::ConfirmExit {
                        draw_confirmation(AppState::ConfirmExit, gpu, text, &mut list, wf, hf);
                    } else if let Some((scene, alpha)) = &pause {
                        pause_cover = pause_screen::draw(
                            scene,
                            *alpha,
                            self.dialog_focus,
                            gameplay_controls,
                            gpu,
                            text,
                            &mut list,
                            wf,
                            hf,
                            &mut self.hit_regions,
                        );
                    }
                }
            }
            AppState::ConfirmQuit | AppState::ConfirmCopy => {
                rsing_ui::starlight::menu(
                    main_menu,
                    &pad::hint("Up/Down = choose   Enter = select   Esc = quit"),
                    gpu,
                    text,
                    &mut list,
                    wf,
                    hf,
                    &mut self.hit_regions,
                );
                draw_confirmation(game.state, gpu, text, &mut list, wf, hf);
            }
            AppState::Results => {
                self.results_screen.delay.poll();
                let pages = &self.results_screen.pages;
                let single = !self.medley.enabled;
                let song_label = if single {
                    song_label(game)
                } else {
                    medley_results_label(self.medley.played)
                };
                let mut view = rsing_ui::results::ResultsView {
                    rows: results,
                    review: &self.results_screen.review,
                    song_label: &song_label,
                    records: if single {
                        &self.statistics.song_records
                    } else {
                        &[]
                    },
                    motion: &self.ui_motion.results,
                    over_video: video_drawn,
                    round: self.results_screen.round.as_ref(),
                    destination: results_destination,
                    steps: results_steps,
                    focus: self.results_screen.focus,
                    delay: self.results_screen.delay.offer.as_ref(),
                };
                if let Some(song) = pages.song() {
                    view.round = None;
                    view.rows = &song.rows;
                    view.review = &song.review;
                    view.song_label = &song.label;
                    view.motion = &song.motion;
                }
                let hits = &mut self.hit_regions;
                if pages.on_top() {
                    let top = &pages.top;
                    rsing_ui::results::draw_top(&view, top, gpu, text, &mut list, wf, hf, hits);
                } else {
                    rsing_ui::results::draw(&view, gpu, text, &mut list, wf, hf, hits);
                    let extras = &self.stage_extras;
                    extras.draw_voices(gpu, text, &mut list, wf, hf, hits);
                }
                if view.motion.reveal_complete(rsing_ui::motion::policy()) {
                    let (page, count) = (pages.page, pages.count());
                    rsing_ui::results::draw_pager(page, count, gpu, text, &mut list, wf, hf, hits);
                }
                let scale = rsing_ui::viewport_scale(wf, hf);
                let mut canvas = rsing_ui::stats::Canvas {
                    gpu,
                    text,
                    list: &mut list,
                    hits: &mut self.hit_regions,
                    scale,
                    left: 0.0,
                };
                if self.open_mic.page.running {
                    let automatic = &self.open_mic.page.automatic;
                    rsing_ui::open_mic::draw_closing(automatic, &mut canvas);
                }
            }
            AppState::Converter => {
                if let Some(session) = &self.tools.converter {
                    let hits = &mut self.hit_regions;
                    rsing_ui::converter::draw(&session.ui, gpu, text, &mut list, wf, hf, hits);
                }
            }
            AppState::ChartCheck => {
                if let Some(session) = &self.tools.check {
                    let hits = &mut self.hit_regions;
                    rsing_ui::chart_check::draw(&session.ui, gpu, text, &mut list, wf, hf, hits);
                }
            }
            AppState::Editor | AppState::ConfirmEditor => {
                if let Some(session) = &self.editor {
                    editor_video = editor::draw(
                        session,
                        &self.editor_setup,
                        self.dialog_focus,
                        self.pointer_epoch.elapsed(),
                        gpu,
                        text,
                        &mut list,
                        wf,
                        hf,
                        &mut self.hit_regions,
                    );
                }
            }
        }
        mouse::draw_controls(
            game.state,
            gameplay_controls,
            main_menu.quits(),
            self.dialog_focus,
            round_difficulty,
            gpu,
            text,
            &mut list,
            wf,
            hf,
            &mut self.hit_regions,
        );
        if stats::shows_save_status(game.state, self.medley.enabled) {
            let over_video = video_drawn && game.state == AppState::Results;
            let ink = rsing_ui::results::outside_inks(over_video).1;
            stats::draw_save_status(self.statistics.status(), ink, gpu, text, &mut list, wf, hf);
        }
        let now = self.pointer_epoch.elapsed();
        let hovered = mouse::hovered(&self.pointer, now, &self.hit_regions, wf, hf);
        let held = self.pointer.pressed();
        let dialog = self
            .ui_motion
            .finish(&mut list, &mut self.hit_regions, hovered, held, wf, hf);
        let icons = settings_icons.frames(&list, now_ms);
        // The song selection has its own way out above.
        self.stage_extras
            .draw(&self.settings.singing, gpu, text, &mut list, wf, hf);
        self.hit_screen = Some(game.state);
        if game.state == AppState::ModelTest {
            renderer.render(&mut text.atlas, &target, Some(BG), &DrawList::new());
            model_test.draw_3d(renderer.gpu(), &target);
            renderer.render(&mut text.atlas, &target, None, &list);
            model_test.frame_ms = draw_started.elapsed().as_secs_f32() * 1000.0;
        } else if background.is_empty() {
            renderer.render(
                &mut text.atlas,
                &target,
                if video_drawn { None } else { Some(BG) },
                &list,
            );
        } else {
            renderer.render(
                &mut text.atlas,
                &target,
                if video_drawn { None } else { Some(BG) },
                &background,
            );
            if let (Some(video), Some(videos)) = (editor_video, video_renderer.as_mut()) {
                video.render(list, renderer, text, videos, &target);
            } else {
                renderer.render(&mut text.atlas, &target, None, &list);
            }
        }
        let round = game.state == AppState::ChallengeRound
            || (game.state == AppState::Party
                && self.contest.page == rsing_ui::party_screen::Page::Round);
        if round && self.contest.controls.payment.is_none() {
            if let (Some(contest), Some(images)) = (&self.contest.game, image_renderer.as_mut()) {
                let core = contest.core();
                if core.chooser().is_none() {
                    let single = core
                        .current()
                        .filter(|r| r.mode.medley().is_none())
                        .and_then(|r| r.song());
                    let [before, after] = self.contest.controls.neighbors();
                    let s = rsing_ui::viewport_scale(wf, hf);
                    let pose = self.ui_motion.entry.pose(0, rsing_ui::motion::policy());
                    for (at, song) in [(None, single), (Some(0), before), (Some(1), after)] {
                        let Some(song) = song.and_then(|i| game.library.get(i)) else {
                            continue;
                        };
                        if let Some(mut cover) =
                            song_select::challenge_cover(song, 0.0, covers, wf, hf)
                        {
                            let r = rsing_ui::contest_screen::cover(at);
                            cover.rect = [
                                (wf - 1280.0 * s) / 2.0 + (r.x + pose.offset[0]) * s,
                                (r.y + pose.offset[1]) * s,
                                r.w * s,
                                r.h * s,
                            ];
                            cover.alpha *= pose.alpha;
                            if at.is_some() && rsing_ui::contest_screen::payers(core).is_empty() {
                                cover.alpha *= 0.35;
                            }
                            images.draw(&target, None, &[cover]);
                        }
                    }
                }
            }
        }
        if let (Some((place, alpha)), Some(images)) = (song_cover, image_renderer.as_mut()) {
            let radius = 16.0 * rsing_ui::viewport_scale(wf, hf);
            if let Some(cover) = song_pictures.cover(place, radius, alpha) {
                images.draw(&target, None, &[cover]);
            }
        }
        model_test.draw_setting_icons(renderer.gpu(), self.surface_format, &target, icons);
        // Only in his own dialog Canti stands in front of it.
        let asking = game.state == AppState::ConfirmCanti;
        if asking {
            renderer.render(&mut text.atlas, &target, None, &dialog);
        }
        // Nor does he fly over a page where somebody works.
        let works = matches!(game.state, AppState::Converter | AppState::ChartCheck);
        if game.state != AppState::ModelTest && !game.state.is_editor() && !works {
            if let Some(ambient) = self.mascot.frame(wf, hf) {
                let mut props = DrawList::new();
                ambient.draw_props(&mut props);
                renderer.render(&mut text.atlas, &target, None, &props);
                model_test.draw_ambient(renderer.gpu(), &target, &ambient);
            }
        }
        if !dialog.items.is_empty() && !asking {
            renderer.render(&mut text.atlas, &target, None, &dialog);
        }
        if let (Some((mut place, alpha)), Some(images)) = (pause_cover, image_renderer.as_mut()) {
            let s = rsing_ui::viewport_scale(wf, hf);
            let pose = self.ui_motion.dialog.pose(0, rsing_ui::motion::policy());
            place.x += (pose.offset[0] * s).round();
            place.y += (pose.offset[1] * s).round();
            if let Some(cover) = song_pictures.cover(place, 12.0 * s, alpha * pose.alpha) {
                images.draw(&target, None, &[cover]);
            }
        }
        if let Some(invite) = self.phone_desk.invitation() {
            phones::draw_invitation(invite, renderer, text, &target, &mut self.hit_regions);
        } else {
            draw_phones(
                &self.phone_desk,
                renderer,
                text,
                &target,
                &mut self.hit_regions,
            );
        }
        draw_letters(&self.gamepad, &written, renderer, text, &target);
        self.tools.draw(&frame, renderer, text, &target, [wf, hf]);
        frame.present(renderer.gpu());
    }
}

/// The picture for the phones of guests, which lies over every screen.
fn draw_phones(
    desk: &phones::PhoneDesk,
    renderer: &mut Renderer,
    text: &mut TextRenderer,
    target: &Target,
    hits: &mut Vec<HitRegion>,
) {
    let Some(card) = desk.card() else {
        return;
    };
    let mut list = DrawList::new();
    let (w, h) = (target.width as f32, target.height as f32);
    phones::draw(&card, renderer.gpu(), text, &mut list, w, h, hits);
    renderer.render(&mut text.atlas, target, None, &list);
}

/// The letters for a game controller, over everything else.
fn draw_letters(
    gamepad: &gamepad::PadInput,
    written: &str,
    renderer: &mut Renderer,
    text: &mut TextRenderer,
    target: &Target,
) {
    if let Some(view) = gamepad.action_view() {
        let mut list = DrawList::new();
        let (w, h) = (target.width as f32, target.height as f32);
        rsing_ui::list_panel::draw(
            &view,
            renderer.gpu(),
            text,
            &mut list,
            w,
            h,
            &mut Vec::new(),
        );
        renderer.render(&mut text.atlas, target, None, &list);
        return;
    }
    let Some(keyboard) = gamepad.letters() else {
        return;
    };
    let mut list = DrawList::new();
    let (w, h) = (target.width as f32, target.height as f32);
    let gpu = renderer.gpu();
    rsing_ui::screen_keyboard::draw(keyboard, written, gpu, text, &mut list, w, h);
    renderer.render(&mut text.atlas, target, None, &list);
}

// ------------------------------------------------------------ screens

#[allow(clippy::too_many_arguments)]
fn text_draw(
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    x: f32,
    y: f32,
    s: &str,
    font: FontSpec,
    color: Color,
    max_w: Option<f32>,
) {
    text.draw(&gpu.device, &gpu.queue, list, x, y, s, font, color, max_w);
}

/// Convert a height-relative value authored for 1280x720 into physical pixels.
/// Using the smaller viewport axis keeps text readable on HiDPI displays while
/// preventing portrait or very wide targets from inflating one axis alone.
fn ui_height(w: f32, h: f32, fraction: f32) -> f32 {
    720.0 * fraction * rsing_ui::viewport_scale(w, h)
}

/// Splash: centered title with accent rule and tagline, fade-in via alpha.
fn draw_splash(
    splash: &rsing_ui::SplashState,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let fade = splash.fade() as f32;
    if fade <= 0.0 {
        return;
    }
    let tint = |c: Color| c.with_alpha(fade);
    let cx = w / 2.0;
    let cy = h * 0.42;
    let title = rsing_ui::GAME_NAME;
    let title_font = FontSpec::heading(ui_height(w, h, 0.14));
    let (tw, th) = text.measure(title, title_font, None);
    text_draw(
        gpu,
        text,
        list,
        cx - tw / 2.0,
        cy - th / 2.0,
        title,
        title_font,
        tint(rsing_render::TEXT),
        None,
    );
    // Accent rule under the title.
    let rule_w = w * 0.11;
    let rule_h = (h * 0.007).max(3.0);
    let rule_y = cy + th / 2.0 + h * 0.03;
    list.rrect(
        cx - rule_w / 2.0,
        rule_y,
        rule_w,
        rule_h,
        rule_h / 2.0,
        tint(ACCENT),
    );
    let tagline = rsing_ui::mascot::tagline();
    let tag_font = FontSpec::body(ui_height(w, h, 0.035));
    let (gw, _) = text.measure(tagline, tag_font, None);
    text_draw(
        gpu,
        text,
        list,
        cx - gw / 2.0,
        rule_y + rule_h + 18.0 * rsing_ui::sheet::viewport_scale(w, h),
        tagline,
        tag_font,
        tint(rsing_render::TEXT_DIM),
        None,
    );
    let notice = tr(rsing_ui::starlight::MADE_WITH_AI);
    let version = format!("{} · {notice}", rsing_ui::VERSION);
    let vfont = FontSpec::body(ui_height(w, h, 0.028));
    let (vw, vh) = text.measure(&version, vfont, None);
    text_draw(
        gpu,
        text,
        list,
        cx - vw / 2.0,
        h - h * 0.09 - vh / 2.0,
        &version,
        vfont,
        tint(rsing_render::TEXT_MUTED),
        None,
    );
}

/// Shared copy and geometry keep the overlay and its hit targets in sync.
fn confirmation_copy(state: AppState) -> (&'static str, &'static str) {
    match state {
        AppState::ConfirmChallengeExit => (
            tr("Leave challenge?"),
            tr("You can continue later or end the contest without a winner."),
        ),
        AppState::ConfirmPartyExit => (
            tr("Leave the contest?"),
            tr("You can continue later or end the contest without a winner."),
        ),
        AppState::ConfirmQuit => (tr("Quit Dracanto?"), ""),
        AppState::ConfirmCopy => (
            tr("Take your data along?"),
            tr("Dracanto now keeps everything beside the program. Settings, profiles and results of this computer can be copied; the original stays. The game then starts again."),
        ),
        AppState::ConfirmCanti => (tr("Do you really want me to go?"), ""),
        AppState::ConfirmReset => (
            tr("Reset all settings?"),
            tr("Language, players, microphones, song folders and favorites stay."),
        ),
        _ => (tr("Leave this song?"), ""),
    }
}

struct ConfirmationLayout {
    panel: Rect,
    title: Rect,
    body: Rect,
    body_font: FontSpec,
}

fn confirmation_layout(text: &mut TextRenderer, hint: &str, w: f32, h: f32) -> ConfirmationLayout {
    let s = rsing_ui::viewport_scale(w, h);
    let width = (760.0 * s).min(w * 0.9);
    let padding = 32.0 * s;
    let body_width = width - 2.0 * padding;
    let body_font = FontSpec::body(22.0 * s);
    let body_height = if hint.is_empty() {
        0.0
    } else {
        text.measure(hint, body_font, Some(body_width)).1
    };
    let height = if hint.is_empty() {
        rsing_ui::menu::DIALOG_HEIGHT * s
    } else {
        204.0 * s + body_height
    };
    let panel = Rect::new((w - width) / 2.0, (h - height) / 2.0, width, height);
    ConfirmationLayout {
        panel,
        title: Rect::new(panel.x + padding, panel.y + 28.0 * s, body_width, 56.0 * s),
        body: Rect::new(
            panel.x + padding,
            panel.y + 104.0 * s,
            body_width,
            body_height,
        ),
        body_font,
    }
}

impl ConfirmationLayout {
    /// One row of equally wide buttons at the bottom of the panel.
    fn buttons(&self, count: usize, s: f32) -> impl Iterator<Item = Rect> {
        let gap = 16.0 * s;
        let (x, y) = (self.title.x, self.panel.bottom() - 68.0 * s);
        let width = (self.title.w - gap * (count - 1) as f32) / count as f32;
        (0..count).map(move |i| Rect::new(x + i as f32 * (width + gap), y, width, 44.0 * s))
    }
}

fn draw_confirmation(
    state: AppState,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let (title, hint) = confirmation_copy(state);
    draw_confirm_overlay(title, hint, gpu, text, list, w, h);
}

/// Leave/quit overlays wrap text before computing their panel height.
fn draw_confirm_overlay(
    title: &str,
    hint: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(170.0 / 255.0));
    rsing_ui::motion::mark_dialog(list.items.len());
    let scale = rsing_ui::viewport_scale(w, h);
    let layout = confirmation_layout(text, hint, w, h);
    rsing_ui::starlight::panel(list, layout.panel, scale, ACCENT);
    rsing_ui::starlight::button_content(
        text,
        gpu,
        list,
        title,
        layout.title,
        FontSpec::heading(40.0 * scale),
        rsing_render::TEXT,
        None,
    );
    text_draw(
        gpu,
        text,
        list,
        layout.body.x,
        layout.body.y,
        hint,
        layout.body_font,
        rsing_render::TEXT_DIM,
        Some(layout.body.w),
    );
}

/// Title and artist of the song that was sung.
fn song_label(game: &Game) -> String {
    let song = game.session.song_index.and_then(|i| game.library.get(i));
    song.map(|song| format!("{} · {}", song.title, song.artist))
        .unwrap_or_default()
}

fn medley_results_label(played: usize) -> String {
    numbered("Medley round · Songs: {n} · average score", played)
}

fn renderer_gpu_of(renderer: &Option<Renderer>) -> Gpu {
    // Rebuild a handle bundle around the same wgpu resources (cheap clones).
    let r = renderer.as_ref().expect("renderer");
    Gpu {
        instance: r.gpu().instance.clone(),
        adapter: r.gpu().adapter.clone(),
        device: r.gpu().device.clone(),
        queue: r.gpu().queue.clone(),
    }
}

/// Size of the game window when it is not fullscreen.
const WINDOWED_SIZE: winit::dpi::LogicalSize<f64> = winit::dpi::LogicalSize::new(1280.0, 720.0);
/// Half the size the screens are designed for. Below it texts cover each other.
const SMALLEST_SIZE: winit::dpi::LogicalSize<u32> = winit::dpi::LogicalSize::new(640, 360);

/// Borderless fullscreen on the window's monitor. Without a window manager (a
/// bare X server that drives a TV) the fullscreen request only moves the
/// window, so it is also sized to the monitor explicitly.
fn enter_fullscreen(window: &Window) {
    window.set_fullscreen(Some(winit::window::Fullscreen::Borderless(None)));
    if let Some(monitor) = window.current_monitor() {
        let _ = window.request_inner_size(monitor.size());
    }
}

/// Icon for title bars and task bars on Windows and X11. macOS takes it from
/// the app bundle, Wayland from the desktop entry.
fn window_icon() -> Option<winit::window::Icon> {
    let icon =
        rsing_render::decode_image_rgba8(include_bytes!("../../../packaging/icons/Dracanto.png"))?;
    winit::window::Icon::from_rgba(icon.rgba, icon.width, icon.height).ok()
}

struct AppHolder(App, frame_pacing::FramePacer);

impl ApplicationHandler for AppHolder {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        let app = &mut self.0;
        let attrs = Window::default_attributes()
            .with_title(rsing_ui::GAME_NAME)
            .with_window_icon(window_icon())
            .with_inner_size(WINDOWED_SIZE)
            .with_min_inner_size(SMALLEST_SIZE);
        let window = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(error) => stop_with_error(&format!("The window cannot be opened: {error}")),
        };
        let fullscreen = command_line::options()
            .fullscreen
            .unwrap_or_else(|| rsing_platform::display::start_fullscreen(app.settings.fullscreen));
        if fullscreen {
            enter_fullscreen(&window);
        }
        app.phone_desk.expect();
        let gpu = create_gpu().unwrap_or_else(|| stop_with_error(NO_GRAPHICS));
        let info = gpu.adapter.get_info();
        eprintln!(
            "Dracanto graphics: {} | {:?} | {:?} | app architecture: {}",
            info.name,
            info.backend,
            info.device_type,
            std::env::consts::ARCH,
        );
        let surface = gpu
            .instance
            .create_surface(window.clone())
            .unwrap_or_else(|error| stop_with_error(&format!("{NO_GRAPHICS}\n\n{error}")));
        let caps = surface.get_capabilities(&gpu.adapter);
        if caps.formats.is_empty() {
            stop_with_error(NO_GRAPHICS);
        }
        // Prefer a non-sRGB format so authored sRGB colors need no conversion.
        let format = caps
            .formats
            .iter()
            .find(|f| !f.is_srgb())
            .copied()
            .unwrap_or(caps.formats[0]);
        let pipeline_format = format;
        app.whole_frames = whole_frame::WholeFrames::new(caps.usages);
        configure_surface(
            &surface,
            &gpu.device,
            &app.whole_frames,
            format,
            caps.alpha_modes[0],
            window.inner_size(),
        );
        app.model_test.reset_gpu();
        app.surface_format = pipeline_format;
        app.renderer = Some(Renderer::new_with_format(gpu, pipeline_format));
        let gpu = renderer_gpu_of(&app.renderer);
        app.image_renderer = Some(rsing_render::ImageRenderer::new_with_format(
            gpu,
            pipeline_format,
        ));
        let gpu = renderer_gpu_of(&app.renderer);
        app.video_renderer = Some(VideoRenderer::new_with_format(&gpu, pipeline_format));
        app.text = Some(TextRenderer::new());
        app.surface = Some(surface);
        app.window = Some(window);
    }

    /// Command-Q ends the program without asking the window first.
    fn exiting(&mut self, _event_loop: &ActiveEventLoop) {
        self.0.finish_before_exit();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let app = &mut self.0;
        match event {
            WindowEvent::CloseRequested => {
                app.request_statistics_quit();
                if app.quit_requested {
                    event_loop.exit();
                }
            }
            WindowEvent::Resized(size) => {
                app.window_resized();
                if let (Some(window), Some(renderer), Some(surface)) =
                    (&app.window, &app.renderer, &app.surface)
                {
                    configure_surface(
                        surface,
                        &renderer.gpu().device,
                        &app.whole_frames,
                        app.surface_format,
                        wgpu::CompositeAlphaMode::Auto,
                        size,
                    );
                    window.request_redraw();
                }
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic,
                ..
            } => {
                if let PhysicalKey::Code(code) = event.physical_key {
                    app.editor_setup.labels.learn(code, &event);
                }
                app.key_change(
                    (event.state, is_synthetic),
                    event.physical_key,
                    &event.logical_key,
                    event.text.as_deref().unwrap_or_default(),
                    event.repeat,
                );
                if app.quit_requested {
                    event_loop.exit();
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                let position = [position.x as f32, position.y as f32];
                app.with_sound(sounds::Input::Hover, |app| app.mouse_move(position));
            }
            WindowEvent::CursorEntered { .. } => {
                app.pointer.enter(app.pointer_epoch.elapsed());
                app.update_pointer_cursor();
            }
            WindowEvent::Occluded(occluded) => {
                app.model_test.occluded = occluded;
                app.last_draw = None;
            }
            WindowEvent::Focused(focused) => {
                app.model_test.suspended = !focused;
                app.last_draw = None;
                if !focused {
                    app.keys_leave();
                    app.pointer.leave();
                }
                app.update_pointer_cursor();
            }
            WindowEvent::CursorLeft { .. } => app.pointer_left(),
            WindowEvent::MouseInput { state, button, .. } => {
                let pressed = state == ElementState::Pressed;
                app.with_sound(sounds::Input::Press, |app| {
                    app.mouse_button(button, pressed)
                });
                if app.quit_requested {
                    event_loop.exit();
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                app.with_sound(sounds::Input::Hover, |app| app.mouse_wheel(delta))
            }
            WindowEvent::ModifiersChanged(m) => app.modifiers = m.state(),
            WindowEvent::Ime(news) => app.editor_ime(news),
            WindowEvent::DroppedFile(path) => app.dropped(path),
            WindowEvent::RedrawRequested => {
                if self.1.begin_frame(std::time::Instant::now()) {
                    let draw_started = std::time::Instant::now();
                    app.draw();
                    let now = std::time::Instant::now();
                    if let Some(line) = app.frame_stats.drawn(now - draw_started, now) {
                        eprintln!("{line}");
                    }
                }
                if app.quit_requested {
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if std::time::Instant::now() >= self.1.deadline() {
            if let Some(window) = &self.0.window {
                window.request_redraw();
            }
            event_loop.set_control_flow(ControlFlow::Wait);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(self.1.deadline()));
        }
    }
}

/// Now that all files are closed.
fn start_again() {
    let program = std::env::current_exe().and_then(|program| {
        std::process::Command::new(program)
            .args(std::env::args_os().skip(1))
            .spawn()
    });
    if let Err(error) = program {
        stop_with_error(&format!("Please start Dracanto again: {error}"));
    }
}

fn main() {
    command_line::start();
    report_crashes();
    // Early, while the process is single-threaded: it may set PULSE_SINK.
    if let Some(line) = rsing_platform::audio_output::route_playback() {
        eprintln!("{line}");
    }
    let event_loop = EventLoop::new()
        .unwrap_or_else(|error| stop_with_error(&format!("No display was found: {error}")));
    event_loop.set_control_flow(ControlFlow::Wait);
    rsing_platform::keyboard::repeat_letters();
    let mut holder = AppHolder(
        App::new(),
        frame_pacing::FramePacer::new(std::time::Instant::now()),
    );
    if let Err(error) = event_loop.run_app(&mut holder) {
        stop_with_error(&format!("The display connection was lost: {error}"));
    }
    let again = holder.0.start_again;
    drop(holder);
    rsing_audio::finish_output();
    if again {
        start_again();
    }
}

#[cfg(test)]
const ACCEPTANCE_RESOLUTIONS: [(u32, u32); 3] = [(1280, 720), (1920, 1080), (2560, 1440)];

#[cfg(test)]
mod tests {
    use super::{
        collage_visible, library_root_from, theme_screen, ui_height, AudioPlayer, GameplaySession,
        SongClock,
    };
    use rsing_ui::AppState;
    use std::sync::Arc;

    #[test]
    fn challenge_selection_screens_share_the_existing_collage_lifecycle() {
        assert!(collage_visible(AppState::SingMenu, false));
        assert!(collage_visible(AppState::PartyMenu, false));
        assert!(collage_visible(AppState::ChallengeSetup, false));
        assert!(collage_visible(AppState::ChallengeRound, false));
        assert!(!collage_visible(AppState::ChallengeRound, true));
        for state in [AppState::Party, AppState::ChallengeTable] {
            assert!(collage_visible(state, false));
            assert!(!collage_visible(state, true));
        }
        assert!(!collage_visible(AppState::Countdown, true));
        assert!(!collage_visible(AppState::Gameplay, true));
        assert!(!collage_visible(AppState::Stats, false));
    }
    #[test]
    fn the_portable_game_starts_again_only_to_copy() {
        use winit::keyboard::KeyCode;
        for (key, copies) in [(KeyCode::Enter, true), (KeyCode::KeyR, false)] {
            let mut app =
                super::App::from_library(Vec::new(), Default::default(), super::theme_catalog());
            app.open_confirmation(AppState::ConfirmCopy);
            app.key_down(KeyCode::Escape, None);
            assert_eq!(app.game.state, AppState::ConfirmCopy);
            app.key_down(key, None);
            assert_eq!(app.game.state, AppState::MainMenu);
            assert_eq!((app.start_again, app.quit_requested), (copies, copies));
        }
    }
    #[test]
    fn translated_confirmation_text_and_buttons_fit_inside_the_panel() {
        let mut text = rsing_render::TextRenderer::new();
        let mut wrapped_warning = false;
        for language in rsing_library::Language::ALL {
            rsing_ui::i18n::set_language(language);
            for (w, h) in [
                (960.0, 540.0),
                (1280.0, 720.0),
                (1920.0, 1080.0),
                (2560.0, 1440.0),
            ] {
                for state in [
                    AppState::ConfirmCopy,
                    AppState::ConfirmChallengeExit,
                    AppState::ConfirmExit,
                    AppState::ConfirmQuit,
                ] {
                    let (_, hint) = super::confirmation_copy(state);
                    let layout = super::confirmation_layout(&mut text, hint, w, h);
                    let scale = rsing_ui::viewport_scale(w, h);
                    let buttons: Vec<_> = layout.buttons(2, scale).collect();
                    assert!(layout.panel.x >= 0.0 && layout.panel.right() <= w);
                    assert!(layout.panel.y >= 0.0 && layout.panel.bottom() <= h);
                    let (tw, th) = if hint.is_empty() {
                        (0.0, 0.0)
                    } else {
                        text.measure(hint, layout.body_font, Some(layout.body.w))
                    };
                    assert!(tw <= layout.body.w + 0.01);
                    assert!(th <= layout.body.h + 0.01);
                    assert!(layout.title.bottom() < layout.body.y);
                    if !hint.is_empty() {
                        assert!(layout.body.bottom() < buttons[0].y);
                    }
                    assert!(layout.title.bottom() < buttons[0].y);
                    if state == AppState::ConfirmChallengeExit && th > layout.body_font.size * 1.25
                    {
                        wrapped_warning = true;
                    }
                    for rect in [layout.title, layout.body, buttons[0], buttons[1]] {
                        assert!(rect.x > layout.panel.x && rect.right() < layout.panel.right());
                        assert!(rect.y > layout.panel.y && rect.bottom() < layout.panel.bottom());
                    }
                    assert!(buttons[0].right() < buttons[1].x);
                }
                // Canti asks with three buttons and no hint.
                let (question, hint) = super::confirmation_copy(AppState::ConfirmCanti);
                assert!(hint.is_empty());
                let layout = super::confirmation_layout(&mut text, hint, w, h);
                let s = rsing_ui::viewport_scale(w, h);
                let buttons: Vec<_> = layout.buttons(3, s).collect();
                assert!(buttons[2].right() < layout.panel.right());
                let labels = ["Stay!", "Only while singing", "Completely"].map(super::tr);
                for (label, rect) in labels.into_iter().zip(&buttons) {
                    // `button_content` makes long labels smaller, down to 65 %.
                    let font = rsing_render::FontSpec::body(20.0 * s * 0.65);
                    let width = text.measure(label, font, None).0;
                    assert!(width <= rect.w - 20.0 * s, "{language:?}: {label}");
                }
                let font = rsing_render::FontSpec::heading(36.0 * s * 0.65);
                let width = text.measure(question, font, None).0;
                assert!(width <= layout.title.w, "{language:?}: {question}");
            }
        }
        assert!(
            wrapped_warning,
            "at least one catalog translation must exercise wrapping"
        );
        rsing_ui::i18n::set_language(rsing_library::Language::default());
    }

    fn gameplay_session() -> GameplaySession {
        let song = rsing_format::parse_song(
            "#TITLE:Pause\n#ARTIST:Synthetic\n#BPM:120\n#AUDIO:test.wav\n: 0 4 0 la\n- 4\nE\n",
        );
        let clock = Arc::new(SongClock::new());
        GameplaySession {
            voices: rsing_ui::SongVoice::all(&song),
            engine: rsing_ui::GameplayEngine::new(
                &song,
                1,
                44_100,
                2_048,
                clock.clone(),
                rsing_scoring::Difficulty::Easy,
            ),
            song,
            audio: AudioPlayer::new(Some(clock)),
            video: None,
            mic: rsing_platform::mic::MicCapture::new(44_100, 2_048, 1),
            num_players: 1,
            names: vec!["Singer".into()],
            recording: None,
            show: Default::default(),
            audio_duration_ms: None,
            audio_started: false,
            paused: false,
            playback: Default::default(),
        }
    }

    pub(crate) fn app_with(song: &rsing_format::Song) -> super::App {
        let entry = rsing_library::SongIndexEntry {
            medley: None,
            title: song.metadata.title.clone(),
            lyrics: Default::default(),
            artist: song.metadata.artist.clone(),
            txt_path: "song.txt".into(),
            folder: "synthetic".into(),
            metadata: song.metadata.clone(),
            category: "Test".into(),
            audio: Some("song.wav".into()),
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        };
        let mut app = super::App::from_library(
            vec![entry],
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new("/nonexistent-rsing-themes")),
        );
        app.game.session.song_index = Some(0);
        app.game.state = AppState::Gameplay;
        app
    }

    /// A WAV file of this many milliseconds.
    pub(crate) fn silent_wav(ms: u32) -> Vec<u8> {
        const RATE: u32 = 1_000;
        let size = 2 * ms;
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + size).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        // 16 bytes of format: PCM with one channel, 16 bits per sample.
        for word in [16, 0x0001_0001, RATE, 2 * RATE, 0x0010_0002] {
            wav.extend(u32::to_le_bytes(word));
        }
        wav.extend(b"data");
        wav.extend(size.to_le_bytes());
        wav.resize(44 + size as usize, 0);
        wav
    }

    /// Notes at 20-21 s and 40-41 s of a minute of silence.
    pub(crate) fn long_session() -> GameplaySession {
        let mut session = gameplay_session();
        session.song = rsing_format::parse_song(
            "#TITLE:Break\n#ARTIST:Synthetic\n#BPM:240\n#GAP:20000\n#AUDIO:song.wav\n: 0 16 0 la\n- 16\n: 320 16 0 lo\nE\n",
        );
        session.voices = rsing_ui::SongVoice::all(&session.song);
        let clock = session.audio.clock().clone();
        session.engine = rsing_ui::GameplayEngine::new(
            &session.song,
            1,
            44_100,
            2_048,
            clock,
            rsing_scoring::Difficulty::Easy,
        );
        session
            .audio
            .load_decoded(Arc::new(rsing_audio::DecodedAudio {
                samples: vec![0.0; 60_000],
                channels: 1,
                sample_rate: 1_000,
            }));
        session.audio_started = true;
        session.playback.skippable = true;
        session.playback.restartable = true;
        session
    }

    #[test]
    fn breaks_are_skipped_and_leaving_the_outro_keeps_the_result() {
        use super::{KeyCode, Screen};
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        let position = |app: &super::App| match &app.screen {
            Screen::Gameplay(session) => session.audio.position_ms(),
            Screen::None => panic!("no song"),
        };
        assert!(app.gameplay_controls().skip);
        app.key_down(KeyCode::KeyS, None);
        assert_eq!(position(&app), 16_000.0);
        // Nothing to skip four seconds before the entry.
        app.key_down(KeyCode::KeyS, None);
        assert_eq!(position(&app), 16_000.0);

        // The outro: both notes are decided. Esc shows the result, without the
        // dialog that would throw it away.
        if let Screen::Gameplay(session) = &mut app.screen {
            session.audio.seek(45_000.0);
            session.engine.process_block(&[Vec::new()]);
            assert!(!session.reached_end());
        }
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Gameplay);
        assert!(matches!(&app.screen, Screen::Gameplay(s) if s.reached_end()));
        app.finish_song();
        assert_eq!(app.game.state, AppState::Results);
        assert_eq!(app.results.len(), 1);
    }

    #[test]
    fn a_paused_song_restarts_with_the_audio_it_already_has() {
        use super::{KeyCode, Screen};
        let session = long_session();
        let mut app = app_with(&session.song);
        app.screen = Screen::Gameplay(Box::new(session));
        // R alone does nothing; Space pauses like P.
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.game.state, AppState::Gameplay);
        if let Screen::Gameplay(session) = &mut app.screen {
            session.paused = true;
        }
        assert!(app.gameplay_controls().restart);
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.game.state, AppState::Countdown);
        assert!(matches!(app.screen, Screen::None));
        let path = app.selected_audio_path().unwrap();
        assert!(app.song_audio.settled(&path));
        assert!(app.song_audio.take(&path).unwrap().is_ok());

        // A challenge round cannot be repeated.
        let mut session = long_session();
        session.paused = true;
        session.playback.restartable = false;
        app.screen = Screen::Gameplay(Box::new(session));
        app.game.state = AppState::Gameplay;
        app.key_down(KeyCode::KeyR, None);
        assert_eq!(app.game.state, AppState::Gameplay);
    }

    /// Media handover with a real output device: run with `--ignored` and
    /// `RSING_TEST_SONGS=<library>`, whose first song has audio and video.
    #[test]
    #[ignore = "needs an audio device and RSING_TEST_SONGS"]
    fn song_start_and_end_hand_media_over_without_blocking() {
        use super::{App, Screen};
        use std::time::{Duration, Instant};
        let root = std::env::var_os("RSING_TEST_SONGS").expect("RSING_TEST_SONGS");
        let mut app = App::from_library(
            rsing_library::scan_library(std::path::Path::new(&root)).songs,
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        );
        app.game.session.song_index = Some(0);
        app.game.state = AppState::Countdown;
        let audio = app.selected_audio_path().unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        app.prepare_song_video();
        app.song_audio.request(&audio);
        while !app.song_audio.settled(&audio) || app.prepared_video.as_mut().unwrap().slot.opening()
        {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.game.state = AppState::Gameplay;
        app.begin_gameplay();
        let Screen::Gameplay(session) = &mut app.screen else {
            panic!("the song did not start");
        };
        // The device opens on its own thread; the clock waits for it.
        while session.audio.position_ms() == 0.0 {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        std::thread::sleep(Duration::from_millis(300));
        let position = session.audio.position_ms();
        let video = session.video.as_mut().and_then(|v| v.ready()).unwrap();
        let frame = video.frame_for(position).expect("video follows the song");
        assert!((frame.ts_ms - position).abs() < 100.0);

        let started = Instant::now();
        app.finish_song();
        let elapsed = started.elapsed();
        println!("finish_song: {elapsed:?}");
        let media = app.results_media.as_mut().unwrap();
        assert!(media.audio.as_ref().unwrap().is_playing());
        while media.video.as_mut().unwrap().ready().is_none() {
            assert!(Instant::now() < deadline);
            std::thread::sleep(Duration::from_millis(5));
        }
        app.stop_results_media();
        assert!(elapsed < Duration::from_millis(150), "{elapsed:?}");
    }

    #[test]
    fn display_stays_on_only_while_singing() {
        use super::{App, Screen};
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        );
        for (state, expected) in [
            (AppState::MainMenu, false),
            (AppState::SongSelect, false),
            (AppState::Countdown, true),
            (AppState::Results, false),
            (AppState::ChallengeTable, false),
        ] {
            app.game.state = state;
            assert_eq!(app.singing(), expected, "{state:?}");
        }
        app.game.state = AppState::Gameplay;
        assert!(!app.singing(), "no song was started");
        app.screen = Screen::Gameplay(Box::new(gameplay_session()));
        assert!(app.singing());
        app.game.state = AppState::ConfirmExit;
        assert!(!app.singing());
        app.game.state = AppState::Gameplay;
        if let Screen::Gameplay(session) = &mut app.screen {
            session.paused = true;
        }
        assert!(!app.singing());
    }

    #[test]
    fn pause_actions_and_nested_leave_preserve_cancellation() {
        use super::{App, KeyCode, Screen};
        use rsing_ui::ConfirmChoice::{Abort, Resume};
        let mut app = App::from_library(
            Vec::new(),
            Default::default(),
            rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                "/nonexistent-rsing-test-themes",
            )),
        );
        app.game.state = AppState::Gameplay;
        app.screen = Screen::Gameplay(Box::new(gameplay_session()));
        for cancel in [
            KeyCode::Enter,
            KeyCode::NumpadEnter,
            KeyCode::Escape,
            KeyCode::KeyP,
        ] {
            app.key_down(KeyCode::KeyP, None);
            assert!(app.user_paused());
            assert_eq!(app.dialog_focus, Resume);
            app.key_down(cancel, None);
            assert!(!app.user_paused());
            assert_eq!(app.game.state, AppState::Gameplay);
        }
        app.key_down(KeyCode::KeyP, None);
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::ArrowRight, None);
        assert_eq!(app.dialog_focus, Abort);
        app.key_down(KeyCode::Enter, None);
        assert_eq!(app.game.state, AppState::ConfirmExit);
        assert_eq!(app.dialog_focus, Resume);
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::Gameplay);
        assert!(app.user_paused());
        assert_eq!(app.dialog_focus, Resume);
        app.key_down(KeyCode::ArrowRight, None);
        app.key_down(KeyCode::Escape, None);
        assert!(!app.user_paused());
        app.key_down(KeyCode::Escape, None);
        assert_eq!(app.game.state, AppState::ConfirmExit);
        app.key_down(KeyCode::Escape, None);
        assert!(!app.user_paused());
    }

    #[test]
    fn shared_font_scale_uses_the_smaller_viewport_axis() {
        assert_eq!(ui_height(1280.0, 720.0, 0.032), 23.04);
        assert_eq!(ui_height(2560.0, 1440.0, 0.032), 46.08);
        assert_eq!(ui_height(3840.0, 1080.0, 0.032), 34.56);
        assert_eq!(ui_height(1080.0, 1920.0, 0.032), 19.44);
    }

    #[test]
    fn overlay_states_use_the_underlying_screen_theme() {
        assert_eq!(theme_screen(AppState::ConfirmQuit), "main_menu");
        assert_eq!(theme_screen(AppState::ConfirmExit), "gameplay");
        assert_eq!(theme_screen(AppState::Countdown), "gameplay");
    }

    #[test]
    fn user_pause_toggles_and_survives_exit_confirmation() {
        let mut session = gameplay_session();
        let videos = super::song_video::Worker::new();
        session.toggle_pause(&videos);
        assert!(session.paused);

        session.pause_for_exit_confirmation(&videos);
        session.resume_from_exit_confirmation(&videos);
        assert!(session.paused, "canceling exit must return to user pause");

        session.toggle_pause(&videos);
        assert!(!session.paused);
        session.pause_for_exit_confirmation(&videos);
        session.resume_from_exit_confirmation(&videos);
        assert!(
            !session.paused,
            "running gameplay resumes after canceled exit"
        );
    }

    #[test]
    fn positional_song_root_precedes_environment_and_default() {
        use std::{ffi::OsString, path::PathBuf};

        let folder = tempfile::tempdir().unwrap();
        let executable = || Some(folder.path().join("Dracanto.exe"));
        let bundle = || Some(PathBuf::from("bundle"));
        let env = || Some(OsString::from("env"));
        assert_eq!(
            library_root_from(Some(OsString::from("cli")), env(), bundle(), executable()),
            PathBuf::from("cli")
        );
        assert_eq!(
            library_root_from(None, env(), bundle(), executable()),
            PathBuf::from("env")
        );
        assert_eq!(
            library_root_from(None, None, bundle(), executable()),
            PathBuf::from("bundle")
        );
        // Neither here nor beside the program: name the place where songs go.
        assert_eq!(
            library_root_from(None, None, None, executable()),
            PathBuf::from("Songs")
        );
        let beside = folder.path().join("Songs");
        std::fs::create_dir(&beside).unwrap();
        assert_eq!(library_root_from(None, None, None, executable()), beside);
    }
}

#[cfg(test)]
mod starlight_visual_tests {
    use super::*;
    use rsing_platform::mic::MicState::{Failed, Muted, Works};

    /// Reproducible screenshots as PNG files; needs a GPU. Optional:
    /// RSING_SCENE_FILTER, RSING_SCENE_THEME, RSING_SCENE_LANGUAGE and
    /// RSING_SCENE_SIZES ("1280x720,1920x1080").
    #[test]
    #[ignore = "manual GPU scene export; set RSING_SCENE_OUTPUT"]
    fn export_starlight_scenes() {
        let out =
            PathBuf::from(std::env::var_os("RSING_SCENE_OUTPUT").expect("RSING_SCENE_OUTPUT"));
        std::fs::create_dir_all(&out).unwrap();
        let language = rsing_library::Language::from_code(
            &std::env::var("RSING_SCENE_LANGUAGE").unwrap_or_else(|_| "en".into()),
        );
        rsing_ui::i18n::set_language(language);
        let style = match std::env::var("RSING_SCENE_PAD").as_deref() {
            Ok("xbox") => Some(rsing_render::PadStyle::Xbox),
            Ok("playstation") => Some(rsing_render::PadStyle::PlayStation),
            Ok(_) => Some(rsing_render::PadStyle::Plain),
            Err(_) => None,
        };
        pad::set_look(style.map(|style| pad::Look {
            style,
            swapped: false,
        }));
        let gpu = rsing_render::create_gpu().expect("GPU required for visual acceptance");
        let mut renderer = Renderer::new(Gpu {
            instance: gpu.instance.clone(),
            adapter: gpu.adapter.clone(),
            device: gpu.device.clone(),
            queue: gpu.queue.clone(),
        });
        let song = rsing_format::parse_song("#TITLE:Dragonlight\n#ARTIST:Canti & the Embers\n#BPM:120\n#AUDIO:test.wav\n: 0 4 0 We\n: 4 4 2  light\n: 8 6 2  up\n* 14 6 5  the\n: 20 4 4  midnight\n: 24 4 2  sky\n- 28\n: 30 4 2 Let\n: 34 4 3  it\n: 38 4 4  shine\nE\n");
        let names: Vec<String> = ["Alex", "Sam", "Kim", "Robin", "Nele", "Charlotte"]
            .iter()
            .map(|n| n.to_string())
            .collect();
        let entries: Vec<rsing_library::SongIndexEntry> =
            ["Dragonlight", "Velvet Sunset", "Pixel Parade"]
                .iter()
                .map(|name| rsing_library::SongIndexEntry {
                    medley: None,
                    title: name.to_string(),
                    lyrics: rsing_library::search::SearchText::from_song(&song),
                    artist: "Canti & the Embers".into(),
                    txt_path: "test.txt".into(),
                    folder: ".".into(),
                    metadata: song.metadata.clone(),
                    category: "Electronic Pop".into(),
                    audio: None,
                    video: None,
                    cover: None,
                    background: None,
                    facts: Default::default(),
                })
                .collect();
        let words = rsing_library::timed_lyrics::TimedLyrics::from_song(&song);
        let sizes = std::env::var("RSING_SCENE_SIZES").ok();
        for (w, h) in ACCEPTANCE_RESOLUTIONS {
            let size = format!("{w}x{h}");
            if sizes.as_ref().is_some_and(|sizes| !sizes.contains(&size)) {
                continue;
            }
            let mut text = TextRenderer::new();
            let mut image_renderer = rsing_render::ImageRenderer::new(Gpu {
                instance: gpu.instance.clone(),
                adapter: gpu.adapter.clone(),
                device: gpu.device.clone(),
                queue: gpu.queue.clone(),
            });
            let scenes = [
                "splash",
                "home",
                "medley",
                "medley-full",
                "medley-empty",
                "medley-error",
                "medley-results",
                "home-collage",
                "home-quit",
                "sing-menu",
                "sing-menu-complete",
                "sing-menu-collage",
                "party-menu",
                "party-menu-back",
                "party-menu-saved",
                "party-menu-complete",
                "open-mic",
                "open-mic-empty",
                "open-mic-check",
                "open-mic-ready",
                "open-mic-table",
                "open-mic-final",
                "open-mic-evening",
                "open-mic-full",
                "open-mic-auto",
                "open-mic-check-auto",
                "open-mic-ready-auto",
                "open-mic-table-auto",
                "saved-game",
                "saved-game-new",
                "saved-game-two",
                "people-list",
                "people-member",
                "people-exchange",
                "people-silence",
                "people-join",
                "people-teams",
                "saved-game-broken",
                "saved-game-waits",
                "challenge-setup",
                "challenge-setup-collage",
                "challenge-setup-small",
                "challenge-setup-count",
                "challenge-setup-edit",
                "challenge-setup-rounds-edit",
                "challenge-round-empty",
                "challenge-round-confirmed",
                "challenge-round-kind",
                "challenge-round-collage",
                "challenge-round",
                "challenge-round-cover",
                "challenge-round-reveal",
                "challenge-round-lyrics",
                "challenge-round-lyrics-later",
                "challenge-round-no-jokers",
                "challenge-round-medley",
                "challenge-standings-back",
                "controller-actions",
                "challenge-round-error",
                "challenge-table",
                "challenge-final",
                "challenge-exit",
                "settings",
                "settings-theme",
                "settings-in-song",
                "settings-collage",
                "settings-picture-collage",
                "settings-list",
                "settings-list-long",
                "settings-list-low-collage",
                "settings-separation",
                "settings-separation-download",
                "settings-separation-loading",
                "settings-separation-address",
                "settings-separation-measuring",
                "settings-separation-measured",
                "settings-separation-slow",
                "letters",
                "settings-songs",
                "settings-singing",
                "settings-text",
                "settings-scoring",
                "settings-sound",
                "settings-picture",
                "settings-microphones",
                "settings-camera",
                "settings-gamepad",
                "settings-party",
                "settings-advanced",
                "confirm-quit",
                "confirm-exit",
                "confirm-exit-action",
                "confirm-quit-action",
                "challenge-exit-action",
                "play-paused-action",
                "mic-test",
                "mic-test-transfer",
                "mic-test-unassigned",
                "mic-test-empty",
                "mic-test-sing",
                "mic-test-hidden",
                "mic-test-offset",
                "mic-test-delay",
                "mic-test-delay-running",
                "mic-test-delay-done",
                "mic-test-delay-quiet",
                "mic-test-dead",
                "mic-test-muted",
                "players1",
                "players1-dead",
                "players2",
                "players4",
                "players4-levels",
                "players5",
                "players6",
                "players6-levels",
                "players-count",
                "players-edit",
                "players-sing",
                "play1",
                "play4",
                "play5",
                "play6",
                "play-paused6",
                "play-paused",
                "play-continuations",
                "play-notes",
                "play-notes4",
                "play-cue",
                "results1",
                "results2",
                "results-ttt",
                "results3",
                "results4",
                "results4-repeat",
                "results5",
                "results6",
                "results-stars",
                "results-auto",
                "results-zero",
                "results-muted",
                "results2-low",
                "results2-zero",
                "mic-failed-play1",
                "mic-failed-play4",
                "mic-failed-results1",
                "mic-failed-results4",
                "mic-failed-results6",
            ];
            for scene in scenes
                .iter()
                .chain(song_scenes::SCENES)
                .chain(&party::tests::SCENES)
                .copied()
            {
                if std::env::var("RSING_SCENE_FILTER").is_ok_and(|filter| {
                    if filter == "branding" {
                        !matches!(
                            scene,
                            "splash"
                                | "home"
                                | "settings"
                                | "confirm-quit"
                                | "results1"
                                | "results4"
                        )
                    } else if filter == "dialogs" {
                        !(scene.starts_with("confirm-")
                            || scene.starts_with("challenge-exit")
                            || scene.starts_with("play-paused"))
                    } else if filter == "acceptance" {
                        !matches!(
                            scene,
                            "splash"
                                | "home"
                                | "sing-menu-complete"
                                | "party-menu-saved"
                                | "party-menu-complete"
                                | "settings"
                                | "confirm-quit"
                                | "mic-test"
                                | "mic-test-empty"
                                | "mic-test-sing"
                                | "mic-test-muted"
                                | "players1"
                                | "players4"
                                | "players6"
                                | "players-edit"
                                | "songs"
                                | "songs-empty"
                                | "songs-loading"
                                | "songs-no-match"
                                | "songs-folder-last"
                                | "songs-duet-group"
                                | "confirm-exit"
                                | "play1"
                                | "play4"
                                | "play6"
                                | "play-paused"
                                | "results1"
                                | "results4"
                                | "results6"
                                | "results-stars"
                                | "challenge-setup-small"
                                | "challenge-setup-edit"
                                | "challenge-round-empty"
                                | "challenge-round-confirmed"
                                | "challenge-round-kind"
                                | "challenge-round"
                                | "challenge-round-error"
                                | "challenge-table"
                                | "challenge-final"
                                | "challenge-exit"
                                | "medley"
                                | "medley-empty"
                                | "medley-error"
                                | "medley-results"
                                | "songs-medley"
                                | "songs-medley-full"
                        )
                    } else if filter == "medley-session" {
                        !matches!(scene, "medley-results")
                    } else if filter == "loading-and-errors" {
                        !matches!(
                            scene,
                            "mic-test-empty"
                                | "songs-loading"
                                | "medley-error"
                                | "challenge-round-error"
                        )
                    } else {
                        !filter.split(',').any(|prefix| scene.starts_with(prefix))
                    }
                }) {
                    continue;
                }
                let scene_name = scene;
                let mut settings_icons = rsing_ui::settings_page::CantiIcons::default();
                let dialog_focus = if scene.ends_with("-action") {
                    rsing_ui::ConfirmChoice::Abort
                } else {
                    rsing_ui::ConfirmChoice::Resume
                };
                let scene = scene.strip_suffix("-action").unwrap_or(scene);
                let theme =
                    std::env::var("RSING_SCENE_THEME").unwrap_or_else(|_| "starlight".into());
                rsing_render::set_active_palette(rsing_render::palette_for(&theme, "main_menu"));
                // Each snapshot is independent of glyphs cached by earlier scenes.
                text.atlas = rsing_render::text::GlyphAtlas::new();
                text.atlas.begin_frame(&gpu.device, &gpu.queue);
                rsing_ui::motion::begin_frame();
                let mut list = DrawList::new();
                let mut layers = Vec::new();
                let mut medley_overlay = DrawList::new();
                let mut regions = Vec::new();
                let mut covers = covers::Covers::new();
                let mut fixture = song_scenes::Fixture::new(&gpu, 60);
                let (wf, hf) = (w as f32, h as f32);
                rsing_ui::background::draw_background(&mut list, wf, hf, 1250.0);
                let decoration_state = match scene {
                    "home" | "home-collage" | "home-quit" => AppState::MainMenu,
                    name if name.starts_with("sing-menu") => AppState::SingMenu,
                    name if name.starts_with("party-menu") => AppState::PartyMenu,
                    name if name.starts_with("players") => AppState::PlayerSelect,
                    name if name.starts_with("party") => AppState::Party,
                    name if name.starts_with("open-mic") => AppState::OpenMic,
                    name if name.starts_with("people-") => AppState::ContestBreak,
                    name if name.starts_with("saved-game") => AppState::SavedGame,
                    _ => AppState::Settings,
                };
                rsing_ui::starlight::screen_decoration(
                    &mut list,
                    decoration_state,
                    match scene {
                        name if name.starts_with("players4") => 4,
                        name if name.starts_with("players5") => 5,
                        name if name.starts_with("players6") => 6,
                        _ => 1,
                    },
                    wf,
                    hf,
                );
                let backdrop_end = list.items.len();
                let names_str: Vec<&str> = names.iter().map(String::as_str).collect();
                let rows = |n: usize| results::fixtures::rows(&names_str[..n], 46);
                match scene {
                    "controller-actions" => {
                        let mut app = crate::medley::tests::app();
                        app.game.state = AppState::SongSelect;
                        app.open_pad_actions();
                        let view = app.gamepad.action_view().unwrap();
                        rsing_ui::list_panel::draw(
                            &view,
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                    }
                    "letters" => {
                        layers = song_scenes::draw(
                            "songs-letters",
                            &mut fixture,
                            &gpu,
                            &mut text,
                            &mut list,
                            &mut medley_overlay,
                            wf,
                            hf,
                            &mut regions,
                        );
                        // Over the covers, as in the game.
                        let letters = rsing_ui::screen_keyboard::ScreenKeyboard::new(language);
                        rsing_ui::screen_keyboard::draw(
                            &letters,
                            "Dragon",
                            &gpu,
                            &mut text,
                            &mut medley_overlay,
                            wf,
                            hf,
                        );
                    }
                    "splash" => draw_splash(
                        &rsing_ui::SplashState {
                            elapsed_ms: 1250.0,
                            done: false,
                        },
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                    ),
                    "medley" | "medley-full" | "medley-empty" | "medley-error" => {
                        let mut entries = entries.clone();
                        for e in &mut entries {
                            e.medley = Some(rsing_format::medley::Medley {
                                start_beat: 16.0,
                                end_beat: 48.0,
                                automatic: false,
                            });
                        }
                        if scene == "medley-empty" {
                            entries.clear();
                        }
                        let mut mode = medley::MedleyMode::new();
                        mode.enabled = true;
                        if scene == "medley-error" {
                            mode.error = Some("Medley unavailable. Choose another song or retry.");
                        }
                        if scene != "medley-empty" {
                            mode.queue = (0..if scene == "medley-full" { 5 } else { 2 })
                                .map(|i| i % entries.len())
                                .collect();
                        }
                        mode.cursor = if scene == "medley-full" { 3 } else { 0 };
                        medley::draw(
                            &mode,
                            &rsing_library::Settings::default(),
                            &entries,
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                    }

                    name if name.starts_with("challenge-") => {
                        let mut setup = rsing_ui::challenge::Setup::new(
                            &[
                                "Alex",
                                "Sam",
                                "Kim",
                                "Robin",
                                "Charlie",
                                "Jules",
                                "Taylor",
                                "Morgan",
                                "Maximilian",
                            ]
                            .map(String::from),
                        );
                        if name.starts_with("challenge-setup-") {
                            setup.players.num_players = 2;
                            setup.rounds = 2;
                            if name != "challenge-setup-small" {
                                setup.players.focus = setup.players.num_players
                                    + if name == "challenge-setup-rounds-edit" {
                                        3
                                    } else {
                                        0
                                    };
                                setup.players.adjusting = name.ends_with("edit");
                            }
                        }
                        let medley = name == "challenge-round-medley";
                        let mut options = rsing_ui::contest::Options::default();
                        if medley {
                            options.modes = vec![rsing_ui::rules::Mode::Medley];
                        }
                        let mut challenge = rsing_ui::challenge::Challenge::with_options(
                            setup.players.result(),
                            12,
                            0,
                            options,
                            12,
                        )
                        .unwrap();
                        // One distinct title per round, including in the final standings.
                        let mut songs = entries.clone();
                        if medley
                            || matches!(
                                name,
                                "challenge-round-no-jokers"
                                    | "challenge-final"
                                    | "challenge-table"
                                    | "challenge-exit"
                            )
                        {
                            songs = party::tests::library(12);
                        }
                        let pool: Vec<_> = (0..songs.len()).collect();
                        for (i, song) in songs.iter_mut().enumerate() {
                            song.metadata.genre = vec![["Pop", "Rock"][i % 2].into()];
                            song.metadata.year = Some(1984 + 7 * i as i64);
                        }
                        let playlist = ("Party".to_string(), vec![0, 1]);
                        challenge.choices = rsing_ui::contest::choices(&songs, vec![playlist]);
                        if name == "challenge-round" || name == "challenge-round-kind" {
                            use rsing_ui::challenge::RoundFocus;
                            let by =
                                rsing_ui::contest::ChooseBy::Group(rsing_library::GroupBy::Genre);
                            while challenge.chosen_kind().is_some_and(|kind| kind.by != by) {
                                challenge.change_choice(RoundFocus::Kind, 1);
                            }
                            if name == "challenge-round-kind" {
                                challenge.focus = RoundFocus::Value;
                            }
                        }
                        let state = match name {
                            name if name.starts_with("challenge-setup") => AppState::ChallengeSetup,
                            name if name.starts_with("challenge-round") => AppState::ChallengeRound,
                            "challenge-exit" => AppState::ConfirmChallengeExit,
                            _ => AppState::ChallengeTable,
                        };
                        if state == AppState::ChallengeRound {
                            if !matches!(
                                name,
                                "challenge-round-empty"
                                    | "challenge-round-confirmed"
                                    | "challenge-round-kind"
                                    | "challenge-round-collage"
                            ) {
                                let draws = match name {
                                    "challenge-round-no-jokers" => 6,
                                    "challenge-round-medley" => 5,
                                    _ => 1,
                                };
                                for _ in 0..draws {
                                    assert!(challenge.draw_song(&pool, 0.0));
                                }
                            }
                        } else if name == "challenge-standings-back" {
                            assert!(challenge.draw_song(&pool, 0.0));
                        } else if state != AppState::ChallengeSetup {
                            for i in 0..if name == "challenge-final" { 12 } else { 5 } {
                                assert!(challenge.draw_song(&pool, 0.0));
                                let verdict = rsing_ui::rules::Verdict::of_scores(
                                    Default::default(),
                                    &[8321, 5217],
                                );
                                challenge.record(i, verdict).unwrap();
                            }
                        }
                        if name == "challenge-round-error" {
                            challenge.discard_song(None);
                        }
                        challenge.preview_position_ms = if name == "challenge-round-lyrics-later" {
                            Some(1500.0)
                        } else if name == "challenge-round-lyrics" {
                            Some(750.0)
                        } else {
                            None
                        };
                        challenge.presentation_ms =
                            if name == "challenge-round-reveal" || name == "challenge-final" {
                                230.0
                            } else {
                                1200.0
                            };
                        let scale = rsing_ui::viewport_scale(wf, hf);
                        let mut canvas = rsing_ui::stats::Canvas {
                            gpu: &gpu,
                            text: &mut text,
                            list: &mut list,
                            hits: &mut regions,
                            scale,
                            left: (wf - 1280.0 * scale) / 2.0,
                        };
                        if state == AppState::ChallengeSetup {
                            rsing_ui::challenge_screen::setup_page(
                                &setup,
                                Some(3),
                                &[],
                                None,
                                &mut canvas,
                            );
                        } else {
                            use rsing_ui::contest_screen::{Controls, Focus, Scene};
                            let controls = Controls {
                                filter_confirmed: name == "challenge-round-confirmed",
                                focus: match name {
                                    "challenge-round-empty" => Focus::Kind,
                                    "challenge-round-kind" => Focus::Shelf,
                                    _ => Focus::Start,
                                },
                                from_round: name == "challenge-standings-back",
                                neighbors: challenge.neighbors(&songs),
                                ..Default::default()
                            };
                            let position = challenge.preview_position_ms;
                            let game = challenge.into();
                            let view = Scene {
                                game: &game,
                                controls: &controls,
                                library: &songs,
                                microphones: Some(2),
                                mic_labels: &[("USB 1".into(), true), ("USB 2".into(), true)],
                                mic_signals: &party::tests::mic_signals(2),
                                notice: (name == "challenge-round-error").then_some(
                                    "This song can't be played. Draw a replacement for free.",
                                ),
                                duration: Some(201000.0),
                                words: position.map(|ms| (&words, ms)),
                            };
                            view.draw(state != AppState::ChallengeRound, &mut canvas);
                        }
                        if state == AppState::ConfirmChallengeExit {
                            draw_confirmation(
                                AppState::ConfirmChallengeExit,
                                &gpu,
                                &mut text,
                                &mut list,
                                wf,
                                hf,
                            );
                        }
                    }

                    name if name.starts_with("open-mic")
                        || name.starts_with("saved-game")
                        || name.starts_with("people-") =>
                    {
                        let scale = rsing_ui::viewport_scale(wf, hf);
                        let canvas = &mut rsing_ui::stats::Canvas {
                            gpu: &gpu,
                            text: &mut text,
                            list: &mut list,
                            hits: &mut regions,
                            scale,
                            left: (wf - 1280.0 * scale) / 2.0,
                        };
                        match name.starts_with("open-mic") {
                            true => open_mic::tests::scene(name, canvas),
                            false if name.starts_with("people-") => {
                                contest_break::scene(name, canvas)
                            }
                            false => saved_page::tests::scene(name, canvas),
                        }
                    }

                    name if name.starts_with("sing-menu") || name.starts_with("party-menu") => {
                        let parent = if name.starts_with("sing") {
                            Entry::Sing
                        } else {
                            Entry::Party
                        };
                        let mut page = if name.ends_with("-complete") {
                            CardPage::complete(parent)
                        } else {
                            CardPage::new(parent, "")
                        };
                        if name.ends_with("-saved") {
                            // Include both kinds of Challenge on the first card.
                            let round = [("n", "7".into()), ("total", "16".into())];
                            let round = message("Round {n} of {total}", &round);
                            page.cards[0].challenge = Some(rsing_library::ContestKind::Single);
                            page.cards[0].saved = Some(format!("{round} +1"));
                            page.cards[1].saved = Some(round);
                            let last = page.cards.len() - 1;
                            let songs = rsing_library::saved_contests::SummaryState::Songs(12);
                            page.cards[last].saved = Some(rsing_ui::saved_page::state_text(songs));
                            page.focus(1);
                        }
                        if name.ends_with("-back") {
                            page.focus_back();
                        }
                        rsing_ui::mode_cards::draw(
                            &page,
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                    }
                    name if name.starts_with("party-") => party::tests::scene(
                        name,
                        &entries,
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                        &mut regions,
                    ),

                    "home" | "home-collage" | "home-quit" => {
                        rsing_ui::starlight::menu(
                            &{
                                let mut menu = rsing_ui::main_menu();
                                if scene == "home-quit" {
                                    menu.move_sideways(true);
                                }
                                menu
                            },
                            &pad::hint("Up/Down = choose   Enter = select   Esc = quit"),
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                        let (s, right) = (rsing_ui::viewport_scale(wf, hf), wf * 0.93);
                        rsing_ui::help::draw::opener(
                            right,
                            30.0 * s,
                            &gpu,
                            &mut text,
                            &mut list,
                            s,
                            &mut regions,
                        );
                    }
                    name if name.starts_with("settings") => {
                        use rsing_ui::settings_page::Category;
                        let mut page = rsing_ui::SettingsPage::default();
                        let wanted = name
                            .trim_start_matches("settings-")
                            .trim_end_matches("-collage");
                        let named = |c: &Category| format!("{c:?}").eq_ignore_ascii_case(wanted);
                        if let Some(at) = Category::ALL.iter().position(named) {
                            page.show(at);
                            page.inside = true;
                        }
                        let settings = rsing_library::Settings {
                            language,
                            theme,
                            background_mode: if name.ends_with("-collage") {
                                "collage".into()
                            } else {
                                "animation".into()
                            },
                            lyrics_large: true,
                            applause_volume: 25,
                            ..Default::default()
                        };
                        let themes = rsing_render::BUILTIN_THEME_NAMES;
                        match name {
                            "settings-in-song" => {
                                page.show(3);
                                page.inside = true;
                                page.song = Some("Paper Lanterns".into());
                            }
                            "settings-theme" => page.focus(rsing_ui::settings_page::Row::Theme),
                            "settings-list" => page.focus(rsing_ui::settings_page::Row::GroupBy),
                            "settings-list-long" => {
                                page.focus(rsing_ui::settings_page::Row::Language)
                            }
                            "settings-list-low-collage" => {
                                page.focus(rsing_ui::settings_page::Row::Applause)
                            }
                            _ if name.starts_with("settings-separation") => {
                                page.focus(rsing_ui::settings_page::Row::Demucs)
                            }
                            _ => {}
                        }
                        if name.starts_with("settings-list") {
                            page.open_list(&settings, &themes);
                        }
                        settings_icons = rsing_ui::settings_page::draw(
                            &page,
                            &settings,
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                        if let Some(state) = name.strip_prefix("settings-separation") {
                            let view = panels::tests::separation(state.trim_start_matches('-'));
                            rsing_ui::list_panel::draw(
                                &view,
                                &gpu,
                                &mut text,
                                &mut list,
                                wf,
                                hf,
                                &mut regions,
                            );
                        }
                    }
                    name if name.starts_with("players") => {
                        use rsing_scoring::Difficulty::{Easy, Hard, Medium};
                        let mut players = rsing_ui::PlayerSelectState::new(
                            &names[..match scene {
                                "players2" => 2,
                                "players4" | "players4-levels" => 4,
                                "players5" => 5,
                                "players6" | "players6-levels" => 6,
                                _ => 1,
                            }],
                        );
                        if matches!(scene, "players-count" | "players-edit") {
                            players.focus = players.num_players;
                        }
                        if scene == "players-sing" {
                            players.focus = players.start_focus();
                        }
                        players.adjusting = scene == "players-edit";
                        let (levels, mic) = match scene {
                            "players4-levels" | "players6-levels" => (
                                [Easy, Hard, Medium, Hard, Easy, Medium],
                                microphones::SetupMic::sample(
                                    [Works, Muted, Works, Failed, Works, Works],
                                    [0.7, 0.0, 0.2, 0.0, 0.5, 0.1],
                                ),
                            ),
                            "players1-dead" => (
                                [Medium; rsing_ui::MAX_PLAYERS],
                                microphones::SetupMic::sample(
                                    [Muted; rsing_ui::MAX_PLAYERS],
                                    [0.0; rsing_ui::MAX_PLAYERS],
                                ),
                            ),
                            _ => (
                                [Easy; rsing_ui::MAX_PLAYERS],
                                microphones::SetupMic::sample(
                                    [Works; rsing_ui::MAX_PLAYERS],
                                    [0.0; rsing_ui::MAX_PLAYERS],
                                ),
                            ),
                        };
                        player_setup::draw_player_select(
                            &players,
                            false,
                            &levels,
                            Some(&mic),
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                    }
                    name if name.starts_with("songs") => {
                        layers = song_scenes::draw(
                            name,
                            &mut fixture,
                            &gpu,
                            &mut text,
                            &mut list,
                            &mut medley_overlay,
                            wf,
                            hf,
                            &mut regions,
                        );
                    }
                    "confirm-quit" | "confirm-exit" => draw_confirmation(
                        if scene == "confirm-quit" {
                            AppState::ConfirmQuit
                        } else {
                            AppState::ConfirmExit
                        },
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                    ),
                    name if name.starts_with("mic-test") => {
                        let device =
                            |index, name: &str, channels| rsing_platform::mic::DeviceSpec {
                                index,
                                name: name.into(),
                                max_input_channels: channels,
                                remote: name.ends_with("(iPhone)"),
                            };
                        let devices = if scene == "mic-test-empty" {
                            Vec::new()
                        } else {
                            vec![
                                device(0, "Karaoke Mic USB", 2),
                                device(1, "Webcam Microphone (USB Audio Device)", 1),
                            ]
                        };
                        let mut state =
                            rsing_ui::PitchTestState::new(&Default::default(), devices, None);
                        if scene == "mic-test-hidden" {
                            let more = ["USB Mic 2", "Remote Desktop Audio", "Meeting Recorder"];
                            let more = more.iter().enumerate();
                            state.update_hidden(
                                more.map(|(i, name)| device(2 + i, name, 2)).collect(),
                            );
                            state.select_input(3, None);
                        }
                        if scene == "mic-test-sing" {
                            state.field = rsing_ui::MicField::Gate;
                            state.observe(0, Some(9.12), -22.0);
                            state.observe(1, None, -52.0);
                            state.observe_mics(&[Works, Works, Muted, Failed]);
                        }
                        if scene == "mic-test-dead" {
                            state.observe_mics(&[Failed]);
                        }
                        if scene == "mic-test-muted" {
                            state.observe_mics(&[Muted]);
                        }
                        if matches!(scene, "mic-test-transfer" | "mic-test-unassigned") {
                            state.select_player(5);
                            state.select_input(0, Some(1));
                            if scene == "mic-test-unassigned" {
                                let transfer = state.resolve_transfer(true).unwrap();
                                state.select_player(transfer.owners[0]);
                            }
                        }
                        let findings = delay_test::samples();
                        let delay_card = match scene {
                            "mic-test-delay" => Some(delay_test::Card::Offer),
                            "mic-test-delay-running" => Some(delay_test::Card::Running(0.4)),
                            "mic-test-delay-done" => Some(delay_test::Card::Done(&findings[0])),
                            "mic-test-delay-quiet" => Some(delay_test::Card::Done(&findings[1])),
                            _ => None,
                        };
                        if delay_card.is_some() {
                            state.field = rsing_ui::MicField::Delay;
                        }
                        let offset_test = scene == "mic-test-offset";
                        if offset_test {
                            state.field = rsing_ui::MicField::PictureOffset;
                        }
                        microphones::draw_pitch_test(
                            &state,
                            &rsing_library::Settings {
                                picture_offset_ms: if offset_test { 130 } else { 0 },
                                mic_delay_ms: if scene == "mic-test-delay-done" {
                                    120
                                } else {
                                    200
                                },
                                ..Default::default()
                            },
                            offset_test.then_some(1.0),
                            delay_card.as_ref(),
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                        if let Some(request) = state.transfer() {
                            microphones::draw_transfer(
                                request,
                                dialog_focus,
                                &gpu,
                                &mut text,
                                &mut list,
                                wf,
                                hf,
                                &mut regions,
                            );
                            assert_eq!(regions.len(), 2);
                        }
                    }
                    "medley-results" => results::fixtures::Scene {
                        rows: rows(4),
                        song_label: &medley_results_label(5),
                        single: false,
                        ..Default::default()
                    }
                    .draw(&gpu, &mut text, &mut list, wf, hf, &mut regions),
                    "play1" | "play4" | "play5" | "play6" | "play-paused" | "play-paused6"
                    | "play-continuations" | "play-notes" | "play-notes4" | "play-cue"
                    | "mic-failed-play1" | "mic-failed-play4" => {
                        let continuation_song = rsing_format::parse_song(
                            "#TITLE:Hold and space\n#ARTIST:Synthetic chart\n#BPM:120\n#GAP:500\n: 0 2 0 Grü\n: 2 2 0 ße \n: 4 8 7 ~\n* 12 4 2 ~\n: 16 4 2 an \n: 20 4 4 euch\n- 24\n: 26 4 0 Wir \n: 30 4 2 sin\n: 34 4 4 gen\nE",
                        );
                        // Every note type; at 4000 ms: hit, missed, pending, active, upcoming.
                        let kinds_song = rsing_format::parse_song(
                            "#TITLE:Every note\n#ARTIST:Synthetic chart\n#BPM:120\n#GAP:2000\n: 0 5 0 Hit \n: 5 3 4 miss \n* 8 4 2 gold \n: 13 2 5 late \nR 15 7 3 rapping \nF 23 5 6 freely \nG 29 6 3 golden \nR 36 3 3 rap \n: 40 6 1 sing\n- 47\n: 100 6 1 again\nE",
                        );
                        let song = match scene {
                            "play-continuations" => &continuation_song,
                            "play-notes" | "play-notes4" | "play-cue" => &kinds_song,
                            _ => &song,
                        };
                        let now = match scene {
                            "play-notes" | "play-notes4" => 4000.0,
                            "play-cue" => 400.0,
                            _ => 1400.0,
                        };
                        let n = match scene {
                            "play1" | "play-continuations" | "play-cue" | "mic-failed-play1" => 1,
                            "play-notes" => 2,
                            "play5" => 5,
                            "play6" | "play-paused6" => 6,
                            _ => 4,
                        };
                        let mut round = sing_scenes::Simulation::new(song.clone(), n);
                        round.engine.set_difficulty(rsing_scoring::Difficulty::Easy);
                        if scene.starts_with("mic-failed") {
                            round
                                .engine
                                .observe_mics(&[Failed, Works, Muted][..n.min(3)]);
                        }
                        round.run_to(now, |player, ms, note| {
                            // Every player is a bit different and one note is missed.
                            let note = note.filter(|_| ms as usize / 90 % 7 != player)?;
                            let missed = scene.starts_with("play-notes")
                                && (2_625.0..3_000.0).contains(&note.start_ms);
                            let off = if missed { 4.5 } else { 0.0 };
                            Some(note.pitch + off + (ms / 60.0).sin() * 0.3)
                        });
                        list.clear();
                        round.draw(&mut text, &gpu, &mut list, &names, (wf, hf), |view| {
                            view.can_skip = scene == "play-cue";
                            view.audio_duration_ms = Some(222_000.0);
                        });
                        if scene.starts_with("play-paused") {
                            let scores = [8_450, 7_210, 6_980, 5_020, 4_770, 3_100].map(Some);
                            let singers = if scene == "play-paused" { 1 } else { 6 };
                            let paused = rsing_ui::pause::PauseScene {
                                title: song.metadata.title.clone(),
                                artist: song.metadata.artist.clone(),
                                elapsed_ms: now,
                                total_ms: 222_000.0,
                                singers: names.iter().cloned().zip(scores).take(singers).collect(),
                                mic_delays: vec![Some(120), Some(200), Some(90), None, Some(500)],
                                ..Default::default()
                            };
                            pause_screen::draw(
                                &paused,
                                1.0,
                                dialog_focus,
                                mouse::GameplayControls {
                                    restart: true,
                                    ..Default::default()
                                },
                                &gpu,
                                &mut text,
                                &mut list,
                                wf,
                                hf,
                                &mut regions,
                            );
                        }
                    }
                    _ => {
                        let n = match scene {
                            "results2" | "results2-low" | "results2-zero" | "results-auto"
                            | "results-ttt" => 2,
                            "results3" => 3,
                            "results4" | "results4-repeat" | "mic-failed-results4" => 4,
                            "results5" => 5,
                            "results6" | "mic-failed-results6" => 6,
                            _ => 1,
                        };
                        let mut result_rows = rows(n);
                        result_rows[0].mic_failed = scene.starts_with("mic-failed");
                        if matches!(
                            scene,
                            "results-zero" | "results-muted" | "results2-low" | "results2-zero"
                        ) {
                            for (row, score) in result_rows
                                .iter_mut()
                                .zip([0, if scene == "results2-low" { 1240 } else { 0 }])
                            {
                                *row = rsing_ui::ResultRow {
                                    name: row.name.clone(),
                                    score,
                                    mic_muted: scene == "results-muted",
                                    ..Default::default()
                                };
                            }
                        }
                        results::fixtures::Scene {
                            round: (scene == "results-ttt")
                                .then(|| party::tests::board_result(&mut result_rows)),
                            rows: result_rows,
                            record: match scene {
                                "results2" | "results4" | "results5" | "results6" => {
                                    [Some(6100); 2]
                                }
                                "results1" => [Some(9450); 2],
                                _ => [None; 2],
                            },
                            // While the golden notes are counted, or at rest.
                            age_ms: if scene == "results-stars" {
                                2000.0
                            } else {
                                6000.0
                            },
                            single: scene != "results-auto",
                            open_mic: scene == "results-auto",
                            ..Default::default()
                        }
                        .draw(
                            &gpu,
                            &mut text,
                            &mut list,
                            wf,
                            hf,
                            &mut regions,
                        );
                        if scene == "results-auto" {
                            let mut automatic = rsing_ui::open_mic::Automatic::new(true);
                            automatic.follow(Some(rsing_ui::open_mic::Step::Leave), 6000.0);
                            let canvas = &mut rsing_ui::stats::Canvas {
                                gpu: &gpu,
                                text: &mut text,
                                list: &mut list,
                                hits: &mut regions,
                                scale: rsing_ui::viewport_scale(wf, hf),
                                left: 0.0,
                            };
                            rsing_ui::open_mic::draw_closing(&automatic, canvas);
                        }
                    }
                }
                let state = match scene {
                    "splash" => AppState::Splash,
                    "home" | "home-collage" | "home-quit" => AppState::MainMenu,
                    name if name.starts_with("sing-menu") => AppState::SingMenu,
                    name if name.starts_with("party-menu") => AppState::PartyMenu,
                    "settings" => AppState::Settings,
                    "medley-results" => AppState::Results,
                    name if name.starts_with("medley") => AppState::Medley,
                    name if name.starts_with("challenge-setup") => AppState::ChallengeSetup,
                    name if name.starts_with("challenge-round") => AppState::ChallengeRound,
                    "challenge-exit" => AppState::ConfirmChallengeExit,
                    "challenge-table" | "challenge-final" | "challenge-standings-back" => {
                        AppState::ChallengeTable
                    }
                    name if name.starts_with("party") => AppState::Party,
                    name if name.starts_with("open-mic") => AppState::OpenMic,
                    name if name.starts_with("people-") => AppState::ContestBreak,
                    name if name.starts_with("saved-game") => AppState::SavedGame,
                    name if name.starts_with("players") => AppState::PlayerSelect,
                    "confirm-quit" => AppState::ConfirmQuit,
                    "confirm-exit" => AppState::ConfirmExit,
                    name if name.starts_with("mic-test") => AppState::PitchTest,
                    name if name.starts_with("songs") || name == "letters" => AppState::SongSelect,
                    name if name.starts_with("play") => AppState::Gameplay,
                    _ => AppState::Results,
                };
                // Playback has no search to clear.
                if !scene.starts_with("songs-playback") {
                    mouse::draw_controls(
                        state,
                        mouse::GameplayControls {
                            paused: scene.starts_with("play-paused"),
                            skip: scene == "play-cue",
                            visible: true,
                            restart: scene.starts_with("play-paused"),
                            ..Default::default()
                        },
                        scene == "home-quit",
                        dialog_focus,
                        "medium",
                        &gpu,
                        &mut text,
                        &mut list,
                        wf,
                        hf,
                        &mut regions,
                    );
                }
                for region in &regions {
                    // Carousel edge cards may intentionally extend offscreen.
                    if !matches!(region.action, Action::Song(_)) {
                        assert!(
                            region.rect.x >= 0.0
                                && region.rect.right() <= wf
                                && region.rect.y >= 0.0
                                && region.rect.bottom() <= hf,
                            "mouse target outside {scene}: {region:?}"
                        );
                    }
                }
                if matches!(
                    state,
                    AppState::ConfirmQuit | AppState::ConfirmExit | AppState::ConfirmChallengeExit
                ) {
                    assert_eq!(
                        regions.len(),
                        if state == AppState::ConfirmChallengeExit {
                            3
                        } else {
                            2
                        }
                    );
                }
                // The focus ring at rest, exactly as the game adds it.
                let mut motion = ui_motion::UiMotion::default();
                let paused = scene.starts_with("play-paused");
                motion.update(state, paused, 0, 100., false, Default::default());
                motion.entry.settle();
                motion.dialog.settle();
                let dialog = motion.finish(&mut list, &mut regions, None, None, wf, hf);
                let icons = settings_icons.frames(&list, 1250.);
                let (texture, view) = rsing_render::offscreen_target(&gpu.device, w, h);
                let target = Target {
                    view: &view,
                    width: w,
                    height: h,
                };
                if scene.ends_with("-collage") {
                    // Synthetic video overlaps the globe; no library media is used.
                    let foreground = DrawList {
                        items: list.items.split_off(backdrop_end),
                    };
                    renderer.render(&mut text.atlas, &target, Some(BG), &list);
                    // The videos drift over the whole screen, so some stand
                    // behind everything that the settings write, and behind the
                    // edges of the cards.
                    let (places, luma): (&[[f32; 2]], u8) = match scene {
                        name if name.starts_with("settings") => {
                            (&[[0.02, 0.0], [0.05, 0.55], [0.4, 0.6]], 215)
                        }
                        "sing-menu-collage" => (&[[0.02, -0.05], [0.62, 0.7]], 126),
                        _ => (&[[0.64, 0.25]], 126),
                    };
                    let frame = rsing_video::VideoFrame {
                        ts_ms: 0.0,
                        width: 64,
                        height: 48,
                        nv12: true,
                        planes: vec![vec![luma; 64 * 48], [90, 180].repeat(32 * 24)],
                        ..Default::default()
                    };
                    let mut ring = DrawList::new();
                    let mut videos = rsing_video::VideoRenderer::new(&gpu);
                    for [x, y] in places {
                        let rect = [wf * x, hf * y, hf * 0.4, hf * 0.4];
                        videos.draw_cover_circle_alpha(&gpu, &target, &frame, rect, 1.0);
                        ring.circle_stroke(rect[0], rect[1], rect[2], 3.0, ACCENT);
                    }
                    renderer.render(&mut text.atlas, &target, None, &ring);
                    renderer.render(&mut text.atlas, &target, None, &foreground);
                } else {
                    renderer.render(&mut text.atlas, &target, Some(BG), &list);
                }
                for layer in &layers {
                    if let Some(image) = &layer.image {
                        image_renderer.draw(&target, None, std::slice::from_ref(image));
                    }
                    renderer.render(&mut text.atlas, &target, None, &layer.chrome);
                }
                renderer.render(&mut text.atlas, &target, None, &medley_overlay);
                if scene == "challenge-round-cover" {
                    let mut entry = entries[0].clone();
                    let path = PathBuf::from("synthetic-cover.png");
                    entry.cover = Some(path.clone());
                    let mut rgba = Vec::new();
                    for y in 0..64 {
                        for x in 0..64 {
                            let color = if (x / 16 + y / 16) % 2 == 0 {
                                [30, 180, 150, 255]
                            } else {
                                [235, 130, 65, 255]
                            };
                            rgba.extend_from_slice(&color);
                        }
                    }
                    let data = rsing_render::image::ImageData {
                        width: 64,
                        height: 64,
                        rgba,
                    };
                    covers.set(path, rsing_render::ImageTexture::from_rgba8(&gpu, &data));
                    let cover =
                        song_select::challenge_cover(&entry, 1200.0, &covers, wf, hf).unwrap();
                    image_renderer.draw(&target, None, &[cover]);
                }
                if icons.iter().any(Option::is_some) {
                    let mut model = model_test::ModelTest::ambient_fixture();
                    model.costume =
                        std::env::var("RSING_SCENE_THEME").unwrap_or_else(|_| "starlight".into());
                    model.draw_setting_icons(&gpu, wgpu::TextureFormat::Rgba8Unorm, &target, icons);
                }
                model_test::ModelTest::draw_export_sample(
                    &gpu,
                    &mut renderer,
                    &mut text,
                    &target,
                    state,
                );
                renderer.render(&mut text.atlas, &target, None, &dialog);
                let rgba = rsing_render::readback_rgba8(&gpu, &texture, w, h);
                let bright_pixels = rgba
                    .chunks_exact(4)
                    .filter(|p| p[0] > 160 || p[1] > 160 || p[2] > 160)
                    .count();
                assert!(bright_pixels > 1_000, "visible scene content: {scene}");
                rsing_render::save_rgba8_png(
                    &out.join(format!("{}-{scene_name}-{w}x{h}.png", language.code())),
                    w,
                    h,
                    &rgba,
                )
                .unwrap();
            }
        }
    }
}
