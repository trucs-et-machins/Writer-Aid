//! Where an overflow menu goes, for every menu: below its button, else above, else shifted up
//! into the window, else cut short and scrolled. Pure, so the window never has to be asked.

/// Gap between a button and the menu that hangs from it, in CSS pixels.
pub const GAP: f64 = 4.0;
/// Space kept between a menu and each window edge (and the bottom inset).
pub const MARGIN: f64 = 8.0;

/// A box in window coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    /// Top edge.
    pub top: f64,
    /// Bottom edge.
    pub bottom: f64,
    /// Left edge.
    pub left: f64,
    /// Right edge.
    pub right: f64,
}

/// The window the menu must stay inside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Window {
    /// Width of the window.
    pub width: f64,
    /// Height of the window, system bars included.
    pub height: f64,
    /// Bottom inset, such as the Android navigation bar.
    pub inset_bottom: f64,
}

/// The menu's natural size, measured before any max height is applied.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Size {
    /// Width of the menu.
    pub width: f64,
    /// Height of its content, padding included.
    pub height: f64,
}

/// The rule that placed the menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Under the button.
    Below,
    /// Over the button.
    Above,
    /// Too tall for either side: moved up into the window, possibly over the button.
    Shifted,
    /// The window is too short for the whole menu: cut to fit, and it scrolls.
    Cut,
}

/// Where to put the menu: its top-left corner in window coordinates, and a max height
/// only when it must scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    /// The rule that applied.
    pub side: Side,
    /// Left edge.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Max height, set only for [`Side::Cut`].
    pub max_height: Option<f64>,
}

/// Places a menu of `menu` size beside `button` in `window`.
///
/// Its right edge lines up with the button's right edge, kept inside the margins. Vertically,
/// the rules apply in order: fits below; fits above; fits the window at all (bottom edge on the
/// bottom limit); else cut to the window and scroll. The result never leaves the margins.
pub fn place(button: Rect, menu: Size, window: Window) -> Placement {
    let limit = window.height - window.inset_bottom - MARGIN;
    let fits = |top: f64| top >= MARGIN && top + menu.height <= limit;
    let below = button.bottom + GAP;
    let above = button.top - GAP - menu.height;
    let (side, top, max_height) = if fits(below) {
        (Side::Below, below, None)
    } else if fits(above) {
        (Side::Above, above, None)
    } else if menu.height <= limit - MARGIN {
        (Side::Shifted, limit - menu.height, None)
    } else {
        (Side::Cut, MARGIN, Some((limit - MARGIN).max(0.0)))
    };
    let left = horizontal(button, menu.width, window.width);
    Placement {
        side,
        left,
        top,
        max_height,
    }
}

/// The left edge: the menu's right edge on the button's, moved in to keep the margins.
fn horizontal(button: Rect, width: f64, window_width: f64) -> f64 {
    let latest = (window_width - MARGIN - width).max(MARGIN);
    (button.right - width).clamp(MARGIN, latest)
}

#[cfg(test)]
mod tests {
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
}
