//! Where everything is on the editor's screen: the info box, the notes of the
//! current line, the overview of the song and the syllables. No drawing here.

use rsing_format::{ChartDoc, EditLine, EditNote, Voice};
use rsing_render::Rect;

use super::{Cursor, Place};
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

/// The fields of one voice.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoiceLayout {
    pub staff: Rect,
    /// All lines of the song on one bar.
    pub overview: Rect,
    pub lyrics: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorLayout {
    pub scale: f32,
    /// Song and numbers on the left, the selected note on the right.
    pub song: Rect,
    pub note: Rect,
    first: VoiceLayout,
    /// The original puts the overviews of a duet side by side between the
    /// notes, and each text outside.
    second: Option<VoiceLayout>,
    pub footer: Rect,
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
        Self {
            scale: s,
            song: Rect { w: half, ..info },
            note: Rect {
                x: x + half + GAP * s,
                w: half,
                ..info
            },
            first,
            second,
            footer,
        }
    }

    pub fn voices(&self) -> impl Iterator<Item = &VoiceLayout> {
        std::iter::once(&self.first).chain(&self.second)
    }
}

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

    pub fn y(&self, pitch: f32) -> f32 {
        let inner = self.inner();
        inner.bottom() - (pitch - self.low as f32) * self.semitone()
    }

    fn semitone(&self) -> f32 {
        self.inner().h / (self.high - self.low) as f32
    }

    fn note_height(&self) -> f32 {
        (1.7 * self.semitone()).clamp(8.0 * self.scale, 26.0 * self.scale)
    }

    /// The bar of a note. One without a length can still be seen.
    pub fn note(&self, note: &EditNote) -> Rect {
        let (x, end) = (self.x(note.start), self.x(last_beat(note)));
        let height = self.note_height();
        // Between notes that follow at once a slit stays.
        let width = (end - x - 1.5 * self.scale).max(5.0 * self.scale);
        let y = self.y(note.pitch as f32) - height / 2.0;
        Rect::new(x, y, width, height)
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

    /// Octaves in the range, as pitches: C4 is 0.
    pub fn octaves(&self) -> impl Iterator<Item = i64> {
        let first = self.low.div_euclid(12) + 1;
        (first * 12..self.high).step_by(12)
    }
}

/// The end of a note, or its start if a broken file gives it a negative length.
fn last_beat(note: &EditNote) -> i64 {
    note.end().max(note.start)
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

    pub fn x(&self, beat: i64) -> f32 {
        self.rect.x + (beat - self.start) as f32 / self.beats * self.rect.w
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
    /// From the widths of all syllables. A line that is wider than `room` goes
    /// on beyond its edges and shows the part around the selected syllable.
    pub fn new(widths: &[f32], room: Rect, selected: usize) -> Self {
        let total: f32 = widths.iter().sum();
        let before: f32 = widths.iter().take(selected).sum();
        let x = if total <= room.w {
            room.x + (room.w - total) / 2.0
        } else {
            let middle = before + widths.get(selected).copied().unwrap_or(0.0) / 2.0;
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
                assert!((layout.note.right() - layout.footer.right()).abs() < 0.01);
                assert_eq!(layout.voices().count(), 1 + usize::from(duet));
                let least = if duet { 150.0 } else { 280.0 };
                assert!(layout.voices().all(|voice| voice.staff.h >= least * s));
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
        let short = Syllables::new(&[50.0, 30.0, 20.0], room, 1);
        assert_eq!(short.cells, [(250.0, 50.0), (300.0, 30.0), (330.0, 20.0)]);
        let widths = [100.0; 10];
        for selected in 0..10 {
            let long = Syllables::new(&widths, room, selected);
            let (x, width) = long.cells[selected];
            assert!(x >= room.x && x + width <= room.right(), "{selected}");
            // No empty room at the ends.
            assert!(long.cells[0].0 <= room.x);
            assert!(long.cells[9].0 + 100.0 >= room.right());
        }
        assert!(Syllables::new(&[], room, 0).cells.is_empty());
    }
}
