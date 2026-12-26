//! Decoder tests with synthetic files.
//! Encoded cases use the `ffmpeg` CLI to generate synthetic files and are
//! skipped when it is unavailable (keeps CI green without FFmpeg).

mod common;

use std::path::PathBuf;

use common::{sine, sine_stereo, write_wav};
use rsing_audio::{audio_format, decode_audio};

fn tmp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("rsing-audio-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn decode_mono_wav() {
    let dir = tmp_dir();
    let path = dir.join("mono.wav");
    write_wav(&path, &sine(440.0, 1.0, 8000), 1, 8000);
    let audio = decode_audio(&path).unwrap();
    assert_eq!(audio.channels, 1);
    assert_eq!(audio.sample_rate, 8000);
    assert_eq!(audio.frames(), 8000);
    assert!((audio.duration_ms() - 1000.0).abs() < 1.0);
    assert!(audio.samples[0].abs() < 1e-4); // sine starts at 0
}

#[test]
fn decode_stereo_wav() {
    let dir = tmp_dir();
    let path = dir.join("stereo.wav");
    write_wav(&path, &sine_stereo(440.0, 0.5, 44100, 2), 2, 44100);
    let audio = decode_audio(&path).unwrap();
    assert_eq!(audio.channels, 2);
    assert_eq!(audio.sample_rate, 44100);
    assert_eq!(audio.frames(), 22050);
}

#[test]
fn decode_preserves_amplitude() {
    let dir = tmp_dir();
    let path = dir.join("amp.wav");
    write_wav(&path, &sine(440.0, 0.5, 8000), 1, 8000);
    let audio = decode_audio(&path).unwrap();
    let peak = audio.samples.iter().fold(0.0f32, |m, s| m.max(s.abs()));
    // 0.3 written through 16-bit quantization (±1 LSB)
    assert!((peak - 0.3).abs() < 0.01, "peak {peak}");
}

#[test]
fn decode_missing_file() {
    let dir = tmp_dir();
    assert!(decode_audio(dir.join("does-not-exist.wav")).is_err());
}

#[test]
fn the_format_is_known_before_the_file_is_decoded() {
    let dir = tmp_dir();
    let mut files = Vec::new();
    for (channels, rate) in [(1, 8_000), (2, 44_100), (2, 48_000)] {
        let path = dir.join(format!("format-{channels}-{rate}.wav"));
        write_wav(
            &path,
            &sine_stereo(440.0, 0.2, rate, channels),
            channels,
            rate,
        );
        files.push(path);
    }
    files.extend(gen_mp3("format.mp3"));
    files.extend(gen_tone("format.m4a", 1.0, 2, &["-codec:a", "aac"]));
    for path in files {
        let audio = decode_audio(&path).unwrap();
        let known = audio_format(&path);
        assert_eq!(known, Some((audio.channels, audio.sample_rate)), "{path:?}");
    }
    std::fs::write(dir.join("format-text.mp3"), "no sound").unwrap();
    for name in ["does-not-exist.wav", "format-text.mp3"] {
        assert_eq!(audio_format(dir.join(name)), None, "{name}");
    }
}

#[test]
fn decode_mp3() {
    let Some(path) = gen_mp3("tone.mp3") else {
        eprintln!("ffmpeg CLI not available — skipping mp3 decode test");
        return;
    };
    let audio = decode_audio(&path).unwrap();
    assert!(audio.frames() > 0);
    assert_eq!(audio.sample_rate, 44100);
}

/// MP4 containers do not state the channel layout of AAC tracks.
#[test]
fn decode_m4a_keeps_channels_and_duration() {
    for channels in [1, 2] {
        let name = format!("tone-{channels}.m4a");
        let Some(path) = gen_tone(&name, 2.0, channels, &["-codec:a", "aac"]) else {
            eprintln!("ffmpeg CLI not available — skipping m4a decode test");
            return;
        };
        let audio = decode_audio(&path).unwrap();
        assert_eq!(audio.channels, channels as usize);
        assert_eq!(audio.sample_rate, 44100);
        // AAC adds up to a few 1024-frame packets of priming and padding.
        assert!(
            (audio.duration_ms() - 2000.0).abs() < 100.0,
            "{channels} ch: {} ms",
            audio.duration_ms()
        );
    }
}

