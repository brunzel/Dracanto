//! What singers set up for the stage or change while they sing: loudness, voice
//! of the song, clicks, shape of the video and recordings. Also the small
//! notes on the screen that belong to it.

use super::voice_recording::{Listening, Recording, Voices};
use super::*;
use rsing_library::{Clicks, SingingPrefs, VideoFit, VideoShow};
use rsing_platform::config;
use rsing_render::{ON_SCRIM, PANEL_BORDER};
use rsing_ui::stage_extras::StageOptions;
use rsing_ui::starlight;

/// How long the answer to a key stands.
const HINT_MS: f64 = 1_400.0;

/// What is heard on a screen. Each has a volume of its own in the settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Music {
    /// The song that is sung, or that plays from beginning to end.
    Song,
    Preview,
    /// Behind the menus and the results.
    Collage,
}
/// How long a failed recording is reported that has no results page.
const FAILURE_MS: f64 = 5_000.0;

#[derive(Default)]
pub(super) struct StageExtras {
    hint: Option<(String, f64)>,
    vocal_hint: Option<(rsing_audio::VocalStatus, std::time::Instant)>,
    rate: FrameRate,
    /// The song is heard without its voice until the stage is left.
    pub(super) without_voice: bool,
    pub(super) recording: Option<Recording>,
    pub voices: Voices,
}

impl StageExtras {
    pub(super) fn reset_vocal_hint(&mut self) {
        self.vocal_hint = None;
    }

    /// The five seconds start with the first rendered reduction. Silence,
    /// pause and temporarily missing samples must not retrigger the hint.
    pub(super) fn vocal_hint(
        &mut self,
        status: rsing_audio::VocalStatus,
        now: std::time::Instant,
    ) -> rsing_audio::VocalStatus {
        if status.source == rsing_audio::VocalSource::Off {
            return Default::default();
        }
        let (last, since) = self.vocal_hint.get_or_insert((status, now));
        if *last != status {
            (*last, *since) = (status, now);
        }
        if now.duration_since(*since) < std::time::Duration::from_secs(5) {
            status
        } else {
            Default::default()
        }
    }
}

/// Pictures per second, counted over half a second.
#[derive(Default)]
struct FrameRate {
    frames: u32,
    elapsed_ms: f64,
    shown: Option<u32>,
}

impl FrameRate {
    fn frame(&mut self, dt_ms: f64) {
        const COUNTED_MS: f64 = 500.0;
        self.frames += 1;
        self.elapsed_ms += dt_ms;
        if self.elapsed_ms >= COUNTED_MS {
            let rate = f64::from(self.frames) * 1000.0 / self.elapsed_ms;
            self.shown = Some(rate.round() as u32);
            (self.frames, self.elapsed_ms) = (0, 0.0);
        }
    }
}

/// Where clicks belong in a song of `length_ms`: at the start of every note that
/// is sung, at every quarter beat that the stage follows, or at both.
fn click_places<'a>(
    clicks: Clicks,
    voices: impl IntoIterator<Item = &'a rsing_ui::SongVoice>,
    length_ms: f64,
) -> Vec<f64> {
    let mut places = Vec::new();
    let mut beats: Option<(f64, f64)> = None;
    for voice in voices {
        if clicks.on_notes() {
            let sung = voice.model.notes.iter().filter(|note| note.scored);
            places.extend(sung.map(|note| note.start_ms));
        }
        let gap_ms = voice.song.metadata.gap_ms as f64;
        beats.get_or_insert((voice.model.visible_beat_ms(), gap_ms));
    }
    if let Some((beat_ms, gap_ms)) = beats.filter(|(ms, _)| clicks.on_beats() && *ms > 0.0) {
        let first = gap_ms.rem_euclid(beat_ms);
        let count = ((length_ms - first) / beat_ms).max(0.0) as usize;
        places.extend((0..=count).map(|beat| first + beat as f64 * beat_ms));
    }
    places.sort_by(f64::total_cmp);
    // A note on the beat is one click, and so are two voices.
    places.dedup_by(|a, b| *a - *b < 5.0);
    places
}

/// How the video of a song is drawn behind the singers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct VideoLook {
    pub half: bool,
    pub fit: rsing_video::Fit,
}

impl VideoLook {
    /// The place of the video on a stage of this size.
    pub(super) fn place(self, w: f32, h: f32) -> [f32; 4] {
        if self.half {
            [w / 4.0, h / 4.0, w / 2.0, h / 2.0]
        } else {
            [0.0, 0.0, w, h]
        }
    }
}

