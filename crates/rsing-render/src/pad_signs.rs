//! The signs on the buttons of a game controller, drawn as part of a text.
//!
//! A sign is a character of the private area of Unicode, so every place that
//! measures, shortens or wraps a text can hold one. [`crate::TextRenderer`]
//! leaves the room for it and draws it in the color of the text. All signs are
//! own drawings from lines and circles: no logos and no pictures.

use crate::draw::{Color, DrawList};
use crate::Rect;

/// What a hint can name. Buttons are named by their place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PadSign {
    /// The whole cross, or the left stick.
    Cross,
    Vertical,
    Horizontal,
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftTrigger,
    RightTrigger,
    Start,
    View,
    /// Pressing a stick.
    Stick,
    LeftStick,
    RightStick,
}

/// Whose signs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PadStyle {
    Xbox,
    PlayStation,
    /// Only the places of the buttons, for a controller with unknown signs.
    #[default]
    Plain,
}

/// As wide as high in the embedded font, and as many bytes as a sign.
pub(crate) const FILLER: char = '\u{4e00}';

const FIRST: u32 = 0xe100;
const PER_STYLE: u32 = 32;
/// The second half of a wide sign. It draws nothing itself.
const WIDE: char = '\u{e1ff}';

pub(crate) fn is_sign(ch: char) -> bool {
    ch == WIDE || (FIRST..FIRST + 3 * PER_STYLE).contains(&(ch as u32))
}

impl PadSign {
    pub const ALL: [Self; 16] = [
        Self::Cross,
        Self::Vertical,
        Self::Horizontal,
        Self::South,
        Self::East,
        Self::West,
        Self::North,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftTrigger,
        Self::RightTrigger,
        Self::Start,
        Self::View,
        Self::Stick,
        Self::LeftStick,
        Self::RightStick,
    ];

    fn wide(self, style: PadStyle) -> bool {
        matches!(
            self,
            Self::LeftShoulder | Self::RightShoulder | Self::LeftTrigger | Self::RightTrigger
        ) || (style == PadStyle::PlayStation && matches!(self, Self::View | Self::Start))
    }

    /// The sign as a piece of text.
    pub fn text(self, style: PadStyle) -> String {
        let code = FIRST + style as u32 * PER_STYLE + self as u32;
        let sign = char::from_u32(code).expect("private character");
        let mut text = String::from(sign);
        if self.wide(style) {
            text.push(WIDE);
        }
        text
    }
}

fn named(code: usize) -> Option<(PadStyle, PadSign)> {
    let place = u32::try_from(code).ok()?.checked_sub(FIRST)?;
    let style = match place / PER_STYLE {
        0 => PadStyle::Xbox,
        1 => PadStyle::PlayStation,
        2 => PadStyle::Plain,
        _ => return None,
    };
    let sign = PadSign::ALL.get((place % PER_STYLE) as usize)?;
    Some((style, *sign))
}

/// Draw the sign with this character code. `at` is the left end of its base line.
pub(crate) fn draw(list: &mut DrawList, code: usize, at: [f32; 2], size: f32, color: Color) {
    let Some((style, sign)) = named(code) else {
        return;
    };
    let width = if sign.wide(style) { 2.0 * size } else { size };
    let (w, h) = (width * 0.96, size * 0.96);
    // The middle of the capital letters.
    let cy = at[1] - size * 0.35;
    let r = Rect::new(at[0] + (width - w) / 2.0, cy - h / 2.0, w, h);
    draw_in(list, style, sign, r, color);
}

struct Pen<'a> {
    list: &'a mut DrawList,
    color: Color,
    thickness: f32,
}

