//! Pure statistics navigation and bounded table presentation.
use crate::{
    i18n::{message, tr},
    pointer::{Action, HitRegion},
    starlight,
};
use rsing_library::stats::{Cell, Page, Query, View, PAGE_SIZE};
use rsing_render::*;

pub const TABS: [&str; 6] = [
    "Overview",
    "Song records",
    "Most sung",
    "Singing stars",
    "Challenge",
    "History",
];
pub const VIEWS: [View; 6] = [
    View::Overview,
    View::Highscores,
    View::Songs,
    View::Players,
    View::Party,
    View::History,
];
/// Pages that share a tab: the view, and the name on its button. The records of all
/// singers and everything from UltraStar are apart once something was imported.
const RECORD_PAGES: [(View, &str); 2] = [(View::Highscores, "All"), (View::Imported, "UltraStar")];
const SONG_PAGES: [(View, &str); 4] = [
    (View::Songs, "Songs"),
    (View::Artists, "Artists"),
    (View::NeverSung, "Never sung"),
    (View::WithVideo, "With video"),
];
const SINGER_PAGES: [(View, &str); 2] = [
    (View::Players, "Most songs"),
    (View::Averages, "Best average"),
];
/// Id of the button for the first of them.
pub const FIRST_PAGE: usize = 24;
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
    /// The pages of the open tab. Whoever has opened a row sees details, and goes
    /// back first.
    pub fn pages(&self) -> &'static [(View, &'static str)] {
        if !self.history.is_empty() {
            return &[];
        }
        match VIEWS[self.tab] {
            View::Highscores if self.imported => &RECORD_PAGES,
            View::Songs => &SONG_PAGES,
            View::Players => &SINGER_PAGES,
            _ => &[],
        }
    }
    /// Another page of the open tab. Search and filters stay.
    pub fn show_page(&mut self, index: usize) {
        let Some((view, _)) = self.pages().get(index) else {
            return;
        };
        self.adjusting = false;
        self.query.view = *view;
        self.query.sort_column = None;
        self.query.reverse = false;
        self.query.page = 0;
        self.selected = 0;
        self.focus = FIRST_PAGE + index;
    }
    /// The page with everything that came from UltraStar.
    pub fn show_imported(&mut self) {
        self.imported = true;
        let tab = VIEWS.iter().position(|view| *view == View::Highscores);
        self.tab(tab.unwrap_or(0));
        self.reset_filters();
        self.show_page(1);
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
    /// Shared authored bounds for drawing, focus traversal and mouse targets.
    pub fn controls(&self) -> Vec<(usize, [f32; 4])> {
        let mut controls = vec![(0, [60.0 + self.tab as f32 * 195.0, 114.0, 185.0, 46.0])];
        if self.overview() {
            if self.filters_active() {
                controls.push((15, [800.0, 25.0, 210.0, 38.0]));
            }
            controls.push((5, [980.0, 190.0, 240.0, 40.0]));
            for i in 0..3 {
                controls.push((20 + i, [60.0 + i as f32 * 395.0, 280.0, 370.0, 265.0]));
            }
            controls.push((23, [60.0, 574.0, 1160.0, 50.0]));
        } else {
            controls.extend([
                (1, [60.0, 184.0, 520.0, 40.0]),
                (5, [590.0, 184.0, 200.0, 40.0]),
                (14, [800.0, 184.0, 200.0, 40.0]),
                (15, [1010.0, 184.0, 210.0, 40.0]),
            ]);
            if self.filters_open {
                controls.extend([
                    (2, [60.0, 238.0, 250.0, 40.0]),
                    (3, [320.0, 238.0, 220.0, 40.0]),
                    (4, [550.0, 238.0, 170.0, 40.0]),
                    (6, [730.0, 238.0, 100.0, 40.0]),
                    (16, [840.0, 238.0, 180.0, 40.0]),
                    (8, [1030.0, 238.0, 190.0, 40.0]),
                ]);
            }
            // These pages are about songs, not about performances.
            if self.query.view.of_library() {
                controls.retain(|(id, _)| !matches!(id, 3..=6 | 16));
            }
            let pages = self.pages().len();
            for i in 0..pages {
                let width = 460.0 / pages as f32;
                let x = 760.0 + i as f32 * width;
                controls.push((FIRST_PAGE + i, [x, 69.0, width - 6.0, 32.0]));
            }
            if !self.query.player.is_empty()
                && matches!(self.query.view, View::History | View::PlayerScores)
            {
                controls.push((19, [940.0, 69.0, 280.0, 32.0]));
            }
            if matches!(self.query.view, View::Party | View::Tournaments) {
                controls.extend([
                    (9, [760.0, 69.0, 250.0, 32.0]),
                    (10, [1020.0, 69.0, 200.0, 32.0]),
                ]);
            }
            if !self.page.headers.is_empty() {
                controls.push((13, [60.0, self.table_top(), 1160.0, 37.0]));
            }
            if !self.page.rows.is_empty() && !self.loading && self.error.is_none() {
                controls.push((
                    7,
                    [
                        60.0,
                        self.table_top() + 39.0,
                        1160.0,
                        586.0 - self.table_top(),
                    ],
                ));
            }
            if self.query.page > 0 {
                controls.push((17, [60.0, 637.0, 55.0, 38.0]));
            }
            if (self.query.page + 1) * PAGE_SIZE < self.page.total {
                controls.push((18, [1165.0, 637.0, 55.0, 38.0]));
            }
        }
        if self.error.is_some() {
            controls.push((11, [1020.0, 25.0, 200.0, 38.0]));
        }
        controls
    }
    pub fn table_top(&self) -> f32 {
        if self.filters_open {
            318.0
        } else {
            264.0
        }
    }
    pub fn focus_next(&mut self, delta: i32) {
        self.adjusting = false;
        let controls = self.controls();
        let index = controls.iter().position(|c| c.0 == self.focus).unwrap_or(0);
        self.focus = controls[(index as i32 + delta).rem_euclid(controls.len() as i32) as usize].0;
    }
    pub fn navigate(&mut self, direction: crate::navigation::Direction) {
        self.adjusting = false;
        use crate::navigation::Direction::*;
        if self.focus == 7 {
            if matches!(direction, Down) && self.selected + 1 < self.page.rows.len() {
                self.move_row(1);
                return;
            }
            if matches!(direction, Up) && self.selected > 0 {
                self.move_row(-1);
                return;
            }
        }
        let controls = self.controls();
        let rects: Vec<_> = controls
            .iter()
            .map(|(_, r)| Rect::new(r[0], r[1], r[2], r[3]))
            .collect();
        let index = controls.iter().position(|c| c.0 == self.focus).unwrap_or(0);
        self.focus = controls[crate::navigation::neighbor(&rects, index, direction)].0;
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
        self.tab = index % TABS.len();
        self.query.reverse = false;
        self.focus = 0;
        self.query.view = VIEWS[self.tab];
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
            0 => self.tab((self.tab as i32 + delta).rem_euclid(TABS.len() as i32) as usize),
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
fn nav_button(
    c: &mut Canvas<'_>,
    label: &str,
    bounds: [f32; 4],
    action: Action,
    selected: bool,
    focused: bool,
) {
    let [x, y, w, h] = bounds;
    let r = c.rect(x, y, w, h);
    if focused {
        crate::motion::mark_focus(action, r, 10.0 * c.scale);
    }
    c.list.rrect(
        r.x,
        r.y,
        r.w,
        r.h,
        10.0 * c.scale,
        if selected { ACCENT2 } else { SURFACE },
    );
    c.list.rrect_stroke(
        r.x,
        r.y,
        r.w,
        r.h,
        10.0 * c.scale,
        if focused { 2.0 } else { 1.0 } * c.scale,
        if focused { ACCENT } else { PANEL_BORDER },
    );
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        label,
        r,
        FontSpec::body(17.0 * c.scale),
        if selected { SCRIM } else { TEXT },
        None,
    );
    c.hits.push(HitRegion::new(r, action));
}
fn description(state: &StatsState) -> &'static str {
    let parts = state.page.names_parts();
    match state.query.view {
        View::Overview => "Your voices. Your songs. Your best moments.",
        View::Highscores if parts && state.query.song.is_empty() => {
            "One record per song, in duets one per part. Who set the bar?"
        }
        View::Highscores if parts => {
            "Personal bests by part and difficulty. Every voice can shine."
        }
        View::Highscores if state.query.song.is_empty() => "One song, one record. Who set the bar?",
        View::Highscores => "Personal bests by difficulty. Every voice can shine.",
        View::Songs => "The songs you keep coming back to.",
        View::Players => "Every song counts. Meet your most active singers.",
        View::Artists => "Whose songs you sing most.",
        View::Averages => "The average of all points, at every difficulty.",
        View::NeverSung => "Songs that are still waiting for a voice.",
        View::WithVideo => "Songs that bring their own picture.",
        View::Imported => "Results from UltraStar. They have other rules.",
        View::PlayerScores => "Personal bests by difficulty. Every voice can shine.",
        View::Party | View::Tournaments | View::Standings => "Great rounds. Shared victories.",
        _ => "Every session has a story. Find yours here.",
    }
}
#[allow(clippy::too_many_arguments)]
pub fn draw(
    state: &StatsState,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = crate::viewport_scale(w, h);
    let left = (w - 1280.0 * s) / 2.0;
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits,
        scale: s,
        left,
    };
    c.label(tr("Stats"), 60.0, 22.0, 40.0, 700.0, ACCENT);
    for (i, tab) in TABS.iter().enumerate() {
        nav_button(
            &mut c,
            tr(tab),
            [60.0 + i as f32 * 195.0, 114.0, 185.0, 46.0],
            Action::Stats(0, i as i32),
            i == state.tab,
            state.focus == 0 && i == state.tab,
        );
    }
    // Everything else changes at once, as soon as the page is there. Until then
    // the old rows are only a picture.
    let last = state.last();
    let mut idle = Vec::new();
    match &last {
        Some((last, false)) => {
            c.hits = &mut idle;
            draw_controls(last, &mut c);
        }
        _ => draw_controls(state, &mut c),
    }
    let shown = last.as_ref().map_or(state, |(last, _)| last);
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits: if last.is_some() { &mut idle } else { hits },
        scale: s,
        left,
    };
    if shown.overview() {
        draw_overview(shown, &mut c);
    } else {
        draw_table(shown, &mut c);
    }
    c.label(
        &crate::pad::hint(if state.adjusting {
            "Left/Right: change value · Enter / Esc: done"
        } else {
            "Arrows / Tab: choose · Enter: select or edit · Esc: back"
        }),
        60.0,
        677.0,
        15.0,
        1160.0,
        TEXT_DIM,
    );
}
/// The line below the title, and the controls above and below the rows.
fn draw_controls(state: &StatsState, c: &mut Canvas<'_>) {
    let room = if state.pages().is_empty() {
        690.0
    } else {
        670.0
    };
    c.label(tr(description(state)), 60.0, 76.0, 18.0, room, TEXT_DIM);
    for (id, r) in state.controls() {
        let label = match id {
            0 | 7 | 13 | 20..=22 => continue,
            1 => format!(
                "{}{}{}",
                tr("Search songs or singers"),
                if state.query.search.is_empty() {
                    String::new()
                } else {
                    format!(": {}", state.query.search)
                },
                if state.focus == 1 { " |" } else { "" }
            ),
            2 => format!(
                "{}: {}{}",
                tr("Category"),
                state.query.category,
                if state.focus == 2 { " |" } else { "" }
            ),
            3 => format!(
                "{}: {}",
                tr("Difficulty"),
                tr(if state.query.difficulty.is_empty() {
                    "All"
                } else {
                    &state.query.difficulty
                })
            ),
            4 => format!(
                "{}: {}",
                tr("Mode"),
                tr(if state.query.mode.is_empty() {
                    "All"
                } else {
                    &state.query.mode
                })
            ),
            5 => tr(["All time", "Last 30 days", "Last 7 days"][state.days]).into(),
            6 => format!(
                "{}: {}",
                tr("Rules"),
                if state.query.version == 0 {
                    tr("All").into()
                } else {
                    state.query.version.to_string()
                }
            ),
            8 => tr(if state.query.reverse {
                "Sort ↑"
            } else {
                "Sort ↓"
            })
            .into(),
            9 => tr("Tournament history").into(),
            10 => tr(if state.query.completed_only {
                "Finished only"
            } else {
                "All tournaments"
            })
            .into(),
            11 => tr("Retry saving").into(),
            14 => format!(
                "{}{}",
                tr(if state.filters_open {
                    "Hide filters"
                } else {
                    "Filters"
                }),
                if state.filters_active() { " •" } else { "" }
            ),
            15 => tr("Reset filters").into(),
            16 => tr(if state.query.player.is_empty() {
                "All players"
            } else {
                "Selected player"
            })
            .into(),
            19 => tr(if state.query.view == View::PlayerScores {
                "Performance history"
            } else {
                "Personal score overview"
            })
            .into(),
            17 => "‹".into(),
            18 => "›".into(),
            23 => tr("Explore your singing history").into(),
            FIRST_PAGE.. => match state.pages().get(id - FIRST_PAGE) {
                Some((_, name)) => tr(name).into(),
                None => continue,
            },
            _ => continue,
        };
        nav_button(
            c,
            &label,
            r,
            if id == 16 {
                Action::OpenProfiles
            } else {
                Action::Stats(id, 1)
            },
            (id == 14 && state.filters_open)
                || (state.adjusting && state.focus == id && matches!(id, 3..=6))
                || id.checked_sub(FIRST_PAGE).is_some_and(|page| {
                    let shown = |(view, _): &(View, _)| *view == state.query.view;
                    state.pages().get(page).is_some_and(shown)
                }),
            state.focus == id,
        );
    }
}
fn draw_overview(state: &StatsState, c: &mut Canvas<'_>) {
    for (i, index) in [0, 2, 3].iter().enumerate() {
        let (label, value) = state
            .page
            .summary
            .get(*index)
            .copied()
            .unwrap_or((["Song plays", "Players", "Songs"][i], 0));
        let x = 60.0 + i as f32 * 300.0;
        c.label(
            &if state.loading || state.error.is_some() {
                "—".into()
            } else {
                value.to_string()
            },
            x,
            183.0,
            36.0,
            110.0,
            ACCENT2,
        );
        c.label(tr(label), x + 110.0, 200.0, 18.0, 180.0, TEXT_DIM);
    }
    let titles = ["Most sung song", "Most active singer", "Highest score"];
    let icons = ["disc", "mic", "trophy"];
    let accents = [ACCENT2, ACCENT, GOLD];
    for i in 0..3 {
        let bounds = [60.0 + i as f32 * 395.0, 280.0, 370.0, 265.0];
        let r = c.rect(bounds[0], bounds[1], bounds[2], bounds[3]);
        let x = bounds[0];
        c.list.rrect(r.x, r.y, r.w, r.h, 18.0 * c.scale, SURFACE);
        c.list.rrect_stroke(
            r.x,
            r.y,
            r.w,
            r.h,
            18.0 * c.scale,
            if state.focus == 20 + i { 2.0 } else { 1.0 } * c.scale,
            if state.focus == 20 + i {
                accents[i]
            } else {
                PANEL_BORDER
            },
        );
        let ir = c.rect(x + 24.0, 300.0, 34.0, 34.0);
        draw_icon(c.list, icons[i], ir, accents[i]);
        c.label(tr(titles[i]), x + 72.0, 308.0, 20.0, 274.0, accents[i]);
        let item = state.page.highlights.get(i).filter(|h| !h.name.is_empty());
        if let Some(item) = item.filter(|_| !state.loading && state.error.is_none()) {
            c.label(&item.name, x + 24.0, 362.0, 26.0, 322.0, TEXT);
            let mut detail = item.detail.clone();
            if item.guest {
                detail = format!("{detail} · {}", tr("Guest"));
            }
            if item.part > 0 {
                let part = crate::i18n::numbered("Part {n}", item.part.into());
                detail = format!("{detail} · {part}");
            }
            c.label(&detail, x + 24.0, 400.0, 17.0, 322.0, TEXT_DIM);
            c.label(
                &item.value.to_string(),
                x + 24.0,
                432.0,
                40.0,
                165.0,
                accents[i],
            );
            c.label(
                tr(if i == 2 { "Points" } else { "Completed songs" }),
                x + 185.0,
                452.0,
                17.0,
                161.0,
                TEXT_DIM,
            );
        } else if !state.patient() {
            c.label(
                tr(if state.loading {
                    "Loading statistics…"
                } else if state.error.is_some() {
                    "Statistics unavailable. Retry saving."
                } else {
                    "Your next song starts the story."
                }),
                x + 24.0,
                365.0,
                21.0,
                322.0,
                TEXT,
            );
        }
        c.label(
            tr([
                "Discover favorite songs",
                "Meet your singing stars",
                "Explore song records",
            ][i]),
            x + 24.0,
            506.0,
            17.0,
            322.0,
            accents[i],
        );
        c.hits
            .push(HitRegion::new(r, Action::Stats(20 + i, 0)).rounded(18.0 * c.scale));
    }
    c.label(
        tr("Completed songs count here. Unfinished sessions stay in History."),
        60.0,
        249.0,
        16.0,
        1160.0,
        TEXT_DIM,
    );
    if !state.loading && state.error.is_none() {
        let total = state.page.summary.get(1).map_or(0, |v| v.1);
        let parties = state.page.summary.get(4).map_or(0, |v| v.1);
        c.label(
            &message(
                "Voices on stage: {songs} · Challenges completed: {parties}",
                &[
                    ("songs", total.to_string()),
                    ("parties", parties.to_string()),
                ],
            ),
            60.0,
            644.0,
            16.0,
            1160.0,
            TEXT_DIM,
        );
    }
}
/// Whether the second part of a duet begins with this row of its song page. The
/// ranks start again there, unless the player sorts the rows differently.
fn starts_part(state: &StatsState, row: usize) -> bool {
    let grouped = state.query.view == View::Highscores
        && !state.query.song.is_empty()
        && state.query.sort_column.is_none()
        && state.page.names_parts();
    let part = |row: usize| state.page.rows.get(row)?.cells.last().map(Cell::text);
    grouped && row > 0 && part(row) != part(row - 1)
}

