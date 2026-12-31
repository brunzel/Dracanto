//! The pages behind Sing and Party in the main menu: one card for each mode.
//!
//! A new mode needs an [`Entry`] with its texts and its picture, a place in
//! [`SING`] or [`PARTY`], and an arm in `App::open_entry`.

mod art;

use crate::i18n::tr;
use crate::inks::ink;
use crate::menu::Entry;
use crate::navigation::Direction;
use crate::pointer::{Action, Command, HitRegion};
use crate::screens::MAX_PLAYERS;
use crate::starlight;
use crate::stats::Canvas;
use rsing_library::saved_contests::SummaryState;
use rsing_library::settings::{PARTY_TEAMS_MAX, PARTY_TEAMS_MIN, PARTY_TEAM_SIZE_MAX};
use rsing_library::ContestKind;
use rsing_render::*;

pub(crate) fn contest_entry(kind: ContestKind) -> Entry {
    match kind {
        ContestKind::Single | ContestKind::League => Entry::Challenge,
        ContestKind::Teams => Entry::Teams,
        ContestKind::TicTacToe => Entry::TicTacToe,
        ContestKind::Tournament => Entry::Tournament,
    }
}

/// The modes that are built, from left to right.
const SING: &[Entry] = &[Entry::Normal, Entry::Medley, Entry::Karaoke];
const PARTY: &[Entry] = &[
    Entry::Challenge,
    Entry::Teams,
    Entry::TicTacToe,
    Entry::Tournament,
    Entry::OpenMic,
];

/// The question at the head of the page behind Sing, and behind Party.
pub(crate) const QUESTIONS: [&str; 2] = ["How do you want to sing?", "Choose a party mode"];

/// Edges of the cards. Canti stands on the upper one.
pub(crate) const CARDS_TOP: f32 = 158.0;
const CARDS_BOTTOM: f32 = 502.0;
const DESCRIPTION: Rect = Rect {
    x: 80.0,
    y: 526.0,
    w: 1120.0,
    h: 64.0,
};
const DESCRIPTION_SIZE: f32 = 26.0;

/// One mode, and how far its saved game is, in the words of the mode.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub entry: Entry,
    pub saved: Option<String>,
    unavailable: bool,
    /// Both Challenge games share a card. Give the newer kind its own line.
    pub challenge: Option<ContestKind>,
}

/// Follow the same rule as the Continue button on the next page. A file
/// written by a later version still deserves a warning on the mode itself.
pub fn can_continue(state: SummaryState) -> bool {
    !matches!(state, SummaryState::Broken | SummaryState::Newer)
}

