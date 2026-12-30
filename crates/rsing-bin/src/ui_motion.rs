use super::*;
use crate::marked::{reasons_line, Marked, DOT};
use rsing_library::search::{FactKind, Reasons};
use rsing_render::TEXT;
use rsing_ui::motion::*;
#[derive(Default)]
pub(super) struct UiMotion {
    pub clock: MotionClock,
    pub stage_time: f64,
    pub start_revision: u64,
    page_key: Option<u64>,
    pub results: rsing_ui::results_motion::ResultsMotion,
    pub countdown: rsing_ui::countdown_motion::CountdownMotion,
    pub captions: CaptionDeck,
    pub carousel: rsing_ui::carousel_motion::CarouselMotion,
    pub entry: ScreenMotion,
    pub dialog: ScreenMotion,
    pub controls: ControlMotion,
    pub revision: u64,
    screen: Option<AppState>,
    screen_ms: f64,
    modal: bool,
    layout: u64,
    pub back: bool,
    pub dt: f64,
    pub action: Option<Action>,
    profile: Option<(u64, AppState, f64)>,
    profile_id: u64,
}
impl UiMotion {
    pub fn content(&mut self, key: u64) -> bool {
        let changed = self.page_key.is_some_and(|old| old != key);
        self.page_key = Some(key);
        if changed {
            self.revision = self.revision.wrapping_add(1);
            self.entry.enter(EntryKind::Page, self.revision);
            self.controls.reset();
            rsing_ui::motion::set_fills(self.controls.fills());
        }
        changed
    }
    /// How long `state` has been on screen. A press that was queued while the
    /// screen changed arrives before its first frame.
    pub fn shown_ms(&self, state: AppState) -> f64 {
        if self.screen == Some(state) {
            self.screen_ms
        } else {
            0.
        }
    }
    pub fn reflow(&mut self) {
        self.entry.settle();
        self.dialog.settle();
        self.controls.settle();
        self.captions.previous = None;
    }

    pub fn queue_profile(&mut self, state: AppState, now: f64) {
        self.profile_id = self.profile_id.wrapping_add(1);
        self.profile = Some((self.profile_id, state, now));
    }
    pub fn take_profile(&mut self, state: AppState, now: f64, suspended: bool) -> Option<u64> {
        let (id, parent, born) = self.profile?;
        if parent != state || now - born > 750. {
            self.profile = None;
            return None;
        }
        if suspended {
            return None;
        }
        self.profile = None;
        Some(id)
    }

