//! Vector-drawn icons: each icon draws itself centered in a given rect with a
//! single color, using renderer primitives so it stays crisp at any size. No
//! external image assets.

use crate::draw::{Color, DrawList};

/// A rect (x, y, w, h) in px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }
    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }
    pub fn centerx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn centery(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn left(&self) -> f32 {
        self.x
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn top(&self) -> f32 {
        self.y
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
}

/// Microphone (capsule + cradle + stand).
fn mic(l: &mut DrawList, r: Rect, color: Color) {
    let cx = r.centerx();
    let cap_w = (r.w * 0.32).max(4.0);
    let cap_h = (r.h * 0.46).max(8.0);
    let cap_top = r.top() + r.h * 0.05;
    l.rrect(cx - cap_w / 2.0, cap_top, cap_w, cap_h, cap_w / 2.0, color);
    // Cradle arc: lower half of a ring around the capsule bottom.
    let cap_bottom = cap_top + cap_h;
    let cr_w = cap_w * 2.1;
    let cr_h = cap_w * 1.4;
    let lw = (cap_w / 5.0).max(2.0);
    // Approximate the pi..2pi arc with short segments.
    let seg = 16;
    let cr_cx = cx;
    let cr_cy = cap_bottom;
    let mut prev: Option<(f32, f32)> = None;
    for i in 0..=seg {
        let t = std::f32::consts::PI * i as f32 / seg as f32;
        let p = (
            cr_cx + (cr_w / 2.0) * t.cos(),
            cr_cy + (cr_h / 2.0) * t.sin(),
        );
        if let Some(q) = prev {
            l.line(q.0, q.1, p.0, p.1, lw, color);
        }
        prev = Some(p);
    }
    // Stem.
    l.line(cx, cr_cy, cx, r.bottom(), (r.w / 12.0).max(2.0), color);
}

/// A phone: the case around its screen, with a button below.
fn phone(l: &mut DrawList, r: Rect, color: Color) {
    let (w, h) = (r.w * 0.62, r.h * 0.96);
    let (x, y) = (r.centerx() - w / 2.0, r.centery() - h / 2.0);
    let line = (r.w * 0.09).max(1.5);
    let half = line / 2.0;
    let radius = r.w * 0.14;
    l.rrect_stroke(x + half, y + half, w - line, h - line, radius, line, color);
    // The lower end of the case is higher than the others.
    let foot = h * 0.24;
    let top = y + h - foot;
    l.rrect(x, top, w, foot - radius, 0.0, color);
    l.rrect(x, y + h - 2.0 * radius, w, 2.0 * radius, radius, color);
}

/// Eighth-note pair.
fn music_note(l: &mut DrawList, r: Rect, color: Color) {
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let (head_w, head_h) = (r.w * 0.32, r.h * 0.24);
    let stem = (r.w * 0.08).max(1.5);
    let beam = r.h * 0.14;
    for (x, y) in [(0.22, 0.82), (0.74, 0.72)] {
        let (cx, cy) = at(x, y);
        l.ellipse(cx - head_w / 2.0, cy - head_h / 2.0, head_w, head_h, color);
        let sx = cx + (head_w - stem) / 2.0;
        l.line(sx, cy, sx, cy - r.h * 0.62, stem, color);
    }
    // The beam joins both stem tops and leans up with the melody.
    let inset = (head_w - stem) / 2.0;
    let (x0, y0) = at(0.22, 0.20);
    let (x1, y1) = at(0.74, 0.10);
    l.line(
        x0 + inset,
        y0 + beam / 4.0,
        x1 + inset,
        y1 + beam / 4.0,
        beam,
        color,
    );
}

/// Two-person silhouette (heads + shoulders).
fn users(l: &mut DrawList, r: Rect, color: Color) {
    let u = r.w / 100.0;
    let hh = r.h / 100.0;
    let mut person = |cx: f32, head_r: f32, top: f32| {
        l.circle(cx - head_r, top, head_r * 2.0, color);
        l.ellipse(
            cx - head_r * 1.6,
            top + head_r * 2.0,
            head_r * 3.2,
            head_r * 2.0,
            color,
        );
    };
    person(r.centerx() - u * 16.0, u * 16.0, r.top() + hh * 18.0);
    person(r.centerx() + u * 20.0, u * 22.0, r.top() + hh * 4.0);
    l.ellipse(
        r.left() + u * 10.0,
        r.bottom() - hh * 34.0,
        r.w - u * 20.0,
        hh * 34.0,
        color,
    );
}

/// Magnifying glass.
fn search(l: &mut DrawList, r: Rect, color: Color) {
    let d = (r.w.min(r.h) * 0.62) as i32 as f32;
    let cx = r.centerx() - r.w * 0.14;
    let cy = r.centery() - r.h * 0.14;
    let lw = (r.w / 12.0).max(2.0);
    l.circle_stroke(cx - d / 2.0, cy - d / 2.0, d, lw, color);
    l.line(
        cx + d * 0.36,
        cy + d * 0.36,
        r.centerx() + r.w * 0.38,
        r.centery() + r.h * 0.38,
        (r.w / 8.0).max(2.0),
        color,
    );
}

/// Filled play triangle.
fn play(l: &mut DrawList, r: Rect, color: Color) {
    l.tri(
        (r.left() + r.w * 0.15, r.top()),
        (r.right(), r.centery()),
        (r.left() + r.w * 0.15, r.bottom()),
        color,
    );
}

/// Two pause bars.
fn pause(l: &mut DrawList, r: Rect, color: Color) {
    let bw = (r.w / 5.0).max(3.0);
    l.rrect(r.centerx() - r.w * 0.22, r.top(), bw, r.h, 0.0, color);
    l.rrect(r.centerx() + r.w * 0.02, r.top(), bw, r.h, 0.0, color);
}

/// Five-pointed star (`filled = false` strokes the outline).
fn star(l: &mut DrawList, r: Rect, color: Color, filled: bool) {
    let d = r.w.min(r.h);
    l.star(
        r.centerx() - d / 2.0,
        r.centery() - d / 2.0,
        d,
        5,
        0.45,
        if filled { 0.0 } else { (d * 0.065).max(1.0) },
        color,
    );
}

/// Three-pointed crown on a solid band.
fn crown(l: &mut DrawList, r: Rect, color: Color) {
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let base = 0.72;
    for (left, tip, right, top) in [
        (0.08, 0.10, 0.46, 0.26),
        (0.26, 0.50, 0.74, 0.12),
        (0.54, 0.90, 0.92, 0.26),
    ] {
        l.tri(at(left, base), at(right, base), at(tip, top), color);
    }
    let (x, y) = at(0.08, base - 0.02);
    l.rrect(x, y, r.w * 0.84, r.h * 0.16, r.h * 0.04, color);
    let d = r.w * 0.13;
    for (x, y) in [(0.10, 0.22), (0.50, 0.08), (0.90, 0.22)] {
        let (x, y) = at(x, y);
        l.circle(x - d / 2.0, y - d / 2.0, d, color);
    }
}

/// Heart: a square on its corner with a half circle on both upper sides
/// (`filled = false` strokes the outline).
fn heart(l: &mut DrawList, r: Rect, color: Color, filled: bool) {
    let k = r.w.min(r.h) * if filled { 0.41 } else { 0.38 };
    let (cx, cy) = (r.centerx(), r.centery() + k * 0.1);
    let radius = k * std::f32::consts::FRAC_1_SQRT_2;
    if filled {
        for side in [-1.0, 1.0] {
            let (x, y) = (cx + side * k / 2.0, cy - k / 2.0);
            l.circle(x - radius, y - radius, radius * 2.0, color);
        }
        l.tri((cx - k, cy), (cx, cy - k), (cx + k, cy), color);
        l.tri((cx - k, cy), (cx, cy + k), (cx + k, cy), color);
        // Hides the smoothed edges where the triangles meet.
        l.rrect(cx - k * 0.9, cy - k * 0.08, k * 1.8, k * 0.16, 0.0, color);
        return;
    }
    let width = (r.w * 0.09).max(1.0);
    for side in [-1.0, 1.0] {
        let point = |step: usize| {
            let angle = (step as f32 / 12.0 - 0.75) * std::f32::consts::PI;
            let (x, y) = (
                k / 2.0 + radius * angle.cos(),
                radius * angle.sin() - k / 2.0,
            );
            (cx + side * x, cy + y)
        };
        for step in 0..12 {
            let (a, b) = (point(step), point(step + 1));
            l.line(a.0, a.1, b.0, b.1, width, color);
        }
        l.line(cx + side * k, cy, cx, cy + k, width, color);
    }
}

/// Order of a list: lines that get shorter.
fn sort(l: &mut DrawList, r: Rect, color: Color) {
    let lw = (r.h * 0.12).max(1.0);
    for (i, share) in [0.9, 0.62, 0.34].into_iter().enumerate() {
        let y = r.y + r.h * (0.26 + 0.24 * i as f32) - lw / 2.0;
        l.rrect(r.x + r.w * 0.05, y, r.w * share, lw, lw / 2.0, color);
    }
}

/// Trophy cup.
fn trophy(l: &mut DrawList, r: Rect, color: Color) {
    let cx = r.centerx();
    let lw = (r.w * 0.065).max(1.0);
    let top = r.y + r.h * 0.12;
    let bowl_y = r.y + r.h * 0.32;
    let radius = r.w * 0.26;
    l.line(cx - radius, top, cx + radius, top, lw, color);
    for side in [-1.0, 1.0] {
        l.line(
            cx + side * radius,
            top,
            cx + side * radius,
            bowl_y,
            lw,
            color,
        );
        let hx = cx + side * radius;
        let mut prev = (hx, top + r.h * 0.05);
        for i in 1..=12 {
            let a = i as f32 / 12.0 * std::f32::consts::PI;
            let p = (
                hx + side * a.sin() * r.w * 0.16,
                top + r.h * 0.05 + (1.0 - a.cos()) * r.h * 0.16,
            );
            l.line(prev.0, prev.1, p.0, p.1, lw, color);
            prev = p;
        }
    }
    let mut prev = (cx + radius, bowl_y);
    for i in 1..=20 {
        let a = i as f32 / 20.0 * std::f32::consts::PI;
        let p = (cx + radius * a.cos(), bowl_y + radius * a.sin());
        l.line(prev.0, prev.1, p.0, p.1, lw, color);
        prev = p;
    }
    l.line(cx, bowl_y + radius, cx, r.y + r.h * 0.84, lw, color);
    l.line(
        cx - r.w * 0.2,
        r.y + r.h * 0.87,
        cx + r.w * 0.2,
        r.y + r.h * 0.87,
        lw * 1.3,
        color,
    );
}

/// Four-point glint, rendered as one seamless concave polygon.
fn sparkle(l: &mut DrawList, r: Rect, color: Color) {
    let d = r.w.min(r.h);
    l.star(
        r.centerx() - d / 2.0,
        r.centery() - d / 2.0,
        d,
        4,
        0.14,
        0.0,
        color,
    );
}

/// Checkmark.
fn check(l: &mut DrawList, r: Rect, color: Color) {
    let lw = (r.w / 10.0).max(3.0);
    l.line(
        r.left() + r.w * 0.12,
        r.centery() + r.h * 0.02,
        r.centerx() - r.w * 0.06,
        r.bottom() - r.h * 0.12,
        lw,
        color,
    );
    l.line(
        r.centerx() - r.w * 0.06,
        r.bottom() - r.h * 0.12,
        r.right() - r.w * 0.08,
        r.top() + r.h * 0.18,
        lw,
        color,
    );
}

/// An arc around a point, from one angle to another. Angles go clockwise from
/// the right. Returns its end.
fn arc(
    l: &mut DrawList,
    (cx, cy): (f32, f32),
    radius: f32,
    (from, to): (f32, f32),
    width: f32,
    color: Color,
) -> (f32, f32) {
    const PARTS: usize = 16;
    let point = |i: usize| {
        let angle = from + (to - from) * i as f32 / PARTS as f32;
        (cx + radius * angle.cos(), cy + radius * angle.sin())
    };
    for i in 0..PARTS {
        let (a, b) = (point(i), point(i + 1));
        l.line(a.0, a.1, b.0, b.1, width, color);
    }
    point(PARTS)
}

/// Undo: an arrow that turns back to the left. To the right it means "once more".
fn turning(l: &mut DrawList, r: Rect, color: Color, right: bool) {
    use std::f32::consts::PI;
    let side = if right { -1.0 } else { 1.0 };
    let angle = |angle: f32| if right { PI - angle } else { angle };
    let size = r.w.min(r.h);
    let lw = (size * 0.12).max(1.5);
    let (cx, cy) = (r.centerx() + side * size * 0.02, r.centery() + size * 0.08);
    let radius = size * 0.34;
    // Once around from below over the right, up to where the arrow comes out.
    let around = (angle(0.75 * PI), angle(-0.8 * PI));
    let (x, y) = arc(l, (cx, cy), radius, around, lw, color);
    let head = size * 0.24;
    l.tri(
        (x - side * 0.75 * head, y - 0.95 * head),
        (x - side * 0.55 * head, y + 0.9 * head),
        (x + side * 1.1 * head, y + 0.25 * head),
        color,
    );
}

/// Save: a disk with a cut corner, its shutter above and its hole below.
fn save(l: &mut DrawList, r: Rect, color: Color) {
    let size = r.w.min(r.h) * 0.84;
    let (x, y) = (r.centerx() - size / 2.0, r.centery() - size / 2.0);
    let lw = (size * 0.12).max(1.5);
    let (near, far, cut) = (lw / 2.0, size - lw / 2.0, size * 0.72);
    let outline = [
        (near, near),
        (cut, near),
        (far, size - cut),
        (far, far),
        (near, far),
    ];
    for (i, from) in outline.into_iter().enumerate() {
        let to = outline[(i + 1) % outline.len()];
        l.line(x + from.0, y + from.1, x + to.0, y + to.1, lw, color);
    }
    let (left, high) = (x + size * 0.26, y + size * 0.24);
    l.rrect(left, high, size * 0.36, size * 0.17, 0.0, color);
    let hole = size * 0.28;
    l.circle(x + (size - hole) / 2.0, y + size * 0.53, hole, color);
}

/// Camera: a body with a finder on top and a lens in it.
fn camera(l: &mut DrawList, r: Rect, color: Color) {
    let size = r.w.min(r.h);
    let lw = (size * 0.09).max(1.5);
    let (x, y) = (r.centerx() - size / 2.0, r.centery() - size / 2.0);
    l.rrect(
        x + size * 0.32,
        y + size * 0.13,
        size * 0.36,
        size * 0.18,
        size * 0.06,
        color,
    );
    let body = (size * 0.88, size * 0.6);
    let (left, top) = (x + size * 0.06, y + size * 0.25);
    l.rrect_stroke(left, top, body.0, body.1, size * 0.12, lw, color);
    let lens = size * 0.34;
    let (cx, cy) = (left + body.0 / 2.0, top + body.1 / 2.0);
    l.circle_stroke(cx - lens / 2.0, cy - lens / 2.0, lens, lw, color);
}

/// Something that is shown: an eye. With a stroke through it, it is hidden.
fn eye(l: &mut DrawList, r: Rect, color: Color, open: bool) {
    let size = r.w.min(r.h);
    let lw = (size * 0.09).max(1.3);
    let (cx, cy) = (r.centerx(), r.centery());
    const STEPS: usize = 12;
    for side in [-1.0, 1.0] {
        let point = |i: usize| {
            let x = i as f32 / STEPS as f32;
            let bend = (x * std::f32::consts::PI).sin() * 0.3 * size;
            (cx + (x - 0.5) * size, cy + side * bend)
        };
        for i in 0..STEPS {
            let (a, b) = (point(i), point(i + 1));
            l.line(a.0, a.1, b.0, b.1, lw, color);
        }
    }
    if open {
        let d = size * 0.3;
        l.circle(cx - d / 2.0, cy - d / 2.0, d, color);
    } else {
        let (x, y) = (size * 0.36, size * 0.42);
        l.line(cx - x, cy + y, cx + x, cy - y, lw * 1.2, color);
    }
}

/// Help: a question mark.
fn help(l: &mut DrawList, r: Rect, color: Color) {
    use std::f32::consts::PI;
    let size = r.w.min(r.h);
    let lw = (size * 0.13).max(1.5);
    let cx = r.centerx();
    let (radius, y) = (size * 0.23, r.y + (r.h - size) / 2.0);
    let top = y + size * 0.32;
    // Over the top and back to the middle.
    let end = arc(l, (cx, top), radius, (-1.05 * PI, 0.35 * PI), lw, color);
    let bend = (cx, y + size * 0.62);
    l.line(end.0, end.1, bend.0, bend.1, lw, color);
    l.line(bend.0, bend.1, cx, y + size * 0.68, lw, color);
    let dot = lw * 1.25;
    l.circle(cx - dot / 2.0, y + size * 0.8, dot, color);
}

/// X mark.
fn cross(l: &mut DrawList, r: Rect, color: Color) {
    let w = (r.w / 10.0).max(3.0);
    l.line(r.left(), r.top(), r.right(), r.bottom(), w, color);
    l.line(r.right(), r.top(), r.left(), r.bottom(), w, color);
}

/// The lines of a list, with a check mark, with a plus or alone.
fn playlist(l: &mut DrawList, r: Rect, color: Color, listed: Option<bool>) {
    let width = (r.w * 0.1).max(1.5);
    let mut path = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, y)| (r.x + r.w * x, r.y + r.h * y));
            l.line(a.0, a.1, b.0, b.1, width, color);
        }
    };
    path(&[(0.04, 0.18), (0.9, 0.18)]);
    let Some(listed) = listed else {
        path(&[(0.04, 0.48), (0.9, 0.48)]);
        path(&[(0.04, 0.78), (0.9, 0.78)]);
        return;
    };
    path(&[(0.04, 0.48), (0.42, 0.48)]);
    path(&[(0.04, 0.78), (0.42, 0.78)]);
    if listed {
        path(&[(0.52, 0.66), (0.68, 0.84), (0.98, 0.44)]);
    } else {
        path(&[(0.52, 0.66), (0.98, 0.66)]);
        path(&[(0.75, 0.43), (0.75, 0.89)]);
    }
}

