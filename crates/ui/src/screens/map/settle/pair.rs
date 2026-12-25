//! The view that shows a conflict copy and its other pin together.

use crate::screens::map::stage::SCALES;
use crate::view::camera::{Camera, Point};

/// Room kept around the two pins, in picture pixels.
const PAD: f64 = 240.0;
/// Margin kept around the stage, in pixels.
const MARGIN: f64 = 40.0;
/// The view that shows two picture points together, with room around them.
pub fn pair_view(a: Point, b: Point, size: Point) -> Camera {
    let bounds = (
        a.0.min(b.0) - PAD,
        a.1.min(b.1) - PAD,
        a.0.max(b.0) + PAD,
        a.1.max(b.1) + PAD,
    );
    let room = (
        2.0_f64.mul_add(-MARGIN, size.0).max(40.0),
        2.0_f64.mul_add(-MARGIN, size.1).max(40.0),
    );
    Camera::fit_box(bounds, room, SCALES)
}
