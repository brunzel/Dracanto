//! Every mode with a win, a tie, nobody who wins, and its own ways to end.

use super::*;
use std::collections::HashSet;

const PAIR: [Entrant; 2] = [Entrant {
    jokers: 0,
    last: false,
    handicap: 1.0,
    members: 1,
}; 2];

fn referee(mode: Mode) -> Referee {
    Referee::new(mode, &PAIR, 30, 5)
}

fn scores(referee: &mut Referee, now_ms: f64, scores: &[i64]) {
    referee.update(Progress {
        now_ms,
        scores,
        lines: &[],
    });
}

fn lines(referee: &mut Referee, lines: &[(usize, f64)]) {
    let raw: Vec<_> = referee.contestants().iter().map(|c| c.raw).collect();
    referee.update(Progress {
        now_ms: 0.0,
        scores: &raw,
        lines,
    });
}

fn winners(mode: Mode, scores: [i64; 2]) -> Vec<bool> {
    Verdict::of_scores(mode, &scores).winners
}

#[test]
fn there_are_39_modes_and_19_of_them_are_the_standard() {
    let codes: HashSet<_> = Mode::ALL.iter().map(|m| m.code()).collect();
    let names: HashSet<_> = Mode::ALL.iter().map(|m| m.name()).collect();
    let rules: HashSet<_> = Mode::ALL.iter().map(|m| m.rule()).collect();
    assert_eq!([codes.len(), names.len(), rules.len()], [39; 3]);
    assert_eq!(Mode::standard_selection().len(), 19);
    for mode in Mode::ALL {
        assert_eq!(Mode::from_code(mode.code()), Some(mode));
        assert_eq!(mode.medley().is_some(), mode.group() == ModeGroup::Medley);
        assert!(mode.sight().lyrics, "nobody sings without lyrics");
    }
    assert_eq!(Mode::from_code("unknown"), None);
    let sizes = ModeGroup::ALL.map(|group| Mode::ALL.iter().filter(|m| m.group() == group).count());
    assert_eq!(sizes, [5, 9, 6, 4, 4, 4, 7]);
    // The groups follow each other in the list.
    let order: Vec<_> = Mode::ALL.iter().map(|m| m.group() as usize).collect();
    assert!(order.is_sorted());
}

#[test]
fn a_mode_hides_what_its_name_says() {
    for mode in Mode::ALL {
        let sight = mode.sight();
        let hidden = sight.hidden();
        assert_eq!(
            hidden.notes,
            mode.rule().contains("no notes") || mode == Mode::BlindUnscored
        );
        assert_eq!(
            hidden.scores,
            mode.rule().contains("no scores") || mode == Mode::BlindUnscored
        );
        assert_eq!(sight.bar, mode.group() == ModeGroup::Bar);
        assert!(!hidden.time && !hidden.lyrics);
    }
}

#[test]
fn the_bar_follows_the_formula() {
    let mut bar = Bar::default();
    assert_eq!(bar.value(), 50);
    for (share, value) in [(1.0, 64), (0.65, 64), (0.64, 63), (0.0, 37)] {
        bar.line(share);
        assert_eq!(bar.value(), value, "{share}");
    }
    for _ in 0..9 {
        bar.line(0.0);
    }
    assert_eq!(bar.value(), 0);
    for _ in 0..9 {
        bar.line(1.0);
    }
    assert_eq!(bar.value(), Bar::FULL);
}

#[test]
fn the_highest_score_wins_and_equal_ones_share_it() {
    for mode in [
        Mode::Duel,
        Mode::Blind,
        Mode::Unscored,
        Mode::BlindUnscored,
        Mode::BlindInLead,
        Mode::MusicOff,
        Mode::Medley,
        Mode::MedleyBlindInLead,
        Mode::MedleyMusicOff,
    ] {
        assert_eq!(winners(mode, [7_000, 6_999]), [true, false]);
        assert_eq!(winners(mode, [10, 20]), [false, true]);
        assert_eq!(winners(mode, [5_000, 5_000]), [true, true]);
        assert_eq!(winners(mode, [0, 0]), [true, true], "a tie, as before");
    }
    assert!(Verdict::of_scores(Mode::Blind, &[9_000, 1_000]).unchanged);
}

#[test]
fn whoever_has_5000_first_ends_the_song() {
    for mode in [Mode::FirstTo5000, Mode::BlindTo5000, Mode::UnscoredTo5000] {
        let mut r = referee(mode);
        scores(&mut r, 1.0, &[4_999, 4_000]);
        assert!(!r.ended());
        assert!(r.verdict().nobody_won(), "nobody has reached it yet");
        scores(&mut r, 2.0, &[4_999, 5_000]);
        assert!(r.ended());
        // What comes later changes nothing.
        scores(&mut r, 3.0, &[9_000, 5_001]);
        let verdict = r.verdict();
        assert_eq!(verdict.winners, [false, true]);
        assert_eq!(verdict.scores, [4_999, 5_000]);
        assert!(!verdict.unchanged, "half a song is no record");
        assert_eq!(winners(mode, [5_100, 5_200]), [false, true]);
        assert_eq!(winners(mode, [5_200, 5_200]), [true, true]);
    }
}

