//! The list with all values of one setting, opened from its row.

use rsing_library::Settings;
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, PANEL, PANEL_BORDER, SCRIM,
    TEXT, TEXT_MUTED,
};

use crate::list_panel::{Cursor, Press, ROWS};
use crate::pointer::{Action, HitRegion};
use crate::settings_page::{Row, ICON_SIZE};
use crate::starlight::label;

/// The names of the values, and where the player is among them.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SettingList {
    names: Vec<String>,
    /// Icons are paired with the actual choices, independent of the UI language.
    flags: Option<Vec<String>>,
    /// The value that counts now.
    current: usize,
    cursor: Cursor,
}

impl SettingList {
    /// `None` for a row that opens something else.
    pub fn new(row: Row, settings: &Settings, themes: &[&str]) -> Option<Self> {
        let choices = row.choices(settings, themes);
        let names: Vec<_> = choices.iter().map(|choice| row.value(choice)).collect();
        let current = names.iter().position(|name| *name == row.value(settings))?;
        let flags = (row == Row::Language).then(|| {
            choices
                .iter()
                .map(|choice| format!("flag_{}", choice.language.code()))
                .collect()
        });
        let mut cursor = Cursor::default();
        // The current value stands in the middle of a long list.
        cursor.go(current + ROWS / 2, names.len());
        cursor.go(current, names.len());
        Some(Self {
            names,
            flags,
            current,
            cursor,
        })
    }

    /// The name of the selected value.
    pub fn selected(&self) -> &str {
        &self.names[self.cursor.at]
    }

    pub fn go(&mut self, to: usize) {
        self.cursor.go(to, self.names.len());
    }

    /// Whether the key was one that moves through the list.
    pub fn press(&mut self, press: Press) -> bool {
        self.cursor.press(press, self.names.len())
    }

    /// Steps of the wheel. They end at the ends.
    pub fn scroll(&mut self, steps: i32) {
        self.cursor.scroll(steps, self.names.len());
    }
}

/// Where a list of this size stands: below its row, or above it if there is no
/// room, and never outside of `top` and `bottom`.
fn place(row: Rect, [width, height]: [f32; 2], [top, bottom]: [f32; 2], gap: f32) -> Rect {
    let below = row.bottom() + gap;
    let above = row.y - gap - height;
    let y = if below + height <= bottom {
        below
    } else if above >= top {
        above
    } else {
        (bottom - height).max(top)
    };
    Rect::new(row.right() - width, y, width, height)
}

