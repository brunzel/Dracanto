//! Karaoke: the songs that follow each other, and the title that stands on the
//! screen before each of them. `singing/karaoke.rs` draws the song itself.

use crate::count_in::{fit, handover};
use crate::i18n::{message, tr};
use crate::motion;
use crate::pad::caption;
use crate::pointer::{Action, Command, HitRegion};
use crate::singing::HudButton;
use crate::starlight::centered;
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, ACCENT2, ON_SCRIM, PANEL,
    PANEL_BORDER, SCRIM, TEXT_DIM,
};

/// How long the title stands there before the song starts.
pub const TITLE_MS: f64 = 5_000.0;

/// The songs as the list showed them when one was chosen. They are places in the
/// library, so that has to stay as it is while there is a queue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Queue {
    songs: Vec<usize>,
    at: usize,
    playlist: bool,
    /// Somebody wanted the next song, so one that cannot be played is no reason to stop.
    moving: bool,
}

impl Queue {
    /// Begin with the song `at` this place. The songs of a `playlist` belong together
    /// and follow each other by themselves.
    pub fn new(songs: &[usize], at: usize, playlist: bool) -> Self {
        Self {
            songs: songs.to_vec(),
            at,
            playlist,
            moving: false,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.songs.is_empty()
    }

    pub fn current(&self) -> Option<usize> {
        self.songs.get(self.at).copied()
    }

    pub fn next(&self) -> Option<usize> {
        self.songs.get(self.at + 1).copied()
    }

    /// Go on to the next song, if this was not the last one.
    pub fn advance(&mut self) -> Option<usize> {
        let next = self.next()?;
        self.at += 1;
        self.moving = true;
        Some(next)
    }

    /// The song plays now. The next one has to be wanted again.
    pub fn arrive(&mut self) {
        self.moving = false;
    }

    /// Whether another song follows without the song selection between them.
    pub fn plays_on(&self) -> bool {
        self.playlist
    }

    /// The same for a song that cannot be played.
    pub fn skips(&self) -> bool {
        self.playlist || self.moving
    }

    /// Place of the song in the playlist and number of its songs.
    pub fn place(&self) -> Option<(usize, usize)> {
        self.playlist.then(|| (self.at + 1, self.songs.len()))
    }
}

/// "Song 3 of 12"
pub fn place_label((song, total): (usize, usize)) -> String {
    let numbers = [("n", song.to_string()), ("total", total.to_string())];
    message("Song {n} of {total}", &numbers)
}

/// What is sung next.
#[derive(Clone, Copy, Debug, Default)]
pub struct TitleCard<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    /// Its place in the playlist.
    pub place: Option<(usize, usize)>,
    /// Another song follows in the list.
    pub more: bool,
    pub has_cover: bool,
    pub remaining_ms: f64,
    /// The start waits, because the song is not loaded yet.
    pub waits: bool,
    /// Somebody holds the title.
    pub held: bool,
    /// Time since the title appeared.
    pub age_ms: f64,
}

const COVER: f32 = 264.0;
/// From the top of the cover to the lower edge of the line that runs out.
const HEIGHT: f32 = 452.0;
const TITLE: f32 = 56.0;
const ARTIST: f32 = 30.0;
/// Soft edge of the shade behind the words.
const EDGE: f32 = 70.0;

