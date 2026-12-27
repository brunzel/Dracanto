//! How good a chart is, in percent, as the UltraStar Deluxe Challenge, Medley &
//! Duet Mod judges it: a chart whose beats are short and whose notes have
//! breathing space can be sung better. Between two charts of a song the one with
//! the higher value is the better choice.

use crate::doc::{ChartDoc, DocError, Layout, Problem};
use crate::model::{Note, Song};
use crate::parser::parse_song_bytes;
use crate::validator::validate;

/// What counts, in the order in which it is shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Aspect {
    /// The chart has no mistakes.
    Syntax,
    /// Beats are short enough for exact notes.
    Bpm,
    /// There is a rest between notes.
    Gaps,
    /// Notes that follow without a rest have nearly the same pitch.
    Jumps,
    /// Somebody has sung it well.
    Scores,
}

impl Aspect {
    pub const ALL: [Aspect; 5] = [
        Aspect::Syntax,
        Aspect::Bpm,
        Aspect::Gaps,
        Aspect::Jumps,
        Aspect::Scores,
    ];

    pub fn weight(self) -> f64 {
        match self {
            Aspect::Syntax | Aspect::Scores => 1.0,
            Aspect::Gaps | Aspect::Jumps => 2.0,
            Aspect::Bpm => 3.0,
        }
    }
}

/// A value from 0 to 100 for every aspect.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quality {
    pub syntax: f64,
    pub bpm: f64,
    pub gaps: f64,
    pub jumps: f64,
    pub scores: f64,
}

impl Quality {
    pub fn of(&self, aspect: Aspect) -> f64 {
        match aspect {
            Aspect::Syntax => self.syntax,
            Aspect::Bpm => self.bpm,
            Aspect::Gaps => self.gaps,
            Aspect::Jumps => self.jumps,
            Aspect::Scores => self.scores,
        }
    }

    /// All of them together, by weight.
    pub fn total(&self) -> f64 {
        let weights: f64 = Aspect::ALL.iter().map(|aspect| aspect.weight()).sum();
        let sum = |aspect: &Aspect| self.of(*aspect) * aspect.weight();
        Aspect::ALL.iter().map(sum).sum::<f64>() / weights
    }
}

/// Best score of a chart on easy, medium and hard.
pub type BestScores = [Option<i64>; 3];

/// Everything that a check finds out about a chart.
#[derive(Clone, Debug, PartialEq)]
pub struct ChartReport {
    pub quality: Quality,
    /// Mistakes in the notes, voice by voice.
    pub problems: Vec<Problem>,
    /// The song editor cannot open the chart. Then nobody looked for problems.
    pub unreadable: Option<DocError>,
    /// `#BPM` as it is in the file.
    pub bpm: f64,
    pub duet: bool,
    pub lines: usize,
    pub notes: usize,
    pub golden: usize,
    /// Notes that begin where the last one ends, and those of them whose pitch is
    /// more than a semitone away.
    pub touching: usize,
    pub jumping: usize,
    /// Tags that are missing or that the game does not know, in English as in the
    /// log.
    pub warnings: Vec<String>,
}

impl ChartReport {
    pub fn is_clean(&self) -> bool {
        self.problems.is_empty() && self.unreadable.is_none()
    }

    /// Share of golden notes in percent.
    pub fn golden_share(&self) -> f64 {
        percent(self.golden, self.notes)
    }
}

