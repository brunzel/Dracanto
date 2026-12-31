//! The screen "Retro", after the singing screen of the UltraStar Deluxe CMD Mod:
//! one line at a time stands still over the whole width, everybody has own note
//! lines, and the words are in a fixed bar. Everything is drawn anew.

use super::*;
use crate::inks::good;
use crate::lyrics::{current_line_index, takeover_progress};
use crate::run_up::{draw_dial, Dial};
use crate::song_model::LineSpan;
use crate::stage_layout::lane;

const MARGIN: f32 = 16.0;
/// Ten lines, two semitones apart from each other.
const LINES: usize = 10;
/// Title and buttons stand above everything else.
const HEADER: f32 = 72.0;
const LYRICS_HEIGHT: f32 = 100.0;
const TIME_HEIGHT: f32 = 18.0;
/// From the ends of the time bar to the times in it.
const TIME_INSET: f32 = 14.0;
/// Largest height of a singer's field: one or two leave the picture free above.
const FIELD_HEIGHT: f32 = 216.0;
/// Most singers below each other.
const ONE_COLUMN: usize = 3;

/// Where one singer sings.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Place {
    player: usize,
    storey: usize,
    /// Name and score, above the lines.
    strip: Rect,
    lines: Rect,
}

#[derive(Clone, Debug)]
struct Stage {
    scale: f32,
    places: Vec<Place>,
    /// One bar per voice. That of the second voice is at the bottom, where a
    /// single one is.
    lyrics: Vec<Rect>,
    time: Rect,
}

impl Stage {
    /// `singers`: the numbers of the players of every voice that is sung.
    fn new(singers: &[Vec<usize>], w: f32, h: f32) -> Self {
        let s = sheet::viewport_scale(w, h);
        let wide = (w - 2.0 * MARGIN * s).max(1.0);
        let time_y = h - (TIME_HEIGHT + 8.0) * s;
        let bar = |y| Rect::new(MARGIN * s, y, wide, LYRICS_HEIGHT * s);
        let lowest = bar(time_y - (LYRICS_HEIGHT + 8.0) * s);
        let (mut top, bottom) = (HEADER * s, lowest.y - 6.0 * s);
        let duet = singers.len() > 1;
        let mut lyrics = vec![lowest];
        if duet {
            lyrics.insert(0, bar(top - 2.0 * s));
            top = lyrics[0].bottom() + 6.0 * s;
        }
        let order: Vec<_> = singers
            .iter()
            .enumerate()
            .flat_map(|(storey, players)| players.iter().map(move |&player| (player, storey)))
            .collect();
        let columns = if order.len() > ONE_COLUMN { 2 } else { 1 };
        let rows = order.len().div_ceil(columns).max(1);
        let row_h = ((bottom - top) / rows as f32).clamp(0.0, FIELD_HEIGHT * s);
        let column_w = w / columns as f32;
        let place = |(i, &(player, storey)): (usize, &(usize, usize))| {
            // The singers of one part stand beside each other, near their words.
            let (column, row) = if duet {
                (i % columns, i / columns)
            } else {
                (i / rows, i % rows)
            };
            let x = column as f32 * column_w + MARGIN * s;
            let y = bottom - (rows - row) as f32 * row_h;
            let field_w = (column_w - 2.0 * MARGIN * s).max(1.0);
            let strip_h = (row_h * 0.28).min(50.0 * s);
            let lines_h = (row_h - strip_h - 14.0 * s).max(0.0);
            Place {
                player,
                storey,
                strip: Rect::new(x, y, field_w, strip_h),
                lines: Rect::new(x, y + strip_h + 4.0 * s, field_w, lines_h),
            }
        };
        Self {
            scale: s,
            places: order.iter().enumerate().map(place).collect(),
            lyrics,
            time: Rect::new(MARGIN * s, time_y, wide, TIME_HEIGHT * s),
        }
    }

    /// The bed of the time bar. The volume of the vocals needs the left of it.
    fn footer(&self, vocals: bool) -> Rect {
        let mut r = self.time;
        if vocals {
            let left = r.w * 0.36;
            r.x += left;
            r.w -= left;
        }
        r
    }

    fn score(&self, place: &Place) -> Rect {
        let (s, strip) = (self.scale, place.strip);
        let w = (128.0 * s).min(strip.w);
        Rect::new(strip.right() - w, strip.y, w, strip.h - 13.0 * s)
    }

    /// Keep each compact card with its singer's lines, even in two columns.
    fn slim_card(&self, place: &Place) -> Rect {
        let strip = place.strip;
        let h = (40.0 * self.scale).min(strip.h);
        let w = (280.0 * self.scale).min(strip.w);
        Rect::new(strip.x, strip.centery() - h / 2.0, w, h)
    }

    fn rating(&self, place: &Place) -> Rect {
        let (s, box_) = (self.scale, self.score(place));
        Rect::new(box_.x, box_.bottom() + 2.0 * s, box_.w, 10.0 * s)
    }
}

/// What other screens have to know about the place of one singer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RetroPlace {
    pub strip: Rect,
    pub lines: Rect,
    pub score: Rect,
    pub rating: Rect,
}

/// Center and size of the number that counts down, once for everybody: in the
/// middle of the note lines below `top`.
pub fn dial(places: &[Rect], top: f32, s: f32) -> ([f32; 2], f32) {
    let (mut x0, mut x1) = (f32::INFINITY, f32::NEG_INFINITY);
    let (mut y0, mut y1) = (f32::INFINITY, f32::NEG_INFINITY);
    let any = places.iter().any(|r| r.y >= top);
    for r in places.iter().filter(|r| r.y >= top || !any) {
        (x0, x1) = (x0.min(r.x), x1.max(r.right()));
        (y0, y1) = (y0.min(r.y), y1.max(r.bottom()));
    }
    let size = (128.0 * s).min((y1 - y0) * 0.86);
    ([(x0 + x1) / 2.0, (y0 + y1) / 2.0], size)
}

