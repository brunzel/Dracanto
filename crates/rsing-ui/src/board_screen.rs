//! The tables for Tic Tac Toe and the Tournament. The open field and duel are part of
//! the saved contest. Only the cursor and the view of the bracket belong to this page.

use crate::contest::{Board, Bracket, Game, Stage, Stake};
use crate::i18n::{message, numbered, tr};
use crate::inks::ink;
use crate::menu::Entry;
use crate::navigation::Direction;
use crate::party_screen::{hint, primary, step, turn, Target as PartyTarget};
use crate::pointer::{Action, HitRegion};
use crate::starlight;
use crate::stats::Canvas;
use rsing_render::*;
pub(crate) mod groups;
pub(crate) use groups::{group_preview, group_title};

#[derive(Clone, Copy, Default, Debug, Hash, Eq, PartialEq)]
pub enum Target {
    Field(usize),
    People,
    OtherBracket,
    Leave,
    #[default]
    Continue,
}

fn action(target: Target) -> Action {
    Action::Party(PartyTarget::Board(target))
}

#[derive(Clone, Copy, Default, Debug, Hash, Eq, PartialEq)]
pub struct Focus {
    on: Target,
    consolation: bool,
    /// Escape returns to a round only if the player just came from there.
    pub from_round: bool,
}

impl Focus {
    /// Start on the open duel, or a free field. A duel of the consolation
    /// round brings its bracket to the front.
    pub fn for_game(game: &Game) -> Self {
        let consolation = match game {
            Game::Tournament(b) => b.open_duel().is_some_and(|at| b.duels()[at].consolation),
            _ => false,
        };
        Self {
            on: first(game),
            consolation,
            from_round: false,
        }
    }

    pub fn target(self, game: &Game) -> Target {
        if self.accepts(game, self.on) {
            self.on
        } else {
            first(game)
        }
    }

    /// The board may have changed since the last frame, e.g. after changing people.
    pub fn accepts(self, game: &Game, target: Target) -> bool {
        controls(game, self.from_round)
            .iter()
            .any(|(t, _)| *t == target)
    }

    pub fn select(&mut self, game: &Game, target: Target) -> bool {
        if !self.accepts(game, target) {
            return false;
        }
        self.on = target;
        true
    }

    pub fn step(&mut self, game: &Game, direction: Direction) {
        self.on = step(
            &controls(game, self.from_round),
            self.target(game),
            direction,
        );
    }

    pub fn turn(&mut self, game: &Game, delta: i32) {
        self.on = turn(&controls(game, self.from_round), self.target(game), delta);
    }

    pub fn switch(&mut self) {
        self.consolation = !self.consolation;
        self.on = Target::OtherBracket;
    }
}

fn first(game: &Game) -> Target {
    if !game.core().waits_for().is_empty() {
        return Target::People;
    }
    if let Game::TicTacToe(board) = game {
        if board.chooses() {
            if let Some(at) = board
                .fields()
                .iter()
                .position(|field| field.owner.is_none())
            {
                return Target::Field(at);
            }
        }
    }
    Target::Continue
}

/// All coordinates in this module are in the 1280 × 720 design until drawn.
fn field_rect(size: usize, at: usize) -> Rect {
    let (col, row) = (at % size, at / size);
    let (w, h) = (790.0 / size as f32, 542.0 / size as f32);
    Rect::new(
        80.0 + col as f32 * w,
        128.0 + row as f32 * h,
        w - 10.0,
        h - 10.0,
    )
}

fn controls(game: &Game, from_round: bool) -> Vec<(Target, Rect)> {
    let mut result = Vec::new();
    let mut next = true;
    match game {
        Game::TicTacToe(board) if board.chooses() => {
            next = false;
            if board.waits_for().is_empty() {
                let size = board.options.board.size;
                for (at, field) in board.fields().iter().enumerate() {
                    if field.owner.is_none() {
                        result.push((Target::Field(at), field_rect(size, at)));
                    }
                }
            }
        }
        Game::Tournament(b) if !b.consolation_slots().is_empty() => {
            result.push((Target::OtherBracket, Rect::new(80.0, 608.0, 338.0, 52.0)));
        }
        _ => {}
    }
    if game.finished() {
        result.push((Target::Continue, Rect::new(890.0, 608.0, 310.0, 52.0)));
        return result;
    }
    // Ending a contest is always an explicit choice. Back on the main board
    // saves the game even before the first field or duel has been chosen.
    let go = next && (from_round || game.core().waits_for().is_empty());
    if matches!(game, Game::TicTacToe(_)) {
        let y = if go { 530.0 } else { 577.0 };
        result.push((Target::People, Rect::new(890.0, y, 310.0, 40.0)));
        result.push((Target::Leave, Rect::new(890.0, y + 47.0, 310.0, 40.0)));
        if go {
            result.push((Target::Continue, Rect::new(890.0, 624.0, 310.0, 40.0)));
        }
    } else {
        if result.is_empty() {
            result.push((Target::People, Rect::new(80.0, 608.0, 310.0, 52.0)));
            result.push((Target::Leave, Rect::new(485.0, 608.0, 310.0, 52.0)));
        } else {
            result.push((Target::People, Rect::new(432.0, 608.0, 150.0, 52.0)));
            result.push((Target::Leave, Rect::new(596.0, 608.0, 280.0, 52.0)));
        }
        if go {
            result.push((Target::Continue, Rect::new(890.0, 608.0, 310.0, 52.0)));
        }
    }
    result
}

