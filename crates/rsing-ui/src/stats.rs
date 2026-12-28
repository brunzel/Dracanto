//! Pure statistics navigation and bounded table presentation.
use crate::{
    pointer::{Action, HitRegion},
    starlight,
};
use rsing_library::stats::{Cell, Page, Query, View, PAGE_SIZE};
use rsing_render::*;

mod charts;
mod view;
pub use view::draw;

/// A page that the bar on the left leads to.
pub struct Entry {
    pub view: View,
    name: &'static str,
    icon: &'static str,
    /// Whether a new group begins here.
    first: bool,
}
const fn entry(view: View, name: &'static str, icon: &'static str, first: bool) -> Entry {
    Entry {
        view,
        name,
        icon,
        first,
    }
}
pub const ENTRIES: [Entry; 11] = [
    entry(View::Overview, "Overview", "waveform", false),
    entry(View::Highscores, "Song records", "trophy", true),
    // Only after an import.
    entry(View::Imported, "Results from UltraStar", "star", false),
    entry(View::Songs, "Most sung", "music_note", true),
    entry(View::Artists, "Artists", "disc", false),
    entry(View::NeverSung, "Never sung", "search", false),
    entry(View::WithVideo, "With video", "play", false),
    entry(View::Players, "Singing stars", "users", true),
    entry(View::Averages, "Best average", "sparkle", false),
    entry(View::Party, "Challenge", "crown", true),
    entry(View::History, "History", "playlist", false),
];
/// Id of the button that opens the results from UltraStar.
pub const ULTRASTAR: usize = 40;
/// Id of the button that leaves the details of a row.
pub const BACK: usize = 41;
/// The bar on the left, and where everything else begins and ends.
const RAIL: [f32; 4] = [36.0, 24.0, 236.0, 640.0];
const LEFT: f32 = 292.0;
const RIGHT: f32 = 1244.0;
/// Most pages are read within a few frames. So long the last one stays, and
/// nothing says that a page is loading.
const PATIENCE_MS: f64 = 300.0;

