//! Restoring with Undo, and deleting for good what the writer agreed to.

use leptos::prelude::Callback;
use leptos::task::spawn_local;
use wa_api::{ApiError, PurgePage, RestoreTrash, Restored, TrashEntry, UndoRestore};

use super::text::{Outcome, outcome, restored_line};
use crate::screens::page::changes;
use crate::state::AppState;

/// Restores a page and those trashed with it, with Undo; `then` runs once it is back.
pub fn restore(app: AppState, entry: TrashEntry, then: impl FnOnce() + 'static) {
    spawn_local(async move {
        match app.call(&RestoreTrash { id: entry.id }).await {
            Ok(restored) => {
                let line = restored_line(&entry, &restored);
                let undo = Callback::new(move |()| take_back(app, restored.clone()));
                app.toasts.with_action(line, "Undo", undo);
                then();
            },
            Err(ApiError::NotFound) => app.toasts.show("That page is not in the trash any more."),
            Err(error) => app.toasts.error(&error),
        }
        changed(app);
    });
}

/// Puts restored pages back in the trash.
fn take_back(app: AppState, restored: Restored) {
    spawn_local(async move {
        match app.call(&UndoRestore { restored }).await {
            Ok(()) => app.toasts.show("Back in the trash."),
            Err(error) => app.toasts.error(&error),
        }
        changed(app);
    });
}

/// Deletes the entries for good, one by one while `go_on` says so, then runs `then`.
///
/// A page that changed since the writer agreed is kept, and so is one that cannot be deleted;
/// a lock ends it. What is left stays in the trash.
pub fn delete(
    app: AppState,
    entries: Vec<TrashEntry>,
    go_on: impl Fn() -> bool + 'static,
    then: impl FnOnce(Outcome) + 'static,
) {
    spawn_local(async move {
        let mut done = Outcome::default();
        for entry in entries {
            if !go_on() {
                done.stopped = true;
                break;
            }
            let seen = Some(entry.seen);
            match app.call(&PurgePage { id: entry.id, seen }).await {
                Ok(()) => done.deleted = done.deleted.saturating_add(entry.purges),
                Err(ApiError::NotFound) => done.elsewhere = done.elsewhere.saturating_add(1),
                Err(ApiError::Conflict) => done.changed = done.changed.saturating_add(1),
                Err(ApiError::Locked) => return,
                Err(_failed) => done.failed = done.failed.saturating_add(1),
            }
        }
        app.toasts.show(outcome(done));
        changed(app);
        then(done);
    });
}

/// Every list reads the pages again.
fn changed(app: AppState) {
    changes::bump();
    app.refresh_titles();
    app.refresh_inbox();
}
