//! The read-only map at `/map/:id`: a picture with its pins on it.
//!
//! Reached from the wiki; its notes open at `/page/:id`. Pins open a card; the list of pins is
//! there without a picture, and beside it on demand. `?pin=n` opens the card of the nth pin.

pub mod actions;
pub mod bar;
pub mod canvas;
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
pub mod peek;
pub mod picture;
pub mod picture_menu;
pub mod pin;
pub mod placing;
pub mod pointer;
#[cfg(feature = "demo")]
pub mod preview;
pub mod settle;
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

use self::bar::EditBar;
use self::canvas::MapCanvas;
use self::import::{ImportDialog, ImportFlow};
use self::list::PinList;
use self::peek::Peek;
use self::picture::{PictureEmpty, PictureNote};
use self::picture_menu::menu_if_picture;
use self::state::{Loaded, MapState, Picture};
use self::words::{LOADING, MISSING_BODY, MISSING_TITLE, OPEN_NOTES, OVERLINE, PINS};
use crate::components::{EmptyState, IconButton, TopBar};
use crate::screens::page::text::shown_title;
use crate::screens::page::{changes, page_id};
use crate::screens::search::kit::{page_href, param};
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
    reload(app, state, go);
    open_asked(state);
    show::follow(state);
    #[cfg(feature = "demo")]
    preview::apply(state);
    let title = move || {
        state.loaded.with(|l| match l {
            Loaded::Found(view) => shown_title(&view.title),
            Loaded::Waiting | Loaded::Missing => OVERLINE.to_owned(),
        })
    };
    view! {
        <TopBar title=title overline=OVERLINE.to_owned() back="/wiki".to_owned()>
            {move || actions(state, flow, id)}
        </TopBar>
        <div class="wa-pane__body wa-map">
            {move || body(state, flow)}
        </div>
    }
}

/// The top bar's actions once the map is read: its pins, and its notes.
fn actions(state: MapState, flow: ImportFlow, id: PageId) -> Option<impl IntoView> {
    let found = state.loaded.with(|l| matches!(l, Loaded::Found(_)));
    found.then(|| {
        view! {
            <IconButton icon="format_list_bulleted" label=PINS pressed=state.list on:click=move |_| state.list.update(|open| *open = !*open) />
            <a class="wa-btn wa-btn--text wa-map__notes" href=page_href(id)>{OPEN_NOTES}</a>
            {menu_if_picture(state, flow)}
        }
    })
}

/// The body under the bar: the map as read, or a calm note.
fn body(state: MapState, flow: ImportFlow) -> impl IntoView {
    match state.loaded.get() {
        Loaded::Waiting => view! { <p class="wa-map__note">{LOADING}</p> }.into_any(),
        Loaded::Missing => view! {
            <EmptyState icon="location_on" title=MISSING_TITLE body=MISSING_BODY />
        }
        .into_any(),
        Loaded::Found(_) => view! {
            <div class="wa-map__main">
                {move || picture_area(state, flow)}
                <Peek state=state />
                <ImportDialog flow=flow />
            </div>
            <EditBar state=state />
            {move || (state.list.get() || !state.has_picture()).then(|| view! { <PinList state=state /> })}
        }
        .into_any(),
    }
}

/// The picture with its pins, or the note that stands in its place.
fn picture_area(state: MapState, flow: ImportFlow) -> impl IntoView {
    let empty = state
        .picture
        .with(|picture| matches!(picture, Picture::Absent));
    let shown = state.picture.with(|picture| match picture {
        Picture::Shown(bitmap) => Some((
            bitmap.url.clone(),
            (dimension(bitmap.width), dimension(bitmap.height)),
        )),
        Picture::Absent | Picture::Reading | Picture::Missing(_) | Picture::Failed => None,
    });
    match shown {
        Some((url, extent)) => view! { <MapCanvas url=url extent=extent state=state /> }.into_any(),
        None if empty => view! { <PictureEmpty state=state flow=flow /> }.into_any(),
        None => view! { <PictureNote state=state flow=flow /> }.into_any(),
    }
}

/// A picture's size in pixels; 1000 while the size is not known.
fn dimension(pixels: u32) -> f64 {
    if pixels == 0 {
        1000.0
    } else {
        f64::from(pixels)
    }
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