pub fn draw(game: &Game, focus: &Focus, c: &mut Canvas<'_>) {
    let on = focus.target(game);
    match game {
        Game::TicTacToe(board) => draw_board(board, on, c),
        Game::Tournament(bracket) => draw_bracket(bracket, focus.consolation, c),
        Game::Groups(g) => groups::draw(g, c),
        _ => return,
    }
    for (target, r) in controls(game, focus.from_round) {
        let active = target == on;
        let at = [r.x, r.y, r.w, r.h];
        let button = action(target);
        match target {
            Target::Field(_) => {
                let rect = c.rect(r.x, r.y, r.w, r.h);
                c.hits
                    .push(HitRegion::new(rect, button).rounded(14.0 * c.scale));
                if active {
                    crate::motion::mark_focus(button, rect, 14.0 * c.scale);
                }
            }
            Target::People => c.button(tr("Players"), at, button, active),
            Target::Leave => c.button(tr("Pause or finish"), at, button, active),
            Target::OtherBracket => {
                let label = if focus.consolation {
                    "Tournament"
                } else {
                    "Consolation round"
                };
                c.button(tr(label), at, button, active);
            }
            Target::Continue if game.finished() => c.button(tr("Close"), at, button, active),
            Target::Continue => {
                let label = if focus.from_round
                    || game
                        .core()
                        .current()
                        .is_some_and(|round| round.song().is_some())
                {
                    "Back to round"
                } else if matches!(game, Game::Groups(_)) {
                    "Next round"
                } else {
                    "Next duel"
                };
                let icon = if focus.from_round {
                    "arrow_left"
                } else {
                    "play"
                };
                primary(c, tr(label), icon, r, button, active);
            }
        }
    }
    let keys = if !game.finished() || focus.accepts(game, Target::OtherBracket) {
        crate::contest_screen::navigation_hint(crate::contest_screen::table_back(
            game,
            focus.from_round,
        ))
    } else {
        crate::pad::caption("Enter", tr("Close"))
    };
    hint(c, &keys, None);
}

fn winner(name: &str) -> String {
    message("{name} wins!", &[("name", name.to_string())])
}

fn waiting(game: &crate::contest::Core) -> Option<String> {
    let waiting = game.waits_for();
    let names = waiting
        .iter()
        .map(|&place| game.name(place))
        .collect::<Vec<_>>();
    (!names.is_empty()).then(|| message("Waiting for {names}", &[("names", names.join(", "))]))
}

/// The two colors count captured fields. In a bracket every decided duel
/// advances the same gold bar in the bracket that is currently shown.
fn heading(
    c: &mut Canvas<'_>,
    entry: Entry,
    topic: &str,
    title: &str,
    progress: &str,
    segments: &[Color],
) {
    let s = c.scale;
    let shade = crate::mode_cards::emblem(entry, Rect::new(78.0, 22.0, 84.0, 82.0), c);
    c.label(topic, 174.0, 22.0, 21.0, 686.0, shade);
    starlight::label(
        c.text,
        c.gpu,
        c.list,
        title,
        c.left + 174.0 * s,
        51.0 * s,
        FontSpec::heading(42.0 * s),
        TEXT,
        686.0 * s,
    );
    c.label(progress, 890.0, 38.0, 21.0, 310.0, TEXT);
    let pitch = 313.0 / segments.len().max(1) as f32;
    for (i, &color) in segments.iter().enumerate() {
        let r = c.rect(890.0 + pitch * i as f32, 77.0, pitch - 3.0, 9.0);
        c.list.rrect(r.x, r.y, r.w, r.h, 3.0 * s, color);
    }
}

