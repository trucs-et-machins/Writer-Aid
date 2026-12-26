//! Pure point math for the map: picture coordinates, the stage, nudges and drags.

use leptos::prelude::GetUntracked;
use wa_api::{PinDraft, PinView};
use wa_domain::PageId;

use super::{MAX, STEP};
use crate::screens::map::stage::Stage;
use crate::view::camera::{Camera, Point};

/// A layout value as a whole picture coordinate, held in 0..=10 000.
pub fn held(value: f64) -> u32 {
    format!("{:.0}", value.clamp(0.0, f64::from(MAX)))
        .parse()
        .unwrap_or(0)
}

/// Where a stage pixel is on the picture, in picture units.
pub fn from_stage(px: Point, camera: Camera, size: Point, extent: Point) -> (u32, u32) {
    let (x, y) = camera.to_layout(px, size);
    (
        held(x / extent.0 * f64::from(MAX)),
        held(y / extent.1 * f64::from(MAX)),
    )
}

/// How far outside the picture a tap still counts as on it, in stage pixels.
pub const TAP_SLACK: f64 = 12.0;

/// Whether a stage pixel is on the picture, or within `TAP_SLACK` of its edge.
pub fn on_picture(px: Point, camera: Camera, size: Point, extent: Point) -> bool {
    let (x, y) = camera.to_layout(px, size);
    let slack = TAP_SLACK * camera.scale;
    (-slack..=extent.0 + slack).contains(&x) && (-slack..=extent.1 + slack).contains(&y)
}

/// The layout point (picture pixels) of a picture coordinate.
pub fn layout_of(point: (u32, u32), extent: Point) -> Point {
    (
        f64::from(point.0) / f64::from(MAX) * extent.0,
        f64::from(point.1) / f64::from(MAX) * extent.1,
    )
}

/// Where a picture coordinate is on the stage, in pixels.
pub fn on_stage(point: (u32, u32), camera: Camera, size: Point, extent: Point) -> Point {
    let (x, y) = layout_of(point, extent);
    camera.to_screen(x, y, size)
}

/// The middle of a view of `size` pixels, in picture units.
pub fn middle_of(camera: Camera, size: Point, extent: Point) -> (u32, u32) {
    from_stage((size.0 / 2.0, size.1 / 2.0), camera, size, extent)
}

/// The middle of the stage now, in picture units (untracked).
pub fn middle(at: Stage) -> (u32, u32) {
    middle_of(
        at.camera.get_untracked(),
        at.size.get_untracked(),
        at.extent,
    )
}

/// The point moved by one arrow step (`way` is −1, 0 or 1 on each axis), held on the picture.
pub fn nudged(point: (u32, u32), way: (i8, i8)) -> (u32, u32) {
    (shift(point.0, way.0), shift(point.1, way.1))
}

/// One coordinate moved by a step of −1, 0 or 1.
fn shift(value: u32, way: i8) -> u32 {
    match way {
        w if w < 0 => value.saturating_sub(STEP),
        0 => value,
        _ => (value + STEP).min(MAX),
    }
}

/// The point moved by a drag of `dx`, `dy` stage pixels at `scale` layout units a pixel.
pub fn dragged(point: (u32, u32), (dx, dy): Point, scale: f64, extent: Point) -> (u32, u32) {
    (
        held((dx * scale / extent.0).mul_add(f64::from(MAX), f64::from(point.0))),
        held((dy * scale / extent.1).mul_add(f64::from(MAX), f64::from(point.1))),
    )
}

/// The draft a pin is saved from, as the writer sees it on `map`.
pub fn view_draft(map: PageId, pin: &PinView) -> PinDraft {
    PinDraft {
        map,
        page: pin.page,
        x: u32::from(pin.x),
        y: u32::from(pin.y),
        label: pin.label.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX, dragged, from_stage, held, nudged, on_picture};
    use crate::view::camera::Camera;

    #[test]
    fn points_are_held_inside_the_picture() {
        assert_eq!(held(-5.0), 0);
        assert_eq!(held(10_400.0), MAX);
        assert_eq!(held(2_499.6), 2_500);
    }

    #[test]
    fn the_middle_of_the_stage_is_the_middle_of_the_picture() {
        let camera = Camera {
            x: 600.0,
            y: 400.0,
            scale: 1.0,
        };
        assert_eq!(
            from_stage((400.0, 300.0), camera, (800.0, 600.0), (1200.0, 800.0)),
            (5_000, 5_000)
        );
        assert_eq!(
            from_stage(
                (-9_000.0, -9_000.0),
                camera,
                (800.0, 600.0),
                (1200.0, 800.0)
            ),
            (0, 0)
        );
    }

    #[test]
    fn arrows_move_one_per_cent_and_stop_at_the_edges() {
        assert_eq!(nudged((5_000, 5_000), (1, 0)), (5_100, 5_000));
        assert_eq!(nudged((50, 9_950), (-1, 1)), (0, MAX));
        assert_eq!(nudged((7, 7), (0, 0)), (7, 7));
    }

    #[test]
    fn a_tap_counts_on_the_picture_or_just_past_its_edge_only() {
        let camera = Camera {
            x: 600.0,
            y: 400.0,
            scale: 1.0,
        };
        let (size, extent) = ((800.0, 600.0), (1200.0, 800.0));
        assert!(on_picture((400.0, 300.0), camera, size, extent));
        assert!(
            on_picture((-205.0, 300.0), camera, size, extent),
            "within 12 px of the left edge at -200"
        );
        assert!(
            !on_picture((-250.0, 300.0), camera, size, extent),
            "well outside"
        );
        assert!(
            !on_picture((400.0, 720.0), camera, size, extent),
            "below the bottom edge at 700"
        );
    }

    #[test]
    fn a_drag_moves_the_pin_with_the_pointer() {
        let moved = dragged((5_000, 5_000), (120.0, 0.0), 1.0, (1200.0, 800.0));
        assert_eq!(moved, (5_000 + 1_000, 5_000));
        assert_eq!(
            dragged((9_990, 0), (500.0, -500.0), 1.0, (1000.0, 1000.0)),
            (MAX, 0)
        );
    }

    #[test]
    fn the_max_is_the_pin_limit() {
        assert_eq!(MAX, u32::from(wa_domain::POSITION_MAX));
    }
}
