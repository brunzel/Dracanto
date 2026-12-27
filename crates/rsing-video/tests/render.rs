//! GPU-gated video render test: decode a synthetic frame and verify the
//! YUV->RGB shader path produces colored pixels via offscreen readback.

use std::path::PathBuf;

use rsing_platform::camera::{Layout, TestPattern};
use rsing_render::{create_gpu, offscreen_target, readback_rgba8, Target, BG};
use rsing_video::{
    CameraPictures, Chroma, ColorMatrix, Fit, VideoDecoder, VideoFrame, VideoRenderer,
};

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rsing-video-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gen_video() -> Option<PathBuf> {
    let out = tmp_dir().join("fixture.mp4");
    if out.exists() {
        return Some(out);
    }
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "smptebars=size=64x48:rate=5:duration=0.4",
            "-pix_fmt",
            "yuv420p",
            "-vcodec",
            "mpeg4",
        ])
        .arg(&out)
        .status()
        .ok()?;
    status.success().then_some(out)
}

#[test]
fn video_shader_renders_colored_pixels() {
    let Some(path) = gen_video() else {
        eprintln!("ffmpeg CLI not available — skipping");
        return;
    };
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter — skipping");
        return;
    };

    let mut dec = VideoDecoder::open(&path).unwrap();
    let frame = dec.next_frame().expect("decoded frame");

    let (width, height) = (64u32, 48u32);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };

    let mut video = VideoRenderer::new(&gpu);
    video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, 64.0, 48.0]);
    let img = readback_rgba8(&gpu, &texture, width, height);

    // SMPTE bars: leftmost column is 100% white-ish gray, another is pure
    // blue-ish. Assert the image is not the clear color and has strong
    // color variation across x (bars), unlike a flat clear.
    let px = |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };
    let bg = [0xF0, 0xE8, 0xDD];
    let mut differs_from_bg = 0;
    for x in 2..62 {
        let p = px(x, 24);
        if (p[0] as i32 - bg[0]).abs() > 30
            || (p[1] as i32 - bg[1]).abs() > 30
            || (p[2] as i32 - bg[2]).abs() > 30
        {
            differs_from_bg += 1;
        }
    }
    assert!(
        differs_from_bg > 30,
        "video pixels differ from clear: {differs_from_bg}"
    );

    // Bars: leftmost ~8px is white (75% white bar: 191,191,191).
    let left = px(2, 24);
    assert!(
        left[0] > 150 && left[1] > 150 && left[2] > 150,
        "left bar {left:?}"
    );
    // A saturated bar region (purple bar around x=48..64 top in SMPTE): check
    // channel asymmetry somewhere in the right half.
    let right = px(58, 24);
    let spread = (right[0] as i32 - right[2] as i32).abs().max(1);
    assert!(spread > 20, "colored bar at right {right:?}");
}

#[test]
fn same_size_chroma_format_transitions() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (width, height) = (32, 24);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    // Distinct U/V values expose channel loss or interleaved bytes read as U.
    let planar = VideoFrame {
        ts_ms: 0.0,
        width,
        height,
        nv12: false,
        planes: vec![vec![126; 32 * 24], vec![90; 16 * 12], vec![180; 16 * 12]],
        ..Default::default()
    };
    let nv12 = VideoFrame {
        nv12: true,
        planes: vec![vec![126; 32 * 24], [90, 180].repeat(16 * 12)],
        ..planar.clone()
    };
    // Exercise both directions, including unchanged-format texture reuse.
    for frames in [
        [&planar, &nv12, &nv12, &planar],
        [&nv12, &planar, &planar, &nv12],
    ] {
        let mut video = VideoRenderer::new(&gpu);
        let mut reference = None;
        for frame in frames {
            video.draw(&gpu, &target, BG, frame, [0.0, 0.0, 32.0, 24.0]);
            let image = readback_rgba8(&gpu, &texture, width, height);
            for pixel in image.chunks_exact(4) {
                assert!((pixel[0] as i32 - 221).abs() <= 1, "{pixel:?}");
                assert!((pixel[1] as i32 - 108).abs() <= 1, "{pixel:?}");
                assert!((pixel[2] as i32 - 48).abs() <= 1, "{pixel:?}");
                assert_eq!(pixel[3], 255);
            }
            if let Some(expected) = &reference {
                assert_eq!(&image, expected, "nv12={}", frame.nv12);
            } else {
                reference = Some(image);
            }
        }
    }
}

