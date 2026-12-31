//! Gameplay integration: mic -> pitch -> beat scoring, driven by the audio clock.

use std::sync::Arc;

use rsing_audio::{SongClock, SongTimeline};
use rsing_format::{beat_to_ms, Part, Song};
use rsing_pitch::{
    echo::{Echo, Reference},
    Hybrid,
};
use rsing_platform::mic::{Block, FakeMic, MicState, RemotePitch};
use rsing_scoring::{
    rounded_score, Difficulty, LineProgress, PitchSample, PlayerResult, ScoringEngine,
};

use crate::voices::{voice_index, SongVoice};

/// Compensate microphone pipeline latency before evaluating beat midpoints.
pub const MIC_DELAY_MS: f64 = 200.0;

/// So long the scoring waits for a pitch that carries its own time and comes through a
/// network. The slowest one of a phone in Wi-Fi was 107 ms behind its delay.
pub const LATE_PITCH_MS: f64 = 150.0;
/// Clocks may be this much apart. A pitch from further ahead is a mistake.
const EARLY_PITCH_MS: f64 = 100.0;

/// Pitches from before the cut that arrived after pressing Pause.
struct PendingInput {
    cut_ms: f64,
    start_ms: f64,
    captured_ms: f64,
    timeline: SongTimeline,
    delays: Vec<f64>,
    stamped: Vec<bool>,
    pitches: Vec<Vec<PitchSample>>,
}

pub struct GameplayEngine {
    pub num_players: usize,
    pub sample_rate: u32,
    pub block_size: usize,
    pub clock: Arc<SongClock>,
    /// How late the microphone of every player is.
    mic_delays_ms: Vec<f64>,
    /// Whose pitches come through a network and carry their own time.
    stamped: Vec<bool>,
    timeline: SongTimeline,
    /// Earliest song time that may count after a rewind, including late arrivals.
    resume_at_ms: f64,
    pending: Option<PendingInput>,
    block_duration_ms: f64,
    /// What the microphone of every player does right now.
    pub mics: Vec<MicState>,
    /// Players whose microphone failed at any time during the song. Their
    /// result does not count in highscores and statistics.
    pub uncounted: Vec<bool>,
    mic_gate_db: f64,
    levels: Vec<f32>,
    detectors: Vec<Hybrid>,
    reference: Reference,
    epoch: Option<u32>,
    echoes: Vec<Echo>,
    automatic: Vec<Option<f64>>,
    delay_changed: bool,
    cleaned: Vec<f32>,
    /// One per player, on the notes of their own voice.
    scoring: Vec<ScoringEngine>,
    /// Which voice of the song every player sings.
    voice_of: Vec<usize>,
    duet: bool,
    /// One per player; every singer may have an own tolerance.
    difficulties: Vec<Difficulty>,
    pub samples: Vec<Vec<PitchSample>>,
    /// The samples as the points see them, for the picture: see [`ScoringEngine::judged`].
    pub judged: Vec<Vec<PitchSample>>,
    /// Per player and flattened note of their own voice: hit, missed or not
    /// decided yet.
    note_hits: Vec<Vec<Option<bool>>>,
    /// Decided notes per player that `update` has taken over.
    taken: Vec<usize>,
    /// Finished lines per player that `update` has reported.
    line_taken: Vec<usize>,
    pub feedback: crate::feedback::PerformanceFeedback,
    /// Rules of this round that are not the usual ones.
    line_bonus: bool,
    together: bool,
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
    /// Everybody sings the same solo song.
    pub fn new(
        song: &Song,
        num_players: usize,
        sample_rate: u32,
        block_size: usize,
        clock: Arc<SongClock>,
        difficulty: Difficulty,
    ) -> Self {
        let voice_of = vec![0; num_players];
        Self::build(
            song,
            &[song],
            voice_of,
            sample_rate,
            block_size,
            clock,
            difficulty,
        )
    }