fn draw_board(board: &Board, on: Target, c: &mut Canvas<'_>) {
    let title = match (board.winner(), board.finished(), board.open_field()) {
        (Some(side), _, _) => winner(&board.team_name(side)),
        (_, true, _) => tr("Final standings").to_owned(),
        (_, _, None) if !board.chooses() => tr("Deciding duel").to_owned(),
        (_, _, Some(at)) => {
            let mode = board.shown_mode(at).map_or("?", |mode| tr(mode.name()));
            format!("{} · {mode}", coordinate(board, at))
        }
        _ => message(
            "{name} picks a field",
            &[("name", board.team_name(board.turn()))],
        ),
    };
    let required = if board.finished() {
        tr("Final standings").into()
    } else {
        numbered("{n} in a row wins.", board.options.board.in_a_row())
    };
    let topic = format!("{}   ·   {required}", tr("Tic Tac Toe"));
    let mut segments = vec![PANEL_BORDER; board.fields().len()];
    let remaining = segments.len() - board.taken(1);
    segments[..board.taken(0)].fill(PLAYER_COLORS[0]);
    segments[remaining..].fill(PLAYER_COLORS[1]);
    heading(
        c,
        Entry::TicTacToe,
        &topic,
        &waiting(board).unwrap_or(title),
        &fields_taken(board),
        &segments,
    );
    let line = board.line();
    let size = board.options.board.size;
    for (at, field) in board.fields().iter().enumerate() {
        let r = field_rect(size, at);
        let r = c.rect(r.x, r.y, r.w, r.h);
        let selected = on == Target::Field(at) || board.open_field() == Some(at);
        let s = c.scale;
        let color = match field.owner {
            Some(side) => PLAYER_COLORS[side],
            None if selected => ACCENT,
            _ => PANEL_BORDER,
        };
        let wins = line.contains(&at);
        let border = if wins { GOLD } else { color };
        let amount = if wins || selected { 0.26 } else { 0.10 };
        if wins || selected {
            c.list
                .glow_rrect(r.x, r.y, r.w, r.h, 14.0 * s, border, 0.42);
        }
        c.list.gradient(
            r.x,
            r.y,
            r.w,
            r.h,
            14.0 * s,
            PANEL.lerp(color, amount),
            PANEL,
            false,
        );
        c.list.rrect_stroke(
            r.x,
            r.y,
            r.w,
            r.h,
            14.0 * s,
            if wins || selected { 3.0 * s } else { s },
            border,
        );
        let tag = if selected || wins || field.owner.is_some() {
            ink(border, 4.5)
        } else {
            TEXT_DIM
        };
        let tile = field_rect(size, at);
        c.label(
            &coordinate(board, at),
            tile.x + 11.0,
            tile.y + 7.0,
            15.0,
            45.0,
            tag,
        );
        let mut label = r;
        if let Some(side) = field.owner {
            mark(c, side, r.centerx(), r.y + r.h * 0.40, r.h * 0.45);
            label.y += r.h * 0.65;
            label.h = r.h * 0.31;
        } else {
            label.y += 14.0 * s;
            label.h -= 14.0 * s;
            if selected {
                let icon = c.rect(tile.right() - 26.0, tile.y + 9.0, 15.0, 15.0);
                draw_icon(c.list, "play", icon, tag);
            }
        }
        let name = board.shown_mode(at).map_or("?", |mode| tr(mode.name()));
        let size = if field.owner.is_some() {
            16.0
        } else if name == "?" {
            34.0
        } else {
            21.0
        };
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            name,
            label,
            FontSpec::body(size * s),
            TEXT,
            None,
        );
    }
    for (side, color) in PLAYER_COLORS.into_iter().take(2).enumerate() {
        let y = 128.0 + side as f32 * 143.0;
        let r = c.rect(890.0, y, 310.0, 129.0);
        starlight::panel(c.list, r, c.scale, color);
        let wins = board.winner() == Some(side);
        if wins || (board.chooses() && side == board.turn()) {
            let edge = if wins { GOLD } else { color };
            c.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 20.0 * c.scale, 2.0 * c.scale, edge);
        }
        mark(
            c,
            side,
            r.x + 29.0 * c.scale,
            r.y + 29.0 * c.scale,
            27.0 * c.scale,
        );
        c.label(
            &board.team_name(side),
            941.0,
            y + 14.0,
            23.0,
            193.0,
            ink(color, 4.5),
        );
        c.label(
            &board.taken(side).to_string(),
            1149.0,
            y + 9.0,
            31.0,
            42.0,
            TEXT,
        );
        let seat = board.current().and_then(|round| round.seats[side].singer);
        let detail = match seat {
            Some(place) => board.name(place).to_owned(),
            None if !board.finished() => tr("Choose who sings").into(),
            None => board.sides[side]
                .members
                .iter()
                .map(|&i| board.name(i))
                .collect::<Vec<_>>()
                .join(", "),
        };
        let icon = c.rect(909.0, y + 57.0, 20.0, 20.0);
        draw_icon(c.list, "mic", icon, TEXT_DIM);
        c.label(&detail, 941.0, y + 50.0, 24.0, 242.0, TEXT);
        if board.winner().is_some() {
            let icon = c.rect(908.0, y + 91.0, 21.0, 21.0);
            let tint = if wins { ink(GOLD, 4.5) } else { TEXT_DIM };
            draw_icon(c.list, if wins { "crown" } else { "star" }, icon, tint);
            let rank = format!("{} {}", tr("Rank"), if wins { 1 } else { 2 });
            c.label(&rank, 941.0, y + 88.0, 20.0, 240.0, tint);
        } else if !board.finished() {
            let icon = c.rect(909.0, y + 92.0, 19.0, 19.0);
            draw_icon(c.list, "dice", icon, ink(GOLD, 3.0));
            let jokers = numbered("Jokers: {n}", board.sides[side].jokers);
            c.label(&jokers, 941.0, y + 88.0, 19.0, 240.0, TEXT_DIM);
        }
    }
    let field = match on {
        Target::Field(at) => Some(at),
        _ => board.open_field(),
    };
    if let Some(at) = field {
        let coord = coordinate(board, at);
        let mode = board.shown_mode(at);
        let (heading, color) = match board.wins_on(at) {
            [true, true] => (format!("{coord} · {}", tr("Deciding duel")), GOLD),
            wins if wins[0] || wins[1] => {
                let side = usize::from(wins[1]);
                (
                    message(
                        "{name} can win on {field}.",
                        &[("name", board.team_name(side)), ("field", coord)],
                    ),
                    PLAYER_COLORS[side],
                )
            }
            _ => (
                format!("{coord} · {}", mode.map_or("?", |m| tr(m.name()))),
                ACCENT,
            ),
        };
        c.label(&heading, 890.0, 418.0, 22.0, 310.0, ink(color, 4.5));
        let rule = mode.map_or(tr("Choose a field to reveal its mode."), |mode| {
            tr(mode.rule())
        });
        let area = c.rect(
            890.0,
            455.0,
            310.0,
            if board.chooses() { 112.0 } else { 72.0 },
        );
        starlight::paragraph(
            c.text,
            c.gpu,
            c.list,
            rule,
            area,
            FontSpec::body(19.0 * c.scale),
            TEXT,
        );
    } else if !line.is_empty() {
        let fields = line
            .iter()
            .map(|&i| coordinate(board, i))
            .collect::<Vec<_>>();
        let icon = c.rect(890.0, 426.0, 24.0, 24.0);
        draw_icon(c.list, "star", icon, GOLD);
        c.label(
            &fields.join(" · "),
            925.0,
            422.0,
            25.0,
            275.0,
            ink(GOLD, 4.5),
        );
    }
}

