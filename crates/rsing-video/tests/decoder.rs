//! Decoder + player + render tests against a tiny ffmpeg-CLI-generated
//! MP4 (synthetic `testsrc2` frames). Skipped gracefully when the ffmpeg CLI
//! is unavailable.

use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use rsing_audio::SongClock;
use rsing_video::{ColorMatrix, Reach, VideoDecoder, VideoFrame, VideoPlayer, WindowConfig};

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rsing-video-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn gen_video() -> Option<PathBuf> {
    static VIDEO: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
    VIDEO.get_or_init(|| gen_video_with_b_frames(3)).clone()
}

fn gen_video_with_b_frames(b_frames: u32) -> Option<PathBuf> {
    // Parallel seek/frame-count tests must not truncate each other's fixture.
    static NEXT_FIXTURE: AtomicU32 = AtomicU32::new(0);
    let id = NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed);
    let out = tmp_dir().join(format!("fixture4s-b{b_frames}-{id}.mp4"));
    // 4 s of test frames @10fps, 32x24, H.264/yuv420p.
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=32x24:rate=10:duration=4",
            "-pix_fmt",
            "yuv420p",
            "-vcodec",
            "libx264",
            "-x264-params",
        ])
        .arg(format!(
            "bframes={b_frames}:b-adapt=0:keyint=10:min-keyint=10:scenecut=0"
        ))
        .arg(&out)
        .status()
        .ok()?;
    assert!(status.success(), "ffmpeg fixture generation failed");
    Some(out)
}

#[test]
fn decoder_seeks_forward_and_backward() {
    let Some(path) = gen_video_with_b_frames(0) else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    let mut dec = VideoDecoder::open_software(&path).unwrap();

    dec.seek_to_ms(2500.0).unwrap();
    let forward = dec.next_frame().expect("frame after forward seek");
    assert!(
        forward.ts_ms <= 2500.0 && forward.ts_ms >= 1900.0,
        "forward seek starts at preceding keyframe: {}",
        forward.ts_ms
    );
    let mut reached = forward.ts_ms;
    let mut decoded = 1;
    while reached < 2500.0 {
        reached = dec.next_frame().expect("decode to forward target").ts_ms;
        decoded += 1;
    }
    assert!(
        decoded < 40,
        "seek must not restart and decode the whole file"
    );
    assert!((reached - 2500.0).abs() <= 100.0, "reached {reached}");

    dec.seek_to_ms(500.0).unwrap();
    let backward = dec.next_frame().expect("frame after backward seek");
    assert!(
        backward.ts_ms <= 500.0 && backward.ts_ms <= forward.ts_ms - 1000.0,
        "backward frame {} after forward frame {}",
        backward.ts_ms,
        forward.ts_ms
    );
}

#[test]
fn time_starts_with_the_first_picture() {
    let Some(source) = gen_video_with_b_frames(0) else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    // The same pictures, stamped 1.4 s later, as in many MPEG files.
    let late = source.with_extension("late.mkv");
    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(&source)
        .args(["-c", "copy", "-output_ts_offset", "1.4"])
        .arg(&late)
        .status()
        .unwrap();
    assert!(status.success());
    let mut dec = VideoDecoder::open_software(&late).unwrap();
    assert!(dec.next_frame().unwrap().ts_ms < 1.0);
    assert!((50.0..150.0).contains(&dec.next_frame().unwrap().ts_ms));
    // Seeking counts from the first picture, too.
    dec.seek_to_ms(2500.0).unwrap();
    let found = dec.next_frame().expect("frame after seek").ts_ms;
    assert!((900.0..=2500.0).contains(&found), "{found}");
    let _ = std::fs::remove_file(late);
}

