//! Shared test helpers: minimal 16-bit PCM WAV writer + sine generator
//! (synthetic fixtures only).

use std::path::Path;

pub fn sine(freq: f64, seconds: f64, sample_rate: u32) -> Vec<f32> {
    let n = (seconds * sample_rate as f64).round() as usize;
    (0..n)
        .map(|i| {
            (0.3 * (2.0 * std::f64::consts::PI * freq * i as f64 / sample_rate as f64).sin()) as f32
        })
        .collect()
}

pub fn sine_stereo(freq: f64, seconds: f64, sample_rate: u32, channels: usize) -> Vec<f32> {
    let mono = sine(freq, seconds, sample_rate);
    mono.into_iter()
        .flat_map(|s| std::iter::repeat_n(s, channels))
        .collect()
}

/// Write a 16-bit PCM WAV file.
pub fn write_wav(path: &Path, samples: &[f32], channels: usize, sample_rate: u32) {
    use std::io::Write;
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|s| {
            let v = (s.clamp(-1.0, 1.0) * 32767.0) as i16;
            v.to_le_bytes()
        })
        .collect();
    let mut f = std::fs::File::create(path).unwrap();
    let byte_rate = sample_rate * channels as u32 * 2;
    let block_align = channels as u16 * 2;
    let data_len = data.len() as u32;
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data_len).to_le_bytes()).unwrap();
    f.write_all(b"WAVE").unwrap();
    f.write_all(b"fmt ").unwrap();
    f.write_all(&16u32.to_le_bytes()).unwrap();
    f.write_all(&1u16.to_le_bytes()).unwrap(); // PCM
    f.write_all(&(channels as u16).to_le_bytes()).unwrap();
    f.write_all(&sample_rate.to_le_bytes()).unwrap();
    f.write_all(&byte_rate.to_le_bytes()).unwrap();
    f.write_all(&block_align.to_le_bytes()).unwrap();
    f.write_all(&16u16.to_le_bytes()).unwrap();
    f.write_all(b"data").unwrap();
    f.write_all(&data_len.to_le_bytes()).unwrap();
    f.write_all(&data).unwrap();
}
