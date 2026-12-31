//! What a mode adds to the singing screen, and the list to choose modes from.

use crate::i18n::{message, tr};
use crate::pointer::{Action, HitRegion};
use crate::rules::{Bar, Mode, ModeGroup, Moment, Referee};
use crate::singing::{retro_places, RetroPlace};
use crate::stage_layout::StageLayout;
use crate::starlight;
use crate::stats::Canvas;
use rsing_render::*;

/// The bar, the hits and the news of a round, over the singing screen.
pub struct Overlay<'a> {
    pub referee: &'a Referee,
    /// Names of the singers or teams, for a round without score cards.
    pub names: &'a [String],
    /// Team Singing: who gets the microphone next, and in how many lines.
    pub next: &'a [Option<(String, usize)>],
    /// The screen "Retro" has other places.
    pub retro: bool,
}

/// Where the news of one singer stand.
struct Spot {
    /// What gets dark when the singer is out.
    field: Rect,
    news: [f32; 2],
    room: f32,
    bar: Rect,
    marks: [f32; 2],
}

impl Spot {
    fn at_card(card: Rect, s: f32) -> Self {
        Self {
            field: card,
            news: [card.centerx(), card.centery() + 6.0 * s],
            room: card.w,
            bar: Rect::new(
                card.x + 8.0 * s,
                card.bottom() + 3.0 * s,
                card.w - 16.0 * s,
                8.0 * s,
            ),
            marks: [card.right() - 62.0 * s, card.y + 34.0 * s],
        }
    }

    fn in_retro(place: RetroPlace, s: f32) -> Self {
        let (lines, score) = (place.lines, place.score);
        Self {
            field: lines,
            news: [lines.centerx(), lines.centery()],
            room: lines.w * 0.7,
            bar: place.rating,
            marks: [score.x - 66.0 * s, score.centery() - 10.0 * s],
        }
    }
}

/// English text of a moment, for `tr`; without a name if everybody is meant.
fn moment_text(moment: Moment) -> (&'static str, Option<usize>, Color) {
    match moment {
        Moment::Hit(singer) => ("Hit!", Some(singer), GOLD),
        Moment::Mark(singer) => ("New thousand!", Some(singer), GOLD),
        Moment::Out(singer) => ("Out", Some(singer), DANGER),
        Moment::Slower(singer) => ("10% less from now on", Some(singer), ACCENT_HOT),
        Moment::Swapped => ("The scores have changed places!", None, GOLD),
        Moment::Raised => ("The mark rises!", None, ACCENT_HOT),
    }
}

struct Pen<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: &'a mut DrawList,
    s: f32,
}