fn draw_table(state: &StatsState, c: &mut Canvas<'_>) {
    let top = state.table_top();
    let title = if state.detail_label.is_empty() {
        tr(match state.query.view {
            View::Highscores => "Song records",
            View::Imported => "Results from UltraStar",
            View::Songs => "Most sung",
            View::Players => "Singing stars",
            View::Artists => "Artists",
            View::Averages => "Best average",
            View::NeverSung => "Never sung",
            View::WithVideo => "With video",
            View::PlayerScores => "Personal score overview",
            View::Party => "Challenge",
            View::Tournaments => "Tournament history",
            View::Standings => "Standings",
            _ => "Performance history",
        })
    } else {
        &state.detail_label
    };
    c.label(title, 60.0, top - 29.0, 20.0, 850.0, TEXT);
    c.label(
        &message("{n} results", &[("n", state.page.total.to_string())]),
        950.0,
        top - 26.0,
        16.0,
        270.0,
        TEXT_DIM,
    );
    let panel = c.rect(50.0, top, 1180.0, 625.0 - top);
    c.list
        .rrect(panel.x, panel.y, panel.w, panel.h, 12.0 * c.scale, SURFACE);
    let weights: Vec<f32> = state
        .page
        .headers
        .iter()
        .map(|h| match *h {
            "Rank" => 0.45,
            "Part" => 0.7,
            "Player" | "Song" => 1.8,
            "Artist" => 1.4,
            "Date" | "Last played" => 1.6,
            "W / D / L" => 1.3,
            _ => 1.0,
        })
        .collect();
    let sum: f32 = weights.iter().sum();
    let widths: Vec<f32> = weights.iter().map(|v| 1160.0 * v / sum).collect();
    let mut x = 60.0;
    for (i, header) in state.page.headers.iter().enumerate() {
        let label = if state.query.sort_column == Some(i) {
            format!(
                "{} {}",
                tr(header),
                if state.query.reverse { "↓" } else { "↑" }
            )
        } else {
            tr(header).into()
        };
        if state.focus == 13 && state.sort_focus == i {
            let r = c.rect(x, top, widths[i], 37.0);
            c.list
                .rrect_stroke(r.x, r.y, r.w, r.h, 6.0 * c.scale, 2.0 * c.scale, ACCENT2);
        }
        c.label(
            &label,
            x + 8.0,
            top + 10.0,
            16.0,
            widths[i] - 16.0,
            TEXT_DIM,
        );
        c.hits.push(HitRegion::new(
            c.rect(x, top, widths[i], 37.0),
            Action::Stats(13, i as i32),
        ));
        x += widths[i];
    }
    if state.patient() {
        // Nothing for a moment is calmer than a message for a few frames.
    } else if state.loading || state.error.is_some() || state.page.rows.is_empty() {
        let msg = if state.loading {
            "Loading statistics…"
        } else if state.error.is_some() {
            "Statistics unavailable. Retry saving."
        } else if state.filters_active() {
            "No matches yet. Try resetting your filters."
        } else {
            "Your next song starts the story."
        };
        let icon = c.rect(601.0, top + 86.0, 58.0, 58.0);
        draw_icon(c.list, "mic", icon, ACCENT2);
        c.label(tr(msg), 180.0, top + 172.0, 24.0, 920.0, TEXT);
    } else {
        let row_h = (625.0 - top - 42.0) / PAGE_SIZE as f32;
        for (ri, row) in state.page.rows.iter().take(PAGE_SIZE).enumerate() {
            let y = top + 39.0 + ri as f32 * row_h;
            let r = c.rect(55.0, y, 1170.0, row_h);
            if ri == state.selected && state.focus == 7 {
                crate::motion::mark_focus(Action::Stats(7, ri as i32), r, 6.0 * c.scale);
                c.list.rrect(r.x, r.y, r.w, r.h, 6.0 * c.scale, PANEL);
                c.list
                    .rrect_stroke(r.x, r.y, r.w, r.h, 6.0 * c.scale, 2.0 * c.scale, ACCENT2);
            } else if ri % 2 == 0 {
                c.list.rrect(r.x, r.y, r.w, r.h, 6.0 * c.scale, PANEL);
            }
            if starts_part(state, ri) {
                let line = c.rect(55.0, y, 1170.0, 2.0);
                c.list.rrect(line.x, line.y, line.w, line.h, 0.0, ACCENT);
            }
            let mut x = 60.0;
            for (i, cell) in row.cells.iter().take(widths.len()).enumerate() {
                let value = match cell {
                    Cell::Text(s) => s.clone(),
                    Cell::Label(s) => tr(s).into(),
                    Cell::Guest(s) => format!("{} · {}", s, tr("Guest")),
                    Cell::Date(t) => rsing_platform::config::format_local_date(*t),
                };
                let highlight = matches!(state.page.headers[i], "Points" | "Played")
                    || (state.page.headers[i] == "Rank" && cell.text() == "1");
                c.label(
                    &value,
                    x + 8.0,
                    y + (row_h - 21.0) / 2.0,
                    17.0,
                    widths[i] - 16.0,
                    if highlight { ACCENT2 } else { TEXT },
                );
                x += widths[i];
            }
            c.hits.push(HitRegion::new(r, Action::Stats(7, ri as i32)));
        }
    }
    c.label(
        &message(
            "Page {page} · {total} results",
            &[
                ("page", (state.query.page + 1).to_string()),
                ("total", state.page.total.to_string()),
            ],
        ),
        135.0,
        647.0,
        17.0,
        650.0,
        TEXT_DIM,
    );
    if state.page.created > 0 {
        c.label(
            &format!(
                "{} {}",
                tr("Recording since"),
                rsing_platform::config::format_local_date(state.page.created)
            ),
            780.0,
            647.0,
            15.0,
            370.0,
            TEXT_DIM,
        );
    }
}

