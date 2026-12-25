//! Brings the view to a pin: focus when placing starts, centring on a pin asked for by a list
//! row or `?show=`, and showing both pins of a conflict pair.

use leptos::prelude::{Effect, Get, GetUntracked, Set, With, WithUntracked};
use wa_api::PinView;
use wa_domain::PinId;

use super::edit::{Editing, Mode, layout_of};
use super::settle::{pair_view, partner};
use super::stage::Stage;
use super::state::{Loaded, MapState};
use crate::view::stage::measure;

/// When placing starts, the stage takes focus so that the arrows reach the cross.
pub fn focus_on_start(at: Stage, edit: Editing) {
    Effect::new(move |was: Option<bool>| {
        let now = edit.mode.with(|mode| *mode == Mode::Placing);
        if now
            && was != Some(true)
            && let Some(el) = at.node.get_untracked()
        {
            let _focused = el.focus();
        }
        now
    });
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