/// The places of the screen "Retro" in the order of the players. `singers`: how
/// many there are in every voice that is sung.
pub fn places(singers: [usize; 2], w: f32, h: f32) -> Vec<RetroPlace> {
    let first: Vec<_> = (0..singers[0]).collect();
    let second: Vec<_> = (singers[0]..singers[0] + singers[1]).collect();
    let voices = [first, second].into_iter().filter(|v| !v.is_empty());
    let stage = Stage::new(&voices.collect::<Vec<_>>(), w, h);
    let known = |place: &Place| RetroPlace {
        strip: place.strip,
        lines: place.lines,
        score: stage.score(place),
        rating: stage.rating(place),
    };
    stage.places.iter().map(known).collect()
}

/// One line of the song on the note lines of one singer. It takes the whole
/// width, however long it is.
struct Frame<'a> {
    notes: &'a [NoteTiming],
    /// Number of the first of them in the song.
    first: usize,
    line: LineSpan,
    lines: Rect,
    /// The lowest note, and the height of a semitone.
    base: f64,
    semitone: f32,
    note_height: f32,
    s: f32,
}

impl<'a> Frame<'a> {
    fn new(
        model: &'a SongModel,
        index: usize,
        lines: Rect,
        note_height: f32,
        s: f32,
    ) -> Option<Self> {
        let line = *model.lines.get(index)?;
        let notes = model.notes.get(line.first..line.last)?;
        if notes.is_empty() || line.end_ms <= line.start_ms {
            return None;
        }
        let pitched = notes.iter().filter(|n| n.scored && !n.rap);
        let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
        for note in pitched {
            (lo, hi) = (lo.min(note.pitch), hi.max(note.pitch));
        }
        if !lo.is_finite() {
            (lo, hi) = (notes[0].pitch, notes[0].pitch);
        }
        // The lowest note stands two lines above the ground.
        let space = lines.h / (LINES - 1) as f32;
        let semitone = (space / 2.0).min(7.0 * space / (hi - lo).max(1.0) as f32);
        Some(Self {
            notes,
            first: line.first,
            line,
            lines,
            base: lo,
            semitone,
            note_height: note_height.min(lines.h * 0.25),
            s,
        })
    }

    fn x(&self, ms: f64) -> f32 {
        let pad = 22.0 * self.s;
        let share = (ms - self.line.start_ms) / (self.line.end_ms - self.line.start_ms);
        let room = (self.lines.w - 2.0 * pad).max(1.0);
        self.lines.x + pad + share.clamp(0.0, 1.0) as f32 * room
    }

    fn y(&self, pitch: f64) -> f32 {
        let base = self.lines.bottom() - 2.0 * self.lines.h / (LINES - 1) as f32;
        let y = base - (pitch - self.base) as f32 * self.semitone;
        y.clamp(self.lines.y, self.lines.bottom())
    }

    /// The names of the pitches between the lowest and the topmost line.
    fn letters(&self) -> Vec<PlacedLetter> {
        let r = self.lines;
        let space = f64::from(r.h / (LINES - 1) as f32);
        let semitone = f64::from(self.semitone.max(f32::MIN_POSITIVE));
        let pitch = |spaces: f64| self.base + spaces * space / semitone;
        let range = (pitch(-2.0), pitch((LINES - 3) as f64));
        let edges = [r.y - 8.0 * self.s, r.bottom() + 8.0 * self.s];
        place_letters(range, self.semitone, |pitch| self.y(pitch), edges, self.s)
    }

    /// A bar between two moments; `share`: of the full height.
    fn bar(&self, from_ms: f64, to_ms: f64, pitch: f64, share: f32) -> Rect {
        let h = self.note_height * share;
        let x = self.x(from_ms);
        let w = (self.x(to_ms) - x).max(3.0 * self.s);
        Rect::new(x, self.y(pitch) - h / 2.0, w, h)
    }

    fn note(&self, note: &NoteTiming) -> Rect {
        self.bar(note.start_ms, note.end_ms, note.pitch, 1.0)
    }
}

fn note_height(difficulty: Option<&Difficulty>) -> f32 {
    match difficulty {
        Some(Difficulty::Hard) => 13.0,
        Some(Difficulty::Medium) => 19.0,
        _ => 26.0,
    }
}

/// A bar like colored glass.
fn glass(list: &mut DrawList, r: Rect, color: Color, alpha: f32, s: f32) {
    let radius = (r.h / 2.0).min(r.w / 2.0);
    let light = color.lerp(Color::WHITE, 0.32).with_alpha(alpha);
    let dark = color.lerp(Color::BLACK, 0.22).with_alpha(alpha);
    list.gradient(r.x, r.y, r.w, r.h, radius, light, dark, false);
    let inset = (r.h * 0.12).min(r.w * 0.25);
    let shine = Rect::new(
        r.x + 2.0 * inset,
        r.y + inset,
        r.w - 4.0 * inset,
        r.h * 0.34,
    );
    if shine.w > 0.0 {
        let glare = Color::WHITE.with_alpha(0.42 * alpha);
        list.rrect(shine.x, shine.y, shine.w, shine.h, shine.h / 2.0, glare);
    }
    let edge = Color::BLACK.with_alpha(0.45 * alpha);
    list.rrect_stroke(r.x, r.y, r.w, r.h, radius, s.max(1.0), edge);
}

