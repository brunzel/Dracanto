//! Everything the singing screen needs to know about a chart, computed once
//! when the song starts. All answers are pure functions of the song time, so a
//! pause, a skip or a restart can never leave a wrong picture behind.

use crate::sheet::{note_timings, NoteTiming};
use rsing_format::{medley, Song};
use std::collections::HashMap;

/// Shortest rest that belongs to the stage instead of the note sheet.
pub const BREAK_MS: f64 = 8_000.0;
/// The sheet is back this long before the singers come in.
pub const RETURN_MS: f64 = 4_000.0;
const HIDE_MS: f64 = 500.0;
const SHOW_MS: f64 = 400.0;
/// Results of the last note arrive this long after the microphone delay.
pub(crate) const SETTLE_MS: f64 = 700.0;

/// Semitones around the outermost notes of the visible lines.
const CAMERA_PADDING: f64 = 2.0;
const CAMERA_MIN_SPAN: f64 = 14.0;
/// Wider than needed by more than this: zoom in again.
const CAMERA_SLACK: f64 = 6.0;
const CAMERA_GLIDE_MS: f64 = 400.0;
/// Shorter gaps between two lines leave no time to move.
const CAMERA_MIN_GAP_MS: f64 = 160.0;

/// Most beats per second that the stage follows: Canti and the clicks.
pub const MAX_BEATS_PER_SECOND: f64 = 3.0;
/// The same for Canti beside the song list, where he bobs all the time.
pub const PREVIEW_BEATS_PER_SECOND: f64 = 1.6;
/// The clip `bob` bounces twice before it begins again.
const BOUNCES_PER_LOOP: f64 = 2.0;

/// One line of the chart in milliseconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineSpan {
    pub start_ms: f64,
    pub end_ms: f64,
    /// Range of its notes in [`SongModel::notes`].
    pub first: usize,
    pub last: usize,
    pub scored: bool,
}

/// A rest without anything to sing.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rest {
    /// End of the note before it; negative infinity in the intro.
    pub from_ms: f64,
    /// Start of the next note; infinity after the last one.
    pub to_ms: f64,
}

impl Rest {
    /// How much of the sheet and the lyrics is shown in this rest: they leave
    /// after the results of the last note, and come back in time.
    fn presence(&self, now_ms: f64, mic_delay_ms: f64) -> f32 {
        let ramp = |since: f64, duration: f64| {
            let t = (since / duration).clamp(0.0, 1.0);
            (t * t * (3.0 - 2.0 * t)) as f32
        };
        let hidden = ramp(
            now_ms - self.from_ms - mic_delay_ms.max(0.0) - SETTLE_MS,
            HIDE_MS,
        );
        let shown = ramp(now_ms - (self.to_ms - RETURN_MS), SHOW_MS);
        (1.0 - hidden).max(shown)
    }
}

/// The long rest that all these voices have together at this moment.
pub fn common_rest<'a>(
    voices: impl IntoIterator<Item = &'a SongModel>,
    now_ms: f64,
) -> Option<Rest> {
    let rests: Option<Vec<Rest>> = voices.into_iter().map(|v| v.long_rest(now_ms)).collect();
    let common = rests?.into_iter().reduce(|a, b| Rest {
        from_ms: a.from_ms.max(b.from_ms),
        to_ms: a.to_ms.min(b.to_ms),
    });
    // Two long rests can meet for a moment only.
    common.filter(|rest| rest.to_ms - rest.from_ms.max(0.0) >= BREAK_MS)
}

