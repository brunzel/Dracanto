use rsing_library::MotionMode;
use rsing_render::DrawList;
use rsing_ui::{motion::*, stage::*};
#[test]
fn musical_phase_uses_audio_quarter_beats() {
    assert_eq!(musical_phase(250., 120., 250.), Some(0.));
    assert_eq!(musical_phase(500., 120., 250.), Some(0.5));
    assert_eq!(musical_phase(750., 120., 250.), Some(0.));
    for bpm in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(musical_phase(250., bpm, 0.), None);
    }
}
#[test]
fn stage_modes_caps_and_determinism() {
    let f = StageFrame {
        time_ms: 0.,
        opening_ms: None,
        role: StageRole::Menu,
        policy: MotionPolicy::default(),
        song: None,
    };
    let mut a = DrawList::new();
    let mut b = DrawList::new();
    draw_stage(&mut a, f, 1280., 720.);
    draw_stage(
        &mut b,
        StageFrame {
            time_ms: 2000.,
            ..f
        },
        1280.,
        720.,
    );
    assert_eq!(a.items.len(), 2);
    assert_ne!(a.items[0].aux, b.items[0].aux);
    assert!(a.items.iter().all(|i| i.color[3] <= 0.18));
    let light = |list: &DrawList| list.items.iter().map(|i| i.color).collect::<Vec<_>>();
    assert_eq!(
        light(&a),
        light(&b),
        "the beams move, but they do not flicker"
    );
    let reduced = StageFrame {
        policy: MotionPolicy {
            mode: MotionMode::Reduced,
        },
        ..f
    };
    a.clear();
    b.clear();
    draw_stage(&mut a, reduced, 1280., 720.);
    draw_stage(
        &mut b,
        StageFrame {
            time_ms: 2000.,
            ..reduced
        },
        1280.,
        720.,
    );
    assert_eq!(a.items[0].aux, b.items[0].aux);
}
#[test]
fn reduced_collage_freezes_geometry_but_rotates_media() {
    set_policy(MotionPolicy {
        mode: MotionMode::Reduced,
    });
    let mut model = rsing_ui::collage::CollageModel::new(5, 2, 1, 0.);
    model.tick(0., 16., 1280., 720., 1000.);
    let before = model.slots.clone();
    let actions = model.tick(1001., 100., 1280., 720., 1000.);
    assert!(!actions.is_empty());
    assert_eq!(before[0].bubble, model.slots[0].bubble);
    set_policy(MotionPolicy::default());
}

#[test]
fn reduced_challenge_artwork_has_no_reveal_offset() {
    let normal = MotionPolicy::default();
    let reduced = MotionPolicy {
        mode: MotionMode::Reduced,
    };
    set_policy(reduced);
    assert_eq!(
        rsing_ui::challenge_screen::song_cover_bounds(1280., 720., 0.),
        rsing_ui::challenge_screen::song_cover_bounds(1280., 720., 1000.)
    );
    set_policy(normal);
}
