//! The drawn graph: an SVG of lines and dots that fits the stage, drags, pinches and zooms.
//! Dots are drawn in screen pixels (scaled back from the view), so they stay one size.

use std::sync::Arc;

use leptos::ev;
use leptos::html::Div;
use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, CollectView, CustomAttribute, Effect,
    ElementChild, Get, GetUntracked, GetValue, IntoView, Memo, NodeRef, NodeRefAttribute,
    OnAttribute, RwSignal, Set, SetValue, Signal, StoredValue, Update, UpdateValue, With,
    component, on_cleanup, request_animation_frame, view, window_event_listener,
};
use wa_api::{Graph, GraphEdge, GraphNode};
use wa_domain::PageId;
use web_sys::{PointerEvent, WheelEvent};

use super::dots::{dot, line};
use super::gesture::{Gesture, Pointers};
use super::view::{Camera, labelled};
use crate::components::IconButton;

/// The stage's live state, shared by its handlers.
#[derive(Clone, Copy)]
struct Stage {
    node: NodeRef<Div>,
    size: RwSignal<(f64, f64)>,
    camera: RwSignal<Camera>,
    pointers: StoredValue<Pointers>,
    /// Whether the view is still the fitted one (a resize fits again).
    fitted: StoredValue<bool>,
}

/// The graph on a stage that fills its box.
#[component]
pub fn GraphCanvas(
    /// What to draw.
    graph: Graph,
    /// Opens a page (a tap or Enter on its dot).
    on_open: Callback<PageId>,
) -> impl IntoView {
    let nodes: Arc<[GraphNode]> = graph.nodes.into();
    let at = Stage {
        node: NodeRef::new(),
        size: RwSignal::new((360.0, 480.0)),
        camera: RwSignal::new(Camera::default()),
        pointers: StoredValue::new(Pointers::default()),
        fitted: StoredValue::new(true),
    };
    let fit = Callback::new({
        let nodes = Arc::clone(&nodes);
        move |()| {
            let (width, height) = measure(at.node).unwrap_or_else(|| at.size.get_untracked());
            at.size.set((width, height));
            at.camera.set(Camera::fit(&nodes, width, height));
            at.fitted.set_value(true);
        }
    });
    keep_fitted(at, fit);
    let count = nodes.len();
    let drawn = drawing(&nodes, &graph.edges, at, on_open);
    view! {
        <div
            class="wa-graph__stage"
            node_ref=at.node
            on:pointerdown=move |e: PointerEvent| press(&e, at)
            on:pointermove=move |e: PointerEvent| track(&e, at)
            on:pointerup=move |e: PointerEvent| at.pointers.update_value(|p| p.release(e.pointer_id()))
            on:pointercancel=move |e: PointerEvent| at.pointers.update_value(|p| p.release(e.pointer_id()))
            on:wheel=move |e: WheelEvent| wheel(&e, at)
        >
            <svg
                class="wa-graph__svg"
                role="group"
                aria-label=format!("Graph of {count} pages")
                viewBox=move || { let (w, h) = at.size.get(); at.camera.get().view_box(w, h) }
            >
                {drawn}
            </svg>
            {zoom_bar(at, fit)}
        </div>
    }
}

/// Fits once the stage is laid out, and again on a resize unless the writer moved the view.
fn keep_fitted(at: Stage, fit: Callback<()>) {
    Effect::new(move |_| {
        if at.node.get().is_some() {
            request_animation_frame(move || fit.run(()));
        }
    });
    let resize = window_event_listener(ev::resize, move |_| {
        if at.fitted.get_value() {
            fit.run(());
        } else if let Some(next) = measure(at.node) {
            at.size.set(next);
        }
    });
    on_cleanup(move || resize.remove());
}

