//! Geometry-based keyboard focus. Coordinates may be authored or physical pixels.
use rsing_render::Rect;

#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

/// Prefer controls in the same row/column, then the nearest diagonal control.
/// Edges do not wrap. Input order breaks exact ties deterministically.
pub fn neighbor(rects: &[Rect], current: usize, direction: Direction) -> usize {
    let Some(from) = rects.get(current) else {
        return current;
    };
    let axes = |r: &Rect| match direction {
        Direction::Down => (r.y, r.bottom(), r.x, r.right()),
        Direction::Up => (-r.bottom(), -r.y, r.x, r.right()),
        Direction::Right => (r.x, r.right(), r.y, r.bottom()),
        Direction::Left => (-r.right(), -r.x, r.y, r.bottom()),
    };
    let (_, end, low, high) = axes(from);
    rects
        .iter()
        .enumerate()
        .filter_map(|(i, r)| {
            let (start, _, other_low, other_high) = axes(r);
            if i == current || start < end {
                return None;
            }
            let lateral = (low - other_high).max(other_low - high).max(0.0);
            let aligned = other_high > low && other_low < high;
            let distance = (start - end).powi(2) + 4.0 * lateral.powi(2);
            let center_offset = ((other_low + other_high) - (low + high)).abs();
            Some((i, !aligned, distance, center_offset))
        })
        .min_by(|a, b| {
            a.1.cmp(&b.1)
                .then(a.2.total_cmp(&b.2))
                .then(a.3.total_cmp(&b.3))
        })
        .map_or(current, |item| item.0)
}

/// Shared authored setup geometry, indexed by stable setup focus IDs.
/// Renderers and keyboard navigation consume the same rectangles.
pub struct SetupLayout {
    pub targets: Vec<Rect>,
    pub avatar: f32,
    pub avatar_gap: f32,
}
impl SetupLayout {
    pub fn new(players: usize, challenge: bool) -> Self {
        let mut targets = Vec::with_capacity(players + 4);
        let avatar = 46.8 * 1.15;
        let avatar_gap = 46.8 * 0.45;
        if challenge {
            for i in 0..players {
                targets.push(Rect::new(
                    80.0 + (i / 5) as f32 * 580.0,
                    279.0 + (i % 5) as f32 * 56.0,
                    530.0,
                    48.0,
                ));
            }
            targets.extend([
                Rect::new(80.0, 174.0, 530.0, 48.0),
                Rect::new(660.0, 174.0, 530.0, 48.0),
                Rect::new(460.0, 618.0, 360.0, 46.0),
                Rect::new(850.0, 618.0, 160.0, 46.0),
                // Options, behind Back.
                Rect::new(1030.0, 618.0, 160.0, 46.0),
            ]);
        } else {
            let cols = if players >= 3 { 2 } else { 1 };
            let width = if cols == 2 {
                (1280.0 - 2.0 * 76.8 - 64.0) / 2.0
            } else {
                520.0 + avatar + avatar_gap
            };
            // A third row moves up to leave Canti his place.
            let pitch = if players > 4 { 68.0 } else { 72.0 };
            for i in 0..players {
                targets.push(Rect::new(
                    76.8 + (i % cols) as f32 * (width + 64.0),
                    259.2 + (i / cols) as f32 * pitch,
                    width,
                    46.8,
                ));
            }
            targets.extend([
                Rect::new(80.0, 610.0, 350.0, 48.0),
                Rect::new(460.0, 610.0, 350.0, 48.0),
                Rect::new(840.0, 610.0, 350.0, 48.0),
            ]);
        }
        Self {
            targets,
            avatar,
            avatar_gap,
        }
    }
    pub fn bounds(&self, focus: usize) -> [f32; 4] {
        let r = self.targets[focus];
        [r.x, r.y, r.w, r.h]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Direction::*;

    #[test]
    fn challenge_roster_moves_up_to_its_own_count_or_rounds_control() {
        for n in 2..=9 {
            let layout = SetupLayout::new(n, true);
            assert_eq!(neighbor(&layout.targets, 0, Up), n);
            assert_eq!(neighbor(&layout.targets, n, Down), 0);
            assert_eq!(neighbor(&layout.targets, n, Right), n + 1);
            assert_eq!(neighbor(&layout.targets, n, Up), n);
            if n > 5 {
                assert_eq!(neighbor(&layout.targets, 5, Up), n + 1);
                assert_eq!(neighbor(&layout.targets, n + 1, Down), 5);
                assert_eq!(
                    neighbor(&layout.targets, 4, Right),
                    if n == 6 { n + 3 } else { n - 1 }
                );
            }
        }
    }
    #[test]
    fn aligned_controls_win_and_missing_cells_have_diagonal_fallbacks() {
        let layout = SetupLayout::new(3, false);
        assert_eq!(neighbor(&layout.targets, 0, Right), 1);
        assert_eq!(neighbor(&layout.targets, 0, Down), 2);
        assert_eq!(neighbor(&layout.targets, 2, Right), 1);
        assert_eq!(neighbor(&layout.targets, 1, Left), 0);
        assert_eq!(neighbor(&layout.targets, 3, Right), 4);
        assert_eq!(neighbor(&layout.targets, 4, Right), 5);
        assert_eq!(neighbor(&layout.targets, 5, Right), 5);
    }
    #[test]
    fn six_singers_stand_in_three_rows_above_the_buttons() {
        let layout = SetupLayout::new(6, false);
        assert_eq!(neighbor(&layout.targets, 1, Down), 3);
        assert_eq!(neighbor(&layout.targets, 3, Down), 5);
        assert_eq!(neighbor(&layout.targets, 4, Up), 2);
        assert_eq!(neighbor(&layout.targets, 4, Right), 5);
        for (i, row) in layout.targets[..6].iter().enumerate() {
            assert!(row.bottom() < 446.0);
            for other in &layout.targets[..i] {
                assert!(row.x >= other.right() || row.y >= other.bottom() + 12.0);
            }
        }
        // Up to four singers stand where they always stood.
        assert_eq!(SetupLayout::new(4, false).targets[2].y, 331.2);
    }
    #[test]
    fn every_setup_control_is_reachable_with_arrows_at_all_roster_sizes_and_scales() {
        for (challenge, max) in [(false, crate::MAX_PLAYERS), (true, 9)] {
            for n in if challenge { 2 } else { 1 }..=max {
                let layout = SetupLayout::new(n, challenge);
                for scale in [1.0, 1.5, 2.0, 3.0] {
                    let rects: Vec<_> = layout
                        .targets
                        .iter()
                        .map(|r| {
                            Rect::new(r.x * scale + 31.0, r.y * scale, r.w * scale, r.h * scale)
                        })
                        .collect();
                    for start in 0..rects.len() {
                        let mut seen = vec![false; rects.len()];
                        let mut pending = vec![start];
                        while let Some(i) = pending.pop() {
                            if seen[i] {
                                continue;
                            }
                            seen[i] = true;
                            for direction in [Up, Down, Left, Right] {
                                let next = neighbor(&rects, i, direction);
                                assert_eq!(next, neighbor(&layout.targets, i, direction));
                                pending.push(next);
                            }
                        }
                        assert!(
                            seen.iter().all(|v| *v),
                            "unreachable: challenge={challenge}, players={n}, start={start}"
                        );
                    }
                }
            }
        }
    }
}
