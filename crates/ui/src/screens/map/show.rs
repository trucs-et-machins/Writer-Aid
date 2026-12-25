//! `?show=<pin>`: opens that pin's card and brings it into view, once per address, also when
//! only the query changes (links from a page's "On maps" use it).

use leptos::prelude::{Effect, Get, Set, SetValue, StoredValue, WithValue};
use leptos_router::hooks::use_location;
use wa_domain::PinId;

use super::state::MapState;
use crate::screens::search::kit::param;

/// Follows `?show=` for the map: each new value opens and centres that pin, once the map is read.
pub fn follow(state: MapState) {
    let search = use_location().search;
    let applied = StoredValue::new(None::<String>);
    Effect::new(move |_| {
        let Some(raw) = param(&search.get(), "show") else {
            return;
        };
        if applied.with_value(|done| done.as_deref() == Some(raw.as_str())) {
            return;
        }
        let Ok(id) = raw.parse::<PinId>() else {
            return;
        };
        if !state.pins().iter().any(|pin| pin.id == id) {
            return;
        }
        applied.set_value(Some(raw));
        state.peek.set(Some(id));
        state.edit.centre.set(Some(id));
    });
}