impl Card {
    pub fn show_saved(&mut self, state: Option<SummaryState>, another: bool) {
        self.unavailable = state.is_some_and(|s| !can_continue(s));
        self.saved = state.map(|s| {
            let mut label = crate::saved_page::state_text(s);
            if another {
                label.push_str(" +1");
            }
            label
        });
    }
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
        Entry::Tournament => "Knockout for up to 16, group tournament for up to 32",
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
        Entry::Challenge => (
            (2, Some(*ContestKind::Single.limits().people.end())),
            Microphones::Some(2, MAX_PLAYERS),
        ),
        Entry::Teams => (teams, Microphones::Some(PARTY_TEAMS_MIN, PARTY_TEAMS_MAX)),
        Entry::TicTacToe => ((2, Some(20)), Microphones::Some(2, 2)),
        Entry::Tournament => (
            (3, Some(*ContestKind::Tournament.limits().people.end())),
            Microphones::Some(2, 6),
        ),
        Entry::OpenMic => ((1, None), Microphones::Phones),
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

/// Short preview in the main menu, in the same order as the cards.
pub(crate) fn preview(parent: Entry) -> Option<String> {
    let entries = match parent {
        Entry::Sing => SING,
        Entry::Party => PARTY,
        _ => return None,
    };
    Some(
        entries
            .iter()
            .map(|entry| tr(entry.title()))
            .collect::<Vec<_>>()
            .join(" · "),
    )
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
        let card = |&entry| Card {
            entry,
            saved: None,
            unavailable: false,
            challenge: None,
        };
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
    // Let the moving collage show around the pictures, but soften it where
    // the names, player counts and description are set directly over it.
    let middle = h * 0.36;
    c.list.vfade(0.0, 0.0, w, middle, BG.with_alpha(0.66), 0.30);
    c.list
        .vfade(0.0, middle, w, h * 0.23, BG.with_alpha(0.30), 0.85);
    c.list
        .vfade(0.0, h * 0.59, w, h * 0.41, BG.with_alpha(0.85), 0.72);
    head(page, &mut c);
    let saved = page.cards.iter().any(|card| card.saved.is_some());
    let places = page.places();
    for (at, &place) in places.iter().enumerate() {
        draw_card(page, at, place, saved, &mut c);
    }
    description(page, places[page.cursor], &mut c);
    footer(page.on_back, &mut c);
}

/// One full-width explanation for the currently highlighted picture. Leave it
/// visible when moving down to Back, so Up restores the same choice in place.
fn description(page: &CardPage, place: Rect, c: &mut Canvas<'_>) {
    let entry = page.cards[page.cursor].entry;
    let r = c.rect(DESCRIPTION.x, DESCRIPTION.y, DESCRIPTION.w, DESCRIPTION.h);
    let y = r.y - 9.0 * c.scale;
    c.list.line(r.x, y, r.right(), y, c.scale, PANEL_BORDER);
    if !page.on_back {
        let x = c.left + place.centerx() * c.scale;
        let half = 35.0 * c.scale;
        c.list.line(
            x - half,
            y,
            x + half,
            y,
            4.0 * c.scale,
            ink(tint(entry), 3.0),
        );
    }
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        tr(line(entry)),
        r,
        FontSpec::body(DESCRIPTION_SIZE * c.scale),
        if page.on_back { TEXT_DIM } else { TEXT },
        None,
    );
}

fn footer(selected: bool, c: &mut Canvas<'_>) {
    let back = Action::Command(Command::Back);
    let r = c.rect(80.0, 622.0, 180.0, 48.0);
    let radius = r.h * 0.5;
    if selected {
        crate::motion::mark_focus(back, r, radius);
    }
    let fill = PANEL.lerp(ACCENT, 0.10 + 0.26 * crate::motion::fill(back, selected));
    c.list.rrect(r.x, r.y, r.w, r.h, radius, fill);
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        tr("Back"),
        r,
        FontSpec::body(20.0 * c.scale),
        TEXT,
        Some("arrow_left"),
    );
    c.hits.push(HitRegion::new(r, back).rounded(radius));
    c.label(&controls_hint(), 290.0, 634.0, 18.0, 910.0, TEXT_DIM);
}

fn controls_hint() -> String {
    let hint = crate::pad::hint("Arrows / Tab: choose · Enter: select · Esc: back");
    crate::pad::with_actions(&crate::pad::with_phones(&hint))
}