#[test]
fn composited_circle_preserves_target_and_blends_center() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (width, height) = (32u32, 24u32);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    let base_yuv = [126u8, 90, 180];
    let overlay_yuv = [200u8, 128, 128];
    let base = stripes_frame(width, height, false, [base_yuv; 4]);
    let overlay = stripes_frame(width, height, false, [overlay_yuv; 4]);
    let mut video = VideoRenderer::new(&gpu);
    video.draw(
        &gpu,
        &target,
        BG,
        &base,
        [0.0, 0.0, width as f32, height as f32],
    );
    video.draw_cover_circle_alpha(&gpu, &target, &overlay, [8.0, 4.0, 16.0, 16.0], 0.5);
    let img = readback_rgba8(&gpu, &texture, width, height);
    let px = |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };

    let base_rgb = yuv_to_rgb(base_yuv[0], base_yuv[1], base_yuv[2]);
    let overlay_rgb = yuv_to_rgb(overlay_yuv[0], overlay_yuv[1], overlay_yuv[2]);
    for point in [(0, 0), (31, 23), (8, 4)] {
        let actual = px(point.0, point.1);
        for channel in 0..3 {
            assert!(
                (actual[channel] as i32 - base_rgb[channel]).abs() <= 1,
                "preserved pixel {point:?}: {actual:?}"
            );
        }
    }
    let center = px(16, 12);
    for channel in 0..3 {
        let expected = (base_rgb[channel] + overlay_rgb[channel]) as f32 / 2.0;
        assert!(
            (center[channel] as f32 - expected).abs() <= 2.0,
            "blended center {center:?}, expected {expected} in channel {channel}"
        );
    }
    assert_eq!(center[3], 255);
}

#[test]
fn multiple_circle_videos_preserve_each_other_and_draw_in_order() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (width, height) = (64u32, 32u32);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    let base_yuv = [80, 128, 128];
    let left_yuv = [180, 70, 190];
    let right_yuv = [160, 200, 80];
    let base = stripes_frame(width, height, false, [base_yuv; 4]);
    let left = stripes_frame(width, height, false, [left_yuv; 4]);
    let right = stripes_frame(width, height, false, [right_yuv; 4]);
    let mut video = VideoRenderer::new(&gpu);
    video.draw(
        &gpu,
        &target,
        BG,
        &base,
        [0.0, 0.0, width as f32, height as f32],
    );
    video.draw_cover_circle_alpha(&gpu, &target, &left, [4.0, 4.0, 24.0, 24.0], 1.0);
    video.draw_cover_circle_alpha(&gpu, &target, &right, [36.0, 4.0, 24.0, 24.0], 1.0);
    let image = readback_rgba8(&gpu, &texture, width, height);

    assert_pixel(&image, width, 16, 16, yuv_to_rgb(180, 70, 190), "left slot");
    assert_pixel(
        &image,
        width,
        48,
        16,
        yuv_to_rgb(160, 200, 80),
        "right slot",
    );
    assert_pixel(&image, width, 32, 16, yuv_to_rgb(80, 128, 128), "gap");
}

/// BT.709 limited-range YUV -> RGB with the published 8-bit coefficients.
fn yuv_to_rgb(y: u8, u: u8, v: u8) -> [i32; 3] {
    let yl = 1.1644 * (y as f64 - 16.0);
    let uo = u as f64 - 128.0;
    let vo = v as f64 - 128.0;
    let r = yl + 1.7927 * vo;
    let g = yl - 0.2132 * uo - 0.5329 * vo;
    let b = yl + 2.1124 * uo;
    // The Rgba8Unorm render target clamps out-of-gamut channels.
    [r, g, b].map(|c| c.round().clamp(0.0, 255.0) as i32)
}

/// Frame of `w`x`h` with 4 vertical stripes (each w/4 px wide), one per
/// given Y/U/V coloring.
fn stripes_frame(w: u32, h: u32, nv12: bool, stripes: [[u8; 3]; 4]) -> VideoFrame {
    let sw = (w / 4) as usize;
    let mut luma = vec![0u8; (w * h) as usize];
    for y in 0..h as usize {
        for x in 0..w as usize {
            luma[y * w as usize + x] = stripes[x / sw][0];
        }
    }
    let (cw, ch) = ((w / 2) as usize, (h / 2) as usize);
    let csw = sw / 2;
    let chroma_at = |cx: usize| stripes[cx / csw];
    let mut planes = vec![luma];
    if nv12 {
        let mut uv = Vec::with_capacity(cw * ch * 2);
        for _ in 0..ch {
            for cx in 0..cw {
                let [_, u, v] = chroma_at(cx);
                uv.push(u);
                uv.push(v);
            }
        }
        planes.push(uv);
    } else {
        let mut u_plane = Vec::with_capacity(cw * ch);
        let mut v_plane = Vec::with_capacity(cw * ch);
        for _ in 0..ch {
            for cx in 0..cw {
                let [_, u, v] = chroma_at(cx);
                u_plane.push(u);
                v_plane.push(v);
            }
        }
        planes.push(u_plane);
        planes.push(v_plane);
    }
    VideoFrame {
        ts_ms: 0.0,
        width: w,
        height: h,
        nv12,
        planes,
        ..Default::default()
    }
}