/// K temporarily selects the backing, or the full mix when the slider is at zero.
/// A new medley excerpt must use the same choice as the previous one.
fn apply_vocals(audio: &AudioPlayer, chosen: i64, toggled: bool) -> bool {
    let mute = toggled && chosen > 0;
    let available = audio.set_without_voice(mute);
    audio.set_vocal_level(if toggled && chosen == 0 { 100 } else { chosen });
    available
}

impl App {
    /// The look of the video for the chosen song.
    pub(super) fn video_look(&self) -> VideoLook {
        // The camera always fills the picture.
        if self.song_camera.layer().is_some() {
            return VideoLook::default();
        }
        let prefs = &self.settings.singing;
        let song = self.game.selected_song().map_or("", |e| &e.facts.key);
        VideoLook {
            half: prefs.video == VideoShow::Half,
            fit: match prefs.fit_of(song) {
                VideoFit::Fill => rsing_video::Fit::Cover,
                VideoFit::Stretch => rsing_video::Fit::Stretch,
                VideoFit::Bars => rsing_video::Fit::Contain,
            },
        }
    }

    /// Whether the round that is set up now can become a record: everybody
    /// earns the usual points, and no rule ends the song early.
    pub(super) fn round_is_ranked(&self, singers: usize) -> bool {
        let prefs = &self.settings.singing;
        let usual = self.round_rules().is_none_or(|(mode, entrants, _)| {
            mode.promises_records() && entrants.iter().all(|e| e.handicap == 1.0)
        });
        usual && prefs.line_bonus && !(self.sings_together() && singers > 1)
    }

    /// In a contest everybody sings for themselves.
    pub(super) fn sings_together(&self) -> bool {
        (self.game.session.together || self.settings.singing.sing_together) && !self.in_contest()
    }

    /// How loud the original voice is. Karaoke has a level of its own.
    pub(super) fn vocal_level_of(&self, settings: &rsing_library::Settings) -> i64 {
        match self.game.session.karaoke {
            true => settings.singing.karaoke_vocals,
            false => settings.singing.vocal_level,
        }
    }

    /// Give the song that is about to start its loudness, its clicks and its
    /// look. `length_ms`: how long it plays.
    pub(super) fn set_the_stage(
        &self,
        audio: &AudioPlayer,
        engine: &rsing_ui::GameplayEngine,
        voices: &[rsing_ui::SongVoice],
        show: &mut rsing_ui::show::Show,
        length_ms: f64,
    ) {
        let prefs = &self.settings.singing;
        audio.set_volume(prefs.song_volume as f32 / 100.0);
        let level = self.vocal_level_of(&self.settings);
        apply_vocals(audio, level, self.stage_extras.without_voice);
        let mut clicks = click_places(prefs.clicks, engine.sung(voices), length_ms);
        self.contest.silence.quiet(&mut clicks);
        audio.set_clicks(clicks);
        show.set_options(StageOptions::from(prefs));
    }

    /// Record the voices from now on, if the players want that.
    pub(super) fn start_voice_recording(
        &mut self,
        mic: &rsing_platform::mic::MicCapture,
        song: &rsing_format::Song,
        names: &[String],
    ) {
        self.stage_extras.voices = Voices::None;
        self.stage_extras.recording = None;
        let wanted = self.settings.singing.record_voices;
        mic.keep_all(wanted);
        if wanted {
            let when = config::format_local_date(rsing_library::stats::now()).replace(':', ".");
            let song = format!("{} - {}", song.metadata.artist, song.metadata.title);
            let title = format!("{when} {song}");
            let base = config::recordings_dir(&self.settings.output_folder);
            self.stage_extras.recording = Some(Recording::start(base, title, names.to_vec()));
        }
    }

    /// The players do not want it any more: nothing of it stays.
    pub(super) fn stop_voice_recording(&mut self, mic: &rsing_platform::mic::MicCapture) {
        self.stage_extras.recording = None;
        mic.keep_all(false);
    }