#[test]
fn decoder_produces_ordered_frames() {
    let Some(path) = gen_video() else {
        eprintln!("ffmpeg CLI not available — skipping");
        return;
    };
    // Software decode for exact plane assertions (the default open may
    // return zero-copy frames with empty planes on macOS).
    let mut dec = VideoDecoder::open_software(&path).unwrap();
    assert_eq!(dec.width, 32);
    assert_eq!(dec.height, 24);
    assert!(dec.duration_ms > 3500.0, "duration {}", dec.duration_ms);

    let mut frames = Vec::new();
    while let Some(f) = dec.next_frame() {
        assert_eq!(f.width, 32);
        assert_eq!(f.height, 24);
        assert_eq!(f.planes[0].len(), 32 * 24); // luma
        assert_eq!(f.planes[1].len(), 16 * 12); // chroma
        assert_eq!(f.planes.len(), 3); // x264 -> yuv420p
        frames.push(f);
    }
    assert_eq!(frames.len(), 40);
    assert!((frames.last().unwrap().ts_ms - 3900.0).abs() < 0.01);
    assert!(dec.next_frame().is_none(), "EOF remains exhausted");
    // Timestamps ordered, ~100 ms apart @10fps.
    for pair in frames.windows(2) {
        assert!(pair[1].ts_ms > pair[0].ts_ms);
        let delta = pair[1].ts_ms - pair[0].ts_ms;
        assert!((80.0..=120.0).contains(&delta), "delta {delta}");
    }
    // First frame at (or near) 0.
    assert!(frames[0].ts_ms < 60.0, "first ts {}", frames[0].ts_ms);
    // Real pixel content: frames are NOT identical.
    assert_ne!(
        frames[0].planes[0],
        frames[4.min(frames.len() - 1)].planes[0]
    );
}

#[test]
fn decoder_full_frame_count_with_and_without_b_frames() {
    for b_frames in [0, 3] {
        let path = if b_frames == 3 {
            gen_video()
        } else {
            gen_video_with_b_frames(b_frames)
        };
        let Some(path) = path else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        let mut dec = VideoDecoder::open_software(&path).unwrap();
        let mut timestamps = Vec::new();
        while let Some(frame) = dec.next_frame() {
            timestamps.push(frame.ts_ms);
        }
        assert_eq!(timestamps.len(), 40, "bframes={b_frames}");
        for (i, ts) in timestamps.iter().enumerate() {
            assert!((ts - i as f64 * 100.0).abs() < 0.01, "frame {i}: {ts}");
        }
        assert!((timestamps.last().unwrap() - 3900.0).abs() < 0.01);
        assert!(dec.next_frame().is_none());
    }
}

#[test]
fn player_schedules_against_clock() {
    let Some(path) = gen_video() else {
        eprintln!("ffmpeg CLI not available — skipping");
        return;
    };
    let clock = Arc::new(SongClock::new());
    let player =
        VideoPlayer::open(&path, Arc::clone(&clock), 0.0, WindowConfig::default()).unwrap();
    assert_eq!(player.width, 32);
    assert!(player.duration_ms > 3500.0);

    // The decode thread fills the window without the clock moving.
    wait_for(|| player.buffered() >= 5, 2000);
    assert!(player.is_playing());

    // Frame selection follows the clock (+ video gap).
    let f0 = player.frame_for(0.0).expect("frame at 0");
    assert!(f0.ts_ms <= 60.0, "ts {}", f0.ts_ms);
    let f_mid = player.frame_for(400.0).expect("frame at 400");
    assert!((f_mid.ts_ms - 400.0).abs() <= 60.0, "ts {}", f_mid.ts_ms);

    // VIDEOGAP shifts the selection window.
    let clock2 = Arc::new(SongClock::new());
    let gap =
        VideoPlayer::open(&path, Arc::clone(&clock2), 500.0, WindowConfig::default()).unwrap();
    wait_for(|| gap.buffered() >= 5, 2000);
    let fg = gap.frame_for(0.0).expect("frame at 0 with gap");
    // Target is 500 ms: nearest frame within the decoded window.
    assert!(fg.ts_ms >= 400.0 || gap.buffered() < 6, "ts {}", fg.ts_ms);

    // History eviction happens on decode pushes; a fully buffered short
    // clip simply stays valid and bounded.
    clock.set_position_ms(3500.0); // near the end of a 4 s clip
    assert!(player.buffered() >= 1);
    assert!(player.buffered() <= 40);
}

