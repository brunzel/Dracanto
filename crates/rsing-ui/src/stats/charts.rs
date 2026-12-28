//! The charts of the statistics. Every chart shows one thing in one color. What
//! comes from UltraStar has a paler shade of it, so that both can be told apart
//! in every theme and without seeing colors.
use super::*;
use crate::i18n::{message, tr};
use rsing_library::stats::charts::{Column, Date, Share};

pub(super) const ACTIVITY: [f32; 4] = [LEFT, 172.0, 610.0, 222.0];
pub(super) const POINTS: [f32; 4] = [916.0, 172.0, 328.0, 222.0];
/// The points of one singer, above the table.
pub(super) const PROGRESS: [f32; 4] = [LEFT, 150.0, RIGHT - LEFT, 132.0];
/// The best three of the overview: songs, singers and records.
pub(super) fn top(i: usize) -> [f32; 4] {
    [LEFT + i as f32 * 322.0, 408.0, 308.0, 256.0]
}
/// The highest score in a song.
const POINTS_MAX: i64 = 10_000;
const COLUMN_MAX: f32 = 24.0;
/// Between two parts of one column.
const GAP: f32 = 2.0;

fn pale() -> Color {
    ACCENT.lerp(SURFACE, 0.45)
}
/// The empty rest of a bar.
fn track() -> Color {
    ACCENT.lerp(SURFACE, 0.85)
}

/// A box with a title. Its button leads to the page about the same.
fn card(c: &mut Canvas<'_>, state: &StatsState, title: &str, bounds: [f32; 4], id: Option<usize>) {
    let [x, y, w, h] = bounds;
    let r = c.rect(x, y, w, h);
    let radius = 14.0 * c.scale;
    let focused = id == Some(state.focus);
    c.list.rrect(r.x, r.y, r.w, r.h, radius, SURFACE);
    let (width, ink) = if focused {
        (2.0, ACCENT)
    } else {
        (1.0, PANEL_BORDER)
    };
    c.list
        .rrect_stroke(r.x, r.y, r.w, r.h, radius, width * c.scale, ink);
    let mut room = w - 32.0;
    if let Some(id) = id {
        let action = Action::Stats(id, 0);
        if focused {
            crate::motion::mark_focus(action, r, radius);
        }
        c.hits.push(HitRegion::new(r, action).rounded(radius));
        let arrow = c.rect(x + w - 30.0, y + 15.0, 14.0, 14.0);
        draw_icon(
            c.list,
            "arrow_right",
            arrow,
            if focused { ACCENT } else { TEXT_DIM },
        );
        room -= 24.0;
    }
    c.label(title, x + 16.0, y + 12.0, 18.0, room, TEXT);
}
/// Which shade means which game.
fn legend(c: &mut Canvas<'_>, right: f32, y: f32) {
    let mut x = right;
    for (name, color) in [("UltraStar", pale()), ("Dracanto", ACCENT)] {
        x -= width(c, name, 14.0);
        c.label(name, x, y, 14.0, 120.0, TEXT_DIM);
        x -= 17.0;
        let r = c.rect(x, y + 4.0, 11.0, 11.0);
        c.list.rrect(r.x, r.y, r.w, r.h, 3.0 * c.scale, color);
        x -= 16.0;
    }
}
fn width(c: &mut Canvas<'_>, value: &str, size: f32) -> f32 {
    let font = FontSpec::body(size * c.scale);
    c.text.measure(value, font, None).0 / c.scale
}
fn centered(c: &mut Canvas<'_>, value: &str, x: f32, y: f32, size: f32, color: Color) {
    let wide = width(c, value, size);
    c.label(value, x - wide / 2.0, y, size, wide + 2.0, color);
}