    /// Every player sings the voice of their part; `voices` are those of the
    /// `whole` song. In a solo song all parts are the same voice.
    pub fn with_voices(
        whole: &Song,
        voices: &[SongVoice],
        parts: &[Part],
        sample_rate: u32,
        block_size: usize,
        clock: Arc<SongClock>,
        difficulty: Difficulty,
    ) -> Self {
        let voice = |part: &Part| voice_index(*part, voices);
        let songs: Vec<_> = voices.iter().map(|voice| &voice.song).collect();
        Self::build(
            whole,
            &songs,
            parts.iter().map(voice).collect(),
            sample_rate,
            block_size,
            clock,
            difficulty,
        )
    }

    fn build(
        whole: &Song,
        voices: &[&Song],
        voice_of: Vec<usize>,
        sample_rate: u32,
        block_size: usize,
        clock: Arc<SongClock>,
        difficulty: Difficulty,
    ) -> Self {
        let num_players = voice_of.len();
        let detectors = (0..num_players).map(|_| Hybrid::new(sample_rate)).collect();
        let block_duration_ms = block_size as f64 / sample_rate as f64 * 1000.0;
        let scorer = |song: &&Song| {
            let mut scoring = ScoringEngine::new(song, difficulty);
            scoring.set_capture_interval(block_duration_ms);
            scoring
        };
        let scorers: Vec<_> = voices.iter().map(scorer).collect();
        let notes = |song: &Song| song.lines.iter().map(|l| l.notes.len()).sum();
        Self {
            num_players,
            sample_rate,
            block_size,
            clock,
            mic_delays_ms: vec![MIC_DELAY_MS; num_players],
            stamped: vec![false; num_players],
            timeline: SongTimeline::default(),
            resume_at_ms: f64::NEG_INFINITY,
            pending: None,
            block_duration_ms,
            mics: vec![MicState::Works; num_players],
            uncounted: vec![false; num_players],
            mic_gate_db: 20.0 * rsing_pitch::DEFAULT_SILENCE.log10(),
            levels: vec![0.0; num_players],
            detectors,
            reference: Reference::default(),
            epoch: None,
            echoes: (0..num_players)
                .map(|i| Echo::staggered(i, num_players))
                .collect(),
            automatic: vec![None; num_players],
            delay_changed: false,
            cleaned: Vec::with_capacity(block_size),
            scoring: voice_of.iter().map(|&v| scorers[v].clone()).collect(),
            difficulties: vec![difficulty; num_players],
            samples: vec![Vec::new(); num_players],
            judged: vec![Vec::new(); num_players],
            note_hits: voice_of
                .iter()
                .map(|&v| vec![None; notes(voices[v])])
                .collect(),
            taken: vec![0; num_players],
            line_taken: vec![0; num_players],
            feedback: crate::feedback::PerformanceFeedback::default(),
            line_bonus: true,
            together: false,
            finished: false,
            song_end_ms: compute_end_ms(whole),
            duet: whole.is_duet(),
            voice_of,
        }
    }

    /// Per player the index of their voice.
    pub fn voice_of(&self) -> &[usize] {
        &self.voice_of
    }

    /// The part that a player sings, or `None` in a solo song.
    pub fn part(&self, player: usize) -> Option<Part> {
        let voice = *self.voice_of.get(player).filter(|_| self.duet)?;
        Part::ALL.get(voice).copied()
    }

    /// Whether everybody sings the same voice. Only then can singers be
    /// compared: the parts of a duet are different tasks.
    pub fn one_voice(&self) -> bool {
        self.voice_of.windows(2).all(|pair| pair[0] == pair[1])
    }

    /// The voices that somebody sings.
    pub fn sung<'a>(&'a self, voices: &'a [SongVoice]) -> impl Iterator<Item = &'a SongVoice> {
        let voices = voices.iter().enumerate();
        voices
            .filter(|(index, _)| self.voice_of.contains(index))
            .map(|(_, voice)| voice)
    }

