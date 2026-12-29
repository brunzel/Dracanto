//! Geometry of the singing screen in one place, authored at 1280x720. Drawing,
//! mouse targets and Canti's place all read it, so nothing can drift apart.

use crate::sheet::{viewport_scale, SheetLayout};
use rsing_platform::mic::MAX_PLAYERS;
use rsing_render::Rect;

/// Padding of the dark panel around the note sheet.
pub const SHEET_PADDING: f32 = 14.0;

/// Share of the sheet width at which notes are sung.
const PLAYHEAD: f32 = 0.26;
const MARGIN: f32 = 40.0;
const CARD_GAP: f32 = 18.0;
/// More than four cards need every pixel for names and scores.
const CROWD_GAP: f32 = 12.0;
/// Two singers leave room for the gap between their scores.
const DUEL_GAP: f32 = 84.0;
const CARD_TOP: f32 = 70.0;
const CARD_HEIGHT: f32 = 92.0;
const SHEET_TOP: f32 = 214.0;
/// Distance of the lower sheet edge from the lower screen edge.
const SHEET_BOTTOM: f32 = 235.0;
/// Large lyrics need the room of a second row.
const LARGE_LYRICS: f32 = 30.0;
const TIME_BAR: f32 = 43.0;
/// Distance between a sheet and the lyrics below it.
const LYRICS_GAP: f32 = 6.0;

/// Two voices above each other: the padding of their panels, the height of
/// their lyrics, normal and large, and the distance between the two.
const STOREY_PADDING: f32 = 10.0;
const STOREY_LYRICS: [f32; 2] = [95.0, 108.0];
const STOREY_GAP: f32 = 10.0;
/// Distance of the lower lyrics from the lower screen edge.
const STOREY_BOTTOM: f32 = 56.0;
/// Notes of a storey, compared with those of a sheet that has the whole height.
const STOREY_NOTES: f32 = 0.72;

/// One sheet per singer: the distance between two rows, and the one between two
/// columns, where the mark of a singer stands.
const FIELD_GAP: f32 = 8.0;
const FIELD_MARGIN: f32 = 40.0;

/// The view without notes: names, words and next line of one of two voices, and
/// the distance between the two blocks. The number of a run-up stands there.
const WORDS_TOP: f32 = 78.0;
const WORDS: f32 = 250.0;
const WORDS_GAP: f32 = 86.0;

/// Room for one voice: its notes, and below them its lyrics.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Storey {
    pub sheet: SheetLayout,
    /// The dark panel behind the notes.
    pub panel: Rect,
    pub lyrics: Rect,
}

/// One note sheet and the dark panel behind it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub sheet: SheetLayout,
    pub panel: Rect,
}