/// The author of a chart changes the gap while the video runs.
#[test]
fn a_new_gap_moves_the_picture_at_once_and_the_decoder_with_it() {
    let Some(path) = gen_clip(
        "gap.mp4",
        "testsrc2=size=32x24:rate=10:duration=12",
        &["-pix_fmt", "yuv420p", "-c:v", "libx264", "-g", "10"],
    ) else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    let clock = Arc::new(SongClock::new());
    clock.set_position_ms(3_000.0);
    let config = WindowConfig {
        lookahead_ms: 2_000.0,
        history_ms: 1_000.0,
        ..Default::default()
    };
    let player = VideoPlayer::open_at(&path, clock, 0.0, config, 3_000.0).unwrap();
    let newest = |ms: f64| player.frame_for(60_000.0).is_some_and(|f| f.ts_ms >= ms);
    let shown = || player.frame_for(3_000.0).unwrap().ts_ms;
    wait_for(|| newest(5_000.0), 5_000);
    assert_eq!((player.video_gap_ms(), shown()), (0.0, 3_000.0));
    player.set_video_gap_ms(1_500.0);
    assert_eq!(player.reach(3_000.0), Reach::Here);
    assert_eq!((player.video_gap_ms(), shown()), (1_500.0, 4_500.0));
    // The decoder keeps its distance from the new place, and drops what is far
    // behind it.
    wait_for(|| newest(6_500.0), 5_000);
    player.set_video_gap_ms(600.0);
    assert_eq!((player.reach(3_000.0), shown()), (Reach::Here, 3_600.0));
    player.set_video_gap_ms(-1_000.0);
    assert_eq!(player.reach(3_000.0), Reach::Gone);
    // It reads on over a short distance, but not over a long one.
    player.set_video_gap_ms(5_000.0);
    assert_eq!(player.reach(3_000.0), Reach::Soon);
    wait_for(|| player.reach(3_000.0) == Reach::Here, 5_000);
    assert_eq!(shown(), 8_000.0);

    // What lies behind the new place is kept, not behind the old one.
    let clock = Arc::new(SongClock::new());
    clock.set_position_ms(3_000.0);
    let player = VideoPlayer::open_at(&path, clock.clone(), 0.0, config, 3_000.0).unwrap();
    let newest = |ms: f64| player.frame_for(60_000.0).is_some_and(|f| f.ts_ms >= ms);
    wait_for(|| newest(5_000.0), 5_000);
    player.set_video_gap_ms(-900.0);
    clock.set_position_ms(5_000.0);
    wait_for(|| newest(6_100.0), 5_000);
    player.set_video_gap_ms(-1_800.0);
    assert_eq!(player.reach(5_000.0), Reach::Here);
}

/// With a new gap the song can be anywhere, also where the video is over. That is
/// no broken file.
#[test]
fn a_video_opened_behind_its_end_is_over() {
    let x264: &[&str] = &["-pix_fmt", "yuv420p", "-c:v", "libx264", "-g", "10"];
    let mpeg4: &[&str] = &["-c:v", "mpeg4"];
    let mpeg1: &[&str] = &["-c:v", "mpeg1video", "-r", "25"];
    for (name, codec) in [
        ("behind.mp4", x264),
        ("behind.mkv", x264),
        ("behind.flv", x264),
        ("behind.ts", x264),
        ("behind.avi", mpeg4),
        ("behind.mpg", mpeg1),
        ("behind.y4m", &[]),
    ] {
        let Some(path) = gen_clip(name, "testsrc2=size=64x48:rate=10:duration=3", codec) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        let clock = Arc::new(SongClock::new());
        clock.set_position_ms(20_000.0);
        let player = VideoPlayer::open_at(&path, clock, 0.0, Default::default(), 20_000.0);
        let player = player.unwrap_or_else(|e| panic!("{name}: {e}"));
        // Some containers lead to the last pictures and some to none at all.
        wait_for(
            || !player.is_playing() || player.overrun_ms(20_000.0) == 17_100.0,
            5_000,
        );
        assert!(!player.is_broken(), "{name}");
    }
}

