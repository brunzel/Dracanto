//! The count-in as a title scene: what is sung, by whom, and when it starts.
//! The caller draws the note sheet and the first line below it, as they will
//! stand at the start.

use crate::i18n::tr;
use crate::mic_test::mic_notice;
use crate::motion;
use crate::pointer::{Action, Command, HitRegion};
use crate::run_up::{draw_dial, Dial};
use crate::stage_layout::{Field, StageLayout};
use crate::starlight::{fit_width, label, name_and_part, panel, score_label};
use rsing_platform::mic::{MicState, MAX_PLAYERS};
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
/// The number in each of two sheets above each other.
const SMALL_DIAL: f32 = 100.0;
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
    /// In a duet: what the part of this singer is called.
    pub part: Option<&'a str>,
    /// Best score so far of this part at this level, where the singers have no
    /// record in common.
    pub record: Option<i64>,
}

/// What the count-in of a duet can do beyond that of a solo song.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Duet {
    /// How many voices somebody sings.
    pub sung: usize,
    /// The singers have stopped the count.
    pub paused: bool,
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
    pub duet: Option<Duet>,
    /// How many singers of each voice have an own note sheet; zeros if they
    /// share one.
    pub own_sheets: [usize; 2],
    /// How many singers each voice has in the screen "Retro"; zeros in the others.
    pub retro: [usize; 2],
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

