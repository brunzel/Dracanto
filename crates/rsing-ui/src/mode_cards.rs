//! The pages behind Sing and Party in the main menu: one card for each mode.
//!
//! A new mode needs an [`Entry`] with its texts and its picture, a place in
//! [`SING`] or [`PARTY`], and an arm in `App::open_entry`.

mod art;

use crate::challenge::MAX_PARTICIPANTS;
use crate::i18n::tr;
use crate::inks::ink;
use crate::menu::Entry;
use crate::navigation::Direction;
use crate::pointer::{Action, Command, HitRegion};
use crate::screens::MAX_PLAYERS;
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::settings::{PARTY_TEAMS_MAX, PARTY_TEAMS_MIN, PARTY_TEAM_SIZE_MAX};
use rsing_render::*;

/// The modes that are built, from left to right.
const SING: &[Entry] = &[Entry::Normal, Entry::Medley, Entry::Karaoke];
const PARTY: &[Entry] = &[Entry::Challenge, Entry::Teams, Entry::OpenMic];

/// The question at the head of the page behind Sing, and behind Party.
pub(crate) const QUESTIONS: [&str; 2] =
    ["How do you want to sing?", "What are we playing tonight?"];

/// Edges of the cards. Canti stands on the upper one.
pub(crate) const CARDS_TOP: f32 = 158.0;
const CARDS_BOTTOM: f32 = 596.0;
/// The strip at the foot of a card with a saved game.
const STRIP: f32 = 58.0;
/// The free space at the sides of a card.
const INSET: f32 = 18.0;

/// One mode, and how far its saved game is, in the words of the mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub entry: Entry,
    pub saved: Option<String>,
}

/// A page of cards. The button that leads back stands below them.
#[derive(Clone, Debug)]
pub struct CardPage {
    /// The entry of the main menu that opens the page.
    pub parent: Entry,
    pub cards: Vec<Card>,
    /// The card that is selected, or was before the button.
    pub cursor: usize,
    on_back: bool,
}

/// How many people a mode is for. Without a second number there is no limit.
type People = (usize, Option<usize>);

/// What everybody sings into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Microphones {
    None,
    Some(usize, usize),
    /// Every guest brings one.
    Phones,
}

/// One line that says what the mode is.
pub fn line(entry: Entry) -> &'static str {
    match entry {
        Entry::Normal => "Pick a song and sing for points, alone or together",
        Entry::Medley => "The best parts of several songs in a row",
        Entry::Karaoke => "Large lyrics and no points. Simply sing along",
        Entry::Challenge => "Planned duels, everybody for themselves or in teams",
        Entry::Teams => "2 or 3 teams. Every team sings in every round",
        Entry::TicTacToe => "Two teams sing for fields. Whoever has a row first wins",
        Entry::Tournament => "Knockout duels: whoever wins goes on, up to the final",
        Entry::OpenMic => "Guests pick songs on their phones and sing into them",
        // The main menu shows only titles.
        Entry::Sing | Entry::Party | Entry::Statistics | Entry::Settings => "",
    }
}

fn needs(entry: Entry) -> (People, Microphones) {
    let team = PARTY_TEAM_SIZE_MAX as usize;
    let teams = (PARTY_TEAMS_MIN, Some(PARTY_TEAMS_MAX * team));
    match entry {
        Entry::Normal | Entry::Medley => {
            ((1, Some(MAX_PLAYERS)), Microphones::Some(1, MAX_PLAYERS))
        }
        Entry::Challenge => ((2, Some(MAX_PARTICIPANTS)), Microphones::Some(2, 2)),
        Entry::Teams => (teams, Microphones::Some(PARTY_TEAMS_MIN, PARTY_TEAMS_MAX)),
        Entry::TicTacToe => ((2, Some(20)), Microphones::Some(2, 2)),
        Entry::Tournament => ((3, Some(16)), Microphones::Some(2, 2)),
        Entry::OpenMic => ((2, None), Microphones::Phones),
        _ => ((1, None), Microphones::None),
    }
}

/// The color of a card, which stays the same on every page and in every row.
fn tint(entry: Entry) -> Color {
    match entry {
        Entry::Medley | Entry::TicTacToe => ACCENT2,
        Entry::Karaoke | Entry::Tournament => GOLD,
        Entry::Challenge => ACCENT_HOT,
        Entry::Teams => INFO,
        _ => ACCENT,
    }
}

