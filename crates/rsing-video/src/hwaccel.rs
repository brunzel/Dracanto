//! FFmpeg hardware-acceleration plumbing: device creation, the
//! `get_format` negotiation callback, and hw->CPU frame download.
//!
//! The OS preference/env override/session failure cache lives in
//! `rsing-platform::hwaccel`; this module finds the FFmpeg decoder and pixel
//! format for a device-type name.

use std::ffi::{CStr, CString};
use std::ptr;
use std::sync::Mutex;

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

/// The decoder for a codec that works with a device type, and the pixel format
/// of its surfaces. `None` if this FFmpeg has none. Whether the driver can do it
/// shows only in the first picture.
pub fn decoder_for(
    device_type: &str,
    codec_id: sys::AVCodecID,
) -> Option<(*const sys::AVCodec, sys::AVPixelFormat)> {
    if !codec_enabled(device_type, codec_id) {
        return None;
    }
    let name = CString::new(device_type).ok()?;
    let device_type = unsafe { sys::av_hwdevice_find_type_by_name(name.as_ptr()) };
    if device_type == sys::AVHWDeviceType::AV_HWDEVICE_TYPE_NONE {
        return None;
    }
    let mut position = ptr::null_mut();
    loop {
        let codec = unsafe { sys::av_codec_iterate(&mut position) };
        if codec.is_null() {
            return None;
        }
        if unsafe { (*codec).id != codec_id || sys::av_codec_is_decoder(codec) == 0 } {
            continue;
        }
        for i in 0.. {
            let config = unsafe { sys::avcodec_get_hw_config(codec, i) };
            if config.is_null() {
                break;
            }
            let (kind, methods, format) =
                unsafe { ((*config).device_type, (*config).methods, (*config).pix_fmt) };
            if kind == device_type
                && methods & sys::AV_CODEC_HW_CONFIG_METHOD_HW_DEVICE_CTX as i32 != 0
            {
                return Some((codec, format));
            }
        }
    }
}

/// Creating these takes 0.1 s (CUDA) and 0.8 s (Vulkan), measured with a GeForce
/// RTX 4070, and the song selection opens one video after the other. So the first
/// video leaves its device open for the others until the program ends.
const KEPT_OPEN: [&str; 2] = ["cuda", "vulkan"];
static OPEN: Mutex<Vec<HwDevice>> = Mutex::new(Vec::new());
/// Held while the device of the same place in [`KEPT_OPEN`] is created. When six
/// videos created a Vulkan device at the same moment, one failed every time and
/// the driver often hung.
static CREATING: [Mutex<()>; KEPT_OPEN.len()] = [const { Mutex::new(()) }; KEPT_OPEN.len()];

/// An opened FFmpeg hardware device.
pub struct HwDevice {
    ctx: *mut sys::AVBufferRef,
    pub type_name: String,
}

// A counted reference; FFmpeg locks the device itself.
unsafe impl Send for HwDevice {}

impl HwDevice {
    /// The device that is open already, or a new one.
    pub fn open(type_name: &str) -> Option<Self> {
        let Some(place) = KEPT_OPEN.iter().position(|t| *t == type_name) else {
            return Self::create(type_name);
        };
        let _alone = CREATING[place].lock().expect("creating a device");
        let open = || OPEN.lock().expect("open devices");
        let known = open()
            .iter()
            .find(|d| d.type_name == type_name)
            .and_then(HwDevice::share);
        if known.is_some() {
            return known;
        }
        // Without the lock of the list: a driver can hang here.
        let device = Self::create(type_name)?;
        open().extend(device.share());
        Some(device)
    }

    /// Do not hand out this device again, for example after a driver failed. The
    /// videos that use it keep it.
    pub fn forget(type_name: &str) {
        let mut open = OPEN.lock().expect("open devices");
        let forgotten = open.extract_if(.., |d| d.type_name == type_name);
        let forgotten: Vec<_> = forgotten.collect();
        // Closing can take as long as opening.
        drop(open);
        drop(forgotten);
    }

    fn share(&self) -> Option<Self> {
        let ctx = unsafe { sys::av_buffer_ref(self.ctx) };
        (!ctx.is_null()).then(|| HwDevice {
            ctx,
            type_name: self.type_name.clone(),
        })
    }

