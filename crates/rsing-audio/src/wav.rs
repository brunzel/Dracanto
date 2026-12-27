//! Writing a mono recording as a WAV file with 16 bits per sample.

use std::fs::File;
use std::io::{BufWriter, Seek, SeekFrom, Write};
use std::path::Path;

const HEADER: u32 = 44;
/// The size fields of the format have 32 bits; no song comes near that.
const MAX_FRAMES: u64 = (u32::MAX as u64 - HEADER as u64) / 2;

/// A WAV file that grows with the recording. The sizes at its beginning are
/// filled in by [`Self::finish`].
pub struct WavWriter {
    file: BufWriter<File>,
    sample_rate: u32,
    frames: u64,
}

impl WavWriter {
    /// Fails if the file exists: nothing is ever overwritten.
    pub fn create(path: &Path, sample_rate: u32) -> std::io::Result<Self> {
        let mut file = BufWriter::new(File::create_new(path)?);
        file.write_all(&header(sample_rate, 0))?;
        Ok(Self {
            file,
            sample_rate,
            frames: 0,
        })
    }

    pub fn frames(&self) -> u64 {
        self.frames
    }

    pub fn write(&mut self, samples: &[f32]) -> std::io::Result<()> {
        let room = (MAX_FRAMES - self.frames).min(samples.len() as u64) as usize;
        for sample in &samples[..room] {
            let value = (sample.clamp(-1.0, 1.0) * 32_767.0).round() as i16;
            self.file.write_all(&value.to_le_bytes())?;
        }
        self.frames += room as u64;
        Ok(())
    }

    pub fn silence(&mut self, frames: u64) -> std::io::Result<()> {
        const ZEROS: [f32; 1024] = [0.0; 1024];
        let mut left = frames.min(MAX_FRAMES - self.frames);
        while left > 0 {
            let now = left.min(ZEROS.len() as u64);
            self.write(&ZEROS[..now as usize])?;
            left -= now;
        }
        Ok(())
    }

    pub fn finish(mut self) -> std::io::Result<()> {
        self.file.seek(SeekFrom::Start(0))?;
        self.file
            .write_all(&header(self.sample_rate, self.frames as u32 * 2))?;
        self.file.flush()
    }
}

fn header(sample_rate: u32, bytes: u32) -> [u8; HEADER as usize] {
    let mut out = [0; HEADER as usize];
    let mut at = 0;
    let mut put = |bytes: &[u8]| {
        out[at..at + bytes.len()].copy_from_slice(bytes);
        at += bytes.len();
    };
    put(b"RIFF");
    put(&(HEADER - 8 + bytes).to_le_bytes());
    put(b"WAVEfmt ");
    put(&16u32.to_le_bytes());
    // Uncompressed, one channel.
    put(&1u16.to_le_bytes());
    put(&1u16.to_le_bytes());
    put(&sample_rate.to_le_bytes());
    put(&(sample_rate * 2).to_le_bytes());
    put(&2u16.to_le_bytes());
    put(&16u16.to_le_bytes());
    put(b"data");
    put(&bytes.to_le_bytes());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_read_back_as_it_was_sung() {
        let path = std::env::temp_dir().join(format!("rsing-wav-{}.wav", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let voice: Vec<f32> = (0..4_410).map(|i| (i as f32 * 0.05).sin() * 0.8).collect();
        let mut wav = WavWriter::create(&path, 44_100).unwrap();
        wav.silence(1_500).unwrap();
        wav.write(&voice).unwrap();
        wav.write(&[7.0, -7.0]).unwrap();
        assert_eq!(wav.frames(), 1_500 + 4_410 + 2);
        wav.finish().unwrap();
        // A second recording does not replace the first one.
        assert!(WavWriter::create(&path, 44_100).is_err());

        let audio = crate::decode_audio(&path).unwrap();
        assert_eq!((audio.sample_rate, audio.channels), (44_100, 1));
        assert_eq!(audio.samples.len(), 1_500 + 4_410 + 2);
        assert!(audio.samples[..1_500].iter().all(|s| *s == 0.0));
        for (read, sung) in audio.samples[1_500..].iter().zip(&voice) {
            assert!((read - sung).abs() < 1e-3);
        }
        assert!(audio.samples[5_910] > 0.99 && audio.samples[5_911] < -0.99);
        std::fs::remove_file(&path).unwrap();
    }
}
