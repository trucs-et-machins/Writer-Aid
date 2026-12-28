//! The question before pages are deleted for good. It holds what the writer was shown: if
//! that changed meanwhile, nothing of it is deleted.

use leptos::prelude::{
    AddAnyAttr, Callable, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, IntoView, RwSignal, Set, With, component, view,
};
use wa_api::{Goes, TrashEntry};

use super::actions::delete;
use super::text::{Outcome, headline, taken};
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::use_app;

/// What the writer wants to delete, as listed when they asked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// One page, with what goes along.
    One(Box<TrashEntry>),
    /// Everything listed.
    All(Vec<TrashEntry>),
}

impl Asked {
    /// The entries to delete: of all, those no other one takes along
    /// and no other page needs.
    pub fn entries(&self) -> Vec<TrashEntry> {
        match self {
            Self::One(entry) => vec![entry.as_ref().clone()],
            Self::All(list) => list
                .iter()
                .filter(|it| it.goes == Goes::Itself)
                .cloned()
                .collect(),
        }
    }
}

/// The dialog, open while `asked` holds something. Closing it in any way during a deletion
/// stops that before the next page.
#[component]
pub fn DeleteDialog(
    /// What to delete.
    asked: RwSignal<Option<Asked>>,
    /// Runs after a deletion that took everything asked for.
    #[prop(into)]
    on_done: Callback<()>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let busy = RwSignal::new(false);
    Effect::new(move |_| open.set(asked.with(Option::is_some)));
    Effect::new(move |was: Option<bool>| {
        let now = open.get();
        if was == Some(true) && !now && !busy.get_untracked() {
            asked.set(None);
        }
        now
    });
    let remove = move |_| {
        let Some(wanted) = asked.get_untracked().filter(|_| !busy.get_untracked()) else {
            return;
        };
        busy.set(true);
        let go_on = move || open.try_get_untracked() == Some(true);
        delete(app, wanted.entries(), go_on, move |done: Outcome| {
            if busy.try_get_untracked().is_none() {
                return;
            }
            busy.set(false);
            asked.set(None);
            open.set(false);
            if done.all() {
                on_done.run(());
            }
        });
    };
    view! {
        <Dialog open=open headline=move || asked.with(|it| it.as_ref().map_or_else(String::new, headline)) icon="delete">
            {move || asked.with(|it| it.as_ref().map_or_else(Vec::new, taken))
                .into_iter()
                .map(|line| view! { <p class="wa-dialog__body">{line}</p> })
                .collect_view()}
            <p class="wa-dialog__body"><strong>"This cannot be undone, and it applies to every device."</strong></p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>
                    {move || if busy.get() { "Stop" } else { "Keep" }}
                </Button>
                <Button variant=ButtonStyle::Text class="wa-btn--danger" attr:disabled=move || busy.get() on:click=remove>
                    {move || if busy.get() { "Deleting…" } else { "Delete for good" }}
                </Button>
            </div>
        </Dialog>
    }
}
