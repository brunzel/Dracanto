//! Microphones in the network, such as phones. They find the pitch themselves and send
//! it with the time of its recording; no sound arrives here.

use std::collections::VecDeque;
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

    /// The connection is gone.
    pub fn lost(&self) {
        self.health.lost();
    }

    pub fn state(&self) -> MicState {
        self.health.state(now_ms())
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
        phone.lost();
        assert_eq!(phone.state(), MicState::Failed);
        phone.hear([pitch(4.0)]);
        assert_eq!(phone.state(), MicState::Works);
    }
}