/// Check the content of a chart file.
pub fn examine(bytes: &[u8], best: BestScores) -> ChartReport {
    let song = parse_song_bytes(bytes);
    let (problems, unreadable) = match ChartDoc::parse(bytes) {
        Ok(doc) => {
            let layout = if doc.relative() {
                Layout::Relative
            } else {
                Layout::Absolute
            };
            (doc.check(layout), None)
        }
        Err(e) => (Vec::new(), Some(e)),
    };
    let voices = song.voices();
    let mut notes = Notes::default();
    for voice in &voices {
        notes.add(voice);
    }
    let flawless = problems.is_empty() && unreadable.is_none() && song.metadata.bpm > 0.0;
    let mut warnings = song.warnings.clone();
    for missing in validate(&song) {
        if !warnings.contains(&missing) {
            warnings.push(missing);
        }
    }
    ChartReport {
        quality: Quality {
            syntax: if flawless { 100.0 } else { 0.0 },
            bpm: bpm_value(song.metadata.bpm),
            gaps: notes.free(notes.touching),
            jumps: notes.free(notes.jumping),
            scores: score_value(best),
        },
        problems,
        unreadable,
        bpm: song.metadata.bpm,
        duet: voices.len() > 1,
        lines: voices.iter().map(|voice| voice.lines.len()).sum(),
        notes: notes.all,
        golden: notes.golden,
        touching: notes.touching,
        jumping: notes.jumping,
        warnings,
    }
}

/// Long beats make rough notes, and extremely short ones are mostly a mistake.
fn bpm_value(bpm: f64) -> f64 {
    if bpm >= 1000.0 {
        50.0
    } else if bpm >= 200.0 {
        100.0
    } else if bpm >= 100.0 {
        5.0 + (bpm - 100.0) * 0.95
    } else {
        5.0
    }
}

/// The best score, where a harder level counts more. If nobody has sung it, that
/// says nothing.
fn score_value(best: BestScores) -> f64 {
    const LEVELS: [f64; 3] = [1.0, 1.2, 1.5];
    let scores = best.into_iter().zip(LEVELS);
    let scores = scores.filter_map(|(score, level)| Some((score? as f64 * level).min(10_000.0)));
    let best = scores.reduce(f64::max);
    best.map_or(50.0, |score| (score / 100.0).max(0.0))
}

fn percent(part: usize, all: usize) -> f64 {
    if all == 0 {
        return 0.0;
    }
    100.0 * part as f64 / all as f64
}

#[derive(Default)]
struct Notes {
    all: usize,
    golden: usize,
    /// Notes that follow another one of the same voice.
    pairs: usize,
    touching: usize,
    jumping: usize,
}

impl Notes {
    /// Freestyle notes are not judged when they are sung, so they do not count.
    fn add(&mut self, voice: &Song) {
        let mut before: Option<&Note> = None;
        let notes = voice.lines.iter().flat_map(|line| &line.notes);
        for note in notes {
            self.all += 1;
            self.golden += usize::from(note.note_type.golden());
            if !note.note_type.scored() {
                continue;
            }
            if let Some(before) = before.replace(note) {
                self.pairs += 1;
                if note.start_beat <= before.end_beat() {
                    self.touching += 1;
                    self.jumping += usize::from(note.pitch.abs_diff(before.pitch) > 1);
                }
            }
        }
    }

