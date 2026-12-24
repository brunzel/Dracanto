//! Offscreen render smoke tests. Skipped (with a log line) when no GPU
//! adapter is available (headless CI); run for real on any machine with a
//! GPU — they assert actual rasterized pixels via buffer readback.

use rsing_render::{
    create_gpu, offscreen_target, readback_rgba8, Color, DrawList, FontSpec, Renderer,
    TextRenderer, ACCENT, BG, BORDER,
};

struct TestGpu {
    renderer: Renderer,
    text: TextRenderer,
    width: u32,
    height: u32,
    texture: wgpu::Texture,
}

fn setup(width: u32, height: u32) -> Option<TestGpu> {
    let gpu = create_gpu()?;
    let texture_view = offscreen_target(&gpu.device, width, height);
    let renderer = Renderer::new(gpu);
    Some(TestGpu {
        renderer,
        text: TextRenderer::new(),
        width,
        height,
        texture: texture_view.0,
    })
}

impl TestGpu {
    fn begin_frame(&mut self) {
        let gpu = self.renderer.gpu();
        self.text.atlas.begin_frame(&gpu.device, &gpu.queue);
    }

    fn draw(&mut self, clear: Color, list: &DrawList) -> Vec<u8> {
        {
            let gpu = self.renderer.gpu();
            self.text.atlas.prepare(&gpu.device, &gpu.queue);
        }
        let view = self
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let target = rsing_render::Target {
            view: &view,
            width: self.width,
            height: self.height,
        };
        self.renderer
            .render(&mut self.text.atlas, &target, Some(clear), list);
        let gpu = self.renderer.gpu();
        readback_rgba8(gpu, &self.texture, self.width, self.height)
    }
}

fn pixel(img: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let i = ((y * width + x) * 4) as usize;
    [img[i], img[i + 1], img[i + 2], img[i + 3]]
}

#[test]
fn rounded_rect_pixels() {
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.rrect(8.0, 8.0, 48.0, 48.0, 8.0, ACCENT);
    let img = t.draw(BG, &list);

    let center = pixel(&img, 64, 32, 32);
    assert_eq!(center[0], 0xE0, "center red channel");
    assert_eq!(center[1], 0x78, "center green channel");
    assert_eq!(center[2], 0x56, "center blue channel");
    assert_eq!(center[3], 255, "center opaque");

    // Outside the rect: background (warm sand).
    let outside = pixel(&img, 64, 2, 2);
    assert_eq!(outside[0], 0xF0);
    assert_eq!(outside[1], 0xE8);

    // Sharp corner of a rounded rect: still background.
    let corner = pixel(&img, 64, 9, 9);
    assert_eq!(corner[0], 0xF0, "rounded corner shows background");
}