/// The beginning of a file says what is in it, but the pictures are not there.
#[test]
fn a_video_without_the_pictures_it_promises_is_broken() {
    let source = "testsrc2=size=64x48:rate=10:duration=6";
    let mpeg4: &[&str] = &["-c:v", "mpeg4", "-g", "10"];
    let fast: &[&str] = &["-c:v", "mpeg4", "-g", "10", "-movflags", "+faststart"];
    // Matroska does not say how long its pictures last, so what is missing at the
    // end of a file could as well never have been there.
    for (name, codec, pictures, knows_its_end) in [
        ("whole.mp4", fast, &b"mdat"[..], true),
        ("whole.mkv", mpeg4, b"\x1f\x43\xb6\x75", false),
    ] {
        let Some(path) = gen_clip(name, source, codec) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        let whole = std::fs::read(&path).unwrap();
        let broken_at = |file: &[u8], ms: f64| {
            let path = path.with_file_name(format!("broken-{name}"));
            std::fs::write(&path, file).unwrap();
            let clock = Arc::new(SongClock::new());
            clock.set_position_ms(ms);
            let player = VideoPlayer::open_at(&path, clock, 0.0, Default::default(), ms);
            // Without an index there is no way to the place.
            let Ok(player) = player else { return true };
            wait_for(|| !player.is_playing() || player.buffered() > 0, 5_000);
            player.is_broken()
        };
        for ms in [0.0, 4_000.0, 60_000.0] {
            assert!(!broken_at(&whole, ms), "{name} at {ms}");
        }
        let head = whole.windows(4).position(|tag| tag == pictures).unwrap() + 4;
        let mut noise = whole.clone();
        for (i, byte) in noise[head..].iter_mut().enumerate() {
            *byte = (i * 7 % 251) as u8;
        }
        for ms in [0.0, 4_000.0] {
            assert!(broken_at(&noise, ms), "{name} at {ms}");
        }
        // The copy of the file was not finished.
        let half = &whole[..whole.len() / 2];
        assert!(!broken_at(half, 0.0), "{name}");
        assert_eq!(broken_at(half, 4_000.0), knows_its_end, "{name}");
    }
    // Here the way to every place is there, but no picture can be read.
    let spoilt: &[&str] = &["-c:v", "mjpeg", "-bsf:v", "noise=amount=1"];
    let path = gen_clip("spoilt.mkv", source, spoilt).unwrap();
    for ms in [0.0, 4_000.0, 60_000.0] {
        let player = VideoPlayer::open_at(
            &path,
            Arc::new(SongClock::new()),
            0.0,
            Default::default(),
            ms,
        )
        .unwrap();
        wait_for(|| !player.is_playing(), 5_000);
        assert!(player.is_broken(), "{ms}");
    }
}

/// The scene behind a song must notice that its video ended, or the last
/// picture stands still for the rest of the song.
#[test]
fn a_video_that_is_over_tells_for_how_long() {
    let Some(path) = gen_video() else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    let clock = Arc::new(SongClock::new());
    let player = VideoPlayer::open(&path, clock.clone(), 500.0, WindowConfig::default()).unwrap();
    // The last of the 40 pictures is shown at 3.9 s of the video.
    wait_for(|| player.buffered() == 40, 5000);
    wait_for(|| player.overrun_ms(4_400.0) > 0.0, 5000);
    assert_eq!(player.overrun_ms(0.0), 0.0);
    assert_eq!(player.overrun_ms(3_400.0), 0.0);
    assert_eq!(player.overrun_ms(4_400.0), 1_000.0);
    // Other scenes may keep showing the end of the video.
    assert_eq!(player.frame_for(60_000.0).unwrap().ts_ms, 3_900.0);

    let still = ["-c:v", "libx264", "-frames:v", "1"];
    let path = gen_clip("still.mp4", "color=c=red:size=32x24:rate=10", &still).unwrap();
    let player = VideoPlayer::open(&path, clock, 0.0, WindowConfig::default()).unwrap();
    wait_for(|| player.buffered() == 1, 5000);
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(player.overrun_ms(60_000.0), 0.0);
}