#[test]
fn goals_at_the_end_of_the_song() {
    for (mode, floor) in [
        (Mode::AtLeast3500, 3_500),
        (Mode::AtLeast5000, 5_000),
        (Mode::AtLeast7500, 7_500),
    ] {
        assert_eq!(winners(mode, [floor, floor - 1]), [true, false]);
        assert_eq!(winners(mode, [floor, floor + 9]), [false, true]);
        assert_eq!(winners(mode, [floor, floor]), [true, true]);
        assert_eq!(winners(mode, [floor - 1, 0]), [false, false]);
        assert!(!referee(mode).ended());
    }
    for (mode, floor) in [(Mode::Secret5000, 5_000), (Mode::Reach7000, 7_000)] {
        assert_eq!(winners(mode, [floor, 9_000]), [true, true], "both have it");
        assert_eq!(winners(mode, [floor - 1, 9_000]), [false, true]);
        assert_eq!(winners(mode, [floor - 1, floor - 1]), [false, false]);
        let mut r = referee(mode);
        scores(&mut r, 1.0, &[9_000, 0]);
        assert!(!r.ended(), "the whole song is sung");
    }
}

#[test]
fn at_most_3000_wants_courage_but_no_silence() {
    let winners = |scores| winners(Mode::AtMost3000, scores);
    assert_eq!(winners([3_000, 2_900]), [true, false]);
    assert_eq!(winners([3_001, 10]), [false, true]);
    assert_eq!(winners([0, 10]), [false, true]);
    assert_eq!(winners([0, 3_001]), [false, false]);
    assert_eq!(winners([400, 400]), [true, true]);
    let verdict = Verdict::of_scores(Mode::AtMost3000, &[3_500, 2_000, 3_100]);
    assert_eq!(verdict.ranks, [3, 1, 2]);
    // A valid score stands above every other one, and more of it is better.
    for (scores, ranks) in [
        ([2_900, 2_500, 500], [1, 2, 3]),
        ([2_900, 500, 3_100], [1, 2, 3]),
        ([2_900, 0, 3_100], [1, 3, 2]),
    ] {
        let verdict = Verdict::of_scores(Mode::AtMost3000, &scores);
        assert_eq!(verdict.ranks, ranks, "{scores:?}");
    }
}

#[test]
fn the_same_twelve_modes_allow_song_records_before_and_after_singing() {
    let expected = [
        Mode::Duel,
        Mode::Blind,
        Mode::Unscored,
        Mode::BlindUnscored,
        Mode::BlindInLead,
        Mode::Secret5000,
        Mode::AtLeast3500,
        Mode::AtLeast5000,
        Mode::AtLeast7500,
        Mode::Reach7000,
        Mode::WinBy500,
        Mode::ThousandMarks,
    ];
    for mode in Mode::ALL {
        let ranked = expected.contains(&mode);
        assert_eq!(mode.promises_records(), ranked, "before {mode:?}");
        // Even the modes with a target or a knockout can reach the last note.
        let mut r = referee(mode);
        scores(&mut r, 1000.0, &[2_500, 2_400]);
        assert!(!r.ended(), "{mode:?}");
        assert_eq!(r.verdict().unchanged, ranked, "after {mode:?}");
    }
}

#[test]
fn the_referee_says_whether_points_can_differ() {
    assert!(!referee(Mode::Duel).changes_scores());
    assert!(!referee(Mode::PitchPerfect).changes_scores());
    assert!(referee(Mode::ScoreSwap).changes_scores());
    let weaker = Entrant {
        handicap: 0.9,
        ..Default::default()
    };
    let handicapped = Referee::new(Mode::Duel, &[PAIR[0], weaker], 9, 1);
    assert!(handicapped.changes_scores());
}

#[test]
fn a_lead_ends_the_song() {
    for (mode, lead) in [
        (Mode::Lead500, 500),
        (Mode::Lead1000, 1_000),
        (Mode::Lead2000, 2_000),
        (Mode::Lead3000, 3_000),
    ] {
        let mut r = referee(mode);
        scores(&mut r, 1.0, &[lead - 1, 0]);
        assert!(!r.ended(), "{mode:?}");
        assert_eq!(
            r.verdict().winners,
            [true, false],
            "otherwise the best wins"
        );
        scores(&mut r, 2.0, &[lead, 0]);
        assert!(r.ended());
        assert_eq!(r.verdict().winners, [true, false]);
        assert_eq!(winners(mode, [300, 300]), [true, true]);
    }
}

#[test]
fn the_lead_counts_against_the_second_of_three() {
    let mut r = Referee::new(Mode::Lead500, &[Entrant::default(); 3], 9, 1);
    scores(&mut r, 1.0, &[2_000, 1_800, 0]);
    assert!(!r.ended());
    scores(&mut r, 2.0, &[2_300, 1_800, 0]);
    assert!(r.ended());
    assert_eq!(r.verdict().ranks, [1, 2, 3]);
}

#[test]
fn win_by_500_needs_the_lead_at_the_end() {
    let mut r = referee(Mode::WinBy500);
    scores(&mut r, 1.0, &[3_000, 0]);
    assert!(!r.ended());
    scores(&mut r, 2.0, &[3_000, 2_501]);
    assert!(r.verdict().nobody_won());
    assert_eq!(winners(Mode::WinBy500, [3_000, 2_500]), [true, false]);
}

