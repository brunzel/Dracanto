//! What the editor lets the player hear. The output and its clock belong to one
//! song and live as long as it is open. Only the sound moves the clock.

use super::*;
use rsing_audio::{Audition, SongClock};
use rsing_ui::mic_test::{heard_time_ms, picture_time_ms};

pub(super) struct Sound {
    clock: Arc<SongClock>,
    audition: Audition,
}

impl Sound {
    /// Clicks and tones can be heard before the song is decoded.
    pub fn new(#[allow(unused)] setup: &Setup) -> Self {
        let clock = Arc::new(SongClock::new());
        let no_song = Arc::new(DecodedAudio::silent(2, 0));
        #[cfg(not(test))]
        let audition = Audition::new(no_song, clock.clone());
        #[cfg(test)]
        let audition = setup.bench.audition(no_song, clock.clone());
        Self { clock, audition }
    }

    /// The tones are a piano or the even tone, as the settings say.
    pub fn with_piano(mut self, piano: bool) -> Self {
        self.audition.set_piano(piano);
        self
    }

    /// The one clock of the song, for its video.
    pub fn clock(&self) -> &Arc<SongClock> {
        &self.clock
    }

    #[cfg(test)]
    pub fn is_piano(&self) -> bool {
        self.audition.is_piano()
    }

    #[cfg(test)]
    pub fn idle(&mut self) {
        self.audition.idle();
    }

    /// Get the output ready. Devices need up to two seconds to start, and the
    /// first key press shall not wait for that. With the `format` of the song,
    /// if it is known, the output can stay when the song is decoded.
    pub fn wake(&mut self, format: Option<(usize, u32)>) {
        if let Some((channels, sample_rate)) = format {
            let no_song = DecodedAudio::silent(channels, sample_rate);
            self.audition.set_song(Arc::new(no_song));
        }
        self.audition.wake();
    }

    /// The song is decoded, or there is none that can be played.
    pub fn set_song(&mut self, song: Option<Arc<DecodedAudio>>) -> SongState {
        let Some(song) = song else {
            return SongState::Missing;
        };
        let length_ms = song.duration_ms();
        self.audition.set_song(song);
        SongState::Ready { length_ms }
    }

    pub fn run(&mut self, effect: Effect) {
        match effect {
            // The video of a plan follows what plays, see `Film`.
            Effect::Play(plan) => self.audition.play(plan.take),
            Effect::Change(take) => self.audition.change(take.clicks_ms, take.tones),
            Effect::Stop => self.audition.stop(),
            Effect::SongVolume(volume) => self.audition.set_song_volume(volume),
            Effect::Save(_) | Effect::Reload | Effect::AskToLeave { .. } | Effect::OpenHelp => {}
        }
    }

    /// The song time that the output has reached. The microphone delay of the
    /// settings is measured from here, as in the game.
    pub fn position_ms(&self) -> f64 {
        self.clock.position_ms()
    }

    /// Before the player does something: it is meant for the note that is heard,
    /// not for the one that a late television is about to show.
    pub fn answer(&self, editor: &mut Editor, picture_offset_ms: i64) {
        let heard_ms = heard_time_ms(self.clock.display_ms(), picture_offset_ms);
        editor.tick(heard_ms, false);
    }

    /// Nobody listens any more.
    pub fn silence(&mut self, editor: &mut Editor) {
        editor.silent();
        self.audition.stop();
    }

    /// Once per frame: the cursor goes along with what is heard. After a stop
    /// the clock means nothing any more.
    pub fn follow(&mut self, editor: &mut Editor, picture_offset_ms: i64) {
        self.audition.rest();
        let Some(playing) = editor.playing() else {
            // What the editor does not know of can neither be seen nor stopped.
            if self.audition.is_playing() {
                self.audition.stop();
            }
            return;
        };
        let from_ms = playing.take().from_ms;
        // In this order: the end may be reached between two of the questions.
        if self.audition.is_playing() || (!self.audition.finished() && self.audition.recover()) {
            let clock_ms = self.clock.display_ms();
            // A picture cannot run ahead of a sound that has not begun: the
            // device may still be opening.
            let begun = clock_ms > from_ms;
            let offset_ms = if begun { picture_offset_ms } else { 0 };
            editor.tick(picture_time_ms(clock_ms, offset_ms), false);
        } else if self.audition.finished() {
            // At the end everything was heard, however late the picture is.
            editor.tick(self.clock.display_ms(), true);
        } else {
            editor.silent();
            let text = tr("There is no sound output. Check your loudspeakers or headphones.");
            editor.say(text.to_string(), Level::Error);
        }
    }
}
