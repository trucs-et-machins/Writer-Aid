//! The controls above the stage: links away and the centre's chip, which lines, kind chips,
//! the search box, and a note when the graph was cut to its nearest pages.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes,
    IntoView, RwSignal, Set, Signal, With, component, view,
};
use wa_api::{Graph, GraphKind};
use wa_domain::{KindKey, PageId};

use super::address::WHOLE;
use super::memory::Lines;
use super::scene::Scene;
use super::search::GraphSearch;
use super::toggle;
use super::view::ink;
use crate::components::{Chip, ChipStyle, Icon, Segmented};
use crate::screens::page::text::shown_title;

/// Hop choices: links away from the centre (`None`: any distance).
const HOPS: [(Option<u8>, &str); 4] = [
    (Some(1), "1"),
    (Some(2), "2"),
    (Some(3), "3"),
    (None, "All"),
];

/// Line choices.
const LINES: [(Lines, &str); 3] = [
    (Lines::All, "All lines"),
    (Lines::Relations, "Relationships"),
    (Lines::Links, "Links"),
];

/// The bar.
#[component]
pub fn Bar(
    /// The graph drawn, once read.
    graph: RwSignal<Option<Graph>>,
    /// The screen's shared state.
    scene: Scene,
    /// Links away from the centre.
    hops: RwSignal<Option<u8>>,
    /// Kinds left out.
    hidden: RwSignal<Vec<KindKey>>,
) -> impl IntoView {
    let pages = Signal::derive(move || {
        graph.with(|g| {
            g.iter()
                .flat_map(|g| &g.nodes)
                .map(|n| (n.id, n.title.clone()))
                .collect::<Vec<(PageId, String)>>()
        })
    });
    view! {
        <div class="wa-graph__bar">
            <GraphSearch pages=pages scene=scene />
            <div class="wa-graph__filters">
                {move || scene.centre.get().is_some().then(|| view! {
                    <Segmented label="Links away" options=HOPS.to_vec() selected=hops on_select=move |n| hops.set(n) />
                    {centred(graph)}
                })}
                <Segmented label="Lines shown" options=LINES.to_vec() selected=scene.lines on_select=move |l| scene.lines.set(l) />
                {move || graph.with(|g| g.as_ref().map(|g| chips(&g.kinds, hidden)))}
            </div>
        </div>
        {move || graph.with(|g| g.as_ref().and_then(count))}
    }
}

/// "Centred on Iris ×": the × leaves the centre for the whole graph.
fn centred(graph: RwSignal<Option<Graph>>) -> impl IntoView {
    let name = move || {
        graph.with(|g| {
            let centre = g.as_ref()?.nodes.first().filter(|n| n.hop == Some(0))?;
            Some(shown_title(&centre.title))
        })
    };
    let label = move || {
        name().map_or_else(
            || "Show the whole graph".to_owned(),
            |name| format!("Centred on {name}. Show the whole graph"),
        )
    };
    view! {
        <a class="wa-chip wa-chip--assist wa-graph__centred" href=WHOLE aria-label=label title="Show the whole graph">
            <span class="wa-graph__centred-text">"Centred on "<strong>{name}</strong></span>
            <Icon name="close" />
        </a>
    }
}

/// One filter chip per kind, in its ink: on shows the kind, off hides it.
fn chips(kinds: &[GraphKind], hidden: RwSignal<Vec<KindKey>>) -> impl IntoView + use<> {
    let chips = kinds
        .iter()
        .map(|kind| {
            let key = kind.kind.clone();
            let shown = !hidden.with(|h| h.contains(&key));
            let class = format!("wa-graph__kind wa-graph-ink--{}", ink(key.as_str()));
            let text = format!("{} {}", kind.label, kind.count);
            view! {
                <span class=class>
                    <Chip variant=ChipStyle::Filter selected=shown on:click=move |_| toggle(hidden, &key)>{text}</Chip>
                </span>
            }
        })
        .collect_view();
    view! { <div class="wa-graph__kinds" role="group" aria-label="Kinds shown">{chips}</div> }
}

/// "Showing the 200 nearest of 640 pages", when the cap left some out.
fn count(graph: &Graph) -> Option<impl IntoView + use<>> {
    let shown = graph.nodes.len();
    let total = usize::try_from(graph.total).unwrap_or(usize::MAX);
    (total > shown).then(|| {
        let which = if graph.nodes.first().is_some_and(|n| n.hop == Some(0)) {
            "nearest"
        } else {
            "most linked"
        };
        view! { <p class="wa-graph__note">{format!("Showing the {shown} {which} of {total} pages.")}</p> }
    })
}
