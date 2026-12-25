//! The pins as a plain list: beside a picture (the Pins button) or in place of one, so the map
//! is usable without sight or a pointer. Choosing a pin opens its card.

use leptos::prelude::{
    ClassAttribute, CollectView, ElementChild, IntoAny, IntoView, OnAttribute, Set, component, view,
};
use wa_api::PinView;

use super::state::MapState;
use super::words::{CONFLICT, NO_PINS, gone, heading};
use crate::components::Icon;

/// The map's pins, one button each.
#[component]
pub fn PinList(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    move || {
        let pins = state.pins();
        if pins.is_empty() {
            return view! { <p class="wa-map__note">{NO_PINS}</p> }.into_any();
        }
        view! {
            <ul class="wa-map__list">
                {pins.into_iter().map(|pin| row(state, pin)).collect_view()}
            </ul>
        }
        .into_any()
    }
}

/// One pin in the list: its name, and what is unusual about it in words.
fn row(state: MapState, pin: PinView) -> impl IntoView {
    let id = pin.id;
    let name = heading(&pin.label, &pin.page_title);
    let page = (!pin.label.trim().is_empty())
        .then_some(pin.page_title)
        .map(|title| format!("On {title}"));
    let reason = pin.gone.map(gone);
    let copy = pin.conflict.then_some(CONFLICT);
    let icon = if pin.conflict {
        "sync_problem"
    } else if pin.gone.is_some() {
        "cloud_off"
    } else {
        ""
    };
    view! {
        <li>
            <button type="button" class="wa-map__row" on:click=move |_| {
                state.peek.set(Some(id));
                state.edit.centre.set(Some(id));
            }>
                <span class="wa-map__row-name">
                    {(!icon.is_empty()).then(|| view! { <Icon name=icon /> })}
                    {name}
                </span>
                {page.map(|text| view! { <span class="wa-map__row-page">{text}</span> })}
                {reason.map(|text| view! { <span class="wa-map__row-note">{text}</span> })}
                {copy.map(|text| view! { <span class="wa-map__row-note">{text}</span> })}
            </button>
        </li>
    }
}
