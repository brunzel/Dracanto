//! Immediate-mode draw list: shapes and text instances (render order =
//! push order). One flat instance buffer feeds the single quad pipeline.

use bytemuck::{Pod, Zeroable};

/// RGBA color, all channels 0.0..=1.0, straight (non-premultiplied) alpha.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color(pub [f32; 4], pub(crate) Option<crate::theme::ThemeToken>);

impl Color {
    pub const fn rgb8(r: u8, g: u8, b: u8) -> Self {
        Color(
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
            None,
        )
    }

    pub const fn rgba8(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color(
            [
                r as f32 / 255.0,
                g as f32 / 255.0,
                b as f32 / 255.0,
                a as f32 / 255.0,
            ],
            None,
        )
    }

    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color([r, g, b, a], None)
    }

    pub(crate) const fn themed(r: u8, g: u8, b: u8, token: crate::theme::ThemeToken) -> Self {
        Color(
            [r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0],
            Some(token),
        )
    }

    pub const fn with_alpha(self, a: f32) -> Self {
        Color([self.0[0], self.0[1], self.0[2], a.clamp(0.0, 1.0)], self.1)
    }

    pub const WHITE: Color = Color([1.0, 1.0, 1.0, 1.0], None);
    pub const BLACK: Color = Color([0.0, 0.0, 0.0, 1.0], None);
    pub const TRANSPARENT: Color = Color([0.0, 0.0, 0.0, 0.0], None);

    /// Resolve a runtime theme token to the palette active on this thread.
    /// Literal colors are returned unchanged.
    pub fn resolved(self) -> Color {
        let Some(token) = self.1 else { return self };
        let mut resolved = crate::theme::active_palette().color(token);
        resolved.0[3] = self.0[3];
        resolved
    }

    /// Per-channel lerp toward `other` by `t`.
    pub fn lerp(self, other: Color, t: f32) -> Color {
        let this = self.resolved();
        let other = other.resolved();
        let t = t.clamp(0.0, 1.0);
        Color(
            [
                this.0[0] + (other.0[0] - this.0[0]) * t,
                this.0[1] + (other.0[1] - this.0[1]) * t,
                this.0[2] + (other.0[2] - this.0[2]) * t,
                this.0[3] + (other.0[3] - this.0[3]) * t,
            ],
            None,
        )
    }
}

/// Shape kinds (`params.x`).
pub const KIND_RRECT: f32 = 0.0; // rounded rect (radius = params.y)
pub const KIND_ARC: f32 = 1.0; // progress ring (thickness = params.z, fraction = params.w)
pub const KIND_VFADE: f32 = 2.0; // vertical fade rect (end alpha = params.w, up = params.y)
pub const KIND_TEXT: f32 = 3.0; // glyph quad (uv rect in `aux`, slant in `params`)
pub const KIND_RRECT_STROKE: f32 = 4.0; // rounded outline (rect in `aux`, border = params.z)
pub const KIND_LINE: f32 = 5.0; // line segment (endpoints in `aux`, thickness = params.y)
pub const KIND_TRI: f32 = 6.0; // filled triangle (p0/p1 in `aux`, p2 in `params.zw`)
pub const KIND_ELLIPSE: f32 = 7.0; // filled ellipse (bbox in `pos_size`)
pub const KIND_GRADIENT: f32 = 8.0; // rounded gradient (end color in `aux`)
pub const KIND_SOFT_LIGHT: f32 = 9.0; // elliptical light, transparent at its bounds
pub const KIND_STAR: f32 = 10.0; // star (inner radius = params.y, points = params.w, turn = aux.x, every other ray = aux.y)
pub const KIND_GLOW: f32 = 11.0; // smooth rounded-box distance falloff
pub const KIND_SOFT_BEAM: f32 = 12.0; // analytic feathered cone

