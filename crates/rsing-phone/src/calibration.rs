//! How late does a phone hear the loudspeakers?
//!
//! The computer plays a row of tones the same way as a song, and each phone reports
//! the pitches that it hears. The comparison gives two numbers. The **offset** remains
//! in the time stamps: output, air and the recording of the phone, whose delay no
//! browser tells. It is constant, so scoring can subtract it. The **arrival** also
//! holds pitch detection and network: so late a sung note can appear on the screen.

use serde::Serialize;

use rsing_audio::DecodedAudio;

/// Semitones above C4. Neighbors are far apart, so that no tone passes for another.
const TONES: [i32; 12] = [9, 16, 4, 12, 19, 7, 14, 5, 17, 10, 21, 6];
const TONE_MS: f64 = 260.0;
const SPACING_MS: f64 = 600.0;
/// The phones learn in this time that it begins, and people fall silent.
pub const LEAD_MS: f64 = 2000.0;
/// The latest answer that is still looked for.
const LATEST_MS: f64 = 550.0;
/// Clocks may be a little apart, so a tone may seem to come early.
const EARLIEST_MS: f64 = -40.0;
/// How long after the last tone the phones may still answer.
pub const TAIL_MS: f64 = 1200.0;
const TOLERANCE: f64 = 0.6;
/// A tone counts after so many matching pitches in a row, about 30 ms.
const RUN: usize = 3;
const MIN_TONES: usize = 9;
/// A larger spread means that the result is good for nothing.
const MAX_SPREAD_MS: f64 = 25.0;