    /// Create the device; `None` when the type is unknown to this FFmpeg
    /// build or the device/driver is unavailable (counts as a failed
    /// attempt for the session cache).
    fn create(type_name: &str) -> Option<Self> {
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

/// Install the device + `get_format` negotiation on a codec context. `format` is
/// the one from [`decoder_for`].
///
/// # Safety
/// `codec_ctx` must be a valid, not-yet-opened decoder context.
/// `target` must remain alive at a stable address until the context is freed.
pub unsafe fn install_on_codec(
    codec_ctx: *mut sys::AVCodecContext,
    device: &HwDevice,
    format: sys::AVPixelFormat,
    target: &std::cell::Cell<i32>,
) -> Result<(), String> {
    target.set(format as i32);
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

/// Whether a device type is enabled for a codec. Only codecs whose pictures are
/// defined to the bit, so that every chip shows the same. For the older ones,
/// such as MPEG-4 in AVI files, copying the picture back takes longer than
/// decoding it here.
///
/// `videotoolbox` is restricted to H.264: its HEVC session creation can deadlock
/// in XPC (VTDecompressionSessionCreateWithOptions, seen with 4K HEVC on macOS 15 /
/// FFmpeg 7.1) — software HEVC stays realtime anyway.
fn codec_enabled(device_type: &str, codec_id: sys::AVCodecID) -> bool {
    use sys::AVCodecID::*;
    match codec_id {
        AV_CODEC_ID_H264 => true,
        AV_CODEC_ID_HEVC | AV_CODEC_ID_VP8 | AV_CODEC_ID_VP9 | AV_CODEC_ID_AV1 => {
            device_type != "videotoolbox"
        }
        _ => false,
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

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use sys::AVCodecID::*;

    /// For tests that open videos on a device: a failed one forgets the device of
    /// all others.
    pub(crate) static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());

    #[test]
    fn only_exact_codecs_go_to_a_device() {
        for device in ["cuda", "vulkan", "vaapi", "d3d11va"] {
            assert!(codec_enabled(device, AV_CODEC_ID_H264));
            assert!(codec_enabled(device, AV_CODEC_ID_HEVC));
            for old in [
                AV_CODEC_ID_MPEG1VIDEO,
                AV_CODEC_ID_MPEG2VIDEO,
                AV_CODEC_ID_MPEG4,
            ] {
                assert!(!codec_enabled(device, old));
            }
        }
        assert!(codec_enabled("videotoolbox", AV_CODEC_ID_H264));
        assert!(!codec_enabled("videotoolbox", AV_CODEC_ID_HEVC));
        assert!(decoder_for("no such device", AV_CODEC_ID_H264).is_none());
    }

    #[test]
    fn one_device_serves_all_videos_until_it_is_forgotten() {
        let _alone = ONE_AT_A_TIME.lock();
        for name in KEPT_OPEN {
            let Some(first) = HwDevice::open(name) else {
                eprintln!("no {name} here - skipping");
                continue;
            };
            let inside = |device: &HwDevice| unsafe { (*device.ctx).data };
            let second = HwDevice::open(name).unwrap();
            assert_eq!(inside(&first), inside(&second), "{name}");
            HwDevice::forget(name);
            let third = HwDevice::open(name).unwrap();
            assert_ne!(inside(&first), inside(&third), "{name}");
            HwDevice::forget(name);
        }
    }

    #[test]
    fn videos_that_start_together_share_one_device() {
        let _alone = ONE_AT_A_TIME.lock();
        for name in KEPT_OPEN {
            if HwDevice::open(name).is_none() {
                eprintln!("no {name} here - skipping");
                continue;
            }
            HwDevice::forget(name);
            let together = std::sync::Barrier::new(6);
            let devices: Vec<HwDevice> = std::thread::scope(|scope| {
                let open = || {
                    together.wait();
                    HwDevice::open(name).expect("a device for each video")
                };
                let threads: Vec<_> = (0..6).map(|_| scope.spawn(open)).collect();
                threads.into_iter().map(|t| t.join().unwrap()).collect()
            });
            let inside = |device: &HwDevice| unsafe { (*device.ctx).data };
            let first = inside(&devices[0]);
            assert!(devices.iter().all(|d| inside(d) == first), "{name}");
            HwDevice::forget(name);
        }
    }
}
