//! Pictures of a camera as video frames. The plain formats only change their
//! owner; the shader converts their colors as it does for a video. JPEG is
//! unpacked by FFmpeg, on the thread of the camera.

use std::ptr;

use ffmpeg_sys_next as sys;
use rsing_platform::camera::{Layout, RawFrame};

use crate::decoder::{copy_plane, err_str};
use crate::frame::{chroma_size, Chroma, ColorMatrix, VideoFrame};

/// Turns what a camera delivers into frames for the renderer.
pub struct CameraPictures {
    mirrored: bool,
    /// Created with the first JPEG picture.
    jpeg: Option<JpegDecoder>,
}

impl CameraPictures {
    pub fn new(mirrored: bool) -> Self {
        Self {
            mirrored,
            jpeg: None,
        }
    }

    /// `None` for a picture that cannot be shown.
    pub fn convert(&mut self, raw: RawFrame) -> Option<VideoFrame> {
        let mut frame = match raw.layout {
            Layout::Yuyv => packed(raw)?,
            Layout::Nv12 => nv12(&raw)?,
            Layout::Jpeg => self.unpack(&raw.data)?,
        };
        frame.mirrored = self.mirrored;
        Some(frame)
    }

    fn unpack(&mut self, data: &[u8]) -> Option<VideoFrame> {
        if self.jpeg.is_none() {
            self.jpeg = JpegDecoder::new()
                .inspect_err(|error| eprintln!("[camera] {error}"))
                .ok();
        }
        self.jpeg.as_mut()?.decode(data)
    }
}

fn matrix(raw: &RawFrame) -> ColorMatrix {
    if raw.hd_colors {
        ColorMatrix::Bt709
    } else {
        ColorMatrix::Bt601
    }
}

fn packed(raw: RawFrame) -> Option<VideoFrame> {
    let whole = raw.row_bytes * raw.height as usize <= raw.data.len();
    (whole && raw.row_bytes.is_multiple_of(4)).then(|| VideoFrame {
        width: raw.width,
        height: raw.height,
        chroma: Chroma::Packed {
            row_bytes: raw.row_bytes as u32,
        },
        matrix: matrix(&raw),
        planes: vec![raw.data],
        ..Default::default()
    })
}

fn nv12(raw: &RawFrame) -> Option<VideoFrame> {
    let (width, height) = (raw.width as usize, raw.height as usize);
    let rows = |first: usize, count: usize, bytes: usize| {
        let mut plane = Vec::with_capacity(count * bytes);
        for row in first..first + count {
            let start = row * raw.row_bytes;
            plane.extend_from_slice(raw.data.get(start..start + bytes)?);
        }
        Some(plane)
    };
    let chroma = |size: usize| chroma_size(size as u32) as usize;
    Some(VideoFrame {
        width: raw.width,
        height: raw.height,
        nv12: true,
        matrix: matrix(raw),
        planes: vec![
            rows(0, height, width)?,
            rows(height, chroma(height), chroma(width) * 2)?,
        ],
        ..Default::default()
    })
}

struct JpegDecoder {
    context: *mut sys::AVCodecContext,
    frame: *mut sys::AVFrame,
    packet: *mut sys::AVPacket,
}

// SAFETY: the pointers belong to this value alone, and FFmpeg binds none of
// them to a thread.
unsafe impl Send for JpegDecoder {}

impl JpegDecoder {
    fn new() -> Result<Self, String> {
        // SAFETY: every pointer is checked before its use, and `Drop` frees
        // what exists.
        unsafe {
            let codec = sys::avcodec_find_decoder(sys::AVCodecID::AV_CODEC_ID_MJPEG);
            if codec.is_null() {
                return Err("FFmpeg has no JPEG decoder".into());
            }
            let decoder = Self {
                context: sys::avcodec_alloc_context3(codec),
                frame: sys::av_frame_alloc(),
                packet: sys::av_packet_alloc(),
            };
            if decoder.context.is_null() || decoder.frame.is_null() || decoder.packet.is_null() {
                return Err("no memory for the JPEG decoder".into());
            }
            // More threads would hold pictures back.
            (*decoder.context).thread_count = 1;
            let ret = sys::avcodec_open2(decoder.context, codec, ptr::null_mut());
            if ret < 0 {
                return Err(err_str("JPEG decoder", ret));
            }
            Ok(decoder)
        }
    }

