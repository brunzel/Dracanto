//! The small page behind a card with a saved game: how far it has got and who is in it,
//! with Continue, a new one and Back.
//!
//! It knows nothing about the modes. Whoever opens it fills in one [`Game`] for each kind
//! that the mode has, and does what [`SavedPage::choose`] returns.

use crate::i18n::{counted, message, tr};
use crate::inks::ink;
use crate::menu::Entry;
use crate::mode_cards;
use crate::navigation::Direction;
use crate::pointer::Action;
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::saved_contests::SummaryState;
use rsing_render::*;

/// What can be chosen, with the place of the game in [`SavedPage::games`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Choice {
    Continue(usize),
    New(usize),
    Back,
}

/// One saved game, or the place for one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Game {
    /// The name of its kind, if the mode has several.
    pub name: &'static str,
    /// How far it has got, see [`state_text`]. Nothing is saved without it.
    pub state: Option<String>,
    /// When it was saved, as the player reads it.
    pub date: String,
    pub people: Vec<String>,
    /// More about it, such as the best of the standings: what it is, and how much. The page
    /// shows as many as there is room for, which is none if the mode has two games.
    pub rows: Vec<[String; 2]>,
    /// Whether this version of the game can go on with it.
    pub usable: bool,
    /// What the button for a new one says, such as "New evening".
    pub new: &'static str,
    /// What is lost at once with a new one, which asks for that reason. Without it, the
    /// saved game stays until a new one has really started, and the page says so.
    pub lost: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct SavedPage {
    pub entry: Entry,
    pub games: Vec<Game>,
    focus: Choice,
    /// This game asks whether a new one shall really take its place.
    asks: Option<usize>,
    /// It goes on as soon as the songs are read.
    waits: Option<usize>,
}

/// How far a game has got, in the words of its kind. The cards say the same.
pub fn state_text(state: SummaryState) -> String {
    let numbers = |text, n: usize, total: usize| {
        let values = [("n", n.to_string()), ("total", total.to_string())];
        message(text, &values)
    };
    match state {
        SummaryState::Round { round, of } => numbers("Round {n} of {total}", round, of),
        SummaryState::Fields { taken, of } => numbers("{n} of {total} fields taken", taken, of),
        SummaryState::Stage { stage, consolation } => {
            crate::board_screen::stage_name(stage, consolation)
        }
        SummaryState::Groups {
            phase,
            number,
            finale,
            tiebreak,
        } => format!(
            "{} · {}",
            tr("Group tournament"),
            crate::board_screen::group_title(phase, number, finale, tiebreak)
        ),
        SummaryState::Songs(0) => tr("No song sung yet").into(),
        SummaryState::Songs(songs) => counted("1 song sung", "{n} songs sung", songs),
        SummaryState::Finished => tr("Final standings").into(),
        SummaryState::Newer => tr("Saved by a newer Dracanto").into(),
        SummaryState::Broken => tr("The saved game cannot be read").into(),
    }
}

impl SavedPage {
    /// The page begins on the first game that can go on.
    pub fn new(entry: Entry, games: Vec<Game>) -> Self {
        let first = games.iter().position(|game| game.usable);
        Self {
            entry,
            focus: first.map_or(Choice::New(0), Choice::Continue),
            games,
            asks: None,
            waits: None,
        }
    }

    pub fn focus(&self) -> Choice {
        self.focus
    }

    /// The buttons from top to bottom, and in a row from left to right.
    fn rows(&self) -> Vec<Vec<Choice>> {
        if let Some(game) = self.asks {
            return vec![vec![Choice::Back, Choice::New(game)]];
        }
        let games = self.games.iter().enumerate().map(|(at, game)| {
            let on = game.usable.then_some(Choice::Continue(at));
            on.into_iter().chain([Choice::New(at)]).collect()
        });
        games.chain([vec![Choice::Back]]).collect()
    }

    /// The mouse lies on a button.
    pub fn point(&mut self, choice: Choice) {
        if self.rows().iter().flatten().any(|shown| *shown == choice) {
            self.focus = choice;
        }
    }

