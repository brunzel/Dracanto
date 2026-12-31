//! Player selection: who sings, with which microphone and how strictly.

use super::*;
use rsing_platform::mic::MicState;
use rsing_render::DANGER;
use rsing_scoring::Difficulty;
use rsing_ui::mic_test::{mic_notice, MUTED_HELP};

impl App {
    /// Difficulties of the next round. A contest has one level for everybody.
    pub(super) fn round_difficulties(&self, singers: usize) -> Vec<Difficulty> {
        self.levels_of(&self.settings, singers)
    }

    /// The same with other settings.
    pub(super) fn levels_of(
        &self,
        settings: &rsing_library::Settings,
        singers: usize,
    ) -> Vec<Difficulty> {
        if let Some(game) = &self.contest.game {
            let common = Difficulty::parse(&game.options().difficulty);
            vec![common.unwrap_or(Difficulty::Easy); singers]
        } else {
            rsing_ui::difficulty::of_players(settings, singers)
        }
    }

    /// Next difficulty for the selected singer, or for everybody while no
    /// singer is selected.
    pub(super) fn change_setup_difficulty(&mut self) {
        let setup = &self.player_select;
        let singer = (setup.focus < setup.num_players).then_some(setup.focus);
        rsing_ui::difficulty::cycle(&mut self.settings, setup.num_players, singer);
        self.save_settings();
    }

    /// While singing, one key serves everybody. A common level is kept for the
    /// next songs; different own levels come back with the next song.
    pub(super) fn change_round_difficulty(&mut self) {
        let singers = match &self.screen {
            Screen::Gameplay(session) => session.engine.difficulties().len(),
            _ => return,
        };
        let stored = self.round_difficulties(singers);
        let Screen::Gameplay(session) = &mut self.screen else {
            return;
        };
        let next = rsing_ui::difficulty::next_for_all(session.engine.difficulties());
        session.engine.set_difficulty(next);
        session.forget_records();
        if stored.iter().any(|level| *level != stored[0]) {
            return;
        }
        if let Some(game) = &mut self.contest.game {
            game.core_mut().set_difficulty(next);
            self.keep_contest();
            return;
        }
        rsing_ui::difficulty::set_for_all(&mut self.settings, singers, next);
        self.save_settings();
    }
}

impl GameplaySession {
    /// The records belong to the levels of the start.
    pub(super) fn forget_records(&mut self) {
        self.show.set_records(None);
        if let Some(recording) = &mut self.recording {
            recording.changed = true;
        }
    }
}

/// The difficulty at the end of a player button.
struct LevelChip {
    font: FontSpec,
    scale: f32,
    /// Room that it takes from the button; the same for every level, so that
    /// nothing moves when it changes.
    width: f32,
}

impl LevelChip {
    const PADDING: f32 = 12.0;
    const BARS: f32 = 18.0;
    const GAP: f32 = 7.0;
    const MARGIN: f32 = 8.0;

    fn new(text: &mut TextRenderer, pill_h: f32, pill_w: f32, scale: f32) -> Self {
        let font = FontSpec::body(pill_h * 0.34);
        let widest = [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard]
            .map(|level| text.measure(&Self::label(level, true), font, None).0)
            .into_iter()
            .fold(0.0, f32::max);
        let frame = 2.0 * Self::PADDING + Self::BARS + Self::GAP + 2.0 * Self::MARGIN;
        LevelChip {
            font,
            scale,
            width: (widest + frame * scale).min(pill_w * 0.5),
        }
    }

    fn label(level: Difficulty, key: bool) -> String {
        let name = tr(level.as_str());
        if !key {
            return name.to_string();
        }
        match pad::sign(rsing_render::PadSign::West) {
            Some(sign) => format!("{sign} {name}"),
            None => format!("{name} · D"),
        }
    }

