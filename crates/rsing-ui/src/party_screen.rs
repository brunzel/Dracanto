//! Screens of the team party, and the options that it shares with a Challenge.

use crate::contest::{Options, Source};
use crate::i18n::{counted, message, numbered, tr};
use crate::inks::ink;
use crate::navigation::{neighbor, Direction};
use crate::party::{Control, Party, RoundFocus, Setup};
use crate::pointer::{Action, HitRegion};
use crate::rules::Mode;
use crate::rules_screen::{mode_controls, ModeTarget};
use crate::starlight;
use crate::stats::Canvas;
use rsing_render::*;

/// The pages behind the state `Party`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Page {
    #[default]
    Setup,
    /// The rules of the next contest.
    Options,
    Modes,
    Round,
    Table,
}

/// Something that can be clicked on these pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Setup(Control),
    /// The arrows of a number on the setup page.
    Change(Control, i32),
    Option(OptionRow),
    ChangeOption(OptionRow, i32),
    Mode(ModeTarget),
    Round(RoundFocus),
    /// The button below the standings.
    Continue,
    /// Options of a Challenge, from its setup page.
    ChallengeOptions,
}

fn act(target: Target) -> Action {
    Action::Party(target)
}

/// One line of the options.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum OptionRow {
    #[default]
    Modes,
    Songs,
    Difficulty,
    Handicap,
    Back,
}

impl OptionRow {
    const ALL: [Self; 5] = [
        Self::Modes,
        Self::Songs,
        Self::Difficulty,
        Self::Handicap,
        Self::Back,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::Modes => "Choose modes",
            Self::Songs => "Songs",
            Self::Difficulty => "Difficulty",
            Self::Handicap => "Handicap",
            Self::Back => "Back",
        }
    }

    fn help(self) -> &'static str {
        match self {
            Self::Modes => "Every selected mode comes once before one comes again.",
            Self::Songs => "The songs that can be drawn: all, one folder or one playlist.",
            Self::Difficulty => "One difficulty for everybody.",
            Self::Handicap => "Whoever was better in the last 10 songs gets fewer points. It needs 4 results of everybody.",
            Self::Back => "",
        }
    }
}

/// The options page: a cursor over its rows.
pub fn option_rows() -> Vec<(OptionRow, Rect)> {
    let rows = OptionRow::ALL.into_iter();
    let place = |(i, row)| {
        let y = 170.0 + i as f32 * 66.0;
        (row, Rect::new(240.0, y, 800.0, 54.0))
    };
    rows.enumerate().map(place).collect()
}

/// The next control in a direction, or the nearest one.
pub fn step<T: Copy + PartialEq>(controls: &[(T, Rect)], focus: T, direction: Direction) -> T {
    let Some(at) = controls.iter().position(|(c, _)| *c == focus) else {
        return controls.first().map_or(focus, |(c, _)| *c);
    };
    let rects: Vec<_> = controls.iter().map(|(_, r)| *r).collect();
    controls[neighbor(&rects, at, direction)].0
}

/// Tab and Shift+Tab.
pub fn turn<T: Copy + PartialEq>(controls: &[(T, Rect)], focus: T, delta: i32) -> T {
    let at = controls.iter().position(|(c, _)| *c == focus).unwrap_or(0) as i32;
    let count = controls.len().max(1) as i32;
    let next = (at + delta).rem_euclid(count) as usize;
    controls.get(next).map_or(focus, |(c, _)| *c)
}

/// What the pages show.
pub struct Scene<'a> {
    pub page: Page,
    pub setup: &'a Setup,
    pub options: &'a Options,
    /// The options belong to Teams and not to a Challenge.
    pub for_party: bool,
    pub option: OptionRow,
    pub mode: ModeTarget,
    /// Songs of the source that suit a medley, for the list of modes.
    pub medley_songs: usize,
    /// English name of the difficulty.
    pub difficulty: &'a str,
    pub party: Option<&'a Party>,
    pub library: &'a [rsing_library::SongIndexEntry],
    pub has_cover: bool,
    /// Size of the window if videos run behind the page.
    pub videos: Option<[f32; 2]>,
    pub notice: Option<&'a str>,
}