impl Pen<'_> {
    /// Lines through points from 0 to 1 inside `r`.
    fn path(&mut self, r: Rect, points: &[(f32, f32)]) {
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]].map(|(x, y)| (r.x + r.w * x, r.y + r.h * y));
            self.list
                .line(a.0, a.1, b.0, b.1, self.thickness, self.color);
        }
    }

    /// The letters and digits that stand on buttons.
    fn letter(&mut self, letter: char, r: Rect) {
        let paths: &[&[(f32, f32)]] = match letter {
            'A' => &[
                &[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)],
                &[(0.2, 0.65), (0.8, 0.65)],
            ],
            'B' => &[
                &[
                    (0.0, 1.0),
                    (0.0, 0.0),
                    (0.65, 0.0),
                    (0.9, 0.15),
                    (0.9, 0.35),
                    (0.65, 0.48),
                    (0.0, 0.48),
                ],
                &[
                    (0.65, 0.48),
                    (1.0, 0.62),
                    (1.0, 0.85),
                    (0.7, 1.0),
                    (0.0, 1.0),
                ],
            ],
            'X' => &[&[(0.0, 0.0), (1.0, 1.0)], &[(1.0, 0.0), (0.0, 1.0)]],
            'Y' => &[
                &[(0.0, 0.0), (0.5, 0.5), (1.0, 0.0)],
                &[(0.5, 0.5), (0.5, 1.0)],
            ],
            'L' => &[&[(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]],
            'R' => &[
                &[
                    (0.0, 1.0),
                    (0.0, 0.0),
                    (0.7, 0.0),
                    (1.0, 0.15),
                    (1.0, 0.4),
                    (0.7, 0.55),
                    (0.0, 0.55),
                ],
                &[(0.5, 0.55), (1.0, 1.0)],
            ],
            'T' => &[&[(0.0, 0.0), (1.0, 0.0)], &[(0.5, 0.0), (0.5, 1.0)]],
            '1' => &[&[(0.2, 0.2), (0.6, 0.0), (0.6, 1.0)]],
            '2' => &[&[
                (0.0, 0.2),
                (0.3, 0.0),
                (0.7, 0.0),
                (1.0, 0.2),
                (1.0, 0.4),
                (0.0, 1.0),
                (1.0, 1.0),
            ]],
            _ => &[],
        };
        for path in paths {
            self.path(r, path);
        }
    }
}

/// The part of `r` between these shares of its width and height.
fn part(r: Rect, x: (f32, f32), y: (f32, f32)) -> Rect {
    Rect::new(
        r.x + r.w * x.0,
        r.y + r.h * y.0,
        r.w * (x.1 - x.0),
        r.h * (y.1 - y.0),
    )
}

