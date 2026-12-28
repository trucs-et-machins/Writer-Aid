//! Replace (`/replace`): a word or phrase across the book, each place ticked or left (ADR 0039).
//!
//! `?q=` and `?with=` fill the fields, `?in=<id>` picks a book, part, chapter or scene, and
//! `?wiki` adds the wiki and notes. The demo's `?done` replaces at once, `?done=undone` takes
//! it back too.

pub mod act;
pub mod done;
pub mod form;
pub mod page;
pub mod state;
pub mod text;
pub mod ticks;

use leptos::either::EitherOf4;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoView,
    OnAttribute, PropAttribute, RwSignal, Set, Show, StoredValue, Update, With, WithValue,
    component, event_target_checked, view,
};
use leptos_router::hooks::use_location;
use wa_api::ReplaceList;
use wa_domain::PageId;

use self::done::DoneCard;
use self::form::Form;
use self::page::PageGroup;
use self::state::Replacing;
use self::text::{button, copies_line, follow_line, named_line, summary, wrong_line};
use super::PaneBody;
use super::page::changes;
use super::page::text::shown_title;
use super::search::kit::{page_href, raw_param};
use crate::components::{Button, Chip, EmptyState, TopBar};
use crate::state::use_app;

/// More places than this start with their pages folded.
const FOLD_AT: usize = 200;

/// The address of the screen, looking for `find` everywhere.
pub fn href_for(find: &str) -> String {
    let find = String::from(js_sys::encode_uri_component(find.trim()));
    format!("/replace?q={find}&wiki")
}

/// The address of the screen, looking in one part of the manuscript.
pub fn href_in(page: PageId) -> String {
    format!("/replace?in={page}")
}

/// The replace screen.
#[component]
pub fn ReplaceScreen() -> impl IntoView {
    let app = use_app();
    let state = Replacing::new(&use_location().search.get_untracked());
    state.follow(app);
    preview(state);
    let list = move || match state.shown.get() {
        None if state.find.with(|find| find.trim().is_empty()) => EitherOf4::A(view! {
            <EmptyState
                icon="search"
                title="Rename or fix it everywhere"
                body="Type a name or a phrase. You see every place before anything changes, and you can take it all back."
            />
        }),
        None => EitherOf4::B(view! { <p class="wa-find__count">"Looking…"</p> }),
        Some(shown) if shown.list.pages.is_empty() => EitherOf4::C(view! {
            <Notes list=shown.list />
            <Show when=move || state.done.with(Option::is_none)>
                <EmptyState icon="search" title="Nothing to replace" body="No place holds these words here. Try another part of the book, or parts of words." />
            </Show>
        }),
        Some(shown) => EitherOf4::D(view! { <Places state=state list=shown.list /> }),
    };
    view! {
        <TopBar title="Replace" back="/search?tab=text" />
        <PaneBody class="wa-replace-body">
            <div class="wa-replace">
                <Form state=state />
                <DoneCard state=state />
                {list}
            </div>
            <Show when=move || state.shown.with(|it| it.as_ref().is_some_and(|it| !it.list.pages.is_empty()))>
                <Bar state=state />
            </Show>
        </PaneBody>
    }
}

/// The places, page by page.
#[component]
fn Places(state: Replacing, list: ReplaceList) -> impl IntoView {
    let total: usize = list.pages.iter().map(|page| page.spots.len()).sum();
    let pages = list.pages.clone();
    let count = summary(total, pages.len(), list.more);
    let all = StoredValue::new(list.pages.clone());
    let ticked = move || {
        state
            .flipped
            .with(|flipped| all.with_value(|all| ticks::count(all, flipped).0))
    };
    let turn = move |on: bool| {
        state
            .flipped
            .update(|flipped| all.with_value(|all| ticks::set_all(all, flipped, on)));
    };
    let wrong = {
        let pages = pages.clone();
        move || wrong_line(state.flipped.with(|flipped| ticks::hinted(&pages, flipped)))
    };
    view! {
        <Notes list=list />
        <label class="wa-check wa-replace__all">
            <input
                type="checkbox"
                class="wa-check__box"
                prop:checked=move || ticked() == total
                prop:indeterminate=move || (1..total).contains(&ticked())
                on:change=move |event| turn(event_target_checked(&event))
            />
            {count}
        </label>
        {move || wrong().map(|line| view! { <p class="wa-replace__note">{line}</p> })}
        <div class="wa-replace__pages">
            {pages
                .into_iter()
                .map(|page| view! { <PageGroup state=state page=page open=total <= FOLD_AT /> })
                .collect_view()}
        </div>
    }
}

/// What the list leaves out: pages called this, and conflict copies.
#[component]
fn Notes(list: ReplaceList) -> impl IntoView {
    let copies = copies_line(list.copies);
    let follow = follow_line(list.follow);
    let lead = named_line(list.named.len());
    let named = (!list.named.is_empty()).then(|| {
        let links = list.named.into_iter().map(|page| {
            view! { <Chip icon="edit" href=page_href(page.id)>{shown_title(&page.title)}</Chip> }
        });
        view! {
            <section class="wa-replace__named">
                <p>{lead}" "{follow}</p>
                <div class="wa-chip-set">{links.collect_view()}</div>
            </section>
        }
    });
    view! {
        {named}
        {copies.map(|line| view! { <p class="wa-replace__note">{line}</p> })}
    }
}

/// The one button, always in reach.
#[component]
fn Bar(state: Replacing) -> impl IntoView {
    let app = use_app();
    let ticked = move || {
        state.shown.with(|shown| {
            state.flipped.with(|flipped| {
                shown
                    .as_ref()
                    .map_or((0, 0), |shown| ticks::count(&shown.list.pages, flipped))
            })
        })
    };
    let label = move || {
        state
            .with
            .with(|with| button(ticked(), with.trim().is_empty()))
    };
    let off = move || ticked().0 == 0 || !state.is_current() || changes::busy();
    view! {
        <div class="wa-replace__bar">
            <Button attr:disabled=off on:click=move |_| act::run(app, state)>{label}</Button>
        </div>
    }
}

/// The demo's `?done`: replaces once the list is there, for screenshots.
fn preview(state: Replacing) {
    if !cfg!(feature = "demo") {
        return;
    }
    let app = use_app();
    let search = crate::start::search();
    let Some(how) = raw_param(&search, "done").map(str::to_owned) else {
        return;
    };
    let step = RwSignal::new(0_u8);
    Effect::new(move |_| {
        let (ready, undo) = (
            state.is_ready(),
            state.done.with(|done| done::undo_name(done.as_ref())),
        );
        match (step.get_untracked(), undo) {
            (0, _) if ready => {
                step.set(1);
                act::run(app, state);
            },
            (1, Some(undo)) if how == "undone" => {
                step.set(2);
                act::undo(app, undo, state);
            },
            _ => {},
        }
    });
}
