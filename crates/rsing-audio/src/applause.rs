//! The applause between the songs of a medley: a recording, the only one in the
//! game. It is the one of the UltraStar Deluxe Challenge, Medley & Duet mod.

use std::sync::OnceLock;

use crate::decode::DecodedAudio;
use crate::loudness::{Loudness, TARGET_LUFS};
use crate::resample::resample_into;

const RECORDING: &[u8] = include_bytes!("../assets/applause.mp3");
const SAMPLE_RATE: u32 = 48_000;
/// No longer than this. It has to be over before the next song needs the
/// microphones.
pub const APPLAUSE_MS: f64 = 3_850.0;
/// Loudest sample that four other sounds still fit beside.
const PEAK_DB: f64 = -9.0;

/// Left and right in turn. At full volume it is as loud as a song.
fn decode() -> Vec<f32> {
    // Without it the medley goes on in silence.
    let Ok(audio) = crate::decode::decode_built_in_mp3(RECORDING) else {
        return Vec::new();
    };
    let source_frames = audio.samples.len() / audio.channels.max(1);
    let frames = source_frames as u64 * SAMPLE_RATE as u64 / audio.sample_rate.max(1) as u64;
    let mut samples = vec![0.0; 2 * frames as usize];
    resample_into(
        &audio.samples,
        audio.sample_rate,
        audio.channels,
        &mut samples,
        SAMPLE_RATE,
        2,
        &mut 0.0,
    );
    let mut audio = DecodedAudio {
        samples,
        sample_rate: SAMPLE_RATE,
        channels: 2,
    };
    let gain = Loudness::measure(&audio).gain_to(TARGET_LUFS, PEAK_DB);
    audio.samples.iter_mut().for_each(|sample| *sample *= gain);
    audio.samples
}

/// Left and right in turn. The first call takes some time: see
/// [`prepare_applause`].
pub(crate) fn samples() -> &'static [f32] {
    static APPLAUSE: OnceLock<Vec<f32>> = OnceLock::new();
    APPLAUSE.get_or_init(decode)
}

/// Decode the applause before it is needed, on a thread that may wait for it.
pub fn prepare_applause() {
    samples();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(samples: &[f32]) -> f64 {
        (samples.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    }

    #[test]
    fn the_recording_is_as_loud_as_planned_and_over_in_time() {
        let samples = samples();
        let length_ms = samples.len() as f64 / 96.0;
        assert!((3_600.0..=APPLAUSE_MS).contains(&length_ms), "{length_ms}");
        let heard = Loudness::measure(&DecodedAudio {
            samples: samples.to_vec(),
            sample_rate: SAMPLE_RATE,
            channels: 2,
        });
        assert!((heard.lufs.unwrap() - TARGET_LUFS).abs() < 0.1, "{heard:?}");
        assert!(20.0 * (heard.peak as f64).log10() <= PEAK_DB + 0.01);
        // It neither starts nor ends with a click.
        let edge = 96 * 5;
        assert!(rms(&samples[..edge]) < 0.01 && rms(&samples[samples.len() - edge..]) < 0.01);
        assert!(rms(&samples[96 * 1_000..96 * 2_000]) > 0.05);
    }
}
