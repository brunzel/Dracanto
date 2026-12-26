//! Audio: master song clock, decoding (Symphonia), playback (cpal).

pub mod clock;
pub mod decode;
mod edit_list;
mod effects;
pub mod loudness;
mod output;
pub mod player;
pub mod resample;

pub use clock::SongClock;
pub use decode::{decode_audio, DecodedAudio};
pub use effects::{Effects, Sound};
pub use loudness::{decode_song, decode_song_limited};
pub use output::finish_output;
pub use player::{AudioPlayer, PlayerCore, FADE_OUT_MS};
