//! Several videos at the same time, each on its own thread as in the game:
//!
//! ```sh
//! cargo run -p rsing-video --release --example bench_many -- <at once> <frames> <video>...
//! ```
//!
//! With fewer videos than places they repeat. Prints how each of them was
//! decoded and how fast, then decodes all of them once more at the same time and
//! compares their pictures with those of the software decoder.

use std::collections::hash_map::DefaultHasher;
use std::hash::Hasher;
use std::sync::Barrier;
use std::time::Instant;

use rsing_video::{VideoDecoder, VideoFrame};

struct Run {
    way: String,
    opened_ms: f64,
    frames: usize,
    seconds: f64,
}

fn way(decoder: &VideoDecoder) -> String {
    let way = decoder.hwaccel_type.clone();
    way.unwrap_or_else(|| "software".into())
}

fn measure(path: &str, frames: usize, together: &Barrier) -> Run {
    together.wait();
    let start = Instant::now();
    let mut decoder = VideoDecoder::open(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    let opened_ms = start.elapsed().as_secs_f64() * 1000.0;
    // The speed counts from the moment when all of them are open.
    together.wait();
    let start = Instant::now();
    let decoded = (0..frames).map_while(|_| decoder.next_frame()).count();
    Run {
        way: way(&decoder),
        opened_ms,
        frames: decoded,
        seconds: start.elapsed().as_secs_f64(),
    }
}

/// The same number for the same picture, whatever the layout of its planes.
fn fingerprint(frame: &VideoFrame) -> u64 {
    let mut hash = DefaultHasher::new();
    hash.write(&frame.planes[0]);
    if frame.nv12 {
        for first in [0, 1] {
            let plane: Vec<u8> = frame.planes[1]
                .iter()
                .skip(first)
                .step_by(2)
                .copied()
                .collect();
            hash.write(&plane);
        }
    } else {
        for plane in &frame.planes[1..] {
            hash.write(plane);
        }
    }
    hash.finish()
}

/// `None` if the pictures stay on the graphics card.
fn fingerprints(mut decoder: VideoDecoder, frames: usize) -> Option<Vec<(f64, u64)>> {
    let mut all = Vec::new();
    while all.len() < frames {
        let Some(frame) = decoder.next_frame() else {
            break;
        };
        if frame.is_zero_copy() {
            return None;
        }
        all.push((frame.ts_ms, fingerprint(&frame)));
    }
    Some(all)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let numbers = (
        args.first().and_then(|a| a.parse::<usize>().ok()),
        args.get(1).and_then(|a| a.parse::<usize>().ok()),
    );
    let (Some(at_once), Some(frames), Some(videos)) = (
        numbers.0,
        numbers.1,
        args.get(2..).filter(|v| !v.is_empty()),
    ) else {
        eprintln!("usage: bench_many <at once> <frames> <video>...");
        std::process::exit(1);
    };
    let places: Vec<&str> = videos
        .iter()
        .map(String::as_str)
        .cycle()
        .take(at_once)
        .collect();
    let name = |path: &str| path.rsplit('/').next().unwrap_or(path).to_string();

    let together = Barrier::new(at_once);
    let runs: Vec<Run> = std::thread::scope(|scope| {
        let threads: Vec<_> = places
            .iter()
            .map(|path| scope.spawn(|| measure(path, frames, &together)))
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (path, run) in places.iter().zip(&runs) {
        println!(
            "{:>14}: opened in {:.0} ms, {} frames, {:.0} fps, {}",
            run.way,
            run.opened_ms,
            run.frames,
            run.frames as f64 / run.seconds,
            name(path)
        );
    }
    let slowest = runs.iter().map(|r| r.frames as f64 / r.seconds);
    let slowest = slowest.fold(f64::INFINITY, f64::min);
    println!("{at_once:>14} at once: {slowest:.0} fps for the slowest");

    let decoded: Vec<_> = std::thread::scope(|scope| {
        let threads: Vec<_> = places
            .iter()
            .map(|&path| {
                scope.spawn(move || {
                    let decoder = VideoDecoder::open(path).unwrap();
                    (way(&decoder), fingerprints(decoder, frames))
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    for (i, video) in videos.iter().enumerate().take(at_once) {
        let reference = fingerprints(VideoDecoder::open_software(video).unwrap(), frames);
        let reference = reference.expect("software pictures are in memory");
        for (way, pictures) in decoded.iter().skip(i).step_by(videos.len()) {
            let result = match pictures {
                None => "not compared, they stay on the graphics card".to_string(),
                Some(p) if p.len() != reference.len() => {
                    format!("{} instead of {}", p.len(), reference.len())
                }
                Some(p) => {
                    let different = p.iter().zip(&reference).filter(|(a, b)| a != b).count();
                    format!("{different} of {} differ", p.len())
                }
            };
            println!("      pictures: {result} ({way}, {})", name(video));
        }
    }
}
