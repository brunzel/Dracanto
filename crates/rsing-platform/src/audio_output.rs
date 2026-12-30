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
//! HDMI sink or the one the user chose as playback target (`ALSA_CONFIG_PATH`).
//! The system files and every other process are untouched.
//!
//! Override: `RSING_AUDIO_OUTPUT=<pulse sink name>` routes to that sink;
//! `RSING_AUDIO_OUTPUT=default` keeps the system default.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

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

/// How long the start waits for the sound server, all questions together. There
/// is no window yet, so a server that hangs must not hold the game up. A server
/// that is only just starting needs less than a second.
const PACTL_LIMIT: Duration = Duration::from_secs(5);

/// Why `pactl` gave no answer.
#[derive(Debug, PartialEq)]
enum NoAnswer {
    /// Not installed, no server, or an answer without the expected lines.
    Unavailable,
    TooSlow,
}

/// Route this process's playback before any audio stream opens. Call it at
/// startup, before other threads exist (it sets an environment variable).
/// Returns a log line when the output was redirected, or when it could not
/// be checked on Jetson because `pactl` is missing or too slow.
pub fn route_playback() -> Option<String> {
    if std::env::var_os("PULSE_SINK").is_some() {
        return None;
    }
    let deadline = Instant::now() + PACTL_LIMIT;
    let ask = |args: &[&str]| pactl(args, deadline);
    let (sink, pipewire) = match std::env::var("RSING_AUDIO_OUTPUT") {
        Ok(v) if matches!(v.trim(), "default" | "system") => return None,
        Ok(v) if !v.trim().is_empty() && v.trim() != "auto" => (
            v.trim().to_string(),
            ask(&["info"]).is_ok_and(|info| is_pipewire(&info)),
        ),
        _ => {
            if !crate::display::is_jetson() {
                return None;
            }
            match jetson_output(ask) {
                Ok(output) => output?,
                Err(NoAnswer::Unavailable) => {
                    return Some(
                        "[audio] pactl unavailable (install pulseaudio-utils); \
                         playing to the system default"
                            .to_string(),
                    )
                }
                Err(NoAnswer::TooSlow) => {
                    return Some(format!(
                        "[audio] no answer from the sound server within {} s; \
                         playing to the system default",
                        PACTL_LIMIT.as_secs()
                    ))
                }
            }
        }
    };
    // Safe in edition 2021; called before the game starts other threads.
    std::env::set_var("PULSE_SINK", &sink);
    if pipewire {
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

/// The sink to play to and whether its server is PipeWire; `None` keeps the
/// default of the system.
type Output = Result<Option<(String, bool)>, NoAnswer>;

/// The output on a Jetson. Asks for the sinks only if the default is not the
/// right one.
fn jetson_output(ask: impl Fn(&[&str]) -> Result<String, NoAnswer>) -> Output {
    let info = ask(&["info"])?;
    let default_sink = parse_default_sink(&info).ok_or(NoAnswer::Unavailable)?;
    let pipewire = is_pipewire(&info);
    if !is_ape_sink(&default_sink) {
        // Chosen by the user. PulseAudio plays there by itself, but on L4T R39
        // ALSA would still go past PipeWire to the APE. A name with an `@`
        // stands for a server that has no default yet.
        let named = pipewire && !default_sink.starts_with('@');
        return Ok(named.then_some((default_sink, true)));
    }
    let sinks = parse_sink_names(&ask(&["list", "short", "sinks"])?);
    Ok(jetson_hdmi_sink(&default_sink, &sinks).map(|sink| (sink, pipewire)))
}

/// Whether the Pulse-compatible server is PipeWire (`pipewire-pulse`), from
/// `pactl info`.
fn is_pipewire(info: &str) -> bool {
    info.lines()
        .find_map(|l| l.strip_prefix("Server Name:"))
        .is_some_and(|name| name.contains("PipeWire"))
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

fn pactl(args: &[&str], deadline: Instant) -> Result<String, NoAnswer> {
    let runtime_dir = std::env::var_os("XDG_RUNTIME_DIR").is_some();
    output_until(&mut pactl_command(args, runtime_dir), deadline)
}

fn pactl_command(args: &[&str], runtime_dir: bool) -> Command {
    let mut command = Command::new("pactl");
    // `pactl` translates its lines ("Default Sink:" is "Standard-Ziel:" on a
    // German system), and the game searches for the English ones.
    command.args(args).env("LC_ALL", "C");
    // With a display, `pactl` also asks the X server where the sound server is.
    // An X server without other programs starts anew when the last one leaves,
    // which takes almost 5 s on an Orin NX: once for every question. The runtime
    // directory names the sound server of the user as well.
    if runtime_dir {
        command.env_remove("DISPLAY");
    }
    command
}

/// What a program writes, if it ends well before `deadline`; otherwise it is
/// stopped. For short outputs: one that fills the pipe counts as too slow.
/// Works without a thread, because environment variables are set afterwards.
fn output_until(command: &mut Command, deadline: Instant) -> Result<String, NoAnswer> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| NoAnswer::Unavailable)?;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(2)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(NoAnswer::TooSlow);
            }
            Err(_) => return Err(NoAnswer::Unavailable),
        }
    };
    let mut text = String::new();
    let read = child
        .stdout
        .take()
        .map(|mut out| out.read_to_string(&mut text));
    match read {
        Some(Ok(_)) if status.success() => Ok(text),
        _ => Err(NoAnswer::Unavailable),
    }
}

