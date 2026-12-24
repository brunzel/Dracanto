//! macOS zero-copy path: VideoToolbox surfaces reach the shader without a
//! copy and show the same picture as the software decoder. Clips come from the
//! ffmpeg CLI; without it, a GPU or a hardware decoder the tests skip.

use crate::{VideoDecoder, VideoFrame, VideoRenderer};
use rsing_render::{offscreen_target, readback_rgba8, Gpu, Target, BG};
use std::path::{Path, PathBuf};

const SIZE: (u32, u32) = (320, 180);
const RECT: [f32; 4] = [0.0, 0.0, 320.0, 180.0];

fn clip(dir: &Path, name: &str, size: &str, args: &[&str]) -> Option<PathBuf> {
    let out = dir.join(name);
    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i"])
        .arg(format!("testsrc2=size={size}:rate=30:duration=2"))
        .args(["-c:v", "libx264", "-crf", "12"])
        .args(args)
        .arg(&out)
        .status()
        .ok()?;
    assert!(status.success(), "fixture generation failed");
    Some(out)
}

struct Screen {
    texture: wgpu::Texture,
    view: wgpu::TextureView,
}

impl Screen {
    fn new(gpu: &Gpu) -> Self {
        let (texture, view) = offscreen_target(&gpu.device, SIZE.0, SIZE.1);
        Screen { texture, view }
    }
    fn draw(&self, gpu: &Gpu, renderer: &mut VideoRenderer, frame: &VideoFrame) {
        let target = Target {
            view: &self.view,
            width: SIZE.0,
            height: SIZE.1,
        };
        renderer.draw(gpu, &target, BG, frame, RECT);
    }
    fn pixels(&self, gpu: &Gpu) -> Vec<u8> {
        readback_rgba8(gpu, &self.texture, SIZE.0, SIZE.1)
    }
}

fn largest_difference(a: &[u8], b: &[u8]) -> u8 {
    a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max().unwrap()
}

/// Decoder with working VideoToolbox, or `None` on machines without it.
fn hardware(path: &Path) -> Option<VideoDecoder> {
    let decoder = VideoDecoder::open(path).unwrap();
    if decoder.hwaccel_type.is_none() {
        eprintln!("no hardware decoder - skipping");
        return None;
    }
    Some(decoder)
}

#[test]
fn surfaces_are_shared_and_match_the_software_picture() {
    let Some(gpu) = rsing_render::create_gpu() else {
        eprintln!("no GPU adapter - skipping");
        return;
    };
    let dir = std::env::temp_dir().join(format!("rsing-zero-copy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let full = [
        "-vf",
        "scale=out_range=full",
        "-pix_fmt",
        "yuv420p",
        "-color_range",
        "pc",
        "-colorspace",
        "bt709",
    ];
    for (name, size, args) in [
        ("sd.mp4", "640x360", &["-pix_fmt", "yuv420p"][..]),
        ("hd-full.mp4", "1920x1080", &full[..]),
    ] {
        let Some(path) = clip(&dir, name, size, args) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        let Some(mut shared) = hardware(&path) else {
            return;
        };
        let mut software = VideoDecoder::open_software(&path).unwrap();
        let mut renderer = VideoRenderer::new(&gpu);
        let mut copying = VideoRenderer::new(&gpu);
        copying.import_failed = true;
        let (screen, copied, reference) = (Screen::new(&gpu), Screen::new(&gpu), Screen::new(&gpu));
        let mut frames = 0;
        while let Some(expected) = software.next_frame() {
            let frame = shared.next_frame().expect("same number of frames");
            assert!(frame.is_zero_copy(), "{name}: frame {frames} was copied");
            assert!(frame.planes.is_empty());
            assert_eq!(frame.byte_size(), expected.byte_size(), "window budget");
            assert_eq!(frame.full_range, expected.full_range, "{name}");
            assert_eq!(frame.matrix, expected.matrix, "{name}");
            assert!((frame.ts_ms - expected.ts_ms).abs() < 1.0);
            screen.draw(&gpu, &mut renderer, &frame);
            assert!(!renderer.import_failed, "Metal refused the surface");
            copied.draw(&gpu, &mut copying, &frame);
            reference.draw(&gpu, &mut copying, &expected);
            // The decoder may now reuse the surface; the picture must stay.
            drop(frame);
            if frames % 10 == 0 {
                let expected = reference.pixels(&gpu);
                let shared = largest_difference(&screen.pixels(&gpu), &expected);
                let copied = largest_difference(&copied.pixels(&gpu), &expected);
                assert!(shared <= 2, "{name}: frame {frames} differs by {shared}");
                assert!(copied <= 2, "{name}: copy {frames} differs by {copied}");
            }
            frames += 1;
        }
        assert_eq!(frames, 60);
        assert!(shared.next_frame().is_none());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn unsuitable_surfaces_fall_back_to_copying() {
    // SAFETY: null is explicitly allowed.
    assert!(unsafe { VideoFrame::from_pixel_buffer(std::ptr::null_mut(), 64, 48) }.is_none());
    let dir = std::env::temp_dir().join(format!("rsing-zero-copy-10-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let args = [
        "-c:v",
        "libx265",
        "-pix_fmt",
        "yuv420p10le",
        "-tag:v",
        "hvc1",
        "-x265-params",
        "log-level=none",
    ];
    if let Some(path) = clip(&dir, "ten-bit.mp4", "640x360", &args) {
        let mut decoder = VideoDecoder::open(path).unwrap();
        let mut frames = 0;
        while let Some(frame) = decoder.next_frame() {
            assert!(!frame.is_zero_copy(), "10 bit has no importable layout");
            assert_eq!(frame.planes[0].len(), 640 * 360);
            frames += 1;
        }
        assert_eq!(frames, 60);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
