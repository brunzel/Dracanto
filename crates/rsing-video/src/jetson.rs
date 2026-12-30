//! The video chip of NVIDIA Jetson modules.
//!
//! Their driver has neither of the interfaces through which FFmpeg reaches a
//! chip from NVIDIA (CUVID and Vulkan video). What reaches it on every release of
//! L4T is `nvv4l2decoder`, NVIDIA's element for GStreamer. So FFmpeg reads the
//! file as always, the packets go through a small GStreamer pipeline, and the
//! pictures come back in the frame that the software decoder would have filled.
//!
//! GStreamer belongs to the system and is opened at run time. Without it, or on
//! any other computer, [`available`] is false.

use std::ffi::{c_char, c_int, c_uint, c_void, CStr, CString};
use std::ptr;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use ffmpeg_sys_next as sys;

use crate::decoder::{eagain, NO_TIMESTAMP};

/// The name in `RSING_VIDEO_HWACCEL`, beside FFmpeg's names of device types.
pub const NAME: &str = "jetson";

/// [`Chip::send`] refuses to begin with this packet, the software decoder can.
pub const NOT_FROM_HERE: c_int = sys::AVERROR_PATCHWELCOME;

/// Without a picture for so long although there is work, the chip counts as stuck.
const STUCK: Duration = Duration::from_secs(3);
/// How long to wait at once for a picture while packets are still queued.
const WAIT: Duration = Duration::from_millis(5);
/// GStreamer has no times before zero, but the first pictures of a file can be.
const ORIGIN_NS: i128 = 1_000_000_000_000;

const STATE_NULL: c_int = 1;
const STATE_PLAYING: c_int = 4;
const STATE_CHANGE_FAILURE: c_int = 0;
const MESSAGE_ERROR: c_uint = 1 << 1;
const MAP_READ: c_int = 1;

type Object = *mut c_void;

/// `GstMiniObject`
#[repr(C)]
struct MiniObject {
    kind: usize,
    refcount: c_int,
    lockstate: c_int,
    flags: c_uint,
    functions: [*mut c_void; 3],
    priv_uint: c_uint,
    priv_pointer: *mut c_void,
}

/// The beginning of `GstBuffer`
#[repr(C)]
struct Buffer {
    object: MiniObject,
    pool: Object,
    pts: u64,
}

/// `GstMapInfo`
#[repr(C)]
struct Map {
    memory: *mut c_void,
    flags: c_int,
    data: *mut u8,
    size: usize,
    maxsize: usize,
    user_data: [*mut c_void; 4],
    reserved: [*mut c_void; 4],
}

macro_rules! functions {
    ($($name:ident($($argument:ty),*) $(-> $result:ty)?;)*) => {
        struct Api {
            $($name: unsafe extern "C" fn($($argument),*) $(-> $result)?,)*
        }

        impl Api {
            /// The library brings GStreamer itself and GLib along.
            unsafe fn load() -> Option<Self> {
                let library = libloading::Library::new("libgstapp-1.0.so.0").ok()?;
                let api = Api {
                    $($name: *library.get(concat!(stringify!($name), "\0").as_bytes()).ok()?,)*
                };
                // GStreamer cannot be unloaded.
                std::mem::forget(library);
                Some(api)
            }
        }
    };
}

functions! {
    gst_init_check(*mut c_int, *mut *mut *mut c_char, *mut *mut c_void) -> c_int;
    gst_element_factory_find(*const c_char) -> Object;
    gst_object_unref(Object);
    gst_mini_object_unref(Object);
    gst_parse_launch(*const c_char, *mut *mut c_void) -> Object;
    gst_bin_get_by_name(Object, *const c_char) -> Object;
    gst_element_set_state(Object, c_int) -> c_int;
    gst_element_get_bus(Object) -> Object;
    gst_bus_pop_filtered(Object, c_uint) -> Object;
    gst_buffer_new_allocate(Object, usize, *mut c_void) -> *mut Buffer;
    gst_buffer_fill(*mut Buffer, usize, *const c_void, usize) -> usize;
    gst_buffer_map(*mut Buffer, *mut Map, c_int) -> c_int;
    gst_buffer_unmap(*mut Buffer, *mut Map);
    gst_app_src_push_buffer(Object, *mut Buffer) -> c_int;
    gst_app_src_end_of_stream(Object) -> c_int;
    gst_app_src_get_current_level_bytes(Object) -> u64;
    gst_app_sink_try_pull_sample(Object, u64) -> Object;
    gst_app_sink_is_eos(Object) -> c_int;
    gst_sample_get_buffer(Object) -> *mut Buffer;
    gst_sample_get_caps(Object) -> Object;
    gst_caps_get_structure(Object, c_uint) -> Object;
    gst_structure_get_int(Object, *const c_char, *mut c_int) -> c_int;
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(|| unsafe {
        if !rsing_platform::display::is_jetson() {
            return None;
        }
        let api = Api::load()?;
        if (api.gst_init_check)(ptr::null_mut(), ptr::null_mut(), ptr::null_mut()) == 0 {
            return None;
        }
        for element in [c"appsrc", c"nvv4l2decoder", c"nvvidconv", c"appsink"] {
            let factory = (api.gst_element_factory_find)(element.as_ptr());
            if factory.is_null() {
                return None;
            }
            (api.gst_object_unref)(factory);
        }
        Some(api)
    })
    .as_ref()
}

