//! Presentation state of the singing screen: what moves smoothly between two
//! decided results. It reads the engine and never influences points or time.

use crate::feedback::LineGrade;
use crate::gameplay::{FinishedLine, GameplayEngine};
use crate::sheet::{fold_to_target, nearest_pitch};
use crate::song_model::SongModel;
use crate::stage_extras::{Extras, StageOptions};
use crate::voices::SongVoice;
use rsing_library::{SingScreen, StageView};
use rsing_platform::mic::MAX_PLAYERS;
use rsing_scoring::PitchSample;

/// Silence longer than this lets go of the voice marker.
const SILENCE_MS: f64 = 200.0;
/// Beside the note for this long: show the way back.
const GUIDE_AFTER_MS: f64 = 150.0;
/// Notes from this length on build up while they are held.
pub const LONG_NOTE_MS: f64 = 1_000.0;
/// Shortest streak worth a number.
pub const STREAK_SHOWN: usize = 5;
/// Buttons rest after this time without any input.
const CONTROLS_REST_MS: f64 = 4_000.0;

/// The voice of one singer at the playhead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Voice {
    /// Smoothed height in semitones, folded into the octave of the notes.
    pub pitch: Option<f64>,
    /// Note that is being hit.
    pub note: Option<usize>,
    /// +1: the note is higher than the voice, -1: lower, 0: no help needed.
    pub guide: i8,
    /// The note whose bar shows the voice. It stays for a moment when a single
    /// block of the microphone misses, so that the bar does not flicker.
    pub shown: Option<usize>,
    /// How brightly the bar of that note is lit, 0 to 1.
    pub shine: f32,
    /// The same for the core that says "right in the middle", within a quarter
    /// of a semitone. It follows the average, not every wobble.
    pub core: f32,
    /// Grows from 0 to 1 while a long note is held.
    pub warmth: f32,
    /// Loudness, 0 to 1, for the ring around the marker.
    pub level: f32,
    /// How long the current note has been hit without a break.
    pub held_ms: f64,
    pub vibrato: bool,
    /// How far the picture of the voice is behind the song: the delay of the microphone
    /// and the length of its blocks.
    lag_ms: f64,
    /// Average distance to the note in semitones.
    lean: f32,
    lost_ms: f64,
    beside_ms: f64,
    silent_ms: f64,
    seen: usize,
    praised: Option<usize>,
}

/// The streak number beside the voice marker.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StreakView {
    pub count: usize,
    pub scale: f32,
    /// The number that just ended and the time since then.
    pub lost: Option<(usize, f64)>,
}

/// Progress of the line that is being decided.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LineMeter {
    pub line: Option<usize>,
    pub earned: f32,
    pub open: f32,
    /// Time since the full line bonus was safe.
    pub full_ms: Option<f64>,
}

/// Best stored score of this song at this difficulty.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SongRecord {
    pub score: i64,
    pub holder: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crown {
    pub player: usize,
    pub from: Option<usize>,
    pub age_ms: f64,
}

/// One singer's part of the show.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Singer {
    pub voice: Voice,
    pub streak: StreakView,
    pub meter: LineMeter,
    pub stars: usize,
    /// Time since the newest star was reached.
    pub star_ms: Option<f64>,
    /// Form of the last lines, 0 to 1.
    pub heat: f32,
    heat_target: f32,
    lines: usize,
    /// Time since the record was beaten.
    pub record_ms: Option<f64>,
    pub extras: Extras,
}

/// What is missing on the singing screen, for singing by heart.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Hidden {
    pub notes: bool,
    pub scores: bool,
    pub lyrics: bool,
    pub time: bool,
}

impl Hidden {
    /// More and more goes: notes, scores, lyrics, time. Then all of it is back.
    pub fn next(self) -> Self {
        match (self.notes, self.scores, self.lyrics, self.time) {
            (_, _, _, true) => Self::default(),
            (true, true, true, _) => Self { time: true, ..self },
            (true, true, ..) => Self {
                lyrics: true,
                ..self
            },
            (true, ..) => Self {
                scores: true,
                ..self
            },
            _ => Self {
                notes: true,
                ..self
            },
        }
    }

    fn parts(self) -> [bool; 4] {
        [self.notes, self.scores, self.lyrics, self.time]
    }
}

/// Something that [`Hidden`] can take away.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Notes,
    Scores,
    Lyrics,
    Time,
}

#[derive(Debug)]
pub struct Show {
    pub singers: [Singer; MAX_PLAYERS],
    /// One per voice, because the cache tells songs apart by their number of
    /// lines only.
    pub lyrics: [crate::lyrics::LyricsCache; 2],
    pub crown: Option<Crown>,
    /// What the rules of the round make of the scores, for the next frame. The
    /// crown follows it; records compare what was sung.
    pub points: Option<Vec<i64>>,
    /// Who has won by the rules of a contest, if anybody has alone, for the next frame. The
    /// crown stands for that after the last note.
    pub winner: Option<Option<usize>>,
    /// Per voice and line: sum and number of the coverages of its singers.
    lines: [Vec<(f32, u8)>; 2],
    /// The best score that each player can beat.
    records: [Option<SongRecord>; MAX_PLAYERS],
    record_age_ms: f64,
    view: StageView,
    views: [f32; StageView::ALL.len()],
    /// Share of the screen "Retro" in the picture.
    retro: f32,
    /// How far the picture runs ahead of the song.
    offset_ms: f64,
    /// Nothing has been seen yet, so nothing has to change slowly.
    fresh: bool,
    hidden: Hidden,
    /// How much of notes, scores, lyrics and time is there.
    shown: [f32; 4],
    /// Whose notes are under the ink.
    inked: Option<usize>,
    /// How much of the ink is there, per player.
    ink: [f32; MAX_PLAYERS],
    /// The running number of hits is drawn at all.
    pub streaks: bool,
    options: StageOptions,
    /// The voices are being kept; the players have to see that.
    pub recording: bool,
    /// Everybody has the same score, so nobody leads.
    together: bool,
    idle_ms: f64,
    controls: f32,
}

