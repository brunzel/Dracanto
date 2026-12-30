//! The pictures on the cards, made of shapes in the colors of the theme.

use crate::menu::Entry;
use rsing_render::*;

/// The middle of a picture and its unit. The shapes stay within 100 units to
/// the sides and 75 up and down; only backdrops go farther.
struct Pen<'a> {
    list: &'a mut DrawList,
    x: f32,
    y: f32,
    unit: f32,
    /// Half of the width of the card, in units.
    wide: f32,
    tint: Color,
}

/// Draws the picture of a mode into `place`. `lit` says how far the card is
/// selected, from 0 to 1: then the picture comes a little closer.
pub fn draw(entry: Entry, list: &mut DrawList, place: Rect, tint: Color, lit: f32) {
    let start = list.items.len();
    let unit = (place.w / 200.0).min(place.h / 156.0);
    let mut pen = Pen {
        x: place.centerx(),
        y: place.centery() + 2.0 * unit,
        unit,
        wide: place.w / 2.0 / unit,
        tint,
        list,
    };
    pen.light();
    match entry {
        Entry::Normal => pen.notes(),
        Entry::Medley => pen.records(),
        Entry::Karaoke => pen.lyrics(),
        Entry::Challenge => pen.duel(),
        Entry::Teams => pen.teams(),
        Entry::TicTacToe => pen.board(),
        Entry::Tournament => pen.bracket(),
        Entry::OpenMic => pen.phones(),
        Entry::Sing | Entry::Party | Entry::Statistics | Entry::Settings => {}
    }
    let (x, y) = (pen.x, pen.y);
    list.scale_since(start, [x, y], 1.0 + 0.05 * lit);
    list.clip_since(start, place);
}