/// Columns on one baseline with their numbers on top and names below.
fn columns(c: &mut Canvas<'_>, bounds: [f32; 4], values: &[(String, Share)]) {
    let [x, y, w, h] = bounds;
    let most = values.iter().map(|v| v.1.all()).max().unwrap_or(0).max(1);
    let slot = w / values.len().max(1) as f32;
    let thick = (slot * 0.68).min(COLUMN_MAX);
    let base = y + h - 22.0;
    let full = base - y - 20.0;
    // A number that finds no room stands only on the highest column.
    let numbers: f32 = values
        .iter()
        .map(|v| width(c, &v.1.all().to_string(), 14.0))
        .fold(0.0, f32::max);
    let roomy = numbers + 4.0 <= slot;
    let names: f32 = values
        .iter()
        .map(|v| width(c, &v.0, 13.0))
        .fold(0.0, f32::max);
    let every = (((names + 10.0) / slot).ceil() as usize).max(1);
    let highest = values.iter().position(|v| v.1.all() == most);
    let line = c.rect(x, base, w, 1.0);
    c.list
        .rrect(line.x, line.y, line.w, line.h.max(1.0), 0.0, PANEL_BORDER);
    for (i, (name, share)) in values.iter().enumerate() {
        let middle = x + (i as f32 + 0.5) * slot;
        // The newest one always has its name.
        if (values.len() - 1 - i).is_multiple_of(every) {
            centered(c, name, middle, base + 5.0, 13.0, TEXT_DIM);
        }
        if share.all() == 0 {
            continue;
        }
        let mut top = base;
        for (count, color, last) in [
            (share.here, ACCENT, share.ultrastar == 0),
            (share.ultrastar, pale(), true),
        ] {
            if count == 0 {
                continue;
            }
            if top < base {
                top -= GAP;
            }
            let height = (count as f32 / most as f32 * full).max(2.0);
            top -= height;
            let r = c.rect(middle - thick / 2.0, top, thick, height);
            // Only the end is round, never the foot.
            let radius = if last { height.min(4.0) } else { 0.0 } * c.scale;
            c.list.rrect(r.x, r.y, r.w, r.h, radius, color);
            c.list
                .rrect(r.x, r.y + radius, r.w, r.h - radius, 0.0, color);
        }
        if roomy || highest == Some(i) {
            let number = share.all().to_string();
            centered(c, &number, middle, top - 19.0, 14.0, TEXT);
        }
    }
}
fn date_name(date: Date) -> String {
    match (date.month, date.day) {
        (0, _) => date.year.to_string(),
        (month, 0) => format!("{}-{month:02}", date.year),
        (month, day) => format!("{month:02}-{day:02}"),
    }
}
fn activity_title(columns: &[Column]) -> &'static str {
    match columns.first().map(|column| column.date) {
        Some(Date { month: 0, .. }) => "Results per year",
        Some(Date { day: 0, .. }) => "Results per month",
        _ => "Results per day",
    }
}

