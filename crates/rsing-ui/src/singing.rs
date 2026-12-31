//! Drawing of the singing screen. All decisions come from the song model, the
//! show state and the engine; this module only turns them into shapes.

mod karaoke;
mod retro;
pub use karaoke::{controls as karaoke_controls, draw as draw_karaoke};
pub use retro::{dial as retro_dial, places as retro_places, RetroPlace};

use crate::feedback::{
    effect_style, HitEvent, HitKind, LineGrade, Message, PerformanceFeedback, FULL_NOTE,
};
use crate::i18n::{numbered, tr};
use crate::lyrics::{draw_aside, draw_lyrics, LyricsScene};
use crate::mic_test::mic_notice;
use crate::pad::caption;
use crate::performance::grade_color;
use crate::pointer::Command;
use crate::shapes::player_mark;
use crate::sheet::{self, NoteTiming, NoteVisual, SheetLayout, SungRun};
use crate::show::{Show, Shown, Singer, SongRecord, LONG_NOTE_MS, STREAK_SHOWN};
use crate::song_model::{common_presence, common_rest, Rest, SongModel};
use crate::stage_extras::{draw_extra, draw_recording};
use crate::stage_layout::{Field, StageLayout};
use crate::star_effects::{self, Boom, Golden, Held};
use crate::starlight::{fit_width, label, name_and_part, panel, score_label, Fitted};
use crate::voices::SongVoice;
use crate::STAR_POINTS;
use rsing_format::Part;
use rsing_library::{NoteSize, SheetMode, StageView};
use rsing_platform::mic::{MicState, MAX_PLAYERS};
use rsing_render::*;
use rsing_scoring::{Difficulty, PitchSample};

/// Most small stars of events and of the chorus on the screen together.
const MAX_PARTICLES: usize = 192;
/// Lead at which the bar between two singers is full.
const CLEAR_LEAD: f32 = 1_500.0;

/// Borrowed per-frame view data for the gameplay scene renderer.
#[derive(Clone, Copy)]
pub struct GameplayView<'a> {
    /// All voices of the song: one, or both of a duet.
    pub voices: &'a [SongVoice],
    /// Which of them every player sings; empty if everybody sings the first.
    pub voice_of: &'a [usize],
    pub feedback: Option<&'a PerformanceFeedback>,
    pub names: &'a [String],
    pub mics: &'a [MicState],
    pub scores: &'a [i64],
    /// Best score each player can still reach.
    pub attainable: &'a [i64],
    pub samples: &'a [Vec<PitchSample>],
    /// Per player, per flattened note of their own voice: evaluated hit state.
    pub note_hits: &'a [Vec<Option<bool>>],
    /// Caption of the difficulty button.
    pub difficulty: &'static str,
    /// One per player; decides what counts as a hit in the picture.
    pub difficulties: &'a [Difficulty],
    /// The one of the slowest microphone.
    pub mic_delay_ms: f64,
    pub audio_duration_ms: Option<f64>,
    pub playback_start_ms: Option<f64>,
    /// False: draw the animated theme background (no video layer).
    pub has_video: bool,
    /// Whether the skip key does something right now.
    pub can_skip: bool,
    pub large_lyrics: bool,
    /// One note sheet for all who sing a voice, or one per singer.
    pub sheet_mode: SheetMode,
    pub note_size: NoteSize,
    /// The names of the pitches stand at the left edge of the notes.
    pub pitch_letters: bool,
    /// Time until the song starts, while it is counted in: the stage stands
    /// already, but scores and controls come in with the start.
    pub count_in_ms: Option<f64>,
    /// Where singing goes on after a pause or the lead-in to an excerpt.
    pub continues_at_ms: Option<f64>,
    /// Time left on the song clock until that entry.
    pub counted_ms: Option<f64>,
    /// Everything is sung, and the points stand there to be read.
    pub points_stay: bool,
    /// Selected level including K, even when the backing is still loading.
    pub vocal_level: i64,
    /// The temporary footer reports only reduction that has taken effect.
    pub vocal_hint: rsing_audio::VocalStatus,
}

impl<'a> GameplayView<'a> {
    /// The notice instead of the voice of `player`, see [`mic_notice`].
    fn mic_notice(&self, player: usize) -> Option<&'static str> {
        self.mics.get(player).copied().and_then(mic_notice)
    }

    /// A stage without singers.
    pub fn new(voices: &'a [SongVoice]) -> Self {
        Self {
            voices,
            voice_of: &[],
            feedback: None,
            names: &[],
            mics: &[],
            scores: &[],
            attainable: &[],
            samples: &[],
            note_hits: &[],
            difficulty: "easy",
            difficulties: &[],
            mic_delay_ms: 0.0,
            audio_duration_ms: None,
            playback_start_ms: None,
            has_video: false,
            can_skip: false,
            large_lyrics: false,
            sheet_mode: SheetMode::default(),
            note_size: NoteSize::default(),
            pitch_letters: false,
            count_in_ms: None,
            continues_at_ms: None,
            counted_ms: None,
            points_stay: false,
            vocal_level: 100,
            vocal_hint: Default::default(),
        }
    }

    fn controls(&self, text: &mut TextRenderer, show: &Show, w: f32, h: f32) -> Vec<HudButton> {
        hud_controls(
            text,
            self.difficulty,
            self.can_skip,
            show.selected_view(),
            self.vocal_level,
            w,
            h,
        )
    }

    /// The voices that somebody sings, in the order of the chart. Each of them
    /// has its own storey on the stage.
    fn sung(&self) -> Vec<usize> {
        let sung = |voice: &usize| self.voice_of.contains(voice);
        let sung: Vec<_> = (0..self.voices.len()).filter(sung).collect();
        if sung.is_empty() {
            vec![0]
        } else {
            sung
        }
    }

    /// Everybody who sings this voice. Their place in this list decides where
    /// they stand among each other; the number of the player keeps its color.
    fn singers(&self, voice: usize) -> Vec<usize> {
        (0..self.samples.len().min(MAX_PLAYERS))
            .filter(|&player| self.voice_of.get(player).copied().unwrap_or(0) == voice)
            .collect()
    }

    /// How many singers of each voice in `sung` have an own note sheet; zeros
    /// if they share one.
    fn own_sheets(&self, sung: &[usize]) -> [usize; 2] {
        own_sheets(self.sheet_mode, sung.iter().map(|&v| self.singers(v).len()))
    }

    /// What the part of a player is called in a duet.
    fn part_name(&self, voice: usize) -> Option<String> {
        let song = &self.voices.get(voice)?.song;
        (self.voices.len() > 1).then(|| crate::voices::part_name(song, Part::ALL[voice.min(1)]))
    }

    fn tolerance(&self, player: usize) -> f64 {
        let own = self.difficulties.get(player);
        own.map_or(2.0, |difficulty| difficulty.pitch_tolerance())
    }

    /// The most forgiving level decides how tall the notes of a voice are.
    fn widest_tolerance(&self, singers: &[usize]) -> f64 {
        let widest = singers.iter().map(|&player| self.tolerance(player));
        widest.reduce(f64::max).unwrap_or_else(|| self.tolerance(0))
    }

    fn score(&self, player: usize) -> i64 {
        let real = self.scores.get(player).copied().unwrap_or(0);
        match self.feedback {
            Some(feedback) if !crate::motion::policy().reduced() => {
                feedback.displayed_scores[player].round() as i64
            }
            _ => real,
        }
    }
}

/// Own note sheets for the stage, from the number of singers of every voice that
/// is sung, in the order of the chart. Zeros if all singers of a voice share one.
pub fn own_sheets(mode: SheetMode, singers: impl IntoIterator<Item = usize>) -> [usize; 2] {
    let mut own = [0; 2];
    if mode == SheetMode::Own {
        for (own, singers) in own.iter_mut().zip(singers) {
            *own = singers;
        }
    }
    own
}

/// The note sheet of one voice in this frame: where its notes are drawn, and
/// who sings them.
struct Sheet<'a> {
    voice: usize,
    storey: usize,
    model: &'a SongModel,
    /// Numbers of the players. Bands, lanes and meters follow the place in this
    /// list, colors and shapes the number.
    singers: Vec<usize>,
    /// Place of the only singer among those of the voice, on an own sheet.
    own: Option<usize>,
    layout: SheetLayout,
    /// The dark panel behind the notes.
    panel: Rect,
    lo: f64,
    hi: f64,
    now_ms: f64,
    note_height: f32,
    /// The notes are smaller, so everything around them is, too.
    small: bool,
    /// 0 while this voice rests for long and another one sings, else 1.
    lit: f32,
}

impl<'a> Sheet<'a> {
    fn new(
        view: &GameplayView<'a>,
        voice: usize,
        storey: usize,
        stage: &StageLayout,
        now_ms: f64,
        own: Option<usize>,
    ) -> Self {
        let model = &view.voices[voice].model;
        let Field {
            sheet: layout,
            panel,
        } = match own {
            Some(place) => stage.field(storey, place),
            None => {
                let storey = stage.storey(storey);
                Field {
                    sheet: storey.sheet,
                    panel: storey.panel,
                }
            }
        };
        let mut singers = view.singers(voice);
        if let Some(place) = own {
            singers = vec![singers[place]];
        }
        let (lo, hi) = model.pitch_range(now_ms, crate::motion::policy().reduced());
        let widest = view.widest_tolerance(&singers);
        let scale = stage.note_scale(storey);
        let note_height =
            sheet::note_height(widest, singers.len(), &layout) * scale * view.note_size.factor();
        Self {
            voice,
            storey,
            model,
            singers,
            own,
            layout,
            panel,
            lo,
            hi,
            now_ms,
            note_height,
            small: scale < 1.0,
            lit: 1.0,
        }
    }

    /// Which players sing here, with their place among each other.
    fn places(&self) -> impl Iterator<Item = (usize, usize)> + '_ {
        self.singers.iter().copied().enumerate()
    }

    fn sings(&self, player: usize) -> bool {
        self.singers.contains(&player)
    }

    fn x(&self, ms: f64) -> f32 {
        sheet::x_for(ms, self.now_ms, &self.layout)
    }

    fn y(&self, pitch: f64) -> f32 {
        sheet::y_for(pitch, self.lo, self.hi, &self.layout)
    }

    /// The names of the visible pitches, each at the height of its notes.
    fn letters(&self) -> Vec<PlacedLetter> {
        let semitone = self.layout.height / (self.hi - self.lo) as f32;
        let edges = [self.panel.y, self.panel.bottom()];
        let y = |pitch| self.y(pitch);
        place_letters((self.lo, self.hi), semitone, y, edges, self.layout.scale)
    }

    /// Bar of a note from left to right, at least a few pixels wide.
    fn bar(&self, note: &NoteTiming) -> (f32, f32) {
        let x0 = self.x(note.start_ms);
        (x0, (self.x(note.end_ms) - x0).max(3.0 * self.layout.scale))
    }

    /// Stars are smaller where several sheets share the screen.
    fn star_size(&self) -> f32 {
        let s = self.layout.scale;
        let room = (self.panel.w / (1_200.0 * s)).min(self.panel.h / (290.0 * s));
        room.clamp(0.4, 1.0)
    }

    /// The left and right edge of the sheet.
    fn seen(&self) -> (f32, f32) {
        (self.layout.left, self.layout.left + self.layout.width)
    }
}

/// What the stage light needs from the voices that are sung and the singers.
pub fn stage_show<'a>(
    sung: impl IntoIterator<Item = &'a SongVoice>,
    show: &Show,
    players: usize,
    ms: f64,
) -> crate::stage::Song {
    let mut song = crate::stage::Song {
        chorus: 0.0,
        heat: show.stage_heat(players),
    };
    for voice in sung {
        song.chorus = song.chorus.max(voice.model.chorus_level(ms));
    }
    if !show.options().effects {
        song.chorus = 0.0;
    }
    song
}

/// Draw the gameplay scene: background light, lyrics and notes of every voice
/// that is sung, score cards, time bar and messages. The caller draws the video
/// beneath this and passes `width`/`height` as the render target size.
#[allow(clippy::too_many_arguments)]
pub fn draw_gameplay(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    clock_ms: f64,
    view: &GameplayView<'_>,
    show: &mut Show,
    width: f32,
    height: f32,
) {
    let sung = view.sung();
    let players = view.names.len();
    let layout = StageLayout::with_voices(players, sung.len(), view.large_lyrics, width, height)
        .with_own_sheets(view.own_sheets(&sung));
    // The count-in shows what stands there when the song starts. Before a long intro
    // that is nothing, or the notes would leave right after the last number.
    let start_ms = view.count_in_ms.and(view.playback_start_ms);
    let shown_ms = start_ms.map_or(clock_ms, |start| clock_ms.max(start));
    let models = || sung.iter().map(|&voice| &view.voices[voice].model);
    let presence = common_presence(models(), shown_ms, view.mic_delay_ms);
    let sheet = |storey: usize, own: Option<usize>| {
        let mut sheet = Sheet::new(view, sung[storey], storey, &layout, clock_ms, own);
        if sung.len() > 1 {
            sheet.lit = sheet.model.presence(shown_ms, view.mic_delay_ms);
        }
        sheet
    };
    // One per voice: they carry the lyrics and the time bar.
    let sheets: Vec<Sheet> = (0..sung.len()).map(|storey| sheet(storey, None)).collect();
    // Where the notes are drawn, if every singer has an own field.
    let own_fields: Vec<Sheet> = if layout.own_sheets() {
        let places = |of: &Sheet| {
            let storey = of.storey;
            (0..of.singers.len()).map(move |place| (storey, place))
        };
        let places = sheets.iter().flat_map(places);
        places
            .map(|(storey, place)| sheet(storey, Some(place)))
            .collect()
    } else {
        Vec::new()
    };
    let fields = if own_fields.is_empty() {
        &sheets
    } else {
        &own_fields
    };
    let entered = view.count_in_ms.map_or(1.0, crate::count_in::display_alpha);
    let alone = show.view(StageView::Lyrics);
    let full = show.view(StageView::Full);
    let [notes, scores, lyrics, time] =
        [Shown::Notes, Shown::Scores, Shown::Lyrics, Shown::Time].map(|part| show.shown(part));
    let sheet_alpha = presence * (1.0 - alone) * notes;

    let old = show.retro();
    draw_backdrop(list, view, clock_ms, presence, alone, old, width, height);
    let scene = list.items.len();
    // The old stage is built quite differently, so one goes before the other
    // comes.
    let retro = 2.0 * old - 1.0;
    if retro > 0.0 {
        retro::draw(
            text, gpu, list, clock_ms, view, show, &sheets, &layout, presence, entered,
        );
        list.present_since(scene, [0.0, 0.0], retro);
        return;
    }
    let sparks = MAX_PARTICLES
        .saturating_sub(view.feedback.map_or(0, |f| event_particles(f).iter().sum()))
        .min(MAX_PARTICLES);
    let start = list.items.len();
    if full > 0.0 && show.options().effects {
        draw_chorus_burst(list, models(), clock_ms, sparks, width, height);
    }
    list.present_since(start, [0.0, 0.0], full);

    // The lyrics change their place while they are invisible.
    let words = |sheet: &Sheet, alpha: f32| LyricsScene {
        lines: &view.voices[sheet.voice].song.lines,
        bpm: view.voices[sheet.voice].song.metadata.bpm,
        gap_ms: view.voices[sheet.voice].song.metadata.gap_ms as f64,
        now_ms: clock_ms,
        layout: &layout,
        storey: sheet.storey,
        bar: None,
        large: view.large_lyrics,
        alone: alone > 0.5,
        over_video: view.has_video,
        rest: 1.0 - sheet.lit,
        accent: ACCENT,
        alpha,
    };
    let moved = (1.0 - 2.0 * alone).abs();
    for sheet in &sheets {
        let scene = words(sheet, presence * moved * lyrics);
        let cache = &mut show.lyrics[sheet.voice];
        draw_lyrics(text, gpu, list, cache, &scene);
    }

    for sheet in fields.iter().filter(|_| sheet_alpha > 0.0) {
        let start = list.items.len();
        draw_sheet(list, &layout, sheet, view, show, full);
        if view.pitch_letters {
            draw_sheet_letters(text, gpu, list, sheet);
        }
        list.present_since(start, [0.0, 0.0], sheet_alpha);
        // Text is not clipped with the notes.
        let start = list.items.len();
        if view.continues_at_ms.is_none() && view.counted_ms.is_none() && show.streaks {
            draw_streaks(text, gpu, list, sheet, show);
        }
        list.present_since(start, [0.0, 0.0], sheet_alpha * full);
    }
    let start = list.items.len();
    if let Some(feedback) = view.feedback.filter(|_| full > 0.0) {
        draw_bursts(list, fields, feedback);
    }
    list.present_since(start, [0.0, 0.0], sheet_alpha * full);
    // The ink lies on everything that the notes show, but not on whose they are.
    for sheet in fields.iter().filter(|sheet| sheet.own.is_some()) {
        let player = sheet.singers[0];
        let amount = show.ink(player) * sheet_alpha;
        crate::ink_blots::draw(
            list,
            sheet.panel,
            sheet.panel,
            amount,
            clock_ms,
            player,
            layout.scale,
        );
    }
    if sheets.len() > 1 {
        for sheet in &sheets {
            let start = list.items.len();
            draw_margin(list, &layout, sheet);
            // It also says whose lyrics these are, when the notes are hidden.
            let shown = presence * (1.0 - alone) * notes.max(lyrics);
            list.present_since(start, [0.0, 0.0], shown);
        }
    }
    let start = list.items.len();
    for (sheet, place) in fields.iter().filter_map(|sheet| Some((sheet, sheet.own?))) {
        draw_field_mark(list, &layout, sheet, place);
    }
    list.present_since(start, [0.0, 0.0], sheet_alpha);
    if sheets.len() > 1 {
        for sheet in &sheets {
            let start = list.items.len();
            draw_singers(text, gpu, list, &layout, sheet, view);
            let alone = (2.0 * alone - 1.0).max(0.0);
            list.present_since(start, [0.0, 0.0], presence * alone);
        }
        let words = alone > 0.5;
        for sheet in if words { &sheets } else { fields } {
            let start = list.items.len();
            draw_waiting(text, gpu, list, &layout, sheet, view, words);
            list.present_since(start, [0.0, 0.0], presence * moved * entered);
        }
    }
    // In a long rest nothing is sung at the goal, so there is no hurry to show.
    if presence > 0.5 {
        // Who rests for long sees the number of the partner.
        let awake = sheets.iter().any(|sheet| sheet.lit > 0.5);
        let counts = |sheet: &&Sheet| sheet.lit > 0.5 || !awake;
        let field = |sheet: &Sheet| Field {
            sheet: sheet.layout,
            panel: sheet.panel,
        };
        let counting: Vec<_> = fields.iter().filter(counts).map(field).collect();
        let notes = (alone < 0.5 && notes > 0.5).then_some(&counting[..]);
        let (goal, counted) = (view.continues_at_ms, view.counted_ms);
        crate::run_up::draw(text, gpu, list, clock_ms, goal, counted, &layout, notes);
    }

    let rest = common_rest(models(), clock_ms);
    draw_break(
        text,
        gpu,
        list,
        layout.countdown(),
        layout.scale,
        view,
        rest,
        clock_ms,
        // Not beside the number of the count-in.
        (1.0 - presence) * entered,
    );
    if let (1, 2) = (sung.len(), view.voices.len()) {
        // Nobody sings the other voice, but it goes on in the rests of this one.
        let other = 1 - sung[0];
        let song = &view.voices[other].song;
        let scene = LyricsScene {
            lines: &song.lines,
            ..words(&sheets[0], (1.0 - presence) * lyrics)
        };
        let name = view.part_name(other).unwrap_or_default();
        draw_aside(text, gpu, list, &mut show.lyrics[other], &scene, &name);
    }
    // Cards step back while nobody sings, but not when everybody looks at them.
    let bright = if view.points_stay { 1.0 } else { presence };
    let resting = (0.6 + 0.4 * bright) * scores;
    if full * scores > 0.0 {
        let start = list.items.len();
        for player in 0..layout.players {
            draw_card(text, gpu, list, &layout, view, show, player);
        }
        if sung.len() == 1 {
            draw_duel(text, gpu, list, &layout, view, show);
        }
        draw_crown(list, &layout, show);
        list.present_since(start, [0.0, 0.0], full * resting * entered);
    }
    let focus = show.view(StageView::Focus);
    if focus * scores > 0.0 {
        let start = list.items.len();
        for player in 0..layout.players {
            draw_slim_card(text, gpu, list, layout.slim_card(player), view, player);
        }
        list.present_since(start, [0.0, 0.0], focus * resting * entered);
    }
    let start = list.items.len();
    let song = &view.voices[sung[0]].song;
    // Two voices are no contest, so nobody gets the crown.
    let crowned = sung.len() == 1 && full * scores > 0.0;
    let artist_end = artist_end(&layout, crowned);
    let (w, h) = (width, height);
    let buttons = view.controls(text, show, w, h);
    draw_header(text, gpu, list, song, buttons, show, artist_end, w, h);
    if show.recording {
        draw_recording(text, gpu, list, width, height);
    }
    crate::stage_extras::draw_vocals(view.vocal_hint, text, gpu, list, width, height);
    let bar = list.items.len();
    draw_time_bar(text, gpu, list, &layout, &sheets, view, show);
    if time < 1.0 {
        list.present_since(bar, [0.0, 0.0], time);
    }
    if entered < 1.0 {
        list.present_since(start, [0.0, 0.0], entered);
    }
    if let Some(feedback) = view.feedback.filter(|_| alone < 1.0 && scores > 0.0) {
        let start = list.items.len();
        for player in 0..layout.players {
            draw_message(text, gpu, list, &layout, feedback, show.streaks, player);
        }
        list.present_since(start, [0.0, 0.0], (1.0 - alone) * scores);
        // Rings and flying points belong to the full cards.
        let start = list.items.len();
        for player in 0..layout.players {
            draw_quiet_ring(list, &layout, feedback, player);
        }
        draw_flights(list, &layout, feedback);
        list.present_since(start, [0.0, 0.0], full * scores);
    }
    if retro > -1.0 {
        list.present_since(scene, [0.0, 0.0], -retro);
    }
}

