//! The party mode Open Mic: guests choose songs on their phones, and whoever wants the
//! same one sings together. The page shows the picture for the phones, who sings next, who
//! is there, and after every round the standings.

mod automatic;

use crate::inks::{good, ink};
use rsing_render::*;

use crate::i18n::{message, numbered, tr};
use crate::starlight;
use crate::stats::Canvas;
use crate::{pad, pointer::Action};

pub use automatic::{Automatic, Step, PATIENCE_MS};

pub const TITLE: &str = "Open Mic";
pub const SING_WITH_PHONE: &str = "Sing with your phone";
pub const SCAN: &str = "Join the same Wi-Fi and scan the QR code. Your phone may warn you about the local certificate.";
pub const UNREACHABLE: &str =
    "Phones can't reach this computer. Connect it to a network and try again.";
pub const CONNECTED: &str = "Phones connected: {n}";
/// The numbers of rounds that can be chosen are multiples of this.
const ROUNDS_STEP: usize = 5;
const ROUNDS_MAX: usize = 100;
/// Rows of the lists that fit on the page. Open wishes below the queue take one of its own.
const QUEUE_ROWS: usize = 5;
const GUEST_ROWS: usize = 9;
const TABLE_ROWS: usize = 9;
/// Why the queue changes its order, see `Wishes::queue` in `rsing-phone`.
const RULE: &str = "The singer who’s waited longest goes next.";
const WARM_UP: &str = "All microphones are ready. Start the song.";
/// The buttons of a controller on this page, where they are others than elsewhere.
const PAD: [(&str, &[PadSign]); 9] = [
    ("↑/↓", &[PadSign::Vertical]),
    ("Tab", &[PadSign::RightShoulder]),
    ("M", &[PadSign::LeftShoulder]),
    ("Space", &[PadSign::North]),
    ("F2", &[PadSign::Stick]),
    ("Delete", &[PadSign::West]),
    ("A", &[PadSign::RightTrigger]),
    ("L", &[PadSign::LeftTrigger]),
    ("P", &[]),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// The next group sings, or the end of the last round is taken back.
    Start,
    /// Show the standings, or the queue again.
    Table,
    TablePage(i32),
    Rounds(i32),
    /// Give this guest the queue into the hands, or take it away.
    Organizer(usize),
    /// Choose the profile to which the results of this guest belong.
    Profile(usize),
    /// Take the first group off the queue.
    Dissolve,
    /// Stop the automatic start, or let it go on.
    Automatic,
    Microphones,
    /// The group on the stage sings after the next one.
    Later,
    Print,
    StartOver,
    Back,
}

/// What somebody has sung so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Standing {
    pub name: String,
    pub songs: usize,
    pub total: i64,
    pub best: i64,
    pub best_song: String,
}

impl Standing {
    pub fn average(&self) -> i64 {
        (self.total as f64 / self.songs.max(1) as f64).round() as i64
    }
}

#[derive(Default)]
pub struct OpenMic {
    /// The songs belong to this mode, and its page follows each of them.
    pub running: bool,
    /// How many rounds are sung. `None` is an open end.
    pub rounds: Option<usize>,
    pub played: usize,
    pub standings: Vec<Standing>,
    pub table: bool,
    pub table_page: usize,
    pub guest: usize,
    pub notice: Option<&'static str>,
    pub automatic: Automatic,
}

impl OpenMic {
    pub fn finished(&self) -> bool {
        self.rounds.is_some_and(|rounds| self.played >= rounds)
    }

    /// A round is over: everybody's points count, and the page begins with the standings.
    pub fn record(&mut self, song: &str, points: &[(String, i64)]) {
        self.played += 1;
        self.table = true;
        self.table_page = 0;
        for (name, points) in points {
            let at = self.standings.iter().position(|s| s.name == *name);
            let at = at.unwrap_or_else(|| {
                self.standings.push(Standing {
                    name: name.clone(),
                    ..Standing::default()
                });
                self.standings.len() - 1
            });
            let standing = &mut self.standings[at];
            standing.songs += 1;
            standing.total += points;
            if standing.songs == 1 || *points > standing.best {
                standing.best = *points;
                standing.best_song = song.to_string();
            }
        }
        // Nobody sings equally often here, so the average decides.
        self.standings
            .sort_by_key(|s| std::cmp::Reverse((s.average(), s.best)));
    }

    /// The place of each row; equal averages share it.
    pub fn place(&self, row: usize) -> usize {
        let average = self.standings[row].average();
        let first = self.standings.iter().position(|s| s.average() == average);
        first.unwrap_or(row) + 1
    }

