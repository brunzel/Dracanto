//! A camera without a device, for tests and for trying the game without one.

use std::time::Duration;

use crate::camera::{CameraState, Layout, RawFrame, Source};

/// Its name in the list of cameras.
pub(crate) const NAME: &str = "Test picture";

/// Red on the left third, blue on the right one, gray between them, and a white
/// bar that moves to the right. The two sides differ, so mirroring is visible.
pub struct TestPattern {
    width: u32,
    height: u32,
    layout: Layout,
    number: u32,
}

impl TestPattern {
    /// `layout` must not be JPEG, which would need an encoder.
    pub fn new(width: u32, height: u32, layout: Layout) -> Self {
        assert_ne!(layout, Layout::Jpeg);
        Self {
            width: width.max(2) & !1,
            height: height.max(2) & !1,
            layout,
            number: 0,
        }
    }

    /// Y, U and V in column `x` of picture `number`.
    fn color(&self, x: u32, number: u32) -> [u8; 3] {
        let bar = self.width / 32;
        let at = (number * bar.max(2) / 2) % self.width;
        if x.wrapping_sub(at) < bar {
            [235, 128, 128]
        } else {
            match x * 3 / self.width {
                0 => [81, 90, 240],
                1 => [126, 128, 128],
                _ => [41, 240, 110],
            }
        }
    }

    pub fn picture(&self, number: u32) -> RawFrame {
        let columns = |step| (0..self.width).step_by(step);
        let repeat = |row: Vec<u8>, rows: u32| row.repeat(rows as usize);
        let data = match self.layout {
            Layout::Nv12 => {
                let luma = columns(1).map(|x| self.color(x, number)[0]).collect();
                let chroma = columns(2).flat_map(|x| {
                    let [_, u, v] = self.color(x, number);
                    [u, v]
                });
                let mut data = repeat(luma, self.height);
                data.extend(repeat(chroma.collect(), self.height / 2));
                data
            }
            _ => {
                let row = columns(2).flat_map(|x| {
                    let [y, u, v] = self.color(x, number);
                    [y, u, self.color(x + 1, number)[0], v]
                });
                repeat(row.collect(), self.height)
            }
        };
        RawFrame::new(self.width, self.height, self.layout, data).expect("a whole picture")
    }
}

impl Source for TestPattern {
    fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
        std::thread::sleep(Duration::from_millis(33));
        self.number = self.number.wrapping_add(1);
        Ok(Some(self.picture(self.number % 10_000)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_layouts_show_the_same_colors() {
        let yuyv = TestPattern::new(96, 4, Layout::Yuyv).picture(10);
        let nv12 = TestPattern::new(96, 4, Layout::Nv12).picture(10);
        assert_eq!((yuyv.row_bytes, nv12.row_bytes), (192, 96));
        for x in (0..96).step_by(2) {
            let [y, u, _, v] = yuyv.data[x * 2..x * 2 + 4] else {
                unreachable!()
            };
            assert_eq!(y, nv12.data[x], "column {x}");
            assert_eq!([u, v], nv12.data[96 * 4 + x..96 * 4 + x + 2], "column {x}");
        }
        assert_ne!(yuyv.data[..4], yuyv.data[188..192], "the sides differ");
    }

    #[test]
    fn the_picture_moves() {
        let pattern = TestPattern::new(640, 480, Layout::Yuyv);
        assert_ne!(pattern.picture(1), pattern.picture(2));
        assert_eq!(pattern.picture(1), pattern.picture(1));
    }
}
