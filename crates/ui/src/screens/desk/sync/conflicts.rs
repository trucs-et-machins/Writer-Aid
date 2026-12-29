//! Conflicts to settle: one item per open conflict from `conflict.list`.
//!
//! Each has a link to where it is settled. A page copy also has Delete copy (to the trash, with
//! Undo), and so has a setup or payoff whose passage is gone, which no other screen can delete.
//! When two devices change the same thing, sync keeps the other version: a page copy, a
//! relationship, a passage mark, a setup or payoff, or a map pin.

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get, GetValue,
    IntoView, OnAttribute, RwSignal, Set, SetValue, StoredValue, Update, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{Conflict, DeleteMark, ListConflicts, RestorePage, TrashPage};
use wa_domain::{MarkId, PageId};

use super::super::super::search::kit::count;
use super::line::{Line, line_of};
use crate::components::Icon;
use crate::state::{AppState, use_app};

/// A desk card while conflicts wait; "Review" opens the panel.
#[component]
pub fn ConflictsCard(
    /// Whether the panel is open.
    open: RwSignal<bool>,
) -> impl IntoView {
    let items = follow_conflicts(use_app());
    move || {
        let open_count = items.with(|found| found.as_ref().map_or(0, Vec::len));
        (open_count > 0).then(|| view! {
            <section class="wa-card wa-desk__card wa-desk__card--conflicts" aria-label="Conflicts to settle">
                <h3 class="wa-desk__card-title"><Icon name="sync_problem" />"Conflicts to settle"</h3>
                <p class="wa-desk__figure">{count(open_count, "conflict to settle", "conflicts to settle")}</p>
                <p class="wa-desk__card-text">"Two devices changed the same thing. Both versions are kept until you settle them."</p>
                <div class="wa-desk__card-actions">
                    <button type="button" class="wa-btn wa-btn--text" on:click=move |_| open.set(true)>"Review"</button>
                </div>
            </section>
        })
    }
}

/// What `conflict.list` answers, asked again when the titles or the sync status change.
/// `None` until the first reply. Also refreshes the status, so its count is the same.
fn follow_conflicts(app: AppState) -> RwSignal<Option<Vec<Conflict>>> {
    app.refresh_sync();
    let items = RwSignal::new(None);
    let latest = StoredValue::new(0_u64);
    Effect::new(move |_| {
        app.titles.with(|_| {});
        app.sync.with(|status| status.as_ref().map(|s| s.conflicts));
        let ticket = latest.get_value().wrapping_add(1);
        latest.set_value(ticket);
        spawn_local(async move {
            let reply = app.call(&ListConflicts).await;
            if latest.try_get_value() != Some(ticket) {
                return;
            }
            match reply {
                Ok(found) => {
                    items.try_set(Some(found));
                },
                Err(error) => app.toasts.error(&error),
            }
        });
    });
    items
}

/// The conflicts to settle, each with Open and, for a page copy, Delete copy. Reloaded when
/// the titles or the number of conflicts change; opening the panel refreshes the number.
#[component]
pub fn ConflictList(
    /// Set to false when a copy is opened.
    on_open: Option<RwSignal<bool>>,
) -> impl IntoView {
    let app = use_app();
    let items = follow_conflicts(app);
    move || match items.get() {
        None => EitherOf3::A(view! { <p class="wa-syncpanel__note">"Looking for conflicts…"</p> }),
        Some(list) if list.is_empty() => EitherOf3::B(view! {
            <p class="wa-syncpanel__note">"None. When two devices change the same thing, the other version waits here until you settle it."</p>
        }),
        Some(list) => EitherOf3::C(view! {
            <p class="wa-syncpanel__note">"Open each one, keep what you need, then settle it. Deleted page copies wait in the "<a href="/trash" on:click=move |_| close(on_open)>"trash"</a>"."</p>
            <div class="wa-syncpanel__copies">
                {list.into_iter().map(|item| row(app, items, line_of(&item), copy_of(&item), on_open)).collect_view()}
            </div>
        }),
    }
}

/// Closes the panel the list is in, if any.
fn close(panel: Option<RwSignal<bool>>) {
    if let Some(open) = panel {
        open.set(false);
    }
}

/// What "Delete copy" removes, for the conflicts the list itself can settle.
#[derive(Clone, Copy)]
enum Deletable {
    /// A page copy, to the trash.
    Page(PageId),
    /// A setup or payoff whose passage is gone.
    Mark(MarkId),
}

/// One conflict: what it is, a link to settle it, and Delete copy where the list can.
fn row(
    app: AppState,
    items: RwSignal<Option<Vec<Conflict>>>,
    line: Line,
    copy: Option<Deletable>,
    on_open: Option<RwSignal<bool>>,
) -> impl IntoView {
    let remove = move |what: Deletable| match what {
        Deletable::Page(id) => delete(app, id),
        Deletable::Mark(id) => delete_mark(app, items, id),
    };
    view! {
        <div class="wa-syncpanel__copy">
            <span class="wa-syncpanel__copy-kind">{line.kind}</span>
            <span class="wa-syncpanel__copy-title">{line.title}</span>
            {(!line.note.is_empty()).then(|| view! { <span class="wa-syncpanel__copy-note">{line.note}</span> })}
            <div class="wa-syncpanel__copy-actions">
                <a class="wa-btn wa-btn--text" href=line.href on:click=move |_| close(on_open)>"Open"</a>
                {copy.map(|what| view! {
                    <button type="button" class="wa-btn wa-btn--text wa-syncpanel__delete" on:click=move |_| remove(what)>
                        "Delete copy"
                    </button>
                })}
            </div>
        </div>
    }
}

/// The copy the list can delete itself, if `item` is one.
const fn copy_of(item: &Conflict) -> Option<Deletable> {
    match item {
        Conflict::Page { id, title: _title } => Some(Deletable::Page(*id)),
        Conflict::StoryMark {
            id,
            page: _page,
            page_title: _page_title,
            quote: _quote,
            found,
        } => {
            if *found {
                None
            } else {
                Some(Deletable::Mark(*id))
            }
        },
        Conflict::Relation {
            id: _relation,
            page: _page,
            page_title: _page_title,
            label: _label,
        } => None,
        Conflict::Mark {
            id: _mark,
            page: _page,
            page_title: _page_title,
            quote: _quote,
        } => None,
        Conflict::Pin {
            id: _pin,
            map: _map,
            map_title: _map_title,
            label: _label,
        } => None,
    }
}

/// Deletes a mark copy, then takes it off the list and the count.
fn delete_mark(app: AppState, items: RwSignal<Option<Vec<Conflict>>>, id: MarkId) {
    spawn_local(async move {
        match app.call(&DeleteMark { id }).await {
            Ok(()) => {
                items.try_update(|list| {
                    if let Some(list) = list {
                        list.retain(
                            |it| !matches!(copy_of(it), Some(Deletable::Mark(held)) if held == id),
                        );
                    }
                });
                app.refresh_sync();
                app.toasts.show("Mark deleted");
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Moves a page copy to the trash, with Undo.
fn delete(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&TrashPage { id }).await {
            Ok(()) => {
                app.refresh_session();
                let undo = Callback::new(move |()| restore(app, id));
                app.toasts
                    .with_action("Conflict copy moved to the trash.", "Undo", undo);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Takes a copy back out of the trash.
fn restore(app: AppState, id: PageId) {
    spawn_local(async move {
        match app.call(&RestorePage { id }).await {
            Ok(()) => app.refresh_session(),
            Err(error) => app.toasts.error(&error),
        }
    });
}