    fn table_pages(&self) -> usize {
        self.standings.len().div_ceil(TABLE_ROWS).max(1)
    }

    pub fn turn_table(&mut self, delta: i32) {
        self.table_page = self
            .table_page
            .saturating_add_signed(delta as isize)
            .min(self.table_pages() - 1);
    }

    /// From an open end over 5, 10 and so on, never below what is already sung.
    pub fn change_rounds(&mut self, delta: i32) {
        let fewest = (self.played / ROUNDS_STEP + 1) * ROUNDS_STEP;
        self.rounds = match self.rounds {
            None if delta > 0 => Some(fewest),
            None => None,
            Some(rounds) if delta > 0 => {
                // Whoever has sung more than the usual end goes on in the same steps.
                Some((rounds + ROUNDS_STEP).clamp(fewest, ROUNDS_MAX.max(fewest)))
            }
            Some(rounds) => rounds.checked_sub(ROUNDS_STEP).filter(|&r| r >= fewest),
        };
    }

    /// The standings begin again, and the rounds with them.
    pub fn start_over(&mut self) {
        *self = OpenMic {
            running: self.running,
            rounds: self.rounds,
            automatic: self.automatic.clone(),
            ..OpenMic::default()
        };
    }

    fn headline(&self) -> String {
        if !self.finished() {
            return match self.rounds {
                Some(rounds) => message(
                    "Round {n} of {total}",
                    &[
                        ("n", (self.played + 1).to_string()),
                        ("total", rounds.to_string()),
                    ],
                ),
                None => tr("Who sings next?").to_string(),
            };
        }
        let best = (0..self.standings.len()).filter(|&row| self.place(row) == 1);
        let names: Vec<_> = best.map(|row| self.standings[row].name.clone()).collect();
        let text = match names.len() {
            0 => return tr("No winner").to_string(),
            1 => "{name} wins!",
            _ => "{name} win!",
        };
        message(text, &[("name", names.join(" & "))])
    }
}

/// A song and who sings it.
pub struct Entry {
    pub song: String,
    pub names: String,
    pub waits_ms: u64,
}

/// How long somebody waits, without a word that would need a translation.
pub fn waited(waits_ms: u64) -> String {
    match waits_ms / 60_000 {
        0 => "< 1 min".to_string(),
        minutes @ 1..60 => format!("{minutes} min"),
        minutes => format!("{} h {:02} min", minutes / 60, minutes % 60),
    }
}

pub struct Guest {
    pub name: String,
    pub here: bool,
    pub organizer: bool,
    /// The profile that gets the results, if somebody chose one.
    pub profile: Option<String>,
}

pub struct Scene<'a> {
    pub mode: &'a OpenMic,
    /// What the phones scan, row by row; `None` without a network.
    pub picture: Option<&'a [Vec<bool>]>,
    pub party: &'a Party,
}

/// Who is there and what they want.
#[derive(Default)]
pub struct Party {
    pub connected: usize,
    pub queue: Vec<Entry>,
    pub open: Vec<Entry>,
    /// Only people with a phone.
    pub guests: Vec<Guest>,
    /// The next song waits until somebody starts it. Meanwhile, everybody can try the
    /// microphone.
    pub check: Option<Check>,
}

pub struct Check {
    pub song: String,
    pub singers: Vec<Checked>,
    /// How long the group has been on the stage.
    pub waited_ms: f64,
}

impl Check {
    fn ready(&self) -> bool {
        self.singers.iter().all(|singer| singer.problem.is_none())
    }

    /// Whose microphone is missing, once everybody has had the time to get it.
    fn missing(&self) -> Option<String> {
        if self.ready() || self.waited_ms < PATIENCE_MS {
            return None;
        }
        let missing = self.singers.iter().filter(|s| s.problem.is_some());
        let names: Vec<_> = missing.map(|singer| singer.name.as_str()).collect();
        let names = [("names", names.join(", "))];
        Some(message("Not ready yet: {names}", &names))
    }
}

/// The microphone of one singer before the song.
pub struct Checked {
    pub name: String,
    pub microphone: String,
    /// 0 at the noise gate, 1 for a loud voice.
    pub level: f32,
    /// What was sung in the last seconds, see [`crate::mic_test::Trace::lines`].
    pub sung: Vec<Vec<(f32, f32)>>,
    /// The note that is sung now.
    pub note: Option<String>,
    /// What is wrong with it, in English.
    pub problem: Option<&'static str>,
}

