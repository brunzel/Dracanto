//! A list in a dialog over a screen: the song menu, the playlists, the folders.
//!
//! What a list means belongs to its own module. This one knows the keys of a
//! list, which rows are in view, and how everything is drawn. The application
//! translates real keys into [`Press`], so that no list knows a keyboard.

use std::ops::Range;

use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, BORDER, PANEL_BORDER, SCRIM,
    SURFACE, SURFACE_SOFT, TEXT, TEXT_DIM, TEXT_MUTED,
};

use crate::pointer::{Action, HitRegion};
use crate::starlight::{button_content, label, panel, paragraph};
use crate::viewport_scale;

/// Rows that are in view at the same time.
pub const ROWS: usize = 9;

/// What a key means in a list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Press {
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
    Enter,
    /// Right arrow: look into the row.
    Into,
    /// Left arrow: out of the list again.
    Out,
    /// Esc.
    Back,
    Remove,
    /// Move the row itself.
    Earlier,
    Later,
    Rename,
    New,
    Import,
    Export,
    Medley,
    /// Delete the last typed letter.
    Erase,
}

/// What can be clicked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Row(usize),
    Press(Press),
}

/// The selected row, and the first one in view.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Cursor {
    pub at: usize,
    top: usize,
}

impl Cursor {
    /// Go to a row of `count`. The view moves only if the row is outside.
    pub fn go(&mut self, to: usize, count: usize) {
        self.at = to.min(count.saturating_sub(1));
        let last_top = count.saturating_sub(ROWS);
        self.top = self.top.clamp((self.at + 1).saturating_sub(ROWS), self.at);
        self.top = self.top.min(last_top);
    }

    /// Move the window immediately with the wheel, keeping the focus on the
    /// same visible line while there are more rows to reveal.
    pub(crate) fn scroll(&mut self, steps: i32, count: usize) {
        self.top = self
            .top
            .saturating_add_signed(steps as isize)
            .min(count.saturating_sub(ROWS));
        self.go(self.at.saturating_add_signed(steps as isize), count);
    }

    /// Whether the key was one that moves through a list. Single steps go
    /// around, and pages end at the ends.
    pub fn press(&mut self, press: Press, count: usize) -> bool {
        let last = count.saturating_sub(1);
        let to = match press {
            Press::Up if self.at == 0 => last,
            Press::Up => self.at - 1,
            Press::Down if self.at >= last => 0,
            Press::Down => self.at + 1,
            Press::PageUp => self.at.saturating_sub(ROWS - 1),
            Press::PageDown => self.at + ROWS - 1,
            Press::First => 0,
            Press::Last => last,
            _ => return false,
        };
        self.go(to, count);
        true
    }