/// Whether this computer is a Jetson with NVIDIA's decoder for GStreamer.
pub fn available() -> bool {
    api().is_some()
}

/// What the chip needs to know about a codec: FFmpeg's filter that brings the
/// packets into the form of a byte stream, and how GStreamer calls that.
fn form_of(codec: sys::AVCodecID) -> Option<(&'static CStr, &'static str)> {
    use sys::AVCodecID::*;
    Some(match codec {
        AV_CODEC_ID_H264 => (
            c"h264_mp4toannexb",
            "video/x-h264,stream-format=byte-stream,alignment=au",
        ),
        AV_CODEC_ID_HEVC => (
            c"hevc_mp4toannexb",
            "video/x-h265,stream-format=byte-stream,alignment=au",
        ),
        AV_CODEC_ID_VP8 => (c"null", "video/x-vp8"),
        AV_CODEC_ID_VP9 => (c"null", "video/x-vp9"),
        _ => return None,
    })
}

/// Time stamps of the file in the nanoseconds of GStreamer and back.
#[derive(Clone, Copy)]
struct Times {
    /// Seconds per tick, as a fraction.
    base: (i32, u32),
    start: i64,
}

impl Times {
    fn to_ns(self, ts: i64) -> Option<u64> {
        let ticks = ts as i128 - self.start as i128;
        let ns = ticks * self.base.0 as i128 * 1_000_000_000 / self.base.1 as i128;
        u64::try_from(ns + ORIGIN_NS).ok()
    }

    /// The nearest tick: the driver cuts the time off to microseconds.
    fn to_ts(self, ns: u64) -> i64 {
        let ns = ns as i128 - ORIGIN_NS;
        let tick = self.base.0 as i128 * 1_000_000_000;
        let ticks = (ns * self.base.1 as i128 + tick / 2).div_euclid(tick);
        self.start.saturating_add(ticks as i64)
    }
}

/// A running pipeline.
struct Pipeline {
    api: &'static Api,
    whole: Object,
    source: Object,
    sink: Object,
    bus: Object,
}

impl Pipeline {
    fn start(api: &'static Api, description: &CStr) -> Option<Self> {
        unsafe {
            let whole = (api.gst_parse_launch)(description.as_ptr(), ptr::null_mut());
            if whole.is_null() {
                return None;
            }
            let pipeline = Pipeline {
                api,
                whole,
                source: (api.gst_bin_get_by_name)(whole, c"source".as_ptr()),
                sink: (api.gst_bin_get_by_name)(whole, c"sink".as_ptr()),
                bus: (api.gst_element_get_bus)(whole),
            };
            let parts = [pipeline.source, pipeline.sink, pipeline.bus];
            let started = parts.iter().all(|part| !part.is_null())
                && (api.gst_element_set_state)(whole, STATE_PLAYING) != STATE_CHANGE_FAILURE;
            started.then_some(pipeline)
        }
    }

    fn has_failed(&self) -> bool {
        let message = unsafe { (self.api.gst_bus_pop_filtered)(self.bus, MESSAGE_ERROR) };
        if message.is_null() {
            return false;
        }
        unsafe { (self.api.gst_mini_object_unref)(message) };
        true
    }
}

impl Drop for Pipeline {
    fn drop(&mut self) {
        unsafe {
            (self.api.gst_element_set_state)(self.whole, STATE_NULL);
            for part in [self.source, self.sink, self.bus, self.whole] {
                if !part.is_null() {
                    (self.api.gst_object_unref)(part);
                }
            }
        }
    }
}

