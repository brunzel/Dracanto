//! Audio output routing per platform.
//!
//! Playback always uses the system default output (cpal's default device,
//! which on Linux desktops is PulseAudio). On Jetson, L4T makes the Tegra APE
//! (the I2S header, `platform-sound`) Pulse's default sink, so a TV on HDMI
//! stays silent. There, the game's own streams are pointed at the HDMI sink
//! through `PULSE_SINK`, which libpulse reads for new streams. Nothing outside
//! this process changes, and a default the user chose deliberately (HDMI, USB)
//! is kept.
//!
//! On L4T R39 (Orin, PipeWire) the ALSA `default` PCM itself points at the
//! APE (`/etc/asound.conf`), bypassing the sound server, so `PULSE_SINK` has
//! no effect. When the server is PipeWire, the game additionally gives its own
//! process an ALSA configuration whose `default` PCM is PipeWire's, with the
//! HDMI sink as playback target (`ALSA_CONFIG_PATH`). The system files and
//! every other process are untouched.
//!
//! Override: `RSING_AUDIO_OUTPUT=<pulse sink name>` routes to that sink;
//! `RSING_AUDIO_OUTPUT=default` keeps the system default.

use std::path::{Path, PathBuf};
use std::process::Command;

/// ALSA's top-level configuration (Debian/Ubuntu layout).
const ALSA_CONF: &str = "/usr/share/alsa/alsa.conf";
/// The pipewire-alsa plugin's PCM definitions; without them `type pipewire`
/// is unknown to ALSA.
const PIPEWIRE_ALSA_CONFS: [&str; 2] = [
    "/usr/share/alsa/alsa.conf.d/50-pipewire.conf",
    "/etc/alsa/conf.d/50-pipewire.conf",
];

/// Pulse sink of the Tegra APE (L4T's default output, not wired to a display).
const TEGRA_APE_SINK: &str = "platform-sound";

/// Route this process's playback before any audio stream opens. Call it at
/// startup, before other threads exist (it sets an environment variable).
/// Returns a log line when the output was redirected, or when it could not
/// be checked on Jetson because `pactl` is missing.
pub fn route_playback() -> Option<String> {
    if std::env::var_os("PULSE_SINK").is_some() {
        return None;
    }
    let sink = match std::env::var("RSING_AUDIO_OUTPUT") {
        Ok(v) if matches!(v.trim(), "default" | "system") => return None,
        Ok(v) if !v.trim().is_empty() && v.trim() != "auto" => v.trim().to_string(),
        _ => {
            if !crate::display::is_jetson() {
                return None;
            }
            let Some(default_sink) = pactl(&["get-default-sink"])
                .or_else(|| pactl(&["info"]).and_then(|info| parse_default_sink(&info)))
            else {
                return Some(
                    "[audio] pactl unavailable (install pulseaudio-utils); \
                     playing to the system default"
                        .to_string(),
                );
            };
            let sinks = pactl(&["list", "short", "sinks"])?;
            jetson_hdmi_sink(default_sink.trim(), &parse_sink_names(&sinks))?
        }
    };
    // Safe in edition 2021; called before the game starts other threads.
    std::env::set_var("PULSE_SINK", &sink);
    if pipewire_server() {
        match alsa_default_to_pipewire(&sink) {
            Ok(Some(path)) => {
                return Some(format!(
                    "[audio] playback to PipeWire sink {sink} \
                     (process-local ALSA default: {})",
                    path.display()
                ))
            }
            Ok(None) => {}
            Err(e) => eprintln!("[audio] process-local ALSA default not set: {e}"),
        }
    }
    Some(format!("[audio] playback to PulseAudio sink {sink}"))
}

/// Whether the Pulse-compatible server is PipeWire (`pipewire-pulse`).
fn pipewire_server() -> bool {
    pactl(&["info"]).is_some_and(|info| {
        info.lines()
            .find_map(|l| l.strip_prefix("Server Name:"))
            .is_some_and(|name| name.contains("PipeWire"))
    })
}