    pub fn step(&mut self, direction: Direction) {
        let rows = self.rows();
        let place = |row: &Vec<Choice>| row.iter().position(|choice| *choice == self.focus);
        let at = rows.iter().enumerate();
        let Some((row, column)) = at.filter_map(|(at, row)| Some((at, place(row)?))).next() else {
            return;
        };
        let (row, column) = match direction {
            Direction::Up => (row.saturating_sub(1), column),
            Direction::Down => ((row + 1).min(rows.len() - 1), column),
            Direction::Left => (row, column.saturating_sub(1)),
            Direction::Right => (row, column + 1),
        };
        self.focus = rows[row][column.min(rows[row].len() - 1)];
    }

    /// Tab goes through all buttons, and around.
    pub fn turn(&mut self, back: bool) {
        let all: Vec<_> = self.rows().into_iter().flatten().collect();
        let at = all.iter().position(|choice| *choice == self.focus);
        let step = if back { all.len() - 1 } else { 1 };
        self.focus = all[(at.unwrap_or(0) + step) % all.len()];
    }

    /// Enter or a click. Returns what has to happen now; a question comes before.
    pub fn choose(&mut self, choice: Choice) -> Option<Choice> {
        self.waits = None;
        match choice {
            Choice::New(game) if self.asks.is_none() && !self.games[game].lost.is_empty() => {
                (self.asks, self.focus) = (Some(game), Choice::Back);
                None
            }
            Choice::Back => match self.asks.take() {
                Some(game) => {
                    self.focus = Choice::New(game);
                    None
                }
                None => Some(Choice::Back),
            },
            choice => Some(choice),
        }
    }

    /// The songs are still being read: `game` goes on after that.
    pub fn wait(&mut self, game: usize) {
        self.waits = Some(game);
    }

    pub fn waits(&self) -> Option<usize> {
        self.waits
    }
}

/// The names have so much room above the rows.
const PEOPLE: f32 = 78.0;
const ROW: f32 = 32.0;

fn act(choice: Choice) -> Action {
    Action::Saved(choice)
}

fn button(page: &SavedPage, choice: Choice, caption: &str, r: [f32; 4], c: &mut Canvas<'_>) {
    c.button(caption, r, act(choice), page.focus == choice);
}

pub fn draw(page: &SavedPage, c: &mut Canvas<'_>) {
    let s = c.scale;
    // Videos of songs can drift behind the letters.
    let shade = c.rect(-60.0, -60.0, 900.0, 250.0);
    let color = BG.with_alpha(0.85);
    c.list.soft_light(shade.x, shade.y, shade.w, shade.h, color);
    let star = c.rect(80.0, 29.0, 22.0, 22.0);
    draw_icon(c.list, "star", star, GOLD);
    c.label(tr(Entry::Party.title()), 114.0, 28.0, 20.0, 700.0, ACCENT);
    let title = c.rect(80.0, 58.0, 1_120.0, 0.0);
    let font = FontSpec::heading(44.0 * s);
    let name = tr(page.entry.title());
    starlight::label(
        c.text, c.gpu, c.list, name, title.x, title.y, font, TEXT, title.w,
    );
    mode_cards::draw_picture(page.entry, Rect::new(80.0, 136.0, 320.0, 468.0), c);

    let (top, height, gap) = (136.0, 468.0, 20.0);
    let count = page.games.len().max(1) as f32;
    let each = (height - gap * (count - 1.0)) / count;
    for at in 0..page.games.len() {
        let place = Rect::new(424.0, top + at as f32 * (each + gap), 776.0, each);
        let panel = c.rect(place.x, place.y, place.w, place.h);
        starlight::panel(c.list, panel, s, PANEL_BORDER);
        match page.asks {
            Some(asked) if asked == at => draw_question(page, at, place, c),
            _ => draw_game(page, at, place, c),
        }
    }

    if page.asks.is_none() {
        let back = [80.0, 624.0, 180.0, 44.0];
        button(page, Choice::Back, tr("Back"), back, c);
    }
    let stays = |game: &Game| game.state.is_some() && game.lost.is_empty();
    let note = match page.waits {
        Some(_) => "It continues as soon as the songs are read.",
        None if page.games.iter().any(stays) => {
            "The saved game stays until a new one has really started."
        }
        None => "",
    };
    c.label(tr(note), 424.0, 634.0, 17.0, 776.0, TEXT);
    let hint = crate::pad::hint("Arrows / Tab: choose · Enter: select · Esc: back");
    c.label(
        &crate::pad::with_actions(&hint),
        80.0,
        681.0,
        17.0,
        1_120.0,
        TEXT_DIM,
    );
}

