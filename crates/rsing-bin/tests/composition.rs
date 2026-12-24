//! Exercise the application's video -> UI composition on the same target.

use rsing_render::text::GlyphAtlas;
use rsing_render::{
    create_gpu, offscreen_target, readback_rgba8, Color, DrawList, Renderer, Target, BG,
};
use rsing_video::{VideoFrame, VideoRenderer};

#[test]
fn ui_preserves_video_and_blends_over_it() {
    let Some(gpu) = create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let (width, height) = (64, 48);
    let frame = VideoFrame {
        ts_ms: 0.0,
        width,
        height,
        nv12: true,
        planes: vec![vec![126; 64 * 48], [90, 180].repeat(32 * 24)],
        ..Default::default()
    };
    let (texture, view) = offscreen_target(&gpu.device, width, height);
    let target = Target {
        view: &view,
        width,
        height,
    };
    let mut video = VideoRenderer::new(&gpu);
    video.draw(&gpu, &target, BG, &frame, [0.0, 0.0, 64.0, 48.0]);
    let background = readback_rgba8(&gpu, &texture, width, height);
    assert!(background[0] > 150 && background[2] < 80);

    let mut renderer = Renderer::new(gpu);
    let mut atlas = GlyphAtlas::new();
    let mut list = DrawList::new();
    renderer.render(&mut atlas, &target, None, &list);
    assert_eq!(
        readback_rgba8(renderer.gpu(), &texture, width, height),
        background
    );

    list.rrect(8.0, 8.0, 16.0, 16.0, 0.0, Color::WHITE);
    list.rrect(32.0, 8.0, 16.0, 16.0, 0.0, Color::BLACK.with_alpha(0.5));
    renderer.render(&mut atlas, &target, None, &list);
    let image = readback_rgba8(renderer.gpu(), &texture, width, height);
    for y in 0..height {
        for x in 0..width {
            let i = ((y * width + x) * 4) as usize;
            let pixel = &image[i..i + 4];
            // Rounded-rectangle SDF edges are antialiased, even at radius zero.
            if ((8..24).contains(&x) || (32..48).contains(&x))
                && (8..24).contains(&y)
                && ([8, 23, 32, 47].contains(&x) || [8, 23].contains(&y))
            {
                continue;
            }
            if (8..24).contains(&x) && (8..24).contains(&y) {
                assert_eq!(pixel, &[255; 4]);
            } else if (32..48).contains(&x) && (8..24).contains(&y) {
                for c in 0..3 {
                    assert!(pixel[c].abs_diff(background[i + c] / 2) <= 1);
                }
                assert_eq!(pixel[3], 255);
            } else {
                assert_eq!(pixel, &background[i..i + 4], "background at ({x}, {y})");
            }
        }
    }

    // Transparent clear remains distinct from preserving an existing pass.
    renderer.render(
        &mut atlas,
        &target,
        Some(Color::TRANSPARENT),
        &DrawList::new(),
    );
    assert!(readback_rgba8(renderer.gpu(), &texture, width, height)
        .iter()
        .all(|&c| c == 0));
}