/// Point this process's ALSA `default` PCM at PipeWire with `sink` as the
/// playback target, by writing a private configuration and setting
/// `ALSA_CONFIG_PATH`. `Ok(None)` when it does not apply: an explicit
/// `ALSA_CONFIG_PATH`, or no ALSA/pipewire-alsa configuration to build on.
/// Must run before the first ALSA call and before other threads exist.
fn alsa_default_to_pipewire(sink: &str) -> std::io::Result<Option<PathBuf>> {
    if std::env::var_os("ALSA_CONFIG_PATH").is_some()
        || !PIPEWIRE_ALSA_CONFS.iter().any(|p| Path::new(p).exists())
    {
        return Ok(None);
    }
    let Ok(alsa_conf) = std::fs::read_to_string(ALSA_CONF) else {
        return Ok(None);
    };
    let Some(override_conf) = pipewire_default_conf(sink) else {
        return Ok(None);
    };
    let dir = config_dir();
    let override_path = dir.join("dracanto-alsa-default.conf");
    let Some(root) = root_conf_with_override(&alsa_conf, &override_path) else {
        return Ok(None);
    };
    let root_path = dir.join("dracanto-alsa.conf");
    std::fs::write(&override_path, override_conf)?;
    std::fs::write(&root_path, root)?;
    // Safe in edition 2021; called before the game starts other threads.
    std::env::set_var("ALSA_CONFIG_PATH", &root_path);
    Ok(Some(root_path))
}

/// Where the private ALSA files go: the per-user runtime directory, else a
/// per-process name in the temporary directory. The files stay for the
/// process lifetime: ALSA reloads its configuration when files change.
fn config_dir() -> PathBuf {
    match std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) {
        Some(dir) if dir.is_dir() => dir,
        _ => {
            let dir = std::env::temp_dir().join(format!("dracanto-{}", std::process::id()));
            let _ = std::fs::create_dir_all(&dir);
            dir
        }
    }
}

/// `alsa.conf` with `override_path` loaded after `~/.asoundrc`. ALSA runs its
/// load hooks after every configuration file, so a later file in
/// `ALSA_CONFIG_PATH` cannot beat `/etc/asound.conf`; the last hook entry can.
fn root_conf_with_override(alsa_conf: &str, override_path: &Path) -> Option<String> {
    const USER_RC: &str = "\"~/.asoundrc\"";
    let path = override_path.to_str()?;
    if alsa_conf.matches(USER_RC).count() != 1 || path.contains(['"', '\\']) {
        return None;
    }
    Some(alsa_conf.replacen(USER_RC, &format!("{USER_RC} \"{path}\""), 1))
}

/// The `default` PCM/CTL override: PipeWire, playing to `sink`. Capture keeps
/// PipeWire's default source; `PIPEWIRE_NODE` is not used because it would
/// also target capture streams at the sink.
fn pipewire_default_conf(sink: &str) -> Option<String> {
    if sink.is_empty() || sink.contains(['"', '\\', '\n']) {
        return None;
    }
    Some(format!(
        "pcm.!default {{\n    type pipewire\n    playback_node \"{sink}\"\n    \
         hint.description \"Dracanto (PipeWire)\"\n}}\nctl.!default {{\n    type pipewire\n}}\n"
    ))
}