fn head(c: &mut Canvas<'_>, title: &str, value: &str) {
    let icon = c.rect(80.0, 29.0, 22.0, 22.0);
    draw_icon(c.list, "star", icon, GOLD);
    c.label(tr(title), 114.0, 28.0, 20.0, 700.0, ACCENT);
    let font = FontSpec::heading(44.0 * c.scale);
    let (x, y) = (c.left + 80.0 * c.scale, 58.0 * c.scale);
    let room = 1_120.0 * c.scale;
    starlight::label(c.text, c.gpu, c.list, value, x, y, font, TEXT, room);
}

fn hint(c: &mut Canvas<'_>, value: &str, notice: Option<&str>) {
    let ink = if notice.is_some() { DANGER } else { TEXT_DIM };
    let r = c.rect(80.0, 681.0, 1_120.0, 26.0);
    let font = FontSpec::body(17.0 * c.scale);
    let value = tr(notice.unwrap_or(value));
    starlight::button_content(c.text, c.gpu, c.list, value, r, font, ink, None);
}

/// A button in the accent color.
fn primary(c: &mut Canvas<'_>, value: &str, icon: &str, r: Rect, action: Action, focused: bool) {
    let s = c.scale;
    let r = c.rect(r.x, r.y, r.w, r.h);
    let radius = 15.0 * s;
    c.list.glow_rrect(r.x, r.y, r.w, r.h, radius, ACCENT, 0.25);
    let end = ACCENT.lerp(ACCENT_HOT, 0.18);
    c.list
        .gradient(r.x, r.y, r.w, r.h, radius, ACCENT, end, true);
    if focused {
        crate::motion::mark_focus(action, r, radius);
    }
    let font = FontSpec::body(21.0 * s);
    starlight::button_content(c.text, c.gpu, c.list, value, r, font, SCRIM, Some(icon));
    c.hits.push(HitRegion::new(r, action).rounded(radius));
}

fn panel(c: &mut Canvas<'_>, r: Rect, color: Color) {
    let rect = c.rect(r.x, r.y, r.w, r.h);
    starlight::panel(c.list, rect, c.scale, color);
}

fn icon(c: &mut Canvas<'_>, name: &str, x: f32, y: f32, d: f32, color: Color) {
    let r = c.rect(x, y, d, d);
    draw_icon(c.list, name, r, color);
}

pub fn draw(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    match scene.page {
        Page::Setup => draw_setup(scene, c),
        Page::Options => draw_options(scene, c),
        Page::Modes => {
            let action = |target| act(Target::Mode(target));
            let contest = contest_name(scene);
            let modes = &scene.options.modes;
            let (songs, focus, veil) = (scene.medley_songs, scene.mode, scene.videos);
            crate::rules_screen::draw_modes(c, contest, modes, songs, focus, veil, action);
        }
        Page::Round => draw_round(scene, c),
        Page::Table => draw_table(scene, c),
    }
}

