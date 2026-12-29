//! Audio: master song clock, decoding (Symphonia), playback (cpal).

mod applause;
mod backing;
pub use backing::{Backing, VocalSource, VocalStatus};
mod audition;
pub mod clock;
pub mod decode;
mod edit_list;
mod effects;
mod extras;
pub mod loudness;
mod output;
mod piano;
mod reference;
pub use reference::PlaybackReference;
pub mod player;
pub mod resample;
mod timeline;
mod wav;

pub use applause::{prepare_applause, APPLAUSE_MS};
pub use audition::{Audition, Take, Tone};
pub use clock::SongClock;
pub use decode::{audio_format, decode_audio, decode_audio_limited, DecodedAudio};
pub use effects::{Effects, Sound};
pub use loudness::{decode_song, decode_song_limited, match_loudness};
#[cfg(any(test, feature = "bench"))]
pub use output::bench::Bench;
pub use output::finish_output;
pub use piano::prepare_piano;
pub use player::{AudioPlayer, PlayerCore, Swell, FADE_OUT_MS};
pub use timeline::SongTimeline;
pub use wav::WavWriter;
