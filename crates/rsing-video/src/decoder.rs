//! FFmpeg video decoder (raw `ffmpeg-sys-next` FFI).
//!
//! Decodes to native-color planes (NV12 / YUV420P) — no CPU color
//! conversion (that happens in the fragment shader). Any other pixel
//! format is converted to YUV420P via libswscale (rare). Corrupt packets
//! and frames are skipped, never fatal.

use std::ffi::CString;
use std::path::Path;
use std::ptr;

use ffmpeg_sys_next as sys;

use std::cell::Cell;

use crate::frame::{chroma_size, ColorMatrix, VideoFrame};
use crate::hwaccel::{self, HwDevice};

/// libswscale's bilinear scaler flag, spelled out so the decoder builds
/// against both FFmpeg 7 and FFmpeg 9 bindings (see the `sws` call site).
const SWS_BILINEAR: i32 = 2;
/// Frames decoded during the HW verification pass (see `try_hw_open`).
const HW_VERIFY_FRAMES: usize = 30;
/// Wall-clock budget for the HW verification decode.
const HW_VERIFY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Why a file could not be opened, and what that says about the hw device.
enum OpenError {
    /// The file or its codec is unsuitable; the device is not to blame.
    File(String),
    /// The device or driver is unusable for any file.
    Device(String),
    /// Either of them.
    Unclear(String),
}

impl OpenError {
    fn into_message(self) -> String {
        match self {
            OpenError::File(e) | OpenError::Device(e) | OpenError::Unclear(e) => e,
        }
    }
}

/// FFmpeg's `AV_NOPTS_VALUE`: the time is unknown.
const NO_TIMESTAMP: i64 = i64::MIN;

pub struct VideoDecoder {
    fmt_ctx: *mut sys::AVFormatContext,
    codec_ctx: *mut sys::AVCodecContext,
    frame: *mut sys::AVFrame,
    packet: *mut sys::AVPacket,
    sws: *mut sys::SwsContext,
    stream_index: i32,
    time_base: (i32, u32),
    /// The first timestamp of the stream. MPEG files rarely begin at zero, and
    /// `#VIDEOGAP` counts from the first picture, as in UltraStar Deluxe.
    start_ts: i64,
    pub width: u32,
    pub height: u32,
    /// Container duration in ms (0 when unknown).
    pub duration_ms: f64,
    /// Where the pictures end, if the container says it (else 0). Its sound can be
    /// longer.
    end_ms: f64,
    /// The place of the last seek.
    begin_ms: f64,
    /// Device type actually in use (`None` = software).
    pub hwaccel_type: Option<String>,
    /// Demuxer exhausted; send a null packet once pending input is accepted.
    eof: bool,
    /// Retain the packet across send EAGAIN until the decoder accepts it.
    packet_pending: bool,
    /// Keeps the device alive for the codec context (dropped with decoder).
    #[allow(dead_code)]
    hw_device: Option<HwDevice>,
    /// Stable get_format target (referenced via `opaque` even after moves).
    #[allow(dead_code)]
    hw_fmt_target: Box<Cell<i32>>,
    /// Frames decoded during the HW verification pass, served first.
    pending: std::collections::VecDeque<VideoFrame>,
}

unsafe impl Send for VideoDecoder {}

