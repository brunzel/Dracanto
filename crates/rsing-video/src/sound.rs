//! A small copy of a song for the phones: AAC in MP4. It says exactly where every
//! moment is, which files like FLAC often do not, so that a browser can jump.

use std::ptr;

use ffmpeg_sys_next as sys;

use crate::decoder::err_str;

/// Enough for the speaker of a phone, and about one megabyte for each minute.
const BIT_RATE: i64 = 128_000;

/// Encode interleaved samples with one or two channels.
pub fn small_sound(samples: &[f32], channels: usize, rate: u32) -> Result<Vec<u8>, String> {
    if !(1..=2).contains(&channels) || rate == 0 || samples.len() < channels {
        return Err(format!("no small copy of {channels} channels at {rate} Hz"));
    }
    Encoder::new(channels, rate)?.encode(samples, channels)
}

/// Everything that FFmpeg has to give back.
struct Encoder {
    codec: *mut sys::AVCodecContext,
    file: *mut sys::AVFormatContext,
    frame: *mut sys::AVFrame,
    packet: *mut sys::AVPacket,
}

fn check(what: &str, ret: i32) -> Result<(), String> {
    match ret {
        0.. => Ok(()),
        _ => Err(err_str(what, ret)),
    }
}

impl Encoder {
    fn new(channels: usize, rate: u32) -> Result<Self, String> {
        // SAFETY: every pointer is checked before its use, and `Drop` frees what exists.
        unsafe {
            // As the decoder does: the encoder reports its averages otherwise.
            sys::av_log_set_level(sys::AV_LOG_FATAL);
            let codec = sys::avcodec_find_encoder(sys::AVCodecID::AV_CODEC_ID_AAC);
            if codec.is_null() {
                return Err("FFmpeg has no AAC encoder".into());
            }
            let mut this = Self {
                codec: sys::avcodec_alloc_context3(codec),
                file: ptr::null_mut(),
                frame: sys::av_frame_alloc(),
                packet: sys::av_packet_alloc(),
            };
            if this.codec.is_null() || this.frame.is_null() || this.packet.is_null() {
                return Err("no memory for the AAC encoder".into());
            }
            let codec_context = &mut *this.codec;
            codec_context.sample_fmt = sys::AVSampleFormat::AV_SAMPLE_FMT_FLTP;
            codec_context.sample_rate = rate as i32;
            codec_context.bit_rate = BIT_RATE;
            codec_context.time_base = sys::AVRational {
                num: 1,
                den: rate as i32,
            };
            sys::av_channel_layout_default(&mut codec_context.ch_layout, channels as i32);
            // MP4 wants the description of the sound in its header.
            codec_context.flags |= sys::AV_CODEC_FLAG_GLOBAL_HEADER as i32;
            // Half the time, and no difference on a phone.
            sys::av_opt_set(
                codec_context.priv_data,
                c"aac_coder".as_ptr(),
                c"fast".as_ptr(),
                0,
            );
            let ret = sys::avcodec_open2(this.codec, codec, ptr::null_mut());
            check("AAC encoder", ret)?;

            let ret = sys::avformat_alloc_output_context2(
                &mut this.file,
                ptr::null(),
                c"mp4".as_ptr(),
                ptr::null(),
            );
            check("MP4", ret)?;
            let stream = sys::avformat_new_stream(this.file, ptr::null());
            if stream.is_null() {
                return Err("no memory for the MP4".into());
            }
            (*stream).time_base = (*this.codec).time_base;
            let ret = sys::avcodec_parameters_from_context((*stream).codecpar, this.codec);
            check("MP4", ret)?;
            check("MP4", sys::avio_open_dyn_buf(&mut (*this.file).pb))?;
            check(
                "MP4",
                sys::avformat_write_header(this.file, ptr::null_mut()),
            )?;
            Ok(this)
        }
    }

