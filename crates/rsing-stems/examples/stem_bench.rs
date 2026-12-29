//! Measure cold, resident and cache paths without opening an output device.
use rsing_audio::{decode_song, AudioPlayer};
use rsing_stems::{Engine, Request};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};
fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let model = std::path::PathBuf::from(args.next().ok_or("expected model, audio")?);
    let input = args.next().ok_or("expected audio")?;
    let mode = args.next().unwrap_or_default();
    if mode == "trial" {
        let began = Instant::now();
        let mut steps = Vec::new();
        let trial =
            rsing_stems::trial::benchmark(model, input.as_ref(), None, || true, |p| steps.push(p))?;
        assert_eq!(steps.last(), Some(&100));
        assert!(steps.windows(2).all(|p| p[0] <= p[1]));
        println!("progress {steps:?}");
        let mut player = AudioPlayer::new(None);
        assert!(player.load_trial(trial.mix.clone(), trial.backing));
        let audio = trial.mix;
        let mut output = vec![0.; audio.sample_rate as usize * audio.channels];
        let mut removed = 0.;
        for (i, original) in audio.samples.chunks(output.len()).enumerate() {
            let instrumental = i % 2 == 1;
            player.set_vocal_level(if instrumental { 0 } else { 100 });
            player.core().lock().unwrap().consume(
                &mut output,
                audio.sample_rate,
                audio.channels,
                player.clock(),
            );
            let skip = output.len() / 10;
            let diff = output
                .iter()
                .zip(original)
                .skip(skip)
                .map(|(a, b)| f64::from(a - b).powi(2))
                .sum::<f64>();
            if instrumental {
                removed += diff
            } else {
                assert!(diff < 1e-6)
            }
        }
        assert!(removed.is_finite() && removed > 0.);
        assert_eq!(player.core().lock().unwrap().frame_pos(), audio.frames());
        println!("settings trial audio={:.2}s speed={:.2}x model_load={:.2}s total={:.2}s removed={removed:.2}",audio.duration_ms()/1000.,trial.speed,trial.load_seconds,began.elapsed().as_secs_f64());
        return Ok(());
    }
    let mix = Arc::new(decode_song(&input)?);
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let mut engine = Engine::default();
    let seconds = mix.duration_ms() / 1000.;
    let rate = mix.sample_rate as usize;
    let external = args.next().map(std::path::PathBuf::from);
    let steps: &[(&str, &str)] = match mode.to_str() {
        Some("baseline") => &[("baseline", "")],
        Some("cold") => &[("cold", "")],
        Some("cached") => &[("cached", "")],
        Some("") => &[("cold", "one"), ("warm", "two"), ("cached", "two")],
        _ => return Err("unknown mode".into()),
    };
    for &(name, cache) in steps {
        let mut player = AudioPlayer::new(None);
        player.load_decoded(mix.clone());
        if name == "baseline" {
            let mut out = vec![0.; 1024 * mix.channels];
            for _ in mix.samples.chunks(out.len()) {
                player.core().lock().unwrap().consume(
                    &mut out,
                    mix.sample_rate,
                    mix.channels,
                    player.clock(),
                );
                std::hint::black_box(&out);
            }
            assert_eq!(player.core().lock().unwrap().frame_pos(), mix.frames());
            println!("original only, {seconds:.2} seconds");
            continue;
        }
        let track = player.attach_backing().unwrap();
        player.set_vocal_level(0);
        let request = Request {
            mix: mix.clone(),
            length_ms: mix.duration_ms(),
            output: Arc::downgrade(&track),
            instrumental: None,
            vocals: None,
            gain: 1.0,
            model: Some(model.clone()),
            cache: external.clone().unwrap_or_else(|| dir.path().join(cache)),
        };
        let done = AtomicBool::new(false);
        let begin = Instant::now();
        let (backend, elapsed, first, lead) = std::thread::scope(|s| {
            let observer = s.spawn(|| {
                let mut first = None;
                let mut lead = 0f64;
                let mut last = 0;
                loop {
                    let n = track.ready_frames();
                    if n > last {
                        let time = begin.elapsed().as_secs_f64();
                        first.get_or_insert(time);
                        lead = lead.max(time - last as f64 / rate as f64);
                        last = n;
                    }
                    if done.load(Ordering::Acquire) {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                (first.unwrap_or(begin.elapsed().as_secs_f64()), lead)
            });
            let backend =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| engine.prepare(&request)));
            let elapsed = begin.elapsed().as_secs_f64();
            done.store(true, Ordering::Release);
            let (first, lead) = observer.join().unwrap();
            (backend.unwrap(), elapsed, first, lead)
        });
        let backend = backend?;
        assert_eq!(track.ready_frames(), mix.frames());
        assert_eq!(backend == "cache", name == "cached");
        let mut out = vec![0.; 1024 * mix.channels];
        let mut energy = 0.;
        let mut diff = 0.;
        for original in mix.samples.chunks(out.len()) {
            player.core().lock().unwrap().consume(
                &mut out,
                mix.sample_rate,
                mix.channels,
                player.clock(),
            );
            for (&v, &o) in out.iter().zip(original) {
                energy += f64::from(v).powi(2);
                diff += f64::from(v - o).powi(2);
            }
        }
        assert!(energy.is_finite() && diff.is_finite() && energy > 0.0 && diff > 0.0);
        assert_eq!(player.core().lock().unwrap().frame_pos(), mix.frames());
        println!("{name} backend={backend} audio={seconds:.3}s first={first:.3}s required_lead={lead:.3}s total={elapsed:.3}s speed={:.2}x energy={energy:.2} removed={diff:.2}",seconds/elapsed);
    }
    Ok(())
}
