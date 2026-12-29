//! Challenge screens in the shared authored 1280×720 coordinate system.
use crate::contest::ChooseBy;
use crate::inks::ink;
use crate::{
    challenge::{Challenge, RoundFocus, Setup},
    i18n::{message, numbered, tr},
    party_screen::Target,
    pointer::{Action, Command, HitRegion},
    rules::{Mode, Verdict},
    starlight, AppState,
};
use rsing_library::timed_lyrics::TimedLyrics;
use rsing_render::*;

/// Album artwork shares the disc's center and reveal motion in the song card.
pub fn song_cover_bounds(w: f32, h: f32, age_ms: f64) -> Rect {
    let scale = crate::viewport_scale(w, h);
    let age_ms = if crate::motion::policy().reduced() {
        1000.
    } else {
        age_ms
    };
    let lift = 7.0 * (1.0 - (age_ms / 450.0).clamp(0.0, 1.0) as f32).powi(3);
    Rect::new(
        (w - 1280.0 * scale) / 2.0 + 106.0 * scale,
        (400.0 + lift) * scale,
        88.0 * scale,
        88.0 * scale,
    )
}

struct Canvas<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: &'a mut DrawList,
    hits: &'a mut Vec<HitRegion>,
    scale: f32,
    left: f32,
}
impl Canvas<'_> {
    fn rect(&self, [x, y, w, h]: [f32; 4]) -> Rect {
        Rect::new(
            self.left + x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }
    fn label(&mut self, value: &str, x: f32, y: f32, size: f32, width: f32, color: Color) {
        starlight::label(
            self.text,
            self.gpu,
            self.list,
            value,
            self.left + x * self.scale,
            y * self.scale,
            FontSpec::body(size * self.scale),
            color,
            width * self.scale,
        );
    }
    fn heading(&mut self, value: &str) {
        starlight::label(
            self.text,
            self.gpu,
            self.list,
            value,
            self.left + 80.0 * self.scale,
            64.0 * self.scale,
            FontSpec::heading(46.0 * self.scale),
            TEXT,
            1120.0 * self.scale,
        );
    }
    fn icon(&mut self, icon: &str, bounds: [f32; 4], color: Color) {
        draw_icon(self.list, icon, self.rect(bounds), color);
    }
    fn panel(&mut self, bounds: [f32; 4], color: Color) {
        starlight::panel(self.list, self.rect(bounds), self.scale, color);
    }
    fn content(
        &mut self,
        value: &str,
        bounds: [f32; 4],
        size: f32,
        color: Color,
        icon: Option<&str>,
    ) {
        starlight::button_content(
            self.text,
            self.gpu,
            self.list,
            value,
            Rect::new(
                self.left + bounds[0] * self.scale,
                bounds[1] * self.scale,
                bounds[2] * self.scale,
                bounds[3] * self.scale,
            ),
            FontSpec::body(size * self.scale),
            color,
            icon,
        );
    }
    fn button(
        &mut self,
        value: &str,
        icon: &str,
        bounds: [f32; 4],
        action: Action,
        primary: bool,
        focused: bool,
    ) {
        let r = self.rect(bounds);
        let s = self.scale;
        if primary {
            self.list
                .glow_rrect(r.x, r.y, r.w, r.h, 15.0 * s, ACCENT, 0.25);
            self.list.gradient(
                r.x,
                r.y,
                r.w,
                r.h,
                15.0 * s,
                ACCENT,
                ACCENT.lerp(ACCENT_HOT, 0.18),
                true,
            );
        } else {
            self.list.rrect(r.x, r.y, r.w, r.h, 15.0 * s, SURFACE);
            self.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 15.0 * s, s, PANEL_BORDER);
        }
        if focused {
            crate::motion::mark_focus(action, r, 15.0 * s);
        }
        let ink = if primary { SCRIM } else { TEXT };
        if value.is_empty() {
            draw_icon(
                self.list,
                icon,
                Rect::new(
                    r.centerx() - 12.0 * s,
                    r.centery() - 12.0 * s,
                    24.0 * s,
                    24.0 * s,
                ),
                ink,
            );
        } else {
            self.content(value, bounds, 21.0, ink, Some(icon));
        }
        self.hits.push(HitRegion::new(r, action).rounded(15.0 * s));
    }
    fn progress(&mut self, fraction: f32) {
        let r = self.rect([80.0, 137.0, 1120.0, 4.0]);
        self.list.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, SURFACE_SOFT);
        if fraction > 0.0 {
            self.list
                .rrect(r.x, r.y, r.w * fraction, r.h, r.h / 2.0, ACCENT2);
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    state: AppState,
    setup: &Setup,
    challenge: Option<&Challenge>,
    library: &[rsing_library::SongIndexEntry],
    error: Option<&str>,
    has_cover: bool,
    audio_duration_ms: Option<f64>,
    words: Option<&TimedLyrics>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let scale = crate::viewport_scale(w, h);
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left: (w - 1280.0 * scale) / 2.0,
    };
    c.icon("trophy", [80.0, 29.0, 22.0, 22.0], GOLD);
    c.label(tr("Challenge"), 114.0, 28.0, 20.0, 800.0, ACCENT);
    if state == AppState::ChallengeSetup {
        draw_setup(&mut c, setup);
        return;
    }
    let Some(challenge) = challenge else { return };
    if state == AppState::ChallengeRound {
        draw_round(
            &mut c,
            challenge,
            library,
            error,
            has_cover,
            audio_duration_ms,
            words,
        );
    } else {
        draw_table(&mut c, challenge);
    }
}