impl Default for Show {
    fn default() -> Self {
        let singer = Singer {
            heat: 0.5,
            heat_target: 0.5,
            ..Default::default()
        };
        Self {
            singers: [singer; MAX_PLAYERS],
            lyrics: Default::default(),
            crown: None,
            winner: None,
            points: None,
            lines: Default::default(),
            records: Default::default(),
            record_age_ms: 0.0,
            view: StageView::Full,
            views: [1.0, 0.0, 0.0],
            retro: 0.0,
            offset_ms: 0.0,
            fresh: true,
            hidden: Hidden::default(),
            shown: [1.0; 4],
            inked: None,
            ink: [0.0; MAX_PLAYERS],
            streaks: true,
            options: StageOptions::default(),
            recording: false,
            together: false,
            idle_ms: 0.0,
            controls: 1.0,
        }
    }
}

/// Move `value` towards `target`; `per_second` is the speed of the approach.
fn follow(value: &mut f32, target: f32, per_second: f64, dt_ms: f64) {
    *value += (target - *value) * (1.0 - (-per_second * dt_ms / 1000.0).exp()) as f32;
}

impl Show {
    pub fn new(view: StageView) -> Self {
        let mut show = Self {
            view,
            ..Default::default()
        };
        show.views = show.targets();
        show
    }

    /// The best scores to beat, one per player, once the statistics have
    /// answered. Every part of a duet and every level has a record of its own.
    pub fn set_records(&mut self, records: impl IntoIterator<Item = Option<SongRecord>>) {
        let mut records = records.into_iter();
        self.records = std::array::from_fn(|_| records.next()?.filter(|r| r.score > 0));
        self.record_age_ms = 0.0;
    }

    pub fn record(&self, player: usize) -> Option<&SongRecord> {
        self.records.get(player)?.as_ref()
    }

    /// The holder's name is news only for a moment.
    pub fn record_name_alpha(&self) -> f32 {
        const SHOWN_MS: f64 = 6_000.0;
        ((SHOWN_MS - self.record_age_ms) / 400.0).clamp(0.0, 1.0) as f32
    }

    pub fn set_view(&mut self, view: StageView) {
        self.view = view;
    }

    /// The selection is immediate even while the old view fades out.
    pub fn selected_view(&self) -> StageView {
        self.view
    }

    pub fn options(&self) -> &StageOptions {
        &self.options
    }

    pub fn set_options(&mut self, options: StageOptions) {
        self.options = options;
        if self.fresh {
            self.retro = self.retro_target();
        }
        for lyrics in &mut self.lyrics {
            lyrics.set_look(options.look);
        }
    }

    pub fn hidden(&self) -> Hidden {
        self.hidden
    }

    pub fn set_hidden(&mut self, hidden: Hidden) {
        self.hidden = hidden;
    }

    /// The same without a transition, for the first picture of a song.
    pub fn start_hidden(&mut self, hidden: Hidden) {
        self.hidden = hidden;
        self.shown = hidden.parts().map(|gone| f32::from(!gone));
    }

    /// Ink runs over the notes of this player, and leaves those of all others.
    pub fn set_inked(&mut self, player: Option<usize>) {
        self.inked = player;
    }

    /// The same without a transition, for the first picture of a song.
    pub fn start_inked(&mut self, player: Option<usize>) {
        self.inked = player;
        self.ink = std::array::from_fn(|i| f32::from(Some(i) == player));
    }

    /// Share of the ink over the notes of a player, while it lands or leaves.
    pub fn ink(&self, player: usize) -> f32 {
        self.ink.get(player).copied().unwrap_or(0.0)
    }

    /// Share of a part in the picture, while it goes or comes.
    pub fn shown(&self, part: Shown) -> f32 {
        self.shown[part as usize]
    }

    fn targets(&self) -> [f32; StageView::ALL.len()] {
        let mut targets = [0.0; StageView::ALL.len()];
        targets[self.view as usize] = 1.0;
        targets
    }

    /// Share of a view in the picture, during a change of several ones.
    pub fn view(&self, view: StageView) -> f32 {
        self.views[view as usize]
    }

    fn retro_target(&self) -> f32 {
        f32::from(self.options.screen == SingScreen::Retro)
    }

    /// Share of the screen "Retro", during a change to it or away from it.
    pub fn retro(&self) -> f32 {
        self.retro
    }

    /// Any key or mouse movement brings the buttons back.
    pub fn wake_controls(&mut self) {
        self.idle_ms = 0.0;
    }

    pub fn controls_alpha(&self) -> f32 {
        self.controls
    }

    /// Average coverage of a line of one voice over all singers who finished
    /// it.
    pub fn line_result(&self, voice: usize, line: usize) -> Option<f32> {
        let (sum, count) = *self.lines.get(voice)?.get(line)?;
        (count > 0).then(|| sum / count as f32)
    }

    /// Mean form of the group.
    pub fn stage_heat(&self, players: usize) -> f32 {
        let players = players.clamp(1, MAX_PLAYERS);
        self.singers[..players].iter().map(|s| s.heat).sum::<f32>() / players as f32
    }

    /// The scene is drawn for the time of the song plus this offset. The marker of a
    /// voice has to know it, or it would stand before or behind what was heard.
    pub fn set_picture_offset(&mut self, offset_ms: i64) {
        self.offset_ms = offset_ms as f64;
    }