/// `Default Sink: <name>` from `pactl info`, which also names the server
/// (`get-default-sink` does not, and older versions do not have it).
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

/// Whether a sink is L4T's default, which reaches no display.
fn is_ape_sink(name: &str) -> bool {
    name.contains(TEGRA_APE_SINK) && !is_hdmi_sink(name)
}

/// The HDMI sink to use instead of L4T's APE default, if any. The sound server
/// only creates the HDMI sink of a port that has a display attached.
fn jetson_hdmi_sink(default_sink: &str, sinks: &[String]) -> Option<String> {
    if !is_ape_sink(default_sink) {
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

    const ORIN_INFO: &str = "Server Name: PulseAudio (on PipeWire 1.0.5)\n\
                             Default Sink: alsa_output.platform-sound.analog-stereo\n";

    /// Answers like `pactl` and writes down the questions.
    fn output_with(
        info: Result<&str, NoAnswer>,
        sinks: Result<&str, NoAnswer>,
    ) -> (Output, Vec<String>) {
        let answers = std::cell::RefCell::new([Some(info), Some(sinks)]);
        let questions = std::cell::RefCell::new(Vec::new());
        let output = jetson_output(|args| {
            questions.borrow_mut().push(args.join(" "));
            let answer = usize::from(args[0] == "list");
            answers.borrow_mut()[answer]
                .take()
                .expect("asked twice")
                .map(str::to_string)
        });
        (output, questions.into_inner())
    }

    #[test]
    fn the_sound_server_is_asked_as_little_as_possible() {
        let (output, questions) = output_with(Ok(ORIN_INFO), Ok(SINKS));
        assert_eq!(output, Ok(Some((HDMI.to_string(), true))));
        assert_eq!(questions, ["info", "list short sinks"]);
        // PulseAudio on the Xavier NX.
        let info = ORIN_INFO.replace("PulseAudio (on PipeWire 1.0.5)", "pulseaudio");
        let (output, _) = output_with(Ok(&info), Ok(SINKS));
        assert_eq!(output, Ok(Some((HDMI.to_string(), false))));
        // The default is right already: the sinks do not matter.
        let info = format!("Server Name: pulseaudio\nDefault Sink: {HDMI}\n");
        let (output, questions) = output_with(Ok(&info), Ok(SINKS));
        assert_eq!((output, questions.len()), (Ok(None), 1));
    }

    #[test]
    fn a_default_that_the_user_chose_also_reaches_alsa_on_orin() {
        for sink in [HDMI, "alsa_output.usb-Speaker.analog-stereo"] {
            let info = ORIN_INFO.replace(APE, sink);
            let (output, questions) = output_with(Ok(&info), Ok(SINKS));
            assert_eq!(output, Ok(Some((sink.to_string(), true))));
            assert_eq!(questions, ["info"]);
        }
        // PipeWire has only just started and names no output yet.
        let info = ORIN_INFO.replace(APE, "@DEFAULT_SINK@");
        assert_eq!(output_with(Ok(&info), Ok(SINKS)).0, Ok(None));
    }

    #[test]
    fn a_sound_server_without_an_answer_is_told_apart() {
        for no_answer in [|| NoAnswer::TooSlow, || NoAnswer::Unavailable] {
            let (output, questions) = output_with(Err(no_answer()), Ok(SINKS));
            assert_eq!((output, questions.len()), (Err(no_answer()), 1));
            let (output, _) = output_with(Ok(ORIN_INFO), Err(no_answer()));
            assert_eq!(output, Err(no_answer()));
        }
        let (output, _) = output_with(Ok("Server Name: pulseaudio\n"), Ok(SINKS));
        assert_eq!(output, Err(NoAnswer::Unavailable));
    }

    #[test]
    fn pactl_answers_in_english_and_leaves_the_display_alone() {
        let variable = |command: &Command, name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.map(|v| v.to_string_lossy().into_owned()))
        };
        let command = pactl_command(&["info"], true);
        assert_eq!(variable(&command, "LC_ALL"), Some(Some("C".to_string())));
        assert_eq!(variable(&command, "DISPLAY"), Some(None));
        // Without the runtime directory only the display knows the sound server.
        let command = pactl_command(&["info"], false);
        assert_eq!(variable(&command, "DISPLAY"), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_hangs_is_stopped() {
        let shell = |script: &str, limit: Duration| {
            let mut command = Command::new("sh");
            output_until(command.args(["-c", script]), Instant::now() + limit)
        };
        let long = Duration::from_secs(20);
        let start = Instant::now();
        assert_eq!(
            shell("exec sleep 30", Duration::from_millis(50)),
            Err(NoAnswer::TooSlow)
        );
        assert!(start.elapsed() < Duration::from_secs(10));
        assert_eq!(shell("printf 'a\\tb'", long), Ok("a\tb".to_string()));
        assert_eq!(shell("echo a; exit 1", long), Err(NoAnswer::Unavailable));
        assert_eq!(
            output_until(
                &mut Command::new("dracanto-no-such-program"),
                Instant::now() + long
            ),
            Err(NoAnswer::Unavailable)
        );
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
