//! The card's actions: Edit, Move and Remove for a pin.
//!
//! A conflict copy has none of them: its choices come from `KeepChoices`, which offers Remove
//! when the copy is the only version left. Move is disabled, with its reason, without a picture.

use leptos::prelude::{AddAnyAttr, ClassAttribute, ElementChild, IntoView, Set, component, view};
use wa_api::PinView;

use super::edit::{self, view_draft};
use super::form::Form;
use super::moving;
use super::state::MapState;
use super::words_edit::{EDIT, MOVE, MOVE_NEEDS_PICTURE, REMOVE};
use crate::components::{Button, ButtonStyle};
use crate::state::use_app;

/// Edit, Move and Remove for `pin`, which the card shows (none for a conflict copy).
#[component]
pub fn PinActions(
    /// The map's state.
    state: MapState,
    /// The pin the card shows.
    pin: PinView,
) -> impl IntoView {
    let app = use_app();
    let edit = state.edit;
    let map = state.id;
    let id = pin.id;
    let draft = view_draft(map, &pin);
    let form_draft = draft.clone();
    let remove_draft = draft;
    let copy = pin.conflict;
    let moving_pin = pin;
    let ready = move || state.has_picture();
    view! {
        {(!copy).then(|| view! {
            <Button variant=ButtonStyle::Outlined on:click=move |_| {
                edit.form.set(Form::editing(id, form_draft.clone()));
                edit.form_open.set(true);
            }>
                {EDIT}
            </Button>
            <Button variant=ButtonStyle::Outlined attr:disabled=move || !ready() on:click=move |_| {
                state.peek.set(None);
                moving::begin(edit, map, &moving_pin);
            }>
                {MOVE}
            </Button>
            <p class="wa-map__peek-copy wa-map__peek-gone" class:wa-map__edit-hint--hidden=ready>{MOVE_NEEDS_PICTURE}</p>
            <Button variant=ButtonStyle::Text on:click=move |_| {
                state.peek.set(None);
                edit::remove(app, edit, id, remove_draft.clone(), map);
            }>
                {REMOVE}
            </Button>
        })}
    }
}
