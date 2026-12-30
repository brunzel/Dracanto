//! Where everything is on the editor's screen: the info box, the notes of the
//! current line, the overview of the song and the syllables. No drawing here.

use rsing_format::{ChartDoc, EditLine, EditNote, Voice};
use rsing_render::Rect;

use super::{Cursor, Grip, Place};
use crate::viewport_scale;

/// Sizes at 1280x720; everything is multiplied by [`viewport_scale`].
const MARGIN: f32 = 40.0;
const TOP: f32 = 16.0;
const INFO: f32 = 132.0;
const FOOTER: f32 = 44.0;
const BOTTOM: f32 = 18.0;
const GAP: f32 = 14.0;

/// The original gives a line 18 semitones and lets higher notes leave the box.
const SEMITONES: i64 = 18;
/// Free semitones above and below the notes.
const ROOM: i64 = 3;
/// The range moves in steps, so that a note goes up on the screen when its
/// pitch does.
const STEP: i64 = 6;

/// Where the pointer takes an end of a note, and how many pixels that are at
/// least.
const HANDLE: f32 = 10.0;
const LEAST_HANDLE: f32 = 8.0;

/// The fields of one voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceLayout {
    pub staff: Rect,
    /// All lines of the song on one bar.
    pub overview: Rect,
    pub lyrics: Rect,
}

impl VoiceLayout {
    /// The room of the syllables, and where the name of the voice begins at the
    /// right end of their row if there is one with this width.
    pub fn syllables(&self, name: Option<f32>, scale: f32) -> (Rect, f32) {
        let row = self.lyrics;
        let (x, y) = (row.x + 18.0 * scale, row.y + 4.0 * scale);
        let name_x = row.right() - 14.0 * scale - name.unwrap_or(0.0);
        let end = match name {
            Some(_) => name_x - 20.0 * scale,
            None => row.right() - 18.0 * scale,
        };
        (Rect::new(x, y, end - x, row.h - 8.0 * scale), name_x)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorLayout {
    pub scale: f32,
    /// Song and numbers on the left, the selected note on the right.
    pub song: Rect,
    pub note: Rect,
    /// What is sung, a row in `note` below the numbers.
    pub pitch: Rect,
    /// The video of the song at the right end of `note`. It covers the pitch,
    /// and the numbers make room for it.
    pub video: Rect,
    first: VoiceLayout,
    /// The original puts the overviews of a duet side by side between the
    /// notes, and each text outside.
    second: Option<VoiceLayout>,
    /// Buttons, messages and the place in the song. See [`buttons`](Self::buttons).
    pub footer: Rect,
}

/// A number of the song, and the buttons that change it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NumberLayout {
    pub value: Rect,
    pub less: Rect,
    pub more: Rect,
}

impl EditorLayout {
    pub fn new(w: f32, h: f32, duet: bool) -> Self {
        let s = viewport_scale(w, h);
        let (x, width) = (MARGIN * s, w - 2.0 * MARGIN * s);
        let row = |y: f32, height: f32| Rect::new(x, y, width, height);
        let info = row(TOP * s, INFO * s);
        let footer = row(h - (BOTTOM + FOOTER) * s, FOOTER * s);
        let half = (width - GAP * s) / 2.0;
        let (top, bottom) = (info.bottom() + GAP * s, footer.y - GAP * s);
        // The notes get what the others leave.
        let (first, second) = if duet {
            let (lyrics, overview, gap) = (40.0 * s, 15.0 * s, 8.0 * s);
            let staff = (bottom - top - 2.0 * lyrics - 2.0 * overview - 5.0 * gap) / 2.0;
            let staff_y = top + lyrics + gap;
            let bars = staff_y + staff + gap;
            let below = bars + 2.0 * (overview + gap);
            let first = VoiceLayout {
                lyrics: row(top, lyrics),
                staff: row(staff_y, staff),
                overview: row(bars, overview),
            };
            let second = VoiceLayout {
                overview: row(bars + overview + gap, overview),
                staff: row(below, staff),
                lyrics: row(bottom - lyrics, lyrics),
            };
            (first, Some(second))
        } else {
            let (lyrics, overview, gap) = (76.0 * s, 20.0 * s, GAP * s);
            let staff = bottom - top - lyrics - overview - 2.0 * gap;
            let first = VoiceLayout {
                staff: row(top, staff),
                overview: row(top + staff + gap, overview),
                lyrics: row(bottom - lyrics, lyrics),
            };
            (first, None)
        };
        let note = Rect {
            x: x + half + GAP * s,
            w: half,
            ..info
        };
        let pitch = Rect::new(
            note.x + 20.0 * s,
            note.y + 68.0 * s,
            note.w - 40.0 * s,
            26.0 * s,
        );
        let edge = 6.0 * s;
        let video = Rect::new(0.0, note.y + edge, 0.0, note.h - 2.0 * edge);
        let wide = video.h * 16.0 / 9.0;
        let video = Rect {
            // Far enough from the round corners of the panel.
            x: note.right() - 14.0 * s - wide,
            w: wide,
            ..video
        };
        Self {
            scale: s,
            song: Rect { w: half, ..info },
            note,
            pitch,
            video,
            first,
            second,
            footer,
        }
    }

    pub fn voices(&self) -> impl Iterator<Item = &VoiceLayout> {
        std::iter::once(&self.first).chain(&self.second)
    }

    /// BPM, GAP and VideoGap, below title and artist in `song`. The buttons
    /// touch each other: they are small, and a click between them would be lost.
    pub fn numbers(&self) -> [NumberLayout; 3] {
        let s = self.scale;
        let (x, y) = (self.song.x + 20.0 * s, self.song.y + 72.0 * s);
        let width = (self.song.w - 40.0 * s) / 3.0;
        let (button, height) = (32.0 * s, 50.0 * s);
        [0.0, 1.0, 2.0].map(|column| {
            let x = x + column * width;
            let less = x + width - 2.0 * button - 14.0 * s;
            NumberLayout {
                value: Rect::new(x, y, less - 6.0 * s - x, height),
                less: Rect::new(less, y, button, height),
                more: Rect::new(less + button, y, button, height),
            }
        })
    }

    /// The buttons at the left end of the footer, as wide as they need, and what
    /// is left for messages. If the keys of a button are very long, it gets what
    /// the others leave.
    pub fn buttons<const N: usize>(&self, needs: [f32; N]) -> ([Rect; N], Rect) {
        let (s, row) = (self.scale, self.footer);
        let gap = 8.0 * s;
        let mut room = 0.45 * row.w - gap * N as f32;
        let mut widest = f32::MAX;
        let mut sorted = needs;
        sorted.sort_by(f32::total_cmp);
        for (i, need) in sorted.into_iter().enumerate() {
            let share = room / (N - i) as f32;
            if need > share {
                widest = share;
                break;
            }
            room -= need;
        }
        let mut x = row.x;
        let buttons = needs.map(|need| {
            let button = Rect::new(x, row.y, need.min(widest), row.h);
            x = button.right() + gap;
            button
        });
        let x = x + 4.0 * s;
        let w = row.right() - x;
        (buttons, Rect { x, w, ..row })
    }

    /// The numbers of the selected note with its text as the last one: side by
    /// side, or in two rows beside the video.
    pub fn note_fields(&self, video: bool) -> [Rect; 5] {
        let (s, note) = (self.scale, self.note);
        let (x, height) = (note.x + 20.0 * s, 50.0 * s);
        if !video {
            let width = (note.w - 40.0 * s) / 5.0;
            let field = |i: usize| x + i as f32 * width;
            return [0, 1, 2, 3, 4].map(|i| Rect::new(field(i), note.y + 11.0 * s, width, height));
        }
        let width = (self.video.x - 6.0 * s - x) / 3.0;
        let (first, second) = (note.y + 5.0 * s, note.y + 48.0 * s);
        [
            Rect::new(x, first, width, height),
            Rect::new(x + width, first, width, height),
            Rect::new(x + 2.0 * width, first, width, height),
            Rect::new(x, second, width, height),
            // A syllable may be longer than a number.
            Rect::new(x + width, second, 2.0 * width, height),
        ]
    }
}

/// The bar that shows what is sung, with a box for every semitone from the
/// lowest to the highest voice that is recognized, as in the original.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PitchBar {
    pub rect: Rect,
}

impl PitchBar {
    /// Semitones from C4, about 80 to 1100 Hz.
    pub const PITCHES: std::ops::RangeInclusive<i32> = -21..=25;

