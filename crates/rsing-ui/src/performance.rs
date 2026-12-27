//! What a round looked like, line by line. Built once when a song ends, from
//! the results themselves, and kept only while they are shown.

use crate::feedback::LineGrade;
use rsing_format::Song;
use rsing_render::{Color, GOLD, INFO, SUCCESS, TEXT_MUTED};
use rsing_scoring::{line_bonus_factor, PlayerResult};

/// Longer songs and medleys merge neighboring lines, or the blocks would get
/// too thin to tell apart from across the room.
pub const MAX_BLOCKS: usize = 80;
/// Pieces of the drawn race.
pub const RACE_STEPS: usize = 120;
/// Being ahead by less is no lead: equal singers would swap it on every line.
const LEAD_MARGIN: f64 = 30.0;
/// Smallest distance that takes the full height of the race.
const CLOSE_RACE: f64 = 1000.0;

/// The color that stands for how well a line was sung.
pub fn grade_color(coverage: f64) -> Color {
    match LineGrade::from_coverage(coverage) {
        LineGrade::Flawless | LineGrade::Perfect => GOLD,
        LineGrade::Great => SUCCESS,
        LineGrade::Good => INFO,
        LineGrade::Almost | LineGrade::Quiet => TEXT_MUTED,
    }
}

/// Weighted beats of a line and how many of them were hit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Line {
    weight: f64,
    hit: f64,
    golden: f64,
    golden_hit: f64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Streak {
    notes: usize,
    first_line: usize,
    last_line: usize,
}

#[derive(Clone, Debug, PartialEq)]
struct BestLine {
    line: usize,
    words: String,
    /// Grade first, then how much was sung: of several perfect lines the
    /// longest one is the most to be proud of.
    rank: (f64, f64),
}

/// One singer's round. Positions count scored lines, with fractions inside a
/// line, so breaks take no room and the pieces of a medley simply follow.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Performance {
    lines: Vec<Line>,
    streak: Streak,
    best: Option<BestLine>,
    /// Position and points after each note.
    points: Vec<(f64, f64)>,
}

impl Performance {
    /// `song` is the voice that `result` came from, and not a copy of it: the
    /// notes are recognized by their address.
    pub fn new(song: &Song, result: &PlayerResult<'_>) -> Self {
        let key = |note: &rsing_format::Note| std::ptr::from_ref(note) as usize;
        let line_of: std::collections::HashMap<_, _> = song
            .lines
            .iter()
            .enumerate()
            .flat_map(|(line, l)| l.notes.iter().map(move |n| (key(n), line)))
            .collect();
        let mut all = vec![Line::default(); song.lines.len()];
        let mut complete = vec![true; song.lines.len()];
        let mut notes = Vec::with_capacity(result.note_results.len());
        for r in &result.note_results {
            let Some(&line) = line_of.get(&key(r.note)) else {
                debug_assert!(false, "a result of another copy of the song");
                continue;
            };
            let golden = r.note.note_type.golden();
            let weight = r.note.length * if golden { 2.0 } else { 1.0 };
            // A note without length earns nothing and has no place either.
            if weight <= 0.0 {
                continue;
            }
            notes.push((line, weight, r));
            complete[line] &= r.complete;
            all[line].weight += weight;
            all[line].hit += weight * r.score;
            if golden {
                all[line].golden += weight;
                all[line].golden_hit += weight * r.score;
            }
        }
        // Lines without scored notes have no place in the picture.
        let mut place = Vec::with_capacity(all.len());
        let mut lines = Vec::new();
        for line in &all {
            place.push(lines.len());
            lines.extend((line.weight > 0.0).then_some(*line));
        }

        let total: f64 = lines.iter().map(|l| l.weight).sum();
        let [for_notes, for_lines] = result.worth;
        let mut points = Vec::with_capacity(notes.len());
        let mut sung = vec![0.0; all.len()];
        let (mut position, mut score) = (0.0_f64, 0.0);
        let mut streak = Streak::default();
        let mut run = Streak::default();
        for (line, weight, r) in notes {
            sung[line] += weight;
            let share = sung[line] / all[line].weight;
            position = position.max(place[line] as f64 + share);
            score += for_notes * weight * r.score / total;
            if share > 1.0 - 1e-9 && complete[line] {
                let coverage = all[line].hit / all[line].weight;
                score += for_lines / lines.len() as f64 * line_bonus_factor(coverage);
            }
            points.push((position, score));
            if r.hit {
                run = Streak {
                    notes: run.notes + 1,
                    first_line: if run.notes == 0 {
                        place[line]
                    } else {
                        run.first_line
                    },
                    last_line: place[line],
                };
                if run.notes > streak.notes {
                    streak = run;
                }
            } else {
                run = Streak::default();
            }
        }

        let mut best: Option<BestLine> = None;
        for (index, line) in all.iter().enumerate().filter(|(_, l)| l.weight > 0.0) {
            let coverage = line.hit / line.weight;
            let rank = (coverage.min(0.9), line.hit);
            // Half a line is nothing to show off.
            if coverage < 0.5 || best.as_ref().is_some_and(|b| rank <= b.rank) {
                continue;
            }
            let words = song.lines[index].lyric().trim().to_string();
            if !words.is_empty() {
                best = Some(BestLine {
                    line: place[index],
                    words,
                    rank,
                });
            }
        }
        Self {
            lines,
            streak,
            best,
            points,
        }
    }