    pub fn update(
        &mut self,
        state: AppState,
        paused: bool,
        layout: u64,
        dt: f64,
        suspended: bool,
        policy: MotionPolicy,
    ) {
        self.dt = self.clock.advance(dt, suspended);
        let modal = paused
            || matches!(
                state,
                AppState::ConfirmExit
                    | AppState::ConfirmQuit
                    | AppState::ConfirmCanti
                    | AppState::ConfirmCopy
                    | AppState::ConfirmReset
                    | AppState::ConfirmChallengeExit
                    | AppState::ConfirmPartyExit
                    | AppState::ConfirmEditor
            );
        if !paused && !matches!(state, AppState::ConfirmExit) {
            self.stage_time += self.dt;
        }
        let changed = self.screen != Some(state);
        if changed {
            self.page_key = None;
        }
        if changed || self.modal != modal {
            self.revision = self.revision.wrapping_add(1);
            let specific = matches!(
                state,
                AppState::Splash
                    | AppState::Countdown
                    | AppState::Gameplay
                    | AppState::Results
                    | AppState::ModelTest
            );
            let kind = if modal || self.modal || specific {
                EntryKind::None
            } else if self.back {
                EntryKind::Back
            } else {
                EntryKind::Forward
            };
            self.entry.enter(kind, self.revision);
            self.dialog.enter(
                if modal {
                    EntryKind::Dialog
                } else {
                    EntryKind::None
                },
                self.revision,
            );
            self.controls.reset();
            self.action = None;
        } else {
            self.entry.advance(self.dt);
            self.dialog.advance(self.dt);
        }
        if self.layout != layout {
            self.entry.settle();
            self.dialog.settle();
            self.controls.settle();
        }
        if state == AppState::Results && !changed {
            self.results.advance(self.dt);
        }
        self.screen_ms = if changed {
            0.
        } else {
            self.screen_ms + self.dt
        };
        if !paused {
            self.countdown.advance(self.dt);
        }
        if !matches!(
            state,
            AppState::Countdown | AppState::Gameplay | AppState::ConfirmExit
        ) {
            self.countdown.clear();
        }
        if policy.reduced() {
            self.entry.settle();
            self.dialog.settle();
            self.countdown.settle();
        }
        self.screen = Some(state);
        self.modal = modal;
        self.layout = layout;
        self.back = false;
        rsing_ui::motion::set_fills(self.controls.fills());
    }
    /// Move the finished draw list and its hit regions into the current motion
    /// pose and add the focus, hover and press feedback of the controls.
    ///
    /// `hovered` is an index into `hits`; `held` is the control on which a
    /// mouse button that is still down went down. Returns the part of the list
    /// that belongs to an open dialog, with the dark layer below it.
    pub fn finish(
        &mut self,
        list: &mut DrawList,
        hits: &mut [HitRegion],
        hovered: Option<usize>,
        held: Option<Action>,
        w: f32,
        h: f32,
    ) -> DrawList {
        let policy = rsing_ui::motion::policy();
        let mut target = rsing_ui::motion::take_focus();
        if let Some(t) = &mut target {
            t.revision = self.revision;
        }
        self.action = target.map(|t| t.action);
        let hovered_action = hovered.map(|i| hits[i].action);
        self.controls.focus(target);
        self.controls.hover(hovered_action);
        self.controls
            .hold(held.filter(|a| hovered_action == Some(*a)));
        self.controls.advance(self.dt, policy);
        let s = rsing_ui::viewport_scale(w, h);
        // Menu rows enter one after another, rise while focused and sink while
        // pressed. Everything else stays in place.
        let mut moved = Vec::new();
        let groups = rsing_ui::motion::take_groups();
        if !self.modal {
            let base = self.entry.pose(0, policy);
            for g in groups {
                let pose = self.entry.pose(g.group, policy);
                let offset = [
                    (pose.offset[0] * s).round() - (base.offset[0] * s).round(),
                    (pose.offset[1] * s).round() - (base.offset[1] * s).round(),
                ];
                let alpha = pose.alpha / base.alpha;
                let lift = 2. * self.controls.focus_amount(g.action)
                    - 3. * self.controls.press_amount(g.action);
                let lifted = [
                    offset[0],
                    offset[1] - (lift * s * policy.amplitude()).round(),
                ];
                list.present_range(g.range, lifted, alpha);
                // Targets ignore the lift, or a row could slip off the pointer.
                for hit in hits.iter_mut().filter(|h| belongs(g.action, h.action)) {
                    hit.rect.x += offset[0];
                    hit.rect.y += offset[1];
                }
                moved.push((g.action, lifted, alpha, lifted[1] - offset[1]));
            }
        }
        if let Some((action, amount)) = self.controls.pressed() {
            let region = hits.iter().rev().find(|h| h.action == action);
            // Typing goes to the search field; it is no button.
            if let Some(hit) = region.filter(|h| h.rect.w < w && action != Action::Search) {
                let sink = moved
                    .iter()
                    .find(|m| belongs(m.0, action))
                    .map_or(0., |m| m.3);
                let r = hit.rect;
                let radius = hit.radius.unwrap_or(10. * s);
                let tint = TEXT.with_alpha(0.16 * amount);
                list.rrect(r.x, r.y + sink, r.w, r.h, radius, tint);
            }
        }
        for (ring, amount) in self.controls.rings() {
            let start = list.items.len();
            let press = self.controls.press_amount(ring.action);
            // Closes in on its control; pressing pushes it against the edge.
            let gap = (3. + 5. * (1. - amount) * policy.amplitude() - 1.5 * press) * s;
            let r = Rect::new(
                ring.rect.x - gap,
                ring.rect.y - gap,
                ring.rect.w + 2. * gap,
                ring.rect.h + 2. * gap,
            );
            let radius = ring.radius + gap;
            list.glow_rrect(r.x, r.y, r.w, r.h, radius, ACCENT, 0.15 * amount);
            let color = ACCENT.with_alpha(amount);
            list.rrect_stroke(r.x, r.y, r.w, r.h, radius, 1.5 * s, color);
            if let Some((_, offset, alpha, _)) = moved.iter().find(|m| m.0 == ring.action) {
                list.present_since(start, *offset, *alpha);
            }
        }
        // The ring already marks a focused control; one outline is enough.
        if let Some(hit) = hovered.map(|i| hits[i]) {
            if !self.controls.is_focused(hit.action) {
                let r = hit.rect;
                let radius = hit.radius.unwrap_or(10. * s);
                let color = ACCENT.with_alpha(self.controls.hover_amount());
                list.rrect_stroke(r.x, r.y, r.w, r.h, radius, 2. * s, color);
            }
        }
        let (start, above, pose) = if let Some(start) = rsing_ui::motion::take_dialog() {
            // The shade over the screen comes right before the dialog.
            (start, start.saturating_sub(1), self.dialog.pose(0, policy))
        } else {
            (0, list.items.len(), self.entry.pose(0, policy))
        };
        apply_entry(pose, s, list, start, hits, Rect::new(0., 0., w, h));
        DrawList {
            items: list.items.split_off(above),
        }
    }
}
/// The arrows of a settings row travel with the row.
fn belongs(row: Action, action: Action) -> bool {
    match (row, action) {
        (Action::Menu(i), Action::Menu(j) | Action::Setting(j, _) | Action::ResetSetting(j)) => {
            i == j
        }
        (a, b) => a == b,
    }
}

