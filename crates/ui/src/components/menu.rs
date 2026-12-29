//! Overflow menus: an icon button that opens a short list of actions, placed by [`placement`].

use leptos::either::Either;
use leptos::ev::{KeyboardEvent, MouseEvent};
use leptos::html;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ChildrenFn, ClassAttribute, Effect, ElementChild, Get,
    GetUntracked, GlobalAttributes, IntoView, NodeRef, NodeRefAttribute, OnAttribute, RwSignal,
    Set, Show, StoredValue, StyleAttribute, TextProp, Update, WithValue, component, document, view,
    window,
};
use wasm_bindgen::{JsCast as _, JsValue};
use web_sys::{DomRect, Element, HtmlElement, Node};

use super::placement::{self, Placement, Rect, Size, Window};
use super::{Icon, IconButton, aria_bool};
use crate::state::use_app;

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
    let placed = placement::place(anchor, natural, window_now());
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
fn anchor_of(menu: &HtmlElement) -> Rect {
    menu.parent_element().map_or_else(Rect::default, |anchor| {
        rect_of(&anchor.get_bounding_client_rect())
    })
}

/// An icon button opening a menu of [`MenuItem`]s. Escape, a tap outside and the Android
/// back button close it; the arrow keys move between items. Choosing an item closes it once
/// the click reaches the menu, after the item's own `on:click` ran.
#[component]
pub fn Menu(
    /// What the button is called, such as "More".
    #[prop(into)]
    label: TextProp,
    /// Icon of the button; three dots by default.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// The items.
    children: ChildrenFn,
) -> impl IntoView {
    let open = RwSignal::new(false);
    let list = NodeRef::<html::Div>::new();
    use_app().overlays.track(open);
    let name = StoredValue::new(label.clone());
    Effect::new(move |_| {
        if let Some(menu) = list.get() {
            place_menu(&menu, anchor_of(&menu));
            focus_item(&menu, |_count, _current| 0);
        }
    });
    view! {
        <div class="wa-menu-anchor" on:keydown=move |event: KeyboardEvent| keys(&event, open, list)>
            <IconButton
                icon=icon.unwrap_or("more_vert")
                label=label
                attr:aria-haspopup="menu"
                attr:aria-expanded=move || aria_bool(open.get())
                on:click=move |_| open.update(|shown| *shown = !*shown)
            />
            <Show when=move || open.get()>
                <div class="wa-menu-scrim" on:click=move |_| open.set(false)></div>
                <div
                    class="wa-menu"
                    style="visibility: hidden"
                    role="menu"
                    aria-label=move || name.with_value(TextProp::get)
                    node_ref=list
                    on:click=move |event: MouseEvent| close_on_item(&event, open)
                >
                    {children()}
                </div>
            </Show>
        </div>
    }
}

/// One action of a [`Menu`]: add `on:click`, or give `href`. Choosing it closes the menu.
#[component]
pub fn MenuItem(
    /// What it does.
    label: &'static str,
    /// Leading icon name.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Makes it a link to this address.
    #[prop(optional, into)]
    href: Option<String>,
    /// Destructive look (error color).
    #[prop(optional)]
    danger: bool,
) -> impl IntoView {
    let class = if danger {
        "wa-menu__item wa-menu__item--danger"
    } else {
        "wa-menu__item"
    };
    let icon = icon.map(|name| view! { <Icon name=name /> });
    match href {
        Some(href) => Either::Left(view! {
            <a class=class role="menuitem" href=href>{icon}{label}</a>
        }),
        None => Either::Right(view! {
            <button type="button" class=class role="menuitem">{icon}{label}</button>
        }),
    }
}

/// Closes the menu when a click comes up from one of its items.
///
/// Never close it in the item's own handler: a real click runs pending reactive work
/// between two listeners, so the item was gone before the caller's `on:click` ran.
fn close_on_item(event: &MouseEvent, open: RwSignal<bool>) {
    let on_item = event
        .target()
        .and_then(|target| target.dyn_into::<Element>().ok())
        .and_then(|element| element.closest("[role=menuitem]").ok().flatten())
        .is_some();
    if on_item {
        open.set(false);
    }
}

fn keys(event: &KeyboardEvent, open: RwSignal<bool>, list: NodeRef<html::Div>) {
    if !open.get_untracked() {
        return;
    }
    let Some(menu) = list.get_untracked() else {
        return;
    };
    match event.key().as_str() {
        "Escape" => open.set(false),
        "ArrowDown" => focus_item(&menu, |count, current| {
            current.map_or(0, |at| (at + 1) % count)
        }),
        "ArrowUp" => focus_item(&menu, |count, current| {
            current.map_or(count - 1, |at| (at + count - 1) % count)
        }),
        _ => return,
    }
    event.prevent_default();
}

/// Focuses the item `pick(count, focused)` returns, among the menu's items.
fn focus_item(menu: &HtmlElement, pick: impl Fn(u32, Option<u32>) -> u32) {
    let Ok(items) = menu.query_selector_all("[role=menuitem]") else {
        return;
    };
    let count = items.length();
    if count == 0 {
        return;
    }
    let active = document().active_element().map(JsValue::from);
    let current = (0..count).find(|at| items.item(*at).map(JsValue::from) == active);
    let target = items
        .item(pick(count, current))
        .and_then(|node| node.dyn_into::<HtmlElement>().ok());
    if let Some(item) = target {
        let _focused: Result<(), JsValue> = item.focus();
    }
}