fn draw_game(page: &SavedPage, at: usize, place: Rect, c: &mut Canvas<'_>) {
    let game = &page.games[at];
    let (x, width) = (place.x + 24.0, place.w - 48.0);
    let mut y = place.y + 20.0;
    let above = [tr(game.name), game.date.as_str()];
    let above: Vec<_> = above.into_iter().filter(|part| !part.is_empty()).collect();
    if !above.is_empty() {
        c.label(&above.join(" · "), x, y, 17.0, width, ACCENT);
        y += 28.0;
    }
    let state = match &game.state {
        Some(state) => state.as_str(),
        None => tr("Nothing is saved yet"),
    };
    let shade = if game.usable { TEXT } else { TEXT_DIM };
    let line = c.rect(x, y, width, 0.0);
    let font = FontSpec::heading(32.0 * c.scale);
    starlight::label(
        c.text, c.gpu, c.list, state, line.x, line.y, font, shade, line.w,
    );
    y += 54.0;
    let foot = place.bottom() - 64.0;
    if !game.people.is_empty() {
        let people = game.people.join(" · ");
        let r = c.rect(x, y, width, foot - 12.0 - y);
        let font = FontSpec::body(20.0 * c.scale);
        starlight::paragraph(c.text, c.gpu, c.list, &people, r, font, TEXT_DIM);
    }
    let room = foot - 16.0 - (y + PEOPLE);
    let fitting = (room / ROW).max(0.0) as usize;
    let rows = &game.rows[..game.rows.len().min(fitting)];
    let top = foot - 16.0 - rows.len() as f32 * ROW;
    for (row, [what, amount]) in rows.iter().enumerate() {
        let y = top + row as f32 * ROW;
        c.label(what, x, y, 19.0, 320.0, TEXT);
        c.label(amount, x + 336.0, y, 19.0, width - 336.0, TEXT_DIM);
    }
    let mut left = x;
    if game.usable {
        let r = [left, foot, 320.0, 44.0];
        button(page, Choice::Continue(at), tr("Continue"), r, c);
        left += 336.0;
    }
    let r = [left, foot, 260.0, 44.0];
    button(page, Choice::New(at), tr(game.new), r, c);
}

