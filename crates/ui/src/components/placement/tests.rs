//! The placement rule: each case, and a sweep that the whole menu stays inside the window.

use super::{GAP, MARGIN, Placement, Rect, Side, Size, Window, place};

const EPS: f64 = 1e-9;

/// A 40px button whose top edge is `top` and right edge is `right`.
fn button(top: f64, right: f64) -> Rect {
    Rect {
        top,
        bottom: top + 40.0,
        left: right - 40.0,
        right,
    }
}

fn phone(inset_bottom: f64) -> Window {
    Window {
        width: 412.0,
        height: 915.0,
        inset_bottom,
    }
}

fn sized(height: f64) -> Size {
    Size {
        width: 200.0,
        height,
    }
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < EPS
}

#[test]
fn opens_below_when_it_fits_there() {
    let placed = place(button(100.0, 340.0), sized(300.0), phone(0.0));
    assert_eq!(placed.side, Side::Below, "room below");
    assert!(
        close(placed.top, 140.0 + GAP),
        "under the button, with the gap"
    );
    assert_eq!(placed.max_height, None, "no scrolling");
}

#[test]
fn opens_above_when_only_above_fits() {
    let placed = place(button(800.0, 340.0), sized(300.0), phone(48.0));
    assert_eq!(placed.side, Side::Above, "no room below, room above");
    assert!(
        close(placed.top, 800.0 - GAP - 300.0),
        "over the button, with the gap"
    );
}

#[test]
fn shifts_so_the_bottom_clears_the_inset() {
    let placed = place(button(600.0, 340.0), sized(600.0), phone(48.0));
    assert_eq!(placed.side, Side::Shifted, "fits the window only");
    assert!(
        close(placed.top + 600.0, 915.0 - 48.0 - MARGIN),
        "bottom on the limit"
    );
}

#[test]
fn cuts_and_scrolls_only_when_the_window_is_too_short() {
    let placed = place(button(100.0, 340.0), sized(2000.0), phone(48.0));
    assert_eq!(placed.side, Side::Cut, "taller than the window");
    assert!(close(placed.top, MARGIN), "top margin");
    let max = placed.max_height.unwrap_or(0.0);
    assert!(
        close(max, 915.0 - 48.0 - MARGIN - MARGIN),
        "available height"
    );
}

#[test]
fn right_edge_follows_the_button_and_stays_on_screen() {
    let inside = place(button(100.0, 340.0), sized(100.0), phone(0.0));
    assert!(close(inside.left, 340.0 - 200.0), "right edges align");
    let at_left = place(button(100.0, 10.0), sized(100.0), phone(0.0));
    assert!(close(at_left.left, MARGIN), "never off the left edge");
    let at_right = place(button(100.0, 412.0), sized(100.0), phone(0.0));
    assert!(
        close(at_right.left + 200.0, 412.0 - MARGIN),
        "never off the right edge"
    );
}

/// Asserts the rules that must hold for any placement; returns the menu's shown height.
fn assert_inside(placed: Placement, window: Window, menu: Size) -> f64 {
    let limit = window.height - window.inset_bottom - MARGIN;
    let height = placed.max_height.unwrap_or(menu.height);
    assert!(
        placed.top >= MARGIN - EPS,
        "{placed:?} above the top margin"
    );
    assert!(
        placed.top + height <= limit + EPS,
        "{placed:?} past the bottom limit"
    );
    assert!(placed.left >= MARGIN - EPS, "{placed:?} off the left");
    let fits_width = menu.width <= window.width - MARGIN - MARGIN;
    let right = placed.left + menu.width;
    assert!(
        right <= window.width - MARGIN + EPS || (!fits_width && close(placed.left, MARGIN)),
        "{placed:?} off the right"
    );
    assert_eq!(
        placed.side == Side::Cut,
        placed.max_height.is_some(),
        "only a cut menu scrolls"
    );
    height
}

fn sweep(window: Window, window_height: i32) {
    for natural in (20..=1100).step_by(45) {
        for width in [120, 200, 420] {
            let menu = Size {
                width: f64::from(width),
                height: f64::from(natural),
            };
            for top in (-60..=window_height + 40).step_by(20) {
                let placed = place(button(f64::from(top), 380.0), menu, window);
                let shown = assert_inside(placed, window, menu);
                assert!(shown <= menu.height + EPS, "never taller than its content");
            }
        }
    }
}

#[test]
fn whole_menu_stays_inside_for_every_position_height_and_inset() {
    for window_height in (200..=1000).step_by(40) {
        for inset in [0, 24, 48, 72] {
            let window = Window {
                width: 412.0,
                height: f64::from(window_height),
                inset_bottom: f64::from(inset),
            };
            sweep(window, window_height);
        }
    }
}
