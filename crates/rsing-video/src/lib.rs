//! Video: FFmpeg decode (native YUV planes), sliding frame window,
//! clock-driven frame scheduling, GPU YUV->RGB shader rendering.

pub mod frame;
pub mod player;
pub mod window;

pub mod decoder;
pub mod hwaccel;
pub mod render;

pub use decoder::VideoDecoder;
pub use frame::{ColorMatrix, VideoFrame};
pub use player::VideoPlayer;
pub use render::VideoRenderer;
pub use window::{FrameWindow, Reach, WindowConfig};

#[cfg(all(test, target_os = "macos"))]
mod zero_copy_tests;
