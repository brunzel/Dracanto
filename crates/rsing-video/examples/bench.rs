//! Decode benchmark — HW-first vs. software:
//!
//! ```sh
//! cargo run -p rsing-video --release --example bench -- <video> [frames]
//! ```
//!
//! Prints ms/frame for both paths (FFmpeg -> native planes, no CPU color
//! conversion).

fn run(path: &str, max_frames: usize, hw: bool) {
    let mut decoder = if hw {
        rsing_video::VideoDecoder::open(path)
    } else {
        rsing_video::VideoDecoder::open_software(path)
    }
    .unwrap_or_else(|e| panic!("{path}: {e}"));
    let mode = decoder
        .hwaccel_type
        .clone()
        .unwrap_or_else(|| "software".into());
    let mut frames = 0usize;
    let mut plane_bytes = 0usize;
    let start = std::time::Instant::now();
    while frames < max_frames {
        match decoder.next_frame() {
            Some(f) => {
                plane_bytes += f.byte_size();
                frames += 1;
            }
            None => break,
        }
    }
    let elapsed = start.elapsed().as_secs_f64();
    if frames == 0 {
        println!("{mode:>14}: no frames decoded");
        return;
    }
    let per_frame_ms = elapsed * 1000.0 / frames as f64;
    println!(
        "{mode:>14}: {frames} frames in {elapsed:.3} s: {per_frame_ms:.2} ms/frame ({:.0} fps), ~{:.0} MB/s planes",
        frames as f64 / elapsed,
        plane_bytes as f64 / elapsed / 1024.0 / 1024.0,
    );
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 2 {
        eprintln!("usage: bench <video> [frames]");
        std::process::exit(1);
    }
    let path = &args[1];
    let max_frames: usize = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(240);
    run(path, max_frames, true);
    run(path, max_frames, false);
}
