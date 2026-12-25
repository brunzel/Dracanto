//! The voices of a song: one in a solo song, two in a duet. For its singers a
//! voice is a solo song of its own, so points, notes and lyrics need no rules
//! for duets. What concerns everybody (where the song starts and ends, its
//! fingerprint) takes the whole chart, because the voices do not end together.

use crate::song_model::SongModel;
use rsing_format::{Part, Song};

/// One voice and everything the screen knows about it in advance. Results refer
/// to its notes by address, so a round keeps one list of voices to its end.
#[derive(Clone, Debug)]
pub struct SongVoice {
    pub song: Song,
    pub model: SongModel,
}

impl SongVoice {
    pub fn new(song: Song) -> Self {
        let model = SongModel::new(&song);
        Self { song, model }
    }

    /// All voices of a chart in the order of [`Part::index`].
    pub fn all(whole: &Song) -> Vec<Self> {
        whole.voices().into_iter().map(Self::new).collect()
    }
}

/// Where the voice of a part stands in the list. A solo song has only one voice,
/// which everybody sings.
pub fn voice_index(part: Part, voices: &[SongVoice]) -> usize {
    part.index().min(voices.len().saturating_sub(1))
}

/// The part that a player sings if nobody chooses another one: one and two in
/// turn.
pub fn usual_part(player: usize) -> Part {
    Part::ALL[player % Part::ALL.len()]
}
