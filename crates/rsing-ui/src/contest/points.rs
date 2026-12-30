//! What a round gives for the standings. One function decides it, and the table, the message
//! after the round, the crown on the stage and the statistics read what it says.

use rsing_library::ContestKind;

use crate::rules::{Verdict, Versus, DRAW_MARGIN};

/// How the points of a round are shared out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scoring {
    /// Everybody against everybody: 2 points for a pair that is won and 1 for a draw. Less
    /// than [`DRAW_MARGIN`] points between two singers are a draw.
    Pairs,
    /// By places: 1 and 0 for two, and 2, 1 and 0 for three. Every point counts.
    Places,
}

/// What a round gave to one of its singers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// For the standings.
    pub points: usize,
    /// How many of the others were beaten, how many drew, and to how many it was lost. A pair
    /// of whom nobody has fulfilled the rule of the mode is lost for both.
    pub beaten: usize,
    pub drawn: usize,
    pub lost: usize,
    /// The sum of the differences to the scores of all others.
    pub difference: i64,
}

impl Scoring {
    pub fn of(kind: ContestKind) -> Self {
        match kind {
            ContestKind::Single | ContestKind::League => Self::Pairs,
            ContestKind::Teams | ContestKind::TicTacToe | ContestKind::Tournament => Self::Places,
        }
    }

    /// One for every singer. With `by_score` the scores decide, whatever the mode says.
    pub fn outcomes(self, verdict: &Verdict, by_score: bool) -> Vec<Outcome> {
        let singers = 0..verdict.scores.len();
        let others = |own: usize| singers.clone().filter(move |&other| other != own);
        let outcome = |own: usize| {
            let mut outcome = Outcome::default();
            for other in others(own) {
                match self.versus(verdict, own, other, by_score) {
                    Versus::Beats => outcome.beaten += 1,
                    Versus::Draw => outcome.drawn += 1,
                    Versus::Loses | Versus::Neither => outcome.lost += 1,
                }
                outcome.difference += verdict.scores[own] - verdict.scores[other];
            }
            outcome.points = match self {
                Self::Pairs => 2 * outcome.beaten + outcome.drawn,
                // Equal results get the points of the same place.
                Self::Places => outcome.beaten + outcome.drawn,
            };
            outcome
        };
        singers.clone().map(outcome).collect()
    }

    fn versus(self, verdict: &Verdict, own: usize, other: usize, by_score: bool) -> Versus {
        match self {
            Self::Pairs => verdict.versus(own, other, DRAW_MARGIN, by_score),
            Self::Places if by_score => verdict.versus(own, other, 0, true),
            Self::Places if verdict.nobody_won() => Versus::Neither,
            Self::Places => match verdict.ranks[own].cmp(&verdict.ranks[other]) {
                std::cmp::Ordering::Less => Versus::Beats,
                std::cmp::Ordering::Equal => Versus::Draw,
                std::cmp::Ordering::Greater => Versus::Loses,
            },
        }
    }
}

/// Who has won a round: whoever got the most points in it. Several can share that, and if
/// nobody got anything, nobody has won.
pub fn round_winners(outcomes: &[Outcome]) -> Vec<bool> {
    let best = outcomes.iter().map(|outcome| outcome.points).max();
    let best = best.filter(|points| *points > 0);
    let won = |outcome: &Outcome| Some(outcome.points) == best;
    outcomes.iter().map(won).collect()
}

