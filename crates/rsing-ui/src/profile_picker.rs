//! Player selection and the names inside team rosters.
use crate::i18n::{numbered, tr};
use crate::pointer::{Action, HitRegion};
use crate::stats::Canvas;
use crate::{pad, starlight, ProfileTarget};
use rsing_library::stats::{short_id, Person};
use rsing_render::*;

pub const COLUMNS: usize = 3;

/// Drawing and directional navigation use the same positions, including
/// the wider "All players" button in the statistics filter.
pub fn bounds(index: usize, filter: bool) -> Rect {
    match index {
        50 => Rect::new(80.0, 550.0, 258.0, 52.0),
        51 => {
            let left = if filter { 80.0 } else { 354.0 };
            Rect::new(left, 550.0, 640.0 - left, 52.0)
        }
        52 => Rect::new(675.0, 550.0, 52.0, 52.0),
        53 => Rect::new(875.0, 550.0, 52.0, 52.0),
        54 => Rect::new(960.0, 550.0, 240.0, 52.0),
        i => Rect::new(
            80.0 + (i % COLUMNS) as f32 * 378.0,
            158.0 + (i / COLUMNS) as f32 * 88.0,
            364.0,
            76.0,
        ),
    }
}

/// A name is a single target. The focus travels between names, without a
/// permanent border around every entry. A phone replaces the initial.
pub struct Name<'a> {
    pub name: &'a str,
    pub phone: bool,
    pub empty: bool,
    pub color: Color,
    pub detail: Option<&'a str>,
}

impl Name<'_> {
    pub fn draw(&self, c: &mut Canvas<'_>, r: Rect, action: Action, focused: bool) {
        let area = c.rect(r.x, r.y, r.w, r.h);
        let large = r.h >= 60.0;
        let radius = area.h * 0.45;
        if focused {
            c.list.rrect(
                area.x,
                area.y,
                area.w,
                area.h,
                radius,
                SURFACE.lerp(ACCENT, 0.22),
            );
            crate::motion::mark_focus(action, area, radius);
        }
        c.hits.push(HitRegion::new(area, action).rounded(radius));
        let diameter = if large { 46.0 } else { (r.h - 10.0).min(28.0) };
        let mut x = r.x + if large { 12.0 } else { 6.0 };
        if self.phone || r.w >= 145.0 {
            let disk = c.rect(x, r.centery() - diameter * 0.5, diameter, diameter);
            let tint = self.color;
            c.list.circle(
                disk.x,
                disk.y,
                disk.w,
                if self.empty {
                    tint.with_alpha(0.18)
                } else {
                    tint
                },
            );
            let ink = if self.empty {
                TEXT_DIM
            } else {
                active_palette().ink_on(tint.resolved())
            };
            if self.phone || self.empty {
                let d = diameter * 0.64;
                let icon = c.rect(x + (diameter - d) * 0.5, r.centery() - d * 0.5, d, d);
                draw_icon(
                    c.list,
                    if self.phone { "phone" } else { "users" },
                    icon,
                    ink,
                );
            } else {
                let initial = self
                    .name
                    .trim()
                    .chars()
                    .take(1)
                    .collect::<String>()
                    .to_uppercase();
                starlight::button_content(
                    c.text,
                    c.gpu,
                    c.list,
                    &initial,
                    disk,
                    FontSpec::body(disk.h * 0.52),
                    ink,
                    None,
                );
            }
            x += diameter + if large { 14.0 } else { 8.0 };
        }
        let size = if large {
            23.0
        } else if r.h < 40.0 || r.w < 180.0 {
            17.0
        } else {
            21.0
        };
        let top = r.centery()
            - if self.detail.is_some() {
                25.0
            } else {
                size * 0.6
            };
        let ink = if self.empty && !focused {
            TEXT_DIM
        } else {
            TEXT
        };
        c.label(self.name, x, top, size, r.right() - x - 7.0, ink);
        if let Some(detail) = self.detail {
            c.label(detail, x, top + 29.0, 15.0, r.right() - x - 7.0, TEXT_DIM);
        }
    }
}