/// A pitch from a phone, with times in the clock of the computer.
#[derive(Clone, Copy, Debug)]
pub struct Heard {
    /// When it was sung, as the phone says.
    pub time_ms: f64,
    pub arrived_ms: f64,
    pub pitch: Option<f64>,
    pub level_db: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Outcome {
    Measured {
        offset_ms: f64,
        /// Middle distance of the single tones from the offset.
        spread_ms: f64,
        arrival_ms: f64,
        slowest_ms: f64,
        tones: usize,
    },
    /// Too few tones were heard.
    TooQuiet {
        tones: usize,
    },
    Unsteady {
        spread_ms: f64,
    },
}

fn onset_ms(tone: usize) -> f64 {
    LEAD_MS + tone as f64 * SPACING_MS
}

pub fn duration_ms() -> f64 {
    onset_ms(TONES.len()) + TAIL_MS
}

/// The tones as a song of the game.
pub fn track(sample_rate: u32) -> DecodedAudio {
    let rate = f64::from(sample_rate);
    let mut samples = vec![0.0; (duration_ms() / 1000.0 * rate) as usize * 2];
    for (tone, &pitch) in TONES.iter().enumerate() {
        let hz = 261.6255653 * 2f64.powf(f64::from(pitch) / 12.0);
        let first = (onset_ms(tone) / 1000.0 * rate) as usize;
        for frame in 0..(TONE_MS / 1000.0 * rate) as usize {
            let t = frame as f64 / rate;
            // Without a ramp, the ends would click.
            let edge = (t * 1000.0).min(TONE_MS - t * 1000.0) / 5.0;
            let wave = |harmonic: f64| (t * hz * harmonic * std::f64::consts::TAU).sin();
            let value = (wave(1.0) + 0.3 * wave(2.0)) * 0.35 * edge.clamp(0.0, 1.0);
            samples[2 * (first + frame)] = value as f32;
            samples[2 * (first + frame) + 1] = value as f32;
        }
    }
    DecodedAudio {
        samples,
        channels: 2,
        sample_rate,
    }
}

/// Compare what a phone heard with the tones; song time 0 was at `began_ms`.
pub fn evaluate(heard: &[Heard], began_ms: f64) -> Outcome {
    let first_match = |(tone, &pitch): (usize, &i32)| {
        let onset = began_ms + onset_ms(tone);
        let matches = |heard: &Heard| {
            let late = heard.time_ms - onset;
            (EARLIEST_MS..=LATEST_MS).contains(&late)
                && heard
                    .pitch
                    .is_some_and(|sung| (sung - f64::from(pitch)).abs() <= TOLERANCE)
        };
        let run = heard.windows(RUN).find(|run| run.iter().all(matches))?;
        Some((run[0].time_ms - onset, run[0].arrived_ms - onset))
    };
    let found: Vec<_> = TONES.iter().enumerate().filter_map(first_match).collect();
    let tones = found.len();
    if tones < MIN_TONES {
        return Outcome::TooQuiet { tones };
    }
    let offset_ms = median(found.iter().map(|(offset, _)| *offset));
    let spread_ms = median(found.iter().map(|(offset, _)| (offset - offset_ms).abs()));
    if spread_ms > MAX_SPREAD_MS {
        return Outcome::Unsteady { spread_ms };
    }
    Outcome::Measured {
        offset_ms,
        spread_ms,
        arrival_ms: median(found.iter().map(|(_, arrival)| *arrival)),
        slowest_ms: found
            .iter()
            .map(|(_, arrival)| *arrival)
            .fold(0.0, f64::max),
        tones,
    }
}

/// The value below which `share` of all values lie; 0 without values.
pub fn quantile(values: impl IntoIterator<Item = f64>, share: f64) -> f64 {
    let mut values: Vec<f64> = values.into_iter().collect();
    values.sort_by(f64::total_cmp);
    let last = values.len().saturating_sub(1);
    let at = (last as f64 * share).round() as usize;
    values.get(at).copied().unwrap_or(0.0)
}

pub fn median(values: impl IntoIterator<Item = f64>) -> f64 {
    quantile(values, 0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEGAN_MS: f64 = 50_000.0;

    /// A phone with an offset of 90 ms that hears the tones in `audible`.
    fn listen(audible: impl Fn(usize) -> bool, jitter: impl Fn(usize) -> f64) -> Vec<Heard> {
        let mut heard = Vec::new();
        for step in 0..(duration_ms() / 10.0) as usize {
            let song_ms = step as f64 * 10.0;
            let tone = ((song_ms - LEAD_MS) / SPACING_MS).floor();
            let sounds = tone >= 0.0
                && (tone as usize) < TONES.len()
                && song_ms - onset_ms(tone as usize) < TONE_MS
                && audible(tone as usize);
            let late = if sounds { jitter(tone as usize) } else { 0.0 };
            let time_ms = BEGAN_MS + song_ms + 90.0 + late;
            heard.push(Heard {
                time_ms,
                arrived_ms: time_ms + 45.0,
                pitch: sounds.then(|| f64::from(TONES[tone as usize]) + 0.2),
                level_db: -30.0,
            });
        }
        heard
    }

    #[test]
    fn finds_the_offset_and_the_arrival() {
        let outcome = evaluate(&listen(|_| true, |_| 0.0), BEGAN_MS);
        let expected = Outcome::Measured {
            offset_ms: 90.0,
            spread_ms: 0.0,
            arrival_ms: 135.0,
            slowest_ms: 135.0,
            tones: 12,
        };
        assert_eq!(outcome, expected);
    }

    #[test]
    fn a_few_lost_or_late_tones_do_not_matter() {
        let heard = listen(
            |tone| tone % 5 != 0,
            |tone| if tone == 3 { 150.0 } else { 0.0 },
        );
        let Outcome::Measured {
            offset_ms,
            slowest_ms,
            tones,
            ..
        } = evaluate(&heard, BEGAN_MS)
        else {
            panic!("not measured");
        };
        assert_eq!((offset_ms, slowest_ms, tones), (90.0, 285.0, 9));
    }

    #[test]
    fn says_when_it_hears_too_little_or_nothing_steady() {
        let quiet = evaluate(&listen(|tone| tone < 4, |_| 0.0), BEGAN_MS);
        assert_eq!(quiet, Outcome::TooQuiet { tones: 4 });
        assert_eq!(evaluate(&[], BEGAN_MS), Outcome::TooQuiet { tones: 0 });
        let shaky = listen(|_| true, |tone| (tone % 4) as f64 * 60.0);
        assert!(matches!(
            evaluate(&shaky, BEGAN_MS),
            Outcome::Unsteady { .. }
        ));
    }

    #[test]
    fn the_track_sounds_only_where_the_tones_are() {
        let track = track(48_000);
        let at = |ms: f64| {
            let first = (ms * 48.0) as usize * 2;
            let part = &track.samples[first..first + 960];
            part.iter()
                .fold(0.0f32, |peak, value| peak.max(value.abs()))
        };
        assert!((track.duration_ms() - duration_ms()).abs() < 1.0);
        for tone in 0..TONES.len() {
            assert_eq!(at(onset_ms(tone) - 30.0), 0.0);
            assert!(at(onset_ms(tone) + 100.0) > 0.2);
        }
    }

    #[test]
    fn quantiles_of_few_values() {
        assert_eq!(quantile([], 0.5), 0.0);
        assert_eq!(quantile([3.0, 1.0, 2.0], 0.5), 2.0);
        assert_eq!(quantile([3.0, 1.0, 2.0], 1.0), 3.0);
    }
}
