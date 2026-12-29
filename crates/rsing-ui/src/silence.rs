//! The mode Music Off: the song goes on without a sound for some of its lines, and
//! everybody has to keep the tune alone. Only the volume changes, never the clock.

/// The song leaves and comes back this fast: suddenly, but without a crack.
const EDGE_MS: f64 = 90.0;
/// So long before its first note a line is silent already.
const AHEAD_MS: f64 = 250.0;

/// The silent stretches of one song, in ascending order.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Silence(Vec<[f64; 2]>);

impl Silence {
    /// Draw the silent ones of the sung `lines`, given as start and end. Each has the
    /// same chance in percent. The first one gives everybody the key, so it always
    /// sounds, and no two lines in a row are silent. One of them is in any case, or
    /// the round would be a normal one.
    pub fn draw(lines: &[[f64; 2]], percent: i64, seed: u64) -> Self {
        let mut rng = crate::rules::seeded(seed);
        let mut silent: Vec<usize> = Vec::new();
        for line in 1..lines.len() {
            // Every line takes its number, so that a line does not depend on others.
            let hit = (rng.below(100) as i64) < percent;
            if hit && silent.last() != Some(&(line - 1)) {
                silent.push(line);
            }
        }
        if silent.is_empty() && lines.len() > 1 && percent > 0 {
            silent.push(1 + rng.below(lines.len() - 1));
        }
        let stretch = |line: usize| {
            let [start, end] = lines[line];
            [(start - AHEAD_MS).max(lines[line - 1][1]).min(start), end]
        };
        Self(silent.into_iter().map(stretch).collect())
    }

    /// Share of the volume at this place of the song.
    pub fn volume(&self, clock_ms: f64) -> f64 {
        let next = self
            .0
            .partition_point(|[_, end]| *end + EDGE_MS <= clock_ms);
        let Some([start, end]) = self.0.get(next) else {
            return 1.0;
        };
        let away = (start - clock_ms).max(clock_ms - end);
        (away / EDGE_MS).clamp(0.0, 1.0)
    }

    /// Leave out what would sound in the silence, as the clicks of the notes.
    pub fn quiet(&self, places_ms: &mut Vec<f64>) {
        places_ms.retain(|&ms| self.volume(ms) > 0.0);
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines of three seconds with a second between them.
    fn lines(count: usize) -> Vec<[f64; 2]> {
        let line = |i: usize| [i as f64 * 4_000.0, i as f64 * 4_000.0 + 3_000.0];
        (0..count).map(line).collect()
    }

    fn silent(silence: &Silence, count: usize) -> Vec<usize> {
        let middle = |i: &usize| lines(count)[*i][0] + 1_500.0;
        (0..count)
            .filter(|i| silence.volume(middle(i)) == 0.0)
            .collect()
    }

    #[test]
    fn the_first_line_sounds_and_never_two_in_a_row_are_silent() {
        for percent in [5, 20, 60, 100] {
            for seed in 0..60 {
                let silence = Silence::draw(&lines(30), percent, seed);
                let silent = silent(&silence, 30);
                assert!(!silent.is_empty() && silent[0] > 0, "{percent} {seed}");
                assert!(silent.windows(2).all(|w| w[1] - w[0] > 1), "{silent:?}");
            }
        }
        let all = Silence::draw(&lines(9), 100, 1);
        assert_eq!(silent(&all, 9), [1, 3, 5, 7]);
    }

    #[test]
    fn more_percent_are_more_silent_lines() {
        let count = |percent| -> usize {
            let draw = |seed| Silence::draw(&lines(40), percent, seed).0.len();
            (0..100).map(draw).sum()
        };
        let counts = [5, 20, 40, 80].map(count);
        assert!(counts.is_sorted(), "{counts:?}");
        // A fifth of 39 lines, less those behind a silent one.
        assert!((500..800).contains(&counts[1]), "{counts:?}");
    }

    #[test]
    fn a_round_is_the_same_when_it_is_sung_again() {
        let draw = |seed| Silence::draw(&lines(30), 20, seed);
        assert_eq!(draw(7), draw(7));
        assert_ne!(draw(7), draw(8));
    }

    #[test]
    fn the_song_is_gone_from_just_before_the_line_to_its_end() {
        let silence = Silence(vec![[3_750.0, 7_000.0]]);
        for (ms, volume) in [
            (0.0, 1.0),
            (3_660.0, 1.0),
            (3_705.0, 0.5),
            (3_750.0, 0.0),
            (7_000.0, 0.0),
            (7_045.0, 0.5),
            (7_090.0, 1.0),
            (9_000.0, 1.0),
        ] {
            assert!((silence.volume(ms) - volume).abs() < 1e-9, "{ms}");
        }
        let mut clicks = vec![3_000.0, 4_000.0, 6_500.0, 8_000.0];
        silence.quiet(&mut clicks);
        assert_eq!(clicks, [3_000.0, 8_000.0]);
    }

    /// A line right behind another one does not take its last note away.
    #[test]
    fn the_line_before_is_heard_to_its_end() {
        let tight = [[0.0, 1_950.0], [2_000.0, 4_000.0]];
        let silence = Silence::draw(&tight, 100, 0);
        assert_eq!(silence, Silence(vec![[1_950.0, 4_000.0]]));
    }

    #[test]
    fn a_song_with_one_line_has_its_music() {
        for lines in [vec![], lines(1)] {
            assert!(Silence::draw(&lines, 100, 0).is_empty());
        }
        assert_eq!(Silence::default().volume(5.0), 1.0);
    }
}
