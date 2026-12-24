//! Geometry of the singing screen in one place, authored at 1280x720. Drawing,
//! mouse targets and Canti's place all read it, so nothing can drift apart.

use crate::sheet::{viewport_scale, SheetLayout};
use rsing_render::Rect;

pub const MAX_CARDS: usize = 4;
/// Padding of the dark panel around the note sheet.
pub const SHEET_PADDING: f32 = 14.0;

/// Share of the sheet width at which notes are sung.
const PLAYHEAD: f32 = 0.26;
const MARGIN: f32 = 40.0;
const CARD_GAP: f32 = 18.0;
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StageLayout {
    pub scale: f32,
    pub width: f32,
    pub height: f32,
    pub sheet: SheetLayout,
    pub players: usize,
    cards_left: f32,
    card_width: f32,
    card_gap: f32,
}

impl StageLayout {
    pub fn new(players: usize, large_lyrics: bool, w: f32, h: f32) -> Self {
        let s = viewport_scale(w, h);
        let players = players.min(MAX_CARDS);
        let shown = players.max(1) as f32;
        let widest = if players <= 2 { 264.0 } else { 280.0 };
        let card_gap = if players == 2 { DUEL_GAP } else { CARD_GAP } * s;
        let gaps = (shown - 1.0) * card_gap;
        let card_width = ((w - 2.0 * MARGIN * s - gaps) / shown).min(widest * s);
        let left = MARGIN * s;
        let width = (w - 2.0 * left).max(0.0);
        let top = (SHEET_TOP * s).round();
        let lifted = if large_lyrics { LARGE_LYRICS } else { 0.0 };
        let bottom = (h - (SHEET_BOTTOM + lifted) * s).max(top);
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
            cards_left: w - left - shown * card_width - gaps,
            card_width,
            card_gap,
        }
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

    /// Line meters lie in the upper padding of the sheet, around the playhead.
    pub fn meter(&self, player: usize) -> Rect {
        const WIDTH: f32 = 84.0;
        const GAP: f32 = 10.0;
        let s = self.scale;
        let shown = self.players.max(1) as f32;
        let total = shown * WIDTH + (shown - 1.0) * GAP;
        let x = self.sheet.playhead_x + (player as f32 * (WIDTH + GAP) - total / 2.0) * s;
        Rect::new(x, self.sheet.top - 11.0 * s, WIDTH * s, 6.0 * s)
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
        let top = panel.bottom() + 6.0 * s;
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

    /// Left edge of the score cards; the song title and Canti end before it.
    pub fn cards_left(&self) -> f32 {
        self.cards_left
    }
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
    fn nothing_overlaps_for_one_to_four_players_at_any_size() {
        for (w, h) in SIZES {
            for players in 1..=4 {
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
                        let meter = layout.meter(player);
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
}