#[derive(Clone, Default)]
pub struct StatsState {
    pub query: Query,
    pub page: Page,
    pub tab: usize,
    pub focus: usize,
    pub selected: usize,
    pub loading: bool,
    /// Why reading failed. Players see a general text instead.
    pub error: Option<String>,
    pub generation: u64,
    pub days: usize,
    /// Whether there are results from UltraStar.
    pub imported: bool,
    pub filters_open: bool,
    pub adjusting: bool,
    pub sort_focus: usize,
    pub history: Vec<(Query, usize, usize, String)>,
    pub detail_label: String,
    /// How long the page has been loading.
    pub waited_ms: f64,
    /// What was shown when the last page had arrived.
    settled: Option<Box<StatsState>>,
}
impl StatsState {
    pub fn wait(&mut self, dt_ms: f64) {
        if self.loading {
            self.waited_ms += dt_ms;
        }
    }
    fn patient(&self) -> bool {
        self.loading && self.waited_ms < PATIENCE_MS
    }
    /// What stays on the screen while the next page is read, and whether that
    /// one belongs to the same place. Then only the rows are old.
    fn last(&self) -> Option<(StatsState, bool)> {
        let last = self.settled.as_deref().filter(|_| self.patient())?;
        let place = |state: &Self| (state.query.view, state.tab, state.history.len());
        let same = place(last) == place(self);
        let mut last = last.clone();
        last.filters_open = self.filters_open;
        last.adjusting = same && self.adjusting;
        last.selected = self.selected;
        last.sort_focus = self.sort_focus;
        // The focus is in the new place already.
        last.focus = if same { self.focus } else { usize::MAX };
        Some((last, same))
    }
    /// The entries of the bar on the left by their place in [`ENTRIES`].
    pub fn entries(&self) -> impl Iterator<Item = usize> + '_ {
        let shown = |i: &usize| ENTRIES[*i].view != View::Imported || self.imported;
        (0..ENTRIES.len()).filter(shown)
    }
    /// Where the entry stands.
    fn entry_rect(&self, index: usize) -> [f32; 4] {
        let before = self.entries().take_while(|i| *i < index).count();
        let groups = ENTRIES[..=index].iter().filter(|entry| entry.first).count();
        let y = 84.0 + before as f32 * 41.0 + groups as f32 * 13.0;
        [RAIL[0] + 10.0, y, RAIL[2] - 20.0, 37.0]
    }
    /// Open the entry of the bar with this page.
    pub fn show(&mut self, view: View) {
        self.tab(ENTRIES.iter().position(|e| e.view == view).unwrap_or(0));
    }
    /// Whether there is anything from UltraStar. Returns whether the page has to
    /// be read again, because it showed what has just been removed.
    pub fn set_imported(&mut self, imported: bool) -> bool {
        self.imported = imported;
        let gone = !imported && self.query.view == View::Imported;
        if gone {
            self.show(View::Highscores);
        }
        gone
    }
    /// The page with everything that came from UltraStar.
    pub fn show_imported(&mut self) {
        self.imported = true;
        self.show(View::Imported);
        self.reset_filters();
    }
    pub fn overview(&self) -> bool {
        self.query.view == View::Overview
    }
    pub fn player_detail(&self) -> bool {
        self.query.view == View::PlayerScores
            || self
                .history
                .iter()
                .any(|(q, _, _, _)| matches!(q.view, View::Players | View::Averages | View::Party))
    }
    pub fn filters_active(&self) -> bool {
        !self.query.search.is_empty()
            || !self.query.category.is_empty()
            || (!self.query.player.is_empty() && !self.player_detail())
            || !self.query.difficulty.is_empty()
            || !self.query.mode.is_empty()
            || self.query.version != rsing_library::stats::SCORING_VERSION
            || self.days > 0
    }
    pub fn reset_filters(&mut self) {
        self.adjusting = false;
        let keep_player = self.player_detail();
        let q = &mut self.query;
        q.search.clear();
        q.category.clear();
        if !keep_player {
            q.player.clear();
        }
        q.difficulty.clear();
        q.mode.clear();
        q.version = rsing_library::stats::SCORING_VERSION;
        q.since = 0;
        q.until = i64::MAX;
        q.page = 0;
        q.completed_only = false;
        self.days = 0;
        self.selected = 0;
    }
    /// Whether the overview has something to show.
    fn has_charts(&self) -> bool {
        self.overview() && self.error.is_none() && !self.page.charts.activity.is_empty()
    }
    /// Whether the line with the progress of a singer stands above the table.
    fn has_progress(&self) -> bool {
        !self.overview() && !self.filters_open && self.page.charts.progress.len() > 1
    }
    /// Shared authored bounds for drawing, focus traversal and mouse targets.
    pub fn controls(&self) -> Vec<(usize, [f32; 4])> {
        let mut controls = vec![(0, self.entry_rect(self.tab))];
        if !self.history.is_empty() {
            controls.push((BACK, [LEFT, 26.0, 44.0, 38.0]));
        }
        if self.overview() {
            if self.filters_active() {
                controls.push((15, [784.0, 28.0, 240.0, 38.0]));
            }
            controls.push((5, [1034.0, 28.0, 210.0, 38.0]));
            if self.has_charts() {
                controls.extend([(23, charts::ACTIVITY), (25, charts::POINTS)]);
                controls.extend((0..3).map(|i| (20 + i, charts::top(i))));
            }
        } else {
            controls.extend([
                (1, [LEFT, 100.0, 390.0, 38.0]),
                (5, [692.0, 100.0, 176.0, 38.0]),
                (14, [878.0, 100.0, 156.0, 38.0]),
            ]);
            // Nothing to reset is no button.
            if self.filters_active() {
                controls.push((15, [1044.0, 100.0, 200.0, 38.0]));
            }
            if self.filters_open {
                controls.extend([
                    (2, [LEFT, 148.0, 206.0, 38.0]),
                    (3, [508.0, 148.0, 180.0, 38.0]),
                    (4, [698.0, 148.0, 140.0, 38.0]),
                    (6, [848.0, 148.0, 90.0, 38.0]),
                    (16, [948.0, 148.0, 150.0, 38.0]),
                    (8, [1108.0, 148.0, 136.0, 38.0]),
                ]);
            }
            // These pages are about songs, not about performances.
            if self.query.view.of_library() {
                controls.retain(|(id, _)| !matches!(id, 3..=6 | 16));
            }
            if !self.query.player.is_empty()
                && matches!(self.query.view, View::History | View::PlayerScores)
            {
                controls.push((19, [964.0, 28.0, 280.0, 38.0]));
            }
            if matches!(self.query.view, View::Party | View::Tournaments) {
                if self.query.view == View::Party {
                    controls.push((9, [784.0, 28.0, 250.0, 38.0]));
                }
                controls.push((10, [1044.0, 28.0, 200.0, 38.0]));
            }
            let top = self.table_top();
            if !self.page.headers.is_empty() {
                controls.push((13, [LEFT, top, RIGHT - LEFT, 37.0]));
            }
            if !self.page.rows.is_empty() && !self.loading && self.error.is_none() {
                let rows = [LEFT, top + 39.0, RIGHT - LEFT, view::ROWS_END - top - 39.0];
                controls.push((7, rows));
            }
            if self.query.page > 0 {
                controls.push((17, [LEFT, 629.0, 50.0, 35.0]));
            }
            if (self.query.page + 1) * PAGE_SIZE < self.page.total {
                controls.push((18, [RIGHT - 50.0, 629.0, 50.0, 35.0]));
            }
        }
        if self.error.is_some() {
            controls.push((11, [643.0, 440.0, 250.0, 42.0]));
        }
        controls.push((ULTRASTAR, [RAIL[0] + 10.0, 614.0, RAIL[2] - 20.0, 40.0]));
        controls
    }
    pub fn table_top(&self) -> f32 {
        if self.filters_open {
            198.0
        } else if self.has_progress() {
            charts::PROGRESS[1] + charts::PROGRESS[3] + 10.0
        } else {
            150.0
        }
    }
    pub fn focus_next(&mut self, delta: i32) {
        self.adjusting = false;
        let controls = self.controls();
        let index = controls.iter().position(|c| c.0 == self.focus).unwrap_or(0);
        self.focus = controls[(index as i32 + delta).rem_euclid(controls.len() as i32) as usize].0;
    }
    /// Returns whether another page has to be read.
    pub fn navigate(&mut self, direction: crate::navigation::Direction) -> bool {
        self.adjusting = false;
        use crate::navigation::Direction::*;
        let controls = self.controls();
        let there = |id: usize| controls.iter().any(|c| c.0 == id);
        // The bar on the left is a list of its own. What it names opens at once.
        match (self.focus, direction) {
            (0, Up | Down) => {
                let last = self.entries().last() == Some(self.tab);
                if last && matches!(direction, Down) {
                    self.focus = ULTRASTAR;
                    return false;
                }
                let old = self.tab;
                self.step(if matches!(direction, Up) { -1 } else { 1 });
                return self.tab != old;
            }
            (ULTRASTAR, Up) => self.focus = 0,
            (0 | ULTRASTAR, Right) => {
                let target = [7, 23, 11, 1, 5].into_iter().find(|id| there(*id));
                self.focus = target.unwrap_or(self.focus);
            }
            (0 | ULTRASTAR, _) => {}
            (7, Down) if self.selected + 1 < self.page.rows.len() => self.move_row(1),
            (7, Up) if self.selected > 0 => self.move_row(-1),
            _ => {
                let content = controls.iter().filter(|c| !matches!(c.0, 0 | ULTRASTAR));
                let (ids, rects): (Vec<_>, Vec<_>) = content
                    .map(|(id, r)| (*id, Rect::new(r[0], r[1], r[2], r[3])))
                    .unzip();
                let index = ids.iter().position(|id| *id == self.focus).unwrap_or(0);
                let next = crate::navigation::neighbor(&rects, index, direction);
                self.focus = if next == index && matches!(direction, Left) {
                    0
                } else {
                    ids[next]
                };
            }
        }
        false
    }
    /// The entry above or below, without a jump from one end to the other.
    fn step(&mut self, delta: i32) {
        let entries: Vec<usize> = self.entries().collect();
        let here = entries.iter().position(|i| *i == self.tab).unwrap_or(0);
        let next = (here as i32 + delta).clamp(0, entries.len() as i32 - 1) as usize;
        if next != here {
            self.tab(entries[next]);
        }
    }
    pub fn refresh(&mut self) -> (u64, Query) {
        if self.days > 0 {
            self.query.until = rsing_library::stats::now() + 1;
            self.query.since = self.query.until
                - if self.days == 1 {
                    30 * 86400
                } else {
                    7 * 86400
                };
        }
        self.generation += 1;
        if !self.loading {
            self.waited_ms = 0.0;
        }
        self.loading = true;
        self.error = None;
        (self.generation, self.query.clone())
    }
    pub fn accept(&mut self, id: u64, result: Result<Page, String>) -> bool {
        if id != self.generation {
            return false;
        }
        self.loading = false;
        match result {
            Ok(page) => {
                self.page = page;
                self.sort_focus = self
                    .sort_focus
                    .min(self.page.headers.len().saturating_sub(1));
                self.selected = self.selected.min(self.page.rows.len().saturating_sub(1));
                if !self.controls().iter().any(|c| c.0 == self.focus) {
                    self.focus = if !self.overview() && !self.page.rows.is_empty() {
                        7
                    } else {
                        0
                    };
                }
                self.settled = None;
                self.settled = Some(Box::new(self.clone()));
            }
            Err(e) => self.error = Some(e),
        }
        true
    }
    pub fn tab(&mut self, index: usize) {
        self.adjusting = false;
        self.query.sort_column = None;
        self.tab = index % ENTRIES.len();
        self.query.reverse = false;
        self.focus = 0;
        self.query.view = ENTRIES[self.tab].view;
        self.query.song.clear();
        self.query.player.clear();
        self.query.tournament.clear();
        self.query.attempt.clear();
        self.query.page = 0;
        self.selected = 0;
        self.history.clear();
        self.detail_label.clear();
    }
    pub fn cycle(&mut self, delta: i32) {
        match self.focus {
            3 => cycle(
                &mut self.query.difficulty,
                &["", "easy", "medium", "hard", "mixed"],
                delta,
            ),
            4 => cycle(&mut self.query.mode, &["", "sing", "challenge"], delta),
            5 => {
                self.days = (self.days as i32 + delta).rem_euclid(3) as usize;
                self.query.until = if self.days == 0 {
                    i64::MAX
                } else {
                    rsing_library::stats::now() + 1
                };
                self.query.since = match self.days {
                    1 => self.query.until - 30 * 86400,
                    2 => self.query.until - 7 * 86400,
                    _ => 0,
                };
            }
            6 => {
                self.query.version = (self.query.version + delta as i64)
                    .clamp(0, rsing_library::stats::LATEST_SCORING_VERSION)
            }
            _ => {}
        }
        self.query.page = 0;
        self.selected = 0;
    }
    pub fn type_char(&mut self, c: char) {
        if c.is_control() {
            return;
        }
        let target = if self.focus == 2 {
            &mut self.query.category
        } else {
            self.focus = 1;
            &mut self.query.search
        };
        if target.chars().count() < 128 {
            target.push(c);
        }
        self.query.page = 0;
        self.selected = 0;
    }
    pub fn backspace(&mut self) {
        if self.focus == 2 {
            self.query.category.pop();
        } else {
            self.query.search.pop();
        }
        self.query.page = 0;
        self.selected = 0;
    }
    pub fn move_row(&mut self, delta: i32) {
        self.adjusting = false;
        if self.overview() || self.loading || self.error.is_some() {
            return;
        }
        self.focus = 7;
        self.selected = (self.selected as i32 + delta)
            .clamp(0, self.page.rows.len().saturating_sub(1) as i32)
            as usize;
    }
    pub fn paginate(&mut self, delta: i32) {
        let max = self.page.total.saturating_sub(1) / PAGE_SIZE;
        self.query.page = (self.query.page as i64 + delta as i64).clamp(0, max as i64) as usize;
        self.selected = 0;
    }
    pub fn open(&mut self) -> bool {
        if self.loading || self.error.is_some() {
            return false;
        }
        let Some(row) = self.page.rows.get(self.selected) else {
            return false;
        };
        if row.key.is_empty() {
            return false;
        }
        if self.history.len() == 8 {
            self.history.remove(0);
        }
        self.history.push((
            self.query.clone(),
            self.selected,
            self.focus,
            self.detail_label.clone(),
        ));
        let artists = self.query.view == View::Artists;
        self.detail_label = self
            .page
            .headers
            .iter()
            .position(|h| matches!(*h, "Song" | "Player") || (artists && *h == "Artist"))
            .and_then(|i| row.cells.get(i))
            .map(Cell::text)
            .unwrap_or_default();
        match self.query.view {
            View::Songs | View::Highscores
                if self.query.song.is_empty() || self.query.view == View::Songs =>
            {
                self.query.song = row.key.clone();
                self.query.view = if self.query.view == View::Highscores {
                    View::History
                } else {
                    View::Highscores
                };
            }
            View::Artists => {
                self.query.search = self.detail_label.clone();
                self.query.view = View::Songs;
            }
            View::WithVideo | View::Imported => {
                self.query.song = row.key.clone();
                self.query.view = View::Highscores;
            }
            View::Players | View::Averages | View::Party => {
                self.query.player = row.key.clone();
                self.query.view = if self.query.view == View::Party {
                    View::Tournaments
                } else {
                    View::History
                };
            }
            View::Tournaments => {
                self.query.tournament = row.key.clone();
                self.query.view = View::Standings;
            }
            View::Standings => {
                self.query.player = row.key.clone();
                self.query.view = View::History;
            }
            View::Attempt | View::PlayerScores => {
                self.history.pop();
                return false;
            }
            _ => {
                self.query.attempt = row.key.clone();
                self.query.view = View::Attempt;
                // Everyone who sang along, not only the player looked up.
                self.query.player.clear();
                self.query.search.clear();
                self.query.difficulty.clear();
            }
        }
        self.query.sort_column = None;
        self.query.reverse = false;
        self.query.page = 0;
        self.selected = 0;
        self.focus = 7;
        true
    }
    pub fn back(&mut self) -> bool {
        if let Some((q, row, focus, label)) = self.history.pop() {
            self.query = q;
            self.selected = row;
            self.focus = focus;
            self.detail_label = label;
            true
        } else {
            false
        }
    }
    pub fn tournaments(&mut self) {
        if self.query.view == View::Tournaments {
            return;
        }
        if self.history.len() == 8 {
            self.history.remove(0);
        }
        self.history.push((
            self.query.clone(),
            self.selected,
            self.focus,
            self.detail_label.clone(),
        ));
        self.query.sort_column = None;
        self.query.view = View::Tournaments;
        self.query.page = 0;
        self.selected = 0;
    }
}
fn cycle(value: &mut String, choices: &[&str], delta: i32) {
    let index = choices.iter().position(|s| s == value).unwrap_or(0);
    *value = choices[(index as i32 + delta).rem_euclid(choices.len() as i32) as usize].into();
}

