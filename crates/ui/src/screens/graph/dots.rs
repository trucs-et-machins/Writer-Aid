//! One dot or line of the graph. Dots are drawn in screen pixels inside a group scaled
//! back from the view; each kind has an ink and a shape, never colour alone.

use leptos::prelude::{
    Callable, Callback, ClassAttribute, CustomAttribute, ElementChild, Get, IntoAny, IntoView,
    Memo, OnAttribute, Signal, StoredValue, WithValue, view,
};
use wa_api::{GraphEdge, GraphNode};
use wa_domain::PageId;
use web_sys::KeyboardEvent;

use super::gesture::Pointers;
use super::view::{Shape, Side, gap, ink, label, shape};

/// One line; lines touching the centre and relationships have their own look.
pub fn line(nodes: &[GraphNode], edge: GraphEdge) -> impl IntoView + use<> {
    let end = |n: u32| nodes.get(usize::try_from(n).ok()?);
    let (Some(a), Some(b)) = (end(edge.from), end(edge.to)) else {
        return None;
    };
    let near = a.hop == Some(0) || b.hop == Some(0);
    let class = match (near, edge.relation) {
        (true, true) => "wa-graph__line wa-graph__line--near wa-graph__line--relation",
        (true, false) => "wa-graph__line wa-graph__line--near",
        (false, true) => "wa-graph__line wa-graph__line--relation",
        (false, false) => "wa-graph__line",
    };
    Some(view! { <line class=class x1=a.x y1=a.y x2=b.x y2=b.y /> })
}

/// One dot with its shape, its tap area and (when there is room) its label.
pub fn dot(
    node: &GraphNode,
    scale: Memo<f64>,
    side: Signal<Option<Side>>,
    pointers: StoredValue<Pointers>,
    on_open: Callback<PageId>,
) -> impl IntoView + use<> {
    let (x, y, id) = (node.x, node.y, node.id);
    let place = match node.hop {
        Some(0) => " wa-graph__dot--centre",
        Some(1) => " wa-graph__dot--near",
        Some(_) => " wa-graph__dot--far",
        None => "",
    };
    let class = format!(
        "wa-graph__dot wa-graph-ink--{}{place}",
        ink(node.kind.as_str())
    );
    let open = move || {
        if !pointers.with_value(Pointers::dragged) {
            on_open.run(id);
        }
    };
    let key = move |event: KeyboardEvent| {
        if matches!(event.key().as_str(), "Enter" | " ") {
            event.prevent_default();
            on_open.run(id);
        }
    };
    let title = label(&node.title);
    let space = gap(node);
    let (name, tip) = (title.clone(), title.clone());
    let ring = (node.hop == Some(0)).then(|| view! { <circle class="wa-graph__ring" r="12" /> });
    view! {
        <g
            class=class
            transform=move || format!("translate({x} {y}) scale({})", scale.get())
            role="link"
            tabindex="0"
            aria-label=name
            on:click=move |_| open()
            on:keydown=key
        >
            <title>{tip}</title>
            <circle class="wa-graph__hit" r="16" />
            {ring}
            {mark(shape(node.behavior))}
            {caption(title, space, side)}
        </g>
    }
}

/// The label, on the side `labelled` chose; hidden when there is no room (but shown while
/// the dot is pointed at or focused).
fn caption(title: String, space: f64, side: Signal<Option<Side>>) -> impl IntoView {
    let left = move || side.get() == Some(Side::Left);
    view! {
        <text
            class="wa-graph__label"
            x=move || if left() { -space } else { space }
            y="4"
            text-anchor=move || if left() { "end" } else { "start" }
            class:wa-graph__label--off=move || side.get().is_none()
        >
            {title}
        </text>
    }
}

/// The visible mark: circle, square or diamond.
fn mark(shape: Shape) -> impl IntoView {
    match shape {
        Shape::Circle => view! { <circle class="wa-graph__mark" r="7" /> }.into_any(),
        Shape::Square => view! { <rect class="wa-graph__mark" x="-6" y="-6" width="12" height="12" rx="2" /> }.into_any(),
        Shape::Diamond => view! { <rect class="wa-graph__mark" x="-5.5" y="-5.5" width="11" height="11" transform="rotate(45)" /> }.into_any(),
    }
}