/// Background, stage light and the dark layers that keep text readable.
#[allow(clippy::too_many_arguments)]
fn draw_backdrop(
    list: &mut DrawList,
    view: &GameplayView<'_>,
    clock_ms: f64,
    presence: f32,
    alone: f32,
    retro: f32,
    w: f32,
    h: f32,
) {
    if !view.has_video {
        crate::background::draw_background(list, w, h, clock_ms);
    }
    if let Some(stage) = crate::stage::current() {
        if view.has_video {
            crate::stage::draw_stage(list, stage, w, h);
        }
        crate::stage::draw_opening(list, stage, w, h);
    }
    if view.has_video {
        // Breaks belong to the video.
        let singing = 0.08 + 0.16 * presence;
        let dark = singing + (0.15 - singing) * alone;
        let dark = dark * (1.0 - retro);
        list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(dark));
    }
    // Top/bottom scrims for HUD and lyric legibility.
    let clear = SCRIM.with_alpha(0.0);
    list.vfade_up(0.0, 0.0, w, h * 0.2, clear, 0.80);
    // In "Retro" the words have their own bar, and the picture stays free.
    let bottom = (0.25 + 0.45 * presence) * (1.0 - retro);
    list.vfade(0.0, h * 0.55, w, h * 0.45, clear, bottom);
}

/// Sparks from both sides when a chorus begins.
fn draw_chorus_burst<'a>(
    list: &mut DrawList,
    voices: impl Iterator<Item = &'a SongModel>,
    now_ms: f64,
    limit: usize,
    w: f32,
    h: f32,
) {
    const DURATION_MS: f64 = 900.0;
    const PER_SIDE: usize = 24;
    let policy = crate::motion::policy();
    // The second voice does not begin the chorus again.
    let age = voices.filter_map(|voice| voice.chorus_age_ms(now_ms));
    let age = age.reduce(f64::max).filter(|age| *age < DURATION_MS);
    let Some(age) = age.filter(|_| !policy.reduced()) else {
        return;
    };
    let s = sheet::viewport_scale(w, h);
    let t = (age / DURATION_MS) as f32;
    let count = (2 * PER_SIDE).min(limit);
    for i in 0..count {
        let (side, i) = (i % 2, i / 2);
        // Spread over the first 400 ms, each with an own angle and speed.
        let spread = |k: usize| ((i * k + side * 7) % PER_SIDE) as f32 / PER_SIDE as f32;
        let own = ((t - spread(7) * 0.35) / 0.65).clamp(0.0, 1.0);
        if own <= 0.0 {
            continue;
        }
        let reach = (120.0 + 200.0 * spread(11)) * s * policy.amplitude();
        let out = reach * (1.0 - (1.0 - own).powi(2));
        let rise = (170.0 + 190.0 * spread(5)) * s * (own - 0.75 * own * own);
        let x = if side == 0 { out } else { w - out };
        let y = h * 0.86 - rise * 1.6;
        let d = (4.0 + 6.0 * spread(13)) * s * (1.0 - 0.5 * own);
        let color = [ACCENT, ACCENT2, ON_SCRIM][i % 3].with_alpha(1.0 - own);
        list.star(x - d / 2.0, y - d / 2.0, d, 4, 0.35, 0.0, color);
    }
}

// ------------------------------------------------------------ note sheet

/// Panel, notes, voices, line meters and effects, clipped to the panel.
fn draw_sheet(
    list: &mut DrawList,
    layout: &StageLayout,
    sheet: &Sheet,
    view: &GameplayView<'_>,
    show: &Show,
    full: f32,
) {
    let (r, s) = (&sheet.layout, layout.scale);
    let panel = sheet.panel;
    let start = list.items.len();
    list.gradient(
        panel.x,
        panel.y,
        panel.w,
        panel.h,
        16.0 * s,
        SCRIM.with_alpha(0.86),
        SCRIM.with_alpha(0.74),
        false,
    );
    let lit = list.items.len();
    // One quiet line per semitone, a stronger one per octave.
    for v in pitch_lines(sheet.lo, sheet.hi, r.height) {
        let alpha = if v.rem_euclid(12) == 0 { 0.13 } else { 0.055 };
        let (y, x) = (sheet.y(v as f64), r.left + 2.0 * s);
        let color = ON_SCRIM.with_alpha(alpha);
        list.line(x, y, r.left + r.width - 2.0 * s, y, s.max(1.0), color);
    }
    let lively = full > 0.5 && show.options().effects && !crate::motion::policy().reduced();
    draw_target_notes(list, sheet, view.note_hits, lively);
    list.line(
        r.playhead_x,
        r.top + 2.0 * s,
        r.playhead_x,
        r.bottom() - 2.0 * s,
        2.0 * s,
        ON_SCRIM.with_alpha(0.85),
    );
    draw_voices(list, sheet, view, show);
    if full > 0.0 {
        let effects = list.items.len();
        draw_events(list, sheet, view, show);
        if lively {
            draw_golden_notes(list, sheet, view, show);
        }
        list.present_since(effects, [0.0, 0.0], full);
    }
    for (place, player) in sheet.places() {
        draw_meter(list, layout, sheet, &show.singers[player], player, place);
    }
    if sheet.lit < 1.0 {
        // The field of a resting voice stays where it is, but goes dark.
        list.present_since(lit, [0.0, 0.0], 0.3 + 0.7 * sheet.lit);
    }
    list.clip_since(start, panel);
}

/// Width of the dark edge below the letters of the pitches, at a scale of 1.
const LETTERS_WIDTH: f32 = 36.0;
/// From one letter to the next one there has to be this much room.
const LETTER_HEIGHT: f32 = 11.0;

/// A letter with the height of its middle.
type PlacedLetter = (sheet::PitchLetter, f32);

/// The letters of the pitches from `lo` to `hi` at the heights that `y` tells.
/// Those that would stick out over the edges are left out.
fn place_letters(
    (lo, hi): (f64, f64),
    semitone: f32,
    y: impl Fn(f64) -> f32,
    [top, bottom]: [f32; 2],
    s: f32,
) -> Vec<PlacedLetter> {
    let half = LETTER_HEIGHT * s / 2.0;
    sheet::pitch_letters(lo, hi, semitone, 2.0 * half)
        .into_iter()
        .map(|letter| (letter, y(f64::from(letter.pitch))))
        .filter(|(_, y)| y - half >= top && y + half <= bottom)
        .collect()
}

fn draw_letters(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    letters: &[PlacedLetter],
    x: f32,
    s: f32,
) {
    let font = FontSpec::body(12.5 * s);
    let (device, queue) = (&gpu.device, &gpu.queue);
    for (letter, y) in letters {
        let name = rsing_pitch::note_name(i64::from(letter.pitch));
        let color = ON_SCRIM.with_alpha(if name.len() > 1 { 0.6 } else { 0.95 });
        let x = x + if letter.aside { 10.0 * s } else { 0.0 };
        let y = y - text.measure(name, font, None).1 / 2.0;
        text.draw(device, queue, list, x, y, name, font, color, None);
    }
}

/// The names of the pitches at the left edge of a sheet. Sung notes go on below them.
fn draw_sheet_letters(text: &mut TextRenderer, gpu: &Gpu, list: &mut DrawList, sheet: &Sheet) {
    let (panel, s) = (sheet.panel, sheet.layout.scale);
    let start = list.items.len();
    let (dark, clear) = (SCRIM.with_alpha(0.7), SCRIM.with_alpha(0.0));
    let width = LETTERS_WIDTH * s;
    let radius = 16.0 * s;
    list.gradient(panel.x, panel.y, width, panel.h, radius, dark, clear, true);
    draw_letters(text, gpu, list, &sheet.letters(), panel.x + 6.0 * s, s);
    if sheet.lit < 1.0 {
        list.present_since(start, [0.0, 0.0], 0.3 + 0.7 * sheet.lit);
    }
}

/// Thickness of a note's frame; the singers fill the space inside it.
fn note_border(rap: bool, scale: f32) -> f32 {
    scale * if rap { 1.5 } else { 2.0 }
}

/// The pitches that get a line. A damaged chart can have a note millions of
/// semitones away. Lines without a pixel between them show nothing, so then only
/// the octaves are left, or none.
fn pitch_lines(lo: f64, hi: f64, height: f32) -> impl Iterator<Item = i32> {
    let room = f64::from(height.max(0.0));
    let step = [1, 12]
        .into_iter()
        .find(|&step| (hi - lo) / f64::from(step) <= room);
    let first = move |step: i32| (lo / f64::from(step)).ceil() as i32 * step;
    step.into_iter()
        .flat_map(move |step| (first(step)..=hi.floor() as i32).step_by(step as usize))
}

/// The rectangles that make up a note bar: one, or a row of short blocks for
/// rap, which is spoken in time but has no pitch to hit. Only blocks between
/// `left` and `right` are made: in a damaged chart a note can last for days.
fn note_blocks(
    rap: bool,
    x: f32,
    w: f32,
    (left, right): (f32, f32),
    scale: f32,
) -> impl Iterator<Item = (f32, f32)> {
    let gap = 3.0 * scale;
    let count = if rap {
        ((w + gap) / (11.0 * scale)).floor().max(1.0)
    } else {
        1.0
    };
    let block = (w + gap) / count;
    let place = |edge: f32| ((edge - x) / block).clamp(0.0, count);
    let (first, last) = if rap {
        (place(left).floor(), place(right).ceil())
    } else {
        (0.0, 1.0)
    };
    (first as usize..last as usize).map(move |i| (x + i as f32 * block, block - gap))
}

/// Whether any of the singers who share the sheet has hit the note.
fn result_of(sheet: &Sheet, note_hits: &[Vec<Option<bool>>], note: usize) -> Option<bool> {
    let hits = sheet.singers.iter().filter_map(|&p| note_hits.get(p));
    let results = hits.filter_map(|own| own.get(note).copied());
    results.fold(None, |best: Option<bool>, hit| match (best, hit) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (one, other) => one.or(other),
    })
}

/// `note_hits`: per player, per note of the own voice. `lively`: with stars.
fn draw_target_notes(
    list: &mut DrawList,
    sheet: &Sheet,
    note_hits: &[Vec<Option<bool>>],
    lively: bool,
) {
    let scale = sheet.layout.scale;
    let height = sheet.note_height;
    let upcoming = BORDER.lerp(INFO, 0.4);
    let now_ms = sheet.now_ms;
    let seen = sheet.seen();
    for (i, n) in sheet.model.notes.iter().enumerate() {
        if !sheet::visible(n.start_ms, n.end_ms, now_ms) {
            continue;
        }
        let result = result_of(sheet, note_hits, i);
        let visual = sheet::note_visual(n.start_ms, n.end_ms, now_ms, result);
        let (x0, bw) = sheet.bar(n);
        let center = sheet.y(n.pitch);
        let y = center - height / 2.0;
        let start = list.items.len();
        let edge = sheet::edge_alpha(x0, x0 + bw, &sheet.layout);

        if !n.scored {
            // Freestyle earns nothing: a slim outline that is never red.
            let alpha = match visual {
                NoteVisual::Active => 0.9,
                NoteVisual::Upcoming => 0.5,
                _ => 0.25,
            };
            list.rrect_stroke(
                x0,
                center - height / 4.0,
                bw,
                height / 2.0,
                height / 4.0,
                1.5 * scale,
                ON_SCRIM.with_alpha(alpha * edge),
            );
            continue;
        }

        let base = if n.golden { GOLD.resolved() } else { upcoming };
        let radius = if n.rap { 2.0 } else { 6.0 } * scale;
        // Frame and tint; what was sung is painted inside.
        let framed = match visual {
            NoteVisual::Upcoming => {
                let end = base.lerp(BORDER, if n.golden { 0.25 } else { 0.35 });
                for (x, w) in note_blocks(n.rap, x0, bw, seen, scale) {
                    list.gradient(x, y, w, height, radius, base, end, false);
                }
                None
            }
            NoteVisual::Active => {
                let color = if n.golden { GOLD } else { SUCCESS };
                list.glow_rrect(x0, y, bw, height, radius, color, 0.8);
                Some((color, 0.6))
            }
            NoteVisual::Pending => {
                // The microphone answers late. Until then the note keeps its
                // light, or it would go dark and bright again. Only without an
                // answer it goes out.
                let waited = ((now_ms - n.end_ms - 700.0) / 300.0).clamp(0.0, 1.0) as f32;
                let lit = if n.golden { GOLD } else { SUCCESS };
                Some((lit.lerp(base, waited), 0.45 - 0.1 * waited))
            }
            NoteVisual::ElapsedHit => Some((if n.golden { GOLD } else { SUCCESS }, 0.45)),
            NoteVisual::ElapsedMiss => Some((DANGER.with_alpha(0.75), 0.28)),
        };
        if let Some((frame, tint)) = framed {
            let border = note_border(n.rap, scale);
            for (x, w) in note_blocks(n.rap, x0, bw, seen, scale) {
                list.rrect(x, y, w, height, radius, frame);
                if w > 2.0 * border {
                    list.rrect(
                        x + border,
                        y + border,
                        w - 2.0 * border,
                        height - 2.0 * border,
                        (radius - border).max(0.0),
                        SCRIM.with_alpha(1.0 - tint),
                    );
                }
            }
        }
        if n.golden && matches!(visual, NoteVisual::Upcoming | NoteVisual::Active) {
            draw_gold(list, (x0, y, bw, height), radius, scale, lively);
        }
        list.present_since(start, [0.0, 0.0], edge);
    }
}

