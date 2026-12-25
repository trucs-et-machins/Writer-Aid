//! The plain-text backup dialogs: export the vault or a page with what is under it, and
//! import a backup as new pages. Both say first that the files are not encrypted.

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked,
    IntoView, RwSignal, Set, Signal, Update, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{ExportCheck, ImportFromFolder};
use wa_domain::{ExportScope, PageId, SkippedFile};

use super::folder::FolderField;
use crate::components::{Button, ButtonStyle, Dialog, Icon};
use crate::screens::older_devices::OlderDevicesDialog;
use crate::state::{AppState, use_app};

pub mod gate;
pub mod older;
pub mod waiting;
pub mod words;

use gate::{Export, Write};
use older::{Held, import, import_anyway, preview};
use waiting::{Waiting, WaitingExport, write_files};
use words::check_warning;

/// What the dialog is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Export the whole vault (`None`) or one page and everything under it.
    Export(Option<PageId>),
    /// Import a backup at the top level (`None`) or under a page.
    Import(Option<PageId>),
}

/// Keeps `open` and `ask` in step: a request opens the dialog, and closing it clears the request.
fn follow(ask: RwSignal<Option<Ask>>, open: RwSignal<bool>) {
    Effect::new(move |_| {
        let wanted = ask.with(Option::is_some);
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && ask.with_untracked(Option::is_some) {
            ask.set(None);
        }
    });
}

/// The one-line warning, for both directions.
const WARNING: &str =
    "These files are not encrypted: anyone who can open the folder can read them.";

/// The backup dialog, open while `ask` holds a request.
#[component]
pub fn BackupDialog(
    /// The request; set back to `None` when the dialog closes.
    ask: RwSignal<Option<Ask>>,
) -> impl IntoView {
    let app = use_app();
    let open = RwSignal::new(false);
    let path = RwSignal::new(String::new());
    let skipped = RwSignal::new(Vec::<SkippedFile>::new());
    let waiting = Waiting {
        export: RwSignal::new(Export::default()),
        open: RwSignal::new(false),
    };
    let held = Held::new(skipped);
    preview(held);
    follow(ask, open);
    let words = move || texts(ask.get());
    let go = move |_| {
        let (Some(request), target) = (ask.get_untracked(), path.get_untracked()) else {
            return;
        };
        if target.trim().is_empty() {
            return;
        }
        open.set(false);
        run(app, request, target, held, waiting);
    };
    view! {
        <Dialog open=open headline=move || words().0 icon="lock_open">
            <p class="wa-dialog__body wa-backup__warning">
                <Icon name="visibility" />
                <span>{WARNING}</span>
            </p>
            <p class="wa-dialog__body">{move || words().1}</p>
            <FolderField value=path picker_title="Choose the backup folder" />
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Cancel"</Button>
                <Button variant=ButtonStyle::Text on:click=go>{move || words().2}</Button>
            </div>
        </Dialog>
        <WaitingExport waiting=waiting />
        <OlderDevicesDialog
            open=held.open
            devices=Signal::derive(move || held.devices.get())
            confirm="Import anyway"
            on_confirm=Callback::new(move |()| import_anyway(app, held))
        />
        <Skipped files=skipped />
    }
}

/// The headline, the line under the warning and the button, for a request.
const fn texts(ask: Option<Ask>) -> (&'static str, &'static str, &'static str) {
    const EXPORT: &str = "Every page with its snapshots, as Markdown files with their details.";
    match ask {
        Some(Ask::Export(None)) | None => ("Export a plain-text backup", EXPORT, "Export"),
        Some(Ask::Export(Some(_))) => ("Export this part as plain text", EXPORT, "Export"),
        Some(Ask::Import(_)) => (
            "Import a plain-text backup",
            "Its pages are added as new pages. Nothing already here changes.",
            "Import",
        ),
    }
}

/// Sends the call; tells the writer how it went. An export is checked first and waits in
/// `waiting` when something is left out.
fn run(app: AppState, ask: Ask, path: String, held: Held, waiting: Waiting) {
    spawn_local(async move {
        match ask {
            Ask::Export(root) => {
                let scope = root.map_or(ExportScope::Vault, |root| ExportScope::Subtree { root });
                let check = match app
                    .call(&ExportCheck {
                        scope: scope.clone(),
                    })
                    .await
                {
                    Ok(check) => check,
                    Err(error) => return app.toasts.error(&error),
                };
                let write = Write {
                    path,
                    scope,
                    pins: check.pins,
                };
                let released = waiting
                    .export
                    .try_update(|g| g.checked(write, check_warning(check)))
                    .flatten();
                match released {
                    Some(released) => write_files(app, released),
                    None => waiting.open.set(true),
                }
            },
            Ask::Import(parent) => {
                let call = ImportFromFolder {
                    path,
                    parent,
                    anyway: false,
                };
                import(app, held, call);
            },
        }
    });
}

/// The files an import left out, by name, with the reason.
#[component]
fn Skipped(files: RwSignal<Vec<SkippedFile>>) -> impl IntoView {
    let open = RwSignal::new(false);
    Effect::new(move |_| {
        let wanted = files.with(|files| !files.is_empty());
        if open.get_untracked() != wanted {
            open.set(wanted);
        }
    });
    Effect::new(move |_| {
        if !open.get() && files.with_untracked(|files| !files.is_empty()) {
            files.set(Vec::new());
        }
    });
    let rows = move || {
        files
            .get()
            .into_iter()
            .map(|file| view! { <li><span class="wa-backup__file">{file.file}</span>" — "{file.reason}</li> })
            .collect_view()
    };
    view! {
        <Dialog open=open headline="Files left out" icon="folder">
            <p class="wa-dialog__body">"Everything else was imported. These files were not:"</p>
            <ul class="wa-backup__skipped">{rows}</ul>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| open.set(false)>"Close"</Button>
            </div>
        </Dialog>
    }
}

#[cfg(test)]
#[path = "backup/tests.rs"]
mod tests;