    /// Follow the engine by one frame. `now_ms` is the time of the song, without the
    /// picture offset. Everybody is shown on the notes of their own voice.
    pub fn advance(
        &mut self,
        dt_ms: f64,
        now_ms: f64,
        engine: &mut GameplayEngine,
        voices: &[SongVoice],
        finished: &[FinishedLine],
    ) {
        let dt = if dt_ms.is_finite() {
            dt_ms.clamp(0.0, 100.0)
        } else {
            0.0
        };
        for (lines, voice) in self.lines.iter_mut().zip(voices) {
            lines.resize(voice.model.lines.len(), (0.0, 0));
        }
        for line in finished {
            self.line_finished(line, engine.voice_of()[line.player]);
        }
        let scores = engine.live_scores();
        self.together = engine.together();
        let players = engine.num_players.min(MAX_PLAYERS);
        for (player, singer) in self.singers.iter_mut().enumerate().take(players) {
            let model = &voices[engine.voice_of()[player]].model;
            let tolerance = engine.difficulties()[player].pitch_tolerance();
            let level = engine.levels().get(player).copied().unwrap_or(0.0);
            // After a pause the song goes back, but the newest sample is still
            // the one from before. Nobody is heard until new ones count.
            let delay_ms = engine.mic_delay_of(player);
            let heard_ms = engine.clock.position_ms() - delay_ms;
            let samples = &engine.judged[player][..];
            let old = samples.last().is_some_and(|s| s.time_ms > heard_ms + 1.0);
            let heard = Heard {
                samples: if old { &[] } else { samples },
                now_ms: now_ms - delay_ms,
                behind_ms: delay_ms + self.offset_ms,
                tolerance,
                level,
            };
            singer.voice.advance(dt, &heard, model);
            singer.extras.advance(dt, level);
            singer.streak.advance(dt, engine.feedback.streaks[player]);
            singer.meter.advance(dt, engine, player, model, now_ms);
            singer.advance_stars(dt, engine.feedback.displayed_scores[player]);
            follow(&mut singer.heat, singer.heat_target, 1.0 / 0.6, dt);
            if singer.voice.praise(model) {
                engine.feedback.observe_vibrato(player);
            }
            // Even a very low previous record needs a qualifying score.
            let beaten = scores[player] >= rsing_library::stats::MIN_SONG_SCORE
                && self.records[player]
                    .as_ref()
                    .is_some_and(|r| scores[player] > r.score && !engine.uncounted[player]);
            if let Some(age) = &mut singer.record_ms {
                *age += dt;
            } else if beaten {
                singer.record_ms = Some(0.0);
                let pitch = singer.voice.pitch.unwrap_or(0.0);
                engine.feedback.observe_record(player, pitch);
            }
        }
        let points = self.points.take().filter(|points| points.len() >= players);
        self.advance_crown(dt, points.as_deref().unwrap_or(&scores), engine);
        self.record_age_ms += dt;
        self.fresh = false;
        let step = (dt / 500.0) as f32;
        self.retro += (self.retro_target() - self.retro).clamp(-step, step);
        let targets = self.targets();
        for (view, target) in self.views.iter_mut().zip(targets) {
            let step = (dt / 250.0) as f32;
            *view += (target - *view).clamp(-step, step);
        }
        for (shown, gone) in self.shown.iter_mut().zip(self.hidden.parts()) {
            let step = (dt / 250.0) as f32;
            *shown += (f32::from(!gone) - *shown).clamp(-step, step);
        }
        for (player, ink) in self.ink.iter_mut().enumerate() {
            let step = (dt / 450.0) as f32;
            *ink += (f32::from(Some(player) == self.inked) - *ink).clamp(-step, step);
        }
        self.idle_ms += dt;
        let (goal, step) = if self.idle_ms < CONTROLS_REST_MS {
            (1.0, dt / 160.0)
        } else {
            (0.0, dt / 400.0)
        };
        let step = step as f32;
        self.controls += (goal - self.controls).clamp(-step, step);
    }

    /// Whether every one of these singers has finished a line.
    pub fn compared(&self, players: usize) -> bool {
        players > 1
            && !self.together
            && self.singers[..players.min(MAX_PLAYERS)]
                .iter()
                .all(|s| s.lines > 0)
    }

    fn line_finished(&mut self, line: &FinishedLine, voice: usize) {
        let singer = &mut self.singers[line.player];
        singer.lines += 1;
        singer.extras.line_finished(line.result.earned);
        // Good lines lift the stage quickly, weak ones only calm it down.
        let change = match LineGrade::from_coverage(line.result.earned) {
            LineGrade::Flawless | LineGrade::Perfect => 0.12,
            LineGrade::Great => 0.07,
            LineGrade::Good => 0.02,
            LineGrade::Almost => -0.05,
            LineGrade::Quiet => -0.10,
        };
        singer.heat_target = (singer.heat_target + change).clamp(0.0, 1.0);
        if let Some((sum, count)) = self.lines[voice].get_mut(line.line) {
            *sum += line.result.earned as f32;
            *count += 1;
        }
    }

    /// The crown moves only between lines that everybody has finished, and
    /// not back and forth in a close race. After the last note it stands for who
    /// has won, however close it was, unless a contest calls it a draw. The parts
    /// of a duet are no contest.
    fn advance_crown(&mut self, dt: f64, scores: &[i64], engine: &GameplayEngine) {
        const LEAD: i64 = 100;
        const KEEP_MS: f64 = 3_000.0;
        let winner = self.winner.take();
        if let Some(crown) = &mut self.crown {
            crown.age_ms += dt;
        }
        let players = engine.num_players.min(MAX_PLAYERS);
        let lines = self.singers[0].lines;
        let together = self.singers[..players].iter().all(|s| s.lines == lines);
        if players < 2 || lines == 0 || !together || !engine.one_voice() {
            return;
        }
        let over = engine.all_decided();
        if let Some(winner) = winner.filter(|_| over) {
            let from = self.crown.map(|crown| crown.player);
            if from != winner {
                self.crown = winner.map(|player| Crown {
                    player,
                    from,
                    age_ms: 0.0,
                });
            }
            return;
        }
        let Some(best) = (0..players).max_by_key(|&p| scores[p]) else {
            return;
        };
        let second = (0..players).filter(|&p| p != best).map(|p| scores[p]).max();
        let ahead = scores[best] - second.unwrap_or(0);
        if over && ahead == 0 {
            self.crown = None;
        }
        let clear = ahead >= if over { 1 } else { LEAD };
        let settled = self
            .crown
            .is_none_or(|c| c.player != best && (over || c.age_ms >= KEEP_MS));
        if clear && settled {
            self.crown = Some(Crown {
                player: best,
                from: self.crown.map(|c| c.player),
                age_ms: 0.0,
            });
        }
    }
}