fn assert_pixel(img: &[u8], w: u32, x: u32, y: u32, expected: [i32; 3], ctx: &str) {
    let i = ((y * w + x) * 4) as usize;
    let p = [img[i], img[i + 1], img[i + 2], img[i + 3]];
    assert!(
        (p[0] as i32 - expected[0]).abs() <= 1
            && (p[1] as i32 - expected[1]).abs() <= 1
            && (p[2] as i32 - expected[2]).abs() <= 1,
        "{ctx}: pixel {p:?} at ({x},{y}), expected {expected:?}"
    );
}

#[test]
fn cover_crop_shows_middle_stripes_of_wide_frame() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };

    // 4 distinct vertical stripe colorings; the first reuses the known
    // mapping from same_size_chroma_format_transitions (126/90/180).
    let stripes = [
        [126u8, 90, 180],
        [64, 128, 128],
        [200, 128, 128],
        [100, 160, 90],
    ];
    let expected: Vec<[i32; 3]> = stripes
        .iter()
        .map(|&[y, u, v]| yuv_to_rgb(y, u, v))
        .collect();
    assert_eq!(expected[0], [221, 108, 48], "known YUV mapping drifted");
    for (i, a) in expected.iter().enumerate() {
        for b in &expected[i + 1..] {
            assert_ne!(a, b, "stripe colors {i} not distinct");
        }
    }

    // 2:1 frame + square target => cover scale is height-driven,
    // crop factor 0.5 horizontally: exactly the middle two stripes show.
    let (fw, fh) = (64u32, 32u32);
    let (tw, th) = (32u32, 32u32);
    let mid_y = th / 2;

    for nv12 in [false, true] {
        let frame = stripes_frame(fw, fh, nv12, stripes);
        let (texture, view) = offscreen_target(&gpu.device, tw, th);
        let target = Target {
            view: &view,
            width: tw,
            height: th,
        };
        let mut video = VideoRenderer::new(&gpu);

        // Stretch: stripe 1 at ~10% width, stripe 4 at ~90% width.
        video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, tw as f32, th as f32]);
        let img = readback_rgba8(&gpu, &texture, tw, th);
        assert_pixel(&img, tw, 3, mid_y, expected[0], "stretch 10%");
        assert_pixel(&img, tw, 28, mid_y, expected[3], "stretch 90%");

        // Cover: only middle stripes visible (crop factor 0.5).
        video.draw_cover(&gpu, &target, BG, &frame, [0.0, 0.0, tw as f32, th as f32]);
        let img = readback_rgba8(&gpu, &texture, tw, th);
        assert_pixel(&img, tw, 3, mid_y, expected[1], "cover 10%");
        assert_pixel(&img, tw, 28, mid_y, expected[2], "cover 90%");
        for x in 4..=10 {
            assert_pixel(&img, tw, x, mid_y, expected[1], "cover left run");
        }
        for x in 21..=27 {
            assert_pixel(&img, tw, x, mid_y, expected[2], "cover right run");
        }
    }
}

#[test]
fn cover_of_matching_aspect_equals_stretch() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (w, h) = (32u32, 32u32);
    let stripes = [
        [126u8, 90, 180],
        [64, 128, 128],
        [200, 128, 128],
        [100, 160, 90],
    ];
    let frame = stripes_frame(w, h, true, stripes);
    let (texture, view) = offscreen_target(&gpu.device, w, h);
    let target = Target {
        view: &view,
        width: w,
        height: h,
    };
    let mut video = VideoRenderer::new(&gpu);
    video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, w as f32, h as f32]);
    let stretched = readback_rgba8(&gpu, &texture, w, h);
    video.draw_cover(&gpu, &target, BG, &frame, [0.0, 0.0, w as f32, h as f32]);
    let covered = readback_rgba8(&gpu, &texture, w, h);
    assert_eq!(stretched, covered, "1:1 cover must be identical to stretch");
}

