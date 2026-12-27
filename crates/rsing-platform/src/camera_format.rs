//! Pictures as cameras deliver them, and which of its formats a camera should
//! use.

/// How the samples of a picture lie in memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// `Y U Y V` for every two pixels.
    Yuyv,
    /// All of Y, then U and V in pairs for every four pixels.
    Nv12,
    /// One JPEG file per picture.
    Jpeg,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawFrame {
    pub width: u32,
    pub height: u32,
    pub layout: Layout,
    /// Distance between two rows in `data`; 0 for JPEG.
    pub row_bytes: usize,
    pub data: Vec<u8>,
    /// Colors as in HD television (BT.709) instead of BT.601. JPEG states its
    /// own.
    pub hd_colors: bool,
}

impl RawFrame {
    /// `None` if the data cannot be a picture of this size.
    pub fn new(width: u32, height: u32, layout: Layout, data: Vec<u8>) -> Option<Self> {
        let (w, h) = (width as usize, height as usize);
        if w == 0 || h == 0 || w % 2 != 0 || h % 2 != 0 {
            return None;
        }
        let row_bytes = match layout {
            Layout::Yuyv => row_bytes(w * 2, h, data.len())?,
            Layout::Nv12 => row_bytes(w, h * 3 / 2, data.len())?,
            Layout::Jpeg => data.starts_with(&[0xff, 0xd8]).then_some(0)?,
        };
        Some(Self {
            width,
            height,
            layout,
            row_bytes,
            data,
            hd_colors: false,
        })
    }
}

/// Bytes from one row to the next. Systems pad rows up to 64 bytes and round up
/// the whole buffer, and none of the backends tells how much of what.
fn row_bytes(tight: usize, rows: usize, len: usize) -> Option<usize> {
    let average = len / rows;
    // Much more than a row needs belongs to a larger picture.
    if average < tight || average >= tight + 256 {
        return None;
    }
    // Nobody pads a row that ends on such a boundary already.
    if tight.is_multiple_of(64) && average < tight + 64 {
        return Some(tight);
    }
    // The renderer needs whole pairs of pixels in a row.
    if len.is_multiple_of(rows) && average.is_multiple_of(4) {
        return Some(average);
    }
    let padded = |to: usize| tight.div_ceil(to) * to;
    [64, 32, 16, 4, 1]
        .map(padded)
        .into_iter()
        .find(|bytes| bytes * rows <= len)
}

/// One way in which a camera can send its pictures.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Offer {
    pub width: u32,
    pub height: u32,
    pub layout: Layout,
    /// Pictures in 1000 seconds, so that 29.97 per second is a whole number.
    pub rate: u32,
}

/// `count` pictures in `seconds`, as [`Offer::rate`]. A camera that does not say
/// gets the usual rate.
#[cfg(any(windows, target_os = "linux", test))]
pub(crate) fn rate(count: u32, seconds: u32) -> u32 {
    if count == 0 || seconds == 0 {
        return USUAL_RATE;
    }
    u32::try_from(u64::from(count) * 1000 / u64::from(seconds)).unwrap_or(u32::MAX)
}

pub(crate) const USUAL_RATE: u32 = 30_000;

