//! The side panel: a page opened from the graph, read without leaving it.
//!
//! Its summary, relationships, sheet, the start of its text and its links; Open page,
//! Centre graph here and Link to…. Beside the stage on wide windows, a sheet over its foot
//! on phones.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, IntoAny,
    IntoView, OnAttribute, Update, With, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::use_navigate;
use wa_domain::PageId;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent, PointerEvent};

use super::preview::Preview;
use super::scene::{Goto, Scene};
use crate::components::{Button, ButtonStyle, IconButton};
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::{count, page_href};
use crate::state::{AppState, use_app};

/// The panel, while a page is open in it.
#[component]
pub fn SidePanel(
    /// The screen's shared state.
    scene: Scene,
) -> impl IntoView {
    let app = use_app();
    Effect::new(move |_| {
        if let Some(id) = scene.pick.with(|pick| pick.open) {
            scene.want(app, id);
        }
    });
    let navigate = use_navigate();
    move || {
        let id = scene.pick.with(|pick| pick.open)?;
        let go = navigate.clone();
        let open = move |_| go(&page_href(id), NavigateOptions::default());
        Some(view! {
            <aside
                class="wa-graph-panel"
                aria-label="Page beside the graph"
                on:pointerdown=|e: PointerEvent| e.stop_propagation()
                on:keydown=move |e: KeyboardEvent| close_on_escape(&e, scene)
            >
                <header class="wa-graph-panel__head">
                    <div class="wa-graph-panel__names">
                        <p class="wa-graph-panel__kind">{move || shown(scene, id).map(|p| p.kind)}</p>
                        <h2 class="wa-graph-panel__title">{move || title(app, id)}</h2>
                    </div>
                    <IconButton icon="close" label="Close" on:click=move |_| scene.pick.update(|pick| pick.open = None) />
                </header>
                <div class="wa-graph-panel__body">{move || body(app, scene, id)}</div>
                <div class="wa-graph-panel__actions">
                    <Button variant=ButtonStyle::Filled icon="article" on:click=open>"Open page"</Button>
                    <Button variant=ButtonStyle::Tonal icon="account_tree" on:click=move |_| scene.goto.update(|g| *g = Some(Goto::Centre(id)))>"Centre graph here"</Button>
                    <Button variant=ButtonStyle::Text icon="add_link" on:click=move |_| scene.relate(id, None)>"Link to…"</Button>
                </div>
            </aside>
        })
    }
}

/// Escape in the panel closes it and hands the keys back to the stage (a second Escape
/// drops the highlight).
fn close_on_escape(event: &KeyboardEvent, scene: Scene) {
    if event.key() != "Escape" {
        return;
    }
    event.prevent_default();
    let stage = event
        .current_target()
        .and_then(|t| t.dyn_into::<Element>().ok())
        .and_then(|panel| panel.closest(".wa-graph__main").ok().flatten())
        .and_then(|main| main.query_selector(".wa-graph__stage").ok().flatten())
        .and_then(|stage| stage.dyn_into::<HtmlElement>().ok());
    scene.pick.update(|pick| pick.open = None);
    if let Some(stage) = stage {
        let _focused = stage.focus();
    }
}

/// The page's preview, once read (tracked).
fn shown(scene: Scene, id: PageId) -> Option<Preview> {
    scene.previews.with(|all| all.get(&id).cloned())
}

/// A page's title from the shared list.
fn title(app: AppState, id: PageId) -> String {
    app.titles.with(|titles| {
        let found = titles.iter().find(|t| t.id == id);
        found.map_or_else(|| "Untitled".to_owned(), |t| shown_title(&t.title))
    })
}

/// Everything under the title; "Reading…" until the page arrives.
fn body(app: AppState, scene: Scene, id: PageId) -> impl IntoView {
    let Some(page) = shown(scene, id) else {
        return view! { <p class="wa-graph-panel__note">"Reading…"</p> }.into_any();
    };
    let summary = (!page.summary.is_empty())
        .then(|| view! { <p class="wa-graph-panel__summary">{page.summary.clone()}</p> });
    let fields = (!page.fields.is_empty()).then(|| {
        let rows = page.fields.iter().map(|(label, value)| view! {
            <div class="wa-graph-panel__field"><dt>{label.clone()}</dt><dd>{value.clone()}</dd></div>
        });
        view! { <dl class="wa-graph-panel__fields">{rows.collect_view()}</dl> }
    });
    let text = page
        .text
        .iter()
        .map(|line| view! { <p>{line.clone()}</p> })
        .collect_view();
    let words = count(usize::try_from(page.words).unwrap_or(0), "word", "words");
    view! {
        {summary}
        {ties(app, scene, id)}
        {fields}
        <section class="wa-graph-panel__text" aria-label="Start of the text">{text}</section>
        <p class="wa-graph-panel__note">{words}</p>
        {links(app, scene, &page)}
    }
    .into_any()
}

/// "Mentor of Iris": each relationship of the page.
fn ties(app: AppState, scene: Scene, id: PageId) -> Option<impl IntoView> {
    let rows: Vec<(String, PageId)> = scene.ties.with(|ties| {
        ties.iter()
            .filter_map(|tie| match (tie.from == id, tie.to == id) {
                (true, _) => Some((tie.label.clone(), tie.to)),
                (_, true) => Some((tie.back.clone(), tie.from)),
                _ => None,
            })
            .collect()
    });
    (!rows.is_empty()).then(|| {
        let items = rows.into_iter().map(|(role, other)| {
            let name = title(app, other);
            view! { <li><span class="wa-graph-panel__role">{role}</span>" "{name}</li> }
        });
        view! { <ul class="wa-graph-panel__ties" aria-label="Relationships">{items.collect_view()}</ul> }
    })
}

/// The pages it links with, as chips that open them here.
fn links(app: AppState, scene: Scene, page: &Preview) -> Option<impl IntoView> {
    (!page.links.is_empty()).then(|| {
        let chips = page.links.iter().map(|&other| {
            let show = move |_| {
                scene.pick.update(|pick| pick.open(other));
                scene.goto.update(|g| *g = Some(Goto::Show(other)));
            };
            view! { <li><button type="button" class="wa-chip wa-chip--assist" on:click=show>{title(app, other)}</button></li> }
        });
        view! {
            <section class="wa-graph-panel__links">
                <h3 class="wa-graph-panel__heading">"Links"</h3>
                <ul class="wa-graph-panel__chips">{chips.collect_view()}</ul>
            </section>
        }
    })
}
