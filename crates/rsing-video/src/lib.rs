//! Video: FFmpeg decode (native YUV planes), sliding frame window,
//! clock-driven frame scheduling, GPU YUV->RGB shader rendering. The pictures
//! of a camera take the same way through the shader.

pub mod camera;
pub mod frame;
pub mod player;
pub mod window;

pub mod decoder;
pub mod hwaccel;
mod jetson;
pub mod render;
mod sound;

pub use camera::CameraPictures;
pub use decoder::VideoDecoder;
pub use frame::{Chroma, ColorMatrix, VideoFrame};
pub use player::VideoPlayer;
pub use render::{Fit, VideoRenderer};
pub use sound::small_sound;
pub use window::{FrameWindow, Reach, WindowConfig};

#[cfg(all(test, target_os = "macos"))]
mod zero_copy_tests;
