//! Screen interaction logic (pure, input-driven): player setup, song carousel,
//! results summary; the song list itself is in `song_list`. The executable
//! wires these to keyboard events and rendering.

/// The most people who sing at once.
pub use rsing_platform::mic::MAX_PLAYERS;
// Every one of them has an own color.
const _: () = assert!(rsing_render::PLAYER_COLORS.len() == MAX_PLAYERS);

/// Player setup: selected identities or guests, with explicit focus on player
/// buttons, count, optional Challenge rounds, Start and Back.
pub struct PlayerSelectState {
    pub max_players: usize,
    pub num_players: usize,
    /// One name slot per possible player (never grows/shrinks).
    pub names: Vec<String>,
    /// Stable selected profiles; None means a guest.
    pub profile_ids: Vec<Option<String>>,
    /// What a guest without a name is called, counted from 0. It is the place,
    /// until teams are mixed.
    pub numbers: Vec<usize>,
    /// Index of the player whose profile is chosen.
    pub editing: usize,
    /// Keyboard focus: player slots, count, optional rounds, Start and Back.
    pub focus: usize,
    /// Enter temporarily gives Left/Right to the selected numeric control.
    pub adjusting: bool,
    /// True once the Start action confirmed all players.
    pub confirmed: bool,
}

impl PlayerSelectState {
    /// Fresh screen state. Saved names prefill the slots and set the initial
    /// player count, 1 to [`MAX_PLAYERS`].
    pub fn new(saved_names: &[String]) -> Self {
        let max_players = MAX_PLAYERS;
        let mut names = vec![String::new(); max_players];
        let num_players = saved_names.len().clamp(1, max_players);
        for (slot, name) in names.iter_mut().zip(saved_names) {
            *slot = name.clone();
        }
        PlayerSelectState {
            max_players,
            num_players,
            names,
            profile_ids: vec![None; 9],
            numbers: (0..max_players).collect(),
            editing: 0,
            focus: 0,
            adjusting: false,
            confirmed: false,
        }
    }

    pub fn start_focus(&self) -> usize {
        self.num_players + if self.max_players > MAX_PLAYERS { 4 } else { 1 }
    }

    pub fn navigate_setup(&mut self, delta: i32, wrap: bool) {
        self.adjusting = false;
        let count = self.layout().targets.len() as i32;
        let next = self.focus as i32 + delta;
        self.focus = if wrap {
            next.rem_euclid(count)
        } else {
            next.clamp(0, count - 1)
        } as usize;
        if self.focus < self.num_players {
            self.editing = self.focus;
        }
    }

    pub fn layout(&self) -> crate::navigation::SetupLayout {
        crate::navigation::SetupLayout::new(self.num_players, self.max_players > MAX_PLAYERS)
    }

    pub fn navigate_direction(&mut self, direction: crate::navigation::Direction) {
        self.adjusting = false;
        self.focus = crate::navigation::neighbor(&self.layout().targets, self.focus, direction);
        if self.focus < self.num_players {
            self.editing = self.focus;
        }
    }

    pub fn setup_hint(&self) -> std::borrow::Cow<'static, str> {
        crate::pad::hint(if self.adjusting {
            "Left/Right: change value · Enter / Esc: done"
        } else {
            "Arrows / Tab: choose · Enter: select or edit · Esc: back"
        })
    }

    pub fn selected_profile(&mut self) {
        self.adjusting = false;
        self.focus = if self.editing + 1 < self.num_players {
            self.editing + 1
        } else {
            self.start_focus()
        };
        if self.focus < self.num_players {
            self.editing = self.focus;
        }
        self.confirmed = false;
    }

    /// Enter: confirm all players at once (no per-player navigation role).
    pub fn confirm(&mut self) {
        self.confirmed = true;
    }

    /// Trimmed names for the first `num_players` slots; blanks become
    /// a localized `Player N` (1-based). Explicit names are never translated.
    pub fn result(&self) -> Vec<String> {
        (0..self.num_players)
            .map(|i| match self.names[i].trim() {
                "" => self.guest(i),
                name => name.to_string(),
            })
            .collect()
    }

    /// What this player is called without a name.
    pub fn guest(&self, slot: usize) -> String {
        let number = self.numbers.get(slot).copied().unwrap_or(slot);
        crate::i18n::numbered("Player {n}", number + 1)
    }

    /// Reset the entry state (confirmation + focus) while keeping the names
    /// and player count. Existing selections focus Start; unfinished rosters
    /// focus their first empty slot when the screen is entered.
    pub fn reset_entry(&mut self) {
        self.confirmed = false;
        self.editing = self.names[..self.num_players]
            .iter()
            .position(|name| name.trim().is_empty())
            .unwrap_or(0);
        self.focus = if self.names[..self.num_players]
            .iter()
            .all(|name| !name.trim().is_empty())
        {
            self.start_focus()
        } else {
            self.editing
        };
        self.adjusting = false;
    }
}

