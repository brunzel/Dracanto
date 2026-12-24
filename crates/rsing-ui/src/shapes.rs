//! Marks that tell the singers apart without color: circle, diamond, triangle
//! and square for players 1 to 4.

use rsing_render::{Color, DrawList};

/// The mark of a player, centered on a point. All shapes cover about the same
/// area as a circle with the diameter `d`.
pub fn player_mark(list: &mut DrawList, player: usize, center: (f32, f32), d: f32, color: Color) {
    let (cx, cy) = center;
    match player % 4 {
        0 => list.circle(cx - d / 2.0, cy - d / 2.0, d, color),
        1 => {
            // A four-pointed star with this inner radius has straight sides.
            let size = d * 1.26;
            let (x, y) = (cx - size / 2.0, cy - size / 2.0);
            list.star(x, y, size, 4, std::f32::consts::FRAC_1_SQRT_2, 0.0, color);
        }
        2 => {
            let side = d * 1.3;
            let height = side * 0.866;
            let bottom = cy + height * 0.4;
            list.tri(
                (cx - side / 2.0, bottom),
                (cx + side / 2.0, bottom),
                (cx, bottom - height),
                color,
            );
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
    fn four_different_marks_stay_near_their_center() {
        let mut kinds = Vec::new();
        for player in 0..4 {
            let mut list = DrawList::new();
            player_mark(&mut list, player, (100.0, 50.0), 16.0, Color::WHITE);
            let item = list.items[0];
            let [x, y, w, h] = item.pos_size;
            assert!((x + w / 2.0 - 100.0).abs() <= 1.0, "player {player}");
            assert!((y + h / 2.0 - 50.0).abs() <= 3.0, "player {player}");
            assert!(w <= 22.0 && h <= 21.0);
            kinds.push((item.params[0].to_bits(), (item.params[1] / w).to_bits()));
        }
        kinds.sort();
        kinds.dedup();
        assert_eq!(kinds.len(), 4);
    }
}
