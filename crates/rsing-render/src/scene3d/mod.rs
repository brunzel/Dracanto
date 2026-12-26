//! Bounded rigid-node GLB assets and deterministic animation, independent of GPU ownership.
mod asset;
mod gpu;
mod playback;
pub use asset::*;
pub use glam::{Mat4, Quat, Vec3};
pub use gpu::*;
pub use playback::*;

/// Required bundled clips, in the same order as the inspection controls.
pub const CLIPS: [&str; 18] = [
    "idle", "walk", "fly", "fire", "bob", "count", "jump", "bow", "nod", "peek", "stumble",
    "sneeze", "chase", "sleep", "wake", "guitar", "lap", "sad",
];

pub fn clip_loops(name: &str) -> bool {
    matches!(
        name,
        "idle" | "walk" | "fly" | "bob" | "chase" | "guitar" | "lap" | "sad"
    )
}
