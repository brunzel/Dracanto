//! Starlight background emission and the retained deterministic circle/bubble
//! models shared with the background collage.

use crate::rng::Lcg;
use rsing_render::Color;

/// One background shape at a moment in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BgCircle {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
    pub color: Color,
    pub alpha: f32,
}

/// The two background layers, deterministic per viewport size: 3-5 large
/// faint circles for depth, 5-12 dots for life.
#[derive(Clone, Debug)]
pub struct BackgroundLayers {
    /// (x frac, y frac, radius, speed, phase, color, alpha)
    big: Vec<(f64, f64, f64, f64, f64, u8, i64)>,
    dots: Vec<(f64, f64, f64, f64, f64, u8, i64)>,
}

const PALETTE: [u8; 3] = [0, 1, 2]; // ACCENT, ACCENT2, GOLD

impl BackgroundLayers {
    pub fn for_size(w: f32, h: f32) -> Self {
        // Stable per size.
        let seed = (w as u64).wrapping_mul(0x9E37_79B9)
            ^ (h as u64).wrapping_mul(0xBF58_476D)
            ^ 0x1234_5678;
        let mut rng = Lcg(seed);
        let mut big = Vec::new();
        for _ in 0..3 + rng.below(3) {
            big.push((
                rng.uniform(0.0, 1.0),
                rng.uniform(0.0, 1.0),
                rng.uniform(120.0, 200.0),
                rng.uniform(0.00005, 0.00015),
                rng.uniform(0.0, std::f64::consts::TAU),
                PALETTE[rng.below(3)],
                rng.below(11) as i64 + 16,
            ));
        }
        let mut dots = Vec::new();
        let n = (w / 110.0).floor().clamp(5.0, 12.0) as u64;
        for _ in 0..n {
            dots.push((
                rng.uniform(0.0, 1.0),
                rng.uniform(0.0, 1.0),
                rng.uniform(30.0, 90.0),
                rng.uniform(0.00008, 0.0004),
                rng.uniform(0.0, std::f64::consts::TAU),
                PALETTE[rng.below(3)],
                rng.below(11) as i64 + 20,
            ));
        }
        BackgroundLayers { big, dots }
    }

    /// Positions/alphas at `t_ms`. The big circles drift on 0.05-fraction
    /// sin/cos orbits, dots on 0.06 orbits with a gently pulsing alpha.
    pub fn at(&self, t_ms: f64, w: f32, h: f32) -> (Vec<BgCircle>, Vec<BgCircle>) {
        let paint = |shape: &(f64, f64, f64, f64, f64, u8, i64),
                     orbit: f64,
                     pulse: bool,
                     w: f32,
                     h: f32| {
            let (fx, fy, r, speed, phase, color, alpha) = *shape;
            let x = ((fx + orbit * (t_ms * speed + phase).sin()) * w as f64) as f32;
            let y = ((fy + orbit * (t_ms * speed * 0.8 + phase).cos()) * h as f64) as f32;
            let color = match color {
                1 => rsing_render::ACCENT2,
                2 => rsing_render::GOLD,
                _ => rsing_render::ACCENT,
            };
            let a = if pulse {
                (alpha as f64 + 4.0 * (t_ms * speed + phase * 1.3).sin()).clamp(14.0, 34.0)
            } else {
                alpha as f64
            };
            BgCircle {
                x,
                y,
                radius: r as f32,
                color,
                alpha: (a / 255.0) as f32,
            }
        };
        let big: Vec<BgCircle> = self
            .big
            .iter()
            .map(|s| paint(s, 0.05, false, w, h))
            .collect();
        let dots: Vec<BgCircle> = self
            .dots
            .iter()
            .map(|s| paint(s, 0.06, true, w, h))
            .collect();
        (big, dots)
    }
}

/// One physics bubble in normalized screen space: `x` is a fraction of the
/// width, `y` of the height, `r_frac` a fraction of the height; velocities
/// are fractions per second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bubble {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub r_frac: f64,
    pub frozen: bool,
}