#[test]
fn decode_skips_corrupt_packet() {
    // A single bad frame must not fail the whole file.
    let Some(path) = gen_mp3("corrupt.mp3") else {
        eprintln!("ffmpeg CLI not available — skipping corrupt-packet test");
        return;
    };
    let mut bytes = std::fs::read(&path).unwrap();
    let clean = decode_audio(&path).unwrap().frames();
    // Splice garbage into the middle of the file.
    let mid = bytes.len() / 2;
    let count = 512.min(bytes.len() - mid - 1);
    for i in 0..count {
        bytes[mid + i] = (i * 37 % 251) as u8;
    }
    let bad = dir_join("corrupt_bad.mp3");
    std::fs::write(&bad, &bytes).unwrap();
    let audio = decode_audio(&bad).unwrap();
    assert!(audio.frames() > 0);
    // Most of the file survives; allow a generous margin around the damage.
    assert!(
        audio.frames() >= clean / 2,
        "clean {clean} vs damaged {}",
        audio.frames()
    );
}

/// Byte ranges of the frames of a constant-bitrate MPEG-1 Layer III file.
fn mp3_frames(bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
    const KBIT: [usize; 15] = [
        0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320,
    ];
    let mut frames = Vec::new();
    let mut at = bytes
        .windows(2)
        .position(|w| w[0] == 0xFF && w[1] & 0xFE == 0xFA)
        .expect("MPEG-1 Layer III");
    while at + 4 <= bytes.len() && bytes[at] == 0xFF && bytes[at + 1] & 0xFE == 0xFA {
        let rate = [44_100, 48_000, 32_000][(bytes[at + 2] >> 2 & 3) as usize];
        let padding = (bytes[at + 2] >> 1 & 1) as usize;
        let len = 144_000 * KBIT[(bytes[at + 2] >> 4) as usize] / rate + padding;
        frames.push(at..at + len);
        at += len;
    }
    frames
}

/// Make a mono frame undecodable while its header stays valid: more value pairs
/// than a granule can hold.
fn spoil_frame(bytes: &mut [u8], frame: &std::ops::Range<usize>) {
    bytes[frame.start + 7] |= 0x03;
    bytes[frame.start + 8] |= 0xFE;
}

/// Time of the first sample above half of full scale at or after `from_ms`.
fn onset_ms(audio: &rsing_audio::DecodedAudio, from_ms: f64) -> f64 {
    let ms = |frame: usize| frame as f64 * 1000.0 / audio.sample_rate as f64;
    audio
        .samples
        .chunks_exact(audio.channels)
        .enumerate()
        .find(|(i, frame)| ms(*i) >= from_ms && frame[0].abs() > 0.4)
        .map(|(i, _)| ms(i))
        .expect("a loud part")
}

#[test]
fn undecodable_packets_keep_the_time_of_the_rest() {
    // Silence with a tone from 3.0 to 3.5 s.
    let samples: Vec<f32> = (0..44_100 * 4)
        .map(|i| {
            let loud = (44_100 * 3..44_100 * 7 / 2).contains(&i);
            if loud {
                (i as f32 * 0.06).sin() * 0.8
            } else {
                0.0
            }
        })
        .collect();
    let wav = dir_join("late-tone.wav");
    write_wav(&wav, &samples, 1, 44_100);
    let Some(path) = encode_mp3(&wav, "late-tone.mp3") else {
        eprintln!("ffmpeg CLI not available — skipping undecodable-packet test");
        return;
    };
    let clean = decode_audio(&path).unwrap();
    let mut bytes = std::fs::read(&path).unwrap();
    let frames = mp3_frames(&bytes);
    assert!(frames.len() > 140);
    // Like the start of a file cut out of a longer stream, and damage later on.
    for frame in frames[1..40].iter().chain(&frames[60..70]) {
        spoil_frame(&mut bytes, frame);
    }
    let damaged = dir_join("late-tone-damaged.mp3");
    std::fs::write(&damaged, &bytes).unwrap();
    let audio = decode_audio(&damaged).unwrap();
    assert_eq!(audio.frames(), clean.frames());
    assert!((onset_ms(&audio, 0.0) - onset_ms(&clean, 0.0)).abs() < 1.0);
    // The silence counts towards the budget like decoded audio.
    let limit = audio.samples.len() * 4;
    let limited = rsing_audio::decode::decode_audio_limited;
    assert!(limited(&damaged, limit).is_ok());
    assert!(limited(&damaged, limit - 4).is_err());
}