impl Pen<'_> {
    /// One line on a dark plate around a center.
    fn plate(&mut self, value: &str, center: [f32; 2], room: f32, size: f32, ink: Color) {
        let s = self.s;
        let font = FontSpec::heading(size * s);
        let (value, font) = starlight::fit(self.text, value, font, room - 28.0 * s, 0.6);
        let (w, h) = self.text.measure(&value, font, None);
        let plate = Rect::new(
            center[0] - w / 2.0 - 14.0 * s,
            center[1] - h / 2.0 - 5.0 * s,
            w + 28.0 * s,
            h + 10.0 * s,
        );
        let radius = 12.0 * s;
        self.list.rrect(
            plate.x,
            plate.y,
            plate.w,
            plate.h,
            radius,
            PANEL.with_alpha(0.94),
        );
        self.list
            .rrect_stroke(plate.x, plate.y, plate.w, plate.h, radius, s, ink);
        let y = center[1] - h / 2.0;
        starlight::centered(
            self.text, self.gpu, self.list, &value, center[0], y, font, ink,
        );
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_overlay(
    scene: &Overlay<'_>,
    large_lyrics: bool,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let referee = scene.referee;
    let mode = referee.mode();
    if mode == Mode::Duel {
        return;
    }
    let sight = mode.sight();
    let singers = referee.contestants();
    let layout = StageLayout::new(singers.len(), large_lyrics, w, h);
    let s = layout.scale;
    let mut pen = Pen { gpu, text, list, s };
    let places = if scene.retro {
        retro_places([singers.len(), 0], w, h)
    } else {
        Vec::new()
    };
    let name = tr(mode.name());
    if places.first().is_some_and(|p| p.strip.y < 110.0 * s) {
        // Below the title are the names already.
        let center = [w / 2.0 - 80.0 * s, 28.0 * s];
        pen.plate(name, center, 300.0 * s, 18.0, ACCENT);
    } else {
        // Below title and artist.
        starlight::label(
            pen.text,
            gpu,
            pen.list,
            name,
            40.0 * s,
            76.0 * s,
            FontSpec::body(18.0 * s),
            ACCENT,
            (layout.cards_left() - 60.0 * s).clamp(80.0 * s, 300.0 * s),
        );
    }
    for (i, singer) in singers.iter().enumerate() {
        let retro = places.get(i).map(|&place| Spot::in_retro(place, s));
        let in_retro = retro.is_some();
        let card = layout.card(i);
        let spot = retro.unwrap_or_else(|| Spot::at_card(card, s));
        let color = PLAYER_COLORS[i % PLAYER_COLORS.len()];
        if !sight.scores && !in_retro {
            // The cards are gone, but everybody has to find their bar and color.
            let name = scene.names.get(i).map_or("", String::as_str);
            let center = [card.centerx(), card.y + 24.0 * s];
            pen.plate(name, center, card.w, 20.0, color);
        }
        if sight.bar {
            draw_bar(&mut pen, spot.bar, singer.bar, referee.limit(), color);
        }
        if singer.marks > 0 || matches!(mode, Mode::PitchPerfect | Mode::ThousandMarks) {
            let d = 20.0 * s;
            let [x, y] = spot.marks;
            draw_icon(pen.list, "sparkle", Rect::new(x, y, d, d), GOLD);
            starlight::label(
                pen.text,
                gpu,
                pen.list,
                &singer.marks.to_string(),
                x + d + 5.0 * s,
                y - 3.0 * s,
                FontSpec::heading(21.0 * s),
                GOLD,
                34.0 * s,
            );
        }
        let (center, room, field) = (spot.news, spot.room, spot.field);
        let newest = referee
            .moments()
            .map(moment_text)
            .filter(|(_, whose, _)| *whose == Some(i))
            .last();
        if singer.out {
            pen.list.rrect(
                field.x,
                field.y,
                field.w,
                field.h,
                20.0 * s,
                SCRIM.with_alpha(0.6),
            );
            pen.plate(tr("Out"), center, room, 26.0, DANGER);
        } else if let Some((text, _, ink)) = newest {
            pen.plate(tr(text), center, room, 23.0, ink);
        } else if let Some(Some((name, lines))) = scene.next.get(i) {
            let values = [("name", name.clone()), ("n", lines.to_string())];
            let text = message("Next: {name} · {n}", &values);
            pen.plate(&text, center, room, 21.0, ACCENT2);
        }
    }
    let common = referee.moments().map(moment_text);
    if let Some((text, _, ink)) = common.filter(|(_, whose, _)| whose.is_none()).last() {
        let normal = [w / 2.0, layout.sheet_panel().y + 28.0 * s];
        let center = places.first().map_or(normal, |_| [w / 2.0, 28.0 * s]);
        pen.plate(tr(text), center, 620.0 * s, 25.0, ink);
    }
}

/// The rating bar of a singer, with the mark that it has to stay above.
fn draw_bar(pen: &mut Pen<'_>, track: Rect, bar: Bar, limit: Option<i32>, color: Color) {
    let s = pen.s;
    let radius = track.h / 2.0;
    let share = |value: i32| track.w * value as f32 / Bar::FULL as f32;
    pen.list.rrect(
        track.x,
        track.y,
        track.w,
        track.h,
        radius,
        PANEL.with_alpha(0.94),
    );
    let danger = limit.is_some_and(|limit| bar.value() <= limit + 15);
    let fill = if danger { DANGER } else { color };
    if bar.value() > 0 {
        let w = share(bar.value()).max(track.h);
        pen.list.rrect(track.x, track.y, w, track.h, radius, fill);
    }
    pen.list
        .rrect_stroke(track.x, track.y, track.w, track.h, radius, s, PANEL_BORDER);
    if let Some(limit) = limit {
        let x = track.x + share(limit);
        let (y, h) = (track.y - 3.0 * s, track.h + 6.0 * s);
        pen.list.rrect(x - 1.5 * s, y, 3.0 * s, h, 1.5 * s, TEXT);
    }
}

/// A control of the list of modes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ModeTarget {
    /// Place in [`Mode::ALL`].
    Mode(usize),
    Standard,
    All,
    None,
    Back,
}