impl CardPage {
    /// The page behind `parent`, on the card that was opened the last time.
    pub fn new(parent: Entry, last: &str) -> Self {
        let entries = if parent == Entry::Sing { SING } else { PARTY };
        Self::with(parent, entries, last)
    }

    /// The page as it is with all of its modes.
    #[doc(hidden)]
    pub fn complete(parent: Entry) -> Self {
        use Entry::*;
        let entries: &[Entry] = if parent == Sing {
            &[Normal, Medley, Karaoke]
        } else {
            &[Challenge, Teams, TicTacToe, Tournament, OpenMic]
        };
        Self::with(parent, entries, "")
    }

    fn with(parent: Entry, entries: &[Entry], last: &str) -> Self {
        let card = |&entry| Card { entry, saved: None };
        let at = entries.iter().position(|entry| entry.code() == last);
        Self {
            parent,
            cards: entries.iter().map(card).collect(),
            cursor: at.unwrap_or(0),
            on_back: false,
        }
    }

    /// The selected mode, unless the button is.
    pub fn selected(&self) -> Option<Entry> {
        let card = self.cards.get(self.cursor).filter(|_| !self.on_back);
        card.map(|card| card.entry)
    }

    pub fn on_back(&self) -> bool {
        self.on_back
    }

    pub fn focus(&mut self, card: usize) {
        (self.cursor, self.on_back) = (card.min(self.cards.len() - 1), false);
    }

    pub fn focus_back(&mut self) {
        self.on_back = true;
    }

    /// Left and right go around the cards, down leads to the button and up from it.
    pub fn step(&mut self, direction: Direction) {
        let count = self.cards.len();
        match direction {
            Direction::Up => self.on_back = false,
            Direction::Down => self.on_back = true,
            _ if self.on_back => {}
            Direction::Left => self.cursor = (self.cursor + count - 1) % count,
            Direction::Right => self.cursor = (self.cursor + 1) % count,
        }
    }

    /// Tab goes through the cards and the button.
    pub fn turn(&mut self, back: bool) {
        let count = self.cards.len();
        let at = if self.on_back { count } else { self.cursor };
        let next = (at + if back { count } else { 1 }) % (count + 1);
        self.on_back = next == count;
        if !self.on_back {
            self.cursor = next;
        }
    }

    /// The cards on a page of 1280×720, side by side from edge to edge.
    pub fn places(&self) -> Vec<Rect> {
        let count = self.cards.len() as f32;
        let gap = if count > 3.0 { 16.0 } else { 24.0 };
        let width = (1_120.0 - gap * (count - 1.0)) / count;
        let place = |i| {
            let x = 80.0 + i as f32 * (width + gap);
            Rect::new(x, CARDS_TOP, width, CARDS_BOTTOM - CARDS_TOP)
        };
        (0..self.cards.len()).map(place).collect()
    }
}

/// Draws a page of cards.
pub fn draw(
    page: &CardPage,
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
    head(page, &mut c);
    let saved = page.cards.iter().any(|card| card.saved.is_some());
    for (at, place) in page.places().into_iter().enumerate() {
        draw_card(page, at, place, saved, &mut c);
    }
    let back = Action::Command(Command::Back);
    c.button(tr("Back"), [80.0, 616.0, 180.0, 44.0], back, page.on_back);
    let hint = crate::pad::hint("Arrows / Tab: choose · Enter: select · Esc: back");
    c.label(&hint, 80.0, 681.0, 17.0, 1_120.0, TEXT_DIM);
}

/// The picture of a mode as large as on its card, in a frame of its own.
pub(crate) fn draw_picture(entry: Entry, place: Rect, c: &mut Canvas<'_>) {
    let tint = tint(entry);
    let r = c.rect(place.x, place.y, place.w, place.h);
    let radius = 22.0 * c.scale;
    let (top, foot) = (PANEL.lerp(tint, 0.34), PANEL.lerp(tint, 0.05));
    c.list
        .gradient(r.x, r.y, r.w, r.h, radius, top, foot, false);
    let border = PANEL_BORDER.lerp(tint, 0.25);
    c.list
        .rrect_stroke(r.x, r.y, r.w, r.h, radius, c.scale, border);
    art::draw(entry, c.list, r, tint, 0.0);
}

fn icon(c: &mut Canvas<'_>, name: &str, [x, y, size]: [f32; 3], color: Color) {
    let r = c.rect(x, y, size, size);
    draw_icon(c.list, name, r, color);
}

