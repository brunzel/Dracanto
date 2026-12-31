//! Shared round controls and the standings of the two kinds of Challenge.
use crate::contest::{Core, Game, Neighbors, Round};
use crate::i18n::{message, numbered, tr};
use crate::inks::ink;
use crate::party_screen::{handicap_label, hint, medley_lines, primary, range, Target};
use crate::pointer::Action;
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::{ContestKind, SongIndexEntry};
use rsing_render::*;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Focus {
    #[default]
    Start,
    Table,
    Kind,
    Shelf,
    Person(usize),
    People,
    Leave,
    Microphones,
    Fewer(usize),
    Joker,
    Neighbor(usize),
    Pay(usize),
    Choose(usize),
}

/// The same destinations are named on screen and in the shortcut reference.
pub fn table_label(game: &Game) -> &'static str {
    match game {
        Game::TicTacToe(_) => "Game board",
        Game::Tournament(_) => "Tournament bracket",
        Game::Groups(_) => "Group tournament",
        _ => "Standings",
    }
}

pub fn table_back(game: &Game, from_round: bool) -> &'static str {
    if game.finished() {
        "Close"
    } else if from_round {
        "Back to round"
    } else {
        "Save and return to Party"
    }
}

pub fn round_back(game: &Game) -> &'static str {
    let core = game.core();
    if core.chooser().is_some() && core.previous_choice().is_some() {
        return "Choose who sings";
    }
    match game {
        Game::TicTacToe(_) | Game::Tournament(_) | Game::Groups(_) => table_label(game),
        _ => "Save and return to Party",
    }
}

pub(crate) fn navigation_hint(back: &'static str) -> String {
    let move_and_select = crate::pad::hint("Arrows / Tab: choose · Enter: select");
    let leave = crate::pad::caption("Esc", tr(back));
    format!("{move_and_select}   ·   {leave}")
}

fn action(focus: Focus) -> Action {
    Action::Party(Target::Action(focus))
}

#[derive(Default)]
pub struct Controls {
    pub focus: Focus,
    /// The singer accepted the filter but can still edit it until the draw.
    pub filter_confirmed: bool,
    /// The table was opened from the current round, before it was sung.
    pub from_round: bool,
    pub neighbors: Neighbors,
    pub no_alternative: bool,
    /// Another song requested, either drawn or a particular neighbor.
    pub payment: Option<Option<usize>>,
}

pub fn payers(core: &Core) -> Vec<usize> {
    core.current()
        .into_iter()
        .flat_map(Round::sides)
        .filter(|&side| core.jokers(Some(side)) > 0)
        .collect()
}

fn chooser(core: &Core) -> Option<usize> {
    let seat = core.chooser()?;
    Some(core.current()?.seats[seat].side)
}

fn side_name(core: &Core, side: usize) -> String {
    if core.kind().limits().teams.is_some() {
        core.team_name(side)
    } else {
        core.name(core.sides[side].members[0]).to_owned()
    }
}

fn candidates(core: &Core) -> Vec<crate::contest::Candidate> {
    chooser(core)
        .map(|side| core.candidates(side))
        .unwrap_or_default()
}

fn seat_rect(count: usize, i: usize) -> Rect {
    let w = 1132.0 / count.max(1) as f32;
    Rect::new(80.0 + i as f32 * w, 118.0, w - 12.0, 134.0)
}

fn neighbor_rect(i: usize) -> Rect {
    Rect::new(if i == 0 { 80.0 } else { 922.0 }, 385.0, 278.0, 108.0)
}

/// Authored coordinates of the cover. The same rectangle is used by the
/// image renderer and for the placeholder when there is no cover.
pub fn cover(i: Option<usize>) -> Rect {
    match i {
        Some(i) => {
            let r = neighbor_rect(i);
            Rect::new(r.x + 14.0, r.y + 17.0, 54.0, 54.0)
        }
        None => Rect::new(396.0, 392.0, 94.0, 94.0),
    }
}

impl Controls {
    pub fn reset(&mut self) {
        self.payment = None;
        self.focus = Focus::Start;
        self.filter_confirmed = false;
    }

    pub fn filtering(&self, game: &Game) -> bool {
        !self.filter_confirmed && matches!(game, Game::Challenge(c) if c.chooses())
    }

    pub fn neighbors(&self) -> [Option<usize>; 2] {
        [self.neighbors.before, self.neighbors.after]
    }