/// The list: a heading for every group, and its modes below it. `Err` holds a
/// heading. Places are in the authored 1280x720 coordinates.
fn cells() -> Vec<(Result<usize, ModeGroup>, Rect)> {
    let mut cells = Vec::new();
    let (mut column, mut row) = (0, 0);
    let mut put = |cell, column: usize, row: &mut usize| {
        let (x, y) = (80.0 + column as f32 * 380.0, 98.0 + *row as f32 * 29.75);
        cells.push((cell, Rect::new(x, y, 360.0, 27.0)));
        *row += 1;
    };
    for group in ModeGroup::ALL {
        if matches!(group, ModeGroup::Lead | ModeGroup::Special) {
            (column, row) = (column + 1, 0);
        }
        put(Err(group), column, &mut row);
        for (i, _) in Mode::ALL
            .iter()
            .enumerate()
            .filter(|(_, m)| m.group() == group)
        {
            put(Ok(i), column, &mut row);
        }
    }
    cells
}

/// All controls in Tab order.
pub fn mode_controls() -> Vec<(ModeTarget, Rect)> {
    let modes = cells().into_iter();
    let modes = modes.filter_map(|(cell, r)| Some((ModeTarget::Mode(cell.ok()?), r)));
    let mut controls: Vec<_> = modes.collect();
    controls.extend([
        (ModeTarget::Standard, Rect::new(80.0, 664.0, 265.0, 42.0)),
        (ModeTarget::All, Rect::new(365.0, 664.0, 265.0, 42.0)),
        (ModeTarget::None, Rect::new(650.0, 664.0, 265.0, 42.0)),
        (ModeTarget::Back, Rect::new(935.0, 664.0, 265.0, 42.0)),
    ]);
    controls
}