impl Default for PlayerSelectState {
    fn default() -> Self {
        Self::new(&[])
    }
}

/// Carousel easing time constants (ms): quick single steps while browsing,
/// a longer spin for the random rotation.
pub const CAROUSEL_MOVE_TAU_MS: f64 = 110.0;
/// Cards the carousel may be behind the selection.
const CAROUSEL_MAX_LAG: f64 = 8.0;
pub const CAROUSEL_RANDOM_TAU_MS: f64 = 350.0;

/// Largest contiguous category range that fits while keeping `selected`
/// visible. Hidden categories reserve one indicator at the corresponding edge.
/// Ties prefer a window that centers the selection.
pub fn category_window(
    widths: &[f32],
    selected: usize,
    available_width: f32,
    gap: f32,
    indicator_width: f32,
) -> std::ops::Range<usize> {
    if widths.is_empty() {
        return 0..0;
    }
    let selected = selected.min(widths.len() - 1);
    let mut best: Option<(std::ops::Range<usize>, usize, (usize, usize))> = None;
    for start in 0..=selected {
        let mut content_width = 0.0;
        for end in start + 1..=widths.len() {
            content_width += widths[end - 1];
            if end - start > 1 {
                content_width += gap;
            }
            if content_width > available_width {
                break;
            }
            if end <= selected {
                continue;
            }
            let left_indicator = if start > 0 {
                indicator_width + gap
            } else {
                0.0
            };
            let right_indicator = if end < widths.len() {
                indicator_width + gap
            } else {
                0.0
            };
            if content_width + left_indicator + right_indicator > available_width {
                continue;
            }
            let count = end - start;
            let left_count = selected - start;
            let right_count = end - selected - 1;
            // Rather show one end of the row than hide tabs on both sides.
            let cut = usize::from(start > 0) + usize::from(end < widths.len());
            let badness = (cut, left_count.abs_diff(right_count));
            if best.as_ref().is_none_or(|(_, best_count, best_badness)| {
                count > *best_count || (count == *best_count && badness < *best_badness)
            }) {
                best = Some((start..end, count, badness));
            }
        }
    }
    best.map_or(selected..selected + 1, |(window, _, _)| window)
}

/// The same for `count` categories of which only those around `selected` are
/// measured, because a library can have hundreds of them. Returns the range and
/// the widths in it.
pub fn measured_category_window(
    count: usize,
    selected: usize,
    available_width: f32,
    gap: f32,
    indicator_width: f32,
    mut width: impl FnMut(usize) -> f32,
) -> (std::ops::Range<usize>, Vec<f32>) {
    if count == 0 {
        return (0..0, Vec::new());
    }
    let selected = selected.min(count - 1);
    // More than the row holds on one side alone can never be shown.
    let mut side = |indices: &mut dyn Iterator<Item = usize>| {
        let (mut widths, mut used) = (Vec::new(), 0.0);
        for index in indices {
            if used > available_width {
                break;
            }
            widths.push(width(index));
            used += widths[widths.len() - 1] + gap;
        }
        widths
    };
    let mut widths = side(&mut (0..selected).rev());
    let first = selected - widths.len();
    widths.reverse();
    widths.extend(side(&mut (selected..selected + 1)));
    widths.extend(side(&mut (selected + 1..count)));
    let window = category_window(
        &widths,
        selected - first,
        available_width,
        gap,
        indicator_width,
    );
    let shown = widths[window.clone()].to_vec();
    (window.start + first..window.end + first, shown)
}

/// Cover-card geometry for the current viewport: big card size, horizontal
/// step, half-width of the visible slot range and the slot count drawn each
/// side.
pub fn carousel_metrics(w: f32, h: f32) -> (f32, f32, f32, i32) {
    let big = h * 0.36;
    let step = big * 0.86;
    let half = (w / 2.0) / step + 1.0;
    let slots = (half as i32) + 2;
    (big, step, half, slots)
}

/// True if there are enough songs to render an endless ring.
/// With few songs the ring would repeat covers, so the carousel renders
/// non-wrapping instead (each song drawn exactly once).
pub fn carousel_wraps(n: usize, w: f32, h: f32) -> bool {
    if n == 0 {
        return false;
    }
    let (_, _, _, slots) = carousel_metrics(w, h);
    n as i32 > 2 * slots + 1
}

/// One drawable carousel card: distance from the center (in card steps),
/// the song index it maps to and whether it is the selected card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CarouselItem {
    pub d: f64,
    pub index: usize,
    pub is_cursor: bool,
}