    pub fn targets(&self, game: &Game, table: bool, micro: Option<usize>) -> Vec<(Focus, Rect)> {
        use Focus::*;
        let core = game.core();
        if table {
            let mut rows = vec![(Start, Rect::new(460.0, 618.0, 360.0, 46.0))];
            if !game.finished() {
                rows.push((People, Rect::new(80.0, 618.0, 330.0, 46.0)));
                rows.push((Leave, Rect::new(870.0, 618.0, 330.0, 46.0)));
            }
            return rows;
        }
        let Some(round) = core.current() else {
            return vec![];
        };
        let choose = candidates(core);
        if self.payment.is_some() || !choose.is_empty() {
            let targets: Vec<_> = if self.payment.is_some() {
                payers(core).into_iter().map(Pay).collect()
            } else {
                choose
                    .iter()
                    .map(|candidate| Choose(candidate.place))
                    .collect()
            };
            let cols = targets.len().div_ceil(8).max(1);
            let rows = targets.len().div_ceil(cols).max(1);
            let width = if cols == 1 {
                600.0
            } else {
                1070.0 / cols as f32
            };
            let x = 640.0 - width * cols as f32 / 2.0;
            return targets
                .into_iter()
                .enumerate()
                .map(|(i, f)| {
                    (
                        f,
                        Rect::new(
                            x + (i / rows) as f32 * width + 6.0,
                            240.0 + (i % rows) as f32 * 51.0,
                            width - 12.0,
                            44.0,
                        ),
                    )
                })
                .collect();
        }
        let mut items = Vec::new();
        if let Game::Challenge(c) = game {
            if c.chooses() {
                let two = c.chosen_kind().is_some_and(|kind| kind.shelves.len() > 1);
                items.push((
                    Kind,
                    Rect::new(if two { 80.0 } else { 394.0 }, 295.0, 492.0, 46.0),
                ));
                if two {
                    items.push((Shelf, Rect::new(590.0, 295.0, 610.0, 46.0)));
                }
            }
        }
        for (seat, person) in round.seats.iter().enumerate() {
            if let Some(place) = person.singer {
                items.push((Person(place), seat_rect(round.seats.len(), seat)));
            }
        }
        if round.ready() && !self.no_alternative && !payers(core).is_empty() {
            for (i, song) in self.neighbors().into_iter().enumerate() {
                if let Some(song) = song {
                    items.push((Neighbor(song), neighbor_rect(i)));
                }
            }
            items.push((Joker, Rect::new(80.0, 611.0, 345.0, 52.0)));
        }
        if core.is_challenge() {
            if let Some(n) = micro.map(|n| n.max(2)).filter(|&n| n < round.seats.len()) {
                items.push((Fewer(n), Rect::new(80.0, 533.0, 345.0, 46.0)));
            }
        }
        items.extend([
            (Start, Rect::new(455.0, 611.0, 370.0, 52.0)),
            (Table, Rect::new(855.0, 611.0, 345.0, 52.0)),
            (People, Rect::new(855.0, 533.0, 345.0, 46.0)),
            (Microphones, Rect::new(455.0, 533.0, 370.0, 46.0)),
        ]);
        items
    }

    pub fn selected(&self, game: &Game, targets: &[(Focus, Rect)]) -> Focus {
        if targets.iter().any(|(f, _)| *f == self.focus) {
            return self.focus;
        }
        let candidates = candidates(game.core());
        let next = candidates
            .iter()
            .filter(|p| p.may_sing())
            .min_by_key(|p| p.sung);
        if self.payment.is_none() {
            if let Some(p) = next {
                return Focus::Choose(p.place);
            }
            return Focus::Start;
        }
        targets.first().map_or(Focus::Start, |item| item.0)
    }
}

fn center(c: &mut Canvas<'_>, value: &str, r: Rect, size: f32, color: Color) {
    let r = c.rect(r.x, r.y, r.w, r.h);
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        value,
        r,
        FontSpec::body(size * c.scale),
        color,
        None,
    );
}

/// Recent input at one microphone, in the same order as the seats on screen.
#[derive(Clone, Default)]
pub struct MicSignal {
    pub note: Option<String>,
    pub level: f32,
    pub sung: Vec<Vec<(f32, f32)>>,
}