    pub fn new(rect: Rect) -> Self {
        Self { rect }
    }

    /// The box of a pitch. What lies beyond an end is shown there.
    pub fn place(&self, pitch: i32) -> Rect {
        let (low, high) = (*Self::PITCHES.start(), *Self::PITCHES.end());
        let wide = self.rect.w / (high - low + 1) as f32;
        let x = self.rect.x + (pitch.clamp(low, high) - low) as f32 * wide;
        Rect {
            x,
            w: 0.8 * wide,
            ..self.rect
        }
    }

    /// Where a voice sings this pitch, in every octave: that is what counts.
    pub fn octaves(pitch: i32) -> impl Iterator<Item = i32> {
        let same = move |other: &i32| other.rem_euclid(12) == pitch.rem_euclid(12);
        Self::PITCHES.filter(same)
    }
}

/// A small sign at the start or the end of a note.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flag {
    pub rect: Rect,
    /// Its pole.
    pub x: f32,
}

/// Where the pitch of a note is named.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NoteName {
    pub rect: Rect,
    /// On the bar of the note.
    pub inside: bool,
}

/// From this width on a golden bar has a star.
pub(super) const STAR_FROM: f32 = 26.0;

/// The notes of one line over the full width: beats and pitches to pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Staff {
    pub rect: Rect,
    scale: f32,
    start: i64,
    beats: f32,
    /// The range of pitches that is shown.
    pub low: i64,
    pub high: i64,
}

impl Staff {
    /// `rect` is the field of the notes; they keep a distance from its edges.
    pub fn new(line: &EditLine, rect: Rect, scale: f32) -> Self {
        let start = line.notes.iter().map(|note| note.start).min();
        let start = start.unwrap_or(0);
        let end = line.notes.iter().map(last_beat).max();
        let end = end.unwrap_or(start).max(start + 1);
        let pitches = || line.notes.iter().map(|note| i64::from(note.pitch));
        let (low, high) = range(pitches().min(), pitches().max());
        Self {
            rect,
            scale,
            start,
            beats: (end - start) as f32,
            low,
            high,
        }
    }

    fn inner(&self) -> Rect {
        let (x, y) = (36.0 * self.scale, 12.0 * self.scale);
        let r = self.rect;
        Rect::new(r.x + x, r.y + y, r.w - 1.5 * x, r.h - 2.0 * y)
    }

    pub fn x(&self, beat: i64) -> f32 {
        let inner = self.inner();
        inner.x + (beat - self.start) as f32 / self.beats * inner.w
    }

    /// Where the song is. `None` while this line is not on.
    pub fn now(&self, beat: f64) -> Option<f32> {
        let inner = self.inner();
        let since = (beat - self.start as f64) as f32;
        let x = inner.x + since / self.beats * inner.w;
        let edge = 4.0 * self.scale;
        (x >= self.rect.x + edge && x <= self.rect.right() - edge).then_some(x)
    }

    pub fn y(&self, pitch: f32) -> f32 {
        let inner = self.inner();
        inner.bottom() - (pitch - self.low as f32) * self.semitone()
    }

    /// Height of a semitone.
    pub fn semitone(&self) -> f32 {
        self.inner().h / (self.high - self.low) as f32
    }

    /// How far the pointer goes for one beat. In a line with more beats than
    /// pixels a note is slower than the pointer, or nobody could place it.
    pub fn beat(&self) -> f32 {
        (self.inner().w / self.beats).max(self.scale)
    }

    fn note_height(&self) -> f32 {
        (1.7 * self.semitone()).clamp(8.0 * self.scale, 26.0 * self.scale)
    }

    /// The bar of a note. One without a length is a slim mark that is higher
    /// than a bar, because the next note may begin at the same place.
    pub fn note(&self, note: &EditNote) -> Rect {
        let (x, end) = (self.x(note.start), self.x(last_beat(note)));
        let more = if note.length > 0 { 0.0 } else { 12.0 };
        let height = self.note_height() + more * self.scale;
        // Between notes that follow at once a slit stays.
        let width = (end - x - 1.5 * self.scale).max(5.0 * self.scale);
        let y = self.y(note.pitch as f32) - height / 2.0;
        Rect::new(x, y, width, height)
    }

    /// What was sung, one bar for each beat with its pitch. A voice that leaves
    /// the range goes along its edge. Whole pixels leave no slits between beats.
    pub fn track(&self, sung: &[(i64, f64)]) -> Vec<Rect> {
        let height = (0.9 * self.semitone()).clamp(5.0 * self.scale, 13.0 * self.scale);
        let bar = |(beat, pitch): &(i64, f64)| {
            let (x, end) = (self.x(*beat).round(), self.x(*beat + 1).round());
            let pitch = pitch.clamp(self.low as f64, self.high as f64);
            let y = self.y(pitch as f32) - height / 2.0;
            Rect::new(x, y, end - x, height)
        };
        sung.iter().map(bar).collect()
    }

