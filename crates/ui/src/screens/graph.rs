//! The graph (`/graph`, `/graph?of=<id>`): pages as dots, links and relationships as lines.
//!
//! Around a page it reaches a few links away (1, 2, 3, or all: the whole vault, the centre
//! ringed); a chip leaves the centre for the whole graph; kind chips hide kinds, a toggle
//! picks the lines. Pointing at a dot shows its card; a tap opens the page in a side
//! panel; dragging from dot to dot adds a relationship. Reached from the wiki and the page
//! menu. `?open=<id>` opens a page in the panel, `?card=<id>` shows a card, `?hops=1|2|3|all`
//! picks the hops (for shots).

pub mod address;
pub mod bar;
pub mod canvas;
pub mod card;
pub mod draw;
pub mod follow;
pub mod gesture;
pub mod glide;
pub mod keys;
pub mod labels;
pub mod legend;
pub mod listen;
pub mod memory;
pub mod pointer;
pub mod preview;
pub mod scene;
pub mod search;
pub mod select;
pub mod side;
pub mod stage;
pub mod ties;
pub mod view;
pub mod wheel;

use leptos::either::EitherOf3;
use leptos::prelude::{
    Callback, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GetValue, IntoView, Memo,
    RwSignal, Set, StoredValue, Update, UpdateValue, With, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate};
use wa_api::{GetGraph, Graph};
use wa_domain::{KindKey, PageId};

use self::address::{ask, centre_in, hops_in};
use self::bar::Bar;
use self::canvas::GraphCanvas;
use self::follow::shot_of;
use self::memory::{Filters, Shot, filters, keep_filters};
use self::scene::Scene;
use self::side::SidePanel;
use super::page::details::relations::editor::Editor;
use super::page::text::shown_title;
use super::page::{changes, page_id};
use super::search::kit::{page_href, param};
use crate::components::{EmptyState, TopBar};
use crate::state::{AppState, use_app};

/// The address of the graph around a page.
pub fn href(id: PageId) -> String {
    format!("/graph?of={id}")
}

/// The graph screen.
#[component]
pub fn GraphScreen() -> impl IntoView {
    let app = use_app();
    let search = use_location().search;
    let center = Memo::new(move |_| centre_in(&search.get()));
    let kept = filters();
    let hops = RwSignal::new(hops_in(&search.get_untracked(), kept.hops));
    let hidden = RwSignal::new(kept.hidden);
    let scene = Scene::new(center, kept.lines);
    start(scene, &search.get_untracked());
    let graph = RwSignal::new(None::<Graph>);
    follow_filters(app, scene, graph, (hops, hidden));
    reload(app, scene);
    let navigate = use_navigate();
    let recentre = Callback::new(move |id: PageId| navigate(&href(id), NavigateOptions::default()));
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
    let body = move || {
        let shot = shot_of(
            center.get_untracked(),
            hops.get_untracked(),
            &hidden.get_untracked(),
        );
        drawing(graph.get(), scene, shot, recentre)
    };
    view! {
        <TopBar title=title overline="Graph" back=back />
        <div class="wa-pane__body wa-graph">
            <Bar graph=graph scene=scene hops=hops hidden=hidden />
            <div class="wa-graph__main" class:wa-graph__main--panel=move || scene.pick.with(|p| p.open.is_some())>
                {body}
                <SidePanel scene=scene />
            </div>
            <Editor open=scene.dialog.0 form=scene.dialog.1 />
        </div>
    }
}

/// The stage once the graph is read, or a note.
fn drawing(
    graph: Option<Graph>,
    scene: Scene,
    shot: Shot,
    recentre: Callback<PageId>,
) -> impl IntoView {
    match graph {
        None => EitherOf3::A(view! { <p class="wa-graph__note">"Drawing the graph…"</p> }),
        Some(found) if found.nodes.is_empty() => EitherOf3::B(view! {
            <EmptyState icon="link" title="Nothing to draw" body="Link pages with [[double brackets]], and they show here as dots and lines." />
        }),
        Some(found) => EitherOf3::C(
            view! { <GraphCanvas graph=found scene=scene shot=shot recentre=recentre /> },
        ),
    }
}

/// Reads the graph again when a filter changes, and keeps the filters for the session.
fn follow_filters(
    app: AppState,
    scene: Scene,
    graph: RwSignal<Option<Graph>>,
    (hops, hidden): (RwSignal<Option<u8>>, RwSignal<Vec<KindKey>>),
) {
    let asked = StoredValue::new(0_u32);
    Effect::new(move |_| {
        let call = ask(scene.centre.get(), hops.get(), hidden.get());
        load(app, call, graph, asked);
    });
    Effect::new(move |_| {
        let lines = scene.lines.get();
        keep_filters(Filters {
            hops: hops.get(),
            hidden: hidden.get(),
            lines,
        });
    });
}

/// Opens what the address asks for: `?open=` in the panel, `?card=` as a card.
fn start(scene: Scene, search: &str) {
    let asked = |key: &str| {
        let raw = param(search, key)?;
        page_id(&raw)
    };
    if let Some(id) = asked("open") {
        scene.pick.update(|pick| pick.open(id));
    }
    if let Some(id) = asked("card") {
        scene.pick.update(|pick| pick.hold(Some(id)));
    }
}

/// Reads relationships now and after each change; drops previews when pages change.
fn reload(app: AppState, scene: Scene) {
    Effect::new(move |_| {
        changes::track_relations();
        scene.load_ties(app);
    });
    Effect::new(move |was: Option<u64>| {
        let now = changes::track();
        if was.is_some() {
            scene.forget();
        }
        now
    });
}

/// Hides a kind, or shows it again.
pub fn toggle(hidden: RwSignal<Vec<KindKey>>, kind: &KindKey) {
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