#[test]
fn more_than_1000_behind_is_out() {
    let mut r = Referee::new(Mode::Behind1000, &[Entrant::default(); 3], 9, 1);
    scores(&mut r, 1.0, &[2_000, 1_000, 1_500]);
    assert!(r.contestants().iter().all(|c| !c.out));
    scores(&mut r, 2.0, &[2_001, 1_000, 1_500]);
    assert!(r.contestants()[1].out && !r.ended());
    assert_eq!(r.moments().collect::<Vec<_>>(), [Moment::Out(1)]);
    // Who is out stays out and gets no more points.
    scores(&mut r, 3.0, &[2_001, 9_000, 1_500]);
    assert_eq!(r.points(), [2_001, 1_000, 1_500]);
    scores(&mut r, 4.0, &[2_001, 9_000, 3_100]);
    assert!(r.ended());
    assert_eq!(r.verdict().winners, [false, false, true]);
    assert!(!r.verdict().unchanged);
    // Nobody falls that far behind: the higher score wins.
    assert_eq!(winners(Mode::Behind1000, [900, 800]), [true, false]);
}

#[test]
fn pitch_perfect_counts_full_bars_as_hits() {
    let mut r = referee(Mode::PitchPerfect);
    for _ in 0..3 {
        lines(&mut r, &[(0, 1.0), (1, 0.5)]);
    }
    assert_eq!(r.contestants()[0].bar.value(), 92);
    assert!(r.verdict().nobody_won(), "without a hit nobody wins");
    lines(&mut r, &[(0, 1.0)]);
    assert_eq!(
        (r.contestants()[0].marks, r.contestants()[0].bar.value()),
        (1, 0)
    );
    assert_eq!(r.moments().collect::<Vec<_>>(), [Moment::Hit(0)]);
    let verdict = r.verdict();
    assert_eq!(verdict.winners, [true, false]);
    assert_eq!(verdict.scores, [1_000, 0]);
    assert_eq!(verdict.marks, Some(vec![1, 0]));
    for _ in 0..200 {
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
    }
    let verdict = r.verdict();
    assert_eq!(verdict.scores[0], 10_000, "the table knows no more");
    assert!(verdict.marks.unwrap()[0] > 10);
}

#[test]
fn equal_hits_are_a_tie() {
    let mut r = referee(Mode::PitchPerfect);
    for _ in 0..4 {
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
    }
    assert_eq!(r.verdict().winners, [true, true]);
}

#[test]
fn the_mark_of_battle_lines_rises_twice() {
    let mut r = Referee::new(Mode::BattleLines, &PAIR, 15, 1);
    let mut limits = Vec::new();
    for _ in 0..15 {
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
        limits.push(r.limit().unwrap());
    }
    let expected = [vec![20; 5], vec![50; 4], vec![75; 6]].concat();
    assert_eq!(limits, expected);
    assert!(!r.ended());
    assert_eq!(r.verdict().winners, [true, true], "both have held it");
    assert_eq!(referee(Mode::Duel).limit(), None);
}

#[test]
fn whoever_drops_below_the_mark_is_out() {
    let mut r = Referee::new(Mode::BattleLines, &PAIR, 15, 1);
    // 50, 24: still above 20.
    lines(&mut r, &[(0, 0.65), (1, 0.0)]);
    assert!(!r.ended());
    lines(&mut r, &[(0, 0.65), (1, 0.5)]);
    assert!(r.contestants()[1].out && r.ended());
    assert_eq!(r.verdict().winners, [true, false]);
    // Both at once: nobody has held it.
    let mut r = Referee::new(Mode::BattleLines, &PAIR, 15, 1);
    for _ in 0..2 {
        lines(&mut r, &[(0, 0.0), (1, 0.0)]);
    }
    assert!(r.ended() && r.verdict().nobody_won());
    // Of three, the one who stayed longer is second.
    let mut r = Referee::new(Mode::BattleLines, &[Entrant::default(); 3], 15, 1);
    lines(&mut r, &[(0, 0.65), (1, 0.0), (2, 0.65)]);
    lines(&mut r, &[(0, 0.65), (1, 0.0), (2, 0.0)]);
    lines(&mut r, &[(0, 0.65), (1, 0.0), (2, 0.0)]);
    assert_eq!(r.verdict().ranks, [1, 3, 2]);
}

#[test]
fn line_bonus_ends_at_a_secret_score_and_the_bar_decides() {
    let mut r = referee(Mode::LineBonus);
    lines(&mut r, &[(0, 0.2), (1, 0.9)]);
    scores(&mut r, 1.0, &[3_999, 0]);
    assert!(!r.ended(), "it is at least 4000");
    scores(&mut r, 2.0, &[8_000, 0]);
    assert!(r.ended(), "and at most 8000");
    assert_eq!(r.verdict().winners, [false, true]);
    assert_eq!(referee(Mode::LineBonus).verdict().winners, [true, true]);
    let secrets: HashSet<_> = (0..20)
        .map(|seed| Referee::new(Mode::LineBonus, &PAIR, 9, seed).secret as i64)
        .collect();
    assert!(secrets.len() > 10);
}

