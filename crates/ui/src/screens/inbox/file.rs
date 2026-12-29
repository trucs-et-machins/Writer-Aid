//! "File into…": pick a page by title, then add the capture to its end or keep it as a
//! note under it. A bottom sheet on phones, a dialog on wider windows.

use std::rc::Rc;

use leptos::either::Either;
use leptos::ev::KeyboardEvent;
use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, IntoView, OnAttribute, RwSignal, Set, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{FileCapture, FileMode, PageSummary, TitleHit};
use wa_domain::{PageId, builtin};

use super::super::search::bar::SearchBar;
use super::super::search::kit::{kind_name, marked, page_mark};
use super::super::search::titles::{Choice, Failed, Setup, TitleSearch};
use crate::components::{BottomSheet, Dialog, Segmented};
use crate::state::{AppState, WindowClass, use_app};

/// Hits offered per query.
const LIMIT: u32 = 8;

/// Whether `hit` is a page a capture of `capture` may go into: not a capture, not itself.
fn is_target(hit: &TitleHit, capture: PageId) -> bool {
    hit.page.id != capture && hit.page.kind.as_str() != builtin::CAPTURE
}

/// The pages a capture can go into: not captures, not the capture itself.
pub fn targets(hits: &[TitleHit], capture: PageId) -> Vec<TitleHit> {
    hits.iter()
        .filter(|hit| is_target(hit, capture))
        .cloned()
        .collect()
}

/// Opens while `capture` holds a capture; clears it when closed. `on_done` runs after filing.
#[component]
pub fn FileInto(
    /// The capture being filed, if any.
    capture: RwSignal<Option<PageSummary>>,
    /// Runs after a capture was filed.
    #[prop(into)]
    on_done: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        let wanted = capture.with(Option::is_some);
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && capture.with_untracked(Option::is_some) {
            capture.set(None);
        }
    });
    move || {
        let picker = move || view! { <Picker capture=capture open=open on_done=on_done /> };
        if app.window.get() == WindowClass::Compact {
            Either::Left(
                view! { <BottomSheet open=open title="File into…">{picker()}</BottomSheet> },
            )
        } else {
            Either::Right(view! { <Dialog open=open headline="File into…">{picker()}</Dialog> })
        }
    }
}

/// The mode, the search field and the pages found.
#[component]
fn Picker(
    capture: RwSignal<Option<PageSummary>>,
    open: RwSignal<bool>,
    on_done: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let query = RwSignal::new(String::new());
    let mode = RwSignal::new(FileMode::Append);
    let current = move || capture.with_untracked(|shown| shown.as_ref().map(|page| page.id));
    let choose = move |target: PageId, failed: Failed| {
        if let Some(id) = current() {
            file(
                app,
                (id, target),
                mode.get_untracked(),
                (open, on_done, failed),
            );
        }
    };
    let keep = move |hit: &TitleHit| {
        capture.with(|shown| shown.as_ref().is_some_and(|page| is_target(hit, page.id)))
    };
    let on_choose = Rc::new(move |choice: Choice, failed: Failed| {
        if let Choice::Page(target) = choice {
            choose(target, failed);
        }
    });
    let setup = Setup {
        limit: LIMIT,
        create: false,
        keep: Rc::new(keep),
        on_choose,
    };
    let search = TitleSearch::new(app, query, setup);
    Effect::new(move |_| {
        if !open.get() {
            search.cancel();
        }
    });
    let keys = move |event: KeyboardEvent| {
        if event.key() != "Enter" {
            return;
        }
        event.prevent_default();
        search.enter();
    };
    let clicked = move |target: PageId| choose(target, Rc::new(|| {}));
    let rows = move || {
        let found = search.shown();
        let hint = if query.get().trim().is_empty() {
            Some("Type a few letters of the page’s title.")
        } else if search.answers_now() && found.is_empty() {
            Some("No page by that name.")
        } else {
            None
        };
        match hint {
            Some(text) => Either::Left(view! { <p class="wa-file__hint">{text}</p> }),
            None => Either::Right(view! {
                <div class="wa-list wa-list--inset wa-file__list">
                    {found.into_iter().map(|hit| target_row(hit, clicked)).collect_view()}
                </div>
            }),
        }
    };
    view! {
        <div class="wa-file">
            <p class="wa-file__capture">{move || capture.with(|shown| shown.as_ref().map(|page| page.title.clone()))}</p>
            <Segmented
                label="How to file it"
                options=vec![(FileMode::Append, "Add to its end"), (FileMode::AsChildNote, "Keep as a note")]
                selected=mode
                on_select=move |chosen| mode.set(chosen)
            />
            <SearchBar query=query label="Find the page" autofocus=true on:keydown=keys />
            {rows}
        </div>
    }
}

/// One page to file into.
fn target_row(hit: TitleHit, choose: impl Fn(PageId) + Copy + 'static) -> impl IntoView {
    let TitleHit {
        page,
        alias,
        ranges,
    } = hit;
    let id = page.id;
    let headline = match alias {
        Some(_) => Either::Left(page.title),
        None => Either::Right(marked(&page.title, &ranges)),
    };
    view! {
        <button type="button" class="wa-list-item wa-find__hit" on:click=move |_| choose(id)>
            <span class="wa-list-item__leading">{page_mark(page.status, page.kind.as_str())}</span>
            <span class="wa-list-item__text"><span class="wa-list-item__headline">{headline}</span></span>
            <span class="wa-list-item__trailing">{kind_name(page.kind.as_str())}</span>
        </button>
    }
}

/// Files `(capture, target)`, then closes the picker and says so.
fn file(
    app: AppState,
    (capture, target): (PageId, PageId),
    mode: FileMode,
    (open, on_done, failed): (RwSignal<bool>, Callback<()>, Failed),
) {
    spawn_local(async move {
        match app
            .call(&FileCapture {
                capture,
                target,
                mode,
            })
            .await
        {
            Ok(()) => {
                open.set(false);
                app.refresh_titles();
                on_done.run(());
                app.toasts.show(match mode {
                    FileMode::Append => "Filed at the end of the page.",
                    FileMode::AsChildNote => "Filed as a note under the page.",
                });
            },
            Err(error) => {
                failed();
                app.toasts.error(&error);
            },
        }
    });
}
