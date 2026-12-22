//! The view's live state: its element and size, the camera, whether it still shows the
//! fitted view, and gliding the camera from one view to another.

use leptos::html::Div;
use leptos::prelude::{
    GetUntracked, GetValue, NodeRef, RwSignal, Set, SetValue, StoredValue, Update, UpdateValue,
};

use super::camera::{Camera, Point, Scales};
use super::glide;

/// The view's live state, shared by its handlers.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The element the view is drawn in.
    pub node: NodeRef<Div>,
    /// Its size in pixels.
    pub size: RwSignal<Point>,
    /// The part of the layout on screen.
    pub camera: RwSignal<Camera>,
    /// Whether the view is still the fitted one (a resize fits again).
    pub fitted: StoredValue<bool>,
    /// Counts glides, so a newer one stops an older one.
    pub glides: StoredValue<u32>,
    /// The closest and farthest zoom the view allows.
    pub scales: Scales,
}

impl Stage {
    /// A stage showing `camera`, zoomable within `scales`.
    pub fn new(camera: Camera, scales: Scales) -> Self {
        Self {
            node: NodeRef::new(),
            size: RwSignal::new((360.0, 480.0)),
            camera: RwSignal::new(camera),
            fitted: StoredValue::new(true),
            glides: StoredValue::new(0),
            scales,
        }
    }

    /// Zooms by `factor` around a stage pixel (the middle without one).
    pub fn zoom(self, factor: f64, at: Option<Point>) {
        let (width, height) = self.size.get_untracked();
        let at = at.unwrap_or((width / 2.0, height / 2.0));
        self.glides.update_value(|n| *n = n.wrapping_add(1));
        self.camera
            .update(|c| *c = c.zoom(factor, at, (width, height), self.scales));
        self.fitted.set_value(false);
    }

    /// Takes the stage's new size, keeping the view where it was on screen.
    pub fn remeasure(self) {
        let Some(now) = measure(self.node) else {
            return;
        };
        let before = self.size.get_untracked();
        if now != before {
            self.camera.update(|c| *c = c.resized(before, now));
            self.size.set(now);
        }
    }

    /// Moves the camera smoothly to `goal` (at once if the writer asks for less motion).
    pub fn glide(self, goal: Camera, done: impl FnOnce() + 'static) {
        self.glides.update_value(|n| *n = n.wrapping_add(1));
        let mine = self.glides.get_value();
        let from = self.camera.get_untracked();
        if glide::still() {
            self.camera.set(goal);
            done();
            return;
        }
        glide::frame(
            self,
            mine,
            (from, goal),
            js_sys::Date::now(),
            Box::new(done),
        );
    }
}

/// The stage's size in pixels, once it is on screen.
pub fn measure(stage: NodeRef<Div>) -> Option<Point> {
    let el = stage.get_untracked()?;
    let (w, h) = (f64::from(el.client_width()), f64::from(el.client_height()));
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// Where an event happened, in stage pixels.
pub fn local(x: f64, y: f64, stage: NodeRef<Div>) -> Point {
    let rect = stage
        .get_untracked()
        .map(|el| el.get_bounding_client_rect());
    let (left, top) = rect.map_or((0.0, 0.0), |r| (r.left(), r.top()));
    (x - left, y - top)
}