#[test]
fn odd_dimensions_upload_and_render_to_the_edge() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (w, h) = (33u32, 25u32);
    let (texture, view) = offscreen_target(&gpu.device, w, h);
    let target = Target {
        view: &view,
        width: w,
        height: h,
    };
    for nv12 in [false, true] {
        let chroma = 17 * 13;
        let mut planes = vec![vec![126; 33 * 25]];
        if nv12 {
            planes.push([90, 180].repeat(chroma));
        } else {
            planes.extend([vec![90; chroma], vec![180; chroma]]);
        }
        let frame = VideoFrame {
            ts_ms: 0.0,
            width: w,
            height: h,
            nv12,
            planes,
            ..Default::default()
        };
        let mut video = VideoRenderer::new(&gpu);
        video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, w as f32, h as f32]);
        let img = readback_rgba8(&gpu, &texture, w, h);
        let expected = yuv_to_rgb(126, 90, 180);
        assert_pixel(&img, w, 0, 0, expected, "first");
        assert_pixel(&img, w, w - 1, h - 1, expected, "last");
    }
}

/// Reference triples from the standards' 8-bit color tables, not computed
/// with the formula under test.
#[test]
fn reference_colors_for_each_matrix_and_range() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    use ColorMatrix::*;
    let (w, h) = (16u32, 16u32);
    let (texture, view) = offscreen_target(&gpu.device, w, h);
    let target = Target {
        view: &view,
        width: w,
        height: h,
    };
    let mut video = VideoRenderer::new(&gpu);
    for (matrix, full_range, yuv, rgb) in [
        (Bt709, false, [16, 128, 128], [0, 0, 0]),
        (Bt709, false, [235, 128, 128], [255, 255, 255]),
        (Bt709, false, [63, 102, 240], [255, 0, 0]),
        (Bt709, false, [173, 42, 26], [0, 255, 0]),
        (Bt709, false, [32, 240, 118], [0, 0, 255]),
        (Bt601, false, [235, 128, 128], [255, 255, 255]),
        (Bt601, false, [81, 90, 240], [255, 0, 0]),
        (Bt601, false, [145, 54, 34], [0, 255, 0]),
        (Bt601, false, [41, 240, 110], [0, 0, 255]),
        (Bt601, true, [0, 128, 128], [0, 0, 0]),
        (Bt601, true, [255, 128, 128], [255, 255, 255]),
        (Bt601, true, [76, 85, 255], [255, 0, 0]),
        (Bt2020, false, [235, 128, 128], [255, 255, 255]),
        (Bt2020, false, [74, 97, 240], [255, 0, 0]),
    ] {
        let mut frame = stripes_frame(w, h, false, [yuv; 4]);
        frame.matrix = matrix;
        frame.full_range = full_range;
        video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, 16.0, 16.0]);
        let img = readback_rgba8(&gpu, &texture, w, h);
        let i = ((8 * w + 8) * 4) as usize;
        for c in 0..3 {
            // The 8-bit table entries are rounded, hence up to 2 steps.
            let neutral = yuv[1] == 128 && yuv[2] == 128;
            let tolerance = if neutral { 1 } else { 2 };
            assert!(
                (img[i + c] as i32 - rgb[c]).abs() <= tolerance,
                "{matrix:?} full={full_range} {yuv:?}: {:?}, expected {rgb:?}",
                &img[i..i + 3]
            );
        }
    }
}

#[test]
fn cover_crop_respects_the_pixel_aspect() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let stripes = [
        [126u8, 90, 180],
        [64, 128, 128],
        [200, 128, 128],
        [100, 160, 90],
    ];
    let color = |i: usize| yuv_to_rgb(stripes[i][0], stripes[i][1], stripes[i][2]);
    // A square pixel grid shown 2:1 loses a quarter on each side of a square
    // target; with square pixels all four stripes stay visible.
    let (w, h) = (32u32, 32u32);
    let (texture, view) = offscreen_target(&gpu.device, w, h);
    let target = Target {
        view: &view,
        width: w,
        height: h,
    };
    let mut video = VideoRenderer::new(&gpu);
    for (aspect, left, right) in [(1.0, 0, 3), (2.0, 1, 2)] {
        let mut frame = stripes_frame(w, h, false, stripes);
        frame.pixel_aspect = aspect;
        video.draw_cover(&gpu, &target, BG, &frame, [0.0, 0.0, 32.0, 32.0]);
        let img = readback_rgba8(&gpu, &texture, w, h);
        assert_pixel(&img, w, 3, 16, color(left), "left");
        assert_pixel(&img, w, 28, 16, color(right), "right");
    }
}

