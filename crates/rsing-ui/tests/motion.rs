use rsing_library::MotionMode;
use rsing_render::{Color, DrawList, Rect};
use rsing_ui::motion::*;
use rsing_ui::pointer::Action;
#[test]
fn motion_clock_and_interruptions() {
    let mut clock = MotionClock::default();
    for dt in [-1., f64::NAN, f64::INFINITY] {
        assert_eq!(clock.advance(dt, false), 0.);
    }
    assert_eq!(clock.advance(500., false), 100.);
    assert_eq!(clock.advance(50., true), 0.);
    assert_eq!(clock.now_ms(), 100.);
    let mut entry = ScreenMotion::default();
    entry.enter(EntryKind::Forward, 1);
    assert_eq!(entry.pose(0, MotionPolicy::default()).offset, [18., 0.]);
    assert!(entry.pose(0, MotionPolicy::default()).alpha >= 0.65);
    entry.advance(355.);
    assert_eq!(entry.pose(99, MotionPolicy::default()).offset, [0., 0.]);
}
fn row(index: usize) -> FocusTarget {
    FocusTarget {
        action: Action::Menu(index),
        rect: Rect::new(10., index as f32 * 40., 100., 30.),
        radius: 15.,
        revision: 0,
    }
}
fn reduced() -> MotionPolicy {
    MotionPolicy {
        mode: MotionMode::Reduced,
    }
}
#[test]
fn focus_rings_stay_on_their_controls() {
    let mut m = ControlMotion::default();
    let normal = MotionPolicy::default();
    m.focus(Some(row(0)));
    m.advance(0., normal);
    assert!(m.focus_amount(Action::Menu(0)) > 0.6, "visible at once");
    m.advance(140., normal);
    assert_eq!(m.focus_amount(Action::Menu(0)), 1.);
    // The focus moves at once; only its appearance takes time.
    m.focus(Some(row(1)));
    assert!(m.is_focused(Action::Menu(1)));
    m.advance(50., normal);
    let rings: Vec<_> = m.rings().collect();
    assert_eq!(rings.len(), 2);
    for (ring, amount) in rings {
        let Action::Menu(i) = ring.action else {
            unreachable!()
        };
        assert_eq!(ring.rect, row(i).rect, "no ring between two controls");
        assert!(amount > 0. && amount < 1.);
    }
    // Returning continues the fading ring instead of starting again.
    let fading = m.focus_amount(Action::Menu(0));
    m.focus(Some(row(0)));
    assert_eq!(m.focus_amount(Action::Menu(0)), fading);
    m.advance(140., normal);
    assert_eq!(m.rings().count(), 1);
    // A control that moves keeps its ring without a new entrance.
    let mut moved = row(0);
    moved.rect.y += 7.;
    m.focus(Some(moved));
    let (ring, amount) = m.rings().next().unwrap();
    assert_eq!((ring.rect.y, amount), (7., 1.));
    // Running through a long list stays bounded and ends with one ring.
    for i in 0..50 {
        m.focus(Some(row(i)));
        m.advance(1., normal);
        assert!(m.rings().count() <= 6);
    }
    m.advance(140., normal);
    assert_eq!(m.rings().count(), 1);
    m.focus(Some(row(1)));
    m.advance(0., reduced());
    assert_eq!(m.rings().count(), 1);
    assert_eq!(m.focus_amount(Action::Menu(1)), 1.);
    m.focus(None);
    m.advance(110., normal);
    assert_eq!(m.rings().count(), 0);
}
#[test]
fn press_follows_the_button_and_keys_give_a_short_pulse() {
    let mut m = ControlMotion::default();
    let normal = MotionPolicy::default();
    let action = Action::Menu(2);
    m.hold(Some(action));
    m.advance(25., normal);
    let begun = m.press_amount(action);
    assert!(begun > 0. && begun < 1.);
    m.advance(500., normal);
    assert_eq!(m.press_amount(action), 1., "stays down while held");
    assert_eq!(m.press_amount(Action::Menu(1)), 0.);
    m.hold(None);
    m.advance(65., normal);
    assert!(m.press_amount(action) > 0.);
    m.advance(65., normal);
    assert_eq!(m.pressed(), None);
    m.activate(action);
    assert_eq!(m.press_amount(action), 1.);
    m.hold(None);
    m.advance(130., normal);
    assert_eq!(m.pressed(), None);
    m.hold(Some(action));
    m.advance(0., reduced());
    assert_eq!(m.press_amount(action), 1.);
}
#[test]
fn presentation_preserves_glyph_uv_and_moves_shape_endpoints() {
    let mut d = DrawList::new();
    d.glyph(10., 20., 30., 40., [0.1, 0.2, 0.3, 0.4], Color::WHITE);
    d.line(10., 20., 30., 40., 2., Color::WHITE);
    d.tri((10., 20.), (30., 40.), (50., 60.), Color::WHITE);
    d.gradient(0., 0., 30., 30., 3., Color::WHITE, Color::WHITE, true);
    d.present_since(0, [5., 7.], 0.5);
    assert_eq!(d.items[0].aux, [0.1, 0.2, 0.3, 0.4]);
    assert_eq!(d.items[0].pos_size, [15., 27., 30., 40.]);
    assert_eq!(d.items[1].aux, [15., 27., 35., 47.]);
    assert_eq!(&d.items[2].params[2..], [55., 67.]);
    assert_eq!(d.items[3].aux[3], 0.5);
    assert_eq!(d.items[0].clip[0], f32::MIN);
}