struct Heard<'a> {
    samples: &'a [PitchSample],
    /// The moment whose voice arrives now.
    now_ms: f64,
    /// From that moment to the one that is drawn: the delay of the microphone and the
    /// picture offset.
    behind_ms: f64,
    tolerance: f64,
    level: f32,
}

impl Voice {
    /// The voice is known and drawn up to this moment of the song; the marker stands
    /// there. In the course of the song it never goes back. `drawn_ms` is the time that
    /// the picture shows.
    pub fn heard_ms(&self, drawn_ms: f64) -> f64 {
        drawn_ms - self.lag_ms
    }

    /// Stay behind the newest sample, whether it has a pitch or not. The blocks arrive
    /// one by one, but the picture shall not move in steps, so it keeps the distance that
    /// the latest of them needs.
    fn keep_distance(&mut self, dt: f64, heard: &Heard<'_>) {
        /// A block of a microphone lasts 46 ms.
        const BLOCK_MS: f64 = 50.0;
        /// After a longer gap there is nothing to smooth.
        const JUMP_MS: f64 = 300.0;
        let Some(newest) = heard.samples.last() else {
            self.lag_ms = self.lag_ms.max(heard.behind_ms);
            return;
        };
        let least = (heard.now_ms + heard.behind_ms - newest.time_ms).max(0.0);
        let spare = self.lag_ms - least;
        if (0.0..JUMP_MS).contains(&spare) {
            self.lag_ms -= (spare - BLOCK_MS).max(0.0) * (dt / 500.0).min(1.0);
        } else {
            self.lag_ms = least;
        }
    }

    fn advance(&mut self, dt: f64, heard: &Heard<'_>, model: &SongModel) {
        self.keep_distance(dt, heard);
        // Fast attack, slow release: the ring answers in the next frame.
        let speed = if heard.level > self.level { 50.0 } else { 6.7 };
        follow(&mut self.level, heard.level, speed, dt);
        let newest = heard
            .samples
            .last()
            .filter(|s| heard.now_ms - s.time_ms < SILENCE_MS && s.time_ms - heard.now_ms < 1_000.0)
            .and_then(|s| s.pitch.map(|pitch| (s.time_ms, pitch)));
        let Some((time_ms, pitch)) = newest else {
            self.silent_ms += dt;
            self.note = None;
            self.held_ms = 0.0;
            self.beside_ms = 0.0;
            self.guide = 0;
            self.light(dt, None);
            if self.silent_ms > SILENCE_MS {
                self.pitch = None;
            }
            return;
        };
        self.silent_ms = 0.0;
        let folded = fold_to_target(pitch, nearest_pitch(time_ms, &model.notes));
        let active = crate::sheet::active_note(time_ms, &model.notes);
        let hit = active.filter(|&i| model.notes[i].hit_by(pitch, heard.tolerance));
        let wanted = match hit {
            // A hit belongs on its bar, but may show which way it leans.
            Some(i) if !model.notes[i].rap => {
                model.notes[i].pitch + (folded - model.notes[i].pitch) * 0.3
            }
            Some(i) => model.notes[i].pitch,
            None => folded,
        };
        self.pitch = Some(match self.pitch {
            Some(now) => now + (wanted - now) * (1.0 - (-30.0 * dt / 1000.0).exp()),
            None => wanted,
        });
        self.held_ms = if hit.is_some() && hit == self.note {
            self.held_ms + dt
        } else {
            0.0
        };
        self.note = hit;
        let lean = hit.map(|i| {
            let note = &model.notes[i];
            let lean = (folded - note.pitch) as f32;
            (i, (!note.rap).then_some(lean))
        });
        self.light(dt, lean);
        match active.filter(|&i| hit.is_none() && model.notes[i].scored) {
            Some(i) => {
                self.beside_ms += dt;
                self.guide = if self.beside_ms > GUIDE_AFTER_MS {
                    if model.notes[i].pitch > folded {
                        1
                    } else {
                        -1
                    }
                } else {
                    0
                };
            }
            None => {
                self.beside_ms = 0.0;
                self.guide = 0;
            }
        }
        if self.seen != heard.samples.len() {
            self.seen = heard.samples.len();
            self.vibrato = hit.is_some_and(|i| !model.notes[i].rap && self.held_ms > 600.0)
                && vibrato(heard.samples);
        }
        if hit.is_none() {
            self.vibrato = false;
        }
    }

    /// The light on the bar follows the voice, but slowly: pitch detection is
    /// never quite steady. `hit`: the note and how far the voice is beside it.
    fn light(&mut self, dt: f64, hit: Option<(usize, Option<f32>)>) {
        /// A gap in the voice that nobody shall see.
        const GAP_MS: f64 = 150.0;
        const CENTER: f32 = 0.25;
        if let Some((note, lean)) = hit {
            if self.shown != Some(note) {
                self.shown = Some(note);
                (self.core, self.warmth) = (0.0, 0.0);
                self.lean = lean.unwrap_or_default();
            }
            self.lost_ms = 0.0;
            follow(&mut self.lean, lean.unwrap_or_default(), 8.0, dt);
            let center = lean.is_some() && self.lean.abs() <= CENTER;
            follow(&mut self.core, f32::from(center), 6.0, dt);
            follow(&mut self.shine, 1.0, 20.0, dt);
            self.warmth = (self.warmth + (dt / 1_500.0) as f32).min(1.0);
            return;
        }
        self.lost_ms += dt;
        if self.lost_ms > GAP_MS {
            for light in [&mut self.shine, &mut self.core, &mut self.warmth] {
                follow(light, 0.0, 12.0, dt);
            }
            if self.shine < 0.02 {
                self.shown = None;
                (self.shine, self.core, self.warmth) = (0.0, 0.0, 0.0);
            }
        }
    }

