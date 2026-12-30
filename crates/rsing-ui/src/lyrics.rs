//! Two-line karaoke lyrics: the pure timing/highlight model and the function
//! that draws it.

use crate::lyric_look::{self, LyricLook};
use crate::song_model::{BREAK_MS, SETTLE_MS};
use crate::stage_layout::StageLayout;
use rsing_format::{beat_to_ms, Line};
use rsing_library::{LyricEffect, NoteNames};
use rsing_render::{
    Color, DrawList, FontFamily, FontSpec, Gpu, Rect, TextRenderer, Weight, ACCENT, GOLD,
    LYRICS_NEXT, ON_SCRIM, SCRIM,
};

/// Per-syllable char range + timing window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteHighlight {
    pub char_start: usize,
    pub char_end: usize,
    pub start_ms: f64,
    pub end_ms: f64,
    /// Any part of the syllable is worth double.
    pub golden: bool,
    pub rap: bool,
    /// Sung as everybody likes; its letters lean.
    pub free: bool,
}

/// Build a line's display string and per-syllable char ranges + timing.
///
/// Melisma notes (`~`) have no text. With `tildes` the tilde itself stands behind the
/// syllable, with a time of its own. Without, their time is merged into the previous
/// syllable so the vowel stays highlighted while it is held.
pub fn build_line_lyric(
    line: &Line,
    bpm: f64,
    gap_ms: f64,
    tildes: bool,
) -> (String, Vec<NoteHighlight>) {
    let mut parts: Vec<String> = Vec::new();
    let mut highlights: Vec<NoteHighlight> = Vec::new();
    let mut pos = 0usize;
    for n in &line.notes {
        let start_ms = beat_to_ms(n.start_beat, bpm, gap_ms);
        let end_ms = beat_to_ms(n.end_beat(), bpm, gap_ms);
        if n.is_melisma() && !tildes {
            if let Some(last) = highlights.last_mut() {
                last.end_ms = last.end_ms.max(end_ms);
                last.golden |= n.note_type.golden();
            }
            continue;
        }
        if n.space_before && !parts.is_empty() {
            parts.push(" ".to_string());
            pos += 1;
        }
        let start = pos;
        let syllable = if tildes { n.with_tildes() } else { &n.text };
        parts.push(syllable.to_string());
        pos += syllable.chars().count();
        highlights.push(NoteHighlight {
            char_start: start,
            char_end: pos,
            start_ms,
            end_ms,
            golden: n.note_type.golden(),
            rap: n.note_type.rap(),
            free: !n.note_type.scored(),
        });
    }
    (parts.join(""), highlights)
}

impl NoteHighlight {
    /// How much of the syllable is sung at this moment, 0 to 1.
    pub fn progress_at(&self, elapsed_ms: f64) -> f64 {
        let span = self.end_ms - self.start_ms;
        if elapsed_ms >= self.end_ms {
            1.0
        } else if elapsed_ms <= self.start_ms || span <= 0.0 {
            0.0
        } else {
            (elapsed_ms - self.start_ms) / span
        }
    }
}

/// Longest time a line is shown before its first note.
const MAX_LEAD_MS: f64 = 3_000.0;
/// Shortest rest that is long enough to lose the entry.
const CUE_REST_MS: f64 = 4_000.0;

/// End of the last note of a line; the phrase marker can fall anywhere in the
/// rest. Held vowels count.
fn sung_until(line: &Line, bpm: f64, gap_ms: f64) -> Option<f64> {
    line.notes
        .iter()
        .map(|note| note.end_beat())
        .reduce(f64::max)
        .map(|beat| beat_to_ms(beat, bpm, gap_ms))
}

/// Longest hand-over from one line to the next. Below the shortest one the
/// lines change at once.
const TAKEOVER_MS: f64 = 250.0;
const MIN_TAKEOVER_MS: f64 = 60.0;

/// When line `index` begins to take the place of the previous one, and how
/// long that takes. It always ends before the first syllable.
fn takeover(lines: &[Line], index: usize, bpm: f64, gap_ms: f64) -> (f64, f64) {
    let onset = beat_to_ms(lines[index].start_beat(), bpm, gap_ms);
    let end = sung_until(&lines[index - 1], bpm, gap_ms).unwrap_or(onset);
    let gap = (onset - end).max(0.0);
    let lead = (gap / 2.0).min(MAX_LEAD_MS);
    let mut duration = gap.min(TAKEOVER_MS);
    if duration < MIN_TAKEOVER_MS {
        duration = 0.0;
    }
    (onset - lead.max(duration), duration)
}

/// Display the next line halfway through a rest, up to three seconds early.
/// The first line is visible during the intro. Empty songs return -1.
pub fn current_line_index(lines: &[Line], bpm: f64, gap_ms: f64, elapsed_ms: f64) -> i64 {
    for next in 1..lines.len() {
        if elapsed_ms < beat_to_ms(lines[next].start_beat(), bpm, gap_ms) {
            let (start, _) = takeover(lines, next, bpm, gap_ms);
            return next as i64 - i64::from(elapsed_ms < start);
        }
    }
    lines.len() as i64 - 1
}

/// How far line `index` has taken the place of its predecessor, 0 to 1.
pub fn takeover_progress(
    lines: &[Line],
    index: usize,
    bpm: f64,
    gap_ms: f64,
    elapsed_ms: f64,
) -> f64 {
    if index == 0 || index >= lines.len() {
        return 1.0;
    }
    let (start, duration) = takeover(lines, index, bpm, gap_ms);
    if duration <= 0.0 {
        return f64::from(elapsed_ms >= start);
    }
    ((elapsed_ms - start) / duration).clamp(0.0, 1.0)
}

/// How far a sung line has faded away in the rest that follows it, 0 to 1.
/// Beside a singing partner a finished line would look like text still to sing.
fn sung_away(lines: &[Line], index: usize, bpm: f64, gap_ms: f64, elapsed_ms: f64) -> f32 {
    const FADE_MS: f64 = 700.0;
    let Some(end) = lines.get(index).and_then(|l| sung_until(l, bpm, gap_ms)) else {
        return 0.0;
    };
    let next = lines.get(index + 1);
    let next = next.map_or(f64::INFINITY, |l| beat_to_ms(l.start_beat(), bpm, gap_ms));
    if next - end < CUE_REST_MS {
        return 0.0;
    }
    ((elapsed_ms - end - SETTLE_MS) / FADE_MS).clamp(0.0, 1.0) as f32
}

/// Milliseconds until the singers come in, during the last three seconds of
/// the intro or of a long rest.
pub fn entry_cue(lines: &[Line], bpm: f64, gap_ms: f64, elapsed_ms: f64) -> Option<f64> {
    let index = current_line_index(lines, bpm, gap_ms, elapsed_ms);
    let line = lines.get(usize::try_from(index).ok()?)?;
    let onset = beat_to_ms(line.start_beat(), bpm, gap_ms);
    let rested = match index {
        0 => true,
        _ => sung_until(&lines[index as usize - 1], bpm, gap_ms)
            .is_some_and(|end| onset - end >= CUE_REST_MS),
    };
    let remaining = onset - elapsed_ms;
    (rested && remaining > 0.0 && remaining <= MAX_LEAD_MS).then_some(remaining)
}

