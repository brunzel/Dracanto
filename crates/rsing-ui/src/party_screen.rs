//! Screens of the team party, and the options that it shares with a Challenge.

use crate::contest::{Options, Source};
use crate::i18n::{counted, message, numbered, tr};
use crate::inks::ink;
use crate::navigation::{neighbor, Direction};
use crate::party::{Control, Party, Setup};
use crate::pointer::{Action, HitRegion};
use crate::rules::Mode;
use crate::rules_screen::{mode_controls, ModeTarget};
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::ContestKind;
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
    /// On the phone invitation, add only guests who still have a connection.
    TakePhones,
    /// The paging arrows on the invitation and on the global phone card.
    PhonePage(i32),
    /// The arrows of a number on the setup page.
    Change(Control, i32),
    Option(OptionRow),
    ChangeOption(OptionRow, i32),
    Mode(ModeTarget),
    /// The button below the standings.
    Continue,
    /// Options of a Challenge, from its setup page.
    ChallengeOptions,
    Board(crate::board_screen::Target),
    Single(usize, i32),
    Action(crate::contest_screen::Focus),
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
    Singers,
    Jokers,
    BoardSize,
    HiddenModes,
    ThirdPlace,
    BestOfThree,
    Consolation,
    Back,
}

impl OptionRow {
    /// A locked option remains in the list so its explanation is reachable.
    pub fn available(self, people: usize) -> bool {
        use crate::contest::BracketRules;
        match self {
            Self::ThirdPlace => people >= BracketRules::THIRD_PLACE_FROM,
            Self::Consolation => people >= BracketRules::CONSOLATION_FROM,
            _ => true,
        }
    }

    fn label(self, kind: rsing_library::ContestKind) -> &'static str {
        use rsing_library::ContestKind;
        match self {
            Self::Modes => "Choose modes",
            Self::Songs => "Songs",
            Self::Difficulty => "Difficulty",
            Self::Handicap => "Handicap",
            Self::Singers => "Singers",
            Self::Jokers => match kind {
                ContestKind::TicTacToe => "Jokers per team",
                ContestKind::Tournament => "Jokers per person",
                _ => "Jokers per round",
            },
            Self::BoardSize => "Board size",
            Self::HiddenModes => "Hidden modes",
            Self::ThirdPlace => "Match for third place",
            Self::BestOfThree => "Best of three in the final",
            Self::Consolation => "Consolation round",
            Self::Back => "Back",
        }
    }

    fn help(self, scene: &Scene<'_>) -> String {
        let available = self.available(scene.setup.players.num_players);
        tr(match self {
            Self::Modes => "Every selected mode comes once before one comes again.",
            Self::Songs => "The songs that can be drawn: all, one folder or one playlist.",
            Self::Difficulty => "One difficulty for everybody.",
            Self::Handicap => "A higher average over the last 10 songs reduces your score. Everyone needs at least 4 results.",
            Self::Singers => return format!("{} · {}", tr("Choose"), tr("Teams can pick their singers after the song is drawn.")),
            Self::Jokers => "Spend one joker to draw another song.",
            Self::BoardSize if !scene.options.board.enough_for(scene.conditions.team_size) => "A larger board gives everyone a better chance to sing.",
            Self::BoardSize => "Two teams sing for fields. Whoever has a row first wins",
            Self::HiddenModes => "Choose a field to reveal its mode.",
            Self::ThirdPlace if !available => "With three people, whoever loses the semifinal comes third.",
            Self::ThirdPlace => "The two who lose in the semifinals sing for third place.",
            Self::BestOfThree => "The first to win two duels wins the final.",
            Self::Consolation if !available => "At least six people are needed for a consolation round.",
            Self::Consolation => "Lose your first duel before the semifinals and you get a second chance.",
            Self::Back => "",
        }).to_string()
    }
}

/// The options page: a cursor over its rows.
pub fn option_rows(kind: rsing_library::ContestKind, groups: bool) -> Vec<(OptionRow, Rect)> {
    use rsing_library::ContestKind;
    use OptionRow::*;
    let mut rows = vec![Modes, Songs, Difficulty, Handicap];
    if kind.limits().teams.is_some() {
        rows.push(Singers);
    }
    if kind.jokers().is_some() {
        rows.push(Jokers);
    }
    match kind {
        ContestKind::TicTacToe => rows.extend([BoardSize, HiddenModes]),
        ContestKind::Tournament if !groups => rows.extend([ThirdPlace, BestOfThree, Consolation]),
        _ => {}
    }
    rows.push(Back);
    let pitch = (450.0 / rows.len() as f32).min(66.0);
    let place = |(i, row)| {
        let y = 128.0 + i as f32 * pitch;
        let (x, w) = if kind == ContestKind::Single {
            (240.0, 800.0)
        } else {
            (80.0, 718.0)
        };
        (row, Rect::new(x, y, w, pitch - 7.0))
    };
    rows.into_iter().enumerate().map(place).collect()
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
    pub kind: rsing_library::ContestKind,
    pub microphones: Option<usize>,
    pub phones: &'a [String],
    pub option: OptionRow,
    pub mode: ModeTarget,
    /// Songs of the source that suit a medley, for the list of modes.
    pub conditions: crate::rules::Conditions,
    /// English name of the difficulty.
    pub difficulty: &'a str,
    pub party: Option<&'a Party>,
    pub round: Option<crate::contest_screen::Scene<'a>>,
    /// Size of the window if videos run behind the page.
    pub videos: Option<[f32; 2]>,
    pub notice: Option<&'a str>,
}

pub(crate) fn head(c: &mut Canvas<'_>, title: &str, value: &str) {
    let icon = c.rect(80.0, 29.0, 22.0, 22.0);
    draw_icon(c.list, "star", icon, GOLD);
    c.label(tr(title), 114.0, 28.0, 20.0, 700.0, ACCENT);
    let font = FontSpec::heading(44.0 * c.scale);
    let (x, y) = (c.left + 80.0 * c.scale, 58.0 * c.scale);
    let room = 1_120.0 * c.scale;
    starlight::label(c.text, c.gpu, c.list, value, x, y, font, TEXT, room);
}

pub(crate) fn hint(c: &mut Canvas<'_>, value: &str, notice: Option<&str>) {
    let ink = if notice.is_some() { DANGER } else { TEXT_DIM };
    let r = c.rect(80.0, 681.0, 1_120.0, 26.0);
    let font = FontSpec::body(17.0 * c.scale);
    let shown = match notice {
        Some(text) => setup_notice(text),
        None => std::borrow::Cow::Owned(crate::pad::with_actions(value)),
    };
    starlight::button_content(c.text, c.gpu, c.list, &shown, r, font, ink, None);
}

pub(crate) fn setup_notice(text: &str) -> std::borrow::Cow<'_, str> {
    match text {
        "F10: connect phones" => crate::pad::hint("F10: connect phones"),
        _ => std::borrow::Cow::Borrowed(tr(text)),
    }
}

pub(crate) fn phone_button() -> String {
    crate::pad::caption("F10", tr("Phone QR code"))
}

pub(crate) fn trigger_button(key: &'static str, words: &str) -> String {
    crate::pad::caption_with(
        key,
        words,
        &[
            ("M", &[PadSign::LeftTrigger]),
            ("T", &[PadSign::RightTrigger]),
        ],
        " · ",
    )
}