    /// The share of the pairs that do not have this flaw.
    fn free(&self, flawed: usize) -> f64 {
        if self.pairs == 0 {
            return 0.0;
        }
        100.0 - percent(flawed, self.pairs)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doc::ProblemKind;

    fn chart(bpm: &str, body: &str) -> ChartReport {
        let text = format!("#TITLE:T\n#ARTIST:A\n#MP3:a.mp3\n#BPM:{bpm}\n{body}E\n");
        examine(text.as_bytes(), [None; 3])
    }

    #[test]
    fn the_total_weighs_the_bpm_most() {
        let quality = Quality {
            syntax: 100.0,
            bpm: 50.0,
            gaps: 80.0,
            jumps: 90.0,
            scores: 50.0,
        };
        let expected = (100.0 + 3.0 * 50.0 + 2.0 * 80.0 + 2.0 * 90.0 + 50.0) / 9.0;
        assert!((quality.total() - expected).abs() < 1e-9);
        assert_eq!(Quality::default().total(), 0.0);
    }

    #[test]
    fn short_beats_are_better_until_they_make_no_sense() {
        for (bpm, value) in [
            (0.0, 5.0),
            (99.9, 5.0),
            (100.0, 5.0),
            (150.0, 52.5),
            (200.0, 100.0),
            (400.0, 100.0),
            (999.0, 100.0),
            (1000.0, 50.0),
        ] {
            assert!((bpm_value(bpm) - value).abs() < 1e-9, "{bpm}");
        }
    }

    #[test]
    fn a_harder_level_counts_more_and_no_score_says_nothing() {
        let near = |best, value: f64| assert!((score_value(best) - value).abs() < 1e-9);
        near([None; 3], 50.0);
        near([Some(8000), None, None], 80.0);
        near([Some(5000), Some(5000), None], 60.0);
        near([Some(8000), None, Some(6000)], 90.0);
        near([None, None, Some(9000)], 100.0);
        near([Some(0), None, None], 0.0);
    }

    #[test]
    fn notes_without_a_rest_and_jumps_are_counted() {
        let body = ": 0 2 0 a\n: 2 2 1 b\n: 4 2 5 c\n- 7\n: 8 2 9 d\n: 12 2 0 e\n";
        let report = chart("300", body);
        assert_eq!((report.notes, report.lines), (5, 2));
        assert_eq!((report.touching, report.jumping), (2, 1));
        assert_eq!(report.quality.gaps, 50.0);
        assert_eq!(report.quality.jumps, 75.0);
        assert_eq!(report.quality.syntax, 100.0);
        assert!(report.is_clean());
    }

    #[test]
    fn freestyle_notes_are_left_out_but_counted_as_notes() {
        let report = chart("300", ": 0 2 0 a\nF 2 2 9 b\n* 4 2 0 c\n");
        assert_eq!((report.notes, report.golden), (3, 1));
        assert_eq!(report.touching, 0);
        assert_eq!(report.quality.gaps, 100.0);
        assert!((report.golden_share() - 100.0 / 3.0).abs() < 1e-9);
    }

    #[test]
    fn the_voices_of_a_duet_do_not_touch_each_other() {
        let body = "P1\n: 0 2 0 a\n: 4 2 0 b\nP2\n: 6 2 9 c\n: 10 2 9 d\n";
        let report = chart("300", body);
        assert!(report.duet);
        assert_eq!((report.touching, report.lines), (0, 2));
        assert_eq!(report.quality.gaps, 100.0);
    }

    #[test]
    fn mistakes_cost_the_whole_value_of_the_syntax() {
        let report = chart("300", ": 0 5 0 a\n: 4 2 0 b\n");
        assert_eq!(report.quality.syntax, 0.0);
        assert_eq!(report.problems[0].kind, ProblemKind::NoteEnd);
        assert!(!report.is_clean());
        // An overlap is no rest, either.
        assert_eq!(report.quality.gaps, 0.0);
    }

    #[test]
    fn a_chart_that_the_editor_refuses_still_gets_values() {
        let report = chart("300", ": 0.5 2 0 a\n: 4 2 0 b\n");
        assert_eq!(
            report.unreadable,
            Some(DocError::FractionalBeat { line: 5 })
        );
        assert_eq!(report.quality.syntax, 0.0);
        assert_eq!(report.quality.gaps, 100.0);
        assert_eq!(report.quality.bpm, 100.0);
    }

    #[test]
    fn whatever_is_in_the_file_no_value_leaves_its_range() {
        for bytes in [
            &b""[..],
            b"\xff\xfe\x00garbage",
            b"#BPM:-5\n: 0 0 0 \nE\n",
            b"#BPM:nan\n: 9999999999999 1 1 a\n",
            b"P1\n: 0 1 0 a\nP2\nP9\n: 1 1 1 b\n",
        ] {
            let report = examine(bytes, [Some(i64::MAX), Some(-1), None]);
            for aspect in Aspect::ALL {
                let value = report.quality.of(aspect);
                assert!((0.0..=100.0).contains(&value), "{aspect:?}: {value}");
            }
            assert!((0.0..=100.0).contains(&report.quality.total()));
        }
    }
}
