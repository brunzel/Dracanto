//! The cameras of this computer. The rest of the game only knows [`Source`].

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::camera::{CameraRequest, CameraState, Opening, RawFrame, Source, TestPattern};
use crate::camera_format::Layout;
use crate::camera_pattern;

#[cfg_attr(target_os = "macos", path = "camera_source/macos.rs")]
#[cfg_attr(windows, path = "camera_source/windows.rs")]
#[cfg_attr(target_os = "linux", path = "camera_source/linux.rs")]
#[cfg_attr(
    not(any(target_os = "macos", windows, target_os = "linux")),
    path = "camera_source/none.rs"
)]
mod imp;

#[cfg(any(target_os = "linux", test))]
#[path = "camera_source/buffers.rs"]
mod buffers;
#[cfg(any(windows, test))]
#[path = "camera_source/library.rs"]
mod library;

/// How long a source waits for a picture before its thread looks whether it is
/// still needed.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
const WAIT: Duration = Duration::from_millis(200);
/// More tries than this only delay the answer that a camera does not work.
#[cfg(any(target_os = "macos", windows, target_os = "linux"))]
const TRIES: usize = 8;
/// A camera that was switched off a moment ago is free again after this time. If
/// not, its driver hangs, and only this camera is out of use.
const RELEASE: Duration = Duration::from_secs(3);

/// A camera as its system knows it.
struct Device {
    name: String,
    id: String,
}

/// A system error: what the player sees is a state, the log has the reason.
fn refused(error: impl std::fmt::Display) -> CameraState {
    let error = error.to_string();
    eprintln!("[camera] {error}");
    // Access denied on Windows, and on Linux without the group `video`.
    let denied = error.contains("0x80070005") || error.contains("os error 13");
    if denied {
        CameraState::Refused
    } else {
        CameraState::Failed
    }
}

/// The end of a stream. Windows opens a camera that another program has or that
/// is not allowed, and says so only instead of the first picture.
#[cfg(any(windows, test))]
fn ended(seen: bool, reason: impl std::fmt::Display) -> CameraState {
    let state = refused(reason);
    if seen {
        CameraState::Lost
    } else {
        state
    }
}

fn test_picture() -> bool {
    std::env::var_os("RSING_CAMERA").is_some_and(|value| value == "test")
}

fn find() -> Vec<Device> {
    let found = imp::find().unwrap_or_else(|error| {
        refused(error);
        Vec::new()
    });
    numbered(found)
}

/// Two cameras of one kind need different names.
fn numbered(mut devices: Vec<Device>) -> Vec<Device> {
    for i in 0..devices.len() {
        let name = devices[i].name.trim().to_owned();
        let mut unique = name.clone();
        let mut number = 1;
        while devices[..i].iter().any(|device| device.name == unique) {
            number += 1;
            unique = format!("{name} ({number})");
        }
        devices[i].name = unique;
    }
    devices
}

pub(crate) fn names() -> Vec<String> {
    if test_picture() {
        return vec![camera_pattern::NAME.into()];
    }
    find().into_iter().map(|device| device.name).collect()
}

pub(crate) fn open(
    request: &CameraRequest,
    opening: &Opening,
) -> Result<Box<dyn Source>, CameraState> {
    let (width, height) = request.size;
    if test_picture() {
        return Ok(Box::new(TestPattern::new(width, height, Layout::Yuyv)));
    }
    imp::permission(opening)?;
    let session = first_working(find(), request.name.as_deref(), |device| {
        let claim = Claim::new(&device.id, RELEASE, || opening.cancelled())?;
        // The bindings turn errors of the system into panics. The next camera may
        // still work.
        let opened = catch_unwind(AssertUnwindSafe(|| imp::open(&device.id, request.size)));
        let source = opened.unwrap_or(Err(CameraState::Failed))?;
        Ok(Session {
            source,
            _claim: claim,
        })
    })?;
    Ok(Box::new(session))
}

/// The chosen camera and no other: who points one at the stage does not want to
/// be filmed by the one at the desk. Without a choice, the first that opens.
fn first_working<S>(
    devices: Vec<Device>,
    name: Option<&str>,
    mut open: impl FnMut(&Device) -> Result<S, CameraState>,
) -> Result<S, CameraState> {
    let mut end = CameraState::Missing;
    for device in &devices {
        if name.is_none_or(|name| name == device.name) {
            match open(device) {
                Ok(source) => return Ok(source),
                Err(state) => end = state,
            }
        }
    }
    Err(end)
}

