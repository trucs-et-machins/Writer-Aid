//! The part of a layout a view shows: its middle, and how many layout units a pixel is.

/// A point in stage pixels.
pub type Point = (f64, f64);

/// The closest and farthest zoom a view allows, in layout units per pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scales {
    /// The closest zoom: the smallest scale.
    pub closest: f64,
    /// The farthest zoom: the largest scale.
    pub farthest: f64,
}

impl Scales {
    /// The scale held within these limits.
    pub const fn clamp(self, scale: f64) -> f64 {
        scale.clamp(self.closest, self.farthest)
    }
}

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
    /// The view that fits a box (`left`, `top`, `right`, `bottom`) into a `room` of pixels,
    /// its scale held within `scales`.
    pub fn fit_box(bounds: (f64, f64, f64, f64), room: Point, scales: Scales) -> Self {
        let (left, top, right, bottom) = bounds;
        let scale = ((right - left) / room.0).max((bottom - top) / room.1);
        Self {
            x: f64::midpoint(left, right),
            y: f64::midpoint(top, bottom),
            scale: scales.clamp(scale),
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
    pub fn zoom(self, factor: f64, at: Point, (width, height): Point, scales: Scales) -> Self {
        let scale = scales.clamp(self.scale / factor);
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

#[cfg(test)]
mod tests;
