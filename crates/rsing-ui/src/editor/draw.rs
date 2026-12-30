//! The picture of the editor. Where things are is decided in
//! [`layout`](super::layout).

use crate::inks::good;
use rsing_format::{EditLine, EditNote, NoteType, Part};
use rsing_pitch::{note_name, pitch_to_note};
use rsing_render::*;

use super::layout::{
    EditorLayout, Flag, NoteName, NumberLayout, Overview, PitchBar, Staff, Syllables, Target,
    VoiceLayout, STAR_FROM,
};
use super::state::number;
use super::{Command, Cursor, Editor, Grip, Level, Mode, Place};
use crate::i18n::{message, tr};
use crate::mic_test::mic_notice;
use crate::pointer::{Action, HitRegion};
use crate::starlight::{fit, label, panel, paragraph};
use crate::viewport_scale;

/// The buttons at the bottom, each with its icon.
pub const BUTTONS: [(Command, &str); 4] = [
    (Command::PlayLineSong, "play"),
    (Command::Undo, "undo"),
    (Command::Save, "save"),
    (Command::Help, "help"),
];

/// Everything that the screen shows.
pub struct EditorView<'a> {
    pub editor: &'a Editor,
    /// The file cannot be written. It is said all the time, because the edits
    /// would be in vain.
    pub locked: bool,
    /// The keys that help now; shown while there is no message.
    pub hint: &'a str,
    /// What is printed on the keys of the [`BUTTONS`].
    pub keys: &'a [String; BUTTONS.len()],
    /// A line that is too long for its field shows the part around this note
    /// and not around the selected one. So nothing moves under the pointer
    /// between the two clicks of a double click.
    pub still: Option<Place>,
    /// What the pointer would take, or what it holds.
    pub grip: Option<(Place, Grip)>,
    /// While a note is dragged, its place and the picture of its line.
    pub drag: Option<(Place, Staff)>,
    /// There is a picture of the video to show, see [`VideoPlace`].
    pub video: bool,
}

/// Where the video of the song belongs. It is no part of a draw list, so who
/// draws the list draws the picture between two parts of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoPlace {
    pub rect: Rect,
    /// The elements of the list from here on are in front of the video.
    pub above: usize,
}

/// Where to draw.
pub(super) struct Canvas<'a> {
    pub gpu: &'a Gpu,
    pub text: &'a mut TextRenderer,
    pub list: &'a mut DrawList,
    pub s: f32,
}

impl Canvas<'_> {
    /// One line of text whose box is centered on `y`. Returns its width.
    pub fn line(&mut self, content: &str, x: f32, y: f32, font: FontSpec, color: Color) -> f32 {
        let (_, height) = self.text.measure(content, font, None);
        let (device, queue) = (&self.gpu.device, &self.gpu.queue);
        let y = y - height / 2.0;
        let list = &mut *self.list;
        let size = (self.text).draw(device, queue, list, x, y, content, font, color, None);
        size.0
    }

    pub fn icon(&mut self, name: &str, x: f32, y: f32, size: f32, color: Color) {
        let rect = Rect::new(x, y - size / 2.0, size, size);
        draw_icon(self.list, name, rect, color);
    }

    /// A small sign with an icon, its right edge at `right`. Returns its left
    /// edge.
    fn chip(&mut self, icon: &str, content: &str, right: f32, y: f32, color: Color) -> f32 {
        let s = self.s;
        let font = FontSpec::body(13.0 * s);
        let width = badge_width(self.text, content, s);
        let (x, h) = (right - width, 24.0 * s);
        let top = y - h / 2.0;
        self.list
            .rrect(x, top, width, h, h / 2.0, color.with_alpha(0.16));
        self.list
            .rrect_stroke(x, top, width, h, h / 2.0, s, color.with_alpha(0.7));
        self.icon(icon, x + 10.0 * s, y, 13.0 * s, color);
        self.line(content, x + 28.0 * s, y, font, TEXT);
        x
    }
}

/// Draw the whole screen and say where a click does something, and where the
/// video has to be drawn if there is one.
#[allow(clippy::too_many_arguments)]
pub fn draw(
    view: &EditorView<'_>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) -> Option<VideoPlace> {
    let editor = view.editor;
    let duet = editor.doc().is_duet();
    let layout = EditorLayout::new(w, h, duet);
    let mut canvas = Canvas {
        gpu,
        text,
        list,
        s: layout.scale,
    };
    let c = &mut canvas;
    draw_song(c, view, &layout, hits);
    draw_note(c, view, &layout);
    let video = view.video.then(|| draw_video_frame(c, layout.video));
    if video.is_none() {
        draw_pitch(c, editor, layout.pitch);
    }
    let before = hits.len();
    for (voice, fields) in layout.voices().enumerate() {
        if voice != editor.voice() {
            hits.push(other_voice(voice, fields, layout.scale));
        }
        draw_staff(c, view, voice, fields, hits);
        draw_syllables(c, view, voice, fields, hits);
        draw_overview(c, view, voice, fields, hits);
    }
    if !editor.offers_notes() {
        hits.truncate(before);
    }
    let rest = draw_buttons(c, view, &layout, hits);
    draw_footer(c, view, rest);
    if view.drag.is_some() {
        // The pointer passes over other things now and means none of them.
        hits.clear();
    }
    video
}

/// The screen before the chart is there, and the reason if it cannot be edited.
/// Returns the place for a button.
#[allow(clippy::too_many_arguments)]
pub fn draw_waiting(
    title: &str,
    detail: &str,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
) -> Rect {
    let s = viewport_scale(w, h);
    let width = (820.0 * s).min(w * 0.9);
    let room = width - 80.0 * s;
    let body = FontSpec::body(19.0 * s);
    let long = text.measure(detail, body, Some(room)).1.min(h - 240.0 * s);
    let height = 190.0 * s + long;
    let rect = Rect::new((w - width) / 2.0, (h - height) / 2.0, width, height);
    panel(list, rect, s, ACCENT);
    let (x, y) = (rect.x + 40.0 * s, rect.y + 30.0 * s);
    let font = FontSpec::heading(30.0 * s);
    label(text, gpu, list, title, x, y, font, TEXT, room);
    let below = Rect::new(x, rect.y + 88.0 * s, room, long + 4.0 * s);
    paragraph(text, gpu, list, detail, below, body, TEXT_DIM);
    let button = 160.0 * s;
    let (left, top) = (rect.right() - 40.0 * s - button, rect.bottom() - 68.0 * s);
    Rect::new(left, top, button, 44.0 * s)
}