/// One quad instance; 80 bytes, POD.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct Instance {
    /// x, y (top-left, px), w, h (px).
    pub pos_size: [f32; 4],
    /// Straight RGBA.
    pub color: [f32; 4],
    /// x: kind, y: corner radius, z: border/arc thickness, w: kind param.
    pub params: [f32; 4],
    /// Depends on the kind: atlas uv (x, y, w, h) of a glyph, points of lines,
    /// beams and triangles, inner rect of strokes and glows, second color of gradients.
    pub aux: [f32; 4],
    /// Pixel clip bounds (left, top, right, bottom), independent of shape geometry.
    pub clip: [f32; 4],
}

const _: () = assert!(std::mem::size_of::<Instance>() == 80);

/// Flat list of quads; the renderer draws them back-to-front.
#[derive(Default, Clone, Debug)]
pub struct DrawList {
    pub items: Vec<Instance>,
}

impl DrawList {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, item: Instance) {
        self.items.push(item);
    }

    /// Intersect the clipping bounds of instances emitted since `start`.
    /// Keeping the original geometry preserves radii, gradients and line caps.
    pub fn clip_since(&mut self, start: usize, rect: crate::Rect) {
        for item in &mut self.items[start..] {
            item.clip[0] = item.clip[0].max(rect.x);
            item.clip[1] = item.clip[1].max(rect.y);
            item.clip[2] = item.clip[2].min(rect.right());
            item.clip[3] = item.clip[3].min(rect.bottom());
        }
    }

    /// Translate newly emitted presentation geometry without rerasterizing glyphs.
    pub fn present_since(&mut self, start: usize, offset: [f32; 2], opacity: f32) {
        self.present_range(start..self.items.len(), offset, opacity);
    }
    /// Present a complete control group without affecting following layers.
    pub fn present_range(&mut self, range: std::ops::Range<usize>, offset: [f32; 2], opacity: f32) {
        if !offset.iter().all(|v| v.is_finite()) || !opacity.is_finite() {
            return;
        }
        let [dx, dy] = offset;
        let alpha = opacity.clamp(0.0, 1.0);
        for item in self.items.iter_mut().take(range.end).skip(range.start) {
            item.pos_size[0] += dx;
            item.pos_size[1] += dy;
            item.color[3] *= alpha;
            match item.params[0] {
                KIND_LINE | KIND_TRI | KIND_SOFT_BEAM => {
                    item.aux[0] += dx;
                    item.aux[1] += dy;
                    item.aux[2] += dx;
                    item.aux[3] += dy;
                    if item.params[0] == KIND_TRI {
                        item.params[2] += dx;
                        item.params[3] += dy;
                    }
                }
                KIND_GLOW | KIND_RRECT_STROKE => {
                    item.aux[0] += dx;
                    item.aux[1] += dy;
                }
                KIND_GRADIENT => item.aux[3] *= alpha,
                KIND_VFADE => item.params[3] *= alpha,
                _ => {}
            }
            for (i, delta) in [dx, dy, dx, dy].into_iter().enumerate() {
                if item.clip[i] != f32::MIN && item.clip[i] != f32::MAX {
                    item.clip[i] += delta;
                }
            }
        }
    }

    /// Scale newly emitted geometry around `origin`, without rasterizing text
    /// again: text that changes its font size per frame flickers.
    pub fn scale_since(&mut self, start: usize, origin: [f32; 2], factor: f32) {
        if !origin.iter().all(|v| v.is_finite()) || !factor.is_finite() || factor <= 0.0 {
            return;
        }
        let along = |axis: usize, v: f32| origin[axis] + (v - origin[axis]) * factor;
        for item in &mut self.items[start..] {
            for axis in 0..2 {
                item.pos_size[axis] = along(axis, item.pos_size[axis]);
                item.pos_size[axis + 2] *= factor;
            }
            match item.params[0] {
                KIND_LINE | KIND_TRI | KIND_SOFT_BEAM => {
                    for i in 0..4 {
                        item.aux[i] = along(i % 2, item.aux[i]);
                    }
                    if item.params[0] == KIND_TRI {
                        item.params[2] = along(0, item.params[2]);
                        item.params[3] = along(1, item.params[3]);
                    } else {
                        item.params[1] *= factor;
                    }
                }
                // Outer rectangle, radius and border or falloff width.
                KIND_GLOW | KIND_RRECT_STROKE => {
                    for axis in 0..2 {
                        item.aux[axis] = along(axis, item.aux[axis]);
                        item.aux[axis + 2] *= factor;
                    }
                    item.params[1] *= factor;
                    item.params[2] *= factor;
                }
                KIND_RRECT | KIND_GRADIENT => item.params[1] *= factor,
                KIND_ARC | KIND_STAR => item.params[2] *= factor,
                KIND_TEXT => {
                    item.params[1] *= factor;
                    item.params[2] *= factor;
                }
                _ => {}
            }
            for (i, bound) in item.clip.iter_mut().enumerate() {
                if *bound != f32::MIN && *bound != f32::MAX {
                    *bound = along(i % 2, *bound);
                }
            }
        }
    }

    /// Put copies in one color behind the newly emitted glyphs. The outline
    /// keeps text readable on any picture without shaping it again.
    pub fn outline_since(&mut self, start: usize, radius: f32, color: Color) {
        let color = color.resolved();
        let glyphs: Vec<Instance> = self.items[start..]
            .iter()
            .filter(|item| item.params[0] == KIND_TEXT)
            .copied()
            .collect();
        let r = radius * std::f32::consts::FRAC_1_SQRT_2;
        let copies = [(-r, -r), (r, -r), (-r, r), (r, r)]
            .into_iter()
            .flat_map(|(dx, dy)| {
                glyphs.iter().map(move |glyph| {
                    let mut copy = *glyph;
                    copy.pos_size[0] += dx;
                    copy.pos_size[1] += dy;
                    copy.color = color.0;
                    copy.color[3] *= glyph.color[3];
                    copy
                })
            });
        self.items.splice(start..start, copies);
    }

    /// Lean the letters of `range` to the right, as italics do: no embedded font
    /// has them. What stands on `baseline` keeps its place; every pixel above it
    /// moves by `slant`.
    pub fn slant_range(&mut self, range: std::ops::Range<usize>, baseline: f32, slant: f32) {
        for item in self.items.iter_mut().take(range.end).skip(range.start) {
            if item.params[0] == KIND_TEXT {
                let [_, y, _, h] = item.pos_size;
                item.params[1] = (baseline - y) * slant;
                item.params[2] = (baseline - y - h) * slant;
            }
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    /// Filled rounded rectangle.
    pub fn rrect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, color: Color) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            params: [KIND_RRECT, radius.max(0.0), 0.0, 0.0],
            aux: [0.0; 4],
        });
    }

    /// Border-only (stroked) rounded rectangle.
    #[allow(clippy::too_many_arguments)]
    pub fn rrect_stroke(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        border: f32,
        color: Color,
    ) {
        let color = color.resolved();
        // The stroke straddles the outline; its quad must also contain the
        // outer half and antialiasing fringe at every cardinal point.
        let pad = border.max(0.5) + 1.0;
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x - pad, y - pad, w + 2.0 * pad, h + 2.0 * pad],
            color: color.0,
            params: [KIND_RRECT_STROKE, radius.max(0.0), border.max(0.0), 0.0],
            aux: [x, y, w, h],
        });
    }

    /// Circle inscribed in the bounding box.
    pub fn circle(&mut self, x: f32, y: f32, d: f32, color: Color) {
        self.rrect(x, y, d, d, d / 2.0, color);
    }

    /// Circle outline (`d` = diameter, x/y = top-left).
    pub fn circle_stroke(&mut self, x: f32, y: f32, d: f32, border: f32, color: Color) {
        self.rrect_stroke(x, y, d, d, d / 2.0, border, color);
    }

    /// Continuous distance-field glow behind a rounded rectangle. The actual shape is
    /// intentionally not drawn, allowing callers to choose fill/stroke order.
    #[allow(clippy::too_many_arguments)]
    pub fn glow_rrect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Color,
        intensity: f32,
    ) {
        let color = color.resolved();
        let intensity = intensity.clamp(0.0, 1.0) * color.0[3];
        let unit = radius.max(h.min(w) * 0.08).max(2.0);
        let spread = unit * 1.5;
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x - spread, y - spread, w + spread * 2.0, h + spread * 2.0],
            color: color.with_alpha(intensity * 0.30).0,
            params: [KIND_GLOW, radius.max(0.0).min(w.min(h) * 0.5), spread, 0.0],
            aux: [x, y, w, h],
        });
    }

    /// Soft glow behind a circle (`d` = diameter, x/y = top-left).
    pub fn circle_glow(&mut self, x: f32, y: f32, d: f32, color: Color, intensity: f32) {
        self.glow_rrect(x, y, d, d, d / 2.0, color, intensity);
    }

    /// Rounded panel with a linear color gradient in one GPU instance.
    #[allow(clippy::too_many_arguments)]
    pub fn gradient(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        start: Color,
        end: Color,
        horizontal: bool,
    ) {
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: start.resolved().0,
            params: [KIND_GRADIENT, radius, f32::from(horizontal), 0.0],
            aux: end.resolved().0,
        });
    }

    /// Smooth elliptical light; zero alpha at its bounds, one GPU instance.
    pub fn soft_light(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.resolved().0,
            params: [KIND_SOFT_LIGHT, 0.0, 0.0, 0.0],
            aux: [0.0; 4],
        });
    }

    /// A bounded, feathered cone; all coordinates are physical pixels.
    pub fn soft_beam(&mut self, origin: [f32; 2], end: [f32; 2], end_width: f32, color: Color) {
        if !origin.iter().chain(end.iter()).all(|v| v.is_finite())
            || !end_width.is_finite()
            || end_width <= 0.0
            || (end[0] - origin[0]).hypot(end[1] - origin[1]) < 0.5
        {
            return;
        }
        let pad = end_width * 0.5 + 1.0;
        let x = origin[0].min(end[0]) - pad;
        let y = origin[1].min(end[1]) - pad;
        self.push(Instance {
            pos_size: [
                x,
                y,
                (end[0] - origin[0]).abs() + pad * 2.0,
                (end[1] - origin[1]).abs() + pad * 2.0,
            ],
            color: color.resolved().0,
            params: [KIND_SOFT_BEAM, end_width, 0.0, 0.0],
            aux: [origin[0], origin[1], end[0], end[1]],
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
        });
    }

    /// Concave star with a single antialiased outer boundary (no fan seams).
    #[allow(clippy::too_many_arguments)]
    pub fn star(
        &mut self,
        x: f32,
        y: f32,
        d: f32,
        points: u32,
        inner: f32,
        stroke: f32,
        color: Color,
    ) {
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, d, d],
            color: color.resolved().0,
            params: [
                KIND_STAR,
                inner.clamp(0.05, 0.9),
                stroke,
                points.clamp(4, 8) as f32,
            ],
            aux: [0.0, 1.0, 0.0, 0.0],
        });
    }

    /// A filled star around its center, turned by `turn` radians. `inner`: how
    /// far the corners between the rays reach, and `short`: how far every other
    /// ray does, both as a share of the radius.
    #[allow(clippy::too_many_arguments)]
    pub fn turned_star(
        &mut self,
        [x, y]: [f32; 2],
        radius: f32,
        points: u32,
        [inner, short]: [f32; 2],
        turn: f32,
        color: Color,
    ) {
        let d = 2.0 * radius;
        self.star(x - radius, y - radius, d, points, inner, 0.0, color);
        if let Some(star) = self.items.last_mut() {
            star.aux = [turn, short, 0.0, 0.0];
        }
    }

    /// Filled triangle through the three given points.
    pub fn tri(&mut self, p0: (f32, f32), p1: (f32, f32), p2: (f32, f32), color: Color) {
        let color = color.resolved();
        let min_x = p0.0.min(p1.0).min(p2.0).floor();
        let min_y = p0.1.min(p1.1).min(p2.1).floor();
        let max_x = p0.0.max(p1.0).max(p2.0).ceil();
        let max_y = p0.1.max(p1.1).max(p2.1).ceil();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [min_x, min_y, max_x - min_x, max_y - min_y],
            color: color.0,
            params: [KIND_TRI, 0.0, p2.0, p2.1],
            aux: [p0.0, p0.1, p1.0, p1.1],
        });
    }

    /// Filled ellipse inscribed in the bounding box.
    pub fn ellipse(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            params: [KIND_ELLIPSE, 0.0, 0.0, 0.0],
            aux: [0.0; 4],
        });
    }

    /// Progress ring: starts at 12 o'clock, `fraction` 0.0..=1.0 clockwise.
    #[allow(clippy::too_many_arguments)]
    pub fn ring_arc(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        thickness: f32,
        fraction: f32,
        color: Color,
    ) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            params: [KIND_ARC, 0.0, thickness.max(0.5), fraction.clamp(0.0, 1.0)],
            aux: [0.0; 4],
        });
    }

    /// Rect whose alpha fades from `color.a` (top) to `end_alpha` (bottom).
    pub fn vfade(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, end_alpha: f32) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            params: [KIND_VFADE, 0.0, 0.0, end_alpha.clamp(0.0, 1.0)],
            aux: [0.0; 4],
        });
    }

    /// Rect whose alpha fades from `color.a` (bottom) to `end_alpha` (top).
    pub fn vfade_up(&mut self, x: f32, y: f32, w: f32, h: f32, color: Color, end_alpha: f32) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            // params.y > 0.5 marks the flipped (bottom-to-top) direction.
            params: [KIND_VFADE, 1.0, 0.0, end_alpha.clamp(0.0, 1.0)],
            aux: [0.0; 4],
        });
    }

    /// Line segment from (x0,y0) to (x1,y1), round caps, straight alpha.
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thickness: f32, color: Color) {
        let color = color.resolved();
        let t = thickness.max(0.5);
        let pad = t * 0.5;
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [
                x0.min(x1) - pad,
                y0.min(y1) - pad,
                (x0 - x1).abs() + t,
                (y0 - y1).abs() + t,
            ],
            color: color.0,
            params: [KIND_LINE, t, 0.0, 0.0],
            aux: [x0, y0, x1, y1],
        });
    }

    /// Raw glyph quad (produced by the text renderer).
    pub fn glyph(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], color: Color) {
        let color = color.resolved();
        self.push(Instance {
            clip: [f32::MIN, f32::MIN, f32::MAX, f32::MAX],
            pos_size: [x, y, w, h],
            color: color.0,
            params: [KIND_TEXT, 0.0, 0.0, 0.0],
            aux: uv,
        });
    }
}