/// How much of a stage with these voices is shown: 1 while one of them has
/// something to sing, 0 in a long rest of all.
pub fn common_presence<'a>(
    voices: impl IntoIterator<Item = &'a SongModel>,
    now_ms: f64,
    mic_delay_ms: f64,
) -> f32 {
    common_rest(voices, now_ms).map_or(1.0, |rest| rest.presence(now_ms, mic_delay_ms))
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Glide {
    from_ms: f64,
    to_ms: f64,
    range: (f64, f64),
}

#[derive(Clone, Debug, Default)]
pub struct SongModel {
    pub notes: Vec<NoteTiming>,
    pub lines: Vec<LineSpan>,
    /// Sung stretches; pauses of a breath are part of them.
    pub sections: Vec<(f64, f64)>,
    pub choruses: Vec<(f64, f64)>,
    rests: Vec<Rest>,
    glides: Vec<Glide>,
    first_range: (f64, f64),
    beat_ms: f64,
    gap_ms: f64,
}

impl SongModel {
    /// `song` is one voice: a solo song or [`Song::voice`].
    pub fn new(song: &Song) -> Self {
        debug_assert!(!song.is_duet(), "every voice has a model of its own");
        let notes = note_timings(song);
        let mut lines = Vec::with_capacity(song.lines.len());
        let mut first = 0;
        for line in &song.lines {
            let last = first + line.notes.len();
            let own = &notes[first..last];
            lines.push(LineSpan {
                start_ms: own.iter().map(|n| n.start_ms).fold(f64::INFINITY, f64::min),
                end_ms: own
                    .iter()
                    .map(|n| n.end_ms)
                    .fold(f64::NEG_INFINITY, f64::max),
                first,
                last,
                scored: own.iter().any(|n| n.scored),
            });
            first = last;
        }
        let rests = rests(&notes);
        let (first_range, glides) = camera(&notes, &lines);
        Self {
            sections: sections(&notes),
            choruses: choruses(song, &lines),
            rests,
            glides,
            first_range,
            beat_ms: calm_beat_ms(song.metadata.bpm, MAX_BEATS_PER_SECOND),
            gap_ms: song.metadata.gap_ms as f64,
            notes,
            lines,
        }
    }

    /// Lowest and highest visible pitch at this moment. The view follows the
    /// melody between two lines and rests while anybody sings.
    pub fn pitch_range(&self, now_ms: f64, still: bool) -> (f64, f64) {
        let next = self.glides.partition_point(|glide| glide.from_ms <= now_ms);
        let Some(current) = next.checked_sub(1).map(|i| self.glides[i]) else {
            return self.first_range;
        };
        let before = next
            .checked_sub(2)
            .map_or(self.first_range, |i| self.glides[i].range);
        let t = (now_ms - current.from_ms) / (current.to_ms - current.from_ms).max(1.0);
        let t = if still {
            f64::from(t >= 0.5)
        } else {
            let t = t.clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };
        (
            before.0 + (current.range.0 - before.0) * t,
            before.1 + (current.range.1 - before.1) * t,
        )
    }

    /// The long rest around this moment, if there is one.
    pub fn long_rest(&self, now_ms: f64) -> Option<Rest> {
        self.rests
            .iter()
            .copied()
            .find(|rest| rest.from_ms <= now_ms && now_ms < rest.to_ms)
    }

    /// How much of the sheet and the lyrics is shown: 1 while there is
    /// something to sing, 0 in a long rest.
    pub fn presence(&self, now_ms: f64, mic_delay_ms: f64) -> f32 {
        let rest = self.long_rest(now_ms);
        rest.map_or(1.0, |rest| rest.presence(now_ms, mic_delay_ms))
    }

    /// Time since the running chorus began.
    pub fn chorus_age_ms(&self, now_ms: f64) -> Option<f64> {
        self.choruses
            .iter()
            .find(|(from, to)| (*from..*to).contains(&now_ms))
            .map(|(from, _)| now_ms - from)
    }

    /// Strength of the chorus light, 0 to 1: up at once, down over one bar.
    pub fn chorus_level(&self, now_ms: f64) -> f32 {
        const RISE_MS: f64 = 300.0;
        if let Some(age) = self.chorus_age_ms(now_ms) {
            return (age / RISE_MS).min(1.0) as f32;
        }
        let bar = (4.0 * self.beat_ms).max(1.0);
        self.choruses
            .iter()
            .filter(|(_, to)| *to <= now_ms)
            .map(|(_, to)| (1.0 - (now_ms - to) / bar).max(0.0) as f32)
            .fold(0.0, f32::max)
    }

    /// Length of the beat that the stage shows; zero without a usable tempo.
    pub fn visible_beat_ms(&self) -> f64 {
        self.beat_ms
    }

    /// Position in the visible beat and its number in the bar.
    pub fn beat(&self, now_ms: f64) -> Option<(f32, u8)> {
        if !(self.beat_ms.is_finite() && self.beat_ms > 0.0 && now_ms.is_finite()) {
            return None;
        }
        let beats = (now_ms - self.gap_ms) / self.beat_ms;
        Some((
            beats.rem_euclid(1.0) as f32,
            beats.floor().rem_euclid(4.0) as u8,
        ))
    }

    pub fn end_ms(&self) -> f64 {
        self.notes.iter().map(|n| n.end_ms).fold(0.0, f64::max)
    }
}

/// Length of the beat that is shown; zero without a usable tempo. Charts often
/// carry a multiple of the real tempo; halving it keeps Canti and the clicks calm.
fn calm_beat_ms(bpm: f64, most_per_second: f64) -> f64 {
    let mut beat = 60_000.0 / bpm;
    if !beat.is_finite() || beat <= 0.0 {
        return 0.0;
    }
    while 1000.0 / beat > most_per_second {
        beat *= 2.0;
    }
    beat
}

/// Position in the clip `bob` beside the song list, 0 to 1: one bounce per beat.
pub fn preview_bob_phase(audio_ms: f64, bpm: f64, gap_ms: f64) -> Option<f32> {
    let beat_ms = calm_beat_ms(bpm, PREVIEW_BEATS_PER_SECOND);
    if beat_ms <= 0.0 {
        return None;
    }
    let phase = (audio_ms - gap_ms) / (BOUNCES_PER_LOOP * beat_ms);
    phase.is_finite().then(|| phase.rem_euclid(1.0) as f32)
}

fn sections(notes: &[NoteTiming]) -> Vec<(f64, f64)> {
    const BREATH_MS: f64 = 2_000.0;
    let mut sections: Vec<(f64, f64)> = Vec::new();
    for note in notes {
        match sections.last_mut() {
            Some(last) if note.start_ms - last.1 <= BREATH_MS => last.1 = last.1.max(note.end_ms),
            _ => sections.push((note.start_ms, note.end_ms)),
        }
    }
    sections
}

fn rests(notes: &[NoteTiming]) -> Vec<Rest> {
    let mut rests = Vec::new();
    let mut sung_until = f64::NEG_INFINITY;
    for note in notes {
        // The intro counts from the start of the audio.
        if note.start_ms - sung_until.max(0.0) >= BREAK_MS {
            rests.push(Rest {
                from_ms: sung_until,
                to_ms: note.start_ms,
            });
        }
        sung_until = sung_until.max(note.end_ms);
    }
    if sung_until.is_finite() {
        rests.push(Rest {
            from_ms: sung_until,
            to_ms: f64::INFINITY,
        });
    }
    rests
}

/// Outermost pitches that a voice has to hit; spoken and free notes carry
/// arbitrary values and must not squeeze the melody.
fn melody(notes: &[NoteTiming]) -> Option<(f64, f64)> {
    notes
        .iter()
        .filter(|n| n.scored && !n.rap)
        .fold(None, |range, n| {
            let (lo, hi) = range.unwrap_or((n.pitch, n.pitch));
            Some((lo.min(n.pitch), hi.max(n.pitch)))
        })
}

fn union(a: Option<(f64, f64)>, b: Option<(f64, f64)>) -> Option<(f64, f64)> {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        (one, other) => one.or(other),
    }
}