#[test]
fn shared_glow_is_visible_outside_its_source_shape() {
    let Some(mut t) = setup(96, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.glow_rrect(32.0, 24.0, 32.0, 16.0, 6.0, ACCENT, 1.0);
    list.rrect(32.0, 24.0, 32.0, 16.0, 6.0, ACCENT);
    let img = t.draw(BG, &list);

    let background = pixel(&img, 96, 2, 2);
    let glow = pixel(&img, 96, 28, 32);
    let source = pixel(&img, 96, 48, 32);
    assert_ne!(glow[..3], background[..3], "glow changes nearby pixels");
    assert_eq!(source[..3], [0xE0, 0x78, 0x56]);
}

#[test]
fn circle_and_border() {
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.circle(16.0, 16.0, 32.0, ACCENT);
    // Stroked ring around it (border color, no fill inside).
    list.rrect_stroke(2.0, 2.0, 60.0, 60.0, 30.0, 2.0, BORDER);
    let img = t.draw(Color::TRANSPARENT, &list);

    assert_eq!(pixel(&img, 64, 32, 32)[3], 255, "circle center");
    // Inside the stroked pill but outside the circle: empty.
    assert_eq!(pixel(&img, 64, 8, 32)[3], 0, "stroke has no fill");
    // On the stroke itself: border color.
    let stroke = pixel(&img, 64, 3, 32);
    assert_eq!(stroke[3], 255, "stroke present");
    assert_eq!(stroke[0], 0xDA, "stroke color");
    // Between stroke and circle: empty.
    assert_eq!(pixel(&img, 64, 8, 32)[3], 0);
}

#[test]
fn ring_arc_fraction() {
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    // Ring radius 20 centered at (32,32), thickness 4, 25% filled.
    list.ring_arc(12.0, 12.0, 40.0, 40.0, 4.0, 0.25, ACCENT);
    let img = t.draw(Color::TRANSPARENT, &list);

    // Top of the ring (12 o'clock) is inside the first quarter.
    let top = pixel(&img, 64, 32, 14);
    assert!(top[3] > 200, "top pixel alpha {:?}", top);
    // Left (9 o'clock) is at 75% of the ring: NOT filled at 25%.
    let left = pixel(&img, 64, 14, 32);
    assert_eq!(left[3], 0, "left pixel alpha {:?}", left);
    // Ring hole: center is empty.
    assert_eq!(pixel(&img, 64, 32, 32)[3], 0);
}

#[test]
fn triangle_and_ellipse_fill() {
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    // Right triangle with the right angle at (8,56).
    list.tri((8.0, 8.0), (8.0, 56.0), (56.0, 56.0), ACCENT);
    // Ellipse centered at (48,16), 24x16.
    list.ellipse(36.0, 8.0, 24.0, 16.0, rsing_render::SUCCESS);
    let img = t.draw(Color::TRANSPARENT, &list);

    // Inside the triangle near the right-angle corner: filled.
    let c = pixel(&img, 64, 12, 52);
    assert_eq!(c[3], 255, "triangle corner {:?}", c);
    assert_eq!((c[0], c[1], c[2]), (0xE0, 0x78, 0x56), "triangle color");
    // Above the hypotenuse (y < x), clear of the ellipse: empty.
    assert_eq!(pixel(&img, 64, 52, 30)[3], 0, "above hypotenuse");
    // Ellipse center: filled; outside the ellipse but in its bbox: empty.
    let e = pixel(&img, 64, 48, 16);
    assert_eq!(e[3], 255, "ellipse center {:?}", e);
    assert_eq!((e[0], e[1], e[2]), (0x7B, 0xA8, 0x8F), "ellipse color");
    assert_eq!(pixel(&img, 64, 37, 9)[3], 0, "ellipse corner empty");
}

#[test]
fn flat_ellipse_has_a_soft_edge() {
    let Some(mut t) = setup(256, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    // The proportions of Canti's contact shadow.
    let mut list = DrawList::new();
    list.ellipse(8.0, 12.0, 240.0, 40.0, Color::WHITE);
    let img = t.draw(Color::TRANSPARENT, &list);
    // Every column crosses the outline twice; a hard edge has no partial pixels.
    let soft = (16..240)
        .filter(|&x| (0..64).any(|y| (16..240).contains(&pixel(&img, 256, x, y)[3])))
        .count();
    assert!(soft > 200, "only {soft} of 224 columns are antialiased");
    assert_eq!(pixel(&img, 256, 128, 32)[3], 255);
    assert_eq!(pixel(&img, 256, 128, 10)[3], 0);
}

#[test]
fn image_rounded_and_alpha() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    // 8x8 opaque red source.
    let data = rsing_render::image::ImageData {
        width: 8,
        height: 8,
        rgba: [255u8, 0, 0, 255].repeat(64),
    };
    let texture = rsing_render::ImageTexture::from_rgba8(&gpu, &data);
    let (width, height) = (32u32, 32u32);
    let (texture_out, view) = rsing_render::offscreen_target(&gpu.device, width, height);
    let target = rsing_render::Target {
        view: &view,
        width,
        height,
    };
    let mut imrenderer = rsing_render::ImageRenderer::new(rsing_render::Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let items = [rsing_render::ImageDraw {
        texture: &texture,
        rect: [4.0, 4.0, 24.0, 24.0],
        radius: 12.0, // fully rounded: corners must be empty
        alpha: 0.5,
    }];
    imrenderer.draw(&target, Some(rsing_render::BG), &items);
    let img = rsing_render::readback_rgba8(&gpu, &texture_out, width, height);
    let px = |x: u32, y: u32| {
        let i = ((y * width + x) * 4) as usize;
        [img[i], img[i + 1], img[i + 2], img[i + 3]]
    };
    // Center: 50% red over BG.
    let c = px(16, 16);
    assert_eq!(c[3], 255);
    assert!(c[0] > 200 && c[1] < 160 && c[2] < 160, "center {c:?}");
    // Corner of the rect: rounded away -> pure BG.
    let corner = px(5, 5);
    assert_eq!(corner, [0xF0, 0xE8, 0xDD, 255], "corner {corner:?}");
}

#[test]
fn vertical_fade_gradient() {
    let Some(mut t) = setup(8, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    // Semi-transparent color: the mixed value IS the final alpha. Multiplying
    // it by the color's alpha again would square it (top 100 instead of 160).
    let col = Color::rgba8(0xE0, 0x78, 0x56, 160);
    let mut list = DrawList::new();
    list.vfade(0.0, 0.0, 8.0, 64.0, col, 0.0);
    let img = t.draw(Color::TRANSPARENT, &list);
    let top = pixel(&img, 8, 4, 1)[3];
    let mid = pixel(&img, 8, 4, 32)[3];
    let bottom = pixel(&img, 8, 4, 62)[3];
    assert!(
        (155..=160).contains(&top),
        "top alpha == color.a, got {top}"
    );
    assert!((70..=90).contains(&mid), "mid alpha {mid}");
    assert!(bottom <= 8, "bottom alpha {bottom}");
}

#[test]
fn vertical_fade_up_flips_direction() {
    let Some(mut t) = setup(8, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let col = Color::rgba8(0xE0, 0x78, 0x56, 160);
    let mut list = DrawList::new();
    list.vfade_up(0.0, 0.0, 8.0, 64.0, col, 0.0);
    let img = t.draw(Color::TRANSPARENT, &list);
    let top = pixel(&img, 8, 4, 1)[3];
    let mid = pixel(&img, 8, 4, 32)[3];
    let bottom = pixel(&img, 8, 4, 62)[3];
    assert!(top <= 8, "faded-out end is at the top, got {top}");
    assert!((70..=90).contains(&mid), "mid alpha {mid}");
    assert!(
        (155..=160).contains(&bottom),
        "bottom alpha == color.a, got {bottom}"
    );
}

#[test]
fn text_renders_and_measures() {
    let Some(mut t) = setup(128, 48) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    t.begin_frame();
    let gpu = t.renderer.gpu();
    let mut list = DrawList::new();
    let (w, h) = t.text.draw(
        &gpu.device,
        &gpu.queue,
        &mut list,
        8.0,
        8.0,
        "Hamburgefonstiv",
        FontSpec::heading(24.0),
        Color::BLACK,
        None,
    );
    assert!(w > 100.0, "measured width {w}");
    assert!(h >= 24.0, "measured height {h}");

    let img = t.draw(BG, &list);
    // Some dark glyph pixels exist over the sand background.
    let dark: usize = img.chunks_exact(4).filter(|p| p[0] < 0x80).count();
    assert!(dark > 20, "expected glyph pixels, got {dark}");

    // Empty text measures zero width.
    let (w0, _) = t.text.measure("", FontSpec::body(16.0), None);
    assert_eq!(w0, 0.0);
}

#[test]
fn text_pixels_match_cosmic_and_survive_cached_frames() {
    let Some(mut t) = setup(256, 160) else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let font = FontSpec::body(28.0);
    let samples = [(12, 8, "Ag"), (112, 12, "Wj"), (20, 72, "pq\n\u{c9}H")];
    let mut reference = vec![0u8; (t.width * t.height) as usize];
    let mut buffer = cosmic_text::Buffer::new(
        &mut t.text.font_system,
        cosmic_text::Metrics::new(font.size, font.size * 1.25),
    );
    let attrs = cosmic_text::Attrs::new()
        .family(cosmic_text::Family::Name(font.family.family_name()))
        .weight(cosmic_text::Weight(font.weight.value()));
    for (x, y, text) in samples {
        buffer.set_text(
            &mut t.text.font_system,
            text,
            &attrs,
            cosmic_text::Shaping::Advanced,
            None,
        );
        buffer.shape_until_scroll(&mut t.text.font_system, false);
        buffer.draw(
            &mut t.text.font_system,
            &mut t.text.swash,
            cosmic_text::Color::rgb(255, 255, 255),
            |px, py, w, h, color| {
                assert_eq!((w, h), (1, 1));
                let (px, py) = (px + x, py + y);
                assert!((0..256).contains(&px) && (0..160).contains(&py));
                let dst = &mut reference[(py * 256 + px) as usize];
                *dst = (color.a() as f32 + *dst as f32 * (1.0 - color.a() as f32 / 255.0)).round()
                    as u8;
            },
        );
    }
    // Each separated sample must contain substantial coverage, not just one
    // surviving glyph somewhere in the target.
    for (x, y, _) in samples {
        let count = (y..y + 76)
            .flat_map(|py| (x..x + 64).map(move |px| (py * 256 + px) as usize))
            .filter(|&i| reference[i] > 128)
            .count();
        assert!(count > 100, "missing CPU reference at ({x}, {y}): {count}");
    }

    let mut first_frame = Vec::new();
    for frame in 0..3 {
        t.begin_frame();
        let mut list = DrawList::new();
        let gpu = t.renderer.gpu();
        for (x, y, text) in samples {
            t.text.draw(
                &gpu.device,
                &gpu.queue,
                &mut list,
                x as f32,
                y as f32,
                text,
                font,
                Color::WHITE,
                None,
            );
        }
        if frame == 2 {
            t.text.draw(
                &gpu.device,
                &gpu.queue,
                &mut list,
                208.0,
                104.0,
                "Z",
                font,
                Color::WHITE,
                None,
            );
        }
        assert!(list.items.len() >= 8);
        assert!(list.items[1].aux[0] > 0.0, "exercise nonzero atlas x");
        let image = t.draw(Color::TRANSPARENT, &list);
        for y in 0..160 {
            for x in 0..200 {
                let expected = reference[(y * 256 + x) as usize];
                let actual = pixel(&image, 256, x, y);
                for channel in actual {
                    assert!(
                        channel.abs_diff(expected) <= 1,
                        "frame {frame}, ({x}, {y}): {actual:?}, cosmic coverage {expected}"
                    );
                }
            }
        }
        if frame == 0 {
            first_frame = image;
        } else if frame == 1 {
            assert_eq!(image, first_frame, "cached frame must be pixel-identical");
        } else {
            let count = (104..150)
                .flat_map(|y| (208..250).map(move |x| (x, y)))
                .filter(|&(x, y)| pixel(&image, 256, x, y)[3] > 128)
                .count();
            assert!(count > 50, "new glyph missing from cached frame: {count}");
        }
    }
}

#[test]
fn text_wrap_respects_max_width() {
    let Some(mut t) = setup(8, 8) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let (w, h1) = t.text.measure("aaaa bbbb cccc", FontSpec::body(16.0), None);
    let (_, h2) = t
        .text
        .measure("aaaa bbbb cccc", FontSpec::body(16.0), Some(60.0));
    assert!(w > 60.0);
    assert!(h2 > h1, "wrapped text is taller: {h1} vs {h2}");
}

#[test]
fn line_primitive_pixels() {
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    // Horizontal segment, thickness 4.
    list.line(8.0, 16.0, 56.0, 16.0, 4.0, ACCENT);
    // Diagonal segment, thickness 3 (passes through (32, 40)).
    list.line(8.0, 24.0, 56.0, 56.0, 3.0, ACCENT);
    let img = t.draw(Color::TRANSPARENT, &list);

    // On-path: fully covered (round caps include the interior).
    let on_h = pixel(&img, 64, 32, 16);
    assert_eq!(on_h[3], 255, "horizontal on-path alpha {:?}", on_h);
    let on_d = pixel(&img, 64, 32, 40);
    assert!(on_d[3] > 200, "diagonal on-path alpha {:?}", on_d);

    // Off-path: nothing (no fill leak from the padded bounding box).
    assert_eq!(pixel(&img, 64, 32, 4)[3], 0, "above horizontal line");
    assert_eq!(pixel(&img, 64, 32, 24)[3], 0, "above diagonal line");
    assert_eq!(pixel(&img, 64, 56, 24)[3], 0, "right of diagonal line");
}

#[test]
fn draw_clipped_skips_and_crops_glyphs() {
    let Some(mut t) = setup(256, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    t.begin_frame();
    let font = FontSpec::heading(32.0);

    // Fully inside the clip: visible.
    let mut inside = DrawList::new();
    let (w, h) = {
        let gpu = t.renderer.gpu();
        t.text.draw_clipped(
            &gpu.device,
            &gpu.queue,
            &mut inside,
            4.0,
            8.0,
            "Hay",
            font,
            Color::BLACK,
            (0.0, 100.0),
        )
    };
    assert!(w > 0.0 && h >= 32.0, "laid-out size ({w}, {h})");
    assert!(!inside.items.is_empty());
    let img = t.draw(BG, &inside);
    let dark = img.chunks_exact(4).filter(|p| p[0] < 0x80).count();
    assert!(dark > 20, "text left of clip must be visible: {dark}");

    // Fully right of the clip: skipped entirely.
    let mut outside = DrawList::new();
    {
        let gpu = t.renderer.gpu();
        t.text.draw_clipped(
            &gpu.device,
            &gpu.queue,
            &mut outside,
            110.0,
            8.0,
            "Hay",
            font,
            Color::BLACK,
            (0.0, 100.0),
        );
    }
    assert!(
        outside.items.is_empty(),
        "glyphs fully right of the clip are skipped"
    );

    // A glyph straddling the clip edge is cropped with proportional UVs.
    let mut full = DrawList::new();
    {
        let gpu = t.renderer.gpu();
        t.text.draw(
            &gpu.device,
            &gpu.queue,
            &mut full,
            40.0,
            8.0,
            "H",
            font,
            Color::BLACK,
            None,
        );
    }
    assert_eq!(full.items.len(), 1);
    let [gx, _, gw, _] = full.items[0].pos_size;
    let full_uv = full.items[0].aux;
    let clip_r = (gx + gw * 0.5).floor();
    let mut clipped = DrawList::new();
    {
        let gpu = t.renderer.gpu();
        t.text.draw_clipped(
            &gpu.device,
            &gpu.queue,
            &mut clipped,
            40.0,
            8.0,
            "H",
            font,
            Color::BLACK,
            (0.0, clip_r),
        );
    }
    assert_eq!(clipped.items.len(), 1, "straddling glyph is kept");
    let [cx, _, cw, _] = clipped.items[0].pos_size;
    let cuv = clipped.items[0].aux;
    assert_eq!(cx, gx, "left edge unchanged");
    assert!(
        (cw - (clip_r - gx)).abs() < 0.01,
        "width cropped to the clip"
    );
    assert!(
        (cuv[0] - full_uv[0]).abs() < 1e-6 && (cuv[2] - full_uv[2] * (cw / gw)).abs() < 1e-6,
        "atlas uv cropped proportionally: {cuv:?} vs {full_uv:?}"
    );

    // Rasterized: ink up to the clip edge, nothing past it (the uncropped
    // glyph would have ink there).
    let img = t.draw(BG, &clipped);
    let clip_x = clip_r as u32;
    let left_ink = (0..64u32)
        .flat_map(|y| (clip_x.saturating_sub(3)..clip_x).map(move |i| (i, y)))
        .filter(|&(i, y)| pixel(&img, 256, i, y)[0] < 0x80)
        .count();
    assert!(left_ink > 0, "partial glyph has ink at the clip edge");
    let right_ink = (0..64u32)
        .flat_map(|y| (clip_x + 2..250).map(move |i| (i, y)))
        .filter(|&(i, y)| pixel(&img, 256, i, y)[0] < 0x80)
        .count();
    assert_eq!(right_ink, 0, "no ink past the clip edge");

    // Left clip edge: glyphs fully left of it are skipped, straddlers crop.
    let mut left_clipped = DrawList::new();
    {
        let gpu = t.renderer.gpu();
        t.text.draw_clipped(
            &gpu.device,
            &gpu.queue,
            &mut left_clipped,
            40.0,
            8.0,
            "H",
            font,
            Color::BLACK,
            (gx + gw * 0.5, 1000.0),
        );
    }
    assert_eq!(left_clipped.items.len(), 1);
    let [lx, _, lw, _] = left_clipped.items[0].pos_size;
    assert_eq!(lx, gx + gw * 0.5, "left edge cropped at clip.0");
    assert!((lw - (gx + gw - lx)).abs() < 0.01, "left-cropped width");
}

#[test]
fn starlight_gradient_and_concave_star_have_clean_pixels() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping Starlight pixels");
        return;
    };
    let (texture, view) = rsing_render::offscreen_target(&gpu.device, 128, 64);
    let target = rsing_render::Target {
        view: &view,
        width: 128,
        height: 64,
    };
    let mut renderer = rsing_render::Renderer::new(gpu);
    let mut atlas = rsing_render::text::GlyphAtlas::new();
    let mut list = rsing_render::DrawList::new();
    list.gradient(
        0.0,
        0.0,
        64.0,
        64.0,
        10.0,
        rsing_render::Color::rgb8(255, 0, 0),
        rsing_render::Color::rgb8(0, 0, 255),
        true,
    );
    list.star(65.0, 1.0, 62.0, 5, 0.45, 0.0, rsing_render::Color::WHITE);
    renderer.render(&mut atlas, &target, Some(rsing_render::Color::BLACK), &list);
    let pixels = rsing_render::readback_rgba8(renderer.gpu(), &texture, 128, 64);
    let pixel = |x: usize, y: usize| &pixels[(y * 128 + x) * 4..(y * 128 + x) * 4 + 4];
    assert!(pixel(8, 32)[0] > 210 && pixel(55, 32)[2] > 210);
    assert_eq!(pixel(0, 0), &[0, 0, 0, 255]);
    // Every pixel in the center is fully covered: no triangle-fan seams.
    for y in 28..36 {
        for x in 92..100 {
            assert!(pixel(x, y)[0] > 245, "star seam at {x},{y}");
        }
    }
    assert!(pixel(96, 6)[0] > 200, "top point");
    assert_eq!(pixel(67, 5), &[0, 0, 0, 255], "outside stays clear");
}

#[test]
fn clipping_crops_shapes_glows_and_trace_caps_without_changing_geometry() {
    let Some(mut t) = setup(96, 64) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.glow_rrect(0.0, 10.0, 96.0, 12.0, 6.0, Color::WHITE, 0.8);
    list.gradient(0.0, 10.0, 96.0, 12.0, 6.0, Color::WHITE, Color::BLACK, true);
    list.line(16.0, 40.0, 80.0, 40.0, 6.0, Color::WHITE);
    list.circle(11.0, 35.0, 10.0, Color::WHITE);
    list.circle(75.0, 35.0, 10.0, Color::WHITE);
    let original = t.draw(Color::BLACK, &list);
    list.clip_since(0, rsing_render::Rect::new(16.0, 0.0, 64.0, 64.0));
    let clipped = t.draw(Color::BLACK, &list);
    for y in 0..64 {
        for x in 0..96 {
            let actual = pixel(&clipped, 96, x, y);
            if (16..80).contains(&x) {
                assert_eq!(actual, pixel(&original, 96, x, y));
            } else {
                assert_eq!(actual, [0, 0, 0, 255], "outside at {x},{y}");
            }
        }
    }
    // Later UI and concatenated draw lists retain their own bounds.
    list.rrect(0.0, 50.0, 8.0, 8.0, 0.0, Color::WHITE);
    let mut combined = DrawList::new();
    combined.items.extend(list.items);
    let image = t.draw(Color::BLACK, &combined);
    assert_eq!(pixel(&image, 96, 4, 54), [255, 255, 255, 255]);
    assert_eq!(pixel(&image, 96, 12, 40), [0, 0, 0, 255]);
}

#[test]
fn glow_fades_continuously_without_layer_boundaries() {
    let Some(mut t) = setup(512, 256) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.glow_rrect(160.0, 80.0, 256.0, 96.0, 64.0, Color::WHITE, 1.0);
    let image = t.draw(Color::BLACK, &list);
    let ramp: Vec<u8> = (65..160).map(|x| pixel(&image, 512, x, 128)[0]).collect();
    let levels: std::collections::HashSet<_> = ramp.iter().copied().collect();
    assert!(
        levels.len() > 45,
        "continuous ramp: {} levels",
        levels.len()
    );
    assert!(
        ramp.windows(2).all(|p| p[0].abs_diff(p[1]) <= 3),
        "no abrupt rings"
    );
    assert_eq!(pixel(&image, 512, 60, 128), [0, 0, 0, 255]);
    assert!(pixel(&image, 512, 160, 128)[0] >= 75);
    // Repeated frames keep dithering fixed instead of introducing shimmer.
    assert_eq!(image, t.draw(Color::BLACK, &list));
    list.clear();
    list.circle_glow(160.0, 80.0, 96.0, Color::WHITE, 0.0);
    assert!(t
        .draw(Color::BLACK, &list)
        .chunks_exact(4)
        .all(|p| p == [0, 0, 0, 255]));
}

#[test]
fn circle_stroke_preserves_outer_edges_on_all_four_sides() {
    let Some(mut t) = setup(128, 128) else {
        eprintln!("no GPU adapter — skipping");
        return;
    };
    let mut list = DrawList::new();
    list.circle_stroke(32.0, 32.0, 64.0, 3.0, Color::WHITE);
    let image = t.draw(Color::BLACK, &list);
    for (x, y) in [(30, 64), (97, 64), (64, 30), (64, 97)] {
        assert!(pixel(&image, 128, x, y)[0] > 200, "outer stroke at {x},{y}");
    }
    for (x, y) in [(27, 64), (100, 64), (64, 27), (64, 100), (64, 64)] {
        assert_eq!(pixel(&image, 128, x, y), [0, 0, 0, 255]);
    }
}

#[test]
fn soft_beam_feather_and_bounds() {
    let mut list = DrawList::new();
    list.soft_beam([32., 4.], [32., 60.], 40., Color::WHITE);
    assert_eq!(list.items.len(), 1);
    list.soft_beam([0., 0.], [0., 0.], 20., Color::WHITE);
    assert_eq!(list.items.len(), 1);
    let Some(mut t) = setup(64, 64) else {
        eprintln!("no GPU adapter — beam pixels unverified");
        return;
    };
    let img = t.draw(Color::BLACK, &list);
    assert!(pixel(&img, 64, 32, 32)[0] > pixel(&img, 64, 44, 32)[0]);
    assert_eq!(pixel(&img, 64, 2, 32)[0], 0);
    assert_eq!(pixel(&img, 64, 32, 63)[0], 0);
}