pub(crate) fn microphone_button(player_focused: bool) -> String {
    let words = tr("Microphones");
    // Typing on a player opens the profile search. A trigger still works.
    if player_focused && !crate::pad::active() {
        return words.to_owned();
    }
    trigger_button("M", words)
}

/// The same live list on the global QR card and on the party invitation.
pub struct PhoneGuests {
    pub names: Vec<String>,
    pub page: usize,
}

impl PhoneGuests {
    const ROWS: usize = 4;

    fn pages(&self) -> usize {
        self.names.len().div_ceil(Self::ROWS).max(1)
    }

    pub fn turn(&self, delta: i32) -> usize {
        let pages = self.pages();
        let current = self.page.min(pages - 1);
        (current as i32 + delta).rem_euclid(pages as i32) as usize
    }

    fn shown(&self) -> impl Iterator<Item = &str> {
        self.names
            .iter()
            .skip(self.turn(0) * Self::ROWS)
            .take(Self::ROWS)
            .map(String::as_str)
    }

    /// The footer is present only when there is another page.
    pub fn draw(&self, c: &mut Canvas<'_>, x: f32, y: f32, width: f32, roster: Option<&[String]>) {
        use crate::open_mic::CONNECTED;
        let part = if roster.is_some() {
            width * 0.57
        } else {
            width
        };
        c.label(
            &numbered(CONNECTED, self.names.len()),
            x,
            y,
            18.0,
            part - 10.0,
            ACCENT2,
        );
        if let Some(places) = roster {
            let empty = places.iter().filter(|n| n.trim().is_empty()).count();
            c.label(
                &numbered("Empty places: {n}", empty),
                x + part,
                y,
                18.0,
                width - part,
                TEXT_DIM,
            );
        }
        for (i, name) in self.shown().enumerate() {
            let top = y + 30.0 + i as f32 * 25.0;
            c.label(name, x, top, 17.0, part - 8.0, TEXT);
            if let Some(places) = roster {
                let slot = places.iter().position(|n| n.trim() == name);
                let label = slot.map_or_else(
                    || tr("No place yet").into(),
                    |n| numbered("Place {n}", n + 1),
                );
                c.label(
                    &label,
                    x + part,
                    top,
                    17.0,
                    width - part,
                    if slot.is_some() { ACCENT2 } else { TEXT_DIM },
                );
            }
        }
        if self.pages() > 1 {
            let top = y + 137.0;
            let info = format!(
                "{}   {}/{}",
                crate::pad::hint("PgUp/PgDn: page"),
                self.turn(0) + 1,
                self.pages()
            );
            let r = c.rect(x + 45.0, top, width - 90.0, 34.0);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                &info,
                r,
                FontSpec::body(16.0 * c.scale),
                TEXT_DIM,
                None,
            );
            for (at, direction, arrow) in
                [(x, -1, "arrow_left"), (x + width - 40.0, 1, "arrow_right")]
            {
                c.button(
                    "",
                    [at, top, 40.0, 34.0],
                    act(Target::PhonePage(direction)),
                    false,
                );
                icon(c, arrow, at + 11.0, top + 8.0, 18.0, TEXT);
            }
        }
    }
}

/// The setup stays unchanged while guests sign in. The names come from
/// the current connections both for display and again on confirmation.
pub struct Invitation<'a> {
    pub picture: Option<&'a [Vec<bool>]>,
    pub roster: &'a [String],
    pub guests: PhoneGuests,
    pub back: bool,
}

impl Invitation<'_> {
    fn places(&self) -> usize {
        self.roster
            .iter()
            .filter(|name| name.trim().is_empty())
            .count()
    }

    fn waiting(&self) -> impl Iterator<Item = &str> {
        self.guests
            .names
            .iter()
            .map(String::as_str)
            .filter(|guest| !self.roster.iter().any(|name| name.trim() == *guest))
    }

    pub fn arrivals(&self) -> impl Iterator<Item = &str> {
        self.waiting().take(self.places())
    }

    pub fn can_add(&self) -> bool {
        self.arrivals().next().is_some()
    }

    pub fn draw(&self, c: &mut Canvas<'_>) {
        use crate::open_mic::{draw_picture, SCAN, UNREACHABLE};
        use crate::pad::caption;
        let outer = c.rect(80.0, 36.0, 1120.0, 648.0);
        starlight::panel(c.list, outer, c.scale, ACCENT);
        icon(c, "phone", 127.0, 78.0, 32.0, ACCENT);
        c.label(
            tr("Sign in with your phone"),
            178.0,
            68.0,
            37.0,
            962.0,
            TEXT,
        );
        let paragraph = |c: &mut Canvas<'_>, text: &str, rect: Rect, size: f32, color: Color| {
            starlight::paragraph(
                c.text,
                c.gpu,
                c.list,
                text,
                rect,
                FontSpec::body(size * c.scale),
                color,
            );
        };
        let count = self.arrivals().count();
        let add = count != 0;
        if let Some(picture) = self.picture {
            draw_picture(picture, c.list, c.rect(115.0, 140.0, 398.0, 398.0));
            let steps = [
                (138.0, 83.0, tr(SCAN)),
                (
                    228.0,
                    56.0,
                    tr("Enter your name on the phone and tap Sign in."),
                ),
                (
                    291.0,
                    56.0,
                    tr("To sing into your phone, turn on its microphone."),
                ),
            ];
            for (i, (y, h, line)) in steps.into_iter().enumerate() {
                c.label(&(i + 1).to_string(), 548.0, y, 21.0, 33.0, ACCENT2);
                paragraph(c, line, c.rect(588.0, y, 558.0, h), 20.0, TEXT);
            }
        } else {
            paragraph(
                c,
                tr(UNREACHABLE),
                c.rect(136.0, 156.0, 1008.0, 180.0),
                30.0,
                TEXT,
            );
        }
        self.guests.draw(c, 548.0, 359.0, 598.0, Some(self.roster));
        if self.waiting().count() > self.places() {
            c.label(
                tr("Make room for more guests in the setup."),
                548.0,
                547.0,
                17.0,
                596.0,
                ink(GOLD, 4.5),
            );
        } else if !add && !self.guests.names.is_empty() {
            c.label(
                tr("All connected guests already have a place."),
                548.0,
                547.0,
                17.0,
                596.0,
                TEXT_DIM,
            );
        }
        let close = caption("Esc", tr("Close"));
        c.button(
            &close,
            [126.0, 589.0, 376.0, 54.0],
            Action::Phones,
            !add || self.back,
        );
        if add {
            let words = format!("{} ({count})", tr("Fill empty places"));
            let label = if self.back {
                words
            } else {
                caption("Enter", &words)
            };
            c.button(
                &label,
                [548.0, 589.0, 598.0, 54.0],
                act(Target::TakePhones),
                !self.back,
            );
        }
    }
}

/// A button in the accent color.
pub(crate) fn primary(
    c: &mut Canvas<'_>,
    value: &str,
    icon: &str,
    r: Rect,
    action: Action,
    focused: bool,
) {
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
            let contest = scene.kind;
            let modes = &scene.options.modes;
            let (songs, focus, veil) = (scene.conditions, scene.mode, scene.videos);
            crate::rules_screen::draw_modes(c, contest, modes, songs, focus, veil, action);
        }
        Page::Round => {
            if let Some(view) = &scene.round {
                view.draw(false, c);
            }
        }
        Page::Table => draw_table(scene, c),
    }
}