/// Golden notes announce themselves: a star marks them without color. Where no
/// other stars lie on them, they have an edge as well.
fn draw_gold(
    list: &mut DrawList,
    (x, y, w, h): (f32, f32, f32, f32),
    radius: f32,
    s: f32,
    lively: bool,
) {
    if !lively {
        list.rrect_stroke(x, y, w, h, radius, 2.0 * s, Color::WHITE.with_alpha(0.8));
    }
    if w > 28.0 * s {
        let d = (h * 0.62).min(14.0 * s);
        let icon = Rect::new(x + 6.0 * s, y + (h - d) / 2.0, d, d);
        draw_icon(list, "star", icon, SCRIM.with_alpha(0.72));
    }
}

fn player_color(player: usize) -> Color {
    PLAYER_COLORS[player % PLAYER_COLORS.len()]
}

/// The singers' voices. Hits fill the note in the player color, each player in
/// an own band; wrong notes are thin lines at the sung pitch. The orb stands at their
/// end. That is a little behind the playhead, because a microphone answers late.
fn draw_voices(list: &mut DrawList, sheet: &Sheet, view: &GameplayView<'_>, show: &Show) {
    for (place, player) in sheet.places() {
        draw_voice(list, sheet, view, &show.singers[player], player, place);
    }
    // Orbs lie above all fills.
    let orbs = orb_places(sheet, show);
    for (place, player) in sheet.places() {
        draw_orb(list, sheet, &show.singers[player], orbs[place], player);
    }
}

/// Offset that keeps simultaneous wrong notes of several singers apart.
fn lane(place: usize, singers: usize, s: f32) -> f32 {
    (place as f32 - (singers.max(1) - 1) as f32 / 2.0) * 3.0 * s
}

fn draw_voice(
    list: &mut DrawList,
    sheet: &Sheet,
    view: &GameplayView<'_>,
    singer: &Singer,
    player: usize,
    place: usize,
) {
    let (r, s) = (&sheet.layout, sheet.layout.scale);
    let (notes, singers) = (&sheet.model.notes, sheet.singers.len());
    let color = player_color(player);
    let off = color.lerp(Color::WHITE, 0.5);
    let trace = sheet::build_trace(
        &view.samples[player],
        notes,
        sheet.now_ms,
        singer.voice.heard_ms(sheet.now_ms),
        view.tolerance(player),
        (sheet.lo, sheet.hi),
        r,
    );
    let height = sheet.note_height;
    let (room_top, room) = sheet::player_band(place, singers, height, 2.0 * s);
    let own = view.tolerance(player);
    let widest = view.widest_tolerance(&sheet.singers);
    let band = room * sheet::strictness(own, widest, singers, r);
    let band_top = room_top + (room - band) / 2.0;
    let voice = &singer.voice;
    let still = crate::motion::policy().reduced();
    let newest = trace.fills.len().wrapping_sub(1);
    let seen = sheet.seen();
    for (i, fill) in trace.fills.iter().enumerate() {
        let live = i == newest && voice.shown == Some(fill.note);
        let note = &notes[fill.note];
        let (x0, bar) = sheet.bar(note);
        let edge = sheet::edge_alpha(x0, x0 + bar, r);
        let y = sheet.y(note.pitch) - height / 2.0 + band_top;
        let radius = if note.rap { 0.0 } else { band / 2.0 }.min(3.0 * s);
        if live && fill.x1 > fill.x0 {
            let w = fill.x1 - fill.x0;
            list.glow_rrect(fill.x0, y, w, band, radius, off, 0.6 * edge * voice.shine);
            if !still && note.end_ms - note.start_ms >= LONG_NOTE_MS {
                // A held note grows brighter for a second and a half.
                let grown = voice.warmth;
                let d = 8.0 * s * grown;
                let glow = color.with_alpha(0.20 * grown * edge);
                list.soft_light(fill.x0 - d, y - d, w + 2.0 * d, band + 2.0 * d, glow);
            }
        }
        let border = note_border(note.rap, s);
        for (x, w) in note_blocks(note.rap, x0, bar, seen, s) {
            let left = fill.x0.max(x + border);
            let right = fill.x1.min(x + w - border);
            if right <= left {
                continue;
            }
            let shade = color.with_alpha(edge);
            list.rrect(left, y, right - left, band, radius, shade);
            if live && voice.core > 0.01 {
                // Right in the middle of the note: a bright core.
                let core = band / 3.0;
                let light = Color::WHITE.with_alpha(0.55 * edge * voice.core);
                list.rrect(left, y + core, right - left, core, core / 2.0, light);
            }
        }
        if live && voice.vibrato && !still {
            let heard_ms = voice.heard_ms(sheet.now_ms);
            draw_vibrato(list, sheet, &view.samples[player], note, heard_ms, off);
        }
    }
    let lane = lane(place, singers, s);
    for [x0, y0, x1, y1] in trace.misses {
        let edge = sheet::edge_alpha(x1, x1, r).min(1.0);
        let shade = off.with_alpha(edge);
        list.line(x0, y0 + lane, x1, y1 + lane, 3.0 * s, shade);
    }
}

/// The edge of the fill swings with the voice.
fn draw_vibrato(
    list: &mut DrawList,
    sheet: &Sheet,
    samples: &[PitchSample],
    note: &NoteTiming,
    heard_ms: f64,
    color: Color,
) {
    const WINDOW_MS: f64 = 700.0;
    let s = sheet.layout.scale;
    let from = samples.partition_point(|p| p.time_ms < sheet.now_ms - WINDOW_MS - 200.0);
    let limit = sheet.note_height * 0.4;
    let semitone = sheet.layout.height / (sheet.hi - sheet.lo).max(1.0) as f32;
    let points: Vec<(f32, f32)> = samples[from..]
        .iter()
        .filter(|p| p.time_ms >= note.start_ms && p.time_ms <= heard_ms)
        .filter_map(|p| {
            let sung = sheet::fold_to_target(p.pitch?, Some(note.pitch));
            let swing = (sung - note.pitch) as f32 * semitone;
            Some((
                sheet.x(p.time_ms),
                sheet.y(note.pitch) - swing.clamp(-limit, limit),
            ))
        })
        .collect();
    for pair in points.windows(2) {
        let [(x0, y0), (x1, y1)] = [pair[0], pair[1]];
        list.line(x0, y0, x1, y1, 2.5 * s, color);
    }
}

/// Orbs hide where nobody has to hold a pitch: in rap, freestyle and rests.
fn singing_now(model: &SongModel, now_ms: f64) -> bool {
    const REST_MS: f64 = 2_000.0;
    let pitched = |n: &NoteTiming| n.scored && !n.rap;
    if let Some(i) = sheet::active_note(now_ms, &model.notes) {
        return pitched(&model.notes[i]);
    }
    let near = |n: &NoteTiming| n.start_ms - REST_MS < now_ms && now_ms < n.end_ms + REST_MS;
    model.notes.iter().any(|n| pitched(n) && near(n))
}

/// Height of a player's voice marker, if it is shown.
fn orb_y(sheet: &Sheet, singer: &Singer, place: usize) -> Option<f32> {
    let pitch = singer.voice.pitch?;
    if !singing_now(sheet.model, singer.voice.heard_ms(sheet.now_ms)) {
        return None;
    }
    let (s, singers) = (sheet.layout.scale, sheet.singers.len());
    let offset = if singer.voice.note.is_some() {
        let (top, band) = sheet::player_band(place, singers, sheet.note_height, 2.0 * s);
        top + band / 2.0 - sheet.note_height / 2.0
    } else {
        lane(place, singers, s)
    };
    Some(sheet.y(pitch) + offset)
}

/// Diameter of a voice marker.
fn orb_size(sheet: &Sheet) -> f32 {
    if sheet.small || sheet.singers.len() > 2 {
        12.0 * sheet.layout.scale
    } else {
        15.0 * sheet.layout.scale
    }
}

/// Voices on the same pitch step aside, so nobody disappears behind another.
/// The result follows the places of the singers.
fn orb_places(sheet: &Sheet, show: &Show) -> [Option<(f32, f32)>; MAX_PLAYERS] {
    let d = orb_size(sheet) + 3.0 * sheet.layout.scale;
    let mut heights = [None; MAX_PLAYERS];
    let mut ends = [sheet.layout.playhead_x; MAX_PLAYERS];
    for (place, player) in sheet.places() {
        let singer = &show.singers[player];
        heights[place] = orb_y(sheet, singer, place);
        ends[place] = sheet.x(singer.voice.heard_ms(sheet.now_ms));
    }
    std::array::from_fn(|place| {
        let y: f32 = heights[place]?;
        let mut x = ends[place];
        for (other, height) in heights.iter().enumerate() {
            if let Some(height) = height.filter(|_| other != place) {
                let near = (1.25 - (height - y).abs() / d).clamp(0.0, 1.0);
                x += if place > other { near } else { -near } * d * 0.5;
            }
        }
        Some((x, y))
    })
}

fn draw_orb(
    list: &mut DrawList,
    sheet: &Sheet,
    singer: &Singer,
    center: Option<(f32, f32)>,
    player: usize,
) {
    let Some((x, y)) = center else {
        return;
    };
    let s = sheet.layout.scale;
    let voice = &singer.voice;
    let color = player_color(player);
    let still = crate::motion::policy().reduced();
    let d = orb_size(sheet);
    if !still {
        // Longer streaks shine brighter.
        let streak = match singer.streak.count {
            50.. => 1.0,
            30.. => 0.8,
            10.. => 0.6,
            _ => 0.4,
        };
        let halo = d * (1.6 + 1.2 * streak);
        let glow = color.with_alpha(0.16 + 0.22 * streak);
        list.soft_light(x - halo, y - halo, 2.0 * halo, 2.0 * halo, glow);
        // The ring answers to the loudness at once, before any pitch is known.
        let ring = d * (1.25 + 0.5 * voice.level);
        let alpha = (voice.level * 1.6).min(0.8);
        list.circle_stroke(
            x - ring / 2.0,
            y - ring / 2.0,
            ring,
            1.5 * s,
            color.with_alpha(alpha),
        );
    }
    player_mark(list, player, (x, y), d + 3.0 * s, Color::WHITE);
    player_mark(list, player, (x, y), d, color);
    player_mark(list, player, (x, y), d * 0.38, Color::WHITE);
    if voice.guide != 0 {
        // Higher or lower: the way to the note.
        let up = -f32::from(voice.guide);
        let (tip, size) = (y + up * (d * 0.5 + 13.0 * s), 9.0 * s);
        let left = (x - size, tip - up * size * 0.8);
        let right = (x + size, tip - up * size * 0.8);
        list.tri(left, right, (x, tip), color.lerp(Color::WHITE, 0.35));
    }
}

/// The streak grows beside the voice, where the eyes are.
fn draw_streaks(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    sheet: &Sheet,
    show: &Show,
) {
    let s = sheet.layout.scale;
    let few = !sheet.small && sheet.singers.len() <= 2;
    let size = if few { 24.0 } else { 18.0 } * s;
    let font = FontSpec {
        family: FontFamily::Body,
        weight: Weight::Bold,
        size,
    };
    let heights = orb_places(sheet, show).map(|orb| orb.map(|(_, y)| y));
    let still = crate::motion::policy().reduced();
    for (place, player) in sheet.places() {
        let streak = &show.singers[player].streak;
        // Beside what has been sung: the notes ahead stay free.
        let right = sheet.layout.playhead_x - 30.0 * s;
        let center = |y: f32| {
            let above = y - 26.0 * s;
            // A low sheet has no room above its highest notes, but below them.
            let covered = sheet.small && above < sheet.layout.top + size / 2.0;
            if covered {
                y + 26.0 * s
            } else {
                above
            }
        };
        let mut number = |list: &mut DrawList, n: usize, y: f32, color: Color, scale: f32| {
            let value = n.to_string();
            let w = text.measure(&value, font, None).0;
            let start = list.items.len();
            // In a very flat window the upper edge wins.
            // The sheet of the next singer may follow right below.
            let low = if sheet.own.is_some() { size / 2.0 } else { 0.0 };
            let lowest = sheet.layout.bottom() - low;
            let y = (center(y).min(lowest)).max(sheet.layout.top + size / 2.0);
            let (x, top) = (right - w, y - size * 0.62);
            let (pad, high) = (8.0 * s, size * 1.15);
            let shade = SCRIM.with_alpha(0.72 * color.0[3]);
            let left = x - pad;
            list.rrect(left, y - high / 2.0, w + 2.0 * pad, high, high / 2.0, shade);
            text.draw(
                &gpu.device,
                &gpu.queue,
                list,
                x,
                top,
                &value,
                font,
                color,
                None,
            );
            list.scale_since(start, [x + w / 2.0, y], scale);
        };
        if let Some((count, age)) = streak.lost {
            // A long streak ends without blame: the number loses its color.
            let gone = (age / 600.0).clamp(0.0, 1.0) as f32;
            let (drop, time) = if count > 20 { (20.0, 1.0) } else { (0.0, 3.0) };
            let fall = if still { 0.0 } else { drop * s * gone };
            let y = heights[place].unwrap_or(sheet.layout.top + sheet.layout.height / 2.0) + fall;
            let color = ON_SCRIM.with_alpha(0.8 * (1.0 - gone * time).max(0.0));
            number(list, count, y, color, 1.0);
        }
        let Some(y) = heights[place].filter(|_| streak.count >= STREAK_SHOWN) else {
            continue;
        };
        // Of several numbers in one place only the longest streak is shown.
        let covered = sheet.places().any(|(there, other)| {
            let count = show.singers[other].streak.count;
            other != player
                && heights[there].is_some_and(|height| (height - y).abs() < 20.0 * s)
                && (count, player) > (streak.count, other)
        });
        if !covered {
            let color = player_color(player).lerp(Color::WHITE, 0.3);
            let scale = if still { 1.0 } else { streak.scale };
            number(list, streak.count, y, color, scale);
        }
    }
}

/// How much of the running line is earned, against the marks of the bonus.
fn draw_meter(
    list: &mut DrawList,
    layout: &StageLayout,
    sheet: &Sheet,
    singer: &Singer,
    player: usize,
    place: usize,
) {
    let meter = &singer.meter;
    if meter.line.is_none() || meter.earned + meter.open <= 0.001 {
        return;
    }
    let s = layout.scale;
    let place = sheet.own.unwrap_or(place);
    let r = layout.meter(sheet.storey, place, sheet.singers.len());
    let radius = r.h / 2.0;
    list.rrect(r.x, r.y, r.w, r.h, radius, ON_SCRIM.with_alpha(0.16));
    let full = meter.full_ms.is_some();
    let color = if full { GOLD } else { player_color(player) };
    let earned = (r.w * meter.earned).min(r.w);
    let possible = (r.w * (meter.earned + meter.open)).min(r.w);
    list.rrect(r.x, r.y, possible, r.h, radius, color.with_alpha(0.35));
    if earned >= 1.0 {
        list.rrect(r.x, r.y, earned, r.h, radius, color);
    }
    // The line bonus starts at the first mark and is complete at the second.
    for mark in [0.4, 0.9] {
        let x = r.x + r.w * mark;
        list.rrect(x - s, r.y, 2.0 * s, r.h, 0.0, SCRIM.with_alpha(0.9));
    }
    let flash = meter.full_ms.map_or(0.0, |age| 1.0 - (age / 250.0) as f32);
    if flash > 0.0 && !crate::motion::policy().reduced() {
        list.glow_rrect(r.x, r.y, r.w, r.h, radius, GOLD, flash);
    }
}

fn event_particles(feedback: &PerformanceFeedback) -> Vec<usize> {
    crate::feedback::particle_quotas(feedback.events(), crate::motion::policy())
}

fn event_color(kind: HitKind) -> Color {
    match kind {
        HitKind::Golden
        | HitKind::Record
        | HitKind::Line(LineGrade::Perfect | LineGrade::Flawless) => GOLD,
        HitKind::Streak => ACCENT_HOT,
        HitKind::Vibrato => ACCENT2,
        HitKind::Line(LineGrade::Good | LineGrade::Almost | LineGrade::Quiet) => ON_SCRIM,
        _ => SUCCESS,
    }
}