    /// Hand the newest voices to the recording and say on the stage that it
    /// runs. Nothing is kept during a pause.
    pub(super) fn record_voices(&mut self) {
        let Screen::Gameplay(session) = &mut self.screen else {
            return;
        };
        let running =
            self.game.state == AppState::Gameplay && session.runs() && !session.resuming();
        let recording = &mut self.stage_extras.recording;
        if let Some(writer) = recording {
            let heard = session.mic.take_all();
            let position_ms = session.audio.position_ms();
            let sung_ms = |player| position_ms - session.engine.mic_delay_of(player);
            if running && !writer.hear(heard, sung_ms) {
                // The results page says it, too.
                self.stage_extras.voices = Voices::Failed;
                *recording = None;
                session.mic.keep_all(false);
            }
        }
        session.show.recording = recording.is_some();
    }

    /// The round is over: `completed` ones keep their voices.
    pub(super) fn finish_voice_recording(&mut self, completed: bool) {
        if let Some(recording) = self.stage_extras.recording.take() {
            if completed {
                self.stage_extras.voices = Voices::Saving(recording.keep());
            }
        }
    }

    /// Keys that change something while the song runs; true if this was one.
    pub(super) fn stage_key(&mut self, key: KeyCode) -> bool {
        match key {
            KeyCode::KeyK => self.toggle_voice(),
            KeyCode::KeyA => self.change_video_fit(),
            _ => return false,
        }
        true
    }

    /// The music that belongs to this screen, whether it can be heard or is turned
    /// down to nothing.
    pub(super) fn music(&self) -> Option<Music> {
        let state = self.game.state;
        if self.on_stage() || (state == AppState::SongSelect && self.jukebox.on()) {
            Some(Music::Song)
        } else if state == AppState::Results {
            if self.stage_extras.voices.listening() {
                return Some(Music::Song);
            }
            let media = self.results_media.as_ref();
            media.and_then(|m| m.audio.as_ref()).map(|_| Music::Collage)
        } else if state == AppState::SongSelect || self.contest_preview().is_some() {
            Some(Music::Preview)
        } else {
            self.shows_collage().then_some(Music::Collage)
        }
    }

    /// The page keys make the music of every screen louder or quieter. In a list or in
    /// the help, which lie over the screen, they turn pages.
    pub(super) fn volume_key(&mut self, key: KeyCode) -> bool {
        use rsing_library::SONG_VOLUME_STEP as STEP;
        if self.panel_open() || self.setting_list_open() {
            return false;
        }
        // Only on stage, including the pause menu. Leave text entry and
        // modified letters alone, and keep the original page shortcuts.
        if self.game.state == AppState::Gameplay {
            let delta = match key {
                KeyCode::KeyU if self.modifiers.is_empty() => -STEP,
                KeyCode::KeyI if self.modifiers.is_empty() => STEP,
                KeyCode::PageDown if self.modifiers == ModifiersState::SHIFT => -STEP,
                KeyCode::PageUp if self.modifiers == ModifiersState::SHIFT => STEP,
                _ => 0,
            };
            if delta != 0 {
                self.adjust_vocals(delta);
                return true;
            }
        }
        if !self.modifiers.is_empty() {
            return false;
        }
        let delta = match key {
            KeyCode::PageUp => STEP,
            KeyCode::PageDown => -STEP,
            _ => return false,
        };
        let Some(music) = self.music() else {
            return false;
        };
        let volume = match music {
            Music::Song => &mut self.settings.singing.song_volume,
            Music::Preview => &mut self.settings.preview_volume,
            Music::Collage => &mut self.settings.collage_volume,
        };
        *volume = (*volume + delta).clamp(0, 100);
        let volume = *volume;
        self.save_settings();
        if let Screen::Gameplay(session) = &self.screen {
            session.audio.set_volume(volume as f32 / 100.0);
        }
        self.hint(match music {
            Music::Song => numbered("Song volume {n} %", volume as usize),
            Music::Preview => format!("{} · {volume} %", tr("Preview volume")),
            Music::Collage => format!("{} · {volume} %", tr("Collage volume")),
        });
        true
    }

    /// Pause arrows and vocal shortcuts adjust the level that is currently shown,
    /// even if K temporarily replaced the saved value.
    pub(super) fn adjust_vocals(&mut self, delta: i64) {
        let Screen::Gameplay(session) = &self.screen else {
            return;
        };
        let current = session.audio.vocal_status().level;
        let level = (current + delta).clamp(0, 100);
        if current != level {
            self.stage_extras.reset_vocal_hint();
        }
        let prefs = &mut self.settings.singing;
        match self.game.session.karaoke {
            true => prefs.karaoke_vocals = level,
            false => prefs.vocal_level = level,
        }
        self.stage_extras.without_voice = false;
        apply_vocals(&session.audio, level, false);
        self.save_settings();
    }