/// Keep the teams distinct even without color or a font with the right symbols.
pub(crate) fn mark(c: &mut Canvas<'_>, side: usize, x: f32, y: f32, d: f32) {
    let color = ink(PLAYER_COLORS[side], 3.0);
    let stroke = 0.14 * d;
    if side == 0 {
        let a = 0.37 * d;
        c.list.line(x - a, y - a, x + a, y + a, stroke, color);
        c.list.line(x - a, y + a, x + a, y - a, stroke, color);
    } else {
        c.list
            .circle_stroke(x - d / 2.0, y - d / 2.0, d, stroke, color);
    }
}

pub(crate) fn coordinate(board: &Board, at: usize) -> String {
    let size = board.options.board.size;
    let column = char::from(b'A' + (at % size) as u8);
    format!("{column}{}", at / size + 1)
}

fn fields_taken(board: &Board) -> String {
    message(
        "{n} of {total} fields taken",
        &[
            ("n", (board.taken(0) + board.taken(1)).to_string()),
            ("total", board.fields().len().to_string()),
        ],
    )
}

/// During song selection the same coordinates and player colors identify
/// the field or match on the full board.
pub(crate) fn round_badge(game: &Game, c: &mut Canvas<'_>) {
    let s = c.scale;
    let panel = c.rect(880.0, 12.0, 320.0, 94.0);
    starlight::panel(c.list, panel, s, ACCENT);
    match game {
        Game::TicTacToe(board) => {
            let n = board.options.board.size;
            let pitch = 80.0 / n as f32;
            for (at, field) in board.fields().iter().enumerate() {
                let x = 891.0 + pitch * (at % n) as f32;
                let y = 20.0 + pitch * (at / n) as f32;
                let r = c.rect(x, y, pitch - 2.0, pitch - 2.0);
                let current = board.open_field() == Some(at);
                let fill = if current {
                    GOLD
                } else {
                    PANEL.lerp(TEXT, 0.11)
                };
                c.list.rrect(r.x, r.y, r.w, r.h, 3.0 * s, fill);
                if let Some(side) = field.owner {
                    mark(c, side, r.centerx(), r.centery(), r.h * 0.8);
                }
            }
            c.label(&fields_taken(board), 986.0, 20.0, 16.0, 199.0, TEXT_DIM);
            for (side, color) in PLAYER_COLORS.into_iter().take(2).enumerate() {
                let y = 43.0 + 26.0 * side as f32;
                let r = c.rect(986.0, y + 3.0, 16.0, 16.0);
                mark(c, side, r.centerx(), r.centery(), r.h);
                c.label(&board.team_name(side), 1010.0, y, 18.0, 141.0, TEXT);
                c.label(
                    &board.taken(side).to_string(),
                    1160.0,
                    y,
                    18.0,
                    31.0,
                    ink(color, 4.5),
                );
            }
        }
        Game::Tournament(b) => {
            let Some(at) = b.open_duel() else { return };
            let duel = &b.duels()[at];
            let best_of_three = b.songs_to_win(at) > 1;
            let label = if best_of_three {
                tr("Best of three in the final").to_string()
            } else {
                let same = |other: &&crate::contest::Duel| {
                    other.stage == duel.stage && other.consolation == duel.consolation
                };
                let number = b.duels()[..at].iter().filter(same).count() + 1;
                let count = b.duels().iter().filter(same).count();
                for (i, other) in b.duels().iter().filter(same).enumerate() {
                    let x = 1182.0 - 14.0 * (count - i) as f32;
                    let r = c.rect(x, 26.0, 10.0, 8.0);
                    let color = if i + 1 == number {
                        ACCENT
                    } else if other.open() {
                        PANEL_BORDER
                    } else {
                        GOLD
                    };
                    c.list.rrect(r.x, r.y, r.w, r.h, 2.0 * s, color);
                }
                format!("{} {number} / {count}", tr("Duel"))
            };
            c.label(
                &label,
                897.0,
                19.0,
                17.0,
                if best_of_three { 286.0 } else { 164.0 },
                ink(GOLD, 4.5),
            );
            for (seat, place) in duel.sides.into_iter().enumerate() {
                let y = 43.0 + 26.0 * seat as f32;
                let color = ink(PLAYER_COLORS[seat], 4.5);
                let r = c.rect(897.0, y + 5.0, 12.0, 12.0);
                c.list.circle(r.x, r.y, r.w, color);
                let name = place.map_or("–", |place| b.name(place));
                c.label(
                    name,
                    918.0,
                    y,
                    19.0,
                    if best_of_three { 231.0 } else { 264.0 },
                    TEXT,
                );
                if best_of_three {
                    c.label(&duel.wins[seat].to_string(), 1162.0, y, 19.0, 28.0, color);
                }
            }
        }
        _ => {}
    }
}