/// Stars and rings that leave the marker of the voice when something was achieved.
fn draw_events(list: &mut DrawList, sheet: &Sheet, view: &GameplayView<'_>, show: &Show) {
    let Some(feedback) = view.feedback else {
        return;
    };
    let s = sheet.layout.scale;
    let policy = crate::motion::policy();
    for (event, count) in feedback.events().iter().zip(event_particles(feedback)) {
        if !sheet.sings(event.player) {
            continue;
        }
        if let Some(note) = hit_in_full(event).and_then(|note| sheet.model.notes.get(note)) {
            let (x, w) = sheet.bar(note);
            let h = sheet.note_height;
            let bar = Rect::new(x, sheet.y(note.pitch) - h / 2.0, w, h);
            if note.golden {
                let color = player_color(event.player);
                let stars = pop_stars(view.samples.len());
                star_effects::pop(list, bar, color, stars, event.note as u64, event.age_ms, s);
            }
            star_effects::hit(list, bar, event.age_ms, s);
        }
        let style = effect_style(event, policy);
        // The stars of a perfect line say more.
        let burst = matches!(event.kind, HitKind::Line(_))
            && feedback.bursts().iter().any(|b| b.player == event.player);
        if burst || count == 0 || event.age_ms >= style.duration_ms {
            continue;
        }
        let c = event_color(event.kind);
        let y = sheet.y(event.pitch);
        let voice = &show.singers[event.player].voice;
        let from = sheet.x(voice.heard_ms(sheet.now_ms));
        let t = (event.age_ms / style.duration_ms) as f32;
        let a = (1. - t).powi(2);
        let fan = event.kind == HitKind::Streak && event.streak >= 30;
        for i in 0..count {
            let angle = if fan {
                let spread = std::f32::consts::PI * 1.2;
                (i as f32 / count as f32 - 0.5) * spread - std::f32::consts::FRAC_PI_2
            } else {
                i as f32 * 2.399963 + event.player as f32
            };
            let reach = (20. + (i * 17 % 85) as f32) * style.travel * s * (1. - (1. - t).powi(3));
            let d = (if i % 3 == 0 { 7. } else { 4. }) * s;
            let x = from + angle.cos() * reach - d / 2.;
            let y = y + angle.sin() * reach * 0.65 - d / 2.;
            list.star(x, y, d, 4, 0.3, 0., c.with_alpha(a));
        }
        if style.ring {
            let d = (12. + 65. * t) * s;
            let ring = c.with_alpha(a * 0.45);
            list.circle_stroke(from - d / 2., y - d / 2., d, s, ring);
        }
    }
}

/// The note that gets a star, if this event is about one that was hit in full.
fn hit_in_full(event: &HitEvent) -> Option<usize> {
    let of_note = matches!(
        event.kind,
        HitKind::Perfect | HitKind::Golden | HitKind::Streak
    );
    let full = event.animated && event.coverage >= FULL_NOTE;
    (of_note && full && event.age_ms < star_effects::HIT_MS).then_some(event.note)
}

/// Sparks that one singer throws at a time; fewer where many sing.
fn sparks_per_slot(singers: usize) -> usize {
    match singers {
        0..=1 => 6,
        2 => 4,
        _ => 3,
    }
}

/// Stars and sparks in the small explosion of one singer.
fn pop_stars(singers: usize) -> usize {
    5 * sparks_per_slot(singers)
}

/// How many milliseconds ago somebody hit a golden note at this moment of it. `sung` has
/// the moment of every voice and what was sung until then. The surroundings of a stretch
/// that was hit belong to it, or single stars would stay at the ends of a note that
/// counts as hit in full.
fn reached(sung: &[(f64, Vec<SungRun>)], note: usize, ms: f64) -> Option<f64> {
    const NEAR_MS: f64 = 120.0;
    let ages = sung.iter().flat_map(|(heard_ms, runs)| {
        let near = move |run: &&SungRun| {
            let stretch = run.start_ms - NEAR_MS..=run.end_ms + NEAR_MS;
            run.hit && run.note == note && stretch.contains(&ms)
        };
        let age = move |run: &SungRun| heard_ms - ms.clamp(run.start_ms, run.end_ms);
        runs.iter().filter(near).map(age)
    });
    ages.reduce(f64::max)
}

/// The stars on the golden notes, and the sparks where somebody holds one or has just
/// held it.
fn draw_golden_notes(list: &mut DrawList, sheet: &Sheet, view: &GameplayView<'_>, show: &Show) {
    let (s, now_ms) = (sheet.layout.scale, sheet.now_ms);
    let notes = &sheet.model.notes;
    // The slowest microphone answers half a second late.
    let from_ms = now_ms - star_effects::SPARK_MS - sheet::PITCH_HOLD_MS - 600.0;
    let shown = |n: &NoteTiming| {
        let sung = n.start_ms <= now_ms && n.end_ms >= from_ms;
        n.golden && (sung || sheet::visible(n.start_ms, n.end_ms, now_ms))
    };
    let Some(first) = notes.iter().find(|n| shown(n)) else {
        return;
    };
    let from_ms = first.start_ms - sheet::PITCH_HOLD_MS;
    let sung: Vec<_> = sheet
        .places()
        .map(|(_, player)| {
            let heard_ms = show.singers[player].voice.heard_ms(now_ms);
            let (samples, tolerance) = (&view.samples[player], view.tolerance(player));
            let runs = sheet::sung_runs(samples, notes, from_ms, heard_ms, tolerance);
            (heard_ms, runs)
        })
        .collect();

    for (i, n) in notes.iter().enumerate().filter(|(_, n)| shown(n)) {
        let result = result_of(sheet, view.note_hits, i);
        let visual = sheet::note_visual(n.start_ms, n.end_ms, now_ms, result);
        if visual == NoteVisual::ElapsedMiss {
            continue;
        }
        let (x, w) = sheet.bar(n);
        let h = sheet.note_height;
        let stars = Golden {
            note: Rect::new(x, sheet.y(n.pitch) - h / 2.0, w, h),
            seen: sheet.seen(),
            seed: (i as u64) << 8 | sheet.singers[0] as u64,
            now_ms,
            share: if sheet.own.is_some() { 0.6 } else { 1.0 },
            scale: s,
        };
        let moment = |along: f32| n.start_ms + (n.end_ms - n.start_ms) * f64::from(along);
        star_effects::golden(list, &stars, |along| reached(&sung, i, moment(along)));
    }

    let per_slot = sparks_per_slot(view.samples.len());
    for ((place, player), (heard_ms, runs)) in sheet.places().zip(&sung) {
        let (top, band) =
            sheet::player_band(place, sheet.singers.len(), sheet.note_height, 2.0 * s);
        for run in runs.iter().filter(|run| run.hit && notes[run.note].golden) {
            let held = Held {
                from_ms: run.start_ms,
                to_ms: run.end_ms,
                y: sheet.y(run.pitch) - sheet.note_height / 2.0 + top + band / 2.0,
                height: band,
                color: player_color(player),
                seed: player as u64,
            };
            star_effects::ignite(list, &held, *heard_ms, per_slot, s, |ms| sheet.x(ms));
        }
    }
}

/// The stars that fly apart after a perfect line, above everything but the
/// cards.
fn draw_bursts(list: &mut DrawList, sheets: &[Sheet], feedback: &PerformanceFeedback) {
    let bursts = feedback.bursts();
    let stars = star_effects::BOOM_STARS / bursts.len().max(1);
    for (sheet, burst) in sheets
        .iter()
        .flat_map(|sheet| bursts.iter().map(move |burst| (sheet, burst)))
        .filter(|(sheet, burst)| sheet.sings(burst.player))
    {
        let Some(line) = sheet.model.lines.get(burst.line) else {
            continue;
        };
        let (left, right) = sheet.seen();
        let place = |note: &NoteTiming| {
            let x = sheet.x((note.start_ms + note.end_ms) / 2.0);
            [x.clamp(left, right), sheet.y(note.pitch)]
        };
        let notes = &sheet.model.notes[line.first..line.last];
        let places: Vec<_> = notes.iter().map(place).collect();
        let y = notes
            .last()
            .map_or(sheet.panel.centery(), |n| sheet.y(n.pitch));
        let boom = Boom {
            center: [sheet.layout.playhead_x, y],
            share: 0.55,
            notes: &places,
            color: player_color(burst.player),
            stars,
            seed: (burst.line << 8 | burst.player) as u64,
            age_ms: burst.age_ms,
            size: sheet.star_size(),
            scale: sheet.layout.scale,
            words: &[Rect::new(
                left,
                sheet.panel.bottom(),
                right - left,
                f32::MAX,
            )],
        };
        star_effects::boom(list, &boom);
    }
}

// ------------------------------------------------------------------ HUD

/// A button of the singing screen: its place, its words and what it does.
pub type HudButton = (Rect, String, Command);

fn vocal_caption(level: i64) -> String {
    crate::pad::caption_with(
        "K",
        &format!("{} {level} %", tr("Original vocals")),
        &[("K", &[PadSign::RightShoulder])],
        " · ",
    )
}

fn view_caption(view: StageView) -> String {
    crate::pad::caption_with(
        "V",
        tr(crate::settings_page::stage_view_name(view)),
        &[("V", &[PadSign::LeftShoulder])],
        " · ",
    )
}

/// Drawn HUD controls and their mouse targets share translated physical bounds.
pub fn hud_controls(
    text: &mut TextRenderer,
    difficulty: &str,
    can_skip: bool,
    view: StageView,
    vocal_level: i64,
    w: f32,
    h: f32,
) -> Vec<HudButton> {
    let captions = vec![
        (
            // Difficulty is in the actions menu, without a direct pad button.
            caption("D", &capitalized(tr(difficulty))),
            Command::Difficulty,
        ),
        (view_caption(view), Command::View),
        (vocal_caption(vocal_level), Command::ToggleVocals),
        (caption("P", tr("Pause")), Command::Pause),
        (caption("Esc", tr("Leave")), Command::Back),
    ];
    hud_row(text, captions, can_skip, w, h)
}

/// Buttons side by side, up to the right edge.
fn hud_row(
    text: &mut TextRenderer,
    mut captions: Vec<(String, Command)>,
    can_skip: bool,
    w: f32,
    h: f32,
) -> Vec<HudButton> {
    let s = sheet::viewport_scale(w, h);
    // Measure with Skip even when hidden. The other targets stay put and
    // the song title keeps at least one third of the screen in every language.
    captions.insert(0, (caption("S", tr("Skip")), Command::Skip));
    // Reserve the widest state so the pointer stays over the same control.
    let mut measure = |caption: &str| text.measure(caption, FontSpec::body(18.0 * s), None).0;
    let mut widths: Vec<_> = captions
        .iter()
        .map(|(caption, command)| match command {
            Command::ToggleVocals => measure(&vocal_caption(100)),
            Command::View => StageView::ALL
                .into_iter()
                .map(|view| measure(&view_caption(view)))
                .fold(0.0, f32::max),
            _ => measure(caption),
        })
        .collect();
    let gaps = 8.0 * s * widths.len().saturating_sub(1) as f32;
    let padding = 24.0 * s;
    let room = w * (2.0 / 3.0) - 102.0 * s - gaps - padding * widths.len() as f32;
    let scale = (room / widths.iter().sum::<f32>()).clamp(0.0, 1.0);
    for width in &mut widths {
        *width = *width * scale + padding;
    }
    let mut x = w - 40.0 * s - widths.iter().sum::<f32>() - gaps;
    captions
        .into_iter()
        .zip(widths)
        .map(|((caption, command), width)| {
            let rect = Rect::new(x, 24.0 * s, width, 34.0 * s);
            x += width + 8.0 * s;
            (rect, caption, command)
        })
        .skip(usize::from(!can_skip))
        .collect()
}

fn capitalized(word: &str) -> String {
    let mut rest = word.chars();
    let first = rest.next().map(|c| c.to_uppercase().to_string());
    first.unwrap_or_default() + rest.as_str()
}

/// Where the artist has to end: before the crown of the first card, which may
/// come to any player at any time.
fn artist_end(layout: &StageLayout, crowned: bool) -> f32 {
    match crowned && layout.players > 1 {
        true => crown_spot(layout, 0).x - 8.0 * layout.scale,
        false => layout.width,
    }
}

/// Song title on the left, buttons on the right.
#[allow(clippy::too_many_arguments)]
fn draw_header(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    song: &rsing_format::Song,
    buttons: Vec<HudButton>,
    show: &Show,
    artist_end: f32,
    w: f32,
    h: f32,
) {
    let s = sheet::viewport_scale(w, h);
    // The title ends before the buttons, whether they are visible or not.
    let title_w = (buttons[0].0.x - 60.0 * s).min(w * 0.5);
    let start = list.items.len();
    let artist_w = title_w.min(artist_end - 40.0 * s);
    let mut line = |list: &mut DrawList, value: &str, y: f32, size: f32, alpha: f32, room: f32| {
        let color = ON_SCRIM.with_alpha(alpha);
        let font = FontSpec::body(size * s);
        label(text, gpu, list, value, 40.0 * s, y * s, font, color, room);
    };
    line(list, &song.metadata.title, 20.0, 23.0, 1.0, title_w);
    line(list, &song.metadata.artist, 48.0, 18.0, 0.85, artist_w);
    list.outline_since(start, 1.4 * s, Color::BLACK.with_alpha(0.5));
    for (rect, caption, command) in buttons {
        let skip = command == Command::Skip;
        let alpha = if skip { 1.0 } else { show.controls_alpha() };
        if alpha <= 0.0 {
            continue;
        }
        let start = list.items.len();
        draw_hud_button(text, gpu, list, rect, &caption, s);
        list.present_since(start, [0.0, 0.0], alpha);
    }
}

fn hud_text(text: &mut TextRenderer, rect: Rect, caption: &str, s: f32) -> (String, FontSpec) {
    crate::starlight::fit(
        text,
        caption,
        FontSpec::body(17.0 * s),
        rect.w - 14.0 * s,
        0.65,
    )
}

pub(crate) fn draw_hud_button(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    rect: Rect,
    caption: &str,
    s: f32,
) {
    list.rrect(rect.x, rect.y, rect.w, rect.h, 12.0 * s, PANEL);
    list.rrect_stroke(rect.x, rect.y, rect.w, rect.h, 12.0 * s, s, PANEL_BORDER);
    let (caption, font) = hud_text(text, rect, caption, s);
    let y = rect.centery() - font.size * 0.65;
    crate::starlight::centered(text, gpu, list, &caption, rect.centerx(), y, font, TEXT_DIM);
}