/// Above this height stand the title and the singers.
pub(crate) fn covered(w: f32, h: f32) -> f32 {
    let layout = Layout::new(1, w, h);
    layout.card.bottom() + 4.0 * layout.scale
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
        let singers = singers.min(MAX_PLAYERS);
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
        match columns {
            0 | 1 => 264.0,
            2 => 224.0,
            // The title keeps its room.
            _ => 184.0,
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

/// Draw the scene over the note sheet, and return its controls.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    scene: &CountIn<'_>,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) -> Vec<HitRegion> {
    let layout = Layout::new(scene.singers.len(), w, h);
    let mut controls = Vec::new();
    let amplitude = motion::policy().amplitude();
    let leaving = handover(scene.remaining_ms);
    let entry = |group: usize| motion::ease((scene.age_ms - group as f64 * 45.0) / 220.0);
    let slide = |amount: f32| 18.0 * layout.scale * (1.0 - amount) * amplitude;

    let start = list.items.len();
    draw_card(scene, &layout, leaving, text, gpu, list);
    list.present_since(start, [-slide(entry(0)), 0.0], entry(0));
    for (i, singer) in scene.singers.iter().take(MAX_PLAYERS).enumerate() {
        let start = list.items.len();
        draw_chip(singer, i, layout.chip(i), layout.scale, text, gpu, list);
        let shown = entry(i + 1);
        let alpha = shown * leaving_alpha(scene.remaining_ms);
        list.present_since(start, [slide(shown), 0.0], alpha);
        if scene.duet.is_some() {
            let chip = HitRegion::new(layout.chip(i), Action::Part(i));
            controls.push(chip.rounded(20.0 * layout.scale));
        }
    }
    if let Some(duet) = scene.duet {
        let start = list.items.len();
        draw_keys(&key_hints(duet, scene.singers.len()), text, gpu, list, w, h);
        let alpha = entry(5) * leaving_alpha(scene.remaining_ms);
        // The words of the screen "Retro" reach further down.
        let down = if scene.retro == [0; 2] { 0.0 } else { 17.0 };
        list.present_since(start, [0.0, down * layout.scale], alpha);
    }
    draw_count(scene, text, gpu, list, w, h);

    // The same button in the same place as during the song.
    let buttons = crate::gameplay::hud_controls(text, "medium", false, w, h);
    let (rect, caption, _) = buttons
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
    controls.push(HitRegion::new(rect, Action::Command(Command::Back)).rounded(12.0 * s));
    controls
}

/// The keys that a duet adds to its count-in.
fn key_hints(duet: Duet, singers: usize) -> String {
    use crate::pad::hint;
    let count = if duet.paused {
        hint("Space = continue")
    } else {
        hint("Space = pause")
    };
    if singers < 2 {
        return format!("{}   {count}", hint("Tab = change part"));
    }
    let one = crate::pad::numbered_hint("1-{n} = change one part", singers.min(MAX_PLAYERS));
    format!("{}   {one}   {count}", hint("Tab = swap parts"))
}

/// Where the time bar stands during the song.
fn key_line(w: f32, h: f32) -> Rect {
    let s = crate::viewport_scale(w, h);
    Rect::new(40.0 * s, h - 51.0 * s, w - 80.0 * s, 32.0 * s)
}

fn draw_keys(hints: &str, text: &mut TextRenderer, gpu: &Gpu, list: &mut DrawList, w: f32, h: f32) {
    let (s, r) = (crate::viewport_scale(w, h), key_line(w, h));
    let pad = 18.0 * s;
    let line = fit(text, hints, FontSpec::body(18.0 * s), r.w - 2.0 * pad);
    let x = r.centerx() - line.width / 2.0;
    let shade = SCRIM.with_alpha(0.72);
    let width = line.width + 2.0 * pad;
    list.rrect(x - pad, r.y, width, r.h, r.h / 2.0, shade);
    let y = r.centery() - line.font.size * 0.64;
    let color = ON_SCRIM.with_alpha(0.85);
    label(text, gpu, list, &line.content, x, y, line.font, color, r.w);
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
    let color = PLAYER_COLORS[index % PLAYER_COLORS.len()];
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
    let down = match (singer.part, notice) {
        (Some(_), _) => 5.0,
        (None, Some(_)) => 6.0,
        (None, None) => 14.0,
    };
    let (mut name, mut font) = (singer.name.to_string(), FontSpec::body(20.0 * s));
    let mut name_y = r.y + down * s;
    match singer.part {
        Some(part) if notice.is_some() => {
            // The notice takes the place below the name.
            let part_font = FontSpec::body(16.0 * s);
            let row = [(singer.name, font), (part, part_font)];
            let [own, (part, fitted, width)] = name_and_part(text, row, room, 10.0 * s);
            // Smaller letters keep their center.
            let y = r.y + 8.0 * s + (part_font.size - fitted.size) * 0.64;
            let left = x + room - width;
            label(text, gpu, list, &part, left, y, fitted, TEXT_DIM, width + s);
            name_y += (font.size - own.1.size) * 0.64;
            (name, font) = (own.0, own.1);
        }
        Some(part) => draw_part(singer.record, part, r, s, text, gpu, list),
        None => {}
    }
    label(text, gpu, list, &name, x, name_y, font, TEXT, room);
    if let Some(notice) = notice {
        let font = FontSpec::body(14.0 * s);
        let y = r.y + 30.0 * s;
        label(text, gpu, list, tr(notice), x, y, font, DANGER, room);
    }
}

/// The part of a singer and the score to beat in it, below the name.
fn draw_part(
    record: Option<i64>,
    part: &str,
    r: Rect,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let font = FontSpec::body(16.0 * s);
    let (x, room, gap) = (r.x + 50.0 * s, r.w - 88.0 * s, 10.0 * s);
    let (y, icon) = (r.y + 28.0 * s, 15.0 * s);
    let score = record.map(score_label);
    let score_w = score.as_ref().map_or(0.0, |score| {
        icon + 5.0 * s + text.measure(score, font, None).0
    });
    let taken = if score.is_some() { score_w + gap } else { 0.0 };
    // A long name of a part loses its end rather than its size.
    let (part, part_font, width) = fit_width(text, part, font, room - taken, 0.85);
    label(text, gpu, list, &part, x, y, part_font, TEXT_DIM, room);
    if let Some(score) = score {
        let left = x + width + gap;
        let place = Rect::new(left, y + 3.0 * s, icon, icon);
        draw_icon(list, "trophy", place, GOLD);
        let left = left + icon + 5.0 * s;
        label(text, gpu, list, &score, left, y, font, GOLD, room);
    }
}

/// The number at the playhead of every sheet, where singing will begin.
fn draw_count(
    scene: &CountIn<'_>,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) {
    if scene.status.is_none() && scene.retro != [0; 2] {
        let start = list.items.len();
        let s = crate::viewport_scale(w, h);
        let places = crate::singing::retro_places(scene.retro, w, h);
        let lines: Vec<_> = places.iter().map(|place| place.lines).collect();
        let (center, size) = crate::singing::retro_dial(&lines, covered(w, h), s);
        draw_number(scene, center, size, s, text, gpu, list);
        let left = 1.0 - handover(scene.remaining_ms);
        list.present_since(start, [0.0; 2], left * motion::ease(scene.age_ms / 160.0));
        return;
    }
    let sung = scene.duet.map_or(1, |duet| duet.sung);
    // As long as nothing is known about the song, there are no sheets.
    let own = scene.status.map_or(scene.own_sheets, |_| [0; 2]);
    let stage = StageLayout::with_voices(scene.singers.len(), sung, scene.large_lyrics, w, h)
        .with_own_sheets(own);
    for (storey, own) in own.into_iter().enumerate().take(stage.voices) {
        let sheets = if stage.own_sheets() { own } else { 1 };
        for place in 0..sheets.max(1) {
            let start = list.items.len();
            draw_count_in(scene, &stage, stage.field(storey, place), text, gpu, list);
            let left = if scene.status.is_none() {
                1.0 - handover(scene.remaining_ms)
            } else {
                1.0
            };
            list.present_since(start, [0.0; 2], left * motion::ease(scene.age_ms / 160.0));
        }
    }
}

fn draw_count_in(
    scene: &CountIn<'_>,
    stage: &StageLayout,
    Field { sheet, panel }: Field,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let s = sheet.scale;
    let center = [sheet.playhead_x, sheet.top + sheet.height / 2.0];
    let low = stage.voices > 1 || stage.own_sheets();
    let size = if low { SMALL_DIAL } else { DIAL };
    // Sheets above and below stay free.
    let size = size.min(panel.h / s * 0.9);
    let d = size * s;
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
    draw_number(scene, center, d, s, text, gpu, list);
}

/// The number itself, `d` wide.
fn draw_number(
    scene: &CountIn<'_>,
    center: [f32; 2],
    d: f32,
    s: f32,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
) {
    let share = d / (DIAL * s);
    if let Some((age, strength)) = scene.wave.filter(|_| !motion::policy().reduced()) {
        let t = (age / 420.0) as f32;
        let wide = d + 90.0 * t * s * share;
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
        font: 104.0 * s * share,
        remaining_ms: scene.remaining_ms.max(1.0),
        counted,
        // The ring goes on turning when the last second takes longer.
        waiting_ms: scene.waiting_ms,
        paused: scene.duet.is_some_and(|duet| duet.paused),
    };
    draw_dial(&dial, text, gpu, list);
}

/// A Medley goes from song to song without a count-in. The title of the new
/// one stands for a moment in the part of the sheet that no note has reached
/// yet, for `shown_ms`. Returns the place of the cover and how visible it is.
#[allow(clippy::too_many_arguments)]
pub fn draw_next_title(
    title: &str,
    artist: &str,
    has_cover: bool,
    (age_ms, shown_ms): (f64, f64),
    retro: bool,
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    w: f32,
    h: f32,
) -> Option<(Rect, f32)> {
    let side = if retro { 56.0 } else { 84.0 };
    if !(0.0..shown_ms).contains(&age_ms) {
        return None;
    }
    let sheet = StageLayout::new(1, false, w, h).sheet;
    let s = sheet.scale;
    // The lines of the screen "Retro" have notes everywhere, so it stands above.
    let area = if retro {
        Rect::new(w / 2.0 - 250.0 * s, 4.0 * s, 380.0 * s, 66.0 * s)
    } else {
        Rect::new(
            sheet.left + 14.0 * s,
            sheet.top,
            sheet.playhead_x - sheet.left - 28.0 * s,
            sheet.height,
        )
    };
    let entry = motion::ease(age_ms / 220.0);
    let alpha = entry * (((shown_ms - age_ms) / HANDOVER_MS) as f32).min(1.0);
    let start = list.items.len();
    list.rrect(
        area.x,
        area.y,
        area.w,
        area.h,
        14.0 * s,
        SCRIM.with_alpha(0.72),
    );
    let beside = if retro && has_cover {
        (side + 10.0) * s
    } else {
        0.0
    };
    let room = area.w - 28.0 * s - beside;
    let title = fit(text, title, FontSpec::heading(26.0 * s), room);
    let artist = fit(text, artist, FontSpec::body(18.0 * s), room);
    let above = has_cover && !retro;
    let cover_h = if above { (side + 10.0) * s } else { 0.0 };
    let y = area.y + (area.h - cover_h - 60.0 * s) / 2.0;
    let center = area.x + (area.w + beside) / 2.0;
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
    let side = side * s;
    let (x, y) = if retro {
        (area.x + 5.0 * s, area.centery() - side / 2.0)
    } else {
        (center - side / 2.0, y)
    };
    let cover = Rect::new(x + offset, y, side, side);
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
            for singers in 1..=MAX_PLAYERS {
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
    fn a_duet_has_its_chips_and_keys_and_a_solo_song_has_neither() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let mut actions = |duet: Option<Duet>, names: &[&str]| -> Vec<Action> {
            let part = duet.is_some().then_some("Part 1");
            let singer = |name| Singer {
                name,
                part,
                ..Default::default()
            };
            let singers: Vec<_> = names.iter().copied().map(singer).collect();
            let scene = CountIn {
                singers: &singers,
                duet,
                remaining_ms: 2_000.0,
                age_ms: 1_000.0,
                ..Default::default()
            };
            let mut list = DrawList::new();
            let controls = draw(&scene, &mut text, &gpu, &mut list, 1280.0, 720.0);
            controls.into_iter().map(|region| region.action).collect()
        };
        let duet = Some(Duet {
            sung: 2,
            paused: false,
        });
        let back = Action::Command(Command::Back);
        assert_eq!(actions(None, &["A", "B"]), [back]);
        let chips = [Action::Part(0), Action::Part(1), Action::Part(2), back];
        assert_eq!(actions(duet, &["A", "B", "C"]), chips);
        let hints = |paused, singers| key_hints(Duet { sung: 1, paused }, singers);
        assert_eq!(hints(false, 1), "Tab = change part   Space = pause");
        assert!(hints(true, 3).contains("1-3 = change one part   Space = continue"));
    }

    #[test]
    fn the_keys_fit_below_the_words_in_every_language() {
        use crate::i18n::set_language;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for (w, h) in [(1280.0, 720.0), (1024.0, 768.0), (640.0, 360.0)] {
                let (s, line) = (crate::viewport_scale(w, h), key_line(w, h));
                for paused in [false, true] {
                    let hints = key_hints(Duet { sung: 2, paused }, MAX_PLAYERS);
                    let width = text.measure(&hints, FontSpec::body(18.0 * s), None).0;
                    assert!(width <= line.w - 36.0 * s, "{language:?} {w}x{h}: {hints}");
                }
                assert!(line.bottom() <= h);
                for (voices, large) in [(1, false), (1, true), (2, false), (2, true)] {
                    let stage = StageLayout::with_voices(2, voices, large, w, h);
                    let words = stage.storey(voices - 1).lyrics;
                    assert!(words.bottom() < line.y, "{voices} {large} {w}x{h}");
                }
            }
        }
        set_language(rsing_library::Language::default());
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