/// The first picture of the test camera, drawn as a singer would see it.
fn camera_image(layout: Layout, mirrored: bool) -> Option<Vec<u8>> {
    let gpu = create_gpu()?;
    let (width, height) = (96, 48);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    let mut raw = TestPattern::new(width, height, layout).picture(0);
    raw.hd_colors = true;
    let frame = CameraPictures::new(mirrored).convert(raw).unwrap();
    let mut video = VideoRenderer::new(&gpu);
    // Twice, so that the textures are also used again.
    for _ in 0..2 {
        video.draw_cover(&gpu, &target, BG, &frame, [0.0, 0.0, 96.0, 48.0]);
    }
    Some(readback_rgba8(&gpu, &texture, width, height))
}

#[test]
fn camera_formats_show_the_same_picture_and_mirroring_swaps_the_sides() {
    let red = yuv_to_rgb(81, 90, 240);
    let gray = yuv_to_rgb(126, 128, 128);
    let blue = yuv_to_rgb(41, 240, 110);
    for layout in [Layout::Yuyv, Layout::Nv12] {
        for (mirrored, colors) in [(false, [red, gray, blue]), (true, [blue, gray, red])] {
            let Some(image) = camera_image(layout, mirrored) else {
                eprintln!("no GPU adapter - skipping");
                return;
            };
            for (x, color) in [16, 48, 80].into_iter().zip(colors) {
                let what = format!("{layout:?}, mirrored: {mirrored}");
                assert_pixel(&image, 96, x, 24, color, &what);
            }
        }
    }
}

#[test]
fn planar_half_chroma_has_a_row_for_every_line() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (width, height) = (32u32, 24u32);
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    // Another color in the lower half.
    let halves = |top: u8, bottom: u8| [vec![top; 16 * 12], vec![bottom; 16 * 12]].concat();
    let frame = VideoFrame {
        width,
        height,
        chroma: Chroma::Half,
        planes: vec![vec![126; 32 * 24], halves(90, 170), halves(180, 100)],
        ..Default::default()
    };
    let mut video = VideoRenderer::new(&gpu);
    video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, 32.0, 24.0]);
    let image = readback_rgba8(&gpu, &texture, width, height);
    assert_pixel(&image, width, 16, 4, yuv_to_rgb(126, 90, 180), "top");
    assert_pixel(&image, width, 16, 20, yuv_to_rgb(126, 170, 100), "bottom");
}

#[test]
fn a_picture_can_fill_stretch_or_show_as_a_whole() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let stripes = [
        [126u8, 90, 180],
        [64, 128, 128],
        [200, 128, 128],
        [100, 160, 90],
    ];
    let color = |i: usize| yuv_to_rgb(stripes[i][0], stripes[i][1], stripes[i][2]);
    // A picture of 2:1 in a square place of 32 pixels, 16 from the left.
    let frame = stripes_frame(64, 32, true, stripes);
    let (w, h) = (64u32, 32u32);
    let (texture, view) = offscreen_target(&gpu.device, w, h);
    let target = Target {
        view: &view,
        width: w,
        height: h,
    };
    let black = [0, 0, 0];
    let mut video = VideoRenderer::new(&gpu);
    for (fit, left, right, edge) in [
        (Fit::Cover, color(1), color(2), color(1)),
        (Fit::Stretch, color(0), color(3), color(0)),
        (Fit::Contain, color(0), color(3), black),
    ] {
        // Start with black everywhere.
        let dark = stripes_frame(64, 32, true, [[16, 128, 128]; 4]);
        video.draw(&gpu, &target, BG, &dark, [0.0, 0.0, 64.0, 32.0]);
        video.draw_fitted(&gpu, &target, &frame, [16.0, 0.0, 32.0, 32.0], fit, 1.0);
        let img = readback_rgba8(&gpu, &texture, w, h);
        let ctx = format!("{fit:?}");
        assert_pixel(&img, w, 19, 16, left, &ctx);
        assert_pixel(&img, w, 44, 16, right, &ctx);
        assert_pixel(&img, w, 19, 3, edge, &ctx);
        assert_pixel(&img, w, 8, 16, black, &ctx);
        assert_pixel(&img, w, 56, 16, black, &ctx);
    }
}