fn draw_setup(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let setup = scene.setup;
    head(c, "Teams", tr("Which team rocks the stage?"));
    let focus = setup.focus();
    for (team, color) in (0..setup.sizes.len()).zip(PLAYER_COLORS) {
        let r = setup.column(team);
        panel(c, r, color);
        icon(c, "users", r.x + 18.0, r.y + 22.0, 24.0, color);
        let name = numbered("Team {n}", team + 1);
        c.label(&name, r.x + 52.0, r.y + 20.0, 24.0, r.w - 260.0, TEXT);
    }
    for (control, r) in setup.controls() {
        let at = [r.x, r.y, r.w, r.h];
        let focused = control == focus;
        let action = act(Target::Setup(control));
        let stepper = |c: &mut Canvas<'_>, value: &str| {
            let change = |delta| act(Target::Change(control, delta));
            let editing = focused && setup.players.adjusting;
            c.stepper(value, at, [change(-1), action, change(1)], focused, editing);
        };
        match control {
            Control::Teams => {
                let value = format!("{}: {}", tr("Teams"), setup.sizes.len());
                stepper(c, &value);
            }
            Control::Rounds => {
                let value = format!("{}: {}", tr("Rounds"), setup.rounds);
                stepper(c, &value);
            }
            Control::Size(team) => stepper(c, &setup.sizes[team].to_string()),
            Control::Shuffle => c.button(tr("Shuffle teams"), at, action, focused),
            Control::Options => c.button(tr("Options"), at, action, focused),
            Control::Back => c.button(tr("Back"), at, action, focused),
            Control::Start => primary(c, tr("Let's go!"), "play", r, action, focused),
            Control::Player(i) => {
                let empty = setup.players.names[i].trim().is_empty();
                let name = if empty {
                    setup.players.guest(i)
                } else {
                    setup.players.names[i].clone()
                };
                c.button("", at, action, focused);
                let guest = setup.players.profile_ids[i].is_none();
                let room = r.w - if guest { 120.0 } else { 40.0 };
                let ink = if empty { TEXT_DIM } else { TEXT };
                c.label(&name, r.x + 18.0, r.y + 12.0, 21.0, room, ink);
                if guest {
                    c.label(
                        tr("Guest"),
                        r.right() - 84.0,
                        r.y + 16.0,
                        15.0,
                        70.0,
                        TEXT_DIM,
                    );
                }
            }
        }
    }
    c.label(
        &options_line(scene.options, scene.difficulty),
        80.0,
        558.0,
        19.0,
        1_120.0,
        TEXT_DIM,
    );
    hint(c, &setup.players.setup_hint(), scene.notice);
}

fn modes_text(options: &Options) -> String {
    match options.modes.len() {
        0 => tr("Normal duels").to_string(),
        n => message("Modes: {n}", &[("n", n.to_string())]),
    }
}

/// What the next contest is played with, in one line.
pub fn options_line(options: &Options, difficulty: &str) -> String {
    let mut parts = vec![
        modes_text(options),
        source_name(&options.source),
        tr(difficulty).to_string(),
    ];
    if options.handicap {
        parts.push(tr("Handicap").to_string());
    }
    parts.join(" · ")
}

pub fn source_name(source: &Source) -> String {
    match source {
        Source::All => tr("All songs").to_string(),
        source => source.name().to_string(),
    }
}

fn contest_name(scene: &Scene<'_>) -> &'static str {
    if scene.for_party {
        "Teams"
    } else {
        "Challenge"
    }
}

fn draw_options(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    head(c, contest_name(scene), tr("Options"));
    for (row, r) in option_rows() {
        let focused = row == scene.option;
        let action = act(Target::Option(row));
        let options = scene.options;
        let value = match row {
            OptionRow::Modes => modes_text(options),
            OptionRow::Songs => source_name(&options.source),
            OptionRow::Difficulty => tr(scene.difficulty).to_string(),
            OptionRow::Handicap => tr(if options.handicap { "On" } else { "Off" }).to_string(),
            OptionRow::Back => String::new(),
        };
        let at = [r.x, r.y, r.w, r.h];
        match row {
            OptionRow::Back => c.button(tr("Back"), at, action, focused),
            OptionRow::Modes => {
                let value = format!("{} ({value})", tr(row.label()));
                c.button(&value, at, action, focused);
            }
            _ => {
                let change = |delta| act(Target::ChangeOption(row, delta));
                let value = format!("{}: {value}", tr(row.label()));
                c.stepper(&value, at, [change(-1), action, change(1)], focused, false);
            }
        }
    }
    let area = c.rect(240.0, 590.0, 800.0, 66.0);
    let font = FontSpec::body(19.0 * c.scale);
    let help = scene.option.help();
    if !help.is_empty() {
        starlight::paragraph(c.text, c.gpu, c.list, tr(help), area, font, TEXT);
    }
    hint(
        c,
        &crate::pad::hint("Up/Down = choose   Left/Right = change   Enter = select   Esc = back"),
        None,
    );
}

/// Name and rule of a mode, for the announcement before a round.
pub fn announcement(mode: Mode) -> String {
    format!("{} · {}", tr(mode.name()), tr(mode.rule()))
}

fn progress(c: &mut Canvas<'_>, share: f32) {
    let r = c.rect(80.0, 128.0, 1_120.0, 4.0);
    c.list.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, SURFACE_SOFT);
    if share > 0.0 {
        c.list.rrect(r.x, r.y, r.w * share, r.h, r.h / 2.0, ACCENT2);
    }
}

