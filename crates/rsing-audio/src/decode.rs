//! Audio decoding to float32 PCM via Symphonia (pure Rust).
//!
//! The source sample rate and channel count are preserved; samples are
//! normalized to interleaved f32 in [-1, 1]. Corrupt packets become silence, so
//! a single bad frame neither fails the whole file nor moves what follows: the
//! song clock counts samples.
//!
//! Sample 0 is the zero of the file's own time stamps. UltraStar Deluxe counts
//! `#GAP` and the notes from there, so charts made for it fit. This has an
//! effect that looks like a mistake: an MP3 begins with the delay of its encoder
//! (25 ms with LAME), even if its header states that delay. Symphonia can cut it
//! off (`enable_gapless`), but then the song would run ahead of its notes, and
//! files without a header would lose their end to an estimated length.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::{FormatOptions, FormatReader, Track};
use symphonia::core::io::{MediaSource, MediaSourceStream};
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use symphonia::core::units::TimeBase;

use crate::edit_list;

/// Decoded audio: interleaved f32 samples (`frames * channels`), native rate.
#[derive(Clone, Debug, PartialEq)]
pub struct DecodedAudio {
    pub samples: Vec<f32>,
    pub channels: usize,
    pub sample_rate: u32,
}

impl DecodedAudio {
    pub fn frames(&self) -> usize {
        self.samples.len().checked_div(self.channels).unwrap_or(0)
    }

    pub fn duration_ms(&self) -> f64 {
        if self.sample_rate == 0 {
            return 0.0;
        }
        self.frames() as f64 / self.sample_rate as f64 * 1000.0
    }

    /// Append silence so that the audio, and with it the song clock, lasts until
    /// `ms`. Does nothing when it is long enough already.
    pub fn extend_to_ms(&mut self, ms: f64) -> Result<(), String> {
        let frames = (ms * self.sample_rate as f64 / 1000.0).ceil().max(0.0) as usize;
        let samples = frames.saturating_mul(self.channels);
        let missing = samples.saturating_sub(self.samples.len());
        self.samples
            .try_reserve_exact(missing)
            .map_err(|e| format!("Audio tail allocation failed: {e}"))?;
        self.samples.resize(self.samples.len() + missing, 0.0);
        Ok(())
    }

    /// Empty audio with the given format (decode failure placeholder).
    pub fn silent(channels: usize, sample_rate: u32) -> Self {
        DecodedAudio {
            samples: Vec::new(),
            channels,
            sample_rate,
        }
    }
}

/// Decode an audio file (MP3/OGG/WAV/FLAC/M4A/…) to interleaved f32 PCM.
pub fn decode_audio(path: impl AsRef<Path>) -> Result<DecodedAudio, String> {
    decode_audio_limited(path, usize::MAX)
}

/// Decode with a hard PCM byte budget, failing before growing beyond it.
///
/// Damaged files can make the third-party decoder panic. That is reported as
/// an ordinary error, because callers decode on long-lived worker threads.
pub fn decode_audio_limited(
    path: impl AsRef<Path>,
    max_bytes: usize,
) -> Result<DecodedAudio, String> {
    let path = path.as_ref();
    // Unwind safety: everything the closure mutates is dropped with it.
    let audio = std::panic::catch_unwind(|| decode_file(path, max_bytes))
        .unwrap_or_else(|_| Err(format!("{}: damaged audio file", path.display())))?;
    if audio.sample_rate == 0 || audio.channels == 0 {
        return Err(format!("{}: invalid audio format", path.display()));
    }
    Ok(audio)
}

