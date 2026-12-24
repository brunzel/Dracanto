//! Gameplay integration: mic -> pitch -> beat scoring, driven by the audio clock.

use crate::sheet;
use std::sync::Arc;

use rsing_audio::SongClock;
use rsing_format::beat_to_ms;
use rsing_pitch::PitchDetector;
use rsing_platform::mic::{FakeMic, MicState};
use rsing_scoring::{Difficulty, LineProgress, PitchSample, PlayerResult, ScoringEngine};

use crate::song_model::SongModel;

/// Compensate microphone pipeline latency before evaluating beat midpoints.
pub const MIC_DELAY_MS: f64 = 200.0;

pub struct GameplayEngine {
    pub num_players: usize,
    pub sample_rate: u32,
    pub block_size: usize,
    pub clock: Arc<SongClock>,
    pub mic_delay_ms: f64,
    block_duration_ms: f64,
    /// What the microphone of every player does right now.
    pub mics: Vec<MicState>,
    /// Players whose microphone failed at any time during the song. Their
    /// result does not count in highscores and statistics.
    pub uncounted: Vec<bool>,
    mic_gate_db: f64,
    levels: Vec<f32>,
    detectors: Vec<PitchDetector>,
    scoring: Vec<ScoringEngine>,
    /// One per player; every singer may have an own tolerance.
    difficulties: Vec<Difficulty>,
    pub samples: Vec<Vec<PitchSample>>,
    /// Per player and flattened note: hit, missed or not decided yet.
    note_hits: Vec<Vec<Option<bool>>>,
    /// Decided notes per player that `update` has taken over.
    taken: Vec<usize>,
    /// Finished lines per player that `update` has reported.
    line_taken: Vec<usize>,
    pub feedback: crate::feedback::PerformanceFeedback,
    pub finished: bool,
    pub song_end_ms: f64,
}

pub trait MicSource {
    fn read(&mut self) -> Vec<Vec<f32>>;
}

impl MicSource for FakeMic {
    fn read(&mut self) -> Vec<Vec<f32>> {
        FakeMic::read(self)
    }
}

impl GameplayEngine {
    pub fn new(
        song: &rsing_format::Song,
        num_players: usize,
        sample_rate: u32,
        block_size: usize,
        clock: Arc<SongClock>,
        difficulty: Difficulty,
    ) -> Self {
        let detectors = (0..num_players)
            .map(|_| rsing_pitch::PitchDetector {
                sample_rate,
                ..rsing_pitch::PitchDetector::default()
            })
            .collect();
        let block_duration_ms = block_size as f64 / sample_rate as f64 * 1000.0;
        let mut scoring = ScoringEngine::new(song, difficulty);
        scoring.set_capture_interval(block_duration_ms);
        Self {
            num_players,
            sample_rate,
            block_size,
            clock,
            mic_delay_ms: MIC_DELAY_MS,
            block_duration_ms,
            mics: vec![MicState::Works; num_players],
            uncounted: vec![false; num_players],
            mic_gate_db: 20.0 * rsing_pitch::DEFAULT_SILENCE.log10(),
            levels: vec![0.0; num_players],
            detectors,
            scoring: vec![scoring; num_players],
            difficulties: vec![difficulty; num_players],
            samples: vec![Vec::new(); num_players],
            note_hits: vec![
                vec![None; song.lines.iter().map(|l| l.notes.len()).sum()];
                num_players
            ],
            taken: vec![0; num_players],
            line_taken: vec![0; num_players],
            feedback: crate::feedback::PerformanceFeedback::default(),
            finished: false,
            song_end_ms: compute_end_ms(song),
        }
    }

    /// Apply the microphone settings: how late a sung note arrives and below
    /// which level input is silence.
    pub fn configure_mics(&mut self, delay_ms: f64, gate_db: f64) {
        self.mic_delay_ms = delay_ms;
        self.mic_gate_db = gate_db;
        for detector in &mut self.detectors {
            detector.silence_threshold = rsing_pitch::db_to_rms(gate_db);
        }
    }

    /// Note the current microphone state per player while the song runs. A
    /// muted microphone is shown, but the score still counts: only a stream
    /// that stopped has lost something.
    pub fn observe_mics(&mut self, mics: &[MicState]) {
        for (player, &mic) in mics.iter().enumerate().take(self.num_players) {
            self.mics[player] = mic;
            self.uncounted[player] |= mic == MicState::Failed;
            if mic != MicState::Works {
                self.levels[player] = 0.0;
            }
        }
    }

