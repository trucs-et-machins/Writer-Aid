//! Pointers on the map's stage: one finger or the mouse drags the picture, two pinch it.
//! Pins take their own taps; a press that moved is no tap (see [`dragged`]).

use leptos::prelude::{GetUntracked, SetValue, Update, UpdateValue, WithValue};
use web_sys::PointerEvent;

use super::stage::{Stage, over};
use crate::screens::graph::gesture::{Gesture, Pointers};
use crate::view::stage::local;

/// Where a pointer event happened, in stage pixels.
fn at_pointer(event: &PointerEvent, at: Stage) -> (f64, f64) {
    local(
        f64::from(event.client_x()),
        f64::from(event.client_y()),
        at.node,
    )
}

/// Whether the pointer is a finger.
fn touch(event: &PointerEvent) -> bool {
    event.pointer_type() == "touch"
}

/// A pointer goes down on the stage.
pub fn down(event: &PointerEvent, at: Stage) {
    let point = at_pointer(event, at);
    let finger = touch(event);
    at.pointers
        .update_value(|p| p.press(event.pointer_id(), point, None, finger));
}

/// Tracks a moved pointer: the gesture it makes, if the press is one (`None` for a hover).
pub fn track(event: &PointerEvent, at: Stage) -> Option<Gesture> {
    if !at.pointers.with_value(Pointers::pressed) {
        return None;
    }
    let (x, y) = at_pointer(event, at);
    let gesture = at
        .pointers
        .try_update_value(|p| p.track(event.pointer_id(), x, y))
        .flatten()?;
    if let Some(el) = at.node.get_untracked() {
        let _kept = el.set_pointer_capture(event.pointer_id());
    }
    Some(gesture)
}

/// A pointer moves: a press drags the picture or pinches it.
pub fn moved(event: &PointerEvent, at: Stage) {
    match track(event, at) {
        Some(Gesture::Pinch(factor, middle, dx, dy)) => {
            let size = at.size.get_untracked();
            at.fitted.set_value(false);
            at.camera.update(|c| {
                let next = c.pan(dx, dy).zoom(factor, middle, size, at.scales);
                *c = over(next, at.extent);
            });
        },
        Some(Gesture::Pan(dx, dy) | Gesture::Link(dx, dy)) => at.pan(dx, dy),
        None => {},
    }
}

/// A pointer lets go.
pub fn up(event: &PointerEvent, at: Stage) {
    let _outcome = at
        .pointers
        .try_update_value(|p| p.release(event.pointer_id(), None));
}

/// A pointer is cancelled (the browser took the gesture over).
pub fn cancel(event: &PointerEvent, at: Stage) {
    at.pointers.update_value(|p| p.cancel(event.pointer_id()));
}

/// Whether the last press moved far enough to be a drag, not a tap on a pin.
pub fn dragged(at: Stage) -> bool {
    at.pointers.with_value(Pointers::dragged)
}