/// Three seconds of silence with a click that starts at exactly 1 s.
fn click_wav(name: &str, rate: u32) -> PathBuf {
    let mut samples = vec![0.0; rate as usize * 3];
    for (i, sample) in samples[rate as usize..].iter_mut().take(200).enumerate() {
        *sample = (i as f32 * 0.9).cos() * 0.8;
    }
    let path = dir_join(name);
    write_wav(&path, &samples, 1, rate);
    path
}

/// Song time is the time stamp in the file, where UltraStar Deluxe has it too.
/// The delay of an MP3 encoder therefore counts, with and without the header
/// that states it; MP4 and Ogg files put the music itself at zero.
#[test]
fn a_click_is_at_the_same_time_as_in_ultrastar() {
    const MP3: [&str; 4] = ["-codec:a", "libmp3lame", "-b:a", "192k"];
    const AAC: [&str; 4] = ["-codec:a", "aac", "-b:a", "160k"];
    let vbr = ["-codec:a", "libmp3lame", "-q:a", "2"];
    let no_header = [&MP3[..], &["-write_xing", "0"]].concat();
    let vorbis = ["-codec:a", "vorbis", "-strict", "-2", "-ac", "2"];
    let streamed = [&AAC[..], &["-movflags", "empty_moov+delay_moov"]].concat();
    let no_edits = [&AAC[..], &["-use_editlist", "0"]].concat();
    let late = [&["-af", "asetpts=PTS+0.5/TB"], &AAC[..]].concat();
    for rate in [44_100, 48_000] {
        let ms = |samples: f64| samples * 1000.0 / rate as f64;
        // The delay of LAME (576 samples) and of every MP3 decoder (529).
        let mp3_delay = ms(576.0 + 529.0);
        let cases: [(&str, &[&str], f64); 10] = [
            ("flac", &[], 0.0),
            ("ogg", &vorbis, 0.0),
            ("mp3", &MP3, mp3_delay),
            ("mp3", &vbr, mp3_delay),
            ("mp3", &no_header, mp3_delay),
            ("m4a", &AAC, 0.0),
            ("mp4", &AAC, 0.0),
            ("m4a", &streamed, 0.0),
            // Without an edit list nothing tells the delay of the encoder.
            ("m4a", &no_edits, ms(1024.0)),
            // The sound of a video may begin after its picture.
            ("m4a", &late, 500.0),
        ];
        let wav = click_wav(&format!("click-{rate}.wav"), rate);
        let at = onset_ms(&decode_audio(&wav).unwrap(), 0.0);
        assert!((at - 1000.0).abs() < 0.01, "WAV: {at}");
        for (i, (extension, options, delay)) in cases.iter().enumerate() {
            let name = format!("click-{rate}-{i}.{extension}");
            let Some(path) = encode(&wav, &name, options) else {
                eprintln!("ffmpeg CLI not available — skipping click position test");
                return;
            };
            let at = onset_ms(&decode_audio(&path).unwrap(), 0.0);
            let expected = 1000.0 + delay;
            let case = format!("{extension} {options:?} at {rate} Hz");
            assert!((at - expected).abs() < 0.1, "{case}: {at}, not {expected}");
        }
    }
}

