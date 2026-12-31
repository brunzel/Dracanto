//! Karaoke scoring: binary beat hits, 9,000 duration-weighted note points and
//! 1,000 phrase-bonus points. Input timestamps use the audio clock after
//! microphone-latency compensation. No renderer or device ownership.

use std::collections::VecDeque;

use rsing_format::{beat_to_ms, Note, Song};

pub mod delay_fit;
pub mod delay_tones;

pub const NOTE_POINTS: f64 = 9000.0;
pub const LINE_BONUS_POINTS: f64 = 1000.0;

/// How far the right tone may be away while nothing with a pitch is heard, on every level.
/// Consonants such as s, t and k have none, and nobody can sing without them.
pub const GAP_TOLERANCE_MS: f64 = 100.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Difficulty {
    Easy,
    Medium,
    Hard,
}

impl Difficulty {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Easy => "easy",
            Self::Medium => "medium",
            Self::Hard => "hard",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "easy" => Some(Self::Easy),
            "medium" => Some(Self::Medium),
            "hard" => Some(Self::Hard),
            _ => None,
        }
    }

    /// Inclusive tolerance after rounding the detected pitch to a semitone.
    pub fn pitch_tolerance(self) -> f64 {
        match self {
            Self::Easy => 2.0,
            Self::Medium => 1.0,
            Self::Hard => 0.0,
        }
    }

    /// By how much a voice may be too early or too late. A tone counts for its note and
    /// for this long before and after it.
    pub fn time_tolerance_ms(self) -> f64 {
        match self {
            Self::Easy => 100.0,
            Self::Medium => 50.0,
            Self::Hard => 0.0,
        }
    }

    pub fn cycle(self) -> Self {
        match self {
            Self::Easy => Self::Medium,
            Self::Medium => Self::Hard,
            Self::Hard => Self::Easy,
        }
    }
}

/// The detector emits fractional semitones, but charts have integer tones.
/// Round to the nearest semitone (ties away from zero), then fold octaves.
pub fn pitch_matches(sung: f64, expected: f64, tolerance: f64) -> bool {
    sung.is_finite()
        && expected.is_finite()
        && ((sung.round() - expected + 6.0).rem_euclid(12.0) - 6.0).abs() <= tolerance
}

/// Whether a voice hits a note; `expected` is `None` for rap.
pub fn note_matches(sung: f64, expected: Option<f64>, tolerance: f64) -> bool {
    match expected {
        Some(expected) => pitch_matches(sung, expected, tolerance),
        None => sung.is_finite(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchSample {
    pub time_ms: f64,
    pub pitch: Option<f64>,
}

#[derive(Debug)]
pub struct NoteResult<'a> {
    pub note: &'a Note,
    /// Fraction of the note's beat weight hit, including missing/unvoiced beats.
    pub score: f64,
    pub coverage: f64,
    /// Binary hits have full accuracy; zero when there were no hits.
    pub accuracy: f64,
    /// At least 50% beat coverage; only for presentation and statistics.
    pub hit: bool,
    pub complete: bool,
}

#[derive(Debug)]
pub struct PlayerResult<'a> {
    pub score: i64,
    pub note_points: f64,
    /// Subset of note_points earned on golden notes, not an extra bonus.
    pub golden_points: f64,
    pub line_bonus: f64,
    /// What all notes and all lines together are worth in this round.
    pub worth: [f64; 2],
    pub note_results: Vec<NoteResult<'a>>,
    pub hit_count: usize,
    pub scored_count: usize,
    pub longest_streak: usize,
}

/// Where the points of a result come from. The parts add up to the score.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoreParts {
    /// Points of all notes that are not golden.
    pub notes: i64,
    pub golden: i64,
    pub line_bonus: i64,
}