#[test]
fn line_points_count_as_much_as_the_bar_is_full() {
    let mut r = referee(Mode::LinePoints);
    scores(&mut r, 1.0, &[1_000, 1_000]);
    assert_eq!(r.points(), [500, 500]);
    lines(&mut r, &[(0, 1.0), (1, 0.0)]);
    scores(&mut r, 2.0, &[2_000, 2_000]);
    assert_eq!(r.points(), [1_140, 740]);
    assert_eq!(r.verdict().winners, [true, false]);
    assert!(!r.verdict().unchanged);
}

#[test]
fn only_the_first_at_5000_is_slowed_down() {
    let mut r = referee(Mode::Handicap5000);
    scores(&mut r, 1.0, &[5_000, 4_000]);
    assert_eq!(r.points(), [5_000, 4_000]);
    scores(&mut r, 2.0, &[6_000, 6_000]);
    assert_eq!(r.points(), [5_900, 6_000]);
    scores(&mut r, 3.0, &[7_000, 7_000]);
    assert_eq!(r.points(), [6_800, 7_000]);
    assert_eq!(r.verdict().winners, [false, true]);
}

#[test]
fn a_lead_of_1000_slows_down() {
    let mut r = referee(Mode::Handicap1000);
    scores(&mut r, 1.0, &[999, 0]);
    scores(&mut r, 2.0, &[1_999, 1_500]);
    assert_eq!(r.points(), [1_999, 1_500], "the lead was never 1000");
    scores(&mut r, 3.0, &[2_500, 1_500]);
    scores(&mut r, 4.0, &[3_500, 1_500]);
    assert_eq!(r.points(), [3_400, 1_500]);
    // The other one can be slowed down later as well.
    scores(&mut r, 5.0, &[3_500, 4_400]);
    scores(&mut r, 6.0, &[3_500, 5_400]);
    assert_eq!(r.points(), [3_400, 5_300]);
}

#[test]
fn regulator_and_jokers_give_something() {
    let last = Entrant {
        last: true,
        jokers: 4,
        ..Default::default()
    };
    let first = Entrant {
        jokers: 3,
        ..Default::default()
    };
    for (mode, points) in [
        (Mode::Regulator, 4_400),
        (Mode::Joker, 4_200),
        (Mode::Duel, 4_000),
    ] {
        let mut r = Referee::new(mode, &[last, first], 9, 1);
        scores(&mut r, 1.0, &[4_000, 4_100]);
        assert_eq!(r.points(), [points, 4_100], "{mode:?}");
        assert_eq!(r.verdict().unchanged, mode == Mode::Duel);
        scores(&mut r, 2.0, &[10_000, 4_100]);
        assert_eq!(r.points()[0], 10_000, "never more than a perfect song");
    }
}

#[test]
fn every_new_thousand_gives_one_mark() {
    let mut r = referee(Mode::ThousandMarks);
    scores(&mut r, 1.0, &[1_100, 1_000]);
    scores(&mut r, 2.0, &[1_900, 1_999]);
    assert_eq!(
        r.verdict().marks,
        Some(vec![1, 0]),
        "the second gets nothing"
    );
    scores(&mut r, 3.0, &[1_900, 4_000]);
    assert_eq!(r.verdict().marks, Some(vec![1, 3]));
    assert_eq!(r.verdict().winners, [false, true]);
    assert_eq!(r.verdict().scores, [1_900, 4_000]);
    assert_eq!(winners(Mode::ThousandMarks, [1_000, 1_000]), [true, true]);
    assert_eq!(winners(Mode::ThousandMarks, [999, 0]), [false, false]);
}

#[test]
fn scores_swap_by_the_time_of_the_song() {
    // The same song in pictures of different length.
    let swaps = |step_ms: f64| {
        let mut r = referee(Mode::ScoreSwap);
        let mut swaps = Vec::new();
        let mut now_ms = 0.0;
        let mut before = false;
        while now_ms <= 180_000.0 {
            scores(&mut r, now_ms, &[3_000, 1_000]);
            let swapped = r.points() == [1_000, 3_000];
            if swapped != before {
                swaps.push(now_ms);
                before = swapped;
            }
            now_ms += step_ms;
        }
        assert_eq!(r.points().iter().sum::<i64>(), 4_000);
        swaps
    };
    let (smooth, slow) = (swaps(5.0), swaps(20.0));
    assert!((4..=16).contains(&smooth.len()), "{smooth:?}");
    assert!(smooth.len().abs_diff(slow.len()) <= 1);
    for (a, b) in smooth.iter().zip(&slow) {
        assert!((a - b).abs() < 400.0, "{a} {b}");
    }
    assert!(smooth.windows(2).all(|w| w[1] - w[0] >= 11_900.0));
}

#[test]
fn swapped_points_go_on_from_the_new_score() {
    let mut r = referee(Mode::ScoreSwap);
    scores(&mut r, 0.0, &[3_000, 1_000]);
    scores(&mut r, 41_000.0, &[3_000, 1_000]);
    assert_eq!(r.points(), [1_000, 3_000]);
    scores(&mut r, 41_001.0, &[3_500, 1_000]);
    assert_eq!(r.points(), [1_500, 3_000]);
    assert_eq!(r.verdict().winners, [false, true]);
}