    /// True once per long note that is sung with vibrato.
    fn praise(&mut self, model: &SongModel) -> bool {
        let Some(note) = self.note.filter(|_| self.vibrato) else {
            return false;
        };
        let long = model.notes[note].end_ms - model.notes[note].start_ms >= LONG_NOTE_MS;
        long && self.praised.replace(note) != Some(note)
    }
}

/// Whether the newest samples swing like a trained voice: 4.5 to 8 times per
/// second, 20 to 120 cents to either side. It rather misses a vibrato than
/// praises a wobble.
pub fn vibrato(samples: &[PitchSample]) -> bool {
    const WINDOW_MS: f64 = 700.0;
    const LEAST: usize = 13;
    let Some(end) = samples.last().map(|s| s.time_ms) else {
        return false;
    };
    let from = samples.partition_point(|s| s.time_ms < end - WINDOW_MS);
    let window = &samples[from..];
    if window.len() < LEAST || window.iter().any(|s| s.pitch.is_none()) {
        return false;
    }
    let points: Vec<(f64, f64)> = window
        .iter()
        .map(|s| ((s.time_ms - end) / 1000.0, s.pitch.unwrap_or_default()))
        .collect();
    // Remove a slide: subtract the best straight line.
    let n = points.len() as f64;
    let (mt, mp) = points
        .iter()
        .fold((0.0, 0.0), |(t, p), v| (t + v.0 / n, p + v.1 / n));
    let (cov, var) = points.iter().fold((0.0, 0.0), |(c, v), (t, p)| {
        (c + (t - mt) * (p - mp), v + (t - mt).powi(2))
    });
    let slope = if var > 0.0 { cov / var } else { 0.0 };
    let swing: Vec<(f64, f64)> = points
        .iter()
        .map(|(t, p)| (*t, p - mp - slope * (t - mt)))
        .collect();
    let rms = (swing.iter().map(|(_, p)| p * p).sum::<f64>() / n).sqrt();
    let amplitude = rms * std::f64::consts::SQRT_2;
    if !(0.2..=1.2).contains(&amplitude) {
        return false;
    }
    // Zero crossings, placed between the samples.
    let crossings: Vec<f64> = swing
        .windows(2)
        .filter(|w| (w[0].1 < 0.0) != (w[1].1 < 0.0))
        .map(|w| w[0].0 + (w[1].0 - w[0].0) * w[0].1 / (w[0].1 - w[1].1))
        .collect();
    if crossings.len() < 6 {
        return false;
    }
    let gaps: Vec<f64> = crossings.windows(2).map(|w| w[1] - w[0]).collect();
    let mean = gaps.iter().sum::<f64>() / gaps.len() as f64;
    let rate = 0.5 / mean;
    let even = gaps.iter().all(|gap| (gap / mean - 1.0).abs() < 0.6);
    (4.5..=8.0).contains(&rate) && even && explained(&swing, rate) > 0.6
}

/// Share of the movement that one sine wave of this rate explains. Noise can
/// cross the middle regularly by chance, but it never follows a wave.
fn explained(swing: &[(f64, f64)], rate: f64) -> f64 {
    let (mut ss, mut cc, mut sc, mut ps, mut pc, mut total) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    for (t, p) in swing {
        let (sin, cos) = (t * rate * std::f64::consts::TAU).sin_cos();
        ss += sin * sin;
        cc += cos * cos;
        sc += sin * cos;
        ps += p * sin;
        pc += p * cos;
        total += p * p;
    }
    let det = ss * cc - sc * sc;
    if det <= 1e-9 || total <= 0.0 {
        return 0.0;
    }
    let (a, b) = ((ps * cc - pc * sc) / det, (pc * ss - ps * sc) / det);
    (a * ps + b * pc) / total
}

impl StreakView {
    fn advance(&mut self, dt: f64, streak: usize) {
        if let Some((_, age)) = &mut self.lost {
            *age += dt;
        }
        self.lost = self.lost.filter(|(_, age)| *age < 600.0);
        self.scale = self.scale.max(1.0);
        self.scale += (1.0 - self.scale) * (1.0 - (-dt / 110.0).exp()) as f32;
        if streak > self.count {
            self.scale = (self.scale * 1.1).min(1.4);
        } else if streak < self.count && self.count >= STREAK_SHOWN {
            self.lost = Some((self.count, 0.0));
            self.scale = 1.0;
        }
        self.count = streak;
    }
}

impl LineMeter {
    fn advance(
        &mut self,
        dt: f64,
        engine: &GameplayEngine,
        player: usize,
        model: &SongModel,
        now_ms: f64,
    ) {
        let heard_ms = now_ms - engine.mic_delay_of(player);
        // Results come late: the old line stays until the next one is heard.
        let next = engine.scoring_line(player).filter(|&line| {
            self.line.is_none()
                || model
                    .lines
                    .get(line)
                    .is_some_and(|l| l.start_ms <= heard_ms)
        });
        if let Some(line) = next.filter(|line| Some(*line) != self.line) {
            self.line = Some(line);
            self.full_ms = None;
        }
        let progress = self
            .line
            .and_then(|line| engine.line_progress(player, line))
            .unwrap_or_default();
        let (earned, open) = (progress.earned as f32, progress.open as f32);
        let speed = if earned < self.earned { 30.0 } else { 12.0 };
        follow(&mut self.earned, earned, speed, dt);
        follow(&mut self.open, open, speed, dt);
        match &mut self.full_ms {
            Some(age) => *age += dt,
            None if earned >= 0.9 => self.full_ms = Some(0.0),
            None => {}
        }
    }
}

