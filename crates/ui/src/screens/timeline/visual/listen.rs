//! The field's own wheel and pinch listeners, added as not passive so they can stop the
//! browser zooming or scrolling the whole app; its keys; and following its size.

use leptos::ev;
use leptos::prelude::{
    Effect, Get, GetUntracked, LocalStorage, Set, StoredValue, UpdateValue, With, WithValue,
    on_cleanup, request_animation_frame, window_event_listener,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{AddEventListenerOptions, Event, KeyboardEvent, WheelEvent};

use super::board::Board;
use super::input::{Act, Scroll, keyed, scrolled};
use super::stage::Stage;
use crate::screens::graph::keys::{Key, key};
use crate::screens::graph::stage::phone;
use crate::view::stage::local;
use crate::view::wheel::{Pinch, TAKEN};

type Listener = Closure<dyn FnMut(Event)>;

/// Days shown around the scene being edited.
const AROUND_TODAY: f64 = 21.0;

/// Takes the wheel and the `WebKit` pinch gestures over the field once it is on screen.
pub fn take_wheel(at: Stage) {
    let held: StoredValue<Vec<(&'static str, Listener)>, LocalStorage> =
        StoredValue::new_local(Vec::new());
    Effect::new(move |_| {
        let Some(el) = at.node.get() else { return };
        let pinch = StoredValue::new_local(Pinch::default());
        let options = AddEventListenerOptions::new();
        options.set_passive(false);
        for name in TAKEN {
            let listener = Listener::new(move |event: Event| on_wheel(&event, at, pinch));
            let added = el.add_event_listener_with_callback_and_add_event_listener_options(
                name,
                listener.as_ref().unchecked_ref(),
                &options,
            );
            if added.is_ok() {
                held.update_value(|all| all.push((name, listener)));
            }
        }
    });
    on_cleanup(move || {
        let Some(el) = at.node.get_untracked() else {
            return;
        };
        for (name, listener) in held.try_update_value(std::mem::take).unwrap_or_default() {
            let _removed =
                el.remove_event_listener_with_callback(name, listener.as_ref().unchecked_ref());
        }
    });
}

/// A wheel or a pinch step: zooms or moves time, scrolls lanes, and stops the app's own.
fn on_wheel(event: &Event, at: Stage, pinch: StoredValue<Pinch, LocalStorage>) {
    event.prevent_default();
    let number = |key: &str| js_sys::Reflect::get(event, &key.into()).ok()?.as_f64();
    let along = number("clientX")
        .zip(number("clientY"))
        .map(|(x, y)| at.split(local(x, y, at.node)).0);
    let act = if let Some(w) = event.dyn_ref::<WheelEvent>() {
        let input = Scroll {
            dx: w.delta_x(),
            dy: w.delta_y(),
            mode: w.delta_mode(),
            ctrl: w.ctrl_key() || w.meta_key(),
            shift: w.shift_key(),
        };
        let page = at.size.get_untracked().1;
        Some(scrolled(
            input,
            along.unwrap_or(0.0),
            page,
            at.vertical.get_untracked(),
        ))
    } else if event.type_() == "gesturechange" {
        let scale = number("scale").unwrap_or(1.0);
        pinch.try_update_value(|p| Act::Zoom(p.change(scale).factor, along))
    } else {
        pinch.try_update_value(|p| Act::Zoom(p.start().factor, along))
    };
    if let Some(act) = act {
        apply(at, act);
    }
}

/// Does what was asked.
pub fn apply(at: Stage, act: Act) {
    match act {
        Act::Zoom(factor, along) if (factor - 1.0).abs() > f64::EPSILON => at.zoom(factor, along),
        Act::Zoom(..) => {},
        Act::Pan(along, across) => at.pan(along, across),
    }
}

/// Keys on the field: arrows move, + − zoom, 0 fits, Escape closes the panel or the card.
pub fn on_key(event: &KeyboardEvent, board: Board) {
    if event.ctrl_key() || event.alt_key() || event.meta_key() {
        return;
    }
    let Some(asked) = key(&event.key()) else {
        return;
    };
    match asked {
        Key::Fit => fit(board),
        Key::Close if board.open.get_untracked().is_some() => board.open.set(None),
        Key::Close => board.card.set(None),
        other @ (Key::Step(..) | Key::Open | Key::In | Key::Out) => {
            match keyed(other, board.stage.vertical.get_untracked()) {
                Some(act) => apply(board.stage, act),
                None => return,
            }
        },
    }
    event.prevent_default();
}

/// Shows every dated scene.
pub fn fit(board: Board) {
    if let Some(extent) = board.model.with_value(|m| m.extent()) {
        board.stage.fit(extent);
    }
}

/// The first view once the field is laid out: around the scene being edited, the view
/// kept from before, or every scene; again on a resize while it was fitted. Phones turn
/// time downwards.
pub fn follow_size(board: Board, kept: bool) {
    let at = board.stage;
    at.set_fitted(!kept);
    Effect::new(move |_| {
        if at.node.get().is_none() {
            return;
        }
        request_animation_frame(move || {
            at.remeasure();
            let today = board.model.with_value(|m| m.today_start());
            match today {
                Some(day) if !kept => at.show(day, AROUND_TODAY),
                _ if at.fitted() => fit(board),
                _ => {},
            }
        });
    });
    let resize = window_event_listener(ev::resize, move |_| {
        at.vertical.set(phone());
        at.remeasure();
        if at.fitted() {
            fit(board);
        }
    });
    on_cleanup(move || resize.remove());
    Effect::new(move |was: Option<bool>| {
        let open = board.open.with(Option::is_some);
        if was.is_some_and(|w| w != open) {
            request_animation_frame(move || at.remeasure());
        }
        open
    });
}