#[test]
fn player_can_open_at_a_nonzero_timeline_position() {
    let Some(path) = gen_video_with_b_frames(0) else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    let clock = Arc::new(SongClock::new());
    clock.set_position_ms(2500.0);
    let player = VideoPlayer::open_at(
        &path,
        Arc::clone(&clock),
        0.0,
        WindowConfig::default(),
        2500.0,
    )
    .unwrap();
    wait_for(|| player.buffered() >= 7 || !player.is_playing(), 2000);
    let frame = player.frame_for(2500.0).expect("frame near start offset");
    assert!((frame.ts_ms - 2500.0).abs() <= 100.0, "ts {}", frame.ts_ms);
}

#[test]
fn player_without_seek_survives_close() {
    // Dropping mid-decode joins the thread cleanly (no hang).
    let Some(path) = gen_video() else {
        eprintln!("ffmpeg CLI not available — skipping");
        return;
    };
    let clock = Arc::new(SongClock::new());
    let player = VideoPlayer::open(&path, clock, 0.0, WindowConfig::default()).unwrap();
    wait_for(|| player.buffered() >= 1, 1000);
    drop(player);
}

fn wait_for(mut cond: impl FnMut() -> bool, timeout_ms: u64) {
    let start = Instant::now();
    let counter = AtomicU32::new(0);
    while !cond() {
        if start.elapsed() > Duration::from_millis(timeout_ms) {
            panic!("condition not met within {timeout_ms} ms");
        }
        std::thread::sleep(Duration::from_millis(5));
        counter.fetch_add(1, Ordering::Relaxed);
    }
}

#[test]
fn hwaccel_selection_and_fallback() {
    // Large enough for a video chip: VideoToolbox refuses 64x48.
    let Some(path) = gen_clip(
        "hwaccel.mp4",
        "testsrc2=size=320x240:rate=10:duration=4",
        &["-c:v", "libx264", "-pix_fmt", "yuv420p"],
    ) else {
        eprintln!("ffmpeg CLI not available — skipping");
        return;
    };

    // Env override "none" -> software only.
    std::env::set_var("RSING_VIDEO_HWACCEL", "none");
    let sw = VideoDecoder::open(&path).unwrap();
    assert_eq!(sw.hwaccel_type, None);
    std::env::remove_var("RSING_VIDEO_HWACCEL");

    // Unknown device type is skipped (unsupported filter), decoding works.
    std::env::set_var("RSING_VIDEO_HWACCEL", "definitely-not-a-device");
    let mut sw2 = VideoDecoder::open(&path).unwrap();
    let _ = sw2.next_frame(); // decodes regardless
    std::env::remove_var("RSING_VIDEO_HWACCEL");

    // Neither an unsupported codec nor a damaged file may turn hardware
    // decoding off for the files opened after them.
    let avi = gen_clip(
        "mpeg4.avi",
        "testsrc2=size=64x48:rate=10:duration=1",
        &["-c:v", "mpeg4"],
    )
    .expect("ffmpeg CLI was available above");
    assert_eq!(VideoDecoder::open(&avi).unwrap().hwaccel_type, None);
    let mut bytes = std::fs::read(&path).unwrap();
    let mdat = bytes.windows(4).position(|w| w == b"mdat").unwrap() + 4;
    let moov = bytes.windows(4).rposition(|w| w == b"moov").unwrap() - 4;
    assert!(mdat < moov, "media data precedes the index");
    bytes[mdat..moov].fill(0);
    let damaged = tmp_dir().join("damaged.mp4");
    std::fs::write(&damaged, &bytes).unwrap();
    for _ in 0..5 {
        let _ = VideoDecoder::open(&damaged);
    }

    // On a machine with working HW (macOS: videotoolbox) the default
    // open reports the device type; on driver-less machines it falls back
    // to software — both are valid outcomes.
    let dec = VideoDecoder::open(&path).unwrap();
    let available = rsing_video::hwaccel::available_types();
    if available.iter().any(|t| t == "videotoolbox") && cfg!(target_os = "macos") {
        // macOS always has VideoToolbox.
        assert_eq!(dec.hwaccel_type.as_deref(), Some("videotoolbox"));
    } else {
        eprintln!("hw decode unavailable here — software fallback is the expected outcome");
    }
    // Frames decode fine in either case.
    let mut n = 0;
    let mut last_ts = None;
    let mut dec = dec;
    while let Some(frame) = dec.next_frame() {
        n += 1;
        last_ts = Some(frame.ts_ms);
    }
    // Verification frames must be replayed, and delayed frames drained.
    assert_eq!(n, 40);
    assert!((last_ts.unwrap() - 3900.0).abs() < 0.01);
    assert!(dec.next_frame().is_none());
}

