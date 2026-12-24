//! The count-in as a title scene: what is sung, by whom, and when it starts.
//! The caller draws the note sheet and the first line below it, as they will
//! stand at the start.

use crate::i18n::tr;
use crate::mic_test::mic_notice;
use crate::motion;
use crate::pointer::{Action, Command, HitRegion};
use crate::run_up::{draw_dial, Dial};
use crate::stage_layout::StageLayout;
use crate::starlight::{label, panel, score_label};
use rsing_platform::mic::MicState;
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, DANGER, GOLD, ON_SCRIM, PANEL,
    PANEL_BORDER, PLAYER_COLORS, SCRIM, TEXT, TEXT_DIM,
};

/// The last moments: the title moves to where it stands during the song, and
/// everything that is not needed for singing disappears. A start that has to
/// wait for the song waits here.
pub const HANDOVER_MS: f64 = 300.0;

const COVER: f32 = 160.0;
const TITLE: f32 = 40.0;
const ARTIST: f32 = 24.0;
const CHIP_HEIGHT: f32 = 54.0;
const CHIP_GAP: f32 = 8.0;
const DIAL: f32 = 168.0;
/// Title and artist on the singing screen: position and size.
const SUNG_TITLE: [f32; 3] = [40.0, 20.0, 23.0];
const SUNG_ARTIST: [f32; 3] = [40.0, 48.0, 18.0];

/// One microphone and who sings into it.
#[derive(Clone, Copy, Debug, Default)]
pub struct Singer<'a> {
    pub name: &'a str,
    /// 0 at the noise gate, 1 for a loud voice.
    pub level: f32,
    pub mic: MicState,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CountIn<'a> {
    pub title: &'a str,
    pub artist: &'a str,
    /// Year of the song, or its place in a Medley.
    pub note: &'a str,
    /// Best score so far and who sang it.
    pub record: Option<(i64, &'a str)>,
    pub singers: &'a [Singer<'a>],
    pub large_lyrics: bool,
    pub has_cover: bool,
    pub remaining_ms: f64,
    /// How long the start has been waiting for the song, if it does.
    pub waiting_ms: Option<f64>,
    /// What is still loading when nothing is counted.
    pub status: Option<&'a str>,
    /// Time since the scene appeared.
    pub age_ms: f64,
    /// Age and strength of the wave that follows a new number.
    pub wave: Option<(f64, f32)>,
}

/// How far the scene has given way to the song, 0 to 1.
pub(crate) fn handover(remaining_ms: f64) -> f32 {
    (1.0 - remaining_ms / HANDOVER_MS).clamp(0.0, 1.0) as f32
}

/// Opacity of scores, buttons and time bar that long before the start. They
/// come when title card and singers have gone.
pub fn display_alpha(before_start_ms: f64) -> f32 {
    (2.0 * handover(before_start_ms) - 1.0).max(0.0)
}

/// Opacity of what gives way to them.
fn leaving_alpha(remaining_ms: f64) -> f32 {
    (1.0 - 2.0 * handover(remaining_ms)).max(0.0)
}

struct Layout {
    scale: f32,
    card: Rect,
    /// Right edge that the card never passes.
    card_end: f32,
    chips_left: f32,
    singers: usize,
    columns: usize,
}

impl Layout {
    fn new(singers: usize, w: f32, h: f32) -> Self {
        let sheet = StageLayout::new(singers, false, w, h).sheet;
        let s = sheet.scale;
        let bottom = sheet.top - 30.0 * s;
        let singers = singers.min(4);
        let columns = singers.div_ceil(2);
        // The gap after the last column is the margin of the screen.
        let chips = columns as f32 * (Self::chip_width(columns) + CHIP_GAP);
        let chips_left = w - (40.0 - CHIP_GAP + chips) * s;
        Self {
            scale: s,
            card: Rect::new(40.0 * s, bottom - COVER * s, COVER * s, COVER * s),
            card_end: if columns == 0 {
                w * 0.7
            } else {
                chips_left - 140.0 * s
            },
            chips_left,
            singers,
            columns,
        }
    }

    fn chip_width(columns: usize) -> f32 {
        if columns < 2 {
            264.0
        } else {
            224.0
        }
    }

