//! Pure note-sheet math: lane scale, sheet rect, pitch folding and the player
//! pitch trace. No GPU/rendering here — the parent draws the returned geometry
//! with `rsing-render` draw lists.

use rsing_format::{beat_to_ms, Song};
use rsing_scoring::PitchSample;

/// Milliseconds across the whole width of the sheet.
pub const WINDOW_MS: f64 = 4800.0;
/// Milliseconds of history kept to the left of the playhead.
pub const TAIL_MS: f64 = 1250.0;
/// Milliseconds of future shown to the right of the playhead.
pub const AHEAD_MS: f64 = WINDOW_MS - TAIL_MS + 10.0;
/// Max gap between samples that still connects into one trace segment.
pub const PITCH_HOLD_MS: f64 = 200.0;

/// Scale authored 1280x720 UI geometry to the current render target.
///
/// Winit exposes physical surface pixels. Keeping authored pixel sizes fixed
/// therefore makes notes and text progressively smaller on HiDPI/fullscreen
/// targets. The smaller axis preserves the 16:9 composition on other aspect
/// ratios and keeps the authored geometry at 1280x720.
pub fn viewport_scale(w: f32, h: f32) -> f32 {
    (w / 1280.0).min(h / 720.0).max(0.5)
}

/// One drawable note on the sheet, in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteTiming {
    pub start_ms: f64,
    pub end_ms: f64,
    pub pitch: f64,
    pub golden: bool,
    pub melisma: bool,
    pub scored: bool,
    /// Spoken: any voice hits, the pitch does not matter.
    pub rap: bool,
}

impl NoteTiming {
    /// Whether a voice hits this note, exactly as the scoring decides it.
    pub fn hit_by(&self, sung: f64, tolerance: f64) -> bool {
        self.scored
            && rsing_scoring::note_matches(sung, (!self.rap).then_some(self.pitch), tolerance)
    }
}

/// Flatten `song.lines` into timed notes.
pub fn note_timings(song: &Song) -> Vec<NoteTiming> {
    let bpm = song.metadata.bpm;
    let gap = song.metadata.gap_ms as f64;
    song.lines
        .iter()
        .flat_map(|line| line.notes.iter())
        .map(|n| NoteTiming {
            start_ms: beat_to_ms(n.start_beat, bpm, gap),
            end_ms: beat_to_ms(n.end_beat(), bpm, gap),
            pitch: n.pitch as f64,
            golden: n.note_type.golden(),
            melisma: n.is_melisma(),
            scored: n.note_type.scored(),
            rap: n.note_type.rap(),
        })
        .collect()
}

/// Fixed vertical pitch range across the song.
///
/// Notes stay put at their absolute pitch; [`y_for`] clamps them to the
/// lane edges only when they would not fit.
pub fn pitch_range(notes: &[NoteTiming]) -> (f64, f64) {
    let pitches = notes.iter().map(|n| n.pitch);
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for p in pitches {
        lo = lo.min(p);
        hi = hi.max(p);
    }
    if lo.is_finite() && hi.is_finite() {
        lo -= 3.0;
        hi += 3.0;
        if hi - lo < 12.0 {
            let mid = (lo + hi) / 2.0;
            lo = mid - 6.0;
            hi = mid + 6.0;
        }
        (lo, hi)
    } else {
        (-24.0, 24.0)
    }
}

/// One shared note sheet in the lower slot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SheetLayout {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub playhead_x: f32,
    pub scale: f32,
}

impl SheetLayout {
    /// Sheet bottom edge.
    pub fn bottom(&self) -> f32 {
        self.top + self.height
    }
}

/// Map a pitch to a y coordinate, clamped to the sheet:
/// `y = bottom - (pitch - lo) / (hi - lo) * height`.
pub fn y_for(pitch: f64, lo: f64, hi: f64, r: &SheetLayout) -> f32 {
    let bottom = r.bottom();
    let y = bottom - ((pitch - lo) / (hi - lo)) as f32 * r.height;
    y.clamp(r.top, bottom)
}

/// A letter beside the notes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PitchLetter {
    pub pitch: i32,
    /// In the second column, because the tone below has its letter close by.
    pub aside: bool,
}

