//! OS-specific hardware-accelerated video decoding: device-type preference,
//! env override, and session failure cache.
//!
//! Chooses an FFmpeg hwaccel device type for the current OS (VideoToolbox
//! on macOS, CUDA/VAAPI/… on Linux, D3D/QSV on Windows). `jetson` is none of
//! FFmpeg, `rsing-video` reaches that chip through GStreamer. The FFmpeg-side
//! plumbing lives in `rsing-video`; this module never touches FFmpeg, so
//! the core platform decision is testable without it.
//!
//! Override: set `RSING_VIDEO_HWACCEL` to a comma-separated list of device
//! types (`videotoolbox`, `cuda`, `vaapi`, …), or `none`/`software` to
//! force software decoding, or `auto` for the per-OS preference. Without it the
//! choice of the player counts, see [`set_enabled`].
//!
//! A type that fails in practice (device missing, driver hang) is remembered
//! for the rest of the session and never retried, so the cost of a broken
//! setup is one failed attempt per device type. A failure that may as well be
//! the file's fault only counts once several different files failed in a row.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

const DISABLED: [&str; 6] = ["none", "off", "software", "sw", "0", "false"];

/// Per-OS wish list, most-preferred first. Intersected with what the
/// loaded FFmpeg actually supports before use.
fn preferred_by_os() -> &'static [&'static str] {
    if cfg!(target_os = "macos") {
        &["videotoolbox"]
    } else if cfg!(target_os = "windows") {
        &["d3d11va", "dxva2", "qsv", "cuda", "vulkan"]
    } else if crate::display::is_jetson() {
        // The driver opens devices for the others, but they decode nothing.
        &["jetson"]
    } else {
        &["cuda", "vaapi", "vdpau", "drm", "vulkan"]
    }
}

static ENABLED: AtomicBool = AtomicBool::new(true);

/// Whether the player wants hardware decoding. It counts for videos that are
/// opened from now on, and only without `RSING_VIDEO_HWACCEL`.
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

/// Ordered hwaccel device types to try for the current OS (or the override).
pub fn preferred_hwaccel_types() -> Vec<String> {
    let override_env = std::env::var("RSING_VIDEO_HWACCEL").unwrap_or_default();
    chosen_types(&override_env, ENABLED.load(Ordering::Relaxed))
}

fn chosen_types(override_env: &str, enabled: bool) -> Vec<String> {
    let override_env = override_env.trim().to_lowercase();
    if override_env == "auto" || (override_env.is_empty() && enabled) {
        return preferred_by_os().iter().map(|s| s.to_string()).collect();
    }
    if override_env.is_empty() {
        return Vec::new();
    }
    if DISABLED.contains(&override_env.as_str()) {
        return Vec::new();
    }
    override_env
        .split(',')
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Different files that must fail in a row before a device type is given up.
pub const SUSPECT_FILES: usize = 3;

struct SessionState {
    failed_types: Vec<String>,
    /// `(device type, file)` failures since that type last succeeded.
    suspects: Vec<(String, String)>,
}

static STATE: Mutex<SessionState> = Mutex::new(SessionState {
    failed_types: Vec::new(),
    suspects: Vec::new(),
});

/// Next candidate type for this session: the first preferred type that the
/// loaded FFmpeg supports (per `supported` filter) and that has not failed.
pub fn next_hwaccel_candidate(supported: &dyn Fn(&str) -> bool) -> Option<String> {
    let state = STATE.lock().expect("hwaccel state");
    for t in preferred_hwaccel_types() {
        if !supported(&t) {
            continue;
        }
        if !state.failed_types.contains(&t) {
            return Some(t);
        }
    }
    None
}

/// Report that a hardware-accelerated open with `device_type` succeeded.
pub fn mark_hwaccel_ok(device_type: &str) {
    let mut state = STATE.lock().expect("hwaccel state");
    state.suspects.retain(|(t, _)| t != device_type);
}

/// Report that the device itself is unusable; don't retry it this session.
pub fn mark_hwaccel_failed(device_type: &str) {
    let mut state = STATE.lock().expect("hwaccel state");
    if !state.failed_types.iter().any(|t| t == device_type) {
        state.failed_types.push(device_type.to_string());
    }
}

/// Report that `file` could not be decoded with `device_type` for a reason
/// that may lie in either of them. Returns true when this gives up the type.
pub fn mark_hwaccel_suspect(device_type: &str, file: &str) -> bool {
    let failed_files = {
        let mut state = STATE.lock().expect("hwaccel state");
        let entry = (device_type.to_string(), file.to_string());
        if !state.suspects.contains(&entry) {
            state.suspects.push(entry);
        }
        let of_type = |(t, _): &&(String, String)| t == device_type;
        state.suspects.iter().filter(of_type).count()
    };
    let give_up = failed_files >= SUSPECT_FILES;
    if give_up {
        mark_hwaccel_failed(device_type);
    }
    give_up
}

/// Whether `name` was given up. Besides a device type this can be the pair of a
/// type and a codec: a chip without HEVC still decodes H.264.
pub fn is_given_up(name: &str) -> bool {
    let state = STATE.lock().expect("hwaccel state");
    state.failed_types.iter().any(|t| t == name)
}

/// Clear session cache (used by tests).
pub fn reset_state() {
    let mut state = STATE.lock().expect("hwaccel state");
    state.failed_types.clear();
    state.suspects.clear();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_goes_before_the_choice_of_the_player() {
        assert!(!chosen_types("", true).is_empty());
        assert!(chosen_types("", false).is_empty());
        assert!(!chosen_types("auto", false).is_empty());
        assert!(chosen_types(" None ", true).is_empty());
        assert_eq!(chosen_types("cuda, vaapi", false), ["cuda", "vaapi"]);
    }
}