    fn chip(&self, singer: usize) -> Rect {
        let s = self.scale;
        let (column, row) = (singer % self.columns, singer / self.columns);
        let width = Self::chip_width(self.columns) * s;
        // A single singer stands beside Canti, not above him.
        let rows = self.singers.div_ceil(self.columns) as f32;
        let top = self.card.bottom() - (rows * (CHIP_HEIGHT + CHIP_GAP) - CHIP_GAP) * s;
        Rect::new(
            self.chips_left + column as f32 * (width + CHIP_GAP * s),
            top + row as f32 * (CHIP_HEIGHT + CHIP_GAP) * s,
            width,
            CHIP_HEIGHT * s,
        )
    }
}

/// Where Canti stands while he counts: his feet on the note sheet, between the
/// title and the singers.
pub fn canti(singers: usize, w: f32, h: f32) -> (f32, f32) {
    let layout = Layout::new(singers.max(1), w, h);
    let s = layout.scale;
    (
        layout.chips_left - 74.0 * s,
        layout.card.bottom() + 16.0 * s,
    )
}

/// Where the cover lies and how visible it is.
pub fn cover(singers: usize, remaining_ms: f64, age_ms: f64, w: f32, h: f32) -> (Rect, f32) {
    let layout = Layout::new(singers, w, h);
    let amplitude = motion::policy().amplitude();
    let entry = motion::ease(age_ms / 220.0);
    let gone = handover(remaining_ms);
    let r = layout.card;
    let shrink = 1.0 - 0.5 * motion::ease(f64::from(gone)) * amplitude.min(1.0);
    (
        Rect::new(
            r.x - 18.0 * layout.scale * (1.0 - entry) * amplitude,
            r.y,
            r.w * shrink,
            r.h * shrink,
        ),
        entry * leaving_alpha(remaining_ms),
    )
}

/// Draw the scene over the note sheet, and return its only control.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    scene: &CountIn<'_>,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) -> HitRegion {
    let layout = Layout::new(scene.singers.len(), w, h);
    let amplitude = motion::policy().amplitude();
    let leaving = handover(scene.remaining_ms);
    let entry = |group: usize| motion::ease((scene.age_ms - group as f64 * 45.0) / 220.0);
    let slide = |amount: f32| 18.0 * layout.scale * (1.0 - amount) * amplitude;

    let start = list.items.len();
    draw_card(scene, &layout, leaving, text, gpu, list);
    list.present_since(start, [-slide(entry(0)), 0.0], entry(0));
    for (i, singer) in scene.singers.iter().take(4).enumerate() {
        let start = list.items.len();
        draw_chip(singer, i, layout.chip(i), layout.scale, text, gpu, list);
        let shown = entry(i + 1);
        let alpha = shown * leaving_alpha(scene.remaining_ms);
        list.present_since(start, [slide(shown), 0.0], alpha);
    }
    draw_count(scene, text, gpu, list, w, h);

    // The same button in the same place as during the song.
    let controls = crate::gameplay::hud_controls(text, "medium", false, w, h);
    let (rect, caption, _) = controls
        .into_iter()
        .find(|(_, _, command)| *command == Command::Back)
        .expect("a song can be left");
    let s = crate::viewport_scale(w, h);
    list.rrect(rect.x, rect.y, rect.w, rect.h, 12.0 * s, PANEL);
    list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, 12.0 * s, s, PANEL_BORDER);
    label(
        text,
        gpu,
        list,
        &caption,
        rect.x + 12.0 * s,
        rect.y + 4.0 * s,
        FontSpec::body(17.0 * s),
        TEXT_DIM,
        rect.w - 24.0 * s,
    );
    HitRegion::new(rect, Action::Command(Command::Back)).rounded(12.0 * s)
}