/// Chevron arrow with a short tail pointing `direction`.
fn arrow(l: &mut DrawList, r: Rect, color: Color, direction: &str) {
    let (cx, cy) = r.center();
    let s = r.w.min(r.h) * 0.5;
    let lw = (r.w / 6.0).max(2.0);
    let hd = s * 0.55;
    match direction {
        "left" => {
            let tip = (cx - s, cy);
            l.line(cx + s, cy, tip.0 + hd, cy, lw, color);
            l.tri(tip, (tip.0 + hd, cy - hd), (tip.0 + hd, cy + hd), color);
        }
        "right" => {
            let tip = (cx + s, cy);
            l.line(cx - s, cy, tip.0 - hd, cy, lw, color);
            l.tri(tip, (tip.0 - hd, cy - hd), (tip.0 - hd, cy + hd), color);
        }
        "up" => {
            let tip = (cx, cy - s);
            l.line(cx, cy + s, cx, tip.1 + hd, lw, color);
            l.tri(tip, (cx - hd, tip.1 + hd), (cx + hd, tip.1 + hd), color);
        }
        _ => {
            let tip = (cx, cy + s);
            l.line(cx, cy - s, cx, tip.1 - hd, lw, color);
            l.tri(tip, (cx - hd, tip.1 - hd), (cx + hd, tip.1 - hd), color);
        }
    }
}

