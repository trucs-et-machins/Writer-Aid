//! The stage's own wheel and pinch listeners, added as not passive so they can stop the
//! browser zooming the whole app; and its keys.

use leptos::prelude::{
    Effect, Get, GetUntracked, LocalStorage, StoredValue, Update, UpdateValue, WithUntracked,
    WithValue, on_cleanup,
};
use wasm_bindgen::JsCast;
use wasm_bindgen::prelude::Closure;
use web_sys::{AddEventListenerOptions, Element, Event, KeyboardEvent, SvgElement, WheelEvent};

use super::keys::{Key, key, step};
use super::scene::Scene;
use super::stage::{Stage, local};
use super::wheel::{Pinch, TAKEN, Wheel, wheel};

type Listener = Closure<dyn FnMut(Event)>;

/// Takes the wheel and the `WebKit` pinch gestures over the stage once it is on screen.
pub fn take_zoom(at: Stage) {
    let held: StoredValue<Vec<(&'static str, Listener)>, LocalStorage> =
        StoredValue::new_local(Vec::new());
    Effect::new(move |_| {
        let Some(el) = at.node.get() else { return };
        let pinch = StoredValue::new_local(Pinch::default());
        let options = AddEventListenerOptions::new();
        options.set_passive(false);
        for name in TAKEN {
            let listener = Listener::new(move |event: Event| on_zoom(&event, at, pinch));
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

/// A wheel or a pinch step: zooms around the pointer and stops the app from zooming.
fn on_zoom(event: &Event, at: Stage, pinch: StoredValue<Pinch, LocalStorage>) {
    let number = |key: &str| {
        let value = js_sys::Reflect::get(event, &key.into()).ok()?;
        value.as_f64()
    };
    let answer = if let Some(wheeled) = event.dyn_ref::<WheelEvent>() {
        let input = Wheel {
            dy: wheeled.delta_y(),
            mode: wheeled.delta_mode(),
            ctrl: wheeled.ctrl_key() || wheeled.meta_key(),
        };
        Some(wheel(input, at.size.get_untracked().1))
    } else if event.type_() == "gesturechange" {
        let scale = number("scale").unwrap_or(1.0);
        pinch.try_update_value(|p| p.change(scale))
    } else {
        pinch.try_update_value(Pinch::start)
    };
    let Some(answer) = answer else { return };
    if answer.prevent {
        event.prevent_default();
    }
    if (answer.factor - 1.0).abs() > f64::EPSILON {
        let point = number("clientX")
            .zip(number("clientY"))
            .map(|(x, y)| local(x, y, at.node));
        at.zoom(answer.factor, point);
    }
}

/// The dot an event came from (its `data-n`).
fn dot_of(event: &Event) -> Option<usize> {
    let el = event.target()?.dyn_into::<Element>().ok()?;
    el.get_attribute("data-n")?.parse().ok()
}

/// Keys on the stage or a dot: arrows, Enter, Escape, + − and 0.
pub fn on_key(event: &KeyboardEvent, at: Stage, scene: Scene) {
    let Some(asked) = key(&event.key()) else {
        return;
    };
    if event.ctrl_key() || event.alt_key() || event.meta_key() {
        return;
    }
    let from = dot_of(event);
    match asked {
        Key::Step(x, y) => {
            let next = from.map_or(Some(0), |from| {
                at.edges
                    .with_untracked(|edges| at.nodes.with_value(|n| step(n, edges, from, (x, y))))
            });
            if let Some(next) = next {
                focus(at, next);
            }
        },
        Key::Open => match from.and_then(|n| at.id(n)) {
            Some(id) => scene.pick.update(|pick| pick.open(id)),
            None => return,
        },
        Key::Close => {
            let mut closed = false;
            scene.pick.update(|pick| closed = pick.escape());
            if !closed {
                return;
            }
        },
        Key::In => at.zoom(1.4, None),
        Key::Out => at.zoom(1.0 / 1.4, None),
        Key::Fit => at.fit(true),
    }
    event.prevent_default();
}

/// Focuses dot `n`, gliding to it first if it is off screen.
pub fn focus(at: Stage, n: usize) {
    let put = move || {
        let found = at.node.get_untracked().and_then(|stage| {
            stage
                .query_selector(&format!("[data-n=\"{n}\"]"))
                .ok()
                .flatten()
        });
        if let Some(dot) = found.and_then(|el| el.dyn_into::<SvgElement>().ok()) {
            let _focused = dot.focus();
        }
    };
    if at.visible(n, 40.0, 1.0) {
        put();
    } else {
        at.show(n, put);
    }
}
