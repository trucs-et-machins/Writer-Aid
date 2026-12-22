//! The drawn graph: an SVG of lines and dots on a stage that fits, drags, pinches and zooms
//! by itself (never the whole app), with the card of the dot pointed at.

use std::sync::Arc;

use leptos::ev::{FocusEvent, MouseEvent};
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, CollectView, CustomAttribute,
    ElementChild, Get, GlobalAttributes, IntoView, Memo, NodeRefAttribute, OnAttribute, SetValue,
    Signal, Update, With, WithValue, component, view,
};
use wa_api::{Graph, GraphEdge, GraphNode};
use wa_domain::PageId;
use wasm_bindgen::JsCast;
use web_sys::{Element, KeyboardEvent, PointerEvent};

use super::card::{Card, LineTip};
use super::draw::{Look, dot, lines, lit};
use super::follow::{follow_goto, follow_panel, keep_fitted, remember};
use super::labels::labelled;
use super::legend::Legend;
use super::listen::on_key;
use super::memory::{self, Lines, Shot};
use super::pointer;
use super::scene::Scene;
use super::select::Selection;
use super::stage::Stage;
use super::ties;
use crate::components::IconButton;
use crate::view::listen::take_zoom;

/// The graph on a stage that fills its box.
#[component]
pub fn GraphCanvas(
    /// What to draw.
    graph: Graph,
    /// The screen's shared state.
    scene: Scene,
    /// The key its view is remembered under.
    shot: Shot,
    /// Draws the graph around another page.
    recentre: Callback<PageId>,
) -> impl IntoView {
    let nodes: Arc<[GraphNode]> = graph.nodes.into();
    let at = stage(Arc::clone(&nodes), graph.edges, scene, shot, recentre);
    let count = nodes.len();
    let look = looks(at, scene);
    let drawn = dots(&nodes, at, scene, look);
    let lines_class = move || match scene.lines.get() {
        Lines::All => "wa-graph__svg",
        Lines::Relations => "wa-graph__svg wa-graph__svg--relations",
        Lines::Links => "wa-graph__svg wa-graph__svg--links",
    };
    view! {
        <div
            class="wa-graph__stage"
            class:wa-graph__stage--linking=move || at.drag.with(Option::is_some)
            node_ref=at.node
            tabindex="0"
            aria-label="Graph. Arrow keys move between pages, Enter opens one beside the graph, + and − zoom."
            on:pointerdown=move |e: PointerEvent| pointer::down(&e, at, scene)
            on:pointermove=move |e: PointerEvent| pointer::moved(&e, at, scene)
            on:pointerup=move |e: PointerEvent| pointer::up(&e, at, scene)
            on:pointercancel=move |e: PointerEvent| pointer::cancel(&e, at)
            on:pointerleave=move |e: PointerEvent| pointer::left(&e, at, scene)
            on:contextmenu=move |e: MouseEvent| e.prevent_default()
            on:keydown=move |e: KeyboardEvent| on_key(&e, at, scene)
            on:focusin=move |e: FocusEvent| focused(&e, at, scene)
            on:focusout=move |_: FocusEvent| scene.pick.update(|pick| pick.hold(None))
        >
            <svg
                class=lines_class
                class:wa-graph__svg--dim=move || look.lit.with(Option::is_some)
                role="group"
                aria-label=format!("Graph of {count} pages")
                viewBox=move || { let (w, h) = at.size.get(); at.camera.get().view_box(w, h) }
            >
                <g class="wa-graph__lines">{lines(at, look.lit)}</g>
                {move || drag_line(at)}
                <g class="wa-graph__dots">{drawn}</g>
            </svg>
            <Card at=at scene=scene />
            <LineTip at=at scene=scene />
            <Legend />
            {zoom_bar(at)}
        </div>
    }
}

/// The stage for these dots, its view remembered or fitted, following what it should.
fn stage(
    nodes: Arc<[GraphNode]>,
    base: Vec<GraphEdge>,
    scene: Scene,
    shot: Shot,
    recentre: Callback<PageId>,
) -> Stage {
    let edges = {
        let nodes = Arc::clone(&nodes);
        Memo::new(move |_| scene.ties.with(|found| ties::lines(&nodes, &base, found)))
    };
    let kept = memory::camera(&shot);
    let at = Stage::new(nodes, edges, kept.unwrap_or_default());
    at.fitted.set_value(kept.is_none());
    keep_fitted(at);
    remember(at, shot);
    follow_panel(at, scene);
    follow_goto(at, scene, recentre);
    take_zoom(at.base);
    at
}

/// What every dot follows: sizes, zoom and which dots the one pointed at lights.
fn looks(at: Stage, scene: Scene) -> Look {
    let lit = Memo::new(move |_| {
        let on = scene
            .pick
            .with(Selection::lit)
            .and_then(|id| at.index(id))?;
        let count = at.nodes.with_value(|nodes| nodes.len());
        Some((on, at.edges.with(|edges| lit(count, edges, on))))
    });
    Look {
        sizes: Memo::new(move |_| at.sizes()),
        scale: Memo::new(move |_| at.camera.get().scale),
        lit,
    }
}

/// The dots, labelled where there is room (those pointed at first).
fn dots(nodes: &Arc<[GraphNode]>, at: Stage, scene: Scene, look: Look) -> impl IntoView + use<> {
    let labels = {
        let nodes = Arc::clone(nodes);
        Memo::new(move |_| {
            let first = look.lit.with(|l| l.as_ref().map(|(_, on)| on.clone()));
            let view = (at.camera.get(), at.size.get());
            labelled(&nodes, view, look.sizes.get(), first.as_deref())
        })
    };
    nodes
        .iter()
        .enumerate()
        .map(|(n, node)| {
            let side = Signal::derive(move || labels.with(|on| on.get(n).copied().flatten()));
            let id = node.id;
            let open = Signal::derive(move || scene.pick.with(|pick| pick.open == Some(id)));
            dot(node, n, look, side, open)
        })
        .collect_view()
}

/// The link being drawn, from its dot to the pointer.
fn drag_line(at: Stage) -> Option<impl IntoView> {
    let (from, (x2, y2)) = at.drag.get()?;
    let (x1, y1) = at
        .nodes
        .with_value(|nodes| nodes.get(from).map(|d| (d.x, d.y)))?;
    Some(view! { <line class="wa-graph__drag" x1=x1 y1=y1 x2=x2 y2=y2 /> })
}

/// A dot reached with the keyboard shows its card.
fn focused(event: &FocusEvent, at: Stage, scene: Scene) {
    let Some(el) = event.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
        return;
    };
    let dot = el
        .get_attribute("data-n")
        .and_then(|n| n.parse::<usize>().ok());
    let keyboard = el.matches(":focus-visible").unwrap_or(false);
    if let Some(id) = dot.and_then(|n| at.id(n)).filter(|_| keyboard) {
        scene.pick.update(|pick| pick.hold(Some(id)));
    }
}

/// Zoom in, zoom out (around the middle) and fit everything again.
fn zoom_bar(at: Stage) -> impl IntoView {
    view! {
        <div class="wa-graph__zoom" on:pointerdown=|e: PointerEvent| e.stop_propagation()>
            <IconButton icon="add" label="Zoom in" on:click=move |_| at.zoom(1.4, None) />
            <IconButton icon="horizontal_rule" label="Zoom out" on:click=move |_| at.zoom(1.0 / 1.4, None) />
            <button type="button" class="wa-btn wa-btn--text wa-graph__fit" on:click=move |_| at.fit(true)>"Fit"</button>
        </div>
    }
}
