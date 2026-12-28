//! The party mode Open mic: guests choose songs on their phones, and whoever wants the
//! same one sings together. The page shows the picture for the phones, who sings next, who
//! is there, and after every round the standings.

use rsing_render::*;

use crate::i18n::{message, numbered, tr};
use crate::pointer::Action;
use crate::starlight;
use crate::stats::Canvas;

pub const TITLE: &str = "Open mic";
pub const SING_WITH_PHONE: &str = "Sing with your phone";
pub const SCAN: &str = "Scan this with the phone, in the same Wi-Fi. The phone warns once, because this computer signs its page itself: go on anyway.";
pub const UNREACHABLE: &str =
    "Phones can't reach this computer. Connect it to a network and try again.";
pub const CONNECTED: &str = "Phones connected: {n}";
/// The numbers of rounds that can be chosen are multiples of this.
const ROUNDS_STEP: usize = 5;
const ROUNDS_MAX: usize = 100;
/// Rows of the lists that fit on the page.
const QUEUE_ROWS: usize = 5;
const GUEST_ROWS: usize = 9;
const TABLE_ROWS: usize = 9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Target {
    /// The next group sings, or the end of the last round is taken back.
    Start,
    /// Show the standings, or the queue again.
    Table,
    Rounds(i32),
    /// Give this guest the queue into the hands, or take it away.
    Organizer(usize),
    /// Take the first group off the queue.
    Dissolve,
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
    pub guest: usize,
    pub notice: Option<&'static str>,
}

impl OpenMic {
    pub fn finished(&self) -> bool {
        self.rounds.is_some_and(|rounds| self.played >= rounds)
    }