/// Offset and length of the packets of an MP4 file with a single track.
fn mp4_packets(bytes: &[u8]) -> Vec<std::ops::Range<usize>> {
    let find = |name: &[u8]| bytes.windows(4).position(|w| w == name).unwrap() + 4;
    let number = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let (sizes, mut at) = (find(b"stsz"), find(b"mdat"));
    (0..number(sizes + 8))
        .map(|i| {
            let start = at;
            at += number(sizes + 12 + i * 4);
            start..at
        })
        .collect()
}

#[test]
fn undecodable_aac_packets_keep_the_time_of_the_rest() {
    let options = ["-codec:a", "aac", "-b:a", "160k"];
    let wav = click_wav("click-aac.wav", 44_100);
    let Some(path) = encode(&wav, "click-aac.m4a", &options) else {
        eprintln!("ffmpeg CLI not available — skipping undecodable-AAC test");
        return;
    };
    let clean = decode_audio(&path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    let packets = mp4_packets(&bytes);
    let spoiled = |range: std::ops::Range<usize>| {
        let mut bytes = bytes.clone();
        for packet in &packets[range] {
            // The reserved bit of a single channel element.
            bytes[packet.start + 1] |= 1;
        }
        let path = dir_join("click-aac-spoiled.m4a");
        std::fs::write(&path, bytes).unwrap();
        decode_audio(&path).unwrap()
    };
    // The first packet stays, because it tells the format, and so does the last,
    // because the file states a shorter length for it. The click is gone, so the
    // spoiled packets really are undecodable.
    let silent = spoiled(1..packets.len() - 1);
    assert_eq!(silent.frames(), clean.frames());
    assert!(silent.samples.iter().all(|sample| sample.abs() < 0.01));
    let audio = spoiled(5..30);
    assert_eq!(audio.frames(), clean.frames());
    assert_eq!(onset_ms(&audio, 0.0), onset_ms(&clean, 0.0));
    assert!((onset_ms(&audio, 0.0) - 1000.0).abs() < 0.1);
}

#[test]
fn a_file_without_any_decodable_packet_is_an_error() {
    let Some(path) = gen_mp3("hopeless.mp3") else {
        eprintln!("ffmpeg CLI not available — skipping undecodable-file test");
        return;
    };
    let mut bytes = std::fs::read(&path).unwrap();
    for frame in &mp3_frames(&bytes) {
        spoil_frame(&mut bytes, frame);
    }
    std::fs::write(&path, &bytes).unwrap();
    assert!(decode_audio(&path).is_err());
}

/// `mp3` in the wrapper that some tools write: optional ID3 tag, RIFF header
/// with format tag 0x55, extra chunk, `data` chunk of the stated size.
fn wrap_mp3(mp3: &[u8], id3_bytes: usize, data_size: u32, trailer: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    if id3_bytes > 0 {
        let n = id3_bytes as u32;
        out.extend_from_slice(b"ID3\x03\x00\x00");
        out.extend([21, 14, 7, 0].map(|shift| (n >> shift & 0x7F) as u8));
        out.resize(10 + id3_bytes, 0);
    }
    out.extend_from_slice(b"RIFF\0\0\0\0WAVEfmt ");
    out.extend_from_slice(&30u32.to_le_bytes());
    out.extend_from_slice(&0x55u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&44_100u32.to_le_bytes());
    out.extend_from_slice(&8_000u32.to_le_bytes());
    out.extend_from_slice(&[0; 18]);
    // An odd chunk is padded to an even offset.
    out.extend_from_slice(b"fact\x03\0\0\0abc\0data");
    out.extend_from_slice(&data_size.to_le_bytes());
    out.extend_from_slice(mp3);
    out.extend_from_slice(trailer);
    let riff = out.len() as u32 - id3_bytes as u32 - if id3_bytes > 0 { 18 } else { 8 };
    let at = out.len() - riff as usize - 4;
    out[at..at + 4].copy_from_slice(&riff.to_le_bytes());
    out
}

#[test]
fn mp3_in_a_wav_wrapper_plays_like_the_plain_file() {
    let Some(path) = gen_mp3("plain.mp3") else {
        eprintln!("ffmpeg CLI not available — skipping wrapped mp3 test");
        return;
    };
    let plain = decode_audio(&path).unwrap();
    let mp3 = std::fs::read(&path).unwrap();
    let wrapped = dir_join("wrapped.mp3");
    let exact = mp3.len() as u32;
    for (id3, size) in [(0, exact), (2038, exact), (2038, 0), (100, u32::MAX)] {
        std::fs::write(&wrapped, wrap_mp3(&mp3, id3, size, b"")).unwrap();
        assert_eq!(decode_audio(&wrapped).unwrap(), plain, "{id3} {size}");
    }
    // Chunks after the music are no music.
    std::fs::write(&wrapped, wrap_mp3(&mp3, 0, exact, &mp3)).unwrap();
    assert_eq!(decode_audio(&wrapped).unwrap(), plain);
    // Truncated headers and other unsupported formats stay errors.
    let bytes = wrap_mp3(&mp3, 100, exact, b"");
    for cut in [4, 60, 112, 130, 160] {
        std::fs::write(&wrapped, &bytes[..cut]).unwrap();
        assert!(decode_audio(&wrapped).is_err(), "cut at {cut}");
    }
}

fn dir_join(name: &str) -> PathBuf {
    tmp_dir().join(name)
}

/// Generate a short synthetic MP3 via the ffmpeg CLI; `None` when absent.
fn gen_mp3(name: &str) -> Option<PathBuf> {
    gen_tone(name, 0.5, 1, &["-codec:a", "libmp3lame", "-b:a", "64k"])
}

fn gen_tone(name: &str, seconds: f64, channels: u32, codec: &[&str]) -> Option<PathBuf> {
    let out = tmp_dir().join(name);
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-y",
            "-loglevel",
            "error",
            "-f",
            "lavfi",
            "-i",
            &format!("sine=frequency=440:duration={seconds}:sample_rate=44100"),
            "-ac",
            &channels.to_string(),
        ])
        .args(codec)
        .arg(&out)
        .status();
    let status = match status {
        Ok(status) => status,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("ffmpeg: {e}"),
    };
    assert!(status.success(), "failed to generate {name}");
    Some(out)
}

