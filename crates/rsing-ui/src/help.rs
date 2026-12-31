//! The help: pages with a contents list, a search and pictures. It lies over
//! whatever is shown, so it has no state of the game of its own. The pages are
//! the Markdown files in `docs/help`, which also make the wiki.

pub mod draw;
pub mod keys;
mod layout;
pub mod markdown;
pub mod pages;
#[cfg(test)]
mod tests;

use rsing_library::search::fold;
use rsing_library::Language;
use rsing_render::Rect;

use crate::scroll_bar::{self, Grab};
use crate::settings_page::Row;
use crate::state::AppState;
use layout::{Goal, Laid};
use markdown::{plain, Block};

/// What a click can hit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// The button that opens the help.
    Open,
    /// A line of the contents.
    Page(usize),
    /// A line of the search.
    Found(usize),
    /// A link or a picture of the page.
    Item(usize),
    /// The bar beside the page.
    Bar,
    /// Anywhere on an enlarged picture.
    Picture,
    Back,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Help,
    Esc,
    Enter,
    Backspace,
    Tab {
        back: bool,
    },
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    /// Any key that writes something.
    Typed(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Stays,
    Closed,
}

/// A page and how far it is scrolled, in points of a window 720 points high.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Place {
    page: usize,
    scroll: f32,
    /// The page has the focus, not the contents list.
    inside: bool,
    /// Escape returns to the list only when it was used to enter this page.
    from_list: bool,
}

impl Place {
    fn top(page: usize) -> Self {
        Self {
            page,
            ..Default::default()
        }
    }

    fn inside(self) -> Self {
        Self {
            inside: true,
            ..self
        }
    }
}

/// A part of a page, from one heading to the next.
#[derive(Clone, Debug)]
struct Section {
    page: usize,
    /// The first name of its heading.
    name: String,
    heading: String,
    /// Heading, title of the page and text in the form that is compared.
    folded: [String; 3],
}

/// Points of one step with an arrow key or the wheel.
const STEP: f32 = 64.0;
const HISTORY: usize = 50;
const QUERY: usize = 40;

/// One command with the current keyboard and controller assignments.
#[derive(Clone, Debug)]
pub struct Control {
    pub effect: String,
    pub keys: Vec<String>,
    pub buttons: String,
}

/// The help while it is open.
#[derive(Debug, Default)]
pub struct Help {
    place: Place,
    /// Where one came from.
    before: Vec<Place>,
    query: String,
    found: Vec<usize>,
    chosen: usize,
    /// The page of the chosen result.
    preview: Place,
    /// The link or the picture that Enter opens.
    item: Option<usize>,
    /// The picture that fills the window.
    picture: Option<String>,
    /// The heading to show as soon as the page is laid out.
    heading: Option<String>,
    /// All parts of all pages, in one language.
    sections: Option<(Language, Vec<Section>)>,
    /// What opens the editor on this player's keyboard.
    editor_key: Option<String>,
    /// The controls belong to the screen that opened this exact section.
    controls: Option<(usize, Option<String>, Block)>,
    laid: Laid,
    /// Height of the part of the page that is seen, and of what can be scrolled.
    view: f32,
    limit: f32,
    contents: Contents,
}

/// The contents list. It scrolls when it has more pages than room.
#[derive(Clone, Copy, Debug, Default)]
struct Contents {
    scroll: f32,
    limit: f32,
    /// Bring the current line into view.
    reveal: bool,
}

