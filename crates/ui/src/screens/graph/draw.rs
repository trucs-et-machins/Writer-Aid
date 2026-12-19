//! The lines and dots of the graph. Dots are drawn in screen pixels inside a group scaled
//! back from the view; each kind has an ink and a shape, never colour alone.

use leptos::prelude::{
    ClassAttribute, CollectView, CustomAttribute, ElementChild, Get, IntoAny, IntoView, Memo,
    OnAttribute, Set, Signal, StyleAttribute, With, WithValue, view,
};
use wa_api::{GraphEdge, GraphNode};

use super::labels::{Side, Sizes, label};
use super::stage::Stage;
use super::view::{Shape, ink, shape};

/// Which dot is pointed at, and which dots it lights.
pub type Lit = Memo<Option<(usize, Vec<bool>)>>;

/// What every dot follows: sizes, zoom and what is lit.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    /// Dot and label sizes.
    pub sizes: Memo<Sizes>,
    /// Layout units per pixel.
    pub scale: Memo<f64>,
    /// What is lit.
    pub lit: Lit,
}

/// Every line, redrawn when a relationship adds one.
pub fn lines(at: Stage, lit: Lit) -> impl IntoView {
    move || {
        at.edges.with(|edges| {
            at.nodes.with_value(|nodes| {
                edges
                    .iter()
                    .enumerate()
                    .filter_map(|(i, edge)| line(nodes, i, *edge, at, lit))
                    .collect_view()
            })
        })
    }
}

/// One line with a wider, invisible twin the mouse can rest on.
fn line(
    nodes: &[GraphNode],
    i: usize,
    edge: GraphEdge,
    at: Stage,
    lit: Lit,
) -> Option<impl IntoView + use<>> {
    let end = |n: u32| nodes.get(usize::try_from(n).ok()?);
    let (a, b) = (end(edge.from)?, end(edge.to)?);
    let near = a.hop == Some(0) || b.hop == Some(0);
    let ends = (
        usize::try_from(edge.from).ok(),
        usize::try_from(edge.to).ok(),
    );
    let touches = move || {
        lit.with(|l| {
            l.as_ref()
                .is_some_and(|(on, _)| ends.0 == Some(*on) || ends.1 == Some(*on))
        })
    };
    let (x1, y1, x2, y2) = (a.x, a.y, b.x, b.y);
    Some(view! {
        <g
            class="wa-graph__edge"
            class:wa-graph__edge--near=near
            class:wa-graph__edge--relation=edge.relation
            class:wa-graph__edge--lit=touches
            on:pointerenter=move |_| at.line.set(Some(i))
            on:pointerleave=move |_| at.line.set(None)
        >
            <line class="wa-graph__line" x1=x1 y1=y1 x2=x2 y2=y2 />
            <line class="wa-graph__line-hit" x1=x1 y1=y1 x2=x2 y2=y2 />
        </g>
    })
}

/// One dot with its shape and (when there is room) its label.
pub fn dot(
    node: &GraphNode,
    n: usize,
    look: Look,
    side: Signal<Option<Side>>,
    open: Signal<bool>,
) -> impl IntoView + use<> {
    let Look { sizes, scale, lit } = look;
    let (x, y) = (node.x, node.y);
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
    let lit_here = move || {
        lit.with(|l| {
            l.as_ref()
                .is_some_and(|(_, on)| on.get(n).copied().unwrap_or(false))
        })
    };
    let title = label(&node.title);
    let name = title.clone();
    let gap = {
        let node = node.clone();
        move || sizes.get().gap(&node)
    };
    let ring = (node.hop == Some(0)).then(|| view! { <circle class="wa-graph__ring" r="12.5" /> });
    view! {
        <g
            class=class
            class:wa-graph__dot--lit=lit_here
            class:wa-graph__dot--open=move || open.get()
            data-n=n
            transform=move || format!("translate({x} {y}) scale({})", scale.get())
            role="button"
            tabindex="0"
            aria-label=name
        >
            <g transform=move || format!("scale({})", sizes.get().dot / 7.0)>
                <circle class="wa-graph__hit" r="15" />
                <circle class="wa-graph__halo" r="16" />
                {ring}
                {mark(shape(node.behavior))}
            </g>
            {caption(title, gap, sizes, side)}
        </g>
    }
}

/// The label, on the side `labelled` chose; hidden when there is no room (but shown while
/// the dot is pointed at or focused).
fn caption(
    title: String,
    gap: impl Fn() -> f64 + Send + Sync + Clone + 'static,
    sizes: Memo<Sizes>,
    side: Signal<Option<Side>>,
) -> impl IntoView {
    let left = move || side.get() == Some(Side::Left);
    view! {
        <text
            class="wa-graph__label"
            x=move || if left() { -gap() } else { gap() }
            y=move || sizes.get().font * 0.35
            style:font-size=move || format!("{:.1}px", sizes.get().font)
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
        Shape::Square => view! { <rect class="wa-graph__mark" x="-6.2" y="-6.2" width="12.4" height="12.4" rx="2" /> }.into_any(),
        Shape::Diamond => view! { <rect class="wa-graph__mark" x="-5.6" y="-5.6" width="11.2" height="11.2" transform="rotate(45)" /> }.into_any(),
    }
}

/// The dots lit by pointing at dot `on`: it and its neighbours.
pub fn lit(count: usize, edges: &[GraphEdge], on: usize) -> Vec<bool> {
    let mut lit = vec![false; count];
    let mut light = |n: u32| {
        if let Some(slot) = usize::try_from(n).ok().and_then(|n| lit.get_mut(n)) {
            *slot = true;
        }
    };
    light(u32::try_from(on).unwrap_or(u32::MAX));
    for edge in edges {
        if usize::try_from(edge.from) == Ok(on) {
            light(edge.to);
        } else if usize::try_from(edge.to) == Ok(on) {
            light(edge.from);
        }
    }
    lit
}

#[cfg(test)]
mod tests {
    use wa_api::GraphEdge;

    use super::lit;

    #[test]
    fn pointing_lights_a_dot_and_its_neighbours() {
        let edge = |from, to| GraphEdge {
            from,
            to,
            relation: false,
        };
        let edges = [edge(0, 1), edge(2, 0), edge(2, 3)];
        assert_eq!(lit(4, &edges, 0), [true, true, true, false]);
        assert_eq!(lit(4, &edges, 3), [false, false, true, true]);
    }
}