/// Vinyl record (cover placeholder for songs).
fn disc(l: &mut DrawList, r: Rect, color: Color) {
    let (cx, cy) = r.center();
    let rad = (r.w.min(r.h) / 2.0).floor();
    l.circle_stroke(cx - rad, cy - rad, rad * 2.0, (rad / 8.0).max(2.0), color);
    l.circle_stroke(
        cx - rad / 5.0,
        cy - rad / 5.0,
        rad * 0.4,
        (rad / 10.0).max(1.0),
        color,
    );
}

/// Something that cannot be chosen now.
fn lock(l: &mut DrawList, r: Rect, color: Color) {
    let (cx, d) = (r.centerx(), r.w.min(r.h));
    let (w, top) = (d * 0.72, r.top() + d * 0.44);
    l.rrect(cx - w / 2.0, top, w, d * 0.5, d * 0.1, color);
    let (radius, width) = (d * 0.2, (d * 0.1).max(1.0));
    let ring = r.top() + d * 0.28;
    let half = std::f32::consts::PI;
    arc(l, (cx, ring), radius, (half, 2.0 * half), width, color);
    for side in [-radius, radius] {
        l.line(cx + side, ring, cx + side, top, width, color);
    }
}

/// Random song draw, readable without a keyboard shortcut or text label.
fn dice(l: &mut DrawList, r: Rect, color: Color) {
    let d = r.w.min(r.h) * 0.85;
    let x = r.centerx() - d / 2.0;
    let y = r.centery() - d / 2.0;
    l.rrect_stroke(x, y, d, d, d * 0.18, (d * 0.075).max(1.0), color);
    for (px, py) in [
        (0.27, 0.27),
        (0.73, 0.27),
        (0.5, 0.5),
        (0.27, 0.73),
        (0.73, 0.73),
    ] {
        l.circle(x + d * (px - 0.065), y + d * (py - 0.065), d * 0.13, color);
    }
}