/// Takes the place of FFmpeg's decoder: packets in, pictures out.
pub struct Chip {
    pipeline: Pipeline,
    description: CString,
    filter: *mut sys::AVBSFContext,
    packet: *mut sys::AVPacket,
    times: Times,
    /// Pictures before the point where the file was cut. The packets are needed
    /// for the pictures behind it, but nobody shall see them.
    hidden: Vec<i64>,
    /// Whether the chip has got a picture that needs no other.
    begun: bool,
    ended: bool,
}

impl Chip {
    /// `Err` tells why these pictures are nothing for the chip, `Ok(None)` that it
    /// does not start.
    ///
    /// # Safety
    /// `format` must be an open file and `stream` one of its video streams.
    pub unsafe fn open(
        format: *const sys::AVFormatContext,
        stream: *const sys::AVStream,
        start_ts: i64,
    ) -> Result<Option<Self>, String> {
        let params = (*stream).codecpar;
        let Some((filter_name, caps)) = form_of((*params).codec_id) else {
            return Err("not for this codec".to_string());
        };
        // The chip could do more, but not as exactly as the software decoder.
        let plain = [
            sys::AVPixelFormat::AV_PIX_FMT_YUV420P,
            sys::AVPixelFormat::AV_PIX_FMT_YUVJ420P,
        ];
        if !plain.iter().any(|p| *p as i32 == (*params).format) {
            return Err("not for this pixel format".to_string());
        }
        use sys::AVFieldOrder::{AV_FIELD_PROGRESSIVE, AV_FIELD_UNKNOWN};
        if ![AV_FIELD_PROGRESSIVE, AV_FIELD_UNKNOWN].contains(&(*params).field_order) {
            return Err("not for interlaced videos".to_string());
        }
        // Their packets do not say when a picture is shown, only FFmpeg finds out.
        if CStr::from_ptr((*(*format).iformat).name) == c"avi" {
            return Err("not for AVI files".to_string());
        }
        if layout((*params).width, (*params).height).is_none() {
            return Err("not for this size".to_string());
        }
        let Some(api) = api() else {
            return Ok(None);
        };

        let mut filter = ptr::null_mut();
        let kind = sys::av_bsf_get_by_name(filter_name.as_ptr());
        if kind.is_null() || sys::av_bsf_alloc(kind, &mut filter) < 0 {
            return Ok(None);
        }
        (*filter).time_base_in = (*stream).time_base;
        if sys::avcodec_parameters_copy((*filter).par_in, params) < 0
            || sys::av_bsf_init(filter) < 0
        {
            sys::av_bsf_free(&mut filter);
            return Ok(None);
        }
        let description = CString::new(format!(
            "appsrc name=source format=time caps=\"{caps},width={},height={}\" ! nvv4l2decoder \
             ! nvvidconv ! video/x-raw,format=NV12 ! appsink name=sink sync=false max-buffers=4",
            (*params).width,
            (*params).height
        ))
        .expect("no zero in the description");
        let Some(pipeline) = Pipeline::start(api, &description) else {
            sys::av_bsf_free(&mut filter);
            return Ok(None);
        };
        Ok(Some(Chip {
            pipeline,
            description,
            filter,
            packet: sys::av_packet_alloc(),
            times: Times {
                base: ((*stream).time_base.num, (*stream).time_base.den as u32),
                start: start_ts,
            },
            hidden: Vec::new(),
            begun: false,
            ended: false,
        }))
    }

    /// Like `avcodec_send_packet`: null is the end. [`NOT_FROM_HERE`] can only come
    /// before the first picture after the start.
    ///
    /// # Safety
    /// `packet` must be null or a packet of the stream.
    pub unsafe fn send(&mut self, packet: *const sys::AVPacket) -> c_int {
        if self.ended {
            return sys::AVERROR_EOF;
        }
        if packet.is_null() {
            self.ended = true;
            (self.pipeline.api.gst_app_src_end_of_stream)(self.pipeline.source);
            return 0;
        }
        // Without the pictures before them the chip shows nothing for these, but
        // gives their times to the pictures behind.
        if !self.begun && (*packet).flags & sys::AV_PKT_FLAG_KEY as c_int == 0 {
            return 0;
        }
        let mut ret = sys::av_packet_ref(self.packet, packet);
        if ret >= 0 {
            ret = sys::av_bsf_send_packet(self.filter, self.packet);
        }
        if ret < 0 {
            sys::av_packet_unref(self.packet);
            return ret;
        }
        while sys::av_bsf_receive_packet(self.filter, self.packet) >= 0 {
            if !self.begun && !self.can_begin() {
                sys::av_packet_unref(self.packet);
                return NOT_FROM_HERE;
            }
            self.begun = true;
            self.push();
            sys::av_packet_unref(self.packet);
        }
        0
    }

