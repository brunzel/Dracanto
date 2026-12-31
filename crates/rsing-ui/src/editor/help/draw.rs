//! The picture of the help.

use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::time::Duration;

use rsing_render::*;

use super::super::draw::{sign, Canvas};
use super::super::{Cap, Command, Key, Keymap, Reach, Shortcut};
use super::{guessed, items, Help, Item, Keyboard, State, Step, Target};
use crate::i18n::{language, tr};
use crate::pad;
use crate::pointer::{Action, HitRegion};
use crate::starlight::{fit, panel, paragraph};
use crate::viewport_scale;

/// Everything that the help shows.
pub struct HelpView<'a> {
    pub help: &'a Help,
    pub keymap: &'a Keymap,
    pub keyboard: Keyboard<'a>,
    pub now: Duration,
}

const ROW: f32 = 30.0;

/// Where everything is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Frame {
    pub panel: Rect,
    pub title: Rect,
    pub list: Rect,
    /// The keys of a command, left of its text.
    pub keys: f32,
    pub status: Rect,
    pub buttons: Rect,
    pub scale: f32,
}

impl Frame {
    pub fn new(w: f32, h: f32) -> Self {
        let s = viewport_scale(w, h);
        let width = (w - 80.0 * s).min(1200.0 * s);
        let panel = Rect::new((w - width) / 2.0, 20.0 * s, width, h - 40.0 * s);
        let (x, w) = (panel.x + 24.0 * s, panel.w - 48.0 * s);
        let row = |y, h| Rect::new(x, y, w, h);
        let buttons = row(panel.bottom() - 54.0 * s, 38.0 * s);
        let status = row(buttons.y - 52.0 * s, 44.0 * s);
        let top = panel.y + 58.0 * s;
        Self {
            panel,
            title: row(panel.y + 12.0 * s, 38.0 * s),
            list: row(top, status.y - 6.0 * s - top),
            keys: 372.0 * s,
            status,
            buttons,
            scale: s,
        }
    }

    pub fn rows(&self) -> usize {
        ((self.list.h / (ROW * self.scale)) as usize).max(1)
    }

    fn row(&self, number: usize) -> Rect {
        let h = ROW * self.scale;
        // The bar that shows the place in the list is right of it.
        let w = self.list.w - 16.0 * self.scale;
        Rect::new(self.list.x, self.list.y + number as f32 * h, w, h)
    }
}

/// Measured texts. Laying text out is the expensive part, so every line is
/// measured once per size, when it is seen for the first time.
#[derive(Debug, Default)]
pub(super) struct Laid {
    key: Option<(Frame, rsing_library::Language, Option<String>)>,
    /// The signs that can be drawn, by key.
    labels: HashMap<Key, char>,
    /// Some keys have the names of a US keyboard.
    guessed: bool,
    lines: Vec<Option<Rc<Line>>>,
    buttons: Vec<(Step, Rc<Button>)>,
}

#[derive(Debug)]
pub(super) struct Line {
    text: String,
    font: FontSpec,
    shortcuts: Vec<Keys>,
}

/// A measured shortcut.
#[derive(Debug)]
struct Keys {
    caps: Vec<MeasuredCap>,
    width: f32,
    /// It reaches its command.
    works: bool,
}

#[derive(Debug)]
struct MeasuredCap {
    cap: Cap,
    /// Of what is printed on it.
    inner: f32,
    width: f32,
}

#[derive(Debug)]
struct Button {
    keys: Keys,
    text: String,
    font: FontSpec,
    width: f32,
}

/// What the player has pressed as new keys.
enum Pressed {
    Nothing,
    /// They have a command already.
    Keys(Keys),
}

const GAP: f32 = 4.0;
/// Between two shortcuts of a command.
const BETWEEN: f32 = 18.0;
const ARROW: f32 = 13.0;

fn cap_font(s: f32) -> FontSpec {
    FontSpec::body(13.0 * s)
}

