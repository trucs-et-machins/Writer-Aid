//! Pure parts of the graph screen: how the dots fit the stage, which dot is under a
//! pointer, and the ink and shape of each kind.

use wa_api::GraphNode;
use wa_domain::{Behavior, builtin};

use crate::view::camera::{Camera, Point, Scales};

/// Room kept around the dots when fitting, in pixels (labels hang to the right).
const MARGIN: f64 = 32.0;
/// Extra room on the right for labels, in pixels.
const LABEL_ROOM: f64 = 96.0;
/// Closest and farthest zoom of the graph, in layout units per pixel.
pub const ZOOM: Scales = Scales {
    closest: 0.05,
    farthest: 40.0,
};
/// Limits when fitting every dot: never closer than this.
const FIT: Scales = Scales {
    closest: 0.25,
    farthest: 40.0,
};

/// Every dot on a `width` × `height` pixel stage.
pub fn fit_nodes(nodes: &[GraphNode], width: f64, height: f64) -> Camera {
    let bounds = nodes
        .iter()
        .fold(None, |found: Option<(f64, f64, f64, f64)>, n| {
            Some(found.map_or((n.x, n.y, n.x, n.y), |(a, b, c, d)| {
                (a.min(n.x), b.min(n.y), c.max(n.x), d.max(n.y))
            }))
        });
    let Some(bounds) = bounds else {
        return Camera::default();
    };
    let room_x = (-2.0_f64).mul_add(MARGIN, width - LABEL_ROOM).max(40.0);
    let room_y = (-2.0_f64).mul_add(MARGIN, height).max(40.0);
    let camera = Camera::fit_box(bounds, (room_x, room_y), FIT);
    Camera {
        x: camera.scale.mul_add(LABEL_ROOM / 2.0, camera.x),
        ..camera
    }
}

/// The dot under stage pixel `at`: the nearest within `reach` pixels, if any.
pub fn hit(
    nodes: &[GraphNode],
    camera: Camera,
    stage: Point,
    at: Point,
    reach: f64,
) -> Option<usize> {
    let (x, y) = camera.to_layout(at, stage);
    nodes
        .iter()
        .enumerate()
        .map(|(n, node)| (n, (node.x - x).hypot(node.y - y) / camera.scale))
        .filter(|(_, pixels)| *pixels <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// The ink of a kind (0–7, a `wa-graph-ink--N` class): fixed for built-in kinds; others
/// share the last two.
pub fn ink(kind: &str) -> u8 {
    match kind {
        builtin::SCENE => 0,
        builtin::BOOK | builtin::PART | builtin::CHAPTER => 1,
        builtin::CHARACTER => 5,
        builtin::PLACE => 3,
        builtin::LORE => 4,
        builtin::NOTE => 6,
        other if other.bytes().fold(0_u8, u8::wrapping_add) % 2 == 0 => 2,
        _ => 7,
    }
}

/// The shape of a dot, so kinds differ by more than colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Story-bible pages.
    Circle,
    /// Manuscript pages.
    Square,
    /// Notes and anything else.
    Diamond,
}

/// The shape for pages that behave like this.
pub const fn shape(behavior: Behavior) -> Shape {
    match behavior {
        Behavior::Bible => Shape::Circle,
        Behavior::Manuscript => Shape::Square,
        Behavior::Note | Behavior::Capture | Behavior::Template => Shape::Diamond,
    }
}

#[cfg(test)]
mod tests;
