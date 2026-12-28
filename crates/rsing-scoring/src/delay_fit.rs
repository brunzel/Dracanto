//! Which microphone delay would have fitted the singing best?
//!
//! After a song the recorded pitches are moved against the chart, and the share
//! that lands on a matching note tells how well a delay fits. It is evidence,
//! not a measurement: somebody who always sings late looks exactly like a
//! delayed microphone. So the bar is high, and the player decides.

use crate::{pitch_matches, Difficulty, PitchSample};
use rsing_format::{beat_to_ms, Song};

/// Largest change that is looked for, and the resolution of the search.
const RANGE_MS: i64 = 300;
const STEP_MS: i64 = 10;
/// Fewer voiced samples (about nine seconds) say nothing.
const MIN_SAMPLES: usize = 200;
/// Whoever does not hit most of the melody at the best delay does not tell
/// anything about the delay. By chance alone it is up to two in five.
const MIN_MATCH: f64 = 0.6;
/// Smaller corrections are not worth a question.
const MIN_CHANGE_MS: i64 = 40;
/// The change has to improve the match this much.
const MIN_GAIN: f64 = 0.08;
/// Everything further away than this has to be clearly worse.
const PEAK_MS: i64 = 60;
const PEAK_MARGIN: f64 = 0.03;
/// Several singers at one microphone share its delay, so they have to agree.
const AGREEMENT_MS: i64 = 60;

/// One singer of the finished song.
pub struct Singer<'a> {
    /// What this singer had to sing: in a duet their own voice.
    pub song: &'a Song,
    pub samples: &'a [PitchSample],
    pub difficulty: Difficulty,
    /// From the middle of the sound behind a sample to its time: half a block for a
    /// microphone at the computer, nothing for a phone.
    pub behind_ms: f64,
}

struct Target {
    start_ms: f64,
    end_ms: f64,
    pitch: f64,
}

/// By how much the microphone delay should grow (or shrink, if negative) so
/// that the singing fits the notes, in milliseconds. `None` unless the evidence
/// is clear. The `singers` sang into the same microphone.
pub fn fit_delay(singers: &[Singer<'_>]) -> Option<i64> {
    let changes: Vec<i64> = (-RANGE_MS..=RANGE_MS).step_by(STEP_MS as usize).collect();
    let mut total = vec![0; changes.len()];
    let mut samples = 0;
    let mut best = Vec::new();
    for singer in singers {
        let targets = targets(singer.song);
        let voice = voice(singer.samples, &targets, singer.behind_ms);
        if voice.len() < MIN_SAMPLES {
            continue;
        }
        let tolerance = singer.difficulty.pitch_tolerance();
        let hits: Vec<usize> = changes
            .iter()
            .map(|&change| matches(&voice, &targets, tolerance, change as f64))
            .collect();
        let (change, share) = peak(&changes, &hits, voice.len());
        if share < MIN_MATCH {
            continue;
        }
        best.push(change);
        samples += voice.len();
        for (total, hits) in total.iter_mut().zip(hits) {
            *total += hits;
        }
    }
    best.sort_unstable();
    let median = *best.get(best.len() / 2)?;
    if best
        .iter()
        .any(|change| (change - median).abs() > AGREEMENT_MS)
    {
        return None;
    }
    let (change, share) = peak(&changes, &total, samples);
    let share_at = |i: usize| total[i] as f64 / samples as f64;
    let now = share_at(changes.iter().position(|&c| c == 0)?);
    let unique = changes
        .iter()
        .enumerate()
        .all(|(i, c)| (c - change).abs() <= PEAK_MS || share_at(i) <= share - PEAK_MARGIN);
    (change.abs() >= MIN_CHANGE_MS && share - now >= MIN_GAIN && unique).then_some(change)
}

/// Rap and freestyle have no pitch that could be wrong.
fn targets(song: &Song) -> Vec<Target> {
    let bpm = song.metadata.bpm;
    let gap = song.metadata.gap_ms as f64;
    let mut targets: Vec<_> = song
        .lines
        .iter()
        .flat_map(|line| &line.notes)
        .filter(|note| note.note_type.scored() && !note.note_type.rap())
        .map(|note| Target {
            start_ms: beat_to_ms(note.start_beat, bpm, gap),
            end_ms: beat_to_ms(note.end_beat(), bpm, gap),
            pitch: note.pitch as f64,
        })
        .filter(|t| t.start_ms.is_finite() && t.end_ms.is_finite())
        .collect();
    targets.sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
    targets
}

/// Time and pitch of everything sung around the notes. What is said or sung in
/// a break does not count. A sample stands for the middle of its sound.
fn voice(samples: &[PitchSample], targets: &[Target], behind_ms: f64) -> Vec<(f64, f64)> {
    let reach = RANGE_MS as f64;
    let mut next = 0;
    samples
        .iter()
        .filter_map(|s| Some((s.time_ms - behind_ms, s.pitch?)))
        .filter(|&(time, _)| {
            while targets.get(next).is_some_and(|t| t.end_ms + reach <= time) {
                next += 1;
            }
            targets
                .get(next)
                .is_some_and(|t| t.start_ms - reach <= time)
        })
        .collect()
}

fn matches(voice: &[(f64, f64)], targets: &[Target], tolerance: f64, change: f64) -> usize {
    let mut next = 0;
    voice
        .iter()
        .filter(|(time, pitch)| {
            let time = time - change;
            while targets.get(next).is_some_and(|t| t.end_ms <= time) {
                next += 1;
            }
            targets
                .get(next)
                .is_some_and(|t| t.start_ms <= time && pitch_matches(*pitch, t.pitch, tolerance))
        })
        .count()
}

/// The best change and its share. Wide tolerances give a plateau instead of a
/// peak; its middle is the best guess.
fn peak(changes: &[i64], hits: &[usize], samples: usize) -> (i64, f64) {
    let top = hits.iter().copied().max().unwrap_or(0);
    let close = top as f64 - samples as f64 * 0.005;
    let near = |i: usize| hits[i] as f64 >= close;
    let at = hits.iter().position(|&h| h == top).unwrap_or(0);
    let first = (0..=at).rev().take_while(|&i| near(i)).last().unwrap_or(at);
    let last = (at..hits.len())
        .take_while(|&i| near(i))
        .last()
        .unwrap_or(at);
    let middle = changes[first] + changes[last];
    let change = (middle as f64 / (2 * STEP_MS) as f64).round() as i64 * STEP_MS;
    (change, top as f64 / samples.max(1) as f64)
}