/// Drift by `dt_ms` and bounce off the screen edges.
/// Frozen bubbles never move.
pub fn advance_bubble(b: &mut Bubble, w: f64, h: f64, dt_ms: f64) {
    if b.frozen {
        return;
    }
    let dt = dt_ms.max(0.0) / 1000.0;
    b.x += b.vx * dt;
    b.y += b.vy * dt;
    let r_x = (b.r_frac * h) / w.max(1.0); // radius as a width fraction
    if b.x - r_x < 0.0 {
        b.x = r_x;
        b.vx = b.vx.abs();
    } else if b.x + r_x > 1.0 {
        b.x = (1.0 - r_x).max(0.0);
        b.vx = -b.vx.abs();
    }
    if b.y - b.r_frac < 0.0 {
        b.y = b.r_frac;
        b.vy = b.vy.abs();
    } else if b.y + b.r_frac > 1.0 {
        b.y = (1.0 - b.r_frac).max(0.0);
        b.vy = -b.vy.abs();
    }
}

/// Keep bubbles from overlapping: bounce + separate.
/// Speeds are preserved — only directions change. Frozen bubbles are
/// immovable: others bounce off them.
pub fn resolve_collisions(bubbles: &mut [Bubble], w: f64, h: f64) {
    let n = bubbles.len();
    for i in 0..n {
        for j in i + 1..n {
            let (ax, ay) = (bubbles[i].x * w, bubbles[i].y * h);
            let (bx, by) = (bubbles[j].x * w, bubbles[j].y * h);
            let (ra, rb) = (bubbles[i].r_frac * h, bubbles[j].r_frac * h);
            let (dx, dy) = (bx - ax, by - ay);
            let dist = dx.hypot(dy);
            let min_dist = ra + rb;
            if dist >= min_dist {
                continue;
            }
            let (nx, ny) = if dist <= 1e-6 {
                (1.0, 0.0) // coincident centers: nudge horizontally
            } else {
                (dx / dist, dy / dist)
            };
            // Approaching each other? (relative velocity along the normal)
            let rel =
                (bubbles[j].vx - bubbles[i].vx) * w * nx + (bubbles[j].vy - bubbles[i].vy) * h * ny;
            if rel < 0.0 {
                if !bubbles[i].frozen {
                    let vn = (bubbles[i].vx * w) * nx + (bubbles[i].vy * h) * ny;
                    bubbles[i].vx -= 2.0 * vn * nx / w;
                    bubbles[i].vy -= 2.0 * vn * ny / h;
                }
                if !bubbles[j].frozen {
                    let vn = (bubbles[j].vx * w) * nx + (bubbles[j].vy * h) * ny;
                    bubbles[j].vx -= 2.0 * vn * nx / w;
                    bubbles[j].vy -= 2.0 * vn * ny / h;
                }
            }
            // Separate the overlap (radii-proportional; frozen bubbles stay).
            let overlap = min_dist - dist;
            if overlap > 0.0 {
                let (a_frozen, b_frozen) = (bubbles[i].frozen, bubbles[j].frozen);
                match (a_frozen, b_frozen) {
                    (true, false) => {
                        bubbles[j].x += nx * overlap / w;
                        bubbles[j].y += ny * overlap / h;
                    }
                    (false, true) => {
                        bubbles[i].x -= nx * overlap / w;
                        bubbles[i].y -= ny * overlap / h;
                    }
                    (false, false) => {
                        bubbles[i].x -= nx * overlap / 2.0 / w;
                        bubbles[i].y -= ny * overlap / 2.0 / h;
                        bubbles[j].x += nx * overlap / 2.0 / w;
                        bubbles[j].y += ny * overlap / 2.0 / h;
                    }
                    (true, true) => {}
                }
            }
        }
    }
}

/// Draw the animated background into `list` (the caller clears to BG first):
/// soft colored lights, drifting bubbles and deterministic twinkling stars.
pub fn draw_background(list: &mut rsing_render::DrawList, w: f32, h: f32, t_ms: f64) {
    let frame = crate::stage::current().unwrap_or(crate::stage::StageFrame {
        time_ms: t_ms,
        policy: crate::motion::policy(),
        ..Default::default()
    });
    let t_ms = if frame.policy.reduced() {
        0.
    } else {
        frame.time_ms
    };
    if rsing_render::active_palette().scenery == rsing_render::Scenery::StarBand {
        star_band(list, w, h, t_ms);
        crate::stage::draw_stage(list, frame, w, h);
        return;
    }
    crate::starlight::atmosphere(list, w, h, t_ms);
    crate::stage::draw_stage(list, frame, w, h);
    // Reuse the retained motion model at the authored resolution. Sampling
    // positions at the live viewport and scaling radii preserves HiDPI size
    // without rebuilding random layers or depending on library/video readiness.
    static LAYERS: std::sync::OnceLock<BackgroundLayers> = std::sync::OnceLock::new();
    let layers = LAYERS.get_or_init(|| BackgroundLayers::for_size(1280.0, 720.0));
    let (big, dots) = layers.at(t_ms, w, h);
    let scale = crate::viewport_scale(w, h);
    for bubble in big.iter().chain(&dots) {
        let radius = bubble.radius * scale;
        list.soft_light(
            bubble.x - radius,
            bubble.y - radius,
            radius * 2.0,
            radius * 2.0,
            bubble
                .color
                .with_alpha(
                    bubble
                        .alpha
                        .min(if bubble.radius >= 120. { 0.08 } else { 0.10 }),
                ),
        );
    }
}

