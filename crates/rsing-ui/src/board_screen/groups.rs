//! Group tournament. Show the current draw, including the places already won
//! when a tie sends only some singers back to the microphones.
use super::*;
use crate::contest::{Group, Groups};

pub(crate) fn group_title(phase: usize, number: usize, finale: bool, tiebreak: bool) -> String {
    let title = if finale {
        tr("Final").to_owned()
    } else {
        format!(
            "{} · {}",
            numbered("Stage {n}", phase),
            numbered("Group {n}", number)
        )
    };
    if tiebreak {
        format!("{title} · {}", tr("Tiebreak"))
    } else {
        title
    }
}

pub(super) fn current(g: &Groups) -> String {
    let Some(at) = g.open_group() else {
        return tr("Final standings").into();
    };
    let group = &g.groups()[at];
    group_title(
        group.phase,
        group.number,
        group.finale,
        !group.tiebreak.is_empty(),
    )
}

fn rule(size: usize, quota: usize) -> &'static str {
    if size == 1 {
        "Bye"
    } else if quota == 1 {
        "First place advances"
    } else {
        "The top two advance"
    }
}

fn center(c: &mut Canvas<'_>, r: Rect, value: &str, size: f32, color: Color) {
    let rect = c.rect(r.x, r.y, r.w, r.h);
    starlight::button_content(
        c.text,
        c.gpu,
        c.list,
        value,
        rect,
        FontSpec::body(size * c.scale),
        color,
        None,
    );
}

/// Give a preview of the entire draw without picking any names. Dots show
/// the group sizes. Filled dots count the places available in the next draw.
pub(crate) fn group_preview(c: &mut Canvas<'_>, r: Rect, mut people: usize, singers: usize) {
    let mut stages = Vec::new();
    while people > 1 {
        let sizes = Groups::sizes(people, singers);
        people = if sizes.len() > 1 {
            sizes.iter().copied().map(Groups::quota).sum()
        } else {
            1
        };
        stages.push((sizes, people));
    }
    let step = (r.h - 82.0) / stages.len().max(1) as f32;
    for (i, (sizes, next)) in stages.iter().enumerate() {
        let y = r.y + 13.0 + i as f32 * step;
        let final_stage = sizes.len() == 1;
        let title = if final_stage {
            tr("Final").to_owned()
        } else {
            numbered("Stage {n}", i + 1)
        };
        let tint = ink(if final_stage { GOLD } else { ACCENT }, 4.5);
        c.label(&title, r.x + 17.0, y, 18.0, r.w - 134.0, tint);
        let count = sizes.iter().sum::<usize>();
        c.label(
            &format!("{count} → {next}"),
            r.right() - 98.0,
            y,
            18.0,
            87.0,
            TEXT,
        );
        let w = (r.w - 30.0) / sizes.len().max(1) as f32;
        for (j, &size) in sizes.iter().enumerate() {
            let places = if final_stage { 1 } else { Groups::quota(size) };
            let x = r.x + 15.0 + j as f32 * w;
            let block = c.rect(x + 1.5, y + 25.0, w - 3.0, 21.0);
            c.list.rrect(
                block.x,
                block.y,
                block.w,
                block.h,
                6.0 * c.scale,
                SURFACE_SOFT,
            );
            let space = ((w - 5.0) / size as f32).min(20.0);
            let diameter = (space - 1.5).clamp(4.0, 10.0);
            for k in 0..size {
                let center_x = x + w * 0.5 + (k as f32 + 0.5 - size as f32 * 0.5) * space;
                let mark = c.rect(
                    center_x - diameter * 0.5,
                    y + 35.5 - diameter * 0.5,
                    diameter,
                    diameter,
                );
                c.list.circle(
                    mark.x,
                    mark.y,
                    mark.w,
                    if k < places {
                        tint
                    } else {
                        TEXT_DIM.with_alpha(0.38)
                    },
                );
            }
        }
    }
    let last = r.bottom() - 65.0;
    if stages.len() == 1 {
        center(
            c,
            Rect::new(r.x + 12.0, last, r.w - 24.0, 48.0),
            tr("First place wins"),
            18.0,
            TEXT,
        );
        return;
    }
    for (i, (n, label)) in [
        ("2–3", "First place advances"),
        ("4–6", "The top two advance"),
    ]
    .iter()
    .enumerate()
    {
        let y = last + i as f32 * 25.0;
        c.label(n, r.x + 17.0, y, 17.0, 51.0, TEXT_DIM);
        c.label(tr(label), r.x + 70.0, y, 17.0, r.w - 85.0, TEXT);
    }
}

