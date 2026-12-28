//! What the last replacement did, with its Undo.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes, IntoView,
    component, view,
};
use wa_api::{ReplaceUndone, Replaced, SkippedPage};

use super::act;
use super::state::Replacing;
use super::text::{left, replaced, undone, why};
use crate::components::{Button, ButtonStyle, Icon};
use crate::screens::page::changes;
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::page_href;
use crate::state::use_app;

/// What happened last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// Words were replaced.
    Replaced(Replaced),
    /// That was taken back.
    Undone(ReplaceUndone),
}

/// The undo that is still on offer.
pub const fn undo_name(done: Option<&Done>) -> Option<u64> {
    match done {
        Some(Done::Replaced(done)) => done.undo,
        Some(Done::Undone(_)) | None => None,
    }
}

/// The card; nothing before the first replacement.
#[component]
pub fn DoneCard(
    /// The screen.
    state: Replacing,
) -> impl IntoView {
    let app = use_app();
    move || {
        state.done.get().map(|done| {
            let undo = undo_name(Some(&done));
            let (line, pages, undoing) = match done {
                Done::Replaced(done) => (replaced(&done), done.skipped, false),
                Done::Undone(done) => (undone(&done), done.left, true),
            };
            let note = undo.map(|_| {
                view! { <p>"Each changed page has a snapshot from just before, for later."</p> }
            });
            let button = undo.map(|undo| {
                view! {
                    <Button
                        variant=ButtonStyle::Tonal
                        icon="undo"
                        attr:disabled=changes::busy
                        on:click=move |_| act::undo(app, undo, state)
                    >
                        "Undo"
                    </Button>
                }
            });
            view! {
                <section class="wa-replace__done" role="status">
                    <Icon name="check" />
                    <div class="wa-replace__told">
                        <p class="wa-replace__line">{line}</p>
                        {note}
                        {(!pages.is_empty()).then(|| view! { <Left pages=pages undoing=undoing /> })}
                    </div>
                    {button}
                </section>
            }
        })
    }
}

/// The pages left as they are, each with its reason.
#[component]
fn Left(pages: Vec<SkippedPage>, undoing: bool) -> impl IntoView {
    let line = left(pages.len(), undoing);
    let rows = pages.into_iter().map(|page| {
        view! {
            <li>
                <a href=page_href(page.id)>{shown_title(&page.title)}</a>
                {format!(": {}", why(page.why))}
            </li>
        }
    });
    view! {
        <p>{line}</p>
        <ul class="wa-replace__left">{rows.collect_view()}</ul>
    }
}
