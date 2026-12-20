//! What the wheel, the touchpad, fingers and keys ask of the timeline. Pure, so tested
//! without a browser; the graph's own wheel and pointer rules do the counting.
//!
//! Ctrl+wheel and pinches (touchpad or fingers) zoom story time only, never the app. A
//! plain wheel scrolls the lanes, and sideways (or with Shift) moves through time.

use crate::screens::graph::gesture::Gesture;
use crate::screens::graph::keys::Key;
use crate::screens::graph::view::Point;
use crate::screens::graph::wheel::{Wheel, wheel};

/// Pixels a line of wheel scrolling moves.
const LINE: f64 = 16.0;
/// Pixels an arrow key moves.
pub const STEP: f64 = 80.0;

/// What something on the field is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// Block of scene `n`.
    Scene(usize),
    /// Marker `n`.
    Mark(usize),
}

impl Hit {
    /// The `data-hit` attribute of an element.
    pub fn attribute(self) -> String {
        match self {
            Self::Scene(n) => format!("s{n}"),
            Self::Mark(n) => format!("m{n}"),
        }
    }

    /// Reads a `data-hit` attribute.
    pub fn parse(text: &str) -> Option<Self> {
        let (kind, n) = text.split_at_checked(1)?;
        let n = n.parse().ok()?;
        match kind {
            "s" => Some(Self::Scene(n)),
            "m" => Some(Self::Mark(n)),
            _ => None,
        }
    }
}

/// What the view does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// Zoom time by this factor around this pixel along the axis.
    Zoom(f64, Option<f64>),
    /// Move time as a drag of this many pixels would, and scroll the lanes by this many.
    Pan(f64, f64),
}

/// A wheel event: `dx`, `dy`, `deltaMode`, Ctrl (or ⌘), Shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scroll {
    /// Sideways.
    pub dx: f64,
    /// Down.
    pub dy: f64,
    /// 0 pixels, 1 lines, 2 pages.
    pub mode: u32,
    /// Ctrl or ⌘ held (a touchpad pinch arrives so).
    pub ctrl: bool,
    /// Shift held.
    pub shift: bool,
}

/// The answer to a wheel event at pixel `along` of the axis, on a field `page` pixels
/// high, time running down when `vertical`.
pub fn scrolled(event: Scroll, along: f64, page: f64, vertical: bool) -> Act {
    if event.ctrl {
        let zoom = wheel(
            Wheel {
                dy: event.dy,
                mode: event.mode,
                ctrl: true,
            },
            page,
        );
        return Act::Zoom(zoom.factor, Some(along));
    }
    let unit = match event.mode {
        1 => LINE,
        2 => page,
        _ => 1.0,
    };
    let (dx, dy) = (event.dx * unit, event.dy * unit);
    match (vertical, event.shift) {
        (false, false) => Act::Pan(-dx, dy),
        (false, true) => Act::Pan(-(dx + dy), 0.0),
        (true, _) => Act::Pan(-dy, dx),
    }
}

/// What a drag or a pinch does, time running down when `vertical`: time follows the
/// finger, the lanes scroll the other way, and a pinch zooms around its middle.
pub fn dragged(gesture: Gesture, vertical: bool) -> Vec<Act> {
    let split = |(x, y): Point| if vertical { (y, x) } else { (x, y) };
    match gesture {
        Gesture::Pan(dx, dy) | Gesture::Link(dx, dy) => {
            let (along, across) = split((dx, dy));
            vec![Act::Pan(along, -across)]
        },
        Gesture::Pinch(factor, middle, dx, dy) => {
            let (along, across) = split((dx, dy));
            vec![
                Act::Pan(along, -across),
                Act::Zoom(factor, Some(split(middle).0)),
            ]
        },
    }
}

/// What a key does: arrows move time (left, right) or the lanes (up, down) — swapped when
/// time runs down; + − zoom; 0 fits.
pub fn keyed(key: Key, vertical: bool) -> Option<Act> {
    match key {
        Key::Step(x, y) => {
            let (x, y) = (f64::from(x) * STEP, f64::from(y) * STEP);
            let (along, across) = if vertical { (y, x) } else { (x, y) };
            Some(Act::Pan(-along, across))
        },
        Key::In => Some(Act::Zoom(1.4, None)),
        Key::Out => Some(Act::Zoom(1.0 / 1.4, None)),
        Key::Open | Key::Close | Key::Fit => None,
    }
}

#[cfg(test)]
mod tests;