/// Everything above the background. `sheets`: one per voice that is sung.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    now_ms: f64,
    view: &GameplayView<'_>,
    show: &mut Show,
    sheets: &[Sheet],
    layout: &StageLayout,
    presence: f32,
    entered: f32,
) {
    let (w, h) = (layout.width, layout.height);
    let singers: Vec<_> = sheets.iter().map(|sheet| sheet.singers.clone()).collect();
    let stage = Stage::new(&singers, w, h);
    let s = stage.scale;
    let [notes, scores, lyrics, time] =
        [Shown::Notes, Shown::Scores, Shown::Lyrics, Shown::Time].map(|part| show.shown(part));
    let covered = view
        .count_in_ms
        .map_or(0.0, |_| crate::count_in::covered(w, h));
    // The views leave out the same things as on the normal screen.
    let full = show.view(StageView::Full);
    let focus = show.view(StageView::Focus);
    let notes = notes * (1.0 - show.view(StageView::Lyrics));
    let lively = show.options().effects && !crate::motion::policy().reduced() && full > 0.5;

    let start = list.items.len();
    for place in stage.places.iter().filter(|_| notes > 0.0) {
        let start = list.items.len();
        draw_lines(list, place.lines, s);
        let sheet = &sheets[place.storey];
        let alpha = presence * sheet.lit;
        draw_field(
            text, gpu, list, &stage, place, sheet, view, show, alpha, lively,
        );
        // Title and singers of the count-in stand here before.
        if place.lines.y < covered {
            list.present_since(start, [0.0, 0.0], entered);
        }
    }
    let start_of_stars = list.items.len();
    if let Some(feedback) = view.feedback.filter(|_| notes * full > 0.0) {
        draw_line_stars(list, &stage, sheets, view, feedback);
    }
    list.present_since(start_of_stars, [0.0, 0.0], full);
    for place in &stage.places {
        let amount = show.ink(place.player) * notes * presence * entered;
        // Notes also lie above and below the lines.
        let r = place.lines;
        let grown = |by: f32| Rect::new(r.x, r.y - by * r.h, r.w, (1.0 + 2.0 * by) * r.h);
        let (notes, room) = (grown(0.08), grown(0.5));
        crate::ink_blots::draw(list, notes, room, amount, now_ms, place.player, s);
    }
    if let Some(goal) = view.continues_at_ms.filter(|_| presence > 0.5) {
        for place in stage.places.iter().filter(|_| notes > 0.5) {
            draw_run_up(list, &sheets[place.storey], place, now_ms, goal, s);
        }
    }
    list.present_since(start, [0.0, 0.0], notes);

    let start = list.items.len();
    for place in stage.places.iter().filter(|_| full > 0.0) {
        draw_bubble(text, gpu, list, &stage, place, view);
    }
    let points = list.items.len();
    for place in stage.places.iter().filter(|_| full * scores > 0.0) {
        draw_score(text, gpu, list, &stage, place, view, show);
    }
    if let Some(feedback) = view.feedback.filter(|_| scores * full > 0.0) {
        for place in &stage.places {
            draw_praise(text, gpu, list, &stage, place, feedback, show.streaks);
        }
    }
    list.present_since(points, [0.0, 0.0], scores);
    list.present_since(start, [0.0, 0.0], entered * full);
    if focus * scores > 0.0 {
        let start = list.items.len();
        for place in &stage.places {
            draw_slim_card(text, gpu, list, stage.slim_card(place), view, place.player);
        }
        list.present_since(start, [0.0, 0.0], entered * focus * scores);
    }

    let start = list.items.len();
    for (sheet, &bar) in sheets.iter().zip(&stage.lyrics) {
        let start = list.items.len();
        draw_lyric_bar(list, bar, s);
        if sheets.len() > 1 {
            draw_marks(list, bar, &sheet.singers, s);
        }
        let song = &view.voices[sheet.voice].song;
        let scene = LyricsScene {
            lines: &song.lines,
            bpm: song.metadata.bpm,
            gap_ms: song.metadata.gap_ms as f64,
            now_ms,
            layout,
            storey: sheet.storey,
            bar: Some(bar),
            large: view.large_lyrics,
            alone: false,
            over_video: view.has_video,
            rest: 1.0 - sheet.lit,
            accent: ACCENT,
            alpha: presence,
        };
        draw_lyrics(text, gpu, list, &mut show.lyrics[sheet.voice], &scene);
        if bar.y < covered {
            list.present_since(start, [0.0, 0.0], entered);
        }
    }
    let rest = common_rest(sheets.iter().map(|sheet| sheet.model), now_ms);
    if let Some(bar) = stage.lyrics.last() {
        let width = bar.w * 0.3;
        let y = bar.y + bar.h * 0.62;
        let place = Rect::new(bar.centerx() - width / 2.0, y, width, 6.0 * s);
        draw_break(
            text,
            gpu,
            list,
            place,
            s,
            view,
            rest,
            now_ms,
            (1.0 - presence) * entered,
        );
    }
    list.present_since(start, [0.0, 0.0], lyrics);

    let start = list.items.len();
    let song = &view.voices[sheets[0].voice].song;
    let buttons = view.controls(text, show, w, h);
    draw_header(text, gpu, list, song, buttons, show, w, w, h);
    if show.recording {
        draw_recording(text, gpu, list, w, h);
    }
    crate::stage_extras::draw_vocals(view.vocal_hint, text, gpu, list, w, h);
    let bar = list.items.len();
    draw_time(text, gpu, list, &stage, sheets, view, show);
    list.present_since(bar, [0.0, 0.0], time);
    list.present_since(start, [0.0, 0.0], entered);

    let counted = view.counted_ms.filter(|left| *left > 0.0);
    if let Some(remaining_ms) = counted.filter(|_| presence > 0.5) {
        let singing = |place: &&Place| sheets[place.storey].lit >= 0.5;
        let lines = stage.places.iter().filter(singing).map(|place| place.lines);
        let lines: Vec<_> = lines.collect();
        let (center, size) = if notes > 0.5 && !lines.is_empty() {
            dial(&lines, 0.0, s)
        } else {
            layout.run_up()
        };
        let dial = Dial {
            center,
            size,
            font: size * 0.62,
            remaining_ms,
            counted: true,
            waiting_ms: None,
            paused: false,
        };
        draw_dial(&dial, text, gpu, list);
    }
}