fn head(page: &CardPage, c: &mut Canvas<'_>) {
    let (icon, question) = if page.parent == Entry::Sing {
        ("mic", QUESTIONS[0])
    } else {
        ("star", QUESTIONS[1])
    };
    // Videos of songs can drift behind the letters.
    let shade = c.rect(-60.0, -60.0, 900.0, 250.0);
    let color = BG.with_alpha(0.85);
    c.list.soft_light(shade.x, shade.y, shade.w, shade.h, color);
    self::icon(c, icon, [80.0, 29.0, 22.0], GOLD);
    let title = tr(page.parent.title());
    c.label(title, 114.0, 28.0, 20.0, 700.0, ACCENT);
    let font = FontSpec::heading(44.0 * c.scale);
    let r = c.rect(80.0, 58.0, 860.0, 0.0);
    let question = tr(question);
    starlight::label(c.text, c.gpu, c.list, question, r.x, r.y, font, TEXT, r.w);
}

fn draw_card(page: &CardPage, at: usize, place: Rect, saved: bool, c: &mut Canvas<'_>) {
    let card = &page.cards[at];
    let (s, tint) = (c.scale, tint(card.entry));
    let action = Action::Card(at);
    let selected = at == page.cursor && !page.on_back;
    let start = c.list.items.len();
    let r = c.rect(place.x, place.y, place.w, place.h);
    let radius = 22.0 * s;
    if selected {
        crate::motion::mark_focus(action, r, radius);
    }
    // The color of the mode comes forward with the selection.
    let lit = crate::motion::fill(action, selected);
    c.list
        .glow_rrect(r.x, r.y, r.w, r.h, radius, tint, 0.12 + 0.5 * lit);
    let top = PANEL.lerp(tint, 0.20 + 0.28 * lit);
    let foot = PANEL.lerp(tint, 0.02 + 0.05 * lit);
    c.list
        .gradient(r.x, r.y, r.w, r.h, radius, top, foot, false);
    // The ring of the focus lies around the selected one.
    let border = PANEL_BORDER.lerp(tint, 0.25);
    c.list.rrect_stroke(r.x, r.y, r.w, r.h, radius, s, border);

    // From the foot up: the saved game, the signs, the line and the title. The
    // picture gets what is left. Wide cards have larger letters and fewer rows.
    let [title_size, line_size, line_height] = match place.w {
        400.0.. => [32.0, 19.0, 58.0],
        300.0.. => [32.0, 19.0, 80.0],
        _ => [27.0, 17.0, 92.0],
    };
    let foot = place.bottom() - if saved { STRIP + 2.0 * 12.0 } else { INSET };
    let signs = foot - 24.0;
    let line_top = signs - line_height - 10.0;
    let title_top = line_top - title_size * 1.45;
    let picture = Rect::new(place.x, place.y, place.w, title_top - 8.0 - place.y);
    let picture = c.rect(picture.x, picture.y, picture.w, picture.h);
    art::draw(card.entry, c.list, picture, tint, lit);

    let (x, width) = (place.x + INSET, place.w - 2.0 * INSET);
    let title = c.rect(x, title_top, width, 0.0);
    let font = FontSpec::heading(title_size * s);
    let name = tr(card.entry.title());
    starlight::label(
        c.text, c.gpu, c.list, name, title.x, title.y, font, TEXT, title.w,
    );
    let room = c.rect(x, line_top, width, line_height);
    let font = FontSpec::body(line_size * s);
    let what = tr(line(card.entry));
    let shade = TEXT.lerp(TEXT_DIM, 0.45);
    starlight::paragraph(c.text, c.gpu, c.list, what, room, font, shade);
    draw_signs(card.entry, x, signs, width, ink(tint, 3.0), c);
    if let Some(state) = &card.saved {
        draw_saved(state, place, tint, c);
    }
    c.hits.push(HitRegion::new(r, action).rounded(radius));
    crate::motion::mark_group(start, c.list.items.len(), at, r, action);
}

/// How many people and microphones a mode needs, as two small signs.
fn draw_signs(entry: Entry, x: f32, y: f32, width: f32, color: Color, c: &mut Canvas<'_>) {
    let ((least, most), microphones) = needs(entry);
    let range = |least: usize, most: usize| {
        if least == most {
            least.to_string()
        } else {
            format!("{least}–{most}")
        }
    };
    let people = most.map_or(format!("{least}+"), |most| range(least, most));
    let (icon, value) = match microphones {
        Microphones::None => ("mic", "0".to_string()),
        Microphones::Some(least, most) => ("mic", range(least, most)),
        Microphones::Phones => ("phone", tr("Phones").to_string()),
    };
    let mut x = x;
    let end = x + width;
    for (icon, value) in [("users", people), (icon, value)] {
        self::icon(c, icon, [x, y, 20.0], color);
        x += 27.0;
        c.label(&value, x, y - 1.0, 17.0, end - x, TEXT);
        let font = FontSpec::body(17.0 * c.scale);
        x += c.text.measure(&value, font, None).0 / c.scale + 18.0;
    }
}