fn pactl(args: &[&str]) -> Option<String> {
    let out = Command::new("pactl").args(args).output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// `Default Sink: <name>` from `pactl info` (older pactl has no
/// `get-default-sink`).
fn parse_default_sink(info: &str) -> Option<String> {
    info.lines()
        .find_map(|l| l.strip_prefix("Default Sink:"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
}

/// Sink names (second column) from `pactl list short sinks`.
fn parse_sink_names(short: &str) -> Vec<String> {
    short
        .lines()
        .filter_map(|l| l.split('\t').nth(1))
        .map(str::to_string)
        .collect()
}

/// Whether a sink is HDMI/DP display audio. PulseAudio's profiles name it
/// `….hda.hdmi-stereo…` (Xavier, L4T R35); PipeWire's UCM profiles on L4T R39
/// name it `….hda.HiFi__hw_HDA_3__sink` (Orin). The Tegra HDA controller
/// carries only display audio.
fn is_hdmi_sink(name: &str) -> bool {
    name.contains(".hdmi-") || name.contains(".hda.")
}

/// The HDMI sink to use instead of L4T's APE default, if any. The sound server
/// only creates the HDMI sink of a port that has a display attached.
fn jetson_hdmi_sink(default_sink: &str, sinks: &[String]) -> Option<String> {
    if is_hdmi_sink(default_sink) || !default_sink.contains(TEGRA_APE_SINK) {
        return None;
    }
    sinks.iter().find(|s| is_hdmi_sink(s)).cloned()
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINKS: &str = "0\talsa_output.platform-3510000.hda.hdmi-stereo-extra1\tmodule-alsa-card.c\ts16le 2ch 44100Hz\tSUSPENDED\n\
                         1\talsa_output.platform-sound.analog-stereo\tmodule-alsa-card.c\ts16le 2ch 48000Hz\tRUNNING\n";
    const APE: &str = "alsa_output.platform-sound.analog-stereo";
    const HDMI: &str = "alsa_output.platform-3510000.hda.hdmi-stereo-extra1";

    #[test]
    fn parses_pactl_output() {
        assert_eq!(
            parse_sink_names(SINKS),
            vec![HDMI.to_string(), APE.to_string()]
        );
        let info = "Server Name: pulseaudio\nDefault Sink: alsa_output.platform-sound.analog-stereo\nDefault Source: x\n";
        assert_eq!(parse_default_sink(info).as_deref(), Some(APE));
        assert_eq!(parse_default_sink("Server Name: pulseaudio\n"), None);
    }

    #[test]
    fn replaces_only_the_tegra_ape_default() {
        let sinks = parse_sink_names(SINKS);
        assert_eq!(jetson_hdmi_sink(APE, &sinks).as_deref(), Some(HDMI));
        // HDMI already the default, or a deliberate choice: keep it.
        assert_eq!(jetson_hdmi_sink(HDMI, &sinks), None);
        assert_eq!(
            jetson_hdmi_sink("alsa_output.usb-Speaker.analog-stereo", &sinks),
            None
        );
        // No display attached: Pulse has no HDMI sink, keep the default.
        assert_eq!(jetson_hdmi_sink(APE, &[APE.to_string()]), None);
    }

    #[test]
    fn alsa_override_is_loaded_as_the_last_hook() {
        let conf = "@hooks [\n\t{\n\t\tfunc load\n\t\tfiles [\n\t\t\t\"/etc/asound.conf\"\n\t\t\t\"~/.asoundrc\"\n\t\t]\n\t}\n]\n";
        let root = root_conf_with_override(conf, Path::new("/run/user/1000/d.conf")).unwrap();
        assert!(root.contains("\"~/.asoundrc\" \"/run/user/1000/d.conf\"\n"));
        assert!(root.find("/etc/asound.conf") < root.find("/run/user/1000/d.conf"));
        // Unknown layouts and unsafe paths are left alone.
        assert_eq!(root_conf_with_override("pcm.x {}", Path::new("/a")), None);
        assert_eq!(root_conf_with_override(conf, Path::new("/a\"b")), None);
    }

    #[test]
    fn pipewire_default_targets_only_playback() {
        let sink = "alsa_output.platform-3510000.hda.HiFi__hw_HDA_3__sink";
        let conf = pipewire_default_conf(sink).unwrap();
        assert!(conf.contains("pcm.!default {\n    type pipewire\n"));
        assert!(conf.contains(&format!("playback_node \"{sink}\"")));
        assert!(!conf.contains("capture_node"));
        assert!(conf.contains("ctl.!default"));
        assert_eq!(pipewire_default_conf("a\"b"), None);
        assert_eq!(pipewire_default_conf(""), None);
    }

    #[test]
    fn finds_the_pipewire_ucm_hdmi_sink_on_orin() {
        // `pactl list short sinks` against pipewire-pulse on L4T R39.
        let short = "46\talsa_output.platform-sound.analog-stereo\tPipeWire\ts32le 2ch 48000Hz\tSUSPENDED\n\
                     275\talsa_output.platform-3510000.hda.HiFi__hw_HDA_3__sink\tPipeWire\ts32le 2ch 48000Hz\tSUSPENDED\n";
        let orin_hdmi = "alsa_output.platform-3510000.hda.HiFi__hw_HDA_3__sink";
        let sinks = parse_sink_names(short);
        assert_eq!(jetson_hdmi_sink(APE, &sinks).as_deref(), Some(orin_hdmi));
        assert_eq!(jetson_hdmi_sink(orin_hdmi, &sinks), None);
    }
}