    fn toggle_voice(&mut self) {
        let Screen::Gameplay(session) = &self.screen else {
            return;
        };
        let toggle = !self.stage_extras.without_voice;
        let level = self.vocal_level_of(&self.settings);
        if apply_vocals(&session.audio, level, toggle) {
            self.stage_extras.reset_vocal_hint();
            self.stage_extras.without_voice = toggle;
        } else {
            self.hint(tr("The voice can only be removed from a stereo recording").into());
        }
    }

    fn change_video_fit(&mut self) {
        let shown = matches!(&self.screen,
            Screen::Gameplay(session) if session.playback.video_path.is_some());
        if !shown {
            return self.hint(tr("No video is shown").into());
        }
        let Some(song) = self.game.selected_song().map(|e| e.facts.key.clone()) else {
            return;
        };
        let fit = self.settings.singing.next_fit(&song);
        self.save_settings();
        let fit = tr(rsing_ui::settings_page::fit_name(fit));
        self.hint(format!("{} · {fit}", tr("Picture format")));
    }

    fn hint(&mut self, text: String) {
        self.stage_extras.hint = Some((text, 0.0));
    }

    /// Follow what does not depend on the screen, once per frame.
    pub(super) fn update_stage_extras(&mut self, dt_ms: f64) {
        let on_stage = self.on_stage();
        let contest = self.in_contest();
        let music = self.music().is_some();
        let extras = &mut self.stage_extras;
        extras.rate.frame(dt_ms);
        extras.without_voice &= on_stage;
        if let Some((_, age_ms)) = &mut extras.hint {
            *age_ms += dt_ms;
        }
        extras
            .hint
            .take_if(|(_, age)| !(on_stage || contest || music) || *age >= HINT_MS);
        if !on_stage {
            // Left without a result.
            extras.recording = None;
        }
        if self.game.state == AppState::Results || (contest && !on_stage) {
            let volume = self.settings.singing.song_volume as f32 / 100.0;
            extras.voices.poll(volume);
            if contest && matches!(extras.voices, Voices::Failed) {
                // The table of a contest has no place for it.
                extras.voices = Voices::None;
                let text = tr("The voices could not be saved").into();
                extras.hint = Some((text, HINT_MS - FAILURE_MS));
            }
        } else if !on_stage {
            extras.voices = Voices::None;
        }
        // The replay makes room for the voices.
        let share = if self.stage_extras.voices.listening() {
            0.0
        } else {
            self.settings.collage_volume as f32 / 100.0
        };
        if let Some(media) = &mut self.results_media {
            media.volume = share;
        }
    }

    /// Listen to the recorded voices, or stop that.
    pub(super) fn listen_to_voices(&mut self) {
        let media = self.results_media.as_ref();
        let song = media
            .and_then(|m| m.audio.as_ref())
            .and_then(|a| a.decoded());
        let start_ms = media.map_or(0.0, |media| media.start_ms);
        self.stage_extras.voices.listen(song, start_ms);
    }
}

/// What the button of the recorded voices says. `V` has a button of a controller
/// only here; it changes the view of a song elsewhere.
pub(super) fn voices_caption(words: &str) -> String {
    match rsing_ui::pad::sign(rsing_render::PadSign::Stick) {
        Some(sign) => format!("{sign} {words}"),
        None => format!("V · {words}"),
    }
}