    /// How late a sung note arrives through the microphone of every player.
    pub fn set_mic_delays(&mut self, delays_ms: &[f64]) {
        for (own, delay_ms) in self.mic_delays_ms.iter_mut().zip(delays_ms) {
            *own = *delay_ms;
        }
    }

    pub fn reference(&mut self, packet: &rsing_audio::PlaybackReference) {
        if self.epoch != Some(packet.epoch) {
            self.reset_reference();
            self.epoch = Some(packet.epoch);
        }
        self.reference.push(packet.first, &packet.frames);
    }

    fn reset_reference(&mut self) {
        self.reference.clear();
        self.epoch = None;
        for player in 0..self.num_players {
            self.reset_input(player);
        }
    }

    pub fn reset_input(&mut self, player: usize) {
        self.echoes[player].reset();
        self.delay_changed |= self.automatic[player].take().is_some();
    }

    /// Keep a new calibration from moving the scoring clock backwards.
    /// Phone timestamps already account for network transit.
    pub fn automatic_delay(&mut self, player: usize, measurement: Option<f64>) {
        let saved = self.saved_delay_of(player);
        let old = self.mic_delay_of(player);
        let measured = measurement.filter(|x| (0.0..=500.0).contains(x));
        let target = measured.unwrap_or(saved);
        let step = if self.stamped[player] {
            2.
        } else {
            self.block_duration_ms * 0.2
        };
        let next = old + (target - old).clamp(-step, step);
        self.automatic[player] =
            (measured.is_some() || (next - saved).abs() > 0.01).then_some(next);
        self.delay_changed |= self.mic_delay_of(player) != old;
    }

    pub fn take_delay_changed(&mut self) -> bool {
        std::mem::take(&mut self.delay_changed)
    }

    pub fn mic_delay_of(&self, player: usize) -> f64 {
        self.automatic
            .get(player)
            .copied()
            .flatten()
            .unwrap_or_else(|| self.saved_delay_of(player))
    }

    pub fn saved_delay_of(&self, player: usize) -> f64 {
        self.mic_delays_ms.get(player).copied().unwrap_or(0.0)
    }

    /// Players whose pitches come by [`Self::process_stamped`] instead of
    /// [`Self::process_block`].
    pub fn set_stamped(&mut self, stamped: &[bool]) {
        for (own, stamped) in self.stamped.iter_mut().zip(stamped) {
            *own = *stamped;
        }
        for player in 0..self.num_players {
            let behind_ms = self.behind_ms(player);
            self.scoring[player].set_behind_ms(behind_ms);
        }
    }

    /// The song plays, and the clock of the stamps stands at `now_ms`. Call this in
    /// every frame before [`Self::process_stamped`].
    pub fn follow_clock(&mut self, now_ms: f64) {
        self.timeline.look(now_ms, self.clock.position_ms());
    }

    /// The song pauses or jumps: what was recorded until it goes on does not count.
    pub fn interrupt(&mut self) {
        self.timeline.restart();
        self.reset_reference();
    }

    /// Keep the interrupted take's calibration even if the player changes
    /// the microphone delay in the pause menu.
    pub fn pause_at(&mut self, cut_ms: f64, captured_ms: f64) {
        self.pending = Some(PendingInput {
            cut_ms,
            start_ms: self.resume_at_ms,
            captured_ms,
            timeline: self.timeline.clone(),
            delays: (0..self.num_players)
                .map(|i| self.mic_delay_of(i))
                .collect(),
            stamped: self.stamped.clone(),
            pitches: vec![Vec::new(); self.num_players],
        });
    }