/// Show the available modes of this contest. With too few
/// `medley_songs` the medleys are locked; what was selected before stays selected
/// and counts again with another source. The `veil` covers videos behind the page.
pub fn draw_modes(
    c: &mut Canvas<'_>,
    contest: rsing_library::ContestKind,
    selected: &[Mode],
    conditions: crate::rules::Conditions,
    focus: ModeTarget,
    veil: Option<[f32; 2]>,
    action: impl Fn(ModeTarget) -> Action,
) {
    if let Some([w, h]) = veil {
        c.list.rrect(0.0, 0.0, w, h, 0.0, BG.with_alpha(0.85));
    }
    let entry = crate::mode_cards::contest_entry(contest);
    let tint = crate::mode_cards::emblem(entry, Rect::new(80., 14., 82., 74.), c);
    let title = format!("{} · {}", tr(contest.title()), tr("Game modes"));
    c.label(&title, 178., 17., 32., 655., TEXT);
    let hint = crate::pad::hint("Arrows / Tab: choose · Enter: select · Esc: back");
    c.label(
        &crate::pad::with_actions(&hint),
        178.,
        62.,
        17.,
        1020.,
        TEXT_DIM,
    );
    let lacking = |mode: Mode| mode.obstacle(conditions);
    let count = selected.iter().filter(|m| lacking(**m).is_none()).count();
    let count = [("n", count.to_string())];
    let count = message("{n} of 39 selected", &count);
    c.label(&count, 850.0, 25.0, 20.0, 350.0, tint);
    let s = c.scale;
    for (cell, place) in cells() {
        let i = match cell {
            Ok(i) => i,
            Err(group) => {
                let y = place.y + 3.0;
                c.label(tr(group.label()), place.x + 4.0, y, 17.0, place.w, ACCENT);
                continue;
            }
        };
        let mode = Mode::ALL[i];
        let locked = lacking(mode).is_some();
        let on = selected.contains(&mode) && !locked;
        let focused = focus == ModeTarget::Mode(i);
        let act = action(ModeTarget::Mode(i));
        let r = c.rect(place.x, place.y, place.w, place.h);
        let radius = 8.0 * s;
        let fill = match (on, locked) {
            (true, _) => SURFACE,
            (false, false) => BG.with_alpha(0.6),
            (false, true) => BG.with_alpha(0.25),
        };
        c.list.rrect(r.x, r.y, r.w, r.h, radius, fill);
        let (stroke, width) = if focused {
            (ACCENT2, 2.0)
        } else {
            (PANEL_BORDER, 1.0)
        };
        c.list
            .rrect_stroke(r.x, r.y, r.w, r.h, radius, width * s, stroke);
        if focused {
            crate::motion::mark_focus(act, r, radius);
        }
        if on {
            let d = 16.0 * s;
            let icon = Rect::new(r.x + 11.0 * s, r.centery() - d / 2.0, d, d);
            draw_icon(c.list, "check", icon, ACCENT2);
        }
        let ink = match (on, locked) {
            (true, _) => TEXT,
            (false, false) => TEXT_DIM,
            (false, true) => TEXT_MUTED,
        };
        if locked {
            let d = 14.0 * s;
            let icon = Rect::new(r.x + 12.0 * s, r.centery() - d / 2.0, d, d);
            draw_icon(c.list, "lock", icon, TEXT_MUTED);
        }
        c.label(
            tr(mode.name()),
            place.x + 38.0,
            place.y + 3.0,
            17.0,
            310.0,
            ink,
        );
        c.hits.push(HitRegion::new(r, act).rounded(radius));
    }
    let needed = match focus {
        ModeTarget::Mode(i) => lacking(Mode::ALL[i]),
        _ => None,
    };
    use crate::rules::Obstacle;
    let reason = needed.map(|why| match why {
        Obstacle::Songs { needed, found } => message(
            "A medley needs {needed} suitable songs. The chosen songs have only {n}.",
            &[("needed", needed.to_string()), ("n", found.to_string())],
        ),
        Obstacle::Team => tr("A team needs at least two people.").into(),
        Obstacle::Jokers => tr("You need at least four jokers.").into(),
        Obstacle::Table => tr("This mode needs standings.").into(),
        Obstacle::Singers => tr("Singers").into(),
    });
    let rule = match focus {
        _ if reason.is_some() => reason.as_deref().unwrap_or_default(),
        ModeTarget::Mode(i) => tr(Mode::ALL[i].rule()),
        ModeTarget::Standard => tr("The 19 modes of the standard selection."),
        ModeTarget::All => tr("Every mode can be drawn."),
        ModeTarget::None => tr("Every round is a normal duel."),
        ModeTarget::Back => tr("Every selected mode comes once before one comes again."),
    };
    let area = c.rect(80.0, 604.0, 1120.0, 50.0);
    let font = FontSpec::body(19.0 * s);
    let ink = if reason.is_some() { DANGER } else { TEXT };
    starlight::paragraph(c.text, c.gpu, c.list, rule, area, font, ink);
    let names = ["Standard selection", "Select all", "Deselect all", "Back"];
    for ((target, r), name) in mode_controls().into_iter().skip(Mode::ALL.len()).zip(names) {
        c.button(
            tr(name),
            [r.x, r.y, r.w, r.h],
            action(target),
            focus == target,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn the_list_holds_every_mode_below_its_group() {
        let cells = cells();
        assert_eq!(cells.len(), Mode::ALL.len() + ModeGroup::ALL.len());
        assert!(cells
            .iter()
            .all(|(_, r)| r.right() <= 1_200.0 && r.bottom() <= 604.0));
        let places: HashSet<_> = cells
            .iter()
            .map(|(_, r)| (r.x as i32, r.y as i32))
            .collect();
        assert_eq!(places.len(), cells.len());
        let modes: Vec<_> = cells.iter().filter_map(|(cell, _)| cell.ok()).collect();
        assert!(
            modes.iter().copied().eq(0..Mode::ALL.len()),
            "in the order of the list"
        );
    }

    #[test]
    fn every_mode_can_be_reached_with_arrows() {
        use crate::navigation::{neighbor, Direction::*};
        let controls = mode_controls();
        let targets: HashSet<_> = controls.iter().map(|(target, _)| *target).collect();
        assert_eq!(targets.len(), controls.len());
        let rects: Vec<_> = controls.iter().map(|(_, r)| *r).collect();
        let (mut seen, mut open) = (HashSet::from([0]), vec![0]);
        while let Some(at) = open.pop() {
            for direction in [Up, Down, Left, Right] {
                let next = neighbor(&rects, at, direction);
                if seen.insert(next) {
                    open.push(next);
                }
            }
        }
        assert_eq!(seen.len(), controls.len());
    }

    #[test]
    fn news_have_a_text_for_whom_they_concern() {
        for moment in [
            Moment::Hit(1),
            Moment::Mark(1),
            Moment::Out(1),
            Moment::Slower(1),
        ] {
            assert_eq!(moment_text(moment).1, Some(1));
        }
        for moment in [Moment::Swapped, Moment::Raised] {
            assert_eq!(moment_text(moment).1, None);
        }
    }
}