fn encode_mp3(wav: &std::path::Path, name: &str) -> Option<PathBuf> {
    encode(wav, name, &["-codec:a", "libmp3lame", "-b:a", "64k"])
}

fn encode(wav: &std::path::Path, name: &str, options: &[&str]) -> Option<PathBuf> {
    let out = dir_join(name);
    let status = std::process::Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(wav)
        .args(options)
        .arg(&out)
        .status();
    match status {
        Ok(status) => assert!(status.success(), "failed to generate {name}"),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
        Err(e) => panic!("ffmpeg: {e}"),
    }
    Some(out)
}

#[test]
fn medley_decode_budget_rejects_oversized_pcm() {
    let path = tmp_dir().join("medley-budget.wav");
    write_wav(&path, &sine(440.0, 1.0, 8000), 1, 8000);
    assert!(rsing_audio::decode::decode_audio_limited(&path, 1000).is_err());
    assert_eq!(
        rsing_audio::decode::decode_audio_limited(&path, 32000)
            .unwrap()
            .frames(),
        8000
    );
}

#[test]
fn invalid_sample_rate_is_an_error_not_a_panic() {
    let path = tmp_dir().join("rate-zero.wav");
    write_wav(&path, &sine(440.0, 0.1, 8000), 1, 8000);
    let mut bytes = std::fs::read(&path).unwrap();
    bytes[24..28].fill(0);
    std::fs::write(&path, &bytes).unwrap();
    assert!(decode_audio(&path).is_err());
}