    /// How loud everybody sings right now: 0 at the noise gate, 1 for a loud
    /// voice. Between two blocks the last value stays.
    pub fn levels(&self) -> &[f32] {
        &self.levels
    }

    /// Empty blocks mean no fresh capture, not silence. A real unvoiced block
    /// immediately produces None; no earlier pitch is held for the scoring.
    pub fn process_block(&mut self, blocks: &[Vec<f32>]) {
        if self.finished {
            return;
        }
        let t = self.clock.position_ms() - self.mic_delay_ms;
        for i in 0..self.num_players {
            if let Some(block) = blocks.get(i).filter(|b| !b.is_empty()) {
                let level = rsing_pitch::level_db(block);
                self.hear(i, crate::mic_test::level_fraction(level, self.mic_gate_db));
                let pitch = self.detectors[i].detect(block);
                self.record_pitch(i, pitch);
            } else {
                self.scoring[i].advance_without_input(t);
            }
        }
    }

    /// Loudness of the newest block, for the picture only.
    pub fn hear(&mut self, player: usize, level: f32) {
        if let Some(own) = self.levels.get_mut(player) {
            *own = level.clamp(0.0, 1.0);
        }
    }

    /// Feed one freshly detected pitch, stamped only by the shared audio clock.
    /// Also serves synthetic tests without replacing the scorer or its history.
    pub fn record_pitch(&mut self, player: usize, pitch: Option<f64>) {
        if self.finished || player >= self.num_players {
            return;
        }
        let sample = PitchSample {
            time_ms: self.clock.position_ms() - self.mic_delay_ms,
            pitch: pitch.filter(|p| p.is_finite()),
        };
        if self.samples[player]
            .last()
            .is_some_and(|s| s.time_ms >= sample.time_ms)
        {
            return;
        }
        self.scoring[player].process_sample(sample);
        self.samples[player].push(sample);
    }

    /// Synthetic clock driver; the application reads the real output clock.
    pub fn advance(&mut self, delta_ms: f64) {
        self.clock.advance_ms(delta_ms);
        if self.clock.position_ms() >= self.song_end_ms + self.mic_delay_ms {
            self.finished = true;
        }
    }

    pub fn results<'a>(&self, song: &'a rsing_format::Song) -> Vec<PlayerResult<'a>> {
        self.scoring.iter().map(|s| s.results(song)).collect()
    }

    pub fn live_scores(&self) -> Vec<i64> {
        self.scoring.iter().map(ScoringEngine::live_score).collect()
    }

    pub fn block_duration_ms(&self) -> f64 {
        self.block_duration_ms
    }

    /// Widest tolerance on the shared sheet, which sets the note height.
    pub fn pitch_tolerance(&self) -> f64 {
        self.difficulties
            .iter()
            .map(|difficulty| difficulty.pitch_tolerance())
            .fold(0.0, f64::max)
    }

    pub fn difficulties(&self) -> &[Difficulty] {
        &self.difficulties
    }

    /// Preserve earned beat points and bonuses; only future beats use the change.
    pub fn set_difficulty(&mut self, difficulty: Difficulty) {
        self.set_player_difficulties(&vec![difficulty; self.num_players]);
    }

    /// Like [`Self::set_difficulty`] with an own difficulty for every player.
    pub fn set_player_difficulties(&mut self, difficulties: &[Difficulty]) {
        for (player, &difficulty) in difficulties.iter().enumerate().take(self.num_players) {
            self.difficulties[player] = difficulty;
            self.scoring[player].set_difficulty(difficulty);
        }
    }

    /// Take over what the scoring has decided since the last call: note colors,
    /// feedback and finished lines. Old results are not looked at again, so the
    /// cost does not grow with the song.
    pub fn update(&mut self, model: &SongModel) -> Vec<FinishedLine> {
        let mut finished = Vec::new();
        for player in 0..self.num_players {
            let scoring = &self.scoring[player];
            for index in self.taken[player]..scoring.decided_notes() {
                let Some(decided) = scoring.decided_note(index) else {
                    break;
                };
                let Some(note) = model.notes.get(decided.index) else {
                    continue;
                };
                if decided.scored {
                    self.note_hits[player][decided.index] = Some(decided.hit);
                    let sung = crate::feedback::Sung {
                        note: decided.index,
                        pitch: note.pitch,
                        hit: decided.hit,
                        coverage: decided.coverage,
                        golden: note.golden,
                        long: note.end_ms - note.start_ms >= crate::show::LONG_NOTE_MS,
                    };
                    self.feedback.observe(player, sung);
                }
                let result = scoring.line_progress(decided.line);
                let Some(result) = result.filter(|line| line.finished) else {
                    continue;
                };
                // Free notes may still follow the last scored one.
                let known = |f: &FinishedLine| f.player == player && f.line == decided.line;
                if self.line_taken[player] > decided.line || finished.iter().any(known) {
                    continue;
                }
                self.line_taken[player] = decided.line + 1;
                self.feedback
                    .observe_line(player, decided.line, note.pitch, result);
                finished.push(FinishedLine {
                    player,
                    line: decided.line,
                    result,
                });
            }
            self.taken[player] = scoring.decided_notes();
        }
        finished
    }

    pub fn note_hits(&self) -> &[Vec<Option<bool>>] {
        &self.note_hits
    }

    /// Line whose beats are being decided for this player.
    pub fn scoring_line(&self, player: usize) -> Option<usize> {
        self.scoring.get(player)?.current_line()
    }

    pub fn line_progress(&self, player: usize, line: usize) -> Option<LineProgress> {
        self.scoring.get(player)?.line_progress(line)
    }

    /// The best score that each player can still reach.
    pub fn attainable_scores(&self) -> Vec<i64> {
        let scoring = self.scoring.iter();
        scoring.map(ScoringEngine::attainable_score).collect()
    }
}