impl VideoDecoder {
    /// Open `path` with hardware acceleration when available (per
    /// `rsing-platform::hwaccel`), falling back to software. A failed HW
    /// attempt costs one open per device type per session.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_with_hwaccel(path, true)
    }

    /// Open with software decoding only (`RSING_VIDEO_HWACCEL=none`
    /// equivalent; used by tests and the env override).
    pub fn open_software(path: impl AsRef<Path>) -> Result<Self, String> {
        Self::open_with_hwaccel(path, false)
    }

    pub fn open_with_hwaccel(path: impl AsRef<Path>, try_hwaccel: bool) -> Result<Self, String> {
        let path: &Path = path.as_ref();
        if try_hwaccel {
            let available = hwaccel::available_types();
            // Each type is tried at most once per file.
            let mut tried: Vec<String> = Vec::new();
            while let Some(t) = rsing_platform::hwaccel::next_hwaccel_candidate(&|n: &str| {
                available.iter().any(|a| a == n) && !tried.iter().any(|t| t == n)
            }) {
                let error = match Self::try_hw_open(path, &t) {
                    Ok(dec) => {
                        rsing_platform::hwaccel::mark_hwaccel_ok(&t);
                        return Ok(dec);
                    }
                    // Says nothing about the device.
                    Err(OpenError::File(e)) => e,
                    Err(OpenError::Device(e)) => {
                        rsing_platform::hwaccel::mark_hwaccel_failed(&t);
                        format!("{e} (disabled for this session)")
                    }
                    Err(OpenError::Unclear(e)) => {
                        let file = path.to_string_lossy();
                        if rsing_platform::hwaccel::mark_hwaccel_suspect(&t, &file) {
                            format!("{e} (disabled for this session)")
                        } else {
                            e
                        }
                    }
                };
                eprintln!("[rsing-video] hwaccel {t}: {error}, falling back to software");
                tried.push(t);
            }
        }
        Self::open_inner(path, None).map_err(OpenError::into_message)
    }

    fn try_hw_open(path: &Path, type_name: &str) -> Result<Self, OpenError> {
        let device = HwDevice::create(type_name)
            .ok_or_else(|| OpenError::Device(format!("{type_name}: device create failed")))?;
        let dec = Self::open_inner(path, Some(device))?;
        // Verify the HW path end-to-end with a short decode run: device
        // creation alone can succeed while decoding fails, and some streams
        // (e.g. HEVC with missing references) only break — or hang inside
        // the driver, unabortably — on early session restarts. The
        // verification therefore runs on a worker thread with a timeout; on
        // timeout the thread (and decoder) is abandoned and software takes
        // over. All verification frames are kept (served from `pending`).
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::Builder::new()
            .name(format!("rsing-hw-verify-{type_name}"))
            .spawn(move || {
                let mut dec = dec;
                let mut frames = std::collections::VecDeque::new();
                for _ in 0..HW_VERIFY_FRAMES {
                    match dec.next_frame() {
                        Some(f) => frames.push_back(f),
                        None => break,
                    }
                }
                let ok = !frames.is_empty();
                let _ = tx.send((dec, frames, ok));
            })
            .map_err(|e| OpenError::File(format!("spawn verify thread: {e}")))?;
        match rx.recv_timeout(HW_VERIFY_TIMEOUT) {
            Ok((mut dec, first, true)) => {
                dec.pending = first;
                Ok(dec)
            }
            Ok((_dec, _first, false)) => Err(OpenError::Unclear(format!(
                "{type_name}: verification decode produced no frames"
            ))),
            Err(_) => Err(OpenError::Device(format!(
                "{type_name}: verification timed out ({HW_VERIFY_TIMEOUT:?}) — driver hang"
            ))),
        }
    }

    fn open_inner(path: &Path, hw_device: Option<HwDevice>) -> Result<Self, OpenError> {
        let path_str = path
            .to_str()
            .ok_or_else(|| OpenError::File("non-UTF8 path".to_string()))?;
        let path_c =
            CString::new(path_str).map_err(|_| OpenError::File("nul in path".to_string()))?;

        // Silence FFmpeg's own logging (POC warnings on non-keyframe starts
        // etc.); the decoder surfaces real failures as errors.
        unsafe { sys::av_log_set_level(sys::AV_LOG_FATAL) };

        let mut fmt_ctx: *mut sys::AVFormatContext = ptr::null_mut();
        let ret = unsafe {
            sys::avformat_open_input(&mut fmt_ctx, path_c.as_ptr(), ptr::null(), ptr::null_mut())
        };
        if ret < 0 {
            return Err(OpenError::File(err_str("open", ret)));
        }
        let ret = unsafe { sys::avformat_find_stream_info(fmt_ctx, ptr::null_mut()) };
        if ret < 0 {
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            return Err(OpenError::File(err_str("find_stream_info", ret)));
        }

        let stream_index = unsafe {
            sys::av_find_best_stream(
                fmt_ctx,
                sys::AVMediaType::AVMEDIA_TYPE_VIDEO,
                -1,
                -1,
                ptr::null_mut(),
                0,
            )
        };
        if stream_index < 0 {
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            return Err(OpenError::File("no video stream".to_string()));
        }
        let stream_index = stream_index as usize;

        let params = unsafe {
            {
                let st_ptr = *(*fmt_ctx).streams.add(stream_index);
                (*st_ptr).codecpar
            }
        };
        let codec = unsafe { sys::avcodec_find_decoder((*params).codec_id) };
        if codec.is_null() {
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            return Err(OpenError::File("no decoder for codec".to_string()));
        }
        let mut codec_ctx = unsafe { sys::avcodec_alloc_context3(codec) };
        if codec_ctx.is_null() {
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            return Err(OpenError::File("alloc codec ctx".to_string()));
        }
        let ret = unsafe { sys::avcodec_parameters_to_context(codec_ctx, params) };
        if ret < 0 {
            unsafe { sys::avcodec_free_context(&mut codec_ctx) };
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            return Err(OpenError::File(err_str("params_to_context", ret)));
        }
        let hw_fmt_target = Box::new(Cell::new(-1));
        if let Some(device) = &hw_device {
            // Codec-level allow list (e.g. videotoolbox HEVC deadlock).
            let codec_id = unsafe { (*params).codec_id };
            if !hwaccel::codec_supported(&device.type_name, codec_id) {
                unsafe { sys::avcodec_free_context(&mut codec_ctx) };
                unsafe { sys::avformat_close_input(&mut fmt_ctx) };
                return Err(OpenError::File(format!(
                    "{}: codec not enabled for this device type",
                    device.type_name
                )));
            }
        }
        if hw_device.is_some() {
            // Frame-threaded decode with a hw device can deadlock (seen with
            // 4K HEVC on videotoolbox in release builds); single-threaded
            // decode is safe and HW decode is fast enough anyway.
            unsafe { (*codec_ctx).thread_count = 1 };
        }
        if let Some(device) = &hw_device {
            if let Err(e) = unsafe { hwaccel::install_on_codec(codec_ctx, device, &hw_fmt_target) }
            {
                unsafe { sys::avcodec_free_context(&mut codec_ctx) };
                unsafe { sys::avformat_close_input(&mut fmt_ctx) };
                return Err(OpenError::Device(e));
            }
        }
        let ret = unsafe { sys::avcodec_open2(codec_ctx, codec, ptr::null_mut()) };
        if ret < 0 {
            unsafe { sys::avcodec_free_context(&mut codec_ctx) };
            unsafe { sys::avformat_close_input(&mut fmt_ctx) };
            if hw_device.is_some() {
                return Err(OpenError::Unclear(format!(
                    "codec_open2 with {}: {}",
                    hw_device.as_ref().unwrap().type_name,
                    err_str("", ret)
                )));
            }
            return Err(OpenError::File(err_str("codec_open2", ret)));
        }

        let time_base = unsafe {
            let st_ptr = *(*fmt_ctx).streams.add(stream_index);
            ((*st_ptr).time_base.num, (*st_ptr).time_base.den as u32)
        };
        let start_ts = unsafe {
            let st_ptr = *(*fmt_ctx).streams.add(stream_index);
            (*st_ptr).start_time
        };
        let duration_ms = unsafe {
            let d = (*fmt_ctx).duration;
            if d > 0 {
                d as f64 / (sys::AV_TIME_BASE as f64) * 1000.0
            } else {
                0.0
            }
        };

        let end_ms = unsafe {
            let ticks = (**(*fmt_ctx).streams.add(stream_index)).duration;
            ticks.max(0) as f64 * time_base.0 as f64 / time_base.1 as f64 * 1000.0
        };

        Ok(VideoDecoder {
            fmt_ctx,
            codec_ctx,
            frame: unsafe { sys::av_frame_alloc() },
            packet: unsafe { sys::av_packet_alloc() },
            sws: ptr::null_mut(),
            stream_index: stream_index as i32,
            time_base,
            start_ts: if start_ts == NO_TIMESTAMP {
                0
            } else {
                start_ts
            },
            width: unsafe { (*codec_ctx).width as u32 },
            height: unsafe { (*codec_ctx).height as u32 },
            duration_ms,
            end_ms,
            begin_ms: 0.0,
            hwaccel_type: hw_device.as_ref().map(|d| d.type_name.clone()),
            eof: false,
            packet_pending: false,
            hw_device,
            hw_fmt_target,
            pending: std::collections::VecDeque::new(),
        })
    }

    /// Seek to the nearest keyframe at or before `target_ms` and reset all
    /// demuxer/decoder state. Subsequent calls to [`Self::next_frame`] decode
    /// forward from there, which is required for accurate presentation at the
    /// requested timestamp (and works for both forward and backward seeks).
    pub fn seek_to_ms(&mut self, target_ms: f64) -> Result<(), String> {
        if !target_ms.is_finite() {
            return Err("seek target must be finite".to_string());
        }
        let target_ms = target_ms.max(0.0);
        let (num, den) = (self.time_base.0 as f64, self.time_base.1 as f64);
        if num <= 0.0 || den <= 0.0 {
            return Err("invalid video stream time base".to_string());
        }
        let timestamp =
            ((target_ms / 1000.0 * den / num).floor() as i64).saturating_add(self.start_ts);
        let ret = unsafe {
            sys::av_seek_frame(
                self.fmt_ctx,
                self.stream_index,
                timestamp,
                sys::AVSEEK_FLAG_BACKWARD,
            )
        };
        if ret < 0 {
            return Err(err_str("seek", ret));
        }

        unsafe {
            if self.packet_pending {
                sys::av_packet_unref(self.packet);
            }
            sys::av_frame_unref(self.frame);
            sys::avcodec_flush_buffers(self.codec_ctx);
            // av_seek_frame resets the demuxer read position; flush any
            // format-level buffered packets before reading from the new one.
            let _ = sys::avformat_flush(self.fmt_ctx);
        }
        self.eof = false;
        self.packet_pending = false;
        self.pending.clear();
        self.begin_ms = target_ms;
        Ok(())
    }

    /// Ask this if there was no picture since the last seek: whether the file is
    /// damaged. Behind the end of the pictures some containers lead to none, and
    /// not every container knows where that is. Then a picture at the beginning
    /// tells that the file is fine. The decoder is somewhere else afterwards.
    pub(crate) fn is_broken(&mut self) -> bool {
        self.begin_ms < self.end_ms || self.seek_to_ms(0.0).is_err() || self.next_frame().is_none()
    }

    /// Next decoded frame, or `None` at end of stream.
    pub fn next_frame(&mut self) -> Option<VideoFrame> {
        if let Some(f) = self.pending.pop_front() {
            return Some(f);
        }
        loop {
            // Drain available output before reading or sending more input.
            match self.receive() {
                Ok(Some(frame)) => return Some(frame),
                Ok(None) => continue, // A corrupt frame was skipped, not EAGAIN.
                Err(sys::AVERROR_EOF) => return None,
                Err(ret) if ret == eagain() => {}
                Err(sys::AVERROR_INVALIDDATA) => continue,
                Err(_) => return None,
            }
            if !self.eof && !self.packet_pending {
                let ret = unsafe { sys::av_read_frame(self.fmt_ctx, self.packet) };
                if ret < 0 {
                    // EOF (or read error): start draining the decoder.
                    self.eof = true;
                } else if unsafe { (*self.packet).stream_index } != self.stream_index {
                    unsafe { sys::av_packet_unref(self.packet) };
                    continue;
                } else {
                    self.packet_pending = true;
                }
            }
            let packet = if self.packet_pending {
                self.packet as *const sys::AVPacket
            } else {
                ptr::null()
            };
            let ret = unsafe { sys::avcodec_send_packet(self.codec_ctx, packet) };
            if ret == eagain() {
                // Neither a rejected packet nor a rejected flush is consumed.
                continue;
            }
            if self.packet_pending {
                unsafe { sys::av_packet_unref(self.packet) };
                self.packet_pending = false;
            }
            if ret == sys::AVERROR_EOF || (ret < 0 && self.eof) {
                return None;
            }
            // Bad packets are skipped; an accepted flush drains until receive EOF.
        }
    }

    /// Keep receive status separate from a successfully received but skipped frame.
    fn receive(&mut self) -> Result<Option<VideoFrame>, i32> {
        let ret = unsafe { sys::avcodec_receive_frame(self.codec_ctx, self.frame) };
        if ret < 0 {
            return Err(ret);
        }
        let ts_ms = unsafe {
            let ts = (*self.frame).best_effort_timestamp;
            if ts == NO_TIMESTAMP {
                0.0
            } else {
                let ts = ts.saturating_sub(self.start_ts).max(0);
                ts as f64 * self.time_base.0 as f64 / self.time_base.1 as f64 * 1000.0
            }
        };
        let w = unsafe { (*self.frame).width as u32 };
        let h = unsafe { (*self.frame).height as u32 };
        if w == 0 || h == 0 {
            unsafe { sys::av_frame_unref(self.frame) };
            return Ok(None);
        }
        let format = unsafe { (*self.frame).format };
        let pixel_aspect = unsafe { self.pixel_aspect() };
        // Hardware-backed frame? Hand its surface to the renderer (zero-copy)
        // or download it to CPU planes; the shader converts YUV->RGB either
        // way.
        let mut frame = if let Some(frame) = unsafe { self.zero_copy_frame(ts_ms) } {
            frame
        } else if unsafe {
            hwaccel::is_hw_format(std::mem::transmute::<i32, sys::AVPixelFormat>(format))
        } {
            match unsafe { hwaccel::download_hw_frame(self.frame) } {
                Some(sw) => {
                    let f = unsafe { self.frame_to_video_frame(sw, ts_ms) };
                    unsafe { sys::av_frame_free(&mut { sw }) };
                    f
                }
                None => {
                    // Transfer failed: skip the frame (corrupt-frame rule).
                    unsafe { sys::av_frame_unref(self.frame) };
                    return Ok(None);
                }
            }
        } else {
            unsafe { self.frame_to_video_frame(self.frame, ts_ms) }
        };
        unsafe { sys::av_frame_unref(self.frame) };
        frame.pixel_aspect = pixel_aspect;
        Ok(Some(frame))
    }

    /// The current frame's VideoToolbox surface without copying it.
    #[cfg(target_os = "macos")]
    unsafe fn zero_copy_frame(&self, ts_ms: f64) -> Option<VideoFrame> {
        let f = self.frame;
        if (*f).format != sys::AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX as i32 {
            return None;
        }
        // FFmpeg stores the CVPixelBufferRef in the fourth plane pointer.
        let buffer = (*f).data[3] as *mut std::ffi::c_void;
        let mut frame =
            VideoFrame::from_pixel_buffer(buffer, (*f).width as u32, (*f).height as u32)?;
        frame.ts_ms = ts_ms;
        frame.matrix = color_matrix(f);
        frame.full_range = is_full_range(f);
        Some(frame)
    }

    #[cfg(not(target_os = "macos"))]
    unsafe fn zero_copy_frame(&self, _ts_ms: f64) -> Option<VideoFrame> {
        None
    }

    /// Pixel aspect of the current frame from the container or the codec.
    /// Missing (0:1) and absurd values count as square pixels.
    unsafe fn pixel_aspect(&self) -> f32 {
        let stream = *(*self.fmt_ctx).streams.add(self.stream_index as usize);
        let sar = sys::av_guess_sample_aspect_ratio(self.fmt_ctx, stream, self.frame);
        let ratio = sar.num as f32 / sar.den as f32;
        if (0.1..=10.0).contains(&ratio) {
            ratio
        } else {
            1.0
        }
    }

    /// Extract a tightly-packed VideoFrame from any CPU-side frame.
    unsafe fn frame_to_video_frame(&mut self, f: *mut sys::AVFrame, ts_ms: f64) -> VideoFrame {
        let w = (*f).width as u32;
        let h = (*f).height as u32;
        let (cw, ch) = (chroma_size(w) as usize, chroma_size(h) as usize);
        let format = (*f).format;
        let matrix = color_matrix(f);
        let full_range = is_full_range(f);
        if format == sys::AVPixelFormat::AV_PIX_FMT_YUV420P as i32
            || format == sys::AVPixelFormat::AV_PIX_FMT_YUVJ420P as i32
        {
            let (y, u, v) = (
                copy_plane(f, 0, w as usize, h as usize),
                copy_plane(f, 1, cw, ch),
                copy_plane(f, 2, cw, ch),
            );
            VideoFrame {
                ts_ms,
                width: w,
                height: h,
                nv12: false,
                planes: vec![y, u, v],
                matrix,
                full_range,
                ..Default::default()
            }
        } else if format == sys::AVPixelFormat::AV_PIX_FMT_NV12 as i32 {
            let (y, uv) = (
                copy_plane(f, 0, w as usize, h as usize),
                copy_plane(f, 1, cw * 2, ch),
            );
            VideoFrame {
                ts_ms,
                width: w,
                height: h,
                nv12: true,
                planes: vec![y, uv],
                matrix,
                full_range,
                ..Default::default()
            }
        } else {
            self.convert_via_swscale(f, ts_ms)
        }
    }

    /// Any other pixel format -> YUV420P via libswscale.
    unsafe fn convert_via_swscale(&mut self, f: *mut sys::AVFrame, ts_ms: f64) -> VideoFrame {
        let (w, h) = ((*f).width, (*f).height);
        let dst_format = sys::AVPixelFormat::AV_PIX_FMT_YUV420P;
        self.sws = sys::sws_getCachedContext(
            self.sws,
            w,
            h,
            std::mem::transmute::<i32, sys::AVPixelFormat>((*f).format),
            w,
            h,
            dst_format,
            // SWS_BILINEAR: a plain constant in FFmpeg 7 bindings but a
            // `SwsFlags` enum variant in FFmpeg 9; its value is 2 in both.
            SWS_BILINEAR,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null(),
        );
        // Scale into an FFmpeg-allocated frame: it has the plane sizes,
        // alignment and padding that swscale's SIMD writers rely on.
        let mut dst = sys::av_frame_alloc();
        let ready = !self.sws.is_null() && !dst.is_null() && {
            (*dst).width = w;
            (*dst).height = h;
            (*dst).format = dst_format as i32;
            sys::av_frame_copy_props(dst, f) >= 0 && sys::av_frame_get_buffer(dst, 0) >= 0
        };
        let frame = if ready {
            sys::sws_scale(
                self.sws,
                (*f).data.as_ptr() as *const *const u8,
                (*f).linesize.as_ptr(),
                0,
                h,
                (*dst).data.as_ptr(),
                (*dst).linesize.as_ptr(),
            );
            let source = sys::av_pix_fmt_desc_get(std::mem::transmute::<i32, sys::AVPixelFormat>(
                (*f).format,
            ));
            let rgb = !source.is_null()
                && ((*source).flags as i64 & sys::AV_PIX_FMT_FLAG_RGB as i64) != 0;
            let jpeg = [
                sys::AVPixelFormat::AV_PIX_FMT_YUVJ422P,
                sys::AVPixelFormat::AV_PIX_FMT_YUVJ444P,
                sys::AVPixelFormat::AV_PIX_FMT_YUVJ440P,
                sys::AVPixelFormat::AV_PIX_FMT_YUVJ411P,
            ]
            .iter()
            .any(|format| *format as i32 == (*f).format);
            let gray = !source.is_null() && (*source).nb_components < 3;
            // swscale turns these into limited range, RGB with BT.601. Other
            // YUV formats keep the matrix and range of the source.
            if rgb || jpeg || gray {
                (*dst).color_range = sys::AVColorRange::AVCOL_RANGE_MPEG;
            }
            if rgb {
                (*dst).colorspace = sys::AVColorSpace::AVCOL_SPC_SMPTE170M;
            }
            self.frame_to_video_frame(dst, ts_ms)
        } else {
            let (w, h) = (w as u32, h as u32);
            let luma = w as usize * h as usize;
            let chroma = chroma_size(w) as usize * chroma_size(h) as usize;
            VideoFrame {
                ts_ms,
                width: w,
                height: h,
                nv12: false,
                planes: vec![vec![16; luma], vec![128; chroma], vec![128; chroma]],
                ..Default::default()
            }
        };
        sys::av_frame_free(&mut dst);
        frame
    }
}

