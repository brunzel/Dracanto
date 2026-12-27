//! Cameras of Windows: Media Foundation, with a reader that never blocks. Its
//! functions are looked up at run time, because Windows N has none of them.

use std::ffi::{c_void, CStr};
use std::sync::mpsc::{sync_channel, Receiver, RecvTimeoutError, SyncSender};
use std::sync::OnceLock;

use windows::core::{implement, Interface, Ref, Result, GUID, HRESULT, PCSTR, PWSTR};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LoadLibraryExA, LOAD_LIBRARY_SEARCH_SYSTEM32,
};

use super::library::addresses;
use super::{ended, refused, TRIES, WAIT};
use crate::camera::{CameraState, Layout, Opening, RawFrame};
use crate::camera_format::{ranked, rate, Offer};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;

const CODES: [(GUID, Layout); 3] = [
    (MFVideoFormat_YUY2, Layout::Yuyv),
    (MFVideoFormat_NV12, Layout::Nv12),
    (MFVideoFormat_MJPG, Layout::Jpeg),
];

/// The functions of Media Foundation. Nothing here may call those of the crate
/// `windows`: that would import the libraries again.
struct Functions {
    start: unsafe extern "system" fn(u32, u32) -> HRESULT,
    stop: unsafe extern "system" fn() -> HRESULT,
    attributes: unsafe extern "system" fn(*mut *mut c_void, u32) -> HRESULT,
    cameras: unsafe extern "system" fn(*mut c_void, *mut *mut *mut c_void, *mut u32) -> HRESULT,
    reader: unsafe extern "system" fn(*mut c_void, *mut c_void, *mut *mut c_void) -> HRESULT,
}

// The fields of `Functions` say the types.
#[allow(clippy::missing_transmute_annotations)]
fn functions() -> Option<&'static Functions> {
    static FUNCTIONS: OnceLock<Option<Functions>> = OnceLock::new();
    let load = || {
        let [start, stop, attributes, cameras, reader] = addresses(
            [
                (c"mfplat.dll", c"MFStartup"),
                (c"mfplat.dll", c"MFShutdown"),
                (c"mfplat.dll", c"MFCreateAttributes"),
                (c"mf.dll", c"MFEnumDeviceSources"),
                (c"mfreadwrite.dll", c"MFCreateSourceReaderFromMediaSource"),
            ],
            address,
        )
        .or_else(|| {
            eprintln!("[camera] this Windows has no Media Foundation");
            None
        })?;
        // SAFETY: the addresses belong to these names, and the types are those
        // that the Windows SDK declares. The libraries stay loaded.
        unsafe {
            Some(Functions {
                start: std::mem::transmute::<*const c_void, _>(start),
                stop: std::mem::transmute::<*const c_void, _>(stop),
                attributes: std::mem::transmute::<*const c_void, _>(attributes),
                cameras: std::mem::transmute::<*const c_void, _>(cameras),
                reader: std::mem::transmute::<*const c_void, _>(reader),
            })
        }
    };
    FUNCTIONS.get_or_init(load).as_ref()
}