/// The time of a picture in microseconds and, if it is in memory, its samples.
type Picture = (i64, Option<Vec<u8>>);

fn next_pictures(dec: &mut VideoDecoder, count: usize) -> Vec<Picture> {
    let samples = |frame: &VideoFrame| {
        let mut all = frame.planes[0].clone();
        if frame.nv12 {
            all.extend(frame.planes[1].iter().step_by(2));
            all.extend(frame.planes[1].iter().skip(1).step_by(2));
        } else {
            all.extend(frame.planes[1..].iter().flatten());
        }
        all
    };
    (0..count)
        .map_while(|_| dec.next_frame())
        .map(|frame| {
            let all = (!frame.is_zero_copy()).then(|| samples(&frame));
            ((frame.ts_ms * 1000.0).round() as i64, all)
        })
        .collect()
}

/// Whatever decodes here, videotoolbox, cuda, vulkan or the chip of a Jetson.
#[test]
fn a_device_shows_the_same_pictures_as_software() {
    const X264: [&str; 6] = ["-c:v", "libx264", "-pix_fmt", "yuv420p", "-x264-params", ""];
    let with = |params: &'static str| {
        let mut codec = X264;
        codec[5] = params;
        codec
    };
    let grouped = with("bframes=3:b-adapt=0:keyint=12:min-keyint=12:scenecut=0");
    let open_groups = with("bframes=3:open-gop=1:keyint=15:min-keyint=15:scenecut=0");
    let plain = "testsrc2=size=640x360:rate=25:duration=4";
    let odd = "testsrc2=size=426x238:rate=25:duration=4";
    let hevc = [
        "-c:v",
        "libx265",
        "-pix_fmt",
        "yuv420p",
        "-x265-params",
        "keyint=15:min-keyint=15:open-gop=1:log-level=error",
    ];
    let vp9 = [
        "-c:v",
        "libvpx-vp9",
        "-pix_fmt",
        "yuv420p",
        "-cpu-used",
        "8",
    ];
    let vp8 = ["-c:v", "libvpx", "-pix_fmt", "yuv420p", "-cpu-used", "8"];
    let clips = [
        gen_clip("same.mp4", plain, &grouped),
        gen_clip("same.mkv", plain, &open_groups),
        // Begins at 1.4 seconds instead of zero.
        gen_clip("same.ts", plain, &grouped),
        gen_clip("same.avi", plain, &grouped),
        // Widths like this one come out of some chips as garbage.
        gen_clip("same-odd.mp4", odd, &grouped),
        gen_clip("same-hevc.mp4", plain, &hevc),
        gen_clip("same-vp9.webm", plain, &vp9),
        gen_clip("same-vp8.webm", plain, &vp8),
    ];
    let mut paths: Vec<PathBuf> = clips.into_iter().flatten().collect();
    let Some(whole) = paths.first().cloned() else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    // Cut without encoding: the file holds pictures that must not be shown.
    let cut = tmp_dir().join("same-cut.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-ss", "1.3", "-i"])
        .arg(&whole)
        .args(["-c", "copy"])
        .arg(&cut)
        .status()
        .unwrap();
    assert!(status.success());
    paths.push(cut);

    let mut on_device = 0;
    let mut wrong = Vec::new();
    for path in &paths {
        let name = path.file_name().unwrap().to_string_lossy();
        // First from the beginning to the end, then from other places.
        for place in [None, Some(1500.0), Some(300.0), Some(3700.0), Some(0.0)] {
            let mut dec = VideoDecoder::open(path).unwrap();
            let Some(device) = dec.hwaccel_type.clone() else {
                eprintln!("{name}: software");
                break;
            };
            let mut reference = VideoDecoder::open_software(path).unwrap();
            let mut count = 1000;
            if let Some(ms) = place {
                dec.seek_to_ms(ms).unwrap();
                reference.seek_to_ms(ms).unwrap();
                count = 30;
            } else {
                on_device += 1;
            }
            let got = next_pictures(&mut dec, count);
            let expected = next_pictures(&mut reference, count);
            let times = |all: &[Picture]| -> Vec<i64> {
                all.iter().map(|(time, _)| *time / 1000).collect()
            };
            // The device may leave the rest to the software, but not claim it.
            let device = dec
                .hwaccel_type
                .clone()
                .unwrap_or(format!("{device}, then software"));
            let differ = |(a, b): &(&Picture, &Picture)| a.1.is_some() && a.1 != b.1;
            let differing = got.iter().zip(&expected).filter(differ).count();
            if got.is_empty() || times(&got) != times(&expected) || differing > 0 {
                wrong.push(format!(
                    "{name} on {device} from {place:?}: {differing} pictures differ, times {:?} instead of {:?}",
                    times(&got),
                    times(&expected)
                ));
            }
        }
    }
    eprintln!("{on_device} of {} videos on a device", paths.len());
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Encode a short synthetic clip; `None` without the ffmpeg CLI.
fn gen_clip(name: &str, source: &str, codec: &[&str]) -> Option<PathBuf> {
    let out = tmp_dir().join(name);
    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", source])
        .args(codec)
        .arg(&out)
        .status()
        .ok()?;
    assert!(status.success(), "ffmpeg failed to generate {name}");
    Some(out)
}

