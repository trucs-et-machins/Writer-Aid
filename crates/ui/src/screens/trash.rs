//! The trash (`/trash`): pages moved there, newest first, each read, restored or deleted for
//! good (ADR 0036).
//!
//! Nothing leaves it on its own. `/trash/:id` ([`read`]) reads one page. Its
//! second tab ([`tabs`]) is the darlings jar, [`super::cuts`].

pub mod actions;
pub mod ask;
pub mod read;
pub mod row;
pub mod tabs;
pub mod text;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoView,
    Memo, RwSignal, Set, SetValue, StoredValue, Track, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ListTrash, TrashEntry};

use self::ask::{Asked, DeleteDialog};
use self::row::Row;
use self::tabs::{Tab, Tabs};
use self::text::summary;
use super::PaneBody;
use super::page::changes;
use super::search::kit::raw_param;
use crate::components::{Button, ButtonStyle, EmptyState, TopBar};
use crate::state::{AppState, use_app};

/// The address of the trash.
pub const HREF: &str = "/trash";

/// The trash screen.
#[component]
pub fn TrashScreen() -> impl IntoView {
    let app = use_app();
    let entries = RwSignal::new(None::<Vec<TrashEntry>>);
    let asked = RwSignal::new(None::<Asked>);
    reload(app, entries);
    open_asked(entries, asked);
    let list = move || match entries.get() {
        None => EitherOf3::A(view! { <p class="wa-trash__count">"Opening the trash…"</p> }),
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <EmptyState icon="delete" title="The trash is empty" body="Pages you move to the trash wait here, with their snapshots, until you restore them or delete them for good." />
        }),
        Some(list) => {
            let all = list.clone();
            EitherOf3::C(view! {
                <div class="wa-trash__head">
                    <p class="wa-trash__count">{summary(&list)}</p>
                    <Button
                        variant=ButtonStyle::Text
                        class="wa-btn--danger"
                        on:click=move |_| asked.set(Some(Asked::All(all.clone())))
                    >
                        "Delete all…"
                    </Button>
                </div>
                <ul class="wa-trash__list">
                    {list.into_iter().map(|entry| view! { <Row entry=entry asked=asked /> }).collect_view()}
                </ul>
            })
        },
    };
    view! {
        <TopBar title="Trash" back="/" />
        <PaneBody>
            <div class="wa-trash">
                <Tabs tab=Tab::Pages />
                {list}
            </div>
        </PaneBody>
        <DeleteDialog asked=asked on_done=move |()| {} />
    }
}

/// Reads the trash now, and again when pages change or a sync round ends.
fn reload(app: AppState, entries: RwSignal<Option<Vec<TrashEntry>>>) {
    let latest = StoredValue::new(0_u64);
    follow(app, move || {
        let ticket = next(latest);
        spawn_local(async move {
            let reply = app.call(&ListTrash).await;
            if !is_latest(latest, ticket) {
                return;
            }
            match reply {
                Ok(found) => entries.set(Some(found)),
                Err(error) => app.toasts.error(&error),
            }
        });
    });
}

/// Runs `load` now, and again when pages change or a sync round ends.
pub fn follow(app: AppState, load: impl Fn() + 'static) {
    let synced = Memo::new(move |_| app.sync.with(|sync| sync.as_ref()?.last_success));
    Effect::new(move |_| {
        changes::track();
        synced.track();
        load();
    });
}

/// Numbers a request, so an older reply is dropped.
pub fn next(latest: StoredValue<u64>) -> u64 {
    use leptos::prelude::GetValue as _;
    let ticket = latest.get_value().wrapping_add(1);
    latest.set_value(ticket);
    ticket
}

/// Whether the reply to request `ticket` is still wanted: none came after, the screen is up.
pub fn is_latest(latest: StoredValue<u64>, ticket: u64) -> bool {
    use leptos::prelude::GetValue as _;
    latest.try_get_value() == Some(ticket)
}

/// The demo's `?trash=one|all` opens the question about the first page, or about all.
fn open_asked(entries: RwSignal<Option<Vec<TrashEntry>>>, asked: RwSignal<Option<Asked>>) {
    if !cfg!(feature = "demo") {
        return;
    }
    let search = crate::start::search();
    let which = raw_param(&search, "trash").unwrap_or_default().to_owned();
    let opened = RwSignal::new(false);
    Effect::new(move |_| {
        let Some(list) = entries.get().filter(|_| !opened.get_untracked()) else {
            return;
        };
        opened.set(true);
        let first = list.first().cloned();
        match which.as_str() {
            "one" => asked.set(first.map(|it| Asked::One(Box::new(it)))),
            "all" => asked.set(Some(Asked::All(list))),
            _ => {},
        }
    });
}
