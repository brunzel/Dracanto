//! The stars of the singing screen: golden notes glitter, a note that is hit in
//! full flashes, and after a perfect line everything flies apart. Every picture
//! follows from the time alone, so a pause stops the stars and a skip leaves
//! none behind.

use crate::feedback::LineBurst;
use rsing_render::{Color, DrawList, Rect, GOLD};
use std::f32::consts::{FRAC_PI_4, TAU};

pub const FLASH_MS: f64 = 620.0;
/// Time between two groups of stars that a held golden note throws.
const SLOT_MS: f64 = 36.0;
/// Longest life of these stars.
pub const TWINKLE_MS: f64 = 780.0;
/// Life of a star on a golden note.
const GLITTER_MS: f64 = 960.0;
/// Most stars on one golden note.
const MAX_GLITTER: usize = 30;
/// Stars of a perfect line, for all singers together.
pub const BOOM_STARS: usize = 300;

/// Repeatable numbers from 0 to 1 for one star.
struct Dice(u64);

impl Dice {
    fn new(parts: [u64; 3]) -> Self {
        let mix = |seed: u64, part: u64| (seed ^ part).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        Self(parts.into_iter().fold(0x51_7C_C1_B7, mix))
    }

    fn roll(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1_u32 << 24) as f32
    }

    fn within(&mut self, from: f32, to: f32) -> f32 {
        from + (to - from) * self.roll()
    }
}

/// Height of a note for which the sizes of the stars are given.
const NOTE_HEIGHT: f32 = 22.0;

/// A star of needles with a little light around it. Of eight rays every other
/// one is shorter.
fn sparkle(list: &mut DrawList, at: [f32; 2], radius: f32, rays: u32, turn: f32, color: Color) {
    if color.0[3] > 0.004 && radius > 0.5 {
        let light = color.with_alpha(0.55 * color.0[3]);
        glow(list, at, radius * 0.6, radius * 0.6, light);
        needles(list, at, radius, rays, turn, color);
    }
}

fn needles(list: &mut DrawList, at: [f32; 2], radius: f32, rays: u32, turn: f32, color: Color) {
    let (inner, short) = if rays > 4 { (0.11, 0.62) } else { (0.09, 1.0) };
    list.turned_star(at, radius, rays, [inner, short], turn, color);
}

/// The gold of the theme, but richer, because thin rays look pale.
fn rich_gold(by: f32) -> Color {
    // Mixing gives the color itself instead of its name in the theme.
    let mut gold = GOLD.lerp(GOLD, 0.0);
    for channel in &mut gold.0[..3] {
        *channel = channel.powf(by);
    }
    gold
}

/// Light with a soft edge around a point.
fn glow(list: &mut DrawList, [x, y]: [f32; 2], rx: f32, ry: f32, color: Color) {
    list.soft_light(x - rx, y - ry, 2.0 * rx, 2.0 * ry, color);
}

/// Stars that come and go on a golden note, from its first moment on the
/// screen. `share` thins them out where many notes are small. `note` is the
/// whole note, so that the stars keep their places in it while it scrolls;
/// they fade at the ends of `seen`, the visible stretch.
pub fn golden(
    list: &mut DrawList,
    note: Rect,
    seen: (f32, f32),
    seed: u64,
    now_ms: f64,
    share: f32,
    s: f32,
) {
    // A note can be longer than the sheet.
    let sheets = (note.w / (seen.1 - seen.0)).clamp(1.0, 8.0);
    let limit = (MAX_GLITTER as f32 * sheets) as usize;
    let count = ((note.w / (12.0 * s)) as usize + 3).min(limit);
    let count = ((count as f32 * share).ceil() as usize).max(3);
    let half = 21.0 * s.min(1.1 * note.h / NOTE_HEIGHT);
    let layers = [
        (1.0, rich_gold(2.2), 1.8),
        (0.7, rich_gold(1.3), 1.8),
        (0.35, Color::WHITE, 2.0),
    ];
    for i in 0..count {
        let begin = f64::from(Dice::new([seed, i as u64, 0]).roll());
        let life = now_ms / GLITTER_MS + begin;
        let mut dice = Dice::new([seed, i as u64, (life.floor() as i64 + 1) as u64]);
        let t = life.rem_euclid(1.0) as f32;
        let at = [note.x + note.w * dice.roll(), note.y + note.h * dice.roll()];
        let inside = (at[0] - seen.0).min(seen.1 - at[0]) / (20.0 * s);
        let alpha = (1.0 - (t * TAU).cos()) / 2.0 * inside.clamp(0.0, 1.0);
        let grown = half * (0.35 + 0.65 * t);
        let turn = FRAC_PI_4 * (1.0 - t);
        for (size, color, strength) in layers {
            let color = color.with_alpha((alpha * strength).min(1.0));
            sparkle(list, at, grown * size, 4, turn, color);
        }
    }
}