/// Sizes and places of the two lines, authored at 1280x720.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Metrics {
    cap: f32,
    /// A line that would get smaller than this breaks into two rows.
    one_row: f32,
    two_rows: f32,
    floor: f32,
    next_cap: f32,
    next_floor: f32,
    current_y: f32,
    next_y: f32,
    /// Two rows have no room for the next line below them. They stand here.
    middle_y: Option<f32>,
    /// Room above the current line, below the next one, and below a line that
    /// none follows.
    pads: [f32; 3],
    /// The words of two voices are smaller. In a small window the bar below
    /// them would be thinner than a pixel, so it lies on whole ones.
    whole_pixels: bool,
    /// Distance of two rows of one line in font sizes.
    row_pitch: f32,
    /// The dots before an entry stand above the first word instead of beside it.
    dots_above: bool,
    max_width: f32,
    center_x: f32,
    scale: f32,
}

const ROW_PITCH: f32 = 1.12;

impl Metrics {
    fn new(layout: &StageLayout, storey: usize, large: bool, alone: bool) -> Self {
        let s = layout.scale;
        // Three rows of sheets leave as little room as two voices do.
        let shared = layout.voices > 1 || (layout.compact_lyrics() && !alone);
        let sizes = match (shared, alone, large) {
            (_, true, _) => (64.0, 46.0, 52.0, 40.0, 50.0, 32.0),
            (true, _, true) => (46.0, 34.0, 38.0, 30.0, 34.0, 26.0),
            (true, ..) => (40.0, 30.0, 33.0, 28.0, 27.0, 21.0),
            (_, _, true) => (60.0, 46.0, 48.0, 38.0, 42.0, 30.0),
            _ => (48.0, 36.0, 40.0, 30.0, 38.0, 24.0),
        };
        let area = layout.storey(storey).lyrics;
        let (current_y, next_y) = match (shared, alone) {
            (true, true) => {
                let area = layout.words(storey);
                (area.y + 108.0 * s, area.y + 210.0 * s)
            }
            (false, true) => (
                layout.height * 0.5 - 30.0 * s,
                layout.height * 0.5 + 74.0 * s,
            ),
            (true, _) if large => (area.y + 34.0 * s, area.y + 84.0 * s),
            (true, _) => (area.y + 30.0 * s, area.y + 73.0 * s),
            _ if large => (area.y + 62.0 * s, area.y + 150.0 * s),
            _ => (area.y + 54.0 * s, area.y + 126.0 * s),
        };
        let tight = shared && !alone;
        Self {
            cap: sizes.0 * s,
            one_row: sizes.1 * s,
            two_rows: sizes.2 * s,
            floor: sizes.3 * s,
            next_cap: sizes.4 * s,
            next_floor: sizes.5 * s,
            current_y,
            next_y,
            middle_y: tight.then_some(area.y + area.h / 2.0),
            pads: if tight {
                [4.0, 4.0, 8.0]
            } else {
                [8.0, 6.0, 12.0]
            },
            whole_pixels: shared,
            row_pitch: ROW_PITCH,
            dots_above: false,
            // Windows are never this narrow, but a size must stay a size.
            max_width: (area.w - 56.0 * s).max(40.0 * s),
            center_x: layout.width / 2.0,
            scale: s,
        }
    }

    /// The words inside a fixed bar: as small as those of two voices.
    fn in_bar(bar: Rect, large: bool, s: f32) -> Self {
        let sizes = match large {
            true => (46.0, 34.0, 38.0, 30.0, 34.0, 26.0),
            false => (40.0, 30.0, 33.0, 28.0, 27.0, 21.0),
        };
        Self {
            cap: sizes.0 * s,
            one_row: sizes.1 * s,
            two_rows: sizes.2 * s,
            floor: sizes.3 * s,
            next_cap: sizes.4 * s,
            next_floor: sizes.5 * s,
            current_y: bar.y + bar.h * 0.31,
            next_y: bar.y + bar.h * if large { 0.79 } else { 0.76 },
            middle_y: Some(bar.centery()),
            pads: [0.0; 3],
            whole_pixels: true,
            row_pitch: ROW_PITCH,
            dots_above: false,
            max_width: (bar.w - 56.0 * s).max(40.0 * s),
            center_x: bar.centerx(),
            scale: s,
        }
    }

    /// The line of a voice that nobody sings here: small, above the countdown
    /// of the rest in which it is read.
    fn aside(layout: &StageLayout, large: bool) -> Self {
        let whole = Self::new(layout, 0, large, false);
        let (s, cap) = (whole.scale, if large { 36.0 } else { 30.0 });
        Self {
            cap: cap * s,
            one_row: 24.0 * s,
            two_rows: 24.0 * s,
            floor: 20.0 * s,
            next_cap: cap * s,
            next_floor: 22.0 * s,
            // Above the countdown, however far down the notes would reach.
            current_y: layout.height - if large { 221.0 } else { 191.0 } * s,
            max_width: whole.max_width * 0.8,
            ..whole
        }
    }

    /// Karaoke: nothing else is on the screen, so the words are as large as they can
    /// be. Two voices share the height, and `area` is the part of one of them.
    fn for_all(area: Rect, shared: bool, large: bool, s: f32) -> Self {
        let sizes = match (shared, large) {
            (false, true) => (92.0, 62.0, 76.0, 44.0, 54.0, 36.0),
            (false, false) => (74.0, 52.0, 62.0, 38.0, 46.0, 32.0),
            (true, true) => (62.0, 44.0, 50.0, 36.0, 40.0, 28.0),
            (true, false) => (52.0, 38.0, 43.0, 32.0, 34.0, 25.0),
        };
        Self {
            cap: sizes.0 * s,
            one_row: sizes.1 * s,
            two_rows: sizes.2 * s,
            floor: sizes.3 * s,
            next_cap: sizes.4 * s,
            next_floor: sizes.5 * s,
            current_y: area.y + area.h * 0.37,
            next_y: area.y + area.h * 0.86,
            middle_y: None,
            pads: [0.0; 3],
            whole_pixels: false,
            // The line that follows the words has to fit between two rows.
            row_pitch: 1.3,
            dots_above: true,
            max_width: area.w.max(40.0 * s),
            center_x: area.centerx(),
            scale: s,
        }
    }

    /// Whether a line leaves no room for the next one.
    fn alone_with(&self, line: &Laid) -> bool {
        self.middle_y.is_some() && line.rows.len() > 1
    }

    /// Center of a line while it is sung.
    fn center_y(&self, line: &Laid) -> f32 {
        let middle = self.middle_y.filter(|_| self.alone_with(line));
        middle.unwrap_or(self.current_y)
    }
}

/// One row of a prepared line. Positions are relative to its left edge.
#[derive(Clone, Debug, Default)]
struct Row {
    text: String,
    width: f32,
    /// Index of the syllable and the stretch it covers.
    marks: Vec<(usize, f32, f32)>,
}

#[derive(Clone, Debug, Default)]
struct Laid {
    size: f32,
    rows: Vec<Row>,
    preview_size: f32,
    preview: Row,
    highlights: Vec<NoteHighlight>,
}

/// Prepared lines of the running song. Shaping is the expensive part of text,
/// so every line is measured once per window size and lyrics size.
#[derive(Debug, Default)]
pub struct LyricsCache {
    key: Option<Metrics>,
    lines: Vec<Option<std::rc::Rc<Laid>>>,
    look: LyricLook,
}

impl LyricsCache {
    /// How the words look from now on.
    pub fn set_look(&mut self, look: LyricLook) {
        if (look.names, look.tildes) != (self.look.names, self.look.tildes) {
            self.lines.clear();
        }
        self.look = look;
    }