/// Title, artist and the numbers of the song.
fn draw_song(c: &mut Canvas, view: &EditorView, layout: &EditorLayout, hits: &mut Vec<HitRegion>) {
    let (editor, s, rect) = (view.editor, c.s, layout.song);
    let doc = editor.doc();
    panel(c.list, rect, s, ACCENT);
    let x = rect.x + 20.0 * s;
    let mut right = rect.right() - 16.0 * s;
    let y = rect.y + 27.0 * s;
    if view.locked {
        let text = tr("Cannot be saved");
        right = c.chip("cross", text, right, y, DANGER) - 8.0 * s;
    }
    if editor.unsaved() {
        right = c.chip("disc", tr("Not saved"), right, y, GOLD) - 8.0 * s;
    }
    let title = doc.tag("TITLE").unwrap_or_default();
    let font = FontSpec::heading(23.0 * s);
    let room = (right - x - 8.0 * s).max(60.0 * s);
    let (title, font) = fit(c.text, title, font, room, 0.7);
    c.line(&title, x, y, font, TEXT);
    let artist = doc.tag("ARTIST").unwrap_or_default();
    let room = rect.right() - x - 20.0 * s;
    let (artist, font) = fit(c.text, artist, FontSpec::body(15.0 * s), room, 0.8);
    c.line(&artist, x, rect.y + 53.0 * s, font, TEXT_DIM);

    let bpm = match editor.mode() {
        Mode::Bpm(typed) => typed.clone(),
        _ => number(doc.bpm()),
    };
    let gap = format!("{} ms", number(doc.gap_ms()));
    let video = format!("{} s", number(doc.video_gap()));
    use Command::*;
    let fields = [
        ("BPM", bpm, [BpmDown, BpmUp]),
        ("GAP", gap, [GapDown, GapUp]),
        ("VideoGap", video, [VideoGapDown, VideoGapUp]),
    ];
    for (i, ((name, value, steps), place)) in fields.iter().zip(layout.numbers()).enumerate() {
        let typed = i == 0 && matches!(editor.mode(), Mode::Bpm(_));
        if i == 0 {
            let action = Action::EditorCommand(EditBpm);
            let Rect { x, y, w, h } = place.value;
            let target = Rect::new(x - 8.0 * s, y, w + 8.0 * s, h);
            hits.push(HitRegion::new(target, action).rounded(9.0 * s));
        }
        // Fields keep a distance from the next one. The buttons have theirs.
        let w = place.value.w + 18.0 * s;
        let cell = Rect { w, ..place.value };
        draw_field(c, cell, name, value, typed);
        let offered = steps.iter().all(|step| editor.offers(*step));
        draw_steps(c, &place, *steps, offered, hits);
    }
}

/// The − and the + beside a number, as one small bar. `offered`: they do
/// something now.
fn draw_steps(
    c: &mut Canvas,
    place: &NumberLayout,
    steps: [Command; 2],
    offered: bool,
    hits: &mut Vec<HitRegion>,
) {
    let s = c.s;
    let bar = |rect: Rect| Rect {
        y: rect.y + 8.0 * s,
        h: rect.h - 16.0 * s,
        ..rect
    };
    let (less, more) = (bar(place.less), bar(place.more));
    let (x, y, w, h) = (less.x, less.y, more.right() - less.x, less.h);
    let radius = 8.0 * s;
    let start = c.list.items.len();
    c.list.rrect(x, y, w, h, radius, PANEL.lerp(ACCENT, 0.12));
    let edge = ACCENT.with_alpha(0.5);
    c.list.rrect_stroke(x, y, w, h, radius, 1.5 * s, edge);
    let line = s.max(1.0);
    let (top, high) = (y + 6.0 * s, h - 12.0 * s);
    c.list
        .rrect(more.x - line / 2.0, top, line, high, 0.0, edge);
    let (long, wide) = (12.0 * s, (2.0 * s).max(1.0));
    for (rect, step, plus) in [(less, steps[0], false), (more, steps[1], true)] {
        let (cx, cy) = rect.center();
        c.list
            .rrect(cx - long / 2.0, cy - wide / 2.0, long, wide, 0.0, TEXT);
        if plus {
            c.list
                .rrect(cx - wide / 2.0, cy - long / 2.0, wide, long, 0.0, TEXT);
        }
        let place = if plus { place.more } else { place.less };
        if offered {
            hits.push(HitRegion::new(place, Action::EditorStep(step)).rounded(radius));
        }
    }
    step_back(c.list, start, offered);
}

/// A small name above its value. `typed`: the value is being typed.
fn draw_field(c: &mut Canvas, cell: Rect, name: &str, value: &str, typed: bool) {
    let s = c.s;
    if typed {
        let (x, y) = (cell.x - 10.0 * s, cell.y - 2.0 * s);
        let (w, h) = (cell.w - 8.0 * s, cell.h + 4.0 * s);
        c.list.rrect(x, y, w, h, 9.0 * s, ACCENT.with_alpha(0.12));
        c.list.rrect_stroke(x, y, w, h, 9.0 * s, 2.0 * s, ACCENT);
    }
    let room = cell.w - 24.0 * s;
    let (name, font) = fit(c.text, name, FontSpec::body(12.5 * s), room, 0.8);
    c.line(&name, cell.x, cell.y + 11.0 * s, font, TEXT_DIM);
    let (value, font) = fit(c.text, value, FontSpec::heading(20.0 * s), room, 0.65);
    let y = cell.y + 33.0 * s;
    let width = c.line(&value, cell.x, y, font, TEXT);
    if typed {
        draw_caret(c.list, cell.x + width + 2.0 * s, y, 24.0 * s, s, ACCENT);
    }
}

fn draw_caret(list: &mut DrawList, x: f32, y: f32, height: f32, s: f32, color: Color) {
    let width = (2.0 * s).max(1.0);
    list.rrect(x, y - height / 2.0, width, height, 0.0, color);
}

/// A dark ground for the video, which fades in on it, and the edge around it.
fn draw_video_frame(c: &mut Canvas, rect: Rect) -> VideoPlace {
    let Rect { x, y, w, h } = rect;
    c.list.rrect(x, y, w, h, 0.0, SCRIM);
    let above = c.list.items.len();
    let edge = c.s.max(1.0);
    c.list.rrect_stroke(x, y, w, h, 0.0, edge, PANEL_BORDER);
    VideoPlace { rect, above }
}