pub(crate) fn badge(g: &Groups, c: &mut Canvas<'_>) {
    let Some(at) = g.open_group() else { return };
    let group = &g.groups()[at];
    let rect = c.rect(880.0, 12.0, 320.0, 94.0);
    starlight::panel(c.list, rect, c.scale, GOLD);
    let next = if group.finale { "Final" } else { "Rules" };
    let label = if !group.tiebreak.is_empty() {
        "Tiebreak"
    } else {
        next
    };
    center(
        c,
        Rect::new(891.0, 19.0, 298.0, 31.0),
        tr(label),
        18.0,
        TEXT_DIM,
    );
    let places = group.quota.saturating_sub(group.qualified.len());
    let action = if group.finale {
        "First place wins"
    } else {
        rule(group.sides.len(), places)
    };
    center(
        c,
        Rect::new(891.0, 49.0, 298.0, 44.0),
        tr(action),
        21.0,
        ink(GOLD, 4.5),
    );
}

fn card(count: usize, i: usize) -> Rect {
    let rows = count.div_ceil(4).max(1);
    let columns = count.div_ceil(rows).max(1);
    let w = (1136.0 / columns as f32).min(760.0);
    let h = 426.0 / rows as f32;
    let x = 648.0 - columns as f32 * w / 2.0;
    Rect::new(
        x + (i % columns) as f32 * w,
        122.0 + (i / columns) as f32 * h,
        w - 16.0,
        h - 13.0,
    )
}

/// At 32 players the same area holds either sixteen pairs or six groups
/// of up to six. Keep each group and its qualifying rule on one card.
fn card_rows(r: Rect, count: usize) -> (f32, f32) {
    let header = if r.h < 170.0 || (r.h < 250.0 && count >= 4) {
        32.0
    } else {
        69.0
    };
    (
        header,
        ((r.h - header - 6.0) / count.max(1) as f32).min(57.0),
    )
}

pub(super) fn draw(g: &Groups, c: &mut Canvas<'_>) {
    let Some(last) = g.groups().last() else {
        return;
    };
    let phase = g.open_group().map_or(last.phase, |at| g.groups()[at].phase);
    let shown: Vec<_> = g
        .groups()
        .iter()
        .enumerate()
        .filter(|(_, group)| group.phase == phase)
        .collect();
    let mut segments = Vec::new();
    let mut done = 0;
    for (at, group) in &shown {
        let tint = if group.done {
            done += 1;
            GOLD
        } else if g.open_group() == Some(*at) {
            ACCENT
        } else {
            PANEL_BORDER
        };
        segments.push(tint);
    }
    let title = if g.finished() {
        g.winner()
            .map_or_else(|| tr("No winner").into(), |side| winner(g.name(side)))
    } else {
        current(g)
    };
    let progress = if last.finale {
        format!(
            "{}   {} / {}",
            tr("Players"),
            last.sides.len(),
            g.sides.len()
        )
    } else {
        format!(
            "{}   {done} / {}",
            numbered("Stage {n}", phase),
            shown.len()
        )
    };
    heading(
        c,
        Entry::Tournament,
        tr("Group tournament"),
        &title,
        &progress,
        &segments,
    );
    let largest = shown.iter().map(|(_, g)| g.sides.len()).max().unwrap_or(1);
    for (i, (at, group)) in shown.iter().enumerate() {
        draw_card(c, g, *at, group, card(shown.len(), i), largest);
    }
    let note = if let Some(wait) = waiting(g) {
        wait
    } else if g.finished() {
        String::new()
    } else if g
        .open_group()
        .is_some_and(|at| !g.groups()[at].tiebreak.is_empty())
    {
        tr("Only the tied singers sing again.").into()
    } else if let Some(through) = previous_qualifiers(g, phase) {
        through
    } else if last.finale {
        tr("First place wins").into()
    } else {
        tr("Groups are drawn again after each stage. The finalists sing together.").into()
    };
    center(c, Rect::new(80.0, 548.0, 1120.0, 42.0), &note, 20.0, TEXT);
}

/// The last result of a stage would otherwise disappear as soon as the
/// next draw takes its place. Show it below the new groups until they sing.
fn previous_qualifiers(g: &Groups, phase: usize) -> Option<String> {
    let last = g.rounds.get(g.completed.checked_sub(1)?)?;
    let Stake::Group(at) = last.stake else {
        return None;
    };
    let previous = &g.groups()[at];
    if previous.phase >= phase || previous.qualified.is_empty() {
        return None;
    }
    let names = previous
        .qualified
        .iter()
        .map(|&side| g.name(side))
        .collect::<Vec<_>>()
        .join(" · ");
    Some(format!(
        "{} → {names}",
        group_title(previous.phase, previous.number, false, false)
    ))
}