fn apply_entry(
    pose: MotionPose,
    scale: f32,
    list: &mut DrawList,
    start: usize,
    hits: &mut [HitRegion],
    viewport: Rect,
) {
    let offset = pose.offset.map(|v| (v * scale).round());
    list.present_since(start, offset, pose.alpha);
    list.clip_since(start, viewport);
    for hit in hits {
        hit.rect.x += offset[0];
        hit.rect.y += offset[1];
    }
}

/// Text only: no cover, audio, atlas UV or worker survives a selection change.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SongCaption {
    /// What a search has found, the title, the artist and the part for a medley.
    pub lines: [Marked; 4],
}
impl SongCaption {
    pub fn new(song: &rsing_library::SongIndexEntry, reasons: Reasons, medley: bool) -> Self {
        // A song by itself shows its facts there, once the selection rests.
        let part = song.medley.filter(|_| medley).map(|m| {
            let beats = m.end_beat - m.start_beat;
            let ms = beats * rsing_format::timing::ms_per_beat(song.metadata.bpm);
            let key = if m.automatic {
                "Auto medley: {duration}"
            } else {
                "Tagged medley: {duration}"
            };
            let clock = rsing_ui::song_list::clock(ms);
            let part = rsing_ui::i18n::message(key, &[("duration", clock)]);
            let mut line = Marked::default();
            if let Some(year) = song.metadata.year.filter(|&year| year > 0) {
                let mut facts = reasons.facts.iter();
                let found = facts.find(|fact| fact.kind == FactKind::Year);
                let found = found.map_or_else(Vec::new, |fact| fact.ranges.clone());
                line.add(DOT, &Marked::new(&year.to_string(), found));
            }
            line.add_text(DOT, &part);
            line
        });
        Self {
            lines: [
                reasons_line(&reasons, medley),
                Marked::new(&song.title, reasons.title),
                Marked::new(&song.artist, reasons.artist),
                part.unwrap_or_default(),
            ],
        }
    }
}
#[derive(Default)]
pub(super) struct CaptionDeck {
    pub previous: Option<SongCaption>,
    pub current: Option<SongCaption>,
    key: Option<(PathBuf, String, bool)>,
    revision: u64,
}
impl CaptionDeck {
    /// The selected song of the list.
    pub fn update(
        &mut self,
        song: Option<&rsing_library::SongIndexEntry>,
        list: &rsing_ui::SongSelectState,
    ) -> bool {
        let medley = list.medley_only;
        let key = song.map(|s| (s.txt_path.clone(), list.filter.clone(), medley));
        let next = song.map(|s| SongCaption::new(s, list.reasons(s), medley));
        let changed = self.key != key;
        if changed {
            self.previous = self.current.take();
            self.revision = self.revision.wrapping_add(1);
        }
        self.current = next;
        self.key = key;
        if self.current.is_none() {
            self.previous = None;
        }
        changed
    }
    pub fn revision(&self) -> u64 {
        self.revision
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_choice_for_a_medley_shows_the_year_too() {
        let mut song = crate::medley::tests::entry(0);
        song.metadata.bpm = 120.0;
        let line = |song: &_, medley| {
            let caption = SongCaption::new(song, Reasons::default(), medley);
            caption.lines[3].text.clone()
        };
        let without = line(&song, true);
        assert!(!without.is_empty() && !without.contains('·'), "{without}");
        song.metadata.year = Some(1984);
        assert_eq!(line(&song, true), format!("1984  ·  {without}"));
        assert_eq!(
            line(&song, false),
            "",
            "the facts of a single song come later"
        );
    }
    #[test]
    fn motion_shapes_and_hit_regions_agree() {
        let mut d = rsing_render::DrawList::new();
        d.rrect(20., 20., 100., 40., 5., rsing_render::ACCENT);
        let mut hits = vec![HitRegion::new(
            Rect::new(20., 20., 100., 40.),
            Action::Menu(0),
        )];
        let pose = MotionPose {
            offset: [18., 0.],
            alpha: 0.65,
        };
        apply_entry(
            pose,
            2.,
            &mut d,
            0,
            &mut hits,
            Rect::new(0., 0., 2560., 1440.),
        );
        assert_eq!(d.items[0].pos_size[0], 56.);
        assert_eq!(hits[0].rect.x, 56.);
        assert!(hits[0].contains([60., 30.]));
    }
    #[test]
    fn motion_interrupt_resize_and_modal_restore() {
        let mut m = UiMotion::default();
        m.update(
            AppState::MainMenu,
            false,
            0,
            0.,
            false,
            MotionPolicy::default(),
        );
        m.update(
            AppState::PlayerSelect,
            false,
            0,
            60.,
            false,
            MotionPolicy::default(),
        );
        assert!(m.entry.pose(0, MotionPolicy::default()).offset[0] > 0.);
        m.update(
            AppState::ConfirmQuit,
            false,
            0,
            60.,
            false,
            MotionPolicy::default(),
        );
        assert_eq!(m.entry.pose(0, MotionPolicy::default()).offset, [0., 0.]);
        m.update(
            AppState::MainMenu,
            false,
            0,
            0.,
            false,
            MotionPolicy::default(),
        );
        assert_eq!(m.entry.pose(0, MotionPolicy::default()).offset, [0., 0.]);
    }
    #[test]
    fn profile_cues_expire_coalesce_and_stay_in_setup() {
        let mut m = UiMotion::default();
        m.queue_profile(AppState::PlayerSelect, 0.);
        m.queue_profile(AppState::PlayerSelect, 50.);
        assert_eq!(m.take_profile(AppState::PlayerSelect, 100., true), None);
        assert_eq!(m.take_profile(AppState::PlayerSelect, 150., false), Some(2));
        assert_eq!(m.take_profile(AppState::PlayerSelect, 160., false), None);
        m.queue_profile(AppState::PlayerSelect, 200.);
        assert_eq!(m.take_profile(AppState::PlayerSelect, 951., false), None);
        m.queue_profile(AppState::PlayerSelect, 1000.);
        assert_eq!(m.take_profile(AppState::Settings, 1001., false), None);
        assert_eq!(m.take_profile(AppState::PlayerSelect, 1002., false), None);
    }
    #[test]
    fn paused_stage_keeps_dialog_navigation_and_start_identity() {
        let mut m = UiMotion {
            start_revision: 7,
            ..Default::default()
        };
        m.update(
            AppState::Gameplay,
            false,
            0,
            100.,
            false,
            MotionPolicy::default(),
        );
        let time = m.stage_time;
        m.countdown.observe(None, Some(m.start_revision));
        m.countdown.advance(250.);
        m.update(
            AppState::Gameplay,
            true,
            0,
            60.,
            false,
            MotionPolicy::default(),
        );
        m.update(
            AppState::Gameplay,
            true,
            0,
            60.,
            false,
            MotionPolicy::default(),
        );
        assert_eq!(m.stage_time, time);
        assert!(m.dt > 0.);
        assert!(m.dialog.pose(0, MotionPolicy::default()).alpha > 0.65);
        m.update(
            AppState::Gameplay,
            false,
            0,
            60.,
            false,
            MotionPolicy::default(),
        );
        m.countdown.observe(None, Some(m.start_revision));
        assert_eq!(m.countdown.opening_age_ms(), None);
    }
}

#[cfg(test)]
mod button_tests {
    use super::*;

