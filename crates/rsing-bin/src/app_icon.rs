//! The app icon: Canti singing in front of the mirror ball, rendered from the
//! bundled model. The files in `packaging/icons` are generated, never drawn:
//!
//! `cargo test --release -p rsing-bin export_app_icon -- --ignored`
use rsing_render::{
    scene3d::{Asset, ClipMetadata, Playback, SceneRenderer, MASCOT_FLOOR},
    *,
};
use std::path::PathBuf;

/// Side of the rendered square before it is masked and scaled down.
const ART: u32 = 2048;

/// Framing of one picture; lengths are fractions of the square.
struct Picture {
    /// Model units covered by the square: smaller is closer.
    span: f32,
    /// Where the middle of his head (model height 2.95) is.
    center: [f32; 2],
    ball: bool,
}
const LARGE: Picture = Picture {
    span: 2.95,
    center: [0.5, 0.53],
    ball: true,
};
/// Up to 48 px only the face stays readable.
const SMALL: Picture = Picture {
    span: 2.35,
    center: [0.5, 0.54],
    ball: false,
};

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../packaging/icons")
}

fn paint(gpu: &Gpu, asset: &Asset, picture: &Picture) -> Vec<u8> {
    let t = ART as f32;
    let violet = Color::rgb8(0x74, 0x50, 0xE0);
    let night = Color::rgb8(0x1B, 0x12, 0x38);
    let mut list = DrawList::new();
    list.gradient(0., 0., t, t, 0., violet, night, false);
    if picture.ball {
        rsing_ui::starlight::disco_ball(&mut list, t * 0.5, t * 0.47, t * 0.47, 1250.);
        // Quiet the mirrors, so horns and face stand out.
        let veil = Color::rgb8(0x4A, 0x2F, 0xA8);
        list.gradient(
            0.,
            0.,
            t,
            t,
            0.,
            veil.with_alpha(0.35),
            night.with_alpha(0.35),
            false,
        );
    }
    let rose = Color::rgb8(0xFF, 0x7F, 0xB8);
    list.soft_light(t * 0.1, t * 0.05, t * 0.8, t * 0.8, rose.with_alpha(0.35));
    let (texture, view) = offscreen_target(&gpu.device, ART, ART);
    let target = Target {
        view: &view,
        width: ART,
        height: ART,
    };
    let mut renderer = Renderer::new(Gpu {
        instance: gpu.instance.clone(),
        adapter: gpu.adapter.clone(),
        device: gpu.device.clone(),
        queue: gpu.queue.clone(),
    });
    let mut text = TextRenderer::new();
    renderer.render(&mut text.atlas, &target, Some(BG), &list);
    // The last pose of the count-in: big eyes, open mouth, microphone up.
    let clip = asset.clips.iter().position(|c| c.name == "count").unwrap();
    let metadata = include_bytes!("../../../assets/models/plush_dragon/clips.json");
    let mut player = Playback::new(asset, ClipMetadata::load(metadata, asset).unwrap());
    player.select(asset, clip);
    player.synchronize(asset, 2.97);
    let unit = t / picture.span;
    let size = unit * 6.;
    let floor = t * picture.center[1] + unit * 2.95;
    let rect = Rect::new(
        t * picture.center[0] - size,
        floor - size * MASCOT_FLOOR,
        size * 2.,
        size,
    );
    SceneRenderer::new(gpu, wgpu::TextureFormat::Rgba8Unorm, asset)
        .unwrap()
        .draw_mascot(gpu, &target, rect, asset, &player, -1.2, None);
    readback_rgba8(gpu, &texture, ART, ART)
}

/// Distance from the edge of a centered rounded square, negative inside.
fn edge(x: f32, y: f32, half: f32) -> f32 {
    let radius = half * 0.45;
    let q = [x.abs() - half + radius, y.abs() - half + radius];
    q[0].max(0.).hypot(q[1].max(0.)) + q[0].max(q[1]).min(0.) - radius
}

/// Scale the art to a rounded tile covering `tile` of a `size` px icon.
fn icon(art: &[u8], size: u32, tile: f32, shadow: bool) -> Vec<u8> {
    const GRID: u32 = 8;
    let side = size as f32;
    let half = side * tile * 0.5;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for py in 0..size {
        for px in 0..size {
            let mut sum = [0f32; 4];
            for i in 0..GRID * GRID {
                let at = |p: u32, i: u32| p as f32 + (i as f32 + 0.5) / GRID as f32 - side * 0.5;
                let (x, y) = (at(px, i % GRID), at(py, i / GRID));
                if edge(x, y, half) <= 0. {
                    let source = |v: f32| {
                        (((v / half * 0.5 + 0.5) * ART as f32) as u32).min(ART - 1) as usize
                    };
                    let p = (source(y) * ART as usize + source(x)) * 4;
                    for c in 0..3 {
                        sum[c] += art[p + c] as f32;
                    }
                    sum[3] += 1.;
                } else if shadow {
                    let d = edge(x, y - side * 0.01, half) / (side * 0.045);
                    sum[3] += 0.32 * (1. - d.clamp(0., 1.)).powi(2);
                }
            }
            let alpha = sum[3];
            let color = |v: f32| if alpha > 0. { v / alpha } else { 0. };
            out.extend([
                color(sum[0]).round() as u8,
                color(sum[1]).round() as u8,
                color(sum[2]).round() as u8,
                (alpha / (GRID * GRID) as f32 * 255.).round() as u8,
            ]);
        }
    }
    out
}