/// The numbers of the selected note, and what else it is.
fn draw_note(c: &mut Canvas, view: &EditorView, layout: &EditorLayout) {
    let (editor, s, rect) = (view.editor, c.s, layout.note);
    let place = editor.place();
    let (line, note) = selected(editor, place.voice);
    panel(c.list, rect, s, ACCENT2);
    let x = rect.x + 20.0 * s;
    let pitch = pitch_text(note.pitch);
    let word = note.text.trim();
    // Nothing is in front of the first line.
    let first = place.cursor.line == 0;
    let line_break = if first {
        "–".to_string()
    } else {
        line.start.to_string()
    };
    let fields = [
        (tr("Start"), note.start.to_string()),
        (tr("Length"), note.length.to_string()),
        (tr("Pitch"), pitch),
        (tr("Line break"), line_break),
        (tr("Text"), word.to_string()),
    ];
    for ((name, value), cell) in fields.iter().zip(layout.note_fields(view.video)) {
        draw_field(c, cell, name, value, false);
    }

    let mut badges: Vec<(&str, &str, Color)> = Vec::new();
    match note.kind {
        NoteType::Normal => {}
        NoteType::Golden => badges.push(("star", tr("Golden note"), GOLD)),
        NoteType::Freestyle => badges.push(("mic", tr("Freestyle"), TEXT_DIM)),
        NoteType::Rap => badges.push(("music_note", tr("Rap"), INFO)),
        NoteType::RapGolden => badges.push(("star", tr("Golden rap"), GOLD)),
    }
    if editor.preview() == Some(place) {
        badges.push(("play", tr("Preview starts"), ACCENT2));
    }
    let (from, to) = editor.medley();
    if from == Some(place) {
        badges.push(("arrow_right", tr("Medley starts"), ACCENT2));
    }
    if to == Some(place) {
        badges.push(("arrow_left", tr("Medley ends"), ACCENT2));
    }
    if editor.marked() == Some((place.voice, place.cursor.line)) {
        badges.push(("check", tr("Line marked"), ACCENT));
    }
    let y = rect.y + 112.0 * s;
    let right = if view.video {
        layout.video.x - 8.0 * s
    } else {
        rect.right() - 16.0 * s
    };
    let mut texts: Vec<&str> = badges.iter().map(|(_, text, _)| *text).collect();
    c.s = fit_badges(c.text, &mut texts, right - x, s);
    let mut left = x;
    for ((icon, _, color), text) in badges.into_iter().zip(texts) {
        let width = badge_width(c.text, text, c.s);
        c.chip(icon, text, left + width, y, color);
        left += width + 8.0 * c.s;
    }
    c.s = s;
}

/// The width of a sign. Without a text it is only its icon.
fn badge_width(text: &mut TextRenderer, content: &str, s: f32) -> f32 {
    if content.is_empty() {
        return 33.0 * s;
    }
    text.measure(content, FontSpec::body(13.0 * s), None).0 + 38.0 * s
}

/// The scale at which all signs of a note stand in `room`. They become a quarter
/// smaller at most; then the last ones lose their texts, which the flags at the
/// note say as well.
fn fit_badges(text: &mut TextRenderer, badges: &mut [&str], room: f32, s: f32) -> f32 {
    let smallest = 0.75 * s;
    let needed = |text: &mut TextRenderer, badges: &[&str], s: f32| {
        let widths = badges
            .iter()
            .map(|badge| badge_width(text, badge, s) + 8.0 * s);
        widths.sum::<f32>() - 8.0 * s
    };
    for last in (0..badges.len()).rev() {
        if needed(text, badges, smallest) <= room {
            break;
        }
        badges[last] = "";
    }
    // Letters of another size are not exactly as much wider.
    let mut scale = s;
    while scale > smallest && needed(text, badges, scale) > room {
        scale = (scale - 0.02 * s).max(smallest);
    }
    scale
}

/// The number of a pitch in the file and its name.
fn pitch_text(pitch: i32) -> String {
    format!("{pitch} ({})", pitch_to_note(f64::from(pitch)))
}

/// What is sung, with its number and on a bar of semitones. In silence the last
/// pitch stays, but it is dim. The small marks are the selected note in every
/// octave, because the octave does not matter.
fn draw_pitch(c: &mut Canvas, editor: &Editor, rect: Rect) {
    let s = c.s;
    let y = rect.centery();
    let problem = mic_notice(editor.mic());
    let icon = 18.0 * s;
    let color = if editor.records() {
        let d = rect.h;
        let x = rect.x + (icon - d) / 2.0;
        c.list.circle(x, y - d / 2.0, d, DANGER);
        PANEL
    } else if problem.is_some() {
        DANGER
    } else {
        TEXT_DIM
    };
    c.icon("mic", rect.x, y, icon, color);

    let sings = editor.sings();
    let sung = editor.pitch().map(|pitch| pitch.round() as i32);
    let name = sung.map_or("–".to_string(), pitch_text);
    let left = rect.x + icon + 12.0 * s;
    let (name, font) = fit(c.text, &name, FontSpec::heading(17.0 * s), 82.0 * s, 0.7);
    c.line(&name, left, y, font, if sings { TEXT } else { TEXT_DIM });

    let left = left + 90.0 * s;
    let room = Rect::new(left, rect.y, rect.right() - left, rect.h);
    if let Some(problem) = problem {
        let font = FontSpec::body(16.0 * s);
        let (problem, font) = fit(c.text, tr(problem), font, room.w, 0.7);
        c.line(&problem, room.x, y, font, TEXT);
        return;
    }
    let bar = PitchBar::new(Rect::new(room.x, room.y + 4.0 * s, room.w, 14.0 * s));
    for pitch in PitchBar::PITCHES {
        let Rect { x, y, w, h } = bar.place(pitch);
        let octave = pitch.rem_euclid(12) == 0;
        let color = TEXT.with_alpha(if octave { 0.34 } else { 0.14 });
        c.list.rrect(x, y, w, h, 2.0 * s, color);
    }
    let note = selected(editor, editor.voice()).1;
    for pitch in PitchBar::octaves(note.pitch) {
        let Rect { x, w, .. } = bar.place(pitch);
        let (y, h) = (bar.rect.bottom() + 3.0 * s, 4.0 * s);
        c.list.rrect(x, y, w, h, 1.0 * s, ACCENT);
    }
    if let Some(pitch) = sung {
        let Rect { x, y, w, h } = bar.place(pitch);
        let out = 2.0 * s;
        let (x, y, w, h) = (x - out, y - out, w + 2.0 * out, h + 2.0 * out);
        if sings {
            c.list.glow_rrect(x, y, w, h, 3.0 * s, SUNG, 1.0);
            c.list.rrect(x, y, w, h, 3.0 * s, SUNG);
        } else {
            c.list.rrect_stroke(x, y, w, h, 3.0 * s, 2.0 * s, SUNG);
        }
    }
}

/// The voice of the author, on the bar and behind the notes. The mint of the
/// fourth player stays apart from the blue and the red of the notes and from the
/// golden ones in every theme.
const SUNG: Color = PLAYER_COLORS[3];

/// What was sung for this line. It lies behind the notes, which let a part of
/// it through: a voice that hits a note must be seen as well.
fn draw_track(c: &mut Canvas, staff: &Staff, sung: &[(i64, f64)], over: bool) {
    let color = on_dark(SUNG);
    let color = if over {
        color.lerp(ON_SCRIM, 0.4).with_alpha(0.55)
    } else {
        color.lerp(SCRIM, 0.35)
    };
    let bars = staff.track(sung);
    for bar in &bars {
        c.list.rrect(bar.x, bar.y, bar.w, bar.h, 0.0, color);
    }
    if over {
        return;
    }
    // One voice, not many: beats without a pause between them are tied. Where
    // the other octave is nearer the voice did not jump.
    let width = (2.0 * c.s).max(1.0);
    for (i, pair) in sung.windows(2).enumerate() {
        let tied = pair[1].0 == pair[0].0 + 1 && (pair[1].1 - pair[0].1).abs() < 6.0;
        if tied {
            let (from, to) = (bars[i].centery(), bars[i + 1].centery());
            let (y, h) = (from.min(to), (from - to).abs());
            let x = bars[i + 1].x - width / 2.0;
            c.list.rrect(x, y, width, h, 0.0, color);
        }
    }
}

