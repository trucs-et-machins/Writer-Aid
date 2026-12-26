//! The calls that save, move, remove and undo a pin, with their outcomes.
//!
//! Each call takes the `busy` mark first, so a second press while one is on its way does nothing.
//! The mark is cleared as soon as the call answers, before the answer is acted on.

use leptos::prelude::{Callable, Callback, Set, UpdateValue};
use leptos::task::spawn_local;
use wa_api::{ApiError, PinDraft, PinRemove, PinSave};
use wa_domain::{PageId, PinId};

use super::{Editing, Pending, Refused};
use crate::screens::map::words_edit::{CHANGED, PIN_REMOVED, UNDO};
use crate::screens::page::changes;
use crate::state::AppState;
use crate::state::toasts::error_text;

/// Saves a pin with the calls' outcome: `done` when saved, `refused` otherwise. Older devices
/// are asked about first, once; a conflict reads the map again.
pub fn save(
    app: AppState,
    edit: Editing,
    call: PinSave,
    done: Callback<()>,
    refused: Callback<Refused>,
) {
    if !edit.claim() {
        return;
    }
    spawn_local(async move {
        let sent = call.clone();
        let outcome = app.call(&sent).await;
        edit.release();
        match outcome {
            Ok(_id) => {
                changes::bump();
                done.run(());
            },
            Err(ApiError::OldDevices { devices }) => {
                if edit.older.try_set(devices.clone()).is_some() {
                    refused.run(Refused::Words(error_text(&ApiError::OldDevices {
                        devices,
                    })));
                    return;
                }
                edit.pending.update_value(|scratch| {
                    scratch.pending = Some(Pending {
                        call,
                        done,
                        refused,
                    });
                });
                edit.older_open.set(true);
            },
            Err(ApiError::Conflict) => {
                changes::bump();
                refused.run(Refused::Conflict);
            },
            Err(error) => refused.run(Refused::Words(error_text(&error))),
        }
    });
}

/// Goes on with the save the older-devices question was about, with `anyway` set.
pub fn resend_anyway(app: AppState, edit: Editing) {
    let Some(pending) = edit
        .pending
        .try_update_value(|scratch| scratch.pending.take())
        .flatten()
    else {
        return;
    };
    let mut call = pending.call;
    call.anyway = true;
    save(app, edit, call, pending.done, pending.refused);
}

/// Forgets the save the older-devices question was about: the question was dropped, not answered.
pub fn drop_pending(edit: Editing) {
    edit.pending.update_value(|scratch| scratch.pending = None);
}

/// Removes a pin for good, then offers to undo it for a while.
pub fn remove(app: AppState, edit: Editing, id: PinId, base: PinDraft, map: PageId) {
    if !edit.claim() {
        return;
    }
    spawn_local(async move {
        let call = PinRemove {
            id,
            base: base.clone(),
        };
        let outcome = app.call(&call).await;
        edit.release();
        match outcome {
            Ok(()) => {
                changes::bump();
                let undo = Callback::new(move |()| restore(app, edit, map, base.clone()));
                app.toasts.with_action(PIN_REMOVED, UNDO, undo);
            },
            Err(ApiError::Conflict) => {
                changes::bump();
                app.toasts.show(CHANGED);
            },
            Err(error) => app.toasts.error(&error),
        }
    });
}

/// Saves the removed pin's draft again as a new pin (Undo).
pub fn restore(app: AppState, edit: Editing, map: PageId, draft: PinDraft) {
    let call = PinSave {
        id: None,
        base: None,
        draft: PinDraft { map, ..draft },
        anyway: false,
    };
    save(
        app,
        edit,
        call,
        Callback::new(|()| {}),
        Callback::new(move |refused: Refused| match refused {
            Refused::Conflict => app.toasts.show(CHANGED),
            Refused::Words(text) => app.toasts.show(text),
        }),
    );
}