    /// The rows in view.
    pub fn window(&self, count: usize) -> Range<usize> {
        self.top.min(count)..(self.top + ROWS).min(count)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Line {
    pub text: String,
    /// Smaller, at the right side.
    pub detail: String,
    pub icon: Option<&'static str>,
    /// Something that is not there or cannot be used.
    pub quiet: bool,
}

impl Line {
    pub fn new(icon: &'static str, text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            icon: Some(icon),
            ..Default::default()
        }
    }

    pub fn detail(self, detail: impl Into<String>) -> Self {
        Self {
            detail: detail.into(),
            ..self
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Button {
    /// What is printed on the key.
    pub key: &'static str,
    pub label: String,
    pub press: Press,
}

/// Everything that a list shows now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub title: String,
    /// One or two lines below the title.
    pub note: String,
    /// The note is about something that went wrong or has just happened.
    pub alert: bool,
    /// A text that is being typed.
    pub field: Option<String>,
    /// Number of all rows, and those of them that are in view.
    pub count: usize,
    pub first: usize,
    pub lines: Vec<Line>,
    pub selected: usize,
    /// Stands there instead of the rows if there are none.
    pub empty: String,
    /// Completion of a background operation in the empty row.
    pub progress: Option<u8>,
    pub buttons: Vec<Button>,
}

impl View {
    /// Fill in the rows that are in view.
    pub fn rows(mut self, cursor: &Cursor, count: usize, line: impl FnMut(usize) -> Line) -> Self {
        let window = cursor.window(count);
        (self.count, self.first, self.selected) = (count, window.start, cursor.at);
        self.lines = window.map(line).collect();
        self
    }

    pub fn button(mut self, key: &'static str, label: &str, press: Press) -> Self {
        self.buttons.push(Button {
            key,
            label: label.into(),
            press,
        });
        self
    }
}

const WIDTH: f32 = 820.0;
const ROW: f32 = 40.0;
const PAD: f32 = 28.0;

/// Lines of buttons, each with its buttons and their widths.
fn button_lines(widths: &[f32], gap: f32, room: f32) -> Vec<Range<usize>> {
    let mut lines: Vec<Range<usize>> = Vec::new();
    let mut used = 0.0;
    for (i, width) in widths.iter().enumerate() {
        match lines.last_mut() {
            Some(line) if used + gap + width <= room => {
                line.end = i + 1;
                used += gap + width;
            }
            _ => {
                lines.push(i..i + 1);
                used = *width;
            }
        }
    }
    lines
}

/// Room for the note. The letters of a second line would touch the first row without more of it.
fn note_height(view: &View, text: &mut TextRenderer, font: FontSpec, width: f32, s: f32) -> f32 {
    if view.note.is_empty() {
        return 0.0;
    }
    let one_line = text.measure("X", font, None).1;
    match text.measure(&view.note, font, Some(width)).1 > one_line * 1.5 {
        true => 54.0 * s,
        false => 44.0 * s,
    }
}

/// Draw the list over the screen. Only the list can be clicked then.
pub fn draw(
    view: &View,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = viewport_scale(w, h);
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(170.0 / 255.0));
    crate::motion::mark_dialog(list.items.len());
    hits.clear();

    let (pad, row_h, gap) = (PAD * s, ROW * s, 8.0 * s);
    let width = (WIDTH * s).min(w * 0.94);
    let inner = width - 2.0 * pad;
    let key_font = FontSpec::body(16.0 * s);
    let caption = |button: &Button| {
        if crate::pad::active() {
            use rsing_render::PadSign::*;
            let sign = match button.press {
                Press::Enter => South,
                Press::Back => East,
                Press::Out | Press::Into => Horizontal,
                Press::Remove => West,
                Press::New => North,
                Press::Medley => Start,
                // View offers all of the extra commands of the current list.
                _ => View,
            };
            format!(
                "{}  {}",
                crate::pad::sign(sign).unwrap_or_default(),
                button.label
            )
        } else if button.key.is_empty() {
            button.label.clone()
        } else {
            format!("{}  {}", crate::pad::key_name(button.key), button.label)
        }
    };
    let captions: Vec<String> = view.buttons.iter().map(caption).collect();
    let widths: Vec<f32> = captions
        .iter()
        .map(|caption| (text.measure(caption, key_font, None).0 + 30.0 * s).min(inner))
        .collect();
    let button_h = 34.0 * s;
    let buttons = button_lines(&widths, gap, inner);

    let shown = view.count.clamp(1, ROWS) as f32;
    let has_rows = view.count > 0 || !view.empty.is_empty();
    let mut height = pad + 44.0 * s;
    let note_h = note_height(view, text, key_font, inner, s);
    height += note_h;
    height += if view.field.is_some() { 54.0 * s } else { 0.0 };
    height += if has_rows { shown * row_h + gap } else { 0.0 };
    height += buttons.len() as f32 * (button_h + gap) + pad;
    let frame = Rect::new((w - width) / 2.0, (h - height) / 2.0, width, height);
    panel(list, frame, s, ACCENT);

    let x = frame.x + pad;
    let mut y = frame.y + pad * 0.8;
    let font = FontSpec::heading(28.0 * s);
    label(text, gpu, list, &view.title, x, y, font, TEXT, inner);
    y += 44.0 * s;
    if !view.note.is_empty() {
        let ink = if view.alert { ACCENT } else { TEXT_DIM };
        let area = Rect::new(x, y, inner, 40.0 * s);
        paragraph(text, gpu, list, &view.note, area, key_font, ink);
        y += note_h;
    }
    if let Some(typed) = &view.field {
        let field = Rect::new(x, y, inner, 42.0 * s);
        let radius = 10.0 * s;
        list.rrect(field.x, field.y, field.w, field.h, radius, SURFACE);
        list.rrect_stroke(field.x, field.y, field.w, field.h, radius, s, ACCENT);
        let font = FontSpec::body(20.0 * s);
        let room = inner - 30.0 * s;
        let shown =
            crate::song_list::search_text(typed, room, |part| text.measure(part, font, None).0);
        let text_y = field.y + 9.0 * s;
        let text_x = field.x + 13.0 * s;
        label(text, gpu, list, &shown, text_x, text_y, font, TEXT, room);
        let end = text_x + text.measure(&shown, font, None).0.min(room) + 2.0 * s;
        list.rrect(end, field.y + 9.0 * s, 2.0 * s, 24.0 * s, 0.0, ACCENT);
        y += 54.0 * s;
    }

    if view.count == 0 && has_rows {
        let font = FontSpec::body(18.0 * s);
        let text_y = y + if let Some(percent) = view.progress {
            let top = y + row_h - 6. * s;
            let h = 5. * s;
            list.rrect(x, top, inner, h, h / 2., SURFACE_SOFT);
            let filled = inner * f32::from(percent.min(100)) / 100.;
            if filled > 0. {
                list.rrect(x, top, filled, h, (h / 2.).min(filled / 2.), ACCENT);
            }
            2. * s
        } else {
            9.0 * s
        };
        label(
            text,
            gpu,
            list,
            &view.empty,
            x,
            text_y,
            font,
            TEXT_DIM,
            inner,
        );
    }
    let scrolls = view.count > ROWS;
    let row_w = inner - if scrolls { 14.0 * s } else { 0.0 };
    for (i, line) in view.lines.iter().enumerate() {
        let index = view.first + i;
        let row = Rect::new(x, y + i as f32 * row_h, row_w, row_h - 4.0 * s);
        draw_line(line, row, index, index == view.selected, gpu, text, list, s);
        let action = Action::Panel(Target::Row(index));
        hits.push(HitRegion::new(row, action).rounded(10.0 * s));
    }
    if scrolls {
        let track = Rect::new(x + inner - 5.0 * s, y, 5.0 * s, ROWS as f32 * row_h);
        let part = |rows: usize| track.h * rows as f32 / view.count as f32;
        let radius = track.w / 2.0;
        list.rrect(track.x, track.y, track.w, track.h, radius, SURFACE_SOFT);
        let thumb = part(ROWS).max(18.0 * s);
        let top = track.y + part(view.first).min(track.h - thumb);
        list.rrect(track.x, top, track.w, thumb, radius, TEXT_MUTED);
    }
    if has_rows {
        y += shown * row_h + gap;
    }

    for line in buttons {
        let mut x = x;
        for i in line {
            let rect = Rect::new(x, y, widths[i], button_h);
            let radius = 10.0 * s;
            list.rrect(rect.x, rect.y, rect.w, rect.h, radius, SURFACE);
            list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, s, PANEL_BORDER);
            button_content(
                text,
                gpu,
                list,
                &captions[i],
                rect,
                key_font,
                TEXT_DIM,
                None,
            );
            let action = Action::Panel(Target::Press(view.buttons[i].press));
            hits.push(HitRegion::new(rect, action).rounded(radius));
            x += widths[i] + gap;
        }
        y += button_h + gap;
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_line(
    line: &Line,
    row: Rect,
    index: usize,
    selected: bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    s: f32,
) {
    let radius = 10.0 * s;
    if selected {
        let action = Action::Panel(Target::Row(index));
        crate::motion::mark_focus(action, row, radius);
        list.rrect(row.x, row.y, row.w, row.h, radius, ACCENT);
    } else {
        list.rrect(row.x, row.y, row.w, row.h, radius, SURFACE_SOFT);
        list.rrect_stroke(row.x, row.y, row.w, row.h, radius, s, BORDER);
    }
    let ink = match (selected, line.quiet) {
        (true, _) => SCRIM,
        (_, true) => TEXT_MUTED,
        _ => TEXT,
    };
    let mut x = row.x + 14.0 * s;
    if let Some(icon) = line.icon {
        let size = 18.0 * s;
        let accent = if selected || line.quiet { ink } else { ACCENT };
        let area = Rect::new(x, row.centery() - size / 2.0, size, size);
        draw_icon(list, icon, area, accent);
        x += size + 12.0 * s;
    }
    let mut right = row.right() - 14.0 * s;
    if !line.detail.is_empty() {
        let font = FontSpec::body(15.0 * s);
        let room = row.w * 0.42;
        let width = text.measure(&line.detail, font, None).0.min(room);
        let ink = if selected { SCRIM } else { TEXT_DIM };
        let (dx, dy) = (right - width, row.centery() - font.size * 0.6);
        label(text, gpu, list, &line.detail, dx, dy, font, ink, room);
        right = dx - 12.0 * s;
    }
    let font = FontSpec::body(18.0 * s);
    let text_y = row.centery() - font.size * 0.6;
    let room = (right - x).max(1.0);
    label(text, gpu, list, &line.text, x, text_y, font, ink, room);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_follows_the_cursor_only_at_its_edges() {
        let mut cursor = Cursor::default();
        assert!(cursor.press(Press::Up, 30));
        assert_eq!((cursor.at, cursor.window(30)), (29, 21..30));
        for _ in 0..8 {
            cursor.press(Press::Up, 30);
        }
        assert_eq!((cursor.at, cursor.window(30)), (21, 21..30));
        cursor.press(Press::Up, 30);
        assert_eq!((cursor.at, cursor.window(30)), (20, 20..29));
        cursor.press(Press::PageUp, 30);
        assert_eq!((cursor.at, cursor.window(30)), (12, 12..21));
        cursor.press(Press::Last, 30);
        cursor.press(Press::Down, 30);
        assert_eq!((cursor.at, cursor.window(30)), (0, 0..9));
        cursor.press(Press::PageDown, 30);
        assert_eq!((cursor.at, cursor.window(30)), (8, 0..9));
        assert!(!cursor.press(Press::Enter, 30));
        // The list got shorter, or empty.
        cursor.go(25, 30);
        cursor.go(cursor.at, 12);
        assert_eq!((cursor.at, cursor.window(12)), (11, 3..12));
        cursor.go(cursor.at, 0);
        assert_eq!((cursor.at, cursor.window(0)), (0, 0..0));
        assert!(cursor.press(Press::Down, 0));
        assert_eq!(cursor, Cursor::default());
    }

    #[test]
    fn a_note_with_two_lines_keeps_its_distance_from_the_rows() {
        let mut text = TextRenderer::new();
        let font = FontSpec::body(16.0);
        let mut height = |note: &str| {
            let view = View {
                note: note.into(),
                ..Default::default()
            };
            note_height(&view, &mut text, font, 300.0, 1.0)
        };
        assert_eq!(height(""), 0.0);
        assert_eq!(height("One line"), 44.0);
        assert_eq!(height("One line\nand another"), 54.0);
        assert_eq!(height(&"many words ".repeat(8)), 54.0);
    }

    #[test]
    fn buttons_that_do_not_fit_go_to_the_next_line() {
        assert_eq!(button_lines(&[40.0; 5], 10.0, 100.0), [0..2, 2..4, 4..5]);
        assert_eq!(button_lines(&[400.0, 20.0], 10.0, 100.0), [0..1, 1..2]);
        assert!(button_lines(&[], 10.0, 100.0).is_empty());
    }
}
