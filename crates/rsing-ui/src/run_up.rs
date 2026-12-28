//! After a pause: the number that counts while the song still stands, and the
//! seconds between the place to which it went back and the one where singing goes on.

use crate::motion;
use crate::sheet::x_for;
use crate::stage_layout::{Field, StageLayout};
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT2, ON_SCRIM, SCRIM,
};

/// How much of the notes that are sung already stays visible.
const SHOWN: f32 = 0.6;
const DISC: f32 = 116.0;
const NUMBER: f32 = 72.0;
/// The number in a sheet that has only half of the stage.
const SMALL: f32 = 0.78;

/// The number at the playhead: one per second that is left.
pub fn number(remaining_ms: f64) -> u32 {
    (remaining_ms / 1_000.0).ceil().max(1.0) as u32
}

/// The size of a number at the playhead of a sheet. A low sheet gets a smaller
/// one, so that the sheets above and below stay free.
pub(crate) fn dial_size(layout: &StageLayout, field: &Field) -> f32 {
    let small = layout.voices > 1 || layout.own_sheets();
    let size = if small { SMALL } else { 1.0 } * DISC * layout.scale;
    size.min(field.panel.h * 0.86)
}

/// Draw over the note sheets `fields`: what lies before `goal_ms` is dimmed, and
/// a number at the playhead counts `counted_ms`. Without sheets only the number is
/// there, where no words are.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    clock_ms: f64,
    goal_ms: Option<f64>,
    counted_ms: Option<f64>,
    layout: &StageLayout,
    fields: Option<&[Field]>,
) {
    let goal_ms = goal_ms.filter(|goal| *goal > clock_ms);
    let mut dial = |center: [f32; 2], size: f32, list: &mut DrawList| {
        let Some(remaining) = counted_ms.filter(|left| *left > 0.0) else {
            return;
        };
        let dial = Dial {
            center,
            size,
            font: NUMBER * (size / DISC),
            remaining_ms: remaining,
            counted: true,
            waiting_ms: None,
            paused: false,
        };
        draw_dial(&dial, text, gpu, list);
    };
    let Some(fields) = fields else {
        let (center, size) = layout.run_up();
        dial(center, size, list);
        return;
    };
    for field in fields {
        if let Some(goal_ms) = goal_ms {
            draw_veil(list, clock_ms, goal_ms, field);
        }
        let sheet = field.sheet;
        let center = [sheet.playhead_x, sheet.top + sheet.height / 2.0];
        dial(center, dial_size(layout, field), list);
    }
}

/// Dim the notes that are sung already, up to the goal.
fn draw_veil(list: &mut DrawList, clock_ms: f64, goal_ms: f64, field: &Field) {
    let Field { sheet, panel } = *field;
    let s = sheet.scale;
    let goal = x_for(goal_ms, clock_ms, &sheet).min(sheet.left + sheet.width);
    let start = list.items.len();
    // The round corners of the sheet stay round; the veil ends at the goal.
    let veil = SCRIM.with_alpha(1.0 - SHOWN);
    list.rrect(panel.x, panel.y, panel.w, panel.h, 16.0 * s, veil);
    list.clip_since(start, Rect::new(panel.x, panel.y, goal - panel.x, panel.h));
    list.line(
        goal,
        sheet.top,
        goal,
        sheet.bottom(),
        2.0 * s,
        ACCENT2.with_alpha(0.8),
    );
}

/// A number and a ring that empties once per second.
pub struct Dial {
    pub center: [f32; 2],
    pub size: f32,
    pub font: f32,
    pub remaining_ms: f64,
    /// False: only the ring, because nothing is counted.
    pub counted: bool,
    /// The count stands still for this long, but the ring goes on.
    pub waiting_ms: Option<f64>,
    /// The singers have stopped the count.
    pub paused: bool,
}

pub fn draw_dial(dial: &Dial, text: &mut TextRenderer, gpu: &Gpu, list: &mut DrawList) {
    let [cx, cy] = dial.center;
    let d = dial.size;
    let s = d / DISC;
    let (x, y) = (cx - d / 2.0, cy - d / 2.0);
    let shown = number(dial.remaining_ms);
    let elapsed = 1.0 - (dial.remaining_ms / 1_000.0 - f64::from(shown - 1)).clamp(0.0, 1.0);
    let turned = dial
        .waiting_ms
        .map_or(elapsed, |ms| (elapsed + ms / 1_000.0).fract());
    // Nearly opaque: the playhead must not run through the number.
    list.circle(x, y, d, SCRIM.with_alpha(0.94));
    list.circle_stroke(x, y, d, 2.0 * s, ON_SCRIM.with_alpha(0.25));
    list.ring_arc(x, y, d, d, 4.0 * s, 1.0 - turned as f32, ACCENT2);
    if !dial.counted {
        return;
    }
    if dial.paused {
        let side = dial.font * 0.6;
        let icon = Rect::new(cx - side / 2.0, cy - side / 2.0, side, side);
        draw_icon(list, "pause", icon, ON_SCRIM);
        return;
    }
    let label = shown.to_string();
    let font = FontSpec::heading(dial.font);
    let (tw, th) = text.measure(&label, font, None);
    let glyphs = list.items.len();
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        (cx - tw / 2.0).round(),
        (cy - th / 2.0).round(),
        &label,
        font,
        ON_SCRIM,
        None,
    );
    let pop = 0.3 * (1.0 - motion::ease(elapsed / 0.18)) * motion::policy().amplitude();
    list.scale_since(glyphs, [cx, cy], 1.0 + pop);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_number_per_second_that_is_left() {
        assert_eq!(
            [3_000.0, 2_000.1, 2_000.0, 1_000.0, 999.0, 1.0].map(number),
            [3, 3, 2, 1, 1, 1]
        );
    }

    #[test]
    fn the_number_fits_into_the_lowest_sheet() {
        let stage = |voices, singers: [usize; 2]| {
            let players = singers.iter().sum();
            let layout = StageLayout::with_voices(players, voices, false, 1280.0, 720.0);
            layout.with_own_sheets(singers)
        };
        let size = |layout: StageLayout| dial_size(&layout, &layout.field(0, 0));
        assert_eq!(size(stage(1, [1, 0])), DISC);
        assert_eq!(size(stage(2, [1, 1])), DISC * SMALL);
        let low = stage(2, [4, 2]);
        assert!(size(low) < low.field(0, 0).panel.h && size(low) >= 48.0);
    }
}