fn draw_setup(c: &mut Canvas<'_>, setup: &Setup) {
    let layout = setup.players.layout();
    c.heading(tr("Who's taking the stage?"));
    c.label(
        tr("Pick your people. Share the spotlight."),
        80.0,
        122.0,
        22.0,
        1120.0,
        TEXT_DIM,
    );
    for (x, label, focus, decrease, increase, icon) in [
        (
            80.0,
            format!("{}: {}", tr("Player count"), setup.players.num_players),
            setup.players.num_players,
            Action::ChallengeCount(-1),
            Action::ChallengeCount(1),
            "users",
        ),
        (
            660.0,
            format!("{}: {}", tr("Rounds"), setup.rounds),
            setup.players.num_players + 1,
            Action::ChallengeRounds(-1),
            Action::ChallengeRounds(1),
            "trophy",
        ),
    ] {
        let mut controls = crate::stats::Canvas {
            gpu: c.gpu,
            text: c.text,
            list: c.list,
            hits: c.hits,
            scale: c.scale,
            left: c.left,
        };
        controls.stepper(
            &label,
            layout.bounds(focus),
            [decrease, Action::SetupAdjust(focus), increase],
            setup.players.focus == focus,
            setup.players.adjusting,
        );
        c.icon(
            icon,
            [x + 65.0, 188.0, 20.0, 20.0],
            if setup.players.focus == focus && setup.players.adjusting {
                SCRIM
            } else {
                ACCENT2
            },
        );
    }
    c.label(
        tr("Choose a profile or join as a guest."),
        80.0,
        242.0,
        19.0,
        1120.0,
        TEXT_DIM,
    );
    for i in 0..setup.players.num_players {
        let [x, y, width, height] = layout.bounds(i);
        let accent = PLAYER_COLORS[i % PLAYER_COLORS.len()];
        c.panel([x, y, width, height], accent);
        let r = c.rect(layout.bounds(i));
        if i == setup.players.focus {
            c.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 20.0 * c.scale, 2.0 * c.scale, ACCENT2);
        }
        c.icon("users", [x + 18.0, y + 13.0, 22.0, 22.0], accent);
        let name = if setup.players.names[i].is_empty() {
            numbered("Player {n}", i + 1)
        } else {
            setup.players.names[i].clone()
        };
        c.content(&name, [x + 48.0, y, 350.0, 48.0], 23.0, TEXT, None);
        if setup.players.profile_ids[i].is_none() {
            c.content(
                tr("Guest"),
                [x + 400.0, y, 88.0, 48.0],
                16.0,
                TEXT_DIM,
                None,
            );
        }
        c.icon("arrow_right", [x + 495.0, y + 16.0, 16.0, 16.0], TEXT_DIM);
        c.hits
            .push(HitRegion::new(r, Action::Player(i)).rounded(20.0 * c.scale));
    }
    if setup.players.num_players <= 5 {
        c.panel([660.0, 279.0, 530.0, 272.0], ACCENT_HOT);
        c.icon("mic", [702.0, 308.0, 38.0, 38.0], ACCENT);
        c.icon("mic", [749.0, 308.0, 38.0, 38.0], ACCENT2);
        c.label(
            tr("Two microphones. Big moments."),
            810.0,
            311.0,
            23.0,
            350.0,
            TEXT,
        );
        for (i, (icon, label)) in [
            ("users", "Gather your friends"),
            ("dice", "Draw a song"),
            ("star", "Sing your hearts out"),
        ]
        .iter()
        .enumerate()
        {
            let y = 379.0 + i as f32 * 49.0;
            c.icon(
                icon,
                [707.0, y, 23.0, 23.0],
                if i == 2 { GOLD } else { ACCENT2 },
            );
            c.label(tr(label), 752.0, y - 1.0, 23.0, 400.0, TEXT);
        }
    }
    c.content(
        tr("Two microphones. One shared stage."),
        [80.0, 567.0, 1120.0, 28.0],
        20.0,
        TEXT_DIM,
        Some("mic"),
    );
    c.button(
        tr("Let's go!"),
        "play",
        layout.bounds(setup.players.start_focus()),
        Action::Command(Command::Confirm),
        true,
        setup.players.focus == setup.players.start_focus(),
    );
    c.button(
        tr("Back"),
        "arrow_left",
        layout.bounds(setup.players.start_focus() + 1),
        Action::Command(Command::Back),
        false,
        setup.players.focus == setup.players.start_focus() + 1,
    );
    c.button(
        tr("Options"),
        "gear",
        layout.bounds(setup.options_focus()),
        Action::Party(Target::ChallengeOptions),
        false,
        setup.players.focus == setup.options_focus(),
    );
    c.content(
        &setup.players.setup_hint(),
        [80.0, 681.0, 1120.0, 24.0],
        17.0,
        TEXT_DIM,
        None,
    );
}

