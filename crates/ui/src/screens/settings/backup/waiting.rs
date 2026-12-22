//! The question an export asks when something is left out: "Export anyway" writes, Cancel
//! writes nothing.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, Update, With, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::ExportToFolder;

use super::gate::{Export, Write};
use crate::components::{Button, ButtonStyle, Dialog};
use crate::state::{AppState, use_app};

/// The gate of an export and whether its question is open.
#[derive(Clone, Copy, Debug)]
pub struct Waiting {
    /// The export waiting for an answer.
    pub export: RwSignal<Export>,
    /// Whether the question is shown.
    pub open: RwSignal<bool>,
}

/// The question that holds an export until the writer answers.
#[component]
pub fn WaitingExport(
    /// The gate and its open flag.
    waiting: Waiting,
) -> impl IntoView {
    let app = use_app();
    let Waiting { export, open } = waiting;
    let yes = move |_| {
        let write = export.try_update(Export::confirm).flatten();
        open.set(false);
        if let Some(write) = write {
            write_files(app, write);
        }
    };
    let cancel = move |_| {
        export.update(Export::cancel);
        open.set(false);
    };
    view! {
        <Dialog open=open headline="Export without them?" icon="lock_open">
            <p class="wa-dialog__body">
                {move || export.with(|g| g.words().unwrap_or_default().to_owned())}
            </p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=cancel>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=yes>"Export anyway"</Button>
            </div>
        </Dialog>
    }
}

/// Writes the export the gate released; tells the writer how it went.
pub fn write_files(app: AppState, write: Write) {
    spawn_local(async move {
        match app
            .call(&ExportToFolder {
                path: write.path,
                scope: write.scope,
            })
            .await
        {
            Ok(files) => app
                .toasts
                .show(format!("Exported {files} files, not encrypted.")),
            Err(error) => app.toasts.error(&error),
        }
    });
}