    const W: f32 = 1280.;
    const H: f32 = 720.;
    const STROKE: f32 = 4.;

    fn hits() -> Vec<HitRegion> {
        (0..3)
            .map(|i| {
                let r = Rect::new(100., 100. + i as f32 * 60., 200., 48.);
                HitRegion::new(r, Action::Menu(i)).rounded(15.)
            })
            .collect()
    }

    /// One frame of three rows, each a single rectangle; returns the outlines
    /// as (rectangle, radius) and the drawn rows.
    fn frame(
        motion: &mut UiMotion,
        focus: usize,
        hovered: Option<usize>,
        held: Option<Action>,
        dt: f64,
    ) -> (Vec<([f32; 4], f32)>, Vec<f32>) {
        begin_frame();
        motion.update(
            AppState::MainMenu,
            false,
            0,
            dt,
            false,
            MotionPolicy::default(),
        );
        motion.entry.settle();
        let mut list = DrawList::new();
        let mut hits = hits();
        for (i, hit) in hits.iter().enumerate() {
            let r = hit.rect;
            list.rrect(r.x, r.y, r.w, r.h, 15., TEXT);
            mark_group(i, i + 1, i, r, hit.action);
            if i == focus {
                mark_focus(hit.action, r, 15.);
            }
        }
        motion.finish(&mut list, &mut hits, hovered, held, W, H);
        let outlines = list.items[3..]
            .iter()
            .filter(|i| i.params[0] == STROKE)
            .map(|i| (i.aux, i.params[1]))
            .collect();
        let rows = list.items[..3].iter().map(|i| i.pos_size[1]).collect();
        (outlines, rows)
    }