#[test]
fn the_microphone_goes_round_after_a_turn_of_lines() {
    let team = |members| Entrant {
        members,
        ..Default::default()
    };
    let mut r = Referee::new(Mode::TeamSinging, &[team(3), team(1)], 22, 1);
    let mut singers = Vec::new();
    for line in 0..22 {
        let (singer, next) = r.turn(0).unwrap();
        singers.push(singer);
        let left = 7 - line % 7;
        let soon = left <= 2 && line < 21;
        assert_eq!(next, soon.then_some(((singer + 1) % 3, left)), "{line}");
        assert_eq!(r.turn(1), Some((0, None)));
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
    }
    assert_eq!(
        singers,
        [vec![0; 7], vec![1; 7], vec![2; 7], vec![0; 1]].concat()
    );
    assert!(!r.verdict().unchanged, "several people sang it");
    // In a big team everybody has a turn, too, and every team has its own length.
    for (total, members, length) in [(22, 4, 5), (22, 3, 7), (30, 23, 2), (5, 4, 2), (0, 1, 2)] {
        assert_eq!(lines_per_turn(total, members), length);
    }
    let mut r = Referee::new(Mode::TeamSinging, &[team(10), team(2)], 40, 1);
    let mut turns = Vec::new();
    for _ in 0..40 {
        turns.push([0, 1].map(|team| r.turn(team).unwrap().0));
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
    }
    let of = |member| turns.iter().filter(|turn| turn[0] == member).count();
    assert!((0..10).all(|member| of(member) == 4));
    assert_eq!(turns.iter().filter(|turn| turn[1] == 0).count(), 21);
    assert_eq!(referee(Mode::Duel).turn(0), None);
}

#[test]
fn moments_are_shown_for_a_while() {
    let mut r = referee(Mode::ThousandMarks);
    scores(&mut r, 0.0, &[1_000, 0]);
    scores(&mut r, 1_900.0, &[1_000, 0]);
    assert_eq!(r.moments().count(), 1);
    scores(&mut r, 2_100.0, &[1_000, 0]);
    assert_eq!(r.moments().count(), 0);
}

#[test]
fn the_handicap_takes_from_the_better_one() {
    assert_eq!(handicap(&[None, Some(9_000.0)]), [1.0, 1.0]);
    let factors = handicap(&[Some(8_000.0), Some(4_500.0)]);
    assert!((factors[0] - 0.8).abs() < 1e-9);
    assert_eq!(factors[1], 1.0);
    let entrants = [factors[0], factors[1]].map(|handicap| Entrant {
        handicap,
        ..Default::default()
    });
    let mut r = Referee::new(Mode::Duel, &entrants, 9, 1);
    scores(&mut r, 1.0, &[5_000, 4_100]);
    assert_eq!(r.points(), [4_000, 4_100]);
    assert_eq!(r.verdict().winners, [false, true]);
    assert!(!r.verdict().unchanged);
}

#[test]
fn every_mode_comes_once_before_one_comes_again() {
    let modes = Mode::standard_selection();
    for seed in 0..50 {
        let drawn = draw_modes(&modes, 0, 60, seed);
        for set in drawn.chunks(modes.len()) {
            assert_eq!(set.iter().collect::<HashSet<_>>().len(), set.len());
        }
        assert!(drawn.windows(2).all(|w| w[0] != w[1]));
        assert_eq!(drawn, draw_modes(&modes, 0, 60, seed));
    }
    assert_ne!(draw_modes(&modes, 0, 15, 1), draw_modes(&modes, 0, 15, 2));
    assert_eq!(draw_modes(&[], 0, 3, 1), [Mode::Duel; 3]);
    assert_eq!(draw_modes(&[Mode::Blind], 0, 3, 1), [Mode::Blind; 3]);
}

#[test]
fn normal_duels_get_their_share() {
    let modes = [Mode::Blind, Mode::Lead500, Mode::Joker, Mode::ScoreSwap];
    for (share, duels) in [(0, 0), (50, 80), (75, 120), (100, 160)] {
        let drawn = draw_modes(&modes, share, 160, 3);
        let count = drawn.iter().filter(|m| **m == Mode::Duel).count();
        assert_eq!(count, duels, "{share}%");
    }
}

#[test]
fn a_short_contest_has_the_chosen_share_of_duels() {
    let is_duel = |m: &&Mode| **m == Mode::Duel;
    for modes in [Mode::standard_selection(), vec![Mode::Blind]] {
        for (count, share) in [(10, 10), (10, 50), (10, 70), (10, 90), (20, 80), (5, 40)] {
            let wanted = count * share / 100;
            let mut first = HashSet::new();
            for seed in 0..300 {
                let drawn = draw_modes(&modes, share as i64, count, seed);
                assert_eq!(drawn.len(), count);
                assert_eq!(drawn.iter().filter(is_duel).count(), wanted, "{share}%");
                // Only as many others in a row as cannot be avoided.
                let again = drawn.windows(2).filter(|w| w[0] == w[1]);
                let again = again.filter(|w| w[0] != Mode::Duel).count();
                let most = match modes.len() {
                    1 => (count - wanted).saturating_sub(wanted + 1),
                    _ => 0,
                };
                assert!(again <= most, "{share}%: {drawn:?}");
                let others: Vec<_> = drawn.iter().filter(|m| !is_duel(m)).collect();
                let set = modes.iter().filter(|m| !is_duel(m)).count();
                for set in others.chunks(set) {
                    assert_eq!(set.iter().collect::<HashSet<_>>().len(), set.len());
                }
                first.insert(drawn[0]);
            }
            let mixed = modes.len() > 1 || wanted >= count - wanted;
            assert_eq!(first.contains(&Mode::Duel), mixed, "{share}%");
        }
    }
}

