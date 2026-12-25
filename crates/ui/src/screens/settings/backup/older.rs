//! Sending an import, and the question it may ask: a backup with the first pins of a vault
//! waits while an older device is listed, until "Import anyway".

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, GetUntracked, IntoView, RwSignal, Set, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, ImportFromFolder};
use wa_domain::SkippedFile;

use super::words::summary;
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::toasts::error_text;
use crate::state::{AppState, use_app};

/// The import waiting for an answer, whether its question is open, and where skipped files go.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// The call to send again.
    pub call: RwSignal<Option<ImportFromFolder>>,
    /// Whether the question is shown.
    pub open: RwSignal<bool>,
    /// The files the import left out.
    pub skipped: RwSignal<Vec<SkippedFile>>,
}

impl Held {
    /// Nothing waiting; left-out files go to `skipped`.
    pub fn new(skipped: RwSignal<Vec<SkippedFile>>) -> Self {
        Self {
            call: RwSignal::new(None),
            open: RwSignal::new(false),
            skipped,
        }
    }
}

/// Sends the import; tells the writer how it went, or holds it and asks about older devices.
pub fn import(app: AppState, held: Held, call: ImportFromFolder) {
    spawn_local(async move {
        match app.call(&call).await {
            Ok(report) => {
                app.refresh_titles();
                app.toasts.show(summary(&report));
                held.skipped.set(report.skipped);
            },
            Err(ApiError::OldDevices { devices: _devices }) => {
                held.call.set(Some(call));
                held.open.set(true);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// The question about older devices; Cancel imports nothing.
#[component]
pub fn OlderDevices(
    /// The held import.
    held: Held,
) -> impl IntoView {
    let app = use_app();
    let (call, open) = (held.call, held.open);
    let yes = move |_| {
        open.set(false);
        if let Some(waiting) = call.get_untracked() {
            call.set(None);
            let anyway = ImportFromFolder {
                anyway: true,
                ..waiting
            };
            import(app, held, anyway);
        }
    };
    let words = error_text(&ApiError::OldDevices {
        devices: Vec::new(),
    });
    view! {
        <Dialog open=open headline="Older devices" icon="folder">
            <p class="wa-dialog__body">{words}</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=yes>"Import anyway"</Button>
            </div>
        </Dialog>
    }
}
