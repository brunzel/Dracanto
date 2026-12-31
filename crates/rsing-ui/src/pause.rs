//! The pause screen: which song it is and how far it is, who sings how well,
//! and what can be put right without losing the song.

use crate::count_in::fit;
use crate::i18n::tr;
use crate::mic_test::{mic_notice, MUTED_HELP, PHONE_HELP};
use crate::motion;
use crate::pointer::{Action, HitRegion};
use crate::singing::mmss;
use crate::starlight::{label, panel, paragraph, score_label};
use rsing_platform::mic::{MicState, MAX_PLAYERS};
use rsing_render::{
    draw_icon, DrawList, FontSpec, Gpu, Rect, TextRenderer, ACCENT, ACCENT_HOT, DANGER, GOLD,
    PANEL_BORDER, PLAYER_COLORS, SCRIM, SURFACE, TEXT, TEXT_DIM,
};

/// The panel leaves faster than it comes: the song is already running.
pub const EXIT_MS: f64 = 120.0;
/// How dark the frozen stage is behind it.
pub const DARKNESS: f32 = 170.0 / 255.0;

const COVER: f32 = 140.0;
const PADDING: f32 = 32.0;
/// Four singers with five digits and five stars side by side need this much;
/// more of them stand in two rows.
const WIDTH: f32 = 868.0;
const HEIGHT: f32 = 490.0;
/// Below the top of the panel: singers, buttons and quick settings.
const SINGERS: (f32, f32) = (188.0, 72.0);
const BUTTONS: (f32, f32) = (278.0, 44.0);
const SETTINGS: (f32, f32) = (336.0, 39.0);
const GAP: f32 = 8.0;
/// In Karaoke nobody sings for points into a microphone, so the place for the singers
/// and the row of their delays are not there.
const WITHOUT_SINGERS: (f32, f32) = (BUTTONS.0 - SINGERS.0, SETTINGS.1 + GAP);
/// The help for a muted microphone below the panel: distance and height.
const HELP: (f32, f32) = (14.0, 98.0);
const HELP_SIZE: f32 = 16.0;

/// Up and Down move between these rows, Left and Right work within one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PauseRow {
    #[default]
    Buttons,
    /// The delay of this player's microphone.
    MicDelay(usize),
    LyricsSize,
    Vocals,
}