/// The bracket, saved games, and statistics share the names of the stages.
pub fn stage_title(stage: Stage) -> &'static str {
    tr(match stage {
        Stage::RoundOf16 => "Round of 16",
        Stage::Quarterfinal => "Quarterfinal",
        Stage::Semifinal => "Semifinal",
        Stage::ThirdPlace => "Match for third place",
        Stage::Final => "Final",
    })
}

/// Name above a song. A tournament can return to the same stage in both brackets.
pub fn round_title(game: &Game) -> String {
    if let Game::Groups(groups) = game {
        return groups::current(groups);
    }
    if let Game::TicTacToe(board) = game {
        if let Some(at) = board.open_field() {
            return coordinate(board, at);
        }
        if !board.chooses() && !board.finished() {
            return tr("Deciding duel").into();
        }
    }
    if let Game::Tournament(b) = game {
        if let Some(at) = b.open_duel() {
            let duel = &b.duels()[at];
            return stage_name(duel.stage, duel.consolation);
        }
    }
    tr(game.kind().title()).to_string()
}

pub(crate) fn stage_name(stage: Stage, consolation: bool) -> String {
    let name = stage_title(stage);
    if consolation {
        format!("{} · {name}", tr("Consolation round"))
    } else {
        name.into()
    }
}

/// The consolation round is interleaved with the main bracket in playing order.
/// For the picture its columns are independent, and third place sits under the final.
struct Match {
    index: usize,
    bounds: Rect,
    /// Where the winner sings next, and in which half of that box.
    next: Option<(Rect, usize)>,
}