fn draw_in(list: &mut DrawList, style: PadStyle, sign: PadSign, r: Rect, color: Color) {
    let thickness = (r.h * 0.085).max(1.0);
    let mut pen = Pen {
        list,
        color,
        thickness,
    };
    match sign {
        PadSign::Cross | PadSign::Vertical | PadSign::Horizontal => {
            cross(&mut pen, r, sign);
        }
        PadSign::South | PadSign::East | PadSign::West | PadSign::North => {
            if style == PadStyle::Plain {
                return places(&mut pen, r, sign);
            }
            pen.list.circle_stroke(r.x, r.y, r.h, thickness, color);
            let inside = part(r, (0.32, 0.68), (0.29, 0.71));
            if style == PadStyle::Xbox {
                let letter = match sign {
                    PadSign::South => 'A',
                    PadSign::East => 'B',
                    PadSign::West => 'X',
                    _ => 'Y',
                };
                return pen.letter(letter, inside);
            }
            match sign {
                PadSign::South => pen.letter('X', part(r, (0.31, 0.69), (0.31, 0.69))),
                PadSign::East => {
                    let r = part(r, (0.27, 0.73), (0.27, 0.73));
                    pen.list.circle_stroke(r.x, r.y, r.h, thickness, color);
                }
                PadSign::West => pen.path(
                    part(r, (0.31, 0.69), (0.31, 0.69)),
                    &[(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)],
                ),
                _ => pen.path(
                    part(r, (0.27, 0.73), (0.25, 0.64)),
                    &[(0.5, 0.0), (1.0, 1.0), (0.0, 1.0), (0.5, 0.0)],
                ),
            }
        }
        PadSign::LeftShoulder
        | PadSign::RightShoulder
        | PadSign::LeftTrigger
        | PadSign::RightTrigger => {
            let trigger = matches!(sign, PadSign::LeftTrigger | PadSign::RightTrigger);
            let left = matches!(sign, PadSign::LeftShoulder | PadSign::LeftTrigger);
            // PlayStation and all others count, Xbox says bumper and trigger.
            let kind = match (style, trigger) {
                (PadStyle::Xbox, false) => 'B',
                (PadStyle::Xbox, true) => 'T',
                (_, false) => '1',
                (_, true) => '2',
            };
            let body = part(r, (0.05, 0.95), (0.08, 0.92));
            let round = body.h * if trigger { 0.42 } else { 0.24 };
            pen.list
                .rrect_stroke(body.x, body.y, body.w, body.h, round, thickness, color);
            let side = if left { 'L' } else { 'R' };
            pen.letter(side, part(body, (0.24, 0.42), (0.27, 0.73)));
            pen.letter(kind, part(body, (0.56, 0.75), (0.27, 0.73)));
        }
        PadSign::View | PadSign::Start if style == PadStyle::PlayStation => {
            touchpad(&mut pen, r, sign);
        }
        PadSign::Start => {
            for y in [0.28, 0.5, 0.72] {
                pen.path(r, &[(0.18, y), (0.82, y)]);
            }
        }
        PadSign::View => {
            let back = part(r, (0.12, 0.66), (0.16, 0.62));
            let front = part(r, (0.36, 0.9), (0.4, 0.86));
            let around = [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0), (0.0, 0.0)];
            pen.path(front, &around);
            pen.path(
                back,
                &[(0.35, 1.0), (0.0, 1.0), (0.0, 0.0), (1.0, 0.0), (1.0, 0.4)],
            );
        }
        PadSign::LeftStick | PadSign::RightStick => {
            pen.list.circle_stroke(r.x, r.y, r.h, thickness, color);
            let side = if sign == PadSign::LeftStick { 'L' } else { 'R' };
            pen.letter(side, part(r, (0.34, 0.66), (0.27, 0.73)));
        }
        PadSign::Stick => {
            pen.list.circle_stroke(r.x, r.y, r.h, thickness, color);
            let head = part(r, (0.28, 0.72), (0.28, 0.72));
            pen.list.circle(head.x, head.y, head.h, color);
        }
    }
}

/// Share/Create is left of the touchpad, Options is on its right. Show their
/// positions even on controllers whose buttons have words instead of symbols.
fn touchpad(pen: &mut Pen, r: Rect, sign: PadSign) {
    let pad = part(r, (0.265, 0.735), (0.12, 0.70));
    let stroke = (r.h * 0.07).max(1.0);
    if sign == PadSign::Start {
        // The three horizontal bars printed above Options.
        for y in [0.08, 0.5, 0.92] {
            pen.path(pad, &[(0.10, y), (0.90, y)]);
        }
    } else {
        pen.list
            .rrect_stroke(pad.x, pad.y, pad.w, pad.h, r.h * 0.1, stroke, pen.color);
    }
    // The small speaker below the pad.
    let dot = r.h * 0.085;
    for x in [0.42, 0.5, 0.58] {
        pen.list
            .circle(r.x + r.w * x - dot / 2.0, r.y + r.h * 0.83, dot, pen.color);
    }
    for (button, x) in [
        (PadSign::View, (0.04, 0.18)),
        (PadSign::Start, (0.82, 0.96)),
    ] {
        let b = part(r, x, (0.15, 0.66));
        if button == sign {
            pen.list.rrect(b.x, b.y, b.w, b.h, b.w / 2.0, pen.color);
        } else {
            pen.list
                .rrect_stroke(b.x, b.y, b.w, b.h, b.w / 2.0, stroke, pen.color);
        }
    }
}

