//! More pages of the results: the best results of the song, and in a medley the
//! single songs. The first page is the one with the points.

use super::{draw_buttons, draw_scrim, outside_inks, Align, Canvas, ResultsView};
use super::{CARDS_TOP, FOOTER};
use crate::i18n::{numbered, tr};
use crate::pointer::{Action, HitRegion};
use crate::starlight::{button_content, panel, score_label};
use crate::viewport_scale;
use rsing_library::stats::{TopList, TopRow, TOP_ROWS};
use rsing_render::*;

/// Height of the difficulty above a list.
const CAPTION: f32 = 40.0;
const GAP: f32 = 16.0;

/// Where the lists stand: next to each other, all with the same height.
pub fn top_layout(lists: usize, w: f32, h: f32) -> Vec<Rect> {
    let s = viewport_scale(w, h);
    let lists = lists.max(1);
    let total = (if lists == 1 { 640.0 } else { 1200.0 } * s).min(w * 0.94);
    let width = (total - GAP * s * (lists - 1) as f32) / lists as f32;
    let width = width.min(640.0 * s);
    let all = width * lists as f32 + GAP * s * (lists - 1) as f32;
    let height = h - (CARDS_TOP + FOOTER) * s;
    let left = (w - all) / 2.0;
    let place = |i: usize| left + i as f32 * (width + GAP * s);
    (0..lists)
        .map(|i| Rect::new(place(i), CARDS_TOP * s, width, height))
        .collect()
}

/// The best results of the song, one list per part and difficulty that was sung.
#[allow(clippy::too_many_arguments)]
pub fn draw_top(
    view: &ResultsView<'_>,
    lists: &[TopList],
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = viewport_scale(w, h);
    if view.over_video {
        draw_scrim(list, w, h, s);
    }
    let policy = crate::motion::policy();
    let mut c = Canvas {
        gpu,
        text,
        list,
        s,
        policy,
    };
    let (bright, dim) = outside_inks(view.over_video);
    let heading = FontSpec::heading(44.0 * s);
    let middle = w / 2.0;
    c.line(
        tr("The best results"),
        [middle, 53.0 * s],
        heading,
        bright,
        w * 0.8,
        Align::Center,
    );
    let font = c.body(20.0);
    let y = 114.0 * s;
    c.line(
        view.song_label,
        [middle, y],
        font,
        dim,
        w * 0.86,
        Align::Center,
    );
    for (list, rect) in lists.iter().zip(top_layout(lists.len(), w, h)) {
        draw_list(&mut c, view, list, rect);
    }
    hits.append(&mut draw_buttons(&mut c, view, w, h));
}

/// The part of a duet and the difficulty.
fn caption(view: &ResultsView<'_>, list: &TopList) -> String {
    let level = tr(&list.difficulty);
    if list.part == 0 {
        return level.to_string();
    }
    let sung = |part: rsing_format::Part| part.index() + 1 == usize::from(list.part);
    let named = view.rows.iter().find(|row| row.part.is_some_and(sung));
    let part = match named.filter(|row| !row.part_name.is_empty()) {
        Some(row) => row.part_name.clone(),
        None => numbered("Part {n}", list.part.into()),
    };
    format!("{part}  ·  {level}")
}

fn draw_list(c: &mut Canvas<'_>, view: &ResultsView<'_>, list: &TopList, rect: Rect) {
    let s = c.s;
    panel(c.list, rect, s, ACCENT);
    let pad = 14.0 * s;
    let (left, right) = (rect.x + pad, rect.right() - pad);
    let font = c.body(18.0);
    c.line(
        &caption(view, list),
        [rect.centerx(), rect.y + 11.0 * s],
        font,
        ACCENT,
        right - left,
        Align::Center,
    );
    // Room for the eight best and one from farther back.
    let height = (rect.h - CAPTION * s - pad) / (TOP_ROWS + 1) as f32;
    for (i, row) in list.rows.iter().take(TOP_ROWS + 1).enumerate() {
        let y = rect.y + CAPTION * s + i as f32 * height;
        let place = Rect::new(left, y, right - left, height - 4.0 * s);
        draw_row(c, row, place);
        if i == TOP_ROWS {
            // The places between are left out.
            let line = Rect::new(left, y - 3.0 * s, right - left, 2.0 * s);
            c.list
                .rrect(line.x, line.y, line.w, line.h, 0.0, PANEL_BORDER);
        }
    }
}

