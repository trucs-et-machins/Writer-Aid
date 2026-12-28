//! The question before the jar is emptied.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, RwSignal, Set, With,
    component, view,
};
use wa_api::CutList;

use super::actions::empty;
use super::text::emptying;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::screens::search::kit::raw_param;
use crate::state::use_app;

/// "Empty cuts…": asks once, then deletes every cut on this device.
#[component]
pub fn EmptyDialog(
    /// Whether it is open.
    open: RwSignal<bool>,
    /// What the jar holds.
    jar: RwSignal<Option<CutList>>,
) -> impl IntoView {
    let app = use_app();
    let busy = RwSignal::new(false);
    let remove = move |_| {
        if !busy.get_untracked() {
            busy.set(true);
            empty(app, move || {
                let _closed = (busy.try_set(false), open.try_set(false));
            });
        }
    };
    let what = move || jar.with(|jar| jar.as_ref().map_or_else(String::new, emptying));
    view! {
        <Dialog open=open headline="Empty the jar?" icon="delete">
            <p class="wa-dialog__body">{what}</p>
            <p class="wa-dialog__body"><strong>"They are only on this device. This cannot be undone."</strong></p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Keep them"</Button>
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || busy.get() on:click=remove>
                    "Empty the jar"
                </Button>
            </div>
        </Dialog>
    }
}

/// The demo's `?cuts=ask` opens the question.
pub fn asked_at_start() -> bool {
    cfg!(feature = "demo") && raw_param(&crate::start::search(), "cuts") == Some("ask")
}