#[test]
fn odd_dimensions_keep_the_last_chroma_row_and_column() {
    // yuv444p goes through swscale; the raw formats are copied plane by plane.
    for (format, codec, ext) in [
        ("yuv444p", "libx264", "mp4"),
        ("yuv420p", "rawvideo", "nut"),
        ("nv12", "rawvideo", "nut"),
    ] {
        let Some(path) = gen_clip(
            &format!("odd-{format}.{ext}"),
            "color=c=red:size=321x243:rate=5:duration=0.6",
            &["-pix_fmt", format, "-c:v", codec],
        ) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        let mut dec = VideoDecoder::open_software(&path).unwrap();
        let frame = dec.next_frame().expect("decoded frame");
        assert_eq!((frame.width, frame.height), (321, 243), "{format}");
        assert_eq!(frame.planes[0].len(), 321 * 243, "{format}");
        assert_eq!(frame.chroma_height(), 122);
        for plane in &frame.planes[1..] {
            assert_eq!(plane.len(), frame.chroma_row_bytes() * 122, "{format}");
        }
        // Red has strong Cr; an unwritten last sample would still be zero.
        let cr = *frame.planes.last().unwrap().last().unwrap();
        assert!(cr > 200, "{format}: last Cr sample {cr}");
        while dec.next_frame().is_some() {}
    }
}