fn draw_row(c: &mut Canvas<'_>, row: &TopRow, rect: Rect) {
    let s = c.s;
    let radius = 8.0 * s;
    if row.new {
        let color = GOLD.with_alpha(0.16);
        c.list.rrect(rect.x, rect.y, rect.w, rect.h, radius, color);
        c.list
            .rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, 1.5 * s, GOLD);
    } else {
        c.list
            .rrect(rect.x, rect.y, rect.w, rect.h, radius, SURFACE);
    }
    let first = row.place == 1;
    let ink = if first { super::ink(GOLD, 4.5) } else { TEXT };
    let middle = rect.centery();
    let font = c.body(19.0);
    c.line(
        &row.place.to_string(),
        [rect.x + 20.0 * s, middle - 12.0 * s],
        font,
        ink,
        30.0 * s,
        Align::Center,
    );
    let points = score_label(row.score);
    let at = [rect.right() - 12.0 * s, middle - 12.0 * s];
    let taken = c.line(&points, at, font, ink, 90.0 * s, Align::Right);
    let name = match (row.name.as_str(), row.guest) {
        ("", _) => tr("Guest").to_string(),
        (name, true) => format!("{name} · {}", tr("Guest")),
        (name, false) => name.to_string(),
    };
    let x = rect.x + 42.0 * s;
    let room = rect.right() - 24.0 * s - taken - x;
    let font = c.body(17.0);
    c.line(&name, [x, middle - 19.0 * s], font, TEXT, room, Align::Left);
    // Old files of UltraStar have no dates.
    let date = match row.date {
        0 => String::new(),
        date => rsing_platform::config::format_local_date(date),
    };
    let font = c.body(12.0);
    c.line(
        &date,
        [x, middle + 3.0 * s],
        font,
        TEXT_DIM,
        room,
        Align::Left,
    );
}

/// The way to the other pages, in the upper left corner.
#[allow(clippy::too_many_arguments)]
pub fn draw_pager(
    page: usize,
    count: usize,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    if count < 2 {
        return;
    }
    let s = viewport_scale(w, h);
    let (left, y, height) = (24.0 * s, 24.0 * s, 38.0 * s);
    let radius = height / 2.0;
    let all = Rect::new(left, y, 150.0 * s, height);
    list.rrect(all.x, all.y, all.w, all.h, radius, SURFACE);
    list.rrect_stroke(all.x, all.y, all.w, all.h, radius, s, PANEL_BORDER);
    for (delta, icon, x) in [
        (-1, "arrow_left", all.x),
        (1, "arrow_right", all.right() - height),
    ] {
        let button = Rect::new(x, y, height, height);
        let d = 18.0 * s;
        let place = Rect::new(button.centerx() - d / 2.0, button.centery() - d / 2.0, d, d);
        draw_icon(list, icon, place, ACCENT);
        hits.push(HitRegion::new(button, Action::ResultPage(delta)).rounded(radius));
    }
    let middle = Rect::new(all.x + height, y, all.w - 2.0 * height, height);
    let shown = format!("{} / {count}", page + 1);
    let font = FontSpec::body(17.0 * s);
    button_content(text, gpu, list, &shown, middle, font, TEXT, None);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn up_to_six_lists_stand_side_by_side_above_the_buttons() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (1280.0, 960.0)] {
            let s = viewport_scale(w, h);
            for n in 1..=6 {
                let lists = top_layout(n, w, h);
                assert_eq!(lists.len(), n);
                for (i, list) in lists.iter().enumerate() {
                    assert!(list.x >= 0.0 && list.right() <= w + 0.01);
                    assert!(list.bottom() <= h - 110.0 * s);
                    assert!(i == 0 || lists[i - 1].right() < list.x);
                }
                // The place, the points and some letters of the name.
                assert!(lists[0].w > 180.0 * s, "{n}");
            }
        }
    }
}