/// The places of the song pictures on the round page.
const SONGS: Rect = Rect {
    x: 80.0,
    y: 402.0,
    w: 1_120.0,
    h: 176.0,
};

/// The cover of the only song of a round, in pixels.
pub fn song_cover(w: f32, h: f32) -> Rect {
    let s = crate::viewport_scale(w, h);
    let left = (w - 1280.0 * s) / 2.0;
    let d = 120.0;
    let y = SONGS.y + (SONGS.h - d) / 2.0;
    Rect::new(left + (SONGS.x + 28.0) * s, y * s, d * s, d * s)
}

fn draw_round(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let Some((party, round)) = scene.party.and_then(|p| Some((p, p.current()?))) else {
        return;
    };
    let values = [
        ("n", (party.completed + 1).to_string()),
        ("total", party.rounds.len().to_string()),
    ];
    let title = message("Round {n} of {total}", &values);
    head(c, "Teams", &format!("{title} · {}", tr(round.mode.name())));
    progress(c, party.progress());
    c.label(
        tr(round.mode.rule()),
        80.0,
        146.0,
        21.0,
        1_120.0,
        ink(GOLD, 4.5),
    );
    let controls = party.controls();
    let ready = party.ready();
    let entrants = party.entrants();
    let standings = party.standings();
    for (seat, i) in round.sides().into_iter().enumerate() {
        let r = party.panel(i);
        let color = PLAYER_COLORS[i];
        panel(c, r, color);
        icon(c, "mic", r.x + 18.0, r.y + 18.0, 26.0, color);
        let name = numbered("Team {n}", i + 1);
        let shade = ink(color, 4.5);
        c.label(&name, r.x + 56.0, r.y + 14.0, 18.0, r.w - 190.0, shade);
        let points = points_text(standings[i].points);
        c.label(
            &points,
            r.right() - 122.0,
            r.y + 14.0,
            18.0,
            106.0,
            TEXT_DIM,
        );
        let singer = party.singer_name(party.completed, seat);
        c.label(singer, r.x + 56.0, r.y + 42.0, 30.0, r.w - 80.0, TEXT);
        let mut line = if round.mode == Mode::TeamSinging {
            let others = 1..entrants[seat].members;
            let members = others.filter_map(|turn| party.member_at(seat, turn));
            let names: Vec<_> = members.map(|place| party.name(place)).collect();
            names.join(", ")
        } else {
            message("Jokers: {n}", &[("n", party.sides[i].jokers.to_string())])
        };
        if entrants[seat].handicap < 1.0 {
            line = format!("{line} · {}", handicap_label(entrants[seat].handicap));
        }
        c.label(&line, r.x + 56.0, r.y + 88.0, 18.0, r.w - 80.0, TEXT_DIM);
        let focus = RoundFocus::Joker(i);
        if let Some((_, place)) = controls.iter().find(|(control, _)| *control == focus) {
            c.button(
                tr("Another song · 1 joker"),
                [place.x, place.y, place.w, place.h],
                act(Target::Round(focus)),
                party.focus == focus,
            );
        }
    }
    panel(c, SONGS, ACCENT2);
    let songs: Vec<_> = round
        .songs
        .drawn
        .iter()
        .filter_map(|&i| scene.library.get(i))
        .collect();
    if let (None, [song]) = (round.mode.medley(), &songs[..]) {
        if !scene.has_cover {
            icon(c, "disc", SONGS.x + 52.0, SONGS.y + 52.0, 72.0, ACCENT2);
        }
        c.label(&song.title, 260.0, SONGS.y + 44.0, 36.0, 910.0, TEXT);
        c.label(&song.artist, 260.0, SONGS.y + 100.0, 23.0, 910.0, TEXT_DIM);
    } else if songs.is_empty() {
        icon(c, "dice", SONGS.x + 52.0, SONGS.y + 52.0, 72.0, ACCENT2);
        let text = tr("Your next song is a surprise.");
        c.label(text, 260.0, SONGS.y + 68.0, 30.0, 910.0, TEXT);
    } else {
        let lines = medley_lines(round.mode, &songs, ready);
        for (i, line) in lines.iter().enumerate() {
            let y = SONGS.y + 12.0 + i as f32 * 31.0;
            c.label(line, 120.0, y, 21.0, 1_050.0, TEXT);
        }
    }
    let focus = |control| party.focus == control;
    for (control, r) in &controls {
        let action = act(Target::Round(*control));
        match control {
            RoundFocus::Joker(_) => {}
            RoundFocus::Primary if ready => {
                primary(c, tr("Let's sing!"), "mic", *r, action, focus(*control));
            }
            RoundFocus::Primary => {
                primary(c, tr("Draw song"), "dice", *r, action, focus(*control));
            }
            RoundFocus::Table => {
                let at = [r.x, r.y, r.w, r.h];
                c.button(tr("Standings"), at, action, focus(*control));
            }
        }
    }
    let text = "Arrows / Tab: choose · Enter: select · Esc: standings";
    hint(c, &crate::pad::hint(text), scene.notice);
}