    fn draw(
        &self,
        level: Difficulty,
        key: bool,
        rect: Rect,
        gpu: &Gpu,
        text: &mut TextRenderer,
        list: &mut DrawList,
    ) {
        let s = self.scale;
        let margin = Self::MARGIN * s;
        let x = rect.x + margin;
        let (w, h) = (rect.w - 2.0 * margin, rect.h - 2.0 * margin);
        let y = rect.y + margin;
        list.rrect(x, y, w, h, h / 2.0, rsing_render::SURFACE_SOFT);
        list.rrect_stroke(x, y, w, h, h / 2.0, s, PANEL_BORDER);
        let bars = Self::BARS * s;
        let bars_h = h * 0.46;
        rsing_ui::difficulty::draw_level(
            list,
            Rect::new(x + Self::PADDING * s, y + (h - bars_h) / 2.0, bars, bars_h),
            level,
            ACCENT,
            rsing_render::TEXT_MUTED.with_alpha(0.35),
        );
        let label_x = x + (Self::PADDING + Self::GAP) * s + bars;
        let room = x + w - Self::PADDING * s - label_x;
        let label = Self::label(level, key);
        let (_, label_h) = text.measure(&label, self.font, None);
        rsing_ui::starlight::label(
            text,
            gpu,
            list,
            &label,
            label_x,
            y + (h - label_h) / 2.0,
            self.font,
            rsing_render::TEXT,
            room,
        );
    }
}