    /// `None` for a damaged picture, or one with an unusual color format.
    fn decode(&mut self, data: &[u8]) -> Option<VideoFrame> {
        // SAFETY: `av_new_packet` allocates `size` bytes and the padding that
        // the decoder needs. The planes are read after a successful decode, in
        // the size that the frame states.
        unsafe {
            let size = i32::try_from(data.len()).ok()?;
            if sys::av_new_packet(self.packet, size) < 0 {
                return None;
            }
            ptr::copy_nonoverlapping(data.as_ptr(), (*self.packet).data, data.len());
            let sent = sys::avcodec_send_packet(self.context, self.packet);
            sys::av_packet_unref(self.packet);
            if sent < 0 || sys::avcodec_receive_frame(self.context, self.frame) < 0 {
                return None;
            }
            let picture = self.picture();
            sys::av_frame_unref(self.frame);
            picture
        }
    }

    /// # Safety
    /// `frame` must hold a decoded picture.
    unsafe fn picture(&self) -> Option<VideoFrame> {
        use sys::AVPixelFormat::*;
        let format = (*self.frame).format;
        let chroma = if [AV_PIX_FMT_YUVJ420P as i32, AV_PIX_FMT_YUV420P as i32].contains(&format) {
            Chroma::Quarter
        } else if [AV_PIX_FMT_YUVJ422P as i32, AV_PIX_FMT_YUV422P as i32].contains(&format) {
            Chroma::Half
        } else {
            return None;
        };
        let mut picture = VideoFrame {
            width: (*self.frame).width as u32,
            height: (*self.frame).height as u32,
            chroma,
            planes: Vec::new(),
            // What the JPEG file format defines.
            matrix: ColorMatrix::Bt601,
            full_range: true,
            ..Default::default()
        };
        let (width, height) = (picture.width as usize, picture.height as usize);
        let (cw, ch) = (picture.chroma_row_bytes(), picture.chroma_height());
        picture.planes = vec![
            copy_plane(self.frame, 0, width, height),
            copy_plane(self.frame, 1, cw, ch),
            copy_plane(self.frame, 2, cw, ch),
        ];
        Some(picture)
    }
}

