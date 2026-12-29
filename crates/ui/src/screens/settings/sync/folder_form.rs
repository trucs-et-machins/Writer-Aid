//! Syncing with a folder that another tool keeps in step (desktop); shared with joining.

use leptos::ev::SubmitEvent;
use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, Get, GetUntracked, IntoView, OnAttribute, RwSignal,
    component, view,
};
use wa_api::ConnectFolder;

use super::super::folder::FolderField;
use super::attempt::AttemptError;
use super::choose::{BackToList, Entry};
use crate::components::Button;
use crate::platform::focus;
use crate::state::attempt::{Attempt, connected};
use crate::state::{AppState, use_app};

/// The folder's path and Connect.
#[component]
pub fn FolderForm(
    /// How the writer came here.
    way: Entry,
) -> impl IntoView {
    let app = use_app();
    let path = RwSignal::new(String::new());
    let attempt = Attempt::default();
    if way.focuses() {
        focus::later(".wa-connect__form .wa-folder .wa-field__input".to_owned());
    }
    let submit = move |event: SubmitEvent| {
        event.prevent_default();
        connect_folder(app, attempt, path);
    };
    let words = if way.has_back() {
        "Only encrypted files with random names go there. Pick an empty folder, or the one your other device uses."
    } else {
        "The same synced folder your other device uses."
    };
    view! {
        <form class="wa-connect__form" on:submit=submit>
            <p class="wa-connect__text">{words}</p>
            <FolderField value=path picker_title="Choose the sync folder" attempt=attempt />
            <AttemptError attempt=attempt id="wa-folder-error" />
            <div class="wa-connect__actions">
                <Button submit=true icon="folder" attr:disabled=move || attempt.busy.get()>
                    {move || if attempt.busy.get() { "Connecting…" } else { "Connect" }}
                </Button>
                {way.has_back().then(|| view! { <BackToList /> })}
            </div>
        </form>
    }
}

/// Makes the folder at `path` the sync place.
fn connect_folder(app: AppState, attempt: Attempt, path: RwSignal<String>) {
    let path = path.get_untracked().trim().to_owned();
    if path.is_empty() {
        focus::later(".wa-connect__form .wa-folder .wa-field__input".to_owned());
        return;
    }
    attempt.run(app, &ConnectFolder { path }, move |status| {
        if let Ok(status) = status {
            connected(app, status);
        }
    });
}
