//! The stars and sparks of the singing screen: stars turn on golden notes, sparks fly
//! where one is sung, a small explosion follows when it is hit in full, and one star
//! sits on the corner of every note that was. After a perfect line everything flies
//! apart. Every picture follows from the time alone, so a pause stops the stars and a
//! skip leaves none behind. Stars that nobody has earned keep their light.

use crate::feedback::LineBurst;
use rsing_render::{Color, DrawList, Rect, GOLD};
use std::f32::consts::{FRAC_PI_4, TAU};

/// Life of the star on a note that was hit in full.
pub const HIT_MS: f64 = 900.0;
/// It is brightest after this share of its life.
const HIT_PEAK: f32 = 0.4;
/// How far it turns in that time: a bit less than 60 degrees.
const HIT_TURN: f32 = 1.0;
/// Life of the small explosion at the end of a golden note that was hit in full.
const POP_MS: f64 = 800.0;
/// Time between two groups of sparks that a held golden note throws.
const SLOT_MS: f64 = 36.0;
/// Longest life of these sparks.
pub const SPARK_MS: f64 = 420.0;
/// Life of one electric arc, and how many there are at the same time. They take turns
/// and come and go softly, so that together they keep their light and never flicker.
const ARC_MS: f64 = 210.0;
const ARCS: u64 = 3;
/// How long the arcs need to start and to go out.
const ARC_FADE_MS: f64 = 90.0;
/// Most stars on one golden note.
const MAX_GOLDEN: usize = 30;
/// Radius of the largest of them.
const GOLDEN_RADIUS: f32 = 15.0;
/// How long such a star flies after the voice came to it.
const FLY_MS: f64 = 650.0;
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

/// The stars of one golden note.
#[derive(Clone, Copy, Debug)]
pub struct Golden {
    /// The whole note, so that the stars keep their places in it while it scrolls.
    pub note: Rect,
    /// The visible stretch; the stars fade at its ends.
    pub seen: (f32, f32),
    pub seed: u64,
    pub now_ms: f64,
    /// Thins them out where many notes are small.
    pub share: f32,
    pub scale: f32,
}