/// Black on white in every theme: cameras need it. The light edge belongs to it.
pub fn draw_picture(dark: &[Vec<bool>], list: &mut DrawList, place: Rect) {
    const EDGE: usize = 4;
    let across = dark.len() + 2 * EDGE;
    // Whole pixels, or gaps would shine through between the rows.
    let size = (place.w.min(place.h) / across as f32).floor().max(1.0);
    let whole = size * across as f32;
    let left = (place.centerx() - whole / 2.0).round();
    let top = (place.centery() - whole / 2.0).round();
    // The renderer fades every edge over one pixel, half of it inside. With half a pixel
    // more on each side, the places are dark up to their edge and no line stays between them.
    let mut fill = |x: f32, y: f32, w: f32, h: f32, color: Color| {
        list.rrect(x - 0.5, y - 0.5, w + 1.0, h + 1.0, 0.0, color);
    };
    fill(left, top, whole, whole, Color::WHITE);
    for (y, row) in dark.iter().enumerate() {
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] {
                let at = |cell: usize| (cell + EDGE) as f32 * size;
                let length = run.len() as f32 * size;
                fill(left + at(x), top + at(y), length, size, Color::BLACK);
            }
            x += run.len();
        }
    }
}

fn act(target: Target) -> Action {
    Action::OpenMic(target)
}

fn panel(c: &mut Canvas<'_>, r: Rect, title: &str) {
    let rect = c.rect(r.x, r.y, r.w, r.h);
    starlight::panel(c.list, rect, c.scale, PANEL_BORDER);
    c.label(tr(title), r.x + 20.0, r.y + 14.0, 18.0, r.w - 40.0, ACCENT);
}

fn shortcut(key: &'static str, text: &'static str) -> String {
    pad::caption_with(key, tr(text), &PAD, "  ")
}

pub fn draw(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let mode = scene.mode;
    let color = crate::mode_cards::emblem(
        crate::menu::Entry::OpenMic,
        Rect::new(72.0, 20.0, 100.0, 100.0),
        c,
    );
    c.label(tr(TITLE), 184.0, 26.0, 21.0, 440.0, color);
    let font = FontSpec::heading(44.0 * c.scale);
    let (x, y) = (c.left + 184.0 * c.scale, 53.0 * c.scale);
    let headline =
        if mode.table && scene.party.check.is_none() && !mode.finished() && mode.rounds.is_none() {
            tr("Standings").to_owned()
        } else {
            mode.headline()
        };
    // After the last round, nothing starts any more.
    let room = if mode.finished() { 776.0 } else { 466.0 } * c.scale;
    c.button(
        &shortcut("M", "Microphones"),
        [976.0, 16.0, 224.0, 40.0],
        act(Target::Microphones),
        false,
    );
    starlight::label(c.text, c.gpu, c.list, &headline, x, y, font, TEXT, room);
    if !mode.finished() {
        draw_automatic(mode, scene.party.check.is_some(), c);
    }

    draw_door(scene, c);
    if let Some(check) = &scene.party.check {
        draw_check(check, mode.automatic.runs(), c);
    } else if mode.table {
        draw_table(mode, c);
    } else {
        draw_queue(scene, c);
        draw_guests(scene, c);
    }

    let mut hints = vec![shortcut("←/→", "Rounds")];
    let waiting = !scene.party.queue.is_empty();
    let left = [424.0, 624.0, 224.0, 44.0];
    let middle = [664.0, 624.0, 296.0, 44.0];
    let right = [976.0, 624.0, 224.0, 44.0];
    let check = scene.party.check.as_ref();
    if check.is_some() {
        if waiting {
            c.button(&shortcut("L", "Later"), left, act(Target::Later), false);
        }
        hints.push(shortcut("Space", "Automatic"));
    } else if mode.table {
        if mode.table_pages() > 1 {
            hints.push(shortcut("↑/↓", "Previous or next page"));
        }
        hints.push(shortcut("Tab", "Queue"));
    } else {
        c.button(
            &shortcut("Tab", "Standings"),
            left,
            act(Target::Table),
            false,
        );
        if !scene.party.guests.is_empty() {
            hints.extend([
                shortcut("↑/↓", "Guests"),
                shortcut("Space", "Organizer"),
                shortcut("F2", "Choose a profile"),
            ]);
        }
        if waiting {
            hints.push(shortcut("Delete", "Take the next group off the queue"));
        }
    }
    let start = match check {
        Some(check) if !check.ready() => Some("Start anyway"),
        Some(_) => Some("Sing now"),
        None if mode.finished() => Some("Go on without an end"),
        None if waiting => Some("Sing now"),
        None => None,
    };
    if let Some(start) = start {
        c.button(&shortcut("Enter", start), middle, act(Target::Start), true);
    }
    let back = match (check.is_some(), mode.table) {
        (true, true) => "Standings",
        (true, false) | (false, true) => "Queue",
        (false, false) => "Party",
    };
    c.button(&shortcut("Esc", back), right, act(Target::Back), false);
    draw_hint(&hints, mode, c);
}