impl Pen<'_> {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + x * self.unit, self.y + y * self.unit)
    }

    /// A rectangle around its middle.
    fn block(&mut self, [x, y]: [f32; 2], [w, h]: [f32; 2], radius: f32, color: Color) {
        let u = self.unit;
        let (left, top) = self.at(x - w / 2.0, y - h / 2.0);
        self.list.rrect(left, top, w * u, h * u, radius * u, color);
    }

    fn shaded(&mut self, [x, y]: [f32; 2], [w, h]: [f32; 2], radius: f32, colors: [Color; 2]) {
        let u = self.unit;
        let (left, top) = self.at(x - w / 2.0, y - h / 2.0);
        let [from, to] = colors;
        self.list
            .gradient(left, top, w * u, h * u, radius * u, from, to, false);
    }

    fn dot(&mut self, x: f32, y: f32, d: f32, color: Color) {
        self.block([x, y], [d, d], d / 2.0, color);
    }

    fn line(&mut self, from: [f32; 2], to: [f32; 2], thick: f32, color: Color) {
        let (a, b) = (self.at(from[0], from[1]), self.at(to[0], to[1]));
        self.list.line(a.0, a.1, b.0, b.1, thick * self.unit, color);
    }

    fn icon(&mut self, name: &str, x: f32, y: f32, size: f32, color: Color) {
        let (left, top) = self.at(x - size / 2.0, y - size / 2.0);
        let size = size * self.unit;
        draw_icon(self.list, name, Rect::new(left, top, size, size), color);
    }

    /// The light behind every picture.
    fn light(&mut self) {
        let (x, y) = self.at(-95.0, -80.0);
        let color = self.tint.with_alpha(0.30);
        let (w, h) = (190.0 * self.unit, 160.0 * self.unit);
        self.list.soft_light(x, y, w, h, color);
    }

    /// The color of a thing that stands behind the others.
    fn faint(&self, amount: f32) -> Color {
        PANEL.lerp(self.tint, amount)
    }

    /// The color of a thin line or a small sign, which must stand out from light
    /// themes as well.
    fn strong(color: Color, amount: f32) -> Color {
        color.lerp(TEXT, amount)
    }

    /// A microphone for the hand. `angle` is where its handle points.
    fn microphone(&mut self, [x, y]: [f32; 2], r: f32, angle: f32, color: Color) {
        let (dx, dy) = (angle.cos(), angle.sin());
        let along = |far: f32| [x + dx * r * far, y + dy * r * far];
        let (dark, bright) = (color.lerp(SCRIM, 0.45), color.lerp(Color::WHITE, 0.45));
        self.line(along(1.0), along(3.1), r * 0.62, dark);
        self.line(along(1.1), along(2.9), r * 0.16, dark.lerp(color, 0.7));
        // The ring between the handle and the head.
        let side = |far: f32, wide: f32| {
            let [x, y] = along(far);
            [x - dy * r * wide, y + dx * r * wide]
        };
        self.line(side(0.95, 0.42), side(0.95, -0.42), r * 0.26, bright);
        let d = 2.0 * r;
        self.shaded([x, y], [d, d], r, [bright, color.lerp(SCRIM, 0.12)]);
        // The wires of the grille run across the head in both directions.
        let wire = color.lerp(SCRIM, 0.45).with_alpha(0.55);
        for turn in [-0.785f32, 0.785] {
            let (cos, sin) = ((angle + turn).cos(), (angle + turn).sin());
            for step in -2i32..=2 {
                let off = step as f32 * r * 0.34;
                let half = (r * r * 0.86 - off * off).sqrt();
                let middle = [x - sin * off, y + cos * off];
                let end = |way: f32| [middle[0] + cos * way * half, middle[1] + sin * way * half];
                self.line(end(-1.0), end(1.0), r * 0.05, wire);
            }
        }
    }

    /// Notes of a song that somebody sings, one of them golden.
    fn notes(&mut self) {
        let staff = self.faint(0.30);
        for row in -2..=2 {
            let (y, wide) = (row as f32 * 24.0, self.wide);
            self.line([-wide, y], [wide, y], 0.9, staff);
        }
        // The song goes on beyond the edges of the card.
        let quiet = self.faint(0.55);
        let edge = self.wide;
        for (x, row, long) in [
            (-edge, 1.0, 44.0),
            (40.0 - edge, 0.0, 34.0),
            (edge, 0.0, 44.0),
        ] {
            self.block([x, row * 24.0], [long, 13.0], 6.5, quiet);
        }
        let color = self.tint;
        for (x, row, long) in [(-66.0, 1.0, 40.0), (-44.0, -1.0, 32.0), (72.0, 1.0, 44.0)] {
            self.shaded(
                [x, row * 24.0],
                [long, 14.0],
                7.0,
                [color.lerp(Color::WHITE, 0.35), color],
            );
        }
        let golden = [GOLD.lerp(Color::WHITE, 0.5), GOLD.resolved()];
        self.shaded([66.0, -36.0], [50.0, 14.0], 7.0, golden);
        self.microphone([8.0, -30.0], 27.0, 2.05, self.tint);
    }

    /// Records side by side, and a song made of a part of each.
    fn records(&mut self) {
        let colors = [ACCENT, GOLD, INFO];
        for (x, y, r, color) in [
            (-56.0, -10.0, 38.0, colors[0]),
            (56.0, -10.0, 38.0, colors[2]),
            (0.0, -16.0, 48.0, colors[1]),
        ] {
            let vinyl = SCRIM.lerp(color, 0.10);
            self.dot(x, y, 2.0 * r + 3.0, self.faint(0.35));
            self.dot(x, y, 2.0 * r, vinyl);
            for groove in [0.86, 0.72, 0.58] {
                let d = 2.0 * r * groove;
                let (left, top) = self.at(x - d / 2.0, y - d / 2.0);
                let shade = vinyl.lerp(color, 0.35);
                self.list
                    .circle_stroke(left, top, d * self.unit, 0.6 * self.unit, shade);
            }
            self.dot(x, y, r * 0.84, color.resolved());
            self.dot(x, y, r * 0.16, vinyl);
        }
        for (i, color) in colors.into_iter().enumerate() {
            let x = -50.0 + i as f32 * 50.0;
            self.block([x, 55.0], [46.0, 12.0], 6.0, color.resolved());
        }
    }

    /// Two lines of a song; a ball jumps along the words.
    fn lyrics(&mut self) {
        let next = self.faint(0.45);
        let sung = [self.tint.lerp(Color::WHITE, 0.4), self.tint.resolved()];
        let mut x = -84.0;
        for (word, long) in [38.0, 26.0, 52.0, 28.0].into_iter().enumerate() {
            let middle = [x + long / 2.0, 4.0];
            self.block(middle, [long, 22.0], 8.0, TEXT.lerp(PANEL, 0.25));
            // The third word is being sung.
            let done = [1.0, 1.0, 0.45, 0.0][word] * long;
            if done > 0.0 {
                self.shaded([x + done / 2.0, 4.0], [done, 22.0], 8.0, sung);
            }
            x += long + 8.0;
        }
        for (x, long) in [(-44.0, 44.0), (4.0, 34.0), (45.0, 32.0)] {
            self.block([x, 40.0], [long, 14.0], 6.0, next);
        }
        for (x, y) in [(-1.0, -26.0), (4.0, -38.0), (12.0, -46.0)] {
            self.dot(x, y, 3.5, next);
        }
        self.dot(24.0, -44.0, 20.0, Self::strong(self.tint, 0.4));
    }

    /// Two microphones cross below a crown.
    fn duel(&mut self) {
        let [one, two] = [PLAYER_COLORS[0], PLAYER_COLORS[1]];
        self.microphone([44.0, -22.0], 26.0, 2.22, two);
        self.microphone([-44.0, -22.0], 26.0, 0.92, one);
        self.icon("crown", 0.0, -48.0, 40.0, GOLD);
    }

    fn person(&mut self, x: f32, foot: f32, size: f32, color: Color) {
        let light = color.lerp(Color::WHITE, 0.3);
        let (wide, high) = (size * 0.94, size * 0.52);
        let edge = PANEL.lerp(self.tint, 0.3);
        let body = [x, foot - high / 2.0];
        self.block(body, [wide + 3.0, high + 3.0], size * 0.3, edge);
        self.shaded(
            body,
            [wide, high],
            size * 0.28,
            [color.resolved(), color.lerp(SCRIM, 0.2)],
        );
        let head = [x, foot - high - size * 0.24];
        self.dot(head[0], head[1], size * 0.54 + 3.0, edge);
        self.dot(head[0], head[1], size * 0.54, light);
    }

    /// Three teams on the steps of a podium.
    fn teams(&mut self) {
        for (team, x, high) in [(0, -60.0, 34.0), (2, 60.0, 24.0), (1, 0.0, 50.0)] {
            let color = PLAYER_COLORS[team];
            let top = 66.0 - high;
            self.person(x - 13.0, top - 5.0, 36.0, color.lerp(PANEL, 0.35));
            self.person(x + 9.0, top, 40.0, color);
            let steps = [color.lerp(PANEL, 0.25), color.lerp(PANEL, 0.75)];
            self.shaded([x, 66.0 - high / 2.0], [56.0, high], 6.0, steps);
        }
    }

    /// A board on which one team has a row.
    fn board(&mut self) {
        const FIELDS: [[usize; 3]; 3] = [[1, 9, 0], [9, 1, 0], [0, 9, 1]];
        const STEP: f32 = 45.0;
        for (row, fields) in FIELDS.into_iter().enumerate() {
            for (column, team) in fields.into_iter().enumerate() {
                let at = [column, row].map(|i| (i as f32 - 1.0) * STEP);
                let Some(color) = PLAYER_COLORS.get(team) else {
                    self.block(at, [40.0, 40.0], 9.0, self.faint(0.32));
                    continue;
                };
                self.shaded(
                    at,
                    [40.0, 40.0],
                    9.0,
                    [color.lerp(PANEL, 0.35), color.lerp(PANEL, 0.6)],
                );
                let center = self.at(at[0], at[1]);
                let mark = Self::strong(*color, 0.55);
                crate::shapes::player_mark(self.list, team, center, 17.0 * self.unit, mark);
            }
        }
        self.line([-59.0, -59.0], [59.0, 59.0], 5.0, Self::strong(GOLD, 0.15));
    }

    /// The way to the cup.
    fn bracket(&mut self) {
        let (quiet, way) = (self.faint(0.6), Self::strong(GOLD, 0.2));
        for side in [-1.0f32, 1.0] {
            let lines = |pen: &mut Self, first: f32, color: Color, thick: f32| {
                let second = if first < 0.0 { -34.0 } else { 34.0 };
                pen.line([side * 84.0, first], [side * 62.0, first], thick, color);
                pen.line([side * 62.0, first], [side * 62.0, second], thick, color);
                pen.line([side * 62.0, second], [side * 40.0, second], thick, color);
                pen.line([side * 40.0, second], [side * 40.0, 0.0], thick, color);
                pen.line([side * 40.0, 0.0], [side * 30.0, 0.0], thick, color);
            };
            for first in [-54.0, -14.0, 14.0, 54.0] {
                lines(self, first, quiet, 3.0);
            }
            let winner = if side < 0.0 { -14.0 } else { 54.0 };
            if side < 0.0 {
                lines(self, winner, way, 4.5);
            }
            for first in [-54.0, -14.0, 14.0, 54.0] {
                let won = side < 0.0 && first == winner;
                self.dot(side * 84.0, first, 17.0, if won { way } else { quiet });
            }
        }
        self.icon("trophy", 0.0, -2.0, 58.0, way);
    }

    fn phone(&mut self, [x, y]: [f32; 2], size: f32, color: Color, icon: &str) {
        let [w, h] = [size * 0.56, size];
        let case = SCRIM.lerp(color, 0.18);
        self.block([x, y], [w + 3.0, h + 3.0], size * 0.11, self.faint(0.5));
        self.block([x, y], [w, h], size * 0.10, case);
        let screen = [w - size * 0.08, h - size * 0.08];
        let colors = [color.lerp(Color::WHITE, 0.15), color.lerp(SCRIM, 0.25)];
        self.shaded([x, y], screen, size * 0.07, colors);
        self.icon(icon, x, y, size * 0.40, SCRIM.lerp(color, 0.1));
        self.block(
            [x, y - h * 0.40],
            [w * 0.26, size * 0.03],
            size * 0.015,
            case,
        );
    }

    /// Phones that wish for songs, and one that is a microphone.
    fn phones(&mut self) {
        self.phone([-56.0, 8.0], 84.0, INFO, "music_note");
        self.phone([56.0, 8.0], 84.0, ACCENT2, "heart");
        self.phone([0.0, 0.0], 122.0, self.tint, "mic");
    }
}