/// Profile setup: selectable player buttons and explicit count/start controls.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_player_select(
    ps: &rsing_ui::PlayerSelectState,
    together: bool,
    levels: &[Difficulty],
    mic: Option<&microphones::SetupMic>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let margin_x = w * 0.06;
    let title_y = h * 0.10;
    let title = tr("Who's singing?");
    let title_font = FontSpec::heading(ui_height(w, h, 0.085));
    let (_, th) = text.measure(title, title_font, None);
    text_draw(
        gpu,
        text,
        list,
        margin_x,
        title_y,
        title,
        title_font,
        rsing_render::TEXT,
        None,
    );
    let rule_h = (h * 0.007).max(3.0);
    list.rrect(
        margin_x + 4.0,
        title_y + th + h * 0.012,
        w * 0.085,
        rule_h,
        rule_h / 2.0,
        ACCENT,
    );
    let hint = if together {
        tr("Share the average score for this song. No records.")
    } else {
        tr("Select a player to choose a profile. Unassigned players are guests.")
    };
    let hint_font = FontSpec::body(ui_height(w, h, 0.032));
    let hint_y = title_y + th + h * 0.012 + rule_h + h * 0.02;
    text_draw(
        gpu,
        text,
        list,
        margin_x + 4.0,
        hint_y,
        hint,
        hint_font,
        rsing_render::TEXT_DIM,
        None,
    );

    let layout = ps.layout();
    let scale = rsing_ui::viewport_scale(w, h);
    let left = (w - 1280.0 * scale) / 2.0;
    let pill_h = layout.targets[0].h * scale;
    let chip_d = layout.avatar * scale;
    let gap_chip = layout.avatar_gap * scale;
    let pill_w = layout.targets[0].w * scale - chip_d - gap_chip;
    let name_size = (pill_h * 0.5).clamp(20.0 * scale, 26.0 * scale);
    let name_font = FontSpec::body(name_size);
    let chip = LevelChip::new(text, pill_h, pill_w, scale);
    let selected = (ps.focus < ps.num_players).then_some(ps.focus);
    for i in 0..ps.num_players {
        let color = PLAYER_COLORS[i % PLAYER_COLORS.len()];
        let active = i == ps.focus && !ps.confirmed;
        let bounds = layout.targets[i];
        let cy = (bounds.y + bounds.h / 2.0) * scale;
        let cx = left + bounds.x * scale;
        // Avatar chip: tinted disc + mic icon (player identity color).
        // The own voice fills it, so everybody finds the own microphone.
        let level = mic.map_or(0.0, |mic| mic.levels[i]);
        let notice = mic.and_then(|mic| mic_notice(mic.states[i]));
        let chip_color = if notice.is_some() { DANGER } else { color };
        let tint = rsing_render::BG.lerp(chip_color, 0.14);
        list.circle(cx, cy - chip_d / 2.0, chip_d, tint);
        let voice_d = chip_d * level.sqrt();
        list.circle(
            cx + (chip_d - voice_d) / 2.0,
            cy - voice_d / 2.0,
            voice_d,
            color.with_alpha(0.45),
        );
        list.circle_stroke(cx, cy - chip_d / 2.0, chip_d, 1.0, chip_color);
        let icon_d = chip_d * 0.55;
        rsing_render::draw_icon(
            list,
            "mic",
            rsing_render::Rect::new(
                cx + chip_d / 2.0 - icon_d / 2.0,
                cy - icon_d / 2.0,
                icon_d,
                icon_d,
            ),
            chip_color.lerp(rsing_render::TEXT, level),
        );
        // Name pill.
        let px = cx + chip_d + gap_chip;
        let py = cy - pill_h / 2.0;
        let player = Rect::new(cx, py, chip_d + gap_chip + pill_w, pill_h);
        hits.push(HitRegion::new(player, Action::Player(i)).rounded(pill_h / 2.0));
        if active {
            rsing_ui::motion::mark_focus(Action::Player(i), player, pill_h / 2.0);
            list.glow_rrect(px, py, pill_w, pill_h, pill_h / 2.0, color, 0.4);
        }
        list.gradient(
            px,
            py,
            pill_w,
            pill_h,
            pill_h / 2.0,
            rsing_render::PANEL.lerp(color, if active { 0.13 } else { 0.03 }),
            rsing_render::PANEL,
            true,
        );
        list.rrect_stroke(
            px,
            py,
            pill_w,
            pill_h,
            pill_h / 2.0,
            scale,
            if active { color } else { PANEL_BORDER },
        );
        let raw = ps.names.get(i).cloned().unwrap_or_default();
        let name = if raw.is_empty() {
            numbered("Player {n}", i + 1)
        } else {
            raw
        };
        let label = if ps.profile_ids[i].is_none() {
            format!("{} · {}", name, tr("Guest"))
        } else {
            name
        };
        // The mark that stands for this singer during the song.
        let mark = if ps.num_players > 1 {
            22.0 * scale
        } else {
            0.0
        };
        if mark > 0.0 {
            let center = (px + mark, cy);
            rsing_ui::shapes::player_mark(list, i, center, 12.0 * scale, color);
        }
        rsing_ui::starlight::button_content(
            text,
            gpu,
            list,
            &label,
            Rect::new(px + mark, py, pill_w - chip.width - mark, pill_h),
            name_font,
            rsing_render::TEXT,
            None,
        );
        let rect = Rect::new(px + pill_w - chip.width, py, chip.width, pill_h);
        // Without a selected singer the key changes everybody.
        let key = selected.is_none_or(|player| player == i);
        chip.draw(levels[i], key, rect, gpu, text, list);
        hits.push(HitRegion::new(rect, Action::PlayerDifficulty(i)).rounded(pill_h / 2.0));
        if let Some(notice) = notice {
            rsing_ui::starlight::label(
                text,
                gpu,
                list,
                tr(notice),
                px + pill_h / 2.0,
                py + pill_h + 5.0 * scale,
                FontSpec::body(14.0 * scale),
                DANGER,
                pill_w - pill_h,
            );
        }
    }
    let muted = mic.is_some_and(|mic| mic.states[..ps.num_players].contains(&MicState::Muted));
    if muted {
        let help = muted_help(&layout.targets[..ps.num_players], left, scale);
        let font = FontSpec::body(18.0 * scale);
        rsing_ui::starlight::paragraph(text, gpu, list, tr(MUTED_HELP), help, font, DANGER);
    }
    let mut c = rsing_ui::stats::Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left: (w - 1280.0 * scale) / 2.0,
    };
    c.stepper(
        &format!("{}: {}", tr("Player count"), ps.num_players),
        layout.bounds(ps.num_players),
        [
            Action::SetupCount(-1),
            Action::SetupAdjust(ps.num_players),
            Action::SetupCount(1),
        ],
        ps.focus == ps.num_players,
        ps.adjusting,
    );
    c.button(
        tr("Sing"),
        layout.bounds(ps.start_focus()),
        Action::Command(Command::Confirm),
        ps.focus == ps.start_focus(),
    );
    c.button(
        tr("Back"),
        layout.bounds(ps.start_focus() + 1),
        Action::Command(Command::Back),
        ps.focus == ps.start_focus() + 1,
    );
    c.label(
        &pad::with_actions(&format!(
            "{}   {}",
            ps.setup_hint(),
            pad::caption("F10", tr("Phone QR code"))
        )),
        80.0,
        676.0,
        17.0,
        1120.0,
        rsing_render::TEXT_DIM,
    );
}

