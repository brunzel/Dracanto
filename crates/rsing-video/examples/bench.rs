//! Decode benchmark — HW-first vs. software:
//!
//! ```sh
//! cargo run -p rsing-video --release --example bench -- <video> [frames]
//! ```
//!
//! Prints ms/frame for both paths (FFmpeg -> native planes, no CPU color
//! conversion) and compares their pictures.

fn run(path: &str, max_frames: usize, hw: bool) {
    let start = std::time::Instant::now();
    let mut decoder = if hw {
        rsing_video::VideoDecoder::open(path)
    } else {
        rsing_video::VideoDecoder::open_software(path)
    }
    .unwrap_or_else(|e| panic!("{path}: {e}"));
    let opened_ms = start.elapsed().as_secs_f64() * 1000.0;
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
        "{mode:>14}: opened in {opened_ms:.0} ms, {frames} frames in {elapsed:.3} s: {per_frame_ms:.2} ms/frame ({:.0} fps), ~{:.0} MB/s planes",
        frames as f64 / elapsed,
        plane_bytes as f64 / elapsed / 1024.0 / 1024.0,
    );
}

/// Y, Cb and Cr one after the other, whatever the layout.
fn samples(frame: &rsing_video::VideoFrame) -> Vec<u8> {
    let mut all = frame.planes[0].clone();
    if frame.nv12 {
        all.extend(frame.planes[1].iter().step_by(2));
        all.extend(frame.planes[1].iter().skip(1).step_by(2));
    } else {
        all.extend(frame.planes[1..].iter().flatten());
    }
    all
}

/// Decode both ways side by side and tell how far the pictures are apart.
fn compare(path: &str, max_frames: usize) {
    let start = std::time::Instant::now();
    let mut hardware = rsing_video::VideoDecoder::open(path).unwrap();
    let opened_ms = start.elapsed().as_secs_f64() * 1000.0;
    let mut software = rsing_video::VideoDecoder::open_software(path).unwrap();
    if hardware.hwaccel_type.is_none() {
        return;
    }
    println!("       reopen: {opened_ms:.0} ms with the device of the first video");
    let (mut frames, mut different, mut largest) = (0, 0, 0);
    while frames < max_frames {
        let (a, b) = match (hardware.next_frame(), software.next_frame()) {
            (Some(a), Some(b)) => (a, b),
            (None, None) => break,
            (a, _) => {
                let shorter = if a.is_none() { "hardware" } else { "software" };
                println!("      pictures: {shorter} ends after {frames}");
                return;
            }
        };
        if a.is_zero_copy() {
            println!("      pictures: not compared, they stay on the graphics card");
            return;
        }
        assert_eq!((a.width, a.height), (b.width, b.height));
        if a.ts_ms != b.ts_ms {
            println!("      pictures: {} ms against {} ms", a.ts_ms, b.ts_ms);
            return;
        }
        let (a, b) = (samples(&a), samples(&b));
        assert_eq!(a.len(), b.len());
        let distance = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max();
        largest = largest.max(distance.unwrap_or(0));
        different += (a != b) as usize;
        frames += 1;
    }
    println!("      pictures: {different} of {frames} differ, by {largest} of 255 at most");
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
    compare(path, max_frames);
}