#[test]
fn only_modes_that_can_be_played_are_offered() {
    let usual = Conditions {
        singers: 2,
        team_size: 1,
        jokers: 5,
        medley_songs: 5,
        table: true,
    };
    let count = |with| Mode::ALL.iter().filter(|m| m.playable(with)).count();
    for singers in 2..=6 {
        assert_eq!(count(Conditions { singers, ..usual }), 38, "{singers}");
    }
    assert_eq!(
        count(Conditions {
            team_size: 2,
            ..usual
        }),
        39
    );
    assert_eq!(count(Conditions { jokers: 3, ..usual }), 37);
    assert_eq!(
        count(Conditions {
            medley_songs: 4,
            ..usual
        }),
        31
    );
    for singers in [0, 1, 7] {
        assert_eq!(count(Conditions { singers, ..usual }), 0, "{singers}");
    }
}

#[test]
fn a_mode_says_why_it_cannot_be_offered() {
    let nothing = Conditions {
        singers: 2,
        team_size: 1,
        jokers: 3,
        medley_songs: 4,
        table: false,
    };
    let songs = Obstacle::Songs {
        needed: 5,
        found: 4,
    };
    for mode in Mode::ALL {
        let expected = match mode {
            Mode::TeamSinging => Some(Obstacle::Team),
            Mode::Joker => Some(Obstacle::Jokers),
            Mode::Regulator => Some(Obstacle::Table),
            _ if mode.medley().is_some() => Some(songs),
            _ => None,
        };
        assert_eq!(mode.obstacle(nothing), expected, "{mode:?}");
        let alone = Conditions {
            singers: 1,
            ..nothing
        };
        assert_eq!(mode.obstacle(alone), Some(Obstacle::Singers));
    }
}

#[test]
fn added_rounds_go_on_with_the_modes_that_are_left() {
    let modes = Mode::standard_selection();
    for seed in 0..50 {
        let count = seed as usize % 19;
        let (mut drawn, mut bag) = deal_modes(&modes, 0, count, seed);
        assert_eq!(bag.len(), (19 - count) % 19, "the rest of the set");
        let mut rng = seeded(seed);
        while drawn.len() < 57 {
            let last = drawn.last().copied();
            drawn.push(another_mode(&modes, 0, &mut bag, last, &mut rng));
        }
        for set in drawn.chunks(19) {
            assert_eq!(set.iter().collect::<HashSet<_>>().len(), 19);
        }
        assert!(drawn.windows(2).all(|w| w[0] != w[1]));
        // What cannot be played any more leaves the bag, too.
        let mut bag = vec![Mode::Medley; 3];
        let next = another_mode(&[Mode::Blind], 0, &mut bag, None, &mut rng);
        assert_eq!((next, bag.len()), (Mode::Blind, 0));
    }
    let mut rng = seeded(1);
    let mut added = |modes: &[Mode], share| -> Vec<Mode> {
        let mut bag = Vec::new();
        let mut one = |_| another_mode(modes, share, &mut bag, None, &mut rng);
        (0..400).map(&mut one).collect()
    };
    assert_eq!(added(&[], 0), [Mode::Duel; 400]);
    assert_eq!(added(&modes, 100), [Mode::Duel; 400]);
    let half = added(&[Mode::Blind], 50);
    let duels = half.iter().filter(|mode| **mode == Mode::Duel).count();
    assert!((150..250).contains(&duels), "{duels}");
}

/// The list locks the same modes that a contest leaves out.
#[test]
fn a_medley_says_how_many_songs_it_needs() {
    let locked = |songs| -> Vec<Mode> {
        let lacking = |m: &Mode| m.songs_needed(songs).is_some();
        Mode::ALL.into_iter().filter(lacking).collect()
    };
    let medleys: Vec<_> = Mode::ALL
        .into_iter()
        .filter(|m| m.medley().is_some())
        .collect();
    assert_eq!(medleys.len(), 7);
    assert_eq!((locked(0), locked(4)), (medleys.clone(), medleys));
    assert_eq!(Mode::Medley.songs_needed(4), Some(5));
    assert!(locked(5).is_empty() && locked(usize::MAX).is_empty());
}

/// The ink follows the lead only when everybody has finished the same line.
#[test]
fn ink_runs_over_the_notes_of_whoever_leads() {
    let mut r = referee(Mode::BlindInLead);
    assert_eq!(r.inked(), None, "at first nobody leads");
    let finish = |r: &mut Referee, scores: &[i64], lines: &[(usize, f64)]| {
        r.update(Progress {
            now_ms: 0.0,
            scores,
            lines,
        });
        r.inked()
    };
    assert_eq!(finish(&mut r, &[500, 400], &[]), None, "within the line");
    assert_eq!(finish(&mut r, &[500, 400], &[(0, 1.0)]), None);
    assert_eq!(finish(&mut r, &[500, 400], &[(1, 1.0)]), Some(0));
    assert_eq!(finish(&mut r, &[500, 900], &[]), Some(0));
    let both = [(0, 1.0), (1, 1.0)];
    assert_eq!(finish(&mut r, &[500, 900], &both), Some(1));
    assert_eq!(finish(&mut r, &[900, 900], &both), None, "nobody leads");
    // The same scores in another mode leave everybody the notes.
    let mut duel = referee(Mode::Duel);
    assert_eq!(finish(&mut duel, &[500, 400], &both), None);
    assert!(
        r.verdict().unchanged,
        "the points are those of a normal duel"
    );
}