/// Equalizer-style bars (deterministic pseudo-random heights).
fn waveform(l: &mut DrawList, r: Rect, color: Color, n: usize) {
    let n = n.max(1);
    let bw = (r.w / (n as f32 * 2.0)).max(3.0);
    let gap = if n > 1 {
        (r.w - bw * n as f32) / (n as f32 - 1.0)
    } else {
        0.0
    };
    // LCG seeded from the rect position, so the same rect always draws the
    // same bars.
    let mut state = (r.x as i64)
        .wrapping_mul(7919)
        .wrapping_add((r.y as i64).wrapping_mul(104729));
    for i in 0..n {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        let u = ((state >> 33) as u32) as f32 / u32::MAX as f32;
        let hgt = r.h * (0.35 + 0.65 * u);
        let x = r.left() + i as f32 * (bw + gap);
        l.rrect(x, r.centery() - hgt / 2.0, bw, hgt, bw / 2.0, color);
    }
}

/// Settings gear (teeth + ring, flat vector style).
fn gear(l: &mut DrawList, r: Rect, color: Color) {
    let (cx, cy) = r.center();
    let rad = r.w.min(r.h) / 2.0;
    let teeth = 8;
    let sw = (rad * 0.26).max(2.0);
    for i in 0..teeth {
        let ang = std::f32::consts::TAU * i as f32 / teeth as f32;
        let x1 = cx + ang.cos() * rad * 0.66;
        let y1 = cy + ang.sin() * rad * 0.66;
        let x2 = cx + ang.cos() * rad;
        let y2 = cy + ang.sin() * rad;
        l.line(x1, y1, x2, y2, sw, color);
    }
    l.circle_stroke(
        cx - rad * 0.62,
        cy - rad * 0.62,
        rad * 1.24,
        (rad * 0.20).max(2.0),
        color,
    );
    l.circle_stroke(
        cx - rad * 0.22,
        cy - rad * 0.22,
        rad * 0.44,
        (rad * 0.10).max(2.0),
        color,
    );
}