/// "−8%": what the better singer gives away.
pub fn handicap_label(factor: f64) -> String {
    format!("−{:.0}%", (1.0 - factor) * 100.0)
}

/// One line for every song of a medley. What is not drawn yet has no name. A
/// medley that is `ready` waits for no other song, even if it has too few.
pub fn medley_lines(
    mode: Mode,
    songs: &[&rsing_library::SongIndexEntry],
    ready: bool,
) -> Vec<String> {
    let Some(plan) = mode.medley() else {
        return Vec::new();
    };
    let line = |i: usize| {
        let song = songs
            .get(i)
            .map(|song| format!("{} · {}", song.title, song.artist));
        let hidden = if i < plan.chosen {
            "…"
        } else {
            tr("Surprise")
        };
        format!("{}. {}", i + 1, song.unwrap_or_else(|| hidden.to_string()))
    };
    let missing = plan.chosen.saturating_sub(songs.len());
    let count = plan.songs - if ready { missing } else { 0 };
    (0..count).map(line).collect()
}

fn points_text(points: usize) -> String {
    counted("1 point", "{n} points", points)
}

/// The teams with the most points. Without any point, nobody leads.
fn leaders(party: &Party) -> Vec<usize> {
    let (standings, ranks) = (party.standings(), party.ranks());
    let leads = |&t: &usize| ranks[t] == 1 && standings[t].points > 0;
    (0..party.sides.len()).filter(leads).collect()
}

fn table_title(party: &Party) -> String {
    if !party.finished() {
        return tr("The spotlight so far").to_string();
    }
    let winners = leaders(party);
    let text = match winners.len() {
        0 => return tr("Nobody wins!").to_string(),
        1 => "{name} wins!",
        _ => "{name} win!",
    };
    let names = winners.iter().map(|t| numbered("Team {n}", t + 1));
    message(text, &[("name", names.collect::<Vec<_>>().join(" & "))])
}