impl Singer {
    fn advance_stars(&mut self, dt: f64, score: f64) {
        let stars = crate::star_count(score.round() as i64);
        if let Some(age) = &mut self.star_ms {
            *age += dt;
        }
        // The first star needs one point only; it is no event.
        if stars > self.stars && stars > 1 {
            self.star_ms = Some(0.0);
        }
        self.stars = stars;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn voice(rate: f64, cents: f64, extra: impl Fn(usize, f64) -> f64) -> Vec<PitchSample> {
        (0..40)
            .map(|i| {
                let t = i as f64 * 0.0464;
                let swing = (t * rate * std::f64::consts::TAU).sin() * cents / 100.0;
                PitchSample {
                    time_ms: t * 1000.0,
                    pitch: Some(12.0 + swing + extra(i, t)),
                }
            })
            .collect()
    }

    #[test]
    fn more_and_more_is_hidden_until_all_is_back() {
        let mut hidden = Hidden::default();
        let mut seen = Vec::new();
        for _ in 0..5 {
            hidden = hidden.next();
            seen.push(hidden.parts());
        }
        let expected = [
            [true, false, false, false],
            [true, true, false, false],
            [true, true, true, false],
            [true, true, true, true],
            [false; 4],
        ];
        assert_eq!(seen, expected);
        // Lyrics that are gone already stay gone when the notes follow.
        let lyrics = Hidden {
            lyrics: true,
            ..Default::default()
        };
        assert_eq!(lyrics.next().parts(), [true, false, true, false]);
        let mut show = Show::default();
        show.start_hidden(lyrics);
        assert_eq!(
            (show.shown(Shown::Lyrics), show.shown(Shown::Notes)),
            (0.0, 1.0)
        );
    }

    #[test]
    fn vibrato_is_heard_and_wobbles_are_not() {
        let still = |_: usize, _: f64| 0.0;
        for rate in [4.8, 5.5, 6.0, 6.5, 7.2] {
            for cents in [35.0, 60.0, 100.0] {
                assert!(
                    vibrato(&voice(rate, cents, still)),
                    "{rate} Hz {cents} cents"
                );
            }
        }
        // A slide under the swing does not hide it.
        assert!(vibrato(&voice(6.0, 60.0, |_, t| t * 0.8)));
        for (rate, cents) in [
            (6.0, 0.0),
            (6.0, 10.0),
            (6.0, 200.0),
            (2.0, 60.0),
            (3.5, 60.0),
        ] {
            assert!(
                !vibrato(&voice(rate, cents, still)),
                "{rate} Hz {cents} cents"
            );
        }
        // A step between two notes, a slide alone, and too few samples.
        assert!(!vibrato(&voice(0.0, 0.0, |i, _| if i > 32 {
            1.0
        } else {
            0.0
        })));
        assert!(!vibrato(&voice(0.0, 0.0, |_, t| t * 3.0)));
        assert!(!vibrato(&voice(6.0, 60.0, still)[..10]));
        assert!(!vibrato(&[]));
        let mut gap = voice(6.0, 60.0, still);
        gap[35].pitch = None;
        assert!(!vibrato(&gap));
        // Random jitter of up to 60 cents.
        let mut hits = 0;
        for seed in 0..200_u64 {
            let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
            let noise: Vec<f64> = (0..40)
                .map(|_| {
                    state = state
                        .wrapping_mul(6_364_136_223_846_793_005)
                        .wrapping_add(12345);
                    ((state >> 40) as f64 / (1u64 << 24) as f64 - 0.5) * 1.2
                })
                .collect();
            hits += usize::from(vibrato(&voice(0.0, 0.0, |i, _| noise[i])));
        }
        assert!(hits <= 4, "{hits} of 200 noisy voices praised");
    }

    #[test]
    fn a_streak_pops_and_a_long_one_leaves_a_trace() {
        let mut view = StreakView::default();
        for streak in 1..=30 {
            view.advance(16.0, streak);
            assert!((1.0..=1.4).contains(&view.scale));
        }
        assert!(view.scale > 1.2);
        for _ in 0..60 {
            view.advance(16.0, 30);
        }
        assert!(view.scale < 1.01);
        view.advance(16.0, 0);
        assert_eq!(view.lost, Some((30, 0.0)));
        for _ in 0..40 {
            view.advance(16.0, 0);
        }
        assert_eq!(view.lost, None);
        view.advance(16.0, 3);
        view.advance(16.0, 0);
        assert_eq!(view.lost, None, "short streaks end quietly");
    }

    #[test]
    fn nobody_is_heard_before_the_place_of_the_newest_sample() {
        let mut show = Show::new(StageView::Full);
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 400 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 1, 44100, 2048, clock.clone(), easy);
        engine.set_mic_delays(&[0.0; crate::MAX_PLAYERS]);
        engine.judged[0] = voice(0.0, 0.0, |_, _| 0.0);
        let last = engine.judged[0].last().unwrap().time_ms;
        let mut heard = |at: f64| {
            clock.set_position_ms(at);
            show.advance(10.0, at, &mut engine, &voices, &[]);
            show.singers[0].voice.note.is_some()
        };
        assert!(heard(last + 20.0));
        // The run-up after a pause starts three seconds earlier.
        assert!(!heard(last - 500.0));
        assert!(heard(last + 20.0));
    }