/// The line and the note at the cursor of a voice.
fn selected(editor: &Editor, voice: usize) -> (&EditLine, &EditNote) {
    let Cursor { line, note } = editor.cursor(voice);
    let line = &editor.doc().voices[voice].lines[line];
    (line, &line.notes[note])
}

/// A theme color on the dark fields. The light themes have accents for light
/// surfaces, which are too dull there.
fn on_dark(color: Color) -> Color {
    color.lerp(ON_SCRIM, 0.3)
}

/// The selected note is on. Between the break of a line and its first note
/// nothing is, and the song only says where it will go on.
fn is_on(editor: &Editor, voice: usize) -> bool {
    let waits = editor.playing().is_some_and(|playing| playing.waits());
    voice == editor.voice() && !waits
}

/// Where the song is, over everything else. Its dark edges can be seen on bright
/// ground.
fn draw_now(c: &mut Canvas, x: f32, rect: Rect) {
    let width = (2.0 * c.s).max(1.0);
    let edge = c.s.max(1.0);
    for (more, color) in [(edge, SCRIM.with_alpha(0.7)), (0.0, ON_SCRIM)] {
        let w = width + 2.0 * more;
        c.list.rrect(x - w / 2.0, rect.y, w, rect.h, 0.0, color);
    }
}

/// The voice that is not edited is there, but it steps back. So do buttons that
/// do nothing now.
fn step_back(list: &mut DrawList, start: usize, active: bool) {
    if !active {
        list.present_since(start, [0.0, 0.0], 0.65);
    }
}

/// A dark field, as the notes have it in the game.
fn draw_field_back(c: &mut Canvas, rect: Rect, radius: f32, border: Option<Color>) {
    let Rect { x, y, w, h } = rect;
    let (top, bottom) = (SCRIM.with_alpha(0.93), SCRIM.with_alpha(0.87));
    c.list.gradient(x, y, w, h, radius, top, bottom, false);
    if let Some(color) = border {
        c.list.rrect_stroke(x, y, w, h, radius, 2.0 * c.s, color);
    }
}

/// Where nothing else is, a click into the fields of the other voice changes to
/// it. What comes later lies above this and gets its clicks.
fn other_voice(voice: usize, fields: &VoiceLayout, s: f32) -> HitRegion {
    let (staff, lyrics) = (fields.staff, fields.lyrics);
    let y = staff.y.min(lyrics.y);
    let h = staff.bottom().max(lyrics.bottom()) - y;
    let command = [Command::GoToVoice1, Command::GoToVoice2][voice.min(1)];
    let action = Action::EditorCommand(command);
    HitRegion::new(Rect { y, h, ..staff }, action).rounded(16.0 * s)
}

fn voice_color(editor: &Editor, voice: usize) -> Option<Color> {
    let duet = editor.doc().is_duet();
    duet.then(|| PLAYER_COLORS[voice % PLAYER_COLORS.len()])
}

/// The notes of the line at the cursor.
fn draw_staff(
    c: &mut Canvas,
    view: &EditorView,
    voice: usize,
    fields: &VoiceLayout,
    hits: &mut Vec<HitRegion>,
) {
    let (editor, s) = (view.editor, c.s);
    let doc = editor.doc();
    let (line, _) = selected(editor, voice);
    let cursor = editor.cursor(voice);
    let active = voice == editor.voice();
    let rect = fields.staff;
    let held = view.drag.filter(|(place, _)| place.voice == voice);
    let staff = held.map_or_else(|| Staff::new(line, rect, s), |(_, staff)| staff);
    let tint = voice_color(editor, voice);
    draw_field_back(c, rect, 16.0 * s, tint.filter(|_| active));
    let start = c.list.items.len();

    let (top, bottom) = (rect.y + 4.0 * s, rect.bottom() - 4.0 * s);
    let whole = |name| doc.tag(name).and_then(|value| value.trim().parse().ok());
    let resolution = whole("RESOLUTION").filter(|beats| (1..=64).contains(beats));
    let beats = staff.beats(resolution.unwrap_or(4), whole("NOTESGAP").unwrap_or(0));
    for (x, strong) in beats {
        let color = ON_SCRIM.with_alpha(if strong { 0.20 } else { 0.07 });
        let width = if strong { 1.5 * s } else { s }.max(1.0);
        c.list.line(x, top, x, bottom, width, color);
    }
    let (left, right) = (rect.x + 4.0 * s, rect.right() - 4.0 * s);
    let pitches = staff.pitches();
    for (pitch, octave) in pitches.iter().copied() {
        let y = staff.y(pitch as f32);
        let color = ON_SCRIM.with_alpha(if octave { 0.16 } else { 0.05 });
        c.list.line(left, y, right, y, s.max(1.0), color);
    }
    for (pitch, _) in pitches.into_iter().filter(|(_, octave)| *octave) {
        let name = pitch_to_note(pitch as f64);
        let y = staff.y(pitch as f32) - 8.0 * s;
        let font = FontSpec::body(11.5 * s);
        c.line(&name, rect.x + 9.0 * s, y, font, ON_SCRIM.with_alpha(0.75));
    }

    let sung = editor.recorded(voice, cursor.line);
    draw_track(c, &staff, &sung, false);

    let bars: Vec<Rect> = line.notes.iter().map(|note| staff.note(note)).collect();
    let bar = bars[cursor.note];
    // The place of the cursor in the time, also for very short notes.
    let band = Rect::new(bar.x, rect.y + 2.0 * s, bar.w, rect.h - 4.0 * s);
    let on = is_on(editor, voice);
    let light = on_dark(ACCENT).with_alpha(if on { 0.16 } else { 0.08 });
    c.list.rrect(band.x, band.y, band.w, band.h, 0.0, light);
    // The notes come later, so no flag can hide one.
    let flags = draw_flags(c, view, voice, &staff, &bars);
    let normal = tint.unwrap_or(INFO).lerp(BORDER, 0.25);
    for i in Staff::order(line) {
        let (note, bar) = (&line.notes[i], bars[i]);
        if note.length <= 0 {
            let edge = 1.5 * s;
            let (w, h) = (bar.w + 2.0 * edge, bar.h + 2.0 * edge);
            c.list
                .rrect(bar.x - edge, bar.y - edge, w, h, 3.0 * s, SCRIM);
        }
        draw_bar(c.list, note.kind, bar, normal, s);
    }
    draw_track(c, &staff, &sung, true);
    let frame = if on {
        on_dark(ACCENT)
    } else if active {
        // Nothing is sung there yet.
        ON_SCRIM.with_alpha(0.55)
    } else {
        ON_SCRIM
    };
    draw_selection(c, line.notes[cursor.note].kind, bar, on, frame);
    let taken = view.grip.filter(|(place, _)| {
        let Cursor { line, note } = place.cursor;
        place.voice == voice && line == cursor.line && note < bars.len()
    });
    if let Some((place, grip)) = taken {
        draw_grip(c, bars[place.cursor.note], grip);
    }
    draw_names(c, &staff, line, &flags, cursor.note);
    if let Some(x) = editor.heard_beat().and_then(|beat| staff.now(beat)) {
        draw_now(c, x, rect);
    }
    c.list.clip_since(start, rect);
    step_back(c.list, start, active);

    let place = |note| Place {
        voice,
        cursor: Cursor { note, ..cursor },
    };
    let targets = staff.targets(line);
    for i in Staff::order(line) {
        let action = Action::Editor(Target::Note(place(i)));
        hits.push(HitRegion::new(targets[i], action).rounded(8.0 * s));
    }
}