/// Keep the same symbol and accent from the menu through the round and its results.
pub(crate) fn emblem(entry: Entry, place: Rect, c: &mut Canvas<'_>) -> Color {
    let tint = tint(entry);
    let r = c.rect(place.x, place.y, place.w, place.h);
    art::draw(entry, c.list, r, tint, 0.0);
    ink(tint, 4.5)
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

/// The ring surrounds only the artwork. The whole column down to the last
/// line of the saved game stays clickable, including the small captions.
fn disc(place: Rect, saved: bool) -> Rect {
    let d = if saved {
        176.0
    } else {
        (place.w - 20.0).min(236.0)
    };
    Rect::new(place.centerx() - d * 0.5, place.y, d, d)
}

fn draw_card(page: &CardPage, at: usize, place: Rect, saved: bool, c: &mut Canvas<'_>) {
    let card = &page.cards[at];
    let (s, tint) = (c.scale, tint(card.entry));
    let action = Action::Card(at);
    let selected = at == page.cursor && !page.on_back;
    let start = c.list.items.len();
    let picture = disc(place, saved);
    let r = c.rect(picture.x, picture.y, picture.w, picture.h);
    let radius = r.w * 0.5;
    if selected {
        crate::motion::mark_focus(action, r, radius);
    }
    // The color of the mode comes forward with the selection.
    let lit = crate::motion::fill(action, selected);
    c.list
        .glow_rrect(r.x, r.y, r.w, r.h, radius, tint, 0.14 + 0.6 * lit);
    let top = PANEL.lerp(tint, 0.22 + 0.20 * lit);
    let foot = PANEL.lerp(tint, 0.03 + 0.12 * lit);
    c.list
        .gradient(r.x, r.y, r.w, r.h, radius, top, foot, false);
    // The Teams podium stands on the foot of the original artwork.
    let inset = if card.entry == Entry::Teams {
        0.07
    } else {
        0.15
    };
    let art = Rect::new(r.x + 0.08 * r.w, r.y + inset * r.h, 0.84 * r.w, 0.70 * r.h);
    art::draw(card.entry, c.list, art, tint, lit);
    if lit > 0.0 {
        let sparkle = ink(tint, 3.0).with_alpha(lit);
        icon(
            c,
            "sparkle",
            [picture.right() - 13.0, picture.y + 4.0, 22.0],
            sparkle,
        );
        icon(
            c,
            "sparkle",
            [picture.x, picture.bottom() - 26.0, 15.0],
            sparkle,
        );
    }

    let title_y = picture.bottom() + if saved { 8.0 } else { 15.0 };
    let title = c.rect(place.x, title_y, place.w, 42.0);
    let size = if place.w > 300.0 { 33.0 } else { 27.0 };
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        tr(card.entry.title()),
        title,
        FontSpec::heading(size * s),
        if selected {
            ink(tint, 4.5).lerp(TEXT, 0.35)
        } else {
            TEXT
        },
        None,
    );
    draw_signs(card.entry, place, title_y + 50.0, ink(tint, 3.0), c);
    if let Some(state) = &card.saved {
        draw_saved(state, card, place, tint, c);
    }
    let hit = c.rect(place.x, place.y, place.w, place.h);
    c.hits.push(HitRegion::new(hit, action).rounded(18.0 * s));
    crate::motion::mark_group(start, c.list.items.len(), at, hit, action);
}

/// How many people and microphones a mode needs, as two small signs.
fn draw_signs(entry: Entry, place: Rect, y: f32, color: Color, c: &mut Canvas<'_>) {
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
    let font = FontSpec::body(19.0 * c.scale);
    let [people_w, mic_w] =
        [&people, &value].map(|v| c.text.measure(v, font, None).0 / c.scale + 2.0);
    let (prefix, gap) = (27.0, 18.0);
    let fixed = 2.0 * prefix + people_w + gap;
    let mic_w = mic_w.min(place.w - fixed);
    let mut x = place.centerx() - (fixed + mic_w) * 0.5;
    for (icon, value, width) in [("users", people, people_w), (icon, value, mic_w)] {
        self::icon(c, icon, [x, y, 21.0], color);
        c.label(&value, x + prefix, y - 2.0, 19.0, width, TEXT);
        x += prefix + width + gap;
    }
}