/// Cover, title, artist and what else is known about the song.
fn draw_card(
    scene: &CountIn<'_>,
    layout: &Layout,
    leaving: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let s = layout.scale;
    let card = layout.card;
    let left = if scene.has_cover {
        card.right() + 24.0 * s
    } else {
        card.x + 24.0 * s
    };
    let room = layout.card_end - left - 26.0 * s;
    let title = fit(text, scene.title, FontSpec::heading(TITLE * s), room);
    let artist = fit(text, scene.artist, FontSpec::body(ARTIST * s), room);
    let note_font = FontSpec::body(18.0 * s);
    let record = scene.record.map(|(score, name)| {
        let score = score_label(score);
        if name.is_empty() {
            score
        } else {
            format!("{score} · {name}")
        }
    });
    let note_w = text.measure(scene.note, note_font, None).0;
    let gap = if scene.note.is_empty() { 0.0 } else { 18.0 * s };
    let icon = 26.0 * s;
    let record = record.map(|r| fit(text, &r, note_font, room - note_w - gap - icon));
    let note_line = note_w + record.as_ref().map_or(0.0, |r| gap + icon + r.width);
    let has_note = !scene.note.is_empty() || record.is_some();

    let gone = leaving_alpha(scene.remaining_ms);
    let width = left - card.x + title.width.max(artist.width).max(note_line) + 26.0 * s;
    list.rrect(
        card.x,
        card.y,
        width,
        card.h,
        16.0 * s,
        SCRIM.with_alpha(0.72 * gone),
    );
    // Without a third line the other two stand in the middle.
    let top = card.y + if has_note { 16.0 } else { 34.0 } * s;
    let places = [
        (&title, [left, top], 1.0, SUNG_TITLE),
        (&artist, [left, top + 58.0 * s], 0.8, SUNG_ARTIST),
    ];
    let progress = motion::ease(f64::from(leaving));
    let amplitude = motion::policy().amplitude().min(1.0);
    for (line, at, alpha, sung) in places {
        let first = list.items.len();
        let color = ON_SCRIM.with_alpha(alpha);
        text.draw(
            &gpu.device,
            &gpu.queue,
            list,
            at[0],
            at[1],
            &line.content,
            line.font,
            color,
            None,
        );
        let moved = progress * amplitude;
        let target = sung[2] * s / line.font.size;
        list.scale_since(first, at, 1.0 + (target - 1.0) * moved);
        let offset = [sung[0] * s - at[0], sung[1] * s - at[1]].map(|v| v * moved);
        // The display of the song has the same title at that place. This one
        // is almost gone when that one appears, or both would be seen double.
        let shown = display_alpha(scene.remaining_ms);
        let alpha = 1.0
            - if amplitude == 0.0 {
                leaving
            } else {
                (2.0 * shown).min(1.0)
            };
        list.present_since(first, offset, alpha);
    }
    if !has_note {
        return;
    }
    let y = top + 100.0 * s;
    let color = ON_SCRIM.with_alpha(0.8 * gone);
    label(text, gpu, list, scene.note, left, y, note_font, color, room);
    if let Some(record) = record {
        let x = left + note_w + gap;
        let side = 18.0 * s;
        let rect = Rect::new(x, y + 3.0 * s, side, side);
        draw_icon(list, "trophy", rect, GOLD.with_alpha(gone));
        let content = &record.content;
        let color = GOLD.with_alpha(gone);
        let (x, width) = (x + icon, record.width + 1.0);
        label(text, gpu, list, content, x, y, record.font, color, width);
    }
}

/// A line that fits into its room, and how wide it is.
pub(crate) struct Fitted {
    pub content: String,
    pub font: FontSpec,
    pub width: f32,
}

pub(crate) fn fit(text: &mut TextRenderer, content: &str, mut font: FontSpec, room: f32) -> Fitted {
    let floor = font.size * 0.6;
    let mut content = content.to_string();
    let mut width = text.measure(&content, font, None).0;
    while width > room && font.size > floor {
        font.size = (font.size - 1.0).max(floor);
        width = text.measure(&content, font, None).0;
    }
    while width > room && content.chars().count() > 1 {
        if content.ends_with('…') {
            content.pop();
        }
        content.pop();
        content.push('…');
        width = text.measure(&content, font, None).0;
    }
    Fitted {
        content,
        font,
        width,
    }
}

