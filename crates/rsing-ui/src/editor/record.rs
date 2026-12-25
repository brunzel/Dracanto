//! The voice of the author: the pitch that `N` gives a note, and the track that
//! is drawn behind the notes. The track has gaps where nothing was sung; the
//! original goes on with the last pitch, so nobody sees where a note ends.

use rsing_format::{ms_to_beat, ChartDoc, EditLine, EditNote};

use super::edit::ms_of;

/// A beat may be shorter than the time between two measurements. Then the next
/// one speaks for it, if it is this near.
const NEXT_SAMPLE_MS: f64 = 100.0;

/// The octave does not matter when singing: the pitch in the octave that is
/// nearest to the target. Between two equally near ones it is the one nearer to
/// what was sung.
fn near(pitch: f64, target: f64) -> f64 {
    let octaves = (target - pitch) / 12.0;
    pitch + 12.0 * ((octaves.abs() - 0.5).ceil() * octaves.signum())
}

/// The pitch for a note that is to become what was sung.
pub(super) fn note_pitch(sung: f64, note: i32) -> i32 {
    near(sung.round(), f64::from(note)) as i32
}

/// What was sung during the last recording, by song time. The beats are found
/// when it is drawn, so it stays right when the BPM or the GAP change.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Track {
    /// The voice of the chart that it was sung for.
    pub voice: usize,
    /// In time order; nothing means silence.
    samples: Vec<(f64, Option<f64>)>,
}

impl Track {
    /// An empty one for this voice.
    pub fn new(voice: usize) -> Self {
        Self {
            voice,
            ..Self::default()
        }
    }

    /// Add a measurement of this moment of the song. While the song stands,
    /// because its device is lost, nothing belongs to it.
    pub fn add(&mut self, ms: f64, pitch: Option<f64>) {
        let later = self.samples.last().is_none_or(|(last, _)| *last < ms);
        if later && ms.is_finite() {
            self.samples
                .push((ms, pitch.filter(|pitch| pitch.is_finite())));
        }
    }

    /// The pitch between two moments: the middle one of all, which ignores the
    /// jumps at the start of a syllable. Nothing where it was silent.
    fn between(&self, from_ms: f64, until_ms: f64) -> Option<f64> {
        let start = self.samples.partition_point(|(ms, _)| *ms < from_ms);
        let end = self.samples.partition_point(|(ms, _)| *ms < until_ms);
        if start >= end {
            let (ms, pitch) = self.samples.get(start)?;
            return pitch.filter(|_| start > 0 && ms - until_ms < NEXT_SAMPLE_MS);
        }
        let samples = &self.samples[start..end];
        let mut sung: Vec<f64> = samples.iter().filter_map(|(_, pitch)| *pitch).collect();
        sung.sort_by(f64::total_cmp);
        sung.get(sung.len() / 2).copied()
    }

    /// The beats of a line at which something was sung, each with its pitch in
    /// the octave of the notes there.
    pub fn in_line(&self, doc: &ChartDoc, line: &EditLine) -> Vec<(i64, f64)> {
        let (Some((first, _)), Some((last, _))) = (self.samples.first(), self.samples.last())
        else {
            return Vec::new();
        };
        let beat = |ms: f64| ms_to_beat(ms, doc.bpm(), doc.gap_ms()).floor() as i64;
        let (Some(start), Some(end)) = (line.notes.first().map(|n| n.start), line.end()) else {
            return Vec::new();
        };
        let beats = start.max(beat(*first))..end.min(beat(*last).saturating_add(1));
        let pitches = beats.filter_map(|beat| {
            let pitch = self.between(ms_of(doc, beat), ms_of(doc, beat + 1))?;
            Some((beat, near(pitch, f64::from(note_at(line, beat).pitch))))
        });
        pitches.collect()
    }
}

/// The note of the line at this beat, or the nearest one.
fn note_at(line: &EditLine, beat: i64) -> &EditNote {
    let distance = |note: &&EditNote| match beat {
        _ if beat < note.start => note.start - beat,
        _ if beat >= note.end() => beat - note.end() + 1,
        _ => 0,
    };
    let nearest = line.notes.iter().min_by_key(distance);
    nearest.expect("a line has notes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::NoteType;

    /// 125 ms per beat, beat 0 at 1000 ms.
    fn doc() -> ChartDoc {
        let text = "#TITLE:a\n#BPM:120\n#GAP:1000\n: 0 2 0 a\n: 4 2 12 b\nE\n";
        ChartDoc::parse(text.as_bytes()).unwrap()
    }

    fn track(samples: &[(f64, Option<f64>)]) -> Track {
        let mut track = Track::default();
        for (ms, pitch) in samples {
            track.add(*ms, *pitch);
        }
        track
    }

    #[test]
    fn a_sung_pitch_goes_to_the_octave_of_the_note() {
        assert_eq!(note_pitch(7.0, 7), 7);
        assert_eq!(note_pitch(-4.6, 7), 7);
        assert_eq!(note_pitch(19.4, 5), 7);
        assert_eq!(note_pitch(-24.0, 13), 12);
        // Six semitones to both sides: the octave that was sung.
        assert_eq!(note_pitch(0.0, 6), 0);
        assert_eq!(note_pitch(12.0, 6), 12);
        assert_eq!(note_pitch(0.0, -6), 0);
        assert_eq!(note_pitch(0.0, 18), 12);
    }

    #[test]
    fn a_beat_gets_the_middle_pitch_and_silence_stays_empty() {
        let track = track(&[
            (1000.0, Some(1.0)),
            (1040.0, Some(9.0)),
            (1080.0, Some(1.2)),
            (1130.0, None),
            (1170.0, None),
            (1500.0, Some(1.0)),
            (1630.0, None),
            (1660.0, Some(13.0)),
        ]);
        let doc = doc();
        let line = &doc.voices[0].lines[0];
        // Beat 1 is silent. Beats 2 and 3 were not measured, and what comes
        // next is too far from beat 2. From beat 3 on the second note is nearer.
        let beats = track.in_line(&doc, line);
        assert_eq!(beats, [(0, 1.2), (3, 13.0), (4, 13.0), (5, 13.0)]);
    }

    #[test]
    fn nothing_is_shown_before_the_first_measurement() {
        let track = track(&[(1130.0, Some(0.0)), (1140.0, Some(0.0))]);
        let doc = doc();
        let line = &doc.voices[0].lines[0];
        assert_eq!(track.in_line(&doc, line), [(1, 0.0)]);
        assert!(Track::default().in_line(&doc, line).is_empty());
    }

    #[test]
    fn broken_measurements_are_ignored() {
        let mut track = Track::default();
        track.add(f64::NAN, Some(1.0));
        track.add(1000.0, Some(f64::INFINITY));
        track.add(900.0, Some(1.0));
        // The song stands, but the microphone goes on.
        track.add(1000.0, Some(1.0));
        assert_eq!(track.samples, [(1000.0, None)]);
    }

    #[test]
    fn a_beat_between_two_notes_belongs_to_the_nearer_one() {
        let note = |start, pitch| EditNote::new(NoteType::Normal, start, 2, pitch, "");
        let line = EditLine::new(0, vec![note(0, 1), note(6, 2)]);
        let pitches: Vec<i32> = (0..8).map(|beat| note_at(&line, beat).pitch).collect();
        assert_eq!(pitches, [1, 1, 1, 1, 2, 2, 2, 2]);
    }
}