/// Only the folder of the system is searched, never the one of the game.
fn address(library: &CStr, name: &CStr) -> *const c_void {
    let text = |text: &CStr| PCSTR(text.as_ptr().cast());
    // SAFETY: both texts end with NUL.
    unsafe {
        LoadLibraryExA(text(library), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
            .ok()
            .and_then(|library| GetProcAddress(library, text(name)))
            .map_or(std::ptr::null(), |found| found as *const c_void)
    }
}

/// COM and Media Foundation on this thread, for as long as this lives.
struct Foundation {
    functions: &'static Functions,
    /// COM belongs to a thread, and so does this.
    _here: std::marker::PhantomData<*const ()>,
}

impl Foundation {
    fn start(functions: &'static Functions) -> Result<Self> {
        // SAFETY: plain calls; both are undone in `drop`, on this thread.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let started = (functions.start)(MF_VERSION, MFSTARTUP_NOSOCKET);
            if started.is_err() {
                CoUninitialize();
            }
            started.ok()?;
        }
        Ok(Self {
            functions,
            _here: std::marker::PhantomData,
        })
    }

    fn attributes(&self, count: u32) -> Result<IMFAttributes> {
        let mut attributes = std::ptr::null_mut();
        // SAFETY: on success the pointer is a new object that belongs to us.
        unsafe {
            (self.functions.attributes)(&mut attributes, count).ok()?;
            Ok(IMFAttributes::from_raw(attributes))
        }
    }

    fn cameras(&self) -> Result<Vec<IMFActivate>> {
        let wanted = self.attributes(1)?;
        let (mut list, mut count) = (std::ptr::null_mut::<*mut c_void>(), 0);
        // SAFETY: on success `list` holds `count` objects that belong to us, and
        // its own memory has to be freed. An empty list may be null.
        unsafe {
            wanted.SetGUID(
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE,
                &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID,
            )?;
            (self.functions.cameras)(wanted.as_raw(), &mut list, &mut count).ok()?;
            if list.is_null() {
                return Ok(Vec::new());
            }
            let cameras = (0..count as usize)
                .map(|i| IMFActivate::from_raw(*list.add(i)))
                .collect();
            CoTaskMemFree(Some(list as *const c_void));
            Ok(cameras)
        }
    }
}

impl Drop for Foundation {
    fn drop(&mut self) {
        // SAFETY: `start` succeeded on this thread.
        unsafe {
            let _ = (self.functions.stop)();
            CoUninitialize();
        }
    }
}

fn text(camera: &IMFActivate, key: &GUID) -> Option<String> {
    let (mut text, mut length) = (PWSTR::null(), 0);
    // SAFETY: on success `text` ends with NUL and has to be freed.
    unsafe {
        camera
            .GetAllocatedString(key, &mut text, &mut length)
            .ok()?;
        let value = text.to_string().ok();
        CoTaskMemFree(Some(text.0 as *const c_void));
        value
    }
}

fn id(camera: &IMFActivate) -> Option<String> {
    let key = &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_SYMBOLIC_LINK;
    text(camera, key)
}

/// Windows asks nobody on behalf of a desktop program; the privacy settings
/// decide, and opening tells.
pub(super) fn permission(_opening: &Opening) -> std::result::Result<(), CameraState> {
    functions().map(|_| ()).ok_or(CameraState::Unsupported)
}

pub(super) fn find() -> std::result::Result<Vec<super::Device>, String> {
    let Some(functions) = functions() else {
        return Ok(Vec::new());
    };
    let cameras = Foundation::start(functions).and_then(|foundation| {
        let cameras = foundation.cameras()?;
        let device = |camera: &IMFActivate| {
            let id = id(camera)?;
            let name = text(camera, &MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME);
            Some(super::Device {
                name: name.unwrap_or_else(|| id.clone()),
                id,
            })
        };
        Ok(cameras.iter().filter_map(device).collect())
    });
    cameras.map_err(|error| error.to_string())
}

/// What the reader has to say about the one picture that it was asked for.
enum Answer {
    Picture(Vec<u8>),
    /// A gap in the stream, or a picture that cannot be read.
    Nothing,
    /// The pictures have another format from here on.
    Changed,
    End(String),
}

/// Gets the pictures on a thread of Media Foundation.
#[implement(IMFSourceReaderCallback)]
struct Receiving(SyncSender<Answer>);

impl IMFSourceReaderCallback_Impl for Receiving_Impl {
    fn OnReadSample(
        &self,
        status: HRESULT,
        _stream: u32,
        flags: u32,
        _time: i64,
        sample: Ref<IMFSample>,
    ) -> Result<()> {
        let answer = if status.is_err() {
            Answer::End(reason(status))
        } else {
            match notice(flags) {
                Some(answer) => answer,
                None => match sample.as_ref().map(bytes) {
                    Some(Ok(data)) => Answer::Picture(data),
                    _ => Answer::Nothing,
                },
            }
        };
        // Never wait here. There is one answer to each question, so there is
        // room; after the end nobody listens.
        let _ = self.0.try_send(answer);
        Ok(())
    }