/// Compact, colored flags used by the language setting. These are vector
/// shapes rather than font glyphs so their appearance is platform-independent.
fn flag_disc(list: &mut DrawList, cx: f32, cy: f32, radius: f32, color: Color) {
    list.circle(cx - radius, cy - radius, radius * 2., color);
}

fn language_flag(l: &mut DrawList, r: Rect, code: &str) {
    let w = r.w * 0.92;
    let h = (w * 0.62).min(r.h * 0.72);
    let x = r.centerx() - w / 2.0;
    let y = r.centery() - h / 2.0;
    let start = l.items.len();
    let white = Color::rgb8(255, 255, 255);

    match code {
        "ja" | "bn" => {
            l.rrect(
                x,
                y,
                w,
                h,
                0.,
                if code == "ja" {
                    white
                } else {
                    Color::rgb8(0, 106, 78)
                },
            );
            flag_disc(
                l,
                x + w * 0.5,
                y + h * 0.5,
                h * 0.29,
                Color::rgb8(206, 17, 38),
            );
        }
        "id" | "ru" => {
            let colors = if code == "id" {
                vec![Color::rgb8(206, 17, 38), white]
            } else {
                vec![white, Color::rgb8(0, 57, 166), Color::rgb8(213, 43, 30)]
            };
            for (i, color) in colors.iter().enumerate() {
                l.rrect(
                    x,
                    y + h * i as f32 / colors.len() as f32,
                    w,
                    h / colors.len() as f32,
                    0.,
                    *color,
                );
            }
        }
        "pcm" | "ha" => {
            l.rrect(x, y, w, h, 0., Color::rgb8(0, 135, 81));
            l.rrect(x + w / 3., y, w / 3., h, 0., white);
        }
        "hi" | "mr" | "te" | "ta" => {
            for (i, color) in [Color::rgb8(255, 153, 51), white, Color::rgb8(19, 136, 8)]
                .iter()
                .enumerate()
            {
                l.rrect(x, y + h * i as f32 / 3., w, h / 3., 0., *color);
            }
            let blue = Color::rgb8(0, 0, 128);
            flag_disc(l, x + w / 2., y + h / 2., h * 0.13, blue);
            flag_disc(l, x + w / 2., y + h / 2., h * 0.085, white);
        }
        "zh-Hans" | "vi" | "tr" => {
            let red = Color::rgb8(218, 37, 29);
            l.rrect(x, y, w, h, 0., red);
            if code == "tr" {
                flag_disc(l, x + w * 0.42, y + h / 2., h * 0.28, white);
                flag_disc(l, x + w * 0.48, y + h * 0.46, h * 0.23, red);
                star(
                    l,
                    Rect::new(x + w * 0.57, y + h * 0.34, h * 0.3, h * 0.3),
                    white,
                    true,
                );
            } else {
                let (sx, sy, size) = if code == "vi" {
                    (x + w * 0.5, y + h * 0.5, h * 0.65)
                } else {
                    (x + w * 0.22, y + h * 0.3, h * 0.36)
                };
                star(
                    l,
                    Rect::new(sx - size / 2., sy - size / 2., size, size),
                    Color::rgb8(255, 222, 0),
                    true,
                );
                if code == "zh-Hans" {
                    for (dx, dy) in [(0.37, 0.13), (0.44, 0.28), (0.44, 0.46), (0.36, 0.6)] {
                        star(
                            l,
                            Rect::new(
                                x + w * dx - h * 0.06,
                                y + h * dy - h * 0.06,
                                h * 0.12,
                                h * 0.12,
                            ),
                            Color::rgb8(255, 222, 0),
                            true,
                        );
                    }
                }
            }
        }
        "pt-BR" => {
            l.rrect(x, y, w, h, 0., Color::rgb8(0, 156, 59));
            let gold = Color::rgb8(255, 223, 0);
            l.tri(
                (x + w * 0.1, y + h * 0.5),
                (x + w * 0.5, y + h * 0.08),
                (x + w * 0.9, y + h * 0.5),
                gold,
            );
            l.tri(
                (x + w * 0.1, y + h * 0.5),
                (x + w * 0.9, y + h * 0.5),
                (x + w * 0.5, y + h * 0.92),
                gold,
            );
            flag_disc(
                l,
                x + w * 0.5,
                y + h * 0.5,
                h * 0.24,
                Color::rgb8(0, 39, 118),
            );
        }
        "tl" => {
            l.rrect(x, y, w, h / 2., 0., Color::rgb8(0, 56, 168));
            l.rrect(x, y + h / 2., w, h / 2., 0., Color::rgb8(206, 17, 38));
            l.tri((x, y), (x + w * 0.45, y + h / 2.), (x, y + h), white);
            flag_disc(
                l,
                x + w * 0.16,
                y + h / 2.,
                h * 0.1,
                Color::rgb8(252, 209, 22),
            );
        }
        "sw" => {
            l.rrect(x, y, w, h, 0., Color::rgb8(0, 163, 221));
            l.tri((x, y), (x + w, y), (x, y + h), Color::rgb8(30, 181, 58));
            l.line(x, y + h, x + w, y, h * 0.4, Color::rgb8(252, 209, 22));
            l.line(x, y + h, x + w, y, h * 0.27, Color::rgb8(0, 0, 0));
        }
        "de" => {
            l.rrect(x, y, w, h / 3.0, 0.0, Color::rgb8(20, 20, 20));
            l.rrect(x, y + h / 3.0, w, h / 3.0, 0.0, Color::rgb8(221, 0, 0));
            l.rrect(
                x,
                y + h * 2.0 / 3.0,
                w,
                h / 3.0,
                0.0,
                Color::rgb8(255, 206, 0),
            );
        }
        "es" => {
            let red = Color::rgb8(198, 11, 30);
            l.rrect(x, y, w, h / 4.0, 0.0, red);
            l.rrect(x, y + h / 4.0, w, h / 2.0, 0.0, Color::rgb8(255, 196, 0));
            l.rrect(x, y + h * 3.0 / 4.0, w, h / 4.0, 0.0, red);
        }
        "fr" => {
            l.rrect(x, y, w / 3.0, h, 0.0, Color::rgb8(0, 35, 149));
            l.rrect(x + w / 3.0, y, w / 3.0, h, 0.0, white);
            l.rrect(
                x + w * 2.0 / 3.0,
                y,
                w / 3.0,
                h,
                0.0,
                Color::rgb8(237, 41, 57),
            );
        }
        "it" => {
            l.rrect(x, y, w / 3.0, h, 0.0, Color::rgb8(0, 146, 70));
            l.rrect(x + w / 3.0, y, w / 3.0, h, 0.0, white);
            l.rrect(
                x + w * 2.0 / 3.0,
                y,
                w / 3.0,
                h,
                0.0,
                Color::rgb8(206, 43, 55),
            );
        }
        _ => {
            let blue = Color::rgb8(1, 33, 105);
            let red = Color::rgb8(200, 16, 46);
            l.rrect(x, y, w, h, 0.0, blue);
            l.line(x, y, x + w, y + h, h * 0.25, white);
            l.line(x + w, y, x, y + h, h * 0.25, white);
            l.line(x, y, x + w, y + h, h * 0.10, red);
            l.line(x + w, y, x, y + h, h * 0.10, red);
            l.rrect(x + w * 0.38, y, w * 0.24, h, 0.0, white);
            l.rrect(x, y + h * 0.34, w, h * 0.32, 0.0, white);
            l.rrect(x + w * 0.43, y, w * 0.14, h, 0.0, red);
            l.rrect(x, y + h * 0.40, w, h * 0.20, 0.0, red);
        }
    }
    l.clip_since(start, Rect::new(x, y, w, h));
    l.rrect_stroke(
        x,
        y,
        w,
        h,
        1.5,
        (r.w * 0.035).max(0.75),
        Color::rgba8(12, 18, 28, 120),
    );
}

