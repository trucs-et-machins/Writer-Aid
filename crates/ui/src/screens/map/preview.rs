//! Demo previews of the pin editing (feature `demo` only).
//!
//! `?placing`, `?pinform`, `?moving=<n>` (the nth pin), `?settle` (the first conflict copy's
//! card) and `?older` (the older-devices question). Each applies once, when the map is read.

use leptos::prelude::{Effect, GetUntracked, GetValue, Set, SetValue, StoredValue, With};
use leptos_router::hooks::use_location;

use super::form::Form;
use super::moving;
use super::placing;
use super::rename;
use super::state::{Loaded, MapState};
use crate::screens::older_devices::preview_devices;
use crate::screens::search::kit::param;

/// Applies the preview the address asks for, once the map is read.
pub fn apply(state: MapState) {
    let search = use_location().search.get_untracked();
    let started = StoredValue::new(false);
    Effect::new(move |_| {
        if started.get_value() {
            return;
        }
        if !state
            .loaded
            .with(|loaded| matches!(loaded, Loaded::Found(_)))
        {
            return;
        }
        started.set_value(true);
        show(state, &search);
    });
}

/// Does what the address asks for.
fn show(state: MapState, search: &str) {
    let edit = state.edit;
    let pins = state.pins();
    if param(search, "placing").is_some() {
        placing::start(edit);
    }
    if param(search, "pinform").is_some() {
        let tried = param(search, "pinform").is_some_and(|raw| raw == "tried");
        edit.form.set(Form {
            tried,
            ..Form::new_at(5_000, 5_000)
        });
        edit.form_open.set(true);
    }
    if param(search, "rename").is_some()
        && let Some(title) = rename::current(state)
    {
        state.rename().begin(&title);
    }
    if let Some(n) = param(search, "moving").and_then(|raw| raw.parse::<usize>().ok())
        && let Some(pin) = pins.get(n)
    {
        moving::begin(edit, state.id, pin);
    }
    if param(search, "settle").is_some() {
        state
            .peek
            .set(pins.iter().find(|pin| pin.conflict).map(|pin| pin.id));
    }
    if param(search, "older").is_some() {
        edit.older.set(preview_devices());
        edit.older_open.set(true);
    }
}