/// The note lines are only hinted at, and the picture stays free behind them. A
/// thin shadow keeps them visible on a bright one.
fn draw_lines(list: &mut DrawList, r: Rect, s: f32) {
    let (color, shadow) = (ON_SCRIM.with_alpha(0.26), SCRIM.with_alpha(0.22));
    let width = (1.2 * s).max(1.0);
    for i in 0..LINES {
        let y = r.y + r.h * i as f32 / (LINES - 1) as f32;
        let (x0, x1) = (r.x + 6.0 * s, r.right() - 6.0 * s);
        list.line(x0, y + width, x1, y + width, width, shadow);
        list.line(x0, y, x1, y, width, color);
    }
}

fn frame<'a>(
    stage: &Stage,
    place: &Place,
    sheet: &Sheet<'a>,
    view: &GameplayView<'_>,
    line: usize,
) -> Option<Frame<'a>> {
    let level = view.difficulties.get(place.player);
    let height = note_height(level) * view.note_size.factor() * stage.scale;
    Frame::new(sheet.model, line, place.lines, height, stage.scale)
}

/// The running line, and for a moment the one before it.
#[allow(clippy::too_many_arguments)]
fn draw_field(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    stage: &Stage,
    place: &Place,
    sheet: &Sheet,
    view: &GameplayView<'_>,
    show: &Show,
    alpha: f32,
    lively: bool,
) {
    let song = &view.voices[sheet.voice].song;
    let (bpm, gap_ms) = (song.metadata.bpm, song.metadata.gap_ms as f64);
    let now_ms = sheet.now_ms;
    let index = current_line_index(&song.lines, bpm, gap_ms, now_ms);
    let Ok(index) = usize::try_from(index) else {
        return;
    };
    let t = takeover_progress(&song.lines, index, bpm, gap_ms, now_ms) as f32;
    let still = crate::motion::policy().reduced();
    let t = if still || index == 0 { 1.0 } else { t };
    let shown = [
        (index.checked_sub(1), (1.0 - 2.0 * t).max(0.0)),
        (Some(index), (2.0 * t - 1.0).max(0.0)),
    ];
    for (line, own) in shown {
        let Some(line) = line.filter(|_| own * alpha > 0.0) else {
            continue;
        };
        let Some(frame) = frame(stage, place, sheet, view, line) else {
            continue;
        };
        let start = list.items.len();
        draw_line(list, &frame, place.player, sheet, view, show, lively);
        if view.pitch_letters {
            let x = place.lines.x + 2.0 * frame.s;
            let words = list.items.len();
            draw_letters(text, gpu, list, &frame.letters(), x, frame.s);
            list.outline_since(words, 1.4 * frame.s, Color::BLACK.with_alpha(0.65));
        }
        list.present_since(start, [0.0, 0.0], own * alpha);
    }
    let Some(feedback) = view.feedback else {
        return;
    };
    // The answer to the last note can come when the next line is there already.
    let own = |event: &&HitEvent| event.player == place.player;
    for event in feedback.events().iter().filter(own) {
        let Some(index) = hit_in_full(event) else {
            continue;
        };
        let line = sheet.model.lines.partition_point(|line| line.last <= index);
        let bar = frame(stage, place, sheet, view, line)
            .and_then(|frame| Some(frame.note(sheet.model.notes.get(index)?)));
        if let Some(bar) = bar {
            if sheet.model.notes[index].golden {
                let color = player_color(place.player);
                let stars = pop_stars(view.samples.len());
                let (seed, s) = (index as u64, stage.scale);
                star_effects::pop(list, bar, color, stars, seed, event.age_ms, s);
            }
            star_effects::hit(list, bar, event.age_ms, stage.scale);
        }
    }
}

/// Stars are smaller where many sing.
fn star_size(place: &Place, s: f32) -> f32 {
    let r = place.lines;
    let room = (r.w / (1_200.0 * s)).min(r.h / (150.0 * s));
    room.clamp(0.4, 1.0)
}

/// The grey of a note that nobody has sung yet: dark enough that the colors of all
/// singers stand out while they fill it.
fn unsung() -> Color {
    ON_SCRIM.lerp(SCRIM, 0.76)
}