    /// Continue with the next piece of a medley.
    pub fn append(&mut self, next: Self) {
        let offset = self.lines.len();
        let earned = self.points.last().map_or(0.0, |p| p.1);
        self.points.extend(
            next.points
                .iter()
                .map(|(position, score)| (position + offset as f64, score + earned)),
        );
        if next.streak.notes > self.streak.notes {
            self.streak = Streak {
                notes: next.streak.notes,
                first_line: next.streak.first_line + offset,
                last_line: next.streak.last_line + offset,
            };
        }
        if let Some(best) = next.best {
            if self.best.as_ref().is_none_or(|b| best.rank > b.rank) {
                self.best = Some(BestLine {
                    line: best.line + offset,
                    ..best
                });
            }
        }
        self.lines.extend(next.lines);
    }

    /// A medley counts the average of its pieces.
    pub fn average_over(&mut self, pieces: usize) {
        for (_, score) in &mut self.points {
            *score /= pieces.max(1) as f64;
        }
    }

    fn score_at(&self, position: f64) -> f64 {
        let next = self.points.partition_point(|p| p.0 < position);
        let (x0, y0) = match next {
            0 => (0.0, 0.0),
            i => self.points[i - 1],
        };
        let Some(&(x1, y1)) = self.points.get(next) else {
            return y0;
        };
        y0 + (y1 - y0) * ((position - x0) / (x1 - x0).max(1e-9)).clamp(0.0, 1.0)
    }
}

/// One or several neighboring lines on the result card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Block {
    pub coverage: f64,
    /// Hit share of its golden notes, if it has any.
    pub golden: Option<f64>,
}

/// The performance map of a card.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Strip {
    pub blocks: Vec<Block>,
    /// First and last block of the longest streak.
    pub streak: Option<(usize, usize)>,
    /// Block and words of the best line.
    pub best: Option<(usize, String)>,
}

impl Strip {
    fn new(performance: &Performance) -> Self {
        let lines = &performance.lines;
        let count = lines.len().min(MAX_BLOCKS);
        let block_of = |line: usize| line * count / lines.len().max(1);
        let mut merged = vec![Line::default(); count];
        for (index, line) in lines.iter().enumerate() {
            let block = &mut merged[block_of(index)];
            block.weight += line.weight;
            block.hit += line.hit;
            block.golden += line.golden;
            block.golden_hit += line.golden_hit;
        }
        let streak = performance.streak;
        Self {
            blocks: merged
                .iter()
                .map(|b| Block {
                    coverage: b.hit / b.weight,
                    golden: (b.golden > 0.0).then(|| b.golden_hit / b.golden),
                })
                .collect(),
            streak: (streak.notes > 1)
                .then(|| (block_of(streak.first_line), block_of(streak.last_line))),
            best: performance
                .best
                .as_ref()
                .map(|best| (block_of(best.line), best.words.clone())),
        }
    }
}

