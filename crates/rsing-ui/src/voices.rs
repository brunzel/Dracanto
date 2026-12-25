//! The voices of a song: one in a solo song, two in a duet. For its singers a
//! voice is a solo song of its own, so points, notes and lyrics need no rules
//! for duets. What concerns everybody (where the song starts and ends, its
//! fingerprint) takes the whole chart, because the voices do not end together.

use crate::i18n::{numbered, tr};
use crate::song_model::SongModel;
use rsing_format::{Part, Song, SongMetadata};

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

/// What the screen calls a part of a duet: its singer if the file names both,
/// because one name alone would leave the other part without any.
pub fn part_name(song: &Song, part: Part) -> String {
    listed_part_name(&song.metadata, part)
}

/// The same for a song of the library, of which only the header is at hand.
pub fn listed_part_name(meta: &SongMetadata, part: Part) -> String {
    match (&meta.p1, &meta.p2) {
        (Some(one), Some(two)) => [one, two][part.index()].clone(),
        _ => numbered("Part {n}", part.index() + 1),
    }
}

/// What marks a duet in the song list, beside the icon `users`.
pub fn duet_sign() -> &'static str {
    tr("Duet")
}

#[cfg(test)]
mod tests {
    use super::*;
    use Part::{One, Two};

    #[test]
    fn a_part_has_the_name_of_its_singer_only_if_both_are_named() {
        let name = |header: &str, part| {
            let song = rsing_format::parse_song(&format!(
                "#BPM:120\n{header}P1\n: 0 4 0 a\n- 4\nP2\n: 0 4 0 b\n- 4\nE"
            ));
            // A single voice knows the names, too.
            assert_eq!(part_name(&song.voice(part), part), part_name(&song, part));
            part_name(&song, part)
        };
        assert_eq!(name("", One), "Part 1");
        assert_eq!(name("#P1:Moth\n", One), "Part 1");
        assert_eq!(name("#P2:Flame\n", Two), "Part 2");
        assert_eq!(name("#P1:Moth\n#P2:Flame\n", One), "Moth");
        assert_eq!(name("#P1:Moth\n#P2:Flame\n", Two), "Flame");
    }
}
