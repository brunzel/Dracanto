//! The song selection goes on by itself: after some time, or when the preview
//! has ended. Any key or click begins the time anew.

use rsing_library::ShuffleTime;

/// A song that has ended leaves a short silence.
const PAUSE_MS: f64 = 1_500.0;
/// A song that cannot be heard by then is not waited for.
const PATIENCE_MS: f64 = 8_000.0;

/// What the preview of the selected song does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Sound {
    /// It is loading.
    #[default]
    Waiting,
    Playing,
    /// It has ended, or there is nothing to hear.
    Over,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shuffle {
    played_ms: f64,
    silent_ms: f64,
    /// The selected song was not chosen by the player.
    pub hopped: bool,
}

impl Shuffle {
    /// The player does something.
    pub fn touch(&mut self) {
        *self = Self::default();
    }

    /// Let time pass. Returns whether another one of the `songs` is due.
    pub fn advance(&mut self, time: ShuffleTime, dt_ms: f64, sound: Sound, songs: usize) -> bool {
        if time == ShuffleTime::Off || songs < 2 {
            self.touch();
            return false;
        }
        if sound == Sound::Playing {
            self.played_ms += dt_ms;
            self.silent_ms = 0.0;
        } else {
            self.silent_ms += dt_ms;
        }
        let ended = sound == Sound::Over && self.played_ms > 0.0;
        let patience = if ended { PAUSE_MS } else { PATIENCE_MS };
        let due = match time {
            ShuffleTime::Seconds(seconds) => self.played_ms >= f64::from(seconds) * 1000.0,
            _ => false,
        };
        let due = due || self.silent_ms >= patience;
        if due {
            *self = Self {
                hopped: true,
                ..Default::default()
            };
        }
        due
    }

    /// Whether the preview plays the whole song and not only its best part.
    pub fn from_start(&self, time: ShuffleTime) -> bool {
        self.hopped && time == ShuffleTime::SongEnd
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds until the next song, if it comes within ten minutes.
    fn wait(shuffle: &mut Shuffle, time: ShuffleTime, sound: impl Fn(f64) -> Sound) -> Option<f64> {
        (1..=6000)
            .map(|step| f64::from(step) / 10.0)
            .find(|&second| shuffle.advance(time, 100.0, sound(second), 5))
    }

    #[test]
    fn the_time_counts_while_the_song_is_heard() {
        let mut shuffle = Shuffle::default();
        let loaded_after = |ready: f64| {
            move |second: f64| match second > ready {
                true => Sound::Playing,
                false => Sound::Waiting,
            }
        };
        let time = ShuffleTime::Seconds(15);
        let waited = wait(&mut shuffle, time, loaded_after(2.0)).unwrap();
        assert!((waited - 17.0).abs() < 0.2, "{waited}");
        assert!(shuffle.hopped && !shuffle.from_start(time));
        // A key begins the time anew.
        wait(&mut shuffle, ShuffleTime::Seconds(120), |_| Sound::Waiting);
        for _ in 0..140 {
            assert!(!shuffle.advance(time, 100.0, Sound::Playing, 5));
        }
        shuffle.touch();
        assert!(!shuffle.advance(time, 2_000.0, Sound::Playing, 5));
        assert!(!shuffle.hopped);
    }

    #[test]
    fn a_song_that_ends_or_never_starts_is_left() {
        let mut shuffle = Shuffle::default();
        let song = |second: f64| match second < 200.0 {
            true => Sound::Playing,
            false => Sound::Over,
        };
        let waited = wait(&mut shuffle, ShuffleTime::SongEnd, song).unwrap();
        assert!((waited - 201.5).abs() < 0.2, "{waited}");
        assert!(shuffle.from_start(ShuffleTime::SongEnd));
        for silent in [Sound::Waiting, Sound::Over] {
            let waited = wait(&mut shuffle, ShuffleTime::SongEnd, |_| silent).unwrap();
            assert!((waited - 8.0).abs() < 0.2, "{waited}");
        }
    }

    #[test]
    fn nothing_happens_without_the_setting_or_another_song() {
        let mut shuffle = Shuffle::default();
        assert_eq!(wait(&mut shuffle, ShuffleTime::Off, |_| Sound::Over), None);
        for _ in 0..200 {
            assert!(!shuffle.advance(ShuffleTime::Seconds(15), 1000.0, Sound::Playing, 1));
        }
        assert_eq!(shuffle, Shuffle::default());
    }
}