    /// What was drawn once stays: neither late blocks nor the end of a note take
    /// anything of it back.
    #[test]
    fn the_picture_of_a_voice_only_grows() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\n: 16 16 4 b\nE");
        let voices = SongVoice::all(&song);
        let notes = &voices[0].model.notes;
        // Right on the first note, a slide, silence, and beside the second one.
        let pitch = |at: f64| match at {
            ..1_500.0 => Some(0.1),
            ..1_530.0 => Some(2.0),
            ..2_100.0 => None,
            ..2_900.0 => Some(4.2),
            _ => Some(8.0),
        };
        for (delay_ms, block_ms, offset_ms) in [
            (200.0, 46.4, 0.0),
            (120.0, 11.6, 0.0),
            (0.0, 46.4, 0.0),
            (200.0, 46.4, 130.0),
            (200.0, 46.4, 300.0),
            (200.0, 46.4, -130.0),
        ] {
            let mut voice = Voice::default();
            let (mut samples, mut drawn) = (Vec::new(), Vec::<crate::sheet::SungRun>::new());
            let mut heard_ms = f64::NEG_INFINITY;
            let mut sent = 0;
            for frame in 0..270 {
                let now_ms = f64::from(frame) * 16.0;
                // Every fifth block is late by a frame and a half.
                let late = |block: i32| if block % 5 == 0 { 24.0 } else { 0.0 };
                while f64::from(sent) * block_ms + late(sent) <= now_ms {
                    let time_ms = f64::from(sent) * block_ms - delay_ms;
                    let pitch = pitch(time_ms);
                    samples.push(PitchSample { time_ms, pitch });
                    sent += 1;
                }
                let heard = Heard {
                    samples: &samples,
                    now_ms: now_ms - delay_ms,
                    behind_ms: delay_ms + offset_ms,
                    tolerance: 1.0,
                    level: 0.5,
                };
                voice.advance(16.0, &heard, &voices[0].model);
                let until = voice.heard_ms(now_ms + offset_ms);
                assert!(until >= heard_ms, "back from {heard_ms} to {until}");
                let Some(newest) = samples.last() else {
                    continue;
                };
                assert!(until <= newest.time_ms + 1e-6, "a guess");
                heard_ms = until;
                let runs = crate::sheet::sung_runs(&samples, notes, 0.0, until, 1.0);
                for old in &drawn {
                    let same = runs.iter().any(|run| {
                        run.note == old.note
                            && run.hit == old.hit
                            && run.start_ms <= old.start_ms
                            && run.end_ms >= old.end_ms
                    });
                    assert!(same, "{old:?} is gone at {now_ms}: {runs:?}");
                }
                drawn = runs;
            }
            let hits = drawn.iter().map(|run| (run.note, run.hit));
            let hits: Vec<_> = hits.collect();
            assert_eq!(hits, [(0, true), (1, true), (1, false)]);
            let lag = 4_304.0 - heard_ms - delay_ms;
            assert!(lag < 90.0, "{lag} ms behind the microphone");
        }
    }

    /// The bar grows evenly and the marker stands at its end, whatever the picture offset.
    /// Without it in both places the bar would jump from block to block, or come too late.
    #[test]
    fn the_picture_offset_does_not_change_what_is_known_of_a_voice() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 400 0 a\nE");
        let voices = SongVoice::all(&song);
        const DELAY_MS: f64 = 200.0;
        let ends = |offset_ms: i64| {
            let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
            let easy = rsing_scoring::Difficulty::Easy;
            let mut engine = GameplayEngine::new(&song, 1, 44100, 2048, clock.clone(), easy);
            engine.set_mic_delays(&[DELAY_MS; crate::MAX_PLAYERS]);
            let mut show = Show::new(StageView::Full);
            show.set_picture_offset(offset_ms);
            let mut sent = 0;
            let mut ends = Vec::new();
            for frame in 0..600 {
                let now_ms = f64::from(frame) * 16.0;
                while f64::from(sent) * 46.4 <= now_ms {
                    let time_ms = f64::from(sent) * 46.4 - DELAY_MS;
                    let pitch = Some(0.0);
                    engine.judged[0].push(PitchSample { time_ms, pitch });
                    sent += 1;
                }
                clock.set_position_ms(now_ms);
                show.advance(16.0, now_ms, &mut engine, &voices, &[]);
                let voice = &show.singers[0].voice;
                let end = voice.heard_ms(now_ms + offset_ms as f64);
                let newest = engine.judged[0].last().unwrap().time_ms;
                assert!(end <= newest + 1e-6, "{offset_ms}: a guess");
                if frame > 300 {
                    assert!(voice.pitch.is_some(), "{offset_ms}: the marker is gone");
                    ends.push(end);
                }
            }
            for pair in ends.windows(2) {
                let step = pair[1] - pair[0];
                assert!(
                    (step - 16.0).abs() < 1.0,
                    "{offset_ms}: a step of {step} ms"
                );
            }
            *ends.last().unwrap()
        };
        let plain = ends(0);
        for offset_ms in [-200, -130, 130, 300] {
            let end = ends(offset_ms);
            assert!(
                (end - plain).abs() < 2.0,
                "{offset_ms}: {end} and not {plain}"
            );
        }
    }

    /// Pitch detection wobbles and misses single blocks. The bar must not
    /// flicker with it, but it goes out when the voice stops.
    #[test]
    fn the_light_on_a_sung_note_is_steady() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 400 0 a\nE");
        let voices = SongVoice::all(&song);
        let mut voice = Voice::default();
        let mut frame = |at: f64, pitch: Option<f64>| {
            let samples = [PitchSample { time_ms: at, pitch }];
            let heard = Heard {
                samples: &samples,
                now_ms: at,
                behind_ms: 0.0,
                tolerance: 1.0,
                level: 0.7,
            };
            let before = voice;
            voice.advance(16.0, &heard, &voices[0].model);
            let steps = [
                voice.shine - before.shine,
                voice.core - before.core,
                voice.warmth - before.warmth,
            ];
            (voice, steps.into_iter().map(f32::abs).fold(0.0, f32::max))
        };
        for i in 0..300 {
            // A new block every three frames, now and then without a pitch.
            let block = i / 3;
            let wobble = [0.35, -0.3, 0.1, -0.35, 0.3][block % 5];
            let pitch = (block % 11 != 0).then_some(wobble);
            let (voice, step) = frame(1_000.0 + 16.0 * i as f64, pitch);
            if i > 60 {
                assert_eq!(voice.shown, Some(0), "frame {i}");
                assert!(
                    voice.shine > 0.9 && voice.core > 0.7,
                    "frame {i}: {voice:?}"
                );
                assert!(step < 0.06, "frame {i} jumps by {step}");
            }
        }
        let mut last = 1.0;
        for i in 300..360 {
            last = frame(1_000.0 + 16.0 * i as f64, None).0.shine;
        }
        assert_eq!(last, 0.0, "silence");
    }

    #[test]
    fn every_player_has_the_record_of_the_own_part_to_beat() {
        let record = |score| {
            let holder = "Kim".to_string();
            Some(SongRecord { score, holder })
        };
        let mut show = Show::default();
        show.set_records([record(9_000), None, record(0), record(5_000)]);
        let scores = [0, 1, 2, 3, 4].map(|player| show.record(player).map(|r| r.score));
        assert_eq!(scores, [Some(9_000), None, None, Some(5_000), None]);
        show.set_records([record(1_000)]);
        assert!(show.record(0).is_some() && show.record(3).is_none());
        show.set_records(None);
        assert!(show.record(0).is_none());
    }

    #[test]
    fn the_crown_follows_the_points_of_the_round() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 4 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 2, 44100, 2048, clock, easy);
        let mut leader = |points: Option<Vec<i64>>| {
            let mut show = Show::default();
            show.singers[0].lines = 1;
            show.singers[1].lines = 1;
            show.points = points;
            show.advance(10.0, 0.0, &mut engine, &voices, &[]);
            show.crown.map(|crown| crown.player)
        };
        // Nobody has sung anything, so the engine knows no leader.
        assert_eq!(leader(None), None);
        assert_eq!(leader(Some(vec![1_000, 3_000])), Some(1));
        assert_eq!(leader(Some(vec![3_000, 1_000])), Some(0));
    }

    #[test]
    fn after_the_last_note_the_crown_stands_for_who_has_won() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 4 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 2, 44100, 2048, clock.clone(), easy);
        let mut show = Show::default();
        show.singers[0].lines = 1;
        show.singers[1].lines = 1;
        let mut leader = |engine: &mut GameplayEngine, points: [i64; 2]| {
            show.points = Some(points.to_vec());
            show.advance(10.0, 0.0, engine, &voices, &[]);
            show.crown.map(|crown| crown.player)
        };
        assert_eq!(leader(&mut engine, [3_000, 1_000]), Some(0));
        // While somebody sings it does not jump back and forth.
        assert_eq!(leader(&mut engine, [3_000, 3_050]), Some(0));
        assert_eq!(leader(&mut engine, [3_000, 5_000]), Some(0));
        clock.set_position_ms(10_000.0);
        for player in 0..2 {
            engine.record_pitch(player, None);
        }
        assert!(engine.all_decided());
        assert_eq!(leader(&mut engine, [3_000, 3_001]), Some(1));
        assert_eq!(leader(&mut engine, [3_000, 3_000]), None, "nobody has won");
    }

    #[test]
    fn a_contest_decides_who_wears_the_crown_after_the_last_note() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 4 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 2, 44100, 2048, clock.clone(), easy);
        let mut show = Show::default();
        show.singers[0].lines = 1;
        show.singers[1].lines = 1;
        let mut leader = |engine: &mut GameplayEngine, points: [i64; 2], winner| {
            show.points = Some(points.to_vec());
            show.winner = winner;
            show.advance(10.0, 0.0, engine, &voices, &[]);
            show.crown.map(|crown| crown.player)
        };
        // While somebody sings the points say who is ahead.
        assert_eq!(leader(&mut engine, [3_000, 1_000], Some(None)), Some(0));
        clock.set_position_ms(10_000.0);
        for player in 0..2 {
            engine.record_pitch(player, None);
        }
        assert_eq!(
            leader(&mut engine, [3_000, 2_960], Some(None)),
            None,
            "a draw"
        );
        assert_eq!(leader(&mut engine, [3_000, 2_960], Some(Some(1))), Some(1));
        assert_eq!(
            leader(&mut engine, [3_000, 2_960], None),
            Some(0),
            "no contest"
        );
    }

    #[test]
    fn a_song_begins_on_its_screen_and_changes_slowly_later() {
        let on = |screen| StageOptions {
            screen,
            ..Default::default()
        };
        let mut show = Show::new(StageView::Full);
        show.set_options(on(SingScreen::Retro));
        assert_eq!(show.retro(), 1.0, "the first picture is right at once");
        assert_eq!(
            show.view(StageView::Full),
            1.0,
            "the view is another choice"
        );

        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 4 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 1, 44100, 2048, clock, easy);
        show.advance(10.0, 0.0, &mut engine, &voices, &[]);
        show.set_options(on(SingScreen::Normal));
        assert_eq!(show.retro(), 1.0);
        for _ in 0..5 {
            show.advance(50.0, 0.0, &mut engine, &voices, &[]);
        }
        assert!((show.retro() - 0.5).abs() < 0.01);
        for _ in 0..6 {
            show.advance(50.0, 0.0, &mut engine, &voices, &[]);
        }
        assert_eq!(show.retro(), 0.0);
    }

    #[test]
    fn views_cross_over_and_controls_rest() {
        let mut show = Show::new(StageView::Full);
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 4 0 a\nE");
        let voices = SongVoice::all(&song);
        let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
        let easy = rsing_scoring::Difficulty::Easy;
        let mut engine = GameplayEngine::new(&song, 1, 44100, 2048, clock, easy);
        let mut run = |show: &mut Show, ms: f64| {
            for _ in 0..(ms / 10.0) as usize {
                show.advance(10.0, 0.0, &mut engine, &voices, &[]);
            }
        };
        run(&mut show, 3_900.0);
        assert_eq!(show.controls_alpha(), 1.0);
        run(&mut show, 600.0);
        assert_eq!(show.controls_alpha(), 0.0);
        show.wake_controls();
        run(&mut show, 170.0);
        assert_eq!(show.controls_alpha(), 1.0);
        show.set_view(StageView::Lyrics);
        run(&mut show, 120.0);
        let sum: f32 = [StageView::Full, StageView::Focus, StageView::Lyrics]
            .map(|v| show.view(v))
            .iter()
            .sum();
        assert!((sum - 1.0).abs() < 0.001 && show.view(StageView::Full) > 0.0);
        run(&mut show, 200.0);
        assert_eq!(show.view(StageView::Lyrics), 1.0);
        assert_eq!(show.view(StageView::Full), 0.0);
    }
}
