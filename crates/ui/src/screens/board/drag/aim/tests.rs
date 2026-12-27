//! Where a card lands, and how fast the board scrolls.

use super::{FASTEST, Rect, insertion, scroll_step};

fn card(left: f64, top: f64) -> Rect {
    Rect {
        left,
        top,
        right: left + 200.0,
        bottom: top + 100.0,
    }
}

#[test]
fn cards_side_by_side_read_left_to_right_then_down() {
    let grid = [card(0.0, 0.0), card(220.0, 0.0), card(0.0, 120.0)];
    let cases = [
        ((10.0, 50.0), 0),
        ((150.0, 50.0), 1),
        ((210.0, 50.0), 1),
        ((400.0, 50.0), 2),
        ((10.0, 110.0), 2),
        ((150.0, 150.0), 3),
        ((10.0, 400.0), 3),
    ];
    for (point, index) in cases {
        assert_eq!(insertion(&grid, true, point), index, "{point:?}");
    }
}

#[test]
fn stacked_cards_go_by_their_middle() {
    let stack = [card(0.0, 0.0), card(0.0, 120.0)];
    let cases = [(49.0, 0), (51.0, 1), (169.0, 1), (171.0, 2)];
    for (y, index) in cases {
        assert_eq!(insertion(&stack, false, (190.0, y)), index, "{y}");
    }
    assert_eq!(insertion(&[], false, (0.0, 0.0)), 0, "an empty chapter");
}

#[test]
fn the_board_scrolls_only_near_its_edges() {
    assert!(
        scroll_step(400.0, 0.0, 800.0).abs() < f64::EPSILON,
        "middle"
    );
    assert!(scroll_step(790.0, 0.0, 800.0) > 0.0, "down");
    assert!(scroll_step(10.0, 0.0, 800.0) < 0.0, "up");
    assert!(
        (scroll_step(2000.0, 0.0, 800.0) - FASTEST).abs() < f64::EPSILON,
        "past it"
    );
}
