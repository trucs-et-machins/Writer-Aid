//! Removing the old folder (ADR 0020, ADR 0027). A refusal shows what it asks: pictures or
//! pins still being brought over (nothing to force), or lost images to confirm by id.

pub mod lost;
pub mod words;

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, ElementChild, Get, IntoView, RwSignal, Set, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, ConfirmRemoveOldVault, LostImage, RekeyStatus, RemoveOldRefusal, RemoveOldVault,
};

use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::attempt::reason;
use crate::state::{AppState, use_app};
use lost::LostDialog;

/// What a refused removal shows: the lost images to confirm, and the count still copying.
#[derive(Clone, Copy, Debug)]
pub struct Refusals {
    /// The lost images, in the order the dialog lists them.
    pub lost: RwSignal<Vec<LostImage>>,
    /// Whether the lost-images dialog is open.
    pub lost_open: RwSignal<bool>,
    /// Whether "I understand these are lost for good" is ticked.
    pub understood: RwSignal<bool>,
    /// How many pictures or pins are still being brought over.
    pub not_copied: RwSignal<u32>,
    /// Whether the not-yet dialog is open.
    pub not_copied_open: RwSignal<bool>,
}

impl Refusals {
    /// Nothing shown.
    pub fn new() -> Self {
        Self {
            lost: RwSignal::new(Vec::new()),
            lost_open: RwSignal::new(false),
            understood: RwSignal::new(false),
            not_copied: RwSignal::new(0),
            not_copied_open: RwSignal::new(false),
        }
    }

    /// Shows what a refusal asks. A new list of lost images replaces the old one and clears
    /// the checkbox, so the writer confirms exactly what is shown.
    pub fn show(self, refusal: RemoveOldRefusal) {
        match refusal {
            RemoveOldRefusal::NotCopied { count } => {
                self.lost_open.set(false);
                self.not_copied.set(count);
                self.not_copied_open.set(true);
            },
            RemoveOldRefusal::LostImages { images } => {
                self.lost.set(images);
                self.understood.set(false);
                self.not_copied_open.set(false);
                self.lost_open.set(true);
            },
        }
    }
}

impl Default for Refusals {
    fn default() -> Self {
        Self::new()
    }
}

/// The removal's dialogs: the first confirmation, the lost list, and the not-yet message.
#[component]
pub fn RemoveDialogs(
    /// Shown while the first confirmation is.
    open: RwSignal<bool>,
    /// The re-key status, updated when the folder is removed.
    status: RwSignal<RekeyStatus>,
    /// What a refusal shows.
    refusals: Refusals,
) -> impl IntoView {
    let app = use_app();
    let remove = move |_| {
        open.set(false);
        remove_old(app, status, refusals);
    };
    let confirm = Callback::new(move |ids: Vec<String>| confirm_remove(app, status, refusals, ids));
    view! {
        <Dialog open=open headline="Remove the old folder?" icon="delete">
            <p class="wa-dialog__body">"This deletes the files under the old key, on this device and in the sync place. Older versions of the app still find the note that the vault moved."</p>
            <p class="wa-dialog__body">"A device that has not unlocked with the new passphrase could still have writing there, so this is refused until every device in the list has followed."</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=remove>"Remove"</Button>
            </div>
        </Dialog>
        <LostDialog open=refusals.lost_open images=refusals.lost understood=refusals.understood on_remove=confirm />
        <NotCopied open=refusals.not_copied_open count=refusals.not_copied />
    }
}

/// The message for a removal still waiting on pictures or pins to be brought across.
#[component]
fn NotCopied(open: RwSignal<bool>, count: RwSignal<u32>) -> impl IntoView {
    let close = move |_| open.set(false);
    view! {
        <Dialog open=open headline="The old folder stays for now" icon="sync">
            <p class="wa-dialog__body">{move || words::not_copied_text(count.get())}</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Filled attr:autofocus=true on:click=close>"Close"</Button>
            </div>
        </Dialog>
    }
}

/// `rekey.remove_old`: removes the old folder, or shows what keeps it.
pub fn remove_old(app: AppState, status: RwSignal<RekeyStatus>, refusals: Refusals) {
    spawn_local(async move {
        match app.call(&RemoveOldVault).await {
            Ok(found) => removed(app, status, found),
            Err(ApiError::RemoveOld(refusal)) => refusals.show(refusal),
            Err(error) => app.toasts.show(reason(&error)),
        }
    });
}

/// `rekey.remove_old_confirmed` with exactly the ids the dialog showed.
fn confirm_remove(
    app: AppState,
    status: RwSignal<RekeyStatus>,
    refusals: Refusals,
    ids: Vec<String>,
) {
    spawn_local(async move {
        match app.call(&ConfirmRemoveOldVault { acknowledge: ids }).await {
            Ok(found) => {
                refusals.lost_open.set(false);
                removed(app, status, found);
            },
            Err(ApiError::RemoveOld(refusal)) => refusals.show(refusal),
            Err(error) => {
                refusals.lost_open.set(false);
                app.toasts.show(reason(&error));
            },
        }
    });
}

fn removed(app: AppState, status: RwSignal<RekeyStatus>, found: RekeyStatus) {
    status.set(found);
    app.toasts.show("The old folder is removed.");
}
