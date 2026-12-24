//! Prepares a picture that fills the stage behind the singers. Slow for large
//! files, so never on the UI thread.

use std::path::Path;

use image::imageops::{self, FilterType};
use image::RgbaImage;

use crate::image::ImageData;

/// Smaller pictures would look blurred by accident; they are blurred on
/// purpose instead.
const SHARP_WIDTH: u32 = 1_280;
/// No side of the stage needs more pixels.
const MAX_SIZE: (u32, u32) = (2_560, 1_440);
/// Beyond these proportions the picture is cropped before it is scaled.
const PROPORTIONS: (f32, f32) = (1.25, 2.4);
/// The blur: so few pixels in a row, smoothly enlarged.
const BLUR_PIXELS: u32 = 24;
const BLUR_WIDTH: u32 = 384;
/// Longest side and memory of a file that is decoded at all.
const MAX_SOURCE: u32 = 16_384;
const MAX_DECODED_BYTES: u64 = 256 * 1024 * 1024;

/// Decode a picture of any size that a song may bring along; `None` for a
/// missing, damaged or excessive file.
pub fn load_song_picture(path: &Path) -> Option<ImageData> {
    let mut reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_SOURCE);
    limits.max_image_height = Some(MAX_SOURCE);
    limits.max_alloc = Some(MAX_DECODED_BYTES);
    reader.limits(limits);
    Some(data(reader.decode().ok()?.into_rgba8()))
}

fn data(image: RgbaImage) -> ImageData {
    ImageData {
        width: image.width(),
        height: image.height(),
        rgba: image.into_raw(),
    }
}

/// Crop, scale and blur `picture` for the stage. Only a wide enough `photo`
/// stays sharp, a cover never does.
pub fn backdrop(picture: ImageData, photo: bool) -> ImageData {
    let source = RgbaImage::from_raw(picture.width, picture.height, picture.rgba);
    let source = source.expect("rgba buffer");
    let (x, y, w, h) = crop(source.width(), source.height());
    let sharp = photo && w >= SHARP_WIDTH;
    let part = imageops::crop_imm(&source, x, y, w, h);
    let scaled = if sharp {
        let factor = (MAX_SIZE.0 as f32 / w as f32).max(MAX_SIZE.1 as f32 / h as f32);
        if factor < 1.0 {
            let side = |length: u32| (length as f32 * factor).round().max(1.0) as u32;
            imageops::resize(&*part, side(w), side(h), FilterType::Triangle)
        } else {
            part.to_image()
        }
    } else {
        let rows = |width: u32| (width as f32 * h as f32 / w as f32).round().max(1.0) as u32;
        let few = imageops::resize(&*part, BLUR_PIXELS, rows(BLUR_PIXELS), FilterType::Triangle);
        imageops::resize(&few, BLUR_WIDTH, rows(BLUR_WIDTH), FilterType::Gaussian)
    };
    data(scaled)
}

/// Central part with proportions that the stage can show: x, y, width, height.
fn crop(w: u32, h: u32) -> (u32, u32, u32, u32) {
    let proportion = w as f32 / h.max(1) as f32;
    let (narrow, wide) = PROPORTIONS;
    let width = if proportion > wide {
        ((h as f32 * wide) as u32).max(1)
    } else {
        w
    };
    let height = if proportion < narrow {
        ((w as f32 / narrow) as u32).max(1)
    } else {
        h
    };
    ((w - width) / 2, (h - height) / 2, width, height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(w: u32, h: u32) -> ImageData {
        data(RgbaImage::from_fn(w, h, |x, y| {
            let light = if (x / 8 + y / 8) % 2 == 0 { 230 } else { 20 };
            image::Rgba([light, light, light, 255])
        }))
    }

    #[test]
    fn only_wide_photos_stay_sharp_and_no_picture_is_larger_than_the_stage() {
        let photo = backdrop(picture(1_920, 1_080), true);
        assert_eq!((photo.width, photo.height), (1_920, 1_080));
        let large = backdrop(picture(2_880, 1_620), true);
        assert_eq!((large.width, large.height), (2_560, 1_440));
        let blurs = [
            (1_000, 700, true),
            (1_600, 900, false),
            (600, 600, false),
            (8_000, 400, true),
        ];
        for (w, h, photo) in blurs {
            let blurred = backdrop(picture(w, h), photo);
            assert_eq!(blurred.width, BLUR_WIDTH);
            assert!(blurred.height <= BLUR_WIDTH);
            // Nothing is left of the checkerboard.
            let light = blurred.rgba.chunks_exact(4).map(|p| p[0]);
            let (low, high) = light.fold((255, 0), |(l, h), v| (l.min(v), h.max(v)));
            assert!(high - low < 60, "{w}x{h}: {low} to {high}");
        }
        // Tiny pictures do not fail.
        backdrop(picture(1, 1), false);
        backdrop(picture(1, 900), true);
    }

    #[test]
    fn missing_and_damaged_files_have_no_backdrop() {
        let path = std::env::temp_dir().join(format!("rsing-backdrop-{}.jpg", std::process::id()));
        assert!(load_song_picture(&path).is_none());
        std::fs::write(&path, b"no picture").unwrap();
        assert!(load_song_picture(&path).is_none());
        // The content decides, not the name.
        let png = path.with_extension("png");
        let made = picture(30, 20);
        crate::image::save_rgba8_png(&png, 30, 20, &made.rgba).unwrap();
        std::fs::rename(&png, &path).unwrap();
        let read = load_song_picture(&path).unwrap();
        assert_eq!((read.width, read.height), (30, 20));
        assert_eq!(read.rgba, made.rgba);
        std::fs::remove_file(&path).unwrap();
    }
}