/// Stars of the blue background, and how high above the lower edge their band
/// reaches, as a part of the height.
const BAND_STARS: usize = 72;
const BAND_HEIGHT: f32 = 0.24;
/// Where the hints stand at the lower edge, on every page a little higher or lower. Here
/// is only light that rises from the edge, and no line that would cross them out.
const HINTS_HEIGHT: f32 = 72.0;
const STARS_ABOVE: f32 = 54.0;

/// The background of the blue theme: a gradient with a bright middle, light at two edges,
/// two long curves and a band of stars that twinkle near the lower edge. Nothing
/// moves from its place, so `t_ms` changes only how bright the stars are.
fn star_band(list: &mut rsing_render::DrawList, w: f32, h: f32, t_ms: f64) {
    use rsing_render::{draw_icon, Rect, ACCENT, ACCENT2, ACCENT_HOT, BG, SCRIM};
    let s = crate::viewport_scale(w, h);
    let t = (t_ms / 1000.0) as f32;
    let clear = |color: Color| color.with_alpha(0.0);
    // Darker at the top, bright from the left to the middle.
    list.gradient(0.0, 0.0, w, h, 0.0, BG.lerp(SCRIM, 0.35), BG, false);
    let glow = ACCENT_HOT.with_alpha(0.42);
    list.soft_light(-w * 0.45, h * 0.12, w * 1.35, h * 1.05, glow);
    let glow = ACCENT.with_alpha(0.13);
    list.soft_light(w * 0.25, -h * 0.05, w * 0.75, h * 0.8, glow);
    // Two curves rise to the right.
    const STEPS: usize = 28;
    for (from, rise, alpha) in [(0.86, 0.17, 0.20), (0.80, 0.05, 0.12)] {
        let point = |i: usize| {
            let x = i as f32 / STEPS as f32;
            let bend = (x * std::f32::consts::PI).sin() * 0.05;
            (x * w, (from + bend - rise * x * x) * h)
        };
        for i in 0..STEPS {
            let ((x0, y0), (x1, y1)) = (point(i), point(i + 1));
            list.line(x0, y0, x1, y1, 1.6 * s, ACCENT2.with_alpha(alpha));
        }
    }
    // Light at the upper and the lower edge, each with a bright line.
    let (foot, thin) = (HINTS_HEIGHT * s, 1.5 * s);
    let light = ACCENT_HOT.with_alpha(0.34);
    list.gradient(0.0, h - foot, w, foot, 0.0, clear(ACCENT_HOT), light, false);
    list.gradient(0.0, 0.0, w, 14.0 * s, 0.0, light, clear(ACCENT_HOT), false);
    for y in [h - thin, 14.0 * s] {
        let edge = ACCENT2.with_alpha(0.5);
        list.gradient(0.0, y, w * 0.5, thin, 0.0, edge, edge, true);
        list.gradient(w * 0.5, y, w * 0.5, thin, 0.0, edge, clear(ACCENT2), true);
    }
    for i in 0..BAND_STARS {
        let k = i as f32;
        let x = (k * 0.618_034 + 0.13).fract();
        // Denser near the hints, and higher on the right as the curves are.
        let up = (k * 0.381_966 + 0.27).fract().powi(2);
        let reach = BAND_HEIGHT * (0.45 + 0.55 * x) * h;
        let y = h - STARS_ABOVE * s - up * reach;
        let twinkle = (t * (0.9 + 0.5 * (k * 0.37).fract()) + k * 2.399).sin();
        let alpha = (0.18 + 0.62 * twinkle * twinkle) * (1.0 - 0.45 * up);
        let d = if i % 5 == 0 { 11.0 } else { 6.0 } * s * (0.8 + 0.4 * (k * 0.73).fract());
        let color = ACCENT2.lerp(Color::WHITE, 0.6).with_alpha(alpha);
        let (left, top) = (x * w - d / 2.0, y - d / 2.0);
        if i % 4 == 0 {
            list.circle(left + d * 0.33, top + d * 0.33, d * 0.34, color);
        } else {
            draw_icon(list, "sparkle", Rect::new(left, top, d, d), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bubble(x: f64, y: f64, vx: f64, vy: f64, r: f64) -> Bubble {
        Bubble {
            x,
            y,
            vx,
            vy,
            r_frac: r,
            frozen: false,
        }
    }

    #[test]
    fn layers_are_deterministic_per_size() {
        let a = BackgroundLayers::for_size(1280.0, 720.0);
        let b = BackgroundLayers::for_size(1280.0, 720.0);
        assert_eq!(a.big.len(), b.big.len());
        assert_eq!(a.dots.len(), b.dots.len());
        assert_eq!(a.big.first(), b.big.first());
        // 3-5 big circles; dot count clamped to 5..=12.
        assert!((3..=5).contains(&a.big.len()));
        assert!((5..=12).contains(&a.dots.len()));
        // Different sizes differ.
        let c = BackgroundLayers::for_size(1920.0, 1080.0);
        assert_ne!(a.big.first(), c.big.first());
    }

    #[test]
    fn layers_move_with_time() {
        let l = BackgroundLayers::for_size(1280.0, 720.0);
        let (big0, _) = l.at(0.0, 1280.0, 720.0);
        let (big1, _) = l.at(4000.0, 1280.0, 720.0);
        assert_ne!(big0[0].x, big1[0].x, "circles drift");
        // Alphas stay in range.
        let (_, dots) = l.at(1000.0, 1280.0, 720.0);
        assert!(dots.iter().all(|d| (0.0..=1.0).contains(&d.alpha)));
    }

    #[test]
    fn atmosphere_is_bounded_and_deterministic() {
        let mut a = rsing_render::DrawList::new();
        let mut b = rsing_render::DrawList::new();
        draw_background(&mut a, 1280.0, 720.0, 1250.0);
        draw_background(&mut b, 1280.0, 720.0, 1250.0);
        assert!(a.items.len() < 128);
        assert_eq!(a.items.len(), b.items.len());
        for (a, b) in a.items.iter().zip(b.items.iter()) {
            assert_eq!(a.pos_size, b.pos_size);
            assert_eq!(a.color, b.color);
        }
    }

    #[test]
    fn emitted_background_bubbles_move_and_scale_without_media() {
        let mut initial = rsing_render::DrawList::new();
        let mut later = rsing_render::DrawList::new();
        let mut hidpi = rsing_render::DrawList::new();
        draw_background(&mut initial, 1280.0, 720.0, 0.0);
        draw_background(&mut later, 1280.0, 720.0, 4000.0);
        draw_background(&mut hidpi, 2560.0, 1440.0, 0.0);
        let moving: Vec<_> = initial
            .items
            .iter()
            .zip(&later.items)
            .enumerate()
            .filter(|(_, (a, b))| a.pos_size != b.pos_size)
            .collect();
        assert!(
            moving.len() >= 8,
            "drifting bubbles must reach the draw list"
        );
        for (index, (bubble, _)) in moving {
            if bubble.params[0] == 12. {
                // Beam quads include a fixed one-pixel antialiasing margin.
                for axis in 0..4 {
                    assert!((hidpi.items[index].aux[axis] - bubble.aux[axis] * 2.).abs() < 0.01);
                }
                continue;
            }
            for axis in 0..4 {
                assert!(
                    (hidpi.items[index].pos_size[axis] - bubble.pos_size[axis] * 2.0).abs() < 0.01
                );
            }
        }
    }

    #[test]
    fn the_blue_background_keeps_its_stars_near_the_lower_edge() {
        use rsing_render::{active_palette, palette_for, set_active_palette, DrawList};
        let before = active_palette();
        set_active_palette(palette_for("retro_blue", "main_menu"));
        for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (3440.0, 1440.0)] {
            let at = |ms: f64| {
                let mut list = DrawList::new();
                star_band(&mut list, w, h, ms);
                list.items
            };
            let (now, later) = (at(1_250.0), at(2_250.0));
            assert!(now.len() < 160, "{}", now.len());
            assert_eq!(now.len(), later.len());
            let stars = now.len() - BAND_STARS;
            let mut changed = 0;
            for (i, (a, b)) in now.iter().zip(&later).enumerate() {
                assert_eq!(a.pos_size, b.pos_size, "nothing moves from its place");
                assert!((0.0..=1.0).contains(&a.color[3]));
                if i >= stars {
                    assert!(a.pos_size[1] > h * 0.6, "{:?}", a.pos_size);
                    assert!(a.pos_size[1] + a.pos_size[3] < h);
                    changed += usize::from((a.color[3] - b.color[3]).abs() > 0.02);
                } else {
                    assert_eq!(a.color, b.color, "only stars twinkle");
                }
            }
            assert!(changed > BAND_STARS / 2, "{changed}");
            // No line crosses the hints: neither a thin bar nor a part of a curve.
            let s = crate::viewport_scale(w, h);
            let hints = h - HINTS_HEIGHT * s..h - 12.0 * s;
            for item in &now[..stars] {
                let [_, y, _, high] = item.pos_size;
                let line = high < 12.0 * s && y < hints.end && y + high > hints.start;
                assert!(!line, "{w}x{h}: {:?}", item.pos_size);
            }
        }
        // Only this theme shows it.
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            set_active_palette(palette_for(theme, "main_menu"));
            let mut list = DrawList::new();
            draw_background(&mut list, 1280.0, 720.0, 1_250.0);
            let blue = active_palette().scenery == rsing_render::Scenery::StarBand;
            assert_eq!(blue, theme == "retro_blue");
            assert_eq!(list.items.len() > 128, blue, "{theme}");
        }
        set_active_palette(before);
    }

    #[test]
    fn wall_bounce_preserves_speed() {
        let mut b = bubble(0.02, 0.5, -0.2, 0.1, 0.05); // 1280x720
        let speed = b.vx.abs();
        advance_bubble(&mut b, 1280.0, 720.0, 500.0);
        assert!(b.vx.abs() >= speed - 1e-9);
        assert!(b.vx > 0.0, "bounced off the left wall");
        // y stays clamped inside the screen.
        let mut c = bubble(0.5, 0.99, 0.1, 0.5, 0.05);
        advance_bubble(&mut c, 1280.0, 720.0, 500.0);
        assert!(c.y + c.r_frac <= 1.0 + 1e-9);
        assert!(c.vy < 0.0, "bounced off the bottom wall");
    }

    #[test]
    fn negative_and_zero_dt_are_safe() {
        let mut b = bubble(0.5, 0.5, 0.1, 0.1, 0.05);
        advance_bubble(&mut b, 1280.0, 720.0, -100.0);
        assert_eq!((b.x, b.y), (0.5, 0.5), "negative dt does not move");
        advance_bubble(&mut b, 1280.0, 720.0, 0.0);
        assert_eq!((b.x, b.y), (0.5, 0.5));
    }

    #[test]
    fn collision_reflects_and_preserves_speed() {
        // Two bubbles heading straight at each other horizontally
        // (0.1 width apart, radii 0.08*720 = 57.6 px each -> overlapping).
        let mut a = bubble(0.46, 0.5, 0.3, 0.0, 0.08);
        let mut b = bubble(0.54, 0.5, -0.3, 0.0, 0.08);
        let speed = (a.vx, b.vx);
        {
            let mut pair = [a, b];
            resolve_collisions(&mut pair, 1280.0, 720.0);
            a = pair[0];
            b = pair[1];
        }
        // Directions flipped, speeds preserved.
        assert!(a.vx < 0.0 && (a.vx.abs() - speed.0.abs()) < 1e-9);
        assert!(b.vx > 0.0 && (b.vx.abs() - speed.1.abs()) < 1e-9);
    }

    #[test]
    fn frozen_bubbles_are_immovable() {
        let mut a = bubble(0.35, 0.5, 0.5, 0.0, 0.10);
        let mut b = bubble(0.45, 0.5, -0.2, 0.0, 0.10);
        b.frozen = true;
        {
            let mut pair = [a, b];
            resolve_collisions(&mut pair, 1280.0, 720.0);
            a = pair[0];
            b = pair[1];
        }
        assert_eq!(b.x, 0.45, "frozen bubble stays");
        assert!(a.x < 0.35, "the moving bubble is pushed away");
    }

    #[test]
    fn separating_overlaps_never_increases_them() {
        let mut a = bubble(0.5, 0.5, 0.0, 0.0, 0.10);
        let mut b = bubble(0.52, 0.5, 0.0, 0.0, 0.10);
        {
            let mut pair = [a, b];
            resolve_collisions(&mut pair, 1280.0, 720.0);
            [a, b] = pair;
        }
        let dist = ((b.x - a.x) * 1280.0).hypot(0.0);
        assert!(dist >= 0.20 * 720.0 - 1e-6, "separated to min distance");
    }
}