#[cfg(test)]
mod tests {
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
        for tab in [1, 2, 3, 0, 4] {
            let (before, _) = drawn(&ui);
            ui.tab(tab);
            let (id, _) = ui.refresh();
            let (during, hits) = drawn(&ui);
            assert_eq!(during, before, "tab {tab}");
            // The tabs can be clicked, the old rows and buttons can not.
            assert!(hits
                .iter()
                .all(|hit| matches!(hit.action, Action::Stats(0, _))));
            assert_eq!(hits.len(), TABS.len());
            ui.accept(id, Ok(arrived("song")));
        }
    }
    #[test]
    fn resetting_filters_preserves_the_player_whose_details_are_open() {
        let mut ui = StatsState::default();
        ui.tab(3);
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
    fn a_tab_has_pages_until_a_row_is_opened() {
        let row = |key: &str| rsing_library::stats::Row {
            key: key.into(),
            cells: vec![Cell::Text("1".into()), Cell::Text("Name".into())],
        };
        let ids = |ui: &StatsState| -> Vec<usize> {
            let controls = ui.controls().into_iter().map(|c| c.0);
            controls.filter(|id| *id >= FIRST_PAGE).collect()
        };
        let mut ui = StatsState::default();
        assert!(ids(&ui).is_empty());
        ui.tab(2);
        assert_eq!(ids(&ui), [24, 25, 26, 27]);
        ui.query.search = "a".into();
        ui.show_page(1);
        assert_eq!((ui.query.view, ui.focus), (View::Artists, 25));
        assert_eq!(ui.query.search, "a");
        ui.page = Page {
            headers: vec!["Rank", "Artist"],
            rows: vec![row("Name")],
            ..Default::default()
        };
        assert!(ui.open());
        assert_eq!(ui.query.view, View::Songs);
        assert_eq!(ui.query.search, "Name");
        assert!(ids(&ui).is_empty());
        assert!(ui.back());
        assert_eq!(
            (ui.query.view, ui.query.search.as_str()),
            (View::Artists, "a")
        );

        ui.show_page(3);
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

        ui.tab(3);
        assert_eq!(ids(&ui), [24, 25]);
        ui.show_page(1);
        ui.page.headers = vec!["Rank", "Player"];
        ui.page.rows = vec![row("player-id")];
        assert!(ui.open());
        assert_eq!(
            (ui.query.view, ui.query.player.as_str()),
            (View::History, "player-id")
        );
        assert!(ui.player_detail());
        ui.show_page(0);
        assert_eq!(ui.query.view, View::History, "no pages behind a row");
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
    #[test]
    fn visible_controls_are_reachable_without_hidden_filter_stops() {
        use crate::navigation::Direction::*;
        for tab in 0..TABS.len() {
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
                let controls = ui.controls();
                for &(id, _) in &controls {
                    assert_eq!(ui.focus, id);
                    ui.focus_next(1);
                }
                assert_eq!(ui.focus, 0);
                ui.focus_next(-1);
                assert_eq!(ui.focus, controls.last().unwrap().0);
                assert_eq!(controls.iter().any(|c| c.0 == 3), expanded && tab != 0);
                for (_, r) in &controls {
                    assert!(
                        r[0] >= 0.0 && r[1] >= 0.0 && r[0] + r[2] <= 1280.0 && r[1] + r[3] <= 720.0
                    );
                }
                if tab == 0 {
                    ui.focus = 20;
                    ui.navigate(Right);
                    assert_eq!(ui.focus, 21);
                    ui.navigate(Right);
                    assert_eq!(ui.focus, 22);
                    ui.navigate(Down);
                    assert_eq!(ui.focus, 23);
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
            let mut ui = StatsState::default();
            ui.page.highlights = vec![Default::default(), Default::default(), best];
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
        ui.tab(2);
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