    fn line(
        &mut self,
        text: &mut TextRenderer,
        scene: &LyricsScene<'_>,
        m: &Metrics,
        index: usize,
    ) -> Option<std::rc::Rc<Laid>> {
        if self.key != Some(*m) || self.lines.len() != scene.lines.len() {
            self.key = Some(*m);
            self.lines = vec![None; scene.lines.len()];
        }
        let slot = self.lines.get_mut(index)?;
        if slot.is_none() {
            let line = &scene.lines[index];
            let named = (self.look.names != NoteNames::Off)
                .then(|| lyric_look::with_note_names(line, self.look.names));
            let line = named.as_ref().unwrap_or(line);
            let tildes = self.look.tildes;
            let line = lay_out(text, line, scene.bpm, scene.gap_ms, tildes, m);
            *slot = Some(std::rc::Rc::new(line));
        }
        slot.clone()
    }
}

fn bold(size: f32) -> FontSpec {
    FontSpec {
        family: FontFamily::Body,
        weight: Weight::Bold,
        size,
    }
}

/// Largest size up to `cap` at which text of this width fits.
fn fitted(width_at_cap: f32, cap: f32, max_width: f32) -> f32 {
    let size = cap * (max_width / width_at_cap.max(1.0)).min(1.0);
    size.floor().max(1.0)
}

/// Where a long line breaks into two rows: near the middle, there after a
/// punctuation mark or in the longest pause. `starts` holds the left edge of
/// each syllable; the result is the syllable that begins the second row.
fn row_break(chars: &[char], highlights: &[NoteHighlight], starts: &[f32], width: f32) -> usize {
    const NEAR: f32 = 0.15;
    let spaced = |i: usize| {
        let at = highlights[i].char_start;
        at > 0 && chars[at - 1].is_whitespace()
    };
    // A tilde belongs to the syllable before it.
    let held = |i: usize| chars.get(highlights[i].char_start) == Some(&'~');
    // Scripts without spaces may break at every syllable.
    let any_space = (1..highlights.len()).any(spaced);
    let from_middle = |i: usize| (starts[i] / width.max(1.0) - 0.5).abs();
    let candidates: Vec<usize> = (1..highlights.len())
        .filter(|&i| spaced(i) || !any_space && !held(i))
        .collect();
    let nearest = |of: &mut dyn Iterator<Item = usize>| {
        of.min_by(|&a, &b| from_middle(a).total_cmp(&from_middle(b)))
    };
    let near: Vec<usize> = candidates
        .iter()
        .copied()
        .filter(|&i| from_middle(i) <= NEAR)
        .collect();
    let punctuated = |i: &usize| {
        let before = chars[..highlights[*i].char_start].iter().rev();
        before
            .copied()
            .find(|c| !c.is_whitespace() && *c != '~')
            .is_some_and(|c| ",;:.!?…–—、。，！？".contains(c))
    };
    if let Some(i) = nearest(&mut near.iter().copied().filter(|i| punctuated(i))) {
        return i;
    }
    let pause = |i: usize| highlights[i].start_ms - highlights[i - 1].end_ms;
    let longest = near.iter().map(|&i| pause(i)).fold(0.0, f64::max);
    if longest > 0.0 {
        let mut paused = near.iter().copied().filter(|&i| pause(i) >= longest);
        if let Some(i) = nearest(&mut paused) {
            return i;
        }
    }
    nearest(&mut candidates.iter().copied()).unwrap_or(0)
}

fn lay_out(
    text: &mut TextRenderer,
    line: &Line,
    bpm: f64,
    gap_ms: f64,
    tildes: bool,
    m: &Metrics,
) -> Laid {
    let (lyric, highlights) = build_line_lyric(line, bpm, gap_ms, tildes);
    let chars: Vec<char> = lyric.chars().collect();
    let mut width = |value: &str, size: f32| text.measure(value, bold(size), None).0;
    let part = |from: usize, to: usize| -> String {
        let row: String = chars[from.min(chars.len())..to.min(chars.len())]
            .iter()
            .collect();
        row.trim().to_string()
    };
    let whole = width(&lyric, m.cap);
    let mut size = fitted(whole, m.cap, m.max_width);
    let mut breaks = 0;
    if size < m.one_row || fitted(whole, m.next_cap, m.max_width) < m.next_floor {
        let starts: Vec<f32> = highlights
            .iter()
            .map(|h| width(&part(0, h.char_start), m.cap))
            .collect();
        breaks = row_break(&chars, &highlights, &starts, whole);
    }
    let cut = highlights.get(breaks).map_or(0, |h| h.char_start);
    // Rows as ranges of characters.
    let halves = [(0, cut), (cut, chars.len())];
    let ranges: &[(usize, usize)] = if size < m.one_row && cut > 0 {
        let widest = halves
            .iter()
            .map(|&(from, to)| width(&part(from, to), m.cap))
            .fold(0.0, f32::max);
        size = fitted(widest, m.cap, m.max_width).min(m.two_rows);
        &halves
    } else {
        &halves[1..]
    };
    let ranges: Vec<(usize, usize)> = match ranges {
        [_] => vec![(0, chars.len())],
        two => two.to_vec(),
    };
    // Below the floor the words would be unreadable; then the margin shrinks.
    let widest = |width: &mut dyn FnMut(&str, f32) -> f32, size: f32| {
        ranges
            .iter()
            .map(|&(from, to)| width(&part(from, to), size))
            .fold(0.0, f32::max)
    };
    if size < m.floor && widest(&mut width, m.floor) <= m.max_width + 40.0 * m.scale {
        size = m.floor;
    }
    while size > 12.0 * m.scale && widest(&mut width, size) > m.max_width + 40.0 * m.scale {
        size -= 1.0;
    }
    let mut row = |from: usize, to: usize, size: f32, more: bool| {
        let mut text = part(from, to);
        if more {
            text.push('…');
        }
        let lead = chars[from..to]
            .iter()
            .take_while(|c| c.is_whitespace())
            .count();
        let marks = highlights
            .iter()
            .enumerate()
            .filter(|(_, h)| h.char_start >= from && h.char_start < to)
            .map(|(index, h)| {
                let prefix = |end: usize| -> String {
                    chars[from + lead..end.clamp(from + lead, to)]
                        .iter()
                        .collect()
                };
                let x0 = width(&prefix(h.char_start), size);
                (index, x0, width(&prefix(h.char_end), size))
            })
            .collect();
        Row {
            width: width(&text, size),
            text,
            marks,
        }
    };
    let rows = ranges
        .iter()
        .map(|&(from, to)| row(from, to, size, false))
        .collect();
    let mut preview_size = fitted(whole, m.cap, m.max_width).min(m.next_cap);
    let mut end = chars.len();
    if preview_size < m.next_floor && cut > 0 {
        end = cut;
        let first = row(0, cut, m.next_cap, true).width;
        preview_size = fitted(first, m.next_cap, m.max_width);
    }
    let preview_size = preview_size.max(m.next_floor.min(size));
    let preview = row(0, end, preview_size, end < chars.len());
    Laid {
        size,
        rows,
        preview_size,
        preview,
        highlights,
    }
}

/// Where and when the lyrics are drawn.
pub struct LyricsScene<'a> {
    pub lines: &'a [Line],
    pub bpm: f64,
    pub gap_ms: f64,
    pub now_ms: f64,
    pub layout: &'a StageLayout,
    /// Which of the two voices on the stage this is.
    pub storey: usize,
    /// A fixed bar that the caller has drawn takes the place of the panel
    /// that follows the words.
    pub bar: Option<Rect>,
    pub large: bool,
    /// Nothing but the lyrics is shown: they take the middle of the screen.
    pub alone: bool,
    /// A moving picture needs a denser panel behind the text.
    pub over_video: bool,
    /// How far this voice is in a long rest while another one sings, 0 to 1.
    pub rest: f32,
    /// Color of what has been sung.
    pub accent: Color,
    pub alpha: f32,
}

