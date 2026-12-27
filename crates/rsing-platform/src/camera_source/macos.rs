//! Cameras of macOS: AVFoundation. macOS unpacks the pictures of every camera
//! to YUYV; the colors stay as they are. An error of the system arrives as a
//! panic, which `quietly` stops. That holds for optimized builds: without
//! optimization, Rust ends the program where the error passes a function of `objc`.
// The macros of `objc` ask for a feature of old versions of clippy.
#![allow(unexpected_cfgs)]

use std::ffi::{c_char, c_void, CStr};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use nokhwa_bindings_macos::{
    current_authorization_status, request_permission_with_callback, AVAuthorizationStatus,
    AVCaptureDevice, AVCaptureDeviceInput, AVCaptureSession, AVCaptureVideoCallback,
    AVCaptureVideoDataOutput,
};
use nokhwa_core::types::{CameraIndex, FrameFormat};
use objc::runtime::{Object, BOOL, NO};
use objc::{class, msg_send, sel, sel_impl};

use super::{refused, TRIES, WAIT};
use crate::camera::{CameraState, Opening, RawFrame};
use crate::camera_format::{ranked, Layout, Offer};

/// A picture that is on its way when the camera stops arrives within this time.
const LAST_PICTURE: Duration = Duration::from_millis(300);

type Pictures = (Vec<u8>, FrameFormat, Option<Duration>);
type Id = *mut Object;

#[link(name = "AVFoundation", kind = "framework")]
extern "C" {}

#[repr(C)]
struct Dimensions {
    width: i32,
    height: i32,
}

#[link(name = "CoreMedia", kind = "framework")]
extern "C" {
    fn CMFormatDescriptionGetMediaSubType(description: *const c_void) -> u32;
    fn CMVideoFormatDescriptionGetDimensions(description: *const c_void) -> Dimensions;
}

/// `false` if the system refused with an exception.
fn quietly(action: impl FnOnce()) -> bool {
    catch_unwind(AssertUnwindSafe(action)).is_ok()
}

/// A text constant of AVFoundation; `None` if this macOS does not have it. Its
/// content is not the same in all versions.
fn constant(name: &CStr) -> Option<Id> {
    extern "C" {
        fn dlsym(library: *const c_void, name: *const c_char) -> *const c_void;
    }
    const ALL_LIBRARIES: isize = -2;
    // SAFETY: the name ends with NUL, and the constants asked for are texts that
    // live as long as the program.
    unsafe {
        let place = dlsym(ALL_LIBRARIES as *const c_void, name.as_ptr()) as *const Id;
        place.as_ref().copied().filter(|text| !text.is_null())
    }
}

/// # Safety
/// `array` must be null or an `NSArray`.
unsafe fn items(array: Id) -> Vec<Id> {
    if array.is_null() {
        return Vec::new();
    }
    let count: usize = msg_send![array, count];
    let item = |i: usize| -> Id { msg_send![array, objectAtIndex: i] };
    (0..count).map(item).collect()
}

/// # Safety
/// `text` must be null or an `NSString`.
unsafe fn string(text: Id) -> String {
    if text.is_null() {
        return String::new();
    }
    let bytes: *const c_char = msg_send![text, UTF8String];
    if bytes.is_null() {
        return String::new();
    }
    CStr::from_ptr(bytes).to_string_lossy().into_owned()
}

