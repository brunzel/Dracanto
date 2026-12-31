//! The stage of Karaoke: the words of all voices, as large as the screen allows, and
//! nothing that counts. Notes, points and the look of the other screens have no part
//! in it.

use super::*;
use crate::karaoke::shade;
use crate::lyrics::draw_large;
use rsing_render::active_palette;

/// Free space at both sides of the words.
const SIDE: f32 = 88.0;
/// Soft edge of the shade.
const EDGE: f32 = 64.0;
/// The words of one voice: the current line, which may have two rows, and the next.
const SOLO: f32 = 292.0;
const PART: f32 = 198.0;
/// The name of a part above its words, and the room between the two parts.
const NAME: f32 = 32.0;
const BETWEEN: f32 = 34.0;
/// Middle of the words, above that of the screen: the time bar is below them.
const LIFT: f32 = 8.0;

/// The buttons at the top. Esc does the same as the pause button, because nothing is
/// lost there.
pub fn controls(
    text: &mut TextRenderer,
    can_skip: bool,
    more: bool,
    vocal_level: i64,
    w: f32,
    h: f32,
) -> Vec<HudButton> {
    let mut captions = vec![
        (vocal_caption(vocal_level), Command::ToggleVocals),
        (caption("P", tr("Pause")), Command::Pause),
    ];
    if more {
        captions.insert(0, (caption("N", tr("Next song")), Command::NextSong));
    }
    hud_row(text, captions, can_skip, w, h)
}

/// Where the words of every voice stand.
fn areas(voices: usize, w: f32, h: f32) -> Vec<Rect> {
    let s = sheet::viewport_scale(w, h);
    let place = |y: f32, height: f32| {
        let side = (SIDE * s).min(w * 0.2);
        Rect::new(side, y, w - 2.0 * side, height * s)
    };
    let middle = h / 2.0 - LIFT * s;
    if voices < 2 {
        return vec![place(middle - SOLO / 2.0 * s, SOLO)];
    }
    let part = NAME + PART;
    let top = middle - (part + BETWEEN / 2.0) * s;
    let storey = |i: usize| top + (i as f32 * (part + BETWEEN) + NAME) * s;
    (0..2).map(|i| place(storey(i), PART)).collect()
}

/// Draw the song at `clock_ms`. That may be before its start: the words stand there a
/// little earlier when a song begins with them. `entered` is the opacity of everything.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    clock_ms: f64,
    view: &GameplayView<'_>,
    buttons: Vec<HudButton>,
    entered: f32,
    show: &mut Show,
    w: f32,
    h: f32,
) {
    let sung = view.sung();
    let layout = StageLayout::with_voices(0, sung.len(), view.large_lyrics, w, h);
    let s = layout.scale;
    let sheets: Vec<Sheet> = sung
        .iter()
        .enumerate()
        .map(|(storey, &voice)| Sheet::new(view, voice, storey, &layout, clock_ms, None))
        .collect();
    let models = || sheets.iter().map(|sheet| sheet.model);
    // The words of each part have the color of its name.
    let colors = active_palette().player_colors_on_scrim();
    let color_of = |voice: usize| {
        if sung.len() == 1 {
            ACCENT
        } else {
            colors[voice]
        }
    };
    let presence = common_presence(models(), clock_ms, 0.0);

    draw_backdrop(list, view, clock_ms, presence, 1.0, 0.0, w, h);
    let start = list.items.len();
    let areas = areas(sung.len(), w, h);
    let names = if sung.len() > 1 { NAME * s } else { 0.0 };
    let top = areas[0].y - names;
    let bottom = areas.last().map_or(top, Rect::bottom);
    let dark = if view.has_video { 0.58 } else { 0.5 };
    shade(list, top, bottom - top, EDGE * s, dark * presence, w);

    for (sheet, area) in sheets.iter().zip(&areas) {
        let song = &view.voices[sheet.voice].song;
        let lit = match sung.len() {
            1 => 1.0,
            _ => sheet.model.presence(clock_ms, 0.0),
        };
        let scene = LyricsScene {
            lines: &song.lines,
            bpm: song.metadata.bpm,
            gap_ms: song.metadata.gap_ms as f64,
            now_ms: clock_ms,
            layout: &layout,
            storey: sheet.storey,
            bar: None,
            large: view.large_lyrics,
            alone: true,
            over_video: view.has_video,
            rest: 1.0 - lit,
            accent: color_of(sheet.voice),
            alpha: presence,
        };
        if let Some(name) = view.part_name(sheet.voice) {
            let start = list.items.len();
            draw_name(text, gpu, list, &name, color_of(sheet.voice), area, s);
            list.present_since(start, [0.0, 0.0], presence * (0.55 + 0.45 * lit));
        }
        let cache = &mut show.lyrics[sheet.voice];
        draw_large(text, gpu, list, cache, &scene, *area);
    }

    let rest = common_rest(models(), clock_ms);
    let bar = Rect::new(w * 0.35, h * 0.56, w * 0.3, 8.0 * s);
    let resting = 1.0 - presence;
    draw_break(text, gpu, list, bar, s, view, rest, clock_ms, resting);

    let song = &view.voices[sung[0]].song;
    draw_header(text, gpu, list, song, buttons, show, w, w, h);
    crate::stage_extras::draw_vocals(view.vocal_hint, text, gpu, list, w, h);
    draw_time_bar(text, gpu, list, &layout, &sheets, view, show);
    if entered < 1.0 {
        list.present_since(start, [0.0, 0.0], entered);
    }
}

