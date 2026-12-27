//! Marks that tell the singers apart without color: circle, diamond, triangle,
//! square, a triangle upside down and a cross for players 1 to 6.

use rsing_render::{Color, DrawList};

use crate::screens::MAX_PLAYERS;

/// The mark of a player, centered on a point. All shapes cover about the same
/// area as a circle with the diameter `d`.
pub fn player_mark(list: &mut DrawList, player: usize, center: (f32, f32), d: f32, color: Color) {
    let (cx, cy) = center;
    match player % MAX_PLAYERS {
        0 => list.circle(cx - d / 2.0, cy - d / 2.0, d, color),
        1 => {
            // A four-pointed star with this inner radius has straight sides.
            let size = d * 1.26;
            let (x, y) = (cx - size / 2.0, cy - size / 2.0);
            list.star(x, y, size, 4, std::f32::consts::FRAC_1_SQRT_2, 0.0, color);
        }
        2 | 4 => {
            let side = d * 1.3;
            let up = if player % MAX_PLAYERS == 2 { 1.0 } else { -1.0 };
            let height = side * 0.866 * up;
            let base = cy + height * 0.4;
            list.tri(
                (cx - side / 2.0, base),
                (cx + side / 2.0, base),
                (cx, base - height),
                color,
            );
        }
        5 => {
            // Three parts that only touch, so that a faint mark is even.
            let (length, wide) = (d * 1.16, d * 0.42);
            let arm = (length - wide) / 2.0;
            let (x, y) = (cx - length / 2.0, cy - wide / 2.0);
            list.rrect(cx - wide / 2.0, cy - length / 2.0, wide, length, 0.0, color);
            list.rrect(x, y, arm, wide, 0.0, color);
            list.rrect(x + arm + wide, y, arm, wide, 0.0, color);
        }
        _ => {
            let side = d * 0.9;
            list.rrect(
                cx - side / 2.0,
                cy - side / 2.0,
                side,
                side,
                d * 0.12,
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn six_different_marks_stay_near_their_center() {
        let mut kinds = Vec::new();
        for player in 0..MAX_PLAYERS {
            let mut list = DrawList::new();
            player_mark(&mut list, player, (100.0, 50.0), 16.0, Color::WHITE);
            let item = list.items[0];
            let [x, y, w, h] = item.pos_size;
            assert!((x + w / 2.0 - 100.0).abs() <= 1.0, "player {player}");
            assert!((y + h / 2.0 - 50.0).abs() <= 3.0, "player {player}");
            assert!(w <= 22.0 && h <= 21.0);
            // The tip of a triangle is above or below its other corners.
            let down = item.aux[1] != 0.0 && item.params[3] > item.aux[1];
            let round = (item.params[1] / w).to_bits();
            kinds.push((item.params[0].to_bits(), round, down, list.items.len()));
        }
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), MAX_PLAYERS);
    }

    #[test]
    fn the_parts_of_the_cross_touch_without_overlapping() {
        let mut list = DrawList::new();
        player_mark(&mut list, 5, (100.0, 50.0), 16.0, Color::WHITE);
        let across = |item: usize| {
            let [x, _, w, _] = list.items[item].pos_size;
            (x, x + w)
        };
        let (middle, left, right) = (across(0), across(1), across(2));
        assert!((left.1 - middle.0).abs() < 0.001 && (right.0 - middle.1).abs() < 0.001);
    }
}
