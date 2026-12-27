use rsing_scoring::ScoreParts;
use rsing_ui::{
    carousel_motion::CarouselMotion, countdown_motion::CountdownMotion, motion::*,
    results_motion::ResultsMotion, MAX_PLAYERS,
};
const NORMAL: MotionPolicy = MotionPolicy {
    mode: rsing_library::MotionMode::Normal,
};
const REDUCED: MotionPolicy = MotionPolicy {
    mode: rsing_library::MotionMode::Reduced,
};
const PERFECT: ScoreParts = ScoreParts {
    notes: 7000,
    golden: 2000,
    line_bonus: 1000,
};
fn results_at(rows: &[ScoreParts], ms: f64) -> ResultsMotion {
    let mut m = ResultsMotion::open(rows);
    m.advance(ms);
    m
}

#[test]
fn results_count_part_by_part_and_decide_after_a_pause() {
    let at = |ms| results_at(&[PERFECT], ms);
    assert_eq!(at(500.).score(&PERFECT, NORMAL), 0);
    // Half of the count belongs to the notes, then come the golden ones.
    assert_eq!(at(1750.).counted(NORMAL), [1., 0., 0.]);
    assert_eq!(at(1750.).score(&PERFECT, NORMAL), 7000);
    assert_eq!(at(2450.).score(&PERFECT, NORMAL), 9000);
    assert_eq!(at(3000.).score(&PERFECT, NORMAL), 10_000);
    let mut last = 0;
    for ms in (0..3000).step_by(16) {
        let score = at(ms as f64).score(&PERFECT, NORMAL);
        assert!(score >= last);
        last = score;
    }
    // The lights go down, and nobody knows yet who won.
    assert_eq!(at(2900.).suspense(NORMAL), 0.);
    assert_eq!(at(3400.).suspense(NORMAL), 1.);
    assert!(!at(3699.).decided(NORMAL));
    assert!(at(3700.).decided(NORMAL));
    assert_eq!(at(3700.).celebration_age_ms(NORMAL), Some(0.));
    assert_eq!(at(3950.).suspense(NORMAL), 0.);
    assert_eq!(at(4400.).celebration_age_ms(NORMAL), None);
    assert!(at(3700. + 899.).wave(NORMAL).is_some());
    assert_eq!(at(3700. + 900.).wave(NORMAL), None);
    assert!(!at(4199.).reveal_complete(NORMAL));
    assert!(at(4200.).reveal_complete(NORMAL));
    assert_eq!(at(3999.).buttons(NORMAL), 0.);
    assert_eq!(at(4200.).buttons(NORMAL), 1.);
}

#[test]
fn a_part_nobody_scored_in_takes_no_time() {
    let plain = ScoreParts {
        notes: 800,
        ..Default::default()
    };
    let m = results_at(&[plain, Default::default()], 2400.);
    assert!(m.counted(NORMAL)[0] < 1.);
    assert_eq!(m.counted(NORMAL)[1..], [0., 0.]);
}

#[test]
fn stars_light_up_exactly_when_the_count_passes_them() {
    for threshold in [1, 2500, 5000, 7000, 7001, 9000, 9600, 10_000] {
        let mut lit = None;
        for ms in 0..3010 {
            let m = results_at(&[PERFECT], ms as f64);
            let passed = m.passed_ms(&PERFECT, threshold, NORMAL).is_some();
            let shown = m.score(&PERFECT, NORMAL) >= threshold;
            assert_eq!(passed, shown, "{threshold} at {ms} ms");
            lit = lit.or(passed.then_some(ms));
        }
        assert!(lit.is_some(), "{threshold}");
    }
    let weak = ScoreParts {
        notes: 2400,
        ..Default::default()
    };
    let end = results_at(&[weak], 5000.);
    assert_eq!(end.passed_ms(&weak, 2500, NORMAL), None);
    assert!(end.passed_ms(&weak, 1, NORMAL).is_some());
}

#[test]
fn a_round_without_points_is_over_quickly() {
    let m = |ms| results_at(&[ScoreParts::default(); 2], ms);
    assert!(!m(600.).decided(NORMAL));
    assert!(m(700.).decided(NORMAL));
    assert!(m(1000.).reveal_complete(NORMAL));
    assert!((0..1000).all(|ms| m(ms as f64).suspense(NORMAL) == 0.));
    assert_eq!(m(5000.).passed_ms(&ScoreParts::default(), 1, NORMAL), None);
}

