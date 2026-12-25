//! The read-only map at `/map/:id`: a picture with its pins on it.
//!
//! Reached from the wiki; its notes open at `/page/:id`. Pins open a card; the list of pins is
//! there without a picture, and beside it on demand. `?pin=n` opens the card of the nth pin.

#![cfg_attr(
    not(target_arch = "wasm32"),
    expect(
        clippy::large_types_passed_by_value,
        reason = "MapState is a bundle of Copy signal handles; the 256-byte limit is only passed on 64-bit targets"
    )
)]

pub mod actions;
pub mod bar;
pub mod body;
pub mod canvas;
pub mod cluster;
pub mod draft;
pub mod edit;
pub mod form;
pub mod frame;
pub mod import;
pub mod keys;
pub mod labels;
pub mod list;
pub mod memory;
pub mod moving;
pub mod options;
pub mod peek;
pub mod picture;
pub mod pin;
pub mod placing;
pub mod pointer;
#[cfg(feature = "demo")]
pub mod preview;
pub mod rename;
pub mod settle;
pub mod sharing;
pub mod show;
pub mod stage;
pub mod state;
pub mod words;
pub mod words_edit;

use leptos::prelude::{
    AddAnyAttr, Callback, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GetValue,
    IntoAny, IntoView, Memo, Set, SetValue, StoredValue, Track, Update, With, component, view,
};
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate, use_params_map};
use wa_api::SyncStatus;
use wa_domain::{PageId, Timestamp};

use self::body::body;
use self::import::ImportFlow;
use self::options::options;
use self::rename::guard;
use self::state::{Loaded, MapState};
use self::words::{MISSING_BODY, MISSING_TITLE, NAME_MAP, OPEN_NOTES, OVERLINE, pins_button};
use crate::components::{EmptyState, IconButton, TopBar};
use crate::screens::page::text::shown_title;
use crate::screens::page::{changes, page_id};
use crate::screens::search::kit::{page_href, param};
use crate::state::window::WindowClass;
use crate::state::{AppState, use_app};

/// The address of a map.
pub fn href(id: PageId) -> String {
    format!("/map/{id}")
}

/// The map screen: reads the id from the address and shows that map.
#[component]
pub fn MapScreen() -> impl IntoView {
    let params = use_params_map();
    let id = Memo::new(move |_| {
        let raw = params.with(|p| p.get("id"))?;
        page_id(&raw)
    });
    move || match id.get() {
        Some(id) => view! { <MapBody id=id /> }.into_any(),
        None => view! {
            <TopBar title=MISSING_TITLE overline=OVERLINE.to_owned() back="/wiki".to_owned() />
            <div class="wa-pane__body wa-map">
                <EmptyState icon="location_on" title=MISSING_TITLE body=MISSING_BODY />
            </div>
        }
        .into_any(),
    }
}

/// One map, read again when its pages or a sync round change.
#[component]
fn MapBody(id: PageId) -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let go = Callback::new(move |to: String| {
        navigate(
            &to,
            NavigateOptions {
                replace: true,
                ..NavigateOptions::default()
            },
        );
    });
    let state = MapState::new(id);
    let flow = ImportFlow::new(app, state);
    flow.install();
    guard(state);
    reload(app, state, go);
    open_asked(state);
    show::follow(state);
    #[cfg(feature = "demo")]
    preview::apply(state);
    let title = move || {
        state.loaded.with(|l| match l {
            Loaded::Found(view) if view.title.trim().is_empty() => NAME_MAP.to_owned(),
            Loaded::Found(view) => shown_title(&view.title),
            Loaded::Waiting | Loaded::Missing => OVERLINE.to_owned(),
        })
    };
    let on_title = Callback::new(move |()| {
        if state.is_found() {
            state
                .rename()
                .begin(&rename::current(state).unwrap_or_default());
        }
    });
    view! {
        <TopBar title=title overline=OVERLINE.to_owned() back="/wiki".to_owned() on_title=on_title>
            {move || actions(state, flow, id)}
        </TopBar>
        <div class="wa-pane__body wa-map">
            {body(state, flow)}
        </div>
    }
}

/// The top bar's actions once the map is read: its pins, its notes (wide windows) and the map
/// options menu, which holds the notes on compact windows.
fn actions(state: MapState, flow: ImportFlow, id: PageId) -> Option<impl IntoView> {
    let found = state.loaded.with(|l| matches!(l, Loaded::Found(_)));
    let compact = use_app().window.get() == WindowClass::Compact;
    found.then(|| {
        view! {
            <IconButton icon="format_list_bulleted" label=move || pins_button(state.pins().len()) pressed=state.list on:click=move |_| state.list.update(|open| *open = !*open) />
            {(!compact).then(|| view! { <a class="wa-btn wa-btn--text wa-map__notes" href=page_href(id)>{OPEN_NOTES}</a> })}
            {options(state, flow, compact)}
        }
    })
}

/// The time of the last successful sync round, if any.
fn last_sync(sync: Option<&SyncStatus>) -> Option<Timestamp> {
    let status = sync?;
    status.last_success
}

/// Reads the map now, and again when pages change or a sync round ends.
fn reload(app: AppState, state: MapState, go: Callback<String>) {
    let synced = Memo::new(move |_| app.sync.with(|sync| last_sync(sync.as_ref())));
    Effect::new(move |_| {
        changes::track();
        synced.track();
        state.reload(app, go);
    });
}

/// Opens the card of the pin the address asks for (`?pin=n`), once the map is read.
fn open_asked(state: MapState) {
    let search = use_location().search.get_untracked();
    let asked = param(&search, "pin").and_then(|raw| raw.parse::<usize>().ok());
    let started = StoredValue::new(false);
    Effect::new(move |_| {
        if started.get_value() {
            return;
        }
        let pins = state.loaded.with(|l| match l {
            Loaded::Found(view) => Some(view.pins.clone()),
            Loaded::Waiting | Loaded::Missing => None,
        });
        let Some(pins) = pins else { return };
        started.set_value(true);
        if let Some(pin) = asked.and_then(|n| pins.get(n)) {
            state.peek.set(Some(pin.id));
        }
    });
}