/// Which pitch each note has. The octave stands at the left edge.
fn draw_names(c: &mut Canvas, staff: &Staff, line: &EditLine, taken: &[Rect], selected: usize) {
    let s = c.s;
    let font = FontSpec::body(12.5 * s);
    let named = |note: &EditNote| note_name(i64::from(note.pitch));
    let sizes: Vec<[f32; 2]> = line
        .notes
        .iter()
        .map(|note| [c.text.measure(named(note), font, None).0, 15.0 * s])
        .collect();
    let names = staff.names(line, &sizes, taken, selected);
    for (i, (note, name)) in line.notes.iter().zip(names).enumerate() {
        let Some(NoteName { rect, inside }) = name else {
            continue;
        };
        if !inside {
            // What is sung may lie there, and the lines of the pitches do.
            let plate = SCRIM.with_alpha(if i == selected { 0.9 } else { 0.6 });
            let (x, w) = (rect.x - 2.0 * s, rect.w + 4.0 * s);
            c.list.rrect(x, rect.y, w, rect.h, 4.0 * s, plate);
        }
        let ink = if inside { SCRIM } else { ON_SCRIM };
        c.line(named(note), rect.x, rect.centery(), font, ink);
    }
}

/// A note in the look of the game: golden with a star, freestyle as a slim
/// outline, rap in blocks.
fn draw_bar(list: &mut DrawList, kind: NoteType, bar: Rect, normal: Color, s: f32) {
    if !kind.scored() {
        let (y, h) = (bar.y + bar.h / 4.0, bar.h / 2.0);
        let color = ON_SCRIM.with_alpha(0.85);
        list.rrect(bar.x, y, bar.w, h, h / 2.0, ON_SCRIM.with_alpha(0.14));
        list.rrect_stroke(bar.x, y, bar.w, h, h / 2.0, 1.5 * s, color);
        return;
    }
    let base = if kind.golden() { GOLD } else { normal };
    let end = base.lerp(SCRIM, 0.18);
    let radius = if kind.rap() { 2.0 * s } else { 6.0 * s }.min(bar.w / 2.0);
    let gap = 3.0 * s;
    let count = if kind.rap() {
        ((bar.w + gap) / (11.0 * s)).floor().max(1.0)
    } else {
        1.0
    };
    let block = (bar.w + gap) / count;
    for i in 0..count as usize {
        let x = bar.x + i as f32 * block;
        list.gradient(x, bar.y, block - gap, bar.h, radius, base, end, false);
    }
    if kind.golden() && bar.w > STAR_FROM * s {
        let d = (bar.h * 0.62).min(14.0 * s);
        // Rap shows through between its blocks, so the star gets a plate there.
        let x = bar.x + 6.0 * s;
        let icon = Rect::new(x, bar.y + (bar.h - d) / 2.0, d, d);
        if kind.rap() {
            list.circle(icon.x - 2.0 * s, icon.y - 2.0 * s, d + 4.0 * s, GOLD);
        }
        draw_icon(list, "star", icon, SCRIM.with_alpha(0.78));
    }
}

/// The frame of the selected note and a pointer above it. The kind of the note
/// keeps its color. `on`: see [`is_on`].
fn draw_selection(c: &mut Canvas, kind: NoteType, bar: Rect, on: bool, color: Color) {
    let s = c.s;
    let out = 3.0 * s;
    let (x, y) = (bar.x - out, bar.y - out);
    let (w, h) = (bar.w + 2.0 * out, bar.h + 2.0 * out);
    let radius = if kind.rap() { 4.0 * s } else { 9.0 * s };
    if on {
        c.list.glow_rrect(x, y, w, h, radius, ACCENT, 1.0);
    }
    c.list.rrect_stroke(x, y, w, h, radius, 3.0 * s, color);
    if on {
        let (cx, tip) = (bar.x + bar.w / 2.0, y - 4.0 * s);
        let size = 6.0 * s;
        let (left, right) = ((cx - size, tip - size), (cx + size, tip - size));
        c.list.tri(left, right, (cx, tip), color);
    }
}

/// The end of a note that the pointer takes. It has to be seen: between two
/// notes it may belong to either of them.
fn draw_grip(c: &mut Canvas, bar: Rect, grip: Grip) {
    let s = c.s;
    let x = match grip {
        Grip::Whole => return,
        Grip::Start => bar.x,
        Grip::End => bar.right(),
    };
    let (w, h) = (5.0 * s, bar.h + 14.0 * s);
    let (x, y) = (x - w / 2.0, bar.centery() - h / 2.0);
    let edge = 1.5 * s;
    let (wide, high) = (w + 2.0 * edge, h + 2.0 * edge);
    c.list
        .rrect(x - edge, y - edge, wide, high, wide / 2.0, SCRIM);
    c.list.rrect(x, y, w, h, w / 2.0, ON_SCRIM);
}

/// Where the preview and the medley begin and end, as flags. Returns their places.
fn draw_flags(
    c: &mut Canvas,
    view: &EditorView,
    voice: usize,
    staff: &Staff,
    bars: &[Rect],
) -> Vec<Rect> {
    let (editor, s) = (view.editor, c.s);
    let (from, to) = editor.medley();
    let flags = [
        (editor.preview(), tr("Preview"), false),
        (from, tr("Medley"), false),
        (to, tr("Medley"), true),
    ];
    let line = editor.cursor(voice).line;
    let font = FontSpec::body(12.0 * s);
    let flags = flags.into_iter().filter_map(|(place, name, end)| {
        let place = place.filter(|place| place.voice == voice && place.cursor.line == line)?;
        let bar = *bars.get(place.cursor.note)?;
        let width = c.text.measure(name, font, None).0 + 28.0 * s;
        let x = if end { bar.right() } else { bar.x };
        Some((name, end, bar, (x, end, width)))
    });
    let flags: Vec<_> = flags.collect();
    let wanted: Vec<_> = flags.iter().map(|flag| flag.3).collect();
    let color = on_dark(ACCENT2);
    let places = staff.flags(bars, &wanted);
    for ((name, end, bar, _), flag) in flags.iter().zip(&places) {
        let Flag { rect, x } = *flag;
        let from = bar.y.min(rect.y);
        let to = bar.bottom().max(rect.bottom());
        c.list.line(x, from, x, to, 2.0 * s, color);
        c.list.rrect(rect.x, rect.y, rect.w, rect.h, 3.0 * s, color);
        // The arrow points into the part that is meant, on whatever side of the
        // pole the flag is.
        let icon = if *end { "arrow_left" } else { "arrow_right" };
        let y = rect.centery();
        c.icon(icon, rect.x + 6.0 * s, y, 11.0 * s, SCRIM);
        c.line(name, rect.x + 21.0 * s, y, font, SCRIM);
    }
    places.into_iter().map(|flag| flag.rect).collect()
}

