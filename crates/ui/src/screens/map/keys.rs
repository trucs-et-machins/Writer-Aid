//! The map's keys.
//!
//! With no pin focused, arrows pan the picture; from a focused pin, arrows move to the nearest
//! pin that way. + and − zoom, 0 fits, Escape closes the card. Enter and Space open a pin
//! through its button. Pure parts are tested.

use leptos::prelude::{GetUntracked, Set};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlElement, KeyboardEvent};

use super::pin::Spot;
use super::stage::Stage;
use super::state::MapState;
use crate::screens::graph::keys::{Key, key};
use crate::view::camera::Point;

/// How far an arrow pans the picture, in stage pixels.
const PAN: f64 = 48.0;

/// The pin that is `way` from pin `from` (an x and y step of −1, 0 or 1): the nearest one
/// that lies that way. Pure.
pub fn step(points: &[Point], from: usize, way: (i8, i8)) -> Option<usize> {
    let here = *points.get(from)?;
    let (wx, wy) = (f64::from(way.0), f64::from(way.1));
    points
        .iter()
        .enumerate()
        .filter(|(n, _)| *n != from)
        .filter_map(|(n, p)| {
            let (dx, dy) = (p.0 - here.0, p.1 - here.1);
            let length = dx.hypot(dy);
            if length <= 0.0 {
                return None;
            }
            let ahead = wx.mul_add(dx, wy * dy) / length;
            (ahead > 0.3).then_some((n, length * (2.0 - ahead)))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(n, _)| n)
}

/// The pin whose button an event came from (its `data-n`).
fn pin_of(event: &KeyboardEvent) -> Option<usize> {
    let el = event.target()?.dyn_into::<Element>().ok()?;
    el.get_attribute("data-n")?.parse().ok()
}

/// Keys on the stage or a pin.
pub fn on_key(event: &KeyboardEvent, at: Stage, state: MapState, spots: &[Spot]) {
    let Some(asked) = key(&event.key()) else {
        return;
    };
    if event.ctrl_key() || event.alt_key() || event.meta_key() {
        return;
    }
    let from = pin_of(event);
    match asked {
        Key::Step(x, y) => match from {
            Some(n) => {
                let points: Vec<Point> = spots.iter().map(|s| s.at).collect();
                if let Some(next) = step(&points, n, (x, y)) {
                    focus(at, spots, next);
                }
            },
            None => at.pan(-f64::from(x) * PAN, -f64::from(y) * PAN),
        },
        Key::Close => {
            if state.peek.get_untracked().is_none() {
                return;
            }
            state.peek.set(None);
        },
        Key::In => at.zoom(1.4, None),
        Key::Out => at.zoom(1.0 / 1.4, None),
        Key::Fit => at.fit(true),
        Key::Open => return,
    }
    event.prevent_default();
}

/// Focuses pin `n`, gliding to it first if it is off the stage.
pub fn focus(at: Stage, spots: &[Spot], n: usize) {
    let Some(spot) = spots.get(n) else { return };
    let size = at.size.get_untracked();
    let layout = at.camera.get_untracked().to_layout(spot.at, size);
    let put = move || {
        let found = at.node.get_untracked().and_then(|stage| {
            stage
                .query_selector(&format!("[data-n=\"{n}\"]"))
                .ok()
                .flatten()
        });
        if let Some(pin) = found.and_then(|el| el.dyn_into::<HtmlElement>().ok()) {
            let _focused = pin.focus();
        }
    };
    if at.on_stage(layout) {
        put();
    } else {
        at.show(layout, put);
    }
}

#[cfg(test)]
mod tests {
    use super::step;

    #[test]
    fn the_next_pin_that_way_is_the_nearest() {
        let points = [
            (100.0, 100.0),
            (180.0, 102.0),
            (400.0, 100.0),
            (100.0, 300.0),
        ];
        assert_eq!(
            step(&points, 0, (1, 0)),
            Some(1),
            "the nearest to the right"
        );
        assert_eq!(step(&points, 0, (0, 1)), Some(3), "straight down");
        assert_eq!(step(&points, 0, (-1, 0)), None, "nothing to the left");
    }

    #[test]
    fn a_missing_pin_moves_nowhere() {
        assert_eq!(step(&[], 0, (1, 0)), None);
    }
}