/// Visible carousel slots for an offset/cursor. The renderer draws them
/// farthest-to-nearest, with the selected card always on top while the
/// carousel is easing.
#[allow(clippy::too_many_arguments)]
pub fn carousel_items(
    scroll: f64,
    cursor: usize,
    n: usize,
    wraps: bool,
    w: f32,
    h: f32,
) -> Vec<CarouselItem> {
    let mut items = Vec::new();
    if n == 0 {
        return items;
    }
    let (_, _, half, slots) = carousel_metrics(w, h);
    if wraps {
        let center = scroll.round();
        let frac = scroll - center;
        let dc = ((cursor as f64 - scroll + n as f64 / 2.0).rem_euclid(n as f64)) - n as f64 / 2.0;
        for k in -slots..=slots {
            let idx = (center as i64 + k as i64).rem_euclid(n as i64) as usize;
            let d = k as f64 - frac;
            if d.abs() > half as f64 + 0.5 {
                continue;
            }
            let is_cursor = idx == cursor && (d - dc).abs() < 1e-6;
            items.push(CarouselItem {
                d,
                index: idx,
                is_cursor,
            });
        }
    } else {
        // Few songs: draw each exactly once (no ring, no repeats).
        for i in 0..n {
            let d = i as f64 - scroll;
            if d.abs() > half as f64 + 0.5 {
                continue;
            }
            items.push(CarouselItem {
                d,
                index: i,
                is_cursor: i == cursor,
            });
        }
    }
    items.sort_by(|a, b| {
        a.is_cursor
            .cmp(&b.is_cursor)
            .then_with(|| b.d.abs().total_cmp(&a.d.abs()))
    });
    items
}

/// Exponential carousel scroll state: the scroll eases toward the cursor,
/// taking the shortest path around the ring when wrapping.
#[derive(Clone, Copy, Debug)]
pub struct CarouselState {
    pub scroll: f64,
    pub tau_ms: f64,
    last_t: Option<f64>,
}

impl Default for CarouselState {
    fn default() -> Self {
        CarouselState {
            scroll: 0.0,
            tau_ms: CAROUSEL_MOVE_TAU_MS,
            last_t: None,
        }
    }
}

impl CarouselState {
    /// Eases the scroll toward `cursor` at wall time `now_ms`.
    pub fn tick(&mut self, now_ms: f64, cursor: usize, n: usize, wraps: bool) {
        let Some(last) = self.last_t else {
            self.last_t = Some(now_ms);
            self.scroll = cursor as f64;
            return;
        };
        let dt = (now_ms - last).max(0.0);
        self.last_t = Some(now_ms);
        let alpha = 1.0 - (-(dt / self.tau_ms)).exp();
        let target = self.nearest_target(cursor, n, wraps);
        // A jump across half the library passes only the last few songs.
        let behind = (target - self.scroll).clamp(-CAROUSEL_MAX_LAG, CAROUSEL_MAX_LAG);
        self.scroll = target - behind * (1.0 - alpha);
    }

    /// The `cursor` value nearest `scroll` (ring-aware, else raw).
    fn nearest_target(&self, cursor: usize, n: usize, wraps: bool) -> f64 {
        if !wraps || n == 0 {
            return cursor as f64;
        }
        let m = ((self.scroll - cursor as f64) / n as f64).round();
        cursor as f64 + m * n as f64
    }

    /// Forget the timing (filter/category change restarts the snap).
    pub fn reset(&mut self) {
        self.scroll = 0.0;
        self.last_t = None;
    }
}

/// Results-screen summary row for one player.
#[derive(Clone, Debug, Default)]
pub struct ResultRow {
    pub name: String,
    /// The microphone failed, so this result does not count.
    pub mic_failed: bool,
    /// The microphone was muted when the round ended; the result counts.
    pub mic_muted: bool,
    pub score: i64,
    pub hit_count: usize,
    pub scored_count: usize,
    pub percent: f64,
    pub longest_streak: usize,
    /// Where the points come from, if known.
    pub parts: Option<rsing_scoring::ScoreParts>,
    /// The singer's own level, if known.
    pub difficulty: Option<rsing_scoring::Difficulty>,
    /// The part of a duet that was sung; `None` in a solo song.
    pub part: Option<rsing_format::Part>,
    /// What the screen calls this part.
    pub part_name: String,
    /// The score is the average of everybody who sang.
    pub together: bool,
    /// Name the title that belongs to the score.
    pub old_title: bool,
    /// The course of the round, line by line.
    pub performance: crate::performance::Performance,
}

impl ResultRow {
    /// `song` is the voice that was sung, the very one that `result` came from.
    pub fn new(
        name: String,
        song: &rsing_format::Song,
        result: &rsing_scoring::PlayerResult<'_>,
    ) -> Self {
        Self {
            name,
            mic_failed: false,
            mic_muted: false,
            score: result.score,
            hit_count: result.hit_count,
            scored_count: result.scored_count,
            percent: result.percent_notes_hit(),
            longest_streak: result.longest_streak,
            parts: Some(result.parts()),
            difficulty: None,
            part: None,
            part_name: String::new(),
            together: false,
            old_title: false,
            performance: crate::performance::Performance::new(song, result),
        }
    }
}