fn draw_card(c: &mut Canvas<'_>, g: &Groups, at: usize, group: &Group, r: Rect, largest: usize) {
    let active = Some(at) == g.open_group();
    let tint = if active {
        ACCENT
    } else if group.done {
        GOLD
    } else {
        TEXT_DIM
    };
    let rect = c.rect(r.x, r.y, r.w, r.h);
    starlight::panel(c.list, rect, c.scale, tint);
    if active {
        c.list.rrect_stroke(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            16.0 * c.scale,
            3.0 * c.scale,
            ACCENT,
        );
    }
    let name = if group.finale {
        tr("Final standings").into()
    } else {
        numbered("Group {n}", group.number)
    };
    let title = if group.finale && !group.done {
        tr("Singers")
    } else {
        &name
    };
    let label = if !group.tiebreak.is_empty() {
        "Tiebreak"
    } else if group.finale && !group.done {
        "First place wins"
    } else if group.finale {
        "Points"
    } else {
        rule(group.sides.len(), group.quota)
    };
    let (header, step) = card_rows(r, largest);
    if header < 40.0 {
        center(
            c,
            Rect::new(r.x + 9.0, r.y + 2.0, r.w - 18.0, header - 3.0),
            &format!("{title} · {}", tr(label)),
            16.0,
            ink(tint, 4.5),
        );
    } else {
        center(
            c,
            Rect::new(r.x + 10.0, r.y + 5.0, r.w - 20.0, 33.0),
            title,
            22.0,
            ink(tint, 4.5),
        );
        center(
            c,
            Rect::new(r.x + 8.0, r.y + 37.0, r.w - 16.0, 26.0),
            tr(label),
            17.0,
            TEXT_DIM,
        );
    }
    let ranks = if group.finale && group.done {
        g.ranks()
    } else {
        Vec::new()
    };
    let mut sides = group.sides.clone();
    // Rank by the same mode outcomes as qualification. Keep the actual song
    // scores visible, even when a special mode changes their order.
    let results = |side| {
        g.rounds[..g.completed]
            .iter()
            .filter(|round| round.stake == Stake::Group(at))
            .filter_map(move |round| {
                let seat = round.seat_of(side)?;
                Some((
                    round.outcomes[seat].points,
                    round.verdict.as_ref()?.scores[seat],
                ))
            })
    };
    sides.sort_by_cached_key(|&side| {
        (
            ranks.get(side).copied(),
            !group.qualified.contains(&side),
            !group.tiebreak.contains(&side),
            std::cmp::Reverse(results(side).map(|(points, _)| points).collect::<Vec<_>>()),
        )
    });
    for (i, &side) in sides.iter().enumerate() {
        let y = r.y + header + i as f32 * step;
        let through = group.qualified.contains(&side);
        let tied = group.tiebreak.contains(&side);
        let highlight = if through { GOLD } else { ACCENT };
        let row = c.rect(r.x + 9.0, y, r.w - 18.0, step - 3.0);
        let bg = if through || tied {
            highlight.with_alpha(0.19)
        } else {
            SURFACE_SOFT
        };
        c.list.rrect(row.x, row.y, row.w, row.h, 7.0 * c.scale, bg);
        let center_y = y + (step - 3.0) * 0.5;
        let icon = if through && group.finale {
            "crown"
        } else if through {
            "check"
        } else {
            "mic"
        };
        let color = if tied || through {
            ink(highlight, 4.5)
        } else {
            TEXT_DIM
        };
        draw_icon(
            c.list,
            icon,
            c.rect(r.x + 18.0, center_y - 9.0, 18.0, 18.0),
            color,
        );
        let name = if let Some(rank) = ranks.get(side) {
            format!("{rank}.  {}", g.name(side))
        } else {
            g.name(side).to_string()
        };
        let result = results(side).next_back().map(|(_, score)| score);
        let size = (step * 0.49).clamp(16.0, 23.0);
        c.label(
            &name,
            r.x + 44.0,
            center_y - 0.64 * size,
            size,
            r.w - if result.is_some() { 132.0 } else { 60.0 },
            if g.active(side) { TEXT } else { TEXT_DIM },
        );
        if let Some(points) = result {
            c.label(
                &points.to_string(),
                r.right() - 80.0,
                center_y - 0.64 * size,
                size,
                69.0,
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_groups_fit_above_the_actions() {
        for people in 3..=32 {
            for mics in 2..=6 {
                let sizes = Groups::sizes(people, mics);
                for (i, n) in sizes.iter().enumerate() {
                    let r = card(sizes.len(), i);
                    assert!(r.x >= 79.9 && r.right() <= 1200.1);
                    assert!(r.bottom() < 548.0);
                    let (header, step) = card_rows(r, sizes[0]);
                    assert!(step >= 27.0, "{people} people, {mics} microphones");
                    assert!(r.w >= 268.0 && header + step * (*n as f32) < r.h);
                    for j in 0..i {
                        let before = card(sizes.len(), j);
                        assert!(before.right() <= r.x || before.bottom() <= r.y);
                    }
                }
            }
        }
    }
}
