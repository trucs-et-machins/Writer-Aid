//! Pure parts of the graph screen: what part of the layout is on screen, which dot is under
//! a pointer, and the ink and shape of each kind.

use wa_api::GraphNode;
use wa_domain::{Behavior, builtin};

/// Room kept around the dots when fitting, in pixels (labels hang to the right).
const MARGIN: f64 = 32.0;
/// Extra room on the right for labels, in pixels.
const LABEL_ROOM: f64 = 96.0;
/// Closest and farthest zoom, in layout units per pixel.
const SCALES: (f64, f64) = (0.05, 40.0);

/// A point in stage pixels.
pub type Point = (f64, f64);

/// The part of the layout on screen: its middle, and layout units per pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Middle, horizontally.
    pub x: f64,
    /// Middle, vertically.
    pub y: f64,
    /// Layout units per screen pixel.
    pub scale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        }
    }
}

impl Camera {
    /// Every dot on a `width` × `height` pixel stage.
    pub fn fit(nodes: &[GraphNode], width: f64, height: f64) -> Self {
        let bounds = nodes
            .iter()
            .fold(None, |found: Option<(f64, f64, f64, f64)>, n| {
                Some(found.map_or((n.x, n.y, n.x, n.y), |(a, b, c, d)| {
                    (a.min(n.x), b.min(n.y), c.max(n.x), d.max(n.y))
                }))
            });
        let Some((left, top, right, bottom)) = bounds else {
            return Self::default();
        };
        let room_x = (-2.0_f64).mul_add(MARGIN, width - LABEL_ROOM).max(40.0);
        let room_y = (-2.0_f64).mul_add(MARGIN, height).max(40.0);
        let scale = ((right - left) / room_x).max((bottom - top) / room_y);
        let scale = scale.clamp(0.25, SCALES.1);
        Self {
            x: scale.mul_add(LABEL_ROOM / 2.0, f64::midpoint(left, right)),
            y: f64::midpoint(top, bottom),
            scale,
        }
    }

    /// The SVG `viewBox` for a stage of that size.
    pub fn view_box(self, width: f64, height: f64) -> String {
        let (w, h) = (width * self.scale, height * self.scale);
        format!("{} {} {w} {h}", self.x - w / 2.0, self.y - h / 2.0)
    }

    #[must_use]
    /// Moved by a drag of `dx`, `dy` pixels.
    pub fn pan(self, dx: f64, dy: f64) -> Self {
        Self {
            x: dx.mul_add(-self.scale, self.x),
            y: dy.mul_add(-self.scale, self.y),
            ..self
        }
    }

    #[must_use]
    /// Zoomed in by `factor` (above 1) or out, keeping the point under pixel `at` in place.
    pub fn zoom(self, factor: f64, at: Point, width: f64, height: f64) -> Self {
        let scale = (self.scale / factor).clamp(SCALES.0, SCALES.1);
        let (ox, oy) = (at.0 - width / 2.0, at.1 - height / 2.0);
        Self {
            x: ox.mul_add(self.scale - scale, self.x),
            y: oy.mul_add(self.scale - scale, self.y),
            scale,
        }
    }

    #[must_use]
    /// The same view on a stage that changed size, its top left corner kept in place (a
    /// panel opening on the right does not move the dots).
    pub fn resized(self, from: Point, to: Point) -> Self {
        Self {
            x: ((to.0 - from.0) / 2.0).mul_add(self.scale, self.x),
            y: ((to.1 - from.1) / 2.0).mul_add(self.scale, self.y),
            ..self
        }
    }

    #[must_use]
    /// Part of the way (`t` from 0 to 1) to `goal`; the zoom moves evenly on a log scale.
    pub fn towards(self, goal: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let scale = (goal.scale / self.scale).powf(t) * self.scale;
        Self {
            x: (goal.x - self.x).mul_add(t, self.x),
            y: (goal.y - self.y).mul_add(t, self.y),
            scale,
        }
    }

    #[must_use]
    /// Centred on a layout point, at least as close as `scale`.
    pub const fn on(self, x: f64, y: f64, scale: f64) -> Self {
        Self {
            x,
            y,
            scale: self.scale.min(scale),
        }
    }

    /// Where a layout point is on the stage, in pixels.
    pub fn to_screen(self, x: f64, y: f64, (width, height): Point) -> Point {
        (
            (x - self.x) / self.scale + width / 2.0,
            (y - self.y) / self.scale + height / 2.0,
        )
    }

    /// The layout point under a stage pixel.
    pub fn to_layout(self, (px, py): Point, (width, height): Point) -> Point {
        (
            (px - width / 2.0).mul_add(self.scale, self.x),
            (py - height / 2.0).mul_add(self.scale, self.y),
        )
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