    /// The notes from the lowest to the topmost one. Those without a length lie
    /// above the others and get the click there.
    pub fn order(line: &EditLine) -> impl Iterator<Item = usize> + '_ {
        let of = |empty: bool| {
            let notes = line.notes.iter().enumerate();
            notes.filter_map(move |(i, note)| ((note.length <= 0) == empty).then_some(i))
        };
        of(false).chain(of(true))
    }

    /// Where a click takes a note. Short ones take over some room beside them,
    /// but not from another note.
    pub fn targets(&self, line: &EditLine) -> Vec<Rect> {
        let bars: Vec<Rect> = line.notes.iter().map(|note| self.note(note)).collect();
        let (reach, wide) = (8.0 * self.scale, 22.0 * self.scale);
        (0..bars.len())
            .map(|i| {
                let bar = bars[i];
                let more = ((wide - bar.w) / 2.0).max(0.0);
                let before = i.checked_sub(1).map_or(f32::MIN, |i| bars[i].right());
                let after = bars.get(i + 1).map_or(f32::MAX, |bar| bar.x);
                let left = (bar.x - more).max((before + bar.x) / 2.0).min(bar.x);
                let right = bar.right() + more;
                let right = right.min((after + bar.right()) / 2.0).max(bar.right());
                Rect::new(left, bar.y - reach, right - left, bar.h + 2.0 * reach)
            })
            .collect()
    }

    /// What the pointer takes here: a note, and the part of it. The selected note
    /// comes first. It offers both ends and its middle, each wide enough for a
    /// hand, even if it is short or has no length; then they lie over its
    /// neighbours. The other notes share only their own bar, and a short one is
    /// taken as a whole. A click means the note that is seen here all the same.
    pub fn grip(&self, line: &EditLine, selected: usize, at: [f32; 2]) -> Option<(usize, Grip)> {
        let [x, y] = at;
        let handle = (HANDLE * self.scale).max(LEAST_HANDLE);
        let bars: Vec<Rect> = line.notes.iter().map(|note| self.note(note)).collect();
        let targets = self.targets(line);
        let beside = |i: usize| y >= targets[i].y && y < targets[i].bottom();
        if let Some(bar) = bars.get(selected).filter(|_| beside(selected)) {
            let middle = (bar.w - 2.0 * handle).max(handle) / 2.0;
            let off = x - bar.centerx();
            if off.abs() <= middle {
                return Some((selected, Grip::Whole));
            } else if off.abs() <= middle + handle {
                let grip = if off < 0.0 { Grip::Start } else { Grip::End };
                return Some((selected, grip));
            }
        }
        let end = |i: usize| Some(handle.min(bars[i].w / 3.0)).filter(|end| *end > 0.6 * handle);
        let topmost = Self::order(line)
            .filter(|i| beside(*i) && x >= targets[*i].x && x < targets[*i].right())
            .last();
        if let Some(i) = topmost {
            let grip = match end(i) {
                Some(end) if x < bars[i].x + end => Grip::Start,
                Some(end) if x >= bars[i].right() - end => Grip::End,
                _ => Grip::Whole,
            };
            return Some((i, grip));
        }
        // Nobody aims so well that nothing beside a note is meant.
        let near = (0..bars.len()).filter(|i| beside(*i) && end(*i).is_some());
        let near = near.flat_map(|i| {
            let (start, end) = (bars[i].x - x, x - bars[i].right());
            [(i, Grip::Start, start), (i, Grip::End, end)]
        });
        near.filter(|(.., off)| (0.0..=handle / 2.0).contains(off))
            .min_by(|a, b| a.2.total_cmp(&b.2))
            .map(|(i, grip, _)| (i, grip))
    }

    /// Whether the pointer is so far to the left (-1) or to the right (1) of the
    /// field that a drag goes on by itself. The edge of a full screen is enough.
    pub fn beyond(&self, x: f32) -> i64 {
        let edge = 0.5 * MARGIN * self.scale;
        i64::from(x > self.rect.right() + edge) - i64::from(x < self.rect.x - edge)
    }

    /// The same picture some beats later in the song.
    pub fn moved(self, beats: i64) -> Self {
        Self {
            start: self.start + beats,
            ..self
        }
    }

    /// The same picture, moved just so far that this part of a note is in it.
    pub fn showing(self, note: &EditNote, part: Grip) -> Self {
        let (start, end) = (note.start, last_beat(note));
        let (first, last) = match part {
            Grip::Whole => (start, end),
            Grip::Start => (start, start),
            Grip::End => (end, end),
        };
        let late = last - (self.start + self.beats as i64);
        let early = first - self.start;
        let pitch = i64::from(note.pitch);
        let up = (pitch + 1 - self.high).max(0) + (pitch - 1 - self.low).min(0);
        Self {
            start: self.start + if late > 0 { late } else { early.min(0) },
            low: self.low + up,
            high: self.high + up,
            ..self
        }
    }

    /// Places for flags, each with its pole, its width and whether it would
    /// rather be on the left of the pole. `taken` are the notes and what else has
    /// to stay visible. A flag stands as low as it can. If there is no free
    /// place, it lies below the notes, but never on another flag.
    pub fn flags(&self, taken: &[Rect], flags: &[(f32, bool, f32)]) -> Vec<Flag> {
        let s = self.scale;
        // Beside the names of the octaves.
        let (first, last) = (self.inner().x - 0.5 * s, self.rect.right() - 4.0 * s);
        let (height, step) = (18.0 * s, 4.0 * s);
        let lowest = self.rect.bottom() - 5.0 * s - height;
        let rows = ((lowest - self.rect.y) / step).max(0.0) as usize;
        // The frame of the selected note needs some room too.
        let taken: Vec<Rect> = taken.iter().map(|rect| grown(*rect, 6.0 * s)).collect();
        let mut placed: Vec<Flag> = Vec::new();
        for (x, left, width) in flags {
            let at = |row: usize, left: bool| {
                let from = if left { x - width } else { *x };
                let y = lowest - row as f32 * step;
                let rect = Rect::new(from, y, *width, height);
                Flag { rect, x: *x }
            };
            let free = |flag: &Flag, taken: &[Rect]| {
                let inside = flag.rect.x >= first && flag.rect.right() <= last;
                let others = placed.iter().map(|other| &other.rect);
                inside && !others.chain(taken).any(|rect| touch(*rect, flag.rect))
            };
            let places = || {
                let sides = [*left, !left].into_iter();
                sides.flat_map(|left| (0..=rows).map(move |row| at(row, left)))
            };
            let flag = places().find(|flag| free(flag, &taken));
            let flag = flag.or_else(|| places().find(|flag| free(flag, &[])));
            placed.push(flag.unwrap_or(at(0, *left)));
        }
        placed
    }

    /// Where the names of the pitches stand, each with its size at the normal
    /// size of the letters: in the bar if there is room, else close above or below
    /// it. A name covers no other bar, no name and nothing of `taken`; where that
    /// is impossible it is left out. Only the `selected` note always has one.
    pub fn names(
        &self,
        line: &EditLine,
        sizes: &[[f32; 2]],
        taken: &[Rect],
        selected: usize,
    ) -> Vec<Option<NoteName>> {
        let s = self.scale;
        let bars: Vec<Rect> = line.notes.iter().map(|note| self.note(note)).collect();
        let field = grown(self.rect, -2.0 * s);
        let mut names: Vec<Option<NoteName>> = vec![None; bars.len()];
        // The selected one chooses first.
        let others = (0..bars.len()).filter(|i| *i != selected);
        for i in std::iter::once(selected).chain(others) {
            let (Some(bar), Some([w, h])) = (bars.get(i), sizes.get(i)) else {
                continue;
            };
            let kind = line.notes[i].kind;
            // The star of a golden note, see `draw_bar`.
            let star = if kind.golden() && bar.w > STAR_FROM * s {
                20.0 * s
            } else {
                0.0
            };
            let solid = kind.scored() && !kind.rap() && line.notes[i].length > 0;
            let room = bar.w - star - 8.0 * s;
            if solid && *w <= room && bar.h >= 0.8 * h {
                let x = bar.x + star + (bar.w - star - w) / 2.0;
                let rect = Rect::new(x, bar.centery() - h / 2.0, *w, *h);
                names[i] = Some(NoteName { rect, inside: true });
                continue;
            }
            // The frame of the selected note and its pointer need some room.
            let (above, below) = if i == selected {
                (15.0, 6.0)
            } else {
                (2.0, 2.0)
            };
            let x = bar.centerx() - w / 2.0;
            let x = x.min(field.right() - w).max(field.x);
            let up = Rect::new(x, bar.y - above * s - h, *w, *h);
            let down = Rect::new(x, bar.bottom() + below * s, *w, *h);
            let free = |rect: &Rect| {
                let inside = rect.y >= field.y && rect.bottom() <= field.bottom();
                let placed = names.iter().flatten().map(|name| &name.rect);
                let bars = bars.iter().enumerate();
                let bars = bars.filter(|(k, _)| *k != i).map(|(_, bar)| bar);
                inside && !bars.chain(taken).chain(placed).any(|r| touch(*r, *rect))
            };
            let mut rect = [up, down].into_iter().find(free);
            if i == selected && rect.is_none() {
                let shown = |r: &Rect| r.y >= field.y && r.bottom() <= field.bottom();
                rect = Some(if shown(&up) { up } else { down });
            }
            names[i] = rect.map(|rect| NoteName {
                rect,
                inside: false,
            });
        }
        names
    }

    /// The lines between the beats of the shown line and whether they are
    /// strong ones. `resolution` beats lie between two strong ones. Where they
    /// would be too close, only the strong ones or some of them stay.
    pub fn beats(&self, resolution: i64, offset: i64) -> Vec<(f32, bool)> {
        let beat = self.inner().w / self.beats;
        let resolution = resolution.max(1);
        let mut strong = resolution;
        while (strong as f32) * beat < 16.0 * self.scale {
            strong *= 2;
        }
        let step = if beat < 7.0 * self.scale { strong } else { 1 };
        let first = self.start - (self.start - offset).rem_euclid(step);
        let last = self.start + self.beats as i64;
        (first..=last)
            .step_by(step as usize)
            .filter(|beat| *beat >= self.start)
            .map(|beat| (self.x(beat), (beat - offset).rem_euclid(strong) == 0))
            .collect()
    }

    /// The lines of the pitches in the range and whether they are octaves with a
    /// name: C4 is 0. As with the beats, only some of them stay where they would
    /// be too close. A single wrong number in a file can be two billion
    /// semitones away.
    pub fn pitches(&self) -> Vec<(i64, bool)> {
        let semitone = self.semitone();
        let mut octaves = 12;
        while octaves as f32 * semitone < 14.0 * self.scale && octaves < self.high - self.low {
            octaves *= 2;
        }
        let close = semitone < 3.0 * self.scale;
        let step = if close { octaves } else { 1 };
        let first = (self.low.div_euclid(step) + 1) * step;
        (first..self.high)
            .step_by(step as usize)
            .map(|pitch| (pitch, pitch.rem_euclid(octaves) == 0))
            .collect()
    }
}

/// The end of a note, or its start if a broken file gives it a negative length.
fn last_beat(note: &EditNote) -> i64 {
    note.end().max(note.start)
}

fn grown(rect: Rect, by: f32) -> Rect {
    let Rect { x, y, w, h } = rect;
    Rect::new(x - by, y - by, w + 2.0 * by, h + 2.0 * by)
}

fn touch(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// At least [`SEMITONES`] around the notes.
fn range(low: Option<i64>, high: Option<i64>) -> (i64, i64) {
    let (low, high) = (low.unwrap_or(0) - ROOM, high.unwrap_or(0) + ROOM);
    let mut low = low.div_euclid(STEP) * STEP;
    let mut high = -((-high).div_euclid(STEP)) * STEP;
    while high - low < SEMITONES {
        // Notes sit in the middle rather than at the lower edge.
        if (high - low) / STEP % 2 == 0 {
            high += STEP;
        } else {
            low -= STEP;
        }
    }
    (low, high)
}

/// All lines of the song on one bar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Overview {
    pub rect: Rect,
    scale: f32,
    start: i64,
    beats: f32,
}