impl TitleCard<'_> {
    fn alpha(&self) -> f32 {
        motion::ease(self.age_ms / 260.0) * (1.0 - handover(self.remaining_ms))
    }

    fn top(&self, w: f32, h: f32) -> f32 {
        (h - (HEIGHT + 44.0) * crate::viewport_scale(w, h)) / 2.0
    }

    fn cover_place(&self, w: f32, h: f32) -> Rect {
        let side = COVER * crate::viewport_scale(w, h);
        Rect::new((w - side) / 2.0, self.top(w, h), side, side)
    }

    /// Where the picture of the cover lies, and how visible it is.
    pub fn cover(&self, w: f32, h: f32) -> Option<(Rect, f32)> {
        self.has_cover
            .then(|| (self.cover_place(w, h), self.alpha()))
    }

    /// The buttons below the title.
    fn buttons(&self, text: &mut TextRenderer, w: f32, h: f32) -> Vec<HudButton> {
        let hold = if self.held { "Continue" } else { "Hold" };
        let mut captions = vec![
            (caption("Enter", tr("Sing now")), Command::Confirm),
            (caption("Space", tr(hold)), Command::Pause),
            (caption("Esc", tr("Song selection")), Command::Back),
        ];
        if self.more {
            captions.insert(2, (caption("N", tr("Next song")), Command::NextSong));
        }
        let s = crate::viewport_scale(w, h);
        let font = FontSpec::body(18.0 * s);
        let widths: Vec<_> = captions
            .iter()
            .map(|(caption, _)| text.measure(caption, font, None).0 + 32.0 * s)
            .collect();
        let gap = 12.0 * s;
        let row = widths.iter().sum::<f32>() + gap * (widths.len() - 1) as f32;
        let mut x = (w - row) / 2.0;
        captions
            .into_iter()
            .zip(widths)
            .map(|((caption, command), width)| {
                let rect = Rect::new(x, h - 78.0 * s, width, 38.0 * s);
                x += width + gap;
                (rect, caption, command)
            })
            .collect()
    }

    /// Draw everything but the picture of the cover, and return the controls.
    pub fn draw(
        &self,
        text: &mut TextRenderer,
        gpu: &Gpu,
        list: &mut DrawList,
        w: f32,
        h: f32,
    ) -> Vec<HitRegion> {
        let s = crate::viewport_scale(w, h);
        let (start, cover, cx) = (list.items.len(), self.cover_place(w, h), w / 2.0);
        shade(list, cover.y, HEIGHT * s, EDGE * s, 0.62, w);
        if !self.has_cover {
            let radius = 16.0 * s;
            let (x, y, side) = (cover.x, cover.y, cover.w);
            list.rrect(x, y, side, side, radius, SCRIM.with_alpha(0.55));
            list.rrect_stroke(x, y, side, side, radius, s, ON_SCRIM.with_alpha(0.18));
            let icon = side * 0.42;
            let place = Rect::new(cx - icon / 2.0, cover.centery() - icon / 2.0, icon, icon);
            draw_icon(list, "music_note", place, ACCENT);
        }
        let room = w - 160.0 * s;
        let title = fit(text, self.title, FontSpec::heading(TITLE * s), room);
        let artist = fit(text, self.artist, FontSpec::body(ARTIST * s), room);
        let mut y = cover.bottom() + 20.0 * s;
        // A long title gets smaller and stays in the middle of its line.
        let line = y + (TITLE * s - title.font.size) * 0.6;
        centered(
            text,
            gpu,
            list,
            &title.content,
            cx,
            line,
            title.font,
            ON_SCRIM,
        );
        y += 72.0 * s;
        let color = ON_SCRIM.with_alpha(0.85);
        centered(text, gpu, list, &artist.content, cx, y, artist.font, color);
        y += 50.0 * s;
        let note = match self.place {
            _ if self.waits => tr("Loading…").to_string(),
            Some(place) => place_label(place),
            None => String::new(),
        };
        let color = ON_SCRIM.with_alpha(0.7);
        centered(
            text,
            gpu,
            list,
            &note,
            cx,
            y,
            FontSpec::body(21.0 * s),
            color,
        );
        // The time that is left shrinks towards the middle, as in a long rest.
        let bar = Rect::new(
            cx - 120.0 * s,
            cover.y + (HEIGHT - 6.0) * s,
            240.0 * s,
            6.0 * s,
        );
        list.rrect(
            bar.x,
            bar.y,
            bar.w,
            bar.h,
            bar.h / 2.0,
            ON_SCRIM.with_alpha(0.2),
        );
        let left = (self.remaining_ms / TITLE_MS).clamp(0.0, 1.0) as f32 * bar.w;
        let x = cx - left / 2.0;
        list.gradient(x, bar.y, left, bar.h, bar.h / 2.0, ACCENT, ACCENT2, true);

        let mut controls = Vec::new();
        for (rect, caption, command) in self.buttons(text, w, h) {
            let radius = 12.0 * s;
            list.rrect(rect.x, rect.y, rect.w, rect.h, radius, PANEL);
            list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, s, PANEL_BORDER);
            let (font, y) = (FontSpec::body(18.0 * s), rect.y + 7.0 * s);
            centered(text, gpu, list, &caption, rect.centerx(), y, font, TEXT_DIM);
            controls.push(HitRegion::new(rect, Action::Command(command)).rounded(radius));
        }
        list.present_since(start, [0.0, 0.0], self.alpha());
        controls
    }
}

