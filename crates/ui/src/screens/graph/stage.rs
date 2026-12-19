//! The stage's live state, shared by its handlers: size, camera, pointers, the link being
//! drawn, and gliding the camera smoothly from one view to another.

use std::sync::Arc;

use leptos::html::Div;
use leptos::prelude::{
    Get, GetUntracked, GetValue, Memo, NodeRef, RwSignal, Set, SetValue, StoredValue, Track,
    Update, UpdateValue, WithValue,
};
use wa_api::{GraphEdge, GraphNode};
use wa_domain::PageId;

use super::gesture::Pointers;
use super::glide;
use super::labels::{COMPACT, Sizes};
use super::view::{Camera, Point, hit};

/// How close `show` brings a far-out view: layout units per pixel.
const CLOSE: f64 = 1.0;

/// The stage's live state.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The stage element.
    pub node: NodeRef<Div>,
    /// Its size in pixels.
    pub size: RwSignal<Point>,
    /// The part of the layout on screen.
    pub camera: RwSignal<Camera>,
    /// The pointers pressed.
    pub pointers: StoredValue<Pointers>,
    /// Counts presses, so a long-press timer acts only on its own press.
    pub presses: StoredValue<u32>,
    /// Whether the view is still the fitted one (a resize fits again).
    pub fitted: StoredValue<bool>,
    /// The dots.
    pub nodes: StoredValue<Arc<[GraphNode]>>,
    /// The lines drawn.
    pub edges: Memo<Vec<GraphEdge>>,
    /// A link being drawn: from this dot to this layout point.
    pub drag: RwSignal<Option<(usize, Point)>>,
    /// The line the mouse rests on.
    pub line: RwSignal<Option<usize>>,
    /// Counts glides, so a newer one stops an older one.
    pub glides: StoredValue<u32>,
}

impl Stage {
    /// A stage for these dots and lines.
    pub fn new(nodes: Arc<[GraphNode]>, edges: Memo<Vec<GraphEdge>>, camera: Camera) -> Self {
        Self {
            node: NodeRef::new(),
            size: RwSignal::new((360.0, 480.0)),
            camera: RwSignal::new(camera),
            pointers: StoredValue::new(Pointers::default()),
            presses: StoredValue::new(0),
            fitted: StoredValue::new(true),
            nodes: StoredValue::new(nodes),
            edges,
            drag: RwSignal::new(None),
            line: RwSignal::new(None),
            glides: StoredValue::new(0),
        }
    }

    /// Dot and label sizes now (tracked).
    pub fn sizes(self) -> Sizes {
        self.size.track();
        Sizes::at(self.camera.get().scale, window_width())
    }

    /// The dot under a stage pixel.
    pub fn hit(self, at: Point, touch: bool) -> Option<usize> {
        let (camera, size) = (self.camera.get_untracked(), self.size.get_untracked());
        let reach = Sizes::at(camera.scale, window_width()).reach(touch);
        self.nodes
            .with_value(|nodes| hit(nodes, camera, size, at, reach))
    }

    /// The page of dot `n`.
    pub fn id(self, n: usize) -> Option<PageId> {
        self.nodes
            .with_value(|nodes| nodes.get(n).map(|node| node.id))
    }

    /// The dot of a page, if drawn.
    pub fn index(self, id: PageId) -> Option<usize> {
        self.nodes
            .with_value(|nodes| nodes.iter().position(|node| node.id == id))
    }

    /// Fits every dot on the stage, gliding there if `smooth`.
    pub fn fit(self, smooth: bool) {
        let size = measure(self.node).unwrap_or_else(|| self.size.get_untracked());
        self.size.set(size);
        let camera = self.nodes.with_value(|n| Camera::fit(n, size.0, size.1));
        if smooth {
            self.glide(camera, || ());
        } else {
            self.glides.update_value(|n| *n = n.wrapping_add(1));
            self.camera.set(camera);
        }
        self.fitted.set_value(true);
    }

    /// Zooms by `factor` around a stage pixel (the middle without one).
    pub fn zoom(self, factor: f64, at: Option<Point>) {
        let (width, height) = self.size.get_untracked();
        let at = at.unwrap_or((width / 2.0, height / 2.0));
        self.glides.update_value(|n| *n = n.wrapping_add(1));
        self.camera
            .update(|c| *c = c.zoom(factor, at, width, height));
        self.fitted.set_value(false);
    }

    /// Takes the stage's new size, keeping the dots where they were on screen.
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

    /// Glides to dot `n` (closer if far out), then runs `done`.
    pub fn show(self, n: usize, done: impl FnOnce() + 'static) {
        self.show_at(n, 0.5, CLOSE, done);
    }

    /// Glides until dot `n` sits mid-width, `high` of the way down, at most `scale`
    /// layout units per pixel (the zoom is kept when it is already closer).
    pub fn show_at(self, n: usize, high: f64, scale: f64, done: impl FnOnce() + 'static) {
        let Some((x, y)) = self
            .nodes
            .with_value(|nodes| nodes.get(n).map(|d| (d.x, d.y)))
        else {
            done();
            return;
        };
        let camera = self.camera.get_untracked().on(x, y, scale);
        let below = (0.5 - high) * self.size.get_untracked().1 * camera.scale;
        self.fitted.set_value(false);
        self.glide(camera.on(x, y + below, camera.scale), done);
    }

    /// Whether dot `n` is on screen, `margin` pixels in from the edges, within the top
    /// `depth` of the stage (1: all of it).
    pub fn visible(self, n: usize, margin: f64, depth: f64) -> bool {
        let (camera, size) = (self.camera.get_untracked(), self.size.get_untracked());
        self.nodes.with_value(|nodes| {
            nodes.get(n).is_some_and(|d| {
                let (x, y) = camera.to_screen(d.x, d.y, size);
                let bottom = size.1.mul_add(depth, -margin);
                (margin..size.0 - margin).contains(&x) && (margin..bottom).contains(&y)
            })
        })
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

/// The window's width in pixels (phones are narrow).
pub fn window_width() -> f64 {
    let width = web_sys::window().and_then(|w| w.inner_width().ok());
    width.and_then(|w| w.as_f64()).unwrap_or(1024.0)
}

/// Whether the window is phone-sized: the panel is a sheet over the stage.
pub fn phone() -> bool {
    window_width() < COMPACT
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
