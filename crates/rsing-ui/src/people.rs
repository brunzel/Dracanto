//! Between rounds. The same controls serve the mouse, arrow keys and gamepad.
use crate::contest::{Exchange, Game};
use crate::i18n::{message, tr};
use crate::pointer::Action;
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::{stats::Person, ContestKind};
use rsing_render::{FontSpec, Rect, ACCENT, GOLD, PANEL, TEXT, TEXT_DIM};

const PAGE: usize = 24;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum Target {
    #[default]
    Go,
    More(i32),
    Name(usize),
    Count(i32),
    Here,
    Pause,
    Out,
    Replace,
    Join,
    Team(usize),
    Profiles,
    Accept,
    Back,
    Repeat,
    CountRound,
}

#[derive(Default)]
pub enum View {
    #[default]
    People,
    Person(usize),
    Teams,
    Name,
    Exchange(Person),
    Silence(String),
}

/// A singer on the round page opens just their card. Only the Players
/// buttons (and resuming a saved game) go through the full list.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum Origin {
    #[default]
    Round,
    Card,
    Table,
}

#[derive(Default)]
pub struct People {
    pub origin: Origin,
    pub view: View,
    pub focus: Target,
    pub page: usize,
    pub place: Option<usize>,
    pub team: Option<usize>,
    pub typed: String,
    pub problem: Option<&'static str>,
}

impl People {
    pub fn show(&mut self, view: View, focus: Target) {
        self.view = view;
        self.focus = focus;
        self.problem = None;
    }

    pub fn show_person(&mut self, game: &Game, place: usize) {
        self.show(View::Person(place), Target::Back);
        if let Some((action, _)) = self.controls(game).first() {
            self.focus = *action;
        }
    }

    /// Go up one level, with the control that opened it selected. False
    /// means that the contest itself is the previous screen.
    pub fn back(&mut self) -> bool {
        use Target::*;
        match self.view {
            View::Exchange(_) => self.show(View::Name, Accept),
            View::Name => {
                if let Some(place) = self.place {
                    self.show(View::Person(place), Replace);
                } else if let Some(team) = self.team {
                    self.show(View::Teams, Team(team));
                } else {
                    self.show(View::People, Join);
                }
            }
            View::Teams => self.show(View::People, Join),
            View::Person(place) if self.origin != Origin::Card => {
                self.show(View::People, Name(place));
            }
            _ => return false,
        }
        true
    }