/// The game that waits: that it goes on, and where.
fn draw_saved(state: &str, place: Rect, tint: Color, c: &mut Canvas<'_>) {
    let s = c.scale;
    let y = place.bottom() - 12.0 - STRIP;
    let r = c.rect(place.x + 12.0, y, place.w - 24.0, STRIP);
    let back = PANEL.lerp(tint, 0.22);
    c.list.rrect(r.x, r.y, r.w, r.h, 12.0 * s, back);
    let (x, width) = (place.x + 24.0, place.w - 48.0);
    let color = ink(tint, 4.5);
    icon(c, "play", [x, y + 9.0, 13.0], color);
    c.label(tr("Continue"), x + 20.0, y + 6.0, 15.0, width - 20.0, color);
    c.label(state, x, y + 28.0, 18.0, width, TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_modes_that_are_built_have_a_card() {
        let entries = |parent| {
            let cards = CardPage::new(parent, "").cards;
            cards.iter().map(|card| card.entry).collect::<Vec<_>>()
        };
        assert_eq!(entries(Entry::Sing), SING);
        assert_eq!(entries(Entry::Party), PARTY);
        for entry in Entry::ALL {
            let pages = [Entry::Sing, Entry::Party].map(|parent| {
                let page = CardPage::complete(parent);
                page.cards.iter().any(|card| card.entry == entry)
            });
            let title_only = line(entry).is_empty();
            assert_eq!(pages.iter().any(|&on| on), !title_only, "{entry:?}");
            assert_ne!(pages, [true; 2], "{entry:?}");
        }
    }

    #[test]
    fn a_page_opens_on_the_card_of_the_last_time() {
        let selected = |parent, last| CardPage::new(parent, last).selected();
        assert_eq!(selected(Entry::Sing, "medley"), Some(Entry::Medley));
        assert_eq!(selected(Entry::Party, "open_mic"), Some(Entry::OpenMic));
        // The first card, if there is none of this name, as after an older version.
        assert_eq!(selected(Entry::Sing, ""), Some(Entry::Normal));
        assert_eq!(selected(Entry::Party, "medley"), Some(Entry::Challenge));
    }

    #[test]
    fn the_keys_reach_every_card_and_the_button() {
        let mut page = CardPage::new(Entry::Party, "");
        page.step(Direction::Left);
        assert_eq!(page.selected(), Some(Entry::OpenMic));
        page.step(Direction::Right);
        assert_eq!(page.selected(), Some(Entry::Challenge));
        page.step(Direction::Right);
        page.step(Direction::Down);
        assert!(page.on_back() && page.selected().is_none());
        // The button has no neighbors, and leads back to the card above.
        page.step(Direction::Right);
        assert!(page.on_back());
        page.step(Direction::Up);
        assert_eq!(page.selected(), Some(Entry::Teams));

        let mut way = Vec::new();
        for _ in 0..4 {
            page.turn(false);
            way.push(page.selected());
        }
        let round = [Some(Entry::OpenMic), None, Some(Entry::Challenge)];
        assert_eq!(way[..3], round);
        assert_eq!(way[3], Some(Entry::Teams));
        for expected in [Some(Entry::Challenge), None, Some(Entry::OpenMic)] {
            page.turn(true);
            assert_eq!(page.selected(), expected);
        }
    }

    #[test]
    fn the_cards_stand_side_by_side_on_the_page() {
        let mut pages = vec![
            CardPage::new(Entry::Sing, ""),
            CardPage::new(Entry::Party, ""),
            CardPage::complete(Entry::Sing),
            CardPage::complete(Entry::Party),
        ];
        for page in &mut pages {
            let places = page.places();
            assert_eq!(places.len(), page.cards.len());
            assert_eq!(places[0].x, 80.0);
            assert!((places[places.len() - 1].right() - 1_200.0).abs() < 0.01);
            assert!(places.windows(2).all(|p| p[0].right() + 15.0 < p[1].x));
            // Five cards still have room for a word such as "Tournament".
            assert!(places.iter().all(|p| p.w > 200.0 && p.bottom() < 616.0));
        }
    }
}