/// Only offer shortcuts for the lists and controls that are visible.
fn draw_hint(hints: &[String], mode: &OpenMic, c: &mut Canvas<'_>) {
    let hint = pad::with_actions(&hints.join("    ·    "));
    let (value, ink) = match mode.notice {
        Some(notice) => (tr(notice), DANGER),
        None => (hint.as_str(), TEXT_DIM),
    };
    let r = c.rect(80.0, 681.0, 1_120.0, 26.0);
    let font = FontSpec::body(17.0 * c.scale);
    starlight::button_content(c.text, c.gpu, c.list, value, r, font, ink, None);
}

/// What happens by itself next, and the button that stops it.
fn draw_automatic(mode: &OpenMic, checks: bool, c: &mut Canvas<'_>) {
    let automatic = &mode.automatic;
    let runs = automatic.runs();
    let caption = if runs { "Stop" } else { "Start automatically" };
    let button = [976.0, 66.0, 224.0, 40.0];
    c.button(
        &shortcut("A", caption),
        button,
        act(Target::Automatic),
        false,
    );
    let (text, shade, size) = match automatic.left_s() {
        Some(left) => (countdown(automatic, left), ink(GOLD, 4.5), 22.0),
        None if !runs => return,
        None if checks => (
            tr("Starts when everybody is ready").to_string(),
            TEXT_DIM,
            16.0,
        ),
        None => (tr("Auto-start is on.").to_string(), TEXT_DIM, 16.0),
    };
    let r = c.rect(660.0, 66.0, 300.0, 40.0);
    let font = FontSpec::body(size * c.scale);
    starlight::button_content(c.text, c.gpu, c.list, &text, r, font, shade, None);
}

/// "Next group in 8 s". It ends with 1, because 0 is the moment when it happens.
fn countdown(automatic: &Automatic, left: f64) -> String {
    let text = match automatic.step() {
        Some(Step::Start) => "The song starts in {n} s",
        Some(Step::Leave) => "Continues in {n} s",
        _ => "Next group in {n} s",
    };
    numbered(text, left.ceil().max(1.0) as usize)
}

/// Stop the countdown on the results page, or start it again.
pub fn draw_closing(automatic: &Automatic, c: &mut Canvas<'_>) {
    let caption = tr(if automatic.runs() {
        "Stop"
    } else {
        "Start automatically"
    });
    let action = pad::caption_with("A", caption, &PAD, ": ");
    let text = match automatic.left_s() {
        Some(left) => format!("{} · {action}", countdown(automatic, left)),
        None => action,
    };
    let font = FontSpec::body(17.0 * c.scale);
    let width = c.text.measure(&text, font, None).0 / c.scale + 44.0;
    let r = c.rect(24.0, 663.0, width.min(420.0), 34.0);
    let radius = r.h / 2.0;
    c.list.rrect(r.x, r.y, r.w, r.h, radius, SURFACE);
    c.list
        .rrect_stroke(r.x, r.y, r.w, r.h, radius, c.scale, PANEL_BORDER);
    let shade = ink(GOLD, 4.5);
    starlight::button_content(c.text, c.gpu, c.list, &text, r, font, shade, None);
    let region = crate::pointer::HitRegion::new(r, act(Target::Automatic));
    c.hits.push(region.rounded(radius));
}