impl Overview {
    /// Both voices of a duet have the same time.
    pub fn new(doc: &ChartDoc, rect: Rect, scale: f32) -> Self {
        let notes = || {
            let lines = doc.voices.iter().flat_map(|voice| &voice.lines);
            lines.flat_map(|line| &line.notes)
        };
        let start = notes().map(|note| note.start).min().unwrap_or(0);
        let end = notes().map(last_beat).max().unwrap_or(start);
        Self {
            rect,
            scale,
            start,
            beats: (end - start).max(1) as f32,
        }
    }

    /// Where the song is. `None` before the first and after the last note.
    pub fn now(&self, beat: f64) -> Option<f32> {
        let since = (beat - self.start as f64) as f32 / self.beats;
        (0.0..=1.0)
            .contains(&since)
            .then_some(self.rect.x + since * self.rect.w)
    }

    pub fn x(&self, beat: i64) -> f32 {
        self.rect.x + (beat - self.start) as f32 / self.beats * self.rect.w
    }

    /// Where a mark of the song stands. One beyond the notes stands at the end.
    pub fn mark(&self, beat: f64) -> f32 {
        let share = (beat - self.start as f64) as f32 / self.beats;
        self.rect.x + share.clamp(0.0, 1.0) * self.rect.w
    }

    /// From the first to the last note of a line; `None` if it has none.
    pub fn line(&self, line: &EditLine) -> Option<Rect> {
        let x = self.x(line.notes.first()?.start);
        let width = self.x(line.end()?) - x - self.scale;
        Some(Rect {
            x,
            w: width.max(1.5 * self.scale),
            ..self.rect
        })
    }

    /// A note inside `bar`, the one of its line. Even the shortest can be seen.
    pub fn note(&self, bar: Rect, note: &EditNote) -> Rect {
        let least = 2.0 * self.scale;
        let x = self.x(note.start).min(bar.right() - least).max(bar.x);
        let width = (self.x(last_beat(note)) - x).max(least);
        let w = width.min(bar.right() - x);
        Rect { x, w, ..bar }
    }

    /// Where a click goes to a line: the whole bar belongs to some line, and
    /// the gap between two lines belongs to the nearer one.
    pub fn targets(&self, voice: &Voice) -> Vec<(usize, Rect)> {
        let bars: Vec<(usize, Rect)> = voice
            .lines
            .iter()
            .enumerate()
            .filter_map(|(i, line)| Some((i, self.line(line)?)))
            .collect();
        let middle = |a: Rect, b: Rect| (a.right() + b.x) / 2.0;
        (0..bars.len())
            .map(|k| {
                let (line, bar) = bars[k];
                let before = k.checked_sub(1).map(|k| bars[k].1);
                let left = before.map_or(self.rect.x, |before| middle(before, bar));
                let after = bars.get(k + 1);
                let right = after.map_or(self.rect.right(), |after| middle(bar, after.1));
                let width = (right - left).max(0.0);
                (line, Rect::new(left, self.rect.y, width, self.rect.h))
            })
            .collect()
    }
}

/// The syllables of a line side by side, centered, as they are sung.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Syllables {
    /// Left edge and width of every syllable with its spaces.
    pub cells: Vec<(f32, f32)>,
}

impl Syllables {
    /// From the widths of all syllables. They stand around `center` as far as
    /// `room` lets them. A line that is wider than `room` goes on beyond its edges
    /// and shows the part around the syllable `middle`.
    pub fn new(widths: &[f32], room: Rect, center: f32, middle: usize) -> Self {
        let total: f32 = widths.iter().sum();
        let before: f32 = widths.iter().take(middle).sum();
        let x = if total <= room.w {
            let last = room.right() - total;
            (center - total / 2.0).min(last).max(room.x)
        } else {
            let middle = before + widths.get(middle).copied().unwrap_or(0.0) / 2.0;
            let shift = (middle - room.w / 2.0).clamp(0.0, total - room.w);
            room.x - shift
        };
        let mut next = x;
        let cells = widths.iter().map(|width| {
            let x = next;
            next += width;
            (x, *width)
        });
        Self {
            cells: cells.collect(),
        }
    }
}

/// What a click on the screen means.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    Note(Place),
    Syllable(Place),
    /// A line in the overview.
    Line {
        voice: usize,
        line: usize,
    },
}