/// The page about a screen, and a heading on it.
pub fn page_for(state: AppState) -> (&'static str, Option<&'static str>) {
    use AppState::*;
    match state {
        Splash | MainMenu | ConfirmQuit => ("getting-started", None),
        SingMenu => ("getting-started", Some("Sing")),
        ContestBreak => ("party", Some("People")),
        PartyMenu | SavedGame => ("getting-started", Some("Party")),
        ConfirmCopy => ("data", Some("Portable")),
        Medley => ("medley", None),
        Stats => ("statistics", None),
        Profiles => ("players", Some("Profiles")),
        PlayerSelect => ("players", None),
        ChallengeSetup | ChallengeRound | ChallengeTable | ConfirmChallengeExit => {
            ("challenge", None)
        }
        Party | ConfirmPartyExit => ("party", None),
        OpenMic => ("open-mic", None),
        Settings | ConfirmReset => ("settings", None),
        ConfirmCanti => ("settings", Some("Canti")),
        PitchTest => ("microphones", None),
        ModelTest => ("themes", Some("MeetCanti")),
        SongSelect => ("song-selection", None),
        Countdown | Gameplay | ConfirmExit => ("singing", None),
        Results => ("scoring", Some("Results")),
        Editor => ("editor", None),
        ConfirmEditor => ("editor", Some("SaveAndLeave")),
        Converter => ("editor", Some("Midi")),
        ChartCheck => ("editor", Some("ChartCheck")),
    }
}

/// The name of the heading about a setting. It is the same in every language.
pub fn heading_of(row: Row) -> String {
    format!("{row:?}")
}

/// The name of the heading above the settings of a category.
pub fn heading_of_category(category: crate::settings_page::Category) -> String {
    format!("Category-{category:?}")
}

impl Help {
    /// Open at a page and at one of its headings.
    pub fn new(page: &str, heading: Option<&str>) -> Self {
        let page = pages::index_of(page).unwrap_or(0);
        Self {
            place: Place::top(page).inside(),
            heading: heading.map(String::from),
            contents: Contents {
                reveal: true,
                ..Default::default()
            },
            ..Default::default()
        }
    }

    pub fn with_editor_key(mut self, key: Option<String>) -> Self {
        self.editor_key = key;
        self
    }

    /// The heading remains a valid link and search target. Its table comes
    /// before the first paragraph, picture or list, including for a deep link.
    pub fn with_controls(mut self, rows: Vec<Control>, gamepad: String) -> Self {
        use markdown::{Span, Style};
        let plain = |text: String| Span {
            text,
            style: Style::Plain,
            link: None,
        };
        let cell = |text: String| vec![plain(text)];
        let head = vec![
            cell(crate::i18n::tr("Effect").into()),
            cell(crate::i18n::tr("Key").into()),
            cell(gamepad),
        ];
        let rows = rows
            .into_iter()
            .map(|row| {
                let mut keys = Vec::new();
                for key in row.keys {
                    if !keys.is_empty() {
                        keys.push(plain(" ".into()));
                    }
                    keys.push(Span {
                        style: Style::Code,
                        ..plain(key)
                    });
                }
                vec![cell(row.effect), keys, cell(row.buttons)]
            })
            .collect();
        self.controls = Some((
            self.place.page,
            self.heading.clone(),
            Block::Table { head, rows },
        ));
        self
    }

    fn blocks(&self, page: usize, language: Language) -> Vec<Block> {
        let mut blocks = pages::at(page).blocks(language);
        if let Some((_, section, table)) =
            self.controls.as_ref().filter(|(index, ..)| *index == page)
        {
            let i = blocks
                .iter()
                .position(|block| match block {
                    Block::Heading { names, .. } => {
                        section.as_ref().is_none_or(|name| names.contains(name))
                    }
                    _ => false,
                })
                .unwrap_or(0);
            blocks.insert((i + 1).min(blocks.len()), table.clone());
        }
        let page = pages::at(page);
        let Some(key) = self.editor_key.as_ref().filter(|_| page.id == "keys") else {
            return blocks;
        };
        // Change just the key cap. A custom shortcut might contain Markdown.
        let original = crate::pad::keyboard_name("Ctrl+E", language, cfg!(target_os = "macos"));
        for block in &mut blocks {
            if let Block::Table { rows, .. } = block {
                for span in rows.iter_mut().flat_map(|row| &mut row[0]) {
                    if span.style == markdown::Style::Code && span.text == original {
                        span.text.clone_from(key);
                    }
                }
            }
        }
        blocks
    }