/// Apple's container: a big-endian type, length and PNG per size.
///
/// It has no 16 and 32 px pictures: macOS puts a gray plate behind those and
/// scales the larger ones down cleanly.
fn icns(png: &dyn Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let mut body = Vec::new();
    // Each size once plainly and, where Apple defines it, once as "@2x".
    for (kind, size) in [
        (b"ic12", 64),
        (b"ic07", 128),
        (b"ic08", 256),
        (b"ic13", 256),
        (b"ic09", 512),
        (b"ic14", 512),
        (b"ic10", 1024),
    ] {
        let data = png(size);
        body.extend(kind);
        body.extend((data.len() as u32 + 8).to_be_bytes());
        body.extend(data);
    }
    let mut out = b"icns".to_vec();
    out.extend((body.len() as u32 + 8).to_be_bytes());
    out.extend(body);
    out
}

/// Side of `Dracanto.png`, the icon of the running window.
const WINDOW_ICON: u32 = 128;

const ICO_SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Windows' container with PNG images (supported since Vista).
fn ico(png: &dyn Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let images = ICO_SIZES.map(|size| (size, png(size)));
    let mut out = vec![0, 0, 1, 0, images.len() as u8, 0];
    let mut offset = 6 + 16 * images.len();
    for (size, data) in &images {
        // 0 stands for 256; then no palette, one plane, 32 bits per pixel.
        out.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend((offset as u32).to_le_bytes());
        offset += data.len();
    }
    for (_, data) in &images {
        out.extend(data);
    }
    out
}

#[test]
#[ignore = "writes packaging/icons; needs a GPU"]
fn export_app_icon() {
    let asset = Asset::load(include_bytes!(
        "../../../assets/models/plush_dragon/dragon.glb"
    ))
    .unwrap();
    set_active_palette(palette_for("starlight", "main_menu"));
    let gpu = create_gpu().expect("GPU required to render the icon");
    let large = paint(&gpu, &asset, &LARGE);
    let small = paint(&gpu, &asset, &SMALL);
    let temporary = tempfile::tempdir().unwrap();
    let png = |size: u32, rgba: &[u8]| {
        let path = temporary.path().join("icon.png");
        save_rgba8_png(&path, size, size, rgba).unwrap();
        std::fs::read(&path).unwrap()
    };
    let art = |size: u32| if size <= 48 { &small } else { &large };
    // macOS expects its icon grid: an 824 px tile and a shadow in 1024 px.
    let mac = |size: u32| png(size, &icon(&large, size, 824. / 1024., true));
    let windows = |size: u32| png(size, &icon(art(size), size, 1., false));
    let folder = folder();
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("Dracanto.icns"), icns(&mac)).unwrap();
    std::fs::write(folder.join("Dracanto.ico"), ico(&windows)).unwrap();
    // Title bars and task bars always show it small: use the close-up.
    let window = png(WINDOW_ICON, &icon(&small, WINDOW_ICON, 1., false));
    std::fs::write(folder.join("Dracanto.png"), window).unwrap();
}

/// The committed files are complete and the packages refer to them.
#[test]
fn packaged_icons_are_complete() {
    let read = |name: &str| std::fs::read(folder().join(name)).unwrap();
    let tile = decode_image_rgba8(&read("Dracanto.png")).unwrap();
    assert_eq!((tile.width, tile.height), (WINDOW_ICON, WINDOW_ICON));
    let alpha = |x: u32, y: u32| tile.rgba[((y * WINDOW_ICON + x) * 4 + 3) as usize];
    assert_eq!(alpha(0, 0), 0, "transparent corner");
    assert_eq!(alpha(WINDOW_ICON / 2, WINDOW_ICON / 2), 255);

    let icns = read("Dracanto.icns");
    let length = |at: usize| u32::from_be_bytes(icns[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!((&icns[..4], length(4)), (&b"icns"[..], icns.len()));
    let mut sizes = Vec::new();
    let mut at = 8;
    while at < icns.len() {
        let end = at + length(at + 4);
        sizes.push(decode_image_rgba8(&icns[at + 8..end]).unwrap().width);
        at = end;
    }
    sizes.dedup();
    assert_eq!(sizes, [64, 128, 256, 512, 1024]);

    let ico = read("Dracanto.ico");
    let number = |at: usize| u32::from_le_bytes(ico[at..at + 4].try_into().unwrap()) as usize;
    assert_eq!(ico[..6], [0, 0, 1, 0, ICO_SIZES.len() as u8, 0]);
    for (i, size) in ICO_SIZES.into_iter().enumerate() {
        let (length, start) = (number(6 + i * 16 + 8), number(6 + i * 16 + 12));
        let image = decode_image_rgba8(&ico[start..start + length]).unwrap();
        assert_eq!((image.width, image.height), (size, size));
    }
    let plist = include_str!("../../../packaging/macos/Info.plist");
    assert!(plist.contains("<key>CFBundleIconFile</key>\n    <string>Dracanto</string>"));
    let resources = include_str!("../../../packaging/windows/Dracanto.rc");
    assert!(resources.contains("1 ICON \"Dracanto.ico\""));
}