/// The usable offers, best first: fluid before large, then next to the wanted
/// size, 30 pictures per second, and what costs the least to unpack. Each one
/// keeps what its system needs to set it.
pub(crate) fn ranked<T>(offers: Vec<(Offer, T)>, wanted: (u32, u32)) -> Vec<(Offer, T)> {
    const FLUID: u32 = 20_000;
    let sound = |side: u32| (120..=4096).contains(&side) && side.is_multiple_of(2);
    let mut usable = offers;
    usable.retain(|(offer, _)| sound(offer.width) && sound(offer.height));
    usable.sort_by_key(|(offer, _)| {
        let distance = offer.width.abs_diff(wanted.0) + offer.height.abs_diff(wanted.1);
        let cost = match offer.layout {
            Layout::Nv12 => 0,
            Layout::Yuyv => 1,
            Layout::Jpeg => 2,
        };
        // 29.97 is as good as 30.
        let detour = offer.rate.abs_diff(USUAL_RATE) / 500;
        (offer.rate < FLUID, distance, detour, cost)
    });
    usable
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(width: u32, height: u32, layout: Layout, rate: u32) -> Offer {
        Offer {
            width,
            height,
            layout,
            rate,
        }
    }

    /// The places in the list of the camera, best first.
    fn order(offers: &[Offer], wanted: (u32, u32)) -> Vec<usize> {
        let numbered = offers.iter().copied().zip(0..).collect();
        let ranked = ranked(numbered, wanted);
        ranked.into_iter().map(|(_, place)| place).collect()
    }

    #[test]
    fn rows_are_found_in_padded_and_rounded_buffers() {
        // Tight, with a buffer that was rounded up to whole pages.
        assert_eq!(row_bytes(1280, 480, 1280 * 480), Some(1280));
        assert_eq!(row_bytes(1280, 480, 1280 * 480 + 8192), Some(1280));
        // 848 pixels: padded to 64 bytes, exactly and rounded up.
        assert_eq!(row_bytes(1696, 480, 1728 * 480), Some(1728));
        assert_eq!(row_bytes(1696, 480, 1728 * 480 + 100), Some(1728));
        assert_eq!(row_bytes(1696, 480, 1696 * 480), Some(1696));
        assert_eq!(row_bytes(1280, 480, 1280 * 480 - 1), None);
        // 1920 x 1080 where 1280 x 720 was expected.
        assert_eq!(row_bytes(2560, 720, 3840 * 1080), None);
    }

    #[test]
    fn a_picture_must_have_enough_data_and_a_possible_size() {
        assert!(RawFrame::new(4, 2, Layout::Yuyv, vec![0; 16]).is_some());
        assert!(RawFrame::new(4, 2, Layout::Yuyv, vec![0; 15]).is_none());
        assert!(RawFrame::new(4, 2, Layout::Nv12, vec![0; 12]).is_some());
        assert!(RawFrame::new(4, 2, Layout::Nv12, vec![0; 11]).is_none());
        assert!(RawFrame::new(0, 2, Layout::Yuyv, vec![0; 16]).is_none());
        assert!(RawFrame::new(3, 2, Layout::Yuyv, vec![0; 16]).is_none());
        assert!(RawFrame::new(4, 2, Layout::Jpeg, vec![0xff, 0xd8, 0]).is_some());
        assert!(RawFrame::new(4, 2, Layout::Jpeg, vec![0; 16]).is_none());
    }

    #[test]
    fn the_wanted_size_wins_unless_it_stutters() {
        let offers = [
            offer(1920, 1080, Layout::Yuyv, 5_000),
            offer(1920, 1080, Layout::Nv12, 30_000),
            offer(1280, 720, Layout::Yuyv, 10_000),
            offer(1280, 720, Layout::Yuyv, 60_000),
            offer(1280, 720, Layout::Yuyv, 30_000),
            offer(640, 480, Layout::Yuyv, 30_000),
        ];
        assert_eq!(order(&offers, (1280, 720))[..2], [4, 3]);
        assert_eq!(order(&offers, (1920, 1080))[0], 1);
        assert_eq!(order(&offers, (640, 480))[0], 5);
        // Only stuttering ones: better than nothing.
        assert_eq!(order(&offers[..1], (640, 480)), [0]);
        assert!(order(&[offer(0, 0, Layout::Yuyv, 30_000)], (640, 480)).is_empty());
    }

    #[test]
    fn jpeg_is_used_where_the_plain_format_is_slow() {
        // A webcam as they are sold: the plain format of the same size is slow.
        // What is set must belong to the offer that won, not to the other one.
        let slow = offer(1280, 720, Layout::Yuyv, 10_000);
        let jpeg = offer(1280, 720, Layout::Jpeg, 30_000);
        let plain = offer(1280, 720, Layout::Yuyv, 30_000);
        for offers in [[jpeg, slow], [slow, jpeg]] {
            let best = order(&offers, (1280, 720))[0];
            assert_eq!(offers[best], jpeg);
        }
        assert_eq!(order(&[jpeg, plain], (1280, 720))[0], 1);
    }

    #[test]
    fn fractional_rates_are_rates_like_others() {
        assert_eq!(rate(30_000, 1_001), 29_970);
        assert_eq!(rate(60_000, 1_001), 59_940);
        assert_eq!(rate(15, 2), 7_500);
        assert_eq!(rate(30, 1), USUAL_RATE);
        assert_eq!((rate(0, 1), rate(30, 0)), (USUAL_RATE, USUAL_RATE));
        assert_eq!(rate(u32::MAX, 1), u32::MAX);
        let offers = [
            offer(1920, 1080, Layout::Yuyv, rate(60_000, 1_001)),
            offer(1920, 1080, Layout::Yuyv, rate(30_000, 1_001)),
        ];
        assert_eq!(order(&offers, (1280, 720)), [1, 0]);
        // 29.97 without unpacking goes before 30 with it.
        let offers = [
            offer(1280, 720, Layout::Jpeg, 30_000),
            offer(1280, 720, Layout::Nv12, 29_970),
        ];
        assert_eq!(order(&offers, (1280, 720)), [1, 0]);
    }
}
