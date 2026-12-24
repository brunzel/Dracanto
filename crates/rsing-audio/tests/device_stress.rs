//! Needs a real output device, so it only runs on request:
//! `cargo test -p rsing-audio --test device_stress -- --ignored`

use rsing_audio::{AudioPlayer, DecodedAudio};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// Closing a stream waits for the callback on some hosts, and the callback
/// needs the lock of the player. Nothing of that may reach the calling thread:
/// it draws the screen.
#[test]
#[ignore = "opens the default audio output device many times (silent)"]
fn a_real_device_neither_deadlocks_nor_holds_up_the_caller() {
    let (progress, watchdog) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let audio = Arc::new(DecodedAudio {
            samples: vec![0.0; 44_100 * 2 * 5],
            channels: 2,
            sample_rate: 44_100,
        });
        let mut player = AudioPlayer::new(None);
        let (mut played, mut slowest) = (0, Duration::ZERO);
        let mut timed = |action: &mut dyn FnMut()| {
            let started = Instant::now();
            action();
            slowest = slowest.max(started.elapsed());
        };
        for i in 0..40u64 {
            timed(&mut || player.load_decoded(Arc::clone(&audio)));
            timed(&mut || player.start());
            // Every other round gives the stream up while it may still open.
            if i % 2 == 0 {
                let opened = Instant::now();
                while player.position_ms() == 0.0 && opened.elapsed() < Duration::from_secs(2) {
                    std::thread::sleep(Duration::from_millis(1));
                }
                played += usize::from(player.position_ms() > 0.0);
            }
            // Vary the phase between the callback and the close.
            std::thread::sleep(Duration::from_micros(i * 137 % 20_000));
            if i % 4 == 0 {
                timed(&mut || player.pause());
                let frozen = player.position_ms();
                std::thread::sleep(Duration::from_millis(30));
                assert_eq!(player.position_ms(), frozen);
                timed(&mut || player.resume());
            }
            timed(&mut || player.stop(Some(if i % 3 == 0 { 80.0 } else { 0.0 })));
            progress.send(()).ok();
        }
        rsing_audio::finish_output();
        (played, slowest)
    });
    loop {
        match watchdog.recv_timeout(Duration::from_secs(10)) {
            Ok(()) => {}
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
            Err(mpsc::RecvTimeoutError::Timeout) => panic!("the output is deadlocked"),
        }
    }
    let (played, slowest) = worker.join().expect("stress worker");
    println!("{played} of 20 streams played, slowest call {slowest:?}");
    assert_eq!(played, 20, "the output device did not play");
    assert!(slowest < Duration::from_millis(5), "{slowest:?}");
}
