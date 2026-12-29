//! Where an overflow menu goes, for every menu: below its button, else above, else shifted up
//! into the window, else cut short and scrolled. Pure, so the window never has to be asked.

pub mod dom;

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
mod tests;