    /// Whether the chip shows this key picture without the ones before it.
    unsafe fn can_begin(&self) -> bool {
        if (*(*self.filter).par_in).codec_id != sys::AVCodecID::AV_CODEC_ID_H264 {
            return true;
        }
        let packet = &*self.packet;
        has_idr(std::slice::from_raw_parts(
            packet.data,
            packet.size as usize,
        ))
    }

    unsafe fn push(&mut self) {
        let api = self.pipeline.api;
        let packet = &*self.packet;
        if packet.pts == NO_TIMESTAMP {
            return;
        }
        let Some(pts) = self.times.to_ns(packet.pts) else {
            return;
        };
        if packet.flags & sys::AV_PKT_FLAG_DISCARD as c_int != 0 {
            self.hidden.push(packet.pts);
        }
        let size = packet.size as usize;
        let buffer = (api.gst_buffer_new_allocate)(ptr::null_mut(), size, ptr::null_mut());
        if buffer.is_null() {
            return;
        }
        (api.gst_buffer_fill)(buffer, 0, packet.data as *const c_void, size);
        (*buffer).pts = pts;
        // Takes the buffer in any case.
        (api.gst_app_src_push_buffer)(self.pipeline.source, buffer);
    }

    /// Like `avcodec_receive_frame`, also in what the errors mean.
    pub fn receive(&mut self) -> Result<Picture, c_int> {
        let api = self.pipeline.api;
        let started = Instant::now();
        loop {
            // The pipeline takes a packet as soon as the chip has room for it. So as
            // long as one is left, the next thing to come is a picture.
            let queued = unsafe { (api.gst_app_src_get_current_level_bytes)(self.pipeline.source) };
            let busy = self.ended || queued > 0;
            let wait = if busy { WAIT } else { Duration::ZERO };
            let sample = unsafe {
                (api.gst_app_sink_try_pull_sample)(self.pipeline.sink, wait.as_nanos() as u64)
            };
            if !sample.is_null() {
                let picture = unsafe { Picture::new(api, sample, self.times) };
                let picture = picture.ok_or(sys::AVERROR_EXTERNAL)?;
                if let Some(i) = self.hidden.iter().position(|ts| *ts == picture.ts) {
                    self.hidden.swap_remove(i);
                    continue;
                }
                return Ok(picture);
            }
            if self.ended && unsafe { (api.gst_app_sink_is_eos)(self.pipeline.sink) } != 0 {
                return Err(sys::AVERROR_EOF);
            }
            if self.pipeline.has_failed() || started.elapsed() > STUCK {
                return Err(sys::AVERROR_EXTERNAL);
            }
            if !busy {
                return Err(eagain());
            }
        }
    }

    /// Forget everything that was sent, before packets from another place come.
    pub fn restart(&mut self) -> bool {
        let Some(pipeline) = Pipeline::start(self.pipeline.api, &self.description) else {
            return false;
        };
        self.pipeline = pipeline;
        unsafe { sys::av_bsf_flush(self.filter) };
        self.hidden.clear();
        self.begun = false;
        self.ended = false;
        true
    }
}

impl Drop for Chip {
    fn drop(&mut self) {
        unsafe {
            sys::av_packet_free(&mut self.packet);
            sys::av_bsf_free(&mut self.filter);
        }
    }
}

/// A picture in NV12 in the memory of GStreamer.
pub struct Picture {
    api: &'static Api,
    sample: Object,
    buffer: *mut Buffer,
    map: Map,
    width: c_int,
    height: c_int,
    ts: i64,
}

impl Picture {
    /// Takes the sample.
    unsafe fn new(api: &'static Api, sample: Object, times: Times) -> Option<Self> {
        let buffer = (api.gst_sample_get_buffer)(sample);
        let mut picture = Picture {
            api,
            sample,
            buffer,
            map: std::mem::zeroed(),
            width: 0,
            height: 0,
            ts: 0,
        };
        let caps = (api.gst_sample_get_caps)(sample);
        if buffer.is_null() || caps.is_null() {
            picture.buffer = ptr::null_mut();
            return None;
        }
        let structure = (api.gst_caps_get_structure)(caps, 0);
        (api.gst_structure_get_int)(structure, c"width".as_ptr(), &mut picture.width);
        (api.gst_structure_get_int)(structure, c"height".as_ptr(), &mut picture.height);
        if (api.gst_buffer_map)(buffer, &mut picture.map, MAP_READ) == 0 {
            picture.buffer = ptr::null_mut();
            return None;
        }
        picture.ts = times.to_ts((*buffer).pts);
        let size = layout(picture.width, picture.height).map(|(_, _, size)| size);
        (size == Some(picture.map.size)).then_some(picture)
    }

