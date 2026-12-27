//! Systems without a camera backend.

use crate::camera::{CameraState, Opening, RawFrame};

pub(super) enum Device {}

pub(super) fn permission(_opening: &Opening) -> Result<(), CameraState> {
    Ok(())
}

pub(super) fn find() -> Result<Vec<super::Device>, String> {
    Ok(Vec::new())
}

pub(super) fn open(_id: &str, _size: (u32, u32)) -> Result<Device, CameraState> {
    Err(CameraState::Missing)
}

impl Device {
    pub(super) fn next(&mut self) -> Result<Option<RawFrame>, CameraState> {
        match *self {}
    }
}
