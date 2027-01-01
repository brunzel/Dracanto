//! The results screen: a card per singer with the counted points and the map of
//! the round, the race between several singers or the average of a duet, and what
//! to do next.
//! All sizes are authored at 1280x720.

use crate::i18n::{message, tr};
use crate::inks::{good, ink};
use crate::motion::MotionPolicy;
use crate::performance::{grade_color, Race, Review, Strip, RACE_STEPS};
use crate::pointer::{Action, Command, HitRegion};
use crate::results_motion::{ResultsMotion, POP_MS};
use crate::starlight::{button_content, fit, name_and_part, panel, score_label, star_burst};
use crate::{viewport_scale, ResultRow, STAR_POINTS};
use rsing_render::*;
use rsing_scoring::ScoreParts;

mod pages;
pub use pages::{draw_pager, draw_top, top_layout};

/// Where to go from the results.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NextStep {
    /// The same song with the same singers.
    Restart,
    #[default]
    Songs,
    Players,
}

impl NextStep {
    /// Every step after a single song; a medley only goes back.
    pub fn available(single_song: bool) -> &'static [NextStep] {
        if single_song {
            &[Self::Restart, Self::Songs, Self::Players]
        } else {
            &[Self::Songs]
        }
    }

    pub fn moved(self, delta: i32, steps: &[NextStep]) -> Self {
        let at = steps.iter().position(|s| *s == self).unwrap_or(0) as i32;
        let last = steps.len() as i32 - 1;
        steps[(at + delta).clamp(0, last) as usize]
    }

    fn label(self, destination: Option<&'static str>) -> &'static str {
        match self {
            Self::Restart => "Restart",
            Self::Songs => destination.unwrap_or("Choose another song"),
            Self::Players => "Players",
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Restart => "mic",
            Self::Songs => "music_note",
            Self::Players => "users",
        }
    }
}

/// Snapshot of the round just recorded. The next singers and even the next
/// tournament stage may already be different by the time the cards appear.
pub struct RoundResult {
    pub headline: String,
    pub winners: Vec<bool>,
    pub destination: &'static str,
    rule: String,
    adjusted: Option<Vec<i64>>,
}

impl RoundResult {
    pub fn new(game: &crate::contest::Game, number: usize, rows: &mut [ResultRow]) -> Option<Self> {
        use crate::contest::{Game, Stake};
        let core = game.core();
        let round = core.rounds.get(number)?;
        let verdict = round.verdict.as_ref()?;
        if rows.len() != verdict.scores.len() {
            return None;
        }
        let teams = core.kind().limits().teams.is_some();
        let mut winners = round.winners();
        let mut names = Vec::new();
        for (seat, row) in rows.iter_mut().enumerate() {
            let name = if teams {
                let team = core.team_name(round.seats[seat].side);
                row.name = if round.mode == crate::rules::Mode::TeamSinging {
                    team.clone()
                } else {
                    format!("{} · {team}", row.name)
                };
                team
            } else {
                row.name.clone()
            };
            if winners[seat] {
                names.push(name);
            }
        }
        let headline = match names.len() {
            0 => tr("Nobody wins this round.").to_owned(),
            n if n == rows.len() => {
                // In particular a tied duel awards neither the field nor a trophy.
                winners.fill(false);
                tr("Draw").to_owned()
            }
            _ => message("Round won by {name}", &[("name", names.join(" & "))]),
        };
        let stage = match (game, round.stake) {
            (Game::TicTacToe(board), Stake::Field(at)) => {
                format!(
                    "{} · {}",
                    tr("Tic Tac Toe"),
                    crate::board_screen::coordinate(board, at)
                )
            }
            (Game::TicTacToe(_), _) => tr("Deciding duel").to_owned(),
            (Game::Tournament(bracket), Stake::Duel(at)) => {
                let duel = &bracket.duels()[at];
                crate::board_screen::stage_name(duel.stage, duel.consolation)
            }
            (Game::Groups(groups), Stake::Group(at)) => {
                let group = &groups.groups()[at];
                let tiebreak = number > 0 && core.rounds[number - 1].stake == round.stake;
                crate::board_screen::groups::group_title(
                    group.phase,
                    group.number,
                    group.finale,
                    tiebreak,
                )
            }
            _ => message(
                "Round {n} of {total}",
                &[
                    ("n", (number + 1).to_string()),
                    ("total", core.rounds.len().to_string()),
                ],
            ),
        };
        let rule = crate::challenge_screen::round_line(round.mode, Some(verdict), false);
        // A plugin can change the total without changing the song statistics.
        // Keep the original singing scores for the records and the breakdown.
        let adjusted = rows
            .iter()
            .map(|r| r.score)
            .ne(verdict.scores.iter().copied())
            .then(|| verdict.scores.clone());
        Some(Self {
            headline,
            winners,
            rule: format!("{stage} · {rule}"),
            destination: crate::contest_screen::table_label(game),
            adjusted,
        })
    }

    pub fn adjusted(&self) -> bool {
        self.adjusted.is_some()
    }

    pub fn parts(&self, player: usize, row: &ResultRow) -> ScoreParts {
        match &self.adjusted {
            Some(scores) => ScoreParts {
                notes: scores[player],
                ..Default::default()
            },
            None => row.counted_parts(),
        }
    }
}

/// Microphone delays that would have fitted the singing better.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DelayOffer {
    /// One entry per microphone, and at least one.
    pub mics: Vec<BetterDelay>,
    pub applied: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BetterDelay {
    /// Who sang into this microphone; empty if there was only one.
    pub singers: String,
    pub old_ms: i64,
    pub new_ms: i64,
}

impl DelayOffer {
    fn text(&self) -> String {
        let named = |mic: &BetterDelay, value: String| match mic.singers.as_str() {
            "" => value,
            singers => format!("{singers} {value}"),
        };
        if let ([mic], false) = (&self.mics[..], self.applied) {
            let hint = message(
                "Mic delay {old} → {new} ms fits the singing better",
                &[
                    ("old", mic.old_ms.to_string()),
                    ("new", mic.new_ms.to_string()),
                ],
            );
            return match mic.singers.as_str() {
                "" => hint,
                singers => format!("{singers}: {hint}"),
            };
        }
        let values = self.mics.iter().map(|mic| {
            let old = (!self.applied).then(|| format!("{} → ", mic.old_ms));
            named(mic, format!("{}{} ms", old.unwrap_or_default(), mic.new_ms))
        });
        let values: Vec<_> = values.collect();
        format!("{}: {}", tr("Mic delay"), values.join("  ·  "))
    }
}

pub struct ResultsView<'a> {
    pub rows: &'a [ResultRow],
    pub review: &'a Review,
    pub song_label: &'a str,
    /// The best score of this song before this round, for the level of every
    /// singer. Empty if nobody can set a record.
    pub records: &'a [Option<i64>],
    pub motion: &'a ResultsMotion,
    pub over_video: bool,
    pub round: Option<&'a RoundResult>,
    pub destination: Option<&'static str>,
    pub steps: &'a [NextStep],
    pub focus: NextStep,
    pub delay: Option<&'a DelayOffer>,
}

