//! Pointer events on the stage: hovering shows a card, a tap opens the panel, a drag moves
//! the view or draws a link, two fingers pinch, a long press shows the card on a phone.

use std::time::Duration;

use leptos::prelude::{
    GetUntracked, GetValue, Set, SetValue, Update, UpdateValue, WithUntracked, WithValue,
    set_timeout,
};
use wa_domain::PageId;
use web_sys::PointerEvent;

use super::gesture::{Gesture, Pointers, Release};
use super::scene::Scene;
use super::select::Selection;
use super::stage::Stage;
use crate::view::stage::local;

/// How long a finger rests on a dot before its card shows.
const HOLD: Duration = Duration::from_millis(480);

fn at_pointer(event: &PointerEvent, at: Stage) -> (f64, f64) {
    let (x, y) = (event.client_x(), event.client_y());
    local(f64::from(x), f64::from(y), at.node)
}

fn touch(event: &PointerEvent) -> bool {
    event.pointer_type() == "touch"
}

/// A pointer goes down: maybe on a dot; a finger starts the long-press timer.
pub fn down(event: &PointerEvent, at: Stage, scene: Scene) {
    let point = at_pointer(event, at);
    let finger = touch(event);
    let dot = at.hit(point, finger);
    at.pointers
        .update_value(|p| p.press(event.pointer_id(), point, dot, finger));
    at.presses.update_value(|n| *n = n.wrapping_add(1));
    if finger && dot.is_some() {
        let mine = at.presses.get_value();
        set_timeout(move || hold(at, scene, mine), HOLD);
    }
}

/// The long press fires, if its press is still resting on its dot.
fn hold(at: Stage, scene: Scene, mine: u32) {
    if at.presses.try_get_value() != Some(mine) {
        return;
    }
    let held = at.pointers.try_update_value(Pointers::hold).flatten();
    if let Some(id) = held.and_then(|n| at.id(n)) {
        scene.pick.update(|pick| pick.hold(Some(id)));
    }
}

/// A pointer moves: the mouse alone points at dots; a press drags, pinches or links.
pub fn moved(event: &PointerEvent, at: Stage, scene: Scene) {
    let point = at_pointer(event, at);
    if !at.pointers.with_value(Pointers::pressed) {
        if !touch(event) {
            point_at(scene, at.hit(point, false).and_then(|n| at.id(n)));
        }
        return;
    }
    let Some(gesture) = at
        .pointers
        .try_update_value(|p| p.track(event.pointer_id(), point.0, point.1))
        .flatten()
    else {
        return;
    };
    if let Some(el) = at.node.get_untracked() {
        let _kept = el.set_pointer_capture(event.pointer_id());
    }
    let (width, height) = at.size.get_untracked();
    if let Gesture::Link(x, y) = gesture {
        let from = at.pointers.with_value(Pointers::from);
        let target = at.hit((x, y), touch(event)).filter(|n| Some(*n) != from);
        point_at(scene, target.and_then(|n| at.id(n)));
        let layout = at.camera.get_untracked().to_layout((x, y), (width, height));
        at.drag.set(from.map(|from| (from, layout)));
        return;
    }
    if scene
        .pick
        .with_untracked(|p| p.hover.is_some() || p.held.is_some())
    {
        scene.pick.update(|pick| {
            pick.hover(None);
            pick.hold(None);
        });
    }
    at.fitted.set_value(false);
    at.camera.update(|c| {
        *c = match gesture {
            Gesture::Pinch(factor, middle, dx, dy) => {
                c.pan(dx, dy)
                    .zoom(factor, middle, (width, height), at.scales)
            },
            Gesture::Pan(dx, dy) | Gesture::Link(dx, dy) => c.pan(dx, dy),
        };
    });
}

/// Points the hover at a page, or none, when it changes.
fn point_at(scene: Scene, on: Option<PageId>) {
    if scene.pick.with_untracked(Selection::hovered) != on {
        scene.pick.update(|pick| pick.hover(on));
    }
}

/// A pointer lets go: a tap opens the panel (or closes things), a link opens the dialog.
pub fn up(event: &PointerEvent, at: Stage, scene: Scene) {
    let point = at_pointer(event, at);
    let over = at.hit(point, touch(event));
    let outcome = at
        .pointers
        .try_update_value(|p| p.release(event.pointer_id(), over))
        .flatten();
    at.drag.set(None);
    match outcome {
        Some(Release::Tap(dot)) => {
            let id = dot.and_then(|n| at.id(n));
            scene.pick.update(|pick| pick.tap(id));
        },
        Some(Release::Link(from, to)) => {
            scene.pick.update(|pick| pick.hover(None));
            if let (Some(from), Some(to)) = (at.id(from), at.id(to)) {
                scene.relate(from, Some(to));
            }
        },
        None => {},
    }
}

/// A pointer is cancelled (the browser took the gesture over).
pub fn cancel(event: &PointerEvent, at: Stage) {
    at.pointers.update_value(|p| p.cancel(event.pointer_id()));
    at.drag.set(None);
}

/// The mouse leaves the stage: nothing is pointed at.
pub fn left(event: &PointerEvent, at: Stage, scene: Scene) {
    if !touch(event) && !at.pointers.with_value(Pointers::pressed) {
        scene.pick.update(|pick| pick.hover(None));
        at.line.set(None);
    }
}
