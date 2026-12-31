//! What the statistics look like: the bar on the left, tables and messages.
use super::*;
use crate::i18n::{message, numbered, tr};

/// Where the last row of a table ends.
pub(super) const ROWS_END: f32 = 620.0;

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
    let scale = crate::viewport_scale(w, h);
    let left = (w - 1280.0 * scale) / 2.0;
    let mut c = Canvas {
        gpu,
        text,
        list,
        hits,
        scale,
        left,
    };
    draw_rail(state, &mut c);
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
        scale,
        left,
    };
    draw_title(shown, &mut c);
    if shown.has_charts() {
        charts::overview(shown, &mut c);
    } else if shown.overview() {
        draw_message(shown, &mut c, 330.0);
    } else {
        draw_table(shown, &mut c);
    }
    c.label(
        &crate::pad::with_actions(&crate::pad::hint(if state.adjusting {
            "Left/Right: change value · Enter / Esc: done"
        } else {
            "Arrows / Tab: choose · Enter: select or edit · Esc: back"
        })),
        LEFT,
        673.0,
        15.0,
        RIGHT - LEFT,
        TEXT_DIM,
    );
}
/// The bar on the left: all pages, and at its end the way in and out of UltraStar.
fn draw_rail(state: &StatsState, c: &mut Canvas<'_>) {
    let [x, y, w, h] = RAIL;
    let r = c.rect(x, y, w, h);
    let radius = 16.0 * c.scale;
    c.list.rrect(r.x, r.y, r.w, r.h, radius, SURFACE);
    c.list
        .rrect_stroke(r.x, r.y, r.w, r.h, radius, c.scale, PANEL_BORDER);
    c.label(tr("Statistics"), x + 20.0, y + 14.0, 28.0, w - 40.0, ACCENT);
    let line = |c: &mut Canvas<'_>, y: f32| {
        let r = c.rect(x + 20.0, y, w - 40.0, 1.0);
        c.list.rrect(r.x, r.y, r.w, r.h.max(1.0), 0.0, PANEL_BORDER);
    };
    for index in state.entries() {
        let entry = &ENTRIES[index];
        let bounds = state.entry_rect(index);
        if entry.first {
            line(c, bounds[1] - 9.0);
        }
        let open = index == state.tab;
        let action = Action::Stats(0, index as i32);
        rail_button(
            c,
            tr(entry.name),
            entry.icon,
            bounds,
            action,
            [open, open && state.focus == 0],
        );
    }
    let controls = state.controls();
    let bounds = |id| controls.iter().find(|c| c.0 == id).map(|c| c.1);
    for (id, name, icon) in [
        (ERASE, "Delete results", "cross"),
        (ULTRASTAR, "Import / Export", "save"),
    ] {
        let Some(bounds) = bounds(id) else { continue };
        if id == ERASE {
            line(c, bounds[1] - 7.0);
        }
        let marks = [false, state.focus == id];
        rail_button(c, tr(name), icon, bounds, Action::Stats(id, 0), marks);
    }
}
fn rail_button(
    c: &mut Canvas<'_>,
    name: &str,
    icon: &str,
    [x, y, w, h]: [f32; 4],
    action: Action,
    [open, focused]: [bool; 2],
) {
    let r = c.rect(x, y, w, h);
    let radius = 9.0 * c.scale;
    if open {
        c.list.rrect(r.x, r.y, r.w, r.h, radius, ACCENT2);
    }
    if focused {
        crate::motion::mark_focus(action, r, radius);
        c.list
            .rrect_stroke(r.x, r.y, r.w, r.h, radius, 2.0 * c.scale, ACCENT);
    }
    let ink = if open { SCRIM } else { TEXT };
    let sign = c.rect(x + 11.0, y + (h - 17.0) / 2.0, 17.0, 17.0);
    draw_icon(c.list, icon, sign, ink);
    c.label(name, x + 38.0, y + (h - 21.0) / 2.0, 17.0, w - 48.0, ink);
    c.hits.push(HitRegion::new(r, action).rounded(radius));
}
fn back_button(state: &StatsState, c: &mut Canvas<'_>, bounds: [f32; 4]) {
    nav_button(
        c,
        "",
        bounds,
        Action::Stats(BACK, 0),
        false,
        state.focus == BACK,
    );
    let [x, y, w, h] = bounds;
    let sign = c.rect(x + w / 2.0 - 8.0, y + h / 2.0 - 8.0, 16.0, 16.0);
    draw_icon(c.list, "arrow_left", sign, TEXT);
}
/// What the page is about. Buttons at the right end of the line keep their room.
fn draw_title(state: &StatsState, c: &mut Canvas<'_>) {
    let title = if state.detail_label.is_empty() {
        tr(match state.query.view {
            View::Contests => "Contest history",
            View::Standings => "Standings",
            View::PlayerScores => "Personal score overview",
            view => match ENTRIES.iter().find(|entry| entry.view == view) {
                Some(entry) => entry.name,
                None => "Performance history",
            },
        })
    } else {
        &state.detail_label
    };
    let x = if state.history.is_empty() {
        LEFT
    } else {
        LEFT + 58.0
    };
    let buttons = state.controls().into_iter();
    let buttons = buttons.filter(|(id, r)| *id != BACK && *id != 0 && r[1] < 60.0);
    let end = buttons.map(|(_, r)| r[0] - 16.0).fold(RIGHT, f32::min);
    c.label(title, x, 25.0, 30.0, end - x, TEXT);
    let about = tr(description(state));
    c.label(about, x, 67.0, 16.0, RIGHT - x, TEXT_DIM);
}
/// Why there is nothing to see.
fn draw_message(state: &StatsState, c: &mut Canvas<'_>, y: f32) {
    if state.patient() {
        // Nothing for a moment is calmer than a message for a few frames.
        return;
    }
    let text = if state.loading {
        "Loading statistics…"
    } else if state.error.is_some() {
        "Statistics unavailable. Retry saving."
    } else if state.filters_active() {
        "No matches yet. Try resetting your filters."
    } else {
        "No results yet."
    };
    let middle = (LEFT + RIGHT) / 2.0;
    let icon = c.rect(middle - 27.0, y - 74.0, 54.0, 54.0);
    draw_icon(c.list, "mic", icon, ACCENT2);
    let center = c.rect(middle, y, 0.0, 0.0);
    starlight::centered(
        c.text,
        c.gpu,
        c.list,
        tr(text),
        center.x,
        center.y,
        FontSpec::body(24.0 * c.scale),
        TEXT,
    );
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
pub(super) fn description(state: &StatsState) -> &'static str {
    let parts = state.page.names_parts();
    match state.query.view {
        View::Overview => "Completed songs count here. Unfinished sessions stay in History.",
        View::Highscores if parts && state.query.song.is_empty() => {
            "Top score per song or duet part."
        }
        View::Highscores if parts => "Personal bests by part and difficulty.",
        View::Highscores if state.query.song.is_empty() => "Top score for each song.",
        View::Highscores => "Personal bests by difficulty.",
        View::Songs => "Songs ranked by number of performances.",
        View::Players => "Players ranked by number of performances.",
        View::Artists => "Whose songs you sing most.",
        View::Averages => "Average score by difficulty.",
        View::NeverSung => "Songs you haven't sung yet.",
        View::Imported => "Results from UltraStar. They have other rules.",
        View::PlayerScores => "Personal bests by difficulty.",
        View::Contestants | View::Contests | View::Standings => "Contest results and standings.",
        _ => "Past sessions and results.",
    }
}
/// The controls above and below the rows.
fn draw_controls(state: &StatsState, c: &mut Canvas<'_>) {
    for (id, r) in state.controls() {
        let label = match id {
            0 | 7 | 13 | 20..=25 | ULTRASTAR => continue,
            BACK => {
                back_button(state, c, r);
                continue;
            }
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
            9 => tr("Contest history").into(),
            KIND => match state.query.kind {
                Some(kind) => tr(kind.title()).into(),
                None => format!("{}: {}", tr("Mode"), tr("All")),
            },
            STATUS => match state.query.status {
                Some(status) => tr(status.code()).into(),
                None => format!("{}: {}", tr("Status"), tr("All")),
            },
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
                || (state.adjusting && state.focus == id && matches!(id, 3..=6 | KIND | STATUS)),
            state.focus == id,
        );
    }
}
/// Whether the second part of a duet begins with this row of its song page. The
/// ranks start again there, unless the player sorts the rows differently.
pub(super) fn starts_part(state: &StatsState, row: usize) -> bool {
    let grouped = state.query.view == View::Highscores
        && !state.query.song.is_empty()
        && state.query.sort_column.is_none()
        && state.page.names_parts();
    let part = |row: usize| state.row(row)?.cells.last().map(Cell::text);
    grouped && row > 0 && part(row) != part(row - 1)
}