fn measure_keys(text: &mut TextRenderer, caps: Vec<Cap>, works: bool, s: f32) -> Keys {
    let caps: Vec<MeasuredCap> = caps
        .into_iter()
        .map(|cap| {
            let inner = match &cap {
                Cap::Name(name) => text.measure(name, cap_font(s), None).0,
                Cap::Icon(_) => ARROW * s,
            };
            let width = (inner + 14.0 * s).max(24.0 * s);
            MeasuredCap { cap, inner, width }
        })
        .collect();
    let gaps = GAP * s * caps.len().saturating_sub(1) as f32;
    Keys {
        width: caps.iter().map(|cap| cap.width).sum::<f32>() + gaps,
        caps,
        works,
    }
}

/// How much smaller the keys of a line are, and which of them are shown: the
/// marked one always.
pub(super) fn fitting(widths: &[f32], gap: f32, room: f32, marked: usize) -> (f32, Range<usize>) {
    let total = |range: Range<usize>| {
        let gaps = gap * range.len().saturating_sub(1) as f32;
        widths[range].iter().sum::<f32>() + gaps
    };
    let whole = total(0..widths.len());
    if whole <= room {
        return (1.0, 0..widths.len());
    }
    const SMALLEST: f32 = 0.7;
    let scale = (room / whole).max(SMALLEST);
    if whole * scale <= room {
        return (scale, 0..widths.len());
    }
    let marked = marked.min(widths.len() - 1);
    let mut shown = marked..marked + 1;
    // First back to the beginning, then on to the end.
    while shown.start > 0 && total(shown.start - 1..shown.end) * scale <= room {
        shown.start -= 1;
    }
    while shown.end < widths.len() && total(shown.start..shown.end + 1) * scale <= room {
        shown.end += 1;
    }
    let alone = room / widths[marked].max(1.0);
    (scale.min(alone), shown)
}

impl Laid {
    /// Forget everything if it was for another picture.
    fn prepare(&mut self, view: &HelpView, text: &mut TextRenderer, frame: Frame) {
        // The confirm sign changes on both a style change and a button swap.
        let key = Some((frame, language(), pad::sign(PadSign::South)));
        if self.key == key {
            return;
        }
        let font = cap_font(frame.scale);
        let labels = Key::ALL.iter().filter_map(|key| {
            let label = (view.keyboard.labels)(*key)?;
            let drawn = label.is_ascii() || text.embeds(&label.to_string(), font);
            drawn.then_some((*key, label))
        });
        *self = Self {
            key,
            labels: labels.collect(),
            guessed: guessed(view.keymap, view.keyboard),
            lines: vec![None; Command::ALL.len()],
            buttons: Vec::new(),
        };
    }

    fn caps(&self, shortcut: &Shortcut, mac: bool) -> Vec<Cap> {
        shortcut.caps(|key| self.labels.get(&key).copied(), mac)
    }

    fn line(
        &mut self,
        view: &HelpView,
        text: &mut TextRenderer,
        frame: &Frame,
        command: Command,
    ) -> Rc<Line> {
        if let Some(line) = &self.lines[command as usize] {
            return line.clone();
        }
        let (s, keyboard) = (frame.scale, view.keyboard);
        let shortcuts = view.keymap.chords(command).iter().map(|own| {
            let reach = view.keymap.reach(command, *own, keyboard.labels);
            let caps = self.caps(own, keyboard.mac);
            measure_keys(text, caps, reach == Reach::Works, s)
        });
        let shortcuts: Vec<Keys> = shortcuts.collect();
        let room = frame.row(0).w - frame.keys - 28.0 * s - pad_column(view.help, s);
        let (content, font) = fit(text, &command.help(), FontSpec::body(16.0 * s), room, 0.65);
        let line = Rc::new(Line {
            text: content,
            font,
            shortcuts,
        });
        self.lines[command as usize] = Some(line.clone());
        line
    }