impl ResultRow {
    /// Why this singer has no points, if the microphone is to blame. Somebody
    /// with points was heard, and may mute the microphone after the last note.
    pub fn mic_notice(&self) -> Option<&'static str> {
        use crate::mic_test::mic_notice;
        use rsing_platform::mic::MicState;
        if self.mic_failed {
            mic_notice(MicState::Failed)
        } else if self.mic_muted && self.score == 0 {
            mic_notice(MicState::Muted)
        } else {
            None
        }
    }

    /// The parts to count. Without a known origin all points are plain ones.
    pub fn counted_parts(&self) -> rsing_scoring::ScoreParts {
        self.parts.unwrap_or(rsing_scoring::ScoreParts {
            notes: self.score,
            ..Default::default()
        })
    }
}

/// Points for one to five stars.
pub const STAR_POINTS: [i64; 5] = [1, 2500, 5000, 7000, 9000];

/// Star rating of a score. More points never mean fewer stars.
pub fn star_count(score: i64) -> usize {
    STAR_POINTS.iter().filter(|&&star| score >= star).count()
}

/// Headline and optional explanation for a round. Several singers share one headline:
/// it addresses all of them and follows the best one, so it never talks a good
/// result down. A failed or muted microphone gets its own explanation.
pub fn verdict(results: &[ResultRow]) -> (&'static str, &'static str) {
    if results.iter().any(|row| row.together) {
        return (
            "Sing together",
            "Share the average score for this song. No records.",
        );
    }
    let counted = results.iter().filter(|r| !r.mic_failed);
    let stars = counted.map(|r| star_count(r.score)).max().unwrap_or(0);
    let heard = results.iter().all(|r| r.mic_notice().is_none());
    let silent = stars == 0 && !results.is_empty() && heard;
    if silent {
        let headline = if results.len() > 1 {
            "No points this round"
        } else {
            "No points this time"
        };
        return (headline, "Check the microphone and try again.");
    }
    if results.len() > 1 {
        match stars {
            4.. => ("You rocked the stage!", ""),
            2.. => ("Nicely sung, everyone!", ""),
            1 => ("Try singing it again!", ""),
            _ => ("Check your microphones", ""),
        }
    } else {
        match stars {
            4.. => ("You rocked it!", ""),
            2.. => ("Nicely sung!", ""),
            1 => ("Give it another try!", ""),
            _ => ("Check your microphone", ""),
        }
    }
}

/// The rows that beat the best score this song had before. `records` holds
/// that score for the part and the difficulty of every row: only the best
/// singer of one part and difficulty can set its record. Without an earlier
/// score there is nothing to beat.
pub fn new_records(results: &[ResultRow], records: &[Option<i64>]) -> Vec<bool> {
    let record = |row: usize| records.get(row).copied().flatten();
    let row_beats = |row: usize| {
        let own = &results[row];
        let same = |r: &&ResultRow| (r.part, r.difficulty) == (own.part, own.difficulty);
        let mut rivals = results.iter().filter(same).filter(|r| !r.mic_failed);
        own.score >= rsing_library::stats::MIN_SONG_SCORE
            && record(row).is_some_and(|record| record > 0 && own.score > record)
            && !own.mic_failed
            && rivals.all(|r| r.score <= own.score)
    };
    (0..results.len()).map(row_beats).collect()
}

/// The record that the whole round competed with, if there is only one.
pub fn shared_record(records: &[Option<i64>]) -> Option<i64> {
    let (first, others) = records.split_first()?;
    first.filter(|_| others.iter().all(|record| record == first))
}

/// Whether these results can be compared. The parts of a duet are different
/// tasks, so nobody wins as soon as both were sung. Whoever sings together has
/// the same score as the others.
pub fn is_contest(results: &[ResultRow]) -> bool {
    results.len() > 1
        && !results.iter().any(|row| row.together)
        && results.windows(2).all(|pair| pair[0].part == pair[1].part)
}

/// Who won: the best counted score of at least two singers. A tie is shared; a
/// solo result, a failed microphone, an all-zero round or a duet of two parts
/// has no winner.
pub fn result_winners(results: &[ResultRow]) -> Vec<bool> {
    let counted = || results.iter().filter(|r| !r.mic_failed);
    let best = counted().map(|r| r.score).max().unwrap_or(0);
    let contest = is_contest(results) && counted().count() > 1 && best > 0;
    results
        .iter()
        .map(|r| contest && !r.mic_failed && r.score == best)
        .collect()
}

