//! FFmpeg hardware-acceleration plumbing: device creation, the
//! `get_format` negotiation callback, and hw->CPU frame download.
//!
//! The OS preference/env override/session failure cache lives in
//! `rsing-platform::hwaccel`; this module maps device-type names onto
//! FFmpeg types and pixel formats.

use std::ffi::{CStr, CString};
use std::ptr;

use ffmpeg_sys_next as sys;

/// Device types the loaded FFmpeg supports (compiled in), sorted.
pub fn available_types() -> Vec<String> {
    let mut out = Vec::new();
    let mut prev = sys::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE;
    loop {
        let t = unsafe { sys::av_hwdevice_iterate_types(prev) };
        if t == sys::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE {
            break;
        }
        let name = unsafe { CStr::from_ptr(sys::av_hwdevice_get_type_name(t)) };
        out.push(name.to_string_lossy().into_owned());
        prev = t;
    }
    out.sort();
    out
}

/// The hw pixel format for a device type, or `None` for a type without one.
/// Those are never used.
fn hw_pix_fmt(device_type: &str) -> Option<sys::AVPixelFormat> {
    let fmt = match device_type {
        "videotoolbox" => sys::AVPixelFormat::AV_PIX_FMT_VIDEOTOOLBOX,
        "cuda" => sys::AVPixelFormat::AV_PIX_FMT_CUDA,
        "vaapi" => sys::AVPixelFormat::AV_PIX_FMT_VAAPI,
        "d3d11va" => sys::AVPixelFormat::AV_PIX_FMT_D3D11,
        "dxva2" => sys::AVPixelFormat::AV_PIX_FMT_DXVA2_VLD,
        "qsv" => sys::AVPixelFormat::AV_PIX_FMT_QSV,
        "vulkan" => sys::AVPixelFormat::AV_PIX_FMT_VULKAN,
        "vdpau" => sys::AVPixelFormat::AV_PIX_FMT_VDPAU,
        "drm" => sys::AVPixelFormat::AV_PIX_FMT_DRM_PRIME,
        "mediacodec" => sys::AVPixelFormat::AV_PIX_FMT_MEDIACODEC,
        "opencl" => sys::AVPixelFormat::AV_PIX_FMT_OPENCL,
        _ => return None,
    };
    Some(fmt)
}

/// An opened FFmpeg hardware device.
pub struct HwDevice {
    ctx: *mut sys::AVBufferRef,
    pub type_name: String,
}

impl HwDevice {
    /// Create the device; `None` when the type is unknown to this FFmpeg
    /// build or the device/driver is unavailable (counts as a failed
    /// attempt for the session cache).
    pub fn create(type_name: &str) -> Option<Self> {
        let name = CString::new(type_name).ok()?;
        let t = unsafe { sys::av_hwdevice_find_type_by_name(name.as_ptr()) };
        if t == sys::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE {
            return None;
        }
        let mut ctx: *mut sys::AVBufferRef = ptr::null_mut();
        let ret =
            unsafe { sys::av_hwdevice_ctx_create(&mut ctx, t, ptr::null(), ptr::null_mut(), 0) };
        if ret < 0 || ctx.is_null() {
            return None;
        }
        Some(HwDevice {
            ctx,
            type_name: type_name.to_string(),
        })
    }
}

impl Drop for HwDevice {
    fn drop(&mut self) {
        unsafe { sys::av_buffer_unref(&mut self.ctx) };
    }
}

/// Install the device + `get_format` negotiation on a codec context.
///
/// # Safety
/// `codec_ctx` must be a valid, not-yet-opened decoder context.
/// `target` must remain alive at a stable address until the context is freed.
pub unsafe fn install_on_codec(
    codec_ctx: *mut sys::AVCodecContext,
    device: &HwDevice,
    target: &std::cell::Cell<i32>,
) -> Result<(), String> {
    let Some(fmt) = hw_pix_fmt(&device.type_name) else {
        return Err(format!("no hw pixel format for {}", device.type_name));
    };
    target.set(fmt as i32);
    (*codec_ctx).opaque = target.as_ptr() as *mut std::ffi::c_void;
    (*codec_ctx).get_format = Some(pick_hw_format);
    (*codec_ctx).hw_device_ctx = sys::av_buffer_ref(device.ctx);
    if (*codec_ctx).hw_device_ctx.is_null() {
        return Err("av_buffer_ref failed".to_string());
    }
    Ok(())
}

/// `get_format` negotiation: pick the target hw format (passed via
/// `ctx->opaque`), else the first hw format, else software (first entry).
unsafe extern "C" fn pick_hw_format(
    ctx: *mut sys::AVCodecContext,
    fmts: *const sys::AVPixelFormat,
) -> sys::AVPixelFormat {
    let target = if (*ctx).opaque.is_null() {
        -1
    } else {
        *((*ctx).opaque as *const i32)
    };
    let mut first_hw = sys::AVPixelFormat::AV_PIX_FMT_NONE;
    let mut i = 0usize;
    loop {
        let f = *fmts.add(i);
        if f == sys::AVPixelFormat::AV_PIX_FMT_NONE {
            break;
        }
        if first_hw == sys::AVPixelFormat::AV_PIX_FMT_NONE && is_hw_format(f) {
            first_hw = f;
        }
        if f as i32 == target {
            return f;
        }
        i += 1;
    }
    if first_hw != sys::AVPixelFormat::AV_PIX_FMT_NONE {
        first_hw
    } else {
        *fmts // software fallback
    }
}

pub fn is_hw_format(fmt: sys::AVPixelFormat) -> bool {
    unsafe {
        let desc = sys::av_pix_fmt_desc_get(fmt);
        !desc.is_null() && (((*desc).flags as i64) & (sys::AV_PIX_FMT_FLAG_HWACCEL as i64)) != 0
    }
}

/// Whether a device type is enabled for a codec. `videotoolbox` is
/// restricted to H.264: its HEVC session creation can deadlock in XPC
/// (VTDecompressionSessionCreateWithOptions, seen with 4K HEVC on macOS 15 /
/// FFmpeg 7.1) — software HEVC stays realtime anyway.
pub fn codec_supported(device_type: &str, codec_id: sys::AVCodecID) -> bool {
    match device_type {
        "videotoolbox" => codec_id == sys::AVCodecID::AV_CODEC_ID_H264,
        _ => true,
    }
}

/// Download an hw-backed frame into a fresh CPU frame (NV12/YUV420P or
/// whatever `sw_format` is). Returns `None` on transfer failure.
///
/// # Safety
/// `hw_frame` must be a valid AVFrame with an attached hw frames context.
pub unsafe fn download_hw_frame(hw_frame: *mut sys::AVFrame) -> Option<*mut sys::AVFrame> {
    let mut sw = sys::av_frame_alloc();
    if sw.is_null() {
        return None;
    }
    let ret = sys::av_hwframe_transfer_data(sw, hw_frame, 0);
    if ret < 0 {
        sys::av_frame_free(&mut sw);
        return None;
    }
    // Timing, color and aspect metadata are not part of the transfer.
    if sys::av_frame_copy_props(sw, hw_frame) < 0 {
        sys::av_frame_free(&mut sw);
        return None;
    }
    Some(sw)
}
