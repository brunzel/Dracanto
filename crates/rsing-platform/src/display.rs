//! Window/display policy per platform.
//!
//! Jetson modules drive a TV or monitor as a kiosk, often from an X server
//! without a window manager, so the game starts fullscreen there. Elsewhere
//! it starts windowed. `RSING_FULLSCREEN=1|0` overrides the choice.

use std::path::Path;

/// L4T writes this file on every Jetson image.
const TEGRA_RELEASE: &str = "/etc/nv_tegra_release";

/// True on an NVIDIA Jetson running L4T.
pub fn is_jetson() -> bool {
    cfg!(target_os = "linux") && Path::new(TEGRA_RELEASE).exists()
}

/// Whether the game window opens fullscreen. The environment goes before the
/// settings, and these before the habit of the platform.
pub fn start_fullscreen(wanted: Option<bool>) -> bool {
    fullscreen_choice(
        std::env::var("RSING_FULLSCREEN").ok().as_deref(),
        wanted.unwrap_or_else(is_jetson),
    )
}

fn fullscreen_choice(env: Option<&str>, wanted: bool) -> bool {
    match env.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("1" | "true" | "yes" | "on") => true,
        Some("0" | "false" | "no" | "off") => false,
        _ => wanted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jetson_defaults_to_fullscreen_and_env_overrides() {
        assert!(fullscreen_choice(None, true));
        assert!(!fullscreen_choice(None, false));
        assert!(fullscreen_choice(Some("1"), false));
        assert!(fullscreen_choice(Some(" On "), false));
        assert!(!fullscreen_choice(Some("0"), true));
        assert!(!fullscreen_choice(Some("off"), true));
        // Unknown values keep the platform default.
        assert!(fullscreen_choice(Some("maybe"), true));
        assert!(!fullscreen_choice(Some(""), false));
    }
}