    /// What is typed into the search.
    pub fn query(&self) -> &str {
        &self.query
    }

    fn searching(&self) -> bool {
        !self.query.is_empty()
    }

    /// The page that is shown: the current one, or the chosen result.
    fn shown(&self) -> Place {
        if self.searching() && !self.found.is_empty() {
            self.preview
        } else {
            self.place
        }
    }

    fn shown_mut(&mut self) -> &mut Place {
        if self.searching() && !self.found.is_empty() {
            &mut self.preview
        } else {
            &mut self.place
        }
    }

    pub fn page(&self) -> &'static str {
        pages::at(self.shown().page).id
    }

    /// The pictures that the shown page needs.
    pub fn pictures(&self, language: Language) -> Vec<String> {
        let blocks = pages::at(self.shown().page).blocks(language);
        let names = blocks.into_iter().filter_map(|block| match block {
            Block::Picture { name, .. } => Some(name),
            _ => None,
        });
        names.collect()
    }

    /// Go to a page and remember where one was.
    fn go(&mut self, to: Place, heading: Option<String>) {
        let from = self.shown();
        self.before.push(from);
        if self.before.len() > HISTORY {
            self.before.remove(0);
        }
        self.arrive(to);
        self.heading = heading;
    }

    /// Show another page while the contents list has the focus. Nobody wants to go
    /// back through all pages that were passed on the way.
    fn walk(&mut self, page: usize) {
        self.arrive(Place::top(page));
    }

    fn arrive(&mut self, place: Place) {
        self.place = place;
        self.query.clear();
        self.found.clear();
        self.item = None;
        self.picture = None;
        self.heading = None;
        self.contents.reveal = true;
    }

    /// One step back. Returns whether there was one.
    fn back(&mut self) -> bool {
        if self.picture.take().is_some() {
            return true;
        }
        if self.searching() {
            let place = self.place;
            self.arrive(place);
            return true;
        }
        match self.before.pop() {
            Some(place) => {
                self.arrive(place);
                true
            }
            // From the page to the list, as in the settings.
            None if self.place.inside && self.place.from_list => {
                self.leave_page();
                true
            }
            None => false,
        }
    }

    fn leave_page(&mut self) {
        self.place.inside = false;
        self.item = None;
        self.contents.reveal = true;
    }

    pub fn key(&mut self, key: Key, language: Language) -> Outcome {
        match key {
            Key::Help => return Outcome::Closed,
            Key::Esc if !self.back() => return Outcome::Closed,
            Key::Esc => {}
            // An enlarged picture has no other keys.
            _ if self.picture.is_some() => {
                if matches!(key, Key::Enter | Key::Backspace) {
                    self.picture = None;
                }
            }
            Key::Backspace if self.searching() => {
                self.query.pop();
                self.search(language);
            }
            Key::Backspace => {
                self.back();
            }
            Key::Typed(' ') if !self.searching() => self.scroll(self.view * 0.85),
            Key::Typed(c) => {
                if !c.is_control() && self.query.chars().count() < QUERY {
                    self.query.push(c);
                    self.search(language);
                }
            }
            Key::Up | Key::Down if self.searching() => {
                self.choose(if key == Key::Up { -1 } else { 1 });
            }
            Key::Enter if self.searching() => self.open_found(self.chosen),
            Key::PageUp => self.scroll(-self.view * 0.85),
            Key::PageDown => self.scroll(self.view * 0.85),
            Key::Tab { back } => {
                if !self.searching() && !self.place.inside {
                    self.place.from_list = true;
                    self.place.inside = true;
                }
                self.next_item(back);
            }
            // In the search they would leave it by surprise.
            Key::Left | Key::Right if self.searching() => {}
            Key::Home if self.searching() || self.place.inside => self.scroll(f32::NEG_INFINITY),
            Key::End if self.searching() || self.place.inside => self.scroll(f32::INFINITY),
            // The page has the focus.
            Key::Enter if self.place.inside => {
                if let Some(item) = self.item {
                    self.open(item);
                }
            }
            Key::Up if self.place.inside => self.scroll(-STEP),
            Key::Down if self.place.inside => self.scroll(STEP),
            Key::Left if self.place.inside => self.leave_page(),
            Key::Right if self.place.inside => {}
            // The contents list has it.
            Key::Enter | Key::Right => {
                self.place.from_list = true;
                self.place.inside = true;
            }
            Key::Left => {}
            Key::Home => self.walk(0),
            Key::End => self.walk(pages::count() - 1),
            Key::Up => self.walk((self.place.page + pages::count() - 1) % pages::count()),
            Key::Down => self.walk((self.place.page + 1) % pages::count()),
        }
        Outcome::Stays
    }

    pub fn click(&mut self, target: Target) -> Outcome {
        match target {
            Target::Close => return Outcome::Closed,
            Target::Back if !self.back() => return Outcome::Closed,
            // The mouse takes the bar with `grab`.
            Target::Back | Target::Open | Target::Bar => {}
            Target::Page(page) => self.go(Place::top(page), None),
            Target::Found(found) => self.open_found(found),
            Target::Item(item) => self.open(item),
            Target::Picture => self.picture = None,
        }
        Outcome::Stays
    }

    pub fn wheel(&mut self, steps: i32, over_contents: bool) {
        if self.picture.is_some() {
            return;
        }
        let way = steps as f32 * STEP;
        if over_contents {
            let list = &mut self.contents;
            list.scroll = (list.scroll + way).clamp(0.0, list.limit);
        } else {
            self.scroll(way);
        }
    }

    /// Where the thumb begins and how long it is, as shares of its track. A page
    /// that is seen as a whole has none.
    fn thumb(&self) -> Option<[f32; 2]> {
        let seen = self.view / (self.limit + self.view).max(1.0);
        let way = self.shown().scroll / self.limit.max(1.0);
        (self.limit > 0.0).then(|| scroll_bar::thumb(way, seen))
    }

    /// The mouse takes the thumb, or the track beside it.
    pub fn grab(&mut self, track: Rect, y: f32) -> Option<Grab> {
        let (grab, beside) = Grab::new(track, self.thumb()?, y);
        if beside {
            self.drag(grab, y);
        }
        Some(grab)
    }

    /// The mouse has moved with the thumb.
    pub fn drag(&mut self, grab: Grab, y: f32) {
        if let Some([_, length]) = self.thumb() {
            let scroll = grab.way(y, length) * self.limit;
            self.shown_mut().scroll = scroll;
            self.item = None;
        }
    }

    fn scroll(&mut self, way: f32) {
        let limit = self.limit;
        let place = self.shown_mut();
        place.scroll = (place.scroll + way).clamp(0.0, limit);
        self.item = None;
    }

    /// The next link or picture, beginning with what is seen.
    fn next_item(&mut self, back: bool) {
        let items = &self.laid.items;
        if items.is_empty() {
            return;
        }
        let top = self.shown().scroll * self.laid.scale;
        let bottom = top + self.view * self.laid.scale;
        let next = match (self.item, back) {
            (Some(item), false) => (item + 1) % items.len(),
            (Some(item), true) => (item + items.len() - 1) % items.len(),
            (None, false) => items.iter().position(|item| item.top() >= top).unwrap_or(0),
            (None, true) => items
                .iter()
                .rposition(|item| item.top() < bottom)
                .unwrap_or(items.len() - 1),
        };
        // Bring it into view, a tall picture with its upper edge.
        let (above, below) = (items[next].top(), items[next].bottom());
        let margin = 24.0 * self.laid.scale;
        let scroll = if above - margin < top || below - above > bottom - top {
            above - margin
        } else if below + margin > bottom {
            below + margin - (bottom - top)
        } else {
            top
        };
        let (scroll, limit) = (scroll / self.laid.scale, self.limit);
        self.shown_mut().scroll = scroll.clamp(0.0, limit);
        self.item = Some(next);
    }

    /// Follow a link or enlarge a picture.
    fn open(&mut self, item: usize) {
        let Some(item) = self.laid.items.get(item) else {
            return;
        };
        match item.goal.clone() {
            Goal::Picture(name) => self.picture = Some(name),
            Goal::Link(link) => {
                if let Some((page, heading)) = pages::goal(self.shown().page, &link) {
                    self.go(Place::top(page).inside(), heading.map(String::from));
                }
            }
        }
    }

    fn open_found(&mut self, found: usize) {
        self.chosen = found;
        if let Some(section) = self.section(found) {
            let (page, name) = (section.page, section.name.clone());
            // Back leads to where the search began, not to the last preview.
            self.preview = self.place;
            self.go(Place::top(page).inside(), Some(name));
        }
    }

    fn section(&self, found: usize) -> Option<&Section> {
        let (_, sections) = self.sections.as_ref()?;
        sections.get(*self.found.get(found)?)
    }

    fn choose(&mut self, step: i32) {
        let count = self.found.len();
        if count > 0 {
            self.chosen = (self.chosen as i32 + step).rem_euclid(count as i32) as usize;
            self.show_chosen();
        }
    }

    fn show_chosen(&mut self) {
        self.item = None;
        self.contents.reveal = true;
        if let Some(section) = self.section(self.chosen) {
            let (page, name) = (section.page, section.name.clone());
            self.preview = Place::top(page);
            self.heading = Some(name);
        }
    }

    /// Find all parts that have every word of the query. The best place for a
    /// word is a heading, then the title of the page, then the text.
    fn search(&mut self, language: Language) {
        // The page of the keys speaks every language.
        if self.sections.as_ref().map(|(own, _)| *own) != Some(language) {
            self.sections = Some((language, sections(self, language)));
        }
        let query = fold(&self.query);
        let words: Vec<&str> = query.split_whitespace().collect();
        let Some((_, sections)) = &self.sections else {
            return;
        };
        let mut found: Vec<(usize, usize)> = Vec::new();
        for (index, section) in sections.iter().enumerate().filter(|_| !words.is_empty()) {
            let rank = |word: &&str| section.folded.iter().position(|text| text.contains(*word));
            let ranks: Option<Vec<usize>> = words.iter().map(rank).collect();
            if let Some(ranks) = ranks {
                found.push((ranks.into_iter().sum(), index));
            }
        }
        found.sort();
        self.found = found.into_iter().map(|(_, index)| index).collect();
        self.chosen = 0;
        self.heading = None;
        self.show_chosen();
    }
}

