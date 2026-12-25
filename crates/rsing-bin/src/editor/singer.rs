//! The microphone of the editor. What the author sings becomes the pitch that `N`
//! gives a note, and the track behind the notes.

use super::*;
use crate::microphones::{
    detector, listen, search_devices, BLOCK_SIZE, SAMPLE_RATE, SEARCH_INTERVAL_MS,
};
use rsing_library::Settings;
use rsing_platform::mic::{MicCapture, MicState};

/// The microphone of player 1. It stays open as long as the song is: a device
/// needs up to some seconds to start, and macOS never frees a closed input.
pub(super) struct Singer {
    mic: MicCapture,
    /// When a microphone was looked for last.
    searched: Option<Duration>,
    #[cfg(test)]
    pub stand_in: StandIn,
}

/// What the microphone delivers in tests, which never open a real one.
#[cfg(test)]
#[derive(Default)]
pub(super) struct StandIn {
    pub open: bool,
    pub state: MicState,
    /// The block that was not read yet.
    pub block: Vec<f32>,
}

impl Singer {
    pub fn new() -> Self {
        Self {
            mic: MicCapture::new(SAMPLE_RATE, BLOCK_SIZE, 1),
            searched: None,
            #[cfg(test)]
            stand_in: StandIn::default(),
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
        listen(&mut self.mic, 1, &settings.channel_map);
        let (state, block) = self.hear();
        // A microphone that works is not given up for one that was plugged in.
        let pause = Duration::from_secs_f64(SEARCH_INTERVAL_MS / 1000.0);
        let due = |last| state != MicState::Works && now.saturating_sub(last) >= pause;
        if self.searched.is_none_or(due) {
            self.searched = Some(now);
            search_devices();
        }
        editor.set_mic(state);
        editor.set_mic_delay(settings.mic_delay_ms as f64);
        // Between two blocks nothing changes: the screen is drawn more often
        // than the microphone delivers.
        if !block.is_empty() {
            editor.hear(detector(settings).detect(&block), position_ms);
        }
    }

    fn hear(&mut self) -> (MicState, Vec<f32>) {
        #[cfg(test)]
        {
            self.stand_in.open = true;
            (
                self.stand_in.state,
                std::mem::take(&mut self.stand_in.block),
            )
        }
        #[cfg(not(test))]
        {
            let block = self.mic.read_available().pop();
            (self.mic.states()[0], block.unwrap_or_default())
        }
    }

    /// Nobody sings any more. The next [`follow`](Self::follow) opens it again.
    pub fn rest(&mut self) {
        self.mic.stop();
        #[cfg(test)]
        {
            self.stand_in.open = false;
        }
    }
}