    #[test]
    fn an_open_dialog_is_split_from_the_screen_behind_it() {
        // Canti is drawn between the two: behind the dialog and its shade.
        let mut motion = UiMotion::default();
        begin_frame();
        let mut list = DrawList::new();
        list.rrect(100., 100., 200., 48., 15., TEXT);
        let screen = motion.finish(&mut list, &mut hits(), None, None, W, H);
        assert_eq!((list.items.len(), screen.items.len()), (1, 0));
        list.rrect(0., 0., W, H, 0., TEXT);
        mark_dialog(list.items.len());
        list.rrect(300., 200., 600., 300., 15., TEXT);
        let dialog = motion.finish(&mut list, &mut hits(), None, None, W, H);
        assert_eq!(list.items.len(), 1);
        assert_eq!(dialog.items[0].pos_size, [0., 0., W, H]);
        assert_eq!(dialog.items.len(), 2);
    }

    #[test]
    fn a_hovered_focused_row_has_one_outline_parallel_to_its_corners() {
        let mut motion = UiMotion::default();
        frame(&mut motion, 0, None, None, 0.);
        frame(&mut motion, 1, Some(1), None, 100.);
        let (outlines, rows) = frame(&mut motion, 1, Some(1), None, 100.);
        assert_eq!(outlines.len(), 1);
        let ([x, y, w, h], radius) = outlines[0];
        let gap = 100. - x;
        assert!(gap > 0. && radius == 15. + gap);
        // The outline moves with the raised row, not beside it.
        assert_eq!([y, w, h], [rows[1] - gap, 200. + 2. * gap, 48. + 2. * gap]);
        assert!(rows[1] < 160. && rows[0] == 100. && rows[2] == 220.);
        // Another control under the pointer gets its own outline.
        assert_eq!(frame(&mut motion, 1, Some(2), None, 100.).0.len(), 2);
    }