fn draw_table(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let Some(party) = scene.party else {
        return;
    };
    let finished = party.finished();
    let leaders = leaders(party);
    head(c, "Teams", &table_title(party));
    progress(c, party.progress());
    let (standings, ranks) = (party.standings(), party.ranks());
    for (place, team) in party.order().into_iter().enumerate() {
        let row = &standings[team];
        let r = Rect::new(80.0, 156.0 + place as f32 * 146.0, 520.0, 132.0);
        let rank = ranks[team];
        let leader = leaders.contains(&team);
        let color = if leader { GOLD } else { PLAYER_COLORS[team] };
        panel(c, r, color);
        if leader && finished {
            icon(c, "crown", r.x + 20.0, r.y + 18.0, 34.0, GOLD);
        } else {
            c.label(
                &format!("{rank}."),
                r.x + 22.0,
                r.y + 16.0,
                28.0,
                40.0,
                ink(color, 3.0),
            );
        }
        let name = numbered("Team {n}", team + 1);
        c.label(&name, r.x + 70.0, r.y + 16.0, 27.0, 210.0, TEXT);
        let points = points_text(row.points);
        let shade = ink(color, 3.0);
        c.label(&points, r.x + 300.0, r.y + 16.0, 27.0, 200.0, shade);
        let member = |&m: &usize| format!("{} ({})", party.name(m), party.people[m].sung);
        let members: Vec<_> = party.sides[team].members.iter().map(member).collect();
        c.label(
            &members.join(", "),
            r.x + 22.0,
            r.y + 60.0,
            18.0,
            476.0,
            TEXT_DIM,
        );
        let values = [
            ("wins", row.rounds_won.to_string()),
            ("jokers", party.sides[team].jokers.to_string()),
        ];
        let line = message("Rounds won: {wins} · Jokers: {jokers}", &values);
        c.label(&line, r.x + 22.0, r.y + 92.0, 18.0, 476.0, TEXT_DIM);
    }
    draw_rounds(party, c);
    let caption = if finished { "Done" } else { "Next round" };
    let symbol = if finished { "check" } else { "play" };
    let r = Rect::new(460.0, 616.0, 360.0, 48.0);
    primary(c, tr(caption), symbol, r, act(Target::Continue), true);
    hint(
        c,
        &crate::pad::hint("Enter: continue · Esc: leave Teams"),
        scene.notice,
    );
    if finished && !leaders.is_empty() && !crate::motion::policy().reduced() {
        let r = c.rect(340.0, 180.0, 0.0, 0.0);
        let size = c.scale * 0.9;
        starlight::star_burst(c.list, r.x, r.y, party.presentation_ms, size, GOLD, 28, 5);
    }
}

/// All rounds with their mode and who has won them.
fn draw_rounds(party: &Party, c: &mut Canvas<'_>) {
    const ROWS: usize = 16;
    c.label(tr("Rounds"), 640.0, 150.0, 20.0, 560.0, ACCENT);
    let columns = party.rounds.len().div_ceil(ROWS).max(1);
    let w = 560.0 / columns as f32;
    for (i, round) in party.rounds.iter().enumerate() {
        let (column, row) = (i / ROWS, i % ROWS);
        let (x, y) = (640.0 + column as f32 * w, 182.0 + row as f32 * 26.0);
        let now = i == party.completed;
        let ink = match i.cmp(&party.completed) {
            std::cmp::Ordering::Less => TEXT,
            std::cmp::Ordering::Equal => ink(ACCENT2, 4.5),
            std::cmp::Ordering::Greater => TEXT_DIM,
        };
        if now {
            let r = c.rect(x - 6.0, y - 2.0, w - 6.0, 25.0);
            c.list.rrect(r.x, r.y, r.w, r.h, 6.0 * c.scale, SURFACE);
        }
        let points = round
            .outcomes
            .iter()
            .map(|outcome| outcome.points.to_string());
        let points = points.collect::<Vec<_>>().join(" : ");
        c.label(&format!("{}.", i + 1), x, y, 16.0, 30.0, ink);
        c.label(tr(round.mode.name()), x + 34.0, y, 16.0, w - 116.0, ink);
        c.label(&points, x + w - 76.0, y, 16.0, 66.0, ink);
    }
}

