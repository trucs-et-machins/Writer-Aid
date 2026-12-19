//! The graph (`/graph`, `/graph?of=<id>`): pages as dots, links and relationships as lines.
//!
//! Around a page it reaches a few links away (1, 2, 3 or all); kind chips hide kinds.
//! Reached from the wiki and the page menu; a tap on a dot opens the page.

pub mod canvas;
pub mod dots;
pub mod gesture;
pub mod view;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, GetValue, GlobalAttributes, IntoView, Memo, RwSignal, Set, StoredValue, Update,
    UpdateValue, With, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate};
use wa_api::{GetGraph, Graph, GraphKind};
use wa_domain::{KindKey, PageId};

use self::canvas::GraphCanvas;
use self::view::ink;
use super::page::page_id;
use super::page::text::shown_title;
use super::search::kit::{page_href, param};
use crate::components::{Chip, ChipStyle, EmptyState, Segmented, TopBar};
use crate::state::{AppState, use_app};

/// The address of the graph around a page.
pub fn href(id: PageId) -> String {
    format!("/graph?of={id}")
}

/// Hop choices: links away from the centre (`None`: any distance).
const HOPS: [(Option<u8>, &str); 4] = [
    (Some(1), "1"),
    (Some(2), "2"),
    (Some(3), "3"),
    (None, "All"),
];

/// The graph screen.
#[component]
pub fn GraphScreen() -> impl IntoView {
    let app = use_app();
    let center = Memo::new(move |_| page_id(&param(&use_location().search.get(), "of")?));
    let hops = RwSignal::new(Some(2_u8));
    let hidden = RwSignal::new(Vec::<KindKey>::new());
    let graph = RwSignal::new(None::<Graph>);
    let asked = StoredValue::new(0_u32);
    Effect::new(move |_| {
        let call = GetGraph {
            center: center.get(),
            hops: hops.get(),
            hidden: hidden.get(),
        };
        load(app, call, graph, asked);
    });
    let navigate = use_navigate();
    let open =
        Callback::new(move |id: PageId| navigate(&page_href(id), NavigateOptions::default()));
    let title = move || {
        graph.with(|g| {
            let centre = g
                .as_ref()
                .and_then(|g| g.nodes.first())
                .filter(|n| n.hop == Some(0));
            centre.map_or_else(|| "Graph".to_owned(), |n| shown_title(&n.title))
        })
    };
    let back = center
        .get_untracked()
        .map_or_else(|| "/wiki".to_owned(), page_href);
    let body = move || match graph.get() {
        None => EitherOf3::A(view! { <p class="wa-graph__note">"Drawing the graph…"</p> }),
        Some(found) if found.nodes.is_empty() => EitherOf3::B(view! {
            <EmptyState icon="link" title="Nothing to draw" body="Link pages with [[double brackets]], and they show here as dots and lines." />
        }),
        Some(found) => EitherOf3::C(view! { <GraphCanvas graph=found on_open=open /> }),
    };
    view! {
        <TopBar title=title overline="Graph" back=back />
        <div class="wa-pane__body wa-graph">
            <div class="wa-graph__bar">
                {move || center.get().is_some().then(|| view! {
                    <Segmented label="Links away" options=HOPS.to_vec() selected=hops on_select=move |n| hops.set(n) />
                })}
                {move || graph.with(|g| g.as_ref().map(|g| chips(&g.kinds, hidden)))}
            </div>
            {move || graph.with(|g| g.as_ref().and_then(count))}
            {body}
        </div>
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

fn toggle(hidden: RwSignal<Vec<KindKey>>, kind: &KindKey) {
    hidden.update(|list| {
        if let Some(at) = list.iter().position(|k| k == kind) {
            list.remove(at);
        } else {
            list.push(kind.clone());
        }
    });
}

/// Asks for the graph; a reply to an older question (the writer changed a filter since) is dropped.
fn load(app: AppState, call: GetGraph, graph: RwSignal<Option<Graph>>, asked: StoredValue<u32>) {
    asked.update_value(|n| *n = n.wrapping_add(1));
    let mine = asked.get_value();
    spawn_local(async move {
        let reply = app.call(&call).await;
        if asked.try_get_value() != Some(mine) {
            return;
        }
        match reply {
            Ok(found) => graph.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
}