/// The view for these pitches: some air around them, never narrower than a
/// little more than an octave.
fn framed((lo, hi): (f64, f64)) -> (f64, f64) {
    let (lo, hi) = (lo - CAMERA_PADDING, hi + CAMERA_PADDING);
    let missing = (CAMERA_MIN_SPAN - (hi - lo)).max(0.0) / 2.0;
    (lo - missing, hi + missing)
}

/// Where the view starts and how it moves between the lines. It always shows
/// the current and the next line.
fn camera(notes: &[NoteTiming], lines: &[LineSpan]) -> ((f64, f64), Vec<Glide>) {
    let melodies: Vec<_> = lines
        .iter()
        .map(|line| melody(&notes[line.first..line.last]))
        .collect();
    // Lines that follow each other without a gap are one view: nothing may
    // move while somebody sings.
    let mut groups: Vec<(usize, usize)> = Vec::new();
    for index in 0..lines.len() {
        let joined =
            index > 0 && lines[index].start_ms - lines[index - 1].end_ms < CAMERA_MIN_GAP_MS;
        match groups.last_mut() {
            Some(group) if joined => group.1 = index,
            _ => groups.push((index, index)),
        }
    }
    let mut range: Option<(f64, f64)> = None;
    let mut first = None;
    let mut glides = Vec::new();
    for &(from, to) in &groups {
        let ahead = (to + 1).min(lines.len() - 1);
        let Some(needed) = melodies[from..=ahead]
            .iter()
            .fold(None, |a, b| union(a, *b))
        else {
            continue;
        };
        let wanted = framed(needed);
        let fits = range.is_some_and(|(lo, hi)| {
            needed.0 >= lo + 1.0
                && needed.1 <= hi - 1.0
                && (hi - lo) - (wanted.1 - wanted.0) <= CAMERA_SLACK
        });
        if fits {
            continue;
        }
        if range.is_some() {
            let gap_from = lines[from - 1].end_ms;
            let gap = lines[from].start_ms - gap_from;
            let glide = gap.min(CAMERA_GLIDE_MS);
            // In the middle of the gap, but soon after the last note of a long one.
            let start = gap_from + ((gap - glide) / 2.0).min(300.0);
            glides.push(Glide {
                from_ms: start,
                to_ms: start + glide,
                range: wanted,
            });
        }
        first.get_or_insert(wanted);
        range = Some(wanted);
    }
    (
        first.unwrap_or_else(|| crate::sheet::pitch_range(notes)),
        glides,
    )
}