#[test]
fn the_lead_of_a_medley_goes_on_in_its_next_song() {
    let mut r = referee(Mode::MedleyBlindInLead).after([4_000, 5_000]);
    assert_eq!(r.inked(), Some(1), "from the first note on");
    let both = [(0, 1.0), (1, 1.0)];
    for (scores, inked) in [
        ([900, 0], Some(1)),
        ([1_000, 0], None),
        ([1_100, 0], Some(0)),
    ] {
        r.update(Progress {
            now_ms: 0.0,
            scores: &scores,
            lines: &both,
        });
        assert_eq!(r.inked(), inked, "{scores:?}");
    }
    assert_eq!(
        r.verdict().scores,
        [1_100, 0],
        "every song has its own points"
    );
}

/// How the first singer did against the second one, by the rules of the Challenge.
fn duel(mode: Mode, scores: [i64; 2]) -> Versus {
    Verdict::of_scores(mode, &scores).versus(0, 1, DRAW_MARGIN, false)
}

/// Points of everybody in a round: 2 for a pair that is won, 1 for a draw.
fn tally(verdict: &Verdict, by_score: bool) -> Vec<i64> {
    let singers = || 0..verdict.scores.len();
    let of = |own: usize, other: usize| match verdict.versus(own, other, DRAW_MARGIN, by_score) {
        Versus::Beats => 2,
        Versus::Draw => 1,
        Versus::Loses | Versus::Neither => 0,
    };
    let points = |own: usize| singers().filter(|&i| i != own).map(|i| of(own, i)).sum();
    singers().map(points).collect()
}

#[test]
fn less_than_50_points_are_a_draw() {
    for (other, expected) in [
        (5_000, Versus::Draw),
        (4_951, Versus::Draw),
        (4_950, Versus::Beats),
        (5_049, Versus::Draw),
        (5_050, Versus::Loses),
    ] {
        assert_eq!(duel(Mode::Duel, [5_000, other]), expected, "{other}");
    }
    // Without a margin every point counts, and only equal scores draw.
    let verdict = Verdict::of_scores(Mode::Blind, &[5_001, 5_000, 5_000]);
    assert_eq!(verdict.versus(0, 1, 0, false), Versus::Beats);
    assert_eq!(verdict.versus(2, 0, 0, false), Versus::Loses);
    assert_eq!(verdict.versus(1, 2, 0, false), Versus::Draw);
    // Everybody is compared with everybody: the first one beats only the third.
    let close = Verdict::of_scores(Mode::Duel, &[5_000, 4_960, 4_920]);
    assert_eq!(tally(&close, false), [3, 2, 1]);
}

#[test]
fn whoever_does_not_fulfill_the_rule_has_lost() {
    use Versus::{Beats, Draw, Loses, Neither};
    for (mode, scores, expected) in [
        // One point more, and only one of them has made it.
        (Mode::AtLeast5000, [5_000, 4_999], Beats),
        (Mode::AtLeast5000, [4_999, 3_000], Neither),
        (Mode::AtLeast5000, [5_020, 5_000], Draw),
        (Mode::AtLeast5000, [5_000, 6_000], Loses),
        (Mode::AtMost3000, [3_001, 10], Loses),
        (Mode::AtMost3000, [2_990, 2_950], Draw),
        (Mode::AtMost3000, [0, 3_001], Neither),
        // All who made it draw.
        (Mode::Secret5000, [9_000, 5_000], Draw),
        (Mode::Reach7000, [7_000, 6_999], Beats),
        (Mode::Reach7000, [6_999, 0], Neither),
        // Who was first counts, not by how much.
        (Mode::FirstTo5000, [5_010, 5_000], Beats),
        (Mode::BlindTo5000, [5_000, 5_000], Draw),
        (Mode::UnscoredTo5000, [4_900, 4_000], Neither),
        (Mode::WinBy500, [3_000, 2_500], Beats),
        (Mode::WinBy500, [2_501, 3_000], Neither),
        (Mode::WinBy500, [3_000, 3_000], Neither),
    ] {
        assert_eq!(duel(mode, scores), expected, "{mode:?} {scores:?}");
    }
    // If the score decides, only the scores are compared.
    for mode in [Mode::Secret5000, Mode::WinBy500, Mode::AtMost3000] {
        let versus = |scores| Verdict::of_scores(mode, scores).versus(0, 1, DRAW_MARGIN, true);
        assert_eq!(versus(&[4_000, 3_950]), Beats, "{mode:?}");
        assert_eq!(versus(&[4_000, 3_951]), Draw, "{mode:?}");
    }
}