impl Drop for VideoDecoder {
    fn drop(&mut self) {
        unsafe {
            if !self.sws.is_null() {
                sys::sws_freeContext(self.sws);
            }
            sys::av_frame_free(&mut self.frame);
            sys::av_packet_free(&mut self.packet);
            sys::avcodec_free_context(&mut self.codec_ctx);
            sys::avformat_close_input(&mut self.fmt_ctx);
        }
    }
}

unsafe fn is_full_range(f: *const sys::AVFrame) -> bool {
    (*f).format == sys::AVPixelFormat::AV_PIX_FMT_YUVJ420P as i32
        || (*f).color_range as i32 == sys::AVColorRange::AVCOL_RANGE_JPEG as i32
}

/// The matrix stated by the stream, else the usual one for the frame size.
unsafe fn color_matrix(frame: *const sys::AVFrame) -> ColorMatrix {
    use sys::AVColorSpace::*;
    let stated = (*frame).colorspace as i32;
    if stated == AVCOL_SPC_BT709 as i32 {
        ColorMatrix::Bt709
    } else if [AVCOL_SPC_BT470BG, AVCOL_SPC_SMPTE170M, AVCOL_SPC_FCC]
        .iter()
        .any(|space| *space as i32 == stated)
    {
        ColorMatrix::Bt601
    } else if stated == AVCOL_SPC_BT2020_NCL as i32 {
        ColorMatrix::Bt2020
    } else {
        ColorMatrix::guess((*frame).width as u32, (*frame).height as u32)
    }
}