    /// Account for microphone latency without moving the song clock or score.
    /// Only samples recorded strictly before the cut belong to the old take.
    pub fn pending_input(
        &mut self,
        now_ms: f64,
        local: &[Vec<Block>],
        remote: &[Vec<RemotePitch>],
    ) {
        let Some(mut pending) = self.pending.take() else {
            return;
        };
        let elapsed = now_ms - pending.captured_ms;
        let before = pending.start_ms..pending.cut_ms;
        for (i, pitches) in pending.pitches.iter_mut().enumerate() {
            let delay = pending.delays[i];
            if pending.stamped[i] {
                for p in remote.get(i).into_iter().flatten() {
                    let Some(recorded) = pending.timeline.song_ms(p.recorded_ms) else {
                        continue;
                    };
                    let time_ms = recorded - delay;
                    if before.contains(&time_ms)
                        && (-EARLY_PITCH_MS..=LATE_PITCH_MS).contains(&(now_ms - p.recorded_ms))
                    {
                        pitches.push(PitchSample {
                            time_ms,
                            pitch: p.pitch.filter(|_| p.level_db >= self.mic_gate_db),
                        });
                    }
                }
            } else {
                for block in local.get(i).into_iter().flatten() {
                    let end_ms = pending.cut_ms + elapsed - block.age_ms;
                    let time_ms = end_ms - delay;
                    if before.contains(&time_ms) && !block.sound.is_empty() {
                        let pitch = self.detect(i, &block.sound, end_ms);
                        pitches.push(PitchSample { time_ms, pitch });
                    }
                }
            }
        }
        self.pending = Some(pending);
    }

    /// Resolve outstanding input once, at the entry. No sung sample from
    /// the replay can fill a hole on the other side of the pause.
    fn finish_pause(&mut self) {
        if self.pending.is_none() || self.clock.position_ms() < self.resume_at_ms {
            return;
        }
        let pending = self.pending.take().unwrap();
        for (player, samples) in pending.pitches.into_iter().enumerate() {
            for sample in samples {
                self.store_sample(player, sample);
            }
            self.scoring[player].finish_before(pending.cut_ms);
        }
    }

    /// Keep listening during the lead-in. Only the scorer waits, so the first
    /// block at the entry uses the same detector, echo reference and phone clock.
    pub fn resume_at(&mut self, song_ms: f64) {
        self.resume_at_ms = song_ms;
    }

    fn can_score(&self, heard_ms: f64) -> bool {
        // A stamped phone pitch can be slightly ahead of the song clock.
        heard_ms >= self.resume_at_ms && self.clock.position_ms() >= self.resume_at_ms
    }

    /// How long before the time of a sample the middle of its sound was: a phone stamps
    /// that, and a block has the time of its end.
    pub fn behind_ms(&self, player: usize) -> f64 {
        if self.stamped[player] {
            0.0
        } else {
            self.block_duration_ms / 2.0
        }
    }

    /// How long the scoring waits for a pitch of this player beyond the delay.
    fn patience_of(&self, player: usize) -> f64 {
        if self.stamped[player] {
            LATE_PITCH_MS
        } else {
            0.0
        }
    }

    /// The delay of the slowest microphone, with the time that the scoring waits for
    /// late pitches: everybody has been heard by then.
    pub fn mic_delay_ms(&self) -> f64 {
        let waits = |player| self.mic_delay_of(player) + self.patience_of(player);
        (0..self.num_players).map(waits).fold(0.0, f64::max)
    }

