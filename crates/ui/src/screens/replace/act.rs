//! Replacing what is ticked, and taking it back: what waits to be saved is saved first, or
//! nothing happens, and nothing can be typed meanwhile.

use leptos::prelude::{Callback, GetValue, Set, SetValue, WithUntracked};
use leptos::task::spawn_local;
use wa_api::{ApiError, ReplaceTicked, UndoReplace};

use super::done::Done;
use super::state::Replacing;
use super::text::{replaced, undone};
use super::ticks::ticked;
use crate::backend::LocalFuture;
use crate::screens::board::draft;
use crate::screens::page::changes;
use crate::screens::page::saver;
use crate::state::AppState;

/// Shown when a change could not be saved, so nothing was replaced.
const UNSAVED: &str = "Nothing was changed: some of your writing could not be saved yet.";
/// Shown when the undo is over.
const TOO_LATE: &str =
    "Too late to undo in one step. The text before is in the snapshots of each page.";

/// Replaces the ticked places of the list on screen.
pub fn run(app: AppState, state: Replacing) {
    let Some(call) = state.shown.with_untracked(|shown| {
        let shown = shown.as_ref()?;
        let pages = state
            .flipped
            .with_untracked(|flipped| ticked(&shown.list.pages, flipped));
        let what = shown.what.clone();
        (!pages.is_empty()).then_some(ReplaceTicked { what, pages })
    }) else {
        return;
    };
    if changes::is_busy() {
        return;
    }
    changes::set_busy(true);
    spawn_local(async move {
        if saved(app).await {
            match app.call(&call).await {
                Ok(done) => {
                    if let Some(name) = done.undo {
                        let again = Callback::new(move |()| undo(app, name, state));
                        let toast = app.toasts.undoable(replaced(&done), "Undo", again);
                        let _left = state.toast.try_set_value(Some(toast));
                    }
                    let _left = state.done.try_set(Some(Done::Replaced(done)));
                    changed(app);
                },
                Err(error) => app.toasts.error(&error),
            }
        }
        changes::set_busy(false);
    });
}

/// Takes the replacement `name` back; `state` is the screen it was made on, maybe gone.
pub fn undo(app: AppState, name: u64, state: Replacing) {
    if changes::is_busy() {
        return;
    }
    changes::set_busy(true);
    spawn_local(async move {
        if saved(app).await {
            match app.call(&UndoReplace { undo: name }).await {
                Ok(done) => {
                    let mut line = undone(&done);
                    if !done.left.is_empty() {
                        line.push(' ');
                        line.push_str(&super::text::left(done.left.len(), true));
                    }
                    let _left = state.done.try_set(Some(Done::Undone(done)));
                    if let Some(toast) = state.toast.try_get_value().flatten() {
                        app.toasts.dismiss(toast);
                    }
                    app.toasts.show(line);
                    changed(app);
                },
                Err(ApiError::NotFound) => app.toasts.show(TOO_LATE),
                Err(error) => app.toasts.error(&error),
            }
        }
        changes::set_busy(false);
    });
}

/// Saves the page and cards on screen; says so and answers false when that fails.
fn saved(app: AppState) -> LocalFuture<bool> {
    Box::pin(async move {
        if let Some(flush) = app.before_lock.try_get_value().flatten() {
            flush().await;
        }
        draft::flush(app).await;
        saver::settled().await;
        let all = !saver::waits() && !draft::waiting();
        if !all {
            app.toasts.show(UNSAVED);
        }
        all
    })
}

/// Lists, titles and the page on screen follow.
fn changed(app: AppState) {
    changes::bump();
    changes::bump_snapshots();
    app.refresh_titles();
    app.refresh_sync();
    changes::ask_refresh();
}
