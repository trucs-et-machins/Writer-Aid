//! The browser side of menu placement: measures a mounted menu and the window, asks
//! [`place`] where it goes, and follows window size changes.

use leptos::ev;
use leptos::prelude::{document, on_cleanup, window, window_event_listener};
use wasm_bindgen::JsValue;
use web_sys::{DomRect, HtmlElement, Node};

use super::{Placement, Rect, Size, Window, place};

/// The window-coordinate rect of a DOM rect.
pub fn rect_of(rect: &DomRect) -> Rect {
    Rect {
        top: rect.top(),
        bottom: rect.bottom(),
        left: rect.left(),
        right: rect.right(),
    }
}

/// Places an open menu beside `anchor` by the one rule in [`placement::place`], then shows it.
///
/// The menu is first laid out at the window's corner with no max height, so its natural size
/// is measured. It is hidden (`visibility: hidden`) until this runs: focus it afterwards.
pub fn place_menu(menu: &HtmlElement, anchor: Rect) {
    let style = menu.style();
    for (name, value) in [("left", "0px"), ("top", "0px"), ("max-height", "none")] {
        let _set: Result<(), JsValue> = style.set_property(name, value);
    }
    let natural = Size {
        width: menu.get_bounding_client_rect().width(),
        height: f64::from(menu.scroll_height()),
    };
    let placed = place(anchor, natural, window_now());
    show_at(menu, placed);
}

/// Applies a placement, marks a cut menu for its scroll shadows, and makes the menu visible.
fn show_at(menu: &HtmlElement, placed: Placement) {
    let style = menu.style();
    let _left: Result<(), JsValue> = style.set_property("left", &px(placed.left));
    let _top: Result<(), JsValue> = style.set_property("top", &px(placed.top));
    let _max: Result<(), JsValue> = match placed.max_height {
        Some(height) => style.set_property("max-height", &px(height)),
        None => style.set_property("max-height", "none"),
    };
    let _mark: Result<(), JsValue> = if placed.max_height.is_some() {
        menu.set_attribute("data-scrolls", "")
    } else {
        menu.remove_attribute("data-scrolls")
    };
    let _shown: Result<(), JsValue> = style.set_property("visibility", "visible");
}

/// A length in CSS pixels.
fn px(value: f64) -> String {
    format!("{value:.2}px")
}

/// The window's size and bottom inset now.
fn window_now() -> Window {
    let number =
        |value: Result<JsValue, JsValue>| value.ok().and_then(|v| v.as_f64()).unwrap_or(0.0);
    Window {
        width: number(window().inner_width()),
        height: number(window().inner_height()),
        inset_bottom: bottom_inset(),
    }
}

/// The bottom inset in CSS pixels: a probe lets the browser resolve `--wa-inset-bottom`, whose
/// value is `var()` and `env()`, so it cannot be read from the root's custom property.
fn bottom_inset() -> f64 {
    let Some(body) = document().body() else {
        return 0.0;
    };
    let Ok(probe) = document().create_element("div") else {
        return 0.0;
    };
    let _style: Result<(), JsValue> = probe.set_attribute(
        "style",
        "position: fixed; visibility: hidden; height: 0; padding-bottom: var(--wa-inset-bottom)",
    );
    let _added: Result<Node, JsValue> = body.append_child(&probe);
    let inset = window()
        .get_computed_style(&probe)
        .ok()
        .flatten()
        .and_then(|style| style.get_property_value("padding-bottom").ok())
        .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok())
        .unwrap_or(0.0);
    let _removed: Result<Node, JsValue> = body.remove_child(&probe);
    inset
}

/// The button a menu hangs from: the menu's anchor element, which wraps it.
pub fn anchor_of(menu: &HtmlElement) -> Rect {
    menu.parent_element().map_or_else(Rect::default, |anchor| {
        rect_of(&anchor.get_bounding_client_rect())
    })
}

/// Runs `place` when the window changes size or turns, while the caller lives.
pub fn replace_on_resize(place: impl Fn() + 'static) {
    let resized = window_event_listener(ev::resize, move |_| place());
    on_cleanup(move || resized.remove());
}