/// Whoever has won a round alone.
pub fn only_winner(outcomes: &[Outcome]) -> Option<usize> {
    let winners = round_winners(outcomes);
    let mut won = (0..winners.len()).filter(|&i| winners[i]);
    won.next().filter(|_| won.next().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::Mode;

    fn points(scoring: Scoring, mode: Mode, scores: &[i64], by_score: bool) -> Vec<usize> {
        let outcomes = scoring.outcomes(&Verdict::of_scores(mode, scores), by_score);
        outcomes.iter().map(|outcome| outcome.points).collect()
    }

    fn pairs(mode: Mode, scores: &[i64]) -> Vec<usize> {
        points(Scoring::Pairs, mode, scores, false)
    }

    #[test]
    fn every_pair_of_a_round_is_compared() {
        for (scores, expected) in [
            (&[5_000, 4_951][..], &[1, 1][..]),
            (&[5_000, 4_950], &[2, 0]),
            (&[5_000, 4_960, 4_920], &[3, 2, 1]),
            (&[9_000, 100, 5_000, 7_000], &[6, 0, 2, 4]),
            (&[3_000; 6], &[5; 6]),
            (
                &[6_000, 5_000, 4_000, 3_000, 2_000, 1_000],
                &[10, 8, 6, 4, 2, 0],
            ),
        ] {
            assert_eq!(pairs(Mode::Duel, scores), expected, "{scores:?}");
        }
        let verdict = Verdict::of_scores(Mode::Duel, &[5_000, 4_960, 4_920]);
        let outcomes = Scoring::Pairs.outcomes(&verdict, false);
        let first = Outcome {
            points: 3,
            beaten: 1,
            drawn: 1,
            lost: 0,
            difference: 120,
        };
        assert_eq!(outcomes[0], first);
        assert_eq!(outcomes[1].difference, 0);
        assert_eq!(outcomes[2].difference, -120);
    }

    #[test]
    fn whoever_misses_the_goal_of_the_mode_gets_nothing_from_others_who_miss_it() {
        let scores = [8_000, 6_000, 4_000, 3_000];
        assert_eq!(pairs(Mode::AtLeast5000, &scores), [6, 4, 0, 0]);
        assert_eq!(pairs(Mode::Secret5000, &scores), [5, 5, 0, 0]);
        assert_eq!(pairs(Mode::Reach7000, &scores), [6, 0, 0, 0]);
        assert_eq!(pairs(Mode::AtLeast7500, &[7_000, 200]), [0, 0]);
        // Win by 500 is judged by pairs: the second one is too close to both.
        assert_eq!(pairs(Mode::WinBy500, &[6_000, 5_700, 5_400]), [2, 0, 0]);
        let by_score = |mode| points(Scoring::Pairs, mode, &scores, true);
        assert_eq!(by_score(Mode::Secret5000), [6, 4, 2, 0]);
        assert_eq!(by_score(Mode::AtMost3000), [6, 4, 2, 0]);
    }

    #[test]
    fn teams_get_points_for_their_place() {
        let places =
            |mode, scores: &[i64], by_score| points(Scoring::Places, mode, scores, by_score);
        for (scores, expected) in [
            (&[5_000, 4_000][..], &[1, 0][..]),
            (&[4_001, 4_000], &[1, 0]),
            (&[4_000, 4_000], &[1, 1]),
            (&[1_000, 3_000, 2_000], &[0, 2, 1]),
            (&[3_000, 3_000, 2_000], &[2, 2, 0]),
            (&[3_000, 2_000, 2_000], &[2, 1, 1]),
        ] {
            for by_score in [false, true] {
                assert_eq!(places(Mode::Duel, scores, by_score), expected);
            }
        }
        assert_eq!(places(Mode::AtLeast5000, &[4_000, 3_000], false), [0, 0]);
        assert_eq!(places(Mode::AtLeast5000, &[4_000, 3_000], true), [1, 0]);
    }

    #[test]
    fn a_round_can_be_won_alone_together_or_by_nobody() {
        let won = |mode, scores: &[i64]| {
            let verdict = Verdict::of_scores(mode, scores);
            let outcomes = Scoring::Pairs.outcomes(&verdict, false);
            (round_winners(&outcomes), only_winner(&outcomes))
        };
        let (winners, only) = won(Mode::Duel, &[5_000, 4_960, 4_920]);
        assert_eq!((winners, only), (vec![true, false, false], Some(0)));
        let (winners, only) = won(Mode::Duel, &[5_000, 4_960]);
        assert_eq!((winners, only), (vec![true, true], None));
        let (winners, only) = won(Mode::AtLeast5000, &[2_000, 1_000]);
        assert_eq!((winners, only), (vec![false, false], None));
    }

    /// The points of a round are always those of its pairs, whoever sings it and how.
    #[test]
    fn the_points_of_all_pairs_add_up() {
        let mut rng = crate::rules::seeded(8);
        for mode in Mode::ALL {
            for singers in 2..=6 {
                for _ in 0..30 {
                    let mut score = |_| 40 * rng.below(250) as i64;
                    let scores: Vec<_> = (0..singers).map(&mut score).collect();
                    let verdict = Verdict::of_scores(mode, &scores);
                    let outcomes = Scoring::Pairs.outcomes(&verdict, false);
                    let sum =
                        |of: fn(&Outcome) -> usize| -> usize { outcomes.iter().map(of).sum() };
                    let pairs = singers * (singers - 1);
                    assert_eq!(sum(|o| o.beaten + o.drawn + o.lost), pairs);
                    assert_eq!(sum(|o| o.points), 2 * sum(|o| o.beaten) + sum(|o| o.drawn));
                    assert!(sum(|o| o.points) <= pairs);
                    assert_eq!(outcomes.iter().map(|o| o.difference).sum::<i64>(), 0);
                }
            }
        }
    }
}