impl StageExtras {
    /// The frame rate and the answer to the last key, over every screen.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw(
        &self,
        prefs: &SingingPrefs,
        gpu: &Gpu,
        text: &mut TextRenderer,
        list: &mut DrawList,
        w: f32,
        h: f32,
    ) {
        let s = rsing_ui::viewport_scale(w, h);
        if let Some(rate) = self.rate.shown.filter(|_| prefs.show_frame_rate) {
            let shown = numbered("{n} pictures/s", rate as usize);
            let font = FontSpec::body(14.0 * s);
            let width = text.measure(&shown, font, None).0;
            let start = list.items.len();
            let (x, y) = (w - width - 12.0 * s, h - 24.0 * s);
            starlight::label(text, gpu, list, &shown, x, y, font, ON_SCRIM, width + s);
            list.outline_since(start, 1.2 * s, Color::BLACK.with_alpha(0.7));
        }
        let Some((hint, age_ms)) = &self.hint else {
            return;
        };
        let alpha = ((HINT_MS - age_ms) / 250.0).clamp(0.0, 1.0) as f32;
        let font = FontSpec::body(24.0 * s);
        let width = text.measure(hint, font, None).0.min(w * 0.8);
        let place = Rect::new(
            (w - width) / 2.0 - 24.0 * s,
            h * 0.42,
            width + 48.0 * s,
            52.0 * s,
        );
        let start = list.items.len();
        let radius = place.h / 2.0;
        list.rrect(
            place.x,
            place.y,
            place.w,
            place.h,
            radius,
            SCRIM.with_alpha(0.88),
        );
        list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, PANEL_BORDER);
        let (x, y) = (place.x + 24.0 * s, place.centery() - font.size * 0.64);
        starlight::label(text, gpu, list, hint, x, y, font, ON_SCRIM, width + s);
        list.present_since(start, [0.0; 2], alpha);
    }

    /// What became of the recorded voices, in the corner of the results page.
    pub(super) fn draw_voices(
        &self,
        gpu: &Gpu,
        text: &mut TextRenderer,
        list: &mut DrawList,
        w: f32,
        h: f32,
        hits: &mut Vec<HitRegion>,
    ) {
        let (caption, icon, usable) = match &self.voices {
            Voices::None => return,
            Voices::Saving(_) => (tr("Saving the voices…").to_string(), "mic", false),
            Voices::Failed => (tr("The voices could not be saved").into(), "cross", false),
            Voices::Saved(_, Listening::Failed) => {
                (tr("The voices can't be played").into(), "cross", false)
            }
            Voices::Saved(..) if self.voices.listening() => {
                (voices_caption(tr("Stop the voices")), "pause", true)
            }
            Voices::Saved(..) => (voices_caption(tr("Listen to the voices")), "play", true),
        };
        let s = rsing_ui::viewport_scale(w, h);
        let font = FontSpec::body(16.0 * s);
        let width = text.measure(&caption, font, None).0 + 52.0 * s;
        let place = Rect::new(w - width - 24.0 * s, 18.0 * s, width, 34.0 * s);
        let radius = place.h / 2.0;
        list.rrect(
            place.x,
            place.y,
            place.w,
            place.h,
            radius,
            rsing_render::PANEL,
        );
        list.rrect_stroke(place.x, place.y, place.w, place.h, radius, s, PANEL_BORDER);
        let ink = rsing_render::TEXT;
        starlight::button_content(text, gpu, list, &caption, place, font, ink, Some(icon));
        if usable {
            // The same key shows other views of a song.
            hits.push(HitRegion::new(place, Action::Command(Command::View)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{app_with, long_session};

    fn singing() -> App {
        let session = long_session();
        let mut app = app_with(&session.song);
        app.game.library[0].facts.key = "song".into();
        app.game.session.song_index = Some(0);
        app.screen = Screen::Gameplay(Box::new(session));
        app
    }

    fn session(app: &mut App) -> &mut GameplaySession {
        match &mut app.screen {
            Screen::Gameplay(session) => session,
            Screen::None => panic!("no song"),
        }
    }

    #[test]
    fn clicks_stand_at_notes_and_beats_and_never_twice() {
        // 125 ms per chart beat, 500 ms per quarter; the last note is free.
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:200\n: 0 2 0 a\n: 2 2 4 b\n: 4 2 0 c\nF 6 2 0 d\n- 8\nE",
        );
        let voices = rsing_ui::SongVoice::all(&song);
        let places = |clicks| click_places(clicks, &voices, 1_500.0);
        assert!(places(Clicks::Off).is_empty());
        assert_eq!(places(Clicks::Notes), [200.0, 450.0, 700.0]);
        assert_eq!(places(Clicks::Beat), [200.0, 700.0, 1_200.0]);
        assert_eq!(places(Clicks::Both), [200.0, 450.0, 700.0, 1_200.0]);
        assert!(click_places(Clicks::Both, [], 1_000.0).is_empty());
        let mut broken = song.clone();
        broken.metadata.bpm = 0.0;
        let voices = rsing_ui::SongVoice::all(&broken);
        assert!(click_places(Clicks::Beat, &voices, 1_000.0).is_empty());
    }

    #[test]
    fn half_a_video_stands_in_the_middle() {
        let full = VideoLook::default();
        assert_eq!(full.place(800.0, 400.0), [0.0, 0.0, 800.0, 400.0]);
        let half = VideoLook { half: true, ..full };
        assert_eq!(half.place(800.0, 400.0), [200.0, 100.0, 400.0, 200.0]);
    }

    #[test]
    fn the_frame_rate_is_an_average() {
        let mut rate = FrameRate::default();
        for _ in 0..29 {
            rate.frame(1000.0 / 60.0);
        }
        assert_eq!(rate.shown, None);
        rate.frame(1000.0 / 60.0);
        rate.frame(1000.0 / 60.0);
        assert_eq!(rate.shown, Some(60));
    }

    #[test]
    fn the_song_gets_louder_and_quieter_while_it_runs() {
        let mut app = singing();
        app.key_down(KeyCode::PageUp, None);
        assert_eq!(app.settings.singing.song_volume, 100, "that is the most");
        for _ in 0..3 {
            app.key_down(KeyCode::PageDown, None);
        }
        assert_eq!(app.settings.singing.song_volume, 85);
        assert_eq!(session(&mut app).audio.volume(), 0.85);
        assert!(app.stage_extras.hint.is_some());
        app.update_stage_extras(HINT_MS);
        assert!(app.stage_extras.hint.is_none());
    }

    #[test]
    fn the_page_keys_change_the_music_of_every_screen() {
        let volumes = |app: &App| {
            let settings = &app.settings;
            let song = settings.singing.song_volume;
            [song, settings.preview_volume, settings.collage_volume]
        };
        let mut app = singing();
        app.screen = Screen::None;
        app.settings.background_mode = "collage".into();
        app.settings.singing.song_volume = 50;
        app.settings.preview_volume = 50;
        app.settings.collage_volume = 50;
        app.game.state = AppState::SongSelect;
        app.key_down(KeyCode::PageUp, None);
        assert_eq!(volumes(&app), [50, 55, 50]);
        assert_eq!(app.preview_wish().volume, 0.55);
        app.update_stage_extras(10.0);
        let hint = app.stage_extras.hint.as_ref().map(|(text, _)| &**text);
        assert_eq!(hint, Some("Preview volume · 55 %"));
        // Playback plays whole songs, and has the volume of a song.
        app.start_jukebox();
        assert!(app.jukebox.on());
        app.key_down(KeyCode::PageDown, None);
        assert_eq!(volumes(&app), [45, 55, 50]);
        app.jukebox = Default::default();
        // The help lies over the screen and scrolls.
        app.key_down(KeyCode::F1, None);
        app.key_down(KeyCode::PageDown, None);
        assert_eq!(volumes(&app), [45, 55, 50]);
        app.key_down(KeyCode::F1, None);

        for (nth, state) in [
            AppState::MainMenu,
            AppState::PartyMenu,
            AppState::PlayerSelect,
            AppState::Settings,
            AppState::OpenMic,
        ]
        .into_iter()
        .enumerate()
        {
            app.game.state = state;
            let category = app.settings_page.category;
            app.key_down(KeyCode::PageDown, None);
            assert_eq!(volumes(&app)[2], 45 - 5 * nth as i64, "{state:?}");
            assert_eq!(app.settings_page.category, category);
        }
        // Without music the keys keep their other meaning.
        app.settings.background_mode = "animation".into();
        app.game.state = AppState::Settings;
        let (before, category) = (volumes(&app), app.settings_page.category);
        app.key_down(KeyCode::PageDown, None);
        assert_eq!(volumes(&app), before);
        assert_ne!(app.settings_page.category, category);
        app.game.state = AppState::Stats;
        assert_eq!(app.music(), None);
    }

    #[test]
    fn vocal_hint_lasts_five_seconds_from_activation_or_change() {
        use rsing_audio::{VocalSource, VocalStatus};
        use std::time::{Duration, Instant};
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut stage = StageExtras::default();
        let off = VocalStatus::default();
        let a = VocalStatus {
            source: VocalSource::StereoCenter,
            level: 60,
        };
        let b = VocalStatus { level: 55, ..a };
        assert_eq!(stage.vocal_hint(off, start), off);
        assert_eq!(stage.vocal_hint(a, at(7000)), a);
        assert_eq!(stage.vocal_hint(a, at(11999)), a);
        assert_eq!(stage.vocal_hint(a, at(12000)), off);
        assert_eq!(stage.vocal_hint(off, at(12100)), off);
        assert_eq!(stage.vocal_hint(a, at(12200)), off);
        assert_eq!(stage.vocal_hint(b, at(13000)), b);
        assert_eq!(stage.vocal_hint(a, at(17000)), a);
        assert_eq!(stage.vocal_hint(a, at(21999)), a);
        assert_eq!(stage.vocal_hint(a, at(22000)), off);
        stage.reset_vocal_hint();
        assert_eq!(stage.vocal_hint(a, at(23000)), a);
    }
    #[test]
    fn vocal_letter_keys_are_free_outside_gameplay_and_with_modifiers() {
        let mut app = singing();
        app.game.state = AppState::SongSelect;
        assert!(!app.volume_key(KeyCode::KeyU));
        assert!(!app.volume_key(KeyCode::KeyI));
        app.game.state = AppState::Gameplay;
        for modifier in [
            ModifiersState::CONTROL,
            ModifiersState::ALT,
            ModifiersState::SHIFT,
            ModifiersState::SUPER,
        ] {
            app.modifiers = modifier;
            assert!(!app.volume_key(KeyCode::KeyU));
            assert!(!app.volume_key(KeyCode::KeyI));
        }
        assert_eq!(app.settings.singing.vocal_level, 100);
    }

    #[test]
    fn vocal_letter_keys_work_on_stage_and_in_pause() {
        let mut app = singing();
        let master = app.settings.singing.song_volume;
        for paused in [false, true] {
            if paused {
                app.key_down(KeyCode::KeyP, None);
            }
            app.key_down(KeyCode::KeyU, Some('u'));
            assert_eq!(session(&mut app).audio.vocal_status().level, 95);
            app.key_down(KeyCode::KeyI, Some('i'));
            assert_eq!(session(&mut app).audio.vocal_status().level, 100);
            assert_eq!(app.user_paused(), paused);
            assert_eq!(app.settings.singing.song_volume, master);
        }
    }

    #[test]
    fn vocal_shortcuts_keep_the_master_level() {
        let mut app = singing();
        let backing = session(&mut app).audio.attach_backing().unwrap();
        assert_eq!(backing.ready_frames(), 0);
        let master = app.settings.singing.song_volume;
        app.modifiers = ModifiersState::SHIFT;
        app.key_down(KeyCode::PageDown, None);
        assert_eq!(app.settings.singing.vocal_level, 95);
        assert_eq!(app.settings.singing.song_volume, master);
        app.modifiers = ModifiersState::empty();
        app.key_down(KeyCode::KeyK, None);
        assert!(app.stage_extras.without_voice);
        // The control responds even while the backing is still loading.
        assert_eq!(app.gameplay_controls().vocals.level, 0);
        app.key_down(KeyCode::KeyK, None);
        assert!(!app.stage_extras.without_voice);
        assert_eq!(app.gameplay_controls().vocals.level, 95);
        assert_eq!(app.settings.singing.vocal_level, 95);
    }

    #[test]
    fn stereo_vocal_keys_and_toggle_follow_the_slider_without_extra_notices() {
        let mut app = singing();
        session(&mut app)
            .audio
            .load_decoded(Arc::new(rsing_audio::DecodedAudio {
                samples: vec![0.2; 12000],
                channels: 2,
                sample_rate: 1000,
            }));
        let feed = |app: &mut App| {
            let audio = &session(app).audio;
            audio
                .core()
                .lock()
                .unwrap()
                .consume(&mut [0.; 200], 1000, 2, audio.clock());
            audio.active_vocal_status()
        };
        assert_eq!(feed(&mut app).source, rsing_audio::VocalSource::Off);
        for (key, level) in [
            (KeyCode::KeyU, 95),
            (KeyCode::KeyK, 0),
            (KeyCode::KeyK, 95),
            (KeyCode::KeyI, 100),
        ] {
            app.key_down(key, None);
            let status = feed(&mut app);
            assert_eq!(status.level, level);
            assert_eq!(app.gameplay_controls().vocals.level, level);
            assert_eq!(
                status.source == rsing_audio::VocalSource::StereoCenter,
                level < 100
            );
            assert!(app.stage_extras.hint.is_none());
        }
        app.adjust_vocals(-100);
        app.key_down(KeyCode::KeyK, None);
        assert_eq!(feed(&mut app).level, 100);
        app.key_down(KeyCode::KeyK, None);
        assert_eq!(feed(&mut app).level, 0);
    }

    #[test]
    fn the_voice_leaves_stereo_songs_only() {
        let mut app = singing();
        app.key_down(KeyCode::KeyK, None);
        assert!(!app.stage_extras.without_voice, "the song is mono");
        session(&mut app)
            .audio
            .load_decoded(Arc::new(rsing_audio::DecodedAudio {
                samples: vec![0.0; 60_000],
                channels: 2,
                sample_rate: 1_000,
            }));
        app.key_down(KeyCode::KeyK, None);
        assert!(session(&mut app).audio.is_without_voice());
        // The next excerpt of a Medley goes on like this, the next round not.
        app.update_stage_extras(10.0);
        assert!(app.stage_extras.without_voice);
        app.key_down(KeyCode::KeyK, None);
        assert!(!session(&mut app).audio.is_without_voice());
        app.stage_extras.without_voice = true;
        app.game.state = AppState::SongSelect;
        app.update_stage_extras(10.0);
        assert!(!app.stage_extras.without_voice);
    }

    #[test]
    fn a_song_remembers_the_shape_of_its_video() {
        let mut app = singing();
        app.key_down(KeyCode::KeyA, None);
        assert!(app.settings.singing.song_fits.is_empty(), "it has no video");
        session(&mut app).playback.video_path = Some("video.mp4".into());
        assert_eq!(app.video_look().fit, rsing_video::Fit::Cover);
        app.key_down(KeyCode::KeyA, None);
        assert_eq!(app.video_look().fit, rsing_video::Fit::Stretch);
        app.key_down(KeyCode::KeyA, None);
        assert_eq!(app.video_look().fit, rsing_video::Fit::Contain);
        app.settings.singing.video_fit = VideoFit::Stretch;
        assert_eq!(app.video_look().fit, rsing_video::Fit::Contain);
        app.game.library[0].facts.key = "other".into();
        assert_eq!(app.video_look().fit, rsing_video::Fit::Stretch);
    }

    #[test]
    fn only_usual_rounds_can_be_records() {
        let mut app = singing();
        assert!(app.round_is_ranked(4));
        app.settings.singing.sing_together = true;
        assert!(app.round_is_ranked(1) && !app.round_is_ranked(2));
        app.settings.singing.sing_together = false;
        app.settings.singing.line_bonus = false;
        assert!(!app.round_is_ranked(1));
    }

    #[test]
    fn a_contest_reports_voices_that_could_not_be_saved() {
        let mut app = singing();
        app.contest = party::Contest::new(&app.settings);
        app.open_party();
        app.key_down(KeyCode::Enter, None);
        assert!(app.in_contest());
        let (done, outcome) = std::sync::mpsc::channel();
        app.stage_extras.voices = Voices::Saving(outcome);
        app.update_stage_extras(10.0);
        assert!(
            app.stage_extras.hint.is_none(),
            "the files are not finished"
        );
        done.send(Err("disk full".into())).unwrap();
        app.update_stage_extras(10.0);
        app.update_stage_extras(FAILURE_MS - 100.0);
        let hint = app.stage_extras.hint.as_ref().map(|(text, _)| &**text);
        assert_eq!(hint, Some("The voices could not be saved"));
        app.update_stage_extras(200.0);
        assert!(app.stage_extras.hint.is_none(), "it is said once");
        // Writing had already failed during the song.
        app.stage_extras.voices = Voices::Failed;
        app.update_stage_extras(10.0);
        assert!(app.stage_extras.hint.is_some());
    }

    #[test]
    fn voices_are_only_recorded_when_that_is_wanted() {
        let mut app = singing();
        app.record_voices();
        assert!(!session(&mut app).show.recording);
        let folder = std::env::temp_dir().join(format!("rsing-stage-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let writer = Recording::start(folder.clone(), "song".into(), vec!["A".into()]);
        app.stage_extras.recording = Some(writer);
        app.record_voices();
        assert!(session(&mut app).show.recording, "everybody sees it");
        // Leaving the song forgets it.
        app.game.state = AppState::SongSelect;
        app.update_stage_extras(10.0);
        assert!(app.stage_extras.recording.is_none());
        assert!(matches!(app.stage_extras.voices, Voices::None));
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let empty = || std::fs::read_dir(&folder).is_ok_and(|mut f| f.next().is_none());
        while !empty() && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert!(empty());
        std::fs::remove_dir_all(folder).unwrap();
    }
}
