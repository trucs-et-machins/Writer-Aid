//! The calls of a picture change: pick, import, set on the map, remove. A reply that comes after
//! the flow was cancelled or the screen left discards what it made.

use leptos::prelude::{GetUntracked, Set};
use leptos::task::spawn_local;
use wa_api::{
    ApiError, DropImage, ImagePick, ImportImage, ImportedImage, MapRemoveImage, MapSetImage,
    PickImage,
};

use super::step::{Step, of_error};
use super::{ImportFlow, current_picture, discard, progress, words};
use crate::screens::page::changes;

/// Opens the native picker; a pick goes on to the import at once. A second press does nothing.
pub fn choose(flow: ImportFlow) {
    if flow.busy.get_untracked() {
        return;
    }
    flow.busy.set(true);
    let mine = flow.stamp();
    spawn_local(async move {
        let reply = flow.app().call(&PickImage).await;
        if !flow.is_current(mine) {
            if reply
                .as_ref()
                .is_ok_and(|pick| *pick != ImagePick::Cancelled)
            {
                let _dropped = flow.app().call(&DropImage).await;
            }
            return;
        }
        match reply {
            Ok(ImagePick::Picked { token }) => import_picked(flow, token, false),
            Ok(ImagePick::Cancelled) => flow.busy.set(false),
            Err(error) => flow.show(of_error(&error)),
        }
    });
}

/// Goes on past the older-devices question with the pick it kept.
pub fn go_anyway(flow: ImportFlow) {
    if let Some(token) = flow.take_token() {
        import_picked(flow, token, true);
    }
}

/// Takes the pick and cleans it. `anyway` goes on past the older-devices question.
pub fn import_picked(flow: ImportFlow, token: String, anyway: bool) {
    let mine = flow.stamp();
    progress::expect(flow, token.clone());
    flow.show(Step::Preparing);
    spawn_local(async move {
        let reply = flow
            .app()
            .call(&ImportImage {
                token: token.clone(),
                anyway,
            })
            .await;
        if !flow.is_current(mine) {
            if let Ok(imported) = reply {
                discard(flow.app(), imported.id);
            }
            return;
        }
        match reply {
            Ok(imported) => set_on_map(flow, mine, imported),
            Err(ApiError::OldDevices { devices }) => {
                flow.hold_token(token);
                flow.show(Step::Older(devices));
            },
            Err(error) => flow.show(of_error(&error)),
        }
    });
}

/// Sets the imported picture on the map. A conflict reloads the map and says so; an import
/// the map does not take is discarded.
fn set_on_map(flow: ImportFlow, mine: u32, imported: ImportedImage) {
    flow.set_pending(Some(imported.id));
    let call = MapSetImage {
        id: flow.state().id,
        base: flow.base(),
        image: imported.id,
    };
    spawn_local(async move {
        let reply = flow.app().call(&call).await;
        flow.set_pending(None);
        let open = flow.is_current(mine);
        match reply {
            Ok(()) => {
                changes::bump();
                if open {
                    flow.show(Step::Closed);
                }
            },
            Err(error) => {
                discard(flow.app(), imported.id);
                if matches!(error, ApiError::Conflict) {
                    changes::bump();
                    flow.app().toasts.show(words::CHANGED);
                }
                if open {
                    flow.show(of_error(&error));
                }
            },
        }
    });
}

/// Takes the picture off the map; its pins stay. A conflict reloads the map and says so.
pub fn remove(flow: ImportFlow) {
    let call = MapRemoveImage {
        id: flow.state().id,
        base: current_picture(flow.state()),
    };
    let app = flow.app();
    spawn_local(async move {
        let reply = app.call(&call).await;
        changes::bump();
        match reply {
            Ok(()) => {},
            Err(ApiError::Conflict) => app.toasts.show(words::REMOVE_CHANGED),
            Err(error) => app.toasts.error(&error),
        }
    });
}
