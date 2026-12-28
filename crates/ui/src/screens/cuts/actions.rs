//! What can be done with a cut besides putting it back: keep it as a note, delete it, or
//! empty the whole jar.

use leptos::prelude::Callback;
use leptos::task::spawn_local;
use wa_api::{ApiError, CutToNote, DeleteCut, EmptyCuts};
use wa_domain::CutId;

use super::news::lead_to;
use crate::screens::page::changes;
use crate::screens::search::kit::page_href;
use crate::state::AppState;

/// Shown when a cut is not in the jar any more.
pub const GONE: &str = "That cut is not in the jar any more.";

/// Keeps a cut for good as a note; `then` runs with whether it left the jar.
pub fn to_note(app: AppState, id: CutId, then: impl FnOnce(bool) + 'static) {
    spawn_local(async move {
        let done = app.call(&CutToNote { id }).await;
        let left = left_jar(&done);
        match done {
            Ok(note) => {
                app.refresh_titles();
                let open = Callback::new(move |()| lead_to(page_href(note)));
                app.toasts.with_action("Kept as a note.", "Open", open);
            },
            Err(error) => failed(app, &error),
        }
        changes::bump();
        then(left);
    });
}

/// Deletes one cut now; `then` runs with whether it left the jar.
pub fn delete(app: AppState, id: CutId, then: impl FnOnce(bool) + 'static) {
    spawn_local(async move {
        let done = app.call(&DeleteCut { id }).await;
        let left = left_jar(&done);
        match done {
            Ok(()) => app.toasts.show("Cut deleted."),
            Err(error) => failed(app, &error),
        }
        changes::bump();
        then(left);
    });
}

/// Deletes every cut on this device, then runs `then`.
pub fn empty(app: AppState, then: impl FnOnce() + 'static) {
    spawn_local(async move {
        match app.call(&EmptyCuts).await {
            Ok(()) => app.toasts.show("The jar is empty."),
            Err(error) => app.toasts.error(&error),
        }
        changes::bump();
        then();
    });
}

/// Whether the cut is out of the jar after this reply.
const fn left_jar<T>(reply: &Result<T, ApiError>) -> bool {
    matches!(reply, Ok(_) | Err(ApiError::NotFound))
}

fn failed(app: AppState, error: &ApiError) {
    if *error == ApiError::NotFound {
        app.toasts.show(GONE);
    } else {
        app.toasts.error(error);
    }
}

#[cfg(test)]
mod tests {
    use wa_api::ApiError;

    use super::left_jar;

    #[test]
    fn a_cut_that_could_not_be_stored_or_deleted_stays_on_screen() {
        assert!(left_jar(&Ok(())), "done");
        assert!(left_jar::<()>(&Err(ApiError::NotFound)), "gone already");
        let full = ApiError::Storage(String::new());
        assert!(!left_jar::<()>(&Err(full)), "still in the jar");
    }
}