/// Which of the pitches `lo` to `hi` get a letter so that no two of them touch.
/// `semitone` and `letter` are heights. Where it is narrow, the tones with a # go
/// first and then all but C. Between E and F and between B and C is only one
/// semitone, so F and B step aside.
pub fn pitch_letters(lo: f64, hi: f64, semitone: f32, letter: f32) -> Vec<PitchLetter> {
    let fits = |semitones: f32| semitones * semitone >= letter;
    if !fits(12.0) || hi < lo {
        return Vec::new();
    }
    let (all, natural) = (fits(1.0), fits(2.0));
    let shown = |pitch: i32| match pitch.rem_euclid(12) {
        0 => true,
        1 | 3 | 6 | 8 | 10 => all,
        _ => natural,
    };
    let aside = |pitch: i32| !all && matches!(pitch.rem_euclid(12), 5 | 11);
    // A range of more pitches than fit was ruled out above.
    (lo.ceil() as i32..=hi.floor() as i32)
        .filter(|pitch| shown(*pitch))
        .map(|pitch| PitchLetter {
            pitch,
            aside: aside(pitch),
        })
        .collect()
}

/// Map a timestamp to an x coordinate on the sheet.
pub fn x_for(t_ms: f64, now_ms: f64, r: &SheetLayout) -> f32 {
    r.playhead_x + ((t_ms - now_ms) / WINDOW_MS) as f32 * r.width
}

/// Culling window: keep notes overlapping `[now - tail, now + ahead]`.
pub fn visible(start_ms: f64, end_ms: f64, now_ms: f64) -> bool {
    !(end_ms < now_ms - TAIL_MS || start_ms > now_ms + AHEAD_MS)
}

/// Notes appear over the last part of the sheet and leave over the first one,
/// instead of popping in and out at a hard edge.
pub fn edge_alpha(x0: f32, x1: f32, r: &SheetLayout) -> f32 {
    let entering = (r.left + r.width - x0) / (r.width * 0.08);
    let leaving = (x1 - r.left) / (r.width * 0.06);
    entering.min(leaving).clamp(0.0, 1.0)
}

/// Fold `pitch` into `target`'s octave.
pub fn fold_to_target(pitch: f64, target: Option<f64>) -> f64 {
    target.map_or(pitch, |t| t + (pitch - t + 6.0).rem_euclid(12.0) - 6.0)
}

/// Pitch of the note whose window contains `t_ms`: what a perfect singer in a
/// test sings.
pub fn active_pitch(t_ms: f64, notes: &[NoteTiming]) -> Option<f64> {
    active_note(t_ms, notes).map(|i| notes[i].pitch)
}

/// Index of the note whose window contains `t_ms`.
pub(crate) fn active_note(t_ms: f64, notes: &[NoteTiming]) -> Option<usize> {
    notes
        .iter()
        .position(|n| n.start_ms <= t_ms && t_ms < n.end_ms)
}

/// Active note pitch, else the pitch of the nearest note in time. Used as the
/// octave-fold reference so a singer an octave off from the chart still lands
/// near the notes. Rap and freestyle notes carry arbitrary pitches; they count
/// only in a song without others.
pub fn nearest_pitch(t_ms: f64, notes: &[NoteTiming]) -> Option<f64> {
    nearest(t_ms, notes.iter().filter(|n| n.scored && !n.rap))
        .or_else(|| nearest(t_ms, notes.iter()))
}

fn nearest<'a>(t_ms: f64, notes: impl Iterator<Item = &'a NoteTiming>) -> Option<f64> {
    let mut best = None;
    let mut best_dist = f64::INFINITY;
    for n in notes {
        if n.start_ms <= t_ms && t_ms < n.end_ms {
            return Some(n.pitch);
        }
        let dist = if n.start_ms >= t_ms {
            n.start_ms - t_ms
        } else {
            t_ms - n.end_ms
        };
        if dist < best_dist {
            best_dist = dist;
            best = Some(n.pitch);
        }
    }
    best
}

/// Visual state of a target note bar at `now_ms`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoteVisual {
    /// Not yet reached.
    Upcoming,
    /// Currently being sung.
    Active,
    /// Completed, but the microphone delay still hides the result.
    Pending,
    /// Completed and evaluated as hit.
    ElapsedHit,
    /// Completed and missed.
    ElapsedMiss,
}

/// Which color/state a note bar should use.
pub fn note_visual(
    start_ms: f64,
    end_ms: f64,
    now_ms: f64,
    evaluated_hit: Option<bool>,
) -> NoteVisual {
    if start_ms <= now_ms && now_ms < end_ms {
        NoteVisual::Active
    } else if end_ms <= now_ms {
        match evaluated_hit {
            Some(true) => NoteVisual::ElapsedHit,
            Some(false) => NoteVisual::ElapsedMiss,
            None => NoteVisual::Pending,
        }
    } else {
        NoteVisual::Upcoming
    }
}

/// Bar height for a pitch tolerance: easier levels forgive more, so their bars
/// are taller. More than two singers need room for their bands.
pub fn note_height(tolerance: f64, players: usize, r: &SheetLayout) -> f32 {
    let crowd = match players {
        0..=2 => 0.0,
        3 => 2.0,
        4 => 4.0,
        5 => 7.0,
        _ => 10.0,
    };
    (15.0 + 3.5 * tolerance.clamp(0.0, 2.0) as f32 + crowd) * r.scale
}