    fn OnFlush(&self, _stream: u32) -> Result<()> {
        Ok(())
    }

    fn OnEvent(&self, _stream: u32, _event: Ref<IMFMediaEvent>) -> Result<()> {
        Ok(())
    }
}

/// The text of an error with its code, which tells a missing permission.
fn reason(status: HRESULT) -> String {
    windows::core::Error::from(status).to_string()
}

/// What the flags of a sample mean, if they matter more than the sample.
fn notice(flags: u32) -> Option<Answer> {
    let has = |flag: MF_SOURCE_READER_FLAG| flags & flag.0 as u32 != 0;
    if has(MF_SOURCE_READERF_ERROR) || has(MF_SOURCE_READERF_ENDOFSTREAM) {
        Some(Answer::End(format!("the stream has ended ({flags:#x})")))
    } else if has(MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED) {
        Some(Answer::Changed)
    } else {
        None
    }
}

fn bytes(sample: &IMFSample) -> Result<Vec<u8>> {
    // SAFETY: between `Lock` and `Unlock` the buffer has `length` bytes.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        let (mut start, mut length) = (std::ptr::null_mut(), 0);
        buffer.Lock(&mut start, None, Some(&mut length))?;
        let data = if start.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(start, length as usize).to_vec()
        };
        buffer.Unlock()?;
        Ok(data)
    }
}

/// The offer behind a media type; `None` for a layout that the game cannot show.
fn offer(media: &IMFMediaType) -> Option<Offer> {
    // Two numbers in one: width and height, or pictures and seconds.
    let pair = |value: u64| ((value >> 32) as u32, value as u32);
    // SAFETY: plain reading of attributes.
    unsafe {
        let code = media.GetGUID(&MF_MT_SUBTYPE).ok()?;
        let (_, layout) = CODES.into_iter().find(|(known, _)| *known == code)?;
        let (width, height) = pair(media.GetUINT64(&MF_MT_FRAME_SIZE).ok()?);
        let (count, seconds) = pair(media.GetUINT64(&MF_MT_FRAME_RATE).unwrap_or(0));
        Some(Offer {
            width,
            height,
            layout,
            rate: rate(count, seconds),
        })
    }
}

pub(super) struct Device {
    // Dropped in this order: the reader before what it needs.
    reader: Option<IMFSourceReader>,
    source: IMFMediaSource,
    camera: IMFActivate,
    answers: Receiver<Answer>,
    /// A picture was asked for and has not come yet.
    asked: bool,
    /// A picture has come, so the camera did work.
    seen: bool,
    offer: Option<Offer>,
    _foundation: Foundation,
}

pub(super) fn open(wanted: &str, size: (u32, u32)) -> std::result::Result<Device, CameraState> {
    let functions = functions().ok_or(CameraState::Unsupported)?;
    let foundation = Foundation::start(functions).map_err(refused)?;
    let camera = foundation
        .cameras()
        .map_err(refused)?
        .into_iter()
        .find(|camera| id(camera).as_deref() == Some(wanted))
        .ok_or(CameraState::Missing)?;
    // SAFETY: the object is a camera that was just listed.
    let source: IMFMediaSource = unsafe { camera.ActivateObject() }.map_err(refused)?;
    let (sender, answers) = sync_channel(2);
    // From here on `Device` cleans up.
    let mut device = Device {
        reader: None,
        source,
        camera,
        answers,
        asked: false,
        seen: false,
        offer: None,
        _foundation: foundation,
    };
    device.start(sender, size).map_err(refused)?;
    if device.offer.is_none() {
        return Err(refused("the camera has no usable format"));
    }
    Ok(device)
}

