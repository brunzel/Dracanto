//! Everything that depends on the operating system: user folders, window and
//! display policy, disks, audio output routing, microphones, cameras, game controllers
//! and the preferred hardware decoders. Other crates only branch on the system for the video
//! frames of a platform and for shortcut keys.

pub mod alert;
pub mod audio_output;
pub mod camera;
mod camera_format;
mod camera_pattern;
mod camera_source;
pub mod config;
pub mod console;
pub mod disk;
pub mod display;
pub mod display_sleep;
pub mod folders;
pub mod gamepad;
pub mod hwaccel;
pub mod keyboard;
pub mod mic;
mod mic_devices;
pub mod mic_filter;
mod mic_remote;
mod mic_worker;
pub mod places;
pub mod portable;
