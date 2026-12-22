//! The graph's keys: arrows move between dots, Enter opens one, Escape closes, + − and 0
//! zoom and fit. The wheel and pinch listeners are shared (`view::listen`).

use leptos::prelude::{GetUntracked, Update, WithUntracked, WithValue};
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, KeyboardEvent, SvgElement};

use super::keys::{Key, key, step};
use super::scene::Scene;
use super::stage::Stage;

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