/// The cameras that a thread opens, uses or closes now.
static IN_USE: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// The right to use one camera. Switching it off and on again waits here until
/// the old thread has released the device. Other cameras stay free, even if that
/// thread hangs in its driver forever.
struct Claim(String);

impl Claim {
    fn new(
        id: &str,
        patience: Duration,
        cancelled: impl Fn() -> bool,
    ) -> Result<Self, CameraState> {
        let since = Instant::now();
        loop {
            {
                let mut in_use = Self::in_use();
                if cancelled() {
                    return Err(CameraState::Failed);
                }
                if !in_use.iter().any(|used| used == id) {
                    in_use.push(id.into());
                    return Ok(Self(id.into()));
                }
            }
            if since.elapsed() >= patience {
                return Err(refused("the camera was not released by its last use"));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn in_use() -> MutexGuard<'static, Vec<String>> {
        IN_USE.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        Self::in_use().retain(|used| *used != self.0);
    }
}

/// An open device. Its claim ends after it was closed: fields are dropped in
/// this order.
struct Session {
    source: imp::Device,
    _claim: Claim,
}

impl Source for Session {
    fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
        self.source.next()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn devices(names: &[&str]) -> Vec<Device> {
        let device = |(id, name): (usize, &&str)| Device {
            name: (*name).into(),
            id: id.to_string(),
        };
        names.iter().enumerate().map(device).collect()
    }

    #[test]
    fn equal_cameras_get_numbers() {
        let names: Vec<_> = numbered(devices(&["Cam ", "Desk", "Cam", "Cam (2)", "Cam"]))
            .into_iter()
            .map(|device| device.name)
            .collect();
        assert_eq!(names, ["Cam", "Desk", "Cam (2)", "Cam (2) (2)", "Cam (3)"]);
    }

    #[test]
    fn a_chosen_camera_is_never_replaced_by_another() {
        let open = |name: Option<&str>, broken: &str| {
            first_working(devices(&["Desk", "Stage"]), name, |device| {
                if device.name == broken {
                    Err(CameraState::Failed)
                } else {
                    Ok(device.id.clone())
                }
            })
        };
        assert_eq!(open(None, ""), Ok("0".into()));
        assert_eq!(open(None, "Desk"), Ok("1".into()));
        assert_eq!(open(Some("Stage"), ""), Ok("1".into()));
        assert_eq!(open(Some("Stage"), "Stage"), Err(CameraState::Failed));
        assert_eq!(open(Some("Gone"), ""), Err(CameraState::Missing));
    }

    #[test]
    fn a_missing_permission_is_told_from_other_errors() {
        for (error, state) in [
            ("Access denied. (0x80070005)", CameraState::Refused),
            ("Permission denied (os error 13)", CameraState::Refused),
            ("Device or resource busy (os error 16)", CameraState::Failed),
        ] {
            assert_eq!(refused(error), state);
        }
    }

    #[test]
    fn a_camera_without_a_first_picture_was_never_there_to_be_lost() {
        let busy = "The hardware failed to start streaming. (0xC00D3704)";
        assert_eq!(ended(false, busy), CameraState::Failed);
        assert_eq!(
            ended(false, "Access denied. (0x80070005)"),
            CameraState::Refused
        );
        assert_eq!(ended(true, busy), CameraState::Lost);
    }

    #[test]
    fn a_hanging_camera_blocks_only_itself() {
        let never = || false;
        let short = Duration::from_millis(1);
        let hanging = Claim::new("test: hangs", short, never).unwrap();
        let again = Claim::new("test: hangs", short, never);
        assert_eq!(again.err(), Some(CameraState::Failed));
        assert!(Claim::new("test: other", short, never).is_ok());
        // Whoever gives up does not wait for the whole time.
        let cancelled = Claim::new("test: hangs", Duration::from_secs(3600), || true);
        assert_eq!(cancelled.err(), Some(CameraState::Failed));
        drop(hanging);
        assert!(Claim::new("test: hangs", short, never).is_ok());
    }

    #[test]
    fn a_camera_that_is_being_released_is_waited_for() {
        let closing = Claim::new("test: closes", RELEASE, || false).unwrap();
        let old = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(50));
            drop(closing);
        });
        assert!(Claim::new("test: closes", Duration::from_secs(60), || false).is_ok());
        old.join().unwrap();
    }
}
