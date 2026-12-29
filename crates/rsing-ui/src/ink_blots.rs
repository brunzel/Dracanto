//! Ink that somebody seems to have squirted onto the notes of one singer. It
//! leaves only small gaps, and they move, so that a note shows up here and there.
//!
//! Every blot is a circle with smaller ones around its edge. All of them are drawn
//! twice, first a little larger in a lighter color: what is left of it is one
//! outline around the whole ink, and the blots do not look like separate discs.

use std::f32::consts::TAU;

use crate::motion::ease;
use rsing_render::*;

/// Rows of blots over the height of the notes.
const ROWS: usize = 2;
/// Bumps around the edge of a blot.
const BUMPS: usize = 6;
/// Radius of a blot in relation to its share of the field. Together with the
/// bumps the ink covers nine tenths, see the test.
const SIZE: f32 = 0.545;
/// How far a blot leaves its place.
const WANDER: f32 = 0.34;
/// The blots do not all land in the same moment.
const SPREAD: f32 = 0.45;

/// The same number for the same `seed`, from 0 to 1.
fn chance(seed: u64) -> f32 {
    crate::rules::seeded(seed).uniform(0.0, 1.0) as f32
}

#[derive(Clone, Copy, Debug)]
struct Blot {
    x: f32,
    y: f32,
    r: f32,
    /// Where the first bump is.
    turn: f32,
    number: u64,
}

impl Blot {
    /// The middle and the bumps, as center and radius.
    fn circles(self, seconds: f32) -> impl Iterator<Item = [f32; 3]> {
        let bump = move |i: usize| {
            let own = chance(self.number * 31 + i as u64) * TAU;
            let r = self.r * (0.42 + 0.12 * (seconds * 1.7 + own).sin());
            let away = self.r * (0.78 + 0.08 * (seconds * 1.1 + 2.0 * own).cos());
            let (sin, cos) = (self.turn + TAU * i as f32 / BUMPS as f32).sin_cos();
            [self.x + away * cos, self.y + away * sin, r]
        };
        std::iter::once([self.x, self.y, self.r]).chain((0..BUMPS).map(bump))
    }
}

/// The blots over `area`. `amount` is 0 without ink and 1 when all of it is there.
fn blots(area: Rect, amount: f32, seconds: f32, player: usize) -> Vec<Blot> {
    if amount <= 0.0 || area.w <= 0.0 || area.h <= 0.0 {
        return Vec::new();
    }
    let high = area.h / ROWS as f32;
    let columns = (area.w / high).round().max(1.0) as usize;
    let wide = area.w / columns as f32;
    let share = (wide + high) / 2.0;
    let blot = |i: usize| {
        let (row, column) = (i % ROWS, i / ROWS);
        let number = (player * 1_000 + i) as u64;
        let chance = |n: u64| chance(number * 17 + n);
        // Two slow waves of different length: the way never repeats.
        let wave = |n: u64| {
            let (first, second) = (chance(n) * TAU, chance(n + 1) * TAU);
            let (fast, slow) = (0.9 + 0.5 * chance(n + 2), 0.4 + 0.3 * chance(n + 3));
            0.6 * (seconds * fast + first).sin() + 0.4 * (seconds * slow + second).sin()
        };
        // Every second row stands between the blots of the other one.
        let shift = if row % 2 == 0 { 0.25 } else { 0.75 };
        let landed = (amount * (1.0 + SPREAD) - SPREAD * chance(9)).clamp(0.0, 1.0);
        let size = 0.92 + 0.22 * chance(10) + 0.06 * (seconds * 1.3 + chance(11) * TAU).sin();
        Blot {
            x: area.x + (column as f32 + shift + WANDER * wave(0)) * wide,
            y: area.y + (row as f32 + 0.5 + 0.7 * WANDER * wave(4)) * high,
            r: SIZE * share * size * ease(landed as f64),
            turn: chance(12) * TAU + seconds * (chance(13) - 0.5),
            number,
        }
    };
    (0..ROWS * columns)
        .map(blot)
        .filter(|b| b.r > 0.5)
        .collect()
}