/// Whether the new one is worth what is lost.
fn draw_question(page: &SavedPage, at: usize, place: Rect, c: &mut Canvas<'_>) {
    let game = &page.games[at];
    let (x, width) = (place.x + 24.0, place.w - 48.0);
    let line = c.rect(x, place.y + 24.0, width, 0.0);
    let font = FontSpec::heading(32.0 * c.scale);
    let question = message("{what}?", &[("what", tr(game.new).to_string())]);
    starlight::label(
        c.text, c.gpu, c.list, &question, line.x, line.y, font, TEXT, line.w,
    );
    c.label(
        tr("This will be lost:"),
        x,
        place.y + 86.0,
        20.0,
        width,
        TEXT_DIM,
    );
    for (row, lost) in game.lost.iter().enumerate() {
        let y = place.y + 122.0 + row as f32 * 34.0;
        c.label(lost, x, y, 22.0, width, ink(GOLD, 4.5));
    }
    let foot = place.bottom() - 64.0;
    let back = [x, foot, 320.0, 44.0];
    button(page, Choice::Back, tr("Back"), back, c);
    let new = [x + 336.0, foot, 260.0, 44.0];
    button(page, Choice::New(at), tr(game.new), new, c);
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_library::saved_contests::Stage;

    fn game(usable: bool, lost: &[&str]) -> Game {
        Game {
            state: Some("12 songs sung".into()),
            usable,
            new: "New evening",
            lost: lost.iter().map(|lost| lost.to_string()).collect(),
            ..Game::default()
        }
    }

    #[test]
    fn the_page_begins_with_continue_and_every_button_is_in_reach() {
        let mut page = SavedPage::new(Entry::Challenge, vec![game(true, &[]), game(true, &[])]);
        assert_eq!(page.focus(), Choice::Continue(0));
        page.step(Direction::Right);
        assert_eq!(page.focus(), Choice::New(0));
        page.step(Direction::Down);
        assert_eq!(page.focus(), Choice::New(1));
        page.step(Direction::Down);
        assert_eq!(page.focus(), Choice::Back);
        page.step(Direction::Down);
        page.step(Direction::Right);
        assert_eq!(page.focus(), Choice::Back);
        page.turn(false);
        assert_eq!(page.focus(), Choice::Continue(0), "around");
        page.turn(true);
        assert_eq!(page.choose(page.focus()), Some(Choice::Back));
        assert_eq!(page.choose(Choice::New(1)), Some(Choice::New(1)));
    }

    #[test]
    fn a_new_one_asks_only_if_something_is_lost_at_once() {
        let mut page = SavedPage::new(Entry::OpenMic, vec![game(true, &["14 wishes"])]);
        assert_eq!(page.choose(Choice::New(0)), None);
        assert_eq!(page.focus(), Choice::Back, "Enter once more loses nothing");
        page.point(Choice::Continue(0));
        assert_eq!(page.focus(), Choice::Back, "it is not on the page now");
        assert_eq!(page.choose(Choice::Back), None);
        assert_eq!(page.focus(), Choice::New(0));
        assert_eq!(page.choose(Choice::New(0)), None);
        assert_eq!(page.choose(Choice::New(0)), Some(Choice::New(0)));
    }

    #[test]
    fn a_game_that_nobody_can_read_offers_only_a_new_one() {
        let mut page = SavedPage::new(Entry::OpenMic, vec![game(false, &[])]);
        assert_eq!(page.focus(), Choice::New(0));
        page.point(Choice::Continue(0));
        assert_eq!(page.focus(), Choice::New(0));
    }

    #[test]
    fn a_new_choice_ends_the_waiting_for_the_songs() {
        let mut page = SavedPage::new(Entry::OpenMic, vec![game(true, &[])]);
        page.wait(0);
        assert_eq!(page.waits(), Some(0));
        assert_eq!(page.choose(Choice::Back), Some(Choice::Back));
        assert_eq!(page.waits(), None);
    }

    #[test]
    fn every_mode_tells_its_state_in_its_own_words() {
        let stage = |stage, consolation| SummaryState::Stage { stage, consolation };
        for (state, text) in [
            (SummaryState::Round { round: 7, of: 16 }, "Round 7 of 16"),
            (
                SummaryState::Fields { taken: 4, of: 9 },
                "4 of 9 fields taken",
            ),
            (
                SummaryState::Groups {
                    phase: 2,
                    number: 3,
                    finale: false,
                    tiebreak: true,
                },
                "Group tournament · Stage 2 · Group 3 · Tiebreak",
            ),
            (
                SummaryState::Groups {
                    phase: 3,
                    number: 1,
                    finale: true,
                    tiebreak: false,
                },
                "Group tournament · Final",
            ),
            (stage(Stage::Semifinal, false), "Semifinal"),
            (stage(Stage::Final, true), "Consolation round · Final"),
            (stage(Stage::RoundOf16, false), "Round of 16"),
            (SummaryState::Songs(0), "No song sung yet"),
            (SummaryState::Songs(1), "1 song sung"),
            (SummaryState::Songs(12), "12 songs sung"),
        ] {
            assert_eq!(state_text(state), text);
        }
    }
}
