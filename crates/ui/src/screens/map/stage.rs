//! The picture's stage: the shared view, with the picture in picture pixels.
//!
//! It fits the picture until the writer moves it, and fits again on resize while it is fitted.

use std::ops::Deref;

use leptos::prelude::{
    Effect, Get, GetUntracked, GetValue, LocalStorage, Set, SetValue, StoredValue, Update,
    UpdateValue, on_cleanup,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::ResizeObserver;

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
        self.camera
            .update(|c| *c = over(c.pan(dx, dy), self.extent));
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

/// The view with its middle held over the picture, so a drag never loses it.
pub const fn over(camera: Camera, extent: Point) -> Camera {
    Camera {
        x: camera.x.clamp(0.0, extent.0),
        y: camera.y.clamp(0.0, extent.1),
        ..camera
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

/// Fits the picture whenever the stage changes size while the view is fitted (its first layout,
/// the edit bar, the pin list, the window); otherwise keeps the view and only measures the stage.
pub fn keep_fitted(at: Stage) {
    let watch: StoredValue<Option<Watch>, LocalStorage> = StoredValue::new_local(None);
    Effect::new(move |_| {
        let Some(el) = at.node.get() else { return };
        let callback = Closure::<dyn FnMut()>::new(move || refit(at));
        let Ok(observer) = ResizeObserver::new(callback.as_ref().unchecked_ref()) else {
            return;
        };
        observer.observe(&el);
        watch.set_value(Some((observer, callback)));
    });
    on_cleanup(move || {
        if let Some(Some((observer, _callback))) = watch.try_update_value(Option::take) {
            observer.disconnect();
        }
    });
}

/// The stage's resize watcher and the closure it calls (kept alive with it).
type Watch = (ResizeObserver, Closure<dyn FnMut()>);

/// Fits the picture while the view is fitted, else takes the stage's new size and keeps the view.
fn refit(at: Stage) {
    if at.fitted.get_value() {
        at.fit(false);
    } else {
        at.remeasure();
    }
}

#[cfg(test)]
mod tests {
    use super::fit_camera;
    use crate::view::camera::Camera;

    #[test]
    fn a_drag_never_takes_the_view_off_the_picture() {
        let far = Camera {
            x: -4_000.0,
            y: 9_000.0,
            scale: 1.0,
        };
        let held = super::over(far, (1_200.0, 800.0));
        assert_eq!((held.x, held.y, held.scale), (0.0, 800.0, 1.0));
    }

    #[test]
    fn a_picture_fits_with_its_middle_in_the_middle() {
        let camera = fit_camera((1200.0, 800.0), (400.0, 400.0));
        assert!((camera.x - 600.0).abs() < 1e-9 && (camera.y - 400.0).abs() < 1e-9);
        let on_screen = 1200.0 / camera.scale;
        assert!(on_screen <= 400.0 + 1e-9, "the width fits");
    }
}