/// The lines, then the dots over them; labels follow the zoom.
fn drawing(
    nodes: &Arc<[GraphNode]>,
    edges: &[GraphEdge],
    at: Stage,
    on_open: Callback<PageId>,
) -> impl IntoView + use<> {
    let scale = Memo::new(move |_| at.camera.get().scale);
    let labels = {
        let nodes = Arc::clone(nodes);
        Memo::new(move |_| labelled(&nodes, at.camera.get(), at.size.get()))
    };
    let lines = edges.iter().map(|edge| line(nodes, *edge)).collect_view();
    let dots = nodes
        .iter()
        .enumerate()
        .map(|(n, node)| {
            let side = Signal::derive(move || labels.with(|on| on.get(n).copied().flatten()));
            dot(node, scale, side, at.pointers, on_open)
        })
        .collect_view();
    view! {
        <g class="wa-graph__lines">{lines}</g>
        <g class="wa-graph__dots">{dots}</g>
    }
}

/// Zoom in, zoom out (around the middle) and fit everything again.
fn zoom_bar(at: Stage, fit: Callback<()>) -> impl IntoView {
    let zoom_by = move |factor: f64| {
        let (width, height) = at.size.get_untracked();
        let middle = (width / 2.0, height / 2.0);
        at.camera
            .update(|c| *c = c.zoom(factor, middle, width, height));
        at.fitted.set_value(false);
    };
    view! {
        <div class="wa-graph__zoom">
            <IconButton icon="add" label="Zoom in" on:click=move |_| zoom_by(1.4) />
            <IconButton icon="horizontal_rule" label="Zoom out" on:click=move |_| zoom_by(1.0 / 1.4) />
            <button type="button" class="wa-btn wa-btn--text wa-graph__fit" on:click=move |_| fit.run(())>"Fit"</button>
        </div>
    }
}

/// The stage's size in pixels, once it is on screen.
fn measure(stage: NodeRef<Div>) -> Option<(f64, f64)> {
    let el = stage.get_untracked()?;
    let (w, h) = (f64::from(el.client_width()), f64::from(el.client_height()));
    (w > 0.0 && h > 0.0).then_some((w, h))
}

/// Where an event happened, in stage pixels.
fn local(x: i32, y: i32, stage: NodeRef<Div>) -> (f64, f64) {
    let rect = stage
        .get_untracked()
        .map(|el| el.get_bounding_client_rect());
    let (left, top) = rect.map_or((0.0, 0.0), |r| (r.left(), r.top()));
    (f64::from(x) - left, f64::from(y) - top)
}

fn press(event: &PointerEvent, at: Stage) {
    let (x, y) = local(event.client_x(), event.client_y(), at.node);
    at.pointers
        .update_value(|p| p.press(event.pointer_id(), x, y));
}

/// Moves the view with the pointers; once a press becomes a drag the stage keeps the pointer.
fn track(event: &PointerEvent, at: Stage) {
    let (x, y) = local(event.client_x(), event.client_y(), at.node);
    let Some(gesture) = at
        .pointers
        .try_update_value(|p| p.track(event.pointer_id(), x, y))
        .flatten()
    else {
        return;
    };
    if let Some(el) = at.node.get_untracked() {
        let _kept = el.set_pointer_capture(event.pointer_id());
    }
    let (width, height) = at.size.get_untracked();
    at.fitted.set_value(false);
    at.camera.update(|c| {
        *c = match gesture {
            Gesture::Pan(dx, dy) => c.pan(dx, dy),
            Gesture::Pinch(factor, middle, dx, dy) => {
                c.pan(dx, dy).zoom(factor, middle, width, height)
            },
        };
    });
}

/// The mouse wheel or a touchpad pinch zooms around the pointer.
fn wheel(event: &WheelEvent, at: Stage) {
    event.prevent_default();
    let point = local(event.client_x(), event.client_y(), at.node);
    let factor = (-event.delta_y() * 0.002).exp();
    let (width, height) = at.size.get_untracked();
    at.camera
        .update(|c| *c = c.zoom(factor, point, width, height));
    at.fitted.set_value(false);
}