fn picture(bracket: &Bracket, consolation: bool) -> Vec<Match> {
    let places = if consolation {
        bracket.consolation_slots()
    } else {
        bracket.slots()
    };
    let columns = places.len().checked_ilog2().unwrap_or(0) as usize;
    if columns == 0 {
        return Vec::new();
    }
    let width = (1120.0 + 34.0) / columns as f32;
    let height = (848.0 / places.len() as f32 - 7.0).min(76.0);
    let at = |col: usize, row: usize| {
        let span = 424.0 / (places.len() >> (col + 1)) as f32;
        let y = 154.0 + (row as f32 + 0.5) * span - height / 2.0;
        Rect::new(80.0 + width * col as f32, y, width - 34.0, height)
    };
    let duels = bracket.duels().iter().enumerate();
    let mut row = 0;
    let mut col = 0;
    let mut result = Vec::new();
    for (index, duel) in duels.filter(|(_, duel)| duel.consolation == consolation) {
        if duel.stage == Stage::ThirdPlace {
            let mut bounds = at(columns - 1, 0);
            bounds.y = 578.0 - height;
            result.push(Match {
                index,
                bounds,
                next: None,
            });
        } else {
            let bounds = at(col, row);
            let next = (col + 1 < columns).then(|| (at(col + 1, row / 2), row % 2));
            result.push(Match {
                index,
                bounds,
                next,
            });
            row += 1;
            if row == places.len() >> (col + 1) {
                col += 1;
                row = 0;
            }
        }
    }
    result
}

fn bracket_title(b: &Bracket, consolation: bool) -> String {
    if let Some(wait) = waiting(b) {
        return wait;
    }
    let winner_here = if consolation {
        b.consolation_winner()
    } else {
        b.winner()
    };
    if let Some(place) = winner_here.filter(|_| consolation || !b.ranks().is_empty()) {
        return winner(b.name(place));
    }
    let Some(duel) = b.open_duel().map(|at| &b.duels()[at]) else {
        return tr("Final standings").into();
    };
    let names = duel
        .sides
        .iter()
        .flatten()
        .map(|&place| b.name(place))
        .collect::<Vec<_>>();
    let stage = if duel.consolation == consolation {
        stage_title(duel.stage).into()
    } else {
        stage_name(duel.stage, duel.consolation)
    };
    format!("{stage} · {}", names.join("  –  "))
}