    /// A round is over: everybody's points count, and the page begins with the standings.
    pub fn record(&mut self, song: &str, points: &[(String, i64)]) {
        self.played += 1;
        self.table = true;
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
    fn place(&self, row: usize) -> usize {
        let average = self.standings[row].average();
        let first = self.standings.iter().position(|s| s.average() == average);
        first.unwrap_or(row) + 1
    }

    /// From an open end over 5, 10 and so on, never below what is already sung.
    pub fn change_rounds(&mut self, delta: i32) {
        let fewest = (self.played / ROUNDS_STEP + 1) * ROUNDS_STEP;
        self.rounds = match self.rounds {
            None if delta > 0 => Some(fewest),
            None => None,
            Some(rounds) if delta > 0 => Some((rounds + ROUNDS_STEP).clamp(fewest, ROUNDS_MAX)),
            Some(rounds) => rounds.checked_sub(ROUNDS_STEP).filter(|&r| r >= fewest),
        };
    }

    /// Everybody begins again with nothing.
    pub fn start_over(&mut self) {
        *self = OpenMic {
            running: self.running,
            rounds: self.rounds,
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
            0 => return tr("Nobody wins!").to_string(),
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
}

pub struct Guest {
    pub name: String,
    pub here: bool,
    pub organizer: bool,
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
    /// The next song waits until these microphones work.
    pub check: Option<Check>,
}

pub struct Check {
    pub song: String,
    pub singers: Vec<Checked>,
}

/// The microphone of one singer before the song.
pub struct Checked {
    pub name: String,
    pub microphone: String,
    /// 0 at the noise gate, 1 for a loud voice.
    pub level: f32,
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
    list.rrect(left, top, whole, whole, 0.0, Color::WHITE);
    for (y, row) in dark.iter().enumerate() {
        let mut x = 0;
        for run in row.chunk_by(|a, b| a == b) {
            if run[0] {
                let at = |cell: usize| (cell + EDGE) as f32 * size;
                let length = run.len() as f32 * size;
                list.rrect(left + at(x), top + at(y), length, size, 0.0, Color::BLACK);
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

pub fn draw(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    let mode = scene.mode;
    let icon = c.rect(80.0, 29.0, 22.0, 22.0);
    draw_icon(c.list, "mic", icon, GOLD);
    c.label(tr(TITLE), 114.0, 28.0, 20.0, 700.0, ACCENT);
    let font = FontSpec::heading(44.0 * c.scale);
    let (x, y) = (c.left + 80.0 * c.scale, 58.0 * c.scale);
    let headline = mode.headline();
    let room = 1_120.0 * c.scale;
    starlight::label(c.text, c.gpu, c.list, &headline, x, y, font, TEXT, room);

    draw_door(scene, c);
    if let Some(check) = &scene.party.check {
        draw_check(check, c);
    } else if mode.table {
        draw_table(mode, c);
    } else {
        draw_queue(scene, c);
        draw_guests(scene, c);
    }

    if scene.party.check.is_some() {
        c.button(
            tr("Start anyway"),
            [664.0, 624.0, 296.0, 44.0],
            act(Target::Start),
            true,
        );
        c.button(
            tr("Back"),
            [976.0, 624.0, 224.0, 44.0],
            act(Target::Back),
            false,
        );
        return;
    }
    let caption = if mode.finished() {
        "Go on without an end"
    } else {
        "Sing now"
    };
    let ready = mode.finished() || !scene.party.queue.is_empty();
    c.button(
        tr(caption),
        [664.0, 624.0, 296.0, 44.0],
        act(Target::Start),
        ready,
    );
    let other = if mode.table { "Queue" } else { "Standings" };
    c.button(
        tr(other),
        [424.0, 624.0, 224.0, 44.0],
        act(Target::Table),
        false,
    );
    c.button(
        tr("Back"),
        [976.0, 624.0, 224.0, 44.0],
        act(Target::Back),
        false,
    );
    let ink = if mode.notice.is_some() {
        DANGER
    } else {
        TEXT_DIM
    };
    let hint = crate::pad::hint(
        "Enter: sing · Tab: standings · Space: organizer · Delete: remove · P: print",
    );
    let value = mode.notice.map_or(hint.as_ref(), tr);
    let r = c.rect(80.0, 681.0, 1_120.0, 26.0);
    let font = FontSpec::body(17.0 * c.scale);
    starlight::button_content(c.text, c.gpu, c.list, value, r, font, ink, None);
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
            c.label(&count, 100.0, 534.0, 16.0, 280.0, TEXT);
            let print = [100.0, 560.0, 280.0, 34.0];
            c.button(tr("Print the picture"), print, act(Target::Print), false);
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

fn draw_check(check: &Check, c: &mut Canvas<'_>) {
    panel(
        c,
        Rect::new(424.0, 136.0, 776.0, 468.0),
        "Do the microphones work?",
    );
    c.label(&check.song, 444.0, 180.0, 24.0, 736.0, GOLD);
    for (player, singer) in check.singers.iter().enumerate() {
        let y = 232.0 + player as f32 * 60.0;
        let color = PLAYER_COLORS[player % PLAYER_COLORS.len()];
        let s = c.scale;
        let center = (c.left + 458.0 * s, (y + 16.0) * s);
        crate::shapes::player_mark(c.list, player, center, 18.0 * s, color);
        c.label(&singer.name, 484.0, y, 22.0, 260.0, TEXT);
        c.label(&singer.microphone, 484.0, y + 28.0, 14.0, 260.0, TEXT_DIM);
        let meter = c.rect(760.0, y + 10.0, 150.0, 10.0);
        let radius = meter.h / 2.0;
        c.list
            .rrect(meter.x, meter.y, meter.w, meter.h, radius, SURFACE_SOFT);
        let level = singer.level.clamp(0.0, 1.0) * meter.w;
        if level > meter.h {
            c.list
                .rrect(meter.x, meter.y, level, meter.h, radius, color);
        }
        let icon = c.rect(930.0, y + 4.0, 22.0, 22.0);
        match singer.problem {
            None => draw_icon(c.list, "check", icon, SUCCESS),
            Some(problem) => {
                draw_icon(c.list, "cross", icon, DANGER);
                c.label(tr(problem), 962.0, y + 5.0, 16.0, 226.0, DANGER);
            }
        }
    }
}

fn draw_queue(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    panel(c, Rect::new(424.0, 136.0, 456.0, 468.0), "Queue");
    if scene.party.queue.is_empty() {
        let r = c.rect(444.0, 184.0, 416.0, 90.0);
        let font = FontSpec::body(17.0 * c.scale);
        let text = tr(
            "Nobody waits yet. Choose songs on the phones: who wants the same one sings together.",
        );
        starlight::paragraph(c.text, c.gpu, c.list, text, r, font, TEXT_DIM);
    }
    let mut y = 182.0;
    for (at, entry) in scene.party.queue.iter().take(QUEUE_ROWS).enumerate() {
        // The next ones are what everybody looks for.
        let size = if at == 0 { 22.0 } else { 17.0 };
        let ink = if at == 0 { GOLD } else { TEXT };
        c.label(&format!("{}.", at + 1), 444.0, y, size, 30.0, ink);
        c.label(&entry.song, 480.0, y, size, 380.0, ink);
        c.label(
            &entry.names,
            480.0,
            y + size * 1.4,
            size * 0.85,
            380.0,
            TEXT_DIM,
        );
        y += size * 2.8 + 6.0;
    }
    if let Some(more) = scene.party.queue.len().checked_sub(QUEUE_ROWS + 1) {
        c.label(&format!("+ {}", more + 1), 480.0, y, 15.0, 380.0, TEXT_DIM);
    }
    if scene.party.open.is_empty() {
        return;
    }
    let title = tr("Looking for others");
    c.label(title, 444.0, 464.0, 16.0, 416.0, ACCENT);
    for (at, entry) in scene.party.open.iter().take(4).enumerate() {
        let line = format!("{} · {}", entry.names, entry.song);
        c.label(&line, 444.0, 490.0 + at as f32 * 26.0, 16.0, 416.0, TEXT);
    }
}

fn draw_guests(scene: &Scene<'_>, c: &mut Canvas<'_>) {
    panel(c, Rect::new(904.0, 136.0, 296.0, 468.0), "Guests");
    // The chosen one stays in view.
    let first = scene.mode.guest.saturating_sub(GUEST_ROWS - 1);
    let rows = scene.party.guests.iter().enumerate().skip(first);
    for (line, (at, guest)) in rows.take(GUEST_ROWS).enumerate() {
        let r = [916.0, 180.0 + line as f32 * 46.0, 272.0, 40.0];
        let role = match guest.organizer {
            true => format!("{} · {}", guest.name, tr("Organizer")),
            false if guest.here => guest.name.clone(),
            false => format!("({})", guest.name),
        };
        let chosen = at == scene.mode.guest;
        c.button(&role, r, act(Target::Organizer(at)), chosen);
    }
}

fn draw_table(mode: &OpenMic, c: &mut Canvas<'_>) {
    panel(c, Rect::new(424.0, 136.0, 776.0, 468.0), "Standings");
    let columns = [
        ("Player", 500.0, 250.0),
        ("Songs", 760.0, 70.0),
        ("Average", 840.0, 90.0),
        ("Best", 940.0, 70.0),
    ];
    for (title, x, width) in columns {
        c.label(tr(title), x, 172.0, 15.0, width, TEXT_DIM);
    }
    for (row, standing) in mode.standings.iter().take(TABLE_ROWS).enumerate() {
        let y = 202.0 + row as f32 * 43.0;
        let place = mode.place(row);
        let ink = if place == 1 { GOLD } else { TEXT };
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
    let more = mode.standings.len().saturating_sub(TABLE_ROWS);
    if more > 0 {
        c.label(&format!("+ {more}"), 446.0, 584.0, 14.0, 100.0, TEXT_DIM);
    }
    if mode.played > 0 {
        let again = [1_020.0, 144.0, 168.0, 28.0];
        c.button(tr("Start over"), again, act(Target::StartOver), false);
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
        mode.start_over();
        assert!(mode.standings.is_empty() && mode.played == 0);
    }
}