impl Drop for JpegDecoder {
    fn drop(&mut self) {
        // SAFETY: the functions accept null and are called once.
        unsafe {
            sys::avcodec_free_context(&mut self.context);
            sys::av_frame_free(&mut self.frame);
            sys::av_packet_free(&mut self.packet);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_platform::camera::TestPattern;

    /// A JPEG file from FFmpeg's own encoder, one color per half.
    fn jpeg(format: sys::AVPixelFormat, chroma_rows: usize) -> Option<Vec<u8>> {
        const SIDE: usize = 32;
        // SAFETY: a plain encoder run; every pointer is checked, and the
        // planes have the sizes that the frame states.
        unsafe {
            let codec = sys::avcodec_find_encoder(sys::AVCodecID::AV_CODEC_ID_MJPEG);
            if codec.is_null() {
                return None;
            }
            let mut context = sys::avcodec_alloc_context3(codec);
            let mut frame = sys::av_frame_alloc();
            let mut packet = sys::av_packet_alloc();
            (*context).width = SIDE as i32;
            (*context).height = SIDE as i32;
            (*context).pix_fmt = format;
            (*context).color_range = sys::AVColorRange::AVCOL_RANGE_JPEG;
            (*context).time_base = sys::AVRational { num: 1, den: 25 };
            assert!(sys::avcodec_open2(context, codec, ptr::null_mut()) >= 0);
            (*frame).width = SIDE as i32;
            (*frame).height = SIDE as i32;
            (*frame).format = format as i32;
            (*frame).color_range = sys::AVColorRange::AVCOL_RANGE_JPEG;
            assert!(sys::av_frame_get_buffer(frame, 0) >= 0);
            for (plane, (width, rows, left, right)) in [
                (SIDE, SIDE, 60, 200),
                (SIDE / 2, chroma_rows, 100, 150),
                (SIDE / 2, chroma_rows, 170, 90),
            ]
            .into_iter()
            .enumerate()
            {
                for row in 0..rows {
                    for x in 0..width {
                        let at = row * (*frame).linesize[plane] as usize + x;
                        let value = if x < width / 2 { left } else { right };
                        *(*frame).data[plane].add(at) = value;
                    }
                }
            }
            assert!(sys::avcodec_send_frame(context, frame) >= 0);
            assert!(sys::avcodec_receive_packet(context, packet) >= 0);
            let size = (*packet).size as usize;
            let data = std::slice::from_raw_parts((*packet).data, size).to_vec();
            sys::av_packet_free(&mut packet);
            sys::av_frame_free(&mut frame);
            sys::avcodec_free_context(&mut context);
            Some(data)
        }
    }

    #[test]
    fn jpeg_pictures_are_unpacked_with_their_own_colors() {
        for (format, chroma, rows) in [
            (sys::AVPixelFormat::AV_PIX_FMT_YUVJ420P, Chroma::Quarter, 16),
            (sys::AVPixelFormat::AV_PIX_FMT_YUVJ422P, Chroma::Half, 32),
        ] {
            let Some(data) = jpeg(format, rows) else {
                eprintln!("FFmpeg has no JPEG encoder - skipping");
                return;
            };
            let mut pictures = CameraPictures::new(true);
            // Cameras leave rubbish behind the picture. A damaged one does not
            // stop those after it.
            let padded = [data.clone(), vec![0; 100]].concat();
            let damaged = data[..2].to_vec();
            let mut show = |data| {
                let raw = RawFrame::new(32, 32, Layout::Jpeg, data).unwrap();
                pictures.convert(raw)
            };
            for data in [data, padded] {
                let frame = show(data).expect("a picture");
                assert!(show(damaged.clone()).is_none());
                assert_eq!((frame.width, frame.height), (32, 32));
                assert_eq!((frame.chroma, frame.matrix), (chroma, ColorMatrix::Bt601));
                assert!(frame.full_range && frame.mirrored);
                assert_eq!(frame.planes[1].len(), 16 * rows);
                for (plane, x, expected) in [(0, 4, 60), (0, 28, 200), (1, 2, 100), (2, 13, 90)] {
                    let actual = frame.planes[plane][x];
                    assert!(actual.abs_diff(expected) <= 4, "{plane} {x}: {actual}");
                }
            }
        }
    }

    #[test]
    fn plain_pictures_keep_their_bytes() {
        let raw = TestPattern::new(64, 4, Layout::Yuyv).picture(3);
        let bytes = raw.data.clone();
        let frame = CameraPictures::new(false).convert(raw).unwrap();
        assert_eq!(frame.chroma, Chroma::Packed { row_bytes: 128 });
        assert_eq!(frame.planes, [bytes]);
        assert_eq!(frame.matrix, ColorMatrix::Bt601);
        assert!(!frame.mirrored && !frame.full_range);

        let mut raw = TestPattern::new(64, 4, Layout::Yuyv).picture(3);
        raw.hd_colors = true;
        let frame = CameraPictures::new(false).convert(raw).unwrap();
        assert_eq!(frame.matrix, ColorMatrix::Bt709);
    }

    #[test]
    fn padded_rows_are_cut_and_short_pictures_refused() {
        // 4 x 2 pixels in rows of 8 bytes; 99 is the padding.
        let data = [
            [1, 2, 3, 4, 99, 99, 99, 99],
            [5, 6, 7, 8, 99, 99, 99, 99],
            [9, 10, 11, 12, 99, 99, 99, 99],
        ]
        .concat();
        let raw = RawFrame::new(4, 2, Layout::Nv12, data).unwrap();
        assert_eq!(raw.row_bytes, 8);
        let mut pictures = CameraPictures::new(false);
        let mut short = raw.clone();
        let frame = pictures.convert(raw).unwrap();
        assert_eq!(
            frame.planes,
            [vec![1, 2, 3, 4, 5, 6, 7, 8], vec![9, 10, 11, 12]]
        );
        short.data.truncate(18);
        assert!(pictures.convert(short).is_none());
    }
}