/// A stretch of a golden note that somebody hits or has just hit.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    pub from_ms: f64,
    pub to_ms: f64,
    /// Center and height of what this singer fills.
    pub y: f32,
    pub height: f32,
    pub color: Color,
    pub seed: u64,
}

/// Stars that spray where a golden note is being sung. They stay with the
/// place in the note, so `x` maps the time to it.
pub fn twinkle(
    list: &mut DrawList,
    held: &Held,
    now_ms: f64,
    per_slot: usize,
    s: f32,
    x: impl Fn(f64) -> f32,
) {
    let from = held.from_ms.max(now_ms - TWINKLE_MS);
    let first = (from / SLOT_MS).ceil() as i64;
    let last = (held.to_ms.min(now_ms) / SLOT_MS).floor() as i64;
    for slot in first..=last {
        let born = slot as f64 * SLOT_MS;
        let place = x(born);
        for i in 0..per_slot {
            let mut dice = Dice::new([held.seed, slot as u64, i as u64]);
            let inside = i % 3 != 2;
            let life = if inside {
                dice.within(420.0, 780.0)
            } else {
                dice.within(120.0, 420.0)
            };
            let t = (now_ms - born) as f32 / life;
            if !(0.0..1.0).contains(&t) {
                continue;
            }
            let away = if inside {
                dice.within(-0.5, 0.5) * held.height
            } else {
                let side = if dice.roll() < 0.5 { -1.0 } else { 1.0 };
                side * (held.height / 2.0 + dice.within(2.0, 16.0) * s)
            };
            let at = [place + dice.within(-9.0, 9.0) * s, held.y + away];
            let color = match i % 3 {
                0 => Color::WHITE,
                1 => GOLD.lerp(Color::WHITE, 0.4),
                _ => held.color.lerp(Color::WHITE, 0.35),
            };
            let size = 16.0 * s.min(1.1 * held.height / NOTE_HEIGHT);
            let radius = size * (0.45 + 0.55 * t);
            let turn = FRAC_PI_4 * (1.0 - t);
            sparkle(list, at, radius, 4, turn, color.with_alpha(1.0 - t));
        }
    }
}

/// The answer to a note that was hit in full: it lights up, and a star flashes
/// at its end. Its size follows from that of the note.
pub fn flash(list: &mut DrawList, note: Rect, color: Color, age_ms: f64, s: f32) {
    if !(0.0..FLASH_MS).contains(&age_ms) {
        return;
    }
    let age = age_ms as f32;
    let u = age / FLASH_MS as f32;
    let rise = (age / 70.0).min(1.0);
    let a = rise * (1.0 - u).powf(1.6);
    let white = 0.85 * rise * (1.0 - age / 300.0).max(0.0);
    let radius = (note.h / 2.0).min(6.0 * s);
    let light = Color::WHITE.with_alpha(white);
    list.rrect(note.x, note.y, note.w, note.h, radius, light);
    let at = [note.right(), note.centery()];
    let s = s.min(note.h / NOTE_HEIGHT);
    let r = (30.0 + 46.0 * u.sqrt()) * s;
    glow(list, at, r, r, color.with_alpha(0.9 * a));
    let long = 70.0 * s * rise.sqrt() * (1.0 - 0.4 * u);
    let streak = Color::WHITE.with_alpha(0.8 * a);
    glow(list, at, long, (6.0 * (1.0 - u)).max(1.0) * s, streak);
    let star = Color::WHITE.with_alpha((1.3 * a).min(1.0));
    sparkle(list, at, (30.0 + 30.0 * u.sqrt()) * s, 8, 0.35 * u, star);
    let flown = 1.0 - (1.0 - u).powi(3);
    for i in 0..7 {
        let mut dice = Dice::new([7, i, 0]);
        let angle = (i as f32 + dice.roll() * 0.6) / 7.0 * TAU;
        let way = dice.within(18.0, 62.0) * s * flown;
        let at = [at[0] + angle.cos() * way, at[1] + angle.sin() * way];
        let r = dice.within(6.0, 12.0) * s * (1.0 - 0.5 * u);
        let color = color.lerp(Color::WHITE, 0.4 * dice.roll());
        sparkle(list, at, r, 4, angle, color.with_alpha((1.2 * a).min(1.0)));
    }
}