/// The numbers of the overview and everything below them.
pub(super) fn overview(state: &StatsState, c: &mut Canvas<'_>) {
    let numbers = state.page.summary.iter();
    // A party that never happened needs no zero.
    let numbers: Vec<_> = numbers
        .filter(|(name, value)| *name != "Finished" || *value > 0)
        .collect();
    let slot = (RIGHT - LEFT) / numbers.len().max(4) as f32;
    for (i, (name, value)) in numbers.into_iter().enumerate() {
        let x = LEFT + i as f32 * slot;
        c.label(&value.to_string(), x, 94.0, 32.0, slot - 14.0, TEXT);
        let name = if *name == "Finished" {
            "Finished challenges"
        } else {
            name
        };
        c.label(tr(name), x, 136.0, 16.0, slot - 14.0, TEXT_DIM);
    }

    let charts = &state.page.charts;
    let title = tr(activity_title(&charts.activity));
    card(c, state, title, ACTIVITY, Some(23));
    let inside = |[x, y, w, h]: [f32; 4]| [x + 16.0, y + 42.0, w - 32.0, h - 50.0];
    let results = charts.activity.iter();
    let results: Vec<_> = results.map(|v| (date_name(v.date), v.results)).collect();
    columns(c, inside(ACTIVITY), &results);
    if results.iter().any(|(_, share)| share.ultrastar > 0) {
        legend(c, ACTIVITY[0] + ACTIVITY[2] - 46.0, ACTIVITY[1] + 14.0);
    }
    card(c, state, tr("Distribution of points"), POINTS, Some(25));
    let thousands = charts.points.iter().enumerate();
    let thousands: Vec<_> = thousands
        .map(|(i, share)| ((i * 1_000).to_string(), *share))
        .collect();
    columns(c, inside(POINTS), &thousands);

    for (i, title) in ["Most sung", "Singing stars", "Song records"]
        .into_iter()
        .enumerate()
    {
        let bounds = top(i);
        card(c, state, tr(title), bounds, Some(20 + i));
        let empty = Vec::new();
        let items = state.page.highlights.get(i).unwrap_or(&empty);
        let most = items.first().map_or(1, |item| item.value).max(1);
        let [x, y, w, _] = bounds;
        for (row, item) in items.iter().enumerate() {
            let y = y + 46.0 + row as f32 * 41.0;
            let number = item.value.to_string();
            let wide = width(c, &number, 17.0);
            let room = w - 32.0 - wide - 12.0;
            c.label(&item.name, x + 16.0, y, 16.0, room, TEXT);
            c.label(&number, x + w - 16.0 - wide, y, 17.0, wide + 2.0, TEXT);
            if i < 2 {
                let share = item.value as f32 / most as f32;
                bar(c, [x + 16.0, y + 25.0, w - 32.0, 6.0], share);
            } else {
                // Records are all about the same length. Who sang them says more.
                let mut singer = item.detail.clone();
                if item.guest {
                    singer = format!("{singer} · {}", tr("Guest"));
                }
                if item.part > 0 {
                    let part = crate::i18n::numbered("Part {n}", item.part.into());
                    singer = format!("{singer} · {part}");
                }
                c.label(&singer, x + 16.0, y + 20.0, 14.0, w - 32.0, TEXT_DIM);
            }
        }
    }
}
/// A thin bar on its track.
fn bar(c: &mut Canvas<'_>, [x, y, w, h]: [f32; 4], share: f32) {
    let radius = h / 2.0 * c.scale;
    let r = c.rect(x, y, w, h);
    c.list.rrect(r.x, r.y, r.w, r.h, radius, track());
    if share <= 0.0 {
        return;
    }
    let r = c.rect(x, y, (w * share.clamp(0.0, 1.0)).max(h), h);
    c.list.rrect(r.x, r.y, r.w, r.h, radius, ACCENT);
}

/// The column of a table that has bars, and what fills one of them.
pub(super) fn bar_column(page: &Page, view: View) -> Option<(usize, i64)> {
    let (header, full) = match view {
        View::Highscores | View::Imported | View::History | View::Attempt => ("Points", POINTS_MAX),
        View::PlayerScores | View::Averages => ("Average", POINTS_MAX),
        View::Songs | View::Artists | View::Players => ("Played", page.charts.most_played),
        _ => return None,
    };
    let column = page.headers.iter().position(|h| *h == header)?;
    (full > 0).then_some((column, full))
}
/// The bar beside a number in a table of this height. Where there is no number,
/// there is no bar.
pub(super) fn cell_bar(c: &mut Canvas<'_>, value: &str, full: i64, [x, y, w, h]: [f32; 4]) {
    if let Ok(value) = value.parse::<i64>() {
        let share = value as f32 / full as f32;
        bar(c, [x, y + h / 2.0 - 4.0, w, 8.0], share);
    }
}

