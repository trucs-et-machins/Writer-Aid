//! The side panel (a sheet on phones), as on the graph.
//!
//! A scene with its date, chapter,
//! characters and synopsis, or a character with their life, scenes, longest absence and
//! markers; Open and Show in graph.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoAny, IntoView,
    OnAttribute, Set, WithValue, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_domain::PageId;
use web_sys::{KeyboardEvent, PointerEvent};

use super::board::{Board, Open};
use super::model::Model;
use crate::components::{Button, ButtonStyle, IconButton};
use crate::screens::graph;
use crate::screens::search::kit::{count, page_href};

/// The panel, while something is open in it.
pub fn side(board: Board) -> impl IntoView {
    let navigate = use_navigate();
    move || {
        let open = board.open.get()?;
        let (kind, title, page, body, verb) = board.model.with_value(|m| match open {
            Open::Scene(n) => scene(board, m, n),
            Open::Person(n) => person(m, n),
        })?;
        let go = navigate.clone();
        let graph_go = navigate.clone();
        let close = move |e: KeyboardEvent| {
            if e.key() == "Escape" {
                e.prevent_default();
                board.open.set(None);
            }
        };
        Some(view! {
            <aside class="wa-graph-panel wa-vtl-panel" aria-label="Beside the timeline"
                on:pointerdown=|e: PointerEvent| e.stop_propagation() on:keydown=close>
                <header class="wa-graph-panel__head">
                    <div class="wa-graph-panel__names">
                        <p class="wa-graph-panel__kind">{kind}</p>
                        <h2 class="wa-graph-panel__title">{title}</h2>
                    </div>
                    <IconButton icon="close" label="Close" on:click=move |_| board.open.set(None) />
                </header>
                <div class="wa-graph-panel__body">{body}</div>
                <div class="wa-graph-panel__actions">
                    <Button variant=ButtonStyle::Filled icon="article"
                        on:click=move |_| go(&page_href(page), NavigateOptions::default())>{verb}</Button>
                    <Button variant=ButtonStyle::Tonal icon="account_tree"
                        on:click=move |_| graph_go(&graph::href(page), NavigateOptions::default())>"Show in graph"</Button>
                </div>
            </aside>
        })
    }
}

type Panel = (
    String,
    String,
    PageId,
    leptos::prelude::AnyView,
    &'static str,
);

/// A scene: chapter and part, date, synopsis, its characters as chips.
fn scene(board: Board, model: &Model, n: usize) -> Option<Panel> {
    let block = model.blocks.get(n)?;
    let groups: Vec<String> = [block.chapter, block.part]
        .into_iter()
        .filter_map(|g| model.group(g))
        .collect();
    let kind = if groups.is_empty() {
        "Scene".to_owned()
    } else {
        groups.join(" · ")
    };
    let chips = block.people.iter().filter_map(|&who| {
        let name = model.people.get(who)?.title.clone();
        Some(view! {
            <li><button type="button" class="wa-chip wa-chip--assist"
                on:click=move |_| board.open.set(Some(Open::Person(who)))>{name}</button></li>
        })
    });
    let chips: Vec<_> = chips.collect();
    let synopsis = (!block.synopsis.is_empty())
        .then(|| view! { <p class="wa-graph-panel__summary">{block.synopsis.clone()}</p> });
    let body = view! {
        <p class="wa-vtl-panel__when">{block.when.clone()}</p>
        {synopsis}
        <section class="wa-graph-panel__links">
            <h3 class="wa-graph-panel__heading">"Characters"</h3>
            {if chips.is_empty() {
                view! { <p class="wa-graph-panel__note">"No character is named in this scene."</p> }.into_any()
            } else {
                view! { <ul class="wa-graph-panel__chips">{chips.collect_view()}</ul> }.into_any()
            }}
        </section>
    };
    Some((
        kind,
        block.title.clone(),
        block.page,
        body.into_any(),
        "Open scene",
    ))
}

/// A character: life, scenes, longest absence, markers.
fn person(model: &Model, n: usize) -> Option<Panel> {
    let who = model.people.get(n)?;
    let scenes = count(who.blocks.len(), "dated scene", "dated scenes");
    let first = who.blocks.first().and_then(|b| model.blocks.get(*b));
    let last = who.blocks.last().and_then(|b| model.blocks.get(*b));
    let span = first
        .zip(last)
        .map(|(a, b)| format!("From “{}” to “{}”", a.title, b.title));
    let away = model.longest_gap(n).and_then(|(days, after)| {
        let after = model.blocks.get(after)?;
        let days = format!("{days:.0}").parse::<usize>().unwrap_or(0).max(1);
        Some(format!(
            "Longest absence: {} after “{}”",
            count(days, "day", "days"),
            after.title
        ))
    });
    let marks = who.markers.iter().filter_map(|&k| {
        let m = model.markers.get(k)?;
        Some(view! { <li><span class="wa-graph-panel__role">{m.title.clone()}</span>" · "{m.detail.clone()}</li> })
    });
    let marks: Vec<_> = marks.collect();
    let body = view! {
        {(!who.life.is_empty()).then(|| view! { <p class="wa-graph-panel__summary">{who.life.clone()}</p> })}
        <p>{format!("In {scenes}.")}</p>
        {span.map(|s| view! { <p class="wa-graph-panel__note">{s}</p> })}
        {away.map(|s| view! { <p>{s}</p> })}
        {(!marks.is_empty()).then(|| view! { <ul class="wa-graph-panel__ties" aria-label="Markers">{marks.collect_view()}</ul> })}
    };
    Some((
        "Character".to_owned(),
        who.title.clone(),
        who.page,
        body.into_any(),
        "Open page",
    ))
}