const DENSE_PANEL: f32 = 0.85;
/// Words of a voice that rests, compared with those of one that sings.
const RESTING: f32 = 0.75;

/// Opacity of the panel behind the lyrics.
pub fn panel_alpha(over_video: bool) -> f32 {
    if over_video {
        DENSE_PANEL
    } else {
        0.59
    }
}

/// How a row of text looks at this moment.
struct Style {
    center: (f32, f32),
    size: f32,
    color: Color,
    alpha: f32,
    /// Paint what has been sung and lift the active syllable.
    sung: bool,
    whole_pixels: bool,
    accent: Color,
    look: LyricLook,
}

impl LyricsScene<'_> {
    /// Opacity of the panel. That of a resting voice gets denser: with weaker
    /// words on a paler one, nobody finds the entry in a theme with a light
    /// background.
    fn panel_alpha(&self) -> f32 {
        let own = panel_alpha(self.over_video);
        own + (DENSE_PANEL - own) * self.rest
    }

    /// Two voices are on the stage, so one of them may rest while the other
    /// sings. In a solo song the whole stage empties in a long rest.
    fn shared(&self) -> bool {
        self.layout.voices > 1
    }

    /// How far line `index` has come into its place, 0 to 1. The first line of
    /// a voice that comes in late waits as the next one until then.
    fn arrived(&self, index: usize) -> f64 {
        let onset = beat_to_ms(self.lines[index].start_beat(), self.bpm, self.gap_ms);
        if index == 0 && self.shared() && onset >= BREAK_MS {
            let before = onset - MAX_LEAD_MS - self.now_ms;
            return (1.0 - before / TAKEOVER_MS).clamp(0.0, 1.0);
        }
        takeover_progress(self.lines, index, self.bpm, self.gap_ms, self.now_ms)
    }

    /// What is left of a line that is sung or was sung just now: the opacity
    /// of its words and the room that the panel keeps for them, both 0 to 1.
    /// The words go first, so none of them ever stands beside the panel.
    fn left_of(&self, index: usize) -> (f32, f32) {
        if !self.shared() {
            return (1.0, 1.0);
        }
        let away = sung_away(self.lines, index, self.bpm, self.gap_ms, self.now_ms);
        ((1.0 - 2.0 * away).max(0.0), (2.0 - 2.0 * away).min(1.0))
    }

    /// Left edge of the dots before the entry, and the time until it comes.
    /// Beside a storey stand its singers, so a line that fills the whole width
    /// has to do without dots there.
    fn cue(&self, line: &Laid, m: &Metrics) -> Option<(f32, f64)> {
        let remaining = entry_cue(self.lines, self.bpm, self.gap_ms, self.now_ms)?;
        let width = line.rows.first().map_or(0.0, |row| row.width);
        let text_x = m.center_x - width / 2.0;
        if m.dots_above {
            return Some((text_x + line.size * 0.055, remaining));
        }
        let left = cue_left(text_x, line.size);
        let taken = self.shared() && !self.alone;
        let room = self.layout.sheet.left + 16.0 * m.scale;
        (!taken || left >= room).then_some((left, remaining))
    }
}

/// Two-line karaoke window: the current line in bold with a continuous fill,
/// the next one smaller below it. The next line grows into its new place, the
/// old one leaves upwards.
pub fn draw_lyrics(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    cache: &mut LyricsCache,
    scene: &LyricsScene<'_>,
) {
    let m = match scene.bar {
        Some(bar) => Metrics::in_bar(bar, scene.large, scene.layout.scale),
        None => Metrics::new(scene.layout, scene.storey, scene.large, scene.alone),
    };
    draw_words(text, gpu, list, cache, scene, &m, scene.bar.is_none());
}

/// The same window for Karaoke, as large as `area` allows. The caller has drawn the
/// shade behind it.
pub fn draw_large(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    cache: &mut LyricsCache,
    scene: &LyricsScene<'_>,
    area: Rect,
) {
    let m = Metrics::for_all(area, scene.shared(), scene.large, scene.layout.scale);
    draw_words(text, gpu, list, cache, scene, &m, false);
}

fn draw_words(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    cache: &mut LyricsCache,
    scene: &LyricsScene<'_>,
    m: &Metrics,
    with_panel: bool,
) {
    let (bpm, gap_ms, now_ms) = (scene.bpm, scene.gap_ms, scene.now_ms);
    let Ok(index) = usize::try_from(current_line_index(scene.lines, bpm, gap_ms, now_ms)) else {
        return;
    };
    if scene.alpha <= 0.0 {
        return;
    }
    let still = crate::motion::policy().reduced();
    let look = cache.look;
    let s = m.scale;
    let Some(current) = cache.line(text, scene, m, index) else {
        return;
    };
    let next = cache.line(text, scene, m, index + 1);
    let t = match scene.arrived(index) {
        // Without motion a line is in its place at once.
        t if still => f64::from(index > 0 || t >= 1.0),
        t => t,
    };
    let waits = index == 0 && t < 1.0;
    let previous = (t < 1.0 && index > 0)
        .then(|| cache.line(text, scene, m, index - 1))
        .flatten();
    let e = (t * t * (3.0 - 2.0 * t)) as f32;
    let next = next.filter(|_| !m.alone_with(&current));
    // After its last line a voice needs no panel any more.
    let (words, room) = if waits {
        (1.0, 1.0)
    } else {
        scene.left_of(index)
    };
    let gone = |line: &Laid| m.alone_with(line) && scene.left_of(index - 1).0 <= 0.0;
    let left = match (&previous, &next) {
        // The panel went with a line of two rows and comes back with this one.
        (Some(previous), _) if gone(previous) => e,
        (_, Some(_)) => 1.0,
        _ => words,
    };
    if left <= 0.0 {
        return;
    }
    let start = list.items.len();

    // The panel follows the lines instead of jumping with them.
    let rows_width = |line: &Laid| line.rows.iter().map(|r| r.width).fold(0.0, f32::max);
    let block = |line: &Laid| {
        let rows = line.rows.len().max(1) as f32;
        (line.size * (1.25 + (rows - 1.0) * m.row_pitch)).max(m.one_row * 1.25)
    };
    let preview_width = |line: Option<&Laid>| line.map_or(0.0, |l| l.preview.width);
    // Once a sung line has faded away, the panel is as wide as the next one.
    let across = |line: &Laid, next: f32, room: f32| {
        let wide = rows_width(line).max(next);
        wide - (wide - next) * (1.0 - room)
    };
    let mut content = across(&current, preview_width(next.as_deref()), room);
    let mut above = block(&current);
    let place = m.center_y(&current);
    let mut middle = place;
    if let Some(previous) = previous.as_deref() {
        middle = m.center_y(previous) + (middle - m.center_y(previous)) * e;
        let before = across(previous, current.preview.width, scene.left_of(index - 1).1);
        content = before + (content - before) * e;
        above = block(previous) + (above - block(previous)) * e;
    }
    if content <= 0.0 {
        return;
    }
    let [pad_top, pad_next, pad_last] = m.pads;
    let top = middle - above / 2.0 - pad_top * s;
    let mut bottom = m.next_y + m.next_cap * 0.62 + pad_next * s;
    if next.is_none() && !waits {
        // Below the last line nothing follows.
        bottom += (place + block(&current) / 2.0 + pad_last * s - bottom) * e;
    }
    let margin = if scene.shared() { 80.0 } else { 48.0 };
    let mut panel_w = (content + 72.0 * s).min(scene.layout.width - margin * s);
    let mut panel_x = m.center_x - panel_w / 2.0;
    let cue = scene.cue(&current, m).filter(|_| t >= 1.0);
    if let Some((left, remaining)) = cue {
        // Make room for the dots, and give it back before the first syllable.
        let dots = left - 16.0 * s;
        let room = ((3_000.0 - remaining).min(remaining) / 250.0).clamp(0.0, 1.0) as f32;
        let more = (panel_x - dots).max(0.0) * if still { 1.0 } else { room };
        (panel_x, panel_w) = (panel_x - more, panel_w + more);
    }
    if with_panel {
        let shade = SCRIM.with_alpha(scene.panel_alpha());
        list.rrect(panel_x, top, panel_w, bottom - top, 18.0 * s, shade);
    }
    let words_start = list.items.len();

    if let Some(previous) = previous.as_deref() {
        let y = m.center_y(previous) - 20.0 * s * e;
        let alpha = (1.0 - e) * scene.left_of(index - 1).0;
        draw_rows(text, gpu, list, previous, scene, m, look, y, alpha);
    }
    if let Some(next) = next.as_deref() {
        let style = Style {
            center: (m.center_x, m.next_y),
            size: next.preview_size,
            color: LYRICS_NEXT,
            alpha: (2.0 * e - 1.0).max(0.0),
            sung: false,
            whole_pixels: m.whole_pixels,
            accent: scene.accent,
            look,
        };
        let marks = &next.highlights;
        draw_row(text, gpu, list, &next.preview, marks, now_ms, s, &style);
    }
    let arrived = m.next_y + (place - m.next_y) * e;
    let same_text =
        !waits && current.rows.len() == 1 && current.rows[0].text == current.preview.text;
    // The line before may have taken the place of the preview.
    let announced = previous.as_deref().is_none_or(|line| !m.alone_with(line));
    let small = current.preview_size / current.size.max(1.0);
    let scaled = list.items.len();
    if t < 1.0 && !announced {
        draw_rows(text, gpu, list, &current, scene, m, look, place, e);
    } else if t < 1.0 && !same_text {
        // The preview showed other rows: exchange them on the way.
        let style = Style {
            center: (m.center_x, arrived),
            size: current.preview_size,
            color: LYRICS_NEXT,
            alpha: 1.0 - e,
            sung: false,
            whole_pixels: m.whole_pixels,
            accent: scene.accent,
            look,
        };
        let marks = &current.highlights;
        draw_row(text, gpu, list, &current.preview, marks, now_ms, s, &style);
        draw_rows(text, gpu, list, &current, scene, m, look, arrived, e);
    } else {
        // A panel that goes away as a whole takes the words along.
        let alpha = if next.is_some() { words } else { 1.0 };
        draw_rows(text, gpu, list, &current, scene, m, look, arrived, alpha);
    }
    if t < 1.0 && same_text && announced {
        // The finished glyphs grow; a new font size per frame would flicker.
        list.scale_since(scaled, [m.center_x, arrived], small + (1.0 - small) * e);
    }
    if t >= 1.0 {
        draw_entry(list, scene, &current, index, m, still);
    }
    let resting = 1.0 - (1.0 - RESTING) * scene.rest;
    list.present_since(words_start, [0.0, 0.0], resting);
    list.present_since(start, [0.0, 0.0], scene.alpha * left);
}

