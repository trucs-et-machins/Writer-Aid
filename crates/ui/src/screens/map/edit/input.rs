//! Taps and keys on the stage while placing or moving a pin.

use leptos::ev::{KeyboardEvent, MouseEvent};

use super::{Editing, Mode, from_stage, layout_of, middle, nudged, on_picture};
use crate::screens::map::stage::Stage;
use crate::screens::map::state::MapState;
use crate::screens::map::{moving, placing, pointer};
use crate::state::AppState;
use crate::view::stage::local;
use leptos::prelude::{GetUntracked, Set};

/// The point the cross or the moved pin is at now.
fn current(edit: Editing, at: Stage, mode: &Mode) -> (u32, u32) {
    match mode {
        Mode::Placing | Mode::Moving(..) | Mode::Still => {
            edit.at.get_untracked().unwrap_or_else(|| middle(at))
        },
    }
}

/// A tap on the stage while placing or moving: the cross or the moved pin goes there.
pub fn tap(event: &MouseEvent, at: Stage, edit: Editing) {
    if pointer::dragged(at) {
        return;
    }
    let mode = edit.mode.get_untracked();
    if mode == Mode::Still {
        return;
    }
    let px = local(
        f64::from(event.client_x()),
        f64::from(event.client_y()),
        at.node,
    );
    let (camera, size) = (at.camera.get_untracked(), at.size.get_untracked());
    if !on_picture(px, camera, size, at.extent) {
        edit.missed.set(true);
        return;
    }
    edit.missed.set(false);
    let point = from_stage(px, camera, size, at.extent);
    match mode {
        Mode::Placing => placing::place(edit, point),
        Mode::Moving(..) => edit.at.set(Some(point)),
        Mode::Still => {},
    }
}

/// Keys while placing or moving: arrows move the cross or the pin, Enter places or saves,
/// Escape stops. Answers whether the key was used.
pub fn key(event: &KeyboardEvent, at: Stage, state: MapState, app: AppState) -> bool {
    let edit = state.edit;
    let mode = edit.mode.get_untracked();
    if mode == Mode::Still {
        return false;
    }
    let way = match event.key().as_str() {
        "ArrowUp" => Some((0, -1)),
        "ArrowDown" => Some((0, 1)),
        "ArrowLeft" => Some((-1, 0)),
        "ArrowRight" => Some((1, 0)),
        _ => None,
    };
    if let Some(way) = way {
        let point = nudged(current(edit, at, &mode), way);
        edit.at.set(Some(point));
        let layout = layout_of(point, at.extent);
        if !at.on_stage(layout) {
            at.show(layout, || ());
        }
    } else {
        match (event.key().as_str(), mode) {
            ("Enter", Mode::Placing) => placing::place(edit, current(edit, at, &Mode::Placing)),
            ("Enter", Mode::Moving(..)) => moving::save(app, state),
            ("Escape", _) => edit.stop(),
            _ => return false,
        }
    }
    event.prevent_default();
    true
}
