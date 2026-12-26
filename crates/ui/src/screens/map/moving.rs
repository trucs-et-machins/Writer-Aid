//! Moving a pin: the pin follows a drag on its provisional copy, a tap, or the arrows, and is
//! saved or dropped. A plain drag on a pin that is not being moved keeps panning.

use leptos::ev::PointerEvent;
use leptos::prelude::{Callback, GetUntracked, Set, Update};
use wa_api::{PinDraft, PinSave, PinView};
use wa_domain::PageId;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::edit::{self, Editing, Mode, Refused, dragged, view_draft};
use super::pointer;
use super::stage::Stage;
use super::state::MapState;
use super::words_edit::CHANGED;
use crate::screens::graph::gesture::Gesture;
use crate::state::AppState;

/// Starts moving `pin` of `map`: the pin is drawn at its point, and the card closes.
pub fn begin(edit: Editing, map: PageId, pin: &PinView) {
    edit.missed.set(false);
    edit.at.set(Some((u32::from(pin.x), u32::from(pin.y))));
    edit.mode.set(Mode::Moving(pin.id, view_draft(map, pin)));
}

/// Saves the move the map is showing, or says why it could not. After a problem that is not a
/// conflict the pin stays where the writer put it, to try again.
pub fn save(app: AppState, state: MapState) {
    let edit = state.edit;
    let Mode::Moving(id, base) = edit.mode.get_untracked() else {
        return;
    };
    let at = edit.at.get_untracked().unwrap_or_default();
    let draft = PinDraft {
        x: at.0,
        y: at.1,
        ..base.clone()
    };
    let call = PinSave {
        id: Some(id),
        base: Some(base),
        draft,
        anyway: false,
    };
    edit::save(
        app,
        edit,
        call,
        Callback::new(move |()| edit.stop()),
        Callback::new(move |refused: Refused| match refused {
            Refused::Conflict => {
                edit.stop();
                app.toasts.show(CHANGED);
            },
            Refused::Words(text) => app.toasts.show(text),
        }),
    );
}

/// Whether a press is on the pin being moved (its provisional copy).
pub fn on_draft(event: &PointerEvent) -> bool {
    event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|el| el.closest(".wa-map__pin--draft").ok().flatten())
        .is_some()
}

/// A drag moves the pin being moved by the pointer's movement.
pub fn drag(event: &PointerEvent, at: Stage, edit: Editing) {
    if let Some(Gesture::Pan(dx, dy) | Gesture::Link(dx, dy)) = pointer::track(event, at) {
        let scale = at.camera.get_untracked().scale;
        edit.at.update(|point| {
            let now = point.unwrap_or_default();
            *point = Some(dragged(now, (dx, dy), scale, at.extent));
        });
    }
}
