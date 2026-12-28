//! The darlings jar (`/trash/cuts`, the trash's second tab; ADR 0037).
//!
//! Long cuts made on this device, newest first, each to read, put back or keep. `?page=<id>` lists those of one
//! page; `/trash/cuts/:id` ([`read`]) reads one.

pub mod actions;
pub mod ask;
pub mod bar;
pub mod news;
pub mod putback;
pub mod read;
pub mod row;
pub mod text;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, IntoView, Memo, RwSignal, Set,
    StoredValue, With, component, view,
};
use leptos::task::spawn_local;
use leptos_router::hooks::use_location;
use wa_api::{CutEntry, CutList, ListCuts};
use wa_domain::{CutId, PageId};

use self::ask::EmptyDialog;
use self::row::Row;
use self::text::{NOTE, nothing, unreadable};
use super::PaneBody;
use super::page::page_id;
use super::page::text::shown_title;
use super::search::kit::raw_param;
use super::trash::tabs::{Tab, Tabs};
use super::trash::{follow, is_latest, next};
use crate::components::{Button, ButtonStyle, EmptyState, TopBar};
use crate::state::{AppState, use_app};

/// The address of the list.
pub const HREF: &str = "/trash/cuts";

/// The address of the list, of one page's cuts if there is one.
pub fn list_href(page: Option<PageId>) -> String {
    page.map_or_else(|| HREF.to_owned(), |id| format!("{HREF}?page={id}"))
}

/// The address of one cut, opened from the list of `page` if there is one.
pub fn cut_href(id: CutId, page: Option<PageId>) -> String {
    let from = page.map_or_else(String::new, |page| format!("?page={page}"));
    format!("{HREF}/{id}{from}")
}

/// The page a query string limits the list to.
pub fn page_in(search: &str) -> Option<PageId> {
    raw_param(search, "page").and_then(page_id)
}

/// The cuts to list: all of them, or those of one page.
pub fn of_page(cuts: &[CutEntry], page: Option<PageId>) -> Vec<CutEntry> {
    let wanted = |cut: &&CutEntry| page.is_none_or(|page| cut.page == page);
    cuts.iter().filter(wanted).cloned().collect()
}

/// The list of cuts.
#[component]
pub fn CutsScreen() -> impl IntoView {
    let app = use_app();
    let jar = load(app);
    let location = use_location();
    let page = Memo::new(move |_| page_in(&location.search.get()));
    let asking = RwSignal::new(ask::asked_at_start());
    let list = move || match jar.get() {
        None => EitherOf3::A(view! { <p class="wa-trash__count">"Opening the jar…"</p> }),
        Some(held) if held.cuts.is_empty() && held.unreadable == 0 => {
            let keep = app.settings.with(|settings| settings.cuts.keep);
            EitherOf3::B(view! {
                <EmptyState icon="history" title="No cuts" body=nothing(keep) />
            })
        },
        Some(held) => EitherOf3::C(filled(&held, page.get(), asking)),
    };
    view! {
        <TopBar title="Trash" back="/" />
        <PaneBody>
            <div class="wa-trash">
                <Tabs tab=Tab::Cuts />
                {list}
            </div>
        </PaneBody>
        <EmptyDialog open=asking jar=jar />
    }
}

/// The list and what is said above it.
fn filled(held: &CutList, page: Option<PageId>, asking: RwSignal<bool>) -> impl IntoView + use<> {
    let cuts = of_page(&held.cuts, page);
    let none_here = page.is_some() && cuts.is_empty();
    let damaged = unreadable(held.unreadable);
    view! {
        <div class="wa-trash__head">
            <p class="wa-trash__count">{NOTE}</p>
            {page.is_none().then(|| view! {
                <Button variant=ButtonStyle::Text class="wa-btn--danger" on:click=move |_| asking.set(true)>
                    "Empty cuts…"
                </Button>
            })}
        </div>
        {page.map(|page| view! { <OnePage page=page /> })}
        {damaged.filter(|_| page.is_none()).map(|line| view! { <p class="wa-trash__count">{line}</p> })}
        {none_here.then(|| view! { <p class="wa-trash__count">"No cuts from this page are in the jar."</p> })}
        <ul class="wa-trash__list">
            {cuts.into_iter().map(|cut| view! { <Row cut=cut from=page /> }).collect_view()}
        </ul>
    }
}

/// Says that only one page's cuts are listed, with the way to all of them.
#[component]
fn OnePage(
    /// That page.
    page: PageId,
) -> impl IntoView {
    let app = use_app();
    let title = move || {
        app.titles.with(|titles| {
            let entry = titles.iter().find(|entry| entry.id == page);
            entry.map_or_else(
                || "Only from one page".to_owned(),
                |entry| format!("Only from “{}”", shown_title(&entry.title)),
            )
        })
    };
    view! {
        <div class="wa-cuts__filter">
            <p class="wa-cuts__filter-text">{title}</p>
            <a class="wa-btn wa-btn--tonal" href=HREF>"Show all cuts"</a>
        </div>
    }
}

/// What the jar holds: read now, and again when pages change or a sync round ends.
pub fn load(app: AppState) -> RwSignal<Option<CutList>> {
    let jar = RwSignal::new(None::<CutList>);
    let latest = StoredValue::new(0_u64);
    follow(app, move || {
        let ticket = next(latest);
        spawn_local(async move {
            let reply = app.call(&ListCuts).await;
            if !is_latest(latest, ticket) {
                return;
            }
            match reply {
                Ok(held) => jar.set(Some(held)),
                Err(error) => app.toasts.error(&error),
            }
        });
    });
    jar
}