    fn button(
        &mut self,
        text: &mut TextRenderer,
        (step, chord, name): (Step, &str, &str),
        mac: bool,
        s: f32,
    ) -> Rc<Button> {
        if let Some((_, button)) = self.buttons.iter().find(|(own, _)| *own == step) {
            return button.clone();
        }
        let sign = match step {
            Step::Replace => PadSign::LeftShoulder,
            Step::Add => PadSign::RightShoulder,
            Step::Remove => PadSign::West,
            Step::Reset => PadSign::North,
            Step::ResetAll => PadSign::Start,
            Step::Close | Step::Cancel => PadSign::East,
            Step::Accept => PadSign::South,
        };
        let caps = match pad::sign(sign) {
            Some(button) => vec![Cap::Name(button)],
            None => self.caps(&chord.parse().expect("the table is tested"), mac),
        };
        let keys = measure_keys(text, caps, true, s);
        let font = FontSpec::body(15.0 * s);
        let (content, font) = fit(text, tr(name), font, 150.0 * s, 0.65);
        let width = text.measure(&content, font, None).0 + keys.width + 34.0 * s;
        let button = Rc::new(Button {
            keys,
            text: content,
            font,
            width,
        });
        self.buttons.push((step, button.clone()));
        button
    }
}

/// Draw the help over the editor and say where a click does something. Clicks
/// do not reach what is below.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    view: &HelpView<'_>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let help = view.help;
    let frame = Frame::new(w, h);
    help.rows.set(frame.rows());
    let laid = &mut *help.laid.borrow_mut();
    laid.prepare(view, text, frame);
    hits.clear();
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(170.0 / 255.0));
    let mut canvas = Canvas {
        gpu,
        text,
        list,
        s: frame.scale,
    };
    let c = &mut canvas;
    panel(c.list, frame.panel, frame.scale, ACCENT);
    draw_title(c, laid.guessed, frame.title, help);
    let pressed = match &help.state {
        State::Waiting { .. } if pad::active() => {
            let shortcut = Shortcut {
                chord: help.pad_chord,
                printed: false,
            };
            let caps = laid.caps(&shortcut, view.keyboard.mac);
            Some(Pressed::Keys(measure_keys(c.text, caps, true, c.s)))
        }
        State::Waiting { .. } => Some(Pressed::Nothing),
        State::Taken { press, owners, .. } => {
            let taken = view.keymap.meant(owners[0], *press);
            let caps = taken.map(|own| laid.caps(own, view.keyboard.mac));
            let keys = measure_keys(c.text, caps.unwrap_or_default(), true, c.s);
            Some(Pressed::Keys(keys))
        }
        State::Looking | State::ResettingAll => None,
    };
    let top = help.top.min(help.last_top());
    for (row, item) in items().skip(top).take(frame.rows()).enumerate() {
        let rect = frame.row(row);
        match item {
            Item::Title(group) => draw_group(c, tr(group.title()), rect),
            Item::Command(command) => {
                let line = laid.line(view, c.text, &frame, command);
                let pressed = pressed.as_ref();
                draw_command(c, view, &line, command, pressed, &frame, rect, hits);
            }
        }
    }
    draw_bar(c, help, &frame, hits);
    draw_status(c, view, laid, frame.status);
    draw_buttons(c, view, laid, frame.buttons, hits);
}

fn draw_title(c: &mut Canvas, guessed: bool, rect: Rect, help: &Help) {
    let s = c.s;
    let y = rect.centery();
    let font = FontSpec::heading(25.0 * s);
    let (title, font) = fit(c.text, tr("Commands and keys"), font, rect.w * 0.45, 0.65);
    let width = c.line(&title, rect.x, y, font, TEXT);
    let note = if pad::active() {
        controller_hint(help)
    } else if guessed {
        Some(tr("Keys that you have not pressed yet are named as on a US keyboard.").to_string())
    } else {
        None
    };
    if let Some(note) = note {
        let room = rect.w - width - 40.0 * s;
        let (note, font) = fit(c.text, &note, FontSpec::body(14.0 * s), room, 0.65);
        let width = c.text.measure(&note, font, None).0;
        c.line(&note, rect.right() - width, y, font, TEXT_DIM);
    }
}