/// The stars of a perfect line.
pub struct Boom<'a> {
    /// Where most of them come from, and which share.
    pub center: [f32; 2],
    pub share: f32,
    /// The others come from here.
    pub notes: &'a [[f32; 2]],
    pub color: Color,
    pub stars: usize,
    pub seed: u64,
    pub age_ms: f64,
    /// 1 where the whole width of the screen is free.
    pub size: f32,
    pub scale: f32,
    /// Where the words are; the stars only shimmer above them.
    pub words: &'a [Rect],
}

pub fn boom(list: &mut DrawList, boom: &Boom) {
    if !(0.0..LineBurst::DURATION_MS).contains(&boom.age_ms) {
        return;
    }
    let age = boom.age_ms as f32;
    let u = age / LineBurst::DURATION_MS as f32;
    let s = boom.scale * boom.size;
    let flown = 1.0 - (-4.2 * u).exp();
    let warm = GOLD.lerp(Color::WHITE, 0.35);
    let light = 0.75 * (1.0 - age / 420.0).max(0.0) * boom.share.max(0.4);
    let r = (90.0 + 420.0 * u.sqrt()) * s;
    glow(list, boom.center, r, r * 0.62, warm.with_alpha(light));
    let k = (age / 700.0).min(1.0);
    let ring = 0.33 * (1.0 - k).powf(1.5) * boom.share;
    if ring > 0.004 {
        let r = (30.0 + 480.0 * (1.0 - (1.0 - k).powf(2.4))) * s;
        let (x, y) = (boom.center[0] - r, boom.center[1] - r);
        let color = boom.color.lerp(Color::WHITE, 0.5).with_alpha(ring);
        list.circle_stroke(x, y, 2.0 * r, 3.0 * s, color);
    }
    let bright = boom.color.lerp(Color::WHITE, 0.45);
    for i in 0..boom.stars {
        let mut dice = Dice::new([boom.seed, i as u64, 1]);
        let own = u / dice.within(0.5, 1.0);
        if own >= 1.0 {
            continue;
        }
        let central = boom.notes.is_empty() || dice.roll() < boom.share;
        let (from, speed) = if central {
            (boom.center, dice.within(90.0, 710.0))
        } else {
            let place = (dice.roll() * boom.notes.len() as f32) as usize;
            let place = place.min(boom.notes.len() - 1);
            (boom.notes[place], dice.within(40.0, 280.0))
        };
        let angle = dice.roll() * TAU;
        let way = speed * flown * s;
        let x = from[0] + angle.cos() * way;
        let y = from[1] + (angle.sin() * way * 0.62) + 130.0 * u * u * s;
        let flicker = 0.75 + 0.25 * (age / 55.0 + i as f32 * 1.7).sin();
        let size = 9.0 + 27.0 * dice.roll().powi(2);
        let radius = size * (1.0 - 0.45 * u) * flicker * s.max(0.6 * boom.scale);
        let mut alpha = (1.0 - own).powf(0.8);
        let covers = |r: &Rect| x > r.x && x < r.right() && y > r.y && y < r.bottom();
        if boom.words.iter().any(covers) {
            alpha *= 0.3;
        }
        let color = match i % 5 {
            0 => Color::WHITE,
            1 => GOLD.lerp(Color::WHITE, 0.45),
            2 => GOLD,
            3 => boom.color,
            _ => bright,
        };
        let rays = if i % 6 == 0 { 8 } else { 4 };
        let turn = dice.roll() * FRAC_PI_4 * (1.0 - u);
        sparkle(list, [x, y], radius, rays, turn, color.with_alpha(alpha));
        if size > 15.0 {
            let core = Color::WHITE.with_alpha(alpha);
            needles(list, [x, y], radius * 0.42, 4, turn, core);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTE: Rect = Rect {
        x: 100.0,
        y: 200.0,
        w: 240.0,
        h: 22.0,
    };

    const ALL: (f32, f32) = (f32::NEG_INFINITY, f32::INFINITY);

    fn drawn(draw: impl Fn(&mut DrawList)) -> DrawList {
        let mut list = DrawList::new();
        draw(&mut list);
        list
    }

    fn places(list: &DrawList) -> Vec<[f32; 4]> {
        list.items.iter().map(|item| item.pos_size).collect()
    }

    #[test]
    fn the_same_moment_gives_the_same_stars() {
        let at = |ms| places(&drawn(|list| golden(list, NOTE, ALL, 3, ms, 1.0, 1.0)));
        assert_eq!(at(5_000.0), at(5_000.0));
        assert_ne!(at(5_000.0), at(5_100.0));
    }

    /// A note that enters or leaves the sheet must not shuffle its stars.
    #[test]
    fn golden_stars_scroll_with_their_note_over_the_edge() {
        let seen = (0.0, 1_000.0);
        let at = |x: f32| {
            let note = Rect { x, ..NOTE };
            let list = drawn(|list| golden(list, note, seen, 3, 5_000.0, 1.0, 1.0));
            let stars = places(&list).into_iter();
            stars.map(move |[left, _, d, _]| (left + d / 2.0 - x, d))
        };
        let whole: Vec<_> = at(400.0).collect();
        for x in [-200.0, -90.0, 800.0, 900.0] {
            let cut: Vec<_> = at(x).collect();
            assert!(!cut.is_empty() && cut.len() < whole.len(), "{x}");
            for (place, d) in cut {
                let same = |w: &(f32, f32)| (w.0 - place).abs() < 0.01 && (w.1 - d).abs() < 0.01;
                assert!(whole.iter().any(same), "{x}: {place}");
                assert!((seen.0..=seen.1).contains(&(x + place)));
            }
        }
    }

    #[test]
    fn golden_stars_stay_on_their_note_and_have_a_limit() {
        for w in [1.0, 240.0, 1e7] {
            let note = Rect { w, ..NOTE };
            let list = drawn(|list| golden(list, note, ALL, 1, 777.0, 1.0, 1.0));
            assert!(!list.items.is_empty() && list.items.len() <= 6 * MAX_GLITTER);
            for [x, y, d, _] in places(&list) {
                let (x, y) = (x + d / 2.0, y + d / 2.0);
                assert!(x >= note.x && x <= note.right() + 0.1);
                assert!(y >= note.y && y <= note.bottom());
            }
        }
    }

    #[test]
    fn stars_spray_where_the_golden_note_is_sung_and_go_out() {
        let held = Held {
            from_ms: 1_000.0,
            to_ms: 2_000.0,
            y: 100.0,
            height: 20.0,
            color: Color::WHITE,
            seed: 1,
        };
        let count = |now: f64| {
            let list = drawn(|list| twinkle(list, &held, now, 6, 1.0, |ms| ms as f32));
            for [x, _, d, _] in places(&list) {
                let x = f64::from(x + d / 2.0);
                assert!(x > now - TWINKLE_MS - 10.0 && x < now.min(2_000.0) + 10.0);
            }
            list.items.len()
        };
        assert_eq!(count(900.0), 0);
        assert!(count(1_500.0) > 40 && count(1_500.0) < 2 * 6 * 23);
        assert!(count(2_300.0) < count(2_000.0));
        assert_eq!(count(2_000.0 + TWINKLE_MS), 0);
    }

    #[test]
    fn a_flash_and_the_stars_of_a_line_end() {
        let flash = |age| {
            let list = drawn(|list| flash(list, NOTE, GOLD, age, 1.0));
            list.items.len()
        };
        assert!(flash(100.0) >= 10);
        assert_eq!(flash(FLASH_MS), 0);
        let stars = |age_ms| {
            let boom = Boom {
                center: [600.0, 200.0],
                share: 0.55,
                notes: &[[300.0, 180.0], [420.0, 240.0]],
                color: GOLD,
                stars: BOOM_STARS,
                seed: 4,
                age_ms,
                size: 1.0,
                scale: 1.0,
                words: &[],
            };
            drawn(|list| super::boom(list, &boom)).items.len()
        };
        assert!(stars(200.0) >= BOOM_STARS);
        assert!(stars(200.0) <= 3 * BOOM_STARS + 2);
        assert!(stars(1_700.0) < stars(200.0));
        assert_eq!(stars(LineBurst::DURATION_MS), 0);
    }
}