/// The marks of the song on the timeline: a pin where the preview starts, and
/// brackets around the medley. One that is missing is not set.
fn draw_marks(c: &mut Canvas, overview: &Overview, preview: Option<f64>, medley: [Option<f64>; 2]) {
    let (s, rect) = (c.s, overview.rect);
    let color = on_dark(ACCENT2);
    // A dark edge keeps them apart from the lines of the song and the current one.
    let edge = 1.5 * s;
    for (beat, inwards) in medley.into_iter().zip([1.0, -1.0]) {
        let Some(x) = beat.map(|beat| overview.mark(beat)) else {
            continue;
        };
        let (width, arm) = (3.0 * s, 8.0 * s);
        let (y, h) = (rect.y - 4.0 * s, rect.h + 8.0 * s);
        // The pole stands inside of the part, the arms point into it.
        let bar = |from: f32, y: f32, w: f32, h: f32| {
            let x = if inwards > 0.0 {
                x + from
            } else {
                x - from - w
            };
            Rect::new(x, y, w, h)
        };
        let parts = [
            bar(0.0, y, width, h),
            bar(0.0, y, arm, width),
            bar(0.0, y + h - width, arm, width),
        ];
        for r in parts {
            let (w, h) = (r.w + 2.0 * edge, r.h + 2.0 * edge);
            c.list.rrect(r.x - edge, r.y - edge, w, h, 0.0, SCRIM);
        }
        for r in parts {
            c.list.rrect(r.x, r.y, r.w, r.h, 0.0, color);
        }
    }
    if let Some(x) = preview.map(|beat| overview.mark(beat)) {
        let (top, size) = (rect.y - 9.0 * s, 7.0 * s);
        let pin = |c: &mut Canvas, more: f32, color: Color| {
            let (y, half) = (top - more, size + 1.5 * more);
            let tip = top + 1.5 * size + 1.5 * more;
            c.list.tri((x - half, y), (x + half, y), (x, tip), color);
            let width = 2.0 * s + 2.0 * more;
            let h = rect.bottom() + more - tip;
            c.list.rrect(
                x - width / 2.0,
                tip - 2.0 * s,
                width,
                h + 2.0 * s,
                0.0,
                color,
            );
        };
        pin(c, edge, SCRIM);
        pin(c, 0.0, color);
    }
}

/// All lines of a voice, with the current one.
fn draw_overview(
    c: &mut Canvas,
    view: &EditorView,
    voice: usize,
    fields: &VoiceLayout,
    hits: &mut Vec<HitRegion>,
) {
    let (editor, s) = (view.editor, c.s);
    let doc = editor.doc();
    let rect = fields.overview;
    let overview = Overview::new(doc, rect, s);
    let current = editor.cursor(voice).line;
    let active = voice == editor.voice();
    let radius = 4.0 * s;
    c.list.rrect(
        rect.x,
        rect.y,
        rect.w,
        rect.h,
        radius,
        SCRIM.with_alpha(0.87),
    );
    let inner = |bar: Rect| Rect {
        y: bar.y + 3.0 * s,
        h: bar.h - 6.0 * s,
        ..bar
    };
    let marks = editor.marks();
    if let [Some(from), Some(to)] = marks.medley {
        // The part that a medley plays, under all lines.
        let (from, to) = (overview.mark(from), overview.mark(to));
        let color = on_dark(ACCENT2).with_alpha(0.35);
        if from < to {
            c.list.rrect(from, rect.y, to - from, rect.h, 0.0, color);
        }
    }
    let color = voice_color(editor, voice).unwrap_or(ON_SCRIM);
    let dim = if active { 0.42 } else { 0.35 };
    for (i, line) in doc.voices[voice].lines.iter().enumerate() {
        let Some(bar) = overview.line(line).map(inner) else {
            continue;
        };
        if i != current {
            let radius = (2.0 * s).min(bar.w / 2.0);
            let color = color.with_alpha(dim);
            c.list.rrect(bar.x, bar.y, bar.w, bar.h, radius, color);
        }
        if editor.marked() == Some((voice, i)) {
            let (y, w) = (rect.bottom() - 3.0 * s, bar.w.max(3.0 * s));
            c.list.rrect(bar.x, y, w, 3.0 * s, 0.0, on_dark(ACCENT));
        }
    }
    if let Some(bar) = overview.line(&doc.voices[voice].lines[current]) {
        let w = bar.w.max(4.0 * s);
        let color = if active {
            on_dark(ACCENT)
        } else {
            ON_SCRIM.with_alpha(0.8)
        };
        let radius = 2.0 * s;
        let bar = Rect::new(bar.x, rect.y - s, w, rect.h + 2.0 * s);
        c.list.rrect(bar.x, bar.y, bar.w, bar.h, radius, color);
        // The selected note is dark in it.
        let note = overview.note(bar, selected(editor, voice).1);
        let (y, h) = (note.y + 3.0 * s, note.h - 6.0 * s);
        c.list.rrect(note.x, y, note.w, h, 0.0, SCRIM);
    }
    let here = editor.preview().is_some_and(|place| place.voice == voice);
    draw_marks(c, &overview, marks.preview.filter(|_| here), marks.medley);
    if let Some(x) = editor.heard_beat().and_then(|beat| overview.now(beat)) {
        let (y, h) = (rect.y - 2.0 * s, rect.h + 4.0 * s);
        draw_now(c, x, Rect { y, h, ..rect });
    }
    for (line, target) in overview.targets(&doc.voices[voice]) {
        let action = Action::Editor(Target::Line { voice, line });
        let room = 6.0 * s;
        let target = Rect {
            y: target.y - room / 2.0,
            h: target.h + room,
            ..target
        };
        hits.push(HitRegion::new(target, action).rounded(radius));
    }
}

/// The spaces of a syllable, which say where words begin, and its text.
fn parts(text: &str) -> (usize, &str, usize) {
    let word = text.trim_matches(' ');
    if word.is_empty() {
        return (text.len(), "", 0);
    }
    let before = text.len() - text.trim_start_matches(' ').len();
    (before, word, text.len() - before - word.len())
}

/// What a voice of a duet is called, and its color.
struct Name {
    text: String,
    font: FontSpec,
    color: Color,
}

impl Name {
    fn of(c: &mut Canvas, editor: &Editor, voice: usize, room: f32) -> Option<Self> {
        let color = voice_color(editor, voice)?;
        let singer = editor.doc().singer(Part::ALL[voice.min(1)]);
        let number = message("Part {n}", &[("n", (voice + 1).to_string())]);
        let text = singer.map_or(number.clone(), |name| {
            message(
                "{part}: {name}",
                &[("part", number), ("name", name.to_string())],
            )
        });
        let (text, font) = fit(c.text, &text, FontSpec::body(13.0 * c.s), room, 0.8);
        Some(Self { text, font, color })
    }

