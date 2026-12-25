//! Needs a real output device, so it only runs on request:
//! `cargo test -p rsing-audio --test device_stress -- --ignored`

use rsing_audio::{AudioPlayer, Audition, DecodedAudio, SongClock, Take};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

/// [`rsing_audio::finish_output`] closes the streams of the whole process, so
/// the tests take turns.
static DEVICE: Mutex<()> = Mutex::new(());

/// Closing a stream waits for the callback on some hosts, and the callback
/// needs the lock of the player. Nothing of that may reach the calling thread:
/// it draws the screen.
#[test]
#[ignore = "opens the default audio output device many times (silent)"]
fn a_real_device_neither_deadlocks_nor_holds_up_the_caller() {
    let _turn = DEVICE.lock();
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

/// In the editor every key press may restart what is playing.
#[test]
#[ignore = "opens the default audio output device (silent)"]
fn an_audition_restarts_at_once_and_ends_in_time_on_a_real_device() {
    let _turn = DEVICE.lock();
    let clock = Arc::new(SongClock::new());
    let song = Arc::new(DecodedAudio {
        samples: vec![0.0; 44_100 * 2 * 5],
        channels: 2,
        sample_rate: 44_100,
    });
    let take = Take {
        from_ms: 1_000.0,
        until_ms: 1_300.0,
        song: true,
        ..Default::default()
    };
    let mut audition = Audition::new(song, clock.clone());
    let wait = |what: &str, done: &dyn Fn() -> bool| {
        let started = Instant::now();
        while !done() {
            assert!(started.elapsed() < Duration::from_secs(3), "{what}");
            std::thread::sleep(Duration::from_micros(200));
        }
        started.elapsed()
    };
    audition.play(take.clone());
    let opening = wait("the device did not play", &|| clock.position_ms() > 1_000.0);
    let (mut slowest, mut latest, mut block) = (Duration::ZERO, Duration::ZERO, 0.0f64);
    for i in 0..60u64 {
        std::thread::sleep(Duration::from_micros(i * 1_370 % 40_000));
        let started = Instant::now();
        audition.play(take.clone());
        slowest = slowest.max(started.elapsed());
        latest = latest.max(wait("no restart", &|| clock.position_ms() > 1_000.0));
        block = block.max(clock.position_ms() - 1_000.0);
    }
    let started = Instant::now();
    audition.play(take);
    // Edits come in meanwhile: nothing begins again, and nobody waits.
    let mut exchange = Duration::ZERO;
    for _ in 0..20 {
        let started = Instant::now();
        audition.change(Vec::new(), Vec::new());
        exchange = exchange.max(started.elapsed());
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(audition.is_playing() && clock.position_ms() > 1_050.0);
    wait("no end", &|| audition.finished());
    let length = started.elapsed().as_secs_f64() * 1000.0;
    println!(
        "opened after {opening:?}; restarts took {slowest:?} and began within {latest:?} \
         (blocks of {block:.1} ms); 300 ms were heard after {length:.0} ms; exchanges took \
         {exchange:?}"
    );
    assert_eq!(clock.position_ms(), 1_300.0);
    assert!(slowest < Duration::from_millis(5), "{slowest:?}");
    assert!(exchange < Duration::from_millis(5), "{exchange:?}");
    assert!((299.0..700.0).contains(&length), "{length} ms");
    drop(audition);
    rsing_audio::finish_output();
}