fn draw_line(
    list: &mut DrawList,
    frame: &Frame,
    player: usize,
    sheet: &Sheet,
    view: &GameplayView<'_>,
    show: &Show,
    lively: bool,
) {
    let (s, now_ms) = (frame.s, sheet.now_ms);
    let color = player_color(player);
    let still = crate::motion::policy().reduced();
    let seen = (frame.lines.x, frame.lines.right());
    let grey = unsung();
    for note in frame.notes {
        let bar = frame.note(note);
        if !note.scored {
            // Freestyle earns nothing: only an outline.
            let (y, h) = (bar.centery() - bar.h / 4.0, bar.h / 2.0);
            let (line, edge) = (ON_SCRIM.with_alpha(0.6), SCRIM.with_alpha(0.45));
            list.rrect_stroke(bar.x, y, bar.w, h, h / 2.0, 3.5 * s, edge);
            list.rrect_stroke(bar.x, y, bar.w, h, h / 2.0, 1.5 * s, line);
            continue;
        }
        let radius = bar.h / 2.0;
        list.glow_rrect(bar.x, bar.y, bar.w, bar.h, radius, color, 0.56);
        let shade = match note.golden {
            true if lively => grey.lerp(GOLD, 0.35),
            true => GOLD,
            false => grey,
        };
        for (x, w) in note_blocks(note.rap, bar.x, bar.w, seen, s) {
            glass(list, Rect::new(x, bar.y, w, bar.h), shade, 0.88, s);
        }
        if note.golden && still {
            let edge = Color::WHITE.with_alpha(0.8);
            list.rrect_stroke(bar.x, bar.y, bar.w, bar.h, radius, 2.0 * s, edge);
        }
    }

    let empty = Vec::new();
    let samples = view.samples.get(player).unwrap_or(&empty);
    let tolerance = view.tolerance(player);
    let from = frame.line.start_ms - sheet::PITCH_HOLD_MS;
    let heard_ms = show.singers[player].voice.heard_ms(now_ms);
    let runs = sheet::sung_runs(samples, frame.notes, from, heard_ms, tolerance);
    for run in &runs {
        // Wrong notes are thinner and stand where they were sung.
        let share = if run.hit { 1.0 } else { 0.65 };
        let bar = frame.bar(run.start_ms, run.end_ms, run.pitch, share);
        let rap = frame.notes[run.note].rap;
        for (x, w) in note_blocks(rap, bar.x, bar.w, seen, s) {
            glass(list, Rect::new(x, bar.y, w, bar.h), color, 1.0, s);
        }
    }

    if !lively {
        return;
    }
    let sung = [(heard_ms, runs)];
    let share = if view.samples.len() > 1 { 0.7 } else { 1.0 };
    for (i, note) in frame.notes.iter().enumerate().filter(|(_, n)| n.golden) {
        let seed = ((frame.first + i) as u64) << 8 | player as u64;
        let stars = Golden {
            note: frame.note(note),
            seen,
            seed,
            now_ms,
            share,
            scale: s,
        };
        let moment = |along: f32| note.start_ms + (note.end_ms - note.start_ms) * f64::from(along);
        star_effects::golden(list, &stars, |along| reached(&sung, i, moment(along)));
    }
    let (_, runs) = &sung[0];
    let per_slot = sparks_per_slot(view.samples.len());
    let golden = |run: &&SungRun| run.hit && frame.notes[run.note].golden;
    for run in runs.iter().filter(golden) {
        let held = Held {
            from_ms: run.start_ms,
            to_ms: run.end_ms,
            y: frame.y(run.pitch),
            height: frame.note_height,
            color,
            seed: player as u64,
        };
        star_effects::ignite(list, &held, heard_ms, per_slot, s, |ms| frame.x(ms));
    }
}

/// A perfect line flies apart along all of its notes.
fn draw_line_stars(
    list: &mut DrawList,
    stage: &Stage,
    sheets: &[Sheet],
    view: &GameplayView<'_>,
    feedback: &PerformanceFeedback,
) {
    let bursts = feedback.bursts();
    for burst in bursts {
        let own = |place: &&Place| place.player == burst.player;
        let Some(place) = stage.places.iter().find(own) else {
            continue;
        };
        let sheet = &sheets[place.storey];
        let Some(frame) = frame(stage, place, sheet, view, burst.line) else {
            continue;
        };
        let middle = |note: &NoteTiming| {
            let bar = frame.note(note);
            [bar.centerx(), bar.centery()]
        };
        let notes: Vec<_> = frame.notes.iter().map(middle).collect();
        let boom = Boom {
            center: [place.lines.centerx(), place.lines.centery()],
            share: 0.2,
            notes: &notes,
            color: player_color(burst.player),
            stars: star_effects::BOOM_STARS / bursts.len(),
            seed: (burst.line << 8 | burst.player) as u64,
            age_ms: burst.age_ms,
            size: star_size(place, stage.scale),
            scale: stage.scale,
            words: &stage.lyrics,
        };
        star_effects::boom(list, &boom);
    }
}

/// Mark the return after a pause. Retro has no panel behind the notes,
/// so a veil over the sung part would also darken the video.
fn draw_run_up(
    list: &mut DrawList,
    sheet: &Sheet,
    place: &Place,
    now_ms: f64,
    goal_ms: f64,
    s: f32,
) {
    if goal_ms <= now_ms || sheet.lit < 0.5 {
        return;
    }
    let r = place.lines;
    let lines = &sheet.model.lines;
    let current = lines.iter().rposition(|line| line.start_ms <= goal_ms);
    let goal = current
        .and_then(|line| Frame::new(sheet.model, line, r, 1.0, s))
        .map(|frame| frame.x(goal_ms));
    if let Some(goal) = goal {
        let (y, h) = (r.y - 6.0 * s, r.h + 12.0 * s);
        list.line(goal, y, goal, y + h, 2.0 * s, ACCENT2.with_alpha(0.8));
    }
}

/// A speech bubble with the number of the singer, and the name beside it.
fn draw_bubble(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    stage: &Stage,
    place: &Place,
    view: &GameplayView<'_>,
) {
    let (s, strip) = (stage.scale, place.strip);
    let color = player_color(place.player);
    let h = strip.h - 14.0 * s;
    if h < 8.0 * s {
        return;
    }
    let r = Rect::new(strip.x + 4.0 * s, strip.y, 46.0 * s, h);
    let tail = [
        (r.x + 10.0 * s, r.bottom() - s),
        (r.x + 24.0 * s, r.bottom() - s),
        (r.x + 8.0 * s, r.bottom() + 9.0 * s),
    ];
    let edge = SCRIM.with_alpha(0.85);
    let b = 2.0 * s;
    list.rrect(
        r.x - b,
        r.y - b,
        r.w + 2.0 * b,
        r.h + 2.0 * b,
        10.0 * s,
        edge,
    );
    let light = color.lerp(Color::WHITE, 0.25);
    list.tri(tail[0], tail[1], tail[2], color);
    list.gradient(r.x, r.y, r.w, r.h, 9.0 * s, light, color, false);
    let font = score_font((h * 0.62).min(22.0 * s));
    let number = format!("P{}", place.player + 1);
    let y = r.centery() - font.size * 0.64;
    let start = list.items.len();
    crate::starlight::centered(text, gpu, list, &number, r.centerx(), y, font, Color::WHITE);
    let (name, shade) = match view.mic_notice(place.player) {
        Some(notice) => (tr(notice), DANGER.lerp(ON_SCRIM, 0.4)),
        None => {
            let name = view.names.get(place.player);
            (name.map_or("", String::as_str), ON_SCRIM)
        }
    };
    let left = r.right() + 12.0 * s;
    let room = (stage.score(place).x - 14.0 * s - left).max(1.0);
    let font = FontSpec::body(20.0 * s);
    let y = r.centery() - font.size * 0.64;
    label(text, gpu, list, name, left, y, font, shade, room);
    list.outline_since(start, 1.8 * s, Color::BLACK.with_alpha(0.85));
}

