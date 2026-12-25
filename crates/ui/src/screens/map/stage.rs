//! The picture's stage: the shared view, with the picture in picture pixels.
//!
//! It fits the picture until the writer moves it, and fits again on resize while it is fitted.

use std::ops::Deref;

use leptos::ev;
use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, Set, SetValue, StoredValue, Update, UpdateValue,
    on_cleanup, request_animation_frame, window_event_listener,
};

use crate::screens::graph::gesture::Pointers;
use crate::view::camera::{Camera, Point, Scales};
use crate::view::stage::{Stage as Base, measure};

/// Closest and farthest zoom of a map, in picture pixels per screen pixel.
pub const SCALES: Scales = Scales {
    closest: 0.02,
    farthest: 60.0,
};
/// Room kept around a fitted picture, in pixels.
const MARGIN: f64 = 24.0;
/// How far inside the stage a pin must be to count as on screen, in pixels.
const EDGE: f64 = 40.0;

/// The map's live stage: the shared view, its pointers and the picture's size.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The shared view: element, size, camera and gliding.
    pub base: Base,
    /// The pointers pressed on the stage.
    pub pointers: StoredValue<Pointers>,
    /// The picture's size, in picture pixels.
    pub extent: Point,
}

impl Deref for Stage {
    type Target = Base;

    fn deref(&self) -> &Base {
        &self.base
    }
}

impl Stage {
    /// A stage for a picture of `extent` pixels, showing `kept` if the writer moved it, else fitted.
    pub fn new(extent: Point, kept: Option<Camera>) -> Self {
        let base = Base::new(kept.unwrap_or_default(), SCALES);
        base.fitted.set_value(kept.is_none());
        Self {
            base,
            pointers: StoredValue::new(Pointers::default()),
            extent,
        }
    }

    /// Fits the whole picture on the stage, gliding there if `smooth`.
    pub fn fit(self, smooth: bool) {
        let size = measure(self.node).unwrap_or_else(|| self.size.get_untracked());
        self.size.set(size);
        let camera = fit_camera(self.extent, size);
        if smooth {
            self.glide(camera, || ());
        } else {
            self.glides.update_value(|n| *n = n.wrapping_add(1));
            self.camera.set(camera);
        }
        self.fitted.set_value(true);
    }

    /// Moves the view by `dx`, `dy` stage pixels; the writer has taken the view.
    pub fn pan(self, dx: f64, dy: f64) {
        self.fitted.set_value(false);
        self.camera.update(|c| *c = c.pan(dx, dy));
    }

    /// Glides until the picture point `at` is in the middle, keeping the zoom, then runs `done`.
    pub fn show(self, at: Point, done: impl FnOnce() + 'static) {
        let camera = self.camera.get_untracked();
        self.fitted.set_value(false);
        self.glide(camera.on(at.0, at.1, camera.scale), done);
    }

    /// Whether a picture point is on the stage, `EDGE` pixels in from its edges.
    pub fn on_stage(self, at: Point) -> bool {
        let (camera, size) = (self.camera.get_untracked(), self.size.get_untracked());
        let (x, y) = camera.to_screen(at.0, at.1, size);
        (EDGE..size.0 - EDGE).contains(&x) && (EDGE..size.1 - EDGE).contains(&y)
    }
}

/// The view that fits a picture of `extent` pixels on a stage of `size` pixels.
pub fn fit_camera(extent: Point, size: Point) -> Camera {
    let room = (
        2.0_f64.mul_add(-MARGIN, size.0).max(40.0),
        2.0_f64.mul_add(-MARGIN, size.1).max(40.0),
    );
    Camera::fit_box((0.0, 0.0, extent.0, extent.1), room, SCALES)
}

/// Fits once the stage is laid out (unless a kept view came back), and again on a resize
/// while the view is fitted; otherwise keeps the view and only measures the stage.
pub fn keep_fitted(at: Stage) {
    Effect::new(move |_| {
        if at.node.get().is_some() {
            request_animation_frame(move || {
                if at.fitted.get_value() {
                    at.fit(false);
                } else if let Some(size) = measure(at.node) {
                    at.size.set(size);
                }
            });
        }
    });
    let resize = window_event_listener(ev::resize, move |_| {
        if at.fitted.get_value() {
            at.fit(false);
        } else {
            at.remeasure();
        }
    });
    on_cleanup(move || resize.remove());
}

#[cfg(test)]
mod tests {
    use super::fit_camera;

    #[test]
    fn a_picture_fits_with_its_middle_in_the_middle() {
        let camera = fit_camera((1200.0, 800.0), (400.0, 400.0));
        assert!((camera.x - 600.0).abs() < 1e-9 && (camera.y - 400.0).abs() < 1e-9);
        let on_screen = 1200.0 / camera.scale;
        assert!(on_screen <= 400.0 + 1e-9, "the width fits");
    }
}