/// Repeated lyrics are a useful sign of a chorus; an authored medley section
/// counts as one, too.
fn choruses(song: &Song, lines: &[LineSpan]) -> Vec<(f64, f64)> {
    const MIN_MS: f64 = 8_000.0;
    let normalized: Vec<String> = song
        .lines
        .iter()
        .map(|line| {
            line.lyric()
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|word| !word.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    let mut count: HashMap<&str, usize> = HashMap::new();
    for text in normalized.iter().filter(|text| !text.is_empty()) {
        *count.entry(text).or_default() += 1;
    }
    let repeated: Vec<bool> = normalized
        .iter()
        .map(|text| count.get(text.as_str()).is_some_and(|n| *n > 1))
        .collect();
    let mut found: Vec<(f64, f64)> = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        if !repeated[index] {
            index += 1;
            continue;
        }
        let (mut end, mut hits) = (index, 1);
        for next in index + 1..lines.len() {
            if lines[next].start_ms - lines[next - 1].end_ms > BREAK_MS || next - end > 2 {
                break;
            }
            if repeated[next] {
                let total = next - index + 1;
                if (hits + 1) as f64 / (total as f64) < 0.6 {
                    break;
                }
                (end, hits) = (next, hits + 1);
            }
        }
        let span = (lines[index].start_ms, lines[end].end_ms);
        if end > index && span.1 - span.0 >= MIN_MS {
            found.push(span);
        }
        index = end + 1;
    }
    let sung: f64 = lines.iter().map(|l| (l.end_ms - l.start_ms).max(0.0)).sum();
    // A song that repeats itself all the time has no special part.
    if found.iter().map(|(from, to)| to - from).sum::<f64>() > sung * 0.7 {
        found.clear();
    }
    if let Some(tagged) = medley::select(song).filter(|m| !m.automatic) {
        let (from, to) = (tagged.start_ms(song), tagged.end_ms(song));
        if !found.iter().any(|(a, b)| *a < to && from < *b) {
            found.push((from, to));
            found.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::parse_song;

    /// 62.5 ms per beat.
    fn song(body: &str) -> SongModel {
        SongModel::new(&parse_song(&format!("#BPM:240\n#GAP:0\n{body}E")))
    }

    #[test]
    fn sections_join_breaths_and_split_at_breaks() {
        let model = song(": 16 16 0 a\n: 48 16 0 b\n- 64\n: 176 16 0 c\n");
        assert_eq!(model.sections, [(1000.0, 4000.0), (11000.0, 12000.0)]);
        assert!(SongModel::new(&Song::default()).sections.is_empty());
    }

    #[test]
    fn a_long_rest_hides_the_sheet_and_returns_it_before_the_entry() {
        // Sung 0-1 s and 21-22 s.
        let model = song(": 0 16 0 a\n- 16\n: 336 16 0 b\n");
        let shown = |ms| model.presence(ms, 200.0);
        assert_eq!(shown(500.0), 1.0);
        assert_eq!(shown(1800.0), 1.0, "the last result is still coming");
        assert_eq!(shown(2500.0), 0.0);
        assert_eq!(shown(16_900.0), 0.0);
        assert_eq!(shown(17_400.0), 1.0);
        assert_eq!(shown(21_500.0), 1.0);
        assert_eq!(shown(60_000.0), 0.0, "the ending belongs to the stage");
        let rest = model.long_rest(10_000.0).unwrap();
        assert_eq!((rest.from_ms, rest.to_ms), (1000.0, 21_000.0));
        // An intro of 8 s or more starts hidden, a shorter one is shown.
        let intro = song(": 160 16 0 a\n");
        assert_eq!(intro.presence(0.0, 200.0), 0.0);
        assert_eq!(intro.presence(6_500.0, 200.0), 1.0);
        assert_eq!(song(": 100 16 0 a\n").presence(0.0, 200.0), 1.0);
    }

    #[test]
    fn a_stage_with_two_voices_rests_only_where_both_do() {
        // Notes at 0-2 and 32-34 s, and at 0-2, 12-14 and 32-34 s.
        let one = song(": 0 32 0 a\n- 32\n: 512 32 0 b\n");
        let two = song(": 0 32 0 a\n- 32\n: 192 32 0 b\n- 224\n: 512 32 0 c\n");
        let rest = |ms| common_rest([&one, &two], ms).map(|rest| (rest.from_ms, rest.to_ms));
        assert_eq!(rest(1_000.0), None);
        assert_eq!(rest(6_000.0), Some((2_000.0, 12_000.0)));
        assert_eq!(rest(13_000.0), None, "one of them sings");
        assert_eq!(rest(20_000.0), Some((14_000.0, 32_000.0)));
        assert_eq!(common_rest([&one], 13_000.0), one.long_rest(13_000.0));
        assert_eq!(common_presence([&one, &two], 13_000.0, 200.0), 1.0);
        assert_eq!(common_presence([&one, &two], 20_000.0, 200.0), 0.0);
        // Two rests that meet for six seconds do not empty the stage.
        let late = song(": 0 256 0 a\n- 256\n: 512 32 0 b\n");
        let early = song(": 0 32 0 a\n- 32\n: 352 192 0 b\n");
        assert!(late.long_rest(18_000.0).is_some() && early.long_rest(18_000.0).is_some());
        assert_eq!(common_rest([&late, &early], 18_000.0), None);
    }

    #[test]
    fn the_view_follows_the_melody_only_between_lines() {
        // Low line, 500 ms gap, high line, 500 ms gap, higher line.
        let model = song(": 0 16 0 a\n- 16\n: 24 16 12 b\n- 40\n: 48 16 24 c\n");
        let at = |ms| model.pitch_range(ms, false);
        assert_eq!(at(0.0), (-2.0, 14.0));
        assert_eq!(at(999.0), at(0.0));
        assert_eq!(at(1500.0), (10.0, 26.0));
        let middle = at(1250.0);
        assert!(middle.0 > -2.0 && middle.0 < 10.0);
        // The last line alone keeps the view it already fits into.
        assert_eq!(at(9_000.0), at(1500.0));
        // Without motion there is one step and no position in between.
        assert_eq!(model.pitch_range(1240.0, true), (-2.0, 14.0));
        assert_eq!(model.pitch_range(1260.0, true), (10.0, 26.0));
        for line in &model.lines {
            for note in &model.notes[line.first..line.last] {
                for ms in [note.start_ms, note.end_ms] {
                    assert_eq!(at(note.start_ms), at(ms), "still while a note sounds");
                    assert!(at(ms).0 < note.pitch && note.pitch < at(ms).1);
                }
            }
        }
    }

    #[test]
    fn lines_without_a_gap_share_one_view() {
        let model = song(": 0 16 0 a\n- 16\n: 17 16 20 b\n- 33\n: 34 16 0 c\n");
        assert!(model.glides.is_empty());
        assert_eq!(model.pitch_range(0.0, false), (-2.0, 22.0));
    }

    #[test]
    fn free_and_spoken_notes_do_not_squeeze_the_melody() {
        let model = song(": 0 4 5 a\nF 4 4 64 b\nR 8 4 -40 c\n: 12 4 9 d\n");
        assert_eq!(model.pitch_range(0.0, false), (0.0, 14.0));
        // Without any melody everything is shown.
        let spoken = song("R 0 4 0 a\nR 4 4 30 b\n");
        assert_eq!(spoken.pitch_range(0.0, false), (-3.0, 33.0));
        assert_eq!(song("").pitch_range(0.0, false), (-24.0, 24.0));
    }

    #[test]
    fn a_wide_passage_does_not_keep_the_view_wide() {
        let model = song(
            ": 0 8 0 a\n: 8 8 24 b\n- 16\n: 32 16 5 c\n- 48\n: 64 16 6 d\n- 80\n: 96 16 5 e\n",
        );
        let span = |ms| {
            let (lo, hi) = model.pitch_range(ms, false);
            hi - lo
        };
        assert_eq!(span(0.0), 28.0);
        assert_eq!(span(6_500.0), CAMERA_MIN_SPAN);
    }

    #[test]
    fn repeated_lines_are_a_chorus() {
        let line = |start: usize, text: &str| {
            format!(
                ": {start} 40 0 {text}\n: {} 20 0  ho\n- {}\n",
                start + 40,
                start + 62
            )
        };
        let mut body = String::new();
        for (i, text) in [
            "one", "two", "shine", "bright", "three", "four", "shine", "bright",
        ]
        .into_iter()
        .enumerate()
        {
            body += &line(i * 80, text);
        }
        let model = song(&body);
        assert_eq!(model.choruses.len(), 2, "{:?}", model.choruses);
        assert_eq!(model.choruses[0].0, model.lines[2].start_ms);
        assert_eq!(model.choruses[0].1, model.lines[3].end_ms);
        assert_eq!(model.chorus_age_ms(100.0), None);
        assert_eq!(
            model.chorus_age_ms(model.lines[6].start_ms + 5.0),
            Some(5.0)
        );
        // The same words all the time are not a special part.
        let body: String = (0..8).map(|i| line(i * 80, "again")).collect();
        assert!(song(&body).choruses.is_empty());
    }

    #[test]
    fn the_stage_follows_at_most_three_beats_per_second() {
        for bpm in [60.0, 97.5, 120.0, 180.0, 240.0, 333.0, 480.0, 600.0, 960.0] {
            let mut song = parse_song("#BPM:100\n#GAP:0\n: 0 4 0 a\nE");
            song.metadata.bpm = bpm;
            let beat_ms = SongModel::new(&song).visible_beat_ms();
            assert!((333.0..=1_000.0).contains(&beat_ms), "{bpm}: {beat_ms}");
        }
        let mut broken = Song::default();
        broken.metadata.bpm = 0.0;
        assert_eq!(SongModel::new(&broken).beat(100.0), None);
    }

    #[test]
    fn canti_bobs_calmly_beside_the_song_list_and_in_time() {
        for bpm in [40.0, 60.0, 96.0, 107.0, 143.0, 220.0, 286.0, 396.0, 960.0] {
            let beat_ms = calm_beat_ms(bpm, PREVIEW_BEATS_PER_SECOND);
            assert!(1_000.0 / beat_ms <= PREVIEW_BEATS_PER_SECOND, "{bpm}");
            // Every second, fourth or eighth beat of the song, never one between.
            let beats = beat_ms * bpm / 60_000.0;
            assert!((beats.log2() - beats.log2().round()).abs() < 1e-9, "{bpm}");
            // A bounce begins with each of these beats: at 0 and in the middle.
            for k in 0..5 {
                let phase = preview_bob_phase(250.0 + f64::from(k) * beat_ms, bpm, 250.0);
                let bounce = (2.0 * phase.expect("a phase")).rem_euclid(1.0);
                assert!(bounce.min(1.0 - bounce) < 1e-4, "{bpm}: {bounce}");
            }
        }
        // 60 BPM is calm enough as it is, 120 is halved.
        for (ms, bpm, expected) in [
            (250.0, 60.0, 0.0),
            (750.0, 60.0, 0.25),
            (1_250.0, 60.0, 0.5),
            (2_250.0, 60.0, 0.0),
            (0.0, 60.0, 0.875),
            (1_250.0, 120.0, 0.5),
            (2_250.0, 120.0, 0.0),
        ] {
            assert_eq!(preview_bob_phase(ms, bpm, 250.0), Some(expected), "{bpm}");
        }
        for bpm in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(preview_bob_phase(250.0, bpm, 0.0), None);
        }
        assert_eq!(preview_bob_phase(f64::NAN, 120.0, 0.0), None);
        assert_eq!(preview_bob_phase(250.0, 120.0, f64::INFINITY), None);
    }
}