/// A bin acts only on its own row. Never put it over the name's hit area.
fn remove(c: &mut Canvas<'_>, row: Rect, i: usize, active: bool) {
    let hit = c.rect(row.right() - 46.0, row.centery() - 24.0, 46.0, 48.0);
    c.hits.push(HitRegion::new(hit, Action::RemoveProfile(i)));
    let (x, y, s) = (hit.centerx(), hit.centery(), c.scale);
    let color = if active { TEXT } else { TEXT_DIM };
    c.list.rrect_stroke(
        x - 7.0 * s,
        y - 5.0 * s,
        14.0 * s,
        15.0 * s,
        3.0 * s,
        1.7 * s,
        color,
    );
    for (dx, dy) in [(9.0, -6.0), (3.0, -9.0)] {
        c.list.line(
            x - dx * s,
            y + dy * s,
            x + dx * s,
            y + dy * s,
            2.0 * s,
            color,
        );
    }
    for dx in [-2.0, 2.0] {
        c.list.line(
            x + dx * s,
            y - 1.0 * s,
            x + dx * s,
            y + 6.0 * s,
            1.5 * s,
            color,
        );
    }
}

pub struct Picker<'a> {
    pub target: Option<&'a ProfileTarget>,
    pub label: &'a str,
    pub profiles: &'a [Person],
    pub phones: &'a [String],
    pub search: &'a str,
    pub cursor: usize,
    pub page: usize,
    pub next: bool,
    pub loading: bool,
    pub deleting: bool,
    pub error: Option<&'static str>,
}

fn shortcut(key: &'static str, sign: PadSign, label: &str) -> String {
    pad::sign(sign).map_or_else(
        || format!("{key} · {label}"),
        |icon| format!("{icon} {label}"),
    )
}