pub struct Scene<'a> {
    pub game: &'a Game,
    pub controls: &'a Controls,
    pub library: &'a [SongIndexEntry],
    pub microphones: Option<usize>,
    pub mic_labels: &'a [(String, bool)],
    pub mic_signals: &'a [MicSignal],
    pub notice: Option<&'a str>,
    pub duration: Option<f64>,
    /// The lyrics and current audio clock of the same preview.
    pub words: Option<(&'a rsing_library::timed_lyrics::TimedLyrics, f64)>,
}

impl Scene<'_> {
    /// Returning from a look at the scores does not draw a new song.
    fn table_button(&self) -> (&'static str, &'static str) {
        if self.game.finished() {
            ("Done", "check")
        } else if self.controls.from_round {
            ("Back to round", "arrow_left")
        } else {
            ("Next round", "arrow_right")
        }
    }

    pub(crate) fn table_buttons(&self, c: &mut Canvas<'_>) {
        let items = self.controls.targets(self.game, true, self.microphones);
        let on = self.controls.selected(self.game, &items);
        for (focus, r) in items {
            let at = [r.x, r.y, r.w, r.h];
            match focus {
                Focus::Start => {
                    let (label, icon) = self.table_button();
                    primary(c, tr(label), icon, r, action(focus), on == focus);
                }
                Focus::People => c.button(tr("Players"), at, action(focus), on == focus),
                Focus::Leave => c.button(tr("Pause or finish"), at, action(focus), on == focus),
                _ => unreachable!("not a standings control"),
            }
        }
        hint(
            c,
            &navigation_hint(table_back(self.game, self.controls.from_round)),
            self.notice,
        );
    }

    pub fn draw(&self, table: bool, c: &mut Canvas<'_>) {
        let core = self.game.core();
        if table {
            self.standings(c);
            return self.table_buttons(c);
        }
        let items = self.controls.targets(self.game, false, self.microphones);
        let on = self.controls.selected(self.game, &items);
        let dialog = self.controls.payment.is_some() || chooser(core).is_some();
        if let Some(round) = core.current() {
            if dialog {
                let caption = if self.controls.payment.is_some() {
                    tr("Who uses a joker?").into()
                } else {
                    message(
                        "Who sings for {name}?",
                        &[("name", core.team_name(chooser(core).unwrap_or_default()))],
                    )
                };
                crate::party_screen::head(c, self.game.kind().title(), &caption);
                let songs: Vec<_> = round
                    .songs
                    .drawn
                    .iter()
                    .filter_map(|&i| self.library.get(i))
                    .map(|s| s.title.as_str())
                    .collect();
                let subject = match self.controls.payment {
                    Some(Some(index)) => self.library.get(index).map_or_else(String::new, |song| {
                        format!("{} · {}", song.title, song.artist)
                    }),
                    Some(None) => tr("Another song · 1 joker").into(),
                    None => songs.join(" · "),
                };
                center(
                    c,
                    &subject,
                    Rect::new(100.0, 140.0, 1080.0, 53.0),
                    28.0,
                    TEXT,
                );
            } else {
                self.round(c, round, on);
            }
        }
        for (focus, r) in items {
            let active = focus == on;
            let act = action(focus);
            let at = [r.x, r.y, r.w, r.h];
            let label = match focus {
                Focus::Start => {
                    let warning = self.mic_labels.iter().any(|(_, ready)| !*ready);
                    let label = if !core.waits_for().is_empty() {
                        "Players"
                    } else if self.controls.filtering(self.game) {
                        "Confirm filter"
                    } else if !core.ready() {
                        "Draw song"
                    } else if warning {
                        "Start anyway"
                    } else {
                        "Let's sing!"
                    };
                    primary(c, tr(label), "play", r, act, active);
                    continue;
                }
                Focus::Table => {
                    crate::party_screen::trigger_button("T", tr(table_label(self.game)))
                }
                Focus::People => tr("Players").to_owned(),
                Focus::Microphones => crate::party_screen::microphone_button(false),
                Focus::Fewer(n) => numbered("Go on with {n} singers", n),
                Focus::Joker => crate::pad::caption("R", tr("Another song · 1 joker")),
                Focus::Pay(side) => format!(
                    "{} · {}",
                    side_name(core, side),
                    numbered("Jokers: {n}", core.jokers(Some(side)))
                ),
                Focus::Choose(place) => {
                    let Some(person) = candidates(core).into_iter().find(|p| p.place == place)
                    else {
                        continue;
                    };
                    let count = match &person.goal {
                        None => format!("{}×", person.sung),
                        Some(goal) => format!("{} / {}", person.sung, range(goal)),
                    };
                    let value = format!("{} · {count}", core.name(place));
                    if !person.may_sing() {
                        c.button("", at, act, active);
                        let icon = c.rect(r.x + 13.0, r.y + 12.0, 20.0, 20.0);
                        draw_icon(c.list, "lock", icon, TEXT_MUTED);
                        center(
                            c,
                            &value,
                            Rect::new(r.x + 35.0, r.y, r.w - 50.0, r.h),
                            18.0,
                            TEXT_MUTED,
                        );
                        continue;
                    }
                    value
                }
                Focus::Kind | Focus::Shelf => {
                    let Some(kind) = core.chosen_kind() else {
                        continue;
                    };
                    let field = if focus == Focus::Kind {
                        crate::challenge::RoundFocus::Kind
                    } else {
                        crate::challenge::RoundFocus::Value
                    };
                    let label = if focus == Focus::Kind {
                        tr(kind.by.label())
                    } else {
                        core.shelf()
                            .map(|s| s.name.as_str())
                            .filter(|n| !n.is_empty())
                            .unwrap_or(tr("Unknown"))
                    };
                    let change = |d| Action::ChallengeChoice(field, d);
                    c.stepper(label, at, [change(-1), act, change(1)], active, false);
                    continue;
                }
                Focus::Neighbor(_) | Focus::Person(_) | Focus::Leave => continue,
            };
            c.button(&label, at, act, active);
        }
        let mut keys = navigation_hint(if self.controls.payment.is_some() {
            "Cancel"
        } else {
            round_back(self.game)
        });
        if !dialog {
            keys.push_str("   ·   ");
            keys.push_str(&crate::pad::hint("F10: connect phones"));
        }
        hint(c, &keys, self.notice);
    }

    fn round(&self, c: &mut Canvas<'_>, round: &Round, on: Focus) {
        let core = self.game.core();
        let title = if matches!(
            core.kind(),
            ContestKind::TicTacToe | ContestKind::Tournament
        ) {
            crate::board_screen::round_title(self.game)
        } else {
            message(
                "Round {n} of {total}",
                &[
                    ("n", (core.completed + 1).to_string()),
                    ("total", core.rounds.len().to_string()),
                ],
            )
        };
        let picker = core.song_picker();
        let entry = crate::mode_cards::contest_entry(core.kind());
        let shade = crate::mode_cards::emblem(entry, Rect::new(78.0, 15.0, 84.0, 82.0), c);
        let width = match self.game {
            Game::Challenge(_) if picker.is_some() => 568.0,
            Game::Challenge(_) => 1026.0,
            _ => 690.0,
        };
        let mode = if matches!(self.game, Game::Groups(_)) {
            tr("Group tournament").to_string()
        } else if core.is_challenge() {
            format!("{} · {}", tr("Challenge"), tr(core.kind().title()))
        } else {
            tr(core.kind().title()).to_string()
        };
        c.label(&mode, 174.0, 8.0, 19.0, width, shade);
        let heading =
            if matches!(self.game, Game::Groups(_)) && round.mode == crate::rules::Mode::Duel {
                title
            } else {
                format!("{title} · {}", tr(round.mode.name()))
            };
        c.label(&heading, 174.0, 32.0, 32.0, width, TEXT);
        let rule = c.rect(174.0, 73.0, width, 42.0);
        starlight::paragraph(
            c.text,
            c.gpu,
            c.list,
            tr(round.mode.rule()),
            rule,
            FontSpec::body(17.0 * c.scale),
            ink(GOLD, 4.5),
        );
        match self.game {
            Game::TicTacToe(_) | Game::Tournament(_) => {
                crate::board_screen::round_badge(self.game, c)
            }
            Game::Groups(groups) => crate::board_screen::groups::badge(groups, c),
            Game::Teams(party) => {
                let score = party.standings();
                let w = 320.0 / score.len().max(1) as f32;
                let top = c.rect(880.0, 12.0, 320.0, 94.0);
                starlight::panel(c.list, top, c.scale, INFO);
                for (i, row) in score.iter().enumerate() {
                    let x = 880.0 + i as f32 * w;
                    let shade = ink(PLAYER_COLORS[i], 4.5);
                    center(
                        c,
                        &party.team_name(i),
                        Rect::new(x + 6.0, 18.0, w - 12.0, 26.0),
                        16.0,
                        shade,
                    );
                    center(
                        c,
                        &row.points.to_string(),
                        Rect::new(x, 41.0, w, 38.0),
                        28.0,
                        TEXT,
                    );
                }
                center(
                    c,
                    tr("Points"),
                    Rect::new(890.0, 79.0, 300.0, 20.0),
                    14.0,
                    TEXT_DIM,
                );
            }
            Game::Challenge(_) => {}
        }
        if let Some(side) = picker {
            let r = c.rect(756.0, 18.0, 444.0, 90.0);
            let tint = ink(PLAYER_COLORS[0], 4.5);
            c.list.rrect(r.x, r.y, r.w, r.h, 15.0 * c.scale, SURFACE);
            c.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 15.0 * c.scale, 1.5 * c.scale, tint);
            let icon = c.rect(776.0, 46.0, 33.0, 33.0);
            draw_icon(c.list, "dice", icon, tint);
            let picking = if self.controls.filtering(self.game) {
                "{name} picks the filter"
            } else {
                "{name} picks the song"
            };
            let who = message(picking, &[("name", side_name(core, side))]);
            c.label(&who, 827.0, 30.0, 23.0, 355.0, TEXT);
            c.label(
                &numbered("Jokers: {n}", core.jokers(Some(side))),
                827.0,
                65.0,
                20.0,
                355.0,
                ink(GOLD, 4.5),
            );
        }
        let entrants = core.entrants();
        for (seat, person) in round.seats.iter().enumerate() {
            let r = seat_rect(round.seats.len(), seat);
            let color = PLAYER_COLORS[seat];
            if let Some(place) = person.singer {
                c.button(
                    "",
                    [r.x, r.y, r.w, r.h],
                    action(Focus::Person(place)),
                    on == Focus::Person(place),
                );
            }
            let turns;
            let name = if round.mode == crate::rules::Mode::TeamSinging {
                let count = entrants[seat].members;
                turns = (0..count)
                    .filter_map(|turn| core.member_at(seat, turn))
                    .map(|place| core.name(place))
                    .collect::<Vec<_>>()
                    .join(" · ");
                &turns
            } else {
                core.singer_name(core.completed, seat)
            };
            let who = if core.kind().limits().teams.is_some() {
                side_name(core, person.side)
            } else {
                numbered("Microphone {n}", seat + 1)
            };
            let mut above = if core.is_challenge() {
                who
            } else {
                format!("{who} · {}", numbered("Jokers: {n}", entrants[seat].jokers))
            };
            if let Some(person) = entrants.get(seat).filter(|p| p.handicap < 1.0) {
                above = format!("{above} · {}", handicap_label(person.handicap));
            }
            c.label(
                &above,
                r.x + 12.0,
                r.y + 5.0,
                16.0,
                r.w - 22.0,
                ink(color, 4.5),
            );
            c.label(name, r.x + 12.0, r.y + 26.0, 23.0, r.w - 22.0, TEXT);
            let (mic, ready) = self
                .mic_labels
                .get(seat)
                .map_or(("", true), |(name, ready)| (name.as_str(), *ready));
            let icon = c.rect(r.x + 12.0, r.y + 60.0, 17.0, 17.0);
            draw_icon(c.list, "mic", icon, color);
            c.label(
                mic,
                r.x + 36.0,
                r.y + 58.0,
                16.0,
                r.w - 47.0,
                if ready { TEXT_DIM } else { DANGER },
            );
            if ready {
                let signal = self.mic_signals.get(seat);
                // Keep the length of the trace fixed even while the voice is quiet.
                let note = signal.and_then(|mic| mic.note.as_deref());
                let field = c.rect(r.x + 8.0, r.y + 83.0, r.w - 70.0, 43.0);
                center(
                    c,
                    note.unwrap_or("–"),
                    Rect::new(r.right() - 62.0, r.y + 83.0, 54.0, 43.0),
                    21.0,
                    if note.is_some() {
                        ink(color, 4.5)
                    } else {
                        TEXT_DIM
                    },
                );
                c.list
                    .rrect(field.x, field.y, field.w, field.h, 7.0 * c.scale, SURFACE);
                crate::mic_test::draw_signal(
                    c.list,
                    field,
                    c.scale,
                    ink(color, 3.0),
                    signal.map_or(0.0, |mic| mic.level),
                    signal.map_or(&[][..], |mic| &mic.sung),
                );
            }
        }
        let waits = core.waits_for();
        let next = if waits.is_empty() {
            let names: Vec<_> = self
                .game
                .next_singers()
                .into_iter()
                .map(|place| core.name(place))
                .collect();
            if names.is_empty() {
                String::new()
            } else {
                format!(
                    "{}   {}",
                    tr(if matches!(self.game, Game::Tournament(_)) {
                        "Next duel"
                    } else {
                        "Next round"
                    }),
                    names.join(" · ")
                )
            }
        } else {
            let names: Vec<_> = waits.into_iter().map(|place| core.name(place)).collect();
            message("Waiting for {names}", &[("names", names.join(", "))])
        };
        center(
            c,
            &next,
            Rect::new(80.0, 254.0, 1120.0, 36.0),
            19.0,
            ACCENT2,
        );
        if !matches!(self.game,Game::Challenge(game) if game.chooses()) {
            let filter = core
                .shelf()
                .zip(core.chosen_kind())
                .filter(|_| core.choices.len() > 1);
            let from = match filter {
                Some((shelf, kind)) if kind.by != crate::contest::ChooseBy::All => {
                    let name = if shelf.name.is_empty() {
                        tr("Unknown")
                    } else {
                        &shelf.name
                    };
                    format!("{} · {name}", tr(kind.by.label()))
                }
                _ => crate::party_screen::source_name(&core.options.source),
            };
            let rect = c.rect(80.0, 295.0, 1120.0, 42.0);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                &from,
                rect,
                FontSpec::body(21.0 * c.scale),
                TEXT_DIM,
                filter.map(|_| "lock"),
            );
        }
        let songs: Vec<_> = round
            .songs
            .drawn
            .iter()
            .filter_map(|&i| self.library.get(i))
            .collect();
        if songs.is_empty() {
            let prompt = if self.controls.filtering(self.game) {
                "Choose a category and filter"
            } else if matches!(self.game,Game::Challenge(game) if game.chooses()) {
                "Choose a song"
            } else {
                "Draw a song to start."
            };
            let adjusting = matches!(on, Focus::Kind | Focus::Shelf);
            center(
                c,
                tr(prompt),
                Rect::new(80.0, if adjusting { 348.0 } else { 370.0 }, 1120.0, 115.0),
                32.0,
                TEXT,
            );
            if adjusting {
                let mut hints = vec![crate::pad::caption("←/→", tr("Change the value"))];
                if core
                    .chosen_kind()
                    .is_some_and(|kind| kind.shelves.len() > 1)
                {
                    let (key, label) = if on == Focus::Kind {
                        ("↓", "Filters")
                    } else {
                        ("↑", "Category")
                    };
                    hints.push(crate::pad::caption(key, tr(label)));
                }
                hints.push(crate::pad::caption("Enter", tr("Confirm filter")));
                center(
                    c,
                    &hints.join("      "),
                    Rect::new(80.0, 435.0, 1120.0, 40.0),
                    19.0,
                    TEXT_DIM,
                );
            }
        } else if round.mode.medley().is_some() {
            let lines = medley_lines(round.mode, &songs, round.ready());
            let pitch = (168.0 / lines.len().max(1) as f32).min(42.0);
            let area = c.rect(80.0, 350.0, 1120.0, 172.0);
            starlight::panel(c.list, area, c.scale, ACCENT2);
            for (i, title) in lines.iter().enumerate() {
                let active = i == songs.len() && !round.ready();
                let color = if active {
                    ACCENT2
                } else if i < songs.len() {
                    TEXT
                } else {
                    TEXT_DIM
                };
                let y = 353.0 + i as f32 * pitch;
                let icon = c.rect(100.0, y + 7.0, 18.0, 18.0);
                draw_icon(
                    c.list,
                    if i < songs.len() { "disc" } else { "dice" },
                    icon,
                    color,
                );
                c.label(title, 133.0, y + 3.0, 19.0, 1045.0, color);
            }
        } else {
            let song = songs[0];
            let panel = c.rect(377.0, 367.0, 526.0, 143.0);
            starlight::panel(c.list, panel, c.scale, ACCENT);
            let r = cover(None);
            let icon = c.rect(r.x, r.y, r.w, r.h);
            draw_icon(c.list, "disc", icon, ACCENT2);
            c.label(&song.title, 511.0, 382.0, 26.0, 370.0, TEXT);
            let mut artist = song.artist.clone();
            if let Some(ms) = self.duration {
                let seconds = (ms / 1000.0) as usize;
                artist = format!("{}:{:02} · {artist}", seconds / 60, seconds % 60);
            }
            c.label(&artist, 511.0, 421.0, 19.0, 370.0, TEXT_DIM);
            if let Some((words, position)) = self.words {
                if let Some((line, prefix, _, fraction)) = words.smooth_window(position) {
                    let area = c.rect(511.0, 459.0, 370.0, 28.0);
                    c.text.draw_centered_clipped(
                        &c.gpu.device,
                        &c.gpu.queue,
                        c.list,
                        area.y,
                        line,
                        prefix.chars().count() as f32 + fraction,
                        FontSpec::body(19.0 * c.scale),
                        ink(ACCENT2, 4.5),
                        (area.x, area.right()),
                    );
                }
            }
            let available = !payers(core).is_empty();
            for (i, song) in self.controls.neighbors().into_iter().enumerate() {
                let Some((index, song)) =
                    song.and_then(|index| Some((index, self.library.get(index)?)))
                else {
                    continue;
                };
                let r = neighbor_rect(i);
                let target = Focus::Neighbor(index);
                if available {
                    c.button("", [r.x, r.y, r.w, r.h], action(target), on == target);
                }
                let color = if available { TEXT } else { TEXT_MUTED };
                let icon = c.rect(r.x + 14.0, r.y + 17.0, 54.0, 54.0);
                draw_icon(c.list, "disc", icon, color);
                c.label(&song.title, r.x + 81.0, r.y + 13.0, 18.0, r.w - 95.0, color);
                c.label(
                    &song.artist,
                    r.x + 81.0,
                    r.y + 40.0,
                    15.0,
                    r.w - 95.0,
                    TEXT_DIM,
                );
                let arrow = c.rect(r.x + 81.0, r.y + 74.0, 17.0, 17.0);
                draw_icon(
                    c.list,
                    if i == 0 { "arrow_left" } else { "arrow_right" },
                    arrow,
                    color,
                );
                c.label(
                    tr("1 joker"),
                    r.x + 107.0,
                    r.y + 72.0,
                    16.0,
                    r.w - 120.0,
                    color,
                );
            }
        }
    }

    fn standings(&self, c: &mut Canvas<'_>) {
        let core = self.game.core();
        let title = if core.finished() {
            tr("Final standings")
        } else {
            tr("Standings")
        };
        let heading = if core.end == Some(rsing_library::saved_contests::SavedEnd::Early) {
            message(
                "Final standings after {n} of {total} rounds",
                &[
                    ("n", core.completed.to_string()),
                    ("total", core.rounds.len().to_string()),
                ],
            )
        } else {
            format!("{title} · {} / {}", core.completed, core.rounds.len())
        };
        let tint = crate::mode_cards::emblem(
            crate::menu::Entry::Challenge,
            Rect::new(78.0, 8.0, 86.0, 72.0),
            c,
        );
        let mode = format!("{} · {}", tr("Challenge"), tr(core.kind().title()));
        c.label(&mode, 175.0, 7.0, 17.0, 555.0, tint);
        let space = if core.end == Some(rsing_library::saved_contests::SavedEnd::Early) {
            1025.0
        } else {
            550.0
        };
        c.label(&heading, 175.0, 28.0, 32.0, space, TEXT);
        let bar = c.rect(80.0, 76.0, 1120.0, 4.0);
        c.list
            .rrect(bar.x, bar.y, bar.w, bar.h, bar.h / 2.0, SURFACE_SOFT);
        if core.completed > 0 {
            c.list.rrect(
                bar.x,
                bar.y,
                bar.w * core.progress(),
                bar.h,
                bar.h / 2.0,
                tint,
            );
        }
        if !core.finished() {
            let names: Vec<_> = self
                .game
                .singers()
                .into_iter()
                .map(|place| core.name(place))
                .collect();
            let next = if names.is_empty() || core.kind() == ContestKind::League {
                core.current()
                    .into_iter()
                    .flat_map(Round::sides)
                    .map(|side| side_name(core, side))
                    .collect::<Vec<_>>()
                    .join(" · ")
            } else {
                names.join(" · ")
            };
            c.label(
                &format!(
                    "{}   {next}",
                    message(
                        "Round {n} of {total}",
                        &[
                            ("n", (core.completed + 1).to_string()),
                            ("total", core.rounds.len().to_string()),
                        ]
                    )
                ),
                80.0,
                88.0,
                23.0,
                1120.0,
                ACCENT2,
            );
        }
        if let Some(last) = core
            .completed
            .checked_sub(1)
            .and_then(|i| core.rounds.get(i))
        {
            let winners = last.winners();
            let scores = last.scores().unwrap_or_default();
            if last.mode != crate::rules::Mode::Duel
                && core.end != Some(rsing_library::saved_contests::SavedEnd::Early)
            {
                let summary = crate::challenge_screen::round_line(
                    last.mode,
                    last.verdict.as_ref(),
                    !winners.contains(&true),
                );
                c.label(&summary, 737.0, 34.0, 16.0, 463.0, TEXT_DIM);
            }
            for (i, &score) in scores.iter().enumerate() {
                let width = 1120.0 / scores.len() as f32;
                let label = format!(
                    "{} · {}",
                    core.singer_name(core.completed - 1, i),
                    starlight::score_label(score)
                );
                c.label(
                    &label,
                    80.0 + i as f32 * width,
                    127.0,
                    18.0,
                    width - 10.0,
                    if winners[i] { ink(GOLD, 4.5) } else { TEXT },
                );
            }
        }
        let standings = core.standings();
        let ranks = core.ranks();
        let leaders = self.game.leaders();
        let columns = standings.len().div_ceil(12).max(1);
        let rows = standings.len().div_ceil(columns).max(1);
        let pitch = (365.0 / rows as f32).min(60.0);
        let width = 1136.0 / columns as f32;
        let fields = [
            (0.01, "Rank", 0.08),
            (0.1, "Player", 0.30),
            (0.41, "Played", 0.10),
            (0.52, "W / D / L", 0.18),
            (0.71, "Difference", 0.15),
            (0.86, "Points", 0.13),
        ];
        for col in 0..columns {
            for (at, label, w) in fields {
                let key = if label == "Player" && core.kind() == ContestKind::League {
                    "Teams"
                } else {
                    label
                };
                c.label(
                    tr(key),
                    80.0 + (col as f32 + at) * width,
                    165.0,
                    15.0,
                    width * w - 4.0,
                    TEXT_DIM,
                );
            }
        }
        for (i, side) in core.order().into_iter().enumerate() {
            let x = 80.0 + (i / rows) as f32 * width;
            let y = 192.0 + (i % rows) as f32 * pitch;
            let row = &standings[side];
            let leader = leaders.contains(&side);
            let r = c.rect(x, y, width - 14.0, pitch - 3.0);
            c.list.rrect(
                r.x,
                r.y,
                r.w,
                r.h,
                8.0 * c.scale,
                if leader {
                    PANEL.lerp(GOLD, 0.14)
                } else {
                    PANEL
                },
            );
            let color = if !core.active(side) {
                TEXT_MUTED
            } else if leader {
                ink(GOLD, 4.5)
            } else {
                TEXT
            };
            let values = [
                ranks[side].to_string(),
                side_name(core, side),
                row.played.to_string(),
                format!("{} / {} / {}", row.wins, row.draws, row.losses),
                format!("{:+}", row.difference),
                row.points.to_string(),
            ];
            for ((at, _, w), value) in fields.into_iter().zip(values) {
                c.label(
                    &value,
                    x + at * width,
                    y + pitch * 0.5 - 12.0,
                    if columns == 1 { 19.0 } else { 16.0 },
                    width * w - 8.0,
                    color,
                );
            }
        }
        let rules = format!(
            "{} · {}",
            tr("Win: 2 points · Draw: 1 · Tie-break: score difference"),
            tr("A difference below 50 points is a draw.")
        );
        center(
            c,
            &rules,
            Rect::new(80.0, 564.0, 1120.0, 35.0),
            16.0,
            TEXT_DIM,
        );
    }
}