/// Ask the player if they have not answered yet.
pub(super) fn permission(opening: &Opening) -> Result<(), CameraState> {
    match current_authorization_status() {
        AVAuthorizationStatus::Authorized => return Ok(()),
        AVAuthorizationStatus::Denied | AVAuthorizationStatus::Restricted => {
            return Err(CameraState::Refused)
        }
        AVAuthorizationStatus::NotDetermined => {}
    }
    opening.asking(true);
    let (send, answer) = mpsc::channel();
    request_permission_with_callback(move |granted| {
        let _ = send.send(granted);
    });
    let granted = loop {
        match answer.recv_timeout(Duration::from_millis(100)) {
            Ok(granted) => break granted,
            Err(mpsc::RecvTimeoutError::Disconnected) => break false,
            Err(mpsc::RecvTimeoutError::Timeout) if opening.cancelled() => {
                return Err(CameraState::Failed)
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
    };
    opening.asking(false);
    granted.then_some(()).ok_or(CameraState::Refused)
}

/// The kinds of cameras to look for, of which this macOS knows some. External
/// ones have had their present name since macOS 14.
fn kinds<T>(known: impl Fn(&CStr) -> Option<T>) -> Vec<T> {
    let built_in = [
        c"AVCaptureDeviceTypeBuiltInWideAngleCamera",
        c"AVCaptureDeviceTypeBuiltInUltraWideCamera",
    ];
    let external = known(c"AVCaptureDeviceTypeExternal")
        .or_else(|| known(c"AVCaptureDeviceTypeExternalUnknown"));
    let built_in = built_in.into_iter().filter_map(&known);
    built_in.chain(external).collect()
}

/// This opens no camera and asks for no permission.
pub(super) fn find() -> Result<Vec<super::Device>, String> {
    let video = constant(c"AVMediaTypeVideo").ok_or("AVFoundation is missing")?;
    let kinds = kinds(constant);
    let mut devices: Vec<super::Device> = Vec::new();
    // SAFETY: the messages have the types that AVFoundation declares, and all
    // objects live at least as long as this thread's autorelease pool.
    unsafe {
        let kinds: Id =
            msg_send![class!(NSArray), arrayWithObjects: kinds.as_ptr() count: kinds.len()];
        let search: Id = msg_send![
            class!(AVCaptureDeviceDiscoverySession),
            discoverySessionWithDeviceTypes: kinds
            mediaType: video
            position: 0isize
        ];
        let found: Id = msg_send![search, devices];
        for camera in items(found) {
            let id = string(msg_send![camera, uniqueID]);
            if devices.iter().all(|device| device.id != id) {
                let name = string(msg_send![camera, localizedName]);
                devices.push(super::Device { name, id });
            }
        }
    }
    Ok(devices)
}

pub(super) struct Device {
    session: AVCaptureSession,
    input: AVCaptureDeviceInput,
    output: AVCaptureVideoDataOutput,
    camera: AVCaptureDevice,
    /// The session collects changes and must not be started or stopped.
    configuring: bool,
    has_input: bool,
    has_output: bool,
    /// Only this program may set up the camera. Without that the session would
    /// choose another format.
    locked: bool,
    size: (u32, u32),
    pictures: flume::Receiver<Pictures>,
    sender: Arc<flume::Sender<Pictures>>,
    _callback: AVCaptureVideoCallback,
}

pub(super) fn open(id: &str, size: (u32, u32)) -> Result<Device, CameraState> {
    let camera = AVCaptureDevice::new(&CameraIndex::String(id.into())).map_err(refused)?;
    let input = AVCaptureDeviceInput::new(&camera).map_err(refused)?;
    let (sender, pictures) = flume::unbounded();
    let sender = Arc::new(sender);
    let callback = AVCaptureVideoCallback::new(c"rsing-camera", &sender).map_err(refused)?;
    // From here on `Device` cleans up.
    let mut device = Device {
        session: AVCaptureSession::new(),
        input,
        output: AVCaptureVideoDataOutput::new(),
        camera,
        configuring: false,
        has_input: false,
        has_output: false,
        locked: false,
        size: (0, 0),
        pictures,
        sender,
        _callback: callback,
    };
    device.start(size)?;
    Ok(device)
}

/// The layout as far as it says how much work a picture is for macOS.
fn layout(code: u32) -> Option<Layout> {
    match &code.to_be_bytes() {
        b"420v" | b"420f" => Some(Layout::Nv12),
        b"2vuy" | b"yuvs" => Some(Layout::Yuyv),
        b"dmb1" | b"jpeg" => Some(Layout::Jpeg),
        _ => None,
    }
}

/// Size and code of an `AVCaptureDeviceFormat`.
///
/// # Safety
/// `format` must be one.
unsafe fn describe(format: Id) -> Option<((u32, u32), u32)> {
    let description: *const c_void = msg_send![format, formatDescription];
    if description.is_null() {
        return None;
    }
    let size = CMVideoFormatDescriptionGetDimensions(description);
    let side = |side: i32| u32::try_from(side).ok();
    let code = CMFormatDescriptionGetMediaSubType(description);
    Some(((side(size.width)?, side(size.height)?), code))
}

/// Everything that the camera can do, each with its format and with a range of
/// rates of this same format. Another one would be an error of the system.
///
/// # Safety
/// `camera` must be an `AVCaptureDevice`.
unsafe fn offers(camera: Id) -> Vec<(Offer, (Id, Id))> {
    let mut offers = Vec::new();
    for format in items(msg_send![camera, formats]) {
        let Some(((width, height), code)) = describe(format) else {
            continue;
        };
        let Some(layout) = layout(code) else {
            continue;
        };
        for range in items(msg_send![format, videoSupportedFrameRateRanges]) {
            let most: f64 = msg_send![range, maxFrameRate];
            let offer = Offer {
                width,
                height,
                layout,
                rate: (most * 1000.0) as u32,
            };
            offers.push((offer, (format, range)));
        }
    }
    offers
}

/// Set a format and the highest rate of one of its ranges.
///
/// # Safety
/// `camera` must be an `AVCaptureDevice` that is locked, with this format and
/// this range.
unsafe fn set_format(camera: Id, format: Id, range: Id) {
    let text =
        |text: &CStr| -> Id { msg_send![class!(NSString), stringWithUTF8String: text.as_ptr()] };
    let _: () = msg_send![camera, setActiveFormat: format];
    let shortest: Id = msg_send![range, valueForKey: text(c"minFrameDuration")];
    for key in [
        c"activeVideoMinFrameDuration",
        c"activeVideoMaxFrameDuration",
    ] {
        let _: () = msg_send![camera, setValue: shortest forKey: text(key)];
    }
}

impl Device {
    fn start(&mut self, size: (u32, u32)) -> Result<(), CameraState> {
        self.output
            .add_delegate(&self._callback)
            .and_then(|()| self.output.set_frame_format(FrameFormat::YUYV))
            .map_err(refused)?;
        self.session.begin_configuration();
        self.configuring = true;
        self.session.add_input(&self.input).map_err(refused)?;
        self.has_input = true;
        // The format after the input: adding it would choose another one.
        self.choose_format(size);
        self.session.add_output(&self.output).map_err(refused)?;
        self.has_output = true;
        self.configuring = false;
        self.session.commit_configuration();
        self.session.start().map_err(refused)?;
        // SAFETY: the camera is alive.
        let active = unsafe { describe(msg_send![self.camera.inner(), activeFormat]) };
        (self.size, _) = active.ok_or(CameraState::Failed)?;
        Ok(())
    }

    /// The best format that can be set. If there is none, the one stays that the
    /// system has chosen.
    fn choose_format(&mut self, size: (u32, u32)) {
        let camera = self.camera.inner();
        let locked = quietly(|| {
            let nothing = std::ptr::null_mut::<Id>();
            // SAFETY: the camera is alive, and no error text is asked for.
            let accepted: BOOL = unsafe { msg_send![camera, lockForConfiguration: nothing] };
            self.locked = accepted != NO;
        });
        if !locked || !self.locked {
            eprintln!("[camera] another program holds its settings");
            return;
        }
        // SAFETY: the formats and ranges belong to this camera, which is locked.
        let mut offered = Vec::new();
        quietly(|| offered = unsafe { offers(camera) });
        ranked(offered, size)
            .into_iter()
            .take(TRIES)
            .any(|(_, (format, range))| {
                // SAFETY: as above.
                quietly(|| unsafe { set_format(camera, format, range) })
            });
    }

    /// A camera that was unplugged only falls silent.
    pub(super) fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
        let Ok(first) = self.pictures.recv_timeout(WAIT) else {
            return Ok(None);
        };
        let (data, ..) = self.pictures.try_iter().last().unwrap_or(first);
        let (width, height) = self.size;
        let Some(mut frame) = RawFrame::new(width, height, Layout::Yuyv, data) else {
            return Ok(None);
        };
        frame.hd_colors = height >= 720;
        Ok(Some(frame))
    }
}

impl Drop for Device {
    /// The backend releases none of its small objects, but the camera is off
    /// after this. No step may keep the next one from being tried.
    fn drop(&mut self) {
        if self.configuring {
            // Stopping before this is an error.
            quietly(|| self.session.commit_configuration());
        }
        if self.has_output {
            quietly(|| self.session.remove_output(&self.output));
        }
        if self.has_input {
            quietly(|| self.session.remove_input(&self.input));
        }
        quietly(|| self.session.stop());
        if self.locked {
            let camera = self.camera.inner();
            // SAFETY: the camera is alive and was locked by `choose_format`.
            quietly(|| unsafe { msg_send![camera, unlockForConfiguration] });
        }
        // The delegate knows the channel only by its address. It must outlive
        // the last picture, and one count of it stays for a very late one.
        std::thread::sleep(LAST_PICTURE);
        std::mem::forget(self.sender.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn external_cameras_are_found_before_and_after_their_new_name() {
        let old = |name: &CStr| {
            let new = [
                c"AVCaptureDeviceTypeExternal",
                c"AVCaptureDeviceTypeBuiltInUltraWideCamera",
            ];
            (!new.contains(&name)).then(|| name.to_owned())
        };
        let wide = c"AVCaptureDeviceTypeBuiltInWideAngleCamera";
        assert_eq!(kinds(old), [wide, c"AVCaptureDeviceTypeExternalUnknown"]);
        let present = kinds(|name| Some(name.to_owned()));
        assert_eq!(present.last().unwrap(), c"AVCaptureDeviceTypeExternal");
        assert_eq!(present.len(), 3, "one name for external cameras is enough");
    }

    #[test]
    fn this_macos_knows_its_constants() {
        // Reading them looks for no camera and asks for nothing.
        assert!(constant(c"AVMediaTypeVideo").is_some());
        assert!(kinds(constant).len() >= 2);
        assert!(constant(c"AVCaptureDeviceTypeOfNobody").is_none());
    }

    #[test]
    fn formats_of_webcams_are_known() {
        let code = |code: &[u8; 4]| layout(u32::from_be_bytes(*code));
        assert_eq!(code(b"420v"), Some(Layout::Nv12));
        assert_eq!(code(b"2vuy"), Some(Layout::Yuyv));
        assert_eq!(code(b"dmb1"), Some(Layout::Jpeg));
        assert_eq!(code(b"dept"), None);
    }

    #[test]
    fn an_error_of_the_system_is_stopped() {
        assert!(quietly(|| {}));
        assert!(!quietly(|| panic!("expected by this test")));
    }
}