/// The way in for the phones, and how long the evening is.
fn draw_door(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    panel(c, Rect::new(80.0, 136.0, 320.0, 468.0), SING_WITH_PHONE);
    let font = FontSpec::body(15.0 * c.scale);
    match scene.picture {
        Some(picture) => {
            draw_picture(picture, c.list, c.rect(100.0, 172.0, 280.0, 280.0));
            let r = c.rect(100.0, 456.0, 280.0, 74.0);
            starlight::paragraph(c.text, c.gpu, c.list, tr(SCAN), r, font, TEXT_DIM);
            let count = numbered(CONNECTED, scene.party.connected);
            let color = if scene.party.connected > 0 {
                good()
            } else {
                TEXT_DIM
            };
            let dot = c.rect(102.0, 541.0, 9.0, 9.0);
            c.list.rrect(dot.x, dot.y, dot.w, dot.h, dot.w * 0.5, color);
            c.label(&count, 120.0, 532.0, 17.0, 260.0, color);
            let print = [100.0, 560.0, 280.0, 34.0];
            c.button(
                &shortcut("P", "Print QR code"),
                print,
                act(Target::Print),
                false,
            );
        }
        None => {
            let r = c.rect(100.0, 180.0, 280.0, 200.0);
            starlight::paragraph(c.text, c.gpu, c.list, tr(UNREACHABLE), r, font, TEXT);
        }
    }
    let rounds = match scene.mode.rounds {
        Some(rounds) => format!("{}: {rounds}", tr("Rounds")),
        None => tr("Open end").to_string(),
    };
    let steps = [-1, 1, 1].map(|delta| act(Target::Rounds(delta)));
    c.stepper(&rounds, [80.0, 624.0, 320.0, 44.0], steps, false, false);
}

fn draw_check(check: &Check, automatic: bool, c: &mut Canvas<'_>) {
    panel(
        c,
        Rect::new(424.0, 136.0, 776.0, 468.0),
        "Do the microphones work?",
    );
    c.label(&check.song, 444.0, 176.0, 24.0, 736.0, ink(GOLD, 4.5));
    let height = (344.0 / check.singers.len().max(1) as f32).min(112.0);
    for (player, singer) in check.singers.iter().enumerate() {
        let row = Rect::new(444.0, 218.0 + player as f32 * height, 736.0, height);
        draw_checked(player, singer, row, c);
    }
    let warm_up = || tr(WARM_UP).to_string();
    let ready = (check.ready() && !automatic).then(warm_up);
    if let Some(text) = ready.or_else(|| check.missing()) {
        let r = c.rect(444.0, 566.0, 736.0, 28.0);
        let font = FontSpec::body(17.0 * c.scale);
        starlight::button_content(c.text, c.gpu, c.list, &text, r, font, TEXT, None);
    }
}

/// One singer: who and with what, what is sung, and whether the microphone works.
fn draw_checked(player: usize, singer: &Checked, row: Rect, c: &mut Canvas<'_>) {
    let s = c.scale;
    let color = PLAYER_COLORS[player % PLAYER_COLORS.len()];
    let middle = row.y + row.h / 2.0;
    let center = (c.left + (row.x + 14.0) * s, middle * s);
    crate::shapes::player_mark(c.list, player, center, 18.0 * s, color);
    c.label(&singer.name, row.x + 40.0, middle - 23.0, 22.0, 226.0, TEXT);
    let below = middle + 6.0;
    c.label(
        &singer.microphone,
        row.x + 40.0,
        below,
        14.0,
        226.0,
        TEXT_DIM,
    );

    let field = c.rect(row.x + 280.0, row.y + 4.0, 330.0, row.h - 8.0);
    c.list
        .rrect(field.x, field.y, field.w, field.h, 8.0 * s, SURFACE_SOFT);
    if let Some(problem) = singer.problem {
        let font = FontSpec::body(16.0 * s);
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            tr(problem),
            field,
            font,
            DANGER,
            None,
        );
    } else {
        crate::mic_test::draw_signal(
            c.list,
            field,
            s,
            ink(color, 3.0),
            singer.level,
            &singer.sung,
        );
    }
    if let Some(note) = &singer.note {
        let shade = ink(color, 3.0);
        c.label(note, row.x + 622.0, middle - 17.0, 28.0, 74.0, shade);
    }
    let icon = c.rect(row.right() - 28.0, middle - 11.0, 22.0, 22.0);
    let (name, ink) = match singer.problem {
        None => ("check", good()),
        Some(_) => ("cross", DANGER),
    };
    draw_icon(c.list, name, icon, ink);
}