/// A singer; the rim lights up while the microphone hears a voice.
fn draw_chip(
    singer: &Singer<'_>,
    index: usize,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let color = PLAYER_COLORS[index];
    panel(list, r, s, color);
    let notice = mic_notice(singer.mic);
    let level = match notice {
        Some(_) => 0.0,
        None => singer.level.clamp(0.0, 1.0),
    };
    if level > 0.0 {
        // Even a quiet voice is clearly seen.
        let light = 0.45 + 0.55 * level;
        list.glow_rrect(r.x, r.y, r.w, r.h, 20.0 * s, color, light * 0.6);
        let rim = color.with_alpha(light);
        list.rrect_stroke(r.x, r.y, r.w, r.h, 20.0 * s, 2.5 * s, rim);
    }
    let icon = Rect::new(r.x + 18.0 * s, r.y + 17.0 * s, 20.0 * s, 20.0 * s);
    let tint = if notice.is_some() { DANGER } else { color };
    draw_icon(list, "mic", icon, tint);
    // The mark that stands on the score card in a moment.
    let center = (r.right() - 24.0 * s, r.y + r.h / 2.0);
    crate::shapes::player_mark(list, index, center, 12.0 * s, color);
    let (x, room) = (r.x + 50.0 * s, r.w - 88.0 * s);
    let name_y = r.y + if notice.is_some() { 6.0 } else { 14.0 } * s;
    let font = FontSpec::body(20.0 * s);
    label(text, gpu, list, singer.name, x, name_y, font, TEXT, room);
    if let Some(notice) = notice {
        let font = FontSpec::body(14.0 * s);
        let y = r.y + 30.0 * s;
        label(text, gpu, list, tr(notice), x, y, font, DANGER, room);
    }
}

/// The number at the playhead, where singing will begin.
fn draw_count(
    scene: &CountIn<'_>,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let sheet = StageLayout::new(scene.singers.len(), scene.large_lyrics, w, h).sheet;
    let s = sheet.scale;
    let center = [sheet.playhead_x, sheet.top + sheet.height / 2.0];
    let d = DIAL * s;
    let start = list.items.len();
    if let Some(status) = scene.status {
        // Nothing is known about the song yet, so there is no sheet.
        let font = FontSpec::body(22.0 * s);
        let (tw, th) = text.measure(status, font, None);
        let (x, y) = (center[0] - d / 2.0, center[1] - d / 2.0);
        let (width, text_x) = (d + tw + 56.0 * s, x + d + 20.0 * s);
        list.rrect(x, y, width, d, d / 2.0, SCRIM.with_alpha(0.72));
        let text_y = center[1] - th / 2.0;
        label(
            text,
            gpu,
            list,
            status,
            text_x,
            text_y,
            font,
            ON_SCRIM,
            tw + 1.0,
        );
    }
    if let Some((age, strength)) = scene.wave.filter(|_| !motion::policy().reduced()) {
        let t = (age / 420.0) as f32;
        let wide = d + 90.0 * t * s;
        list.circle_stroke(
            center[0] - wide / 2.0,
            center[1] - wide / 2.0,
            wide,
            3.0 * s,
            ON_SCRIM.with_alpha((1.0 - t) * 0.5 * strength),
        );
    }
    let counted = scene.status.is_none();
    let dial = Dial {
        center,
        size: d,
        font: 104.0 * s,
        remaining_ms: scene.remaining_ms.max(1.0),
        counted,
        // The ring goes on turning when the last second takes longer.
        waiting_ms: scene.waiting_ms,
    };
    draw_dial(&dial, text, gpu, list);
    let left = if counted {
        1.0 - handover(scene.remaining_ms)
    } else {
        1.0
    };
    list.present_since(start, [0.0; 2], left * motion::ease(scene.age_ms / 160.0));
}