/// Game controller: a body with two grips, a cross and two buttons.
fn gamepad(l: &mut DrawList, r: Rect, color: Color) {
    let at = |x: f32, y: f32| (r.x + r.w * x, r.y + r.h * y);
    let width = (r.w * 0.075).max(1.0);
    let body = [
        (0.24, 0.27),
        (0.76, 0.27),
        (0.88, 0.36),
        (0.97, 0.7),
        (0.92, 0.8),
        (0.82, 0.79),
        (0.68, 0.62),
        (0.32, 0.62),
        (0.18, 0.79),
        (0.08, 0.8),
        (0.03, 0.7),
        (0.12, 0.36),
        (0.24, 0.27),
    ];
    let cross = [[(0.23, 0.45), (0.41, 0.45)], [(0.32, 0.36), (0.32, 0.54)]];
    let paths = std::iter::once(&body[..]).chain(cross.iter().map(|line| &line[..]));
    for pair in paths.flat_map(|path| path.windows(2)) {
        let (a, b) = (at(pair[0].0, pair[0].1), at(pair[1].0, pair[1].1));
        l.line(a.0, a.1, b.0, b.1, width, color);
    }
    let d = r.w * 0.11;
    for (x, y) in [(0.62, 0.5), (0.73, 0.4)] {
        let (x, y) = at(x, y);
        l.circle(x - d / 2.0, y - d / 2.0, d, color);
    }
}