/// What the other voice sings while everybody here rests: one small line with
/// the name of that voice. `scene` is the other voice; nobody sings it, so
/// nothing in it moves with the song.
pub fn draw_aside(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    cache: &mut LyricsCache,
    scene: &LyricsScene<'_>,
    name: &str,
) {
    const FADE_MS: f64 = 300.0;
    let (bpm, gap_ms, now_ms) = (scene.bpm, scene.gap_ms, scene.now_ms);
    let index = current_line_index(scene.lines, bpm, gap_ms, now_ms);
    let Ok(index) = usize::try_from(index) else {
        return;
    };
    let line = &scene.lines[index];
    let onset = beat_to_ms(line.start_beat(), bpm, gap_ms);
    let end = sung_until(line, bpm, gap_ms).unwrap_or(onset);
    let came = takeover_progress(scene.lines, index, bpm, gap_ms, now_ms);
    let came = came.min((now_ms - onset + MAX_LEAD_MS) / FADE_MS);
    // Lines that follow each other closely change without a gap.
    let gone = (now_ms - end - SETTLE_MS) / FADE_MS;
    let shown = came.min(1.0 - gone).clamp(0.0, 1.0) as f32;
    let m = Metrics::aside(scene.layout, scene.large);
    let Some(laid) = cache.line(text, scene, &m, index) else {
        return;
    };
    let alpha = shown * scene.alpha;
    if alpha <= 0.0 || laid.preview.text.is_empty() {
        return;
    }
    let s = m.scale;
    let font = FontSpec::body(18.0 * s);
    let (name, font) = crate::starlight::fit(text, name, font, 180.0 * s, 0.65);
    let name_w = text.measure(&name, font, None).0;
    let (gap, pad) = (14.0 * s, 20.0 * s);
    let width = name_w + gap + laid.preview.width;
    let left = m.center_x - width / 2.0;
    let start = list.items.len();
    let h = m.cap * 1.35;
    let shade = SCRIM.with_alpha(panel_alpha(scene.over_video));
    let (y, w) = (m.current_y - h / 2.0, width + 2.0 * pad);
    list.rrect(left - pad, y, w, h, 14.0 * s, shade);
    let color = ON_SCRIM.with_alpha(0.75);
    crate::starlight::label(
        text,
        gpu,
        list,
        &name,
        left,
        m.current_y - font.size * 0.62,
        font,
        color,
        name_w + s,
    );
    let style = Style {
        center: (left + width - laid.preview.width / 2.0, m.current_y),
        size: laid.preview_size,
        color: LYRICS_NEXT,
        alpha: 1.0,
        sung: false,
        whole_pixels: m.whole_pixels,
        accent: scene.accent,
        look: cache.look,
    };
    let marks = &laid.highlights;
    draw_row(text, gpu, list, &laid.preview, marks, now_ms, s, &style);
    list.present_since(start, [0.0, 0.0], alpha);
}

/// Centers of the rows of a line around `y`.
fn row_centers(line: &Laid, m: &Metrics, y: f32) -> impl Iterator<Item = f32> {
    let (pitch, rows) = (line.size * m.row_pitch, line.rows.len());
    let first = y - (rows.max(1) - 1) as f32 * pitch / 2.0;
    (0..rows).map(move |i| first + i as f32 * pitch)
}

#[allow(clippy::too_many_arguments)]
fn draw_rows(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    line: &Laid,
    scene: &LyricsScene<'_>,
    m: &Metrics,
    look: LyricLook,
    y: f32,
    alpha: f32,
) {
    for (row, y) in line.rows.iter().zip(row_centers(line, m, y)) {
        let style = Style {
            center: (m.center_x, y),
            size: line.size,
            color: ON_SCRIM,
            alpha,
            sung: true,
            whole_pixels: m.whole_pixels,
            accent: scene.accent,
            look,
        };
        draw_row(
            text,
            gpu,
            list,
            row,
            &line.highlights,
            scene.now_ms,
            m.scale,
            &style,
        );
    }
}

/// How far a syllable is lifted, 0 to 1: up at its start, down after its end.
fn lift(now_ms: f64, h: &NoteHighlight) -> f32 {
    const ATTACK_MS: f64 = 50.0;
    const RELEASE_MS: f64 = 350.0;
    let up = ((now_ms - h.start_ms) / ATTACK_MS).clamp(0.0, 1.0) as f32;
    up * (1.0 - crate::motion::ease((now_ms - h.end_ms) / RELEASE_MS))
}

