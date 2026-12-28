//! Microphones in the network, such as phones. They find the pitch themselves and send
//! it with the time of its recording; no sound arrives here.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use crate::mic::MicState;
use crate::mic_worker::{now_ms, InputHealth};

/// More than arrives in a few seconds. A reader that comes later has lost the rest.
const KEPT: usize = 512;

/// A pitch with the time of its recording.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RemotePitch {
    /// On the clock of [`crate::mic::clock_ms`].
    pub recorded_ms: f64,
    /// Semitones above C4.
    pub pitch: Option<f64>,
    pub level_db: f64,
}

#[derive(Default)]
struct Heard {
    /// Everything that ever arrived. Readers remember how much of it they know.
    total: u64,
    recent: VecDeque<RemotePitch>,
}

/// One microphone in the network. It stays the same when its connection breaks.
pub struct RemoteInput {
    name: String,
    model: String,
    health: InputHealth,
    /// Its page is there, even if the microphone rests.
    here: AtomicBool,
    heard: Mutex<Heard>,
}

impl RemoteInput {
    /// `name` tells it apart from all other inputs. Devices of one `model` are equally
    /// late.
    pub fn new(name: String, model: String) -> Self {
        let health = InputHealth::default();
        health.restart(now_ms());
        RemoteInput {
            name,
            model,
            health,
            here: AtomicBool::new(true),
            heard: Mutex::default(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn model(&self) -> &str {
        &self.model
    }

    fn heard(&self) -> MutexGuard<'_, Heard> {
        self.heard.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Take over new pitches, in the order of their recording.
    pub fn hear(&self, pitches: impl IntoIterator<Item = RemotePitch>) {
        let mut heard = self.heard();
        for pitch in pitches {
            heard.total += 1;
            heard.recent.push_back(pitch);
        }
        let surplus = heard.recent.len().saturating_sub(KEPT);
        heard.recent.drain(..surplus);
        self.health.delivered(now_ms(), true);
    }

    /// Somebody turned the microphone off. The next pitch turns it on.
    pub fn rest(&self) {
        self.health.lost();
    }

    /// The page came or went. A broken connection is often back within a moment, so the
    /// missing pitches decide whether the voice is missing.
    pub fn set_here(&self, here: bool) {
        self.here.store(here, Ordering::Relaxed);
    }

    pub fn state(&self) -> MicState {
        let here = self.here.load(Ordering::Relaxed);
        match self.health.failed(now_ms()) {
            false => MicState::Works,
            true if here => MicState::Off,
            true => MicState::Away,
        }
    }

    pub(crate) fn total(&self) -> u64 {
        self.heard().total
    }

    /// What arrived after the first `known` pitches, which it counts on.
    pub(crate) fn after(&self, known: &mut u64) -> Vec<RemotePitch> {
        let heard = self.heard();
        let new = heard.total.saturating_sub(*known) as usize;
        let old = heard.recent.len().saturating_sub(new);
        *known = heard.total;
        heard.recent.iter().skip(old).copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pitch(recorded_ms: f64) -> RemotePitch {
        RemotePitch {
            recorded_ms,
            pitch: Some(0.0),
            level_db: -20.0,
        }
    }

    #[test]
    fn every_reader_gets_each_pitch_once_and_memory_is_bounded() {
        let phone = RemoteInput::new("Ada (phone)".into(), "phone".into());
        assert_eq!(phone.state(), MicState::Works, "it has time to start");
        phone.hear([1.0, 2.0].map(pitch));
        let (mut early, mut late) = (0, phone.total());
        assert!(phone.after(&mut late).is_empty());
        phone.hear([pitch(3.0)]);
        assert_eq!(phone.after(&mut late), [pitch(3.0)]);
        assert_eq!(phone.after(&mut early).len(), 3);
        phone.hear((0..2_000).map(|i| pitch(f64::from(i))));
        assert_eq!(phone.after(&mut late).len(), KEPT);
        assert!(phone.after(&mut late).is_empty());
        phone.set_here(false);
        assert_eq!(phone.state(), MicState::Works, "it may be back at once");
        phone.rest();
        assert_eq!(phone.state(), MicState::Away);
        phone.set_here(true);
        assert_eq!(phone.state(), MicState::Off);
        phone.hear([pitch(4.0)]);
        assert_eq!(phone.state(), MicState::Works);
    }
}