fn controller_hint(help: &Help) -> Option<String> {
    use PadSign::*;
    if help.question() {
        return None;
    }
    let parts: &[(PadSign, &str)] = if help.listens() {
        &[
            (Horizontal, "Key"),
            (Vertical, "±10"),
            (West, "Shift"),
            (North, "Ctrl"),
            (RightShoulder, "Alt"),
            (South, "Done"),
        ]
    } else {
        let confirm = match help.to_run() {
            None => "Close",
            Some(Command::Leave) if help.typing_bpm => "Cancel",
            Some(Command::EditBpm) if help.typing_bpm => "Done",
            Some(_) => "Run command",
        };
        return Some(format!(
            "{}    {}    {}",
            pad::caption("Up/Down", tr("Select")),
            pad::caption("PgUp/PgDn", tr("Previous or next page")),
            pad::caption("Enter", tr(confirm))
        ));
    };
    Some(
        parts
            .iter()
            .map(|(sign, text)| {
                let text = if *text == "±10" { *text } else { tr(text) };
                format!("{} {text}", pad::sign(*sign).unwrap_or_default())
            })
            .collect::<Vec<_>>()
            .join("    "),
    )
}

fn draw_group(c: &mut Canvas, title: &str, rect: Rect) {
    let s = c.s;
    let font = FontSpec::heading(15.0 * s);
    let y = rect.centery() + 2.0 * s;
    let width = c.line(title, rect.x + 14.0 * s, y, font, ACCENT);
    let x = rect.x + 26.0 * s + width;
    let right = rect.right() - 10.0 * s;
    if x < right {
        c.list.line(x, y, right, y, s.max(1.0), PANEL_BORDER);
    }
}

