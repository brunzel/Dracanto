//! Makes a picture for the help: scales a screenshot and draws numbered marks
//! on it. `tools/help-pictures.py` calls it. Needs a GPU.
//!
//! ```sh
//! cargo run -p rsing-render --example help_picture -- in.png out.jpg 1280 640,360 100,80
//! ```
//!
//! After the width follow the centers of the marks, in points of the new
//! picture. They are numbered in this order.

use std::error::Error;
use std::path::Path;

use image::codecs::jpeg::JpegEncoder;
use image::imageops::{overlay, resize, FilterType};
use image::RgbaImage;
use rsing_render::{
    create_gpu, offscreen_target, readback_rgba8, Color, DrawList, FontSpec, Renderer, Target,
    TextRenderer, Weight,
};

/// Diameter of a mark at a width of 1280 points.
const MARK: f32 = 40.0;
const QUALITY: u8 = 86;

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [input, output, width, marks @ ..] = &args[..] else {
        return Err("help_picture IN OUT WIDTH [X,Y ...]".into());
    };
    let width: u32 = width.parse()?;
    let source = rsing_render::load_image_rgba8(Path::new(input)).ok_or("unreadable picture")?;
    let height = (source.height * width).div_ceil(source.width);
    let source = RgbaImage::from_raw(source.width, source.height, source.rgba).ok_or("pixels")?;
    let mut picture = resize(&source, width, height, FilterType::Lanczos3);

    let side = (MARK * width as f32 / 1280.0).round();
    for (i, mark) in marks.iter().enumerate() {
        let (x, y) = mark.split_once(',').ok_or("a mark is X,Y")?;
        let (x, y): (f32, f32) = (x.parse()?, y.parse()?);
        if !(0.0..width as f32).contains(&x) || !(0.0..height as f32).contains(&y) {
            return Err(format!("mark {} is outside", i + 1).into());
        }
        let badge = badge(i + 1, side)?;
        let left = |center: f32| (center - side / 2.0).round() as i64;
        overlay(&mut picture, &badge, left(x), left(y));
    }

    let rgb = image::DynamicImage::ImageRgba8(picture).to_rgb8();
    let file = std::io::BufWriter::new(std::fs::File::create(output)?);
    JpegEncoder::new_with_quality(file, QUALITY).encode_image(&rgb)?;
    Ok(())
}

/// A dark disc with a light edge and a number, on nothing.
fn badge(number: usize, side: f32) -> Result<RgbaImage, Box<dyn Error>> {
    // Drawn larger and made smaller, so that the edge is smooth.
    const SCALE: f32 = 4.0;
    let (ink, paper) = (Color::rgb8(0x10, 0x14, 0x24), Color::rgb8(0xff, 0xff, 0xff));
    let d = side * SCALE;
    let gpu = create_gpu().ok_or("no GPU")?;
    let mut text = TextRenderer::embedded_only();
    let mut list = DrawList::new();
    text.atlas.begin_frame(&gpu.device, &gpu.queue);
    list.circle(0.0, 0.0, d, paper);
    let edge = d * 0.07;
    list.circle(edge, edge, d - 2.0 * edge, ink);
    let font = FontSpec {
        weight: Weight::Bold,
        ..FontSpec::body(d * 0.56)
    };
    let number = number.to_string();
    let (w, h) = text.measure(&number, font, None);
    let (x, y) = ((d - w) / 2.0, (d - h) / 2.0);
    text.draw(
        &gpu.device,
        &gpu.queue,
        &mut list,
        x,
        y,
        &number,
        font,
        paper,
        None,
    );
    text.atlas.prepare(&gpu.device, &gpu.queue);

    let pixels = d as u32;
    let (texture, view) = offscreen_target(&gpu.device, pixels, pixels);
    let target = Target {
        view: &view,
        width: pixels,
        height: pixels,
    };
    let clear = Color::rgba8(0xff, 0xff, 0xff, 0);
    let mut renderer = Renderer::new(rsing_render::Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    renderer.render(&mut text.atlas, &target, Some(clear), &list);
    let rgba = readback_rgba8(&gpu, &texture, pixels, pixels);
    let drawn = RgbaImage::from_raw(pixels, pixels, rgba).ok_or("pixels")?;
    Ok(resize(
        &drawn,
        side as u32,
        side as u32,
        FilterType::Triangle,
    ))
}