    pub fn back_label(&self, game: &Game) -> &'static str {
        match self.view {
            View::Person(_) if self.origin == Origin::Card => "Back to round",
            View::Person(_) | View::Teams => "Players",
            View::People if self.origin == Origin::Table => match game {
                Game::TicTacToe(_) => "Game board",
                Game::Tournament(_) => "Tournament bracket",
                Game::Groups(_) => "Group tournament",
                _ => "Standings",
            },
            View::People => "Back to round",
            _ => "Back",
        }
    }

    pub fn controls(&self, game: &Game) -> Vec<(Target, Rect)> {
        use Target::*;
        let core = game.core();
        let mut controls = Vec::new();
        let mut button = |target, x, y, w, h| controls.push((target, Rect::new(x, y, w, h)));
        match self.view {
            View::People => {
                for i in 0..PAGE.min(core.people.len().saturating_sub(self.page * PAGE)) {
                    button(
                        Name(i + self.page * PAGE),
                        80. + 380. * (i / 8) as f32,
                        135. + 50. * (i % 8) as f32,
                        360.,
                        43.,
                    );
                }
                if core.people.len() > PAGE {
                    button(More(-1), 1020., 55., 70., 44.);
                    button(More(1), 1105., 55., 70., 44.);
                }
                if game.kind() != ContestKind::Tournament {
                    button(Join, 80., 606., 300., 52.);
                }
                if game.core().is_challenge() {
                    button(Count(-1), 614., 606., 56., 52.);
                    button(Count(1), 734., 606., 56., 52.);
                }
                button(Go, 900., 606., 300., 52.);
            }
            View::Person(place) => {
                let member = &core.people[place];
                let mut y = 198.;
                let mut row = |action| {
                    button(action, 320., y, 640., 55.);
                    y += 69.;
                };
                if member.takes_part() {
                    row(if member.here() { Pause } else { Here });
                    row(Replace);
                    row(Out);
                } else if game.kind() != ContestKind::Tournament {
                    row(Here);
                }
                row(Back);
            }
            View::Teams => {
                for i in 0..core.sides.len() {
                    button(
                        Team(i),
                        190. + 460. * (i / 4) as f32,
                        185. + 75. * (i % 4) as f32,
                        440.,
                        58.,
                    );
                }
                button(Back, 430., 545., 420., 52.);
            }
            View::Name => {
                button(Accept, 250., 316., 780., 66.);
                button(Profiles, 250., 400., 780., 56.);
                button(Back, 250., 484., 780., 56.);
            }
            View::Exchange(_) => {
                button(Accept, 165., 398., 460., 64.);
                button(Back, 655., 398., 460., 64.);
            }
            View::Silence(_) => {
                button(Repeat, 165., 398., 460., 64.);
                button(CountRound, 655., 398., 460., 64.);
            }
        }
        controls
    }

    pub fn draw(&self, game: &Game, c: &mut Canvas<'_>) {
        use Target::*;
        let core = game.core();
        let area = c.rect(42., 18., 1196., 655.);
        c.list
            .rrect(area.x, area.y, area.w, area.h, 28. * c.scale, PANEL);
        let heading = match &self.view {
            View::People => tr("Who is here today?"),
            View::Person(i) => core.name(*i),
            View::Teams => tr("Add player"),
            View::Name | View::Exchange(_) if self.place.is_some() => tr("Replace"),
            View::Name | View::Exchange(_) => tr("Add player"),
            View::Silence(_) => tr(game.kind().title()),
        };
        let section = if matches!(self.view, View::Silence(_)) {
            tr("Party").to_owned()
        } else {
            format!("{} · {}", tr(game.kind().title()), tr("Players"))
        };
        c.label(&section, 80., 34., 18., 850., ACCENT);
        let r = c.rect(80., 59., 910., 54.);
        starlight::label(
            c.text,
            c.gpu,
            c.list,
            heading,
            r.x,
            r.y,
            FontSpec::heading(38. * c.scale),
            TEXT,
            r.w,
        );
        if let View::Person(place) = self.view {
            let member = &core.people[place];
            let mut details = Vec::new();
            if game.kind().limits().teams.is_some() {
                if let Some(side) = core.side_of(place) {
                    details.push(core.team_name(side));
                }
            }
            details.push(
                tr(if !member.takes_part() {
                    "Out"
                } else if member.here() {
                    "Is here"
                } else {
                    "Pause"
                })
                .to_owned(),
            );
            c.label(&details.join(" · "), 80., 126., 24., 1100., ACCENT);
        }
        let question = match &self.view {
            View::Exchange(person) => {
                let i = self.place.unwrap();
                let mut args = vec![
                    ("name", person.name.clone()),
                    ("old", core.name(i).to_owned()),
                ];
                let key = match core.exchange(i, person) {
                    Ok(Exchange::Swaps { .. }) => {
                        "{name} and {old} swap places. Both stay in the game."
                    }
                    Ok(Exchange::TakesOver { points: Some(n) }) => {
                        args.push(("n", n.to_string()));
                        "{name} takes over the place of {old} with {n} points."
                    }
                    _ => "{name} takes over the place of {old}.",
                };
                Some(message(key, &args))
            }
            View::Silence(names) => Some(message(
                "No voice heard from {names}",
                &[("names", names.clone())],
            )),
            View::Name => Some(format!("{}_", self.typed)),
            _ => None,
        };
        if let Some(text) = question {
            let rect = c.rect(170., 182., 940., 120.);
            starlight::paragraph(
                c.text,
                c.gpu,
                c.list,
                &text,
                rect,
                FontSpec::body(29. * c.scale),
                TEXT,
            );
        }
        if matches!(self.view, View::People) {
            if core.people.len() > PAGE {
                let pages = format!("{} / {}", self.page + 1, core.people.len().div_ceil(PAGE));
                c.label(&pages, 1020., 27., 18., 155., TEXT_DIM);
            }
            let waiting: Vec<_> = core.waits_for().into_iter().map(|p| core.name(p)).collect();
            if !waiting.is_empty() {
                let line = message("Waiting for {names}", &[("names", waiting.join(", "))]);
                c.label(&line, 80., 550., 21., 1100., GOLD);
            }
            if let Game::Challenge(challenge) = game {
                let label = c.rect(388., 606., 218., 52.);
                starlight::button_content(
                    c.text,
                    c.gpu,
                    c.list,
                    tr("Singing at once"),
                    label,
                    FontSpec::body(18. * c.scale),
                    TEXT_DIM,
                    Some("mic"),
                );
                c.label(&challenge.at_once().to_string(), 694., 617., 22., 38., TEXT);
            }
        }
        for (target, r) in self.controls(game) {
            let mut dim = false;
            let value = match target {
                Name(i) => {
                    let member = &core.people[i];
                    dim = !member.here();
                    let team = if game.kind().limits().teams.is_some() {
                        format!("{} · ", core.team_name(core.side_of(i).unwrap_or_default()))
                    } else {
                        String::new()
                    };
                    let status = if !member.takes_part() {
                        tr("Out")
                    } else if dim {
                        tr("Pause")
                    } else {
                        ""
                    };
                    format!("{team}{}  {status}", member.name())
                }
                Team(i) => core.team_name(i),
                Count(-1) => "−".into(),
                Count(_) => "+".into(),
                More(-1) => "←".into(),
                More(_) => "→".into(),
                _ => tr(match target {
                    Go | Back => self.back_label(game),
                    Pause => "Pause",
                    Here => "Resume",
                    Out => "Leave",
                    Join => "Add player",
                    Replace => "Replace",
                    Profiles => "Choose a profile",
                    Accept if matches!(self.view, View::Exchange(_)) => "Replace",
                    Accept => "Guest",
                    Repeat => "Repeat the round",
                    CountRound => "Let it count",
                    _ => unreachable!(),
                })
                .to_owned(),
            };
            if target == Go {
                crate::party_screen::primary(
                    c,
                    &value,
                    "arrow_left",
                    r,
                    Action::Intermission(target),
                    self.focus == target,
                );
                continue;
            }
            let start = c.list.items.len();
            c.button(
                &value,
                [r.x, r.y, r.w, r.h],
                Action::Intermission(target),
                self.focus == target,
            );
            if dim && self.focus != target {
                c.list.present_since(start, [0., 0.], 0.6);
            }
        }
        if let Some(problem) = self.problem {
            c.label(tr(problem), 80., 568., 19., 1100., GOLD);
        }
        let hint = crate::pad::hint("Arrows / Tab: choose · Enter: select · Esc: back");
        c.label(
            &crate::pad::with_actions(&hint),
            80.,
            681.,
            17.,
            1120.,
            TEXT_DIM,
        );
    }

    pub fn turn_page(&mut self, count: usize, by: i32) {
        self.page = (self.page as i32 + by).rem_euclid(count.div_ceil(PAGE).max(1) as i32) as usize;
    }
}
