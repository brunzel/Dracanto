//! Bounded presentation state. None of these clocks can advance a song.
use crate::pointer::Action;
use rsing_library::MotionMode;
use rsing_render::Rect;
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionPolicy {
    pub mode: MotionMode,
}
impl MotionPolicy {
    pub fn reduced(self) -> bool {
        self.mode == MotionMode::Reduced
    }
    pub fn amplitude(self) -> f32 {
        match self.mode {
            MotionMode::Reduced => 0.,
            MotionMode::Normal => 1.,
            MotionMode::Vivid => 1.35,
        }
    }
}
// Like the theme/i18n frame context: copied once on the UI thread, never shared
// with media workers. Explicit models remain usable without a renderer.
thread_local! { static POLICY: std::cell::Cell<MotionPolicy> = const { std::cell::Cell::new(MotionPolicy{mode:MotionMode::Normal}) }; }
pub fn policy() -> MotionPolicy {
    POLICY.with(|p| p.get())
}
pub fn set_policy(value: MotionPolicy) {
    POLICY.with(|p| p.set(value));
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MotionPose {
    pub offset: [f32; 2],
    pub alpha: f32,
}
impl Default for MotionPose {
    fn default() -> Self {
        Self {
            offset: [0.; 2],
            alpha: 1.,
        }
    }
}
#[derive(Debug, Default)]
pub struct MotionClock {
    time: f64,
}
impl MotionClock {
    pub fn advance(&mut self, dt_ms: f64, suspended: bool) -> f64 {
        let dt = if suspended || !dt_ms.is_finite() {
            0.
        } else {
            dt_ms.clamp(0., 100.)
        };
        self.time += dt;
        dt
    }
    pub fn now_ms(&self) -> f64 {
        self.time
    }
}
pub fn ease(t: f64) -> f32 {
    (1. - (1. - t.clamp(0., 1.)).powi(3)) as f32
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum EntryKind {
    Forward,
    Back,
    Page,
    Dialog,
    #[default]
    None,
}
#[derive(Debug, Default)]
pub struct ScreenMotion {
    kind: EntryKind,
    revision: Option<u64>,
    age: f64,
}
impl ScreenMotion {
    pub fn enter(&mut self, kind: EntryKind, revision: u64) {
        if self.revision != Some(revision) {
            self.kind = kind;
            self.revision = Some(revision);
            self.age = 0.;
        }
    }
    pub fn advance(&mut self, dt: f64) {
        if dt.is_finite() {
            self.age = (self.age + dt.max(0.)).min(1000.);
        }
    }
    pub fn settle(&mut self) {
        self.age = 1000.;
    }
    pub fn pose(&self, group: usize, policy: MotionPolicy) -> MotionPose {
        if policy.reduced() || self.kind == EntryKind::None {
            return MotionPose::default();
        }
        let duration = if self.kind == EntryKind::Dialog {
            160.
        } else {
            220.
        };
        let t = ease((self.age - group.min(3) as f64 * 45.) / duration);
        let direction = match self.kind {
            EntryKind::Forward => [18., 0.],
            EntryKind::Back => [-18., 0.],
            EntryKind::Page => [0., 12.],
            EntryKind::Dialog => [0., 8.],
            EntryKind::None => [0., 0.],
        };
        MotionPose {
            offset: direction.map(|v| v * (1. - t) * policy.amplitude()),
            alpha: 0.65 + 0.35 * t,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct FocusTarget {
    pub action: Action,
    pub rect: Rect,
    /// Corner radius of the control; its focus ring runs parallel to it.
    pub radius: f32,
    pub revision: u64,
}
#[derive(Clone, Copy, Debug)]
struct Press {
    action: Action,
    amount: f64,
    held: bool,
}
const FOCUS_IN_MS: f64 = 140.;
const FOCUS_OUT_MS: f64 = 110.;
const HOVER_IN_MS: f64 = 90.;
const PRESS_IN_MS: f64 = 50.;
const PRESS_OUT_MS: f64 = 130.;
/// Rings still fading while the focus runs through a list.
const MAX_RINGS: usize = 6;

/// Focus, hover and press state of the visible controls.
///
/// Every ring stays on its own control: the new one closes in while the old
/// one fades, so no outline ever crosses the labels between them.
#[derive(Debug, Default)]
pub struct ControlMotion {
    /// The current focus is the last ring.
    rings: Vec<(FocusTarget, f64)>,
    focused: bool,
    hover: Option<(Action, f64)>,
    press: Option<Press>,
}
impl ControlMotion {
    pub fn focus(&mut self, target: Option<FocusTarget>) {
        self.focused = target.is_some();
        let Some(target) = target else { return };
        let known = self
            .rings
            .iter()
            .position(|(r, _)| r.action == target.action && r.revision == target.revision);
        // Coming back to a fading ring continues from where it is. The first
        // ring of a screen is visible from its first frame, like the screen.
        let first = if self.rings.is_empty() { 0.3 } else { 0. };
        let amount = known.map_or(first, |i| self.rings.remove(i).1);
        if self.rings.len() == MAX_RINGS {
            self.rings.remove(0);
        }
        self.rings.push((target, amount));
    }
    pub fn hover(&mut self, action: Option<Action>) {
        if self.hover.map(|h| h.0) != action {
            self.hover = action.map(|a| (a, 0.));
        }
    }
    /// The control under a mouse button that is still down.
    pub fn hold(&mut self, action: Option<Action>) {
        match (action, &mut self.press) {
            (Some(action), Some(press)) if press.action == action => press.held = true,
            (Some(action), press) => {
                *press = Some(Press {
                    action,
                    amount: 0.,
                    held: true,
                })
            }
            (None, Some(press)) => press.held = false,
            (None, None) => {}
        }
    }
    /// A key or a completed click: pressed at once, then released.
    pub fn activate(&mut self, action: Action) {
        self.press = Some(Press {
            action,
            amount: 1.,
            held: false,
        });
    }
    pub fn advance(&mut self, dt: f64, policy: MotionPolicy) {
        let dt = if dt.is_finite() { dt.max(0.) } else { 0. };
        // Reduced motion shows the same states without the way between them.
        let step = |ms: f64| if policy.reduced() { 1. } else { dt / ms };
        let current = self.rings.len().wrapping_sub(1);
        let focused = self.focused;
        for (i, (_, amount)) in self.rings.iter_mut().enumerate() {
            *amount = if focused && i == current {
                (*amount + step(FOCUS_IN_MS)).min(1.)
            } else {
                *amount - step(FOCUS_OUT_MS)
            };
        }
        // A frame without elapsed time must not drop the ring that just began.
        let keep = self.focused.then(|| self.rings.last().map(|r| r.0.action));
        self.rings
            .retain(|(r, amount)| *amount > 0. || keep.flatten() == Some(r.action));
        if let Some((_, amount)) = &mut self.hover {
            *amount = (*amount + step(HOVER_IN_MS)).min(1.);
        }
        if let Some(press) = &mut self.press {
            press.amount = if press.held {
                (press.amount + step(PRESS_IN_MS)).min(1.)
            } else {
                press.amount - step(PRESS_OUT_MS)
            };
            if press.amount <= 0. {
                self.press = None;
            }
        }
    }
    /// Every visible ring with its progress from 0 (gone) to 1 (focused).
    pub fn rings(&self) -> impl Iterator<Item = (FocusTarget, f32)> + '_ {
        self.rings.iter().map(|(r, amount)| (*r, ease(*amount)))
    }
    pub fn focus_amount(&self, action: Action) -> f32 {
        self.rings()
            .find(|(r, _)| r.action == action)
            .map_or(0., |(_, amount)| amount)
    }
    /// How far each control is filled as the selected one. A screen opens with
    /// its selection already filled; from then on the fill follows the rings.
    pub fn fills(&self) -> Vec<(Action, f32)> {
        match self.rings[..] {
            [(only, _)] if self.focused => vec![(only.action, 1.)],
            _ => self.rings().map(|(r, amount)| (r.action, amount)).collect(),
        }
    }
    pub fn is_focused(&self, action: Action) -> bool {
        self.focused && self.rings.last().is_some_and(|r| r.0.action == action)
    }
    pub fn hover_amount(&self) -> f32 {
        self.hover.map_or(0., |(_, amount)| ease(amount))
    }
    pub fn pressed(&self) -> Option<(Action, f32)> {
        self.press.map(|p| (p.action, ease(p.amount)))
    }
    pub fn press_amount(&self, action: Action) -> f32 {
        self.pressed()
            .filter(|(a, _)| *a == action)
            .map_or(0., |(_, amount)| amount)
    }
    /// A changed layout moves controls: finish fades instead of showing them
    /// at their old places.
    pub fn settle(&mut self) {
        let current = self.focused.then(|| self.rings.pop()).flatten();
        self.rings.clear();
        self.rings.extend(current.map(|(target, _)| (target, 1.)));
    }
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

thread_local! {
    static FOCUS: std::cell::Cell<Option<FocusTarget>> = const { std::cell::Cell::new(None) };
    static DIALOG: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    static FILLS: std::cell::RefCell<Vec<(Action, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Published once per frame, before the screen is drawn.
pub fn set_fills(fills: Vec<(Action, f32)>) {
    FILLS.with(|f| *f.borrow_mut() = fills);
}
/// Fill of a control from 0 to 1. Without a running transition, as on the
/// first frame of a screen, it is simply whether the control is selected.
pub fn fill(action: Action, selected: bool) -> f32 {
    FILLS.with(|f| {
        let fills = f.borrow();
        if fills.is_empty() {
            return f32::from(selected);
        }
        fills.iter().find(|f| f.0 == action).map_or(0., |f| f.1)
    })
}
/// Rendered focus is observed by the app, never used to dispatch a command.
pub fn mark_focus(action: Action, rect: Rect, radius: f32) {
    FOCUS.with(|f| {
        f.set(Some(FocusTarget {
            action,
            rect,
            radius,
            revision: 0,
        }))
    });
}
pub fn take_focus() -> Option<FocusTarget> {
    FOCUS.with(|f| f.take())
}
/// A dialog begins at `start`, right behind the dark layer over the screen.
pub fn mark_dialog(start: usize) {
    DIALOG.with(|d| d.set(Some(start)));
    FOCUS.with(|f| f.set(None));
}
pub fn take_dialog() -> Option<usize> {
    DIALOG.with(|d| d.take())
}
pub fn begin_frame() {
    take_focus();
    take_dialog();
    take_groups();
}

/// Bounded draw spans for independently entering control groups.
#[derive(Clone, Debug)]
pub struct EntryGroup {
    pub range: std::ops::Range<usize>,
    pub group: usize,
    pub rect: Rect,
    pub action: Action,
}
thread_local! {static GROUPS:std::cell::RefCell<Vec<EntryGroup>>=const{std::cell::RefCell::new(Vec::new())};}
pub fn mark_group(start: usize, end: usize, group: usize, rect: Rect, action: Action) {
    GROUPS.with(|g| {
        let mut g = g.borrow_mut();
        if g.len() < 64 {
            g.push(EntryGroup {
                range: start..end,
                group,
                rect,
                action,
            });
        }
    });
}
pub fn take_groups() -> Vec<EntryGroup> {
    GROUPS.with(|g| std::mem::take(&mut *g.borrow_mut()))
}
