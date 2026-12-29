//! The bar beside a long list or text, while the mouse holds it.

use rsing_render::Rect;

/// Where the mouse has taken a bar. The mouse may leave the bar while it holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    /// The track: its upper end and its height.
    track: [f32; 2],
    /// From the upper end of the thumb to the mouse.
    hold: f32,
}

impl Grab {
    /// Take the thumb where the mouse is, or the track beside it. In that case the
    /// middle of the thumb has to come to the mouse, and the second value is `true`.
    /// `thumb` is where it begins and how long it is, as shares of the track.
    pub fn new(track: Rect, [start, length]: [f32; 2], y: f32) -> (Self, bool) {
        let (start, length) = (track.y + start * track.h, length * track.h);
        let beside = !(start..=start + length).contains(&y);
        let hold = if beside { length / 2.0 } else { y - start };
        let track = [track.y, track.h];
        (Self { track, hold }, beside)
    }

    /// How far down it is with the mouse at `y`, from 0 to 1. `length` is the share
    /// of the track that the thumb has now.
    pub fn way(&self, y: f32, length: f32) -> f32 {
        let [start, height] = self.track;
        let way = (y - self.hold - start) / (height * (1.0 - length)).max(1.0);
        way.clamp(0.0, 1.0)
    }
}

/// Beginning and length of a thumb, as shares of its track. `way` is how far down
/// the list is and `seen` how much of it is seen, both from 0 to 1. The thumb of a
/// very long list stays large enough for the mouse.
pub fn thumb(way: f32, seen: f32) -> [f32; 2] {
    let length = seen.clamp(0.08, 1.0);
    [way.clamp(0.0, 1.0) * (1.0 - length), length]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_thumb_stays_under_the_mouse_and_ends_with_the_track() {
        let track = Rect::new(0.0, 100.0, 6.0, 400.0);
        let bar = thumb(0.5, 0.25);
        assert_eq!(bar, [0.375, 0.25]);
        // It does not jump when it is taken.
        let (grab, beside) = Grab::new(track, bar, 260.0);
        assert!(!beside);
        assert_eq!(grab.way(260.0, bar[1]), 0.5);
        assert_eq!(grab.way(410.0, bar[1]), 1.0);
        assert_eq!(
            (grab.way(-900.0, 0.25), grab.way(9_000.0, 0.25)),
            (0.0, 1.0)
        );
        // Beside it, its middle comes to the mouse.
        let (grab, beside) = Grab::new(track, bar, 450.0);
        assert!(beside);
        assert_eq!(grab.way(450.0, bar[1]), 1.0);
        assert_eq!(grab.way(300.0, bar[1]), 0.5);
    }

    #[test]
    fn a_thumb_is_never_too_small_for_the_mouse() {
        assert_eq!(thumb(1.0, 0.0001), [0.92, 0.08]);
        assert_eq!(thumb(0.0, 1.0), [0.0, 1.0]);
    }
}