/// Inks for headline and side notes outside the cards. The scrim over a video
/// is dark in every theme, also where the theme's own text is.
pub fn outside_inks(over_video: bool) -> (Color, Color) {
    if over_video {
        (ON_SCRIM, ON_SCRIM.with_alpha(0.8))
    } else {
        (TEXT, TEXT_DIM)
    }
}

/// Opacity of the scrim over a video. It gets denser toward the upper and lower
/// edge, where a bright picture would swallow the texts.
const VIDEO_SCRIM: f32 = 0.7;
const EDGE_SCRIM: f32 = 0.7;
const EDGE_HEIGHT: f32 = 220.0;

fn draw_scrim(list: &mut DrawList, w: f32, h: f32, s: f32) {
    list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(VIDEO_SCRIM));
    let edge = SCRIM.with_alpha(EDGE_SCRIM);
    let clear = SCRIM.with_alpha(0.0);
    let height = EDGE_HEIGHT * s;
    list.gradient(0.0, 0.0, w, height, 0.0, edge, clear, false);
    list.gradient(0.0, h - height, w, height, 0.0, clear, edge, false);
}

/// Colors of plain notes, golden notes and line bonus.
const PART_COLORS: [Color; 3] = [SUCCESS, GOLD, ACCENT_HOT];

/// What is not reached or not yet counted.
const EMPTY: Color = TEXT_MUTED.with_alpha(0.3);

const CARDS_TOP: f32 = 156.0;
/// Room between the cards' end and the lower edge: hint and buttons.
const FOOTER: f32 = 116.0;
/// The race, or the average of a duet.
const BELOW_HEIGHT: f32 = 96.0;
/// The names of six singers below each other need more.
const BELOW_CROWD: f32 = 118.0;
/// More singers than this have narrow, lower cards.
const WIDE_CARDS: usize = 4;
const BELOW_GAP: f32 = 12.0;

/// Where the pieces of a card are, from its top.
struct CardLayout {
    height: f32,
    name: (f32, f32),
    score: (f32, f32),
    caption: f32,
    bar: f32,
    stars: (f32, f32),
    rows: f32,
    row_height: f32,
    row_font: f32,
    map: f32,
    words: f32,
}

fn card_layout(singers: usize) -> CardLayout {
    match singers {
        0 | 1 => CardLayout {
            height: 424.0,
            name: (16.0, 24.0),
            score: (38.0, 96.0),
            caption: 146.0,
            bar: 174.0,
            stars: (200.0, 32.0),
            rows: 250.0,
            row_height: 29.0,
            row_font: 18.0,
            map: 350.0,
            words: 386.0,
        },
        2 => CardLayout {
            height: 340.0,
            name: (12.0, 22.0),
            score: (22.0, 84.0),
            caption: 112.0,
            bar: 136.0,
            stars: (156.0, 26.0),
            rows: 194.0,
            row_height: 24.0,
            row_font: 16.0,
            map: 278.0,
            words: 308.0,
        },
        3..=WIDE_CARDS => CardLayout {
            height: 340.0,
            name: (12.0, 20.0),
            score: (30.0, 62.0),
            caption: 97.0,
            bar: 120.0,
            stars: (138.0, 22.0),
            rows: 169.0,
            row_height: 19.0,
            row_font: 15.0,
            map: 278.0,
            words: 308.0,
        },
        _ => CardLayout {
            height: 318.0,
            name: (12.0, 18.0),
            score: (31.0, 48.0),
            caption: 85.0,
            bar: 107.0,
            stars: (123.0, 19.0),
            rows: 150.0,
            row_height: 18.0,
            row_font: 14.0,
            map: 254.0,
            words: 284.0,
        },
    }
}

/// One card per singer side by side, like the score cards while singing, and
/// below them the race or the average of a duet.
pub fn layout(singers: usize, below: bool, w: f32, h: f32) -> (Vec<Rect>, Option<Rect>) {
    let s = viewport_scale(w, h);
    let singers = singers.min(crate::MAX_PLAYERS);
    let (total, gap) = match singers {
        0 | 1 => (760.0, 0.0),
        2 => (1100.0, 24.0),
        3 => (1180.0, 20.0),
        4 => (1200.0, 16.0),
        _ => (1200.0, 12.0),
    };
    let below_height = if singers > WIDE_CARDS {
        BELOW_CROWD
    } else {
        BELOW_HEIGHT
    };
    let total = (total * s).min(w * 0.94);
    let gap = gap * s;
    let height = card_layout(singers).height * s;
    let below_room = if below {
        (below_height + BELOW_GAP) * s
    } else {
        0.0
    };
    let room = h - (CARDS_TOP + FOOTER) * s;
    let top = CARDS_TOP * s + ((room - height - below_room) / 2.0).max(0.0);
    let left = (w - total) / 2.0;
    let width = (total - gap * singers.saturating_sub(1) as f32) / singers.max(1) as f32;
    let cards = (0..singers)
        .map(|i| Rect::new(left + i as f32 * (width + gap), top, width, height))
        .collect();
    let y = top + height + BELOW_GAP * s;
    let below = below.then(|| Rect::new(left, y, total, below_height * s));
    (cards, below)
}

#[derive(Clone, Copy)]
enum Align {
    Left,
    Center,
    Right,
}

struct Canvas<'a> {
    gpu: &'a Gpu,
    text: &'a mut TextRenderer,
    list: &'a mut DrawList,
    s: f32,
    policy: MotionPolicy,
}