impl PauseRow {
    /// The next row in this direction; the first and last ones are the end.
    /// Each of the `singers` has a delay.
    pub fn step(self, delta: i32, singers: usize) -> Self {
        let last = singers as i32 + 2;
        let place = match self {
            Self::Buttons => 0,
            Self::MicDelay(player) => player as i32 + 1,
            Self::LyricsSize => last - 1,
            Self::Vocals => last,
        };
        match (place + delta).clamp(0, last) {
            0 => Self::Buttons,
            place if place == last => Self::Vocals,
            place if place == last - 1 => Self::LyricsSize,
            place => Self::MicDelay(place as usize - 1),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct PauseScene {
    pub title: String,
    pub artist: String,
    /// Place of the song in a Medley.
    pub note: String,
    pub has_cover: bool,
    pub elapsed_ms: f64,
    pub total_ms: f64,
    /// Name and score so far, or none if nobody may know it yet.
    pub singers: Vec<(String, Option<i64>)>,
    /// How the microphones of the singers do right now.
    pub mics: Vec<MicState>,
    /// The delay of every singer's microphone in milliseconds, or none while
    /// nobody knows which one that is.
    pub mic_delays: Vec<Option<i64>>,
    pub lyrics_large: bool,
    pub vocals: rsing_audio::VocalStatus,
    pub row: PauseRow,
}

fn panel_rect(singers: usize, w: f32, h: f32) -> Rect {
    let s = crate::viewport_scale(w, h);
    let missing = match singers {
        0 => WITHOUT_SINGERS.0 + WITHOUT_SINGERS.1,
        _ => 0.0,
    };
    let (width, height) = ((WIDTH * s).min(w * 0.92), (HEIGHT - missing) * s);
    Rect::new((w - width) / 2.0, (h - height) / 2.0, width, height)
}

/// Full-width part of the panel at `place`: distance from the top and height.
fn band(place: (f32, f32), singers: usize, w: f32, h: f32) -> Rect {
    let (s, r) = (crate::viewport_scale(w, h), panel_rect(singers, w, h));
    let above = if singers == 0 { WITHOUT_SINGERS.0 } else { 0.0 };
    Rect::new(
        r.x + PADDING * s,
        r.y + (place.0 - above) * s,
        r.w - 2.0 * PADDING * s,
        place.1 * s,
    )
}

/// `count` equally wide parts of a band.
fn parts(band: Rect, count: usize, gap: f32) -> impl Iterator<Item = Rect> {
    let width = (band.w - gap * (count - 1) as f32) / count as f32;
    (0..count).map(move |i| Rect::new(band.x + i as f32 * (width + gap), band.y, width, band.h))
}

/// Places of the buttons, which the caller draws like those of every dialog.
pub fn buttons(count: usize, singers: usize, w: f32, h: f32) -> impl Iterator<Item = Rect> {
    let gap = 16.0 * crate::viewport_scale(w, h);
    parts(band(BUTTONS, singers, w, h), count, gap)
}

pub fn cover(singers: usize, w: f32, h: f32) -> Rect {
    let (s, r) = (crate::viewport_scale(w, h), panel_rect(singers, w, h));
    Rect::new(r.x + PADDING * s, r.y + 28.0 * s, COVER * s, COVER * s)
}

/// More singers than this stand in two rows with half of the height each.
const IN_ONE_ROW: usize = 4;

/// Where a singer stands among the `count` of this song.
fn singer_cell(index: usize, count: usize, w: f32, h: f32) -> Rect {
    let s = crate::viewport_scale(w, h);
    let mut row = band(SINGERS, count, w, h);
    let (count, gap) = (count.clamp(1, MAX_PLAYERS), 10.0 * s);
    let columns = if count > IN_ONE_ROW {
        row.h = (row.h - GAP * s) / 2.0;
        row.y += (index / 3) as f32 * (row.h + GAP * s);
        3
    } else {
        count
    };
    let cell = parts(row, columns, gap).nth(index % columns);
    cell.expect("a cell of the row")
}

/// Draw everything but the buttons and the picture of the cover.
pub fn draw(
    scene: &PauseScene,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = crate::viewport_scale(w, h);
    let count = scene.singers.len();
    panel(list, panel_rect(count, w, h), s, ACCENT);
    draw_song(scene, text, gpu, list, w, h);
    draw_missing(scene, text, gpu, list, w, h);
    for (i, (name, score)) in scene.singers.iter().take(MAX_PLAYERS).enumerate() {
        let cell = singer_cell(i, count, w, h);
        if count > IN_ONE_ROW {
            draw_slim_singer(name, *score, i, cell, s, text, gpu, list);
        } else {
            draw_singer(name, *score, i, count, cell, s, text, gpu, list);
        }
    }
    let first = band(SETTINGS, count, w, h);
    let mut next = first;
    if count > 1 {
        draw_delays(scene, first, s, text, gpu, list, hits);
    } else if count == 1 {
        let row = PauseRow::MicDelay(0);
        let value = delay_label(scene, 0);
        let selected = scene.row == row;
        let name = tr("Mic delay");
        draw_setting(row, name, &value, selected, first, s, text, gpu, list, hits);
    }
    if count > 0 {
        next.y += first.h + GAP * s;
    }
    let size = if scene.lyrics_large {
        "Large"
    } else {
        "Normal"
    };
    let row = PauseRow::LyricsSize;
    draw_setting(
        row,
        tr("Lyrics size"),
        tr(size),
        scene.row == row,
        next,
        s,
        text,
        gpu,
        list,
        hits,
    );
    let row = PauseRow::Vocals;
    let r = Rect::new(next.x, next.bottom() + GAP * s, next.w, next.h);
    let status = crate::stage_extras::vocal_caption(scene.vocals.source);
    let caption = if matches!(scene.vocals.source, rsing_audio::VocalSource::Off) {
        format!("{} · {status}", tr("Original vocals"))
    } else {
        status
    };
    let caption = vocal_controls(&caption);
    draw_setting(
        row,
        &caption,
        &format!("{} %", scene.vocals.level),
        scene.row == row,
        r,
        s,
        text,
        gpu,
        list,
        hits,
    );
    let x = r.right() - 174. * s;
    let y = r.bottom() - 7. * s;
    let width = 110. * s;
    let ink = if scene.row == row { SCRIM } else { ACCENT };
    list.rrect(x, y, width, 3. * s, 1.5 * s, ink.with_alpha(0.3));
    let filled = width * (scene.vocals.level as f32 / 100.).clamp(0., 1.);
    if filled > 0. {
        list.rrect(x, y, filled, 3. * s, 1.5 * s, ink);
    }
}

fn vocal_controls(status: &str) -> String {
    use crate::pad::sign;
    use rsing_render::PadSign::{LeftTrigger, RightShoulder, RightTrigger};
    match (sign(RightShoulder), sign(LeftTrigger), sign(RightTrigger)) {
        (Some(toggle), Some(down), Some(up)) => format!("{toggle} {status}    {down} −   {up} +"),
        _ => format!("K · {status}    U −   I +"),
    }
}

fn delay_label(scene: &PauseScene, player: usize) -> String {
    let delay = scene.mic_delays.get(player).copied().flatten();
    delay.map_or_else(|| "–".into(), |ms| format!("{ms} ms"))
}

/// The name of the row and beside it one place per singer.
fn delay_places(row: Rect, singers: usize, s: f32) -> (Rect, Vec<Rect>) {
    let singers = singers.clamp(1, MAX_PLAYERS);
    let name_w = if singers > 3 { 150.0 } else { 210.0 } * s;
    let name = Rect::new(row.x, row.y, name_w, row.h);
    let cells = Rect::new(row.x + name_w, row.y, row.w - name_w, row.h);
    (name, parts(cells, singers, 6.0 * s).collect())
}

/// One delay per singer, because everybody may have another microphone.
fn draw_delays(
    scene: &PauseScene,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    hits: &mut Vec<HitRegion>,
) {
    let singers = scene.singers.len().min(MAX_PLAYERS);
    let (name, cells) = delay_places(r, singers, s);
    let line = fit(
        text,
        tr("Mic delay"),
        FontSpec::body(18.0 * s),
        name.w - 26.0 * s,
    );
    let y = name.centery() - line.font.size * 0.64;
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        name.x + 18.0 * s,
        y,
        &line.content,
        line.font,
        TEXT,
        None,
    );
    let radius = 10.0 * s;
    // Where the arrows and the value of a cell are. All values have one size.
    let arrow = (cells[0].w * 0.2).min(40.0 * s);
    let room = cells[0].w - 2.0 * arrow - 20.0 * s;
    let font = fit(text, "500 ms", FontSpec::body(17.0 * s), room).font;
    for (player, cell) in cells.into_iter().enumerate() {
        let row = PauseRow::MicDelay(player);
        let (action, selected) = (Action::PauseSetting(row, 0), scene.row == row);
        hits.push(HitRegion::new(cell, action).rounded(radius));
        if selected {
            motion::mark_focus(action, cell, radius);
        }
        list.rrect(cell.x, cell.y, cell.w, cell.h, radius, SURFACE);
        list.rrect_stroke(cell.x, cell.y, cell.w, cell.h, radius, s, PANEL_BORDER);
        let fill = motion::fill(action, selected);
        if fill > 0.0 {
            let color = ACCENT.with_alpha(fill);
            list.rrect(cell.x, cell.y, cell.w, cell.h, radius, color);
        }
        let ink = if fill > 0.75 { SCRIM } else { TEXT };
        let mark = (cell.x + 13.0 * s, cell.centery());
        let color = if fill > 0.75 {
            SCRIM
        } else {
            PLAYER_COLORS[player % PLAYER_COLORS.len()]
        };
        crate::shapes::player_mark(list, player, mark, 10.0 * s, color);
        let (left, right) = (cell.x + 20.0 * s, cell.right() - arrow);
        let value = fit(text, &delay_label(scene, player), font, room);
        text.draw(
            &gpu.device,
            &gpu.queue,
            list,
            left + arrow + (room - value.width) / 2.0,
            cell.centery() - value.font.size * 0.64,
            &value.content,
            value.font,
            ink,
            None,
        );
        for (x, icon, delta) in [(left, "arrow_left", -1), (right, "arrow_right", 1)] {
            let side = 14.0 * s;
            let place = Rect::new(
                x + (arrow - side) / 2.0,
                cell.centery() - side / 2.0,
                side,
                side,
            );
            draw_icon(list, icon, place, ink);
            let hit = Rect::new(x, cell.y, arrow, cell.h);
            hits.push(HitRegion::new(hit, Action::PauseSetting(row, delta)).rounded(radius));
        }
    }
}

/// Where the help for a muted microphone stands, and its text within.
fn help_rects(w: f32, h: f32) -> (Rect, Rect) {
    let (s, r) = (crate::viewport_scale(w, h), panel_rect(1, w, h));
    let all = Rect::new(r.x, r.bottom() + HELP.0 * s, r.w, HELP.1 * s);
    let left = PADDING * s + 58.0 * s;
    let text = Rect::new(
        all.x + left,
        all.y + 40.0 * s,
        all.w - left - PADDING * s,
        all.h - 48.0 * s,
    );
    (all, text)
}

/// Whose voice is missing: the title and what to do about it. A lost phone is why the
/// song waits, so it comes first.
fn missing_voices(scene: &PauseScene) -> Option<(String, &'static str)> {
    let of = |state: MicState| {
        let singers = scene.singers.iter().zip(&scene.mics);
        let concerned = singers.filter(|(_, mic)| **mic == state);
        let names: Vec<_> = concerned.map(|((name, _), _)| name.as_str()).collect();
        let notice = tr(mic_notice(state)?);
        let title = match state.phone_missing() || scene.singers.len() > 1 {
            true => format!("{notice} · {}", names.join(", ")),
            false => notice.to_string(),
        };
        let help = match state.phone_missing() {
            true => PHONE_HELP,
            false => MUTED_HELP,
        };
        (!names.is_empty()).then_some((title, help))
    };
    let mut states = [MicState::Away, MicState::Off, MicState::Muted].into_iter();
    states.find_map(of)
}

/// The help for a voice that is missing. A song is paused to find that out, and not
/// every way into a song leads past the player selection.
fn draw_missing(
    scene: &PauseScene,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let Some((title, advice)) = missing_voices(scene) else {
        return;
    };
    let s = crate::viewport_scale(w, h);
    let (all, help) = help_rects(w, h);
    panel(list, all, s, DANGER);
    let side = 34.0 * s;
    let icon = Rect::new(all.x + PADDING * s, all.centery() - side / 2.0, side, side);
    draw_icon(list, "mic", icon, DANGER);
    let font = FontSpec::body(19.0 * s);
    let y = all.y + 11.0 * s;
    label(text, gpu, list, &title, help.x, y, font, DANGER, help.w);
    let font = FontSpec::body(HELP_SIZE * s);
    paragraph(text, gpu, list, tr(advice), help, font, TEXT);
}

/// Title, artist and how much of the song is over.
fn draw_song(
    scene: &PauseScene,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    let s = crate::viewport_scale(w, h);
    let singers = scene.singers.len();
    let cover = cover(singers, w, h);
    let left = if scene.has_cover {
        cover.right() + 24.0 * s
    } else {
        cover.x
    };
    let room = band(BUTTONS, singers, w, h).right() - left;
    let small = FontSpec::body(16.0 * s);
    let state = tr("Paused");
    let state_w = text.measure(state, small, None).0.min(room * 0.6);
    label(
        text,
        gpu,
        list,
        state,
        left,
        cover.y - 2.0 * s,
        small,
        ACCENT,
        room * 0.6,
    );
    let x = left + state_w + 16.0 * s;
    label(
        text,
        gpu,
        list,
        &scene.note,
        x,
        cover.y - 2.0 * s,
        small,
        TEXT_DIM,
        left + room - x,
    );
    for (content, y, font, color) in [
        (&scene.title, 22.0, FontSpec::heading(34.0 * s), TEXT),
        (&scene.artist, 70.0, FontSpec::body(20.0 * s), TEXT_DIM),
    ] {
        let line = fit(text, content, font, room);
        let y = cover.y + y * s;
        text.draw(
            &gpu.device,
            &gpu.queue,
            list,
            left,
            y,
            &line.content,
            line.font,
            color,
            None,
        );
    }

    let (y, bar_h) = (cover.y + 108.0 * s, 6.0 * s);
    let done = (scene.elapsed_ms / scene.total_ms.max(1.0)).clamp(0.0, 1.0) as f32;
    let groove = TEXT.with_alpha(0.12);
    list.rrect(left, y, room, bar_h, bar_h / 2.0, groove);
    let filled = (room * done).max(bar_h);
    list.gradient(
        left,
        y,
        filled,
        bar_h,
        bar_h / 2.0,
        ACCENT,
        ACCENT_HOT,
        true,
    );
    let y = y + 13.0 * s;
    let font = FontSpec::body(15.0 * s);
    let total = mmss(scene.total_ms);
    let total_x = left + room - text.measure(&total, font, None).0;
    let elapsed = mmss(scene.elapsed_ms.clamp(0.0, scene.total_ms.max(0.0)));
    for (content, x) in [(elapsed, left), (total, total_x)] {
        label(text, gpu, list, &content, x, y, font, TEXT_DIM, room);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_singer(
    name: &str,
    score: Option<i64>,
    index: usize,
    singers: usize,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let color = PLAYER_COLORS[index % PLAYER_COLORS.len()];
    list.rrect(r.x, r.y, r.w, r.h, 12.0 * s, SURFACE);
    list.rrect_stroke(r.x, r.y, r.w, r.h, 12.0 * s, s, PANEL_BORDER);
    let edge = Rect::new(r.x + 10.0 * s, r.y + 14.0 * s, 4.0 * s, r.h - 28.0 * s);
    list.rrect(edge.x, edge.y, edge.w, edge.h, 2.0 * s, color);
    let (x, right) = (r.x + 24.0 * s, r.right() - 14.0 * s);
    let mark = if singers > 1 { 18.0 * s } else { 0.0 };
    if mark > 0.0 {
        let center = (x + 6.0 * s, r.y + 20.0 * s);
        crate::shapes::player_mark(list, index, center, 11.0 * s, color);
    }
    let font = FontSpec::body(17.0 * s);
    let (name_x, y) = (x + mark, r.y + 9.0 * s);
    let room = right - name_x;
    label(text, gpu, list, name, name_x, y, font, TEXT_DIM, room);
    let Some(score) = score else {
        return;
    };

    let star = [20.0, 20.0, 17.0, 12.0][singers - 1] * s;
    let stars_w = 5.0 * star + 4.0 * s;
    let y = r.bottom() - 24.0 * s - star / 2.0;
    for i in 0..5 {
        let x = right - stars_w + i as f32 * (star + s);
        let place = Rect::new(x, y, star, star);
        if i < crate::star_count(score) {
            draw_icon(list, "star", place, GOLD);
        } else {
            draw_icon(list, "star_outline", place, TEXT_DIM.with_alpha(0.5));
        }
    }
    let font = FontSpec::heading(24.0 * s);
    let room = right - stars_w - 8.0 * s - x;
    let y = r.bottom() - 40.0 * s;
    label(text, gpu, list, &score_label(score), x, y, font, TEXT, room);
}

/// Name, score and stars in one line.
#[allow(clippy::too_many_arguments)]
fn draw_slim_singer(
    name: &str,
    score: Option<i64>,
    index: usize,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let color = PLAYER_COLORS[index % PLAYER_COLORS.len()];
    list.rrect(r.x, r.y, r.w, r.h, 10.0 * s, SURFACE);
    list.rrect_stroke(r.x, r.y, r.w, r.h, 10.0 * s, s, PANEL_BORDER);
    let center = (r.x + 18.0 * s, r.centery());
    crate::shapes::player_mark(list, index, center, 11.0 * s, color);
    let mut right = r.right() - 12.0 * s;
    if let Some(score) = score {
        let star = 10.0 * s;
        right -= 5.0 * (star + s);
        for i in 0..5 {
            let x = right + i as f32 * (star + s);
            let place = Rect::new(x, r.centery() - star / 2.0, star, star);
            if i < crate::star_count(score) {
                draw_icon(list, "star", place, GOLD);
            } else {
                draw_icon(list, "star_outline", place, TEXT_DIM.with_alpha(0.5));
            }
        }
        let (score, font) = (score_label(score), FontSpec::heading(19.0 * s));
        let score_w = text.measure(&score, font, None).0;
        right -= 8.0 * s + score_w;
        let y = r.centery() - font.size * 0.64;
        label(text, gpu, list, &score, right, y, font, TEXT, score_w + s);
    }
    let (x, font) = (r.x + 32.0 * s, FontSpec::body(16.0 * s));
    let y = r.centery() - font.size * 0.64;
    let room = right - 8.0 * s - x;
    label(text, gpu, list, name, x, y, font, TEXT_DIM, room);
}

/// A row like those on the settings page.
#[allow(clippy::too_many_arguments)]
fn draw_setting(
    row: PauseRow,
    name: &str,
    value: &str,
    selected: bool,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    hits: &mut Vec<HitRegion>,
) {
    let action = Action::PauseSetting(row, 0);
    let radius = 12.0 * s;
    hits.push(HitRegion::new(r, action).rounded(radius));
    if selected {
        motion::mark_focus(action, r, radius);
    }
    list.rrect(r.x, r.y, r.w, r.h, radius, SURFACE);
    list.rrect_stroke(r.x, r.y, r.w, r.h, radius, s, PANEL_BORDER);
    let fill = motion::fill(action, selected);
    if fill > 0.0 {
        list.rrect(r.x, r.y, r.w, r.h, radius, ACCENT.with_alpha(fill));
    }
    let filled = fill > 0.75;
    let ink = if filled { SCRIM } else { TEXT };
    let font = FontSpec::body(18.0 * s);
    let arrow = 44.0 * s;
    let value_w = 150.0 * s;
    let y = r.centery() - 12.0 * s;
    let room = r.w - 2.0 * arrow - value_w - 40.0 * s;
    label(text, gpu, list, name, r.x + 18.0 * s, y, font, ink, room);
    let values = r.right() - 2.0 * arrow - value_w;
    let value = fit(text, value, font, value_w - 12.0 * s);
    let x = values + arrow + (value_w - value.width) / 2.0;
    let dim = if filled { SCRIM } else { TEXT_DIM };
    text.draw(
        &gpu.device,
        &gpu.queue,
        list,
        x,
        y,
        &value.content,
        value.font,
        dim,
        None,
    );
    for (x, icon, delta) in [
        (values, "arrow_left", -1),
        (r.right() - arrow, "arrow_right", 1),
    ] {
        let hit = Rect::new(x, r.y, arrow, r.h);
        let side = 18.0 * s;
        let place = Rect::new(
            x + (arrow - side) / 2.0,
            r.y + (r.h - side) / 2.0,
            side,
            side,
        );
        draw_icon(list, icon, place, ink);
        hits.push(HitRegion::new(hit, Action::PauseSetting(row, delta)).rounded(radius));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vocal_row_shows_the_toggle_and_both_level_controls() {
        use crate::pad::{set_look, Look};
        use rsing_render::{PadSign, PadStyle};
        for style in [PadStyle::PlayStation, PadStyle::Xbox, PadStyle::Plain] {
            let look = Look {
                style,
                swapped: false,
            };
            set_look(Some(look));
            let label = vocal_controls("Vocals");
            for button in [
                PadSign::RightShoulder,
                PadSign::LeftTrigger,
                PadSign::RightTrigger,
            ] {
                assert!(label.contains(&look.sign(button)));
            }
            assert!(!label.contains("U −"));
        }
        set_look(None);
        assert_eq!(vocal_controls("Vocals"), "K · Vocals    U −   I +");
    }

    #[test]
    fn rows_are_walked_to_their_ends() {
        use PauseRow::{Buttons, LyricsSize, MicDelay, Vocals};
        assert_eq!(PauseRow::default(), Buttons);
        assert_eq!(Buttons.step(-1, 1), Buttons);
        assert_eq!(Buttons.step(1, 1), MicDelay(0));
        assert_eq!(MicDelay(0).step(1, 1), LyricsSize);
        assert_eq!(LyricsSize.step(1, 1), Vocals);
        assert_eq!(Vocals.step(1, 1), Vocals);
        assert_eq!(Vocals.step(-1, 1), LyricsSize);
        assert_eq!(LyricsSize.step(-1, 1), MicDelay(0));
        // Everybody has their own microphone.
        assert_eq!(MicDelay(0).step(1, 3), MicDelay(1));
        assert_eq!(MicDelay(2).step(1, 3), LyricsSize);
        assert_eq!(LyricsSize.step(-1, 3), MicDelay(2));
        // In Karaoke nobody has one.
        assert_eq!(Buttons.step(1, 0), LyricsSize);
        assert_eq!(LyricsSize.step(1, 0), Vocals);
        assert_eq!(LyricsSize.step(-1, 0), Buttons);
    }

    #[test]
    fn every_singer_has_a_delay_that_the_mouse_can_change() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (640.0, 360.0)] {
            for count in 1..=MAX_PLAYERS {
                let scene = PauseScene {
                    singers: vec![("A".into(), Some(0)); count],
                    mic_delays: vec![Some(500); count],
                    ..Default::default()
                };
                let (mut list, mut hits) = (DrawList::new(), vec![]);
                draw(&scene, &mut text, &gpu, &mut list, w, h, &mut hits);
                for player in 0..count {
                    for delta in [-1, 1] {
                        let action = Action::PauseSetting(PauseRow::MicDelay(player), delta);
                        assert!(hits.iter().any(|hit| hit.action == action));
                    }
                }
                let (row, s) = (band(SETTINGS, count, w, h), crate::viewport_scale(w, h));
                let (name, cells) = delay_places(row, count, s);
                assert!(name.right() <= cells[0].x + 0.01);
                assert!(cells[count - 1].right() <= row.right() + 0.01);
                assert!(cells.windows(2).all(|c| c[0].right() < c[1].x));
            }
        }
    }

    #[test]
    fn a_full_score_of_four_singers_is_not_cut_off() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let (w, h) = (1280.0, 720.0);
        let mut drawn = |score: i64| {
            let mut list = DrawList::new();
            let cell = parts(band(SINGERS, 4, w, h), 4, 10.0).next().unwrap();
            draw_singer("", Some(score), 0, 4, cell, 1.0, &mut text, &gpu, &mut list);
            list.items.len()
        };
        // Each digit is a glyph; an ellipsis would take the place of three.
        assert_eq!(drawn(10_000), drawn(9_999) + 1);
    }

    #[test]
    fn hidden_scores_leave_no_digit_and_no_star() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        for count in [2, 6] {
            let mut drawn = |score: Option<i64>| {
                let mut list = DrawList::new();
                let scene = PauseScene {
                    singers: vec![("A".into(), score); count],
                    ..Default::default()
                };
                let (w, h) = (1280.0, 720.0);
                draw(&scene, &mut text, &gpu, &mut list, w, h, &mut vec![]);
                list.items.len()
            };
            // Five stars and one digit for everybody.
            assert_eq!(drawn(Some(0)), drawn(None) + 6 * count);
        }
    }

    #[test]
    fn six_singers_stand_in_two_rows_and_keep_room_for_their_names() {
        for (w, h) in [(1280.0, 720.0), (2560.0, 1440.0), (640.0, 360.0)] {
            let (s, all) = (crate::viewport_scale(w, h), band(SINGERS, 1, w, h));
            for count in 1..=MAX_PLAYERS {
                let cells: Vec<_> = (0..count).map(|i| singer_cell(i, count, w, h)).collect();
                for (i, cell) in cells.iter().enumerate() {
                    assert!(cell.x >= all.x - 0.01 && cell.right() <= all.right() + 0.01);
                    assert!(cell.y >= all.y - 0.01 && cell.bottom() <= all.bottom() + 0.01);
                    let apart = |o: &Rect| cell.x >= o.right() || cell.y >= o.bottom();
                    assert!(cells[..i].iter().all(apart), "{count} at {w}x{h}");
                }
                if count > IN_ONE_ROW {
                    // Mark, digits and stars take about 170.
                    assert!(cells[0].w >= 240.0 * s && cells[0].h >= 30.0 * s);
                }
            }
        }
    }

    #[test]
    fn the_help_for_a_muted_microphone_fits_in_every_language() {
        use crate::i18n::set_language;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (640.0, 360.0)] {
                let (s, room) = (crate::viewport_scale(w, h), help_rects(w, h).1);
                let font = FontSpec::body(HELP_SIZE * s);
                let (content, size) = (tr(MUTED_HELP), (room.w, room.h));
                let font = crate::starlight::paragraph_font(&mut text, content, font, size, 0.65);
                let height = text.measure(content, font, Some(room.w)).1;
                assert!(height <= room.h, "{language:?} {w}x{h}: {height}");
                assert!(font.size >= 13.0 * s, "{language:?} {w}x{h}: {}", font.size);
            }
        }
        set_language(rsing_library::Language::default());
    }

    #[test]
    fn the_help_appears_only_while_a_singer_is_muted() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut drawn = |mics: &[MicState]| {
            let mut list = DrawList::new();
            let scene = PauseScene {
                singers: vec![("A".into(), Some(0)), ("B".into(), Some(0))],
                mics: mics.to_vec(),
                ..Default::default()
            };
            draw(
                &scene,
                &mut text,
                &gpu,
                &mut list,
                1280.0,
                720.0,
                &mut vec![],
            );
            list.items.len()
        };
        use MicState::{Away, Failed, Muted, Off, Works};
        let without = drawn(&[]);
        let scene = |mics: &[MicState]| PauseScene {
            singers: vec![("A".into(), None), ("B".into(), None), ("C".into(), None)],
            mics: mics.to_vec(),
            ..Default::default()
        };
        assert_eq!(missing_voices(&scene(&[Works, Works, Failed])), None);
        let (title, help) = missing_voices(&scene(&[Off, Away, Away])).unwrap();
        assert!(title.ends_with(" · B, C") && help == PHONE_HELP);
        assert_eq!(drawn(&[Works, Failed]), without);
        assert!(drawn(&[Works, Muted]) > without);
        // Only the singers of this song matter.
        assert_eq!(drawn(&[Works, Works, Muted]), without);
    }

    #[test]
    fn everything_has_its_place_in_the_panel_and_on_the_screen() {
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3840.0, 1080.0),
            (1024.0, 1366.0),
        ] {
            let s = crate::viewport_scale(w, h);
            let r = panel_rect(1, w, h);
            assert!(r.x >= 0.0 && r.y >= 0.0 && r.right() <= w && r.bottom() <= h);
            let mut last = cover(1, w, h).bottom();
            let mut settings = band(SETTINGS, 1, w, h);
            settings.h = 3.0 * settings.h + 2. * GAP * s;
            for place in [band(SINGERS, 1, w, h), band(BUTTONS, 1, w, h), settings] {
                assert!(place.y >= last + 8.0 * s);
                last = place.bottom();
                assert!(place.x > r.x && place.right() < r.right());
            }
            assert!(last <= r.bottom() - 16.0 * s);
            let (help, text) = help_rects(w, h);
            assert!(help.y > r.bottom() && help.bottom() < h);
            assert!(text.y > help.y && text.bottom() < help.bottom());
            for count in 2..=3 {
                let rects: Vec<_> = buttons(count, 1, w, h).collect();
                assert_eq!(rects.len(), count);
                assert!(rects.windows(2).all(|p| p[1].x > p[0].right()));
                assert!(rects[count - 1].right() <= band(BUTTONS, 1, w, h).right() + 0.1);
            }
        }
    }
    #[test]
    fn without_singers_the_panel_is_shorter_and_has_no_gap() {
        for (w, h) in [(1280.0, 720.0), (2560.0, 1440.0), (1024.0, 1366.0)] {
            let s = crate::viewport_scale(w, h);
            let (panel, cover) = (panel_rect(0, w, h), cover(0, w, h));
            let (buttons, settings) = (band(BUTTONS, 0, w, h), band(SETTINGS, 0, w, h));
            let end = settings.y + (2.0 * SETTINGS.1 + GAP) * s;
            assert!(panel.h < panel_rect(1, w, h).h);
            // The distances are those of the panel with singers.
            let distance = |a: f32, b: f32| ((b - a) / s).round();
            assert_eq!(
                distance(cover.bottom(), buttons.y),
                SINGERS.0 - 28.0 - COVER
            );
            assert_eq!(distance(buttons.y, settings.y), SETTINGS.0 - BUTTONS.0);
            let below = HEIGHT - SETTINGS.0 - 3.0 * SETTINGS.1 - 2.0 * GAP;
            assert_eq!(distance(end, panel.bottom()), below);
        }
    }

    #[test]
    fn karaoke_has_no_row_for_a_microphone() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let (mut text, mut list) = (TextRenderer::new(), DrawList::new());
        let (scene, mut hits) = (PauseScene::default(), vec![]);
        draw(&scene, &mut text, &gpu, &mut list, 1280.0, 720.0, &mut hits);
        let row = |hit: &HitRegion| match hit.action {
            Action::PauseSetting(row, 0) => Some(row),
            _ => None,
        };
        let rows: Vec<_> = hits.iter().filter_map(row).collect();
        assert_eq!(rows, [PauseRow::LyricsSize, PauseRow::Vocals]);
    }
}