fn score_font(size: f32) -> FontSpec {
    FontSpec {
        family: FontFamily::Body,
        weight: Weight::SemiBold,
        size,
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_card(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    view: &GameplayView<'_>,
    show: &Show,
    player: usize,
) {
    let s = layout.scale;
    let still = crate::motion::policy().reduced();
    let card = layout.card(player);
    let singer = &show.singers[player];
    let color = player_color(player);
    let Rect { x, y, w, h } = card;
    panel(list, card, s, color);

    // Good form glows from below; a weak one is only calm.
    let heat = ((singer.heat - 0.3) / 0.7).clamp(0.0, 1.0);
    if heat > 0.0 {
        let start = list.items.len();
        let rise = 30.0 * s * heat;
        let glow = color.lerp(ACCENT_HOT, heat * 0.6).with_alpha(0.42 * heat);
        list.soft_light(x - 0.1 * w, y + h - rise, 1.2 * w, 2.0 * rise, glow);
        let inset = 3.0 * s;
        list.clip_since(start, Rect::new(x + inset, y, w - 2.0 * inset, h - s));
    }
    let streak = view.feedback.and_then(|f| {
        f.events()
            .iter()
            .rev()
            .find(|e| e.player == player && e.kind == HitKind::Streak && e.animated)
    });
    let moments = [
        (streak.map(|e| e.age_ms), 750.0, color),
        (singer.record_ms, 1_000.0, GOLD),
        (
            show.crown
                .filter(|c| c.player == player && c.from.is_some())
                .map(|c| c.age_ms),
            500.0,
            color,
        ),
    ];
    for (age, duration, color) in moments {
        let lively = !still && show.options().effects;
        let Some(age) = age.filter(|age| lively && *age < duration) else {
            continue;
        };
        let a = (1.0 - age / duration) as f32;
        list.glow_rrect(x, y, w, h, 20.0 * s, color, a * 0.5);
        list.rrect_stroke(x, y, w, h, 20.0 * s, 2.0 * s, color.with_alpha(a));
    }

    player_mark(list, player, (x + 27.0 * s, y + 21.0 * s), 15.0 * s, color);
    let mut name_w = w - 62.0 * s;
    let gap = 10.0 * s;
    let mixed = view.difficulties.windows(2).any(|pair| pair[0] != pair[1]);
    let voice = view.voice_of.get(player).copied().unwrap_or(0);
    // Points of different difficulties are not worth the same.
    let level = view.difficulties.get(player).filter(|_| mixed);
    let part = view.part_name(voice);
    // Narrow cards have no room for a level in the first row, but beside a
    // smaller score.
    let narrow = layout.players > 4 && level.is_some();
    let two_badges = level.is_some() && part.is_some() && !narrow;
    let mut name = view.names.get(player).cloned().unwrap_or_default();
    let (mut name_font, mut name_y) = (FontSpec::body(19.0 * s), 8.0 * s);
    let font = FontSpec::body(18.0 * s);
    let mut badge = |text: &mut TextRenderer, (badge, font, badge_w): Fitted, row, color| {
        let left = x + w - 18.0 * s - badge_w;
        label(
            text,
            gpu,
            list,
            &badge,
            left,
            y + row,
            font,
            color,
            badge_w + s,
        );
    };
    if let Some(level) = level.filter(|_| !narrow) {
        let needed = text.measure(&name, name_font, None).0 + gap;
        let room = (name_w - needed).max(name_w * 0.5);
        let fitted = fit_width(text, tr(level.as_str()), font, room, 0.85);
        name_w -= fitted.2 + gap;
        badge(text, fitted, 9.0 * s, TEXT_MUTED);
    }
    if let Some(part) = &part {
        if two_badges {
            // Above the record, beside the score.
            let fitted = fit_width(text, part, font, 104.0 * s, 0.85);
            badge(text, fitted, 29.0 * s, TEXT_DIM);
        } else {
            let row = [(&*name, name_font), (&**part, font)];
            let [own, beside] = name_and_part(text, row, name_w, gap);
            // Smaller letters keep their center.
            name_y += (name_font.size - own.1.size) * 0.64;
            let down = 9.0 * s + (font.size - beside.1.size) * 0.64;
            badge(text, beside, down, TEXT_DIM);
            (name, name_font) = (own.0, own.1);
        }
    }
    label(
        text,
        gpu,
        list,
        &name,
        x + 44.0 * s,
        y + name_y,
        name_font,
        TEXT_DIM,
        name_w,
    );

    let score = view.score(player);
    let shown = score_label(score);
    let start = list.items.len();
    let size = if narrow { 32.0 } else { 41.0 };
    let font = score_font(size * s);
    label(
        text,
        gpu,
        list,
        &shown,
        x + 19.0 * s,
        // Smaller digits keep their center.
        y + (27.0 + (41.0 - size) * 0.64) * s,
        font,
        TEXT,
        w - 38.0 * s,
    );
    let score_w = text.measure(&shown, font, None).0;
    let punch = view.feedback.map_or(1.0, |f| f.score_scale(player));
    if punch != 1.0 {
        let center = [x + 19.0 * s + score_w / 2.0, y + 53.0 * s];
        list.scale_since(start, center, punch);
    }
    if let Some(level) = level.filter(|_| narrow) {
        let right = x + w - 18.0 * s;
        let room = right - (x + 27.0 * s + score_w);
        let font = FontSpec::body(16.0 * s);
        let (level, font, level_w) = fit_width(text, tr(level.as_str()), font, room, 0.7);
        let top = y + 53.0 * s - font.size * 0.64;
        let left = right - level_w;
        label(
            text,
            gpu,
            list,
            &level,
            left,
            top,
            font,
            TEXT_MUTED,
            level_w + s,
        );
    }
    if let Some(record) = show.record(player).filter(|_| !narrow) {
        // Two badges leave less room above it.
        let down = if two_badges { 49.0 } else { 44.0 };
        let left = x + score_w + 70.0 * s;
        let place = Rect::new(left, y + down * s, card.right() - left, 0.0);
        draw_record_name(text, gpu, list, place, record, show.record_name_alpha(), s);
    }
    // Unknown where the rules of a round change the points.
    let attainable = view.attainable.get(player).copied();
    // The holder of the record is named in this place for a moment, and a narrow
    // card has the level there.
    let named = show.record(player).is_some_and(|r| !r.holder.is_empty());
    let free = if narrow {
        0.0
    } else if named {
        1.0 - show.record_name_alpha()
    } else {
        1.0
    };
    if free > 0.0 {
        let start = list.items.len();
        let width = (w - 152.0 * s).min(100.0 * s);
        let place = Rect::new(
            card.right() - 20.0 * s - width,
            y + 47.0 * s,
            width,
            22.0 * s,
        );
        let (kind, extras) = (show.options().extra, &singer.extras);
        draw_extra(text, gpu, list, kind, extras, attainable, color, place, s);
        list.present_since(start, [0.0, 0.0], free);
    }

    let track = Rect::new(x + 20.0 * s, y + h - 17.0 * s, w - 40.0 * s, 6.0 * s);
    if let Some(notice) = view.mic_notice(player) {
        let icon = Rect::new(track.x, track.y - 4.0 * s, 16.0 * s, 16.0 * s);
        draw_icon(list, "mic", icon, DANGER);
        let font = FontSpec::body(18.0 * s);
        let (lx, ly) = (track.x + 22.0 * s, track.y - 7.0 * s);
        label(
            text,
            gpu,
            list,
            tr(notice),
            lx,
            ly,
            font,
            DANGER,
            track.w - 22.0 * s,
        );
        return;
    }
    let record = show.record(player).map(|record| record.score);
    let points = (score, attainable.unwrap_or(score));
    draw_star_track(list, track, singer, record, color, points, s);
}

/// The name of the record holder, for the first seconds of the song, at the
/// right end of its place.
fn draw_record_name(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    place: Rect,
    record: &SongRecord,
    alpha: f32,
    s: f32,
) {
    if alpha <= 0.0 || record.holder.is_empty() || place.w < 40.0 * s {
        return;
    }
    let font = FontSpec::body(18.0 * s);
    let w = text.measure(&record.holder, font, None).0.min(place.w);
    let x = place.right() - 20.0 * s - w;
    let y = place.y;
    let icon = Rect::new(x - 20.0 * s, y + 4.0 * s, 15.0 * s, 15.0 * s);
    draw_icon(list, "trophy", icon, GOLD.with_alpha(alpha));
    let color = TEXT_DIM.with_alpha(alpha);
    label(text, gpu, list, &record.holder, x, y, font, color, w + s);
}

/// Points on the way to 10,000 with the stars, the record and what is still
/// within reach.
fn draw_star_track(
    list: &mut DrawList,
    track: Rect,
    singer: &Singer,
    record: Option<i64>,
    color: Color,
    (score, attainable): (i64, i64),
    s: f32,
) {
    let still = crate::motion::policy().reduced();
    let at = |points: i64| track.w * (points as f32 / 10_000.0).clamp(0.0, 1.0);
    let radius = track.h / 2.0;
    list.rrect(track.x, track.y, track.w, track.h, radius, SURFACE_SOFT);
    let reachable = color.with_alpha(0.28);
    list.rrect(track.x, track.y, at(attainable), track.h, radius, reachable);
    if score > 0 {
        let w = at(score).max(track.h);
        list.gradient(
            track.x, track.y, w, track.h, radius, color, ACCENT_HOT, true,
        );
    }
    // The first star needs a single point, so it has no mark.
    for (index, &points) in STAR_POINTS[1..].iter().enumerate() {
        let reached = score >= points;
        let newest = reached && singer.stars == index + 2;
        let pop = singer
            .star_ms
            .filter(|age| newest && !still && *age < 330.0)
            .map_or(0.0, |age| (age / 330.0 * std::f64::consts::PI).sin() as f32);
        let d = 14.0 * s * (1.0 + 0.4 * pop);
        let (cx, cy) = (track.x + at(points), track.centery());
        // A dark rim keeps the star apart from the track.
        let rim = d + 5.0 * s;
        list.circle(cx - rim / 2.0, cy - rim / 2.0, rim, PANEL);
        let shade = if reached {
            GOLD
        } else {
            TEXT_MUTED.with_alpha(0.75)
        };
        let icon = Rect::new(cx - d / 2.0, cy - d / 2.0, d, d);
        draw_icon(
            list,
            if reached { "star" } else { "star_outline" },
            icon,
            shade,
        );
        let spark = singer
            .star_ms
            .filter(|age| newest && !still && *age < 500.0);
        if let Some(age) = spark {
            let t = (age / 500.0) as f32;
            for i in 0..5 {
                let angle = i as f32 * 1.2566 - 1.57;
                let reach = (8.0 + 18.0 * t) * s;
                let (x, y) = (cx + angle.cos() * reach, cy + angle.sin() * reach);
                let d = 5.0 * s * (1.0 - t);
                let gold = GOLD.with_alpha(1.0 - t);
                list.star(x - d / 2.0, y - d / 2.0, d, 4, 0.35, 0.0, gold);
            }
        }
    }
    if let Some(record) = record {
        let x = track.x + at(record);
        let beaten = singer.record_ms.is_some();
        let gold = GOLD.with_alpha(if beaten { 0.45 } else { 1.0 });
        let (w, h) = (2.5 * s, 16.0 * s);
        list.rrect(x - w / 2.0, track.centery() - h / 2.0, w, h, w / 2.0, gold);
    }
}

/// One quiet row: name and score.
fn draw_slim_card(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    r: Rect,
    view: &GameplayView<'_>,
    player: usize,
) {
    let s = r.h / 40.0;
    let color = player_color(player);
    list.rrect(r.x, r.y, r.w, r.h, 12.0 * s, PANEL.with_alpha(0.92));
    let mark = (r.x + 20.0 * s, r.centery());
    player_mark(list, player, mark, 14.0 * s, color);
    let score = score_label(view.score(player));
    let font = score_font(24.0 * s);
    let score_w = text.measure(&score, font, None).0;
    let x = r.right() - 16.0 * s - score_w;
    label(
        text,
        gpu,
        list,
        &score,
        x,
        r.y + 5.0 * s,
        font,
        TEXT,
        score_w + s,
    );
    let (name, shade) = match view.mic_notice(player) {
        Some(notice) => (tr(notice), DANGER),
        None => (view.names.get(player).map_or("", String::as_str), TEXT_DIM),
    };
    let left = r.x + 36.0 * s;
    let font = FontSpec::body(18.0 * s);
    label(
        text,
        gpu,
        list,
        name,
        left,
        r.y + 9.0 * s,
        font,
        shade,
        x - left - 8.0 * s,
    );
}

/// Lead of one of exactly two singers of the same voice, between their cards.
fn draw_duel(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    view: &GameplayView<'_>,
    show: &Show,
) {
    let Some(r) = layout.duel().filter(|_| show.compared(2)) else {
        return;
    };
    let s = layout.scale;
    let gap = view.score(0) - view.score(1);
    let leader = usize::from(gap < 0);
    let bar = Rect::new(r.centerx() - 30.0 * s, r.y + 56.0 * s, 60.0 * s, 5.0 * s);
    underlay(list, bar, s);
    list.rrect(
        bar.x,
        bar.y,
        bar.w,
        bar.h,
        bar.h / 2.0,
        ON_SCRIM.with_alpha(0.25),
    );
    let share = (gap.unsigned_abs() as f32 / CLEAR_LEAD).min(1.0);
    let w = bar.w / 2.0 * share;
    let x = bar.centerx() - if leader == 0 { w } else { 0.0 };
    let color = player_color(leader);
    list.rrect(x, bar.y, w, bar.h, bar.h / 2.0, color);
    list.rrect(
        bar.centerx() - s,
        bar.y - 2.0 * s,
        2.0 * s,
        bar.h + 4.0 * s,
        0.0,
        ON_SCRIM,
    );
    if gap != 0 {
        let value = format!("+{}", gap.unsigned_abs());
        let font = score_font(21.0 * s);
        let start = list.items.len();
        let shade = color.lerp(Color::WHITE, 0.35);
        let y = r.y + 26.0 * s;
        crate::starlight::centered(text, gpu, list, &value, r.centerx(), y, font, shade);
        list.outline_since(start, 1.6 * s, Color::BLACK.with_alpha(0.7));
    }
}

/// The crown at rest, on the upper right edge of a card.
fn crown_spot(layout: &StageLayout, player: usize) -> Rect {
    let (s, card) = (layout.scale, layout.card(player));
    let d = 26.0 * s;
    let (x, y) = (card.right() - 32.0 * s, card.y - 3.0 * s);
    Rect::new(x - d / 2.0, y - d / 2.0, d, d)
}

/// The leader wears the crown; it jumps when the lead changes.
fn draw_crown(list: &mut DrawList, layout: &StageLayout, show: &Show) {
    const JUMP_MS: f64 = 400.0;
    let Some(crown) = show.crown.filter(|c| c.player < layout.players) else {
        return;
    };
    let s = layout.scale;
    let place = |player: usize| {
        let spot = crown_spot(layout, player);
        (spot.centerx(), spot.centery())
    };
    let (mut x, mut y) = place(crown.player);
    let t = (crown.age_ms / JUMP_MS) as f32;
    let from = crown.from.filter(|p| *p < layout.players && t < 1.0);
    if let Some(from) = from.filter(|_| !crate::motion::policy().reduced()) {
        let (fx, fy) = place(from);
        let e = crate::motion::ease(f64::from(t));
        x = fx + (x - fx) * e;
        y = fy + (y - fy) * e - 30.0 * s * (e * std::f32::consts::PI).sin();
    }
    let d = 26.0 * s;
    let rect = Rect::new(x - d / 2.0, y - d / 2.0, d, d);
    list.soft_light(x - d, y - d, 2.0 * d, 2.0 * d, GOLD.with_alpha(0.25));
    draw_icon(list, "crown", rect, GOLD);
}

/// The part of the song that a time bar stands for, and where it is now.
#[derive(Clone, Copy, Debug)]
struct SongSpan {
    from: f64,
    to: f64,
    now: f64,
}

impl SongSpan {
    fn new(sheets: &[Sheet], view: &GameplayView<'_>) -> Self {
        let last = sheets.iter().map(|sheet| sheet.model.end_ms());
        let last = || last.fold(0.0, f64::max);
        Self {
            from: view.playback_start_ms.unwrap_or(0.0),
            to: view.audio_duration_ms.unwrap_or_else(last),
            now: sheets[0].now_ms,
        }
    }

    fn total(&self) -> f64 {
        (self.to - self.from).max(1.0)
    }

    /// Where this moment stands on a bar.
    fn x(&self, bar: Rect, ms: f64) -> f32 {
        bar.x + bar.w * ((ms - self.from) / self.total()).clamp(0.0, 1.0) as f32
    }

    /// What stands at both ends of the bar: the time so far, and the whole or the
    /// remaining one.
    fn times(&self, remaining: bool) -> [String; 2] {
        let total = self.total();
        let sung = (self.now - self.from).clamp(0.0, total);
        let end = if remaining {
            format!("-{}", mmss(total - sung))
        } else {
            mmss(total)
        };
        [mmss(sung), end]
    }
}

/// What the time bar of every singing screen tells about one voice: where there is
/// something to sing, so breaks can be seen coming, the chorus, and how well each
/// line went.
fn draw_lane(list: &mut DrawList, lane: Rect, sheet: &Sheet, show: &Show, span: SongSpan, s: f32) {
    let (model, radius) = (sheet.model, (lane.h / 2.0).min(1.5 * s));
    let mut stretch = |from: f64, to: f64, color: Color| {
        let (x0, x1) = (span.x(lane, from), span.x(lane, to));
        if x1 > x0 {
            list.rrect(x0, lane.y, (x1 - x0).max(1.0), lane.h, radius, color);
        }
    };
    stretch(span.from, span.to, ON_SCRIM.with_alpha(0.14));
    for &(from, to) in &model.sections {
        stretch(from, to, ON_SCRIM.with_alpha(0.32));
    }
    for &(from, to) in &model.choruses {
        stretch(from, to, ON_SCRIM.with_alpha(0.30));
    }
    for (index, line) in model.lines.iter().enumerate() {
        if let Some(result) = show.line_result(sheet.voice, index) {
            stretch(line.start_ms, line.end_ms, line_color(f64::from(result)));
        }
    }
}

/// The needle of a time bar.
fn draw_now(list: &mut DrawList, bar: Rect, span: SongSpan, h: f32, s: f32) {
    let (x, w) = (span.x(bar, span.now), 4.0 * s);
    let y = bar.centery() - h / 2.0;
    list.rrect(x - w / 2.0, y, w, h, w / 2.0, ON_SCRIM);
}

/// Song position, sung stretches and how well each line went: one lane per
/// voice on the stage.
fn draw_time_bar(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    sheets: &[Sheet],
    view: &GameplayView<'_>,
    show: &Show,
) {
    let s = layout.scale;
    let span = SongSpan::new(sheets, view);
    let r = layout.time_bar();
    let first = layout.lane(0);
    let lanes = layout.lane(sheets.len() - 1).bottom() - first.y;
    underlay(list, Rect::new(first.x, first.y, first.w, lanes), s);
    for sheet in sheets {
        draw_lane(list, layout.lane(sheet.storey), sheet, show, span, s);
    }
    draw_now(list, r, span, lanes + 10.0 * s, s);

    let font = FontSpec::body(18.0 * s);
    let y = r.centery() - 12.0 * s;
    let [sung, end] = span.times(show.options().time_remaining);
    let start = list.items.len();
    label(
        text,
        gpu,
        list,
        &sung,
        40.0 * s,
        y,
        font,
        ON_SCRIM,
        60.0 * s,
    );
    let tw = text.measure(&end, font, None).0;
    let x = layout.width - 40.0 * s - tw;
    label(text, gpu, list, &end, x, y, font, ON_SCRIM, tw + s);
    list.outline_since(start, 1.2 * s, Color::BLACK.with_alpha(0.5));
}

/// A dark bed that keeps thin bars visible on every background.
fn underlay(list: &mut DrawList, bar: Rect, s: f32) {
    let pad = 2.0 * s;
    let (w, h) = (bar.w + 2.0 * pad, bar.h + 2.0 * pad);
    let shade = SCRIM.with_alpha(0.45);
    list.rrect(bar.x - pad, bar.y - pad, w, h, h / 2.0, shade);
}

/// Color of a finished line: as in the results, but a badly sung one is red
/// instead of muted.
fn line_color(coverage: f64) -> Color {
    match LineGrade::from_coverage(coverage) {
        LineGrade::Almost | LineGrade::Quiet => DANGER.lerp(SCRIM, 0.35),
        _ => grade_color(coverage),
    }
}

/// Format milliseconds as `m:ss` (e.g. `3:45`).
pub(crate) fn mmss(ms: f64) -> String {
    let total_seconds = (ms / 1000.0).round().max(0.0) as i64;
    format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
}

/// Time to the next entry in a long rest of all voices that are sung.
#[allow(clippy::too_many_arguments)]
fn draw_break(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    r: Rect,
    s: f32,
    view: &GameplayView<'_>,
    rest: Option<Rest>,
    now_ms: f64,
    alpha: f32,
) {
    let Some(rest) = rest.filter(|r| r.to_ms.is_finite() && alpha > 0.0) else {
        return;
    };
    let from = rest.from_ms.max(view.playback_start_ms.unwrap_or(0.0));
    let remaining = (rest.to_ms - now_ms).max(0.0);
    let share = (remaining / (rest.to_ms - from).max(1.0)).clamp(0.0, 1.0) as f32;
    let start = list.items.len();
    let (pad_x, pad_y) = (22.0 * s, 46.0 * s);
    list.rrect(
        r.x - pad_x,
        r.y - pad_y,
        r.w + 2.0 * pad_x,
        pad_y + 24.0 * s,
        18.0 * s,
        SCRIM.with_alpha(0.55),
    );
    list.rrect(r.x, r.y, r.w, r.h, r.h / 2.0, ON_SCRIM.with_alpha(0.2));
    // It shrinks towards the middle, like the time that is left.
    let w = r.w * share;
    let x = r.centerx() - w / 2.0;
    list.gradient(x, r.y, w, r.h, r.h / 2.0, ACCENT, ACCENT2, true);
    let seconds = ((remaining / 1000.0).ceil() as i64).to_string();
    let font = score_font(26.0 * s);
    let y = r.y - 39.0 * s;
    crate::starlight::centered(text, gpu, list, &seconds, r.centerx(), y, font, ON_SCRIM);
    list.present_since(start, [0.0, 0.0], alpha);
}

// --------------------------------------------------- two voices at a time

/// Beside a storey: the marks of its singers, in a bracket around their notes
/// and their lyrics.
fn draw_margin(list: &mut DrawList, layout: &StageLayout, sheet: &Sheet) {
    let s = layout.scale;
    let margin = layout.margin(sheet.storey);
    let start = list.items.len();
    let (x, right) = (margin.right() - 20.0 * s, margin.right() - 6.0 * s);
    let (top, bottom) = (margin.y + 8.0 * s, margin.bottom() - 8.0 * s);
    let (thick, line) = (2.0 * s, ON_SCRIM.with_alpha(0.55));
    let corners = [
        [x, top, x, bottom],
        [x, top, right, top],
        [x, bottom, right, bottom],
    ];
    for [x0, y0, x1, y1] in corners {
        let bed = SCRIM.with_alpha(0.45);
        list.line(x0, y0, x1, y1, 3.0 * thick, bed);
    }
    for [x0, y0, x1, y1] in corners {
        list.line(x0, y0, x1, y1, thick, line);
    }
    if !layout.own_sheets() {
        // The marks stand beside the notes, closer together when many sing.
        let singers = sheet.singers.len() as f32;
        let step = (sheet.panel.h / s - 2.0).max(0.0) / singers;
        let step = step.min(28.0);
        let (w, h) = (28.0 * s, (singers * step + 2.0) * s);
        let y = sheet.panel.centery() - h / 2.0;
        list.rrect(x - w / 2.0, y, w, h, w / 2.0, SCRIM.with_alpha(0.94));
        for (place, player) in sheet.places() {
            let y = y + (1.0 + (place as f32 + 0.5) * step) * s;
            player_mark(list, player, (x, y), 15.0 * s, player_color(player));
        }
    }
    list.present_since(start, [0.0, 0.0], 0.5 + 0.5 * sheet.lit);
}

/// Beside an own note sheet: whose it is.
fn draw_field_mark(list: &mut DrawList, layout: &StageLayout, sheet: &Sheet, place: usize) {
    let s = layout.scale;
    let (x, y) = layout.field_mark(sheet.storey, place);
    let start = list.items.len();
    let bed = 28.0 * s;
    let (left, top) = (x - bed / 2.0, y - bed / 2.0);
    list.circle(left, top, bed, SCRIM.with_alpha(0.94));
    let player = sheet.singers[0];
    player_mark(list, player, (x, y), 15.0 * s, player_color(player));
    list.present_since(start, [0.0, 0.0], 0.5 + 0.5 * sheet.lit);
}

/// Above the words of a voice, where the score cards are missing: who sings
/// them.
fn draw_singers(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    sheet: &Sheet,
    view: &GameplayView<'_>,
) {
    let s = layout.scale;
    let area = layout.words(sheet.storey);
    let (font, mark) = (FontSpec::body(21.0 * s), 15.0 * s);
    let (gap, pad) = (24.0 * s, 18.0 * s);
    let part = view.part_name(sheet.voice).unwrap_or_default();
    let names = sheet.singers.iter().map(|&player| {
        let name = view.names.get(player).map_or("", String::as_str);
        (Some(player), name)
    });
    // Long names share the width of the lyrics.
    let entries = 1.0 + sheet.singers.len() as f32;
    let room = area.w / entries - gap - mark - 10.0 * s;
    let row: Vec<_> = std::iter::once((None, &*part))
        .chain(names)
        .map(|(player, name)| {
            let (name, font) = crate::starlight::fit(text, name, font, room, 0.65);
            let w = text.measure(&name, font, None).0;
            (player, name, font, w)
        })
        .collect();
    let width = |player: Option<usize>, w: f32| w + player.map_or(0.0, |_| mark + 10.0 * s);
    let total: f32 = row.iter().map(|(player, .., w)| width(*player, *w)).sum();
    let total = total + (row.len() - 1) as f32 * gap;
    let mut x = area.centerx() - total / 2.0;
    let h = 32.0 * s;
    let shade = SCRIM.with_alpha(crate::lyrics::panel_alpha(view.has_video));
    list.rrect(x - pad, area.y, total + 2.0 * pad, h, h / 2.0, shade);
    let center = area.y + h / 2.0;
    for (player, name, font, w) in &row {
        let mut left = x;
        if let Some(player) = *player {
            let at = (x + mark / 2.0, center);
            player_mark(list, player, at, mark, player_color(player));
            left += mark + 10.0 * s;
        }
        let color = ON_SCRIM.with_alpha(if player.is_some() { 1.0 } else { 0.75 });
        let y = center - font.size * 0.64;
        label(text, gpu, list, name, left, y, *font, color, w + s);
        x += width(*player, *w) + gap;
    }
}

/// The field of a voice that rests for long while the other one sings: whose
/// it is, and the seconds until it goes on. `words`: the view without notes.
#[allow(clippy::too_many_arguments)]
fn draw_waiting(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    sheet: &Sheet,
    view: &GameplayView<'_>,
    words: bool,
) {
    let rest = sheet.model.long_rest(sheet.now_ms);
    let rest = rest.filter(|rest| rest.to_ms.is_finite() && sheet.lit < 1.0);
    let Some(rest) = rest else {
        return;
    };
    let remaining = (rest.to_ms - sheet.now_ms).max(0.0);
    let from = rest.from_ms.max(view.playback_start_ms.unwrap_or(0.0));
    let share = (remaining / (rest.to_ms - from).max(1.0)).clamp(0.0, 1.0) as f32;
    let (name, x, y, s) = if words {
        // The names stand above already.
        let y = layout.words(sheet.storey).y + 96.0 * layout.scale;
        (String::new(), layout.width / 2.0, y, layout.scale)
    } else {
        let name = view.part_name(sheet.voice).unwrap_or_default();
        // A small sheet gets smaller words.
        let r = sheet.panel;
        let s = layout.scale.min(r.h / 80.0).min(r.w / 380.0);
        (name, r.centerx(), r.centery() - 6.0 * s, s)
    };
    let start = list.items.len();
    let seconds = ((remaining / 1000.0).ceil() as i64).to_string();
    let (font, small) = (score_font(34.0 * s), FontSpec::body(21.0 * s));
    let (name, small) = crate::starlight::fit(text, &name, small, 300.0 * s, 0.65);
    let number_w = text.measure(&seconds, font, None).0;
    let name_w = text.measure(&name, small, None).0;
    let gap = if name.is_empty() { 0.0 } else { 14.0 * s };
    let left = x - (name_w + gap + number_w) / 2.0;
    let color = ON_SCRIM.with_alpha(0.8);
    let top = |font: FontSpec| y - font.size * 0.64;
    label(
        text,
        gpu,
        list,
        &name,
        left,
        top(small),
        small,
        color,
        name_w + s,
    );
    let number_x = left + name_w + gap;
    label(
        text,
        gpu,
        list,
        &seconds,
        number_x,
        top(font),
        font,
        ON_SCRIM,
        number_w + s,
    );
    // It shrinks towards the middle, like in a rest of everybody.
    let (full, y, h) = (220.0 * s, y + 27.0 * s, 4.0 * s);
    let bar = |w: f32| Rect::new(x - w / 2.0, y, w, h);
    let r = bar(full);
    list.rrect(r.x, r.y, r.w, r.h, h / 2.0, ON_SCRIM.with_alpha(0.2));
    let r = bar(full * share);
    list.gradient(r.x, r.y, r.w, r.h, h / 2.0, ACCENT, ACCENT2, true);
    list.present_since(start, [0.0, 0.0], 1.0 - sheet.lit);
}

// ------------------------------------------------------------- messages

fn message_text(message: &Message) -> String {
    match message.kind {
        HitKind::Perfect => tr("Perfect note!").to_string(),
        HitKind::Golden => tr("Golden moment!").to_string(),
        HitKind::Streak => numbered("{n} in a row!", message.streak),
        HitKind::Vibrato => tr("Vibrato!").to_string(),
        HitKind::Record => tr("New record!").to_string(),
        HitKind::Line(LineGrade::Flawless) => tr("Flawless!").to_string(),
        HitKind::Line(LineGrade::Perfect) => tr("Perfect line!").to_string(),
        HitKind::Line(LineGrade::Great) => tr("Great!").to_string(),
        HitKind::Line(LineGrade::Good) => tr("Good!").to_string(),
        HitKind::Line(LineGrade::Almost) => tr("Almost!").to_string(),
        HitKind::Line(LineGrade::Quiet) => tr("Next line, new luck!").to_string(),
        HitKind::Hit => String::new(),
    }
}

/// Better results speak louder.
fn message_look(kind: HitKind) -> (f32, Option<&'static str>) {
    match kind {
        HitKind::Record => (27.0, Some("trophy")),
        HitKind::Line(LineGrade::Flawless) => (27.0, Some("star")),
        HitKind::Line(LineGrade::Perfect) => (25.0, Some("star")),
        HitKind::Line(LineGrade::Great) => (23.0, Some("sparkle")),
        HitKind::Line(LineGrade::Good) => (21.0, None),
        HitKind::Line(_) => (20.0, None),
        HitKind::Golden => (23.0, Some("star")),
        HitKind::Streak => (24.0, Some("sparkle")),
        HitKind::Perfect | HitKind::Vibrato | HitKind::Hit => (21.0, None),
    }
}

/// Between the parts of a message.
const MESSAGE_GAP: f32 = 9.0;

/// What is written into a message, and how large.
struct MessageLine {
    word: Fitted,
    points: Option<(String, FontSpec)>,
    /// Side of the icon in front, 0 without one.
    icon: f32,
    width: f32,
}

/// Fit a message into its `room`: first everything shrinks, then the points give
/// way, which fly to the score anyway, and at last the word loses its end. So
/// the messages of neighbours never touch.
fn message_line(
    text: &mut TextRenderer,
    word: &str,
    points: Option<String>,
    icon: bool,
    size: f32,
    room: f32,
    s: f32,
) -> MessageLine {
    const SMALLEST: f32 = 0.6;
    let gap = MESSAGE_GAP * s;
    let fonts = |shrink: f32| {
        let word = FontSpec::heading(size * s * shrink);
        (word, score_font(size * 0.86 * s * shrink))
    };
    let icon = if icon { size * 0.8 * s } else { 0.0 };
    let before = if icon > 0.0 { icon + gap } else { 0.0 };
    let mut set = |points: Option<&String>, shrink: f32| {
        let (font, points_font) = fonts(shrink);
        let word_w = text.measure(word, font, None).0;
        let points_w = points.map_or(0.0, |p| text.measure(p, points_font, None).0 + gap);
        (font, points_font, word_w, before + word_w + points_w)
    };
    for points in [points.as_ref(), None] {
        let mut shrink = 1.0;
        let mut fitted = set(points, shrink);
        // Letters do not shrink evenly, so one step may not be enough.
        for _ in 0..4 {
            if fitted.3 <= room || shrink <= SMALLEST {
                break;
            }
            shrink = (shrink * room / fitted.3).max(SMALLEST);
            fitted = set(points, shrink);
        }
        let (font, points_font, word_w, width) = fitted;
        // A pixel more is no reason to cut.
        if width <= room + 2.0 * s {
            return MessageLine {
                word: (word.to_string(), font, word_w),
                points: points.map(|p| (p.clone(), points_font)),
                icon,
                width,
            };
        }
    }
    let font = fonts(SMALLEST).0;
    let word = fit_width(text, word, font, room - before, 1.0);
    MessageLine {
        width: before + word.2,
        word,
        points: None,
        icon,
    }
}

/// One message per player in its reserved place, never above notes or lyrics.
fn draw_message(
    text: &mut TextRenderer,
    gpu: &Gpu,
    list: &mut DrawList,
    layout: &StageLayout,
    feedback: &PerformanceFeedback,
    streaks: bool,
    player: usize,
) {
    let place = layout.message(player);
    let s = layout.scale;
    let wanted = |message: &&Message| streaks || message.kind != HitKind::Streak;
    let Some(message) = feedback.message(player).filter(wanted) else {
        return;
    };
    let word = message_text(message);
    if word.is_empty() {
        return;
    }
    let still = crate::motion::policy().reduced();
    let (size, icon) = message_look(message.kind);
    let points = (message.points > 0).then(|| format!("+{}", message.points));
    let room = place.w - 32.0 * s;
    let line = message_line(text, &word, points, icon.is_some(), size, room, s);
    let (icon_d, gap, total) = (line.icon, MESSAGE_GAP * s, line.width);
    // A single singer reads it at the playhead, several below their cards.
    let center = if layout.players <= 1 {
        place.x + total / 2.0 + 16.0 * s
    } else {
        place.centerx()
    };
    let color = event_color(message.kind);
    let start = list.items.len();
    let pill = Rect::new(
        center - total / 2.0 - 16.0 * s,
        place.y,
        total + 32.0 * s,
        place.h,
    );
    let radius = pill.h / 2.0;
    list.glow_rrect(pill.x, pill.y, pill.w, pill.h, radius, color, 0.35);
    list.rrect(
        pill.x,
        pill.y,
        pill.w,
        pill.h,
        radius,
        SCRIM.with_alpha(0.84),
    );
    let mut x = center - total / 2.0;
    if let Some(icon) = icon {
        let rect = Rect::new(x, pill.centery() - icon_d / 2.0, icon_d, icon_d);
        draw_icon(list, icon, rect, color);
        x += icon_d + gap;
    }
    let mut write = |list: &mut DrawList, value: &str, x: f32, font: FontSpec, color: Color| {
        let y = pill.centery() - font.size * 0.64;
        text.draw(
            &gpu.device,
            &gpu.queue,
            list,
            x,
            y,
            value,
            font,
            color,
            None,
        );
    };
    let (word, font, word_w) = &line.word;
    write(list, word, x, *font, color);
    if let Some((points, font)) = &line.points {
        write(list, points, x + word_w + gap, *font, ON_SCRIM);
    }
    if !still {
        list.scale_since(start, [center, pill.centery()], message.scale());
    }
    list.present_since(start, [0.0, 0.0], message.alpha());
}

/// The game listened, even when there is nothing to praise about a line.
fn draw_quiet_ring(
    list: &mut DrawList,
    layout: &StageLayout,
    feedback: &PerformanceFeedback,
    player: usize,
) {
    let quiet = HitKind::Line(LineGrade::Quiet);
    let calm = feedback
        .events()
        .iter()
        .find(|e| e.player == player && e.kind == quiet && e.age_ms < 420.0);
    if let Some(event) = calm.filter(|_| feedback.message(player).is_none()) {
        let t = (event.age_ms / 420.0) as f32;
        let card = layout.card(player);
        let s = layout.scale;
        let ring = ON_SCRIM.with_alpha(0.35 * (1.0 - t));
        list.rrect_stroke(card.x, card.y, card.w, card.h, 20.0 * s, 2.0 * s, ring);
    }
}

/// Line bonuses fly from the message to the score they belong to.
fn draw_flights(list: &mut DrawList, layout: &StageLayout, feedback: &PerformanceFeedback) {
    let s = layout.scale;
    for flight in feedback.flights().filter(|f| f.player < layout.players) {
        let place = layout.message(flight.player);
        let card = layout.card(flight.player);
        let from = if layout.players <= 1 {
            (place.x + 90.0 * s, place.centery())
        } else {
            (place.centerx(), place.centery())
        };
        let to = (card.x + 60.0 * s, card.y + 52.0 * s);
        let color = player_color(flight.player);
        let at = |t: f32| {
            let lift = 34.0 * s * (t * std::f32::consts::PI).sin();
            (
                from.0 + (to.0 - from.0) * t,
                from.1 + (to.1 - from.1) * t - lift,
            )
        };
        let t = flight.progress();
        for i in (1..6).rev() {
            let behind = at((t - i as f32 * 0.035).max(0.0));
            let d = (11.0 - 1.5 * i as f32) * s;
            let trail = color.with_alpha(0.55 - 0.09 * i as f32);
            list.circle(behind.0 - d / 2.0, behind.1 - d / 2.0, d, trail);
        }
        let (x, y) = at(t);
        let d = 14.0 * s;
        list.soft_light(x - d, y - d, 2.0 * d, 2.0 * d, color.with_alpha(0.6));
        list.star(x - d / 2.0, y - d / 2.0, d, 5, 0.5, 0.0, GOLD);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rap_blocks_stay_inside_the_authored_bar() {
        for width in [3.0, 11.0, 25.0, 200.0] {
            let blocks: Vec<_> = note_blocks(true, 50.0, width, SEEN, 1.0).collect();
            assert_eq!(blocks[0].0, 50.0);
            let (x, w) = *blocks.last().unwrap();
            assert!((x + w - 50.0 - width).abs() < 0.01, "{width}: {blocks:?}");
            assert!(blocks.iter().all(|(_, w)| *w >= 2.9), "{blocks:?}");
        }
        assert_eq!(note_blocks(false, 5.0, 40.0, SEEN, 2.0).count(), 1);
        // The rest of a long note comes when it scrolls into the sheet.
        let all: Vec<_> = note_blocks(true, -900.0, 4_000.0, (-1e9, 1e9), 1.0).collect();
        let seen: Vec<_> = note_blocks(true, -900.0, 4_000.0, SEEN, 1.0).collect();
        let shown = |&&(x, w): &&(f32, f32)| x + w > SEEN.0 && x < SEEN.1;
        assert!(all.iter().filter(shown).eq(seen.iter().filter(shown)));
        assert!(seen.len() < all.len() / 3);
    }

    const SEEN: (f32, f32) = (40.0, 1_240.0);

    #[test]
    fn lines_of_pitches_stay_apart() {
        let lines = |lo, hi| pitch_lines(lo, hi, 280.0).collect::<Vec<_>>();
        assert_eq!(lines(-2.5, 9.5), (-2..=9).collect::<Vec<_>>());
        assert_eq!(lines(-3.0, 63.0).len(), 67);
        assert_eq!(
            lines(-13.0, 600.0),
            (-12..=600).step_by(12).collect::<Vec<_>>()
        );
        assert!(lines(-3.0, 5e6).is_empty());
        assert!(lines(f64::from(i32::MIN), f64::from(i32::MAX)).is_empty());
    }

    /// Such a file filled the memory with every picture.
    #[test]
    fn a_damaged_chart_takes_no_more_than_a_long_one() {
        for damage in [
            "R 4 999999999 0 oh",
            ": 4 4 2147483647 oh",
            ": 4 4 -2147483648 oh",
            "G 4 999999999 2147483647 oh",
        ] {
            let song = rsing_format::parse_song(&format!(
                "#TITLE:a\n#ARTIST:b\n#BPM:120\n#GAP:500\n: 0 4 0 Sing\n{damage}\nE"
            ));
            let voices = SongVoice::all(&song);
            let hits = [vec![Some(true), None]];
            let view = GameplayView {
                note_hits: &hits,
                samples: &[Vec::new()],
                ..GameplayView::new(&voices)
            };
            let stage = StageLayout::new(1, false, 1280.0, 720.0);
            for now in [0.0, 1_200.0, 90_000.0, 1e9] {
                let sheet = Sheet::new(&view, 0, 0, &stage, now, None);
                let mut list = DrawList::new();
                draw_target_notes(&mut list, &sheet, view.note_hits, true);
                let lines = pitch_lines(sheet.lo, sheet.hi, sheet.layout.height).count();
                let items = list.items.len() + lines;
                assert!(items < 900, "{damage} at {now}: {items}");
            }
        }
    }

    #[test]
    fn continuation_bars_keep_authored_duration_pitch_and_hit_index() {
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:500\n: 0 1.5 0 Sing\n: 1.5 8 12 ~\n* 9.5 4 0 ~\nE",
        );
        let voices = SongVoice::all(&song);
        let model = &voices[0].model;
        // At 120 BPM a chart beat lasts 125 ms, including fractional beats.
        let intervals = [(500.0, 687.5), (687.5, 1687.5), (1687.5, 2187.5)];
        let hits = [vec![Some(false), Some(true), None]];
        let view = GameplayView {
            note_hits: &hits,
            samples: &[Vec::new()],
            ..GameplayView::new(&voices)
        };
        for (w, h) in [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)] {
            let stage = StageLayout::new(1, false, w, h);
            let layout = stage.sheet;
            let (lo, hi) = model.pitch_range(0.0, false);
            let height = sheet::note_height(2.0, 1, &layout);
            for now in [-500.0, 900.0, 1800.0] {
                let sheet = Sheet {
                    lo,
                    hi,
                    ..Sheet::new(&view, 0, 0, &stage, now, None)
                };
                let mut list = DrawList::new();
                draw_target_notes(&mut list, &sheet, view.note_hits, true);
                for (i, (start, end)) in intervals.into_iter().enumerate() {
                    let note = &model.notes[i];
                    assert_eq!((note.start_ms, note.end_ms), (start, end));
                    let x = layout.playhead_x + ((start - now) / 4800.0) as f32 * layout.width;
                    let expected_width = ((end - start) / 4800.0) as f32 * layout.width;
                    let bar = list
                        .items
                        .iter()
                        .find(|item| {
                            (item.pos_size[0] - x).abs() < 0.001
                                && (item.pos_size[2] - expected_width).abs() < 0.001
                                && (item.pos_size[3] - height).abs() < 0.001
                        })
                        .unwrap_or_else(|| {
                            panic!("missing full-length note {i} at {now} ms / {w}x{h}")
                        });
                    assert_eq!(
                        bar.pos_size[1],
                        sheet::y_for(note.pitch, lo, hi, &layout) - height / 2.0
                    );
                    if i == 1 && now == 1800.0 {
                        assert_eq!(bar.color[..3], SUCCESS.resolved().0[..3]);
                    }
                }
            }
        }
    }

    #[test]
    fn stars_on_the_track_match_the_rating() {
        for (index, &points) in STAR_POINTS[1..].iter().enumerate() {
            assert_eq!(crate::star_count(points), index + 2);
            assert_eq!(crate::star_count(points - 1), index + 1);
        }
    }

    #[test]
    fn the_orb_rests_in_rap_and_long_gaps() {
        // 125 ms per beat: pitched 0-1000, rap 1000-2000, pitched 8000-9000 ms.
        let song =
            rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 8 0 a\nR 8 8 0 b\n- 16\n: 64 8 0 c\nE");
        let model = SongModel::new(&song);
        let shown = |ms| singing_now(&model, ms);
        assert!(shown(500.0) && !shown(1500.0));
        assert!(shown(2500.0) && !shown(5000.0) && shown(7000.0));
    }

    /// Bars, voices, sparks, events and line meters are those of the singers on
    /// the sheet. A partner with another voice changes nothing there.
    #[test]
    fn only_the_singers_of_its_voice_change_the_sheet() {
        use rsing_format::Part::{self, One, Two};
        // Both parts have a golden note from 0 to 2,000 ms.
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:0\nP1\n* 0 16 0 a\n- 16\n: 40 8 0 b\nP2\n* 0 16 0 c\n- 16\n: 40 8 0 d\nE",
        );
        let voices = crate::SongVoice::all(&song);
        let sheet = |sings: &[bool; 2], parts: [Part; 2], until_ms: f64| {
            let clock = std::sync::Arc::new(rsing_audio::SongClock::new());
            let hard = Difficulty::Hard;
            let mut engine = crate::GameplayEngine::with_voices(
                &song,
                &voices,
                &parts,
                44_100,
                2_048,
                clock.clone(),
                hard,
            );
            engine.set_mic_delays(&[0.0; crate::MAX_PLAYERS]);
            let (mut show, mut now_ms) = (Show::default(), 0.0);
            while now_ms < until_ms {
                now_ms += 40.0;
                clock.set_position_ms(now_ms);
                for (player, sings) in sings.iter().enumerate() {
                    engine.record_pitch(player, sings.then_some(0.0));
                }
                let lines = engine.update(&voices);
                engine.feedback.advance(40.0, &engine.live_scores());
                show.advance(40.0, now_ms, &mut engine, &voices, &lines);
            }
            let view = GameplayView {
                voice_of: engine.voice_of(),
                feedback: Some(&engine.feedback),
                samples: &engine.judged,
                note_hits: engine.note_hits(),
                difficulties: engine.difficulties(),
                ..GameplayView::new(&voices)
            };
            let sung = view.sung().len();
            let layout = StageLayout::with_voices(2, sung, false, 1280.0, 720.0);
            let sheet = Sheet::new(&view, 0, 0, &layout, now_ms, None);
            let mut list = DrawList::new();
            draw_sheet(&mut list, &layout, &sheet, &view, &show, 1.0);
            format!("{:?}", list.items)
        };
        // While the golden note is held, and just after its line.
        for ms in [1_000.0, 2_200.0] {
            let silent = sheet(&[false, false], [One, Two], ms);
            assert_eq!(sheet(&[false, true], [One, Two], ms), silent, "{ms}");
            let silent = sheet(&[false, false], [One, One], ms);
            assert_ne!(sheet(&[false, true], [One, One], ms), silent, "{ms}");
        }
    }

    /// Notes, voices and streaks of a voice stay in its own panel, also the
    /// highest note, the long streak that ends, and a voice far off the melody.
    #[test]
    fn everything_on_a_sheet_stays_in_its_storey() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:0\nP1\n: 0 8 -9 a\n* 8 8 14 b\n- 16\n: 24 8 0 c\nP2\n* 0 8 14 d\n: 8 8 -9 e\n- 16\n: 24 8 0 f\nE",
        );
        let voices = SongVoice::all(&song);
        let samples = [30.0, -30.0, 14.0, -9.0, 14.0, 30.0].map(|pitch| {
            let sample = |i| PitchSample {
                time_ms: f64::from(i) * 40.0,
                pitch: Some(pitch),
            };
            (0..60).map(sample).collect::<Vec<_>>()
        });
        for (w, h) in [(1280.0, 720.0), (640.0, 360.0), (3840.0, 2160.0)] {
            for (large, now_ms) in [(false, 700.0), (false, 1_500.0), (true, 1_700.0)] {
                let view = GameplayView {
                    voice_of: &[0, 1, 0, 1, 0, 1],
                    samples: &samples,
                    sheet_mode: SheetMode::Own,
                    ..GameplayView::new(&voices)
                };
                let mut show = Show::default();
                for (player, singer) in show.singers.iter_mut().enumerate() {
                    singer.voice.pitch = samples[player][0].pitch;
                    singer.voice.level = 1.0;
                    singer.streak.count = 123;
                    singer.streak.lost = Some((99, 300.0));
                }
                let shared = StageLayout::with_voices(6, 2, large, w, h);
                let own = shared.with_own_sheets(view.own_sheets(&[0, 1]));
                assert!(own.own_sheets());
                let fields = [0, 1].into_iter().flat_map(|storey| {
                    let place = move |place| (storey, Some(place));
                    std::iter::once((storey, None)).chain((0..3).map(place))
                });
                for (storey, place) in fields {
                    let stage = if place.is_some() { own } else { shared };
                    let sheet = Sheet::new(&view, storey, storey, &stage, now_ms, place);
                    let panel = sheet.panel;
                    let singers = if place.is_some() { 1 } else { 3 };
                    assert_eq!(sheet.singers.len(), singers);
                    let mut list = DrawList::new();
                    draw_target_notes(&mut list, &sheet, view.note_hits, true);
                    draw_voices(&mut list, &sheet, &view, &show);
                    draw_streaks(&mut text, &gpu, &mut list, &sheet, &show);
                    assert!(list.items.len() > 10);
                    for item in &list.items {
                        let [x, y, w, h] = item.pos_size;
                        let (cx, cy) = (x + w / 2.0, y + h / 2.0);
                        assert!(panel.y <= cy && cy <= panel.bottom(), "{item:?}");
                        assert!(cx >= 0.0 && cx <= stage.width, "{item:?}");
                        if place.is_some() {
                            assert!(panel.x <= cx + 60.0 * stage.scale, "{item:?}");
                        }
                    }
                }
            }
        }
    }

    /// With own sheets every singer sees the melody on a field of their own.
    #[test]
    fn own_sheets_belong_to_one_singer_each() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\nP1\n: 0 16 0 a\nP2\n: 0 16 0 b\nE");
        let voices = SongVoice::all(&song);
        let samples = vec![Vec::new(); 6];
        let view = GameplayView {
            voice_of: &[0, 1, 0, 1, 0, 0],
            samples: &samples,
            sheet_mode: SheetMode::Own,
            ..GameplayView::new(&voices)
        };
        assert_eq!(view.own_sheets(&[0, 1]), [4, 2]);
        let shared = GameplayView {
            sheet_mode: SheetMode::Shared,
            ..view
        };
        assert_eq!(shared.own_sheets(&[0, 1]), [0, 0]);
        let stage = StageLayout::with_voices(6, 2, false, 1280.0, 720.0).with_own_sheets([4, 2]);
        for (storey, players) in [&[0, 2, 4, 5][..], &[1, 3]].into_iter().enumerate() {
            for (place, &player) in players.iter().enumerate() {
                let sheet = Sheet::new(&view, storey, storey, &stage, 0.0, Some(place));
                assert_eq!(sheet.singers, [player]);
                assert_eq!(sheet.panel, stage.field(storey, place).panel);
                let mut list = DrawList::new();
                draw_field_mark(&mut list, &stage, &sheet, place);
                let color = player_color(player).resolved().0;
                assert!(list.items.iter().any(|item| item.color[..3] == color[..3]));
            }
        }
    }

    /// Every letter has the height of the notes that it names, while the view moves,
    /// too. Without the setting nothing changes.
    #[test]
    fn letters_stand_at_the_height_of_their_notes() {
        use rsing_library::SingScreen;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        text.atlas.begin_frame(&gpu.device, &gpu.queue);
        let song = rsing_format::parse_song(
            "#BPM:120\n#GAP:0\n: 0 8 0 a\n: 8 8 9 b\n- 17\n: 40 8 20 c\n: 48 8 14 d\nE",
        );
        let voices = SongVoice::all(&song);
        let samples = [Vec::new()];
        let stage = StageLayout::new(1, false, 1280.0, 720.0);
        let (mut ranges, mut named) = (std::collections::BTreeSet::new(), 0);
        for step in 0..300 {
            let now_ms = f64::from(step) * 20.0;
            let view = GameplayView {
                samples: &samples,
                ..GameplayView::new(&voices)
            };
            let sheet = Sheet::new(&view, 0, 0, &stage, now_ms, None);
            ranges.insert(sheet.lo.to_bits());
            let letters = sheet.letters();
            for note in &sheet.model.notes {
                let middle = sheet.y(note.pitch);
                let same = |(letter, _): &&PlacedLetter| f64::from(letter.pitch) == note.pitch;
                if let Some((_, y)) = letters.iter().find(same) {
                    assert!((y - middle).abs() < 0.01, "{now_ms}");
                    named += 1;
                }
            }
            // Every semitone has the same height, as between the lines.
            let semitone = sheet.layout.height / (sheet.hi - sheet.lo) as f32;
            for two in letters.windows(2) {
                let semitones = (two[1].0.pitch - two[0].0.pitch) as f32;
                let step = two[0].1 - two[1].1;
                assert!((step - semitones * semitone).abs() < 0.01, "{two:?}");
            }
        }
        assert!(named > 60, "{named}");
        assert!(ranges.len() > 5, "the view moves");

        // The same frame with and without them, in both looks.
        for screen in [SingScreen::Normal, SingScreen::Retro] {
            let mut drawn = |pitch_letters| {
                let view = GameplayView {
                    samples: &samples,
                    names: &["Kim".to_string()],
                    pitch_letters,
                    ..GameplayView::new(&voices)
                };
                let mut show = Show::default();
                show.set_options(crate::stage_extras::StageOptions {
                    screen,
                    ..Default::default()
                });
                let mut list = DrawList::new();
                draw_gameplay(
                    &mut text, &gpu, &mut list, 500.0, &view, &mut show, 1280.0, 720.0,
                );
                list.items.len()
            };
            let (off, on) = (drawn(false), drawn(true));
            assert!(on >= off + 5, "{off} {on}");
        }
    }

    #[test]
    fn the_note_size_changes_the_bars_and_nothing_else() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\nE");
        let voices = SongVoice::all(&song);
        let stage = StageLayout::new(1, false, 1280.0, 720.0);
        let samples = [Vec::new()];
        let sheet = |note_size| {
            let view = GameplayView {
                samples: &samples,
                note_size,
                ..GameplayView::new(&voices)
            };
            Sheet::new(&view, 0, 0, &stage, 0.0, None)
        };
        let [small, normal, large] = NoteSize::ALL.map(sheet);
        assert_eq!(normal.note_height, sheet::note_height(2.0, 1, &stage.sheet));
        assert!(small.note_height < normal.note_height);
        assert!(normal.note_height < large.note_height);
        assert_eq!((small.layout, small.lo), (large.layout, large.lo));
    }

    /// Two messages beside each other must not cover each other, whatever the
    /// language calls a perfect line.
    #[test]
    fn a_message_never_leaves_its_place_below_the_card() {
        use crate::i18n::set_language;
        let mut text = TextRenderer::embedded_only();
        for language in rsing_library::Language::ALL {
            set_language(language);
            for players in 2..=MAX_PLAYERS {
                let stage = StageLayout::new(players, false, 1280.0, 720.0);
                let room = stage.message(0).w - 32.0;
                for kind in [
                    HitKind::Golden,
                    HitKind::Record,
                    HitKind::Streak,
                    HitKind::Line(LineGrade::Flawless),
                    HitKind::Line(LineGrade::Perfect),
                    HitKind::Line(LineGrade::Almost),
                ] {
                    let word = message_text(&Message {
                        kind,
                        streak: 120,
                        points: 250,
                        age_ms: 0.0,
                    });
                    let (size, icon) = message_look(kind);
                    let points = Some("+250".to_string());
                    let line =
                        message_line(&mut text, &word, points, icon.is_some(), size, room, 1.0);
                    assert!(line.width <= room + 2.0, "{language:?} {players}: {word}");
                    assert!(!line.word.0.is_empty() && line.word.1.size >= size * 0.59);
                    if players == 2 && language == rsing_library::Language::English {
                        assert!(line.points.is_some(), "{word} fits as a whole");
                    }
                }
            }
        }
        set_language(rsing_library::Language::default());
    }

    /// The crown stands in the row of the artist, above the first card.
    #[test]
    fn a_long_artist_ends_before_the_crown() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let artist = "The Extraordinarily Verbose Orchestra feat. Somebody Else";
        let song = rsing_format::parse_song(&format!(
            "#TITLE:a\n#ARTIST:{artist}\n#BPM:120\n#GAP:0\n: 0 16 0 a\n- 16\nE"
        ));
        let voices = SongVoice::all(&song);
        let (view, show) = (GameplayView::new(&voices), Show::default());
        for (w, h) in [(1280.0, 720.0), (3840.0, 2160.0)] {
            for players in 1..=MAX_PLAYERS {
                let layout = StageLayout::new(players, false, w, h);
                let crown = crown_spot(&layout, 0);
                let mut end = |crowned| {
                    let end = artist_end(&layout, crowned);
                    let mut list = DrawList::new();
                    let buttons = view.controls(&mut text, &show, w, h);
                    draw_header(&mut text, &gpu, &mut list, &song, buttons, &show, end, w, h);
                    let row = list.items.iter().map(|item| item.pos_size);
                    let row = row.filter(|[x, y, ..]| *x < w * 0.5 && y + 1.0 > crown.y - 6.0);
                    row.map(|[x, _, w, _]| x + w).fold(0.0, f32::max)
                };
                let (free, short) = (end(false), end(true));
                assert!(free > 400.0 * layout.scale, "{players}: {free}");
                if players == 1 {
                    assert_eq!(free, short, "nobody to compare with");
                } else {
                    assert!(short < crown.x, "{players}: {short} {crown:?}");
                    assert!(short > 100.0 * layout.scale, "{players}: {short}");
                }
            }
        }
    }

    #[test]
    fn stage_buttons_show_the_whole_view_name_and_percentage() {
        let mut text = TextRenderer::embedded_only();
        crate::pad::set_look(None);
        for language in rsing_library::Language::ALL {
            crate::i18n::set_language(language);
            for view in StageView::ALL {
                let buttons = hud_controls(&mut text, "medium", true, view, 100, 1280.0, 720.0);
                for (rect, label, command) in buttons {
                    if matches!(command, Command::View | Command::ToggleVocals) {
                        assert_eq!(
                            hud_text(&mut text, rect, &label, 1.0).0,
                            label,
                            "{language:?}"
                        );
                    }
                }
            }
        }
        crate::i18n::set_language(rsing_library::Language::default());
    }

    #[test]
    fn stage_buttons_keep_the_selected_view_and_mix_after_the_hint() {
        use rsing_library::StageView::{Focus, Full, Lyrics};
        let mut text = TextRenderer::embedded_only();
        crate::pad::set_look(None);
        let mut show = Show::new(Full);
        let mut view = GameplayView::new(&[]);
        for (selected, level) in [(Full, 100), (Focus, 0), (Lyrics, 35)] {
            show.set_view(selected);
            view.vocal_level = level;
            assert_eq!(view.vocal_hint, rsing_audio::VocalStatus::default());
            let buttons = view.controls(&mut text, &show, 1280.0, 720.0);
            let caption = |command| &buttons.iter().find(|b| b.2 == command).unwrap().1;
            let name = tr(crate::settings_page::stage_view_name(selected));
            assert_eq!(caption(Command::View), &format!("V · {name}"));
            assert_eq!(
                caption(Command::ToggleVocals),
                &format!("K · {} {level} %", tr("Original vocals"))
            );
        }
    }

    /// The stars go where the voice was, also at the ends that a full hit forgives.
    #[test]
    fn a_voice_takes_the_stars_of_a_golden_note_with_it() {
        let run = |note, hit, start_ms, end_ms| SungRun {
            note,
            hit,
            pitch: 0.0,
            start_ms,
            end_ms,
        };
        // The note goes from 1000 to 2000 ms; a second voice only touches its end.
        let sung = |heard_ms: f64| {
            let end = heard_ms.min(1_960.0);
            vec![
                (heard_ms, vec![run(4, true, 1_050.0, end)]),
                (heard_ms, vec![run(4, false, 1_000.0, 1_500.0)]),
            ]
        };
        assert_eq!(reached(&sung(1_500.0), 4, 1_200.0), Some(300.0));
        assert_eq!(reached(&sung(1_500.0), 4, 1_000.0), Some(450.0));
        assert_eq!(reached(&sung(1_500.0), 4, 1_700.0), None, "not yet");
        assert_eq!(reached(&sung(1_500.0), 3, 1_200.0), None, "another note");
        // Close ahead of the voice a star is about to start, but it still rests.
        assert_eq!(reached(&sung(1_500.0), 4, 1_550.0), Some(0.0));
        for ms in 1_000..=2_000 {
            let age = reached(&sung(3_000.0), 4, f64::from(ms));
            assert!(age.is_some_and(|age| age >= 1_000.0), "{ms}: {age:?}");
        }
        let wrong = [(3_000.0, vec![run(4, false, 1_000.0, 2_000.0)])];
        assert_eq!(reached(&wrong, 4, 1_500.0), None, "wrong notes take none");
    }

    #[test]
    fn the_light_follows_the_chorus_and_never_swings_by_itself() {
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\n- 16\nE");
        let mut voices = SongVoice::all(&song);
        let mut show = Show::default();
        let still = stage_show(&voices, &show, 1, 0.0);
        for ms in 0..3_000 {
            assert_eq!(stage_show(&voices, &show, 1, f64::from(ms)), still, "{ms}");
        }
        voices[0].model.choruses = vec![(0.0, 1_000.0)];
        let light = |show: &Show| stage_show(&voices, show, 1, 500.0).chorus;
        assert_eq!(light(&show), 1.0);
        show.set_options(crate::stage_extras::StageOptions {
            effects: false,
            ..Default::default()
        });
        assert_eq!(light(&show), 0.0);
    }

    /// Whatever is added to a card stays inside it, beside the score.
    #[test]
    fn every_extra_display_has_its_place_on_the_card() {
        use rsing_library::ExtraDisplay;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\n- 16\nE");
        let voices = SongVoice::all(&song);
        let names = ["A", "B", "C", "D"].map(String::from);
        for (w, h) in [(1280.0, 720.0), (640.0, 360.0), (3840.0, 2160.0)] {
            let layout = StageLayout::new(4, false, w, h);
            let mut draw = |extra, attainable: &[i64]| {
                let view = GameplayView {
                    names: &names,
                    scores: &[10_000; 4],
                    attainable,
                    ..GameplayView::new(&voices)
                };
                let mut show = Show::default();
                show.set_options(crate::stage_extras::StageOptions {
                    extra,
                    ..Default::default()
                });
                let mut list = DrawList::new();
                draw_card(&mut text, &gpu, &mut list, &layout, &view, &show, 0);
                list.items
            };
            let plain = draw(ExtraDisplay::Off, &[10_000; 4]);
            let unknown = draw(ExtraDisplay::Reachable, &[]);
            assert_eq!(unknown.len(), plain.len(), "nothing is promised");
            let card = layout.card(0);
            for extra in ExtraDisplay::ALL.iter().copied().skip(1) {
                let items = draw(extra, &[10_000; 4]);
                assert!(items.len() > plain.len(), "{extra:?}");
                // The star track is drawn after it.
                let known: Vec<_> = plain.iter().map(|item| item.pos_size).collect();
                for item in items.iter().filter(|i| !known.contains(&i.pos_size)) {
                    let [x, y, w, h] = item.pos_size;
                    assert!(x > card.x + 130.0 * layout.scale, "{extra:?}");
                    assert!(x + w <= card.right() && y >= card.y, "{extra:?}");
                    assert!(y + h <= card.bottom(), "{extra:?}");
                }
            }
        }
    }

    /// A narrow card has one place for the level and the extra display.
    #[test]
    fn a_level_on_a_narrow_card_is_never_covered_by_an_extra_display() {
        use rsing_library::ExtraDisplay;
        use rsing_scoring::Difficulty;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\n: 0 16 0 a\n- 16\nE");
        let voices = SongVoice::all(&song);
        let names = ["A", "B", "C", "D", "E", "F"].map(String::from);
        for players in 5..=MAX_PLAYERS {
            let layout = StageLayout::new(players, false, 1280.0, 720.0);
            let mut draw = |extra, first| {
                let mut difficulties = vec![Difficulty::Easy; players];
                difficulties[0] = first;
                let view = GameplayView {
                    names: &names[..players],
                    scores: &vec![10_000; players],
                    attainable: &vec![10_000; players],
                    difficulties: &difficulties,
                    ..GameplayView::new(&voices)
                };
                let mut show = Show::default();
                show.set_options(crate::stage_extras::StageOptions {
                    extra,
                    ..Default::default()
                });
                let mut list = DrawList::new();
                draw_card(&mut text, &gpu, &mut list, &layout, &view, &show, 0);
                list.items.len()
            };
            let mixed = draw(ExtraDisplay::Off, Difficulty::Hard);
            let equal = draw(ExtraDisplay::Off, Difficulty::Easy);
            for extra in ExtraDisplay::ALL.iter().copied().skip(1) {
                assert_eq!(draw(extra, Difficulty::Hard), mixed, "{extra:?}");
                assert!(draw(extra, Difficulty::Easy) > equal, "{extra:?}");
            }
        }
    }

    /// A player keeps mark, name and color wherever they sing. Only their place
    /// on the sheet follows from the singers of the same voice.
    #[test]
    fn a_storey_shows_its_own_players_and_not_their_places() {
        use rsing_render::draw::KIND_TEXT;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\nP1\n: 0 16 0 a\nP2\n: 0 16 0 b\nE");
        let voices = SongVoice::all(&song);
        let names = ["K", "Bo", "Cid", "Dexa"].map(String::from);
        let sample = |i| PitchSample {
            time_ms: f64::from(i) * 40.0,
            pitch: Some(0.0),
        };
        let samples = vec![(0..25).map(sample).collect::<Vec<_>>(); 4];
        let mut show = Show::default();
        for singer in &mut show.singers {
            (singer.voice.pitch, singer.voice.note) = (Some(0.0), Some(0));
            (singer.voice.shown, singer.voice.shine) = (Some(0), 1.0);
            singer.meter.line = Some(0);
            (singer.meter.earned, singer.meter.open) = (0.5, 0.5);
        }
        // Whose color this is, and all of them from the first to the last one drawn.
        let owner = |item: &Instance| {
            let rgb = |player: usize| player_color(player).resolved().0;
            (0..4).find(|&player| item.color[..3] == rgb(player)[..3])
        };
        let owners = |list: &DrawList| -> Vec<usize> {
            let mut owners: Vec<_> = list.items.iter().filter_map(owner).collect();
            owners.dedup();
            owners
        };
        for (voice_of, upper, lower) in [
            (&[1, 0, 0][..], &[1, 2][..], &[0][..]),
            (&[1, 0], &[1], &[0]),
            (&[1, 0, 0, 0], &[1, 2, 3], &[0]),
            (&[1, 0, 1, 1], &[1], &[0, 2, 3]),
        ] {
            let view = GameplayView {
                voice_of,
                names: &names[..voice_of.len()],
                samples: &samples[..voice_of.len()],
                ..GameplayView::new(&voices)
            };
            let players = voice_of.len();
            let stage = StageLayout::with_voices(players, 2, false, 1280.0, 720.0);
            for (storey, own) in [upper, lower].into_iter().enumerate() {
                let sheet = Sheet::new(&view, storey, storey, &stage, 1_000.0, None);
                let mut list = DrawList::new();
                draw_margin(&mut list, &stage, &sheet);
                assert_eq!(owners(&list), own, "marks: {voice_of:?}");
                let mut marks = DrawList::new();
                for &player in own {
                    let (d, color) = (15.0 * stage.scale, player_color(player));
                    player_mark(&mut marks, player, (0.0, 0.0), d, color);
                }
                let shapes = |list: &DrawList| -> Vec<[f32; 2]> {
                    let marks = list.items.iter().filter(|item| owner(item).is_some());
                    marks.map(|item| [item.params[0], item.params[1]]).collect()
                };
                assert_eq!(shapes(&list), shapes(&marks), "marks: {voice_of:?}");

                let mut list = DrawList::new();
                draw_voices(&mut list, &sheet, &view, &show);
                // All fills first, and the markers above them.
                let mut twice = [own, own].concat();
                twice.dedup();
                assert_eq!(owners(&list), twice, "voices: {voice_of:?}");

                for (place, player) in sheet.places() {
                    let mut list = DrawList::new();
                    let singer = &show.singers[player];
                    draw_meter(&mut list, &stage, &sheet, singer, player, place);
                    assert_eq!(owners(&list), [player], "meter: {voice_of:?}");
                    let r = stage.meter(storey, place, own.len());
                    assert_eq!(list.items[0].pos_size, [r.x, r.y, r.w, r.h]);
                }

                // Every name has another number of letters.
                let mut list = DrawList::new();
                draw_singers(&mut text, &gpu, &mut list, &stage, &sheet, &view);
                let mut letters: Vec<(usize, usize)> = Vec::new();
                for item in &list.items {
                    match (owner(item), letters.last_mut()) {
                        (Some(player), last) if last.as_ref().is_none_or(|l| l.0 != player) => {
                            letters.push((player, 0));
                        }
                        (None, Some(last)) if item.params[0] == KIND_TEXT => last.1 += 1,
                        _ => {}
                    }
                }
                let named: Vec<_> = own.iter().map(|&p| (p, names[p].len())).collect();
                assert_eq!(letters, named, "names: {voice_of:?}");
            }
        }
    }

    /// While singing, the card is the only place that says who sings which part.
    #[test]
    fn the_part_on_a_card_can_be_read_in_every_theme_and_leaves_the_name_its_size() {
        use rsing_render::draw::KIND_TEXT;
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song(
            "#P1:The Northern Lighthouse Choir\n#P2:The Southern Lighthouse Choir\n\
             #BPM:120\n#GAP:0\nP1\n: 0 16 0 a\nP2\n: 0 16 0 b\nE",
        );
        let voices = SongVoice::all(&song);
        let names = ["Tim", "Maximiliane-Theodora"].map(String::from);
        let before = active_palette();
        for theme in BUILTIN_THEME_NAMES {
            set_active_palette(palette_for(theme, "gameplay"));
            for players in [1, 2] {
                let view = GameplayView {
                    voice_of: &[0, 1][..players],
                    names: &names[..players],
                    samples: &vec![Vec::new(); players],
                    ..GameplayView::new(&voices)
                };
                let stage = StageLayout::with_voices(players, players, false, 1280.0, 720.0);
                let (mut list, player) = (DrawList::new(), players - 1);
                let show = Show::default();
                draw_card(&mut text, &gpu, &mut list, &stage, &view, &show, player);
                // The first row of the card, from left to right.
                let row = |item: &&Instance| {
                    let [_, y, _, h] = item.pos_size;
                    item.params[0] == KIND_TEXT && y + h < stage.card(player).y + 34.0
                };
                let mut row: Vec<_> = list.items.iter().filter(row).collect();
                row.sort_by(|a, b| a.pos_size[0].total_cmp(&b.pos_size[0]));
                for glyph in &row {
                    let [r, g, b, a] = glyph.color;
                    let readable = crate::inks::contrast(Color::rgba(r, g, b, a), PANEL);
                    assert!(a == 1.0 && readable >= 3.2, "{theme}: {readable}");
                }
                let distance = |i: &usize| row[*i].pos_size[0] - row[*i - 1].pos_size[0];
                let widest = (1..row.len()).max_by(|a, b| distance(a).total_cmp(&distance(b)));
                let (name, part) = row.split_at(widest.unwrap());
                let shortest = ["Tim", "Maximiliane"][player].len();
                assert!(name.len() >= shortest && part.len() >= 6, "{theme}");
                // Both begin with a T or an M, which are equally high.
                let high = |glyphs: &[&Instance]| glyphs[0].pos_size[3];
                assert!(high(name) >= high(part), "{theme}");
            }
        }
        set_active_palette(before);
    }

    /// The number of a partner who loses a streak belongs to the other sheet.
    #[test]
    fn a_streak_is_counted_on_the_sheet_of_its_singer() {
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut text = TextRenderer::new();
        let song = rsing_format::parse_song("#BPM:120\n#GAP:0\nP1\n: 0 16 0 a\nP2\n: 0 16 0 b\nE");
        let voices = SongVoice::all(&song);
        let view = GameplayView {
            voice_of: &[0, 1],
            samples: &[Vec::new(), Vec::new()],
            ..GameplayView::new(&voices)
        };
        let stage = StageLayout::with_voices(2, 2, false, 1280.0, 720.0);
        let mut show = Show::default();
        show.singers[1].streak.lost = Some((12, 50.0));
        let mut drawn = |storey| {
            let sheet = Sheet::new(&view, storey, storey, &stage, 1_000.0, None);
            let mut list = DrawList::new();
            draw_streaks(&mut text, &gpu, &mut list, &sheet, &show);
            list.items.len()
        };
        assert_eq!((drawn(0), drawn(1)), (0, 3), "a pill and two digits");
    }

    #[test]
    fn every_message_says_something() {
        let message = |kind| Message {
            kind,
            streak: 10,
            points: 0,
            age_ms: 0.0,
        };
        for kind in [
            HitKind::Perfect,
            HitKind::Golden,
            HitKind::Streak,
            HitKind::Vibrato,
            HitKind::Record,
            HitKind::Line(LineGrade::Flawless),
            HitKind::Line(LineGrade::Almost),
            HitKind::Line(LineGrade::Quiet),
        ] {
            assert!(!message_text(&message(kind)).is_empty(), "{kind:?}");
        }
        assert!(message_text(&message(HitKind::Hit)).is_empty());
    }
}