/// A single numeric field, with separate mouse targets at both ends.
/// Only a focused field shows the directional controls used on a gamepad.
fn amount(
    c: &mut Canvas<'_>,
    r: Rect,
    value: &str,
    actions: [Action; 3],
    focused: bool,
    editing: bool,
) {
    let edge = r.h.min(r.w * 0.30);
    let bounds = c.rect(r.x, r.y, r.w, r.h);
    let corner = 9.0 * c.scale;
    let color = if editing {
        SCRIM
    } else if focused {
        ACCENT
    } else {
        TEXT_DIM
    };
    c.list.rrect(
        bounds.x,
        bounds.y,
        bounds.w,
        bounds.h,
        corner,
        if editing { ACCENT2 } else { SURFACE },
    );
    if focused {
        crate::motion::mark_focus(actions[1], bounds, corner);
    }
    let text = c.rect(r.x + edge, r.y, r.w - edge * 2.0, r.h);
    let size = (r.h * 0.58).clamp(16.0, 22.0);
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        value,
        text,
        FontSpec::body(size * c.scale),
        if editing { SCRIM } else { TEXT },
        None,
    );
    c.hits.push(HitRegion::new(text, actions[1]));
    for (x, index, arrow) in [(r.x, 0, "arrow_left"), (r.right() - edge, 2, "arrow_right")] {
        let area = c.rect(x, r.y, edge, r.h);
        let x = area.centerx();
        let y = area.centery();
        if focused {
            let d = (edge * 0.58).min(20.0) * c.scale;
            draw_icon(
                c.list,
                arrow,
                Rect::new(x - d * 0.5, y - d * 0.5, d, d),
                color,
            );
        } else {
            let d = 5.5 * c.scale;
            c.list.line(x - d, y, x + d, y, 2.0 * c.scale, color);
            if index == 2 {
                c.list.line(x, y - d, x, y + d, 2.0 * c.scale, color);
            }
        }
        c.hits.push(HitRegion::new(area, actions[index]));
    }
}

fn team_color(index: usize) -> Color {
    match index {
        6 => ACCENT,
        7 => ACCENT2,
        _ => PLAYER_COLORS[index % PLAYER_COLORS.len()],
    }
}

/// Keep the member count visible even when the name needs an ellipsis.
fn team_title(
    c: &mut Canvas<'_>,
    setup: &Setup,
    team: usize,
    rect: Rect,
    action: Action,
    focused: bool,
) {
    let area = c.rect(rect.x, rect.y, rect.w, rect.h);
    if focused {
        crate::motion::mark_focus(action, area, 8.0 * c.scale);
    }
    let size = (rect.h * 0.58).clamp(16.0, 23.0).min(rect.w / 8.0);
    if setup.kind == ContestKind::TicTacToe {
        crate::board_screen::mark(
            c,
            team,
            area.x + (4.0 + size * 0.5) * c.scale,
            area.centery(),
            size * c.scale,
        );
    } else {
        icon(
            c,
            "users",
            rect.x + 4.0,
            rect.centery() - size * 0.5,
            size,
            team_color(team),
        );
    }
    let font = FontSpec::body(size * c.scale);
    let left = area.x + (size.max(22.0) + 11.0) * c.scale;
    let suffix = format!(": {}", setup.sizes[team]);
    // Reserve both digits even while a smaller team is selected.
    let suffix_w = c.text.measure(": 88", font, None).0;
    let room = area.right() - left - 27.0 * c.scale;
    let (name, font) = starlight::fit(c.text, &setup.team_name(team), font, room - suffix_w, 0.80);
    let title = format!("{name}{suffix}");
    starlight::label(
        c.text,
        c.gpu,
        c.list,
        &title,
        left,
        area.centery() - font.size * 0.6,
        font,
        if focused { ACCENT } else { TEXT },
        room,
    );
    // Pencil with a separate cap and point, drawn at the same scale as the text.
    let x = area.right() - 19.0 * c.scale;
    let y = area.centery();
    let unit = c.scale * (size / 19.0).min(1.0);
    let ink = if focused { ACCENT } else { TEXT_DIM };
    c.list.line(
        x + 3.0 * unit,
        y + 3.0 * unit,
        x + 10.0 * unit,
        y - 4.0 * unit,
        4.0 * unit,
        ink,
    );
    c.list.line(
        x + 11.0 * unit,
        y - 5.0 * unit,
        x + 13.0 * unit,
        y - 7.0 * unit,
        4.0 * unit,
        ink,
    );
    c.list.line(
        x + 2.0 * unit,
        y + 4.0 * unit,
        x,
        y + 6.0 * unit,
        2.0 * unit,
        ink,
    );
    c.hits.push(HitRegion::new(area, action));
}

/// Keep the total and the people sharing the microphones visually distinct.
/// The narrow row of a League puts the label above the number.
pub(crate) enum Count {
    Participants,
    Teams,
    Together,
    Rounds,
    SongsEach,
    SongsTeam,
}

impl Count {
    fn caption(&self) -> (&'static str, &'static str, Color) {
        match self {
            Self::Participants => ("users", tr("Total participants"), ACCENT),
            Self::Teams => ("users", tr("Total teams"), ACCENT),
            Self::Together => ("mic", tr("Singing at once"), ACCENT2),
            Self::Rounds => ("dice", tr("Rounds"), TEXT_DIM),
            Self::SongsEach => ("disc", tr("Songs for each person"), TEXT_DIM),
            Self::SongsTeam => ("disc", tr("Songs for each team"), TEXT_DIM),
        }
    }

    fn header(&self, c: &mut Canvas<'_>, x: f32, count: usize) {
        let (symbol, words, color) = self.caption();
        let chip = c.rect(x, 15.0, 328.0, 43.0);
        c.list.rrect(
            chip.x,
            chip.y,
            chip.w,
            chip.h,
            12.0 * c.scale,
            color.with_alpha(0.10),
        );
        icon(c, symbol, x + 12.0, 26.0, 21.0, color);
        c.label(words, x + 42.0, 24.0, 18.0, 232.0, TEXT);
        c.label(&count.to_string(), x + 282.0, 21.0, 23.0, 40.0, color);
    }

    fn caption_above(&self, c: &mut Canvas<'_>, r: Rect) -> Rect {
        let (symbol, words, color) = self.caption();
        let area = c.rect(r.x, r.y - 30.0, r.w, 26.0);
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            words,
            area,
            FontSpec::body(17.0 * c.scale),
            color,
            Some(symbol),
        );
        area
    }

    pub(crate) fn draw(
        &self,
        c: &mut Canvas<'_>,
        at: [f32; 4],
        value: &str,
        actions: [Action; 3],
        focused: bool,
        editing: bool,
    ) {
        let (symbol, words, color) = self.caption();
        let [x, y, w, h] = at;
        let editing = focused && editing;
        if w < 390.0 {
            let slot = Rect::new(x, y, w, h);
            let caption = self.caption_above(c, slot);
            c.hits.push(HitRegion::new(caption, actions[1]));
            amount(c, slot, value, actions, focused, editing);
        } else {
            amount(c, Rect::new(x, y, w, h), "", actions, focused, editing);
            let ink = if editing { SCRIM } else { color };
            let left = x + h + 8.0;
            let number = x + w - h - 93.0;
            icon(c, symbol, left + 14.0, y + h * 0.5 - 11.0, 22.0, ink);
            let label = c.rect(left + 42.0, y, number - left - 50.0, h);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                words,
                label,
                FontSpec::body(19.0 * c.scale),
                if editing { SCRIM } else { TEXT },
                None,
            );
            let chip = c.rect(number, y + 5.0, 78.0, h - 10.0);
            c.list.rrect(
                chip.x,
                chip.y,
                chip.w,
                chip.h,
                6.0 * c.scale,
                ink.with_alpha(0.13),
            );
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                value,
                chip,
                FontSpec::body(22.0 * c.scale),
                ink,
                None,
            );
        }
    }
}

