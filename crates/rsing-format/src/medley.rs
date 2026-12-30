//! Deterministic, phrase-aligned medley selection. Never rewrites song files.
use crate::{timing::beat_to_ms, Song};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Medley {
    pub start_beat: f64,
    pub end_beat: f64,
    pub automatic: bool,
}

impl Medley {
    pub fn start_ms(self, song: &Song) -> f64 {
        beat_to_ms(
            self.start_beat,
            song.metadata.bpm,
            song.metadata.gap_ms as f64,
        )
    }
    pub fn end_ms(self, song: &Song) -> f64 {
        beat_to_ms(
            self.end_beat,
            song.metadata.bpm,
            song.metadata.gap_ms as f64,
        )
    }
    /// Preserve absolute song timing; clip boundary notes so only this section
    /// contributes to the existing 10,000-point scoring denominator.
    pub fn excerpt(self, song: &Song) -> Song {
        let mut excerpt = song.clone();
        excerpt.lines.retain_mut(|line| {
            line.notes.retain_mut(|note| {
                let start = note.start_beat.max(self.start_beat);
                let end = note.end_beat().min(self.end_beat);
                note.start_beat = start;
                note.length = end - start;
                note.length > 0.0
            });
            line.end_beat = line.end_beat.min(self.end_beat);
            !line.notes.is_empty()
        });
        excerpt
    }
}

/// A part that is cut out of a song lasts at least this long.
const SHORTEST_MS: f64 = 20_000.0;

/// Start and end in beats, normalized words, milliseconds that count.
type Phrase = (f64, f64, String, f64);

pub fn select(song: &Song) -> Option<Medley> {
    let m = &song.metadata;
    if song.is_duet() || !m.bpm.is_finite() || m.bpm <= 0.0 {
        return None;
    }
    let time = |beat| beat_to_ms(beat, m.bpm, m.gap_ms as f64);
    let lower = m.start_sec.unwrap_or(0.0).max(0.0) * 1000.0;
    let upper = m.end_ms.map_or(f64::INFINITY, |end| end as f64);
    let scored = |start: f64, end: f64| {
        song.lines.iter().flat_map(|l| &l.notes).any(|n| {
            n.note_type.scored() && n.length > 0.0 && n.start_beat < end && n.end_beat() > start
        })
    };
    if let (Some(start), Some(end)) = (m.medley_start_beat, m.medley_end_beat) {
        let (start, end) = (start as f64, end as f64);
        let last = song
            .lines
            .iter()
            .flat_map(|l| &l.notes)
            .map(|n| n.end_beat())
            .fold(f64::NEG_INFINITY, f64::max);
        if start < end
            && time(start) >= lower
            && time(end) <= upper
            && end <= last
            && scored(start, end)
        {
            return Some(Medley {
                start_beat: start,
                end_beat: end,
                automatic: false,
            });
        }
    }
    if m.calc_medley == Some(false) {
        return None;
    }
    // Index normalized phrase repetitions once. Repeated lyrics are a useful
    // chorus proxy, not an audio/content recognition claim.
    let phrases: Vec<Phrase> = song
        .lines
        .iter()
        .filter_map(|line| {
            let start = line.start_beat();
            let end = line
                .notes
                .iter()
                .map(|n| n.end_beat())
                .fold(start, f64::max);
            if end <= start
                || !time(start).is_finite()
                || !time(end).is_finite()
                || time(start) < lower
                || time(end) > upper
            {
                return None;
            }
            let lyric = line
                .lyric()
                .to_lowercase()
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ");
            let vocal_ms: f64 = line
                .notes
                .iter()
                .filter(|n| n.note_type.scored())
                .map(|n| time(n.end_beat()) - time(n.start_beat))
                .sum();
            Some((start, end, lyric, vocal_ms))
        })
        .collect();
    let mut repeats = HashMap::new();
    for p in &phrases {
        if !p.2.is_empty() {
            *repeats.entry(&p.2).or_insert(0usize) += 1;
        }
    }
    let sung_again: Vec<bool> = phrases
        .iter()
        .map(|p| repeats.get(&p.2).copied().unwrap_or(0) > 1)
        .collect();
    let mut best: Option<(f64, Medley)> = None;
    for (i, first) in phrases.iter().enumerate() {
        let mut vocal = 0.0;
        let mut repeated = 0usize;
        // Both time and phrase count bound candidate work on hostile charts.
        for (offset, last) in phrases[i..].iter().take(128).enumerate() {
            if offset > 0 {
                let previous = &phrases[i + offset - 1];
                if last.0 < previous.0 || time(last.0) - time(previous.1) > 8000.0 {
                    break;
                }
            }
            let duration = time(last.1) - time(first.0);
            if duration > 75_000.0 {
                break;
            }
            vocal += last.3;
            repeated += usize::from(sung_again[i + offset]);
            if duration < SHORTEST_MS || vocal <= 0.0 {
                continue;
            }
            let count = offset + 1;
            let quality = 3.0 * repeated as f64 / count as f64 + 2.0 * (vocal / duration).min(1.0)
                - (duration - 60_000.0).abs() / 20_000.0;
            if best.as_ref().is_none_or(|(q, _)| quality > *q) {
                best = Some((
                    quality,
                    Medley {
                        start_beat: first.0,
                        end_beat: last.1,
                        automatic: true,
                    },
                ));
            }
        }
    }
    best.map(|(_, section)| section)
        .or_else(|| whole_short_song(&phrases, time))
}

