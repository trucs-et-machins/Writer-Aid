//! Sending an import, and the question it may ask: a backup with the first pins of a vault
//! waits while an older device is listed, until "Import anyway".

use leptos::prelude::{GetUntracked, RwSignal, Set};
use leptos::task::spawn_local;
use wa_api::{ApiError, ImportFromFolder, OldDevice};
use wa_domain::SkippedFile;

use super::words::summary;
use crate::screens::older_devices::preview_devices;
use crate::state::AppState;

/// The import waiting for an answer, whether its question is open, the devices it names, and
/// where skipped files go.
#[derive(Clone, Copy, Debug)]
pub struct Held {
    /// The call to send again.
    pub call: RwSignal<Option<ImportFromFolder>>,
    /// Whether the question is shown.
    pub open: RwSignal<bool>,
    /// The older devices the question names.
    pub devices: RwSignal<Vec<OldDevice>>,
    /// The files the import left out.
    pub skipped: RwSignal<Vec<SkippedFile>>,
}

impl Held {
    /// Nothing waiting; left-out files go to `skipped`.
    pub fn new(skipped: RwSignal<Vec<SkippedFile>>) -> Self {
        Self {
            call: RwSignal::new(None),
            open: RwSignal::new(false),
            devices: RwSignal::new(Vec::new()),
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
            Err(ApiError::OldDevices { devices }) => {
                held.devices.set(devices);
                held.call.set(Some(call));
                held.open.set(true);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// "Import anyway": sends the held import once more, with `anyway` set.
pub fn import_anyway(app: AppState, held: Held) {
    if let Some(waiting) = held.call.get_untracked() {
        held.call.set(None);
        let anyway = ImportFromFolder {
            anyway: true,
            ..waiting
        };
        import(app, held, anyway);
    }
}

/// `?backup=older` opens the older-devices question at start (for screenshots).
pub fn preview(held: Held) {
    let search = crate::start::search();
    let asked = crate::start::pairs(&search).any(|pair| pair == ("backup", "older"));
    if !asked {
        return;
    }
    held.devices.set(preview_devices());
    held.call.set(Some(ImportFromFolder {
        path: String::new(),
        parent: None,
        anyway: false,
    }));
    held.open.set(true);
}