/// Below the singers and their notices, above the buttons.
fn muted_help(singers: &[Rect], left: f32, scale: f32) -> Rect {
    let bottom = singers.iter().map(Rect::bottom).fold(0.0, f32::max);
    Rect::new(
        left + singers[0].x * scale,
        (bottom + 44.0) * scale,
        560.0 * scale,
        84.0 * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::stats::{worker::Worker, Person};
    use Difficulty::{Easy, Hard, Medium};

    /// A synthetic library with one silent song, and settings that are saved
    /// next to it.
    struct Stage {
        app: App,
        folder: PathBuf,
    }

    impl Stage {
        fn new(name: &str, singers: usize) -> Self {
            let folder =
                std::env::temp_dir().join(format!("rsing-setup-{name}-{}", std::process::id()));
            std::fs::create_dir_all(&folder).unwrap();
            let chart = folder.join("song.txt");
            let text =
                "#TITLE:Levels\n#ARTIST:Synthetic\n#BPM:120\n#AUDIO:song.wav\n: 0 4 0 la\nE\n";
            std::fs::write(&chart, text).unwrap();
            let entry = rsing_library::SongIndexEntry {
                facts: Default::default(),
                medley: None,
                title: "Levels".into(),
                lyrics: Default::default(),
                artist: "Synthetic".into(),
                txt_path: chart,
                folder: folder.clone(),
                metadata: rsing_format::parse_song(text).metadata,
                category: "Test".into(),
                audio: None,
                video: None,
                cover: None,
                background: None,
            };
            let mut app = App::from_library(
                vec![entry],
                Default::default(),
                rsing_render::ThemeCatalog::from_dir(std::path::Path::new(
                    "/nonexistent-rsing-themes",
                )),
            );
            app.settings_file = Some(folder.join("settings.json"));
            app.settings.difficulty = "medium".into();
            app.statistics.worker = Some(Worker::open(None));
            app.game.session.song_index = Some(0);
            app.game.state = AppState::PlayerSelect;
            let names: Vec<_> = (1..=singers).map(|n| format!("Singer {n}")).collect();
            app.player_select = rsing_ui::PlayerSelectState::new(&names);
            app.statistics.roster = names.iter().cloned().map(Person::guest).collect();
            app.game.players.names = names;
            app.game.session.num_players = singers;
            Stage { app, folder }
        }

        fn saved(&self, singers: usize) -> Vec<Difficulty> {
            let file = self.folder.join("settings.json");
            let (settings, _) = rsing_library::load_settings_reported(Some(&file));
            rsing_ui::difficulty::of_players(&settings, singers)
        }

        fn sing(&mut self) -> &mut GameplaySession {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !self.app.statistics.can_start() {
                assert!(std::time::Instant::now() < deadline);
                std::thread::sleep(std::time::Duration::from_millis(2));
                self.app.poll_statistics();
            }
            self.app.begin_gameplay();
            self.app.game.state = AppState::Gameplay;
            match &mut self.app.screen {
                Screen::Gameplay(session) => session,
                _ => panic!("the song did not start"),
            }
        }
    }

    impl Drop for Stage {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    #[test]
    fn the_difficulty_chip_uses_the_same_button_prefix_as_the_other_controls() {
        let name = tr(Easy.as_str());
        pad::set_look(None);
        assert_eq!(LevelChip::label(Easy, true), format!("{name} · D"));
        let look = pad::Look::default();
        pad::set_look(Some(look));
        let button = look.sign(rsing_render::PadSign::West);
        assert_eq!(LevelChip::label(Easy, true), format!("{button} {name}"));
        assert_eq!(LevelChip::label(Easy, false), name);
        pad::set_look(None);
    }

    #[test]
    fn the_key_and_the_chip_change_the_selected_singer_only() {
        let mut stage = Stage::new("chip", 3);
        stage.app.key_down(KeyCode::ArrowRight, None);
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.saved(3), [Medium, Hard, Medium]);
        // The chip selects its singer and never opens the profiles.
        stage.app.mouse_action(Action::PlayerDifficulty(2));
        assert_eq!(stage.app.player_select.focus, 2);
        assert_eq!(stage.app.game.state, AppState::PlayerSelect);
        stage.app.mouse_action(Action::PlayerDifficulty(2));
        assert_eq!(stage.saved(3), [Medium, Hard, Easy]);
        // On the other controls the key serves everybody.
        stage.app.player_select.focus = stage.app.player_select.start_focus();
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.saved(3), [Easy; 3]);
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.saved(3), [Medium; 3]);
    }

    #[test]
    fn the_help_for_a_muted_microphone_fits_between_singers_and_buttons() {
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            rsing_ui::i18n::set_language(language);
            for players in 1..=rsing_ui::MAX_PLAYERS {
                let mut select = rsing_ui::PlayerSelectState::new(&[]);
                select.num_players = players;
                let layout = select.layout();
                let help = muted_help(&layout.targets[..players], 0.0, 1.0);
                assert!(help.bottom() < layout.bounds(players)[1], "{players}");
                let font = FontSpec::body(18.0);
                let size = text.measure(tr(MUTED_HELP), font, Some(help.w));
                assert!(size.0 <= help.w && size.1 <= help.h, "{language:?}");
            }
        }
        rsing_ui::i18n::set_language(rsing_library::Language::default());
    }

    #[test]
    fn a_challenge_keeps_one_level_for_both() {
        let mut stage = Stage::new("duel", 2);
        stage.app.settings.set_difficulty_of(1, "hard");
        assert_eq!(stage.app.round_difficulties(2), [Medium, Hard]);
        stage.app.game.state = AppState::ChallengeSetup;
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.app.round_difficulties(2), [Medium, Hard]);
        stage.sing();
        let players = ["A", "B"].map(String::from).to_vec();
        stage.app.contest.game = rsing_ui::challenge::Challenge::new(players, 1, 1).map(Into::into);
        let game = stage.app.contest.game.as_mut().unwrap();
        game.core_mut().set_difficulty(Hard);
        let before = game.core().revision();
        assert_eq!(stage.app.round_difficulties(2), [Hard; 2]);
        // Configure the synthetic stage directly. Contests refuse a chart without audio.
        let Screen::Gameplay(mut session) = std::mem::replace(&mut stage.app.screen, Screen::None)
        else {
            unreachable!()
        };
        stage.app.configure_engine(&mut session.engine);
        assert_eq!(session.engine.difficulties(), [Hard; 2]);
        stage.app.screen = Screen::Gameplay(session);
        stage.app.change_round_difficulty();
        assert_eq!(stage.app.round_difficulties(2), [Easy; 2]);
        assert!(stage.app.contest.game.as_ref().unwrap().core().revision() > before);
        stage.app.contest.game = None;
        assert_eq!(stage.app.round_difficulties(2), [Medium, Hard]);
        assert_eq!(stage.app.settings.player_difficulties, ["", "hard"]);
    }

    #[test]
    fn a_song_starts_and_restarts_with_the_own_levels() {
        let mut stage = Stage::new("song", 3);
        stage.app.settings.set_difficulty_of(0, "easy");
        stage.app.settings.set_difficulty_of(1, "hard");
        let session = stage.sing();
        assert_eq!(session.engine.difficulties(), [Easy, Hard, Medium]);
        let recording = session.recording.as_ref().unwrap();
        assert_eq!(recording.initial, [Easy, Hard, Medium]);
        // One key for everybody: first the easiest level, only for this song.
        stage.app.key_down(KeyCode::KeyD, None);
        let Screen::Gameplay(session) = &stage.app.screen else {
            panic!()
        };
        assert_eq!(session.engine.difficulties(), [Easy; 3]);
        assert!(session.recording.as_ref().unwrap().changed);
        assert_eq!(stage.sing().engine.difficulties(), [Easy, Hard, Medium]);
    }

    #[test]
    fn a_common_level_changed_while_singing_is_kept() {
        let mut stage = Stage::new("common", 2);
        stage.sing();
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.saved(2), [Hard; 2]);
        assert_eq!(stage.sing().engine.difficulties(), [Hard; 2]);
        // Also when both had chosen it for themselves.
        stage.app.settings.difficulty = "medium".into();
        for singer in 0..2 {
            stage.app.settings.set_difficulty_of(singer, "easy");
        }
        stage.sing();
        stage.app.key_down(KeyCode::KeyD, None);
        assert_eq!(stage.saved(2), [Medium; 2]);
    }
}