#[allow(clippy::too_many_arguments)]
fn draw_row(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    row: &Row,
    highlights: &[NoteHighlight],
    now_ms: f64,
    s: f32,
    style: &Style,
) {
    if style.alpha <= 0.0 || row.text.is_empty() {
        return;
    }
    let (cx, cy) = style.center;
    let (x, size) = ((cx - row.width / 2.0).round(), style.size);
    let line_height = size * 1.25;
    let start = list.items.len();
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        x,
        (cy - line_height / 2.0).round(),
        &row.text,
        bold(size),
        style.color.with_alpha(style.alpha),
        None,
    );
    // The syllable of every letter, before anything moves.
    let look = style.look;
    let owners: Vec<Option<usize>> = list.items[start..]
        .iter()
        .map(|glyph| {
            let center = glyph.pos_size[0] + glyph.pos_size[2] / 2.0 - x;
            row.marks.iter().rposition(|(_, x0, _)| *x0 <= center)
        })
        .collect();
    let syllable = |owner: Option<usize>| {
        let &(i, x0, x1) = row.marks.get(owner?)?;
        highlights.get(i).map(|h| (h, x0, x1))
    };
    for (i, &owner) in owners.iter().enumerate() {
        if syllable(owner).is_some_and(|(h, ..)| h.free) {
            let baseline = cy + size * 0.35;
            list.slant_range(start + i..start + i + 1, baseline, lyric_look::SLANT);
        }
    }
    let amplitude = crate::motion::policy().amplitude();
    if style.sung && amplitude > 0.0 {
        for (glyph, &owner) in list.items[start..].iter_mut().zip(&owners) {
            let Some((h, x0, x1)) = syllable(owner) else {
                continue;
            };
            match look.effect {
                // Lift whole glyphs, so the neighbours keep their places.
                LyricEffect::Slide => {
                    let height = if h.golden && look.golden { 5.0 } else { 3.0 };
                    glyph.pos_size[1] -= lift(now_ms, h) * height * amplitude * s;
                }
                LyricEffect::Zoom => {
                    let factor = lyric_look::zoom(now_ms, h, amplitude);
                    let origin = [x + (x0 + x1) / 2.0, cy + size * 0.35];
                    for (axis, origin) in origin.into_iter().enumerate() {
                        let place = &mut glyph.pos_size[axis];
                        *place = origin + (*place - origin) * factor;
                        glyph.pos_size[axis + 2] *= factor;
                        glyph.params[axis + 1] *= factor;
                    }
                }
                LyricEffect::Simple | LyricEffect::Ball => {}
            }
        }
    }
    let glyphs = list.items[start..].to_vec();
    let outline = (size * 0.045).clamp(1.2 * s, 2.0 * s);
    list.outline_since(start, outline, Color::BLACK.with_alpha(0.72));
    if !style.sung {
        return;
    }

    let accent = style.accent.resolved().with_alpha(style.alpha);
    let wipe = lyric_look::sung_edge(look.effect, &row.marks, highlights, now_ms)
        .map(|(edge, active)| (x + edge, active));
    if let Some((edge, _)) = wipe {
        for (mut glyph, &owner) in glyphs.into_iter().zip(&owners) {
            if look.effect == LyricEffect::Slide {
                if glyph.pos_size[0] >= edge {
                    continue;
                }
                glyph.clip[2] = glyph.clip[2].min(edge);
            } else if owner.is_none_or(|at| x + row.marks[at].1 >= edge) {
                // Whole syllables, however large they are at the moment.
                continue;
            }
            glyph.color = accent.0;
            list.push(glyph);
        }
    }

    // Below the text: golden and spoken syllables, then the progress as a cue
    // that needs no color.
    let (line_y, thick) = ((cy + size * 0.58).round(), (size * 0.052).max(2.0 * s));
    for &(i, x0, x1) in &row.marks {
        let Some(h) = highlights.get(i) else { continue };
        if h.golden && look.golden {
            let gold = GOLD.with_alpha(0.95 * style.alpha);
            list.rrect(x + x0, line_y, x1 - x0, thick, thick / 2.0, gold);
        } else if h.rap {
            let dots = ((x1 - x0) / (3.0 * thick)).floor().max(1.0);
            let step = (x1 - x0) / dots;
            for dot in 0..dots as usize {
                let left = x + x0 + dot as f32 * step + (step - thick) / 2.0;
                list.circle(
                    left,
                    line_y,
                    thick,
                    style.color.with_alpha(0.6 * style.alpha),
                );
            }
        }
    }
    if let Some((edge, active)) = wipe {
        let left = x + row.marks.first().map_or(0.0, |(_, x0, _)| *x0);
        let (y, w) = (line_y + thick + 1.0 * s, (edge - left).max(0.0));
        if style.whole_pixels {
            // The edges of a rounded bar are soft, and a thin one almost
            // vanishes between two rows of pixels. This one fills its rows.
            let (y, h) = (y.floor(), thick.round().max(2.0));
            list.gradient(left, y, w, h, h / 2.0, accent, accent, true);
        } else {
            list.rrect(left, y, w, thick, thick / 2.0, accent);
        }
        if active && amplitude > 0.0 && look.effect == LyricEffect::Slide {
            let (w, h) = (20.0 * s, size * 1.1);
            let light = accent.with_alpha(0.30 * style.alpha);
            list.soft_light(edge - w / 2.0, cy - h / 2.0, w, h, light);
        }
    }
    if look.effect == LyricEffect::Ball {
        if let Some((at, height)) = lyric_look::ball(&row.marks, highlights, now_ms) {
            let d = size * 0.24;
            let height = height * amplitude.min(1.0) * size * 0.4;
            let (left, top) = (x + at - d / 2.0, cy - size * 0.5 - d - height);
            let edge = Color::BLACK.with_alpha(0.72 * style.alpha);
            let border = 1.5 * s;
            list.circle(left - border, top - border, d + 2.0 * border, edge);
            list.circle(left, top, d, accent);
        }
    }
}

/// Lead the eye into the first syllable after a rest: a light runs along the
/// line and arrives exactly on the entry, dots count long rests down.
fn draw_entry(
    list: &mut DrawList,
    scene: &LyricsScene<'_>,
    line: &Laid,
    index: usize,
    m: &Metrics,
    still: bool,
) {
    const RUN_MS: f64 = 1_500.0;
    let (bpm, gap_ms, now_ms) = (scene.bpm, scene.gap_ms, scene.now_ms);
    let Some(row) = line.rows.first() else { return };
    let place = m.center_y(line);
    let y = row_centers(line, m, place).next().unwrap_or(place);
    let x = m.center_x - row.width / 2.0;
    if let Some(bar) = scene.bar {
        draw_entry_bar(list, scene, bar, x, y, line.size);
        return;
    }
    if let Some((left, remaining)) = scene.cue(line, m) {
        // High enough for the accent of a capital letter.
        let above = if m.dots_above { line.size * 0.66 } else { 0.0 };
        draw_entry_cue(list, remaining, left, y - above, line.size, scene.accent);
    }
    let onset = beat_to_ms(scene.lines[index].start_beat(), bpm, gap_ms);
    let rest = match index {
        0 => f64::INFINITY,
        _ => sung_until(&scene.lines[index - 1], bpm, gap_ms).map_or(0.0, |end| onset - end),
    };
    let remaining = onset - now_ms;
    if still || rest < RUN_MS || !(0.0..RUN_MS).contains(&remaining) {
        return;
    }
    let s = m.scale;
    let share = (remaining / RUN_MS) as f32;
    let at = (x - 160.0 * s * share).max(6.0 * s);
    let (d, y) = (6.0 * s, y + line.size * 0.58);
    let alpha = ((1.0 - share) * 5.0).min(1.0);
    let tail = (60.0 * s * share.sqrt()).min(at);
    list.gradient(
        at - tail,
        y - d / 4.0,
        tail,
        d / 2.0,
        d / 4.0,
        scene.accent.with_alpha(0.0),
        scene.accent.with_alpha(0.7 * alpha),
        true,
    );
    list.circle_glow(at - d / 2.0, y - d / 2.0, d, scene.accent, alpha);
    list.circle(at - d / 2.0, y - d / 2.0, d, ON_SCRIM.with_alpha(alpha));
}