    /// With the dot in front of it.
    fn width(&self, c: &mut Canvas) -> f32 {
        14.0 * c.s + c.text.measure(&self.text, self.font, None).0
    }

    fn draw(&self, c: &mut Canvas, x: f32, y: f32) {
        let d = 8.0 * c.s;
        c.list.circle(x, y - d / 2.0, d, self.color);
        c.line(&self.text, x + 14.0 * c.s, y, self.font, ON_SCRIM);
    }
}

/// The syllables of the line, the selected one on a bright field. In a duet the
/// name of the voice stands beside them, because in the field of the notes it
/// would lie on some of them.
fn draw_syllables(
    c: &mut Canvas,
    view: &EditorView,
    voice: usize,
    fields: &VoiceLayout,
    hits: &mut Vec<HitRegion>,
) {
    let (editor, s) = (view.editor, c.s);
    let (line, _) = selected(editor, voice);
    let cursor = editor.cursor(voice);
    let active = voice == editor.voice();
    let on = is_on(editor, voice);
    let typing = active && *editor.mode() == Mode::Text;
    let rect = fields.lyrics;
    draw_field_back(c, rect, 12.0 * s, typing.then_some(ACCENT));

    let name = Name::of(c, editor, voice, 0.3 * rect.w);
    let width = name.as_ref().map(|name| name.width(c));
    let (mut room, name_x) = fields.syllables(width, s);
    let mut font = FontSpec::heading((rect.h * 0.46).min(36.0 * s));
    // A word needs its room even without letters, and typed text its caret.
    let mut measured = |font: FontSpec| {
        let letter = font.size;
        let space = c.text.measure("a a", font, None).0 - c.text.measure("aa", font, None).0;
        let space = space.max(0.2 * letter);
        let widths: Vec<(f32, f32)> = line
            .notes
            .iter()
            .map(|note| {
                let (before, word, after) = parts(&note.text);
                let word = if word.is_empty() {
                    0.35 * letter
                } else {
                    c.text.measure(word, font, None).0
                };
                let width = word + (before + after) as f32 * space + 0.12 * letter;
                (width, before as f32 * space + 0.06 * letter)
            })
            .collect();
        (widths, space)
    };
    let (mut widths, mut space) = measured(font);
    let total: f32 = widths.iter().map(|(width, _)| width).sum();
    if total > room.w {
        font.size = (font.size * room.w / total).max(font.size * 0.62);
        (widths, space) = measured(font);
    }
    let all: Vec<f32> = widths.iter().map(|(width, _)| *width).collect();
    let wide = all.iter().sum::<f32>() > room.w;
    if wide {
        // Room for the arrows that say where the line goes on.
        room = Rect::new(room.x + 14.0 * s, room.y, room.w - 28.0 * s, room.h);
    }
    let still = view
        .still
        .filter(|place| (place.voice, place.cursor.line) == (voice, cursor.line));
    let middle = still.map_or(cursor.note, |place| place.cursor.note);
    let syllables = Syllables::new(&all, room, rect.centerx(), middle);

    let mut middle = rect.y + rect.h * 0.46;
    if rect.h < 50.0 * s {
        middle = rect.y + rect.h * 0.45;
    }
    let below = middle + font.size * 0.68;
    let start = c.list.items.len();
    for (i, note) in line.notes.iter().enumerate() {
        let ((x, width), (_, indent)) = (syllables.cells[i], widths[i]);
        let (before, word, after) = parts(&note.text);
        let here = i == cursor.note;
        // The field covers the letters, not the spaces beside them.
        let from = x + indent - 0.06 * font.size;
        let to = x + width - after as f32 * space;
        let color = if here {
            let (y, h) = (middle - font.size * 0.62, font.size * 1.24);
            let field = if on {
                on_dark(ACCENT)
            } else {
                ON_SCRIM.with_alpha(0.3)
            };
            let (from, wide) = (from - 2.0 * s, to - from + 4.0 * s);
            c.list.rrect(from, y, wide, h, 6.0 * s, field);
            if on {
                SCRIM
            } else {
                ON_SCRIM
            }
        } else {
            ON_SCRIM
        };
        let tied = word == "~";
        let color = if tied && !here {
            color.with_alpha(0.6)
        } else {
            color
        };
        if !word.is_empty() {
            c.line(word, x + indent, middle, font, color);
        }
        // What kind of note it is, again without relying on the color.
        let under = Rect::new(from, below, (to - from - 2.0 * s).max(2.0 * s), 3.0 * s);
        draw_underline(c.list, note.kind, under, s);
        if typing {
            let dots =
                |from: f32, count: usize| (0..count).map(move |k| from + (k as f32 + 0.5) * space);
            for x in dots(x, before).chain(dots(to, after)) {
                let d = 4.0 * s;
                c.list
                    .circle(x - d / 2.0, middle - d / 2.0, d, on_dark(ACCENT2));
            }
        }
        if typing && here {
            // Behind everything, spaces included: there the typed text goes on.
            let end = x + width - 0.04 * font.size;
            let color = if after > 0 || word.is_empty() {
                ON_SCRIM
            } else {
                SCRIM
            };
            draw_caret(c.list, end - 2.0 * s, middle, font.size * 1.1, s, color);
        }
    }
    if wide {
        c.list.clip_since(start, room);
        let first = syllables.cells.first().map_or(0.0, |cell| cell.0);
        let last = syllables.cells.last().map_or(0.0, |cell| cell.0 + cell.1);
        let color = ON_SCRIM.with_alpha(0.8);
        if first < room.x - 0.5 {
            c.icon("arrow_left", rect.x + 10.0 * s, middle, 14.0 * s, color);
        }
        if last > room.right() + 0.5 {
            let x = room.right() + 8.0 * s;
            c.icon("arrow_right", x, middle, 14.0 * s, color);
        }
    }
    if let Some(name) = name {
        name.draw(c, name_x, middle);
    }
    step_back(c.list, start, active);

    for (note, (x, width)) in syllables.cells.iter().enumerate() {
        let (left, right) = (x.max(room.x), (x + width).min(room.right()));
        if right - left < 4.0 * s {
            continue;
        }
        let place = Place {
            voice,
            cursor: Cursor { note, ..cursor },
        };
        let target = Rect::new(left, room.y, right - left, room.h);
        let action = Action::Editor(Target::Syllable(place));
        hits.push(HitRegion::new(target, action).rounded(6.0 * s));
    }
}