/// A line that has just been decided for one player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishedLine {
    pub player: usize,
    pub line: usize,
    pub result: LineProgress,
}

/// What the skip key does at this moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Skip {
    /// Jump over the rest of an intro or break to this song position.
    To(f64),
    /// Every note is decided: go to the results.
    Finish,
}

impl GameplayEngine {
    /// Offer to skip only where nothing is left to sing for a while and the
    /// delayed microphone has decided everything before it.
    pub fn skip(&self, model: &SongModel, clock_ms: f64) -> Option<Skip> {
        const WORTHWHILE_MS: f64 = 7_000.0;
        const RUN_UP_MS: f64 = 4_000.0;
        const SETTLE_MS: f64 = 300.0;
        if self.all_decided() {
            return Some(Skip::Finish);
        }
        let mut sung_until = f64::NEG_INFINITY;
        let mut next = f64::INFINITY;
        for note in &model.notes {
            if note.start_ms <= clock_ms {
                sung_until = sung_until.max(note.end_ms);
            } else {
                next = next.min(note.start_ms);
            }
        }
        (next.is_finite()
            && next - clock_ms >= WORTHWHILE_MS
            && clock_ms >= sung_until + self.mic_delay_ms + SETTLE_MS)
            .then_some(Skip::To(next - RUN_UP_MS))
    }

    /// True once the last note of every player has been scored.
    pub fn all_decided(&self) -> bool {
        !self.scoring.is_empty() && self.scoring.iter().all(ScoringEngine::finished)
    }
}

/// The part of the audio that belongs to the song: `#START` and `#END`, unless
/// they would cut off notes. The first note keeps its count-in and the last one
/// the time its delayed microphone input needs.
pub fn playback_range(song: &rsing_format::Song, mic_delay_ms: f64) -> (f64, Option<f64>) {
    const RUN_UP_MS: f64 = 3_000.0;
    let notes = sheet::note_timings(song);
    let first = notes
        .iter()
        .map(|n| n.start_ms)
        .fold(f64::INFINITY, f64::min);
    let last = notes.iter().map(|n| n.end_ms).fold(0.0, f64::max);
    let start = song.metadata.start_sec.unwrap_or(0.0) * 1000.0;
    let start = start.min(first - RUN_UP_MS).max(0.0);
    let end = song
        .metadata
        .end_ms
        .map(|end| end as f64)
        .filter(|end| *end >= last && *end > start)
        .map(|end| end.max(last + mic_delay_ms + 300.0));
    (if start.is_finite() { start } else { 0.0 }, end)
}

fn compute_end_ms(song: &rsing_format::Song) -> f64 {
    let notes = song.all_notes();
    let Some(last) = notes.last() else {
        return 0.0;
    };
    let bpm = song.metadata.bpm;
    let gap = song.metadata.gap_ms as f64;
    notes
        .iter()
        .map(|n| beat_to_ms(n.end_beat(), bpm, gap))
        .fold(0.0f64, f64::max)
        .max(beat_to_ms(last.end_beat(), bpm, gap))
}

pub use crate::singing::{draw_gameplay, hud_controls, GameplayView};