/// Five digits in a dark box and the bar with the form of the singer.
fn draw_score(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    stage: &Stage,
    place: &Place,
    view: &GameplayView<'_>,
    show: &Show,
) {
    let (s, r) = (stage.scale, stage.score(place));
    if r.h < 8.0 * s {
        return;
    }
    let color = player_color(place.player);
    let radius = 7.0 * s;
    let top = SCRIM.lerp(color, 0.35).with_alpha(0.92);
    list.gradient(
        r.x,
        r.y,
        r.w,
        r.h,
        radius,
        top,
        SCRIM.with_alpha(0.92),
        false,
    );
    list.rrect_stroke(r.x, r.y, r.w, r.h, radius, 1.5 * s, color);
    let digits = format!("{:05}", view.score(place.player).clamp(0, 99_999));
    let font = score_font((r.h * 0.76).min(30.0 * s));
    let y = r.centery() - font.size * 0.64;
    crate::starlight::centered(text, gpu, list, &digits, r.centerx(), y, font, ON_SCRIM);

    let bar = stage.rating(place);
    let share = show.singers[place.player].extras.share();
    let radius = bar.h / 2.0;
    let bed = SCRIM.with_alpha(0.85);
    list.rrect(bar.x, bar.y, bar.w, bar.h, radius, bed);
    let (b, w) = (1.5 * s, (bar.w - 3.0 * s) * share);
    if w > 1.0 {
        let color = rating_color(share);
        let light = color.lerp(Color::WHITE, 0.35);
        let h = bar.h - 2.0 * b;
        list.gradient(bar.x + b, bar.y + b, w, h, radius, light, color, false);
    }
}

/// From red over gold to green.
fn rating_color(share: f32) -> Color {
    if share < 0.5 {
        DANGER.lerp(GOLD, 2.0 * share)
    } else {
        GOLD.lerp(good(), 2.0 * share - 1.0)
    }
}

/// The word for a finished line rises from the notes to the score.
fn draw_praise(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    stage: &Stage,
    place: &Place,
    feedback: &PerformanceFeedback,
    streaks: bool,
) {
    let wanted = |message: &&Message| streaks || message.kind != HitKind::Streak;
    let Some(message) = feedback.message(place.player).filter(wanted) else {
        return;
    };
    let word = message_text(message);
    if word.is_empty() {
        return;
    }
    let (s, score) = (stage.scale, stage.score(place));
    let color = match message.kind {
        HitKind::Line(grade) => rating_color(match grade {
            LineGrade::Quiet => 0.0,
            LineGrade::Almost => 0.2,
            LineGrade::Good => 0.5,
            LineGrade::Great => 0.75,
            _ => 1.0,
        }),
        kind => event_color(kind),
    };
    let room = place.lines.w * 0.5;
    let (word, font, w) = fit_width(text, &word, score_font(20.0 * s), room, 0.6);
    let h = 32.0 * s;
    let w = (w + 28.0 * s).max(score.w);
    let rise = if crate::motion::policy().reduced() {
        1.0
    } else {
        crate::motion::ease(message.age_ms / 700.0)
    };
    let goal = stage.rating(place).bottom() + 6.0 * s;
    let from = (goal + 78.0 * s).min(place.lines.bottom() - h).max(goal);
    let r = Rect::new(score.right() - w, from + (goal - from) * rise, w, h);
    let start = list.items.len();
    glass(list, r, color, 0.95, s);
    let words = list.items.len();
    let y = r.centery() - font.size * 0.64;
    crate::starlight::centered(text, gpu, list, &word, r.centerx(), y, font, Color::WHITE);
    list.outline_since(words, 1.4 * s, Color::BLACK.with_alpha(0.65));
    list.present_since(start, [0.0, 0.0], message.alpha());
}

fn draw_lyric_bar(list: &mut DrawList, r: Rect, s: f32) {
    let radius = 10.0 * s;
    let light = SCRIM.lerp(ON_SCRIM, 0.2).with_alpha(0.86);
    list.gradient(
        r.x,
        r.y,
        r.w,
        r.h,
        radius,
        light,
        SCRIM.with_alpha(0.9),
        false,
    );
    let edge = ON_SCRIM.with_alpha(0.28);
    list.rrect_stroke(r.x, r.y, r.w, r.h, radius, 1.5 * s, edge);
}

/// Whose words these are, at the left end of their bar.
fn draw_marks(list: &mut DrawList, bar: Rect, singers: &[usize], s: f32) {
    let step = (bar.h / singers.len().max(1) as f32).min(22.0 * s);
    let first = bar.centery() - step * (singers.len().max(1) - 1) as f32 / 2.0;
    for (i, &player) in singers.iter().enumerate() {
        let at = (bar.x + 16.0 * s, first + i as f32 * step);
        player_mark(list, player, at, 15.0 * s, player_color(player));
    }
}

/// The time bar tells the same as on the normal screen, between the times.
fn draw_time(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    stage: &Stage,
    sheets: &[Sheet],
    view: &GameplayView<'_>,
    show: &Show,
) {
    let s = stage.scale;
    // Leave the left of the footer to the persistent vocal control.
    let r = stage.footer(view.vocal_hint.source != rsing_audio::VocalSource::Off);
    list.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, SCRIM.with_alpha(0.88));
    let font = FontSpec::body(15.0 * s);
    let track = time_track(r, text.measure("-00:00", font, None).0, s);
    let span = SongSpan::new(sheets, view);
    for sheet in sheets {
        let lane = lane(track, sheets.len(), sheet.storey, s);
        draw_lane(list, lane, sheet, show, span, s);
    }
    draw_now(list, track, span, r.h, s);

    let y = r.centery() - font.size * 0.64;
    let [sung, end] = span.times(show.options().time_remaining);
    let w = text.measure(&sung, font, None).0;
    let x = r.x + TIME_INSET * s;
    label(text, gpu, list, &sung, x, y, font, ON_SCRIM, w + s);
    let w = text.measure(&end, font, None).0;
    let x = r.right() - TIME_INSET * s - w;
    label(text, gpu, list, &end, x, y, font, ON_SCRIM, w + s);
}

