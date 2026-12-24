//! Beat <-> millisecond conversion.
//!
//! UltraStar `#BPM` is multiplied by 4 internally (docs/SONG-FORMAT.md §2), so
//! the real beat duration is `60000 / (bpm * 4)` milliseconds.

/// Duration of one txt beat in milliseconds.
pub fn ms_per_beat(bpm: f64) -> f64 {
    if bpm <= 0.0 {
        return 0.0;
    }
    60_000.0 / (bpm * 4.0)
}

/// Convert an absolute beat number to elapsed milliseconds.
pub fn beat_to_ms(beat: f64, bpm: f64, gap_ms: f64) -> f64 {
    gap_ms + beat * ms_per_beat(bpm)
}

/// Convert elapsed milliseconds to an absolute beat number.
pub fn ms_to_beat(ms: f64, bpm: f64, gap_ms: f64) -> f64 {
    let mpb = ms_per_beat(bpm);
    if mpb == 0.0 {
        return 0.0;
    }
    (ms - gap_ms) / mpb
}