/// Whose words these are.
fn draw_name(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    name: &str,
    color: Color,
    area: &Rect,
    s: f32,
) {
    let font = FontSpec {
        weight: Weight::SemiBold,
        ..FontSpec::body(23.0 * s)
    };
    let icon = 20.0 * s;
    let line = crate::count_in::fit(text, name, font, area.w - 2.0 * icon);
    let left = area.centerx() - (icon + 10.0 * s + line.width) / 2.0;
    let y = area.y - (NAME - 2.0) * s;
    let start = list.items.len();
    draw_icon(list, "mic", Rect::new(left, y + 5.0 * s, icon, icon), color);
    let x = left + icon + 10.0 * s;
    label(
        text,
        gpu,
        list,
        &line.content,
        x,
        y,
        line.font,
        color,
        line.width + s,
    );
    list.outline_since(start, 1.4 * s, Color::BLACK.with_alpha(0.5));
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZES: [(f32, f32); 5] = [
        (1280.0, 720.0),
        (3840.0, 2160.0),
        (1728.0, 1117.0),
        (2560.0, 1080.0),
        (1024.0, 768.0),
    ];

    #[test]
    fn the_words_have_room_between_the_buttons_and_the_time() {
        for (w, h) in SIZES {
            let s = sheet::viewport_scale(w, h);
            let mut text = TextRenderer::new();
            let buttons = controls(&mut text, true, true, 100, w, h);
            let below = buttons.iter().map(|(rect, ..)| rect.bottom());
            let below = below.fold(0.0, f32::max);
            for voices in [1, 2] {
                let layout = StageLayout::with_voices(0, voices, true, w, h);
                let areas = areas(voices, w, h);
                assert_eq!(areas.len(), voices);
                let name = if voices > 1 { NAME * s } else { 0.0 };
                assert!(areas[0].y - name > below, "{w}x{h} with {voices}");
                let last = areas[voices - 1];
                assert!(last.bottom() < layout.lane(0).y, "{w}x{h} with {voices}");
                for area in &areas {
                    assert!(area.x > 0.0 && area.right() < w && area.w > w * 0.55);
                }
                for pair in areas.windows(2) {
                    assert!(pair[1].y - name > pair[0].bottom(), "{w}x{h}");
                }
            }
        }
    }

    #[test]
    fn the_names_of_the_parts_can_be_read_in_light_themes_too() {
        use crate::inks::contrast;
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            let palette = rsing_render::palette_for(theme, "gameplay");
            for color in &palette.player_colors_on_scrim()[..2] {
                assert!(contrast(*color, palette.scrim) >= 5.0, "{theme}");
            }
        }
    }

    #[test]
    fn the_buttons_offer_what_is_possible() {
        let mut text = TextRenderer::new();
        let mut commands = |skip, more| -> Vec<Command> {
            let buttons = controls(&mut text, skip, more, 100, 1280.0, 720.0);
            buttons.into_iter().map(|(.., command)| command).collect()
        };
        use Command::{NextSong, Pause, Skip, ToggleVocals};
        assert_eq!(commands(false, false), [ToggleVocals, Pause]);
        assert_eq!(commands(true, true), [Skip, NextSong, ToggleVocals, Pause]);
    }
}