pub struct Canvas<'a> {
    pub gpu: &'a Gpu,
    pub text: &'a mut TextRenderer,
    pub list: &'a mut DrawList,
    pub hits: &'a mut Vec<HitRegion>,
    pub scale: f32,
    pub left: f32,
}
impl Canvas<'_> {
    pub fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::new(
            self.left + x * self.scale,
            y * self.scale,
            w * self.scale,
            h * self.scale,
        )
    }
    pub fn label(&mut self, value: &str, x: f32, y: f32, size: f32, width: f32, color: Color) {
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
    /// Focus has an outline; numeric editing fills the control and its arrows.
    pub fn stepper(
        &mut self,
        value: &str,
        r: [f32; 4],
        actions: [Action; 3],
        active: bool,
        editing: bool,
    ) {
        let [x, y, w, h] = r;
        let [decrease, activate, increase] = actions;
        let editing = active && editing;
        for (bounds, action, icon) in [
            ([x + h + 8.0, y, w - 2.0 * h - 16.0, h], activate, None),
            ([x, y, h, h], decrease, Some("arrow_left")),
            ([x + w - h, y, h, h], increase, Some("arrow_right")),
        ] {
            let [bx, by, bw, bh] = bounds;
            let rect = self.rect(bx, by, bw, bh);
            let s = self.scale;
            if active && icon.is_none() {
                crate::motion::mark_focus(action, rect, 8.0 * s);
            }
            if editing {
                self.list
                    .glow_rrect(rect.x, rect.y, rect.w, rect.h, 8.0 * s, ACCENT2, 0.25);
            }
            self.list.rrect(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                8.0 * s,
                if editing { ACCENT2 } else { SURFACE },
            );
            self.list.rrect_stroke(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                8.0 * s,
                if editing { 2.0 * s } else { s },
                if editing {
                    ACCENT2
                } else if active {
                    ACCENT
                } else {
                    PANEL_BORDER
                },
            );
            let ink = if editing {
                SCRIM
            } else if active {
                ACCENT
            } else {
                TEXT
            };
            if let Some(icon) = icon {
                let size = if editing { 26.0 } else { 18.0 } * s;
                draw_icon(
                    self.list,
                    icon,
                    Rect::new(
                        rect.centerx() - size / 2.0,
                        rect.centery() - size / 2.0,
                        size,
                        size,
                    ),
                    ink,
                );
            } else {
                starlight::button_content(
                    self.text,
                    self.gpu,
                    self.list,
                    value,
                    rect,
                    FontSpec::body(17.0 * s),
                    ink,
                    None,
                );
            }
            self.hits.push(HitRegion::new(rect, action));
        }
    }
    pub fn button(&mut self, value: &str, r: [f32; 4], action: Action, active: bool) {
        let [x, y, w, h] = r;
        let rect = self.rect(x, y, w, h);
        if active {
            crate::motion::mark_focus(action, rect, 8.0 * self.scale);
        }
        self.list
            .rrect(rect.x, rect.y, rect.w, rect.h, 8.0 * self.scale, SURFACE);
        self.list.rrect_stroke(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            8.0 * self.scale,
            self.scale,
            if active { ACCENT } else { PANEL_BORDER },
        );
        starlight::button_content(
            self.text,
            self.gpu,
            self.list,
            value,
            rect,
            FontSpec::body(17.0 * self.scale),
            if active { ACCENT } else { TEXT },
            None,
        );
        self.hits.push(HitRegion::new(rect, action));
    }
}
#[cfg(test)]
mod tests {
    use super::view::{description, starts_part};
    use super::*;
    /// A table with one row, or the numbers of the overview.
    fn arrived(name: &str) -> Page {
        Page {
            headers: vec!["Song"],
            rows: vec![rsing_library::stats::Row {
                key: "key".into(),
                cells: vec![Cell::Text(name.into())],
            }],
            total: 1,
            ..Default::default()
        }
    }
    #[test]
    fn the_last_page_stays_until_the_next_one_is_there() {
        let mut ui = StatsState::default();
        ui.tab(1);
        let (id, _) = ui.refresh();
        assert!(ui.last().is_none() && ui.patient(), "nothing to keep yet");
        assert!(ui.accept(id, Ok(arrived("one"))));
        assert!(ui.last().is_none());
        // Another tab: everything below the tabs is still the old one.
        ui.tab(2);
        let (id, _) = ui.refresh();
        let (last, same) = ui.last().unwrap();
        assert_eq!(
            (last.query.view, last.tab, same),
            (View::Highscores, 1, false)
        );
        assert!(!last.loading && last.controls().iter().all(|c| c.0 != last.focus));
        assert_eq!(last.page.rows[0].cells[0].text(), "one");
        assert!(ui.accept(id, Ok(arrived("two"))));
        assert!(ui.last().is_none());
        // The same place with other rows keeps its focus and its controls.
        ui.type_char('a');
        ui.refresh();
        let (last, same) = ui.last().unwrap();
        assert!(same);
        assert_eq!((last.focus, last.page.rows.len()), (1, 1));
        // A page that takes long says so.
        ui.wait(PATIENCE_MS);
        assert!(ui.last().is_none() && ui.loading && !ui.patient());
        // A key that is held down starts no new patience.
        ui.tab(3);
        ui.refresh();
        assert!(!ui.patient());
    }
    #[test]
    fn nothing_but_the_tab_changes_while_a_page_is_read() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::embedded_only();
        let mut drawn = |ui: &StatsState| {
            let (mut list, mut hits) = (DrawList::new(), Vec::new());
            draw(ui, &gpu, &mut text, &mut list, 1280.0, 720.0, &mut hits);
            (list.items.len(), hits)
        };
        let mut ui = StatsState::default();
        let (id, _) = ui.refresh();
        ui.accept(id, Ok(Page::default()));
        for tab in [1, 3, 7, 0, 9] {
            let (before, _) = drawn(&ui);
            ui.tab(tab);
            let (id, _) = ui.refresh();
            let (during, hits) = drawn(&ui);
            assert_eq!(during, before, "tab {tab}");
            // The tabs can be clicked, the old rows and buttons can not.
            assert!(hits
                .iter()
                .all(|hit| matches!(hit.action, Action::Stats(0 | ULTRASTAR, _))));
            assert_eq!(hits.len(), ui.entries().count() + 1);
            ui.accept(id, Ok(arrived("song")));
        }
    }
    #[test]
    fn resetting_filters_preserves_the_player_whose_details_are_open() {
        let mut ui = StatsState::default();
        ui.show(View::Players);
        ui.page = Page {
            headers: vec!["Player"],
            rows: vec![rsing_library::stats::Row {
                key: "player-id".into(),
                cells: vec![Cell::Text("Singer".into())],
            }],
            ..Default::default()
        };
        assert!(ui.open());
        ui.query.difficulty = "hard".into();
        ui.reset_filters();
        assert_eq!(ui.query.player, "player-id");
        assert_eq!(ui.detail_label, "Singer");
        assert!(!ui.filters_active());
        ui.query.view = View::PlayerScores;
        ui.reset_filters();
        assert_eq!(ui.query.player, "player-id");
    }
    #[test]
    fn every_page_has_its_place_in_the_bar_and_leads_to_details() {
        let row = |key: &str| rsing_library::stats::Row {
            key: key.into(),
            cells: vec![Cell::Text("1".into()), Cell::Text("Name".into())],
        };
        let mut ui = StatsState::default();
        assert!(ui.entries().all(|i| ENTRIES[i].view != View::Imported));
        assert_eq!(ui.entries().count(), ENTRIES.len() - 1);
        ui.imported = true;
        assert_eq!(ui.entries().count(), ENTRIES.len());
        let ends: Vec<_> = (0..ENTRIES.len())
            .map(|i| ui.entry_rect(i))
            .map(|r| (r[1], r[1] + r[3]))
            .collect();
        assert!(ends.windows(2).all(|pair| pair[0].1 < pair[1].0));
        let button = *ui.controls().last().unwrap();
        assert_eq!(button.0, ULTRASTAR);
        assert!(ends.last().unwrap().1 < button.1[1]);

        // A search goes along to the next page.
        ui.query.search = "a".into();
        ui.show(View::Artists);
        assert_eq!((ui.query.view, ui.focus), (View::Artists, 0));
        assert_eq!(ui.query.search, "a");
        ui.page = Page {
            headers: vec!["Rank", "Artist"],
            rows: vec![row("Name")],
            ..Default::default()
        };
        let leaves = |ui: &StatsState| ui.controls().iter().any(|c| c.0 == BACK);
        assert!(!leaves(&ui));
        assert!(ui.open());
        assert_eq!(ui.query.view, View::Songs);
        assert_eq!(ui.query.search, "Name");
        assert!(leaves(&ui), "details can be left with the mouse");
        assert!(ui.back());
        assert_eq!(
            (ui.query.view, ui.query.search.as_str()),
            (View::Artists, "a")
        );

        ui.show(View::WithVideo);
        ui.page.headers = vec!["Song", "Artist"];
        // Filters about performances mean nothing here, and disappear.
        ui.filters_open = true;
        let controls: Vec<usize> = ui.controls().iter().map(|c| c.0).collect();
        assert!(controls.contains(&2) && !controls.contains(&3) && !controls.contains(&5));
        ui.page.rows = vec![row("")];
        assert!(!ui.open(), "nobody has sung it");
        ui.page.rows = vec![row("song-key")];
        assert!(ui.open());
        assert_eq!(
            (ui.query.view, ui.query.song.as_str()),
            (View::Highscores, "song-key")
        );

        ui.show(View::Averages);
        ui.page.headers = vec!["Rank", "Player"];
        ui.page.rows = vec![row("player-id")];
        assert!(ui.open());
        assert_eq!(
            (ui.query.view, ui.query.player.as_str()),
            (View::History, "player-id")
        );
        assert!(ui.player_detail());
    }
    #[test]
    fn up_and_down_in_the_bar_open_pages_and_right_leads_into_them() {
        use crate::navigation::Direction::*;
        let mut ui = StatsState::default();
        assert!(!ui.navigate(Up) && ui.overview(), "the bar ends here");
        assert!(ui.navigate(Down));
        assert_eq!(ui.query.view, View::Highscores);
        // Without an import there is nothing between the records and the songs.
        assert!(ui.navigate(Down));
        assert_eq!(ui.query.view, View::Songs);
        assert!(ui.navigate(Up));
        ui.page = arrived("one");
        assert!(!ui.navigate(Right));
        assert_eq!(ui.focus, 7);
        ui.navigate(Left);
        assert_eq!(ui.focus, 0);
        ui.show(View::History);
        assert!(!ui.navigate(Down));
        assert_eq!((ui.focus, ui.query.view), (ULTRASTAR, View::History));
        ui.navigate(Down);
        assert_eq!(ui.focus, ULTRASTAR);
        ui.navigate(Up);
        assert_eq!((ui.focus, ui.query.view), (0, View::History));
    }
    #[test]
    fn what_was_removed_is_no_longer_shown() {
        let mut ui = StatsState::default();
        ui.show_imported();
        assert_eq!(ui.query.view, View::Imported);
        assert!(!ui.set_imported(true));
        assert!(ui.set_imported(false));
        assert_eq!(ui.query.view, View::Highscores);
        assert!(!ui.set_imported(false));
    }
    #[test]
    fn players_never_read_the_technical_cause_of_an_error() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::embedded_only();
        for tab in [0, 1] {
            let mut drawn = |cause: &str| {
                let mut ui = StatsState::default();
                ui.tab(tab);
                ui.error = Some(cause.into());
                let mut list = DrawList::new();
                draw(&ui, &gpu, &mut text, &mut list, 1280.0, 720.0, &mut vec![]);
                list.items.len()
            };
            assert_eq!(drawn(""), drawn("database disk image is malformed"));
        }
    }
    /// Numbers for all charts of the overview.
    fn overview_page() -> Page {
        use rsing_library::stats::charts::{Column, Date, Share};
        use rsing_library::stats::Spotlight;
        let share = Share {
            here: 3,
            ultrastar: 2,
        };
        let mut page = Page {
            summary: vec![("Song plays", 3), ("Finished", 0)],
            highlights: vec![vec![Spotlight::default(); 5]; 3],
            ..Default::default()
        };
        page.charts.activity = (2020..2026)
            .map(|year| Column {
                date: Date {
                    year,
                    ..Default::default()
                },
                results: share,
            })
            .collect();
        page.charts.points = [share; 10];
        page
    }
    #[test]
    fn visible_controls_are_reachable_without_hidden_filter_stops() {
        use crate::navigation::Direction::*;
        for (tab, entry) in ENTRIES.iter().enumerate() {
            for expanded in [false, true] {
                let mut ui = StatsState::default();
                ui.tab(tab);
                ui.filters_open = expanded;
                ui.page = Page {
                    headers: vec!["Song"],
                    total: 25,
                    rows: vec![rsing_library::stats::Row::default(); 10],
                    ..Default::default()
                };
                if tab == 0 {
                    ui.page = overview_page();
                }
                let controls = ui.controls();
                for &(id, _) in &controls {
                    assert_eq!(ui.focus, id);
                    ui.focus_next(1);
                }
                assert_eq!(ui.focus, 0);
                ui.focus_next(-1);
                assert_eq!(ui.focus, controls.last().unwrap().0);
                let of_library = entry.view.of_library();
                let difficulty = controls.iter().any(|c| c.0 == 3);
                assert_eq!(difficulty, expanded && tab != 0 && !of_library);
                let overlap = |a: &[f32; 4], b: &[f32; 4]| {
                    a[0] < b[0] + b[2]
                        && b[0] < a[0] + a[2]
                        && a[1] < b[1] + b[3]
                        && b[1] < a[1] + a[3]
                };
                for (i, (id, r)) in controls.iter().enumerate() {
                    assert!(
                        r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= 1280.0 && r[1] + r[3] <= 720.0
                    );
                    for (other, bounds) in &controls[i + 1..] {
                        assert!(!overlap(r, bounds), "{id} and {other} on page {tab}");
                    }
                }
                if tab == 0 {
                    ui.focus = 23;
                    ui.navigate(Right);
                    assert_eq!(ui.focus, 25);
                    ui.navigate(Down);
                    assert_eq!(ui.focus, 22);
                    ui.navigate(Left);
                    assert_eq!(ui.focus, 21);
                    ui.navigate(Left);
                    ui.navigate(Left);
                    assert_eq!(ui.focus, 0);
                } else {
                    ui.focus = 7;
                    ui.selected = 0;
                    ui.navigate(Up);
                    assert_eq!(ui.focus, 13);
                    ui.navigate(Down);
                    assert_eq!(ui.focus, 7);
                    ui.navigate(Down);
                    assert_eq!(ui.selected, 1);
                }
            }
        }
    }
    /// A page of records with these parts in its last column.
    fn record_page(parts: &[&str]) -> Page {
        let row = |part: &&str| rsing_library::stats::Row {
            key: String::new(),
            cells: vec![Cell::Text("1".into()), Cell::Text(part.to_string())],
        };
        Page {
            headers: vec!["Rank", "Part"],
            rows: parts.iter().map(row).collect(),
            ..Default::default()
        }
    }
    #[test]
    fn the_records_say_so_when_each_part_has_its_own() {
        let mut ui = StatsState::default();
        ui.tab(1);
        let solo = description(&ui);
        ui.query.song = "chart".into();
        let solo_song = description(&ui);
        ui.page = record_page(&["1", "2"]);
        assert!(description(&ui).contains("by part"));
        ui.query.song.clear();
        assert!(description(&ui).contains("one per part"));
        // Whoever sings no duets reads nothing about parts.
        assert!(![solo, solo_song].iter().any(|text| text.contains("part")));
    }
    #[test]
    fn a_line_separates_the_parts_on_the_page_of_a_duet() {
        let mut ui = StatsState::default();
        ui.tab(1);
        ui.query.song = "chart".into();
        ui.page = record_page(&["1", "1", "2", "2"]);
        let lines = |ui: &StatsState| {
            (0..ui.page.rows.len())
                .filter(|&row| starts_part(ui, row))
                .collect::<Vec<_>>()
        };
        assert_eq!(lines(&ui), [2]);
        // Rows sorted by points mix the parts.
        ui.query.sort_column = Some(0);
        assert!(lines(&ui).is_empty());
        ui.query.sort_column = None;
        ui.page.headers.pop();
        assert!(lines(&ui).is_empty(), "a solo song");
        ui.page = record_page(&["1", "2"]);
        ui.query.song.clear();
        assert!(lines(&ui).is_empty(), "the list of all songs");
    }
    #[test]
    fn duets_are_drawn_with_that_line_and_the_part_of_the_highest_score() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::embedded_only();
        let mut drawn = |ui: &StatsState| {
            let mut list = DrawList::new();
            draw(ui, &gpu, &mut text, &mut list, 1280.0, 720.0, &mut vec![]);
            list.items
        };
        let mut records = |parts: &[&str]| {
            let mut ui = StatsState::default();
            ui.tab(1);
            ui.query.song = "chart".into();
            ui.page = record_page(parts);
            drawn(&ui).len()
        };
        assert_eq!(records(&["1", "1", "2"]), records(&["1", "1", "1"]) + 1);

        let mut highest = |part| {
            let best = rsing_library::stats::Spotlight {
                name: "Ann".into(),
                detail: "Song".into(),
                value: 9_000,
                part,
                ..Default::default()
            };
            let mut page = overview_page();
            page.highlights[2] = vec![best];
            let ui = StatsState {
                page,
                ..Default::default()
            };
            drawn(&ui)
        };
        let [solo, one, two] = [0, 1, 2].map(&mut highest);
        // " · Part 1" without the spaces.
        assert_eq!(one.len(), solo.len() + 6);
        assert_ne!(format!("{one:?}"), format!("{two:?}"));
    }
    #[test]
    fn record_details_include_guest_history_and_restore_song_context() {
        let mut ui = StatsState::default();
        ui.tab(1);
        ui.page = Page {
            headers: vec!["Song"],
            rows: vec![rsing_library::stats::Row {
                key: "chart".into(),
                cells: vec![Cell::Text("Song title".into())],
            }],
            ..Default::default()
        };
        assert!(ui.open());
        assert_eq!(ui.query.view, View::History);
        assert_eq!(ui.query.song, "chart");
        assert_eq!(ui.detail_label, "Song title");
        ui.page = Page {
            headers: vec!["Player", "Song"],
            rows: vec![rsing_library::stats::Row {
                key: "attempt".into(),
                cells: vec![
                    Cell::Guest("Visitor".into()),
                    Cell::Text("Song title".into()),
                ],
            }],
            ..Default::default()
        };
        ui.query.player = "player-id".into();
        ui.query.search = "vis".into();
        assert!(ui.open());
        assert_eq!(ui.query.view, View::Attempt);
        assert!(ui.query.player.is_empty() && ui.query.search.is_empty());
        assert!(ui.back());
        assert_eq!(ui.query.view, View::History);
        assert_eq!(ui.query.player, "player-id");
        assert_eq!(ui.query.search, "vis");
        assert_eq!(ui.detail_label, "Song title");
        assert!(ui.back());
        assert_eq!(ui.query.view, View::Highscores);
        assert!(ui.query.song.is_empty());
    }
    #[test]
    fn stale_queries_and_detail_return_preserve_filters() {
        let mut ui = StatsState::default();
        ui.show(View::Songs);
        ui.query.category = "Pop".into();
        let (old, _) = ui.refresh();
        let (latest, _) = ui.refresh();
        assert!(!ui.accept(old, Ok(Page::default())));
        ui.accept(
            latest,
            Ok(Page {
                rows: vec![rsing_library::stats::Row {
                    key: "song-id".into(),
                    cells: vec![Cell::Text("A song".into())],
                }],
                total: 1,
                ..Default::default()
            }),
        );
        assert!(ui.open());
        assert_eq!(ui.query.view, View::Highscores);
        assert_eq!(ui.query.song, "song-id");
        assert_eq!(ui.query.category, "Pop");
        assert!(ui.back());
        assert_eq!(ui.query.view, View::Songs);
        assert_eq!(ui.query.category, "Pop");
        assert!(!ui.back());
    }
    #[test]
    fn bounded_navigation_and_search() {
        let mut ui = StatsState::default();
        ui.page.total = 25;
        ui.paginate(100);
        assert_eq!(ui.query.page, 2);
        ui.paginate(-100);
        assert_eq!(ui.query.page, 0);
        ui.focus = 3;
        ui.cycle(-1);
        assert_eq!(ui.query.difficulty, "mixed");
        ui.focus = 5;
        ui.cycle(1);
        ui.refresh();
        assert!(ui.query.since > 0);
        ui.cycle(2);
        assert_eq!(ui.query.until, i64::MAX);
        assert_eq!(ui.query.since, 0);
        ui.focus = 1;
        for _ in 0..200 {
            ui.type_char('ü');
        }
        assert_eq!(ui.query.search.chars().count(), 128);
        ui.backspace();
        assert_eq!(ui.query.search.chars().count(), 127);
    }
}