/// How two to six singers followed each other. Sums that only ever grow all
/// look like the same diagonal, so the race shows the distance to the leader.
#[derive(Clone, Debug, PartialEq)]
pub struct Race {
    /// Per singer after each of [`RACE_STEPS`] pieces: from 0 in the lead to 1
    /// for the largest distance.
    pub curves: Vec<Vec<f32>>,
    /// Where somebody took over the lead: place from 0 to 1 and singer.
    pub leads: Vec<(f32, usize)>,
}

impl Race {
    /// `counted` singers compete; a failed microphone only leaves its trace.
    fn new(performances: &[&Performance], counted: &[bool]) -> Option<Self> {
        let lines = performances.iter().map(|p| p.lines.len()).max()?;
        let end = lines as f64;
        if performances.len() < 2
            || lines == 0
            || performances.iter().all(|p| p.score_at(end) <= 0.)
        {
            return None;
        }
        let best = |position: f64| {
            let scores = performances.iter().zip(counted).filter(|(_, c)| **c);
            scores
                .map(|(p, _)| p.score_at(position))
                .fold(0.0, f64::max)
        };
        let gap = |p: &Performance, step: usize| {
            let position = step as f64 * end / RACE_STEPS as f64;
            (best(position) - p.score_at(position)).max(0.0)
        };
        let gaps: Vec<Vec<f64>> = performances
            .iter()
            .map(|p| (0..=RACE_STEPS).map(|step| gap(p, step)).collect())
            .collect();
        // Close races look close.
        let widest = gaps.iter().flatten().copied().fold(CLOSE_RACE, f64::max);
        let curves = gaps
            .iter()
            .map(|gaps| gaps.iter().map(|gap| (gap / widest) as f32).collect())
            .collect();
        let mut leads = Vec::new();
        let mut leader = None;
        for line in 1..=lines {
            let mut order: Vec<_> = performances
                .iter()
                .zip(counted)
                .enumerate()
                .filter(|(_, (_, counted))| **counted)
                .map(|(player, (p, _))| (p.score_at(line as f64), player))
                .collect();
            order.sort_by(|a, b| b.0.total_cmp(&a.0));
            let [(score, player), (second, _), ..] = order[..] else {
                break;
            };
            if score - second < LEAD_MARGIN || leader == Some(player) {
                continue;
            }
            // Somebody is always the first to be ahead.
            if leader.is_some() {
                leads.push((line as f32 / lines as f32, player));
            }
            leader = Some(player);
        }
        Some(Self { curves, leads })
    }
}

/// Everything the results show about the course of the round.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Review {
    pub strips: Vec<Strip>,
    pub race: Option<Race>,
    /// What both parts of a duet reached together, in the place of the race.
    pub average: Option<rsing_scoring::ScoreParts>,
}

