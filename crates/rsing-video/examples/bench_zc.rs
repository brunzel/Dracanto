//! Zero-copy render benchmark: decode + GPU import + render.
//!
//! ```sh
//! cargo run -p rsing-video --release --example bench_zc -- <video> [frames]
//! ```
use std::path::PathBuf;
fn main() {
    let args: Vec<String> = std::env::args().collect();
    let Some(path) = args.get(1) else {
        eprintln!("usage: bench_zc <video> [frames]");
        std::process::exit(1);
    };
    let max: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(240);
    let gpu = rsing_render::create_gpu().unwrap();
    let mut dec = rsing_video::VideoDecoder::open(PathBuf::from(path)).unwrap();
    println!("hwaccel: {:?}", dec.hwaccel_type);
    let mut renderer = rsing_video::VideoRenderer::new(&gpu);
    let (w, h) = (640u32, 480u32);
    let (tex, view) = rsing_render::offscreen_target(&gpu.device, w, h);
    let mut n = 0;
    let mut shared = 0;
    let start = std::time::Instant::now();
    while n < max {
        let Some(frame) = dec.next_frame() else { break };
        let target = rsing_render::Target {
            view: &view,
            width: w,
            height: h,
        };
        renderer.draw(
            &gpu,
            &target,
            rsing_render::Color::TRANSPARENT,
            &frame,
            [0.0, 0.0, w as f32, h as f32],
        );
        n += 1;
        shared += frame.is_zero_copy() as usize;
    }
    let elapsed = start.elapsed().as_secs_f64();
    println!(
        "{n} frames ({shared} zero-copy): {:.2} ms/frame ({:.0} fps)",
        elapsed * 1000.0 / n.max(1) as f64,
        n as f64 / elapsed
    );
    let _ = tex;
}