/// Columns and rows of the sheets of `singers` who sing the same voice. A whole
/// stage has the height for up to three below each other; one of two storeys has
/// more width than height.
fn grid(singers: usize, voices: usize) -> (usize, usize) {
    let singers = singers.max(1);
    let columns = match (voices, singers) {
        (1, 1..=3) | (_, 1) => 1,
        (1, _) | (_, 2 | 4) => 2,
        _ => 3,
    };
    (columns, singers.div_ceil(columns))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageLayout {
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    /// The note sheet, with two voices the one of the first.
    pub sheet: SheetLayout,
    pub players: usize,
    /// How many voices are sung: one with the whole stage, or two above each
    /// other. Cards, messages and the upper edge of the first panel have the
    /// same place in both cases.
    pub voices: usize,
    /// Singers per voice if everybody has an own sheet, else zeros.
    own: [usize; 2],
    large_lyrics: bool,
    cards_left: f32,
    card_width: f32,
    card_gap: f32,
}

impl StageLayout {
    /// The stage for one voice.
    pub fn new(players: usize, large_lyrics: bool, w: f32, h: f32) -> Self {
        Self::with_voices(players, 1, large_lyrics, w, h)
    }

    pub fn with_voices(players: usize, voices: usize, large_lyrics: bool, w: f32, h: f32) -> Self {
        let s = viewport_scale(w, h);
        let voices = voices.clamp(1, 2);
        let players = players.min(MAX_PLAYERS);
        let shown = players.max(1) as f32;
        let widest = if players <= 2 { 264.0 } else { 280.0 };
        let card_gap = match players {
            2 => DUEL_GAP,
            0..=4 => CARD_GAP,
            _ => CROWD_GAP,
        } * s;
        let gaps = (shown - 1.0) * card_gap;
        let card_width = ((w - 2.0 * MARGIN * s - gaps) / shown).min(widest * s);
        let left = MARGIN * s;
        let width = (w - 2.0 * left).max(0.0);
        let (top, bottom) = if voices == 1 {
            let lifted = if large_lyrics { LARGE_LYRICS } else { 0.0 };
            (SHEET_TOP, h - (SHEET_BOTTOM + lifted) * s)
        } else {
            let edge = SHEET_TOP - SHEET_PADDING;
            let storey = (h - (edge + STOREY_BOTTOM + STOREY_GAP) * s) / 2.0;
            let lyrics = LYRICS_GAP + STOREY_LYRICS[usize::from(large_lyrics)];
            let panel_bottom = edge * s + storey - lyrics * s;
            (edge + STOREY_PADDING, panel_bottom - STOREY_PADDING * s)
        };
        let top = (top * s).round();
        let bottom = bottom.max(top);
        Self {
            scale: s,
            width: w,
            height: h,
            sheet: SheetLayout {
                left,
                top,
                width,
                height: bottom - top,
                playhead_x: left + width * PLAYHEAD,
                scale: s,
            },
            players,
            voices,
            own: [0; 2],
            large_lyrics,
            cards_left: w - left - shown * card_width - gaps,
            card_width,
            card_gap,
        }
    }

    /// The same stage with one note sheet per singer; `singers` says how many
    /// sing each voice. Cards, messages and the time bar keep their place.
    pub fn with_own_sheets(mut self, singers: [usize; 2]) -> Self {
        if singers.iter().all(|&count| count < 2) {
            return self;
        }
        self.own = singers.map(|count| count.min(MAX_PLAYERS));
        if self.compact_lyrics() && self.voices == 1 {
            // Three rows take the height that the lyrics do not need.
            let s = self.scale;
            let lyrics = LYRICS_GAP + STOREY_LYRICS[usize::from(self.large_lyrics)];
            let edge = self.time_bar().y - (12.0 + lyrics + SHEET_PADDING) * s;
            self.sheet.height = (edge - self.sheet.top).max(0.0);
        }
        self
    }

    /// Whether every singer has an own note sheet.
    pub fn own_sheets(&self) -> bool {
        self.own != [0; 2]
    }

    /// The lyrics are as small as those of one of two voices.
    pub fn compact_lyrics(&self) -> bool {
        self.voices > 1 || (self.own_sheets() && grid(self.own[0], 1).1 > 2)
    }

    /// Notes of one singer, who has this place among those of the voice. With a
    /// shared sheet it is the same one for all.
    pub fn field(&self, storey: usize, place: usize) -> Field {
        let Storey { sheet, panel, .. } = self.storey(storey);
        let singers = self.own[storey.min(1)];
        if singers < 2 {
            return Field { sheet, panel };
        }
        let s = self.scale;
        let (columns, rows) = grid(singers, self.voices);
        let (margin, gap) = (FIELD_MARGIN * s, FIELD_GAP * s);
        let w = (panel.w - (columns - 1) as f32 * margin) / columns as f32;
        let h = ((panel.h - (rows - 1) as f32 * gap) / rows as f32).max(0.0);
        // Players 1 to 3 stand below each other, then 4 to 6 beside them; in a
        // low storey the rows are filled first.
        let place = place.min(singers - 1);
        let (column, row) = if self.voices == 1 {
            (place / rows, place % rows)
        } else {
            (place % columns, place / columns)
        };
        let x = panel.x + column as f32 * (w + margin);
        let panel = Rect::new(x, panel.y + row as f32 * (h + gap), w, h);
        let pad = match h / s {
            140.0.. => SHEET_PADDING,
            100.0.. => 8.0,
            _ => 6.0,
        } * s;
        Field {
            sheet: SheetLayout {
                left: x,
                top: panel.y + pad,
                width: w,
                height: (h - 2.0 * pad).max(0.0),
                playhead_x: x + w * PLAYHEAD,
                scale: s,
            },
            panel,
        }
    }

    /// Where the mark of the singer stands beside an own sheet.
    pub fn field_mark(&self, storey: usize, place: usize) -> (f32, f32) {
        let panel = self.field(storey, place).panel;
        (panel.x - 20.0 * self.scale, panel.centery())
    }

    /// Score card of a player.
    pub fn card(&self, player: usize) -> Rect {
        let s = self.scale;
        let x = self.cards_left + player as f32 * (self.card_width + self.card_gap);
        Rect::new(x, CARD_TOP * s, self.card_width, CARD_HEIGHT * s)
    }

    /// One slim row with name and score, for the view without decoration.
    pub fn slim_card(&self, player: usize) -> Rect {
        let card = self.card(player);
        Rect::new(card.x, card.y, card.w, 40.0 * self.scale)
    }

    /// Space between the cards of exactly two singers.
    pub fn duel(&self) -> Option<Rect> {
        let left = self.card(0);
        (self.players == 2).then(|| Rect::new(left.right(), left.y, self.card_gap, left.h))
    }

    /// The room of a voice: of the only one, or of the upper or lower of two.
    pub fn storey(&self, index: usize) -> Storey {
        let s = self.scale;
        if self.voices == 1 {
            return Storey {
                sheet: self.sheet,
                panel: self.sheet_panel(),
                lyrics: self.lyrics(),
            };
        }
        let lyrics = STOREY_LYRICS[usize::from(self.large_lyrics)] * s;
        let (first, pad) = (self.sheet, STOREY_PADDING * s);
        let panel_h = first.height + 2.0 * pad;
        let whole = panel_h + LYRICS_GAP * s + lyrics + STOREY_GAP * s;
        let down = index.min(1) as f32 * whole.round();
        let sheet = SheetLayout {
            top: first.top + down,
            ..first
        };
        let panel = Rect::new(sheet.left, sheet.top - pad, sheet.width, panel_h);
        let top = panel.bottom() + LYRICS_GAP * s;
        Storey {
            sheet,
            panel,
            lyrics: Rect::new(sheet.left, top, sheet.width, lyrics),
        }
    }

    /// Size of notes and voice markers: two storeys, or a sheet per singer,
    /// have less height for the same melody.
    pub fn note_scale(&self, storey: usize) -> f32 {
        if self.own[storey.min(1)] > 1 {
            // Between the two values below, by the height of the sheet.
            let height = self.field(storey, 0).sheet.height / self.scale;
            (0.42 + 0.0028 * height).min(1.0)
        } else if self.voices == 1 {
            1.0
        } else {
            STOREY_NOTES
        }
    }

    /// Beside a storey, in the margin: who sings it.
    pub fn margin(&self, storey: usize) -> Rect {
        let r = self.storey(storey);
        Rect::new(0.0, r.panel.y, r.panel.x, r.lyrics.bottom() - r.panel.y)
    }

    /// The view without notes: the block of one of two voices. A high window
    /// gives half of its height to each of them.
    pub fn words(&self, storey: usize) -> Rect {
        let s = self.scale;
        let top = WORDS_TOP * s;
        let half = (self.height - STOREY_BOTTOM * s - top) / 2.0;
        let down = half.max((WORDS + WORDS_GAP) * s);
        let y = top + storey.min(1) as f32 * down;
        Rect::new(MARGIN * s, y, self.sheet.width, WORDS * s)
    }

    /// Center and diameter of the number of a run-up in the view without notes:
    /// above the words, or between those of two voices.
    pub fn run_up(&self) -> ([f32; 2], f32) {
        const ALONE: f32 = 116.0;
        const SHARED: f32 = 90.0;
        const AIR: f32 = 7.0;
        let (s, x) = (self.scale, self.width / 2.0);
        if self.voices == 1 {
            return ([x, 150.0 * s], ALONE * s);
        }
        let (above, below) = (self.words(0).bottom(), self.words(1).y);
        let size = (SHARED * s).min(below - above - 2.0 * AIR * s);
        ([x, (above + below) / 2.0], size)
    }

    /// Line meters lie in the upper padding of the sheet, around the playhead.
    /// `place` counts the `singers` of this voice. On an own sheet there is only
    /// one.
    pub fn meter(&self, storey: usize, place: usize, singers: usize) -> Rect {
        const WIDTH: f32 = 84.0;
        const GAP: f32 = 10.0;
        let s = self.scale;
        if self.own[storey.min(1)] > 1 {
            let Field { sheet, panel } = self.field(storey, place);
            let pad = sheet.top - panel.y;
            let h = (pad / 2.0).min(6.0 * s);
            let x = sheet.playhead_x - WIDTH * s / 2.0;
            return Rect::new(x, panel.y + (pad - h) / 2.0, WIDTH * s, h);
        }
        let sheet = self.storey(storey).sheet;
        let shown = singers.max(1) as f32;
        let total = shown * WIDTH + (shown - 1.0) * GAP;
        let x = sheet.playhead_x + (place as f32 * (WIDTH + GAP) - total / 2.0) * s;
        let (up, h) = if self.voices == 1 {
            (11.0, 6.0)
        } else {
            (8.0, 5.0)
        };
        Rect::new(x, sheet.top - up * s, WIDTH * s, h * s)
    }

    /// The only place for messages: below the card of a player, or in front of
    /// the eyes of a single singer. Center and largest width.
    pub fn message(&self, player: usize) -> Rect {
        let s = self.scale;
        let (y, h) = (164.0 * s, 34.0 * s);
        if self.players <= 1 {
            Rect::new(self.sheet.playhead_x, y, 480.0 * s, h)
        } else {
            let card = self.card(player);
            Rect::new(card.x, y, card.w, h)
        }
    }

    /// The dark panel behind the notes.
    pub fn sheet_panel(&self) -> Rect {
        let pad = SHEET_PADDING * self.scale;
        let r = &self.sheet;
        Rect::new(r.left, r.top - pad, r.width, r.height + 2.0 * pad)
    }

    /// Remaining time of a long rest.
    pub fn countdown(&self) -> Rect {
        let s = self.scale;
        let w = self.width * 0.3;
        Rect::new((self.width - w) / 2.0, self.height - 120.0 * s, w, 6.0 * s)
    }

    /// Room for the lyrics between the sheet and the time bar.
    pub fn lyrics(&self) -> Rect {
        let s = self.scale;
        let panel = self.sheet_panel();
        let top = panel.bottom() + LYRICS_GAP * s;
        let bottom = self.time_bar().y - 12.0 * s;
        Rect::new(MARGIN * s, top, self.sheet.width, (bottom - top).max(0.0))
    }

    pub fn time_bar(&self) -> Rect {
        let s = self.scale;
        let y = self.height - TIME_BAR * s;
        // The times stand at both ends.
        let side = (MARGIN + 58.0) * s;
        Rect::new(side, y, self.width - 2.0 * side, 6.0 * s)
    }

    /// The part of the time bar that belongs to one voice.
    pub fn lane(&self, storey: usize) -> Rect {
        lane(self.time_bar(), self.voices, storey, self.scale)
    }

    /// Left edge of the score cards; the song title and Canti end before it.
    pub fn cards_left(&self) -> f32 {
        self.cards_left
    }
}

/// The part of a time bar that belongs to one voice. One voice has all of it, two
/// share its middle.
pub fn lane(bar: Rect, voices: usize, storey: usize, s: f32) -> Rect {
    const HEIGHT: f32 = 5.0;
    const GAP: f32 = 2.0;
    if voices == 1 {
        return bar;
    }
    let first = bar.centery() - (HEIGHT + GAP / 2.0) * s;
    let down = storey.min(1) as f32 * (HEIGHT + GAP) * s;
    Rect::new(bar.x, first + down, bar.w, HEIGHT * s)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 5] = [
        (1280.0, 720.0),
        (1920.0, 1080.0),
        (2560.0, 1440.0),
        (1728.0, 1117.0),
        (3440.0, 1440.0),
    ];

    #[test]
    fn the_authored_geometry_at_720p() {
        let layout = StageLayout::new(1, false, 1280.0, 720.0);
        let sheet = layout.sheet;
        assert_eq!((sheet.left, sheet.width), (40.0, 1200.0));
        assert_eq!((sheet.top, sheet.bottom()), (214.0, 485.0));
        assert_eq!(sheet.playhead_x, 352.0);
        assert_eq!(layout.card(0), Rect::new(976.0, 70.0, 264.0, 92.0));
        let large = StageLayout::new(1, true, 1280.0, 720.0).sheet;
        assert_eq!((large.top, large.bottom()), (214.0, 455.0));
    }

    #[test]
    fn nothing_overlaps_for_one_to_six_players_at_any_size() {
        for (w, h) in SIZES {
            for players in 1..=MAX_PLAYERS {
                for large in [false, true] {
                    let layout = StageLayout::new(players, large, w, h);
                    let panel = layout.sheet_panel();
                    let mut left = MARGIN * layout.scale;
                    for player in 0..players {
                        let card = layout.card(player);
                        assert!(card.x >= left - 0.01, "{players} players at {w}x{h}");
                        assert!(card.right() <= w - 39.9 * layout.scale);
                        assert!(card.y >= 58.0 * layout.scale, "below the buttons");
                        left = card.right() + 1.0;
                        let message = layout.message(player);
                        assert!(message.y >= card.bottom());
                        assert!(message.bottom() <= panel.y);
                        let meter = layout.meter(0, player, players);
                        assert!(meter.y >= panel.y && meter.bottom() < layout.sheet.top);
                        assert!(meter.x >= panel.x && meter.right() < panel.right());
                        if players > 1 {
                            assert_eq!(message.x + message.w / 2.0, card.x + card.w / 2.0);
                        }
                    }
                    let lyrics = layout.lyrics();
                    assert!(lyrics.y > panel.bottom());
                    assert!(lyrics.h >= 140.0 * layout.scale, "{w}x{h}: {}", lyrics.h);
                    assert!(lyrics.bottom() < layout.time_bar().y);
                }
            }
        }
    }

    #[test]
    fn two_voices_at_720p() {
        let layout = StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
        let [first, second] = [0, 1].map(|index| layout.storey(index));
        assert_eq!((first.panel.y, first.panel.bottom()), (200.0, 326.0));
        assert_eq!((first.lyrics.y, first.lyrics.bottom()), (332.0, 427.0));
        assert_eq!((second.panel.y, second.panel.bottom()), (437.0, 563.0));
        assert_eq!((second.lyrics.y, second.lyrics.bottom()), (569.0, 664.0));
        assert_eq!(layout.sheet, first.sheet);
        // Everything above the notes is where it is with one voice.
        let one = StageLayout::new(2, false, 1280.0, 720.0);
        assert_eq!(first.panel.y, one.sheet_panel().y);
        assert_eq!(layout.duel(), one.duel());
        for player in 0..2 {
            assert_eq!(layout.card(player), one.card(player));
            assert_eq!(layout.message(player), one.message(player));
        }
    }

    #[test]
    fn two_voices_never_overlap_at_any_size() {
        let small = [(640.0, 360.0), (3840.0, 2160.0), (1280.0, 1024.0)];
        for (w, h) in SIZES.into_iter().chain(small) {
            for large in [false, true] {
                let layout = StageLayout::with_voices(MAX_PLAYERS, 2, large, w, h);
                let s = layout.scale;
                let mut above = layout.message(0).bottom();
                for index in 0..2 {
                    let storey = layout.storey(index);
                    assert_eq!(storey.sheet.playhead_x, layout.sheet.playhead_x);
                    assert!(storey.panel.y >= above, "{w}x{h} {large}");
                    assert!(storey.sheet.height >= 90.0 * s, "{}", storey.sheet.height);
                    assert!(storey.lyrics.y >= storey.panel.bottom() + 5.9 * s);
                    above = storey.lyrics.bottom() + 9.0 * s;
                    for singers in 1..=MAX_PLAYERS {
                        for place in 0..singers {
                            let meter = layout.meter(index, place, singers);
                            assert!(meter.y >= storey.panel.y);
                            assert!(meter.bottom() < storey.sheet.top);
                            assert!(meter.x >= storey.panel.x);
                        }
                    }
                    assert!(layout.margin(index).right() <= storey.panel.x);
                }
                let [first, second] = [0, 1].map(|index| layout.lane(index));
                assert!(layout.storey(1).lyrics.bottom() < first.y);
                assert!(first.bottom() < second.y && second.bottom() < h);
                let [first, second] = [0, 1].map(|index| layout.words(index));
                assert!(first.y > 58.0 * s && first.bottom() <= second.y);
                assert!(second.bottom() < layout.lane(0).y);
                let ([x, y], size) = layout.run_up();
                assert_eq!(x, w / 2.0);
                assert!(size >= 71.9 * s, "readable from the sofa: {size}");
                assert!(y - size / 2.0 >= first.bottom() + 6.9 * s, "{w}x{h}");
                assert!(y + size / 2.0 <= second.y - 6.9 * s, "{w}x{h}");
            }
        }
    }

    /// Every split of the singers over one or two voices.
    fn splits() -> impl Iterator<Item = (usize, [usize; 2])> {
        let alone = (1..=MAX_PLAYERS).map(|all| (1, [all, 0]));
        let both =
            (2..=MAX_PLAYERS).flat_map(|all| (1..all).map(move |first| (2, [first, all - first])));
        alone.chain(both)
    }

    #[test]
    fn own_sheets_at_720p() {
        let stage = |voices, singers: [usize; 2]| {
            let players = singers.iter().sum();
            StageLayout::with_voices(players, voices, false, 1280.0, 720.0).with_own_sheets(singers)
        };
        let panels = |layout: StageLayout, storey, singers: usize| -> Vec<_> {
            let fields = (0..singers).map(|place| layout.field(storey, place).panel);
            fields.map(|r| (r.x, r.y, r.w, r.h)).collect()
        };
        // Up to three below each other, then two columns.
        let two = panels(stage(1, [2, 0]), 0, 2);
        assert_eq!(
            two,
            [(40.0, 200.0, 1200.0, 145.5), (40.0, 353.5, 1200.0, 145.5)]
        );
        let four = panels(stage(1, [4, 0]), 0, 4);
        assert_eq!(four[1], (40.0, 353.5, 580.0, 145.5));
        assert_eq!(four[2], (660.0, 200.0, 580.0, 145.5));
        let six = panels(stage(1, [6, 0]), 0, 6);
        assert_eq!(six[2], (40.0, 448.0, 580.0, 116.0));
        assert_eq!(six[3], (660.0, 200.0, 580.0, 116.0));
        // Two voices keep their storeys, and singers of one stand side by side.
        let duet = stage(2, [3, 3]);
        let low = panels(duet, 1, 3);
        assert_eq!(low[0].1, duet.storey(1).panel.y);
        assert!(low.iter().all(|r| r.1 == low[0].1 && r.3 == 126.0));
        assert!((low[2].0 + low[2].2 - 1240.0).abs() < 0.01);
    }

    #[test]
    fn a_shared_sheet_and_a_single_singer_have_the_same_stage_as_before() {
        for (w, h) in SIZES {
            let one = StageLayout::new(1, false, w, h);
            assert_eq!(one.with_own_sheets([1, 0]), one);
            let duet = StageLayout::with_voices(2, 2, true, w, h);
            assert_eq!(duet.with_own_sheets([1, 1]), duet);
            let field = duet.field(1, 0);
            assert_eq!((field.sheet, field.panel), {
                let storey = duet.storey(1);
                (storey.sheet, storey.panel)
            });
            assert!(!duet.own_sheets() && !one.compact_lyrics());
        }
    }

    #[test]
    fn own_sheets_never_overlap_at_any_size() {
        for (w, h) in SIZES {
            for (voices, singers) in splits() {
                for large in [false, true] {
                    let players = singers.iter().sum();
                    let layout = StageLayout::with_voices(players, voices, large, w, h)
                        .with_own_sheets(singers);
                    let s = layout.scale;
                    let what = format!("{singers:?} at {w}x{h}, large {large}");
                    let mut seen: Vec<Rect> = Vec::new();
                    for (storey, places) in singers.into_iter().enumerate().take(voices) {
                        let lyrics = layout.storey(storey).lyrics;
                        let needed = if voices == 1 && !layout.compact_lyrics() {
                            140.0
                        } else {
                            94.9
                        };
                        assert!(lyrics.h >= needed * s, "{what}: {}", lyrics.h);
                        for place in 0..places {
                            let Field { sheet, panel } = layout.field(storey, place);
                            assert!(panel.y >= layout.message(0).bottom(), "{what}");
                            assert!(panel.bottom() <= lyrics.y - 5.9 * s, "{what}");
                            assert!(panel.right() <= w - 39.9 * s, "{what}");
                            assert!(sheet.height >= 38.0 * s, "{what}: {}", sheet.height);
                            assert!(sheet.top > panel.y && sheet.bottom() < panel.bottom());
                            let scale = layout.note_scale(storey);
                            assert!((0.5..=1.0).contains(&scale), "{what}: {scale}");
                            let meter = layout.meter(storey, place, singers[storey]);
                            if singers[storey] > 1 {
                                assert!(meter.y > panel.y && meter.bottom() < sheet.top, "{what}");
                                assert!(meter.x >= panel.x && meter.h >= 2.9 * s, "{what}");
                            }
                            // The mark has room beside its own sheet.
                            let (x, y) = layout.field_mark(storey, place);
                            let mark = Rect::new(x - 14.0 * s, y - 14.0 * s, 28.0 * s, 28.0 * s);
                            assert!(mark.x >= 0.0 && mark.right() < panel.x, "{what}");
                            for other in &seen {
                                let apart = |a: &Rect| {
                                    a.right() <= other.x + 0.01
                                        || a.x >= other.right() - 0.01
                                        || a.bottom() <= other.y + 0.01
                                        || a.y >= other.bottom() - 0.01
                                };
                                assert!(apart(&panel) && apart(&mark), "{what}");
                            }
                            seen.push(panel);
                        }
                    }
                }
            }
        }
    }
}