/// Copy plane `i` row-by-row (dropping stride padding).
pub(crate) unsafe fn copy_plane(
    frame: *mut sys::AVFrame,
    i: usize,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let src = (*frame).data[i];
    // Negative for bottom-up images.
    let stride = (*frame).linesize[i] as isize;
    let mut out = vec![0u8; width * height];
    for (row, line) in out.chunks_exact_mut(width).enumerate() {
        line.copy_from_slice(std::slice::from_raw_parts(
            src.offset(row as isize * stride),
            width,
        ));
    }
    out
}

/// EAGAIN as FFmpeg returns it (negated errno; 35 on macOS, 11 elsewhere).
fn eagain() -> i32 {
    #[cfg(target_os = "macos")]
    {
        -35
    }
    #[cfg(not(target_os = "macos"))]
    {
        -11
    }
}

pub(crate) fn err_str(what: &str, ret: i32) -> String {
    // `c_char` is signed on x86_64/macOS but unsigned on aarch64 Linux.
    let mut buf = [0 as std::ffi::c_char; sys::AV_ERROR_MAX_STRING_SIZE];
    unsafe { sys::av_strerror(ret, buf.as_mut_ptr(), buf.len()) };
    let msg = unsafe {
        std::ffi::CStr::from_ptr(buf.as_ptr())
            .to_string_lossy()
            .into_owned()
    };
    format!("{what}: {msg}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_packet_is_retried_and_delayed_frames_are_drained() {
        let path = std::env::temp_dir().join(format!(
            "rsing-video-backpressure-{}.mp4",
            std::process::id()
        ));
        let status = std::process::Command::new("ffmpeg")
            .args([
                "-y",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=32x24:rate=10:duration=4",
                "-c:v",
                "libx264",
                "-x264-params",
                "bframes=3:b-adapt=0",
            ])
            .arg(&path)
            .status();
        let status = match status {
            Ok(status) => status,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                eprintln!("ffmpeg CLI not available - skipping");
                return;
            }
            Err(e) => panic!("ffmpeg: {e}"),
        };
        assert!(status.success());
        let mut dec = VideoDecoder::open_software(&path).unwrap();
        unsafe {
            assert!((*dec.codec_ctx).has_b_frames > 0);
            // Fill output without receiving until a real packet is rejected.
            loop {
                assert!(sys::av_read_frame(dec.fmt_ctx, dec.packet) >= 0);
                let ret = sys::avcodec_send_packet(dec.codec_ctx, dec.packet);
                if ret == eagain() {
                    dec.packet_pending = true;
                    break;
                }
                assert_eq!(ret, 0);
                sys::av_packet_unref(dec.packet);
            }
        }
        let mut timestamps = Vec::new();
        while let Some(frame) = dec.next_frame() {
            timestamps.push(frame.ts_ms);
        }
        assert_eq!(timestamps.len(), 40);
        for (i, ts) in timestamps.iter().enumerate() {
            assert!((ts - i as f64 * 100.0).abs() < 0.01, "frame {i}: {ts}");
        }
        assert!(dec.next_frame().is_none());
        drop(dec);
        std::fs::remove_file(path).unwrap();
    }
}