/// The bar itself: between the two times, which are up to `label` wide.
fn time_track(footer: Rect, label: f32, s: f32) -> Rect {
    let (side, h) = (label + (TIME_INSET + 10.0) * s, 8.0 * s);
    let w = (footer.w - 2.0 * side).max(1.0);
    Rect::new(footer.x + side, footer.centery() - h / 2.0, w, h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn overlap(a: Rect, b: Rect) -> bool {
        a.x < b.right() - 0.1
            && b.x < a.right() - 0.1
            && a.y < b.bottom() - 0.1
            && b.y < a.bottom() - 0.1
    }

    /// A tester could not see the notes fill up: blue on the old grey had 1.2:1.
    #[test]
    fn the_color_of_every_singer_stands_out_on_unsung_notes() {
        use crate::inks::contrast;
        let before = rsing_render::active_palette();
        for theme in rsing_render::BUILTIN_THEME_NAMES {
            rsing_render::set_active_palette(rsing_render::palette_for(theme, "gameplay"));
            for player in 0..MAX_PLAYERS {
                let ratio = contrast(player_color(player), unsung());
                // The two light themes have dark singer colors.
                let light = ["warm_sand", "sage"].contains(&theme);
                let needed = if light { 1.65 } else { 2.2 };
                assert!(ratio >= needed, "{theme}, singer {player}: {ratio:.2}");
            }
            let ground = contrast(SCRIM, unsung());
            assert!(ground >= 1.75, "{theme}: the note itself, {ground:.2}");
        }
        rsing_render::set_active_palette(before);
    }

    #[test]
    fn every_singer_has_own_lines_and_nothing_overlaps() {
        let solos = (1..=MAX_PLAYERS).map(|n| vec![(0..n).collect::<Vec<_>>()]);
        let duets = [
            vec![vec![0], vec![1]],
            vec![vec![0, 2], vec![1]],
            vec![vec![0, 2], vec![1, 3]],
            vec![vec![0, 1, 2, 3, 4], vec![5]],
        ];
        for singers in solos.chain(duets) {
            for (w, h) in [
                (1280.0, 720.0),
                (2560.0, 1440.0),
                (1728.0, 1117.0),
                (3440.0, 1440.0),
            ] {
                let stage = Stage::new(&singers, w, h);
                let count: usize = singers.iter().map(Vec::len).sum();
                assert_eq!(stage.places.len(), count);
                assert_eq!(stage.lyrics.len(), singers.len());
                let mut taken = stage.lyrics.clone();
                taken.push(stage.time);
                for place in &stage.places {
                    assert!(singers[place.storey].contains(&place.player));
                    taken.extend([place.strip, place.lines]);
                    let compact = stage.slim_card(place);
                    assert!(
                        compact.y >= place.strip.y
                            && compact.bottom() <= place.strip.bottom() + 0.01
                    );
                    assert!(!overlap(compact, place.lines));
                    assert!(!overlap(compact, stage.score(place)));
                    let s = stage.scale;
                    assert!(place.lines.h > 80.0 * s, "{singers:?} {w}x{h}");
                    assert!(place.strip.h > 36.0 * s, "{singers:?} {w}x{h}");
                }
                for (i, a) in taken.iter().enumerate() {
                    assert!(a.x >= 0.0 && a.right() <= w && a.bottom() <= h);
                    assert!(a.y >= 60.0 * stage.scale, "below title and buttons");
                    for b in &taken[i + 1..] {
                        assert!(!overlap(*a, *b), "{singers:?} {w}x{h}: {a:?} {b:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_time_bar_lies_between_the_times_and_inside_its_bed() {
        for (w, h) in [(1280.0, 720.0), (2560.0, 1440.0), (1024.0, 768.0)] {
            for voices in [1, 2] {
                let singers: Vec<_> = (0..voices).map(|voice| vec![voice]).collect();
                let stage = Stage::new(&singers, w, h);
                let s = stage.scale;
                for vocals in [false, true] {
                    let bed = stage.footer(vocals);
                    let times = 44.0 * s;
                    let track = time_track(bed, times, s);
                    assert!(track.x >= bed.x + TIME_INSET * s + times);
                    assert!(track.right() <= bed.right() - TIME_INSET * s - times);
                    assert!(track.w > 0.4 * bed.w, "{w}x{h}, vocals {vocals}");
                    let lanes: Vec<_> = (0..voices).map(|i| lane(track, voices, i, s)).collect();
                    for lane in &lanes {
                        assert!(lane.y >= bed.y && lane.bottom() <= bed.bottom());
                    }
                    assert!(voices == 1 || lanes[0].bottom() < lanes[1].y);
                }
            }
        }
    }

    #[test]
    fn the_number_of_the_count_in_stands_once_between_title_and_words() {
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (1728.0, 1117.0)] {
            let s = sheet::viewport_scale(w, h);
            let top = crate::count_in::covered(w, h);
            for singers in [[1, 0], [2, 0], [3, 0], [6, 0], [1, 1], [3, 3]] {
                let places = places(singers, w, h);
                assert_eq!(places.len(), singers[0] + singers[1]);
                let lines: Vec<_> = places.iter().map(|place| place.lines).collect();
                let ([x, y], size) = dial(&lines, top, s);
                assert!((x - w / 2.0).abs() < 1.0, "{singers:?}");
                assert!(size > 60.0 * s, "{singers:?}: {size}");
                assert!(y - size / 2.0 >= top, "{singers:?}");
                let words = h - (TIME_HEIGHT + LYRICS_HEIGHT + 16.0) * s;
                assert!(y + size / 2.0 <= words, "{singers:?}");
            }
        }
    }

    #[test]
    fn up_to_three_stand_below_each_other_and_more_in_two_columns() {
        let columns = |singers: usize| {
            let stage = Stage::new(&[(0..singers).collect()], 1280.0, 720.0);
            let mut left: Vec<_> = stage.places.iter().map(|p| p.lines.x as i32).collect();
            left.dedup();
            left.len()
        };
        assert_eq!([1, 2, 3, 4, 5, 6].map(columns), [1, 1, 1, 2, 2, 2]);
        // The second singer stands below the first one, the third beside.
        let stage = Stage::new(&[vec![0, 1, 2, 3]], 1280.0, 720.0);
        let [a, b, c, _] = stage.places[..] else {
            panic!("four places");
        };
        assert!(b.lines.y > a.lines.y && b.lines.x == a.lines.x);
        assert!(c.lines.y == a.lines.y && c.lines.x > a.lines.x);
    }

    #[test]
    fn retro_view_replaces_the_score_box_even_without_effects() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\nE");
        let voices = SongVoice::all(&song);
        let view = GameplayView {
            samples: &[Vec::new(), Vec::new()],
            names: &["Kim".into(), "Sam".into()],
            scores: &[803, 864],
            ..GameplayView::new(&voices)
        };
        let stage = Stage::new(&[vec![0, 1]], 1280.0, 720.0);
        for selected in StageView::ALL {
            let mut show = Show::new(selected);
            show.set_options(crate::stage_extras::StageOptions {
                screen: rsing_library::SingScreen::Retro,
                effects: false,
                ..*show.options()
            });
            let mut list = DrawList::new();
            crate::gameplay::draw_gameplay(
                &mut text, &gpu, &mut list, 500.0, &view, &mut show, 1280.0, 720.0,
            );
            let drawn = |r: Rect| {
                list.items
                    .iter()
                    .any(|item| item.pos_size == [r.x, r.y, r.w, r.h])
            };
            for place in &stage.places {
                assert_eq!(drawn(stage.score(place)), selected == StageView::Full);
                assert_eq!(drawn(stage.slim_card(place)), selected == StageView::Focus);
            }
        }
    }

    #[test]
    fn resuming_marks_the_entry_without_shading_the_note_lines() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 8 0 a\n: 8 8 5 b\nE");
        let voices = SongVoice::all(&song);
        let view = GameplayView {
            samples: &[Vec::new()],
            ..GameplayView::new(&voices)
        };
        let layout = StageLayout::new(1, false, 1280.0, 720.0);
        let sheet = Sheet::new(&view, 0, 0, &layout, 500.0, None);
        let stage = Stage::new(&[vec![0]], 1280.0, 720.0);
        let place = &stage.places[0];
        let goal = 1_000.0;
        let mut list = DrawList::new();
        draw_run_up(&mut list, &sheet, place, sheet.now_ms, goal, stage.scale);
        let [marker] = list.items.as_slice() else {
            panic!("only the entry marker belongs over the notes");
        };
        assert_eq!(marker.params[0], rsing_render::KIND_LINE);
        let [x, top, end, bottom] = marker.aux;
        assert_eq!(x, end);
        assert_eq!(x, place.lines.centerx());
        assert!(top <= place.lines.y && bottom >= place.lines.bottom());
        list.items.clear();
        draw_run_up(&mut list, &sheet, place, goal, goal, stage.scale);
        assert!(list.items.is_empty());
    }

    /// The lines have another pitch for every line of the song. The letters follow.
    #[test]
    fn letters_name_the_notes_of_their_own_line() {
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:0\n: 0 4 0 a\n: 4 4 4 b\n: 8 4 11 c\n- 14\n: 20 4 21 d\n: 24 4 26 e\nE",
        );
        let model = SongModel::new(&song);
        let lines = Rect::new(20.0, 400.0, 1_240.0, 160.0);
        let mut lowest = Vec::new();
        for line in 0..2 {
            let frame = Frame::new(&model, line, lines, 20.0, 1.0).expect("a line");
            let letters = frame.letters();
            lowest.push(letters[0].0.pitch);
            for note in frame.notes {
                let of = |(letter, _): &&PlacedLetter| f64::from(letter.pitch) == note.pitch;
                let (_, y) = letters.iter().find(of).expect("a tone without #");
                assert!((y - frame.note(note).centery()).abs() < 0.01, "{line}");
            }
        }
        assert!(lowest[0] < 0 && lowest[1] > 12, "{lowest:?}");
    }

    #[test]
    fn a_line_fills_the_width_and_every_note_stays_on_its_lines() {
        let chart = "#TITLE:T\n#ARTIST:A\n#BPM:240\n#GAP:1000\n\
            : 0 4 0 a\n: 8 4 30 b\n: 16 4 -500 c\n- 24\n: 30 0 5 d\n- 40\nE\n";
        let model = SongModel::new(&rsing_format::parse_song(chart));
        let lines = Rect::new(20.0, 300.0, 1240.0, 150.0);
        let frame = Frame::new(&model, 0, lines, 20.0, 1.0).expect("a line");
        assert_eq!(frame.x(frame.line.start_ms), 42.0);
        assert_eq!(frame.x(frame.line.end_ms), 1238.0);
        assert_eq!(frame.x(f64::MAX), 1238.0);
        for note in frame.notes {
            let bar = frame.note(note);
            assert!(bar.centery() >= lines.y && bar.centery() <= lines.bottom());
            assert!(bar.x >= lines.x && bar.right() <= lines.right());
        }
        assert!(Frame::new(&model, 9, lines, 20.0, 1.0).is_none());
    }
}
