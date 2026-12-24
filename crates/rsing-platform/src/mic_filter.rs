//! Linux microphone candidates from `/proc/asound`, before cpal opens anything.
//!
//! cpal enumerates input devices by opening every ALSA PCM hint. On Jetson,
//! the Tegra APE exposes about twenty capture-capable routing interfaces
//! (ADMAIF/ADSP), each again as `hw`, `plughw`, `dsnoop`, …. None of them is
//! a microphone. Opening them costs seconds, and ALSA's JACK/OSS plugins
//! print probe noise. This filter keeps only cards with real capture
//! hardware and one entry per capture PCM (`plughw:CARD=<id>,DEV=<n>`).
//! When no such card exists, cpal is never asked to enumerate.
//!
//! `RSING_MIC_FILTER=0` disables the filter (all cpal devices, as on other
//! platforms).

/// ALSA card drivers that expose capture PCMs which are not microphones.
/// The Tegra APE is the audio engine of Jetson modules; a codec behind it is
/// not detectable from `/proc`, so such boards opt out with `RSING_MIC_FILTER=0`.
const NON_MIC_DRIVERS: [&str; 1] = ["tegra-ape"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureCard {
    pub index: u32,
    pub id: String,
    pub driver: String,
    pub capture_devices: Vec<u32>,
}

/// The device filter for this process, or `None` when it is disabled or the
/// platform has no `/proc/asound`.
pub fn detect() -> Option<Vec<CaptureCard>> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    if std::env::var("RSING_MIC_FILTER").is_ok_and(|v| matches!(v.trim(), "0" | "off" | "false")) {
        return None;
    }
    let cards = std::fs::read_to_string("/proc/asound/cards").ok()?;
    let pcm = std::fs::read_to_string("/proc/asound/pcm").unwrap_or_default();
    Some(mic_cards(&cards, &pcm))
}

/// Cards with capture PCMs whose driver is not on the non-mic list.
pub fn mic_cards(cards: &str, pcm: &str) -> Vec<CaptureCard> {
    let capture = capture_pcms(pcm);
    parse_cards(cards)
        .into_iter()
        .filter(|(_, _, driver)| !NON_MIC_DRIVERS.contains(&driver.as_str()))
        .filter_map(|(index, id, driver)| {
            let capture_devices: Vec<u32> = capture
                .iter()
                .filter(|(card, _)| *card == index)
                .map(|(_, dev)| *dev)
                .collect();
            (!capture_devices.is_empty()).then_some(CaptureCard {
                index,
                id,
                driver,
                capture_devices,
            })
        })
        .collect()
}

/// Whether a cpal (ALSA hint) device name is one of the kept entries.
pub fn keeps(cards: &[CaptureCard], device_name: &str) -> bool {
    cards.iter().any(|card| {
        card.capture_devices
            .iter()
            .any(|dev| device_name == format!("plughw:CARD={},DEV={dev}", card.id))
    })
}

/// `( index, id, driver )` from `/proc/asound/cards` header lines such as
/// ` 1 [APE            ]: tegra-ape - NVIDIA Jetson Xavier NX APE`.
fn parse_cards(cards: &str) -> Vec<(u32, String, String)> {
    cards
        .lines()
        .filter_map(|line| {
            let (index, rest) = line.trim_start().split_once(' ')?;
            let index = index.parse().ok()?;
            let rest = rest.trim_start().strip_prefix('[')?;
            let (id, rest) = rest.split_once(']')?;
            let driver = rest.trim_start().strip_prefix(':')?.trim_start();
            let driver = driver.split(" - ").next()?.trim();
            Some((index, id.trim().to_string(), driver.to_string()))
        })
        .collect()
}

/// `(card, device)` of every capture PCM in `/proc/asound/pcm`
/// (`01-00: name : name : playback 1 : capture 1`).
fn capture_pcms(pcm: &str) -> Vec<(u32, u32)> {
    pcm.lines()
        .filter(|line| line.split(" : ").any(|f| f.trim().starts_with("capture")))
        .filter_map(|line| {
            let (card, rest) = line.split_once('-')?;
            let dev = rest.split(':').next()?;
            Some((card.trim().parse().ok()?, dev.trim().parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const XAVIER_CARDS: &str = " 0 [HDA            ]: tegra-hda - NVIDIA Jetson Xavier NX HDA\n\
                      NVIDIA Jetson Xavier NX HDA at 0x3518000 irq 47\n\
 1 [APE            ]: tegra-ape - NVIDIA Jetson Xavier NX APE\n\
                      Unknown-NVIDIAJetsonXavierNXDeveloperKit-NotSpecified\n";
    const XAVIER_PCM: &str = "00-03: HDMI 0 : HDMI 0 : playback 1\n\
00-07: HDMI 0 : HDMI 0 : playback 1\n\
01-00: tegra-dlink-0 XBAR-ADMAIF1-0 :  : playback 1 : capture 1\n\
01-01: tegra-dlink-1 XBAR-ADMAIF2-1 :  : playback 1 : capture 1\n";
    const USB_CARD: &str = " 2 [Device         ]: USB-Audio - USB PnP Sound Device\n\
                      C-Media USB PnP Sound Device at usb-3610000.xhci-2.1, full speed\n";
    const USB_PCM: &str = "02-00: USB Audio : USB Audio : playback 1 : capture 1\n";

    #[test]
    fn jetson_without_usb_mic_has_no_candidates() {
        // HDMI has no capture, the APE's ADMAIF interfaces are not mics.
        assert!(mic_cards(XAVIER_CARDS, XAVIER_PCM).is_empty());
    }

    #[test]
    fn usb_mic_is_one_plughw_entry() {
        let cards = mic_cards(
            &format!("{XAVIER_CARDS}{USB_CARD}"),
            &format!("{XAVIER_PCM}{USB_PCM}"),
        );
        assert_eq!(
            cards,
            vec![CaptureCard {
                index: 2,
                id: "Device".into(),
                driver: "USB-Audio".into(),
                capture_devices: vec![0],
            }]
        );
        assert!(keeps(&cards, "plughw:CARD=Device,DEV=0"));
        for alias in [
            "default",
            "pulse",
            "hw:CARD=Device,DEV=0",
            "dsnoop:CARD=Device,DEV=0",
            "sysdefault:CARD=Device",
            "plughw:CARD=APE,DEV=0",
        ] {
            assert!(!keeps(&cards, alias), "{alias}");
        }
    }

    #[test]
    fn playback_only_pcm_lines_are_not_capture() {
        assert_eq!(
            capture_pcms("00-03: HDMI 0 : HDMI 0 : playback 1\n"),
            vec![]
        );
        assert_eq!(capture_pcms(USB_PCM), vec![(2, 0)]);
    }
}