fn draw_bracket(b: &Bracket, consolation: bool, c: &mut Canvas<'_>) {
    let name = if consolation {
        "Consolation round"
    } else {
        "Tournament"
    };
    let duels = b.duels().iter().filter(|d| d.consolation == consolation);
    let mut segments = Vec::new();
    let mut decided = 0;
    for duel in duels {
        segments.push(if duel.open() {
            PANEL_BORDER
        } else {
            decided += 1;
            GOLD
        });
    }
    let progress = message(
        "{n} of {total} duels decided",
        &[
            ("n", decided.to_string()),
            ("total", segments.len().to_string()),
        ],
    );
    heading(
        c,
        Entry::Tournament,
        tr(name),
        &bracket_title(b, consolation),
        &progress,
        &segments,
    );
    let mut previous = None;
    for card in picture(b, consolation) {
        let duel = &b.duels()[card.index];
        let r = card.bounds;
        let open = Some(card.index) == b.open_duel();
        if previous != Some(duel.stage) {
            let y = if duel.stage == Stage::ThirdPlace {
                r.y - 32.0
            } else {
                120.0
            };
            let active_stage = b.open_duel().is_some_and(|at| {
                let current = &b.duels()[at];
                current.stage == duel.stage && current.consolation == consolation
            });
            let tint = if active_stage {
                ink(ACCENT, 4.5)
            } else {
                TEXT_DIM
            };
            let stage = if b.songs_to_win(card.index) > 1 {
                tr("Best of three in the final")
            } else {
                stage_title(duel.stage)
            };
            c.label(stage, r.x, y, 19.0, r.w, tint);
            previous = Some(duel.stage);
        }
        let s = c.scale;
        let rect = c.rect(r.x, r.y, r.w, r.h);
        let radius = 10.0 * s;
        if let Some((next, seat)) = card.next {
            let color = if open {
                ACCENT
            } else if duel.winner.is_some() {
                ink(GOLD, 3.0)
            } else {
                PANEL_BORDER
            };
            let x = rect.right();
            let y = rect.centery();
            let to = c.rect(next.x, next.y, next.w, next.h);
            let bend = (x + to.x) * 0.5;
            let end = to.y + (seat as f32 + 0.5) * to.h / 2.0;
            c.list.line(x, y, bend, y, 2.0 * s, color);
            c.list.line(bend, y, bend, end, 2.0 * s, color);
            c.list.line(bend, end, to.x, end, 2.0 * s, color);
        }
        let (border, fill) = if open {
            c.list
                .glow_rrect(rect.x, rect.y, rect.w, rect.h, radius, ACCENT, 0.32);
            (ACCENT, PANEL.lerp(ACCENT, 0.15))
        } else {
            (PANEL_BORDER, PANEL)
        };
        c.list.rrect(rect.x, rect.y, rect.w, rect.h, radius, fill);
        c.list.rrect_stroke(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            radius,
            if open { 2.0 * s } else { s },
            border,
        );
        let size = (r.h * 0.36).min(21.0);
        let best_of_three = b.songs_to_win(card.index) > 1;
        let scores = b.rounds[..b.completed]
            .iter()
            .rev()
            .find(|round| round.stake == Stake::Duel(card.index))
            .and_then(|round| round.scores());
        for (seat, place) in duel.sides.into_iter().enumerate() {
            let won = place.is_some() && place == duel.winner;
            let y = r.y + r.h * (seat as f32 + 0.5) / 2.0;
            let color = match place {
                Some(place) if !b.people[place].here() => TEXT_DIM,
                Some(_) if won => ink(GOLD, 4.5),
                Some(_) if duel.open() => TEXT,
                _ => TEXT_DIM,
            };
            let player = match place {
                Some(place) => b.name(place),
                None if !duel.open() => tr("Bye"),
                None => "–",
            };
            let badge = c.rect(r.x + 8.0, y - 6.0, 12.0, 12.0);
            if won {
                draw_icon(c.list, "star", badge, ink(GOLD, 3.0));
            } else if open {
                c.list
                    .circle(badge.x, badge.y, badge.w, ink(PLAYER_COLORS[seat], 3.0));
            }
            let top = y - size * 0.6;
            let points = if best_of_three && place.is_some() {
                Some(duel.wins[seat].to_string())
            } else {
                scores
                    .and_then(|scores| scores.get(seat))
                    .map(ToString::to_string)
            };
            let room = r.w - if points.is_some() { 103.0 } else { 36.0 };
            c.label(player, r.x + 26.0, top, size, room, color);
            if let Some(points) = points {
                let label = c.rect(r.right() - 76.0, y - size * 0.6, 70.0, size * 1.2);
                starlight::button_content(
                    c.text,
                    c.gpu,
                    c.list,
                    &points,
                    label,
                    FontSpec::body(size * s),
                    color,
                    None,
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contest::{BoardRules, BracketRules, Options, Start};
    use crate::rules::{Mode, Verdict};
    use rsing_library::stats::Person;
    use rsing_library::ContestKind;

    fn start(kind: ContestKind, count: usize, size: usize) -> Game {
        let options = Options {
            board: BoardRules {
                size,
                hidden_modes: true,
            },
            bracket: BracketRules {
                consolation: true,
                ..Default::default()
            },
            ..Default::default()
        };
        Game::start(Start {
            kind,
            people: (0..count).map(|i| Person::guest(format!("P{i}"))).collect(),
            teams: vec![vec![0], vec![1]],
            at_once: 2,
            rounds: 0,
            options,
            medley_songs: 0,
            seed: 33,
        })
        .unwrap()
    }

    fn result(game: &mut Game, scores: &[i64]) {
        let number = game.core().completed;
        assert!(!game.draw(&[number], 0.0, None));
        game.record(number, Verdict::of_scores(Mode::Duel, scores))
            .unwrap();
    }

    #[test]
    fn board_coordinates_match_the_round_and_hide_every_other_mode() {
        for size in BoardRules::SIZES {
            let mut game = start(ContestKind::TicTacToe, 2, size);
            let Game::TicTacToe(board) = &mut game else {
                unreachable!()
            };
            let coords: std::collections::HashSet<_> =
                (0..size * size).map(|i| coordinate(board, i)).collect();
            assert_eq!(coords.len(), size * size);
            assert_eq!(coordinate(board, 0), "A1");
            assert!(board.choose_field(size + 2));
            assert!(board.shown_mode(0).is_none());
            assert_eq!(board.shown_mode(size + 2), Some(Mode::Duel));
            assert_eq!(round_title(&game), "C2");
        }
    }

    #[test]
    fn only_a_free_field_can_be_chosen_until_the_board_is_won() {
        for size in BoardRules::SIZES {
            let mut game = start(ContestKind::TicTacToe, 2, size);
            let mut focus = Focus::for_game(&game);
            assert_eq!(focus.target(&game), Target::Field(0));
            focus.step(&game, Direction::Right);
            focus.step(&game, Direction::Down);
            assert_eq!(focus.target(&game), Target::Field(size + 1));
            for i in 0..size * size {
                assert!(focus.accepts(&game, Target::Field(i)));
            }
            focus.turn(&game, 1);
            assert_eq!(focus.target(&game), Target::Field(size + 2));
            for i in 0..size.min(4) {
                let Game::TicTacToe(board) = &mut game else {
                    unreachable!()
                };
                assert!(board.choose_field(i));
                let focus = Focus::for_game(&game);
                assert_eq!(focus.target(&game), Target::Continue);
                assert!(!focus.accepts(&game, Target::Field(i)));
                result(&mut game, &[5_001, 5_000]);
                assert!(!focus.accepts(&game, Target::Field(i)));
            }
            assert!(game.finished());
            assert_eq!(controls(&game, false).len(), 1);
            assert_eq!(Focus::for_game(&game).target(&game), Target::Continue);
        }
    }

    #[test]
    fn a_paused_team_can_return_before_it_takes_a_field() {
        let mut game = start(ContestKind::TicTacToe, 2, 4);
        game.pause(0).unwrap();
        let focus = Focus::for_game(&game);
        assert_eq!(focus.target(&game), Target::People);
        assert!(!focus.accepts(&game, Target::Field(0)));
        game.come_back(0).unwrap();
        assert_eq!(Focus::for_game(&game).target(&game), Target::Field(0));
    }

    #[test]
    fn a_board_opened_from_a_round_has_separate_back_and_leave_buttons() {
        for kind in [ContestKind::TicTacToe, ContestKind::Tournament] {
            let board = kind == ContestKind::TicTacToe;
            let mut game = start(kind, if board { 2 } else { 8 }, 3);
            if let Game::TicTacToe(b) = &mut game {
                assert!(b.choose_field(4));
            }
            let mut focus = Focus::for_game(&game);
            assert!(focus.accepts(&game, Target::Leave));
            focus.from_round = true;
            let toward_people = if board {
                Direction::Up
            } else {
                Direction::Left
            };
            for expected in [Target::Continue, Target::Leave, Target::People] {
                assert_eq!(focus.target(&game), expected);
                focus.step(&game, toward_people);
            }
            let rows = controls(&game, true);
            for (i, (_, r)) in rows.iter().enumerate() {
                assert!(r.x >= 80. && r.right() <= 1200. && r.bottom() <= 668.);
                for (_, earlier) in &rows[..i] {
                    assert!(earlier.right() < r.x || earlier.bottom() < r.y);
                }
            }
        }
    }

    #[test]
    fn every_duel_has_a_box_and_opens_on_the_right_bracket() {
        for people in 3..=16 {
            let mut game = start(ContestKind::Tournament, people, 3);
            loop {
                let focus = Focus::for_game(&game);
                let Game::Tournament(b) = &game else {
                    unreachable!()
                };
                assert_eq!(focus.target(&game), Target::Continue);
                assert_eq!(
                    focus.accepts(&game, Target::OtherBracket),
                    !b.consolation_slots().is_empty()
                );
                let mut count = 0;
                for secondary in [false, true] {
                    let cards = picture(b, secondary);
                    count += cards.len();
                    for (i, card) in cards.iter().enumerate() {
                        let r = card.bounds;
                        assert!(
                            r.x >= 80.0
                                && r.y >= 154.0
                                && r.bottom() <= 578.0
                                && r.right() <= 1200.1
                        );
                        let stage = b.duels()[card.index].stage;
                        assert_eq!(b.duels()[card.index].consolation, secondary);
                        assert_eq!(
                            card.next.is_none(),
                            matches!(stage, Stage::ThirdPlace | Stage::Final)
                        );
                        if let Some((next, _)) = card.next {
                            assert!(cards.iter().any(|other| other.bounds == next));
                        }
                        for other in &cards[..i] {
                            let s = other.bounds;
                            assert!(r.x >= s.right() || r.y >= s.bottom() || s.y >= r.bottom());
                        }
                    }
                }
                assert_eq!(count, b.duels().len());
                let Some(at) = b.open_duel() else { break };
                assert_eq!(focus.consolation, b.duels()[at].consolation);
                result(&mut game, &[5_000, 5_001]);
            }
        }
    }
}