impl Review {
    pub fn new(rows: &[crate::ResultRow]) -> Self {
        let performances: Vec<_> = rows.iter().map(|r| &r.performance).collect();
        let counted: Vec<_> = rows.iter().map(|r| !r.mic_failed).collect();
        let race = || Race::new(&performances, &counted);
        Self {
            strips: performances.iter().map(|p| Strip::new(p)).collect(),
            // It compares line by line, and the parts of a duet have others.
            race: crate::is_contest(rows).then(race).flatten(),
            average: crate::duet_average(rows),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rsing_scoring::{Difficulty, PitchSample, ScoringEngine};

    /// `lines` lines of four four-beat notes; the first note of every third
    /// line is golden. 125 ms per beat.
    fn song(lines: usize) -> Song {
        let mut text = String::from("#TITLE:Synthetic\n#ARTIST:Test\n#BPM:120\n");
        for line in 0..lines {
            for note in 0..4 {
                let kind = if line % 3 == 0 && note == 0 { '*' } else { ':' };
                let word = if note == 0 {
                    format!("line{line}")
                } else {
                    format!(" word{note}")
                };
                text += &format!("{kind} {} 4 0 {word}\n", (line * 4 + note) * 4);
            }
            text += &format!("- {}\n", (line + 1) * 16);
        }
        rsing_format::parse_song(&(text + "E\n"))
    }

    /// Sing the beats that `hit(line, beat)` names.
    fn sing(song: &Song, hit: impl Fn(usize, usize) -> bool) -> (i64, Performance) {
        let mut engine = ScoringEngine::new(song, Difficulty::Easy);
        for beat in 0..song.lines.len() * 16 {
            engine.process_sample(PitchSample {
                time_ms: (beat as f64 + 0.5) * 125.0,
                pitch: hit(beat / 16, beat % 16).then_some(0.0),
            });
        }
        let result = engine.results(song);
        (result.score, Performance::new(song, &result))
    }

    fn row(performance: Performance) -> crate::ResultRow {
        crate::ResultRow {
            performance,
            ..Default::default()
        }
    }

    #[test]
    fn the_map_shows_coverage_golden_notes_streak_and_best_line() {
        let song = song(6);
        // Line 1 is missed, line 2 half sung, line 3 without its golden note.
        let (score, performance) = sing(&song, |line, beat| match line {
            1 => false,
            2 => beat < 8,
            3 => beat >= 4,
            _ => true,
        });
        let strip = Strip::new(&performance);
        let coverage: Vec<_> = strip.blocks.iter().map(|b| b.coverage).collect();
        assert_eq!(coverage, [1.0, 0.0, 0.5, 0.6, 1.0, 1.0]);
        assert_eq!(strip.blocks[0].golden, Some(1.0));
        assert_eq!(strip.blocks[1].golden, None);
        assert_eq!(strip.blocks[3].golden, Some(0.0));
        // Eleven notes from the second one of line 3 to the end.
        assert_eq!(strip.streak, Some((3, 5)));
        // The golden first line weighs more than the equally perfect others.
        assert_eq!(strip.best, Some((0, "line0 word1 word2 word3".into())));
        let end = performance.points.last().unwrap();
        assert_eq!(end.0, 6.0);
        assert!((end.1 - score as f64).abs() <= 0.5, "{end:?} != {score}");
    }

    #[test]
    fn nothing_sung_leaves_a_low_strip_without_marks() {
        let song = song(3);
        let (_, silent) = sing(&song, |_, _| false);
        let review = Review::new(&[row(silent.clone()), row(silent)]);
        assert_eq!(review.race, None);
        for strip in &review.strips {
            assert!(strip.blocks.iter().all(|b| b.coverage == 0.0));
            assert_eq!((strip.streak, &strip.best), (None, &None));
        }
        // Rows of unknown origin have no map at all.
        let empty = Review::new(&[Default::default()]);
        assert!(empty.strips[0].blocks.is_empty());
    }

    #[test]
    fn a_duet_has_an_average_where_a_contest_has_a_race() {
        use rsing_format::Part::{One, Two};
        let song = song(6);
        let row = |part, lines: usize| {
            let (score, performance) = sing(&song, |line, _| line < lines);
            crate::ResultRow {
                score,
                part,
                ..row(performance)
            }
        };
        let review = |parts: [Option<rsing_format::Part>; 2]| {
            Review::new(&[row(parts[0], 6), row(parts[1], 3)])
        };
        let duet = review([Some(One), Some(Two)]);
        assert!(duet.race.is_none() && duet.average.is_some());
        for part in [None, Some(One), Some(Two)] {
            let contest = review([part; 2]);
            assert!(contest.race.is_some() && contest.average.is_none());
        }
    }

    #[test]
    fn songs_without_anything_to_sing_have_an_empty_map() {
        for notes in ["", ": 0 0 0 la\n", "F 0 4 0 la\n"] {
            let song = rsing_format::parse_song(&format!("#BPM:120\n{notes}E\n"));
            let engine = ScoringEngine::new(&song, Difficulty::Easy);
            let performance = Performance::new(&song, &engine.results(&song));
            assert!(performance.points.is_empty(), "{notes}");
            let review = Review::new(&[row(performance.clone()), row(performance)]);
            assert!(review.race.is_none() && review.strips[0].blocks.is_empty());
        }
    }

    #[test]
    fn long_songs_merge_neighbors_and_keep_every_mark_inside() {
        let song = song(200);
        let (_, performance) = sing(&song, |line, _| line >= 190);
        let strip = Strip::new(&performance);
        assert_eq!(strip.blocks.len(), MAX_BLOCKS);
        assert_eq!(strip.streak, Some((76, 79)));
        assert_eq!(strip.best.unwrap().0, 76);
        assert!(strip.blocks[..76].iter().all(|b| b.coverage == 0.0));
        assert!(strip.blocks[76..].iter().all(|b| b.coverage == 1.0));
    }

    #[test]
    fn the_race_marks_every_overtaking_once() {
        let song = song(10);
        // The first singer opens, the second one takes over for good.
        let (_, first) = sing(&song, |line, _| line < 3);
        let (_, second) = sing(&song, |line, _| line >= 2);
        let race = Review::new(&[row(first.clone()), row(second.clone())])
            .race
            .unwrap();
        assert_eq!(race.leads, [(0.6, 1)]);
        assert!(race.curves.iter().all(|c| c.len() == RACE_STEPS + 1));
        // Together at first, then the one behind, then the other.
        assert_eq!((race.curves[0][0], race.curves[1][0]), (0.0, 0.0));
        let at = |player: usize, place: usize| race.curves[player][RACE_STEPS * place / 10];
        assert!(at(0, 3) == 0.0 && at(1, 3) > 0.2);
        assert!(at(0, 8) > 0.2 && at(1, 8) == 0.0);
        assert_eq!(race.curves[0][RACE_STEPS], 1.0);

        // Equal singers never lead, and a failed microphone never overtakes.
        let equal = Review::new(&[row(second.clone()), row(second.clone())]);
        assert!(equal.race.unwrap().leads.is_empty());
        let mut failed = [row(first), row(second)];
        failed[1].mic_failed = true;
        assert!(Review::new(&failed).race.unwrap().leads.is_empty());
        assert_eq!(Review::new(&failed[..1]).race, None);
    }

    #[test]
    fn medley_pieces_follow_each_other_and_count_on_average() {
        let song = song(4);
        let (first_score, mut round) = sing(&song, |line, _| line == 0);
        let (second_score, next) = sing(&song, |line, _| line > 0);
        round.append(next);
        round.average_over(2);
        let end = round.points.last().unwrap();
        assert_eq!(end.0, 8.0);
        let average = (first_score + second_score) as f64 / 2.0;
        assert!((end.1 - average).abs() <= 1.0);
        let strip = Strip::new(&round);
        assert_eq!(strip.blocks.len(), 8);
        assert_eq!(strip.streak, Some((5, 7)));
        // The first line of the first piece and the golden one of the second
        // are equally good; the earlier one stays.
        assert_eq!(strip.best.unwrap().0, 0);
    }

    #[test]
    fn an_early_end_earns_no_bonus_for_the_open_line() {
        let song = song(2);
        let mut engine = ScoringEngine::new(&song, Difficulty::Easy);
        for beat in 0..24 {
            engine.process_sample(PitchSample {
                time_ms: (beat as f64 + 0.5) * 125.0,
                pitch: Some(0.0),
            });
        }
        let result = engine.results(&song);
        let performance = Performance::new(&song, &result);
        let end = performance.points.last().unwrap().1;
        assert!((end - result.score as f64).abs() <= 0.5, "{end}");
    }
}