/// Draw the list at its row. Only the list can be clicked then.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    open: &SettingList,
    row: Rect,
    room: [f32; 2],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    s: f32,
    hits: &mut Vec<HitRegion>,
) {
    hits.clear();
    let font = FontSpec::body(18.0 * s);
    let (pad, line_h, radius) = (8.0 * s, 34.0 * s, 9.0 * s);
    let widest = open.names.iter().fold(0.0_f32, |widest, name| {
        widest.max(text.measure(name, font, None).0)
    });
    let count = open.names.len();
    let bar = if count > ROWS { 14.0 * s } else { 0.0 };
    // Left of the names is room for the mark of the current value.
    let (mark, side) = (40.0 * s, 16.0 * s);
    let indent = mark
        + if open.flags.is_some() {
            (ICON_SIZE + 10.) * s
        } else {
            0.0
        };
    let width = (widest + indent + side + bar + 2.0 * pad).clamp((220.0 * s).min(row.w), row.w);
    let shown = count.min(ROWS) as f32;
    let frame = place(row, [width, shown * line_h + 2.0 * pad], room, 4.0 * s);

    let Rect { x, y, w, h } = frame;
    let corner = 13.0 * s;
    list.glow_rrect(x, y, w, h, corner, SCRIM, 0.5);
    list.rrect(x, y, w, h, corner, PANEL);
    list.rrect_stroke(x, y, w, h, corner, s, PANEL_BORDER);
    list.rrect_stroke(x, y, w, h, corner, s, ACCENT.with_alpha(0.6));

    let window = open.cursor.window(count);
    for (i, index) in window.clone().enumerate() {
        let top = y + pad + i as f32 * line_h;
        let line = Rect::new(x + pad, top, w - 2.0 * pad - bar, line_h - 2.0 * s);
        let action = Action::SettingValue(index);
        hits.push(HitRegion::new(line, action).rounded(radius));
        let selected = index == open.cursor.at;
        if selected {
            crate::motion::mark_focus(action, line, radius);
            list.rrect(line.x, line.y, line.w, line.h, radius, ACCENT);
        }
        let (ink, accent) = if selected {
            (SCRIM, SCRIM)
        } else {
            (TEXT, ACCENT)
        };
        if index == open.current {
            let d = 16.0 * s;
            let area = Rect::new(line.x + 12.0 * s, line.centery() - d / 2.0, d, d);
            draw_icon(list, "check", area, accent);
        }
        if let Some(flags) = &open.flags {
            let d = ICON_SIZE * s;
            let area = Rect::new(line.x + mark, line.centery() - d / 2.0, d, d);
            draw_icon(list, &flags[index], area, ink);
        }
        let name_y = line.centery() - font.size * 0.6;
        let room = line.w - indent - side + 1.0;
        let name = &open.names[index];
        label(
            text,
            gpu,
            list,
            name,
            line.x + indent,
            name_y,
            font,
            ink,
            room,
        );
    }
    if count > ROWS {
        let track = Rect::new(x + w - pad - 5.0 * s, y + pad, 5.0 * s, shown * line_h);
        let thumb = (track.h * shown / count as f32).max(18.0 * s);
        let way = window.start as f32 / (count - ROWS) as f32;
        let radius = track.w / 2.0;
        let faint = TEXT_MUTED.with_alpha(0.25);
        list.rrect(track.x, track.y, track.w, track.h, radius, faint);
        let top = track.y + way * (track.h - thumb);
        list.rrect(track.x, top, track.w, thumb, radius, TEXT_MUTED);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THEMES: [&str; 2] = ["starlight", "demo_theme"];

    #[test]
    fn flag_and_name_follow_each_language_even_after_scrolling() {
        let settings = Settings::default();
        let mut list = SettingList::new(Row::Language, &settings, &THEMES).unwrap();
        list.go(0);
        for (i, language) in rsing_library::Language::ALL.into_iter().enumerate() {
            assert_eq!(list.selected(), language.native_name());
            assert_eq!(
                list.flags.as_ref().unwrap()[i],
                format!("flag_{}", language.code())
            );
            list.scroll(1);
        }
        assert!(SettingList::new(Row::Theme, &settings, &THEMES)
            .unwrap()
            .flags
            .is_none());
    }

    #[test]
    fn wheel_moves_the_visible_rows_from_the_first_step_without_wrapping() {
        let settings = Settings {
            applause_volume: 60,
            ..Default::default()
        };
        let mut list = SettingList::new(Row::Applause, &settings, &THEMES).unwrap();
        for (steps, first, at) in [(1, 9, 13), (-2, 7, 11), (40, 12, 20), (-40, 0, 0)] {
            list.scroll(steps);
            assert_eq!(list.cursor.window(21), first..first + ROWS);
            assert_eq!(list.cursor.at, at);
            assert_eq!(list.current, 12);
        }
    }

    #[test]
    fn it_opens_at_the_current_value_and_walks_through_all() {
        let settings = Settings {
            applause_volume: 60,
            ..Default::default()
        };
        let mut list = SettingList::new(Row::Applause, &settings, &THEMES).unwrap();
        assert_eq!((list.names.len(), list.selected()), (21, "60%"));
        let window = list.cursor.window(21);
        assert_eq!(window, 8..17, "the current value is in the middle");
        assert!(list.press(Press::Last) && list.selected() == "100%");
        list.scroll(1);
        assert_eq!(list.selected(), "100%", "the wheel ends at the end");
        assert!(list.press(Press::Down) && list.cursor.at == 0);
        list.scroll(-3);
        assert_eq!(list.cursor.at, 0);
        assert!(!list.press(Press::Enter));
        assert!(SettingList::new(Row::SongFolders, &settings, &THEMES).is_none());
    }

    #[test]
    fn it_stays_between_heading_and_hint_wherever_its_row_is() {
        let room = [120.0, 680.0];
        for height in [80.0, 322.0] {
            for y in (150..560).step_by(8) {
                let row = Rect::new(370.0, y as f32, 700.0, 40.0);
                let list = place(row, [240.0, height], room, 4.0);
                assert!(list.y >= room[0] && list.bottom() <= room[1], "{y}");
                assert_eq!(list.right(), row.right());
            }
        }
    }
}