    /// Input below this level is silence.
    pub fn set_mic_gate(&mut self, gate_db: f64) {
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
            // For a phone the song waits, see `App::pause_for_phones`.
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

    /// The sound that every player's microphone has delivered since the last frame. None
    /// means no fresh capture, not silence. A real block without a voice is heard as such.
    pub fn process_sound(&mut self, sound: &[Vec<Block>]) {
        if self.finished {
            return;
        }
        self.finish_pause();
        for i in 0..self.num_players {
            let blocks = sound.get(i).filter(|_| !self.stamped[i]);
            let blocks = blocks.map(Vec::as_slice).unwrap_or_default();
            for Block { sound, age_ms } in blocks.iter().filter(|block| !block.sound.is_empty()) {
                let end_ms = self.clock.position_ms() - age_ms;
                let pitch = self.detect(i, sound, end_ms);
                let level = rsing_pitch::level_db(&self.cleaned);
                self.automatic_delay(i, self.echoes[i].delay_ms());
                self.hear(i, crate::mic_test::level_fraction(level, self.mic_gate_db));
                let time_ms = end_ms - self.mic_delay_of(i);
                self.take_sample(i, time_ms, pitch);
            }
            if blocks.iter().all(|block| block.sound.is_empty()) {
                let waits_ms = self.mic_delay_of(i) + self.patience_of(i);
                let heard_ms = self.clock.position_ms() - waits_ms;
                if self.can_score(heard_ms) {
                    self.scoring[i].advance_without_input(heard_ms);
                }
            }
        }
    }

    fn detect(&mut self, player: usize, sound: &[f32], end_ms: f64) -> Option<f64> {
        self.cleaned.clear();
        self.cleaned.extend_from_slice(sound);
        self.echoes[player].process(
            &self.reference,
            self.sample_rate,
            end_ms,
            sound.len(),
            &mut self.cleaned,
        );
        self.detectors[player].pitch_beside(&self.cleaned, self.echoes[player].rest())
    }

    /// One block per player that ended just now, or an empty one.
    pub fn process_block(&mut self, blocks: &[Vec<f32>]) {
        let fresh = |sound: &Vec<f32>| {
            vec![Block {
                sound: sound.clone(),
                age_ms: 0.0,
            }]
        };
        self.process_sound(&blocks.iter().map(fresh).collect::<Vec<_>>());
    }

    /// Pitches of a player with [`Self::set_stamped`], in the order of their recording.
    /// Each counts where it was sung, no matter how long it was on its way. One that comes
    /// later than [`LATE_PITCH_MS`] is lost: its beat is decided, so it is not shown either.
    pub fn process_stamped(&mut self, player: usize, pitches: &[RemotePitch]) {
        if player >= self.num_players || !self.stamped[player] {
            return;
        }
        if let Some(newest) = pitches.last() {
            self.hear(
                player,
                crate::mic_test::level_fraction(newest.level_db, self.mic_gate_db),
            );
        }
        let delay_ms = self.mic_delay_of(player);
        let heard_ms = self.clock.position_ms() - delay_ms;
        for stamped in pitches {
            let Some(song_ms) = self.timeline.song_ms(stamped.recorded_ms) else {
                continue;
            };
            let time_ms = song_ms - delay_ms;
            if (heard_ms - LATE_PITCH_MS..=heard_ms + EARLY_PITCH_MS).contains(&time_ms) {
                let loud = stamped.level_db >= self.mic_gate_db;
                self.take_sample(player, time_ms, stamped.pitch.filter(|_| loud));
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
        let time_ms = self.clock.position_ms() - self.mic_delay_of(player);
        self.take_sample(player, time_ms, pitch);
    }

    fn take_sample(&mut self, player: usize, time_ms: f64, pitch: Option<f64>) {
        if self.finished || player >= self.num_players || !self.can_score(time_ms) {
            return;
        }
        self.finish_pause();
        self.store_sample(
            player,
            PitchSample {
                time_ms,
                pitch: pitch.filter(|p| p.is_finite()),
            },
        );
    }

    fn store_sample(&mut self, player: usize, sample: PitchSample) {
        if self.samples[player]
            .last()
            .is_some_and(|s| s.time_ms >= sample.time_ms)
        {
            return;
        }
        self.scoring[player].process_sample(sample);
        self.samples[player].push(sample);
        let (scoring, judged) = (&self.scoring[player], &mut self.judged[player]);
        judged.push(scoring.judged(sample));
        if sample.pitch.is_some() {
            // The right tone may close a gap before it.
            const REACH_MS: f64 = 250.0;
            let gap = judged.iter_mut().rev().skip(1);
            let lower = self.resume_at_ms;
            for before in
                gap.take_while(|s| s.time_ms >= lower && s.time_ms > sample.time_ms - REACH_MS)
            {
                if before.pitch.is_none() {
                    *before = scoring.judged(*before);
                }
            }
        }
    }

    /// The song is over: decide what still waited for the end of a gap in the voice.
    pub fn settle(&mut self) {
        self.scoring.iter_mut().for_each(ScoringEngine::settle);
    }

    /// Synthetic clock driver; the application reads the real output clock.
    pub fn advance(&mut self, delta_ms: f64) {
        self.clock.advance_ms(delta_ms);
        if self.clock.position_ms() >= self.song_end_ms + self.mic_delay_ms() {
            self.finished = true;
        }
    }

    /// Without the bonus for lines the notes alone make the 10,000 points. Call
    /// this before the first sample.
    pub fn set_line_bonus(&mut self, on: bool) {
        self.line_bonus = on;
        for scoring in &mut self.scoring {
            scoring.set_line_bonus(on);
        }
    }

    /// Let all singers share the average of their scores.
    pub fn set_together(&mut self, together: bool) {
        self.together = together;
    }

    /// Whether everybody shares one score.
    pub fn together(&self) -> bool {
        self.together && self.num_players > 1
    }

    /// Whether the scores can be compared with those of other rounds. Only then
    /// they may become records.
    pub fn ranked(&self) -> bool {
        self.line_bonus && !self.together()
    }

    /// The average over the singers whose microphones worked, or over all if
    /// none did.
    fn average(&self, points: impl Fn(usize) -> f64) -> f64 {
        let none = self.uncounted.iter().all(|uncounted| *uncounted);
        let counted = (0..self.num_players).filter(|&p| none || !self.uncounted[p]);
        let (sum, count) = counted.fold((0.0, 0), |(sum, count), p| (sum + points(p), count + 1));
        sum / f64::from(count.max(1))
    }

    /// One result per player, on the notes of their own voice in `voices`.
    /// Whoever sings together gets the shared points and keeps the own notes.
    pub fn results<'a>(&self, voices: &'a [SongVoice]) -> Vec<PlayerResult<'a>> {
        let mut results: Vec<_> = self
            .scoring
            .iter()
            .zip(&self.voice_of)
            .map(|(scoring, &voice)| scoring.results(&voices[voice].song))
            .collect();
        if self.together() {
            let notes = self.average(|p| results[p].note_points);
            let golden = self.average(|p| results[p].golden_points);
            let bonus = self.average(|p| results[p].line_bonus);
            for result in &mut results {
                (result.note_points, result.golden_points) = (notes, golden);
                result.line_bonus = bonus;
                result.score = rounded_score(notes + bonus);
            }
        }
        results
    }

    pub fn live_scores(&self) -> Vec<i64> {
        if self.together() {
            let shared = rounded_score(self.average(|p| self.scoring[p].points()));
            return vec![shared; self.num_players];
        }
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
    pub fn update(&mut self, voices: &[SongVoice]) -> Vec<FinishedLine> {
        let mut finished = Vec::new();
        for player in 0..self.num_players {
            let model = &voices[self.voice_of[player]].model;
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

    /// Line of their own voice whose beats are being decided for this player.
    pub fn scoring_line(&self, player: usize) -> Option<usize> {
        self.scoring.get(player)?.current_line()
    }

    pub fn line_progress(&self, player: usize, line: usize) -> Option<LineProgress> {
        self.scoring.get(player)?.line_progress(line)
    }

    /// The best score that each player can still reach.
    pub fn attainable_scores(&self) -> Vec<i64> {
        if self.together() {
            let shared = self.average(|p| self.scoring[p].attainable_score() as f64);
            return vec![rounded_score(shared); self.num_players];
        }
        let scoring = self.scoring.iter();
        scoring.map(ScoringEngine::attainable_score).collect()
    }
}

/// A line that has just been decided for one player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishedLine {
    pub player: usize,
    /// Counted in the voice of the player.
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

/// A break is skipped if at least this much of it is left ...
pub(crate) const WORTHWHILE_MS: f64 = 7_000.0;
/// ... and the song goes on this long before the next note.
pub(crate) const RUN_UP_MS: f64 = 4_000.0;
/// What is sung last has been scored this long after its microphone delay.
pub(crate) const SETTLE_MS: f64 = 300.0;

impl GameplayEngine {
    /// Offer to skip only where nothing is left to sing for a while and the
    /// delayed microphone has decided everything before it. A voice that nobody
    /// sings does not count: whoever sings alone may skip the partner's solo.
    pub fn skip(&self, voices: &[SongVoice], clock_ms: f64) -> Option<Skip> {
        if self.all_decided() {
            return Some(Skip::Finish);
        }
        let (sung_until, next) = self.around(voices, clock_ms);
        (next.is_finite()
            && next - clock_ms >= WORTHWHILE_MS
            && clock_ms >= sung_until + self.mic_delay_ms() + SETTLE_MS)
            .then_some(Skip::To(next - RUN_UP_MS))
    }

    /// Until when the notes last that have begun, and when the next one begins. Only
    /// voices count that somebody sings. Infinite if there is none.
    pub(crate) fn around(&self, voices: &[SongVoice], clock_ms: f64) -> (f64, f64) {
        let mut sung_until = f64::NEG_INFINITY;
        let mut next = f64::INFINITY;
        for note in self.sung(voices).flat_map(|voice| &voice.model.notes) {
            if note.start_ms <= clock_ms {
                sung_until = sung_until.max(note.end_ms);
            } else {
                next = next.min(note.start_ms);
            }
        }
        (sung_until, next)
    }

    /// True once the last note of every player has been scored.
    pub fn all_decided(&self) -> bool {
        !self.scoring.is_empty() && self.scoring.iter().all(ScoringEngine::finished)
    }
}

/// Start and end of every note of the whole song in milliseconds, also of a
/// voice that nobody sings.
pub fn note_spans(song: &Song) -> impl Iterator<Item = (f64, f64)> + '_ {
    let notes = song.all_notes().into_iter();
    notes.map(move |note| span(song, note))
}

/// Start and end of one note of this song in milliseconds.
pub(crate) fn span(song: &Song, note: &rsing_format::Note) -> (f64, f64) {
    let ms = |beat| beat_to_ms(beat, song.metadata.bpm, song.metadata.gap_ms as f64);
    (ms(note.start_beat), ms(note.end_beat()))
}

/// When the last note of the whole song ends; zero without notes.
pub fn last_note_ms(song: &Song) -> f64 {
    note_spans(song).map(|(_, end)| end).fold(0.0, f64::max)
}

/// The part of the audio that belongs to the whole song: `#START` and `#END`,
/// unless they would cut off notes. The first note keeps its count-in and the
/// last one the time its delayed microphone input needs.
pub fn playback_range(song: &Song, mic_delay_ms: f64) -> (f64, Option<f64>) {
    const RUN_UP_MS: f64 = 3_000.0;
    let first = note_spans(song)
        .map(|(start, _)| start)
        .fold(f64::INFINITY, f64::min);
    let last = last_note_ms(song);
    let start = song.metadata.start_sec.unwrap_or(0.0) * 1000.0;
    let start = start.min(first - RUN_UP_MS).max(0.0);
    let end = song
        .metadata
        .end_ms
        .map(|end| end as f64)
        .filter(|end| *end >= last && *end > start)
        .map(|end| end.max(last + mic_delay_ms + SETTLE_MS));
    (if start.is_finite() { start } else { 0.0 }, end)
}

fn compute_end_ms(song: &Song) -> f64 {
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