#[test]
fn the_first_press_completes_the_reveal_and_the_next_one_acts() {
    let mut m = ResultsMotion::open(&[PERFECT]);
    // Still meant for the song.
    m.advance(299.);
    assert!(!m.press(NORMAL));
    assert!(!m.reveal_complete(NORMAL));
    m.advance(1.);
    assert!(!m.press(NORMAL));
    assert!(m.reveal_complete(NORMAL));
    assert_eq!(m.score(&PERFECT, NORMAL), 10_000);
    assert_eq!(m.passed_ms(&PERFECT, 9000, NORMAL), Some(f64::INFINITY));
    // Whoever did not want to wait gets no fireworks either.
    assert_eq!(m.celebration_age_ms(NORMAL), None);
    assert_eq!(m.wave(NORMAL), None);
    assert!(m.press(NORMAL));
    // A press together with the verdict must not close it unseen.
    let mut m = results_at(&[PERFECT], 3710.);
    assert!(!m.press(NORMAL));
    assert!(m.press(NORMAL));
    assert!(results_at(&[PERFECT], 4200.).press(NORMAL));
}

#[test]
fn reduced_motion_shows_everything_and_needs_one_press() {
    let mut m = ResultsMotion::open(&[PERFECT]);
    assert_eq!(m.score(&PERFECT, REDUCED), 10_000);
    assert_eq!(m.card_pose(3, REDUCED), MotionPose::default());
    assert!(m.decided(REDUCED));
    assert_eq!(m.buttons(REDUCED), 1.);
    assert_eq!(m.course(REDUCED), 1.);
    assert_eq!(m.verdict(REDUCED), 1.);
    assert_eq!(m.suspense(REDUCED), 0.);
    assert_eq!(m.celebration_age_ms(REDUCED), None);
    assert_eq!(m.passed_ms(&PERFECT, 9000, REDUCED), Some(f64::INFINITY));
    // Escape, Right, Enter from the end of the song.
    m.advance(500.);
    assert!(!m.press(REDUCED));
    m.advance(100.);
    assert!(m.press(REDUCED));
}

#[test]
fn carousel_settles_once_and_retargets() {
    let mut m = CarouselMotion::default();
    m.select(1, 0);
    m.advance(90., 0.001, MotionPolicy::default());
    assert_eq!(m.arrival_age_ms(), Some(0.));
    m.advance(230., 0., MotionPolicy::default());
    assert_eq!(m.arrival_age_ms(), None);
    m.advance(90., 0., MotionPolicy::default());
    assert_eq!(m.arrival_age_ms(), None);
    m.select(2, 1);
    m.advance(50., 0., MotionPolicy::default());
    m.advance(50., 1., MotionPolicy::default());
    assert_eq!(m.arrival_age_ms(), None);
    // While songs fly past, a title is complete from its first frame.
    let policy = MotionPolicy::default();
    m.select(3, 2);
    assert_eq!(m.metadata_pose(true, policy).alpha, 0.);
    m.show_at_once();
    assert_eq!(m.metadata_pose(true, policy).alpha, 1.);
    assert_eq!(m.metadata_pose(false, policy).alpha, 0.);
}
#[test]
fn countdown_observes_semantic_time_and_actual_start() {
    let mut m = CountdownMotion::default();
    m.observe(Some(3000.), None);
    m.advance(100.);
    m.observe(Some(3000.), None);
    assert_eq!(m.wave_age_ms(), Some(100.));
    m.observe(Some(1000.), None);
    assert_eq!(m.wave_age_ms(), Some(0.));
    m.observe(None, Some(5));
    assert_eq!(m.opening_age_ms(), Some(0.));
    m.advance(250.);
    m.observe(None, Some(5));
    assert_eq!(m.opening_age_ms(), None);
    m.clear();
    assert_eq!(m.wave_age_ms(), None);
}

#[test]
fn repeated_sessions_keep_effect_state_bounded() {
    use rsing_ui::feedback::*;
    let sung = |note| Sung {
        note,
        pitch: 0.,
        hit: true,
        coverage: 1.,
        golden: true,
        long: false,
    };
    for _ in 0..100 {
        let mut result = ResultsMotion::open(&[PERFECT]);
        let mut feedback = PerformanceFeedback::default();
        for note in 0..100 {
            for player in 0..MAX_PLAYERS {
                feedback.observe(player, sung(note));
                assert!(feedback.events().len() <= MAX_EVENTS);
            }
        }
        let quotas = particle_quotas(feedback.events(), MotionPolicy::default());
        assert!(quotas.iter().sum::<usize>() <= 192);
        feedback.settle(&[10000; MAX_PLAYERS]);
        feedback.observe(0, sung(99));
        assert!(feedback.events().is_empty());
        assert_eq!(feedback.displayed_scores, [10000.; MAX_PLAYERS]);
        result.advance(f64::MAX);
        assert_eq!(result.celebration_age_ms(NORMAL), None);
        assert!(result.reveal_complete(NORMAL));
    }
}