    #[test]
    fn a_row_rises_gradually_and_sinks_while_the_button_is_held() {
        let mut motion = UiMotion::default();
        for _ in 0..3 {
            frame(&mut motion, 0, None, None, 100.);
        }
        let raised = frame(&mut motion, 0, Some(0), None, 16.).1[0];
        assert!(raised < 100.);
        // The next row starts from rest while the old one is still up.
        let (_, rows) = frame(&mut motion, 1, None, None, 1.);
        assert_eq!(rows[..2], [raised, 160.]);
        for _ in 0..3 {
            frame(&mut motion, 0, Some(0), None, 100.);
        }
        let held = Some(Action::Menu(0));
        for _ in 0..5 {
            frame(&mut motion, 0, Some(0), held, 100.);
        }
        assert!(frame(&mut motion, 0, Some(0), held, 16.).1[0] > raised);
        // Leaving the control with the button down lets it go again.
        for _ in 0..3 {
            frame(&mut motion, 0, None, held, 100.);
        }
        assert_eq!(frame(&mut motion, 0, None, held, 16.).1[0], raised);
    }

    #[test]
    fn the_fill_crosses_over_with_the_ring_and_starts_complete_on_a_new_screen() {
        let fills = || [0, 1].map(|i| fill(Action::Menu(i), i == 1));
        let mut motion = UiMotion::default();
        // Before anything is published the selection decides alone.
        frame(&mut motion, 0, None, None, 0.);
        assert_eq!(fills(), [0., 1.]);
        // An opening screen shows its selection filled, without a fade.
        frame(&mut motion, 0, None, None, 16.);
        assert_eq!(fills(), [1., 0.]);
        frame(&mut motion, 1, None, None, 16.);
        frame(&mut motion, 1, None, None, 40.);
        let [old, new] = fills();
        assert!(old > 0. && old < 1. && new > 0. && new < 1.);
        frame(&mut motion, 1, None, None, 100.);
        frame(&mut motion, 1, None, None, 100.);
        assert_eq!(fills(), [0., 1.]);
        // Rows of the next screen share the same actions; none may inherit.
        let policy = MotionPolicy::default();
        motion.update(AppState::Settings, false, 0, 16., false, policy);
        assert_eq!(fill(Action::Menu(1), false), 0.);
        assert_eq!(fill(Action::Menu(0), true), 1.);
    }

    #[test]
    fn resizing_keeps_the_focus_visible() {
        let mut motion = UiMotion::default();
        frame(&mut motion, 0, None, None, 0.);
        frame(&mut motion, 1, None, None, 30.);
        motion.reflow();
        let (outlines, _) = frame(&mut motion, 1, None, None, 0.);
        assert_eq!(outlines.len(), 1);
        assert_eq!(motion.controls.focus_amount(Action::Menu(1)), 1.);
    }
}