impl Device {
    fn start(&mut self, sender: SyncSender<Answer>, size: (u32, u32)) -> Result<()> {
        let attributes = self._foundation.attributes(2)?;
        let callback: IMFSourceReaderCallback = Receiving(sender).into();
        let mut reader = std::ptr::null_mut();
        // SAFETY: all objects are alive, and on success `reader` is a new one
        // that belongs to us.
        let reader = unsafe {
            attributes.SetUnknown(&MF_SOURCE_READER_ASYNC_CALLBACK, &callback)?;
            // The shader converts; the camera has to send what it says.
            attributes.SetUINT32(&MF_READWRITE_DISABLE_CONVERTERS, 1)?;
            (self._foundation.functions.reader)(
                self.source.as_raw(),
                attributes.as_raw(),
                &mut reader,
            )
            .ok()?;
            IMFSourceReader::from_raw(reader)
        };
        let reader = self.reader.insert(reader);
        // SAFETY: plain calls of an object that is alive.
        unsafe {
            let offers = (0..)
                .map_while(|i| reader.GetNativeMediaType(VIDEO, i).ok())
                .filter_map(|media| Some((offer(&media)?, media)))
                .collect();
            // The media type itself is set, so any rate is possible. If none can
            // be set, the one stays that the camera has.
            ranked(offers, size)
                .into_iter()
                .take(TRIES)
                .any(|(_, media)| reader.SetCurrentMediaType(VIDEO, None, &media).is_ok());
            reader.SetStreamSelection(VIDEO, true)?;
        }
        self.read_format();
        Ok(())
    }

    fn read_format(&mut self) {
        let reader = self.reader.as_ref();
        // SAFETY: a plain call of an object that is alive.
        let media = reader.and_then(|reader| unsafe { reader.GetCurrentMediaType(VIDEO).ok() });
        self.offer = media.as_ref().and_then(offer);
    }

    pub(super) fn next(&mut self) -> std::result::Result<Option<RawFrame>, CameraState> {
        let reader = self.reader.as_ref().ok_or(CameraState::Lost)?;
        if !self.asked {
            // SAFETY: with a callback all places for results must be empty.
            unsafe { reader.ReadSample(VIDEO, 0, None, None, None, None) }
                .map_err(|error| ended(self.seen, error))?;
            self.asked = true;
        }
        let answer = match self.answers.recv_timeout(WAIT) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Timeout) => return Ok(None),
            Err(RecvTimeoutError::Disconnected) => return Err(CameraState::Lost),
        };
        self.asked = false;
        match answer {
            Answer::Picture(data) => {
                let Offer {
                    width,
                    height,
                    layout,
                    ..
                } = self.offer.ok_or(CameraState::Failed)?;
                // A torn picture is skipped; the next one follows at once.
                let frame = RawFrame::new(width, height, layout, data);
                self.seen |= frame.is_some();
                Ok(frame)
            }
            Answer::Nothing => Ok(None),
            Answer::Changed => {
                self.read_format();
                Ok(None)
            }
            Answer::End(reason) => Err(ended(self.seen, reason)),
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        // SAFETY: plain calls of objects that are alive. Shutting down the
        // source also ends a reader that still waits for a picture, and turns
        // the camera off.
        unsafe {
            if let Some(reader) = self.reader.take() {
                let _ = reader.Flush(VIDEO);
            }
            let _ = self.source.Shutdown();
            let _ = self.camera.ShutdownObject();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_ended_or_changed_stream_goes_before_its_picture() {
        assert!(notice(0).is_none());
        assert!(notice(MF_SOURCE_READERF_STREAMTICK.0 as u32).is_none());
        for flag in [MF_SOURCE_READERF_ERROR, MF_SOURCE_READERF_ENDOFSTREAM] {
            assert!(matches!(notice(flag.0 as u32), Some(Answer::End(_))));
        }
        let changed = MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32;
        assert!(matches!(notice(changed), Some(Answer::Changed)));
    }

    #[test]
    fn a_stream_that_never_starts_says_why() {
        let end = |code: u32| ended(false, reason(HRESULT(code as i32)));
        assert_eq!(end(0x8007_0005), CameraState::Refused);
        assert_eq!(end(0xC00D_3704), CameraState::Failed);
    }

    #[test]
    fn a_missing_library_has_no_address() {
        assert!(address(c"rsing-no-such-library.dll", c"MFStartup").is_null());
        assert!(address(c"kernel32.dll", c"RsingNoSuchFunction").is_null());
        assert!(!address(c"kernel32.dll", c"GetProcAddress").is_null());
    }
}