fn mode_emblem(c: &mut Canvas<'_>, kind: ContestKind, x: f32, y: f32, d: f32) {
    match kind {
        ContestKind::TicTacToe => {
            let at = c.rect(x, y, d, d);
            for side in 0..2 {
                let t = if side == 0 { 0.28 } else { 0.73 };
                crate::board_screen::mark(c, side, at.x + t * at.w, at.y + t * at.h, at.w * 0.52);
            }
        }
        ContestKind::League => icon(c, "trophy", x, y, d, GOLD),
        ContestKind::Tournament => icon(c, "crown", x, y, d, GOLD),
        ContestKind::Teams => icon(c, "users", x, y, d, ACCENT),
        ContestKind::Single => icon(c, "mic", x, y, d, ACCENT2),
    }
}

fn centered(c: &mut Canvas<'_>, r: Rect, value: &str, size: f32, ink: Color) {
    let area = c.rect(r.x, r.y, r.w, r.h);
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        value,
        area,
        FontSpec::body(size * c.scale),
        ink,
        None,
    );
}

/// An example win with the chosen board size. As on the board, the two
/// team symbols remain distinct independently of their colors.
fn board_preview(c: &mut Canvas<'_>, area: Rect, rules: crate::contest::BoardRules) {
    let n = rules.size;
    let needed = rules.in_a_row();
    let side = (area.w - 24.0).min(area.h - 102.0);
    let pitch = side / n as f32;
    let left = area.centerx() - side * 0.5;
    let top = area.centery() - side * 0.5 - 4.0;
    let label = format!("{}  {n} × {n}", tr("Board size"));
    centered(
        c,
        Rect::new(area.x, top - 42.0, area.w, 34.0),
        &label,
        20.0,
        TEXT,
    );
    for row in 0..n {
        for col in 0..n {
            let x = left + col as f32 * pitch;
            let y = top + row as f32 * pitch;
            let tile = c.rect(x + 2.0, y + 2.0, pitch - 4.0, pitch - 4.0);
            let line = row == col && row < needed;
            let fill = if line {
                SURFACE.lerp(PLAYER_COLORS[0], 0.27)
            } else {
                SURFACE
            };
            c.list
                .rrect(tile.x, tile.y, tile.w, tile.h, 7.0 * c.scale, fill);
            c.list.rrect_stroke(
                tile.x,
                tile.y,
                tile.w,
                tile.h,
                7.0 * c.scale,
                c.scale,
                if line { PLAYER_COLORS[0] } else { PANEL_BORDER },
            );
            if line || (row == 0 && col < needed) {
                crate::board_screen::mark(
                    c,
                    usize::from(!line),
                    tile.centerx(),
                    tile.centery(),
                    tile.h * 0.54,
                );
            } else if rules.hidden_modes {
                centered(c, Rect::new(x, y, pitch, pitch), "?", 18.0, TEXT_DIM);
            }
        }
    }
    centered(
        c,
        Rect::new(area.x, top + side + 10.0, area.w, 38.0),
        &numbered("{n} in a row wins.", needed),
        17.0,
        ACCENT2,
    );
}

/// The draw has not taken place yet. Its shape and number of byes are
/// already known, while no specific players have been paired.
fn opening(people: usize) -> (crate::contest::Stage, usize, usize) {
    use crate::contest::Stage;
    let slots = people.next_power_of_two();
    let stage = match slots {
        4 => Stage::Semifinal,
        8 => Stage::Quarterfinal,
        _ => Stage::RoundOf16,
    };
    (stage, people - slots / 2, slots - people)
}

fn bracket_preview(c: &mut Canvas<'_>, area: Rect, people: usize) {
    let (stage, duels, byes) = opening(people);
    let title = crate::board_screen::stage_title(stage);
    centered(
        c,
        Rect::new(area.x, area.y + 8.0, area.w, 38.0),
        title,
        22.0,
        TEXT,
    );
    let slots = people.next_power_of_two();
    let free = crate::contest::Bracket::byes(people);
    let tree = c.rect(area.x + 33.0, area.y + 56.0, area.w - 92.0, area.h - 118.0);
    let step = tree.w / slots.ilog2() as f32;
    let mut count = slots;
    let mut x = tree.x;
    while count > 1 {
        let pitch = tree.h / count as f32;
        let size = (pitch * 0.56).min(12.0 * c.scale);
        let half = x + step * 0.5;
        for i in 0..count / 2 {
            let y = tree.y + (i * 2 + 1) as f32 * pitch;
            let line = 2.0 * c.scale;
            for dy in [-0.5, 0.5] {
                let branch = y + dy * pitch;
                c.list.line(x, branch, half, branch, line, PANEL_BORDER);
                c.list.line(half, branch, half, y, line, PANEL_BORDER);
                let left = x - size * 0.5;
                let top = branch - size * 0.5;
                if count == slots && dy > 0.0 && free.contains(&i) {
                    c.list.circle_stroke(left, top, size, 1.4 * c.scale, GOLD);
                } else {
                    let node = if count == slots { ACCENT2 } else { ACCENT };
                    c.list.circle(left, top, size, node);
                }
            }
            c.list.line(half, y, x + step, y, line, PANEL_BORDER);
        }
        count /= 2;
        x += step;
    }
    icon(
        c,
        "trophy",
        area.right() - 55.0,
        area.centery() - 21.0,
        36.0,
        GOLD,
    );
    let mut summary = format!("{duels} × {}", tr("Duel"));
    if byes > 0 {
        summary.push_str(&format!("    {byes} × {}", tr("Bye")));
    }
    centered(
        c,
        Rect::new(area.x, area.bottom() - 47.0, area.w, 32.0),
        &summary,
        18.0,
        ACCENT2,
    );
}

/// On a crowded stage show the first draw with the current microphone
/// count and what all six would allow.
fn group_counts(people: usize, microphones: usize) -> String {
    let groups = people.div_ceil(microphones);
    if microphones == 6 {
        return message(
            "{players} players · 6 microphones → {groups} groups",
            &[
                ("players", people.to_string()),
                ("groups", groups.to_string()),
            ],
        );
    }
    message(
        "{players} players · {mics} microphones → {groups} groups · 6 microphones → {fewest} groups",
        &[
            ("players", people.to_string()),
            ("mics", microphones.to_string()),
            ("groups", groups.to_string()),
            ("fewest", people.div_ceil(6).to_string()),
        ],
    )
}