/// The game that waits: that it goes on, and where.
fn draw_saved(state: &str, card: &Card, place: Rect, tint: Color, c: &mut Canvas<'_>) {
    let s = c.scale;
    let top = place.bottom() - 74.0;
    let mut row = |msg: &str, y, size, color, icon| {
        let r = c.rect(place.x, y, place.w, 23.0);
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            msg,
            r,
            FontSpec::body(size * s),
            color,
            icon,
        );
    };
    if card.unavailable {
        let label = card.challenge.map_or("", |kind| tr(kind.title()));
        row(label, top, 16.0, ink(GOLD, 4.5), Some("lock"));
        let r = c.rect(place.x, top + 23.0, place.w, 46.0);
        starlight::paragraph(
            c.text,
            c.gpu,
            c.list,
            state,
            r,
            FontSpec::body(17.0 * s),
            TEXT,
        );
        return;
    }
    row(tr("Continue"), top, 17.0, ink(tint, 4.5), Some("play"));
    if let Some(kind) = card.challenge {
        row(tr(kind.title()), top + 23.0, 16.0, TEXT, None);
    } else if let Some((tournament, stage)) = state.split_once(" · ") {
        row(tournament, top + 23.0, 16.0, TEXT, None);
        row(stage, top + 46.0, 17.0, TEXT, None);
        return;
    }
    row(
        state,
        top + if card.challenge.is_some() { 46.0 } else { 23.0 },
        17.0,
        TEXT,
        None,
    );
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
        assert_eq!(
            needs(Entry::Tournament),
            ((3, Some(32)), Microphones::Some(2, 6))
        );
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
    fn unreadable_files_show_the_reason_instead_of_a_continue_prompt() {
        for entry in [Entry::Challenge, Entry::Teams, Entry::OpenMic] {
            let mut page = CardPage::new(Entry::Party, entry.code());
            let card = &mut page.cards[page.cursor];
            for state in [SummaryState::Broken, SummaryState::Newer] {
                card.show_saved(Some(state), false);
                assert!(card.unavailable);
                assert_eq!(card.saved, Some(crate::saved_page::state_text(state)));
                card.show_saved(None, false);
                assert!(!card.unavailable && card.saved.is_none());
            }
            card.show_saved(Some(SummaryState::Finished), false);
            assert!(!card.unavailable && card.saved.is_some());
        }
    }

    #[test]
    fn the_signs_show_who_can_start_a_mode() {
        // A single guest can request a song and sing it from their phone.
        assert_eq!(needs(Entry::OpenMic), ((1, None), Microphones::Phones));
        assert_eq!(needs(Entry::Karaoke), ((1, None), Microphones::None));
        for kind in ContestKind::ALL {
            let limits = kind.limits();
            let people = (*limits.people.start(), Some(*limits.people.end()));
            let mics = Microphones::Some(*limits.singers.start(), *limits.singers.end());
            assert_eq!(needs(contest_entry(kind)), (people, mics), "{kind:?}");
        }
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
        for _ in 0..6 {
            page.turn(false);
            way.push(page.selected());
        }
        let round = [Some(Entry::OpenMic), None, Some(Entry::Challenge)];
        assert_eq!(way[2..5], round);
        assert_eq!(way[5], Some(Entry::Teams));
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

    #[test]
    fn up_from_back_restores_the_picture_above_its_own_caption() {
        for parent in [Entry::Sing, Entry::Party] {
            let mut page = CardPage::new(parent, "");
            for (at, place) in page.places().into_iter().enumerate() {
                page.focus(at);
                let entry = page.cards[at].entry;
                page.step(Direction::Down);
                assert_eq!(page.selected(), None);
                page.step(Direction::Up);
                assert_eq!(page.selected(), Some(entry));
                for saved in [false, true] {
                    let picture = disc(place, saved);
                    assert_eq!(picture.w, picture.h);
                    assert!((picture.centerx() - place.centerx()).abs() < 0.01);
                    assert!(picture.x >= place.x && picture.right() <= place.right());
                    assert!(picture.bottom() + 90.0 <= place.bottom());
                    assert!(place.bottom() < DESCRIPTION.y);
                }
            }
        }
    }

    #[test]
    fn the_whole_explanation_and_the_last_button_hint_fit_in_every_language() {
        use crate::i18n::{language, set_language};
        use crate::pad::{set_look, Look};
        let previous = language();
        let mut text = TextRenderer::embedded_only();
        for lang in rsing_library::Language::ALL {
            set_language(lang);
            for &entry in SING.iter().chain(PARTY) {
                let sentence = tr(line(entry));
                let font = FontSpec::body(DESCRIPTION_SIZE);
                let (shown, _) =
                    starlight::fit(&mut text, sentence, font, DESCRIPTION.w - font.size, 0.65);
                assert_eq!(shown, sentence, "{entry:?}, {lang:?}");
            }
            for look in [
                None,
                Some(Look {
                    style: PadStyle::PlayStation,
                    swapped: false,
                }),
            ] {
                set_look(look);
                let hint = controls_hint();
                let (shown, _) =
                    starlight::fit(&mut text, &hint, FontSpec::body(18.0), 910.0, 0.65);
                assert_eq!(shown, hint, "{lang:?}, {look:?}");
            }
        }
        set_look(None);
        set_language(previous);
    }
}