fn draw_queue(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let queue = &scene.party.queue;
    let card = c.rect(424.0, 136.0, 456.0, 468.0);
    starlight::panel(c.list, card, c.scale, ACCENT);
    let count = format!("{} · {}", tr("Queue"), queue.len());
    c.label(&count, 444.0, 151.0, 20.0, 246.0, ACCENT);
    if queue.is_empty() {
        let icon = c.rect(628.0, 225.0, 48.0, 48.0);
        draw_icon(c.list, "mic", icon, ACCENT);
        let r = c.rect(454.0, 301.0, 396.0, 113.0);
        let font = FontSpec::body(20.0 * c.scale);
        let text = tr("Pick a song on your phone. Choose the same song to sing together.");
        starlight::paragraph(c.text, c.gpu, c.list, text, r, font, TEXT);
    } else {
        c.button(
            tr("Remove"),
            [728.0, 146.0, 136.0, 34.0],
            act(Target::Dissolve),
            false,
        );
        c.label(tr(RULE), 444.0, 182.0, 15.0, 416.0, TEXT_DIM);
    }
    let mut y = 217.0;
    let rows = QUEUE_ROWS - usize::from(!scene.party.open.is_empty());
    for (at, entry) in queue.iter().take(rows).enumerate() {
        let first = at == 0;
        let size = if first { 22.0 } else { 17.0 };
        let color = if first { ink(GOLD, 4.5) } else { TEXT };
        if first {
            let r = c.rect(435.0, y - 8.0, 434.0, 74.0);
            c.list
                .rrect(r.x, r.y, r.w, r.h, 12.0 * c.scale, GOLD.with_alpha(0.10));
            let icon = c.rect(446.0, y + 15.0, 23.0, 23.0);
            draw_icon(c.list, "play", icon, GOLD);
        } else {
            c.label(&format!("{}.", at + 1), 446.0, y, size, 30.0, TEXT_DIM);
        }
        c.label(&entry.song, 480.0, y, size, 376.0, color);
        let below = y + if first { 30.0 } else { 22.0 };
        c.label(
            &entry.names,
            480.0,
            below,
            if first { 19.0 } else { 16.0 },
            267.0,
            if first { TEXT } else { TEXT_DIM },
        );
        draw_wait(entry, below, 14.0, c);
        y += if first { 76.0 } else { 53.0 };
    }
    if scene.party.open.is_empty() {
        return;
    }
    let title = format!(
        "{} · {}",
        tr("Open duets and groups"),
        scene.party.open.len()
    );
    c.label(&title, 444.0, 464.0, 16.0, 416.0, ACCENT);
    for (at, entry) in scene.party.open.iter().take(4).enumerate() {
        let line = format!("{} · {}", entry.names, entry.song);
        let y = 490.0 + at as f32 * 26.0;
        c.label(&line, 444.0, y, 16.0, 326.0, TEXT);
        draw_wait(entry, y, 14.0, c);
    }
}

/// How long somebody waits, at the right edge of the list.
fn draw_wait(entry: &Entry, y: f32, size: f32, c: &mut Canvas<'_>) {
    let font = FontSpec::body(size * c.scale);
    let r = c.rect(776.0, y, 88.0, size * 1.4);
    let text = waited(entry.waits_ms);
    let width = c.text.measure(&text, font, None).0;
    let x = r.right() - width;
    // A small clock says what the number means.
    let (d, thick) = (size * 0.8 * c.scale, 1.5 * c.scale);
    let (left, top) = (x - d - 5.0 * c.scale, r.y + (r.h - d) / 2.0);
    let (cx, cy) = (left + d / 2.0, top + d / 2.0);
    c.list.rrect_stroke(left, top, d, d, d / 2.0, thick, INFO);
    c.list.line(cx, cy, cx, top + d * 0.2, thick, INFO);
    c.list.line(cx, cy, cx + d * 0.22, cy, thick, INFO);
    starlight::label(c.text, c.gpu, c.list, &text, x, r.y, font, INFO, r.w);
}