/// Normal notes have a quiet line, golden ones a golden one, freestyle dots and
/// rap dashes.
fn draw_underline(list: &mut DrawList, kind: NoteType, rect: Rect, s: f32) {
    let color = if kind.golden() {
        GOLD
    } else {
        ON_SCRIM.with_alpha(0.35)
    };
    let step = match kind {
        NoteType::Normal | NoteType::Golden => {
            list.rrect(rect.x, rect.y, rect.w, rect.h, rect.h / 2.0, color);
            return;
        }
        NoteType::Freestyle => 6.0 * s,
        NoteType::Rap | NoteType::RapGolden => 11.0 * s,
    };
    let bright = if kind.golden() {
        GOLD
    } else {
        ON_SCRIM.with_alpha(0.75)
    };
    let mark = step - 3.0 * s;
    let count = ((rect.w + 3.0 * s) / step).floor().max(1.0);
    for i in 0..count as usize {
        let x = rect.x + i as f32 * step;
        list.rrect(x, rect.y, mark, rect.h, rect.h / 2.0, bright);
    }
}

/// The icon and the color of a message.
pub(super) fn sign(level: Level) -> (&'static str, Color) {
    match level {
        Level::Done => ("check", good()),
        Level::Warning => ("sparkle", GOLD),
        Level::Error => ("cross", DANGER),
    }
}

/// The buttons at the bottom left, each with its icon and its keys. The one that
/// plays is lit while something is heard. Returns the rest of the row.
fn draw_buttons(
    c: &mut Canvas,
    view: &EditorView,
    layout: &EditorLayout,
    hits: &mut Vec<HitRegion>,
) -> Rect {
    let s = c.s;
    let font = FontSpec::body(15.0 * s);
    let (icon, edge) = (16.0 * s, 14.0 * s);
    let gap = |key: &str| if key.is_empty() { 0.0 } else { 9.0 * s };
    let needs = view.keys.each_ref().map(|key| {
        let width = c.text.measure(key, font, None).0;
        2.0 * edge + icon + gap(key) + width + 1.0
    });
    let (rects, rest) = layout.buttons(needs);
    for (((command, name), key), rect) in BUTTONS.into_iter().zip(view.keys).zip(rects) {
        let plays = command == Command::PlayLineSong && view.editor.playing().is_some();
        let Rect { x, y, w, h } = rect;
        let radius = 10.0 * s;
        let start = c.list.items.len();
        let back = PANEL.lerp(ACCENT2, if plays { 0.4 } else { 0.12 });
        c.list.rrect(x, y, w, h, radius, back);
        let border = ACCENT2.with_alpha(0.8);
        c.list.rrect_stroke(x, y, w, h, radius, 1.5 * s, border);
        let room = w - 2.0 * edge - icon - gap(key);
        let (key, font) = fit(c.text, key, font, room, 0.6);
        c.icon(name, x + edge, rect.centery(), icon, TEXT);
        let x = x + edge + icon + gap(&key);
        c.line(&key, x, rect.centery(), font, TEXT);
        let offered = view.editor.offers(command);
        step_back(c.list, start, offered);
        if offered {
            hits.push(HitRegion::new(rect, Action::EditorCommand(command)).rounded(radius));
        }
    }
    rest
}

/// The message or the keys on the left, the place in the song on the right.
fn draw_footer(c: &mut Canvas, view: &EditorView, rect: Rect) {
    let (editor, s) = (view.editor, c.s);
    let y = rect.centery();
    let cursor = editor.cursor(editor.voice());
    let lines = &editor.doc().voices[editor.voice()].lines;
    let count = |n: usize, total: usize| [("n", (n + 1).to_string()), ("total", total.to_string())];
    let places = [
        message(
            "Note {n}/{total}",
            &count(cursor.note, lines[cursor.line].notes.len()),
        ),
        message("Line {n}/{total}", &count(cursor.line, lines.len())),
    ];
    let mut right = rect.right();
    for place in places {
        let font = FontSpec::heading(17.0 * s);
        let width = c.text.measure(&place, font, None).0;
        c.line(&place, right - width, y, font, TEXT);
        right -= width + 26.0 * s;
    }

    let room = right - rect.x;
    let Some(notice) = editor.notice() else {
        let font = FontSpec::body(15.0 * s);
        let (hint, font) = fit(c.text, view.hint, font, room - 12.0 * s, 0.72);
        c.line(&hint, rect.x + 4.0 * s, y, font, TEXT_DIM);
        return;
    };
    let (icon, color) = sign(notice.level());
    let content = notice.text();
    // Long messages get a second line before they shrink.
    let font = FontSpec::body(17.0 * s);
    let inner = room - 64.0 * s;
    let width = c.text.measure(&content, font, None).0;
    let wide = width.min(inner) + 60.0 * s;
    let (top, h, radius) = (rect.y, rect.h, 10.0 * s);
    let back = PANEL.lerp(color, 0.12);
    c.list.rrect(rect.x, top, wide, h, radius, back);
    c.list
        .rrect_stroke(rect.x, top, wide, h, radius, 1.5 * s, color);
    c.icon(icon, rect.x + 16.0 * s, y, 20.0 * s, color);
    let x = rect.x + 46.0 * s;
    if width <= inner {
        c.line(&content, x, y, font, TEXT);
        return;
    }
    let font = FontSpec::body(15.0 * s);
    // The letters above and below the line need some air.
    let (room, high) = ((inner, h - 8.0 * s), h);
    let font = crate::starlight::paragraph_font(c.text, &content, font, room, 0.6);
    let (_, height) = c.text.measure(&content, font, Some(inner));
    let box_ = Rect::new(x, top + ((high - height) / 2.0).max(0.0), inner, high);
    let start = c.list.items.len();
    paragraph(c.text, c.gpu, c.list, &content, box_, font, TEXT);
    c.list.clip_since(start, Rect { y: top, ..box_ });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spaces_are_told_from_the_text() {
        assert_eq!(parts(" la"), (1, "la", 0));
        assert_eq!(parts("la  "), (0, "la", 2));
        assert_eq!(parts("New York"), (0, "New York", 0));
        assert_eq!(parts("   "), (3, "", 0));
        assert_eq!(parts(""), (0, "", 0));
    }

    /// Beside the video there is the least room for them.
    #[test]
    fn the_signs_of_a_note_fit_beside_the_video_in_every_language() {
        let before = crate::i18n::language();
        let mut text = TextRenderer::embedded_only();
        for (w, h) in [(640.0, 360.0), (1280.0, 720.0), (2560.0, 1440.0)] {
            let layout = EditorLayout::new(w, h, false);
            let s = layout.scale;
            let room = layout.video.x - 8.0 * s - (layout.note.x + 20.0 * s);
            for language in rsing_library::Language::ALL {
                crate::i18n::set_language(language);
                let mut badges = ["Golden note", "Preview starts", "Medley starts"].map(tr);
                let scale = fit_badges(&mut text, &mut badges, room, s);
                let widths = badges.map(|badge| badge_width(&mut text, badge, scale));
                let needed = widths.iter().sum::<f32>() + 16.0 * scale;
                assert!(needed <= room, "{language:?} {w}x{h}: {needed} > {room}");
                assert!(!badges[1].is_empty(), "{language:?} {w}x{h}");
                if language == rsing_library::Language::English {
                    assert!(!badges[2].is_empty(), "{w}x{h}");
                }
            }
        }
        crate::i18n::set_language(before);
    }
}