fn pad_column(help: &Help, scale: f32) -> f32 {
    if help.pad_labels.is_empty() {
        0.0
    } else {
        96.0 * scale
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_command(
    c: &mut Canvas,
    view: &HelpView,
    line: &Line,
    command: Command,
    pressed: Option<&Pressed>,
    frame: &Frame,
    rect: Rect,
    hits: &mut Vec<HitRegion>,
) {
    let (help, s) = (view.help, c.s);
    let Rect { x, y, w, h } = rect;
    let radius = 8.0 * s;
    let marked = help.selected == command;
    let action = |target| Action::EditorHelp(target);
    hits.push(HitRegion::new(rect, action(Target::Command(command))).rounded(radius));
    if marked {
        c.list.rrect(x, y, w, h, radius, ACCENT.with_alpha(0.16));
        c.list
            .rrect_stroke(x, y, w, h, radius, 1.5 * s, ACCENT.with_alpha(0.8));
    }
    let middle = rect.centery();
    if view.keymap.changed(command) {
        // The player's own choice.
        let d = 6.0 * s;
        c.list.circle(x + 6.0 * s, middle - d / 2.0, d, ACCENT2);
    }
    let left = x + 18.0 * s;
    let text = left + frame.keys;
    let width = pad_column(help, s);
    if let Some((_, label)) = help.pad_labels.iter().find(|(own, _)| *own == command) {
        let (label, font) = fit(
            c.text,
            label,
            FontSpec::body(17.0 * s),
            width - 8.0 * s,
            0.65,
        );
        c.line(&label, text, middle, font, TEXT);
    }
    c.line(&line.text, text + width, middle, line.font, TEXT);
    let field = Rect::new(left, y, frame.keys - 14.0 * s, h);
    match pressed {
        Some(pressed) if marked => return draw_waiting(c, pressed, field),
        _ => {}
    }
    if line.shortcuts.is_empty() {
        c.icon("cross", left, middle, 12.0 * s, GOLD);
        let room = frame.keys - 40.0 * s;
        let font = FontSpec::body(14.0 * s);
        let (none, font) = fit(c.text, tr("No shortcut"), font, room, 0.65);
        c.line(&none, left + 20.0 * s, middle, font, TEXT_DIM);
        return;
    }
    let widths: Vec<f32> = line.shortcuts.iter().map(|keys| keys.width).collect();
    let number = if marked { help.shortcut } else { 0 };
    let room = frame.keys - 14.0 * s;
    // Marks for more than there is room for stand at both ends.
    let (scale, shown) = fitting(&widths, BETWEEN * s, room - 24.0 * s, number);
    let mut at = left;
    let more = |c: &mut Canvas, at: f32| {
        let font = FontSpec::body(14.0 * s);
        c.line("…", at, middle, font, TEXT_DIM);
    };
    if shown.start > 0 {
        more(c, at);
        at += 14.0 * s;
    }
    for i in shown.clone() {
        if i > shown.start {
            let gap = BETWEEN * s * scale;
            let font = FontSpec::body(13.0 * s * scale);
            let width = c.text.measure("/", font, None).0;
            c.line("/", at + (gap - width) / 2.0, middle, font, TEXT_DIM);
            at += gap;
        }
        let keys = &line.shortcuts[i];
        let width = keys.width * scale;
        let place = Rect::new(at, y, width, h);
        draw_keys(c, keys, at, middle, scale);
        if line.shortcuts.len() > 1 {
            hits.push(HitRegion::new(place, action(Target::Shortcut(command, i))).rounded(radius));
            if marked && i == number {
                let (top, high) = (y + 2.0 * s, h - 4.0 * s);
                let (x, w) = (at - 3.0 * s, width + 6.0 * s);
                c.list
                    .rrect_stroke(x, top, w, high, 7.0 * s, 1.5 * s, ACCENT);
            }
        }
        at += width;
    }
    if shown.end < line.shortcuts.len() {
        more(c, at + 4.0 * s);
    }
}

/// The keys of a shortcut, from `x` on. One that does not reach its command
/// is crossed out.
fn draw_keys(c: &mut Canvas, keys: &Keys, x: f32, y: f32, scale: f32) {
    let s = c.s * scale;
    let h = 22.0 * s;
    let start = c.list.items.len();
    let mut at = x;
    for MeasuredCap { cap, inner, width } in &keys.caps {
        let (inner, width) = (inner * scale, width * scale);
        let left = at + (width - inner) / 2.0;
        let (top, radius) = (y - h / 2.0, 5.0 * s);
        c.list.rrect(at, top, width, h, radius, SURFACE_SOFT);
        c.list
            .rrect_stroke(at, top, width, h, radius, s.max(1.0), BORDER);
        match cap {
            Cap::Icon(name) => c.icon(name, left, y, inner, TEXT),
            Cap::Name(name) => {
                c.line(name, left, y, cap_font(s), TEXT);
            }
        }
        at += width + GAP * s;
    }
    if !keys.works {
        c.list.present_since(start, [0.0, 0.0], 0.7);
        let right = x + keys.width * scale;
        c.list
            .line(x - 2.0 * s, y, right + 2.0 * s, y, 2.0 * s, GOLD);
    }
}

/// The field in the place of the keys while new ones are awaited.
fn draw_waiting(c: &mut Canvas, pressed: &Pressed, rect: Rect) {
    let s = c.s;
    let (y, h, radius) = (rect.y + 2.0 * s, rect.h - 4.0 * s, 7.0 * s);
    let Rect { x, w, .. } = rect;
    c.list.rrect(x, y, w, h, radius, PANEL.lerp(ACCENT, 0.12));
    c.list.rrect_stroke(x, y, w, h, radius, 2.0 * s, ACCENT);
    if let Pressed::Keys(keys) = pressed {
        let scale = ((w - 12.0 * s) / keys.width).min(1.0);
        return draw_keys(c, keys, x + 6.0 * s, rect.centery(), scale * 0.9);
    }
    let font = FontSpec::body(14.0 * s);
    let (text, font) = fit(c.text, tr("Press the new keys"), font, w - 24.0 * s, 0.65);
    c.line(&text, x + 12.0 * s, rect.centery(), font, TEXT);
}

/// How far down the list is.
fn draw_bar(c: &mut Canvas, help: &Help, frame: &Frame, hits: &mut Vec<HitRegion>) {
    let Some([start, length]) = help.thumb() else {
        return;
    };
    let (s, list) = (c.s, frame.list);
    let (w, h) = (6.0 * s, frame.rows() as f32 * ROW * s);
    let x = list.right() - w;
    c.list
        .rrect(x, list.y, w, h, w / 2.0, PANEL_BORDER.with_alpha(0.5));
    let (y, high) = (list.y + start * h, length * h);
    c.list.rrect(x, y, w, high, w / 2.0, TEXT_DIM);
    // Wider than it looks, so that it is easy to take.
    let around = Rect::new(x - 7.0 * s, list.y, w + 20.0 * s, h);
    hits.push(HitRegion::new(around, Action::EditorHelp(Target::Bar)));
}

fn draw_status(c: &mut Canvas, view: &HelpView, laid: &Laid, rect: Rect) {
    let labels = |key: Key| laid.labels.get(&key).copied();
    let keyboard = Keyboard {
        labels: &labels,
        ..view.keyboard
    };
    let Some(status) = view.help.status(view.now, view.keymap, keyboard) else {
        return;
    };
    let s = c.s;
    let mut x = rect.x + 14.0 * s;
    if let Some(level) = status.level {
        let (icon, color) = sign(level);
        let Rect { x: left, y, w, h } = rect;
        c.list
            .rrect(left, y, w, h, 10.0 * s, PANEL.lerp(color, 0.12));
        c.list.rrect_stroke(left, y, w, h, 10.0 * s, 1.5 * s, color);
        c.icon(icon, x, rect.centery(), 20.0 * s, color);
        x += 32.0 * s;
    }
    let room = rect.right() - 14.0 * s - x;
    let font = FontSpec::body(16.0 * s);
    if c.text.measure(&status.text, font, None).0 <= room {
        c.line(&status.text, x, rect.centery(), font, TEXT);
        return;
    }
    // Long ones get a second line before they shrink.
    let inner = Rect::new(x, rect.y + 2.0 * s, room, rect.h - 4.0 * s);
    let start = c.list.items.len();
    paragraph(c.text, c.gpu, c.list, &status.text, inner, font, TEXT);
    c.list.clip_since(start, rect);
}

fn draw_buttons(
    c: &mut Canvas,
    view: &HelpView,
    laid: &mut Laid,
    rect: Rect,
    hits: &mut Vec<HitRegion>,
) {
    let s = c.s;
    let steps = view.help.buttons();
    let mac = view.keyboard.mac;
    let buttons: Vec<Rc<Button>> = steps
        .iter()
        .map(|step| laid.button(c.text, *step, mac, s))
        .collect();
    let gap = 10.0 * s;
    let gaps = gap * (buttons.len() - 1) as f32;
    let whole: f32 = buttons.iter().map(|button| button.width).sum();
    let scale = ((rect.w - gaps) / whole).min(1.0);
    let mut x = rect.x;
    for ((step, ..), button) in steps.iter().zip(&buttons) {
        let place = Rect::new(x, rect.y, button.width * scale, rect.h);
        let strong = matches!(step, Step::Accept);
        let radius = 10.0 * s;
        let Rect { y, w, h, .. } = place;
        let edge = if strong { ACCENT } else { PANEL_BORDER };
        c.list.rrect(x, y, w, h, radius, SURFACE.with_alpha(0.6));
        c.list.rrect_stroke(x, y, w, h, radius, 1.5 * s, edge);
        let y = place.centery();
        draw_keys(c, &button.keys, x + 11.0 * s * scale, y, scale);
        let left = x + (button.keys.width + 21.0 * s) * scale;
        let font = FontSpec {
            size: button.font.size * scale,
            ..button.font
        };
        c.line(&button.text, left, y, font, TEXT);
        let action = Action::EditorHelp(Target::Button(*step));
        hits.push(HitRegion::new(place, action).rounded(radius));
        x += w + gap;
    }
}

/// Whether all lines, buttons and these messages fit at this size.
#[cfg(test)]
pub(super) fn check(
    text: &mut TextRenderer,
    keymap: &Keymap,
    keyboard: Keyboard,
    w: f32,
    h: f32,
    messages: &[String],
) -> Result<(), String> {
    let frame = Frame::new(w, h);
    let s = frame.scale;
    let help = Help::new(Command::Help);
    let view = HelpView {
        help: &help,
        keymap,
        keyboard,
        now: Duration::ZERO,
    };
    let mut laid = Laid::default();
    laid.prepare(&view, text, frame);
    let whole = |what: &str, shown: &str| {
        let whole = !shown.ends_with('…');
        whole.then_some(()).ok_or(format!("{what} is cut: {shown}"))
    };
    let embedded = |text: &mut TextRenderer, content: &str| {
        let embedded = text.embeds(content, FontSpec::body(16.0));
        embedded.then_some(()).ok_or(format!("{content}: glyphs"))
    };
    for command in Command::ALL.iter().copied() {
        let line = laid.line(&view, text, &frame, command);
        whole("a line", &line.text)?;
        embedded(text, &line.text)?;
        let widths: Vec<f32> = line.shortcuts.iter().map(|keys| keys.width).collect();
        let room = frame.keys - 38.0 * s;
        let (_, shown) = fitting(&widths, BETWEEN * s, room, 0);
        if shown.len() < widths.len() {
            return Err(format!("the keys of {command:?}: {widths:?} in {room}"));
        }
        for cap in line.shortcuts.iter().flat_map(|keys| &keys.caps) {
            if let Cap::Name(name) = &cap.cap {
                embedded(text, name)?;
            }
        }
    }
    for state in [
        State::Looking,
        State::Waiting {
            additional: false,
            since: Duration::ZERO,
            refused: None,
        },
        State::ResettingAll,
    ] {
        let mut help = Help::new(Command::Help);
        help.state = state;
        let buttons = help.buttons();
        let mut width = 10.0 * s * (buttons.len() - 1) as f32;
        for button in buttons {
            let button = laid.button(text, *button, keyboard.mac, s);
            whole("a button", &button.text)?;
            embedded(text, &button.text)?;
            width += button.width;
        }
        if width * 0.65 > frame.buttons.w {
            return Err(format!("the buttons: {width}"));
        }
    }
    let (w, h) = (frame.status.w - 60.0 * s, frame.status.h - 4.0 * s);
    for message in messages {
        let font = FontSpec::body(16.0 * s);
        let font = crate::starlight::paragraph_font(text, message, font, (w, h), 0.65);
        let height = text.measure(message, font, Some(w)).1;
        if height > h + 0.5 {
            return Err(format!("{message}: {height} of {h}"));
        }
        embedded(text, message)?;
    }
    Ok(())
}

/// The line of a command as the next picture will show it.
#[cfg(test)]
pub(super) fn next_line(
    view: &HelpView,
    text: &mut TextRenderer,
    (w, h): (f32, f32),
    command: Command,
) -> Rc<Line> {
    let frame = Frame::new(w, h);
    let laid = &mut *view.help.laid.borrow_mut();
    laid.prepare(view, text, frame);
    laid.line(view, text, &frame, command)
}

#[cfg(test)]
impl Line {
    /// What is printed on the keys.
    pub fn names(&self) -> Vec<String> {
        let caps = self.shortcuts.iter().flat_map(|keys| &keys.caps);
        let names = caps.map(|cap| match &cap.cap {
            Cap::Name(name) => name.clone(),
            Cap::Icon(name) => name.to_string(),
        });
        names.collect()
    }

    /// No shortcut is crossed out.
    pub fn works(&self) -> bool {
        self.shortcuts.iter().all(|keys| keys.works)
    }
}

#[cfg(test)]
impl Laid {
    /// What is printed on the keys of a line that was drawn.
    pub fn names(&self, command: Command) -> Vec<String> {
        self.line_of(command).names()
    }

    pub fn line_of(&self, command: Command) -> Rc<Line> {
        self.lines[command as usize].clone().expect("it was drawn")
    }
}
