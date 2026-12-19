use super::{Act, Hit, STEP, Scroll, dragged, keyed, scrolled};
use crate::screens::graph::gesture::{Gesture, Pointers};
use crate::screens::graph::keys::Key;

fn scroll(dx: f64, dy: f64, (ctrl, shift): (bool, bool)) -> Scroll {
    Scroll {
        dx,
        dy,
        mode: 0,
        ctrl,
        shift,
    }
}

#[test]
fn hits_round_trip_through_their_attribute() {
    for hit in [Hit::Scene(12), Hit::Mark(0)] {
        assert_eq!(Hit::parse(&hit.attribute()), Some(hit));
    }
    assert_eq!(Hit::parse("x3"), None);
    assert_eq!(Hit::parse(""), None);
}

#[test]
fn ctrl_wheel_and_touchpad_pinches_zoom_time_around_the_pointer() {
    let Act::Zoom(factor, at) = scrolled(scroll(0.0, -10.0, (true, false)), 300.0, 800.0, false)
    else {
        panic!("a zoom");
    };
    assert!(factor > 1.1, "spreading zooms in: {factor}");
    assert_eq!(at, Some(300.0), "around the pointer");
}

#[test]
fn a_plain_wheel_scrolls_lanes_and_moves_time_sideways() {
    assert_eq!(
        scrolled(scroll(0.0, 40.0, (false, false)), 0.0, 800.0, false),
        Act::Pan(-0.0, 40.0)
    );
    assert_eq!(
        scrolled(scroll(30.0, 0.0, (false, false)), 0.0, 800.0, false),
        Act::Pan(-30.0, 0.0)
    );
    assert_eq!(
        scrolled(scroll(0.0, 30.0, (false, true)), 0.0, 800.0, false),
        Act::Pan(-30.0, 0.0)
    );
    assert_eq!(
        scrolled(scroll(0.0, 30.0, (false, false)), 0.0, 800.0, true),
        Act::Pan(-30.0, 0.0),
        "phones: down is time"
    );
    let lines = Scroll {
        mode: 1,
        ..scroll(0.0, 2.0, (false, false))
    };
    assert_eq!(
        scrolled(lines, 0.0, 800.0, false),
        Act::Pan(-0.0, 32.0),
        "lines count as pixels"
    );
}

#[test]
fn drags_move_time_and_pinches_zoom_it() {
    assert_eq!(
        dragged(Gesture::Pan(12.0, -5.0), false),
        [Act::Pan(12.0, 5.0)]
    );
    assert_eq!(
        dragged(Gesture::Pan(12.0, -5.0), true),
        [Act::Pan(-5.0, -12.0)],
        "turned on phones"
    );
    let pinch = dragged(Gesture::Pinch(1.5, (100.0, 200.0), 0.0, 0.0), true);
    assert_eq!(
        pinch[1],
        Act::Zoom(1.5, Some(200.0)),
        "around the middle, along time"
    );
}

#[test]
fn two_fingers_on_the_field_pinch_and_one_drags() {
    let mut fingers = Pointers::default();
    fingers.press(1, (100.0, 100.0), None, true);
    assert_eq!(
        fingers.track(1, 140.0, 100.0),
        Some(Gesture::Pan(40.0, 0.0))
    );
    fingers.press(2, (240.0, 100.0), None, true);
    let Some(Gesture::Pinch(factor, ..)) = fingers.track(2, 340.0, 100.0) else {
        panic!("a pinch");
    };
    assert!(factor > 1.0, "spread: {factor}");
    assert_eq!(fingers.release(1, None), None, "a pinch is never a tap");
}

#[test]
fn keys_move_and_zoom() {
    assert_eq!(keyed(Key::Step(1, 0), false), Some(Act::Pan(-STEP, 0.0)));
    assert_eq!(
        keyed(Key::Step(0, 1), true),
        Some(Act::Pan(-STEP, 0.0)),
        "down is later on phones"
    );
    assert_eq!(keyed(Key::In, false), Some(Act::Zoom(1.4, None)));
    assert_eq!(keyed(Key::Open, false), None);
}
