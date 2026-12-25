//! The strip under the picture: Add pin (or why it cannot be), the placing and moving controls,
//! and the pin form and older-devices question they open.

use leptos::prelude::{
    Callback, ClassAttribute, ElementChild, Get, GlobalAttributes, IntoAny, IntoView, OnAttribute,
    Set, Signal, component, view,
};

use super::edit::{self, Mode};
use super::form::dialog::PinForm;
use super::moving;
use super::placing;
use super::state::MapState;
use super::words_edit::{
    ADD_PIN, ANYWAY_PIN, CANCEL, MOVING_HINT, MOVING_KEYS, NO_PICTURE_PINS, PLACING_HINT,
    PLACING_KEYS, SAVE, TAP_ON_PICTURE,
};
use crate::components::Icon;
use crate::screens::older_devices::OlderDevicesDialog;
use crate::state::use_app;

/// The bar under the picture, in the mode the map is in, with the dialogs it opens.
#[component]
pub fn EditBar(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    let app = use_app();
    let edit = state.edit;
    view! {
        <div class="wa-map__edit">
            {move || match edit.mode.get() {
                Mode::Still => still(state).into_any(),
                Mode::Placing => placing_bar(state).into_any(),
                Mode::Moving(..) => moving_bar(state).into_any(),
            }}
            <PinForm state=state />
            <OlderDevicesDialog
                open=edit.older_open
                devices=Signal::derive(move || edit.older.get())
                confirm=ANYWAY_PIN
                on_confirm=Callback::new(move |()| edit::resend_anyway(app, edit))
            />
        </div>
    }
}

/// The add button, disabled with its reason while the map has no picture.
fn still(state: MapState) -> impl IntoView {
    let edit = state.edit;
    let ready = move || state.has_picture();
    view! {
        <button type="button" class="wa-btn wa-btn--filled wa-map__add"
            disabled=move || !ready()
            on:click=move |_| {
                state.peek.set(None);
                placing::start(edit);
            }>
            <Icon name="add" />
            {ADD_PIN}
        </button>
        <p class="wa-map__edit-hint" class:wa-map__edit-hint--hidden=ready>{NO_PICTURE_PINS}</p>
    }
}

/// The hint and Cancel while a pin is being placed; the cross is drawn by the canvas.
fn placing_bar(state: MapState) -> impl IntoView {
    let edit = state.edit;
    view! {
        <p class="wa-map__edit-hint" role="status">{move || if edit.missed.get() { TAP_ON_PICTURE } else { PLACING_HINT }} <span class="wa-map__keys-hint">{PLACING_KEYS}</span></p>
        <button type="button" class="wa-btn wa-btn--text" on:click=move |_| edit.stop()>{CANCEL}</button>
    }
}

/// The hint, Cancel and Save while a pin is moved.
fn moving_bar(state: MapState) -> impl IntoView {
    let app = use_app();
    let edit = state.edit;
    view! {
        <p class="wa-map__edit-hint" role="status">{move || if edit.missed.get() { TAP_ON_PICTURE } else { MOVING_HINT }} <span class="wa-map__keys-hint">{MOVING_KEYS}</span></p>
        <button type="button" class="wa-btn wa-btn--text" on:click=move |_| edit.stop()>{CANCEL}</button>
        <button type="button" class="wa-btn wa-btn--filled" on:click=move |_| moving::save(app, state)>{SAVE}</button>
    }
}