#[cfg(test)]
mod scale_tests {
    use super::*;

    #[test]
    fn letters_lean_on_their_baseline_and_keep_that_when_they_grow() {
        let mut list = DrawList::new();
        for _ in 0..2 {
            list.glyph(10.0, 20.0, 8.0, 12.0, [0.0; 4], Color::WHITE);
        }
        list.rrect(0.0, 0.0, 10.0, 10.0, 3.0, Color::WHITE);
        list.slant_range(1..3, 30.0, 0.2);
        assert_eq!(list.items[0].params, [KIND_TEXT, 0.0, 0.0, 0.0]);
        let leaning = list.items[1].params;
        assert!((leaning[1] - 2.0).abs() < 1e-6 && (leaning[2] + 0.4).abs() < 1e-6);
        assert_eq!(list.items[2].params[1], 3.0, "only letters lean");
        list.scale_since(1, [0.0, 0.0], 2.0);
        assert!((list.items[1].params[1] - 4.0).abs() < 1e-6);
        // The outline leans with them.
        list.items.truncate(2);
        list.outline_since(1, 2.0, Color::BLACK);
        assert!(list.items[1..]
            .iter()
            .all(|i| i.params[1] == list.items[1].params[1]));
    }

    #[test]
    fn scaling_moves_and_resizes_every_kind_of_shape_around_the_origin() {
        let color = Color::WHITE;
        let mut list = DrawList::new();
        list.rrect(0.0, 0.0, 1.0, 1.0, 0.0, color);
        let start = list.items.len();
        list.rrect(20.0, 30.0, 40.0, 10.0, 4.0, color);
        list.rrect_stroke(20.0, 30.0, 40.0, 10.0, 4.0, 2.0, color);
        list.line(10.0, 10.0, 30.0, 50.0, 4.0, color);
        list.tri((10.0, 10.0), (30.0, 10.0), (20.0, 40.0), color);
        list.glyph(12.0, 14.0, 8.0, 6.0, [0.1, 0.2, 0.3, 0.4], color);
        list.gradient(20.0, 30.0, 40.0, 10.0, 4.0, color, Color::BLACK, true);
        list.clip_since(start, crate::Rect::new(10.0, 10.0, 100.0, 100.0));
        let before = list.items.clone();
        list.scale_since(start, [10.0, 10.0], 0.5);
        assert_eq!(
            list.items[0].pos_size, before[0].pos_size,
            "older shapes stay"
        );
        assert_eq!(list.items[1].pos_size, [15.0, 20.0, 20.0, 5.0]);
        assert_eq!(list.items[1].params[1], 2.0);
        assert_eq!(list.items[2].aux, [15.0, 20.0, 20.0, 5.0]);
        assert_eq!(list.items[2].params[1..3], [2.0, 1.0]);
        assert_eq!(list.items[3].aux, [10.0, 10.0, 20.0, 30.0]);
        assert_eq!(list.items[3].params[1], 2.0);
        assert_eq!(list.items[4].params[2..], [15.0, 25.0]);
        assert_eq!(list.items[5].aux, before[5].aux, "the glyph stays the same");
        assert_eq!(list.items[5].pos_size, [11.0, 12.0, 4.0, 3.0]);
        assert_eq!(list.items[6].aux, before[6].aux, "so does the second color");
        assert_eq!(list.items[1].clip, [10.0, 10.0, 60.0, 60.0]);
        // An outline lies behind its text and leaves other shapes alone.
        let mut text = DrawList::new();
        text.rrect(0.0, 0.0, 9.0, 9.0, 0.0, color);
        text.glyph(12.0, 14.0, 8.0, 6.0, [0.1; 4], color.with_alpha(0.5));
        text.outline_since(0, 2.0, Color::BLACK);
        assert_eq!(text.items.len(), 6);
        assert_eq!(text.items[0].color, [0.0, 0.0, 0.0, 0.5]);
        assert!((text.items[3].pos_size[0] - 12.0 - 1.414).abs() < 0.01);
        assert_eq!(text.items[5].pos_size, [12.0, 14.0, 8.0, 6.0]);
        // Senseless factors change nothing.
        let scaled = list.items.clone();
        for factor in [0.0, -1.0, f32::NAN] {
            list.scale_since(start, [0.0, 0.0], factor);
        }
        assert_eq!(list.items[1].pos_size, scaled[1].pos_size);
    }
}

#[cfg(test)]
mod tests {
    use super::Color;

    #[test]
    fn lerp_stops_at_both_colors() {
        let (from, to) = (
            Color([0.0, 0.2, 1.0, 1.0], None),
            Color([1.0, 0.4, 0.0, 0.5], None),
        );
        let close = |color: Color, wanted: [f32; 4]| {
            color
                .0
                .iter()
                .zip(wanted)
                .all(|(a, b)| (a - b).abs() < 1e-6)
        };
        assert!(close(from.lerp(to, 0.5), [0.5, 0.3, 0.5, 0.75]));
        assert!(close(from.lerp(to, -2.0), from.0));
        assert!(close(from.lerp(to, 3.0), to.0));
    }
}