/// Horizontal band of one player inside a note bar, relative to its top, so
/// that several singers on the same note stay visible side by side.
pub fn player_band(player: usize, players: usize, height: f32, border: f32) -> (f32, f32) {
    let band = (height - 2.0 * border).max(0.0) / players.max(1) as f32;
    (border + player as f32 * band, band)
}

/// Share of a band that a singer's fill takes: with an own, stricter level it
/// is as much slimmer as the notes of that level would be.
pub fn strictness(own: f64, widest: f64, players: usize, r: &SheetLayout) -> f32 {
    note_height(own.min(widest), players, r) / note_height(widest, players, r)
}

/// A stretch of a note that a player sang correctly.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fill {
    /// Index into the drawn notes.
    pub note: usize,
    pub x0: f32,
    pub x1: f32,
}

/// The drawable voice of one player.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// Correctly sung stretches, one per note and uninterrupted run.
    pub fills: Vec<Fill>,
    /// Lines between voiced points that hit no note: `[x0, y0, x1, y1]`.
    pub misses: Vec<[f32; 4]>,
}

/// Build the visible voice from recent samples.
///
/// A sample speaks for the time since the previous one, at most
/// [`PITCH_HOLD_MS`]. Hits fill their note, whose rules match the scoring;
/// everything else is a line at the sung pitch, folded into the octave of the
/// nearest note. Silence interrupts both.
///
/// Everything ends at `heard_ms`, see [`crate::show::Voice::heard_ms`]. Nothing is drawn
/// before the microphone has told it, so nothing has to be taken back.
pub fn build_trace(
    samples: &[PitchSample],
    notes: &[NoteTiming],
    now_ms: f64,
    heard_ms: f64,
    tolerance: f64,
    range: (f64, f64),
    r: &SheetLayout,
) -> Trace {
    let (lo, hi) = range;
    let mut trace = Trace::default();
    // Sample time, hit note and point of the previous sample if it was voiced.
    let mut previous: Option<(f64, Option<usize>, [f32; 2])> = None;
    let mut interval: f64 = 0.0;
    let mut last_time = None;

    // Samples are in order of time, and a song has thousands of them.
    let from = samples.partition_point(|s| s.time_ms < now_ms - TAIL_MS);
    let to = samples.partition_point(|s| s.time_ms <= now_ms);
    for s in &samples[from..to.max(from)] {
        let step = last_time.map_or(0.0, |last| s.time_ms - last);
        last_time = Some(s.time_ms);
        if step > 0.0 && step <= PITCH_HOLD_MS {
            interval = step;
        }
        let Some(pitch) = s.pitch else {
            previous = None;
            continue;
        };
        let connected = previous.filter(|(time, ..)| s.time_ms - time <= PITCH_HOLD_MS);
        let hit = active_note(s.time_ms, notes).filter(|&i| notes[i].hit_by(pitch, tolerance));
        let since = connected.map_or(s.time_ms - interval, |(time, ..)| time);

        // The voice held on while the previous note ended.
        if let Some((_, Some(before), _)) = connected.filter(|(_, note, _)| *note != hit) {
            extend_fill(&mut trace.fills, before, notes, since, s.time_ms, now_ms, r);
        }
        let y = match hit {
            Some(note) => {
                extend_fill(&mut trace.fills, note, notes, since, s.time_ms, now_ms, r);
                y_for(notes[note].pitch, lo, hi, r)
            }
            None => y_for(
                fold_to_target(pitch, nearest_pitch(s.time_ms, notes)),
                lo,
                hi,
                r,
            ),
        };
        let point = [x_for(s.time_ms, now_ms, r), y];
        if hit.is_none() {
            let from = connected
                .filter(|(_, note, _)| note.is_none())
                .map_or([x_for(since, now_ms, r), y], |(_, _, point)| point);
            trace.misses.push([from[0], from[1], point[0], point[1]]);
        }
        previous = Some((s.time_ms, hit, point));
    }
    trace.end_at(x_for(heard_ms, now_ms, r));
    trace
}

impl Trace {
    /// Cut off what lies to the right of `end`.
    fn end_at(&mut self, end: f32) {
        self.fills.retain(|fill| fill.x0 < end);
        self.misses.retain(|line| line[0] < end);
        for fill in &mut self.fills {
            fill.x1 = fill.x1.min(end);
        }
        for [x0, y0, x1, y1] in self.misses.iter_mut().filter(|line| line[2] > end) {
            *y1 = *y0 + (*y1 - *y0) * (end - *x0) / (*x1 - *x0);
            *x1 = end;
        }
    }
}