impl ScoreParts {
    /// Split a rounded score like its exact points: plain notes, golden notes
    /// and line bonus. What rounding down leaves over goes to the parts that
    /// lost most by it, so the sum is right and no part appears out of nothing.
    pub fn split(score: i64, points: [f64; 3]) -> Self {
        // Sums of many beats miss whole numbers by a hair.
        let mut parts = points.map(|p| (p + 1e-6).floor() as i64);
        let mut order = [0, 1, 2];
        order.sort_by(|&a, &b| {
            let lost = |i: usize| points[i] - parts[i] as f64;
            lost(b).total_cmp(&lost(a))
        });
        let missing = (score - parts.iter().sum::<i64>()).max(0) as usize;
        for &part in order.iter().take(missing) {
            parts[part] += 1;
        }
        let [notes, golden, line_bonus] = parts;
        Self {
            notes,
            golden,
            line_bonus,
        }
    }
}

impl PlayerResult<'_> {
    pub fn parts(&self) -> ScoreParts {
        ScoreParts::split(
            self.score,
            [
                self.note_points - self.golden_points,
                self.golden_points,
                self.line_bonus,
            ],
        )
    }

    pub fn percent_notes_hit(&self) -> f64 {
        if self.scored_count == 0 {
            0.0
        } else {
            // This order keeps whole percents whole.
            100.0 * self.hit_count as f64 / self.scored_count as f64
        }
    }
}

/// A score as it is shown and stored.
pub fn rounded_score(points: f64) -> i64 {
    points.round_ties_even().clamp(0.0, 10_000.0) as i64
}

/// Nonlinear phrase reward for the share of weighted beats that were hit.
pub fn line_bonus_factor(coverage: f64) -> f64 {
    if coverage <= 0.4 {
        0.0
    } else if coverage >= 0.9 {
        1.0
    } else {
        // Not `powi`: some systems round its last bit in another way.
        let share = (coverage - 0.4) * 2.0;
        share * share
    }
}

#[derive(Clone, Debug)]
struct NoteState {
    source_index: usize,
    line: usize,
    start_ms: f64,
    length: f64,
    /// `None` for rap: any voice hits.
    pitch: Option<f64>,
    weight: f64,
    hit_weight: f64,
    complete: bool,
}

#[derive(Clone, Debug, Default)]
struct LineState {
    weight: f64,
    hit_weight: f64,
    /// Weight of the beats that are decided, hit or not.
    decided_weight: f64,
    last_note: usize,
}

/// A note whose last beat has been decided.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DecidedNote {
    /// Index into the flattened notes of `song.lines`.
    pub index: usize,
    pub line: usize,
    /// False for freestyle, which can neither be hit nor missed.
    pub scored: bool,
    pub coverage: f64,
    pub hit: bool,
}

/// How far one line has come, as shares of its weighted beats.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineProgress {
    pub earned: f64,
    /// Not decided yet, so still possible.
    pub open: f64,
    /// Points of the hit beats, and of the bonus once the line is finished.
    pub points: f64,
    /// Part of `points` that only the end of the line grants.
    pub bonus: f64,
    pub finished: bool,
}

/// One player's incremental session. Memory is proportional to notes/lines,
/// not song duration or number of beats. Each beat and line is awarded once;
/// difficulty changes affect only future beats.
#[derive(Clone, Debug)]
pub struct ScoringEngine {
    difficulty: Difficulty,
    beat_ms: f64,
    /// How long after its midpoint a beat can still be decided.
    window_ms: f64,
    notes: Vec<NoteState>,
    lines: Vec<LineState>,
    total_weight: f64,
    scored_lines: usize,
    cursor: usize,
    offset: f64,
    last_sample_ms: f64,
    /// The song has come this far, with or without input.
    now_ms: f64,
    /// See [`Self::settle`].
    over: bool,
    /// The newest samples, back to those that can still matter for the current beat.
    recent: VecDeque<PitchSample>,
    /// From the middle of the sound behind a sample to its time.
    behind_ms: f64,
    note_points: f64,
    golden_points: f64,
    line_bonus: f64,
    /// What all notes and all lines together are worth.
    worth: [f64; 2],
}

