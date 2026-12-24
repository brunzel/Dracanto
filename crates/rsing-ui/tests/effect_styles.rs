use rsing_ui::{feedback::*, motion::MotionPolicy};
#[test]
fn tiers_and_four_player_budget() {
    let mut events = Vec::new();
    for (kind, streak, count, duration) in [
        (HitKind::Hit, 1, 6, 240.),
        (HitKind::Perfect, 2, 16, 420.),
        (HitKind::Golden, 3, 24, 650.),
        (HitKind::Streak, 10, 24, 750.),
        (HitKind::Streak, 30, 32, 900.),
        (HitKind::Streak, 50, 40, 1000.),
        (HitKind::Streak, 60, 40, 1000.),
    ] {
        let e = HitEvent {
            player: 0,
            note: 0,
            pitch: 0.,
            kind,
            streak,
            coverage: 1.,
            age_ms: 0.,
            animated: true,
        };
        let style = effect_style(&e, MotionPolicy::default());
        assert_eq!((style.particles, style.duration_ms), (count, duration));
    }
    for player in 0..4 {
        for note in 0..2 {
            events.push(HitEvent {
                player,
                note,
                pitch: 0.,
                kind: HitKind::Streak,
                streak: 50,
                coverage: 1.,
                age_ms: 0.,
                animated: true,
            });
        }
    }
    let q = particle_quotas(&events, MotionPolicy::default());
    assert_eq!(q.iter().sum::<usize>(), 192);
    for player in 0..4 {
        assert_eq!(q[player * 2..player * 2 + 2].iter().sum::<usize>(), 48);
    }
}

#[test]
fn reduced_keeps_announcements_but_consumes_particle_cues() {
    let mut f = PerformanceFeedback::default();
    let sung = Sung {
        note: 0,
        pitch: 0.,
        hit: true,
        coverage: 1.,
        golden: true,
        long: false,
    };
    f.observe(0, sung);
    f.reduce_motion(&[5000]);
    assert_eq!(f.events().len(), 1);
    assert_eq!(f.displayed_scores[0], 5000.);
    assert_eq!(
        effect_style(&f.events()[0], MotionPolicy::default()).particles,
        0
    );
    f.advance(1100., &[5000]);
    assert!(f.events().is_empty());
}