#[test]
fn win_by_500_is_judged_by_pairs() {
    let verdict = Verdict::of_scores(Mode::WinBy500, &[6_000, 5_800, 5_000]);
    assert!(verdict.nobody_won(), "nobody leads everybody by enough");
    assert_eq!(verdict.versus(0, 1, DRAW_MARGIN, false), Versus::Neither);
    assert_eq!(verdict.versus(0, 2, DRAW_MARGIN, false), Versus::Beats);
    assert_eq!(verdict.versus(2, 1, DRAW_MARGIN, false), Versus::Loses);
    assert_eq!(tally(&verdict, false), [2, 2, 0]);
}

#[test]
fn hits_marks_and_the_bar_know_no_margin() {
    let mut r = referee(Mode::PitchPerfect);
    for _ in 0..200 {
        lines(&mut r, &[(0, 1.0), (1, 1.0)]);
    }
    for _ in 0..20 {
        lines(&mut r, &[(0, 1.0)]);
    }
    let verdict = r.verdict();
    assert_eq!(verdict.scores[0], verdict.scores[1], "both have the most");
    assert_eq!(verdict.versus(0, 1, DRAW_MARGIN, false), Versus::Beats);
    assert_eq!(verdict.versus(0, 1, DRAW_MARGIN, true), Versus::Draw);

    let mut r = referee(Mode::LineBonus);
    lines(&mut r, &[(0, 0.2), (1, 0.9)]);
    let verdict = r.verdict();
    assert_eq!(verdict.versus(1, 0, DRAW_MARGIN, false), Versus::Beats);

    let mut r = referee(Mode::ThousandMarks);
    scores(&mut r, 1.0, &[3_000, 2_999]);
    let verdict = r.verdict();
    assert_eq!(verdict.strengths, [Some(3), None]);
    assert_eq!(verdict.versus(0, 1, DRAW_MARGIN, false), Versus::Beats);
}

/// A song with `count` singers of whom the first ones are better, and sometimes equal.
fn sung(mode: Mode, count: usize, seed: u64) -> Verdict {
    let entrants: Vec<_> = (0..count)
        .map(|i| Entrant {
            jokers: i,
            last: i + 1 == count,
            handicap: 1.0,
            members: 2,
        })
        .collect();
    const LINES: usize = 30;
    let mut rng = seeded(seed);
    let talents: Vec<f64> = (0..count)
        .map(|_| 0.4 + 0.2 * rng.below(4) as f64)
        .collect();
    let mut referee = Referee::new(mode, &entrants, LINES, seed);
    let mut sums = vec![0.0; count];
    for line in 0..LINES {
        let shares: Vec<_> = talents
            .iter()
            .map(|talent| (talent + rng.uniform(-0.2, 0.2)).clamp(0.0, 1.0))
            .collect();
        for (sum, share) in sums.iter_mut().zip(&shares) {
            *sum += share * MAX_POINTS / LINES as f64;
        }
        let scores: Vec<_> = sums.iter().map(|sum: &f64| sum.round() as i64).collect();
        let lines: Vec<_> = shares.into_iter().enumerate().collect();
        referee.update(Progress {
            now_ms: line as f64 * 4_000.0,
            scores: &scores,
            lines: &lines,
        });
    }
    referee.verdict()
}

#[test]
fn every_mode_judges_two_to_six_singers() {
    let mirrored = |versus| match versus {
        Versus::Beats => Versus::Loses,
        Versus::Loses => Versus::Beats,
        same => same,
    };
    for mode in Mode::ALL {
        for count in 2..=6 {
            for seed in 0..40 {
                let verdict = sung(mode, count, seed);
                let case = format!("{mode:?}, {count} singers, seed {seed}");
                for length in [
                    verdict.winners.len(),
                    verdict.ranks.len(),
                    verdict.scores.len(),
                    verdict.strengths.len(),
                    verdict.marks.as_ref().map_or(count, Vec::len),
                ] {
                    assert_eq!(length, count, "{case}");
                }
                for a in 0..count {
                    let fulfills = verdict.strengths[a].is_some();
                    assert!(fulfills || !verdict.winners[a], "{case}");
                    for b in (0..count).filter(|&b| b != a) {
                        for by_score in [false, true] {
                            let own = verdict.versus(a, b, DRAW_MARGIN, by_score);
                            let other = verdict.versus(b, a, DRAW_MARGIN, by_score);
                            assert_eq!(own, mirrored(other), "{case}");
                            assert!(!by_score || own != Versus::Neither, "{case}");
                        }
                        // Whoever wins the round loses to nobody in it.
                        let own = verdict.versus(a, b, DRAW_MARGIN, false);
                        assert!(!verdict.winners[a] || own != Versus::Loses, "{case}");
                    }
                }
            }
        }
    }
}

#[test]
fn points_do_not_decide_where_something_else_is_counted() {
    let others: Vec<_> = Mode::ALL
        .into_iter()
        .filter(|mode| !mode.decided_by_points())
        .collect();
    let expected = [
        Mode::FirstTo5000,
        Mode::BlindTo5000,
        Mode::UnscoredTo5000,
        Mode::Secret5000,
        Mode::Reach7000,
        Mode::PitchPerfect,
        Mode::BattleLines,
        Mode::LineBonus,
        Mode::ThousandMarks,
    ];
    assert_eq!(others, expected);
}