impl ScoringEngine {
    /// `song` is one voice: a solo song or [`Song::voice`]. The notes of a duet
    /// overlap, and nobody can sing both parts.
    pub fn new(song: &Song, difficulty: Difficulty) -> Self {
        debug_assert!(!song.is_duet(), "a singer needs one voice of the duet");
        let bpm = song.metadata.bpm;
        let mut engine = Self {
            difficulty,
            beat_ms: 15000.0 / bpm,
            window_ms: 15000.0 / bpm,
            notes: Vec::new(),
            lines: vec![LineState::default(); song.lines.len()],
            total_weight: 0.0,
            scored_lines: 0,
            cursor: 0,
            offset: 0.0,
            last_sample_ms: f64::NEG_INFINITY,
            now_ms: f64::NEG_INFINITY,
            over: false,
            recent: VecDeque::new(),
            behind_ms: 0.0,
            note_points: 0.0,
            golden_points: 0.0,
            line_bonus: 0.0,
            worth: [NOTE_POINTS, LINE_BONUS_POINTS],
        };
        if !bpm.is_finite() || bpm <= 0.0 || !engine.beat_ms.is_finite() {
            return engine;
        }
        let mut source_index = 0;
        for (li, line) in song.lines.iter().enumerate() {
            for note in &line.notes {
                let index = source_index;
                source_index += 1;
                let start_ms = beat_to_ms(note.start_beat, bpm, song.metadata.gap_ms as f64);
                if !start_ms.is_finite()
                    || !note.length.is_finite()
                    || note.length <= 0.0
                    || !(start_ms + note.length * engine.beat_ms).is_finite()
                {
                    continue;
                }
                let weight = if !note.note_type.scored() {
                    0.0
                } else if note.note_type.golden() {
                    2.0
                } else {
                    1.0
                };
                engine.notes.push(NoteState {
                    source_index: index,
                    line: li,
                    start_ms,
                    length: note.length,
                    pitch: (!note.note_type.rap()).then_some(note.pitch as f64),
                    weight,
                    hit_weight: 0.0,
                    complete: false,
                });
                engine.lines[li].weight += note.length * weight;
                engine.total_weight += note.length * weight;
            }
        }
        engine
            .notes
            .sort_by(|a, b| a.start_ms.total_cmp(&b.start_ms));
        for (index, note) in engine.notes.iter().enumerate() {
            engine.lines[note.line].last_note = index;
        }
        engine.scored_lines = engine.lines.iter().filter(|l| l.weight > 0.0).count();
        engine
    }

    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.difficulty = difficulty;
    }

    /// Without the bonus for lines the notes alone make the 10,000 points, so a
    /// perfect song still reaches them. Call this before the first sample.
    pub fn set_line_bonus(&mut self, on: bool) {
        debug_assert!(self.note_points == 0.0 && self.line_bonus == 0.0);
        self.worth = if on {
            [NOTE_POINTS, LINE_BONUS_POINTS]
        } else {
            [NOTE_POINTS + LINE_BONUS_POINTS, 0.0]
        };
    }

    /// Declare that each sample stands for the `capture_ms` of audio before its time.
    ///
    /// On fast charts one captured block spans several beats and has to decide
    /// all of them. Reads also arrive up to a frame and an output buffer late,
    /// so a beat stays open for two blocks. A longer gap means that audio was
    /// lost, and beats in it still earn nothing.
    pub fn set_capture_interval(&mut self, capture_ms: f64) {
        if capture_ms.is_finite() {
            self.window_ms = self.beat_ms.max(2.0 * capture_ms);
            self.behind_ms = capture_ms / 2.0;
        }
    }

    /// How long before the time of a sample the middle of its sound was. Only a phone
    /// stamps the middle itself.
    pub fn set_behind_ms(&mut self, behind_ms: f64) {
        self.behind_ms = behind_ms;
    }

    /// Midpoint of the current beat cell. Standard integer charts match
    /// floor(recorded_beat - 0.5). Fractional final cells retain their duration
    /// weight and use their own midpoint instead of truncating the note.
    fn midpoint(&self) -> Option<f64> {
        self.notes.get(self.cursor).map(|note| {
            let length = (note.length - self.offset).min(1.0);
            note.start_ms + (self.offset + length * 0.5) * self.beat_ms
        })
    }

    /// The song goes on without input. Beats for which none arrives in time are missed: a
    /// later pitch must not fill a gap in the capture.
    pub fn advance_without_input(&mut self, time_ms: f64) {
        if time_ms.is_finite() {
            self.now_ms = self.now_ms.max(time_ms);
            self.decide();
        }
    }

    /// Consume fresh input once. The first sample in [midpoint, midpoint + window)
    /// speaks for a beat:
    ///
    /// - A voice hits it with the pitch of the note, or, if it is a little early or late,
    ///   with that of a note close by or on the way there ([`Difficulty::time_tolerance_ms`]).
    /// - Silence and sounds without a pitch miss it, unless the right tone is heard just
    ///   before or after ([`GAP_TOLERANCE_MS`]).
    pub fn process_sample(&mut self, sample: PitchSample) {
        /// More than any tolerance and half a block.
        const KEPT_MS: f64 = 400.0;
        if !sample.time_ms.is_finite() || sample.time_ms <= self.last_sample_ms {
            return;
        }
        self.last_sample_ms = sample.time_ms;
        self.now_ms = self.now_ms.max(sample.time_ms);
        let needed = self.midpoint().unwrap_or(f64::INFINITY).min(sample.time_ms) - KEPT_MS;
        let old = self.recent.partition_point(|s| s.time_ms < needed);
        self.recent.drain(..old);
        self.recent.push_back(sample);
        self.decide();
    }

    /// The song is over: nobody waits any longer for the right tone beside a gap. Beats that
    /// have not been heard stay undecided.
    pub fn settle(&mut self) {
        self.over = true;
        self.decide();
        self.over = false;
    }

    /// Seal the old take without letting a new pitch repair an earlier beat.
    /// The beat exactly at the cut belongs to the resumed take.
    pub fn finish_before(&mut self, cut_ms: f64) {
        self.settle();
        while let Some(mid) = self.midpoint().filter(|mid| *mid < cut_ms) {
            let remaining = self.notes[self.cursor].length - self.offset;
            let full = ((cut_ms - mid) / self.beat_ms).ceil().max(1.0);
            self.close_beats(full.min(remaining));
        }
        self.recent.clear();
    }

    /// Decide every beat that nothing can change any more. Skip whole runs without input
    /// arithmetically, including huge notes.
    fn decide(&mut self) {
        while let Some(midpoint) = self.midpoint() {
            let at = self.recent.partition_point(|s| s.time_ms < midpoint);
            let own = self.recent.get(at).copied();
            let known_ms = own.map_or(self.now_ms, |sample| sample.time_ms);
            let overdue = known_ms - midpoint - self.window_ms;
            if overdue >= 0.0 {
                let remaining = self.notes[self.cursor].length - self.offset;
                let missed = (overdue / self.beat_ms).floor() + 1.0;
                self.close_beats(missed.min(remaining));
                continue;
            }
            let Some(own) = own else {
                break;
            };
            let note = &self.notes[self.cursor];
            let hit = note.weight > 0.0
                && match own.pitch {
                    Some(sung) => self.fits(note, sung) || self.fits_nearby(note, midpoint, sung),
                    None if self.heard_around(note, midpoint).is_some() => true,
                    None => {
                        let last = midpoint + GAP_TOLERANCE_MS + self.behind_ms;
                        let heard = self.over || self.last_sample_ms >= last;
                        if !heard && self.now_ms < last + self.window_ms {
                            // The right tone may still come.
                            break;
                        }
                        false
                    }
                };
            let length = (note.length - self.offset).min(1.0);
            if hit {
                let note = &mut self.notes[self.cursor];
                let hit_weight = length * note.weight;
                note.hit_weight += hit_weight;
                self.lines[note.line].hit_weight += hit_weight;
                let points = self.worth[0] * hit_weight / self.total_weight;
                self.note_points += points;
                if note.weight == 2.0 {
                    self.golden_points += points;
                }
            }
            self.close_beats(length);
        }
    }

    fn fits(&self, note: &NoteState, sung: f64) -> bool {
        note.weight > 0.0 && note_matches(sung, note.pitch, self.difficulty.pitch_tolerance())
    }

    /// Whether a singer of `note` is only a little early or late: this is the tone of a note
    /// that is just over or about to begin, or one on the way between the two. Rap has no
    /// tone of its own.
    fn fits_nearby(&self, note: &NoteState, time_ms: f64, sung: f64) -> bool {
        let reach = self.difficulty.time_tolerance_ms();
        let Some(pitch) = note.pitch.filter(|_| reach > 0.0) else {
            return false;
        };
        let tolerance = self.difficulty.pitch_tolerance();
        let on_the_way = |other: &NoteState| {
            let Some(other) = other.pitch.filter(|_| other.weight > 0.0) else {
                return false;
            };
            // In any octave.
            let (low, high) = (pitch.min(other) - tolerance, pitch.max(other) + tolerance);
            sung.is_finite() && (sung.round() - low).rem_euclid(12.0) <= high - low
        };
        let begun = self.notes.partition_point(|n| n.start_ms <= time_ms);
        let (before, after) = self.notes.split_at(begun);
        let end = |n: &NoteState| n.start_ms + n.length * self.beat_ms;
        before
            .iter()
            .rev()
            .take_while(|n| end(n) >= time_ms - reach)
            .any(on_the_way)
            || after
                .iter()
                .take_while(|n| n.start_ms <= time_ms + reach)
                .any(on_the_way)
    }

    /// The tone that hits `note` closely before or after a moment.
    fn heard_around(&self, note: &NoteState, time_ms: f64) -> Option<f64> {
        let away_ms = |s: &PitchSample| (s.time_ms - self.behind_ms - time_ms).abs();
        let near = |s: &&PitchSample| away_ms(s) <= GAP_TOLERANCE_MS;
        let mut tones = self.recent.iter().filter(near).filter_map(|s| s.pitch);
        tones.find(|&sung| self.fits(note, sung))
    }

    /// A sample as the points see it: where a tone counts although it came too early or too
    /// late, or where a gap does not matter, it has the pitch of its note. The picture
    /// takes this, so it never shows something else than what is counted.
    pub fn judged(&self, sample: PitchSample) -> PitchSample {
        let begun = self
            .notes
            .partition_point(|note| note.start_ms <= sample.time_ms);
        let on = self.notes[..begun].last().filter(|note| {
            note.weight > 0.0 && sample.time_ms < note.start_ms + note.length * self.beat_ms
        });
        let Some(note) = on else {
            return sample;
        };
        let pitch = match sample.pitch {
            Some(sung) if self.fits(note, sung) => Some(sung),
            Some(sung) if self.fits_nearby(note, sample.time_ms, sung) => note.pitch,
            Some(sung) => Some(sung),
            None => self.heard_around(note, sample.time_ms - self.behind_ms),
        };
        PitchSample { pitch, ..sample }
    }

    /// The next `beats` of the current note are decided, hit or not.
    fn close_beats(&mut self, beats: f64) {
        self.offset += beats;
        let note = &mut self.notes[self.cursor];
        self.lines[note.line].decided_weight += beats * note.weight;
        if self.offset < note.length {
            return;
        }
        note.complete = true;
        let line = &self.lines[note.line];
        if line.last_note == self.cursor && line.weight > 0.0 {
            self.line_bonus += self.worth[1] / self.scored_lines as f64
                * line_bonus_factor(line.hit_weight / line.weight);
        }
        self.cursor += 1;
        self.offset = 0.0;
    }

    /// Share of its weighted beats that a finished line earned. `None` while
    /// the line runs, and for a line without scored notes.
    pub fn line_coverage(&self, line: usize) -> Option<f64> {
        let line = self.lines.get(line)?;
        (line.weight > 0.0 && self.cursor > line.last_note).then(|| line.hit_weight / line.weight)
    }

    /// Number of notes whose beats are all decided. It only grows, so callers
    /// can take over new results without looking at old ones again.
    pub fn decided_notes(&self) -> usize {
        self.cursor
    }

    /// The `n`th decided note in singing order.
    pub fn decided_note(&self, n: usize) -> Option<DecidedNote> {
        let note = self.notes[..self.cursor].get(n)?;
        let scored = note.weight > 0.0;
        let coverage = if scored {
            (note.hit_weight / (note.length * note.weight)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Some(DecidedNote {
            index: note.source_index,
            line: note.line,
            scored,
            coverage,
            hit: scored && coverage >= 0.5,
        })
    }

    /// Line of the next undecided beat.
    pub fn current_line(&self) -> Option<usize> {
        self.notes.get(self.cursor).map(|note| note.line)
    }

    /// `None` for a line without scored notes.
    pub fn line_progress(&self, line: usize) -> Option<LineProgress> {
        let finished = self.line_coverage(line).is_some();
        let state = self.lines.get(line).filter(|l| l.weight > 0.0)?;
        let earned = state.hit_weight / state.weight;
        let bonus = if finished {
            self.worth[1] / self.scored_lines as f64 * line_bonus_factor(earned)
        } else {
            0.0
        };
        Some(LineProgress {
            earned,
            open: (1.0 - state.decided_weight / state.weight).clamp(0.0, 1.0),
            points: self.worth[0] * state.hit_weight / self.total_weight + bonus,
            bonus,
            finished,
        })
    }

    /// The best score that is still possible from here.
    pub fn attainable_score(&self) -> i64 {
        let mut points = 0.0;
        for state in self.lines.iter().filter(|l| l.weight > 0.0) {
            let best = state.weight - (state.decided_weight - state.hit_weight);
            points += self.worth[0] * best / self.total_weight
                + self.worth[1] / self.scored_lines as f64 * line_bonus_factor(best / state.weight);
        }
        rounded_score(points)
    }

    pub fn live_score(&self) -> i64 {
        rounded_score(self.points())
    }

    /// The points before they are rounded.
    pub fn points(&self) -> f64 {
        self.note_points + self.line_bonus
    }

    /// True once every beat of the song has been decided.
    pub fn finished(&self) -> bool {
        self.cursor >= self.notes.len()
    }

    /// Results refer to the same, immutable song used at construction. An
    /// early end keeps the whole-song denominator and grants no unfinished bonus.
    pub fn results<'a>(&self, song: &'a Song) -> PlayerResult<'a> {
        let source = all_note_refs(song);
        let note_results: Vec<_> = self
            .notes
            .iter()
            .filter(|n| n.weight > 0.0)
            .map(|n| {
                let score = (n.hit_weight / (n.length * n.weight)).clamp(0.0, 1.0);
                NoteResult {
                    note: source[n.source_index],
                    score,
                    coverage: score,
                    accuracy: if n.hit_weight > 0.0 { 1.0 } else { 0.0 },
                    hit: score >= 0.5,
                    complete: n.complete,
                }
            })
            .collect();
        let mut hit_count = 0;
        let mut streak = 0;
        let mut longest_streak = 0;
        for result in &note_results {
            if result.hit {
                hit_count += 1;
                streak += 1;
                longest_streak = longest_streak.max(streak);
            } else {
                streak = 0;
            }
        }
        PlayerResult {
            score: self.live_score(),
            note_points: self.note_points,
            golden_points: self.golden_points,
            line_bonus: self.line_bonus,
            worth: self.worth,
            scored_count: note_results.len(),
            note_results,
            hit_count,
            longest_streak,
        }
    }
}

/// The notes of one voice in the order that [`DecidedNote::index`] counts.
pub fn all_note_refs(song: &Song) -> Vec<&Note> {
    song.lines.iter().flat_map(|l| l.notes.iter()).collect()
}
