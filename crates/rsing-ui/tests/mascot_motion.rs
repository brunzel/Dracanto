use rsing_library::MotionMode;
use rsing_ui::{
    mascot::{Antic, Context, Mascot},
    AppState,
};
#[test]
fn results_wait_and_reduced_consumes() {
    let mut m = Mascot::new(4);
    let mut c = Context {
        result_score: Some(9500),
        ..Context::default()
    };
    m.tick_context(AppState::Results, 0.1, false, c);
    assert!(m.visit.is_none());
    c.results_ready = true;
    m.tick_context(AppState::Results, 0.1, false, c);
    assert_eq!(m.visit.unwrap().antic, Antic::Jump);
    c.motion_mode = MotionMode::Reduced;
    m.tick_context(AppState::Results, 0.1, false, c);
    assert!(m.visit.is_none());
    c.motion_mode = MotionMode::Normal;
    m.tick_context(AppState::Results, 0.1, false, c);
    assert!(m.visit.is_none());
}