/// Where the song of this round comes from: by what it is chosen, and which of them.
fn draw_choice(c: &mut Canvas<'_>, challenge: &Challenge) {
    let (Some(kind), Some(shelf)) = (challenge.kind(), challenge.shelf()) else {
        // Decided for all rounds, or a medley with songs from everywhere.
        let source = crate::party_screen::source_name(&challenge.options.source);
        let bounds = [80.0, 306.0, 1120.0, 46.0];
        let text = format!("{} · {source}", tr("Songs"));
        c.content(&text, bounds, 23.0, TEXT, Some("disc"));
        return;
    };
    let songs = crate::i18n::counted("1 song", "{n} songs", shelf.songs.len());
    let value = match (kind.by, shelf.name.as_str()) {
        (ChooseBy::All, _) => songs,
        (_, "") => format!("{} · {songs}", tr("Unknown")),
        (_, name) => format!("{name} · {songs}"),
    };
    let fields = [
        (RoundFocus::Kind, tr(kind.by.label()).to_string(), true),
        (RoundFocus::Value, value, kind.shelves.len() > 1),
    ];
    for (field, text, several) in fields {
        let [x, y, w, h] = challenge.control_bounds(field);
        let inner = [x + 60.0, y, w - 120.0, h];
        if challenge.chooses() && several {
            let r = c.rect(inner);
            let round = 15.0 * c.scale;
            for (icon, x, steps) in [("arrow_left", x, -1), ("arrow_right", x + w - 54.0, 1)] {
                let action = Action::ChallengeChoice(field, steps);
                c.button("", icon, [x, y, 54.0, h], action, false, false);
            }
            let action = Action::ChallengeChoice(field, 0);
            c.hits.push(HitRegion::new(r, action).rounded(round));
            if challenge.focus == field {
                c.list
                    .rrect_stroke(r.x, r.y, r.w, r.h, round, 2.0 * c.scale, ACCENT2);
            }
        }
        let icon = (field == RoundFocus::Kind).then_some("disc");
        c.content(&text, inner, 23.0, TEXT, icon);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_round(
    c: &mut Canvas<'_>,
    challenge: &Challenge,
    library: &[rsing_library::SongIndexEntry],
    error: Option<&str>,
    has_cover: bool,
    audio_duration_ms: Option<f64>,
    words: Option<&TimedLyrics>,
) {
    let Some(round) = challenge.current() else {
        return;
    };
    let title = message(
        "Round {n} of {total}",
        &[
            ("n", (challenge.completed + 1).to_string()),
            ("total", challenge.rounds.len().to_string()),
        ],
    );
    if round.mode == Mode::Duel {
        c.heading(&title);
    } else {
        c.heading(&format!("{title} · {}", tr(round.mode.name())));
        c.label(
            tr(round.mode.rule()),
            80.0,
            145.0,
            18.0,
            1120.0,
            ink(GOLD, 4.5),
        );
    }
    c.progress(challenge.completed as f32 / challenge.rounds.len() as f32);
    c.button(
        tr("Standings"),
        "trophy",
        challenge.control_bounds(RoundFocus::Table),
        Action::Command(Command::Back),
        false,
        challenge.focus == RoundFocus::Table,
    );
    let entrants = challenge.entrants();
    for (side, &index) in round.players.iter().enumerate() {
        let x = 80.0 + side as f32 * 600.0;
        let accent = PLAYER_COLORS[side];
        c.panel([x, 168.0, 520.0, 113.0], accent);
        c.icon("mic", [x + 25.0, 201.0, 43.0, 43.0], accent);
        let mut microphone = numbered("Microphone {n}", side + 1);
        if entrants[side].handicap < 1.0 {
            let less = crate::party_screen::handicap_label(entrants[side].handicap);
            microphone = format!("{microphone} · {} {less}", tr("Handicap"));
        }
        let shade = ink(accent, 4.5);
        c.label(&microphone, x + 90.0, 183.0, 17.0, 405.0, shade);
        c.label(
            &challenge.standings[index].name,
            x + 90.0,
            213.0,
            32.0,
            405.0,
            TEXT,
        );
    }
    c.content(
        tr("VS"),
        [604.0, 195.0, 72.0, 54.0],
        23.0,
        ink(GOLD, 3.0),
        None,
    );
    draw_choice(c, challenge);
    c.panel([80.0, 379.0, 1120.0, 133.0], ACCENT2);
    // Only decoration moves: labels and click targets stay still during reveal.
    let age = if crate::motion::policy().reduced() {
        60_000.
    } else {
        challenge.presentation_ms
    };
    let lift = if round.song.is_some() {
        7.0 * (1.0 - (age / 450.0).clamp(0.0, 1.0) as f32).powi(3)
    } else {
        0.0
    };
    let medley = round.mode.medley().is_some();
    if !has_cover || medley {
        c.icon(
            if round.song.is_some() { "disc" } else { "dice" },
            [114.0, 408.0 + lift, 72.0, 72.0],
            ACCENT2,
        );
    }
    if medley {
        let songs = round.songs.drawn.iter().filter_map(|&i| library.get(i));
        let songs: Vec<_> = songs.collect();
        let lines = crate::party_screen::medley_lines(round.mode, &songs, round.ready());
        for (i, line) in lines.iter().enumerate() {
            c.label(line, 221.0, 385.0 + i as f32 * 24.0, 18.0, 941.0, TEXT);
        }
    } else if let Some(song) = round.song.and_then(|i| library.get(i)) {
        c.label(&song.title, 221.0, 396.0, 35.0, 725.0, TEXT);
        let duration = audio_duration_ms.map_or_else(
            || "–:–".to_string(),
            |ms| {
                let seconds = (ms / 1000.0) as u64;
                format!("{}:{:02}", seconds / 60, seconds % 60)
            },
        );
        let label = message("Length: {duration}", &[("duration", duration)]);
        let width = (c
            .text
            .measure(&label, FontSpec::body(22.0 * c.scale), None)
            .0
            / c.scale)
            .min(190.0);
        c.label(&label, 1162.0 - width, 403.0, 22.0, width, TEXT_DIM);
        let lyric_window = challenge
            .preview_position_ms
            .and_then(|ms| words?.smooth_window(ms));
        if let Some((window, prefix, _through, fraction)) = lyric_window {
            let font = FontSpec::body(23.0 * c.scale);
            let artist_width =
                (c.text.measure(&song.artist, font, None).0 / c.scale).clamp(100.0, 330.0);
            c.label(&song.artist, 221.0, 455.0, 23.0, artist_width, TEXT_DIM);
            let area = c.rect([
                221.0 + artist_width + 32.0,
                455.0,
                941.0 - artist_width - 32.0,
                32.0,
            ]);
            c.text.draw_centered_clipped(
                &c.gpu.device,
                &c.gpu.queue,
                c.list,
                area.y,
                window,
                prefix.chars().count() as f32 + fraction,
                font,
                ink(ACCENT2, 4.5),
                (area.x, area.right()),
            );
        }
        if lyric_window.is_none() {
            c.label(&song.artist, 221.0, 455.0, 23.0, 941.0, TEXT_DIM);
        }
        let r = c.rect([150.0, 440.0, 0.0, 0.0]);
        starlight::star_burst(c.list, r.x, r.y, age, c.scale * 0.6, GOLD, 12, round.jokers);
    } else {
        c.label(
            tr("Your next song is a surprise."),
            221.0,
            400.0,
            30.0,
            941.0,
            TEXT,
        );
        c.label(
            tr("Choose a category, then draw your song."),
            221.0,
            451.0,
            22.0,
            941.0,
            TEXT_DIM,
        );
    }
    c.label(
        &message(
            "{name} picks the song",
            &[("name", challenge.standings[round.players[0]].name.clone())],
        ),
        80.0,
        539.0,
        22.0,
        630.0,
        TEXT_DIM,
    );
    if challenge.options.jokers > 0 {
        c.label(tr("Jokers"), 796.0, 541.0, 19.0, 130.0, TEXT_DIM);
    }
    for i in 0..challenge.options.jokers {
        c.icon(
            if i < round.jokers {
                "star"
            } else {
                "star_outline"
            },
            [944.0 + i as f32 * 43.0, 539.0, 26.0, 26.0],
            if i < round.jokers { GOLD } else { TEXT_MUTED },
        );
    }
    if !round.ready() {
        c.button(
            tr("Draw song"),
            "dice",
            challenge.control_bounds(RoundFocus::Primary),
            Action::Command(Command::Random),
            true,
            challenge.focus == RoundFocus::Primary,
        );
    } else {
        if round.jokers > 0 {
            c.button(
                tr("Another song · 1 joker"),
                "star",
                challenge.control_bounds(RoundFocus::Joker),
                Action::Command(Command::Joker),
                false,
                challenge.focus == RoundFocus::Joker,
            );
        }
        c.button(
            tr("Let's sing!"),
            "mic",
            challenge.control_bounds(RoundFocus::Primary),
            Action::Command(Command::Confirm),
            true,
            challenge.focus == RoundFocus::Primary,
        );
    }
    let hint = crate::pad::hint(
        if matches!(challenge.focus, RoundFocus::Kind | RoundFocus::Value) {
            "Left/Right: change · Up/Down: choose · Enter: done"
        } else {
            "Arrows / Tab: choose · Enter: select · Esc: standings"
        },
    );
    c.content(
        match error {
            Some(error) => tr(error),
            None => &hint,
        },
        [80.0, 680.0, 1120.0, 27.0],
        17.0,
        if error.is_some() { DANGER } else { TEXT_DIM },
        None,
    );
}

/// What the table says about the last round below its two scores: the mode, the
/// hits of both singers if it counts them, and that nobody won.
fn round_line(mode: Mode, verdict: Option<&Verdict>, points_by_score: bool) -> String {
    let mut parts = vec![tr(mode.name()).to_string()];
    if let Some(verdict) = verdict {
        if let Some(marks) = &verdict.marks {
            let marks: Vec<_> = marks.iter().map(|n| n.to_string()).collect();
            parts.push(message("Hits: {n}", &[("n", marks.join("–"))]));
        }
        if verdict.nobody_won() && !points_by_score {
            parts.push(tr("Nobody wins this round.").into());
        }
    }
    parts.join(" · ")
}

fn draw_table(c: &mut Canvas<'_>, challenge: &Challenge) {
    c.heading(tr(if challenge.finished() {
        "What a show!"
    } else {
        "The spotlight so far"
    }));
    c.progress(challenge.completed as f32 / challenge.rounds.len() as f32);
    c.label(
        tr(if challenge.finished() {
            "Final standings"
        } else {
            "Standings"
        }),
        940.0,
        85.0,
        22.0,
        260.0,
        ACCENT,
    );
    c.panel([80.0, 162.0, 1120.0, 75.0], GOLD);
    if let Some(last) = challenge
        .completed
        .checked_sub(1)
        .and_then(|i| challenge.rounds.get(i))
        .filter(|r| r.scores.is_some())
    {
        let scores = last.scores.unwrap();
        for (side, score) in scores.iter().enumerate() {
            let x = 110.0 + side as f32 * 570.0;
            c.icon("mic", [x, 185.0, 25.0, 25.0], PLAYER_COLORS[side]);
            c.label(
                &challenge.standings[last.players[side]].name,
                x + 43.0,
                186.0,
                23.0,
                295.0,
                TEXT,
            );
            c.label(
                &starlight::score_label(*score),
                x + 350.0,
                182.0,
                29.0,
                140.0,
                ACCENT,
            );
        }
        if last.mode != Mode::Duel {
            let by_score = challenge.options.points_by_score;
            let line = round_line(last.mode, last.verdict.as_ref(), by_score);
            c.content(&line, [105.0, 212.0, 1070.0, 22.0], 16.0, TEXT_DIM, None);
        }
    } else {
        c.content(
            tr("The stage is waiting for you."),
            [105.0, 169.0, 1070.0, 60.0],
            27.0,
            TEXT,
            Some("mic"),
        );
    }
    for (x, label, width) in [
        (80.0, "Rank", 70.0),
        (157.0, "Player", 385.0),
        (555.0, "Played", 100.0),
        (680.0, "W / D / L", 145.0),
        (856.0, "Difference", 160.0),
        (1070.0, "Points", 120.0),
    ] {
        c.label(tr(label), x, 250.0, 17.0, width, TEXT_DIM);
    }
    for (position, index) in challenge.order().into_iter().enumerate() {
        let row = &challenge.standings[index];
        let y = 282.0 + position as f32 * 35.0;
        let rank = challenge.rank(index);
        let leader = rank == 1 && challenge.completed > 0;
        let r = c.rect([75.0, y, 1130.0, 33.0]);
        c.list.rrect(
            r.x,
            r.y,
            r.w,
            r.h,
            9.0 * c.scale,
            if leader {
                PANEL.lerp(GOLD, 0.14)
            } else {
                PANEL
            },
        );
        if leader {
            c.icon("trophy", [88.0, y + 6.0, 20.0, 20.0], GOLD);
        }
        for (x, value, width) in [
            (if leader { 119.0 } else { 95.0 }, rank.to_string(), 30.0),
            (157.0, row.name.clone(), 385.0),
            (555.0, row.played.to_string(), 100.0),
            (
                680.0,
                format!("{} / {} / {}", row.wins, row.draws, row.losses),
                145.0,
            ),
            (856.0, format!("{:+}", row.scored - row.conceded), 160.0),
            (1070.0, row.points.to_string(), 120.0),
        ] {
            c.label(
                &value,
                x,
                y + 3.0,
                21.0,
                width,
                if leader { ink(GOLD, 4.5) } else { TEXT },
            );
        }
    }
    c.content(
        tr("Win: 2 points · Draw: 1 · Tie-break: score difference"),
        [80.0, 607.0, 1120.0, 24.0],
        16.0,
        TEXT_DIM,
        None,
    );
    c.button(
        tr(if challenge.finished() {
            "Finish challenge"
        } else if challenge.current().is_some_and(|r| r.ready()) {
            "Back to the song"
        } else {
            "Next round"
        }),
        if challenge.finished() {
            "check"
        } else {
            "play"
        },
        [460.0, 643.0, 360.0, 42.0],
        Action::Command(Command::Confirm),
        true,
        true,
    );
    c.content(
        &crate::pad::hint("Enter: continue · Esc: leave challenge"),
        [80.0, 692.0, 1120.0, 22.0],
        16.0,
        TEXT_DIM,
        None,
    );
    if challenge.finished() && !crate::motion::policy().reduced() {
        let r = c.rect([850.0, 89.0, 0.0, 0.0]);
        starlight::star_burst(
            c.list,
            r.x,
            r.y,
            challenge.presentation_ms,
            c.scale * 0.75,
            GOLD,
            24,
            7,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_line_says_how_the_last_round_ended() {
        let mut verdict = Verdict {
            winners: vec![true, false],
            marks: Some(vec![3, 2]),
            ..Default::default()
        };
        let line =
            |verdict: &Verdict, by_score| round_line(Mode::PitchPerfect, Some(verdict), by_score);
        assert_eq!(line(&verdict, false), "Pitch Perfect · Hits: 3–2");
        verdict.winners = vec![false, false];
        verdict.marks = Some(vec![0, 0]);
        let nobody = "Pitch Perfect · Hits: 0–0 · Nobody wins this round.";
        assert_eq!(line(&verdict, false), nobody);
        // By score the table counts the points, so it matters to nobody.
        assert_eq!(line(&verdict, true), "Pitch Perfect · Hits: 0–0");
        assert_eq!(round_line(Mode::Duel, None, false), tr(Mode::Duel.name()));
    }
}
