//! Indexed lyric positions driven exclusively by an audio playback timestamp.
use rsing_format::{beat_to_ms, Song};

#[derive(Clone, Debug, PartialEq)]
struct Cue {
    start_ms: f64,
    end_ms: f64,
    start: usize,
    end: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TimedLyrics {
    text: String,
    boundaries: Vec<usize>,
    cues: Vec<Cue>,
}

impl TimedLyrics {
    pub fn from_song(song: &Song) -> Self {
        let mut result = Self::default();
        let mut chars = 0;
        // A duet shows its first voice. Both run at the same time and cannot
        // share one line of text.
        let lines = if song.lines.is_empty() {
            &song.p1_lines
        } else {
            &song.lines
        };
        for line in lines {
            let mut previous: Option<usize> = None;
            for note in &line.notes {
                let start_ms = beat_to_ms(
                    note.start_beat,
                    song.metadata.bpm,
                    song.metadata.gap_ms as f64,
                );
                let end_ms = beat_to_ms(
                    note.end_beat(),
                    song.metadata.bpm,
                    song.metadata.gap_ms as f64,
                );
                if note.is_melisma() {
                    if let Some(i) = previous {
                        result.cues[i].end_ms = result.cues[i].end_ms.max(end_ms);
                    }
                    continue;
                }
                if !result.text.is_empty() && (previous.is_none() || note.space_before) {
                    result.text.push(' ');
                    chars += 1;
                }
                let start = chars;
                result.text.push_str(&note.text);
                chars += note.text.chars().count();
                result.cues.push(Cue {
                    start_ms,
                    end_ms,
                    start,
                    end: chars,
                });
                previous = Some(result.cues.len() - 1);
            }
        }
        result.boundaries = result.text.char_indices().map(|(i, _)| i).collect();
        result.boundaries.push(result.text.len());
        result
            .cues
            .sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        result
    }

    /// Window, text before the current character, text through that character,
    /// and fractional progress. All slices are UTF-8 safe and at most 192 chars.
    pub fn window(&self, elapsed_ms: f64) -> Option<(&str, &str, &str, f32)> {
        if !elapsed_ms.is_finite() || self.cues.is_empty() || self.text.is_empty() {
            return None;
        }
        self.window_at(self.position(elapsed_ms))
    }

    /// Symmetric 320 ms visual smoothing: no accumulated lag or frame-rate
    /// dependence. Only the displayed position is filtered, never the audio clock.
    pub fn smooth_window(&self, elapsed_ms: f64) -> Option<(&str, &str, &str, f32)> {
        if !elapsed_ms.is_finite() || self.cues.is_empty() || self.text.is_empty() {
            return None;
        }
        let mut position = 0.0;
        for sample in -8_i32..=8 {
            let weight = (9 - sample.abs()) as f64;
            position += weight * self.position(elapsed_ms + sample as f64 * 20.0);
        }
        self.window_at(position / 81.0)
    }

    fn position(&self, elapsed_ms: f64) -> f64 {
        let i = self
            .cues
            .partition_point(|cue| cue.start_ms <= elapsed_ms)
            .saturating_sub(1);
        let cue = &self.cues[i];
        let progress = if elapsed_ms <= cue.start_ms {
            0.0
        } else if elapsed_ms >= cue.end_ms {
            1.0
        } else {
            (elapsed_ms - cue.start_ms) / (cue.end_ms - cue.start_ms)
        };
        cue.start as f64 + (cue.end - cue.start) as f64 * progress
    }

    fn window_at(&self, position: f64) -> Option<(&str, &str, &str, f32)> {
        let current = (position.floor() as usize).min(self.boundaries.len() - 1);
        let start = current.saturating_sub(96);
        let end = (start + 192).min(self.boundaries.len() - 1);
        let next = (current + 1).min(end);
        let from = self.boundaries[start];
        Some((
            &self.text[from..self.boundaries[end]],
            &self.text[from..self.boundaries[current]],
            &self.text[from..self.boundaries[next]],
            position.fract() as f32,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smoothing_bounds_boundary_jumps_and_preserves_linear_timing() {
        let song = rsing_format::parse_song("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n: 0 4 0 Hello\n: 4 4 0  world\n: 12 4 0  again\nE\n");
        let lyrics = TimedLyrics::from_song(&song);
        let position = |ms| {
            let (_, before, _, fraction) = lyrics.smooth_window(ms).unwrap();
            before.chars().count() as f32 + fraction
        };
        let mut previous = position(0.0);
        for ms in (8..2500).step_by(8) {
            let next = position(ms as f64);
            assert!(next >= previous);
            assert!(next - previous < 0.25, "jump at {ms}: {previous} -> {next}");
            previous = next;
        }
        assert!((position(250.0) - 2.5).abs() < 0.001);
        assert!((position(750.0) - 8.5).abs() < 0.001);
        assert_eq!(position(250.0), position(250.0));
        assert!(lyrics.smooth_window(f64::NAN).is_none());
    }

    #[test]
    fn a_duet_shows_its_first_voice_and_a_single_part_its_own() {
        for (body, text) in [
            ("P1\n: 0 4 0 One\nP2\n: 0 4 0 Two\nE\n", "One"),
            ("P1\nP2\n: 0 4 0 Two\nE\n", "Two"),
        ] {
            let song = rsing_format::parse_song(&format!("#BPM:120\n{body}"));
            let lyrics = TimedLyrics::from_song(&song);
            assert_eq!(lyrics.window(0.0).unwrap().0, text);
        }
    }

    #[test]
    fn long_unicode_lyrics_keep_drawing_windows_bounded() {
        let mut source = "#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n".to_string();
        for i in 0..1000 {
            source.push_str(&format!(": {} 4 0  Über世界\n", i * 4));
        }
        source.push_str("E\n");
        let lyrics = TimedLyrics::from_song(&rsing_format::parse_song(&source));
        for ms in [0.0, 15000.0, 250123.0, 600000.0] {
            let (window, before, through, fraction) = lyrics.window(ms).unwrap();
            assert!(window.chars().count() <= 192);
            assert!(before.chars().count() <= 96);
            assert!(window.starts_with(through));
            assert!(through.starts_with(before));
            assert!((0.0..1.0).contains(&fraction));
        }
    }

    #[test]
    fn audio_time_controls_gap_syllables_melisma_seeks_and_unicode() {
        let song = rsing_format::parse_song("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n#GAP:1000\n: 0 4 0 Über\n: 4 4 0 ~\n: 12 4 0  Welt\nE\n");
        let lyrics = TimedLyrics::from_song(&song);
        assert_eq!(lyrics.window(1000.0).unwrap().1, "");
        assert_eq!(lyrics.window(1500.0).unwrap().1, "Üb");
        assert_eq!(lyrics.window(2250.0).unwrap().1, "Über");
        assert_eq!(lyrics.window(2500.0).unwrap().1, "Über ");
        assert_eq!(lyrics.window(2750.0).unwrap().1, "Über We");
        let seek_back = lyrics.window(1500.0).unwrap();
        assert_eq!(seek_back.1, "Üb");
        assert_eq!(lyrics.window(0.0).unwrap().1, "");
        assert_eq!(lyrics.window(9000.0).unwrap().1, "Über Welt");
        assert!(lyrics.window(f64::NAN).is_none());
        assert!(TimedLyrics::default().window(1000.0).is_none());
    }
}
