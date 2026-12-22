//! The graph's live state: the shared view stage, plus the dots, lines, pointers and the
//! link being drawn. Fitting, showing and hit testing are about dots, so they live here.

use std::ops::Deref;
use std::sync::Arc;

use leptos::prelude::{
    Get, GetUntracked, Memo, RwSignal, Set, SetValue, StoredValue, Track, UpdateValue, WithValue,
};
use wa_api::{GraphEdge, GraphNode};
use wa_domain::PageId;

use super::gesture::Pointers;
use super::labels::{COMPACT, Sizes};
use super::view::{ZOOM, fit_nodes, hit};
use crate::view::camera::{Camera, Point};
use crate::view::stage::{Stage as Base, measure};

/// How close `show` brings a far-out view: layout units per pixel.
const CLOSE: f64 = 1.0;

/// The graph's live state.
#[derive(Clone, Copy, Debug)]
pub struct Stage {
    /// The shared view: element, size, camera and gliding.
    pub base: Base,
    /// The pointers pressed.
    pub pointers: StoredValue<Pointers>,
    /// Counts presses, so a long-press timer acts only on its own press.
    pub presses: StoredValue<u32>,
    /// The dots.
    pub nodes: StoredValue<Arc<[GraphNode]>>,
    /// The lines drawn.
    pub edges: Memo<Vec<GraphEdge>>,
    /// A link being drawn: from this dot to this layout point.
    pub drag: RwSignal<Option<(usize, Point)>>,
    /// The line the mouse rests on.
    pub line: RwSignal<Option<usize>>,
}

impl Deref for Stage {
    type Target = Base;

    fn deref(&self) -> &Base {
        &self.base
    }
}

impl Stage {
    /// A stage for these dots and lines.
    pub fn new(nodes: Arc<[GraphNode]>, edges: Memo<Vec<GraphEdge>>, camera: Camera) -> Self {
        Self {
            base: Base::new(camera, ZOOM),
            pointers: StoredValue::new(Pointers::default()),
            presses: StoredValue::new(0),
            nodes: StoredValue::new(nodes),
            edges,
            drag: RwSignal::new(None),
            line: RwSignal::new(None),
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
        let camera = self.nodes.with_value(|n| fit_nodes(n, size.0, size.1));
        if smooth {
            self.glide(camera, || ());
        } else {
            self.glides.update_value(|n| *n = n.wrapping_add(1));
            self.camera.set(camera);
        }
        self.fitted.set_value(true);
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
