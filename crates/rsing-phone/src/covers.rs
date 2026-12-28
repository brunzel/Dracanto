//! Small pictures of the songs for the lists on the phones.

use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;

/// Pixels per side: sharp in a list, and still small in the air.
const SIDE: u32 = 192;
const QUALITY: u8 = 80;
/// About ten megabytes.
const KEPT: usize = 1_000;
/// While somebody sings, so much time belongs to the pitches after each picture.
const REST: Duration = Duration::from_millis(150);

type Picture = Option<Arc<Vec<u8>>>;

/// The pictures that were asked for, by song. A file that is no picture is not tried
/// again.
#[derive(Default)]
pub struct Covers(Mutex<HashMap<String, Picture>>);

impl Covers {
    /// Pictures are made one after the other, however many phones scroll at once: the
    /// game needs the processor.
    pub fn get(&self, song: &str, path: &Path, sings: bool) -> Picture {
        let mut known = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if sings {
            std::thread::sleep(REST);
        }
        if let Some(picture) = known.get(song) {
            return picture.clone();
        }
        let picture = small(path).map(Arc::new);
        if known.len() >= KEPT {
            known.clear();
        }
        known.insert(song.to_string(), picture.clone());
        picture
    }
}

/// The square in the middle of the picture. The content decides about the format, because
/// extensions are often wrong.
fn small(path: &Path) -> Option<Vec<u8>> {
    let reader = image::ImageReader::open(path).ok()?;
    let picture = reader.with_guessed_format().ok()?.decode().ok()?;
    let side = picture.width().min(picture.height());
    let (x, y) = ((picture.width() - side) / 2, (picture.height() - side) / 2);
    let square = picture.crop_imm(x, y, side, side);
    let size = side.min(SIDE);
    let square = square.resize_exact(size, size, FilterType::Triangle);
    let mut data = Cursor::new(Vec::new());
    let encoder = JpegEncoder::new_with_quality(&mut data, QUALITY);
    square.to_rgb8().write_with_encoder(encoder).ok()?;
    Some(data.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_picture_becomes_a_small_square_and_a_broken_one_nothing() {
        let path = std::env::temp_dir().join(format!("rsing-cover-{}.jpg", std::process::id()));
        // A PNG with a wrong name: red with a blue middle.
        let picture = image::RgbImage::from_fn(900, 300, |x, _| match (300..600).contains(&x) {
            true => image::Rgb([0, 0, 255]),
            false => image::Rgb([255, 0, 0]),
        });
        picture
            .save_with_format(&path, image::ImageFormat::Png)
            .unwrap();
        let covers = Covers::default();
        let small = covers.get("a", &path, false).unwrap();
        let shown = image::load_from_memory(&small).unwrap().to_rgb8();
        assert_eq!(shown.dimensions(), (SIDE, SIDE));
        for x in [4, SIDE / 2, SIDE - 5] {
            let [r, _, b] = shown.get_pixel(x, SIDE / 2).0;
            assert!(b > 200 && r < 60, "{x}");
        }
        std::fs::write(&path, "nonsense").unwrap();
        assert_eq!(covers.get("a", &path, false).unwrap(), small, "kept");
        assert!(covers.get("b", &path, false).is_none());
        let _ = std::fs::remove_file(path);
    }
}