fn draw_setup(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let setup = scene.setup;
    let kind = scene.kind;
    if let Some([w, h]) = scene.videos {
        c.list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(0.56));
    }
    mode_emblem(c, kind, 80.0, 19.0, 33.0);
    c.label(
        tr(contest_name(scene)),
        129.0,
        13.0,
        35.0,
        if kind == ContestKind::Tournament {
            676.0
        } else {
            340.0
        },
        TEXT,
    );
    if kind != ContestKind::Tournament {
        Count::Participants.header(c, 490.0, setup.players.num_players);
    }
    if !matches!(kind, ContestKind::League | ContestKind::Tournament) {
        let simultaneous = if kind == ContestKind::Teams {
            setup.sizes.len()
        } else {
            2
        };
        Count::Together.header(c, 872.0, simultaneous);
    }
    let subtitle = match kind {
        ContestKind::League => "2 to 8 teams. One singer per team in each duel.",
        ContestKind::Tournament if setup.groups => {
            "Groups are drawn again after each stage. The finalists sing together."
        }
        ContestKind::Tournament => "Knockout duels: whoever wins goes on, up to the final",
        ContestKind::TicTacToe => "Two teams sing for fields. Whoever has a row first wins",
        _ => "2 or 3 teams. Every team sings in every round",
    };
    let counts = setup
        .large_tournament()
        .then(|| group_counts(setup.players.num_players, setup.singers));
    let area = c.rect(80.0, 61.0, 1120.0, 33.0);
    starlight::paragraph(
        c.text,
        c.gpu,
        c.list,
        counts.as_deref().unwrap_or_else(|| tr(subtitle)),
        area,
        FontSpec::body(19.0 * c.scale),
        TEXT_DIM,
    );
    match kind {
        ContestKind::TicTacToe => board_preview(
            c,
            Rect::new(518.0, 198.0, 244.0, 334.0),
            scene.options.board,
        ),
        ContestKind::Tournament => {
            let area = Rect::new(470.0, 197.0, 340.0, 336.0);
            panel(c, area, ACCENT);
            if setup.groups {
                crate::board_screen::group_preview(
                    c,
                    area,
                    setup.players.num_players,
                    setup.singers,
                );
            } else {
                let slot = setup.setting_slot(1);
                Count::Together.caption_above(c, slot);
                let badge = c.rect(slot.x, slot.y, slot.w, slot.h);
                c.list.rrect(
                    badge.x,
                    badge.y,
                    badge.w,
                    badge.h,
                    9.0 * c.scale,
                    ACCENT2.with_alpha(0.10),
                );
                centered(c, slot, "2", 22.0, ACCENT2);
                bracket_preview(c, area, setup.players.num_players);
            }
        }
        _ => {}
    }
    let focus = setup.focus();
    if kind.limits().teams.is_some() {
        for team in 0..setup.sizes.len() {
            panel(c, setup.card(team), team_color(team));
        }
    }
    for (control, r) in setup.controls() {
        let at = [r.x, r.y, r.w, r.h];
        let focused = control == focus;
        let action = act(Target::Setup(control));
        let change = |delta| act(Target::Change(control, delta));
        let actions = [change(-1), action, change(1)];
        let editing = focused && setup.players.adjusting;
        let number = |c: &mut Canvas<'_>, field: Count, value: String| {
            field.draw(c, at, &value, actions, focused, editing);
        };
        match control {
            Control::Teams => {
                let field = if kind == ContestKind::Tournament {
                    Count::Participants
                } else {
                    Count::Teams
                };
                number(c, field, setup.sizes.len().to_string());
            }
            Control::Rounds => number(c, Count::Rounds, setup.rounds.to_string()),
            Control::AddTeam => {
                let team = setup.sizes.len();
                let card = setup.card(team);
                let label = setup.team_name(team);
                icon(
                    c,
                    "users",
                    card.centerx() - 24.0,
                    r.y - 100.0,
                    48.0,
                    team_color(team),
                );
                centered(c, Rect::new(r.x, r.y - 48.0, r.w, 40.0), &label, 24.0, TEXT);
                c.button(tr("Add"), at, action, focused);
            }
            Control::TeamName(team) => team_title(c, setup, team, r, action, focused),
            Control::Size(_) => amount(c, r, "", actions, focused, editing),
            Control::TournamentKind => {
                let other = if setup.groups {
                    "Knockout tournament"
                } else {
                    "Group tournament"
                };
                c.button(&format!("→  {}", tr(other)), at, action, focused)
            }
            Control::ChallengeKind => {
                c.button(tr("Everybody against everybody"), at, action, focused)
            }
            Control::Phones => c.button(&phone_button(), at, action, focused),
            Control::Singers => number(c, Count::Together, setup.singers.to_string()),
            Control::Songs => number(
                c,
                Count::SongsTeam,
                range(&setup.lineup().songs_of(setup.rounds)),
            ),
            Control::Shuffle => c.button(tr("Shuffle teams"), at, action, focused),
            Control::Microphones => c.button(
                &microphone_button(matches!(focus, Control::Player(_))),
                at,
                action,
                focused,
            ),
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
                let phone = scene.phones.contains(&name);
                let team = setup
                    .sizes
                    .iter()
                    .scan(0, |sum, n| {
                        *sum += n;
                        Some(*sum)
                    })
                    .position(|n| i < n)
                    .unwrap_or(i);
                crate::profile_picker::Name {
                    name: &name,
                    phone,
                    empty,
                    color: team_color(team),
                    detail: None,
                }
                .draw(c, r, action, focused);
            }
        }
    }
    if kind == ContestKind::League {
        let line = format!(
            "{}: {}\n{}",
            tr("Songs for each person"),
            range(&setup.lineup().songs_each(setup.rounds)),
            limit_line(
                &setup.lineup(),
                scene.microphones,
                focus == Control::Singers,
            )
        );
        let area = c.rect(80.0, 179.0, 552.0, 48.0);
        starlight::paragraph(
            c.text,
            c.gpu,
            c.list,
            &line,
            area,
            FontSpec::body(18.0 * c.scale),
            ACCENT2,
        );
    }
    let unavailable = !scene.options.modes.is_empty()
        && scene.options.playable_modes(scene.conditions).is_empty();
    let crowded = kind == ContestKind::TicTacToe
        && !scene.options.board.enough_for(scene.conditions.team_size);
    let missing = if setup.groups {
        limit_line(
            &setup.lineup(),
            scene.microphones,
            focus == Control::Singers,
        )
    } else {
        String::new()
    };
    let status = if !missing.is_empty() {
        missing
    } else if unavailable {
        tr("None of the selected modes are available.").into()
    } else if crowded {
        tr("A larger board gives everyone a better chance to sing.").into()
    } else {
        options_line(scene.options, scene.difficulty)
    };
    c.label(
        &status,
        80.0,
        558.0,
        19.0,
        1120.0,
        if unavailable || crowded {
            ink(GOLD, 4.5)
        } else {
            TEXT_DIM
        },
    );
    let controls = if let Control::TeamName(team) = focus {
        let name = setup.team_name(team);
        let rename = crate::pad::caption("Enter", tr("Rename team"));
        std::borrow::Cow::Owned(format!("{name}    {rename}"))
    } else {
        setup.players.setup_hint()
    };
    let notice = if setup.large_tournament() && focus == Control::TournamentKind {
        Some("Reduce the player count to 16 or fewer to play knockout.")
    } else {
        scene.notice
    };
    hint(c, &controls, notice);
}

