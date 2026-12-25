//! The seconds between the place to which a song goes back after a pause and
//! the place where singing goes on.

use crate::motion;
use crate::sheet::x_for;
use crate::stage_layout::{StageLayout, Storey};
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT2, ON_SCRIM, SCRIM,
};

/// How much of the notes that are sung already stays visible.
const SHOWN: f32 = 0.6;
const DISC: f32 = 116.0;
/// The number in a sheet that has only half of the stage.
const SMALL: f32 = 0.78;

/// The number at the playhead: one per second that is left.
pub fn number(remaining_ms: f64) -> u32 {
    (remaining_ms / 1_000.0).ceil().max(1.0) as u32
}

/// Draw over the note sheets of the voices `storeys`: what lies before
/// `goal_ms` is dimmed, and a number at the playhead counts down to it. Without
/// sheets only the number is there, above the words.
pub(crate) fn draw(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    clock_ms: f64,
    goal_ms: f64,
    layout: &StageLayout,
    storeys: Option<&[usize]>,
) {
    let remaining = goal_ms - clock_ms;
    if remaining <= 0.0 {
        return;
    }
    let s = layout.scale;
    let mut dial = Dial {
        center: [layout.width / 2.0, 150.0 * s],
        size: DISC * s,
        font: 72.0 * s,
        remaining_ms: remaining,
        counted: true,
        waiting_ms: None,
        paused: false,
    };
    let Some(storeys) = storeys else {
        draw_dial(&dial, text, gpu, list);
        return;
    };
    if layout.voices > 1 {
        dial.size *= SMALL;
        dial.font *= SMALL;
    }
    for &storey in storeys {
        draw_veil(list, clock_ms, goal_ms, layout, storey);
        let sheet = layout.storey(storey).sheet;
        dial.center = [sheet.playhead_x, sheet.top + sheet.height / 2.0];
        draw_dial(&dial, text, gpu, list);
    }
}

/// Dim the notes that are sung already, up to the goal.
fn draw_veil(
    list: &mut DrawList,
    clock_ms: f64,
    goal_ms: f64,
    layout: &StageLayout,
    storey: usize,
) {
    let Storey { sheet, panel, .. } = layout.storey(storey);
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
}