fn draw_guests(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let guests = &scene.party.guests;
    let panel = c.rect(904.0, 136.0, 296.0, 468.0);
    starlight::panel(c.list, panel, c.scale, PANEL_BORDER);
    let title = format!("{} · {}", tr("Guests"), guests.len());
    c.label(&title, 924.0, 151.0, 20.0, 256.0, ACCENT);
    if guests.is_empty() {
        let icon = c.rect(1028.0, 225.0, 48.0, 48.0);
        draw_icon(c.list, "users", icon, TEXT_DIM);
        let r = c.rect(919.0, 290.0, 266.0, 62.0);
        let font = FontSpec::body(18.0 * c.scale);
        let count = numbered(CONNECTED, scene.party.connected);
        starlight::button_content(c.text, c.gpu, c.list, &count, r, font, TEXT_DIM, None);
        return;
    }
    let selected = scene.mode.guest.min(guests.len() - 1);
    let first = selected.saturating_sub(GUEST_ROWS - 1);
    let rows = guests.iter().enumerate().skip(first);
    for (line, (at, guest)) in rows.take(GUEST_ROWS).enumerate() {
        let r = [916.0, 180.0 + line as f32 * 46.0, 228.0, 40.0];
        let role = match guest.organizer {
            true => format!("{} · {}", guest.name, tr("Organizer")),
            false if guest.here => guest.name.clone(),
            false => format!("({})", guest.name),
        };
        let chosen = at == selected;
        c.button("", r, act(Target::Organizer(at)), chosen);
        let place = c.rect(
            r[0] + 28.0,
            r[1] + if guest.profile.is_some() { 2.0 } else { 0.0 },
            r[2] - 32.0,
            if guest.profile.is_some() { 22.0 } else { 40.0 },
        );
        let font = FontSpec::body(if guest.profile.is_some() { 16.0 } else { 18.0 } * c.scale);
        let color = if !guest.here {
            TEXT_DIM
        } else if guest.organizer {
            ink(GOLD, 4.5)
        } else {
            TEXT
        };
        starlight::button_content(c.text, c.gpu, c.list, &role, place, font, color, None);
        if let Some(profile) = &guest.profile {
            let place = c.rect(r[0] + 26.0, r[1] + 21.0, r[2] - 34.0, 17.0);
            let font = FontSpec::body(12.0 * c.scale);
            starlight::button_content(
                c.text,
                c.gpu,
                c.list,
                profile,
                place,
                font,
                ink(GOLD, 4.5),
                None,
            );
        }
        let own = [r[0] + r[2] + 4.0, r[1], 40.0, r[3]];
        c.button("", own, act(Target::Profile(at)), false);
        let icon = c.rect(own[0] + 10.0, own[1] + 10.0, 20.0, 20.0);
        let ink = if guest.profile.is_some() {
            ink(GOLD, 3.0)
        } else {
            TEXT_DIM
        };
        draw_icon(c.list, "users", icon, ink);
        // Whether the phone is connected.
        let dot = c.rect(r[0] + 12.0, r[1] + 15.0, 10.0, 10.0);
        let ink = if guest.here { good() } else { TEXT_MUTED };
        c.list.rrect(dot.x, dot.y, dot.w, dot.h, dot.w / 2.0, ink);
    }
}