/// A calm shade over the whole width with soft edges above and below. What is behind
/// it stays visible.
pub(crate) fn shade(list: &mut DrawList, y: f32, height: f32, edge: f32, alpha: f32, w: f32) {
    if alpha <= 0.0 {
        return;
    }
    // Three parts that meet on whole pixels. A rectangle has soft edges, and they
    // would show as thin lines.
    let [top, y, bottom, end] = [y - edge, y, y + height, y + height + edge].map(f32::round);
    let (dark, clear) = (SCRIM.with_alpha(alpha), SCRIM.with_alpha(0.0));
    list.vfade(0.0, top, w, y - top, clear, alpha);
    list.vfade(0.0, y, w, bottom - y, dark, alpha);
    list.vfade(0.0, bottom, w, end - bottom, dark, 0.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_playlist_goes_on_by_itself_and_any_list_when_somebody_wants_it() {
        let mut playlist = Queue::new(&[4, 7, 2], 1, true);
        assert_eq!((playlist.current(), playlist.next()), (Some(7), Some(2)));
        assert_eq!(playlist.place(), Some((2, 3)));
        assert!(playlist.plays_on() && playlist.skips());
        assert_eq!(playlist.advance(), Some(2));
        // After the last one nothing starts over.
        assert_eq!(playlist.advance(), None);
        assert_eq!(playlist.current(), Some(2));

        let mut folder = Queue::new(&[4, 7, 2], 0, false);
        assert_eq!(folder.place(), None);
        assert!(!folder.plays_on() && !folder.skips());
        assert_eq!(folder.advance(), Some(7));
        assert!(folder.skips() && !folder.plays_on());
        folder.arrive();
        assert!(!folder.skips());
    }

    #[test]
    fn without_songs_there_is_no_queue() {
        let mut none = Queue::default();
        assert!(none.is_empty());
        assert_eq!((none.current(), none.advance()), (None, None));
    }

    #[test]
    fn the_buttons_stand_below_the_title_in_every_language() {
        let mut text = TextRenderer::new();
        for (w, h) in [(1280.0, 720.0), (2560.0, 1440.0), (1728.0, 1117.0)] {
            for language in rsing_library::Language::ALL {
                crate::i18n::set_language(language);
                for held in [false, true] {
                    let card = TitleCard {
                        more: true,
                        held,
                        ..Default::default()
                    };
                    let buttons = card.buttons(&mut text, w, h);
                    let shade = card.top(w, h) + (HEIGHT + 20.0) * crate::viewport_scale(w, h);
                    assert_eq!(buttons.len(), 4);
                    for (rect, caption, _) in &buttons {
                        assert!(rect.x >= 20.0 && rect.right() <= w - 20.0, "{caption}");
                        assert!(rect.y > shade && rect.bottom() < h, "{caption}");
                    }
                }
            }
        }
        crate::i18n::set_language(rsing_library::Language::English);
    }
}