/// What the singers of a duet reached together, instead of a winner: the average
/// of all counted results, once two parts were sung. It is only shown, never
/// stored. Its parts add up to it, so it is counted like the result of a singer.
pub fn duet_average(results: &[ResultRow]) -> Option<rsing_scoring::ScoreParts> {
    let counted: Vec<_> = results.iter().filter(|r| !r.mic_failed).collect();
    let total: i64 = counted.iter().map(|r| r.score).sum();
    if is_contest(results) || counted.len() < 2 || total == 0 {
        return None;
    }
    let singers = counted.len() as f64;
    let average = |points: fn(&rsing_scoring::ScoreParts) -> i64| {
        let sum: i64 = counted.iter().map(|r| points(&r.counted_parts())).sum();
        sum as f64 / singers
    };
    let points = [
        average(|p| p.notes),
        average(|p| p.golden),
        average(|p| p.line_bonus),
    ];
    let score = (total as f64 / singers).round() as i64;
    Some(rsing_scoring::ScoreParts::split(score, points))
}

/// Ease-out cubic, 0..1 -> 0..1.
pub fn ease_out_cubic(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(scores: &[i64]) -> Vec<ResultRow> {
        let row = |&score: &i64| ResultRow {
            score,
            ..Default::default()
        };
        scores.iter().map(row).collect()
    }

    #[test]
    fn the_headline_follows_the_best_counted_singer_and_addresses_all() {
        let headline = |scores: &[i64]| verdict(&rows(scores)).0;
        assert_eq!(headline(&[0]), "No points this time");
        assert_eq!(headline(&[1]), "Give it another try!");
        assert_eq!(headline(&[2500]), "Nicely sung!");
        assert_eq!(headline(&[7000]), "You rocked it!");
        assert_eq!(headline(&[0, 0]), "No points this round");
        assert_eq!(headline(&[0, 900]), "Try singing it again!");
        assert_eq!(headline(&[6999, 0, 10]), "Nicely sung, everyone!");
        assert_eq!(headline(&[0, 0, 9500]), "You rocked the stage!");
        // A score already speaks for itself.
        assert_eq!(
            verdict(&rows(&[0])).1,
            "Check the microphone and try again."
        );
        assert_eq!(verdict(&rows(&[1])).1, "");
        assert_eq!(verdict(&rows(&[0, 5000])).1, "");
        // A failed microphone says nothing about the singing.
        let mut failed = rows(&[9000, 0]);
        failed[0].mic_failed = true;
        assert_eq!(verdict(&failed).0, "Check your microphones");
        assert_eq!(verdict(&[]).0, "Check your microphone");
    }

    #[test]
    fn a_singer_without_a_point_learns_that_the_microphone_was_muted() {
        let mut rows = rows(&[0, 0]);
        rows[0].mic_muted = true;
        assert_eq!(rows[0].mic_notice(), Some("Microphone is muted"));
        assert_eq!(rows[1].mic_notice(), None);
        // Muted microphones have their own notice.
        assert_eq!(verdict(&rows[..1]).0, "Check your microphone");
        assert_eq!(verdict(&rows).0, "Check your microphones");
        assert_eq!(verdict(&rows[1..]).0, "No points this time");
        // The result still counts, unlike that of a failed microphone.
        rows[1].score = 10;
        assert_eq!(result_winners(&rows), [false, true]);
        rows[0].score = 20;
        assert_eq!(result_winners(&rows), [true, false]);
        assert_eq!(rows[0].mic_notice(), None, "somebody was heard");
        rows[0].mic_failed = true;
        assert_eq!(rows[0].mic_notice(), Some("Microphone not working"));
    }

    #[test]
    fn a_low_score_can_win_the_round_without_beating_a_legacy_record() {
        let low = rows(&[98, 99]);
        assert_eq!(result_winners(&low), [false, true]);
        assert_eq!(new_records(&low, &[Some(50); 2]), [false, false]);
        assert_eq!(
            new_records(&rows(&[99, 100]), &[Some(50); 2]),
            [false, true]
        );
    }

    #[test]
    fn only_a_counted_better_score_is_a_record() {
        let mut rows = rows(&[6000, 8000, 8000]);
        let shared = |record| new_records(&rows, &[record; 3]);
        assert_eq!(shared(Some(7999)), [false, true, true]);
        assert_eq!(shared(Some(8000)), [false; 3]);
        assert_eq!(shared(None), [false; 3]);
        assert_eq!(new_records(&rows, &[]), [false; 3]);
        // Everybody beats the record of the own difficulty.
        rows[0].difficulty = Some(rsing_scoring::Difficulty::Hard);
        let own = [Some(5000), Some(8000), Some(8000)];
        assert_eq!(new_records(&rows, &own), [true, false, false]);
        assert_eq!(new_records(&rows, &[Some(5000); 3]), [true; 3]);
        assert_eq!(shared_record(&own), None);
        assert_eq!(shared_record(&[Some(7), Some(7)]), Some(7));
        assert_eq!(shared_record(&[]), None);
        rows[1].mic_failed = true;
        assert_eq!(new_records(&rows, &[Some(7999); 3]), [false, false, true]);
    }

    #[test]
    fn the_parts_of_a_duet_have_own_records_and_no_winner() {
        use rsing_format::Part::{One, Two};
        let mut rows = rows(&[6000, 8000, 7000]);
        for (row, part) in rows.iter_mut().zip([One, Two, One]) {
            row.part = Some(part);
        }
        // The better score of the other part takes nobody's record away.
        let records = [Some(5000), Some(9000), Some(5000)];
        assert_eq!(new_records(&rows, &records), [false, false, true]);
        assert_eq!(new_records(&rows, &[Some(5000); 3]), [false, true, true]);
        assert!(!is_contest(&rows));
        assert_eq!(result_winners(&rows), [false; 3]);
        // A failed microphone does not turn the rest into a contest.
        rows[1].mic_failed = true;
        assert_eq!(result_winners(&rows), [false; 3]);
        rows[1].part = Some(One);
        assert!(is_contest(&rows));
        // Whoever sings together shares the points and does not compete.
        let mut together = rows.clone();
        together.iter_mut().for_each(|row| row.together = true);
        assert_eq!(
            verdict(&together),
            (
                "Sing together",
                "Share the average score for this song. No records."
            )
        );
        assert!(!is_contest(&together));
        assert!(duet_average(&together).is_some());
        assert!(!result_winners(&together).contains(&true));
        assert_eq!(result_winners(&rows), [false, false, true]);
        assert!(!is_contest(&rows[..1]));
    }

    #[test]
    fn two_parts_share_an_average_that_adds_up() {
        use rsing_format::Part::{One, Two};
        let row = |notes, golden, line_bonus, part| {
            let parts = rsing_scoring::ScoreParts {
                notes,
                golden,
                line_bonus,
            };
            ResultRow {
                score: notes + golden + line_bonus,
                part: Some(part),
                parts: Some(parts),
                ..Default::default()
            }
        };
        let sum = |parts: rsing_scoring::ScoreParts| parts.notes + parts.golden + parts.line_bonus;
        let mut rows = vec![
            row(5001, 1500, 499, One),
            row(3000, 0, 1001, Two),
            row(1000, 0, 0, One),
        ];
        let average = duet_average(&rows).unwrap();
        assert_eq!(sum(average), 4000);
        let expected = [
            (average.notes, 3000),
            (average.golden, 500),
            (average.line_bonus, 500),
        ];
        assert!(
            expected.iter().all(|(a, b)| (a - b).abs() <= 1),
            "{average:?}"
        );
        assert_eq!(sum(duet_average(&rows[..2]).unwrap()), 5501, "5500.5");
        // A result that does not count changes nothing for the others.
        rows[2].mic_failed = true;
        assert_eq!(duet_average(&rows), duet_average(&rows[..2]));
        // One result alone is no common one, and neither is silence.
        rows[0].mic_failed = true;
        assert_eq!(duet_average(&rows), None);
        let silent = [row(0, 0, 0, One), row(0, 0, 0, Two)];
        assert_eq!(duet_average(&silent), None);
        // Whoever sings the same notes competes, as in a solo song.
        let contest = [row(10, 0, 0, Two), row(9, 0, 0, Two)];
        assert_eq!(duet_average(&contest), None);
        assert_eq!(duet_average(&self::rows(&[7000, 5000])), None);
        assert_eq!(duet_average(&[]), None);
    }

    #[test]
    fn only_the_best_counted_score_of_a_contest_wins() {
        let winners = |scores: &[i64], failed: &[usize]| {
            let mut rows = rows(scores);
            for &i in failed {
                rows[i].mic_failed = true;
            }
            result_winners(&rows)
        };
        assert_eq!(
            winners(&[7000, 10_000, 4500, 8450], &[]),
            [false, true, false, false]
        );
        assert_eq!(winners(&[8000, 8000, 10], &[]), [true, true, false]);
        assert_eq!(winners(&[9000, 5000, 4000], &[0]), [false, true, false]);
        assert_eq!(winners(&[9000, 5000], &[1]), [false, false]);
        assert_eq!(winners(&[9000], &[]), [false]);
        assert_eq!(winners(&[0, 0], &[]), [false, false]);
        assert!(winners(&[], &[]).is_empty());
    }

    #[test]
    fn player_select_defaults_to_one_player() {
        let ps = PlayerSelectState::new(&[]);
        assert_eq!(ps.num_players, 1);
        assert_eq!(ps.editing, 0);
        assert!(!ps.confirmed);
    }

    #[test]
    fn saved_names_prefill_count_and_slots() {
        let saved = vec!["Ann".to_string(), "Bob".to_string(), "Cy".to_string()];
        let ps = PlayerSelectState::new(&saved);
        assert_eq!(ps.num_players, 3);
        assert_eq!(ps.names[0], "Ann");
        assert_eq!(ps.names[2], "Cy");
        assert_eq!(ps.names[3], "");
    }

    #[test]
    fn names_are_trimmed_and_empty_ones_are_numbered() {
        let ps = PlayerSelectState::new(&[" Ann ".into(), "  ".into()]);
        assert_eq!(ps.result(), ["Ann", "Player 2"]);
    }

    #[test]
    fn entry_focus_prefers_start_only_for_ready_rosters() {
        for count in 1..=MAX_PLAYERS {
            let mut ps = PlayerSelectState::new(
                &(0..count)
                    .map(|i| format!("Singer {i}"))
                    .collect::<Vec<_>>(),
            );
            ps.adjusting = true;
            ps.reset_entry();
            assert_eq!(ps.focus, ps.start_focus());
            assert!(!ps.adjusting);
            ps.names[count - 1] = "  ".into();
            ps.reset_entry();
            assert_eq!(ps.focus, count - 1);
            assert_eq!(ps.editing, count - 1);
        }
        let mut ps = PlayerSelectState::default();
        ps.reset_entry();
        assert_eq!(ps.focus, 0);
    }
    #[test]
    fn reset_entry_keeps_names_and_count() {
        let mut ps = PlayerSelectState::new(&["Ann".into()]);
        ps.confirm();
        assert!(ps.confirmed);
        ps.reset_entry();
        assert!(!ps.confirmed);
        assert_eq!(ps.editing, 0);
        assert_eq!(ps.num_players, 1);
        assert_eq!(ps.names[0], "Ann");
    }

    // --- song select -------------------------------------------------------

    #[test]
    fn category_window_fits_and_keeps_selection_visible() {
        let widths = [80.0; 10];
        assert_eq!(category_window(&widths, 0, 1_000.0, 10.0, 30.0), 0..10);

        let first = category_window(&widths, 0, 420.0, 10.0, 30.0);
        assert_eq!(first.start, 0);
        assert!(first.contains(&0));
        assert!(first.end < widths.len());

        let middle = category_window(&widths, 5, 420.0, 10.0, 30.0);
        assert!(middle.start > 0 && middle.end < widths.len());
        assert!(middle.contains(&5));

        let last = category_window(&widths, 9, 420.0, 10.0, 30.0);
        assert!(last.start > 0);
        assert_eq!(last.end, widths.len());
        assert!(last.contains(&9));
    }

    #[test]
    fn categories_out_of_reach_are_not_measured() {
        let widths: Vec<f32> = (0..600).map(|i| 40.0 + (i * 37 % 90) as f32).collect();
        for count in [1, 2, 7, 600] {
            for selected in [0, 1, 3, 300, 598, 599] {
                for available in [30.0, 200.0, 900.0] {
                    let mut measured = 0;
                    let (window, shown) =
                        measured_category_window(count, selected, available, 10.0, 30.0, |i| {
                            measured += 1;
                            widths[i]
                        });
                    let all = category_window(&widths[..count], selected, available, 10.0, 30.0);
                    assert_eq!(window, all, "{count} {selected} {available}");
                    assert_eq!(shown, widths[all]);
                    assert!(measured < 50, "{measured}");
                }
            }
        }
        let nothing = measured_category_window(0, 0, 100.0, 10.0, 30.0, |_| 1.0);
        assert_eq!(nothing, (0..0, Vec::new()));
    }

    #[test]
    fn category_window_handles_empty_invalid_and_oversized_inputs() {
        assert_eq!(category_window(&[], 3, 100.0, 10.0, 20.0), 0..0);
        assert_eq!(category_window(&[500.0, 50.0], 99, 100.0, 10.0, 20.0), 1..2);
        assert_eq!(category_window(&[500.0, 50.0], 0, 100.0, 10.0, 20.0), 0..1);
    }

    // --- carousel ----------------------------------------------------------

    #[test]
    fn a_far_jump_scrolls_only_past_the_last_songs() {
        let mut carousel = CarouselState::default();
        carousel.tick(0.0, 0, 5000, true);
        carousel.tick(1.0, 2000, 5000, true);
        assert!((1992.0..2000.0).contains(&carousel.scroll));
        // A single step is eased over its whole distance.
        let mut carousel = CarouselState::default();
        carousel.tick(0.0, 0, 5000, true);
        carousel.tick(carousel.tau_ms, 1, 5000, true);
        assert!((carousel.scroll - (1.0 - (-1.0_f64).exp())).abs() < 1e-9);
    }

    #[test]
    fn carousel_metrics_and_wrap_threshold() {
        let (big, step, half, slots) = carousel_metrics(1280.0, 720.0);
        assert!((big - 259.2).abs() < 1e-3);
        assert!((step - 222.912).abs() < 1e-3);
        assert!((half - (640.0 / step + 1.0)).abs() < 1e-3);
        assert_eq!(slots, half as i32 + 2);
        // Wraps only when n exceeds 2*slots + 1.
        let n_wrap = (2 * slots + 2) as usize;
        let n_no = (2 * slots + 1) as usize;
        assert!(carousel_wraps(n_wrap, 1280.0, 720.0));
        assert!(!carousel_wraps(n_no, 1280.0, 720.0));
        assert!(!carousel_wraps(0, 1280.0, 720.0));
    }

    #[test]
    fn small_carousel_draws_each_song_once_no_ring() {
        // 3 songs: every card appears exactly once, ordered far-to-near.
        let items = carousel_items(0.0, 0, 3, false, 1280.0, 720.0);
        let mut indices: Vec<usize> = items.iter().map(|i| i.index).collect();
        indices.sort();
        assert_eq!(indices, [0, 1, 2]);
        assert!(items.last().unwrap().is_cursor, "nearest is the cursor");
    }

    #[test]
    fn selected_card_stays_on_top_while_carousel_eases() {
        // The previous card is geometrically closer to the center while the
        // scroll position catches up, but the selected card must still be the
        // final (front-most) draw item so its cover cannot be clipped.
        let items = carousel_items(0.2, 1, 3, false, 1280.0, 720.0);
        let selected = items.last().expect("carousel has visible cards");
        assert_eq!(selected.index, 1);
        assert!(selected.is_cursor);
        assert!(
            items
                .iter()
                .any(|item| !item.is_cursor && item.d.abs() < selected.d.abs()),
            "test must include a non-selected card closer to the center"
        );
    }

    #[test]
    fn ring_carousel_maps_every_slot_via_modulo() {
        // 200 songs: slots on both sides map to (center + k) % n.
        let n = 200usize;
        let items = carousel_items(5.0, 5, n, true, 1280.0, 720.0);
        // The cursor card (d == dc == 0) must be present exactly once.
        let cursor_cards = items.iter().filter(|i| i.is_cursor).count();
        assert_eq!(cursor_cards, 1);
        let near = items.last().unwrap();
        assert!((near.d.abs() - (5.0 - 5.0)) < 0.5 + 1e-6);
        // Ring: an offset past the end maps back to a low index.
        let items = carousel_items(n as f64 + 1.0, 1, n, true, 1280.0, 720.0);
        assert!(items.iter().any(|i| i.index == 1 && i.is_cursor));
    }

    #[test]
    fn carousel_eases_toward_cursor() {
        let mut c = CarouselState::default();
        c.tick(0.0, 2, 100, true);
        assert_eq!(c.scroll, 2.0);
        // Approach without reaching: monotonic toward the target.
        c.tau_ms = CAROUSEL_MOVE_TAU_MS;
        let mut prev = c.scroll;
        for i in 1..30 {
            c.tick(i as f64 * 16.0, 5, 100, true);
            assert!(c.scroll >= prev, "scroll must approach the cursor");
            assert!(c.scroll <= 5.0);
            prev = c.scroll;
        }
        assert!((c.scroll - 5.0).abs() < 0.1, "settles near the cursor");
    }

    #[test]
    fn carousel_ring_takes_shortest_path() {
        let mut c = CarouselState::default();
        c.tick(0.0, 0, 10, true);
        // Jump the cursor to 9: the ring target nearest scroll=0 is -1 (i.e.
        // cursor - n), so the scroll moves DOWN below 0, not up to 9.
        c.tick(16.0, 9, 10, true);
        assert!(
            c.scroll < 0.5,
            "shortest ring path goes down, got {}",
            c.scroll
        );
    }

    #[test]
    fn carousel_reset_restarts_snap() {
        let mut c = CarouselState::default();
        c.tick(0.0, 3, 50, true);
        c.tick(16.0, 3, 50, true);
        c.reset();
        assert_eq!(c.scroll, 0.0);
        // After reset the next tick snaps to the cursor directly.
        c.tick(1000.0, 7, 50, true);
        assert_eq!(c.scroll, 7.0);
    }

    // --- results -----------------------------------------------------------

    #[test]
    fn star_thresholds_follow_the_points() {
        assert_eq!(star_count(0), 0);
        assert_eq!(star_count(1), 1);
        assert_eq!(star_count(2499), 1);
        assert_eq!(star_count(2500), 2);
        assert_eq!(star_count(5000), 3);
        assert_eq!(star_count(7000), 4);
        assert_eq!(star_count(8999), 4);
        assert_eq!(star_count(9000), 5);
        assert_eq!(star_count(10_000), 5);
    }
}
