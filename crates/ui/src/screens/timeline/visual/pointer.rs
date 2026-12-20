//! Pointer events on the field.
//!
//! Hovering shows a card, a tap or click opens the side panel,
//! a drag moves through time and scrolls the lanes, two fingers pinch time, a long press
//! shows the card on a phone.

use std::time::Duration;

use leptos::prelude::{GetUntracked, GetValue, Set, UpdateValue, WithValue, set_timeout};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, PointerEvent};

use super::board::{Board, Open};
use super::input::{Hit, dragged};
use super::listen::apply;
use super::marks::MarkKind;
use crate::screens::graph::gesture::{Pointers, Release};
use crate::screens::graph::stage::local;
use crate::screens::graph::view::Point;

/// How long a finger rests on a block before its card shows.
const HOLD: Duration = Duration::from_millis(480);

fn at_pointer(event: &PointerEvent, board: Board) -> Point {
    let (x, y) = (f64::from(event.client_x()), f64::from(event.client_y()));
    local(x, y, board.stage.node)
}

fn touch(event: &PointerEvent) -> bool {
    event.pointer_type() == "touch"
}

/// What the event landed on: the nearest element with a `data-hit`.
pub fn hit_of(event: &Event) -> Option<Hit> {
    let el = event.target()?.dyn_into::<Element>().ok()?;
    let found = el.closest("[data-hit]").ok().flatten()?;
    Hit::parse(&found.get_attribute("data-hit")?)
}

/// A pointer goes down; a finger on a block starts the long-press timer.
pub fn down(event: &PointerEvent, board: Board) {
    let point = at_pointer(event, board);
    let (hit, finger) = (hit_of(event), touch(event));
    let at = board.stage;
    at.pointers
        .update_value(|p| p.press(event.pointer_id(), point, None, finger));
    let mine = at.press(hit);
    if let (true, Some(hit)) = (finger, hit) {
        set_timeout(
            move || {
                let still = at.press.try_get_value().map(|p| p.count) == Some(mine)
                    && at.pointers.with_value(|p| p.pressed() && !p.dragged());
                if still {
                    board.card.set(Some((hit, point)));
                }
            },
            HOLD,
        );
    }
}

/// A pointer moves: the mouse alone points at blocks; a press drags or pinches.
pub fn moved(event: &PointerEvent, board: Board) {
    let point = at_pointer(event, board);
    let at = board.stage;
    if !at.pointers.with_value(Pointers::pressed) {
        if !touch(event) {
            let hit = hit_of(event);
            let shown = board.card.get_untracked().map(|(h, _)| h);
            if shown != hit {
                board.card.set(hit.map(|h| (h, point)));
            }
        }
        return;
    }
    let tracked = at
        .pointers
        .try_update_value(|p| p.track(event.pointer_id(), point.0, point.1))
        .flatten();
    let Some(gesture) = tracked else { return };
    if let Some(el) = at.node.get_untracked() {
        let _kept = el.set_pointer_capture(event.pointer_id());
    }
    if board.card.get_untracked().is_some() {
        board.card.set(None);
    }
    for act in dragged(gesture, at.vertical.get_untracked()) {
        apply(at, act);
    }
}

/// A pointer lets go: a tap opens the panel (on a marker, its card on a phone).
pub fn up(event: &PointerEvent, board: Board) {
    let point = at_pointer(event, board);
    let outcome = board
        .stage
        .pointers
        .try_update_value(|p| p.release(event.pointer_id(), None))
        .flatten();
    if !matches!(outcome, Some(Release::Tap(_))) {
        return;
    }
    match board.stage.press.get_value().hit {
        Some(Hit::Scene(n)) => {
            board.card.set(None);
            board.open.set(Some(Open::Scene(n)));
        },
        Some(Hit::Mark(n)) if touch(event) => board.card.set(Some((Hit::Mark(n), point))),
        Some(Hit::Mark(n)) => board.open.set(marker_opens(board, n)),
        None => {
            board.card.set(None);
            board.open.set(None);
        },
    }
}

/// What a click on a marker opens: its scene for a finding, else its character.
fn marker_opens(board: Board, n: usize) -> Option<Open> {
    board.model.with_value(|m| {
        let marker = m.markers.get(n)?;
        let scene = marker.scene.filter(|_| marker.kind == MarkKind::Finding);
        Some(match scene.and_then(|id| m.block_of(id)) {
            Some(block) => Open::Scene(block),
            None => Open::Person(marker.person),
        })
    })
}

/// A pointer is cancelled (the browser took the gesture over).
pub fn cancel(event: &PointerEvent, board: Board) {
    board
        .stage
        .pointers
        .update_value(|p| p.cancel(event.pointer_id()));
}

/// The mouse leaves the field: nothing is pointed at.
pub fn left(event: &PointerEvent, board: Board) {
    if !touch(event) && !board.stage.pointers.with_value(Pointers::pressed) {
        board.card.set(None);
    }
}