/// All pages, cut at their headings.
fn sections(help: &Help, language: Language) -> Vec<Section> {
    let mut sections = Vec::new();
    for (index, page) in pages::all().enumerate() {
        let title = page.title(language);
        let mut texts: Vec<(String, String, String)> = Vec::new();
        for block in help.blocks(index, language) {
            if let Block::Heading { text, names, .. } = &block {
                texts.push((names[0].clone(), plain(text), String::new()));
                continue;
            }
            if let Some((_, _, text)) = texts.last_mut() {
                for part in words_of(&block) {
                    text.push_str(&fold(&part));
                    text.push(' ');
                }
            }
        }
        sections.extend(texts.into_iter().map(|(name, heading, text)| Section {
            page: index,
            folded: [fold(&heading), fold(&title), text],
            name,
            heading,
        }));
    }
    sections
}

fn words_of(block: &Block) -> Vec<String> {
    match block {
        Block::Heading { text, .. } | Block::Paragraph(text) | Block::Small(text) => {
            vec![plain(text)]
        }
        Block::List(items) => items.iter().map(|item| plain(&item.text)).collect(),
        Block::Table { head, rows } => {
            let cells = rows.iter().flatten().chain(head);
            cells.map(|cell| plain(cell)).collect()
        }
        Block::Note(texts) => texts.iter().map(|text| plain(text)).collect(),
        Block::Code(lines) => lines.clone(),
        // What it shows stands beside it.
        Block::Picture { .. } => Vec::new(),
    }
}
