//! The question an export asks when something is left out: "Export anyway" writes, Cancel
//! writes nothing.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, Update, With, component,
    view,
};
use leptos::task::spawn_local;
use wa_api::{ApiError, BackupCheck};
use wa_domain::ExportScope;

use super::gate::{Export, Write};
use super::words::{check_warning, written_words};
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

impl Waiting {
    /// Takes the check's reply for the export of `scope` into `path`: the write to send now, or
    /// `None` once the question is open. A failed check writes and asks nothing.
    ///
    /// # Errors
    /// The check's own error.
    pub fn answered(
        self,
        path: String,
        scope: ExportScope,
        check: Result<BackupCheck, ApiError>,
    ) -> Result<Option<Write>, ApiError> {
        let check = check?;
        let write = Write {
            path,
            scope,
            pins: check.pins,
        };
        let released = self
            .export
            .try_update(|gate| gate.checked(write, check_warning(check)))
            .flatten();
        if released.is_none() {
            self.open.set(true);
        }
        Ok(released)
    }

    /// "Export anyway": closes the question; the waiting write, only the first time.
    pub fn yes(self) -> Option<Write> {
        let write = self.export.try_update(Export::confirm).flatten();
        self.open.set(false);
        write
    }

    /// Cancel: closes the question and drops the write.
    pub fn no(self) {
        self.export.update(Export::cancel);
        self.open.set(false);
    }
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
        if let Some(write) = waiting.yes() {
            write_files(app, write);
        }
    };
    let cancel = move |_| waiting.no();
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
        let pins = write.pins;
        match app.call(&write.call()).await {
            Ok(files) => app.toasts.show(written_words(files, pins)),
            Err(error) => app.toasts.error(&error),
        }
    });
}

#[cfg(test)]
#[path = "waiting_tests.rs"]
mod tests;