/// Add `[from, to]`, cut to the note, to its last run or start a new one.
fn extend_fill(
    fills: &mut Vec<Fill>,
    note: usize,
    notes: &[NoteTiming],
    from: f64,
    to: f64,
    now_ms: f64,
    r: &SheetLayout,
) {
    let x0 = x_for(from.max(notes[note].start_ms), now_ms, r);
    let x1 = x_for(to.min(notes[note].end_ms), now_ms, r);
    if x1 <= x0 {
        return;
    }
    match fills.last_mut() {
        Some(last) if last.note == note && x0 <= last.x1 + 0.5 => last.x1 = last.x1.max(x1),
        _ => fills.push(Fill { note, x0, x1 }),
    }
}

/// What a singer sang on one note without a break: the note itself, or another
/// pitch in its octave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SungRun {
    /// Index into the notes that were asked for.
    pub note: usize,
    pub hit: bool,
    pub pitch: f64,
    pub start_ms: f64,
    pub end_ms: f64,
}

/// Everything that was sung on `notes` between two moments, in the order of
/// time. A sample speaks for the time before it, as in [`build_trace`], and nothing
/// goes beyond `heard_ms`. Beside the notes nothing is recorded; freestyle has no right
/// and wrong.
pub fn sung_runs(
    samples: &[PitchSample],
    notes: &[NoteTiming],
    from_ms: f64,
    heard_ms: f64,
    tolerance: f64,
) -> Vec<SungRun> {
    /// A wrong pitch moves less than this without beginning a new run.
    const STEADY: f64 = 0.75;
    /// The voice slides through shorter ones on its way. Until a run is as long, it is
    /// not shown: it might have to vanish again.
    const SHORTEST_MS: f64 = 50.0;
    let mut runs: Vec<SungRun> = Vec::new();
    // Time and note of the previous sample if it was voiced.
    let mut previous: Option<(f64, Option<usize>)> = None;
    let (mut interval, mut last_time) = (0.0, None);
    let from = samples.partition_point(|s| s.time_ms < from_ms);
    // The one behind the end speaks for the time around it.
    let to = samples.partition_point(|s| s.time_ms < heard_ms) + 1;
    for s in &samples[from..to.clamp(from, samples.len())] {
        let step = last_time.map_or(0.0, |last| s.time_ms - last);
        last_time = Some(s.time_ms);
        if step > 0.0 && step <= PITCH_HOLD_MS {
            interval = step;
        }
        let Some(pitch) = s.pitch else {
            previous = None;
            continue;
        };
        let connected = previous.filter(|(time, _)| s.time_ms - time <= PITCH_HOLD_MS);
        let since = connected.map_or(s.time_ms - interval, |(time, _)| time);
        let on = active_note(s.time_ms, notes);
        // The voice held on while the previous note ended.
        if let (Some((_, Some(before))), Some(last)) = (connected, runs.last_mut()) {
            if on != Some(before) && last.note == before {
                last.end_ms = last.end_ms.max(s.time_ms.min(notes[before].end_ms));
            }
        }
        previous = Some((s.time_ms, on));
        let Some(note) = on.filter(|&i| notes[i].scored) else {
            continue;
        };
        let target = &notes[note];
        let hit = target.hit_by(pitch, tolerance);
        let pitch = if hit {
            target.pitch
        } else {
            fold_to_target(pitch, Some(target.pitch)).round()
        };
        let (start_ms, end_ms) = (since.max(target.start_ms), s.time_ms.min(target.end_ms));
        let goes_on = |last: &&mut SungRun| {
            last.note == note
                && last.hit == hit
                && (last.pitch - pitch).abs() < STEADY
                && start_ms <= last.end_ms + 1.0
        };
        match runs.last_mut().filter(goes_on) {
            Some(last) => last.end_ms = last.end_ms.max(end_ms),
            None => runs.push(SungRun {
                note,
                hit,
                pitch,
                start_ms,
                end_ms,
            }),
        }
    }
    runs.retain(|run| run.hit || run.end_ms - run.start_ms >= SHORTEST_MS);
    runs.retain(|run| run.start_ms < heard_ms);
    for run in &mut runs {
        run.end_ms = run.end_ms.min(heard_ms);
    }
    runs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_of_pitches_never_touch_and_keep_every_c() {
        const HIGH: f32 = 12.0;
        for lo in [-31.4, -7.0, 0.0, 2.5] {
            for range in [12.0, 17.3, 40.0] {
                for semitone in [0.9, 1.0, 5.9, 6.0, 11.9, 12.0, 30.0] {
                    let letters = pitch_letters(lo, lo + range, semitone, HIGH);
                    let inside = |p: i32| f64::from(p) >= lo && f64::from(p) <= lo + range;
                    assert!(letters.iter().all(|letter| inside(letter.pitch)));
                    for aside in [false, true] {
                        let column = letters.iter().filter(|letter| letter.aside == aside);
                        let column: Vec<_> = column.map(|letter| letter.pitch).collect();
                        let near = column.windows(2).map(|two| (two[1] - two[0]) as f32);
                        assert!(near.into_iter().all(|n| n * semitone >= HIGH), "{column:?}");
                    }
                    let cs = |p: &i32| p.rem_euclid(12) == 0;
                    let shown = letters.iter().map(|letter| letter.pitch).filter(cs).count();
                    let there = (-60..60).filter(|p| inside(*p)).filter(cs).count();
                    assert_eq!(shown, if semitone < 1.0 { 0 } else { there });
                }
            }
        }
        let names = |semitone| -> Vec<i32> {
            let letters = pitch_letters(0.0, 12.0, semitone, HIGH);
            letters.iter().map(|letter| letter.pitch).collect()
        };
        assert_eq!(names(12.0), (0..=12).collect::<Vec<_>>());
        // The tones with a # go first, then all but C.
        assert_eq!(names(6.0), [0, 2, 4, 5, 7, 9, 11, 12]);
        assert_eq!(names(3.0), [0, 12]);
        // A damaged chart.
        assert!(pitch_letters(-2e9, 2e9, 1e-7, HIGH).is_empty());
        assert!(pitch_letters(f64::NAN, f64::NAN, f32::NAN, HIGH).is_empty());
    }
    use rsing_format::{Note, NoteType, Song};

    fn song_with(pitches: &[i32]) -> Song {
        let mut song = Song::default();
        song.metadata.bpm = 120.0;
        song.metadata.gap_ms = 0;
        let mut beat = 0.0;
        for &p in pitches {
            song.lines.push(rsing_format::Line {
                notes: vec![Note {
                    note_type: NoteType::Normal,
                    start_beat: beat,
                    length: 1.0,
                    pitch: p,
                    text: "la".into(),
                    written: None,
                    space_before: false,
                }],
                end_beat: beat + 1.0,
            });
            beat += 1.0;
        }
        song
    }

    fn sheet_layout(w: f32, h: f32) -> SheetLayout {
        crate::stage_layout::StageLayout::new(1, false, w, h).sheet
    }

    #[test]
    fn gameplay_geometry_scales_with_hidpi_surfaces() {
        let small = sheet_layout(1280.0, 720.0);
        let large = sheet_layout(2560.0, 1440.0);
        assert_eq!((small.scale, large.scale), (1.0, 2.0));
        assert_eq!(large.left, small.left * 2.0);
        assert_eq!(large.top, small.top * 2.0);
        assert_eq!(large.width, small.width * 2.0);
        assert_eq!(large.height, small.height * 2.0);
        assert_eq!(large.playhead_x, small.playhead_x * 2.0);

        // On non-16:9 targets, the smaller axis determines the scale so
        // authored geometry remains visible instead of clipping.
        assert_eq!(viewport_scale(1280.0, 1080.0), 1.0);
        assert_eq!(viewport_scale(2560.0, 720.0), 1.0);
        assert_eq!(viewport_scale(320.0, 180.0), 0.5);
        assert_eq!(viewport_scale(1080.0, 1920.0), 0.84375);
    }

    #[test]
    fn notes_come_and_go_softly_at_the_edges() {
        let r = sheet_layout(1280.0, 720.0);
        let right = r.left + r.width;
        assert_eq!(edge_alpha(right, right + 100.0, &r), 0.0);
        assert!((edge_alpha(right - 48.0, right, &r) - 0.5).abs() < 0.001);
        assert_eq!(edge_alpha(r.playhead_x, right, &r), 1.0);
        assert!((edge_alpha(-100.0, r.left + 36.0, &r) - 0.5).abs() < 0.001);
        assert_eq!(edge_alpha(-100.0, r.left, &r), 0.0);
        // Both ends of the window lie at the edges of the sheet.
        assert!(x_for(-TAIL_MS, 0.0, &r) <= r.left);
        assert!(x_for(AHEAD_MS, 0.0, &r) >= right);
    }

    #[test]
    fn pitch_range_expands_to_min_span() {
        let notes = note_timings(&song_with(&[10, 12]));
        // lo=7 hi=15, span 8 < 12 -> expand around mid=11 to (5, 17).
        assert_eq!(pitch_range(&notes), (5.0, 17.0));

        let wide = note_timings(&song_with(&[0, 24]));
        assert_eq!(pitch_range(&wide), (-3.0, 27.0));

        // A continuation retains its authored pitch, even without new text.
        let mut song = song_with(&[10]);
        song.lines[0].notes[0].text = "~".into();
        let notes = note_timings(&song);
        assert_eq!(pitch_range(&notes), (4.0, 16.0));

        assert_eq!(pitch_range(&[]), (-24.0, 24.0));
    }

    #[test]
    fn note_timings_from_song_lines() {
        let song = song_with(&[60, 61]);
        let notes = note_timings(&song);
        assert_eq!(notes.len(), 2);
        // One txt beat at 120bpm = 60000/(120*4) = 125ms.
        assert_eq!(notes[0].start_ms, 0.0);
        assert_eq!(notes[0].end_ms, 125.0);
        assert_eq!(notes[1].start_ms, 125.0);
        assert_eq!(notes[1].end_ms, 250.0);
        assert_eq!(notes[0].pitch, 60.0);
        assert!(!notes[0].golden);
        assert!(!notes[0].melisma);
        assert!(notes[0].scored);
    }

    #[test]
    fn fold_to_target_wraps_octave() {
        assert_eq!(fold_to_target(72.0, Some(60.0)), 60.0);
        // One octave (12) above folds down; 11 semitones above folds to +11-12.
        assert_eq!(fold_to_target(71.0, Some(60.0)), 59.0);
        // 11 semitones below folds to +1.
        assert_eq!(fold_to_target(49.0, Some(60.0)), 61.0);
        assert_eq!(fold_to_target(72.0, None), 72.0);
    }

    #[test]
    fn active_and_nearest_pitch() {
        let notes = note_timings(&song_with(&[60, 62])); // 0-125ms, 125-250ms
        assert_eq!(active_pitch(100.0, &notes), Some(60.0));
        assert_eq!(active_pitch(125.0, &notes), Some(62.0));
        assert_eq!(active_pitch(300.0, &notes), None);
        assert_eq!(nearest_pitch(100.0, &notes), Some(60.0));
        // 50ms past the second note's end vs 175ms before the first.
        assert_eq!(nearest_pitch(300.0, &notes), Some(62.0));
        assert_eq!(nearest_pitch(-100.0, &notes), Some(60.0));
        assert_eq!(active_pitch(0.0, &[]), None);
        assert_eq!(nearest_pitch(0.0, &[]), None);
        // Rap has no pitch to fold to, unless there is nothing else.
        let mut mixed = notes.clone();
        mixed[1].rap = true;
        assert_eq!(nearest_pitch(300.0, &mixed), Some(60.0));
        mixed[0].scored = false;
        assert_eq!(nearest_pitch(300.0, &mixed), Some(62.0));
    }

    #[test]
    fn a_stricter_level_fills_less_of_the_note() {
        let r = sheet_layout(1920.0, 1080.0);
        assert_eq!(strictness(2.0, 2.0, 2, &r), 1.0);
        let hard = strictness(0.0, 2.0, 2, &r);
        let medium = strictness(1.0, 2.0, 2, &r);
        assert!(
            0.0 < hard && hard < medium && medium < 1.0,
            "{hard} {medium}"
        );
    }

    #[test]
    fn xy_mapping_and_visibility() {
        let r = sheet_layout(1280.0, 720.0);
        let (lo, hi) = (-6.0, 6.0);
        // Pitch lo maps to the bottom, hi to the top.
        assert_eq!(y_for(lo, lo, hi, &r), r.bottom());
        assert_eq!(y_for(hi, lo, hi, &r), r.top);
        let mid = y_for(0.0, lo, hi, &r);
        assert!((mid - (r.top + r.bottom()) / 2.0).abs() < 1e-4);
        // Clamped to the rect.
        assert_eq!(y_for(lo - 100.0, lo, hi, &r), r.bottom());
        assert_eq!(y_for(hi + 100.0, lo, hi, &r), r.top);

        // Playhead at now, half a window to the right.
        assert_eq!(x_for(1000.0, 1000.0, &r), r.playhead_x);
        assert!((x_for(3400.0, 1000.0, &r) - (r.playhead_x + r.width / 2.0)).abs() < 1e-3);

        assert!(visible(0.0, 500.0, 1000.0));
        assert!(!visible(0.0, 400.0, 1700.0)); // ends before now - 1250
        assert!(!visible(4700.0, 9000.0, 1000.0)); // starts after now + 3560
        assert!(visible(4500.0, 8000.0, 1000.0));
    }

    fn layout() -> SheetLayout {
        sheet_layout(1280.0, 720.0)
    }

    fn sample(t: f64, p: f64) -> PitchSample {
        PitchSample {
            time_ms: t,
            pitch: Some(p),
        }
    }

    fn silence(t: f64) -> PitchSample {
        PitchSample {
            time_ms: t,
            pitch: None,
        }
    }

    fn trace(samples: &[PitchSample], notes: &[NoteTiming], now: f64, tolerance: f64) -> Trace {
        build_trace(samples, notes, now, now, tolerance, (-6.0, 6.0), &layout())
    }

    /// Whether the newest part of the voice hits its note.
    fn ends_on_pitch(t: &Trace) -> bool {
        let hit = t.fills.last().map_or(f32::MIN, |fill| fill.x1);
        t.misses.last().is_none_or(|line| line[2] < hit)
    }

    #[test]
    fn hits_fill_their_note_and_never_leave_it() {
        let r = layout();
        let notes = note_timings(&song_with(&[0, 2])); // 0-125 ms, 125-250 ms
        let x = |ms| x_for(ms, 300.0, &r);
        // Within tolerance, an octave higher, and across the note change.
        let samples = [
            sample(-20.0, 0.0),
            sample(40.0, 0.8),
            sample(100.0, 12.0),
            sample(160.0, 2.0),
            sample(270.0, 2.0),
        ];
        let t = trace(&samples, &notes, 300.0, 1.0);
        assert_eq!(t.fills.len(), 2, "{t:?}");
        assert_eq!((t.fills[0].note, t.fills[1].note), (0, 1));
        assert_eq!((t.fills[0].x0, t.fills[0].x1), (x(0.0), x(125.0)));
        assert_eq!((t.fills[1].x0, t.fills[1].x1), (x(125.0), x(250.0)));
        assert!(!ends_on_pitch(&t), "the last sample is past the end");
    }

    #[test]
    fn silence_and_wrong_notes_leave_a_gap_in_the_fill() {
        let mut song = song_with(&[0]);
        song.lines[0].notes[0].length = 8.0; // 0-1000 ms
        let notes = note_timings(&song);
        for gap in [silence(300.0), sample(300.0, 6.0)] {
            let samples = [
                sample(100.0, 0.0),
                sample(200.0, 0.0),
                gap,
                sample(400.0, 0.0),
                sample(500.0, 0.0),
            ];
            let t = trace(&samples, &notes, 500.0, 1.0);
            assert_eq!(t.fills.len(), if gap.pitch.is_none() { 2 } else { 1 });
            assert_eq!(t.misses.len(), usize::from(gap.pitch.is_some()));
            assert!(ends_on_pitch(&t));
        }
    }

    #[test]
    fn hard_trace_uses_the_same_integer_pitch_rule_as_scoring_at_all_sizes() {
        let notes = note_timings(&song_with(&[0]));
        for (width, height) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let r = sheet_layout(width, height);
            let at = |pitch| {
                let samples = [sample(50.0, pitch), sample(100.0, pitch)];
                build_trace(&samples, &notes, 100.0, 100.0, 0.0, (-6.0, 6.0), &r)
            };
            let hit = at(12.49);
            assert!(hit.misses.is_empty() && hit.fills.len() == 1);
            let miss = at(12.51);
            assert!(miss.fills.is_empty());
            let y = miss.misses.last().unwrap()[3];
            assert!((y - y_for(0.51, -6.0, 6.0, &r)).abs() < 0.001);
        }
    }

    #[test]
    fn rap_is_hit_by_any_voice_and_freestyle_by_none() {
        let mut song = song_with(&[0]);
        let samples = [sample(50.0, 5.0), sample(100.0, -4.0)];
        song.lines[0].notes[0].note_type = NoteType::Rap;
        let t = trace(&samples, &note_timings(&song), 100.0, 0.0);
        assert_eq!(t.fills.len(), 1);
        assert!(t.misses.is_empty());

        song.lines[0].notes[0].note_type = NoteType::Freestyle;
        let samples = [sample(50.0, 0.0), sample(100.0, 0.0)];
        let t = trace(&samples, &note_timings(&song), 100.0, 2.0);
        assert!(t.fills.is_empty());
    }

    #[test]
    fn trace_follows_continuation_pitch_until_its_authored_end() {
        let mut song = song_with(&[0]);
        let mut melisma = song.lines[0].notes[0].clone();
        melisma.text = "~".into();
        melisma.pitch = 4;
        melisma.start_beat = 1.0;
        song.lines[0].notes.push(melisma);
        let targets = note_timings(&song);
        let samples = [sample(150.0, 4.0), sample(249.0, 4.0)];
        let t = trace(&samples, &targets, 249.0, 1.0);
        assert_eq!(t.fills.last().unwrap().note, 1);
        assert!(ends_on_pitch(&t));
        let late = [sample(250.0, 4.0), sample(270.0, 4.0)];
        let t = trace(&late, &targets, 270.0, 1.0);
        assert!(!ends_on_pitch(&t));
    }

    #[test]
    fn misses_connect_and_the_window_is_respected() {
        let notes = note_timings(&song_with(&[0]));
        let samples = [
            sample(-800.0, 6.0), // Older than the tail.
            sample(50.0, 6.0),
            sample(100.0, 5.0),
            sample(400.0, 5.0), // Beyond the hold time: a new line.
            sample(501.0, 5.0), // In the future.
        ];
        let t = trace(&samples, &notes, 500.0, 1.0);
        assert_eq!(t.misses.len(), 3);
        assert_eq!(t.misses[1][..2], t.misses[0][2..]);
        assert_ne!(t.misses[2][..2], t.misses[1][2..]);
        assert_eq!(t.misses[2][2], x_for(400.0, 500.0, &layout()));
    }

    #[test]
    fn six_players_share_a_bar_without_overlap() {
        let r = layout();
        assert!(note_height(2.0, 1, &r) > note_height(1.0, 1, &r));
        assert!(note_height(1.0, 1, &r) > note_height(0.0, 1, &r));
        assert_eq!(note_height(1.0, 1, &r), note_height(1.0, 2, &r));
        for (singers, tolerance) in (3..=6).flat_map(|n| [0.0, 1.0, 2.0].map(|t| (n, t))) {
            let height = note_height(tolerance, singers, &r);
            let band = |place| player_band(place, singers, height, 2.0);
            let bands: Vec<_> = (0..singers).map(band).collect();
            assert!(bands[0].1 >= 3.5, "a band stays visible: {bands:?}");
            for pair in bands.windows(2) {
                assert!((pair[0].0 + pair[0].1 - pair[1].0).abs() < 0.001);
            }
            let last = bands[singers - 1];
            assert!((last.0 + last.1 - (height - 2.0)).abs() < 0.001);
        }
    }

    #[test]
    fn note_visual_transitions() {
        assert_eq!(note_visual(0.0, 500.0, -100.0, None), NoteVisual::Upcoming);
        assert_eq!(note_visual(0.0, 500.0, 250.0, None), NoteVisual::Active);
        // Never red before the delayed microphone has been evaluated.
        assert_eq!(note_visual(0.0, 500.0, 500.0, None), NoteVisual::Pending);
        assert_eq!(
            note_visual(0.0, 500.0, 600.0, Some(true)),
            NoteVisual::ElapsedHit
        );
        assert_eq!(
            note_visual(0.0, 500.0, 600.0, Some(false)),
            NoteVisual::ElapsedMiss
        );
        // Active wins over a stale evaluation.
        assert_eq!(
            note_visual(0.0, 500.0, 100.0, Some(false)),
            NoteVisual::Active
        );
    }

    #[test]
    fn runs_tell_hits_from_wrong_notes_and_ignore_the_rests() {
        let note = |start_ms, end_ms, pitch| NoteTiming {
            start_ms,
            end_ms,
            pitch,
            golden: false,
            melisma: false,
            scored: true,
            rap: false,
        };
        let free = NoteTiming {
            scored: false,
            ..note(3_000.0, 4_000.0, 0.0)
        };
        let notes = [
            note(1_000.0, 2_000.0, 5.0),
            note(2_200.0, 2_800.0, 7.0),
            free,
        ];
        // Right for half of the first note, an octave higher; then four
        // semitones too low until the end of the freestyle note.
        let samples: Vec<_> = (0..200)
            .map(|i| i as f64 * 20.0)
            .map(|time_ms| PitchSample {
                time_ms,
                pitch: Some(if time_ms <= 1_500.0 { 17.2 } else { 1.1 }),
            })
            .collect();
        let runs = sung_runs(&samples, &notes, 0.0, 4_000.0, 1.0);
        let seen: Vec<_> = runs.iter().map(|r| (r.note, r.hit, r.pitch)).collect();
        assert_eq!(seen, [(0, true, 5.0), (0, false, 1.0), (1, false, 1.0)]);
        assert_eq!((runs[0].start_ms, runs[0].end_ms), (1_000.0, 1_500.0));
        assert_eq!((runs[1].start_ms, runs[1].end_ms), (1_500.0, 2_000.0));
        assert_eq!((runs[2].start_ms, runs[2].end_ms), (2_200.0, 2_800.0));
        // Nothing of what is still to come.
        let early = sung_runs(&samples, &notes, 0.0, 1_200.0, 1.0);
        assert_eq!((early.len(), early[0].end_ms), (1, 1_200.0));
        assert!(sung_runs(&[], &notes, 0.0, 4_000.0, 1.0).is_empty());
    }
}