pub(crate) fn range(numbers: &std::ops::RangeInclusive<usize>) -> String {
    if numbers.start() == numbers.end() {
        numbers.start().to_string()
    } else {
        format!("{}–{}", numbers.start(), numbers.end())
    }
}

/// A pointer click on + selects the field without entering keyboard editing.
/// In either case say why another voice needs another microphone.
pub(crate) fn limit_line(
    lineup: &crate::contest::Lineup,
    microphones: Option<usize>,
    selected: bool,
) -> String {
    let Some(found) = microphones else {
        return String::new();
    };
    let wanted = lineup.at_once;
    if wanted > found {
        return format!(
            "{}: {} · {}",
            numbered("Missing microphones for {n} singers", wanted),
            wanted - found,
            crate::pad::hint("F10: connect phones")
        );
    }
    let limit = crate::contest::SingerLimit::of(lineup.kind, lineup.members.len(), microphones);
    if selected && wanted == limit.most && limit.missing > 0 {
        return tr("To add another singer, connect one more microphone.").into();
    }
    String::new()
}

fn modes_text(options: &Options) -> String {
    match options.modes.len() {
        0 if options.groups => tr("Normal").to_string(),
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
    match scene.kind {
        ContestKind::Tournament if scene.setup.groups => "Group tournament",
        ContestKind::Tournament => "Knockout tournament",
        _ => scene.kind.title(),
    }
}

fn lineup_preview(scene: &Scene<'_>, c: &mut Canvas<'_>, area: Rect) {
    let setup = scene.setup;
    let league = scene.kind == ContestKind::League;
    let together = if league {
        setup.singers
    } else {
        setup.sizes.len()
    };
    let x = area.x + 23.0;
    for (row, field, number) in [
        (0, Count::Participants, setup.players.num_players),
        (1, Count::Together, together),
        (2, Count::Rounds, setup.rounds),
    ] {
        let (symbol, words, color) = field.caption();
        let y = area.y + 21.0 + row as f32 * 33.0;
        icon(c, symbol, x, y, 20.0, color);
        c.label(words, x + 30.0, y - 2.0, 17.0, area.w - 118.0, TEXT);
        c.label(
            &number.to_string(),
            area.right() - 57.0,
            y - 4.0,
            20.0,
            45.0,
            color,
        );
    }
    let count = setup.sizes.len();
    let pitch = ((area.h - 154.0) / count as f32).min(74.0);
    let largest = setup.sizes.iter().copied().max().unwrap_or(1);
    let top = area.y + 124.0 + (area.h - 147.0 - pitch * count as f32) * 0.5;
    for (team, &members) in setup.sizes.iter().enumerate() {
        let color = team_color(team);
        let y = top + (team as f32 + 0.5) * pitch;
        icon(c, "users", x, y - 10.0, 20.0, color);
        c.label(
            &setup.team_name(team),
            x + 30.0,
            y - 12.0,
            18.0,
            area.w - 235.0,
            TEXT,
        );
        let bar = c.rect(area.right() - 164.0, y - 4.0, 89.0, 8.0);
        let radius = bar.h / 2.0;
        c.list
            .rrect(bar.x, bar.y, bar.w, bar.h, radius, SURFACE_SOFT);
        c.list.rrect(
            bar.x,
            bar.y,
            bar.w * members as f32 / largest as f32,
            bar.h,
            radius,
            color,
        );
        c.label(
            &members.to_string(),
            area.right() - 57.0,
            y - 12.0,
            18.0,
            42.0,
            TEXT,
        );
    }
}

fn draw_options(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    if let Some([w, h]) = scene.videos {
        c.list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(0.56));
    }
    mode_emblem(c, scene.kind, 81.0, 27.0, 25.0);
    c.label(tr(contest_name(scene)), 119.0, 25.0, 22.0, 672.0, ACCENT);
    c.label(tr("Options"), 80.0, 54.0, 42.0, 710.0, TEXT);
    if scene.kind != ContestKind::Single {
        let area = Rect::new(822.0, 128.0, 378.0, 442.0);
        panel(c, area, ACCENT);
        match scene.kind {
            ContestKind::TicTacToe => board_preview(c, area, scene.options.board),
            ContestKind::Tournament if scene.setup.groups => crate::board_screen::group_preview(
                c,
                area,
                scene.setup.players.num_players,
                scene.setup.singers,
            ),
            ContestKind::Tournament => bracket_preview(c, area, scene.setup.players.num_players),
            _ => lineup_preview(scene, c, area),
        }
    }
    for (row, r) in option_rows(scene.kind, scene.setup.groups) {
        let focused = row == scene.option;
        let action = act(Target::Option(row));
        let options = scene.options;
        let available = row.available(scene.setup.players.num_players);
        let on = |yes| tr(if available && yes { "On" } else { "Off" }).to_string();
        let value = match row {
            OptionRow::Modes => modes_text(options),
            OptionRow::Songs => source_name(&options.source),
            OptionRow::Difficulty => tr(scene.difficulty).to_string(),
            OptionRow::Handicap => on(options.handicap),
            OptionRow::Singers => tr(if options.choose_singers {
                "Choose"
            } else {
                "Random"
            })
            .to_string(),
            OptionRow::Jokers => options.jokers.to_string(),
            OptionRow::BoardSize => format!("{0} × {0}", options.board.size),
            OptionRow::HiddenModes => on(options.board.hidden_modes),
            OptionRow::ThirdPlace => on(options.bracket.third_place),
            OptionRow::BestOfThree => on(options.bracket.best_of_three),
            OptionRow::Consolation => on(options.bracket.consolation),
            OptionRow::Back => String::new(),
        };
        let label = tr(row.label(scene.kind));
        if row == OptionRow::Back {
            c.button(label, [r.x, r.y, r.w, r.h], action, focused);
            continue;
        }
        let bounds = c.rect(r.x, r.y, r.w, r.h);
        let radius = 10.0 * c.scale;
        c.list.rrect(
            bounds.x,
            bounds.y,
            bounds.w,
            bounds.h,
            radius,
            if focused {
                SURFACE.lerp(ACCENT, 0.15)
            } else {
                SURFACE
            },
        );
        if focused {
            crate::motion::mark_focus(action, bounds, radius);
        }
        let size = (r.h * 0.41).min(19.0);
        let changeable = row != OptionRow::Modes && available;
        let edge = if changeable { r.h } else { 0.0 };
        c.hits.push(HitRegion::new(
            c.rect(r.x + edge, r.y, r.w - 2.0 * edge, r.h),
            action,
        ));
        let color = if !available {
            TEXT_DIM
        } else if focused {
            ACCENT
        } else {
            TEXT
        };
        c.label(
            label,
            r.x + 67.0,
            r.centery() - size * 0.6,
            size,
            r.w * 0.45,
            color,
        );
        let field = Rect::new(r.x + r.w * 0.55, r.y, 0.45 * r.w - 64.0, r.h);
        centered(
            c,
            field,
            &value,
            size,
            if available { ACCENT2 } else { TEXT_DIM },
        );
        let y = r.centery() - 10.0;
        if changeable {
            for (x, delta, arrow) in [
                (r.x, -1, "arrow_left"),
                (r.right() - edge, 1, "arrow_right"),
            ] {
                let key = act(Target::ChangeOption(row, delta));
                let at = c.rect(x, r.y, edge, r.h);
                c.hits.push(HitRegion::new(at, key));
                let d = if focused { 20.0 } else { 14.0 };
                icon(
                    c,
                    arrow,
                    x + (edge - d) * 0.5,
                    r.centery() - d * 0.5,
                    d,
                    if focused { ACCENT } else { TEXT_DIM },
                );
            }
        } else {
            icon(
                c,
                if available { "arrow_right" } else { "lock" },
                r.right() - 37.0,
                y,
                20.0,
                color,
            );
        }
    }
    let area = c.rect(80.0, 590.0, 1120.0, 66.0);
    let font = FontSpec::body(19.0 * c.scale);
    let help = scene.option.help(scene);
    if !help.is_empty() {
        starlight::paragraph(c.text, c.gpu, c.list, &help, area, font, TEXT);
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

fn table_title(party: &Party) -> String {
    if !party.finished() {
        let singers = party
            .current()
            .map(|round| round.singers())
            .unwrap_or_default();
        let names = singers
            .iter()
            .map(|&place| party.name(place))
            .collect::<Vec<_>>()
            .join(" · ");
        if names.is_empty() {
            return tr("Standings so far").to_owned();
        }
        let round = message(
            "Round {n} of {total}",
            &[
                ("n", (party.completed + 1).to_string()),
                ("total", party.rounds.len().to_string()),
            ],
        );
        return format!("{round} · {names}");
    }
    if party.end == Some(rsing_library::saved_contests::SavedEnd::Early) {
        return message(
            "Final standings after {n} of {total} rounds",
            &[
                ("n", party.completed.to_string()),
                ("total", party.rounds.len().to_string()),
            ],
        );
    }
    let winners = party.leaders();
    let text = match winners.len() {
        0 => return tr("No winner").to_string(),
        1 => "{name} wins!",
        _ => "{name} win!",
    };
    let names = winners.iter().map(|&t| party.team_name(t));
    message(text, &[("name", names.collect::<Vec<_>>().join(" & "))])
}

fn draw_table(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let Some(party) = scene.party else {
        return;
    };
    let finished = party.finished();
    let leaders = party.leaders();
    let tint = crate::mode_cards::emblem(
        crate::menu::Entry::Teams,
        Rect::new(78.0, 16.0, 106.0, 93.0),
        c,
    );
    c.label(
        &format!("{} · {}", tr("Teams"), tr("Standings")),
        197.0,
        21.0,
        20.0,
        990.0,
        tint,
    );
    c.label(&table_title(party), 197.0, 51.0, 36.0, 990.0, TEXT);
    progress(c, party.progress());
    let (standings, ranks) = (party.standings(), party.ranks());
    for (place, team) in party.order().into_iter().enumerate() {
        let row = &standings[team];
        let r = Rect::new(80.0, 156.0 + place as f32 * 146.0, 520.0, 132.0);
        let rank = ranks[team];
        let leader = leaders.contains(&team);
        let color = PLAYER_COLORS[team];
        panel(c, r, color);
        let stripe = c.rect(r.x + 5.0, r.y + 15.0, 4.0, r.h - 30.0);
        c.list.rrect(
            stripe.x,
            stripe.y,
            stripe.w,
            stripe.h,
            stripe.w / 2.0,
            color,
        );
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
        let name = party.team_name(team);
        c.label(&name, r.x + 70.0, r.y + 16.0, 27.0, 210.0, TEXT);
        let points = points_text(row.points);
        let shade = ink(if leader { GOLD } else { color }, 4.5);
        c.label(&points, r.x + 300.0, r.y + 16.0, 27.0, 200.0, shade);
        draw_team_members(party, team, r, c);
        let values = [
            ("wins", row.rounds_won.to_string()),
            ("jokers", party.sides[team].jokers.to_string()),
        ];
        let line = message("Rounds won: {wins} · Jokers: {jokers}", &values);
        c.label(&line, r.x + 22.0, r.y + 92.0, 18.0, 476.0, TEXT_DIM);
    }
    draw_rounds(party, c);
    if let Some(round) = &scene.round {
        round.table_buttons(c);
    }
    if finished && !leaders.is_empty() && !crate::motion::policy().reduced() {
        let r = c.rect(340.0, 180.0, 0.0, 0.0);
        let size = c.scale * 0.9;
        starlight::star_burst(c.list, r.x, r.y, party.presentation_ms, size, GOLD, 28, 5);
    }
}

/// Give each singer a separate space on large teams. A long name can lose
/// its end, but never the number of rounds or the next singer's name.
fn draw_team_members(party: &Party, team: usize, r: Rect, c: &mut Canvas<'_>) {
    let active = || {
        party.sides[team]
            .members
            .iter()
            .copied()
            .filter(|&p| party.people[p].takes_part())
    };
    let count = active().count();
    for (i, place) in active().enumerate() {
        let area = member_slot(r, count, i);
        let sung = format!(" ({})", party.people[place].sung);
        let font = FontSpec::body(if count > 4 { 16.0 } else { 18.0 } * c.scale);
        let room = area.w * c.scale - c.text.measure(&sung, font, None).0;
        let (name, font) = starlight::fit(c.text, party.name(place), font, room, 0.8);
        c.label(
            &format!("{name}{sung}"),
            area.x,
            area.y,
            font.size / c.scale,
            area.w,
            TEXT_DIM,
        );
    }
}

fn member_slot(r: Rect, count: usize, i: usize) -> Rect {
    let rows = if count > 4 { 2 } else { 1 };
    let columns = count.div_ceil(rows).max(1);
    let pitch = (r.w - 38.0) / columns as f32;
    let top = if rows == 2 { 49.0 } else { 60.0 };
    Rect::new(
        r.x + 22.0 + (i % columns) as f32 * pitch,
        r.y + top + (i / columns) as f32 * 21.0,
        pitch - 6.0,
        20.0,
    )
}

/// All rounds with their mode and who has won them.
fn draw_rounds(party: &Party, c: &mut Canvas<'_>) {
    const ROWS: usize = 16;
    c.label(tr("Rounds"), 640.0, 150.0, 20.0, 560.0, ACCENT);
    let columns = party.rounds.len().div_ceil(ROWS).max(1);
    let w = 560.0 / columns as f32;
    let per_column = party.rounds.len().div_ceil(columns).max(1);
    let pitch = (410.0 / per_column as f32).min(40.0);
    for (i, round) in party.rounds.iter().enumerate() {
        let (column, row) = (i / per_column, i % per_column);
        let (x, y) = (640.0 + column as f32 * w, 182.0 + row as f32 * pitch);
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
        c.label(&format!("{}.", i + 1), x, y, 16.0, 30.0, ink);
        let score_width = round.outcomes.len() as f32 * 24.0;
        c.label(
            tr(round.mode.name()),
            x + 34.0,
            y,
            16.0,
            w - 48.0 - score_width,
            ink,
        );
        for (seat, outcome) in round.seats.iter().zip(&round.outcomes) {
            let color = crate::inks::ink(PLAYER_COLORS[seat.side], 4.5);
            let at = x + w - score_width + 24.0 * seat.side as f32 - 6.0;
            let chip = c.rect(at - 3.0, y - 1.0, 20.0, 23.0);
            c.list.rrect(
                chip.x,
                chip.y,
                chip.w,
                chip.h,
                5.0 * c.scale,
                color.with_alpha(0.15),
            );
            c.label(&outcome.points.to_string(), at + 3.0, y, 16.0, 14.0, color);
        }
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
    fn trigger_captions_follow_the_controller_and_allow_typing_on_player_names() {
        use crate::pad::{set_look, Look};

        set_look(None);
        let mics = tr("Microphones");
        let table = tr("Standings");
        assert_eq!(microphone_button(true), mics);
        assert_eq!(microphone_button(false), format!("M · {mics}"));
        assert_eq!(trigger_button("T", table), format!("T · {table}"));
        for style in [PadStyle::Xbox, PadStyle::PlayStation, PadStyle::Plain] {
            let look = Look {
                style,
                swapped: false,
            };
            set_look(Some(look));
            let left = look.sign(PadSign::LeftTrigger);
            let right = look.sign(PadSign::RightTrigger);
            assert_eq!(microphone_button(true), format!("{left} {mics}"));
            assert_eq!(microphone_button(false), format!("{left} {mics}"));
            assert_eq!(trigger_button("T", table), format!("{right} {table}"));
        }
        set_look(None);
    }

    #[test]
    fn large_group_hints_match_the_actual_draw_for_the_selected_and_maximum_mics() {
        use crate::contest::Groups;
        for people in 17..=32 {
            for mics in 2..=6 {
                let hint = group_counts(people, mics);
                let numbers: Vec<usize> = hint
                    .split(|c: char| !c.is_ascii_digit())
                    .filter_map(|s| s.parse().ok())
                    .collect();
                let mut expected = vec![people, mics, Groups::sizes(people, mics).len()];
                if mics < 6 {
                    expected.extend([6, Groups::sizes(people, 6).len()]);
                }
                assert_eq!(numbers, expected, "{hint}");
            }
        }
    }

    #[test]
    fn phone_pages_wrap_and_only_unassigned_guests_fill_the_roster() {
        let roster = ["Guest 0".into(), "".into(), "Guest 3".into(), " ".into()];
        let guests = PhoneGuests {
            names: (0..9).map(|i| format!("Guest {i}")).collect(),
            page: 0,
        };
        let mut invite = Invitation {
            picture: Some(&[]),
            roster: &roster,
            guests,
            back: false,
        };
        assert_eq!(invite.guests.shown().count(), 4);
        assert_eq!(
            invite.arrivals().collect::<Vec<_>>(),
            ["Guest 1", "Guest 2"]
        );
        invite.guests.page = invite.guests.turn(-1);
        assert_eq!(invite.guests.shown().collect::<Vec<_>>(), ["Guest 8"]);
        invite.guests.names.pop();
        assert_eq!(invite.guests.shown().next(), Some("Guest 4"));
        assert_eq!(invite.guests.turn(1), 0);
        invite.guests.names = vec!["Guest 0".into(), "Guest 3".into()];
        assert!(!invite.can_add());
        assert_eq!(invite.guests.turn(1), 0);
    }

    #[test]
    fn tournament_preview_agrees_with_the_opening_draw_before_names_are_known() {
        use crate::contest::{Bracket, Stage};
        for people in 3..=16 {
            let (stage, duels, byes) = opening(people);
            assert_eq!(2 * duels + byes, people);
            let free = Bracket::byes(people);
            assert_eq!(free.len(), byes);
            assert!(free.iter().all(|&index| index < duels + byes));
            assert_eq!(
                stage,
                match people {
                    3..=4 => Stage::Semifinal,
                    5..=8 => Stage::Quarterfinal,
                    _ => Stage::RoundOf16,
                }
            );
        }
    }

    #[test]
    fn the_options_end_above_their_explanation() {
        use rsing_library::ContestKind;
        for kind in ContestKind::ALL {
            let rows = option_rows(kind, false);
            assert!(rows.iter().all(|(_, r)| r.bottom() < 590.0));
            if kind != ContestKind::Single {
                assert!(
                    rows.iter().all(|(_, r)| r.right() < 822.0),
                    "the panel stays clear"
                );
            }
            for pair in rows.windows(2) {
                assert_eq!(step(&rows, pair[0].0, Direction::Down), pair[1].0);
                assert_eq!(step(&rows, pair[1].0, Direction::Up), pair[0].0);
            }
            let has = |option| rows.iter().any(|(row, _)| *row == option);
            assert_eq!(has(OptionRow::Jokers), kind.jokers().is_some());
            assert_eq!(has(OptionRow::Singers), kind.limits().teams.is_some());
            assert_eq!(has(OptionRow::HiddenModes), kind == ContestKind::TicTacToe);
            assert_eq!(has(OptionRow::Consolation), kind == ContestKind::Tournament);
        }
        assert!(!OptionRow::ThirdPlace.available(3));
        assert!(OptionRow::ThirdPlace.available(4));
        assert!(!OptionRow::Consolation.available(5));
        assert!(OptionRow::Consolation.available(6));
    }

    #[test]
    fn the_setup_warns_only_about_microphones_needed_for_the_chosen_lineup() {
        use rsing_library::ContestKind;
        for kind in [ContestKind::Single, ContestKind::League] {
            let mut lineup = crate::contest::Lineup {
                kind,
                members: vec![1; 3],
                at_once: 2,
            };
            let line = |lineup: &_, found, edit| limit_line(lineup, Some(found), edit);
            assert!(line(&lineup, 2, false).is_empty());
            assert!(line(&lineup, 3, true).is_empty());
            assert_eq!(
                line(&lineup, 2, true),
                tr("To add another singer, connect one more microphone.")
            );
            assert!(line(&lineup, 1, false)
                .starts_with(&numbered("Missing microphones for {n} singers", 2)));
            assert!(limit_line(&lineup, None, true).is_empty());
            lineup.at_once = 3;
            assert!(line(&lineup, 1, true).starts_with(&format!(
                "{}: 2",
                numbered("Missing microphones for {n} singers", 3)
            )));
            assert!(line(&lineup, 3, false).is_empty());
        }
    }

    #[test]
    fn the_focus_moves_over_the_rows() {
        let rows = option_rows(rsing_library::ContestKind::Teams, false);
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
        assert!(party.finished() && party.leaders().is_empty());
        assert_eq!(table_title(&party), "No winner");
        assert_eq!(table_title(&sing([5_000, 8_000])), "Team 2 wins!");
        assert_eq!(table_title(&sing([7_000, 8_000])), "Team 1 & Team 2 win!");
    }

    #[test]
    fn every_singer_on_a_full_team_fits_between_the_name_and_the_wins() {
        let area = Rect::new(80.0, 156.0, 520.0, 132.0);
        for count in ContestKind::Teams.limits().members {
            for i in 0..count {
                let slot = member_slot(area, count, i);
                assert!(slot.w >= 90.0 && slot.right() < area.right());
                assert!(slot.y >= area.y + 49.0 && slot.bottom() < area.y + 92.0);
                for j in 0..i {
                    let before = member_slot(area, count, j);
                    assert!(before.right() <= slot.x || before.bottom() <= slot.y);
                }
            }
        }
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