/// Stars that turn on a golden note, from its first moment on the screen. They differ in
/// size, light and speed, but none of them gets brighter or darker. When the voice comes
/// to a star, it flies off and goes out: `reached` says how many milliseconds ago that
/// was at a place in the note, from 0 at its start to 1 at its end.
pub fn golden(list: &mut DrawList, golden: &Golden, reached: impl Fn(f32) -> Option<f64>) {
    let Golden { note, seen, .. } = *golden;
    let s = golden.scale;
    // A note can be longer than the sheet.
    let sheets = (note.w / (seen.1 - seen.0)).clamp(1.0, 8.0);
    let limit = (MAX_GOLDEN as f32 * sheets) as usize;
    let count = ((note.w / (12.0 * s)) as usize + 3).min(limit);
    let count = ((count as f32 * golden.share).ceil() as usize).max(3);
    let size = s.min(1.1 * note.h / NOTE_HEIGHT);
    let layers = [
        (1.0, rich_gold(2.2), 1.8),
        (0.7, rich_gold(1.3), 1.8),
        (0.35, Color::WHITE, 2.0),
    ];
    for i in 0..count {
        let mut dice = Dice::new([golden.seed, i as u64, 1]);
        let along = dice.roll();
        let mut at = [note.x + note.w * along, note.y + note.h * dice.roll()];
        let inside = (at[0] - seen.0).min(seen.1 - at[0]) / (20.0 * s);
        // From half to full light, as if each star was caught at another moment.
        let t = dice.within(0.25, 0.75);
        let mut alpha = (1.0 - (t * TAU).cos()) / 2.0 * inside.clamp(0.0, 1.0);
        let side = if i % 2 == 0 { 1.0 } else { -1.0 };
        let speed = f64::from(side * dice.within(0.5, 1.1));
        let turned = (golden.now_ms / 1000.0 * speed).rem_euclid(std::f64::consts::TAU);
        let mut turn = FRAC_PI_4 * (1.0 - t) + turned as f32;
        if let Some(age_ms) = reached(along) {
            let u = (age_ms / FLY_MS).max(0.0) as f32;
            if u >= 1.0 {
                continue;
            }
            let (sin, cos) = (dice.roll() * TAU).sin_cos();
            let way = dice.within(45.0, 120.0) * size.max(0.5 * s) * (1.0 - (1.0 - u).powi(2));
            at[0] += cos * way;
            at[1] += sin * way + 30.0 * u * u * s;
            turn += side * 3.0 * u;
            alpha *= 1.0 - u;
        }
        let radius = GOLDEN_RADIUS * size * (0.35 + 0.65 * t);
        for (part, color, strength) in layers {
            let color = color.with_alpha((alpha * strength).min(1.0));
            sparkle(list, at, radius * part, 4, turn, color);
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

/// A golden note is like a spark plug while somebody sings it: arcs jump from the place
/// that is sung, and sparks fly off. The sparks stay with the place in the note where
/// they began, so `x` maps the time to it.
pub fn ignite(
    list: &mut DrawList,
    held: &Held,
    now_ms: f64,
    per_slot: usize,
    s: f32,
    x: impl Fn(f64) -> f32,
) {
    let size = s.min(1.1 * held.height / NOTE_HEIGHT).max(0.5 * s);
    let from = held.from_ms.max(now_ms - SPARK_MS);
    let first = (from / SLOT_MS).ceil() as i64;
    let last = (held.to_ms.min(now_ms) / SLOT_MS).floor() as i64;
    for slot in first..=last {
        let born = slot as f64 * SLOT_MS;
        let from = [x(born), held.y];
        let age = (now_ms - born) as f32 / 1000.0;
        for i in 0..per_slot {
            let mut dice = Dice::new([held.seed, slot as u64, i as u64]);
            let t = age * 1000.0 / dice.within(140.0, SPARK_MS as f32);
            if t >= 1.0 {
                continue;
            }
            let angle = dice.roll() * TAU;
            let speed = dice.within(80.0, 280.0) * size;
            let color = match i % 3 {
                0 => Color::WHITE,
                1 => GOLD.lerp(Color::WHITE, 0.4),
                _ => rich_gold(1.6),
            };
            let light = (1.0 - t).powf(0.8);
            spark(list, from, angle, speed, age, size, color.with_alpha(light));
        }
    }

    let since = (now_ms - held.from_ms) / ARC_FADE_MS;
    let left = 1.0 - (now_ms - held.to_ms) / ARC_FADE_MS;
    let light = since.min(left).clamp(0.0, 1.0) as f32;
    if light <= 0.0 {
        return;
    }
    let at = [x(now_ms.min(held.to_ms)), held.y];
    let shine = held.color.lerp(Color::WHITE, 0.4);
    glow(
        list,
        at,
        20.0 * size,
        20.0 * size,
        shine.with_alpha(0.45 * light),
    );
    for lane in 0..ARCS {
        let life = now_ms / ARC_MS + lane as f64 / ARCS as f64;
        let t = life.rem_euclid(1.0) as f32;
        let light = light * (1.0 - (t * TAU).cos()) / 2.0;
        let mut dice = Dice::new([held.seed + 1, life.floor() as i64 as u64, lane]);
        let angle = (lane as f32 + dice.within(0.1, 0.9)) / ARCS as f32 * TAU;
        arc(list, at, angle, size, &mut dice, shine, light);
    }
}

/// A spark that was thrown `age` seconds ago: a short line along its way.
fn spark(
    list: &mut DrawList,
    from: [f32; 2],
    angle: f32,
    speed: f32,
    age: f32,
    s: f32,
    color: Color,
) {
    const FALL: f32 = 170.0;
    let place = |age: f32| {
        [
            from[0] + angle.cos() * speed * age,
            from[1] + angle.sin() * speed * age + FALL * s * age * age / 2.0,
        ]
    };
    let ([x0, y0], [x1, y1]) = (place((age - 0.07).max(0.0)), place(age));
    // A faint tail and a bright head.
    let light = color.0[3];
    list.line(x0, y0, x1, y1, 1.1 * s, color.with_alpha(0.45 * light));
    let (x, y) = ((x0 + 2.0 * x1) / 3.0, (y0 + 2.0 * y1) / 3.0);
    list.line(x, y, x1, y1, 1.7 * s, color);
    glow(
        list,
        [x1, y1],
        5.0 * s,
        5.0 * s,
        color.with_alpha(0.7 * light),
    );
}

/// One jagged electric arc with a branch.
fn arc(
    list: &mut DrawList,
    at: [f32; 2],
    angle: f32,
    s: f32,
    dice: &mut Dice,
    shine: Color,
    light: f32,
) {
    const STEPS: usize = 5;
    let reach = dice.within(30.0, 50.0) * s;
    let (sin, cos) = angle.sin_cos();
    let mut place = |step: usize, wide: f32| {
        let along = reach * step as f32 / STEPS as f32;
        let aside = dice.within(-wide, wide) * s;
        [
            at[0] + cos * along - sin * aside,
            at[1] + sin * along + cos * aside,
        ]
    };
    let mut points = [at; STEPS + 1];
    for (step, point) in points.iter_mut().enumerate().skip(1) {
        *point = place(step, 6.5);
    }
    let branch = [points[2], place(4, 16.0)];
    let mut bolt = |[x0, y0]: [f32; 2], [x1, y1]: [f32; 2], width: f32| {
        let halo = shine.with_alpha(0.35 * light);
        list.line(x0, y0, x1, y1, 7.0 * width * s, halo);
        list.line(
            x0,
            y0,
            x1,
            y1,
            2.2 * width * s,
            Color::WHITE.with_alpha(light),
        );
    };
    for (step, pair) in points.windows(2).enumerate() {
        bolt(pair[0], pair[1], 1.0 - 0.12 * step as f32);
    }
    bolt(branch[0], branch[1], 0.6);
}

/// The small explosion at the end of a golden note that was hit in full: a ring, sparks
/// and turning stars. Its light swells for a moment, so that it does not flash.
pub fn pop(
    list: &mut DrawList,
    note: Rect,
    color: Color,
    stars: usize,
    seed: u64,
    age_ms: f64,
    s: f32,
) {
    if !(0.0..POP_MS).contains(&age_ms) {
        return;
    }
    let at = [note.right(), note.centery()];
    let s = s.min(1.1 * note.h / NOTE_HEIGHT).max(0.5 * s);
    let age = age_ms as f32;
    let u = age / POP_MS as f32;
    let flown = 1.0 - (-4.5 * u).exp();
    let light = 0.4 * (age / 90.0).min(1.0) * (1.0 - age / 450.0).max(0.0);
    let r = (26.0 + 40.0 * flown) * s;
    glow(
        list,
        at,
        r,
        r,
        GOLD.lerp(Color::WHITE, 0.35).with_alpha(light),
    );
    let k = (age / 480.0).min(1.0);
    let ring = 0.55 * (1.0 - k).powf(1.5);
    if ring > 0.004 {
        let r = (8.0 + 62.0 * (1.0 - (1.0 - k).powf(2.4))) * s;
        let color = color.lerp(Color::WHITE, 0.5).with_alpha(ring);
        list.circle_stroke(at[0] - r, at[1] - r, 2.0 * r, 2.0 * s, color);
    }
    for i in 0..stars {
        let mut dice = Dice::new([seed, i as u64, 2]);
        let own = u / dice.within(0.55, 1.0);
        if own >= 1.0 {
            continue;
        }
        let angle = (i as f32 + dice.roll()) / stars as f32 * TAU;
        let way = dice.within(30.0, 100.0) * s;
        let place = |flown: f32| {
            [
                at[0] + angle.cos() * way * flown,
                at[1] + angle.sin() * way * flown + 34.0 * u * u * s,
            ]
        };
        let light = (1.0 - own).powf(0.8);
        let color = match i % 4 {
            0 => Color::WHITE,
            1 => rich_gold(1.6),
            2 => GOLD.lerp(Color::WHITE, 0.4),
            _ => color.lerp(Color::WHITE, 0.45),
        };
        let color = color.with_alpha(light);
        if i % 2 == 0 {
            let radius = dice.within(7.0, 13.0) * s;
            let side = if i % 4 == 0 { 1.0 } else { -1.0 };
            sparkle(list, place(flown), radius, 4, angle + side * 1.6 * u, color);
        } else {
            let ([x0, y0], [x1, y1]) = (place((flown - 0.14).max(0.0)), place(flown));
            list.line(x0, y0, x1, y1, 1.8 * s, color);
        }
    }
}

/// The answer to a note that was hit in full: one white star at its upper right corner
/// that gets brighter, turns all the while and fades again. The note itself keeps its
/// light.
pub fn hit(list: &mut DrawList, note: Rect, age_ms: f64, s: f32) {
    if !(0.0..HIT_MS).contains(&age_ms) {
        return;
    }
    let u = (age_ms / HIT_MS) as f32;
    let near = if u < HIT_PEAK {
        u / HIT_PEAK
    } else {
        (1.0 - u) / (1.0 - HIT_PEAK)
    };
    let light = near * near * (3.0 - 2.0 * near);
    let s = s.min(note.h / NOTE_HEIGHT);
    // Within the round corner, so that it sits on the edge and not beside it.
    let inset = 3.0 * s;
    let at = [note.right() - inset, note.y + inset];
    let star = Color::WHITE.with_alpha(light);
    sparkle(list, at, 17.0 * s, 4, HIT_TURN * (u - 0.5), star);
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

    fn resting(list: &mut DrawList, note: Rect, seen: (f32, f32), seed: u64, now_ms: f64) {
        let stars = Golden {
            note,
            seen,
            seed,
            now_ms,
            share: 1.0,
            scale: 1.0,
        };
        golden(list, &stars, |_| None);
    }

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
        let of = |seed| places(&drawn(|list| resting(list, NOTE, ALL, seed, 5_000.0)));
        assert_eq!(of(3), of(3));
        assert_ne!(of(3), of(4));
    }

    /// A note that enters or leaves the sheet must not shuffle its stars.
    #[test]
    fn golden_stars_scroll_with_their_note_over_the_edge() {
        let seen = (0.0, 1_000.0);
        let at = |x: f32| {
            let note = Rect { x, ..NOTE };
            let list = drawn(|list| resting(list, note, seen, 3, 5_000.0));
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
            let list = drawn(|list| resting(list, note, ALL, 1, 5_000.0));
            assert!(!list.items.is_empty() && list.items.len() <= 6 * MAX_GOLDEN);
            for [x, y, d, _] in places(&list) {
                let (x, y) = (x + d / 2.0, y + d / 2.0);
                assert!(x >= note.x && x <= note.right() + 0.1);
                assert!(y >= note.y && y <= note.bottom());
            }
        }
    }

    /// They turn, but nothing else of them changes.
    #[test]
    fn golden_stars_turn_and_keep_their_light() {
        let at = |now| drawn(|list| resting(list, NOTE, ALL, 3, now)).items;
        let (before, after) = (at(100_000.0), at(100_100.0));
        assert_eq!(before.len(), after.len());
        let mut turned = 0;
        for (a, b) in before.iter().zip(&after) {
            assert_eq!((a.pos_size, a.color), (b.pos_size, b.color));
            assert!(a.pos_size[2] <= 2.0 * GOLDEN_RADIUS + 0.1);
            turned += usize::from(a.aux != b.aux);
        }
        // Every other item is the light around a star, which has no direction.
        assert_eq!(turned, before.len() / 2);
    }

    /// The voice has filled the left half of the note.
    #[test]
    fn golden_stars_fly_off_when_the_voice_comes_to_them() {
        let stars = Golden {
            note: NOTE,
            seen: ALL,
            seed: 3,
            now_ms: 5_000.0,
            share: 1.0,
            scale: 1.0,
        };
        let at = |age: f64| {
            let reached = |along: f32| (along < 0.5).then_some(age);
            drawn(|list| golden(list, &stars, reached)).items
        };
        let rest = drawn(|list| golden(list, &stars, |_| None)).items;
        let same = |a: &rsing_render::Instance, b: &rsing_render::Instance| {
            (a.pos_size, a.color) == (b.pos_size, b.color)
        };
        assert!(
            at(0.0).iter().zip(&rest).all(|(a, b)| same(a, b)),
            "no jump"
        );
        let flying = at(300.0);
        assert_eq!(flying.len(), rest.len());
        let mut flown = 0;
        for (a, b) in flying.iter().zip(&rest) {
            let middle = b.pos_size[0] + b.pos_size[2] / 2.0;
            assert_eq!(
                same(a, b),
                middle >= NOTE.centerx(),
                "only the reached ones"
            );
            assert!(a.color[3] <= b.color[3], "none gets brighter");
            flown += usize::from(!same(a, b));
        }
        assert!(flown > 0 && flown < rest.len());
        assert_eq!(at(FLY_MS).len(), rest.len() - flown, "they are gone");
        let all = drawn(|list| golden(list, &stars, |_| Some(FLY_MS))).items;
        assert!(
            all.is_empty(),
            "nothing is left on a note that was hit in full"
        );
    }

    #[test]
    fn sparks_fly_where_the_golden_note_is_sung_and_go_out() {
        let held = Held {
            from_ms: 1_000.0,
            to_ms: 2_000.0,
            y: 100.0,
            height: 20.0,
            color: Color::WHITE,
            seed: 1,
        };
        let at = |now: f64| drawn(|list| ignite(list, &held, now, 6, 1.0, |_| 500.0)).items;
        for now in [1_100.0, 1_500.0, 2_000.0, 2_300.0] {
            for item in at(now) {
                let [x, y, w, h] = item.pos_size;
                assert!(x > 380.0 && x + w < 620.0, "{now}: {:?}", item.pos_size);
                assert!(y > -20.0 && y + h < 240.0, "{now}: {:?}", item.pos_size);
            }
        }
        assert!(at(900.0).is_empty());
        assert!(at(1_500.0).len() > 60 && at(1_500.0).len() < 300);
        assert!(at(2_300.0).len() < at(2_000.0).len());
        assert!(at(2_000.0 + SPARK_MS).is_empty());
    }

    /// The arcs jump, but all of them together shine evenly.
    #[test]
    fn the_arcs_of_a_golden_note_do_not_flicker() {
        let held = Held {
            from_ms: 0.0,
            to_ms: 9_000.0,
            y: 100.0,
            height: 20.0,
            color: Color::WHITE,
            seed: 1,
        };
        let arcs = |now: f64| drawn(|list| ignite(list, &held, now, 0, 1.0, |_| 0.0)).items;
        let light = |now| -> f32 { arcs(now).iter().map(|item| item.color[3]).sum() };
        let mut shapes = std::collections::HashSet::new();
        for frame in 0..120 {
            let now = 3_000.0 + f64::from(frame) * 1000.0 / 60.0;
            let ratio = light(now) / light(3_000.0);
            assert!((0.98..1.02).contains(&ratio), "{now}: {ratio}");
            shapes.insert(format!("{:?}", arcs(now).last().unwrap().pos_size));
        }
        assert!(shapes.len() >= 9, "they jump: {}", shapes.len());
    }

    #[test]
    fn the_explosion_of_a_golden_note_is_small_and_ends() {
        let at = |age| drawn(|list| pop(list, NOTE, GOLD, 30, 5, age, 1.0)).items;
        assert!(at(-1.0).is_empty() && at(POP_MS).is_empty());
        assert!(at(200.0).len() >= 30 && at(200.0).len() <= 2 + 2 * 30);
        assert!(at(700.0).len() < at(200.0).len());
        for age in [0.0, 50.0, 200.0, 500.0, 750.0] {
            for item in at(age) {
                let [x, y, w, h] = item.pos_size;
                let (x, y) = (x + w / 2.0 - NOTE.right(), y + h / 2.0 - NOTE.centery());
                assert!(x.hypot(y) < 140.0, "{age}: {x} {y}");
            }
        }
        // The light around it swells and is never strong.
        assert!(at(0.0)[0].color[3] < 0.05 && at(90.0)[0].color[3] < 0.4);
    }

    /// One star on the corner. The note itself must not light up.
    #[test]
    fn a_hit_gets_one_star_that_turns_on_the_corner() {
        let at = |age| drawn(|list| hit(list, NOTE, age, 1.0)).items;
        assert!(at(-1.0).is_empty() && at(0.0).is_empty() && at(HIT_MS).is_empty());
        let star = |age| {
            let items = at(age);
            assert_eq!(items.len(), 2, "a star and the light around it");
            for item in &items {
                let [x, y, w, h] = item.pos_size;
                assert!(w <= 34.0 && h <= 34.0, "{:?}", item.pos_size);
                assert!((x + w / 2.0 - NOTE.right()).abs() < 5.0);
                assert!((y + h / 2.0 - NOTE.y).abs() < 5.0);
            }
            (items[1].aux[0], items[1].color[3])
        };
        let peak = HIT_MS * f64::from(HIT_PEAK);
        assert!(star(peak).1 > 0.99);
        // From one picture to the next it changes softly, so it never looks like a flash.
        let life: Vec<_> = (3..52)
            .map(|frame| f64::from(frame) * 1000.0 / 60.0)
            .collect();
        for pair in life.windows(2) {
            let (before, now) = (star(pair[0]), star(pair[1]));
            assert!(now.0 > before.0, "it turns all the while");
            assert!((now.1 - before.1).abs() < 0.08, "{pair:?}");
            if pair[1] < peak {
                assert!(now.1 > before.1, "{pair:?}: it gets brighter");
            } else if pair[0] > peak {
                assert!(now.1 < before.1, "{pair:?}: it fades");
            }
        }
    }

    #[test]
    fn the_stars_of_a_line_end() {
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