impl Target {
    /// The note that a click selects.
    pub fn place(self) -> Place {
        match self {
            Self::Note(place) | Self::Syllable(place) => place,
            Self::Line { voice, line } => Place {
                voice,
                cursor: Cursor { line, note: 0 },
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_format::NoteType;

    const SIZES: [(f32, f32); 6] = [
        (640.0, 360.0),
        (1280.0, 720.0),
        (1920.0, 1080.0),
        (2560.0, 1440.0),
        (1280.0, 1024.0),
        (2560.0, 1080.0),
    ];

    fn line(notes: &[(i64, i64, i32)]) -> EditLine {
        let notes: Vec<EditNote> = notes
            .iter()
            .map(|(start, length, pitch)| {
                EditNote::new(NoteType::Normal, *start, *length, *pitch, "la")
            })
            .collect();
        EditLine::new(notes.first().map_or(0, |note| note.start), notes)
    }

    fn inside(outer: Rect, inner: Rect) -> bool {
        inner.x >= outer.x - 0.01
            && inner.y >= outer.y - 0.01
            && inner.right() <= outer.right() + 0.01
            && inner.bottom() <= outer.bottom() + 0.01
    }

    #[test]
    fn the_song_moves_through_the_line_and_the_overview() {
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            let (s, fields) = (layout.scale, *layout.voices().next().unwrap());
            let line = line(&[(100, 4, 0), (104, 20, 2)]);
            let staff = Staff::new(&line, fields.staff, s);
            for beat in [100, 104, 124] {
                let x = staff.now(beat as f64).unwrap();
                assert!((x - staff.x(beat)).abs() < 0.01);
            }
            let half = (staff.x(104) + staff.x(105)) / 2.0;
            assert!((staff.now(104.5).unwrap() - half).abs() < 0.01);
            // It comes in before the first note and leaves after the last one,
            // but never the field.
            assert!(staff.now(99.8).is_some() && staff.now(124.1).is_some());
            assert!(staff.now(90.0).is_none() && staff.now(130.0).is_none());
            let beats = (900..1_300).filter_map(|tenth| staff.now(f64::from(tenth) / 10.0));
            for x in beats {
                assert!(x > staff.rect.x + s && x < staff.rect.right() - s);
            }

            let text = "#BPM:300\n: 8 4 0 a\n- 14\n: 48 40 0 b\nE\n";
            let doc = ChartDoc::parse(text.as_bytes()).unwrap();
            let overview = Overview::new(&doc, fields.overview, s);
            let bar = fields.overview;
            assert_eq!(overview.now(8.0), Some(bar.x));
            assert!((overview.now(48.0).unwrap() - bar.centerx()).abs() < 0.01);
            assert!((overview.now(88.0).unwrap() - bar.right()).abs() < 0.01);
            assert!(overview.now(7.9).is_none() && overview.now(88.1).is_none());
        }
    }

    #[test]
    fn the_fields_fill_the_screen_and_do_not_touch() {
        for (w, h) in SIZES {
            for duet in [false, true] {
                let layout = EditorLayout::new(w, h, duet);
                let s = layout.scale;
                let mut rows = vec![layout.song];
                for voice in layout.voices() {
                    rows.extend([voice.staff, voice.overview, voice.lyrics]);
                }
                rows.push(layout.footer);
                rows.sort_by(|a, b| a.y.total_cmp(&b.y));
                for pair in rows.windows(2) {
                    assert!(pair[0].bottom() + 6.0 * s <= pair[1].y, "{w}x{h} {duet}");
                }
                for row in &rows {
                    assert!(row.x >= 0.0 && row.bottom() < h && row.h > 14.0 * s);
                }
                assert!(layout.song.right() < layout.note.x);
                for part in [layout.pitch, layout.video] {
                    assert!(inside(layout.note, part), "{part:?}");
                }
                assert!((layout.video.w / layout.video.h - 16.0 / 9.0).abs() < 0.01);
                // The corner of the picture stays inside of the round one.
                let (note, video, round) = (layout.note, layout.video, 20.0 * layout.scale);
                let dx = round - (note.right() - video.right());
                let dy = round - (video.y - note.y);
                assert!(dx.hypot(dy) < round - 2.0 * layout.scale, "{w}x{h}");
                assert!((layout.note.right() - layout.footer.right()).abs() < 0.01);
                assert_eq!(layout.footer.x, layout.song.x);
                assert_eq!(layout.voices().count(), 1 + usize::from(duet));
                let least = if duet { 150.0 } else { 280.0 };
                assert!(layout.voices().all(|voice| voice.staff.h >= least * s));
            }
        }
    }

    #[test]
    fn the_numbers_of_the_note_make_room_for_the_video() {
        for (w, h) in SIZES {
            for duet in [false, true] {
                let layout = EditorLayout::new(w, h, duet);
                let s = layout.scale;
                for video in [false, true] {
                    let fields = layout.note_fields(video);
                    for (i, field) in fields.iter().enumerate() {
                        assert!(inside(layout.note, *field), "{w}x{h}: {field:?}");
                        assert!(field.w >= 100.0 * s, "{w}x{h}: {field:?}");
                        let shown = if video { layout.video } else { layout.pitch };
                        assert!(!touch(*field, shown), "{w}x{h}: {field:?} {shown:?}");
                        // The name of a field begins 4 pixels below its top, its
                        // value ends 5 above its bottom.
                        let letters = |field: &Rect| Rect {
                            y: field.y + 4.0 * s,
                            h: field.h - 9.0 * s,
                            w: field.w - 1.0,
                            ..*field
                        };
                        let others = fields[..i].iter();
                        let free = |other: &Rect| !touch(letters(field), letters(other));
                        assert!(others.clone().all(free), "{w}x{h}: {fields:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_duet_has_its_texts_outside_and_its_overviews_together() {
        let layout = EditorLayout::new(1280.0, 720.0, true);
        let [one, two]: [VoiceLayout; 2] = layout
            .voices()
            .copied()
            .collect::<Vec<_>>()
            .try_into()
            .unwrap();
        let order = [
            one.lyrics,
            one.staff,
            one.overview,
            two.overview,
            two.staff,
            two.lyrics,
        ];
        assert!(order.windows(2).all(|pair| pair[0].y < pair[1].y));
        assert_eq!(one.staff.h, two.staff.h);
    }

    #[test]
    fn a_line_fills_the_staff_and_every_note_is_inside() {
        let lines = [
            line(&[(0, 4, 0), (4, 4, 2), (12, 2, 7)]),
            // High, low, wide, short and broken ones.
            line(&[(100, 1, 40), (101, 0, 41), (101, 3, -20)]),
            line(&[(7, 0, 3)]),
            line(&[(-20, 5, 60), (-10, -3, 60)]),
            line(&[(0, 100_000, 0)]),
            EditLine::new(5, Vec::new()),
        ];
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            for line in &lines {
                let rect = layout.voices().next().unwrap().staff;
                let staff = Staff::new(line, rect, layout.scale);
                assert!(staff.high - staff.low >= SEMITONES);
                for (note, target) in line.notes.iter().zip(staff.targets(line)) {
                    let bar = staff.note(note);
                    assert!(inside(rect, bar), "{note:?} {bar:?} {rect:?}");
                    assert!(bar.w > 2.0 && bar.h > 2.0);
                    assert!(inside(target, bar), "{target:?} {bar:?}");
                }
                if let (Some(first), Some(last)) = (line.notes.first(), line.notes.last()) {
                    let left = staff.note(first).x - rect.x;
                    assert!((left - 36.0 * layout.scale).abs() < 0.5);
                    if last.length > 0 && last.end() == line.end().unwrap() {
                        assert!(staff.note(last).right() <= rect.right());
                    }
                }
            }
        }
    }

    #[test]
    fn pitches_have_their_lines_however_far_apart_they_are() {
        for (w, h) in SIZES {
            for duet in [false, true] {
                let layout = EditorLayout::new(w, h, duet);
                let (s, rect) = (layout.scale, layout.voices().next().unwrap().staff);
                let usual = Staff::new(&line(&[(0, 4, -5), (4, 4, 14)]), rect, s);
                let all: Vec<i64> = (usual.low + 1..usual.high).collect();
                let lines = usual.pitches();
                assert!(lines.iter().map(|(pitch, _)| *pitch).eq(all));
                assert!(lines.iter().all(|(p, octave)| (p % 12 == 0) == *octave));
                for (low, high) in [(-40, 60), (0, i32::MAX), (i32::MIN, i32::MAX)] {
                    let staff = Staff::new(&line(&[(0, 4, low), (4, 4, high)]), rect, s);
                    let lines = staff.pitches();
                    assert!((2..200).contains(&lines.len()), "{}", lines.len());
                    let named: Vec<f32> = lines
                        .iter()
                        .filter(|(_, octave)| *octave)
                        .map(|(pitch, _)| staff.y(*pitch as f32))
                        .collect();
                    assert!(named.len() >= 2, "{low} to {high}");
                    assert!(named.windows(2).all(|pair| pair[0] - pair[1] >= 13.9 * s));
                }
            }
        }
    }

    #[test]
    fn everything_that_is_recognized_has_a_box_on_the_bar() {
        for hz in [rsing_pitch::DEFAULT_FMIN, rsing_pitch::DEFAULT_FMAX] {
            let pitch = rsing_pitch::hz_to_pitch(hz).round() as i32;
            assert!(PitchBar::PITCHES.contains(&pitch), "{pitch}");
        }
        for (w, h) in SIZES {
            let bar = PitchBar::new(EditorLayout::new(w, h, false).pitch);
            let places: Vec<Rect> = PitchBar::PITCHES.map(|pitch| bar.place(pitch)).collect();
            assert_eq!(places.len(), 47);
            assert!(places.iter().all(|place| inside(bar.rect, *place)));
            assert!(places.windows(2).all(|pair| pair[0].right() < pair[1].x));
            assert_eq!((bar.place(-40), bar.place(90)), (places[0], places[46]));
        }
        let octaves = |pitch| PitchBar::octaves(pitch).collect::<Vec<_>>();
        assert_eq!(octaves(2), [-10, 2, 14]);
        assert_eq!(octaves(-33), [-21, -9, 3, 15]);
        assert_eq!(octaves(i32::MAX), octaves(7));
        assert_eq!(octaves(i32::MIN), octaves(4));
    }

    #[test]
    fn what_was_sung_stays_on_the_staff_and_keeps_its_gaps() {
        let line = line(&[(10, 4, 0), (14, 6, 12)]);
        for (w, h) in SIZES {
            for duet in [false, true] {
                let layout = EditorLayout::new(w, h, duet);
                let rect = layout.voices().next().unwrap().staff;
                let staff = Staff::new(&line, rect, layout.scale);
                let sung = [(10, 0.4), (11, -5.9), (13, 11.5), (14, 17.9), (19, 6.1)];
                let bars = staff.track(&sung);
                assert_eq!(bars.len(), sung.len());
                for (bar, (beat, _)) in bars.iter().zip(sung) {
                    assert!(inside(rect, *bar), "{bar:?} {rect:?}");
                    assert!((bar.x - staff.x(beat)).abs() <= 0.5);
                    assert!((bar.right() - staff.x(beat + 1)).abs() <= 0.51);
                }
                // Beside each other they touch, and a silent beat is left out.
                assert_eq!(bars[0].right(), bars[1].x);
                assert!(bars[2].x - bars[1].right() > 0.9 * bars[0].w);
                // Far outside it goes along the edge.
                for bar in staff.track(&[(12, -40.0), (12, 60.0)]) {
                    assert!(inside(rect, bar), "{bar:?} {rect:?}");
                }
                // A bit too high is above the middle of the note.
                let note = staff.note(&line.notes[0]);
                let above = note.centery() - bars[0].centery();
                assert!(above > 0.0 && above < bars[0].h, "{above}");
            }
        }
    }

    #[test]
    fn a_note_goes_up_when_its_pitch_does() {
        let rect = EditorLayout::new(1280.0, 720.0, false)
            .voices()
            .next()
            .unwrap()
            .staff;
        let mut up = 0;
        for pitch in 0..24 {
            let y = |pitch| {
                let line = line(&[(0, 4, 0), (4, 4, 5), (8, 4, pitch)]);
                Staff::new(&line, rect, 1.0).note(&line.notes[2]).y
            };
            up += usize::from(y(pitch + 1) < y(pitch));
        }
        // Only a new range moves it back, and that comes every sixth semitone.
        assert!(up >= 20, "{up}");
    }

    #[test]
    fn beats_get_thinner_instead_of_a_grey_wall() {
        let rect = Rect::new(0.0, 0.0, 1200.0, 300.0);
        for length in [1, 4, 30, 200, 900, 40_000, 2_000_000] {
            let staff = Staff::new(&line(&[(6, length, 0)]), rect, 1.0);
            let beats = staff.beats(4, 0);
            assert!(beats.windows(2).all(|pair| pair[1].0 - pair[0].0 >= 6.9));
            assert!(beats.len() <= 200, "{length}: {}", beats.len());
            assert!(beats
                .iter()
                .all(|(x, _)| *x >= rect.x && *x <= rect.right()));
            if length > 8 {
                assert!(beats.iter().any(|(_, strong)| *strong));
            }
        }
        let staff = Staff::new(&line(&[(6, 8, 0)]), rect, 1.0);
        let strong = |resolution, offset| {
            let beats = staff.beats(resolution, offset);
            let strong = beats.iter().enumerate().filter(|(_, beat)| beat.1);
            strong.map(|(i, _)| 6 + i as i64).collect::<Vec<_>>()
        };
        assert_eq!(strong(4, 0), [8, 12]);
        assert_eq!(strong(4, 1), [9, 13]);
        assert_eq!(strong(3, 0), [6, 9, 12]);
        assert_eq!(strong(0, 0), [6, 7, 8, 9, 10, 11, 12, 13, 14]);
    }

    #[test]
    fn short_notes_can_be_hit_but_take_nothing_from_others() {
        let line = line(&[(0, 1, 0), (1, 1, 0), (2, 40, 0), (300, 1, 0), (600, 4, 0)]);
        let staff = Staff::new(&line, Rect::new(0.0, 0.0, 1200.0, 300.0), 1.0);
        let targets = staff.targets(&line);
        for (i, pair) in targets.windows(2).enumerate() {
            // Only the least width of a bar may reach over the next note.
            let bar = staff.note(&line.notes[i]).right();
            assert!(pair[0].right() <= pair[1].x.max(bar) + 0.01);
        }
        // The one in the open has room on both sides.
        assert!(targets[3].w >= 21.9, "{targets:?}");
    }

    /// Splitting a note of one beat leaves such a note directly in front of the
    /// next one.
    #[test]
    fn a_note_without_a_length_is_seen_and_hit_before_the_next_one() {
        let line = line(&[(0, 1, 4), (1, 0, 4), (1, 6, 4), (8, 9, 2)]);
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            let rect = layout.voices().next().unwrap().staff;
            let staff = Staff::new(&line, rect, layout.scale);
            let order: Vec<usize> = Staff::order(&line).collect();
            assert_eq!(order, [0, 2, 3, 1]);
            let bars: Vec<Rect> = line.notes.iter().map(|note| staff.note(note)).collect();
            let (mark, next) = (bars[1], bars[2]);
            assert_eq!(mark.x, next.x);
            assert!(mark.y < next.y && mark.bottom() > next.bottom());
            assert!(mark.w < next.w / 4.0);
            // The last one that is hit counts.
            let targets = staff.targets(&line);
            let hit = |x: f32| {
                let hit = |i: &&usize| (targets[**i].x..targets[**i].right()).contains(&x);
                order.iter().rev().find(hit).copied()
            };
            assert_eq!(hit(mark.centerx()), Some(1));
            assert_eq!(hit(mark.right() + 1.0), Some(2));
            assert_eq!(hit(bars[0].centerx()), Some(0));
        }
    }

    /// Lines whose notes are hard to take: short ones, some without a length or
    /// with a broken one, neighbours at the same pitch, and a very long line.
    fn crowded() -> Vec<EditLine> {
        vec![
            line(&[(0, 1, 4), (1, 0, 4), (1, 6, 4), (8, 9, 2)]),
            line(&[(0, 1, 0), (1, 1, 0), (2, 1, 0), (3, 400, 0), (403, 0, 0)]),
            line(&[(0, 900, 0), (400, 1, 0), (401, -3, 1), (2_000, 20, 0)]),
            line(&[(7, 0, 3)]),
            line(&[(0, 30, 0), (30, 30, 12)]),
        ]
    }

    /// The parts of notes along the middle of one of them, with their widths.
    fn grips(staff: &Staff, line: &EditLine, selected: usize, along: usize) -> Vec<(Part, f32)> {
        const STEP: f32 = 0.25;
        let y = staff.note(&line.notes[along]).centery();
        let mut found: Vec<(Part, f32)> = Vec::new();
        let mut x = staff.rect.x - 20.0 * staff.scale;
        while x < staff.rect.right() + 20.0 * staff.scale {
            let part = staff.grip(line, selected, [x, y]);
            match found.last_mut() {
                Some((before, width)) if *before == part => *width += STEP,
                _ => found.push((part, STEP)),
            }
            x += STEP;
        }
        found
    }

    type Part = Option<(usize, Grip)>;

    #[test]
    fn every_part_of_the_selected_note_is_wide_enough_for_a_hand() {
        for (w, h) in SIZES {
            for (duet, line) in [false, true]
                .into_iter()
                .flat_map(|duet| crowded().into_iter().map(move |line| (duet, line)))
            {
                let layout = EditorLayout::new(w, h, duet);
                let rect = layout.voices().next().unwrap().staff;
                let staff = Staff::new(&line, rect, layout.scale);
                for selected in 0..line.notes.len() {
                    let parts = grips(&staff, &line, selected, selected);
                    let own: Vec<_> = parts
                        .iter()
                        .filter_map(|(part, width)| {
                            let (_, grip) = part.filter(|(note, _)| *note == selected)?;
                            Some((grip, *width))
                        })
                        .collect();
                    let order: Vec<Grip> = own.iter().map(|(grip, _)| *grip).collect();
                    assert_eq!(order, [Grip::Start, Grip::Whole, Grip::End]);
                    for (grip, width) in own {
                        let least = (10.0 * layout.scale).max(8.0) - 0.5;
                        assert!(width >= least, "{w}x{h}: {grip:?} {width}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_other_notes_are_taken_inside_their_own_bar() {
        let line = line(&[
            (0, 30, 0),
            (30, 1, 0),
            (40, 30, 0),
            (70, 30, 0),
            (120, 9, 7),
        ]);
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            let rect = layout.voices().next().unwrap().staff;
            let staff = Staff::new(&line, rect, layout.scale);
            let parts = grips(&staff, &line, 4, 0);
            let order: Vec<Part> = parts.iter().map(|(part, _)| *part).collect();
            let whole = |note| {
                let grips = [Grip::Start, Grip::Whole, Grip::End];
                grips.map(|grip| Some((note, grip)))
            };
            let mut expected = vec![None];
            expected.extend(whole(0));
            // The short one is moved as a whole until it is selected.
            expected.extend([Some((1, Grip::Whole)), None]);
            expected.extend(whole(2));
            expected.extend(whole(3));
            expected.push(None);
            assert_eq!(order, expected, "{w}x{h}");
            // A little beside an end still means it, but not far into the room
            // where nothing is.
            let start = parts[1].1;
            let bar = staff.note(&line.notes[0]);
            let handle = (10.0 * layout.scale).max(8.0);
            assert!((start - 1.5 * handle).abs() < 0.6 && start < bar.w / 2.0);
            // Where two notes meet, each of them has its own end.
            let x = staff.x(70);
            let y = bar.centery();
            let near = |x| staff.grip(&line, 4, [x, y]);
            assert_eq!(near(x - 2.0), Some((2, Grip::End)));
            assert_eq!(near(x + 2.0), Some((3, Grip::Start)));
            // Above and below a note there is nothing to take.
            let above = bar.y - 12.0 * layout.scale;
            assert_eq!(staff.grip(&line, 4, [bar.centerx(), above]), None);
            assert_eq!(staff.grip(&line, 0, [bar.centerx(), above]), None);
        }
        let staff = Staff::new(&line, Rect::new(0.0, 0.0, 1200.0, 300.0), 1.0);
        assert_eq!(staff.grip(&EditLine::new(5, vec![]), 0, [9.0, 9.0]), None);
    }

    #[test]
    fn a_dragged_note_takes_the_picture_along_only_when_it_leaves() {
        let line = line(&[(0, 4, 0), (4, 4, 2), (12, 2, 7)]);
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            let rect = layout.voices().next().unwrap().staff;
            let staff = Staff::new(&line, rect, layout.scale);
            for (start, length, pitch) in [
                (0, 14, 0),
                (13, 1, 7),
                (14, 2, 7),
                (90, 3, 0),
                (-7, 4, 0),
                (5, 0, 60),
                (5, 1, -60),
                (3, 90, 0),
                (-60, 90, 1),
            ] {
                let note = EditNote::new(NoteType::Normal, start, length, pitch, "la");
                let moved = staff.showing(&note, Grip::Whole);
                assert_eq!(moved.beat(), staff.beat());
                assert_eq!(moved.semitone(), staff.semitone());
                let bar = moved.note(&note);
                assert!(bar.y >= rect.y && bar.bottom() <= rect.bottom(), "{note:?}");
                let ends = [bar.x, bar.right()];
                let sees = |x: &f32| (rect.x..=rect.right()).contains(x);
                // The end that was pulled out of the picture.
                let pulled = usize::from(start + length > 14);
                assert!(sees(&ends[pulled]), "{note:?} {bar:?} {rect:?}");
                if length < 14 {
                    assert!(ends.iter().all(sees), "{note:?} {bar:?} {rect:?}");
                    // No further than needed.
                    assert_eq!(moved.showing(&note, Grip::Whole), moved);
                }
                // Of a long note, the held end is enough.
                for (part, end) in [(Grip::Start, start), (Grip::End, start + length)] {
                    let moved = staff.showing(&note, part);
                    assert!(sees(&moved.x(end)), "{part:?} {note:?}");
                    assert_eq!(moved.showing(&note, part), moved);
                }
                if inside(staff.inner(), staff.note(&note)) {
                    assert_eq!(moved, staff, "{note:?}");
                }
            }
        }
    }

    #[test]
    fn the_buttons_are_inside_and_no_message_has_too_little_room() {
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, false);
            let (s, song) = (layout.scale, layout.song);
            let numbers = layout.numbers();
            let rects: Vec<Rect> = numbers
                .iter()
                .flat_map(|number| [number.value, number.less, number.more])
                .collect();
            for pair in rects.windows(2) {
                assert!(pair[0].right() <= pair[1].x + 0.01, "{pair:?}");
            }
            for rect in &rects {
                assert!(inside(song, *rect), "{rect:?} {song:?}");
                assert!(rect.w >= 32.0 * s - 0.01 && rect.h >= 50.0 * s - 0.01);
            }

            let row = layout.footer;
            for needs in [
                [60.0, 100.0, 60.0, 70.0],
                [60.0, 900.0, 60.0, 70.0],
                [900.0, 900.0, 900.0, 900.0],
                [900.0, 40.0, 700.0, 40.0],
                [0.0; 4],
            ] {
                let needs = needs.map(|need| need * s);
                let (buttons, rest) = layout.buttons(needs);
                let mut x = row.x;
                for (button, need) in buttons.iter().zip(needs) {
                    assert!(inside(row, *button) && button.h == row.h);
                    assert!(button.x >= x && button.w <= need + 0.01);
                    // Only the long ones give way to the others.
                    assert!(button.w >= need.min(105.0 * s) - 0.01, "{button:?} {need}");
                    x = button.right() + 6.0 * s;
                }
                assert!(rest.x >= x && inside(row, rest));
                assert!(rest.w >= 0.5 * row.w, "{w}x{h}: {rest:?} {row:?}");
            }
            let few = [60.0 * s, 100.0 * s, 60.0 * s, 70.0 * s];
            let (buttons, _) = layout.buttons(few);
            assert_eq!(buttons.map(|button| button.w), few);
        }
    }

    #[test]
    fn flags_are_inside_the_staff_and_cover_no_note() {
        let lines = [
            line(&[(0, 8, 4), (8, 8, 2), (20, 10, 0)]),
            // Low and high ones over the whole width.
            line(&[(0, 60, -20), (60, 2, 30), (62, 58, -20), (120, 40, 30)]),
            line(&[(0, 100, 0)]),
            line(&[(0, 1, 5), (1, 0, 5), (1, 90, 5)]),
            line(&[(0, 3, 0), (4, 80, 12), (84, 3, 0)]),
        ];
        for (w, h) in SIZES {
            for duet in [false, true] {
                let layout = EditorLayout::new(w, h, duet);
                let s = layout.scale;
                let rect = layout.voices().next().unwrap().staff;
                for line in &lines {
                    let staff = Staff::new(line, rect, s);
                    let bars: Vec<Rect> = line.notes.iter().map(|n| staff.note(n)).collect();
                    for bar in &bars {
                        // Preview and medley begin here, and it ends here too.
                        let flags = [
                            (bar.x, false, 80.0 * s),
                            (bar.x, false, 75.0 * s),
                            (bar.right(), true, 75.0 * s),
                        ];
                        let flags = staff.flags(&bars, &flags);
                        assert_eq!(flags.len(), 3);
                        for (i, flag) in flags.iter().enumerate() {
                            assert!(inside(rect, flag.rect), "{flag:?} {rect:?}");
                            // It stands at its pole.
                            let sides = [flag.rect.x, flag.rect.right()];
                            assert!(sides.iter().any(|x| (x - flag.x).abs() < 0.01));
                            let hides = bars.iter().any(|bar| touch(*bar, flag.rect));
                            assert!(!hides, "{w}x{h} {duet}: {flag:?} {bars:?}");
                            let others = flags[..i].iter();
                            let hides = others.clone().any(|other| touch(other.rect, flag.rect));
                            assert!(!hides, "{w}x{h} {duet}: {flags:?} {rect:?} {bars:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn names_of_pitches_hide_nothing_and_the_selected_note_always_has_one() {
        let mut rng = crate::rng::Lcg(11);
        let kinds = [
            NoteType::Normal,
            NoteType::Golden,
            NoteType::Rap,
            NoteType::Freestyle,
        ];
        let (mut inside_bars, mut beside, mut without) = (0, 0, 0);
        for round in 0..400 {
            let mut start = 0;
            let count = 1 + rng.below(40);
            let mut notes = Vec::new();
            for _ in 0..count {
                let length = rng.below(12) as i64;
                notes.push((start, length, rng.below(25) as i32 - 12));
                start += length + rng.below(3) as i64;
            }
            let mut line = line(&notes);
            for note in &mut line.notes {
                note.kind = kinds[rng.below(4)];
            }
            let (w, h) = SIZES[round % SIZES.len()];
            let layout = EditorLayout::new(w, h, round % 2 == 0);
            let s = layout.scale;
            let rect = layout.voices().next().unwrap().staff;
            let staff = Staff::new(&line, rect, s);
            let bars: Vec<Rect> = line.notes.iter().map(|n| staff.note(n)).collect();
            let sizes: Vec<_> = (0..count)
                .map(|i| [[9.0 * s, 15.0 * s], [17.0 * s, 15.0 * s]][i % 2])
                .collect();
            let selected = rng.below(count);
            let wanted = [(bars[0].x, false, 80.0 * s)];
            let flags: Vec<Rect> = staff.flags(&bars, &wanted).iter().map(|f| f.rect).collect();
            let names = staff.names(&line, &sizes, &flags, selected);
            assert_eq!(names.len(), count);
            assert!(names[selected].is_some());
            for (i, name) in names.iter().enumerate() {
                let Some(name) = name else {
                    without += 1;
                    continue;
                };
                if name.inside {
                    inside_bars += 1;
                    let bar = bars[i];
                    let kind = line.notes[i].kind;
                    assert!(name.rect.x >= bar.x && name.rect.right() <= bar.right());
                    assert!(kind.scored() && !kind.rap());
                    if kind.golden() && bar.w > STAR_FROM * s {
                        assert!(name.rect.x >= bar.x + 20.0 * s, "beside the star");
                    }
                    continue;
                }
                beside += 1;
                assert!(inside(rect, name.rect), "{name:?} {rect:?}");
                if i == selected {
                    continue;
                }
                let covers = |other: &Rect| touch(*other, name.rect);
                assert!(!bars.iter().chain(&flags).any(covers), "{name:?}");
                let others = names.iter().enumerate().filter(|(k, _)| *k != i);
                let mut others = others.filter_map(|(_, other)| other.as_ref());
                assert!(!others.any(|other| covers(&other.rect)), "{name:?}");
            }
        }
        let seen = (inside_bars, beside, without);
        assert!(
            inside_bars > 100 && beside > 100 && without > 10,
            "{seen:?}"
        );
    }

    #[test]
    fn a_mark_stands_at_its_beat_and_never_outside_of_the_bar() {
        let song = doc(vec![vec![line(&[(10, 10, 0)]), line(&[(90, 20, 0)])]]);
        let overview = Overview::new(&song, Rect::new(100.0, 0.0, 1000.0, 18.0), 1.0);
        // From beat 10 to beat 110: ten pixels for each beat.
        for (beat, x) in [
            (10.0, 100.0),
            (10.5, 105.0),
            // Between two lines, where no note is.
            (50.0, 500.0),
            (110.0, 1100.0),
            (-400.0, 100.0),
            (9_999.0, 1100.0),
        ] {
            assert!((overview.mark(beat) - x).abs() < 0.01, "{beat}");
        }
    }

    #[test]
    fn flags_stand_in_the_part_that_they_mean_where_there_is_room() {
        let rect = Rect::new(0.0, 0.0, 1200.0, 360.0);
        let line = line(&[(0, 4, 0), (4, 100, 2), (104, 2, 4)]);
        let staff = Staff::new(&line, rect, 1.0);
        let bars: Vec<Rect> = line.notes.iter().map(|note| staff.note(note)).collect();
        let place = |x: f32, left| staff.flags(&bars, &[(x, left, 70.0)])[0];
        let start = place(bars[1].x, false).rect;
        assert_eq!((start.x, start.bottom()), (bars[1].x, 355.0));
        let end = place(bars[1].right(), true).rect;
        assert_eq!((end.right(), end.bottom()), (bars[1].right(), 355.0));
        // They turn round at the edges instead of being cut off.
        assert_eq!(place(bars[0].right(), true).rect.x, bars[0].right());
        assert_eq!(place(bars[2].x, false).rect.right(), bars[2].x);
        // Under a low note there is no room, so it goes above.
        let low = Rect::new(0.0, 340.0, 1200.0, 12.0);
        let above = staff.flags(&[low], &[(300.0, false, 70.0)])[0].rect;
        assert!(above.bottom() < low.y && above.bottom() > low.y - 12.0);
        // Without any room it stays inside; the notes are drawn over it.
        let flags = staff.flags(&[rect], &[(300.0, false, 70.0); 2]);
        assert!(flags.iter().all(|flag| inside(rect, flag.rect)));
        assert!(!touch(flags[0].rect, flags[1].rect));
    }

    fn doc(voices: Vec<Vec<EditLine>>) -> ChartDoc {
        let mut doc = ChartDoc::parse(b"#BPM:100\n: 0 1 0 a\nE\n").unwrap();
        doc.voices = voices.into_iter().map(Voice::new).collect();
        doc
    }

    #[test]
    fn every_place_of_the_overview_belongs_to_a_line() {
        let doc = doc(vec![vec![
            line(&[(10, 5, 0)]),
            line(&[(30, 10, 0)]),
            EditLine::new(41, Vec::new()),
            line(&[(42, 0, 0)]),
            line(&[(90, 20, 0)]),
        ]]);
        let rect = Rect::new(40.0, 500.0, 1200.0, 20.0);
        let overview = Overview::new(&doc, rect, 1.0);
        assert_eq!((overview.x(10), overview.x(110)), (40.0, 1240.0));
        let targets = overview.targets(&doc.voices[0]);
        assert_eq!(
            targets.iter().map(|(line, _)| *line).collect::<Vec<_>>(),
            [0, 1, 3, 4]
        );
        assert_eq!(targets[0].1.x, rect.x);
        assert_eq!(targets[3].1.right(), rect.right());
        for pair in targets.windows(2) {
            assert!((pair[0].1.right() - pair[1].1.x).abs() < 0.01);
        }
        for (i, target) in &targets {
            let bar = overview.line(&doc.voices[0].lines[*i]).unwrap();
            assert!(target.x <= bar.x && target.right() >= bar.right() - 0.01);
        }
    }

    #[test]
    fn every_note_is_inside_its_line_in_the_overview() {
        let doc = doc(vec![vec![
            line(&[(0, 10, 0), (10, 0, 0), (12, 30, 0), (42, 1, 0), (43, 0, 0)]),
            line(&[(10_000, 1, 0)]),
        ]]);
        let overview = Overview::new(&doc, Rect::new(40.0, 500.0, 1200.0, 20.0), 1.0);
        for line in &doc.voices[0].lines {
            // The current line has a least width of its own.
            let bar = overview.line(line).unwrap();
            let bar = Rect {
                w: bar.w.max(4.0),
                ..bar
            };
            let mut before = bar.x;
            for note in &line.notes {
                let note = overview.note(bar, note);
                assert!(inside(bar, note) && note.w >= 2.0, "{note:?} {bar:?}");
                assert!(note.x >= before, "{note:?} {before}");
                before = note.x;
            }
        }
    }

    #[test]
    fn both_voices_have_the_same_time_in_the_overview() {
        let doc = doc(vec![vec![line(&[(10, 5, 0)])], vec![line(&[(0, 20, 0)])]]);
        let overview = Overview::new(&doc, Rect::new(0.0, 0.0, 200.0, 10.0), 1.0);
        let bar = |voice: usize| overview.line(&doc.voices[voice].lines[0]).unwrap();
        assert_eq!(bar(0).x, 100.0);
        assert_eq!(bar(1).x, 0.0);
    }

    #[test]
    fn syllables_are_centered_and_a_long_line_follows_the_cursor() {
        let room = Rect::new(100.0, 0.0, 400.0, 40.0);
        let short = Syllables::new(&[50.0, 30.0, 20.0], room, 300.0, 1);
        assert_eq!(short.cells, [(250.0, 50.0), (300.0, 30.0), (330.0, 20.0)]);
        let widths = [100.0; 10];
        for selected in 0..10 {
            let long = Syllables::new(&widths, room, 300.0, selected);
            let (x, width) = long.cells[selected];
            assert!(x >= room.x && x + width <= room.right(), "{selected}");
            // No empty room at the ends.
            assert!(long.cells[0].0 <= room.x);
            assert!(long.cells[9].0 + 100.0 >= room.right());
        }
        assert!(Syllables::new(&[], room, 300.0, 0).cells.is_empty());
    }

    #[test]
    fn the_name_of_a_voice_takes_no_place_from_notes_or_syllables() {
        // Up to the last semitone of the range, at every end of the line.
        let wide = [-5, -2, 0, 4, 7, 9, 12, 15].map(|pitch| (4 * i64::from(pitch), 3, pitch));
        let lines = [line(&wide), line(&[(0, 9, 15), (9, 9, -5), (18, 1, 15)])];
        for (w, h) in SIZES {
            let layout = EditorLayout::new(w, h, true);
            let s = layout.scale;
            for fields in layout.voices() {
                let row = fields.lyrics;
                let long = 0.3 * row.w;
                for width in [60.0 * s, long] {
                    let (room, x) = fields.syllables(Some(width), s);
                    let name = Rect { x, w: width, ..row };
                    assert!(inside(row, name) && inside(row, room));
                    for line in &lines {
                        let staff = Staff::new(line, fields.staff, s);
                        for note in &line.notes {
                            // With the frame and the pointer of the selected one.
                            assert!(!touch(grown(staff.note(note), 15.0 * s), name));
                        }
                    }
                    let mut before = f32::MAX;
                    for count in 1..60 {
                        let widths = vec![40.0 * s; count];
                        let cells = Syllables::new(&widths, room, row.centerx(), 0).cells;
                        let (first, last) = (cells[0].0, cells[count - 1].0 + 40.0 * s);
                        let total = last - first;
                        if total > room.w {
                            // It goes on behind the edge, where it is cut off.
                            assert!((first - room.x).abs() < 0.01);
                            continue;
                        }
                        assert!(first >= room.x - 0.01 && last < name.x);
                        // In the middle, and beside the name only if it must be.
                        let centered = (first + last) / 2.0 - row.centerx();
                        assert!(centered.abs() < 0.01 || (room.right() - last).abs() < 0.01);
                        // Nothing jumps while somebody types.
                        assert!(first <= before);
                        before = first;
                    }
                }
                let (alone, _) = fields.syllables(None, s);
                assert!((alone.centerx() - row.centerx()).abs() < 0.01);
            }
        }
    }
}