/// In a fixed bar a light runs from its left end to the first word and arrives
/// with the entry.
fn draw_entry_bar(
    list: &mut DrawList,
    scene: &LyricsScene<'_>,
    bar: Rect,
    text_x: f32,
    y: f32,
    size: f32,
) {
    const RUN_MS: f64 = 3_000.0;
    let Some(remaining) = entry_cue(scene.lines, scene.bpm, scene.gap_ms, scene.now_ms) else {
        return;
    };
    let share = (remaining / RUN_MS).clamp(0.0, 1.0) as f32;
    let goal = (text_x - size * 0.3).max(bar.x + size * 0.5);
    let left = bar.x + size * 0.25;
    let right = left + (goal - left) * (1.0 - share);
    let tail = (right - left).min(3.2 * size);
    let h = size * 0.5;
    let (clear, light) = (ACCENT.with_alpha(0.0), ACCENT.with_alpha(0.85));
    list.gradient(
        right - tail,
        y - h / 2.0,
        tail,
        h,
        h / 2.0,
        clear,
        light,
        true,
    );
}

fn cue_left(text_x: f32, size: f32) -> f32 {
    (text_x - size * 1.17).max(size * 0.055)
}

/// Three dots before the first syllable, one per second. They go out from left
/// to right, so the last one leads the eye to the text.
fn draw_entry_cue(
    list: &mut DrawList,
    remaining_ms: f64,
    left: f32,
    center_y: f32,
    size: f32,
    accent: Color,
) {
    let d = size * 0.22;
    let step = size * 0.33;
    for i in 0..3 {
        // The rightmost dot covers the last second.
        let share = (remaining_ms / 1000.0 - (2 - i) as f64).clamp(0.0, 1.0) as f32;
        let (x, y) = (left + i as f32 * step, center_y - d / 2.0);
        list.circle(x, y, d, ON_SCRIM.with_alpha(0.22));
        if share > 0.0 {
            // Its size counts the second down; reduced motion keeps it still.
            let still = crate::motion::policy().reduced();
            let lit = d * if still { 1.0 } else { 0.45 + 0.55 * share };
            let inset = (d - lit) / 2.0;
            list.circle(x + inset, y + inset, lit, accent);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::parse_song;
    use rsing_render::BG;

    /// 125 ms per beat.
    fn lines(body: &str) -> Vec<Line> {
        parse_song(&format!("#BPM:120\n#GAP:0\n{body}E")).lines
    }

    fn metrics() -> Metrics {
        Metrics::new(&StageLayout::new(1, false, 1280.0, 720.0), 0, false, false)
    }

    #[test]
    fn a_line_has_arrived_when_its_first_syllable_begins() {
        // Ten milliseconds per beat.
        const BPM: f64 = 1_500.0;
        // Lines at 0-1000, 1250-2000, 2040-3000 and 8000 ms.
        let lines =
            lines(": 0 100 0 a\n- 100\n: 125 75 0 b\n- 200\n: 204 96 0 c\n- 300\n: 800 100 0 d\n");
        let at = |index, ms| takeover_progress(&lines, index, BPM, 0.0, ms);
        assert_eq!(at(1, 1000.0), 0.0);
        assert!((at(1, 1125.0) - 0.5).abs() < 1e-9);
        assert_eq!(at(1, 1250.0), 1.0);
        // Forty milliseconds are not worth a movement.
        assert_eq!((at(2, 2010.0), at(2, 2030.0)), (0.0, 1.0));
        // After a long rest the line moves early and then waits.
        assert_eq!((at(3, 5500.0), at(3, 5750.0)), (0.0, 1.0));
        assert_eq!(at(0, -10.0), 1.0);
        for ms in 0..9000 {
            let ms = f64::from(ms);
            let index = current_line_index(&lines, BPM, 0.0, ms) as usize;
            let onset = beat_to_ms(lines[index].start_beat(), BPM, 0.0);
            assert!(ms < onset || at(index, ms) == 1.0, "{ms}");
        }
    }

    #[test]
    fn a_sung_line_fades_away_only_before_a_long_rest() {
        // Lines at 0-1, 3-4 and 9-10 s, 125 ms per beat.
        let lines = lines(": 0 8 0 a\n- 8\n: 24 8 0 b\n- 32\n: 72 8 0 c\n");
        let away = |index, ms| sung_away(&lines, index, 120.0, 0.0, ms);
        // Two seconds are a breath.
        assert_eq!(away(0, 2_900.0), 0.0);
        assert_eq!((away(1, 3_500.0), away(1, 4_700.0)), (0.0, 0.0));
        assert_eq!((away(1, 5_050.0), away(1, 5_400.0)), (0.5, 1.0));
        // Nothing follows the last line.
        assert_eq!(away(2, 60_000.0), 1.0);
        assert_eq!(away(3, 60_000.0), 0.0);
    }

    #[test]
    fn only_a_partner_changes_what_stands_there_in_a_rest() {
        let lines = lines(": 160 8 0 a\n- 168\n: 320 8 0 b\n");
        let layouts =
            [1, 2].map(|voices| StageLayout::with_voices(2, voices, false, 1280.0, 720.0));
        let scene = |layout, now_ms| LyricsScene {
            lines: &lines,
            bpm: 120.0,
            gap_ms: 0.0,
            now_ms,
            layout,
            storey: 0,
            bar: None,
            large: false,
            alone: false,
            over_video: false,
            rest: 0.0,
            accent: ACCENT,
            alpha: 1.0,
        };
        // Line 0 begins at 20 s. Beside a partner it waits as the next one.
        let [alone, shared] = [0, 1].map(|i| &layouts[i]);
        assert_eq!(scene(alone, 5_000.0).arrived(0), 1.0);
        assert_eq!(scene(shared, 5_000.0).arrived(0), 0.0);
        assert_eq!(scene(shared, 17_000.0).arrived(0), 1.0);
        assert_eq!(scene(alone, 30_000.0).left_of(0), (1.0, 1.0));
        assert_eq!(scene(shared, 30_000.0).left_of(0), (0.0, 0.0));
    }

    #[test]
    fn long_lines_break_near_the_middle_and_short_ones_do_not() {
        let mut text = TextRenderer::new();
        let m = metrics();
        let short = lay_out(
            &mut text,
            &lines(": 0 4 0 One\n: 4 4 0  two\n")[0],
            120.0,
            0.0,
            true,
            &m,
        );
        assert_eq!((short.rows.len(), short.size), (1, 48.0));
        assert_eq!(short.preview.text, "One two");
        assert_eq!(short.preview_size, 38.0);

        let words: String = (0..16)
            .map(|i| {
                format!(
                    ": {} 2 0 {}\n",
                    i * 2,
                    if i == 0 { "Wonder" } else { " wonder" }
                )
            })
            .collect();
        let line = &lines(&words)[0];
        let long = lay_out(&mut text, line, 120.0, 0.0, true, &m);
        assert_eq!(long.rows.len(), 2);
        assert!(long.size >= m.floor && long.size <= 40.0, "{}", long.size);
        let widths: Vec<f32> = long.rows.iter().map(|r| r.width).collect();
        assert!((widths[0] / widths[1] - 1.0).abs() < 0.2, "{widths:?}");
        assert!(widths.iter().all(|w| *w <= m.max_width + 40.0));
        // Every syllable belongs to one row, and nothing gets lost.
        let marks: Vec<usize> = long
            .rows
            .iter()
            .flat_map(|r| r.marks.iter().map(|m| m.0))
            .collect();
        assert_eq!(marks, (0..16).collect::<Vec<_>>());
        let joined = format!("{} {}", long.rows[0].text, long.rows[1].text);
        assert_eq!(joined, line.lyric());
        // The preview says that more follows.
        assert!(long.preview.text.ends_with('…'));
        assert!(long.preview_size >= 24.0 && long.preview.width <= m.max_width);
    }

    #[test]
    fn rows_break_after_punctuation_then_in_a_pause_then_in_the_middle() {
        let build = |body: &str| {
            let line = lines(body).remove(0);
            let (lyric, highlights) = build_line_lyric(&line, 120.0, 0.0, true);
            let chars: Vec<char> = lyric.chars().collect();
            let starts: Vec<f32> = highlights.iter().map(|h| h.char_start as f32).collect();
            let at = row_break(&chars, &highlights, &starts, chars.len() as f32);
            chars[..highlights[at].char_start]
                .iter()
                .collect::<String>()
        };
        // A tilde stays with its syllable, and hides no punctuation.
        let held = ": 0 2 0 あ\n: 2 2 2 い\n: 4 2 4 ~\n: 6 2 0 う\n: 8 2 0 え\n";
        assert_eq!(build(held), "あい~");
        let comma = ": 0 2 0 aaaaaa,\n: 2 2 1 ~\n: 4 2 0  bbb\n: 6 2 0  cc\n: 8 2 0  dd\n";
        assert_eq!(build(comma), "aaaaaa,~ ");
        let even = ": 0 2 0 aaaa\n: 2 2 0  bbbb\n: 4 2 0  cccc\n: 6 2 0  dddd\n";
        assert_eq!(build(even), "aaaa bbbb ");
        let comma = ": 0 2 0 aaaaaa,\n: 2 2 0  bb\n: 4 2 0  cc\n: 6 2 0  dddddd\n";
        assert_eq!(build(comma), "aaaaaa, ");
        let pause = ": 0 2 0 aaaaaa\n: 4 2 0  bb\n: 6 2 0  cc\n: 8 2 0  dddddd\n";
        assert_eq!(build(pause), "aaaaaa ");
        // Without spaces every syllable is a possible end.
        let script = ": 0 2 0 夜空\n: 2 2 0 の下\n: 4 2 0 で歌\n: 6 2 0 う声\n";
        assert_eq!(build(script), "夜空の下");
    }

    #[test]
    fn only_the_active_syllable_is_lifted() {
        let h = NoteHighlight {
            char_start: 0,
            char_end: 1,
            start_ms: 1000.0,
            end_ms: 2000.0,
            golden: false,
            rap: false,
            free: false,
        };
        assert_eq!(lift(1000.0, &h), 0.0);
        assert_eq!(lift(1050.0, &h), 1.0);
        assert_eq!(lift(2000.0, &h), 1.0);
        assert!(lift(2100.0, &h) < 0.5);
        assert_eq!(lift(2350.0, &h), 0.0);
    }

    /// Whoever rests has to find the entry again. The next line waits there
    /// weaker than usual, and in a light theme without a video it had only half
    /// of the contrast that it needs.
    #[test]
    fn the_next_line_of_a_resting_voice_can_be_read_in_every_theme() {
        use crate::inks::contrast;
        use rsing_render::draw::KIND_TEXT;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        // The first line begins at 40 s.
        let lines = lines(": 320 8 0 wait\n");
        let layout = StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
        let shade = |[r, g, b, a]: [f32; 4]| Color::rgba(r, g, b, a);
        let before = rsing_render::active_palette();
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            rsing_render::set_active_palette(rsing_render::palette_for(theme, "gameplay"));
            for (alone, over_video) in [(false, false), (true, false), (true, true)] {
                let mut drawn = |rest| {
                    let scene = LyricsScene {
                        lines: &lines,
                        bpm: 120.0,
                        gap_ms: 0.0,
                        now_ms: 10_000.0,
                        layout: &layout,
                        storey: 1,
                        bar: None,
                        large: false,
                        alone,
                        over_video,
                        rest,
                        accent: ACCENT,
                        alpha: 1.0,
                    };
                    let mut list = DrawList::new();
                    let mut cache = LyricsCache::default();
                    draw_lyrics(&mut text, &gpu, &mut list, &mut cache, &scene);
                    let behind = if over_video { Color::WHITE } else { BG };
                    let over = |under: Color, top: Color| under.lerp(top.with_alpha(1.0), top.0[3]);
                    let panel = over(behind, shade(list.items[0].color));
                    let glyph = list.items.iter().rfind(|i| i.params[0] == KIND_TEXT);
                    let word = shade(glyph.unwrap().color);
                    let words = contrast(over(panel, word), panel);
                    // The seconds of the rest stand on the same panel.
                    (words, contrast(ON_SCRIM, panel), word.0[3])
                };
                let (sung, rests) = (drawn(0.0), drawn(1.0));
                let at = format!("{theme} {alone} {over_video}: {sung:?} {rests:?}");
                assert!(rests.2 < sung.2, "it steps back: {at}");
                assert!(rests.0 >= 3.0 && rests.1 >= 4.5, "{at}");
            }
        }
        rsing_render::set_active_palette(before);
    }

    /// Text has to stay readable on the brightest video in every theme.
    #[test]
    fn lyrics_keep_their_contrast_over_a_white_video() {
        fn luminance(color: [f32; 3]) -> f32 {
            let channel = |c: f32| {
                if c <= 0.04045 {
                    c / 12.92
                } else {
                    ((c + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * channel(color[0]) + 0.7152 * channel(color[1]) + 0.0722 * channel(color[2])
        }
        let rgb = |c: Color| {
            let [r, g, b, _] = c.resolved().0;
            [r, g, b]
        };
        let over = |under: [f32; 3], top: [f32; 3], alpha: f32| {
            std::array::from_fn(|i| under[i] + (top[i] - under[i]) * alpha)
        };
        let before = rsing_render::active_palette();
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            rsing_render::set_active_palette(rsing_render::palette_for(theme, "gameplay"));
            let scrim = rgb(SCRIM);
            let video = over([1.0; 3], scrim, 0.24);
            let panel = luminance(over(video, scrim, panel_alpha(true)));
            for (name, color, size) in [
                ("unsung", ON_SCRIM, 48.0),
                ("sung", ACCENT, 48.0),
                ("next", LYRICS_NEXT, 30.0),
            ] {
                let l = luminance(rgb(color));
                let contrast = (l.max(panel) + 0.05) / (l.min(panel) + 0.05);
                let needed = if size >= 35.0 { 3.0 } else { 4.5 };
                assert!(contrast >= needed, "{theme} {name}: {contrast:.2}");
            }
        }
        rsing_render::set_active_palette(before);
    }
}