/// A song that is short altogether, for example only a chorus, is sung in full.
/// A longer one whose phrases stand too far apart has no part for a medley.
fn whole_short_song(phrases: &[Phrase], time: impl Fn(f64) -> f64) -> Option<Medley> {
    let start = phrases.iter().map(|p| p.0).reduce(f64::min)?;
    let end = phrases.iter().map(|p| p.1).reduce(f64::max)?;
    let sung = phrases.iter().any(|p| p.3 > 0.0);
    (sung && time(end) - time(start) < SHORTEST_MS).then_some(Medley {
        start_beat: start,
        end_beat: end,
        automatic: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chart() -> Song {
        let mut text = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n".to_string();
        for i in 0..16 {
            text.push_str(&format!(
                ": {} 32 0 Phrase {}\n- {}\n",
                i * 40,
                i % 4,
                i * 40 + 36
            ));
        }
        crate::parse_song(&text)
    }
    #[test]
    fn tags_precede_opt_out_and_clip_notes() {
        let mut s = chart();
        s.metadata.medley_start_beat = Some(4);
        s.metadata.medley_end_beat = Some(100);
        s.metadata.calc_medley = Some(false);
        let m = select(&s).unwrap();
        assert!(!m.automatic);
        let excerpt = m.excerpt(&s);
        assert_eq!(excerpt.lines[0].notes[0].start_beat, 4.0);
        assert_eq!(excerpt.lines.last().unwrap().notes[0].end_beat(), 100.0);
        s.metadata.medley_end_beat = Some(3);
        assert_eq!(select(&s), None);
    }
    #[test]
    fn automatic_is_deterministic_phrase_aligned_and_bounded() {
        let s = chart();
        let m = select(&s).unwrap();
        assert_eq!(select(&s), Some(m));
        assert!(m.automatic);
        assert!((45_000.0..=75_000.0).contains(&(m.end_ms(&s) - m.start_ms(&s))));
        assert!(s.lines.iter().any(|l| l.start_beat() == m.start_beat));
        assert!(s
            .lines
            .iter()
            .flat_map(|l| &l.notes)
            .any(|n| n.end_beat() == m.end_beat));
    }
    #[test]
    fn unsuitable_charts_are_excluded() {
        let mut s = chart();
        s.metadata.calc_medley = Some(false);
        assert_eq!(select(&s), None);
        s.metadata.calc_medley = None;
        s.metadata.bpm = f64::NAN;
        assert_eq!(select(&s), None);
        assert_eq!(select(&Song::default()), None);
        let mut s = chart();
        for l in &mut s.lines {
            for n in &mut l.notes {
                n.note_type = crate::NoteType::Freestyle;
            }
        }
        assert_eq!(select(&s), None);
    }
}

#[cfg(test)]
mod boundary_tests {
    use super::*;
    #[test]
    fn auto_never_bridges_long_silence_and_obeys_playback_limits() {
        let mut song = crate::parse_song("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 160 0 First\n- 161\n: 400 160 0 Second\n- 561\nE\n");
        let section = select(&song).unwrap();
        assert_eq!(section.start_beat, 0.0);
        assert_eq!(section.end_beat, 160.0);
        song.metadata.start_sec = Some(30.0);
        assert_eq!(select(&song).unwrap().start_beat, 400.0);
        song.metadata.end_ms = Some(60_000);
        assert!(select(&song).is_none());
    }
    #[test]
    fn incomplete_or_out_of_range_tags_fall_back_only_when_allowed() {
        let mut song = crate::parse_song(
            "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#MEDLEYSTARTBEAT:800\n: 0 480 0 Phrase\nE\n",
        );
        assert!(select(&song).unwrap().automatic);
        song.metadata.medley_end_beat = Some(900);
        assert!(select(&song).unwrap().automatic);
        song.metadata.calc_medley = Some(false);
        assert!(select(&song).is_none());
    }
    #[test]
    fn a_song_that_is_short_altogether_is_taken_in_full() {
        // 120 BPM: 8 beats are a second. Two phrases with 9 seconds between them.
        let text = |last: u32| {
            let end = last + 16;
            format!("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#GAP:500\n: 8 24 0 One\n- 32\n: {last} 16 0 Two\n- {end}\nE\n")
        };
        let mut song = crate::parse_song(&text(104));
        let section = select(&song).unwrap();
        assert!(section.automatic);
        assert_eq!((section.start_beat, section.end_beat), (8.0, 120.0));
        assert_eq!(section.excerpt(&song), song);
        // One beat less than 20 seconds is short, 20 seconds are not: then only a
        // part without a long rest counts, as in every other song.
        assert!(select(&crate::parse_song(&text(151))).is_some());
        assert!(select(&crate::parse_song(&text(152))).is_none());
        // The rules for every other song hold here, too.
        song.metadata.calc_medley = Some(false);
        assert!(select(&song).is_none());
        song.metadata.calc_medley = None;
        song.metadata.start_sec = Some(3.0);
        assert_eq!(select(&song).unwrap().start_beat, 104.0);
        song.metadata.end_ms = Some(9_000);
        assert!(select(&song).is_none());
        let free = text(104).replace(": ", "F ");
        assert!(select(&crate::parse_song(&free)).is_none());
        let duet = "#TITLE:S\n#ARTIST:T\n#BPM:120\nP1\n: 8 24 0 One\nP2\n: 8 24 0 Two\nE\n";
        assert!(select(&crate::parse_song(duet)).is_none());
    }
}
