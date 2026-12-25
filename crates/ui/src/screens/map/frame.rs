//! Brings the view to a pin: focus when placing starts, centring on a pin asked for by a list
//! row or `?show=`, and showing both pins of a conflict pair.

use leptos::prelude::{Effect, Get, GetUntracked, Set, WithUntracked};
use wa_api::PinView;
use wa_domain::PinId;
use wasm_bindgen::JsCast;
use web_sys::HtmlElement;

use super::edit::{Mode, layout_of};
use super::settle::{pair_view, partner};
use super::stage::Stage;
use super::state::{Loaded, MapState};
use crate::view::stage::measure;

/// Moves the focus with each change of mode: the stage when placing or moving starts (so the
/// arrows reach the cross or the pin); when it ends, the pin moved, or the Add pin button.
pub fn focus_on_start(at: Stage, state: MapState) {
    let edit = state.edit;
    Effect::new(move |was: Option<Mode>| {
        let now = edit.mode.get();
        match (was.unwrap_or(Mode::Still), &now) {
            (Mode::Still, Mode::Placing | Mode::Moving(..)) => focus_stage(at),
            (Mode::Moving(id, _), Mode::Still) => {
                let pin = format!(".wa-map__pin[data-id=\"{id}\"]");
                if !focus_selector(&pin) {
                    focus_stage(at);
                }
            },
            (Mode::Placing, Mode::Still) => {
                let form = edit.form_open.get_untracked();
                if !form && !focus_selector(".wa-map__add") {
                    focus_stage(at);
                }
            },
            _ => {},
        }
        now
    });
}

/// Gives the stage the focus, if it is on screen.
fn focus_stage(at: Stage) {
    if let Some(el) = at.node.get_untracked() {
        let _focused = el.focus();
    }
}

/// Gives the focus to the first element matching `selector`; whether one was found.
fn focus_selector(selector: &str) -> bool {
    web_sys::window()
        .and_then(|window| window.document())
        .and_then(|document| document.query_selector(selector).ok().flatten())
        .and_then(|el| el.dyn_into::<HtmlElement>().ok())
        .is_some_and(|el| el.focus().is_ok())
}

/// The pin asked for by a list row or `?show=`: brought to the middle of the view, once it is read.
pub fn centre(at: Stage, state: MapState) {
    Effect::new(move |_| {
        let Some(id) = state.edit.centre.get() else {
            return;
        };
        let Some(pin) = pin_now(state, id) else {
            return;
        };
        state.edit.centre.set(None);
        if let Some(size) = measure(at.node) {
            at.size.set(size);
        }
        at.show(
            layout_of((u32::from(pin.x), u32::from(pin.y)), at.extent),
            || (),
        );
    });
}

/// A pin of the map as read now, without tracking.
fn pin_now(state: MapState, id: PinId) -> Option<PinView> {
    state.loaded.with_untracked(|loaded| match loaded {
        Loaded::Found(view) => view.pins.iter().find(|pin| pin.id == id).cloned(),
        Loaded::Waiting | Loaded::Missing => None,
    })
}

/// Opening a conflict copy or its original shows both pins: the view moves to take them in.
pub fn pair(at: Stage, state: MapState) {
    Effect::new(move |was: Option<Option<PinId>>| {
        let now = state.peek.get();
        if was.is_some_and(|before| before != now) {
            let pair = now.and_then(|id| {
                let pins = state.pins();
                let other = partner(&pins, id)?;
                let a = pin_now(state, id)?;
                let b = pin_now(state, other)?;
                Some((a, b))
            });
            if let Some((a, b)) = pair {
                let points = (
                    layout_of(point_of(&a), at.extent),
                    layout_of(point_of(&b), at.extent),
                );
                at.glide(
                    pair_view(points.0, points.1, at.size.get_untracked()),
                    || (),
                );
            }
        }
        now
    });
}

/// A pin's picture coordinate, as a pair of numbers.
fn point_of(pin: &PinView) -> (u32, u32) {
    (u32::from(pin.x), u32::from(pin.y))
}