/// The controls of the list of modes and its keys.
pub fn move_mode(focus: ModeTarget, direction: Direction) -> ModeTarget {
    step(&mode_controls(), focus, direction)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_options_end_above_their_explanation() {
        assert!(option_rows().iter().all(|(_, r)| r.bottom() < 590.0));
    }

    #[test]
    fn the_focus_moves_over_the_rows() {
        let rows = option_rows();
        let next = step(&rows, OptionRow::Modes, Direction::Down);
        assert_eq!(next, OptionRow::Songs);
        assert_eq!(turn(&rows, OptionRow::Modes, -1), OptionRow::Back);
        assert_eq!(turn(&rows, OptionRow::Back, 1), OptionRow::Modes);
    }

    #[test]
    fn a_medley_names_only_what_is_drawn() {
        assert!(medley_lines(Mode::Duel, &[], false).is_empty());
        let lines = medley_lines(Mode::MedleySurprise, &[], false);
        assert_eq!(lines.len(), 5);
        assert!(lines[0].starts_with("1. "));
        assert_ne!(lines[0][3..], lines[1][3..]);
        // One that has to do with fewer songs does not promise the others.
        let song = rsing_library::SongIndexEntry {
            medley: None,
            title: "Synthetic".into(),
            artist: "Test".into(),
            txt_path: "song.txt".into(),
            folder: ".".into(),
            category: "Test".into(),
            metadata: Default::default(),
            lyrics: Default::default(),
            audio: None,
            video: None,
            cover: None,
            background: None,
            facts: Default::default(),
        };
        let count = |mode, ready| medley_lines(mode, &[&song; 3], ready).len();
        assert_eq!(count(Mode::Medley, false), 5);
        assert_eq!(count(Mode::Medley, true), 3);
        assert_eq!(medley_lines(Mode::MedleySurprise, &[&song], true).len(), 5);
    }

    #[test]
    fn a_party_without_a_single_point_has_no_winner() {
        use crate::rules::Verdict;
        let names = ["Ann", "Ben"].map(String::from).to_vec();
        let options = Options {
            modes: vec![Mode::Reach7000],
            ..Default::default()
        };
        let sing = |scores: [i64; 2]| {
            let teams = vec![vec![0], vec![1]];
            let mut party = Party::new(names.clone(), teams, 2, 1, options.clone(), 0).unwrap();
            for round in 0..2 {
                assert!(party.draw_song(&[0, 1, 2], 0.0, None));
                let verdict = Verdict::of_scores(Mode::Reach7000, &scores);
                assert_eq!(party.record(round, verdict), Ok(round));
            }
            party
        };
        let party = sing([5_000, 4_000]);
        assert!(party.finished() && leaders(&party).is_empty());
        assert_eq!(table_title(&party), "Nobody wins!");
        assert_eq!(table_title(&sing([5_000, 8_000])), "Team 2 wins!");
        assert_eq!(table_title(&sing([7_000, 8_000])), "Team 1 & Team 2 win!");
    }

    #[test]
    fn one_point_is_a_single_point() {
        assert_eq!(points_text(0), "0 points");
        assert_eq!(points_text(1), "1 point");
        assert_eq!(points_text(2), "2 points");
    }

    #[test]
    fn the_handicap_is_shown_in_percent() {
        assert_eq!(handicap_label(0.8), "−20%");
    }
}