#[test]
fn video_follows_the_clock_under_a_small_byte_budget() {
    let Some(path) = gen_clip(
        "budget.mp4",
        "testsrc2=size=320x240:rate=25:duration=4",
        &["-pix_fmt", "yuv420p", "-c:v", "libx264", "-g", "25"],
    ) else {
        eprintln!("ffmpeg CLI not available - skipping");
        return;
    };
    let frame_bytes = 320 * 240 * 3 / 2;
    // Room for 12 frames (0.5 s) of the 5 s lookahead, from a mid-clip start.
    let config = WindowConfig {
        max_buffer_bytes: 12 * frame_bytes,
        min_buffer_frames: 5,
        ..Default::default()
    };
    let clock = Arc::new(SongClock::new());
    clock.set_position_ms(1500.0);
    let player = VideoPlayer::open_at(&path, Arc::clone(&clock), 0.0, config, 1500.0).unwrap();
    for position in (1500..3900).step_by(20).map(f64::from) {
        clock.set_position_ms(position);
        wait_for(
            || {
                player
                    .frame_for(position)
                    .is_some_and(|f| (f.ts_ms - position).abs() <= 20.0)
            },
            2000,
        );
        assert!(player.window_bytes() <= 12 * frame_bytes);
    }
    // The last frame stays visible after the end of the video.
    wait_for(
        || player.frame_for(9000.0).is_some_and(|f| f.ts_ms >= 3950.0),
        2000,
    );
}

#[test]
fn color_metadata_comes_from_the_file() {
    let sd = "color=c=white:size=64x48:rate=5:duration=0.6";
    let hd = "color=c=white:size=1280x720:rate=5:duration=0.6";
    let tag = |space, range| {
        [
            "-c:v",
            "libx264",
            "-colorspace",
            space,
            "-color_range",
            range,
            "-pix_fmt",
        ]
    };
    for (i, (source, args, format, matrix, full)) in [
        // Untagged files: the matrix follows the size.
        (sd, tag("2", "0"), "yuv420p", ColorMatrix::Bt601, false),
        (hd, tag("2", "0"), "yuv420p", ColorMatrix::Bt709, false),
        // Tagged files, directly copied and through swscale.
        (sd, tag("bt709", "tv"), "yuv420p", ColorMatrix::Bt709, false),
        (
            sd,
            tag("smpte170m", "pc"),
            "yuvj420p",
            ColorMatrix::Bt601,
            true,
        ),
        (sd, tag("bt709", "tv"), "yuv444p", ColorMatrix::Bt709, false),
    ]
    .into_iter()
    .enumerate()
    {
        let mut codec = args.to_vec();
        codec.push(format);
        let Some(path) = gen_clip(&format!("color-{i}.mp4"), source, &codec) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        // The default open covers hardware download where it is available.
        for mut dec in [
            VideoDecoder::open_software(&path).unwrap(),
            VideoDecoder::open(&path).unwrap(),
        ] {
            let frame = dec.next_frame().expect("frame");
            assert_eq!(
                (frame.matrix, frame.full_range),
                (matrix, full),
                "case {i}, hw {:?}",
                dec.hwaccel_type
            );
        }
    }
}

#[test]
fn pixel_aspect_comes_from_the_file() {
    // PAL widescreen, unspecified, and square pixels.
    for (i, (sar, expected)) in [("64/45", 64.0 / 45.0), ("0/1", 1.0), ("1/1", 1.0)]
        .into_iter()
        .enumerate()
    {
        let Some(path) = gen_clip(
            &format!("sar-{i}.mp4"),
            &format!("color=c=gray:size=720x576:rate=5:duration=0.6,setsar={sar}"),
            &["-pix_fmt", "yuv420p", "-c:v", "libx264"],
        ) else {
            eprintln!("ffmpeg CLI not available - skipping");
            return;
        };
        for mut dec in [
            VideoDecoder::open_software(&path).unwrap(),
            VideoDecoder::open(&path).unwrap(),
        ] {
            let frame = dec.next_frame().expect("frame");
            assert!(
                (frame.pixel_aspect - expected).abs() < 0.001,
                "{sar}: {}",
                frame.pixel_aspect
            );
        }
    }
}