impl Canvas<'_> {
    /// One line that shrinks to 65% and then ends in an ellipsis.
    fn line(
        &mut self,
        value: &str,
        [x, y]: [f32; 2],
        font: FontSpec,
        color: Color,
        max_w: f32,
        align: Align,
    ) -> f32 {
        let (value, fitted) = fit(self.text, value, font, max_w, 0.65);
        let width = self.text.measure(&value, fitted, None).0;
        let x = match align {
            Align::Left => x,
            Align::Center => x - width / 2.0,
            Align::Right => x - width,
        };
        self.text.draw(
            &self.gpu.device,
            &self.gpu.queue,
            self.list,
            x,
            // Keep the baseline of the full size.
            y + font.size - fitted.size,
            &value,
            fitted,
            color,
            None,
        );
        width
    }

    fn body(&self, size: f32) -> FontSpec {
        FontSpec::body(size * self.s)
    }

    /// Fade and move everything drawn since `start`.
    fn present(&mut self, start: usize, rise: f32, alpha: f32) {
        let offset = (rise * self.s * self.policy.amplitude()).round();
        self.list.present_since(start, [0.0, offset], alpha);
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw(
    view: &ResultsView<'_>,
    gpu: &Gpu,
    text: &mut TextRenderer,
    list: &mut DrawList,
    w: f32,
    h: f32,
    hits: &mut Vec<HitRegion>,
) {
    let s = viewport_scale(w, h);
    let policy = crate::motion::policy();
    let motion = view.motion;
    if view.over_video {
        draw_scrim(list, w, h, s);
    }
    let mut c = Canvas {
        gpu,
        text,
        list,
        s,
        policy,
    };
    draw_header(&mut c, view, w);
    let review = view.review;
    let below = review.race.is_some() || review.average.is_some();
    let (cards, below) = layout(view.rows.len(), below, w, h);
    let winners = view.round.map_or_else(
        || crate::result_winners(view.rows),
        |round| round.winners.clone(),
    );
    let records = crate::new_records(view.rows, view.records);
    for (i, rect) in cards.iter().enumerate() {
        let start = c.list.items.len();
        draw_card(&mut c, view, i, *rect, winners[i], records[i]);
        let pose = motion.card_pose(i, policy);
        c.list
            .present_since(start, pose.offset.map(|v| (v * s).round()), pose.alpha);
    }
    if let Some(rect) = below {
        let start = c.list.items.len();
        if let Some(race) = &review.race {
            draw_race(&mut c, view, race, rect);
        } else if let Some(average) = &review.average {
            draw_average(&mut c, motion, average, rect);
        }
        let pose = motion.card_pose(cards.len(), policy);
        c.list
            .present_since(start, pose.offset.map(|v| (v * s).round()), pose.alpha);
    }
    let dim = motion.suspense(policy) * 0.2;
    if dim > 0.0 {
        c.list.rrect(0.0, 0.0, w, h, 0.0, SCRIM.with_alpha(dim));
    }
    draw_celebration(&mut c, view, &cards, &winners, &records, w, h);
    if !motion.reveal_complete(policy) {
        // A click anywhere completes the reveal, like a key.
        hits.push(HitRegion::new(
            Rect::new(0.0, 0.0, w, h),
            Action::Command(Command::Confirm),
        ));
    }
    let shown = motion.buttons(policy);
    if shown > 0.0 {
        let start = c.list.items.len();
        let mut regions = draw_buttons(&mut c, view, w, h);
        regions.extend(view.delay.and_then(|d| draw_delay(&mut c, d, w, h)));
        c.present(start, 8.0 * (1.0 - shown), shown);
        if motion.reveal_complete(policy) {
            hits.append(&mut regions);
        }
    }
}

/// While the points are counted only the song is named; the verdict would give
/// away how it ends.
fn draw_header(c: &mut Canvas<'_>, view: &ResultsView<'_>, w: f32) {
    let s = c.s;
    let (bright, dim) = outside_inks(view.over_video);
    let shown = view.motion.verdict(c.policy);
    let before = 1.0 - 2.0 * shown;
    if before > 0.0 {
        let start = c.list.items.len();
        c.line(
            view.song_label,
            [w / 2.0, 66.0 * s],
            FontSpec::heading(36.0 * s),
            bright,
            w * 0.9,
            Align::Center,
        );
        c.present(start, 0.0, before);
    }
    if shown <= 0.0 {
        return;
    }
    let start = c.list.items.len();
    let (headline, note) = if let Some(round) = view.round {
        (round.headline.as_str(), round.rule.as_str())
    } else {
        let (headline, note) = crate::verdict(view.rows);
        (tr(headline), tr(note))
    };
    if !note.is_empty() {
        c.line(
            note,
            [w / 2.0, 26.0 * s],
            c.body(16.0),
            dim,
            w * 0.8,
            Align::Center,
        );
    }
    c.line(
        headline,
        [w / 2.0, 53.0 * s],
        FontSpec::heading(48.0 * s),
        bright,
        w * 0.92,
        Align::Center,
    );
    let song = match crate::shared_record(view.records) {
        Some(best) if best > 0 => format!(
            "{}  ·  {} {}",
            view.song_label,
            tr("Highest score"),
            score_label(best)
        ),
        _ => view.song_label.to_string(),
    };
    c.line(
        &song,
        [w / 2.0, 117.0 * s],
        c.body(20.0),
        dim,
        w * 0.86,
        Align::Center,
    );
    c.present(start, 14.0 * (1.0 - shown), shown);
}

/// The record that this singer of a duet competed with. It stands on the card
/// if the header has none that everybody could beat.
fn own_record(row: &ResultRow, records: &[Option<i64>], player: usize) -> Option<i64> {
    let own = records.get(player).copied().flatten();
    let alone = row.part.is_some() && crate::shared_record(records).is_none();
    own.filter(|best| alone && *best > 0)
}

/// `caption` behind the title of the score, if the player wants one.
fn titled(row: &ResultRow, score: i64, caption: &str) -> String {
    if row.old_title {
        let title = tr(crate::stage_extras::old_title(score));
        format!("{title}  ·  {caption}")
    } else {
        caption.to_string()
    }
}

fn draw_card(
    c: &mut Canvas<'_>,
    view: &ResultsView<'_>,
    player: usize,
    rect: Rect,
    winner: bool,
    record: bool,
) {
    let s = c.s;
    let row = &view.rows[player];
    let motion = view.motion;
    let policy = c.policy;
    let at = card_layout(view.rows.len());
    let y = |v: f32| rect.y + v * s;
    let color = PLAYER_COLORS[player % PLAYER_COLORS.len()];
    let decided = motion.decided(policy);
    let shown = motion.verdict(policy);
    let pad = if rect.w > 400.0 * s { 25.0 } else { 16.0 } * s;
    let (left, right) = (rect.x + pad, rect.right() - pad);
    let width = right - left;

    let radius = 20.0 * s;
    // A song record can belong to someone who lost under the party rule.
    let gold = decided && (winner || (record && view.round.is_none()));
    if gold {
        c.list
            .glow_rrect(rect.x, rect.y, rect.w, rect.h, radius, GOLD, 0.7 * shown);
    }
    panel(c.list, rect, s, color);
    if gold {
        c.list.rrect_stroke(
            rect.x,
            rect.y,
            rect.w,
            rect.h,
            radius,
            2.0 * s,
            GOLD.with_alpha(shown),
        );
    }

    // Name and trophy, with the mark that the singer had during the song.
    let mark = if view.rows.len() > 1 { 20.0 * s } else { 0.0 };
    if mark > 0.0 {
        let center = (left + 6.0 * s, y(at.name.0 + at.name.1 * 0.63));
        crate::shapes::player_mark(c.list, player, center, 12.0 * s, color);
    }
    let (name_x, name_font) = (left + mark, c.body(at.name.1));
    let contest = crate::is_contest(view.rows);
    // The trophy of a contest stands at the end of the row.
    let trophy = if contest || row.part.is_none() {
        46.0 * s
    } else {
        0.0
    };
    let name_w = width - trophy - mark;
    if row.part.is_some() {
        draw_name_and_part(c, row, [name_x, y(at.name.0)], name_font, name_w, contest);
    } else {
        c.line(
            &row.name,
            [name_x, y(at.name.0)],
            name_font,
            TEXT,
            name_w,
            Align::Left,
        );
    }
    if decided && winner {
        let pop = motion
            .verdict_ms(policy)
            .map_or(1.0, |age| ResultsMotion::pop(age, policy));
        let d = 34.0 * s * pop;
        let (cx, cy) = trophy_center(rect, s);
        let badge = Rect::new(cx - d / 2.0, cy - d / 2.0, d, d);
        c.list.gradient(
            badge.x,
            badge.y,
            d,
            d,
            d / 2.0,
            GOLD.lerp(Color::WHITE, 0.3),
            GOLD,
            false,
        );
        let icon = Rect::new(cx - d * 0.27, cy - d * 0.27, d * 0.54, d * 0.54);
        draw_icon(c.list, "trophy", icon, SCRIM);
    }

    // The counted score and what stands below it.
    let parts = view
        .round
        .map_or_else(|| row.counted_parts(), |round| round.parts(player, row));
    let cx = rect.centerx();
    let score_font = FontSpec {
        family: FontFamily::Body,
        weight: Weight::SemiBold,
        size: at.score.1 * s,
    };
    let score = motion.score(&parts, policy);
    c.line(
        &score_label(score),
        [cx, y(at.score.0)],
        score_font,
        ink(GOLD, 3.0),
        width,
        Align::Center,
    );
    if let Some(notice) = row.mic_notice() {
        c.line(
            tr(notice),
            [cx, y(at.caption) - 3.0 * s],
            c.body(15.0),
            ink(DANGER, 4.5),
            width,
            Align::Center,
        );
    } else if decided && record {
        let start = c.list.items.len();
        let font = c.body(14.0);
        let caption = titled(row, score, tr("New record!"));
        let (label, font) = fit(c.text, &caption, font, width - 24.0 * s, 0.65);
        let tw = c.text.measure(&label, font, None).0 + 24.0 * s;
        let badge = Rect::new(cx - tw / 2.0, y(at.caption) - 3.0 * s, tw, 22.0 * s);
        c.list
            .rrect(badge.x, badge.y, badge.w, badge.h, badge.h / 2.0, GOLD);
        button_content(c.text, c.gpu, c.list, &label, badge, font, SCRIM, None);
        c.present(start, 0.0, shown);
    } else {
        let start = c.list.items.len();
        let own = own_record(row, view.records, player).filter(|_| decided);
        let caption = match own {
            Some(best) => format!("{} {}", tr("Highest score"), score_label(best)),
            None => tr("POINTS / 10 000").to_string(),
        };
        // The title would tell too early how the count ends.
        let named = decided && row.old_title;
        let caption = if named {
            titled(row, score, &caption)
        } else {
            caption
        };
        c.line(
            &caption,
            [cx, y(at.caption)],
            c.body(if own.is_some() || named { 14.0 } else { 12.0 }),
            TEXT_DIM,
            width,
            Align::Center,
        );
        c.present(start, 0.0, if own.is_some() { shown } else { 1.0 });
    }

    let shares = motion.counted(policy);
    let points = [parts.notes, parts.golden, parts.line_bonus];
    let counted: [f64; 3] = std::array::from_fn(|i| points[i] as f64 * shares[i]);
    draw_bar(c, Rect::new(left, y(at.bar), width, 8.0 * s), counted);
    draw_stars(
        c,
        motion,
        &parts,
        [cx, y(at.stars.0)],
        at.stars.1 * s,
        player,
    );

    // Parts on the left, facts on the right; narrow cards list all of them.
    let columns = if rect.w > 480.0 * s { 2 } else { 1 };
    let gap = 28.0 * s;
    let column_w = (width - gap * (columns - 1) as f32) / columns as f32;
    let adjusted = view.round.is_some_and(RoundResult::adjusted);
    let captions = if adjusted {
        ["Singing", "Difference", "Points"]
    } else {
        ["Notes", "Golden notes", "Line bonus"]
    };
    for (i, caption) in captions.into_iter().enumerate() {
        let row_rect = Rect::new(
            left,
            y(at.rows + i as f32 * at.row_height),
            column_w,
            at.row_font * s,
        );
        let marker = |list: &mut DrawList, r: Rect| {
            list.rrect(r.x, r.y, r.w, r.h, 2.5 * s, PART_COLORS[i]);
        };
        let value = if adjusted {
            let delta = parts.notes - row.score;
            match i {
                0 => score_label((row.score as f64 * shares[0]).round() as i64),
                1 => format!("{:+}", (delta as f64 * shares[0]).round() as i64),
                _ => score_label(score),
            }
        } else {
            score_label(counted[i].round() as i64)
        };
        draw_fact(
            c,
            row_rect,
            tr(caption),
            &value,
            if adjusted { None } else { Some(&marker) },
        );
    }
    let facts = motion.facts(policy);
    if facts > 0.0 {
        let start = c.list.items.len();
        // 229 of 230 are not 100%.
        let percent = row.percent.floor();
        let hit = if rect.w < 240.0 * s {
            // Beside the caption there is no room for more.
            format!("{percent}%")
        } else {
            format!("{percent}%  ·  {}/{}", row.hit_count, row.scored_count)
        };
        let streak = row.longest_streak.to_string();
        let bracket = |list: &mut DrawList, r: Rect| {
            draw_bracket(list, r.x, r.right(), r.y + r.h * 0.25, s);
        };
        let facts_list: [(&str, &str, Option<Marker>); 2] = [
            ("Notes hit", &hit, None),
            ("Best streak", &streak, Some(&bracket)),
        ];
        for (i, (caption, value, marker)) in facts_list.into_iter().enumerate() {
            let (x, line) = if columns == 2 {
                (left + column_w + gap, i as f32)
            } else {
                (left, (i + 3) as f32)
            };
            let row_rect = Rect::new(
                x,
                y(at.rows + line * at.row_height),
                column_w,
                at.row_font * s,
            );
            draw_fact(c, row_rect, tr(caption), value, marker);
        }
        c.present(start, 0.0, facts);
    }
    if let Some(strip) = view.review.strips.get(player) {
        let map = Rect::new(left, y(at.map), width, 14.0 * s);
        draw_strip(c, strip, map, y(at.words), motion.course(policy), facts);
    }
}

/// The singer of a duet and the sung part: at the other end of the row, or in a
/// contest beside the name, because the trophy of the winner comes there.
fn draw_name_and_part(
    c: &mut Canvas<'_>,
    row: &ResultRow,
    [x, y]: [f32; 2],
    font: FontSpec,
    room: f32,
    contest: bool,
) {
    let gap = 12.0 * c.s;
    let texts = [(&*row.name, font), (&*row.part_name, c.body(17.0))];
    let [name, part] = name_and_part(c.text, texts, room, gap);
    let part_x = if contest {
        x + name.2 + gap
    } else {
        x + room - part.2
    };
    for ((text, fitted, width), x, color) in [(name, x, TEXT), (part, part_x, TEXT_DIM)] {
        // All sizes share the baseline of the full name.
        let y = y + font.size - fitted.size;
        c.line(&text, [x, y], fitted, color, width + c.s, Align::Left);
    }
}

/// Draws the sign of a row into a square.
type Marker<'a> = &'a dyn Fn(&mut DrawList, Rect);

/// Caption on the left, value on the right, and a mark that explains a color.
fn draw_fact(c: &mut Canvas<'_>, rect: Rect, caption: &str, value: &str, marker: Option<Marker>) {
    let font = FontSpec::body(rect.h);
    let value_w = c.line(
        value,
        [rect.right(), rect.y],
        font,
        TEXT,
        rect.w * 0.6,
        Align::Right,
    );
    let mut x = rect.x;
    if let Some(marker) = marker {
        let d = rect.h * 0.62;
        marker(c.list, Rect::new(x, rect.y + rect.h * 0.76 - d / 2.0, d, d));
        x += d + rect.h * 0.45;
    }
    let room = rect.right() - value_w - rect.h * 0.6 - x;
    c.line(caption, [x, rect.y], font, TEXT_DIM, room, Align::Left);
}

/// Points as one bar of 10,000, with notches where the stars are.
fn draw_bar(c: &mut Canvas<'_>, rect: Rect, counted: [f64; 3]) {
    let s = c.s;
    let radius = rect.h / 2.0;
    c.list.rrect(rect.x, rect.y, rect.w, rect.h, radius, EMPTY);
    let mut x = rect.x;
    for (points, color) in counted.into_iter().zip(PART_COLORS) {
        let w = rect.w * (points / 10_000.0) as f32;
        if w >= 0.5 {
            // A hairline of the card separates the parts.
            let gap = if x > rect.x { 1.5 * s } else { 0.0 };
            let w = (w - gap).max(1.0);
            c.list
                .rrect(x + gap, rect.y, w, rect.h, radius.min(w / 2.0), color);
            x += gap + w;
        }
    }
    for star in &STAR_POINTS[1..] {
        let x = rect.x + rect.w * *star as f32 / 10_000.0;
        c.list
            .rrect(x - s, rect.y - s, 2.0 * s, rect.h + 2.0 * s, 0.0, PANEL);
    }
}

fn draw_stars(
    c: &mut Canvas<'_>,
    motion: &ResultsMotion,
    parts: &ScoreParts,
    [cx, y]: [f32; 2],
    d: f32,
    player: usize,
) {
    let step = d * 1.34;
    for (star, threshold) in STAR_POINTS.into_iter().enumerate() {
        let x = cx + (star as f32 - 2.0) * step;
        let cy = y + d / 2.0;
        let around = |d: f32| Rect::new(x - d / 2.0, cy - d / 2.0, d, d);
        let Some(age) = motion.passed_ms(parts, threshold, c.policy) else {
            draw_icon(c.list, "star_outline", around(d), TEXT_DIM.with_alpha(0.5));
            continue;
        };
        c.list
            .soft_light(x - d, cy - d, d * 2.0, d * 2.0, GOLD.with_alpha(0.14));
        let pop = ResultsMotion::pop(age, c.policy);
        draw_icon(c.list, "star", around(d * pop), GOLD);
        if age < POP_MS {
            star_burst(
                c.list,
                x,
                cy,
                age * 850.0 / POP_MS,
                d / 29.0,
                GOLD,
                3,
                player * 7 + star,
            );
        }
    }
}

fn draw_bracket(list: &mut DrawList, x0: f32, x1: f32, y: f32, s: f32) {
    let (t, h) = (2.0 * s, 5.0 * s);
    list.rrect(x0, y + h - t, x1 - x0, t, 0.0, ACCENT);
    list.rrect(x0, y, t, h, 0.0, ACCENT);
    list.rrect(x1 - t, y, t, h, 0.0, ACCENT);
}

/// One block per line, higher and warmer the better it was sung. A dot marks
/// golden notes, a star the best line, whose words follow below.
fn draw_strip(
    c: &mut Canvas<'_>,
    strip: &Strip,
    rect: Rect,
    words_y: f32,
    course: f32,
    facts: f32,
) {
    let s = c.s;
    let count = strip.blocks.len();
    if count == 0 {
        return;
    }
    let step = (rect.w + s) / count as f32;
    let block_w = (step - s).max(1.0);
    let x_of = |i: usize| rect.x + i as f32 * step;
    let best = strip.best.as_ref().filter(|_| facts > 0.0);
    for (i, block) in strip.blocks.iter().enumerate() {
        let x = x_of(i);
        let grown = (course * count as f32 - i as f32).clamp(0.0, 1.0);
        let full = rect.h * (0.4 + 0.6 * block.coverage as f32);
        let height = (full * grown).max(2.0 * s);
        let color = if grown > 0.0 {
            grade_color(block.coverage)
        } else {
            EMPTY
        };
        let radius = (2.0 * s).min(block_w / 2.0);
        c.list
            .rrect(x, rect.bottom() - height, block_w, height, radius, color);
        // The star of the best line takes the room above it.
        if best.is_some_and(|(at, _)| (x_of(*at) - x).abs() < 9.0 * s) {
            continue;
        }
        if let Some(hit) = block.golden.filter(|_| grown >= 1.0) {
            let d = (5.0 * s).min(block_w.max(3.0 * s));
            let (cx, cy) = (x + block_w / 2.0, rect.y - 5.0 * s);
            if hit >= 0.5 {
                c.list.circle(cx - d / 2.0, cy - d / 2.0, d, GOLD);
            } else {
                let ink = TEXT_DIM.with_alpha(0.7);
                c.list.circle_stroke(cx - d / 2.0, cy - d / 2.0, d, s, ink);
            }
        }
    }
    let start = c.list.items.len();
    if let Some((first, last)) = strip.streak {
        let end = x_of(last) + block_w;
        draw_bracket(c.list, x_of(first), end, rect.bottom() + 3.0 * s, s);
    }
    if let Some((at, words)) = best {
        let d = 12.0 * s;
        let x = x_of(*at) + block_w / 2.0;
        let star = Rect::new(x - d / 2.0, rect.y - 5.0 * s - d / 2.0, d, d);
        draw_icon(c.list, "star", star, ink(GOLD, 2.2));
        let d = 14.0 * s;
        let icon = Rect::new(rect.x, words_y + 6.0 * s, d, d);
        draw_icon(c.list, "star", icon, ink(GOLD, 2.2));
        // Better the first words in a readable size than all of them.
        let room = rect.w - 22.0 * s;
        let (words, font) = fit(c.text, words, c.body(18.0), room, 1.0);
        c.line(
            &words,
            [rect.x + 22.0 * s, words_y],
            font,
            TEXT,
            room + s,
            Align::Left,
        );
    }
    c.present(start, 0.0, facts);
}

/// Who was ahead: the leader runs along the top, the others as far below as
/// they are behind. Names stand at the ends of their curves.
fn draw_race(c: &mut Canvas<'_>, view: &ResultsView<'_>, race: &Race, rect: Rect) {
    let s = c.s;
    let motion = view.motion;
    panel(c.list, rect, s, ACCENT);
    let names_w = 206.0 * s;
    let plot = Rect::new(
        rect.x + 20.0 * s,
        rect.y + 16.0 * s,
        rect.w - 40.0 * s - names_w,
        rect.h - 32.0 * s,
    );
    let at = |step: f32, value: f32| {
        [
            plot.x + plot.w * step / RACE_STEPS as f32,
            plot.y + plot.h * value,
        ]
    };
    let ring = |list: &mut DrawList, [x, y]: [f32; 2], d: f32, color: Color| {
        let edge = d + 4.0 * s;
        list.circle(x - edge / 2.0, y - edge / 2.0, edge, PANEL);
        list.circle(x - d / 2.0, y - d / 2.0, d, color);
    };
    let reached = motion.course(c.policy) * RACE_STEPS as f32;
    let whole = (reached as usize).min(RACE_STEPS);
    let ink_of = |player: usize| {
        let color = PLAYER_COLORS[player % PLAYER_COLORS.len()];
        if view.rows[player].mic_failed {
            color.lerp(PANEL, 0.6)
        } else {
            color
        }
    };
    let mut heads = Vec::with_capacity(race.curves.len());
    for (player, curve) in race.curves.iter().enumerate() {
        let color = ink_of(player);
        let mut last = at(0.0, curve[0]);
        for (step, value) in curve.iter().enumerate().take(whole + 1).skip(1) {
            let next = at(step as f32, *value);
            c.list
                .line(last[0], last[1], next[0], next[1], 2.5 * s, color);
            last = next;
        }
        if whole < RACE_STEPS {
            let part = reached - whole as f32;
            let value = curve[whole] + (curve[whole + 1] - curve[whole]) * part;
            let next = at(reached, value);
            c.list
                .line(last[0], last[1], next[0], next[1], 2.5 * s, color);
            last = next;
        }
        heads.push(last);
    }
    for (place, player) in &race.leads {
        let step = place * RACE_STEPS as f32;
        if step <= reached {
            ring(c.list, at(step, 0.0), 8.0 * s, ink_of(*player));
        }
    }
    for (player, head) in heads.iter().enumerate() {
        ring(c.list, *head, 6.0 * s, ink_of(player));
    }
    let facts = motion.facts(c.policy);
    if facts <= 0.0 {
        return;
    }
    let start = c.list.items.len();
    let counted = view.rows.iter().filter(|r| !r.mic_failed);
    let best = counted.map(|r| r.score).max().unwrap_or(0);
    let row = 18.0 * s;
    let ends: Vec<f32> = heads.iter().map(|head| head[1]).collect();
    let bounds = (
        rect.y + 4.0 * s + row / 2.0,
        rect.bottom() - 4.0 * s - row / 2.0,
    );
    for (player, y) in spread(&ends, row, bounds).into_iter().enumerate() {
        let x = plot.right() + 14.0 * s;
        let d = 9.0 * s;
        let color = PLAYER_COLORS[player % PLAYER_COLORS.len()];
        crate::shapes::player_mark(c.list, player, (x + d / 2.0, y), d, color);
        let mut right = rect.right() - 16.0 * s;
        let row = &view.rows[player];
        if !row.mic_failed && row.score < best {
            let gap = format!("−{}", score_label(best - row.score));
            let at = [right, y - 10.5 * s];
            let font = c.body(15.0);
            right -= c.line(&gap, at, font, TEXT_DIM, 60.0 * s, Align::Right) + 10.0 * s;
        }
        c.line(
            &row.name,
            [x + 16.0 * s, y - 10.5 * s],
            c.body(15.0),
            TEXT,
            right - x - 16.0 * s,
            Align::Left,
        );
    }
    c.present(start, 0.0, facts);
}

/// What the singers of a duet reached together. It is counted like the cards
/// above, because nobody can win or lose by it.
fn draw_average(c: &mut Canvas<'_>, motion: &ResultsMotion, average: &ScoreParts, rect: Rect) {
    let s = c.s;
    panel(c.list, rect, s, ACCENT);
    let (left, right) = (rect.x + 25.0 * s, rect.right() - 25.0 * s);
    let middle = rect.y + 39.0 * s;
    let icon = 26.0 * s;
    let place = Rect::new(left, middle - icon / 2.0, icon, icon);
    draw_icon(c.list, "users", place, ACCENT);
    // The points stand in the middle, so both sides have the same room.
    let (stars, score_w) = (26.0 * s, 170.0 * s);
    let x = left + icon + 12.0 * s;
    c.line(
        tr("Shared average"),
        [x, middle - 13.0 * s],
        c.body(20.0),
        TEXT,
        rect.centerx() - score_w / 2.0 - x,
        Align::Left,
    );
    let font = FontSpec {
        family: FontFamily::Body,
        weight: Weight::SemiBold,
        size: 50.0 * s,
    };
    c.line(
        &score_label(motion.score(average, c.policy)),
        [rect.centerx(), middle - 32.0 * s],
        font,
        ink(GOLD, 3.0),
        score_w,
        Align::Center,
    );
    // From the middle of the first star to that of the third one, and its half.
    let center = right - stars * (2.0 * 1.34 + 0.5);
    draw_stars(
        c,
        motion,
        average,
        [center, middle - stars / 2.0],
        stars,
        crate::MAX_PLAYERS,
    );
    let shares = motion.counted(c.policy);
    let points = [average.notes, average.golden, average.line_bonus];
    let counted = std::array::from_fn(|i| points[i] as f64 * shares[i]);
    let bar = Rect::new(left, rect.y + 74.0 * s, right - left, 8.0 * s);
    draw_bar(c, bar, counted);
}

/// Move labels apart so that they stay in order, at least `gap` from each
/// other and inside `bounds`.
fn spread(wanted: &[f32], gap: f32, (top, bottom): (f32, f32)) -> Vec<f32> {
    let mut order: Vec<usize> = (0..wanted.len()).collect();
    order.sort_by(|&a, &b| wanted[a].total_cmp(&wanted[b]));
    let mut y = wanted.to_vec();
    let mut free = top;
    for &i in &order {
        y[i] = y[i].max(free);
        free = y[i] + gap;
    }
    let mut limit = bottom;
    for &i in order.iter().rev() {
        y[i] = y[i].min(limit);
        limit = y[i] - gap;
    }
    y
}

fn trophy_center(card: Rect, s: f32) -> (f32, f32) {
    (card.right() - 31.0 * s, card.y + 29.0 * s)
}

/// Bursts at the edges and at whoever won, and a wave for a perfect score.
fn draw_celebration(
    c: &mut Canvas<'_>,
    view: &ResultsView<'_>,
    cards: &[Rect],
    winners: &[bool],
    records: &[bool],
    w: f32,
    h: f32,
) {
    let s = c.s;
    let policy = c.policy;
    if let Some(age) = view
        .motion
        .celebration_age_ms(policy)
        .filter(|_| view.rows.iter().any(|r| r.score > 0))
    {
        let age = age * 850.0 / 700.0;
        for (i, card) in cards.iter().enumerate() {
            let (x, y) = if winners[i] {
                trophy_center(*card, s)
            } else if records[i] {
                let caption = card_layout(cards.len()).caption;
                (card.centerx(), card.y + (caption + 8.0) * s)
            } else {
                continue;
            };
            star_burst(c.list, x, y, age, s * policy.amplitude(), GOLD, 12, i + 5);
        }
        for edge in 0..2 {
            let from = c.list.items.len();
            let x = if edge == 0 { w * 0.025 } else { w * 0.975 };
            let scale = s * policy.amplitude();
            star_burst(c.list, x, h * 0.5, age, scale, GOLD, 32, edge + 41);
            c.list.clip_since(
                from,
                Rect::new(if edge == 0 { 0. } else { w * 0.90 }, 0., w * 0.1, h),
            );
        }
    }
    let perfect = view.rows.iter().any(|r| r.score == 10_000);
    if let Some(t) = view.motion.wave(policy).filter(|_| perfect) {
        // One tall light, much higher than the screen: a column with soft sides.
        let band = w * 0.8;
        let x = -band + (w + band) * t;
        let gold = GOLD.with_alpha((0.5 * policy.amplitude()).min(0.6));
        c.list.soft_light(x, -h, band, 3.0 * h, gold);
    }
}

fn draw_buttons(c: &mut Canvas<'_>, view: &ResultsView<'_>, w: f32, h: f32) -> Vec<HitRegion> {
    let s = c.s;
    let font = c.body(19.0);
    let gap = 14.0 * s;
    let mut widths: Vec<f32> = view
        .steps
        .iter()
        .map(|step| {
            c.text
                .measure(tr(step.label(view.destination)), font, None)
                .0
                + 76.0 * s
        })
        .collect();
    // Canti stands in the lower right corner.
    let room = 860.0 * s - gap * widths.len().saturating_sub(1) as f32;
    let total: f32 = widths.iter().sum();
    for width in &mut widths {
        *width *= (room / total).min(1.0);
    }
    let total = widths.iter().sum::<f32>() + gap * widths.len().saturating_sub(1) as f32;
    let mut x = (w - total) / 2.0;
    let mut regions = Vec::new();
    for (step, width) in view.steps.iter().zip(widths) {
        let rect = Rect::new(x, h - 71.0 * s, width, 46.0 * s);
        x += width + gap;
        let radius = 13.0 * s;
        let action = Action::NextStep(*step);
        let selected = *step == view.focus;
        if selected {
            crate::motion::mark_focus(action, rect, radius);
        }
        let fill = crate::motion::fill(action, selected);
        let Rect { x, y, w, h } = rect;
        if fill < 1.0 {
            c.list.rrect(x, y, w, h, radius, SURFACE);
            c.list.rrect_stroke(x, y, w, h, radius, s, PANEL_BORDER);
        }
        if fill > 0.0 {
            c.list.glow_rrect(x, y, w, h, radius, ACCENT, 0.35 * fill);
            c.list.gradient(
                x,
                y,
                w,
                h,
                radius,
                ACCENT.with_alpha(fill),
                ACCENT.lerp(ACCENT_HOT, 0.18).with_alpha(fill),
                true,
            );
        }
        button_content(
            c.text,
            c.gpu,
            c.list,
            tr(step.label(view.destination)),
            rect,
            font,
            if fill > 0.75 { SCRIM } else { TEXT },
            Some(
                if matches!(view.destination, Some(label) if label != "Open Mic") {
                    "arrow_right"
                } else {
                    step.icon()
                },
            ),
        );
        regions.push(HitRegion::new(rect, action).rounded(radius));
    }
    regions
}

/// The hint that other microphone delays fit better; it can be applied once.
fn draw_delay(c: &mut Canvas<'_>, offer: &DelayOffer, w: f32, h: f32) -> Option<HitRegion> {
    let s = c.s;
    let hint = offer.text();
    let value = if offer.applied {
        hint
    } else {
        crate::pad::caption_with("F7", &hint, &[], "  ·  ")
    };
    let font = c.body(16.0);
    let max = 860.0 * s;
    let width = (c.text.measure(&value, font, None).0 + 60.0 * s).min(max);
    let rect = Rect::new((w - width) / 2.0, h - 110.0 * s, width, 30.0 * s);
    let radius = rect.h / 2.0;
    c.list
        .rrect(rect.x, rect.y, rect.w, rect.h, radius, SURFACE);
    let border = if offer.applied { good() } else { ACCENT };
    c.list
        .rrect_stroke(rect.x, rect.y, rect.w, rect.h, radius, s, border);
    let icon = if offer.applied { "check" } else { "mic" };
    button_content(c.text, c.gpu, c.list, &value, rect, font, TEXT, Some(icon));
    (!offer.applied).then(|| HitRegion::new(rect, Action::ApplyMicDelay).rounded(radius))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_better_delay_says_whose_microphone_it_means() {
        let mic = |singers: &str, old_ms, new_ms| BetterDelay {
            singers: singers.into(),
            old_ms,
            new_ms,
        };
        let text = |mics: Vec<BetterDelay>, applied| DelayOffer { mics, applied }.text();
        let hint = "Mic delay 200 → 320 ms fits the singing better";
        assert_eq!(text(vec![mic("", 200, 320)], false), hint);
        assert_eq!(text(vec![mic("", 200, 320)], true), "Mic delay: 320 ms");
        let ann = vec![mic("Ann", 200, 320)];
        assert_eq!(text(ann.clone(), false), format!("Ann: {hint}"));
        assert_eq!(text(ann, true), "Mic delay: Ann 320 ms");
        let both = vec![mic("Ann", 200, 320), mic("Ben, Cem", 150, 90)];
        let expected = "Mic delay: Ann 200 → 320 ms  ·  Ben, Cem 150 → 90 ms";
        assert_eq!(text(both, false), expected);
    }

    #[test]
    fn cards_and_the_panel_below_fit_one_to_six_singers_at_supported_resolutions() {
        for (w, h) in [
            (1280.0, 720.0),
            (1920.0, 1080.0),
            (2560.0, 1440.0),
            (3840.0, 2160.0),
            (1280.0, 960.0),
            (960.0, 600.0),
        ] {
            let s = viewport_scale(w, h);
            for n in 1..=crate::MAX_PLAYERS {
                for below in [false, n > 1] {
                    let (cards, below) = layout(n, below, w, h);
                    assert_eq!(cards.len(), n);
                    let mut lowest = 0.0_f32;
                    for (i, r) in cards.iter().chain(&below).enumerate() {
                        assert!(r.x >= 0.0 && r.right() <= w);
                        assert!(r.y >= CARDS_TOP * s - 0.01);
                        assert!(i == n || i == 0 || cards[i - 1].right() <= r.x);
                        lowest = lowest.max(r.bottom());
                    }
                    // The hint line starts 110 units above the lower edge.
                    assert!(lowest <= h - 110.0 * s, "{n} at {w}x{h}: {lowest}");
                    if let Some(below) = below {
                        assert!(below.y > cards[0].bottom());
                    }
                }
            }
        }
        for n in 1..=crate::MAX_PLAYERS {
            let at = card_layout(n);
            let rows = if n > 2 { 5.0 } else { 3.0 };
            assert!(at.rows + rows * at.row_height < at.map - 7.5);
            assert!(at.words + 24.0 < at.height);
        }
    }

    #[test]
    fn the_names_at_the_race_stay_on_its_panel_for_six() {
        for n in 2..=crate::MAX_PLAYERS {
            let below = layout(n, true, 1280.0, 720.0).1.unwrap();
            let (row, half) = (18.0, 9.0);
            let bounds = (below.y + 4.0 + half, below.bottom() - 4.0 - half);
            for ends in [below.y, below.centery(), below.bottom()] {
                let places = spread(&vec![ends; n], row, bounds);
                for (i, y) in places.iter().enumerate() {
                    assert!(*y >= bounds.0 - 0.01 && *y <= bounds.1 + 0.01, "{n}: {y}");
                    assert!(places[..i].iter().all(|o| (o - y).abs() >= row - 0.01));
                }
            }
        }
    }

    #[test]
    fn everything_outside_the_cards_is_readable_over_any_video() {
        use crate::inks::{contrast, luminance};
        let previous = active_palette();
        for theme in BUILTIN_THEME_NAMES {
            set_active_palette(palette_for(theme, "results"));
            for video in [Color::BLACK, Color::rgb8(128, 128, 128), Color::WHITE] {
                // Where the headline and the line below it end.
                let behind = |y: f32| {
                    let edge = EDGE_SCRIM * (1.0 - y / EDGE_HEIGHT);
                    video.lerp(SCRIM, VIDEO_SCRIM).lerp(SCRIM, edge)
                };
                let (bright, dim) = outside_inks(true);
                assert!(contrast(bright, behind(105.0)) >= 4.5, "{theme}: headline");
                let dim = behind(140.0).lerp(dim.with_alpha(1.0), dim.0[3]);
                assert!(contrast(dim, behind(140.0)) >= 3.0, "{theme}: notes");
            }
            assert_eq!(outside_inks(false), (TEXT, TEXT_DIM));
            assert!(contrast(ink(GOLD, 3.0), PANEL) >= 3.0, "{theme}: score");
            assert!(contrast(ink(DANGER, 4.5), PANEL) >= 4.5, "{theme}: warning");
            // Dark themes keep their gold.
            if luminance(PANEL) < 0.2 {
                assert_eq!(ink(GOLD, 3.0).0, GOLD.resolved().0);
            }
        }
        set_active_palette(previous);
    }

    #[test]
    fn steps_move_without_wrapping_and_a_medley_has_only_one() {
        use NextStep::*;
        let steps = NextStep::available(true);
        assert_eq!(NextStep::default(), Songs);
        assert_eq!(Songs.moved(-1, steps), Restart);
        assert_eq!(Restart.moved(-1, steps), Restart);
        assert_eq!(Songs.moved(1, steps), Players);
        assert_eq!(Players.moved(1, steps), Players);
        assert_eq!(Songs.moved(1, NextStep::available(false)), Songs);
        assert_eq!(Songs.label(None), "Choose another song");
        assert_eq!(Songs.label(Some("Open Mic")), "Open Mic");
        assert_eq!(Songs.label(Some("Game board")), "Game board");
    }

    #[test]
    fn a_record_stands_on_the_card_only_if_the_header_has_none() {
        use rsing_format::Part::{One, Two};
        let sung = |part| ResultRow {
            part,
            ..Default::default()
        };
        let shown = |parts: [Option<rsing_format::Part>; 2], records: &[Option<i64>]| {
            [0, 1].map(|player| own_record(&sung(parts[player]), records, player))
        };
        let duet = [Some(One), Some(Two)];
        let records = [Some(8000), Some(6000)];
        assert_eq!(shown(duet, &records), records);
        assert_eq!(shown(duet, &[None, Some(6000)]), [None, Some(6000)]);
        assert_eq!(shown(duet, &[Some(8000); 2]), [None; 2]);
        // Nobody has to beat silence, and an answer may still be missing.
        assert_eq!(shown(duet, &[Some(0), Some(6000)]), [None, Some(6000)]);
        assert_eq!(shown(duet, &[]), [None; 2]);
        // Different difficulties of a solo song have different records, too.
        assert_eq!(shown([None; 2], &records), [None; 2]);
    }

    /// What stands on every card, and at the end on the panel below them if there
    /// is one, once everything is counted.
    fn picture(
        (gpu, text): &mut (Gpu, TextRenderer),
        rows: &[ResultRow],
        records: [i64; 2],
    ) -> Vec<String> {
        let parts: Vec<_> = rows.iter().map(|row| row.counted_parts()).collect();
        let mut motion = ResultsMotion::open(&parts);
        motion.settle();
        let review = Review::new(rows);
        let view = ResultsView {
            rows,
            review: &review,
            song_label: "Song",
            records: &records.map(Some),
            motion: &motion,
            over_video: false,
            round: None,
            destination: None,
            steps: NextStep::available(true),
            focus: NextStep::default(),
            delay: None,
        };
        let (mut list, (w, h)) = (DrawList::new(), (1280.0, 720.0));
        draw(&view, gpu, text, &mut list, w, h, &mut Vec::new());
        let below = review.race.is_some() || review.average.is_some();
        let (cards, below) = layout(rows.len(), below, w, h);
        let on = |rect: Rect| {
            let inside = |item: &&Instance| {
                let [x, y, w, h] = item.pos_size;
                let (x, y) = (x + w / 2.0, y + h / 2.0);
                rect.x <= x && x <= rect.right() && rect.y <= y && y <= rect.bottom()
            };
            let items: Vec<_> = list.items.iter().filter(inside).collect();
            format!("{items:?}")
        };
        cards.into_iter().chain(below).map(on).collect()
    }

    fn singers(
        parts: [rsing_format::Part; 2],
        called: [&str; 2],
        scores: [i64; 2],
    ) -> Vec<ResultRow> {
        let singer = |player: usize| ResultRow {
            name: ["Ann", "Ben"][player].into(),
            score: scores[player],
            parts: Some(ScoreParts {
                notes: scores[player],
                ..Default::default()
            }),
            part: Some(parts[player]),
            part_name: called[player].into(),
            ..Default::default()
        };
        vec![singer(0), singer(1)]
    }

    #[test]
    fn every_card_of_a_duet_shows_the_own_part_and_the_own_record() {
        use rsing_format::Part::{One, Two};
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut tools = (gpu, TextRenderer::embedded_only());
        let scores = [6000, 4000];
        let changes = |before: &[String], after: &[String]| {
            [0, 1].map(|player| before[player] != after[player])
        };
        let own = [[true, false], [false, true]];
        // Also in a contest on one part, which has its trophy in this row.
        for parts in [[One, Two], [Two, Two]] {
            let plain = picture(&mut tools, &singers(parts, [""; 2], scores), [9000; 2]);
            for (called, changed) in [["Lead", ""], ["", "Echo"]].into_iter().zip(own) {
                let named = picture(&mut tools, &singers(parts, called, scores), [9000; 2]);
                assert_eq!(changes(&plain, &named), changed, "{parts:?}: {called:?}");
            }
        }
        let rows = singers([One, Two], ["Lead", "Echo"], scores);
        let before = picture(&mut tools, &rows, [8000, 7000]);
        for (records, changed) in [[8100, 7000], [8000, 7100]].into_iter().zip(own) {
            let after = picture(&mut tools, &rows, records);
            assert_eq!(changes(&before, &after), changed, "{records:?}");
        }
    }

    #[test]
    fn the_average_of_a_duet_stands_below_the_cards() {
        use rsing_format::Part::{One, Two};
        let Some(gpu) = rsing_render::create_gpu() else {
            eprintln!("no GPU adapter - skipping");
            return;
        };
        let mut tools = (gpu, TextRenderer::embedded_only());
        let mut below = |scores| {
            let rows = singers([One, Two], ["Lead", "Echo"], scores);
            let drawn = picture(&mut tools, &rows, [9000; 2]);
            drawn.into_iter().nth(2).expect("a panel below two cards")
        };
        let average = below([6000, 4000]);
        assert_eq!(average, below([5000, 5000]), "who sang better is not told");
        assert_ne!(average, below([6000, 5000]));
        assert_ne!(average, below([5000, 4000]));
    }

    #[test]
    fn names_at_the_curves_never_overlap() {
        let bounds = (10.0, 80.0);
        for wanted in [
            vec![12.0, 12.0, 12.0, 12.0],
            vec![78.0, 79.0, 80.0, 40.0],
            vec![10.0, 80.0],
            vec![30.0, 29.0, 31.0],
        ] {
            let placed = spread(&wanted, 18.0, bounds);
            let mut order: Vec<usize> = (0..wanted.len()).collect();
            order.sort_by(|&a, &b| wanted[a].total_cmp(&wanted[b]));
            for pair in order.windows(2) {
                assert!(placed[pair[1]] - placed[pair[0]] >= 17.99, "{placed:?}");
            }
            assert!(placed.iter().all(|y| (10.0..=80.0).contains(y)));
        }
    }
}