impl Picker<'_> {
    pub fn draw(&self, c: &mut Canvas<'_>) {
        let filter = self.target == Some(&ProfileTarget::Filter);
        let heading = if filter {
            tr("Filter by player")
        } else {
            tr("Choose a profile")
        };
        let context = if filter { tr("Statistics") } else { self.label };
        c.label(context, 80.0, 28.0, 22.0, 615.0, ACCENT);
        c.label(heading, 80.0, 55.0, 43.0, 615.0, TEXT);
        let query = if self.search.is_empty() {
            if pad::active() {
                pad::caption("Type", tr("Search"))
            } else {
                tr("Type to search").into()
            }
        } else {
            self.search.to_owned()
        };
        let search = c.rect(710.0, 60.0, 26.0, 26.0);
        draw_icon(c.list, "search", search, ACCENT);
        c.label(
            &query,
            750.0,
            58.0,
            22.0,
            399.0,
            if self.search.is_empty() {
                TEXT_DIM
            } else {
                TEXT
            },
        );
        let line = c.rect(710.0, 100.0, 490.0, 2.0);
        c.list
            .rrect(line.x, line.y, line.w, line.h, c.scale, PANEL_BORDER);
        if !self.search.is_empty() {
            let cross = c.rect(1166.0, 64.0, 18.0, 18.0);
            draw_icon(c.list, "cross", cross, TEXT_DIM);
            c.hits.push(HitRegion::new(
                c.rect(1152.0, 50.0, 48.0, 46.0),
                Action::Profile(57),
            ));
        }
        let bg = c.rect(68.0, 144.0, 1144.0, 370.0);
        c.list.rrect(
            bg.x,
            bg.y,
            bg.w,
            bg.h,
            26.0 * c.scale,
            PANEL.with_alpha(0.90),
        );
        if self.loading || self.profiles.is_empty() {
            let hint = if self.loading {
                "Loading statistics…"
            } else if self.search.is_empty() && !filter {
                "Create a profile or sing as a guest."
            } else {
                "No matching player profile."
            };
            let emblem = c.rect(607.0, 246.0, 66.0, 66.0);
            draw_icon(c.list, "users", emblem, ACCENT);
            let label = c.rect(114.0, 330.0, 1052.0, 54.0);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                tr(hint),
                label,
                FontSpec::body(24.0 * c.scale),
                TEXT,
                None,
            );
        } else {
            for (i, p) in self.profiles.iter().enumerate() {
                let row = bounds(i, filter);
                let (x, y) = (row.x, row.y);
                if i >= COLUMNS {
                    let r = c.rect(x + 16.0, y - 6.0, row.w - 32.0, 1.0);
                    c.list
                        .rrect(r.x, r.y, r.w, r.h, 0.0, PANEL_BORDER.with_alpha(0.5));
                }
                let removable = !filter && !self.deleting && p.id.is_some();
                let mut area = row;
                if removable {
                    area.w -= 48.0;
                    remove(c, row, i, self.cursor == i);
                }
                let detail = match &p.id {
                    None => Some(tr("Guest").to_string()),
                    Some(id)
                        if self
                            .profiles
                            .iter()
                            .any(|other| other.name == p.name && other.id != p.id) =>
                    {
                        Some(short_id(id))
                    }
                    _ => None,
                };
                Name {
                    name: &p.name,
                    empty: false,
                    phone: self.phones.contains(&p.name),
                    color: PLAYER_COLORS[i % PLAYER_COLORS.len()],
                    detail: detail.as_deref(),
                }
                .draw(c, area, Action::Profile(i), self.cursor == i);
            }
        }
        let at = |i| {
            let r = bounds(i, filter);
            [r.x, r.y, r.w, r.h]
        };
        if !filter {
            let create = shortcut("F3", PadSign::West, tr("New profile"));
            c.button(&create, at(50), Action::Profile(50), self.cursor == 50);
        }
        let guest = match self.target {
            Some(ProfileTarget::Filter) => tr("All players").to_owned(),
            Some(ProfileTarget::Guest(_)) => tr(crate::ultrastar_panel::KEEP_NAME).to_owned(),
            _ if !self.search.trim().is_empty() => {
                format!("{} · {}", tr("Guest"), self.search.trim())
            }
            _ => tr("Play as a guest").to_owned(),
        };
        c.button(
            &shortcut("F4", PadSign::North, &guest),
            at(51),
            Action::Profile(51),
            self.cursor == 51,
        );
        if self.page > 0 || self.next {
            if self.page > 0 {
                c.button("‹", at(52), Action::Profile(52), self.cursor == 52);
            }
            let r = c.rect(727.0, 550.0, 148.0, 52.0);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                &numbered("Page {n}", self.page + 1),
                r,
                FontSpec::body(18.0 * c.scale),
                TEXT_DIM,
                None,
            );
            if self.next {
                c.button("›", at(53), Action::Profile(53), self.cursor == 53);
            }
        }
        c.button(tr("Back"), at(54), Action::Profile(54), self.cursor == 54);
        if let Some(error) = self.error {
            c.label(tr(error), 80.0, 616.0, 19.0, 1120.0, TEXT);
        }
        let mut note = pad::with_actions(&pad::hint(if self.page > 0 || self.next {
            "Arrows / Tab: choose · Enter: select · PgUp/PgDn: page · Esc: back"
        } else {
            "Arrows / Tab: choose · Enter: select"
        }));
        if !pad::active()
            && !filter
            && self
                .profiles
                .get(self.cursor)
                .is_some_and(|p| p.id.is_some())
            && !self.deleting
        {
            note.push_str(&format!("     {} · {}", tr("Delete"), tr("Delete profile")));
        }
        let line = c.rect(65.0, 654.0, 1150.0, 42.0);
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            &note,
            line,
            FontSpec::body(18.0 * c.scale),
            TEXT_DIM,
            None,
        );
    }
}