/// A Medley goes from song to song without a count-in. The title of the new
/// one stands for a moment in the part of the sheet that no note has reached
/// yet. Returns the place of the cover and how visible it is.
#[allow(clippy::too_many_arguments)]
pub fn draw_next_title(
    title: &str,
    artist: &str,
    has_cover: bool,
    age_ms: f64,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) -> Option<(Rect, f32)> {
    const SHOWN_MS: f64 = 1_800.0;
    const COVER: f32 = 84.0;
    if !(0.0..SHOWN_MS).contains(&age_ms) {
        return None;
    }
    let sheet = StageLayout::new(1, false, w, h).sheet;
    let s = sheet.scale;
    let area = Rect::new(
        sheet.left + 14.0 * s,
        sheet.top,
        sheet.playhead_x - sheet.left - 28.0 * s,
        sheet.height,
    );
    let entry = motion::ease(age_ms / 220.0);
    let alpha = entry * (((SHOWN_MS - age_ms) / HANDOVER_MS) as f32).min(1.0);
    let start = list.items.len();
    list.rrect(
        area.x,
        area.y,
        area.w,
        area.h,
        14.0 * s,
        SCRIM.with_alpha(0.72),
    );
    let room = area.w - 28.0 * s;
    let title = fit(text, title, FontSpec::heading(26.0 * s), room);
    let artist = fit(text, artist, FontSpec::body(18.0 * s), room);
    let cover_h = if has_cover { (COVER + 10.0) * s } else { 0.0 };
    let y = area.y + (area.h - cover_h - 60.0 * s) / 2.0;
    let center = area.x + area.w / 2.0;
    let lines = [
        (title, y + cover_h, ON_SCRIM),
        (artist, y + cover_h + 34.0 * s, ON_SCRIM.with_alpha(0.8)),
    ];
    for (line, y, color) in lines {
        text.draw(
            &gpu.device,
            &gpu.queue,
            list,
            (center - line.width / 2.0).round(),
            y,
            &line.content,
            line.font,
            color,
            None,
        );
    }
    let offset = -18.0 * s * (1.0 - entry) * motion::policy().amplitude();
    list.present_since(start, [offset, 0.0], alpha);
    let side = COVER * s;
    let cover = Rect::new(center - side / 2.0 + offset, y, side, side);
    Some((cover, if has_cover { alpha } else { 0.0 }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_canti_and_singers_have_their_own_room() {
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (1728.0, 1117.0),
        ] {
            let sheet = StageLayout::new(1, false, w, h).sheet;
            for singers in 1..=4 {
                let layout = Layout::new(singers, w, h);
                let s = layout.scale;
                let (x, floor) = canti(singers, w, h);
                assert!(layout.card_end - layout.card.x > 480.0 * s, "{singers}");
                assert!(x - 60.0 * s >= layout.card_end);
                assert!(x + 60.0 * s <= layout.chip(0).x);
                assert!(floor < sheet.top - 13.0 * s);
                for i in 0..singers {
                    let chip = layout.chip(i);
                    assert!(chip.right() <= w - 39.9 * s);
                    // Below the button, above the sheet.
                    assert!(chip.y >= 60.0 * s && chip.bottom() < sheet.top - 14.0 * s);
                    for other in 0..i {
                        let o = layout.chip(other);
                        assert!(chip.x >= o.right() || chip.y >= o.bottom());
                    }
                }
            }
        }
    }

    #[test]
    fn the_stage_is_drawn_before_the_song_begins() {
        // A song whose first note is right at its start.
        let song = rsing_format::parse_song(
            "#TITLE:A\n#ARTIST:B\n#BPM:120\n#AUDIO:a.wav\n: 0 4 0 la\n- 8\n: 8 4 2 lo\nE\n",
        );
        let sheet = StageLayout::new(1, false, 1280.0, 720.0).sheet;
        for ms in [-3_000.0, -1_234.5, -1.0] {
            assert_eq!(crate::current_line_index(&song.lines, 120.0, 0.0, ms), 0);
            // The first note comes from the right and has not arrived.
            assert!(crate::sheet::x_for(0.0, ms, &sheet) > sheet.playhead_x);
        }
        assert!(crate::sheet::visible(0.0, 500.0, -1_000.0));
    }

    #[test]
    fn the_display_of_the_song_appears_only_in_the_last_moments() {
        assert_eq!(display_alpha(3_000.0), 0.0);
        assert_eq!(display_alpha(HANDOVER_MS), 0.0);
        assert_eq!(display_alpha(0.0), 1.0);
        for before in 0..300 {
            let before = f64::from(before);
            assert!(display_alpha(before) == 0.0 || leaving_alpha(before) == 0.0);
        }
    }
}
