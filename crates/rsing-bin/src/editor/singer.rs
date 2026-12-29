//! The microphone of the editor. What the author sings becomes the pitch that `N`
//! gives a note, and the track behind the notes.

use super::*;
use crate::microphones::{search_devices, BLOCK_SIZE, SAMPLE_RATE, SEARCH_INTERVAL_MS};
use rsing_library::Settings;
#[cfg(not(test))]
use rsing_platform::mic::MicCapture as Input;
use rsing_platform::mic::{self, MicState};
#[cfg(test)]
pub(super) use stand_in::{Asked, StandIn as Input};

/// The microphone of player 1. It stays open as long as the song is: a device
/// needs up to some seconds to start, and macOS never frees a closed input.
pub(super) struct Singer {
    /// Tests have a stand-in here, so none of them opens a real one.
    pub mic: Input,
    detector: rsing_pitch::Hybrid,
    /// When a microphone was looked for last.
    searched: Option<Duration>,
}

impl Singer {
    pub fn new() -> Self {
        Self {
            mic: Input::new(SAMPLE_RATE, BLOCK_SIZE, 1),
            searched: None,
            detector: rsing_pitch::Hybrid::new(SAMPLE_RATE),
        }
    }

    /// Once per frame, and never waiting: a worker opens the microphone and
    /// brings it back. `position_ms` is the song time that the output has
    /// reached, on which the microphone delay of the settings counts.
    pub fn follow(
        &mut self,
        editor: &mut Editor,
        settings: &Settings,
        position_ms: f64,
        now: Duration,
    ) {
        self.mic.start(1, &settings.channel_map);
        let block = self.mic.read_available().pop().unwrap_or_default();
        let state = self.mic.states()[0];
        // A microphone that works is not given up for one that was plugged in.
        let pause = Duration::from_secs_f64(SEARCH_INTERVAL_MS / 1000.0);
        let due = |last| state != MicState::Works && now.saturating_sub(last) >= pause;
        if self.searched.is_none_or(due) {
            self.searched = Some(now);
            search_devices();
        }
        editor.set_mic(state);
        let input = self.mic.inputs().pop().flatten();
        editor.set_mic_delay(phones::delay_of(settings, input.as_ref()) as f64);
        // Between two blocks nothing changes: the screen is drawn more often
        // than the microphone delivers.
        if !block.is_empty() {
            self.detector.silence_threshold = rsing_pitch::db_to_rms(settings.mic_gate_db as f64);
            editor.hear(self.detector.pitch(&block), position_ms);
        }
        // A phone says itself when it heard something.
        let clock_ms = mic::clock_ms();
        for heard in self.mic.read_remote().into_iter().flatten() {
            let loud = heard.level_db >= settings.mic_gate_db as f64;
            let age_ms = clock_ms - heard.recorded_ms;
            editor.hear(heard.pitch.filter(|_| loud), position_ms - age_ms);
        }
    }

    /// Nobody sings any more. The next [`follow`](Self::follow) opens it again.
    pub fn rest(&mut self) {
        self.mic.stop();
    }
}

/// The calls of `MicCapture` without a device behind them.
#[cfg(test)]
mod stand_in {
    use rsing_platform::mic::{Assignments, MicState, RemotePitch};
    use std::sync::{Arc, Mutex};

    /// What a real microphone would have done.
    #[derive(Clone, Debug, PartialEq)]
    pub enum Asked {
        /// Open the inputs of so many players, with their saved choices.
        Start(usize, Assignments),
        Stop,
    }

    pub struct StandIn {
        pub state: MicState,
        /// The block that was not read yet. It only arrives while it is open.
        pub block: Vec<f32>,
        started: Option<Asked>,
        /// In this order. It can be read when the microphone is gone.
        pub asked: Arc<Mutex<Vec<Asked>>>,
    }

    impl StandIn {
        pub fn new(_sample_rate: u32, _block_size: usize, players: usize) -> Self {
            assert_eq!(players, 1);
            Self {
                state: MicState::default(),
                block: Vec::new(),
                started: None,
                asked: Arc::default(),
            }
        }

        /// Asking for the same again changes nothing.
        pub fn start(&mut self, players: usize, saved: &Assignments) {
            let start = Asked::Start(players, saved.clone());
            if self.started.as_ref() != Some(&start) {
                self.asked.lock().unwrap().push(start.clone());
                self.started = Some(start);
            }
        }

        pub fn read_available(&mut self) -> Vec<Vec<f32>> {
            let block = std::mem::take(&mut self.block);
            vec![self.started.as_ref().map_or_else(Vec::new, |_| block)]
        }

        pub fn read_remote(&self) -> Vec<Vec<RemotePitch>> {
            Vec::new()
        }

        pub fn states(&self) -> Vec<MicState> {
            vec![self.state]
        }

        pub fn inputs(&self) -> Vec<Option<(String, i64)>> {
            let saved = self.started.as_ref().and_then(|started| match started {
                Asked::Start(_, saved) => saved.get(&0).cloned(),
                Asked::Stop => None,
            });
            vec![saved]
        }

        pub fn stop(&mut self) {
            if self.started.take().is_some() {
                self.asked.lock().unwrap().push(Asked::Stop);
            }
        }
    }

    impl Drop for StandIn {
        fn drop(&mut self) {
            self.stop();
        }
    }
}