fn probe(
    source: Box<dyn MediaSource>,
    extension: Option<&str>,
) -> Result<Box<dyn FormatReader>, SymphoniaError> {
    let mut hint = Hint::new();
    if let Some(extension) = extension {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe().format(
        &hint,
        MediaSourceStream::new(source, Default::default()),
        &FormatOptions::default(),
        &MetadataOptions::default(),
    )?;
    Ok(probed.format)
}

fn open_format(path: &Path) -> Result<Box<dyn FormatReader>, String> {
    let open = || File::open(path).map_err(|e| format!("{}: {e}", path.display()));
    let extension = path.extension().and_then(|e| e.to_str());
    probe(Box::new(open()?), extension).or_else(|error| {
        open()
            .ok()
            .and_then(|mut file| wrapped_mp3(&mut file).ok().flatten())
            .and_then(|mp3| probe(Box::new(std::io::Cursor::new(mp3)), Some("mp3")).ok())
            .ok_or_else(|| format!("{}: probe failed: {error}", path.display()))
    })
}

/// The MP3 stream inside a RIFF/WAVE file with format tag 0x55, which may follow
/// an ID3 tag. Symphonia's WAV reader knows no compressed MPEG audio.
fn wrapped_mp3(file: &mut File) -> std::io::Result<Option<Vec<u8>>> {
    const MPEG_LAYER_3: [u8; 2] = [0x55, 0];
    let length = file.seek(SeekFrom::End(0))?;
    let mut at = 0;
    let mut read = |at: u64, buffer: &mut [u8]| {
        file.seek(SeekFrom::Start(at))?;
        file.read_exact(buffer)
    };
    let mut head = [0; 12];
    read(at, &mut head)?;
    if head.starts_with(b"ID3") {
        // Four times seven bits, without the header itself.
        let size = head[6..10].iter().fold(0, |n, b| n << 7 | *b as u64);
        at += 10 + size;
        read(at, &mut head)?;
    }
    if !head.starts_with(b"RIFF") || !head.ends_with(b"WAVE") {
        return Ok(None);
    }
    at += 12;
    let mut is_mp3 = false;
    loop {
        let mut chunk = [0; 8];
        read(at, &mut chunk)?;
        at += 8;
        let size = u32::from_le_bytes([chunk[4], chunk[5], chunk[6], chunk[7]]) as u64;
        match &chunk[..4] {
            b"fmt " => {
                let mut tag = [0; 2];
                read(at, &mut tag)?;
                is_mp3 = tag == MPEG_LAYER_3;
            }
            b"data" if is_mp3 => {
                // Streaming tools leave the size empty or at its maximum.
                let rest = length.saturating_sub(at);
                let mut mp3 = vec![0; if size == 0 { rest } else { size.min(rest) } as usize];
                read(at, &mut mp3)?;
                return Ok(Some(mp3));
            }
            b"data" => return Ok(None),
            _ => {}
        }
        // Chunks start at even offsets.
        at += size + size % 2;
    }
}

/// Decoded samples with a hard byte budget.
struct Pcm {
    samples: Vec<f32>,
    max_samples: usize,
}

impl Pcm {
    /// Make room for `count` more samples, failing before the budget is exceeded.
    fn reserve(&mut self, count: usize) -> Result<(), String> {
        let needed = self.samples.len().saturating_add(count);
        if needed > self.max_samples {
            return Err("Decoded audio exceeds memory budget".into());
        }
        if needed > self.samples.capacity() {
            let doubled = self.samples.capacity().saturating_mul(2);
            let capacity = doubled.max(needed).min(self.max_samples);
            self.samples
                .try_reserve_exact(capacity - self.samples.len())
                .map_err(|e| format!("Audio allocation failed: {e}"))?;
        }
        Ok(())
    }

    fn append(&mut self, samples: &[f32]) -> Result<(), String> {
        self.reserve(samples.len())?;
        self.samples.extend_from_slice(samples);
        Ok(())
    }

    fn append_silence(&mut self, count: usize) -> Result<(), String> {
        self.reserve(count)?;
        self.samples.resize(self.samples.len() + count, 0.0);
        Ok(())
    }

    /// Replace the first `skip` samples by silence of another length. Leaving
    /// out everything cannot be meant.
    fn start_with(&mut self, silence: usize, skip: usize) -> Result<(), String> {
        if skip >= self.samples.len() {
            return Ok(());
        }
        self.reserve(silence.saturating_sub(skip))?;
        self.samples
            .splice(..skip, std::iter::repeat_n(0.0, silence));
        Ok(())
    }
}

const LONGEST_PACKET_S: u64 = 2;
/// Sound that begins later than this has a damaged edit list.
const LATEST_START_S: u64 = 60;

fn audio_track(format: &dyn FormatReader) -> Option<&Track> {
    let mut tracks = format.tracks().iter();
    tracks.find(|track| track.codec_params.codec != CODEC_TYPE_NULL)
}

/// Channels and sample rate, as the beginning of the file names them. This is
/// known long before the file is decoded, so an output can be opened meanwhile.
/// The decoded audio has the final say.
pub fn audio_format(path: impl AsRef<Path>) -> Option<(usize, u32)> {
    let path = path.as_ref();
    let known = std::panic::catch_unwind(|| {
        let format = open_format(path).ok()?;
        let params = &audio_track(&*format)?.codec_params;
        // Containers without a channel layout are nearly always stereo.
        let channels = params.channels.map_or(2, |channels| channels.count());
        Some((channels, params.sample_rate?))
    });
    known
        .ok()?
        .filter(|(channels, rate)| *channels > 0 && *rate > 0)
}

fn decode_file(path: &Path, max_bytes: usize) -> Result<DecodedAudio, String> {
    decode_format(open_format(path)?, path, max_bytes)
}

/// Decode a sound file that is part of the program.
pub(crate) fn decode_built_in(
    data: &'static [u8],
    extension: &str,
) -> Result<DecodedAudio, String> {
    let source = Box::new(std::io::Cursor::new(data));
    let format = probe(source, Some(extension)).map_err(|error| error.to_string())?;
    decode_format(format, Path::new(""), usize::MAX)
}

/// `path` only names the file in errors and finds its edit list.
fn decode_format(
    mut format: Box<dyn FormatReader>,
    path: &Path,
    max_bytes: usize,
) -> Result<DecodedAudio, String> {
    let track =
        audio_track(&*format).ok_or_else(|| format!("{}: no audio track", path.display()))?;
    let track_id = track.id;
    let time_base = track.codec_params.time_base;
    // Container headers may omit these (MP4/AAC has no channel layout), so the
    // first decoded packet has the final say.
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(0);
    let mut channels = track.codec_params.channels.map_or(1, |c| c.count());
    let mut format_known = false;

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("{}: decoder failed: {e}", path.display()))?;

    let mut pcm = Pcm {
        samples: Vec::new(),
        max_samples: max_bytes / std::mem::size_of::<f32>(),
    };
    // Duration of undecodable packets, in units of the time base, that is still
    // to be filled with silence. A single one that claims to be longer than any
    // codec allows is damaged in this respect too.
    let mut missing = 0;
    let longest = time_base.map_or(LONGEST_PACKET_S * 48_000, |base| {
        LONGEST_PACKET_S * base.denom as u64 / base.numer.max(1) as u64
    });
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            // End of stream (or a mid-stream reset we cannot recover from).
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break
            }
            Err(SymphoniaError::ResetRequired) => break,
            Err(e) => return Err(format!("{}: demux: {e}", path.display())),
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let capacity = decoded.capacity() as u64;
                let mut buf = SampleBuffer::<f32>::new(capacity, spec);
                buf.copy_interleaved_ref(decoded);
                let packet_channels = spec.channels.count();
                if !format_known {
                    format_known = true;
                    sample_rate = spec.rate;
                    channels = packet_channels;
                }
                if missing > 0 {
                    let frames = duration_frames(missing, time_base, sample_rate);
                    pcm.append_silence(frames.saturating_mul(channels))?;
                    missing = 0;
                }
                if packet_channels == channels {
                    pcm.append(buf.samples())?;
                } else {
                    pcm.append(&adapt_channels(buf.samples(), packet_channels, channels))?;
                }
            }
            // Corrupt packet: silence instead of it, keep going. How many
            // samples that is depends on the format of the decodable packets.
            Err(SymphoniaError::DecodeError(_) | SymphoniaError::IoError(_)) => {
                missing += packet.dur().min(longest);
            }
            Err(e) => return Err(format!("{}: decode: {e}", path.display())),
        }
    }
    if missing > 0 {
        if !format_known {
            return Err(format!("{}: no decodable audio", path.display()));
        }
        let frames = duration_frames(missing, time_base, sample_rate);
        pcm.append_silence(frames.saturating_mul(channels))?;
    }
    if let Some(start) = edit_list::read(path, track_id as usize) {
        let movie = Some(TimeBase::new(1, start.movie_timescale));
        let silence = duration_frames(start.silence, movie, sample_rate);
        let skip = duration_frames(start.skip, time_base, sample_rate);
        if silence as u64 <= LATEST_START_S * sample_rate as u64 {
            pcm.start_with(silence * channels, skip.saturating_mul(channels))?;
        }
    }

    Ok(DecodedAudio {
        samples: pcm.samples,
        channels,
        sample_rate,
    })
}

/// Sample frames that `duration` ticks of the track's time base last. Without a
/// time base the container counts in sample frames.
fn duration_frames(duration: u64, time_base: Option<TimeBase>, sample_rate: u32) -> usize {
    let Some(base) = time_base.filter(|base| base.denom > 0) else {
        return duration as usize;
    };
    let ticks = duration as u128 * base.numer as u128 * sample_rate as u128;
    ((ticks + base.denom as u128 / 2) / base.denom as u128) as usize
}

/// Re-channel a packet that differs from the rest of the stream, keeping its
/// frame count so the song clock stays correct.
fn adapt_channels(samples: &[f32], from: usize, to: usize) -> Vec<f32> {
    if from == 0 {
        return Vec::new();
    }
    samples
        .chunks_exact(from)
        .flat_map(|frame| (0..to).map(|c| frame[c.min(from - 1)]))
        .collect()
}