    fn encode(mut self, samples: &[f32], channels: usize) -> Result<Vec<u8>, String> {
        // SAFETY: the frame gets buffers for `count` samples of each channel before they
        // are written, and the finished file is copied before it is freed.
        unsafe {
            let size = (*self.codec).frame_size.max(1) as usize;
            for (index, block) in samples.chunks(size * channels).enumerate() {
                let count = block.len() / channels;
                sys::av_frame_unref(self.frame);
                let frame = &mut *self.frame;
                frame.format = (*self.codec).sample_fmt as i32;
                frame.sample_rate = (*self.codec).sample_rate;
                frame.nb_samples = count as i32;
                frame.pts = (index * size) as i64;
                let ret =
                    sys::av_channel_layout_copy(&mut frame.ch_layout, &(*self.codec).ch_layout);
                check("AAC frame", ret)?;
                check("AAC frame", sys::av_frame_get_buffer(self.frame, 0))?;
                for channel in 0..channels {
                    let plane = (*self.frame).data[channel].cast::<f32>();
                    let plane = std::slice::from_raw_parts_mut(plane, count);
                    for (to, from) in plane.iter_mut().zip(block.chunks_exact(channels)) {
                        *to = from[channel];
                    }
                }
                check("AAC", sys::avcodec_send_frame(self.codec, self.frame))?;
                self.write()?;
            }
            check("AAC", sys::avcodec_send_frame(self.codec, ptr::null()))?;
            self.write()?;
            check("MP4", sys::av_write_trailer(self.file))?;

            let mut data = ptr::null_mut();
            let length = sys::avio_close_dyn_buf((*self.file).pb, &mut data);
            (*self.file).pb = ptr::null_mut();
            let file = match length {
                1.. if !data.is_null() => {
                    Ok(std::slice::from_raw_parts(data, length as usize).to_vec())
                }
                _ => Err("the MP4 stayed empty".into()),
            };
            sys::av_free(data.cast());
            file
        }
    }

    /// Move everything that is encoded into the file.
    fn write(&mut self) -> Result<(), String> {
        // SAFETY: codec, file, its only stream and packet live as long as `self`.
        unsafe {
            loop {
                let ret = sys::avcodec_receive_packet(self.codec, self.packet);
                if ret == sys::AVERROR(sys::EAGAIN) || ret == sys::AVERROR_EOF {
                    return Ok(());
                }
                check("AAC", ret)?;
                let stream = *(*self.file).streams;
                (*self.packet).stream_index = 0;
                sys::av_packet_rescale_ts(
                    self.packet,
                    (*self.codec).time_base,
                    (*stream).time_base,
                );
                let ret = sys::av_interleaved_write_frame(self.file, self.packet);
                check("MP4", ret)?;
            }
        }
    }
}

impl Drop for Encoder {
    fn drop(&mut self) {
        // SAFETY: FFmpeg accepts null in all of these, and nobody else has the pointers.
        unsafe {
            if !self.file.is_null() {
                if !(*self.file).pb.is_null() {
                    let mut data = ptr::null_mut();
                    sys::avio_close_dyn_buf((*self.file).pb, &mut data);
                    sys::av_free(data.cast());
                }
                sys::avformat_free_context(self.file);
            }
            sys::avcodec_free_context(&mut self.codec);
            sys::av_frame_free(&mut self.frame);
            sys::av_packet_free(&mut self.packet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_copy_keeps_every_moment_in_its_place() {
        const RATE: usize = 48_000;
        // Quiet, with a short tone at 0.5 s, 3 s and 7.25 s.
        let starts = [RATE / 2, 3 * RATE, 7 * RATE + RATE / 4];
        let mut samples = vec![0.0f32; 8 * RATE * 2];
        for start in starts {
            for i in 0..RATE / 20 {
                let tone = (i as f32 * 0.13).sin() * 0.8;
                samples[(start + i) * 2] = tone;
                samples[(start + i) * 2 + 1] = tone;
            }
        }
        let small = match small_sound(&samples, 2, RATE as u32) {
            Err(error) if error.contains("no AAC encoder") => return eprintln!("skipped: {error}"),
            small => small.unwrap(),
        };
        assert!(small.len() < 200_000, "{}", small.len());
        assert_eq!(&small[4..8], b"ftyp");

        let path = std::env::temp_dir().join(format!("rsing-small-{}.m4a", std::process::id()));
        std::fs::write(&path, &small).unwrap();
        let heard = rsing_audio::decode_audio(&path);
        let _ = std::fs::remove_file(&path);
        let heard = heard.unwrap();
        assert_eq!((heard.channels, heard.sample_rate), (2, RATE as u32));
        for start in starts {
            let from = start - RATE / 5;
            let loud = |frame: &[f32]| frame[0].abs() > 0.25;
            let at = from + heard.samples[from * 2..].chunks(2).position(loud).unwrap();
            assert!(at.abs_diff(start) < RATE / 200, "{at} instead of {start}");
        }
    }

    #[test]
    fn what_cannot_be_encoded_is_an_error() {
        assert!(small_sound(&[], 2, 48_000).is_err());
        assert!(small_sound(&[0.0; 60], 6, 48_000).is_err());
        assert!(small_sound(&[0.0; 60], 2, 12_345).is_err());
    }
}