/// The cross. The arms that are meant are filled.
fn cross(pen: &mut Pen, r: Rect, sign: PadSign) {
    let (a, b) = (0.34, 0.66);
    let (near, far) = (0.06, 0.94);
    let outline = [
        (a, near),
        (b, near),
        (b, a),
        (far, a),
        (far, b),
        (b, b),
        (b, far),
        (a, far),
        (a, b),
        (near, b),
        (near, a),
        (a, a),
        (a, near),
    ];
    pen.path(r, &outline);
    let mut fill = |x, y| {
        let arm = part(r, x, y);
        pen.list.rrect(arm.x, arm.y, arm.w, arm.h, 0.0, pen.color);
    };
    if sign != PadSign::Horizontal {
        fill((a, b), (near, a));
        fill((a, b), (b, far));
    }
    if sign != PadSign::Vertical {
        fill((near, a), (a, b));
        fill((b, far), (a, b));
    }
}

/// Four buttons as they lie; the one that is meant is filled.
fn places(pen: &mut Pen, r: Rect, sign: PadSign) {
    let d = r.h * 0.34;
    let thickness = (pen.thickness * 0.8).max(1.0);
    for (place, x, y) in [
        (PadSign::North, 0.5, 0.17),
        (PadSign::West, 0.17, 0.5),
        (PadSign::East, 0.83, 0.5),
        (PadSign::South, 0.5, 0.83),
    ] {
        let (x, y) = (r.x + r.w * x - d / 2.0, r.y + r.h * y - d / 2.0);
        if place == sign {
            pen.list.circle(x, y, d, pen.color);
        } else {
            pen.list.circle_stroke(x, y, d, thickness, pen.color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STYLES: [PadStyle; 3] = [PadStyle::Xbox, PadStyle::PlayStation, PadStyle::Plain];

    #[test]
    fn every_sign_is_a_text_of_its_own() {
        let mut seen = std::collections::HashSet::new();
        for style in STYLES {
            for sign in PadSign::ALL {
                let text = sign.text(style);
                assert!(text.chars().all(is_sign));
                // The filler takes the place byte by byte.
                assert!(text.chars().all(|ch| ch.len_utf8() == FILLER.len_utf8()));
                let code = text.chars().next().unwrap() as usize;
                assert_eq!(named(code), Some((style, sign)));
                assert!(seen.insert(text));
            }
        }
        assert_eq!(named(WIDE as usize), None);
        assert!(!"Aa一.\u{e000}".contains(is_sign));
    }

    #[test]
    fn playstation_buttons_flank_the_touchpad_with_only_the_requested_one_filled() {
        for (sign, left) in [(PadSign::View, true), (PadSign::Start, false)] {
            assert_eq!(sign.text(PadStyle::Xbox).chars().count(), 1);
            assert_eq!(sign.text(PadStyle::Plain).chars().count(), 1);
            let symbol = sign.text(PadStyle::PlayStation);
            assert!(symbol.ends_with(WIDE));
            let mut list = DrawList::new();
            let code = symbol.chars().next().unwrap() as usize;
            draw(&mut list, code, [0.0, 20.0], 16.0, Color::WHITE);
            let mut buttons = list.items.iter().filter(|item| {
                let [_, _, w, h] = item.pos_size;
                item.params[0] == crate::draw::KIND_RRECT && h > w
            });
            let [x, _, w, _] = buttons.next().expect("filled button").pos_size;
            assert!(buttons.next().is_none());
            if left {
                assert!(x + w < 8.0, "Share/Create");
            } else {
                assert!(x > 24.0, "Options");
            }
        }
    }

    #[test]
    fn every_sign_is_drawn_inside_its_room() {
        for style in STYLES {
            for sign in PadSign::ALL {
                let mut list = DrawList::new();
                let code = sign.text(style).chars().next().unwrap() as usize;
                draw(&mut list, code, [100.0, 50.0], 40.0, Color::WHITE);
                assert!(!list.items.is_empty(), "{style:?} {sign:?}");
                let right = if sign.wide(style) { 180.0 } else { 140.0 };
                for item in &list.items {
                    let [x, y, w, h] = item.pos_size;
                    // A stroke has room for its smooth edge.
                    assert!(
                        x >= 96.0 && x + w <= right + 4.0,
                        "{style:?} {sign:?} {x} {w}"
                    );
                    assert!(y >= 12.0 && y + h <= 60.0, "{style:?} {sign:?} {y} {h}");
                }
            }
        }
    }
}