/// Cover `area` with ink. Splashes over its edges end at `room`. `now_ms` is the
/// time of the song: the ink stands still in a pause.
pub(crate) fn draw(
    list: &mut DrawList,
    area: Rect,
    room: Rect,
    amount: f32,
    now_ms: f64,
    player: usize,
    s: f32,
) {
    // Whoever wants a calm picture gets ink that does not move.
    let moving = if crate::motion::policy().reduced() {
        0.0
    } else {
        now_ms / 1_000.0
    };
    // Exact enough for hours, and `f32` keeps its fractions.
    let seconds = moving.rem_euclid(10_000.0) as f32;
    let blots = blots(area, amount.clamp(0.0, 1.0), seconds, player);
    let start = list.items.len();
    let edge = 2.0 * s;
    for (more, color) in [
        (edge, SCRIM.lerp(ACCENT, 0.6)),
        (0.0, SCRIM.lerp(ACCENT, 0.12)),
    ] {
        for [x, y, r] in blots.iter().flat_map(|blot| blot.circles(seconds)) {
            let r = r + more;
            list.circle(x - r, y - r, 2.0 * r, color);
        }
    }
    // Wet ink shines, always from the same light, but not on every blot.
    for blot in blots
        .iter()
        .filter(|blot| chance(blot.number + 7_000) > 0.4)
    {
        let light = SCRIM.lerp(ON_SCRIM, 0.24 + 0.16 * chance(blot.number + 8_000));
        let (away, width) = (0.72 * blot.r, 0.11 * blot.r);
        let at = |degrees: f32| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            (blot.x + away * cos, blot.y + away * sin)
        };
        let end = 232.0 + 34.0 * chance(blot.number + 9_000);
        let steps: Vec<_> = (0..=5)
            .map(|i| at(200.0 + (end - 200.0) * i as f32 / 5.0))
            .collect();
        for pair in steps.windows(2) {
            let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
            list.line(x0, y0, x1, y1, width, light);
        }
    }
    list.clip_since(start, room);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Share of the field below the ink.
    fn covered(area: Rect, amount: f32, seconds: f32, player: usize) -> f64 {
        let blots = blots(area, amount, seconds, player);
        let circles: Vec<_> = blots.iter().flat_map(|b| b.circles(seconds)).collect();
        let (columns, rows) = (120, 24);
        let below = |i: usize| {
            let x = area.x + (0.5 + (i % columns) as f32) / columns as f32 * area.w;
            let y = area.y + (0.5 + (i / columns) as f32) / rows as f32 * area.h;
            circles
                .iter()
                .any(|[cx, cy, r]| (x - cx).powi(2) + (y - cy).powi(2) < r * r)
        };
        let count = (0..columns * rows).filter(|&i| below(i)).count();
        count as f64 / (columns * rows) as f64
    }

    /// Two or three fields of the normal screen, and those of Retro.
    fn fields() -> [Rect; 4] {
        [
            Rect::new(40.0, 300.0, 1_200.0, 140.0),
            Rect::new(40.0, 300.0, 1_200.0, 88.0),
            Rect::new(0.0, 120.0, 1_180.0, 180.0),
            Rect::new(60.0, 450.0, 2_400.0, 280.0),
        ]
    }

    #[test]
    fn the_ink_covers_nine_tenths_of_the_notes() {
        for (player, area) in fields().into_iter().enumerate() {
            let shares: Vec<_> = (0..12)
                .map(|i| covered(area, 1.0, i as f32 * 3.7, player))
                .collect();
            let mean = shares.iter().sum::<f64>() / shares.len() as f64;
            assert!((mean - 0.9).abs() < 0.025, "{area:?}: {mean}");
            assert!(
                shares.iter().all(|share| (0.82..0.97).contains(share)),
                "{shares:?}"
            );
        }
    }

    /// No note stays in view, and none is hidden for the whole song.
    #[test]
    fn the_gaps_wander() {
        let area = fields()[0];
        let seen = |x: f32, y: f32, seconds: f32| {
            !blots(area, 1.0, seconds, 0)
                .iter()
                .flat_map(|b| b.circles(seconds))
                .any(|[cx, cy, r]| (x - cx).powi(2) + (y - cy).powi(2) < r * r)
        };
        let mut places = 0;
        for i in 0..60 {
            let (x, y) = (60.0 + i as f32 * 19.0, 310.0 + (i % 7) as f32 * 18.0);
            let times = (0..240).filter(|t| seen(x, y, *t as f32 * 0.5)).count();
            assert!(times < 120, "{x}, {y} is free for {times} of 240 moments");
            places += usize::from(times > 0);
        }
        assert!(places > 40, "only {places} of 60 places are ever seen");
    }

    #[test]
    fn it_lands_and_leaves_step_by_step() {
        let area = fields()[0];
        assert!(blots(area, 0.0, 3.0, 0).is_empty());
        let shares = [0.0, 0.25, 0.5, 0.75, 1.0].map(|amount| covered(area, amount, 3.0, 0));
        assert!(shares.is_sorted(), "{shares:?}");
        assert!(shares[1] < 0.5, "{shares:?}");
        assert!(blots(Rect::new(0.0, 0.0, 0.0, 0.0), 1.0, 3.0, 0).is_empty());
    }

    #[test]
    fn it_never_leaves_its_field() {
        let mut list = DrawList::new();
        let area = fields()[0];
        draw(&mut list, area, area, 1.0, 5_000.0, 1, 1.0);
        assert!(!list.items.is_empty());
        for item in &list.items {
            let [left, top, right, bottom] = item.clip;
            assert!(left >= area.x && right <= area.right());
            assert!(top >= area.y && bottom <= area.bottom());
        }
    }
}
