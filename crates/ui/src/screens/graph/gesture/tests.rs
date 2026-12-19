use super::{Gesture, Pointers, Release};

#[test]
fn a_small_wobble_is_still_a_tap() {
    let mut pointers = Pointers::default();
    pointers.press(1, (10.0, 10.0), Some(3), false);
    assert_eq!(pointers.track(1, 12.0, 11.0), None, "within the slop");
    assert!(!pointers.dragged(), "a tap");
    assert_eq!(
        pointers.release(1, Some(3)),
        Some(Release::Tap(Some(3))),
        "tap"
    );
    pointers.press(1, (0.0, 0.0), None, false);
    assert_eq!(
        pointers.track(1, 10.0, 0.0),
        Some(Gesture::Pan(10.0, 0.0)),
        "the empty stage drags"
    );
    assert_eq!(pointers.release(1, None), None, "a drag opens nothing");
    pointers.press(1, (0.0, 0.0), None, false);
    assert!(!pointers.dragged(), "a new press starts afresh");
    assert_eq!(
        pointers.release(1, None),
        Some(Release::Tap(None)),
        "empty tap"
    );
}

#[test]
fn two_fingers_pinch() {
    let mut pointers = Pointers::default();
    pointers.press(1, (100.0, 100.0), None, true);
    pointers.press(2, (200.0, 100.0), None, true);
    let pinch = pointers.track(2, 300.0, 100.0);
    assert_eq!(
        pinch,
        Some(Gesture::Pinch(2.0, (200.0, 100.0), 50.0, 0.0)),
        "spread twice"
    );
    assert_eq!(pointers.release(2, None), None, "still one down");
    assert_eq!(
        pointers.track(1, 90.0, 100.0),
        Some(Gesture::Pan(-10.0, 0.0)),
        "back to a drag"
    );
    assert_eq!(pointers.release(1, None), None, "a pinch is no tap");
    assert_eq!(pointers.track(9, 0.0, 0.0), None, "unknown pointer");
}

#[test]
fn dragging_from_a_dot_to_another_draws_a_link() {
    let mut pointers = Pointers::default();
    pointers.press(1, (10.0, 10.0), Some(0), false);
    assert_eq!(
        pointers.track(1, 40.0, 10.0),
        Some(Gesture::Link(40.0, 10.0)),
        "the mouse links"
    );
    assert!(pointers.linking(), "linking");
    assert_eq!(
        pointers.release(1, Some(2)),
        Some(Release::Link(0, 2)),
        "linked"
    );
    pointers.press(1, (10.0, 10.0), Some(0), false);
    let _to_itself = pointers.track(1, 40.0, 10.0);
    assert_eq!(pointers.release(1, Some(0)), None, "not to itself");
    pointers.press(1, (10.0, 10.0), Some(0), false);
    let _to_nothing = pointers.track(1, 40.0, 10.0);
    assert_eq!(pointers.release(1, None), None, "dropped on nothing");
}

#[test]
fn fingers_drag_the_view_until_a_long_press() {
    let mut pointers = Pointers::default();
    pointers.press(1, (10.0, 10.0), Some(0), true);
    assert_eq!(
        pointers.track(1, 30.0, 10.0),
        Some(Gesture::Pan(20.0, 0.0)),
        "a finger on a dot pans"
    );
    assert_eq!(pointers.hold(), None, "moved: no card");
    pointers.release(1, None);
    pointers.press(1, (10.0, 10.0), Some(4), true);
    assert_eq!(pointers.hold(), Some(4), "long press shows the card");
    assert_eq!(pointers.release(1, Some(4)), None, "the card stays: no tap");
    pointers.press(1, (10.0, 10.0), Some(4), true);
    assert_eq!(pointers.hold(), Some(4), "held");
    assert_eq!(
        pointers.track(1, 50.0, 10.0),
        Some(Gesture::Link(50.0, 10.0)),
        "then a drag links"
    );
    assert_eq!(
        pointers.release(1, Some(1)),
        Some(Release::Link(4, 1)),
        "linked"
    );
}

#[test]
fn a_cancelled_press_does_nothing() {
    let mut pointers = Pointers::default();
    pointers.press(1, (10.0, 10.0), Some(0), false);
    pointers.cancel(1);
    assert!(!pointers.pressed(), "let go");
    assert_eq!(pointers.release(1, Some(0)), None, "unknown now");
}