fn draw_table(state: &StatsState, c: &mut Canvas<'_>) {
    if state.has_progress() {
        charts::progress(state, c);
    }
    let top = state.table_top();
    let panel = c.rect(LEFT - 6.0, top, RIGHT - LEFT + 12.0, ROWS_END + 3.0 - top);
    c.list
        .rrect(panel.x, panel.y, panel.w, panel.h, 12.0 * c.scale, SURFACE);
    let bars = charts::bar_column(&state.page, state.query.view);
    let headers = state.page.headers.iter().enumerate();
    let weights: Vec<f32> = headers
        .map(|(i, h)| match *h {
            _ if bars.is_some_and(|(column, _)| column == i) => 1.5,
            "Rank" => 0.45,
            "Part" => 0.7,
            "Song" => 1.9,
            "Artist" => 1.7,
            "Player" | "Team" => 1.5,
            "Players" => 2.4,
            "Performances" => 1.3,
            "Status" => 1.2,
            "Mode" if state.query.view == View::Contests => 2.0,
            "Date" | "Last played" => 1.5,
            "W / D / L" => 1.3,
            _ => 1.0,
        })
        .collect();
    let sum: f32 = weights.iter().sum();
    let widths: Vec<f32> = weights.iter().map(|v| (RIGHT - LEFT) * v / sum).collect();
    let mut x = LEFT;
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
    if state.loading || state.error.is_some() || state.page.rows.is_empty() {
        draw_message(state, c, top + 200.0);
    } else {
        let row_h = (ROWS_END - top - 39.0) / PAGE_SIZE as f32;
        for place in 0..PAGE_SIZE {
            // Rows that are still being read stay empty for a moment.
            let ri = state.top + place;
            let Some(row) = state.row(ri) else {
                continue;
            };
            let y = top + 39.0 + place as f32 * row_h;
            let r = c.rect(LEFT - 2.0, y, RIGHT - LEFT + 4.0, row_h);
            // The button that deletes is about this row, too.
            if ri == state.selected && matches!(state.focus, 7 | ERASE) {
                if state.focus == 7 {
                    crate::motion::mark_focus(Action::Stats(7, ri as i32), r, 6.0 * c.scale);
                }
                c.list.rrect(r.x, r.y, r.w, r.h, 6.0 * c.scale, PANEL);
                c.list
                    .rrect_stroke(r.x, r.y, r.w, r.h, 6.0 * c.scale, 2.0 * c.scale, ACCENT2);
            } else if ri.is_multiple_of(2) {
                c.list.rrect(r.x, r.y, r.w, r.h, 6.0 * c.scale, PANEL);
            }
            if starts_part(state, ri) {
                let line = c.rect(LEFT - 2.0, y, RIGHT - LEFT + 4.0, 2.0);
                c.list.rrect(line.x, line.y, line.w, line.h, 0.0, ACCENT);
            }
            let mut x = LEFT;
            for (i, cell) in row.cells.iter().take(widths.len()).enumerate() {
                let value = match cell {
                    Cell::Text(s) => s.clone(),
                    Cell::Label(s) => tr(s).into(),
                    Cell::TeamNumber(n) => numbered("Team {n}", *n),
                    Cell::Date(t) => rsing_platform::config::format_local_date(*t),
                };
                let first = state.page.headers[i] == "Rank" && cell.text() == "1";
                let mut room = widths[i] - 16.0;
                if let Some((_, full)) = bars.filter(|(column, _)| *column == i) {
                    let beside = [x + 64.0, y, widths[i] - 80.0, row_h];
                    charts::cell_bar(c, &value, full, beside);
                    room = 50.0;
                }
                c.label(
                    &value,
                    x + 8.0,
                    y + (row_h - 21.0) / 2.0,
                    17.0,
                    room,
                    if first { ACCENT2 } else { TEXT },
                );
                x += widths[i];
            }
            c.hits.push(HitRegion::new(r, Action::Stats(7, ri as i32)));
        }
    }
    if let Some([start, length]) = state.thumb() {
        let (y, h) = (top + 39.0, ROWS_END - top - 39.0);
        let track = c.rect(RIGHT + 11.0, y, 6.0, h);
        let radius = track.w / 2.0;
        c.list
            .rrect(track.x, track.y, track.w, track.h, radius, SURFACE_SOFT);
        let thumb = c.rect(RIGHT + 11.0, y + start * h, 6.0, length * h);
        c.list
            .rrect(thumb.x, thumb.y, thumb.w, thumb.h, radius, TEXT_MUTED);
        // Wider than it looks, so that it is easy to take.
        let around = c.rect(RIGHT + 5.0, y, 20.0, h);
        c.hits
            .push(HitRegion::new(around, Action::Stats(SCROLL_BAR, 0)));
    }
    let count = state.count();
    if count > 0 && !state.loading && state.error.is_none() {
        let shown = message(
            "{first}–{last} of {total}",
            &[
                ("first", (state.top + 1).to_string()),
                ("last", (state.top + PAGE_SIZE).min(count).to_string()),
                ("total", count.to_string()),
            ],
        );
        c.label(&shown, LEFT + 8.0, 635.0, 16.0, 420.0, TEXT_DIM);
    }
    if state.page.created > 0 {
        let since = format!(
            "{} {}",
            tr("Recording since"),
            rsing_platform::config::format_local_date(state.page.created)
        );
        c.label(&since, 800.0, 636.0, 15.0, 380.0, TEXT_DIM);
    }
}