/// Draw a named icon centered in `rect`.
pub fn draw_icon(l: &mut DrawList, name: &str, rect: Rect, color: Color) {
    match name {
        "mic" => mic(l, rect, color),
        "phone" => phone(l, rect, color),
        "music_note" => music_note(l, rect, color),
        "users" => users(l, rect, color),
        "search" => search(l, rect, color),
        "play" => play(l, rect, color),
        "pause" => pause(l, rect, color),
        "star" => star(l, rect, color, true),
        "star_outline" => star(l, rect, color, false),
        "heart" => heart(l, rect, color, true),
        "heart_outline" => heart(l, rect, color, false),
        "sort" => sort(l, rect, color),
        "trophy" => trophy(l, rect, color),
        "crown" => crown(l, rect, color),
        "sparkle" => sparkle(l, rect, color),
        "check" => check(l, rect, color),
        "cross" => cross(l, rect, color),
        "arrow_left" => arrow(l, rect, color, "left"),
        "arrow_right" => arrow(l, rect, color, "right"),
        "arrow_up" => arrow(l, rect, color, "up"),
        "arrow_down" => arrow(l, rect, color, "down"),
        "disc" => disc(l, rect, color),
        "playlist" => playlist(l, rect, color, None),
        "playlist_add" => playlist(l, rect, color, Some(false)),
        "playlist_check" => playlist(l, rect, color, Some(true)),
        "dice" => dice(l, rect, color),
        "lock" => lock(l, rect, color),
        "waveform" => waveform(l, rect, color, 5),
        "gear" => gear(l, rect, color),
        "undo" => turning(l, rect, color, false),
        "reload" => turning(l, rect, color, true),
        "save" => save(l, rect, color),
        "help" => help(l, rect, color),
        "camera" => camera(l, rect, color),
        "eye" => eye(l, rect, color, true),
        "eye_off" => eye(l, rect, color, false),
        "gamepad" => gamepad(l, rect, color),
        name if name.starts_with("flag_") => language_flag(l, rect, &name[5..]),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    #[test]
    fn music_note_fills_its_rect() {
        let rect = Rect::new(10.0, 20.0, 40.0, 40.0);
        let mut list = DrawList::new();
        draw_icon(&mut list, "music_note", rect, Color::WHITE);
        let edges = |axis: usize| {
            let low = list.items.iter().map(|i| i.pos_size[axis]);
            let high = list
                .items
                .iter()
                .map(|i| i.pos_size[axis] + i.pos_size[axis + 2]);
            (
                low.fold(f32::INFINITY, f32::min),
                high.fold(0.0_f32, f32::max),
            )
        };
        for (axis, start) in [(0, rect.x), (1, rect.y)] {
            let (low, high) = edges(axis);
            assert!(low >= start && high <= start + 40.0, "leaves its rect");
            assert!(high - low > 0.75 * 40.0, "collapsed to {}", high - low);
        }
    }

    #[test]
    fn every_named_icon_emits_geometry() {
        let names = [
            "dice",
            "lock",
            "mic",
            "phone",
            "music_note",
            "users",
            "search",
            "play",
            "pause",
            "star",
            "star_outline",
            "heart",
            "heart_outline",
            "sort",
            "trophy",
            "check",
            "cross",
            "arrow_left",
            "arrow_right",
            "arrow_up",
            "arrow_down",
            "disc",
            "playlist",
            "playlist_add",
            "playlist_check",
            "waveform",
            "gear",
            "undo",
            "reload",
            "save",
            "help",
            "camera",
            "eye",
            "eye_off",
            "gamepad",
            "flag_en",
            "flag_de",
            "flag_es",
            "flag_fr",
            "flag_it",
        ];
        for name in names {
            let mut list = DrawList::new();
            draw_icon(
                &mut list,
                name,
                Rect::new(0.0, 0.0, 48.0, 48.0),
                Color::WHITE,
            );
            assert!(!list.items.is_empty(), "icon {name} emitted no geometry");
        }
        // Unknown names draw nothing.
        let mut list = DrawList::new();
        draw_icon(
            &mut list,
            "nope",
            Rect::new(0.0, 0.0, 48.0, 48.0),
            Color::WHITE,
        );
        assert!(list.items.is_empty());
    }

    #[test]
    fn waveform_is_deterministic_per_rect() {
        let mut a = DrawList::new();
        let mut b = DrawList::new();
        waveform(&mut a, Rect::new(10.0, 20.0, 40.0, 40.0), Color::WHITE, 5);
        waveform(&mut b, Rect::new(10.0, 20.0, 40.0, 40.0), Color::WHITE, 5);
        assert_eq!(a.items.len(), b.items.len());
        for (ia, ib) in a.items.iter().zip(b.items.iter()) {
            assert_eq!(ia.pos_size, ib.pos_size);
        }
    }
}