/// The two numbers between which the line moves, in whole thousands.
fn span(points: &[(i64, i64)]) -> (i64, i64) {
    let values = points.iter().map(|p| p.1);
    let (low, high) = values.fold((POINTS_MAX, 0), |(low, high), v| (low.min(v), high.max(v)));
    let low = (low / 1_000 * 1_000).min(POINTS_MAX - 1_000);
    let high = (high + 999) / 1_000 * 1_000;
    (low, high.max(low + 1_000))
}
/// How the points of a singer went.
pub(super) fn progress(state: &StatsState, c: &mut Canvas<'_>) {
    let points = &state.page.charts.progress;
    let count = ("n", points.len().to_string());
    let title = message("Points in the last {n} songs", &[count]);
    card(c, state, &title, PROGRESS, None);
    let (low, high) = span(points);
    let [x, y, w, h] = PROGRESS;
    let (left, right) = (x + 66.0, x + w - 72.0);
    let (upper, lower) = (y + 46.0, y + h - 18.0);
    for (value, at) in [(high, upper), (low, lower)] {
        let line = c.rect(left, at, right - left, 1.0);
        c.list
            .rrect(line.x, line.y, line.w, line.h.max(1.0), 0.0, PANEL_BORDER);
        let number = value.to_string();
        let wide = width(c, &number, 13.0);
        c.label(
            &number,
            left - 10.0 - wide,
            at - 9.0,
            13.0,
            wide + 2.0,
            TEXT_DIM,
        );
    }
    let step = (right - left - 12.0) / (points.len().max(2) - 1) as f32;
    let place = |c: &Canvas<'_>, i: usize| {
        let share = (points[i].1 - low) as f32 / (high - low) as f32;
        let at = c.rect(
            left + 6.0 + i as f32 * step,
            lower - share * (lower - upper),
            0.0,
            0.0,
        );
        (at.x, at.y)
    };
    let thick = 2.0 * c.scale;
    for i in 1..points.len() {
        let ((x0, y0), (x1, y1)) = (place(c, i - 1), place(c, i));
        c.list.line(x0, y0, x1, y1, thick, ACCENT);
        c.list
            .circle(x1 - thick / 2.0, y1 - thick / 2.0, thick, ACCENT);
    }
    let Some((_, last)) = points.last() else {
        return;
    };
    let (x, y) = place(c, points.len() - 1);
    for (size, color) in [(13.0, SURFACE), (9.0, ACCENT)] {
        let size = size * c.scale;
        c.list.circle(x - size / 2.0, y - size / 2.0, size, color);
    }
    let at = y / c.scale;
    c.label(&last.to_string(), right + 10.0, at - 11.0, 17.0, 58.0, TEXT);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_moves_between_whole_thousands() {
        let line = |values: &[i64]| span(&values.iter().map(|v| (0, *v)).collect::<Vec<_>>());
        assert_eq!(line(&[4_200, 6_900]), (4_000, 7_000));
        assert_eq!(line(&[5_000, 5_000]), (5_000, 6_000));
        assert_eq!(line(&[10_000, 10_000]), (9_000, 10_000));
        assert_eq!(line(&[0, 0]), (0, 1_000));
    }

    #[test]
    fn only_numbers_with_a_known_end_have_bars() {
        let page = Page {
            headers: vec!["Rank", "Player", "Points", "Played"],
            ..Default::default()
        };
        assert_eq!(bar_column(&page, View::Highscores), Some((2, 10_000)));
        assert_eq!(bar_column(&page, View::Songs), None, "nobody has sung");
        // These are the points of a tournament.
        assert_eq!(bar_column(&page, View::Standings), None);
    }

    #[test]
    fn a_column_is_named_after_its_time() {
        let date = |year, month, day| Date { year, month, day };
        assert_eq!(date_name(date(2026, 0, 0)), "2026");
        assert_eq!(date_name(date(2026, 3, 0)), "2026-03");
        assert_eq!(date_name(date(2026, 3, 9)), "03-09");
    }
}