    /// Let an empty frame point to this picture. It must not outlive it.
    ///
    /// # Safety
    /// `frame` must be an empty frame, and `params` those of the stream.
    pub unsafe fn lend(&self, frame: *mut sys::AVFrame, params: *const sys::AVCodecParameters) {
        let (stride, chroma, _) =
            layout(self.width, self.height).expect("checked when the picture came");
        (*frame).format = sys::AVPixelFormat::AV_PIX_FMT_NV12 as c_int;
        (*frame).width = self.width;
        (*frame).height = self.height;
        (*frame).data[0] = self.map.data;
        (*frame).data[1] = self.map.data.add(chroma);
        (*frame).linesize[0] = stride as c_int;
        (*frame).linesize[1] = stride as c_int;
        (*frame).best_effort_timestamp = self.ts;
        (*frame).colorspace = (*params).color_space;
        (*frame).color_range = (*params).color_range;
        (*frame).sample_aspect_ratio = (*params).sample_aspect_ratio;
    }
}

impl Drop for Picture {
    fn drop(&mut self) {
        unsafe {
            if !self.buffer.is_null() {
                (self.api.gst_buffer_unmap)(self.buffer, &mut self.map);
            }
            (self.api.gst_mini_object_unref)(self.sample);
        }
    }
}

/// Whether H.264 in the form of a byte stream has an IDR picture. A video with open
/// groups has other key pictures, too, and the chip waits for this one.
fn has_idr(stream: &[u8]) -> bool {
    let kinds = stream
        .windows(4)
        .filter(|bytes| bytes.starts_with(&[0, 0, 1]));
    kinds.map(|bytes| bytes[3] & 0x1f).any(|kind| kind == 5)
}

/// How GStreamer lays out NV12 without other wishes: bytes per line, where the
/// colors begin, and the size. Only for widths where the lines need no padding:
/// JetPack 5 cannot copy the others out of the chip, and hands over whatever was in
/// the memory without an error.
fn layout(width: c_int, height: c_int) -> Option<(usize, usize, usize)> {
    let (width, height) = (usize::try_from(width).ok()?, usize::try_from(height).ok()?);
    if width == 0 || height == 0 || width % 4 != 0 {
        return None;
    }
    let chroma = width * height.next_multiple_of(2);
    Some((width, chroma, chroma + chroma / 2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_stamps_survive_the_way_through_the_chip() {
        for base in [(1, 90_000), (1, 15_360), (1, 1_000), (1_001, 30_000)] {
            let times = Times { base, start: 1_234 };
            for ts in [-900, 0, 1, 1_234, 1_235, 98_765_432] {
                let ns = times.to_ns(ts).unwrap();
                // The driver hands back whole microseconds.
                assert_eq!(times.to_ts(ns / 1_000 * 1_000), ts, "{base:?} {ts}");
            }
        }
    }

    #[test]
    fn nv12_layout_of_odd_sizes() {
        assert_eq!(layout(1920, 1080), Some((1920, 2_073_600, 3_110_400)));
        assert_eq!(layout(8, 3), Some((8, 32, 48)));
        assert_eq!(layout(854, 480), None);
        assert_eq!(layout(0, 1080), None);
    }

    #[test]
    fn only_an_idr_picture_is_a_beginning() {
        // Parameter sets, then the picture, with long and short start codes.
        let head = [0, 0, 0, 1, 0x67, 0x64, 0, 0, 0, 1, 0x68, 0xeb];
        let picture = |kind: u8| [&head[..], &[0, 0, 1, kind, 0x88]].concat();
        assert!(has_idr(&picture(0x65)));
        // A recovery point is none.
        assert!(!has_idr(&picture(0x41)));
        assert!(!has_idr(&[]));
    }

    #[test]
    fn structures_have_the_size_of_the_c_ones() {
        if cfg!(target_pointer_width = "64") {
            assert_eq!(std::mem::size_of::<MiniObject>(), 64);
            assert_eq!(std::mem::offset_of!(Buffer, pts), 72);
            assert_eq!(std::mem::size_of::<Map>(), 104);
        }
    }

    #[test]
    fn other_computers_have_no_such_chip() {
        if !rsing_platform::display::is_jetson() {
            assert!(!available());
        }
    }
}