fn draw_table(mode: &OpenMic, c: &mut Canvas<'_>) {
    let title = if !mode.finished() && mode.rounds.is_none() {
        "Results"
    } else {
        "Standings"
    };
    panel(c, Rect::new(424.0, 136.0, 776.0, 468.0), title);
    // Keep the reset away from the button that opens the standings.
    if mode.played > 0 {
        let again = [1006.0, 141.0, 176.0, 32.0];
        c.button(tr("New standings"), again, act(Target::StartOver), false);
    }
    if mode.standings.is_empty() {
        let r = c.rect(444.0, 290.0, 736.0, 98.0);
        let font = FontSpec::body(24.0 * c.scale);
        starlight::button_content(
            c.text,
            c.gpu,
            c.list,
            tr("No results yet."),
            r,
            font,
            TEXT_DIM,
            None,
        );
        return;
    }
    let pages = mode.table_pages();
    let page = mode.table_page.min(pages - 1);
    if pages > 1 {
        let label = format!("{} / {}", page + 1, pages);
        let buttons = [-1, 1, 1].map(|d| act(Target::TablePage(d)));
        c.stepper(&label, [816.0, 141.0, 176.0, 32.0], buttons, false, false);
    }
    let columns = [
        ("Player", 500.0, 250.0),
        ("Songs", 760.0, 70.0),
        ("Average", 840.0, 90.0),
        ("Best", 940.0, 70.0),
        ("Song", 1016.0, 168.0),
    ];
    for (title, x, width) in columns {
        c.label(tr(title), x, 176.0, 15.0, width, TEXT_DIM);
    }
    let first = page * TABLE_ROWS;
    for (row, standing) in mode
        .standings
        .iter()
        .skip(first)
        .take(TABLE_ROWS)
        .enumerate()
    {
        let y = 202.0 + row as f32 * 43.0;
        let place = mode.place(first + row);
        if place == 1 || row % 2 == 1 {
            let stripe = c.rect(434.0, y - 5.0, 756.0, 38.0);
            let tint = if place == 1 {
                GOLD.with_alpha(0.10)
            } else {
                TEXT.with_alpha(0.04)
            };
            c.list
                .rrect(stripe.x, stripe.y, stripe.w, stripe.h, 8.0 * c.scale, tint);
        }
        let ink = if place == 1 { ink(GOLD, 4.5) } else { TEXT };
        if place == 1 && mode.finished() {
            let r = c.rect(446.0, y, 26.0, 26.0);
            draw_icon(c.list, "crown", r, GOLD);
        } else {
            c.label(&format!("{place}."), 446.0, y, 21.0, 46.0, ink);
        }
        c.label(&standing.name, 500.0, y, 21.0, 250.0, ink);
        c.label(&standing.songs.to_string(), 760.0, y, 21.0, 70.0, TEXT);
        c.label(&standing.average().to_string(), 840.0, y, 21.0, 90.0, ink);
        c.label(&standing.best.to_string(), 940.0, y, 21.0, 70.0, TEXT);
        c.label(&standing.best_song, 1_016.0, y + 3.0, 15.0, 168.0, TEXT_DIM);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(rows: &[(&str, i64)]) -> Vec<(String, i64)> {
        rows.iter()
            .map(|(name, p)| (name.to_string(), *p))
            .collect()
    }

    #[test]
    fn the_average_decides_and_equals_share_a_place() {
        let mut mode = OpenMic::default();
        mode.record("One", &points(&[("Ada", 6_000), ("Bob", 7_000)]));
        mode.record("Two", &points(&[("Ada", 8_000), ("Cleo", 5_000)]));
        assert!(mode.table);
        let names: Vec<_> = mode.standings.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(
            names,
            ["Ada", "Bob", "Cleo"],
            "the best song breaks the tie"
        );
        assert_eq!([0, 1, 2].map(|row| mode.place(row)), [1, 1, 3]);
        let ada = &mode.standings[0];
        assert_eq!((ada.songs, ada.average(), ada.best), (2, 7_000, 8_000));
        assert_eq!(ada.best_song, "Two");
    }

    #[test]
    fn the_picture_for_the_phones_is_black_and_white_without_lines_in_between() {
        use rsing_render::{create_gpu, offscreen_target, readback_rgba8, Renderer, Target};
        let Some(gpu) = create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        // One light place in the middle of dark ones; with the edge, 11 places of 5 pixels.
        let dark = vec![
            vec![true, true, true],
            vec![true, false, true],
            vec![true, true, true],
        ];
        let mut list = DrawList::new();
        draw_picture(&dark, &mut list, Rect::new(4.0, 4.0, 56.0, 56.0));
        let (texture, view) = offscreen_target(&gpu.device, 64, 64);
        let mut renderer = Renderer::new(gpu);
        let target = Target {
            view: &view,
            width: 64,
            height: 64,
        };
        let mut text = TextRenderer::new();
        renderer.render(&mut text.atlas, &target, Some(Color::BLACK), &list);
        let pixels = readback_rgba8(renderer.gpu(), &texture, 64, 64);
        let start = 5;
        for y in 0..55 {
            for x in 0..55 {
                let place = |at: usize| (at / 5).checked_sub(4).filter(|at| *at < 3);
                let black = matches!((place(x), place(y)), (Some(x), Some(y)) if dark[y][x]);
                let shown = pixels[((y + start) * 64 + x + start) * 4];
                assert_eq!(shown, if black { 0 } else { 255 }, "{x}, {y}");
            }
        }
    }

    #[test]
    fn waiting_is_told_in_minutes_and_hours() {
        let minutes = |minutes: u64| waited(minutes * 60_000 + 59_999);
        assert_eq!([0, 1, 59].map(minutes), ["< 1 min", "1 min", "59 min"]);
        assert_eq!([60, 125].map(minutes), ["1 h 00 min", "2 h 05 min"]);
    }

    #[test]
    fn an_evening_has_an_open_end_or_a_number_of_rounds() {
        let mut mode = OpenMic::default();
        mode.change_rounds(-1);
        assert_eq!(mode.rounds, None);
        mode.change_rounds(1);
        assert_eq!(mode.rounds, Some(5));
        for _ in 0..5 {
            assert!(!mode.finished());
            mode.record("Song", &points(&[("Ada", 1)]));
        }
        assert!(mode.finished());
        assert_eq!(mode.headline(), "Ada wins!");
        mode.change_rounds(1);
        assert_eq!(mode.rounds, Some(10));
        mode.change_rounds(-1);
        assert_eq!(mode.rounds, None, "five are already sung");
        // A very long evening goes on beyond the usual end.
        (mode.played, mode.rounds) = (100, Some(100));
        mode.change_rounds(1);
        assert_eq!(mode.rounds, Some(105));
        mode.start_over();
        assert!(mode.standings.is_empty() && mode.played == 0);
    }
}
