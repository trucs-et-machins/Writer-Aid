//! The picture with its pins over it, on a stage that fills its box, and the zoom buttons.
//!
//! The stage fits the picture until the writer moves it; each pin is a real button, placed where
//! its point is. While placing or moving, taps and drags go to the edit state, not to the cards.

use leptos::ev::{KeyboardEvent, MouseEvent, PointerEvent};
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetUntracked, GetValue, GlobalAttributes, IntoView, Memo, NodeRefAttribute, OnAttribute, Set,
    StyleAttribute, UpdateValue, With, WithUntracked, WithValue, component, view,
};
use wa_api::PinView;
use wa_domain::PinId;

use super::cluster::sharing;
use super::draft::{Cross, Draft};
use super::edit::{self, Editing, Mode, middle_of, on_stage};
use super::frame::{centre, focus_on_start, pair};
use super::keys::on_key;
use super::labels::sides;
use super::memory;
use super::moving;
use super::pin::{PinButton, Spot, mark, spots as place};
use super::pointer;
use super::settle::partner;
use super::stage::{Stage, keep_fitted};
use super::state::MapState;
use super::words::{FIT, PICTURE_ALT, STAGE, ZOOM_IN, ZOOM_OUT};
use crate::components::IconButton;
use crate::state::{AppState, use_app};
use crate::view::camera::Point;
use crate::view::listen::take_zoom;

/// The picture with its pins, on a stage that fills its box.
#[component]
pub fn MapCanvas(
    /// The picture's `data:` URL.
    url: String,
    /// The picture's size in pixels.
    extent: Point,
    /// The map's state: its pins, the open card and the editing state.
    state: MapState,
) -> impl IntoView {
    let app = use_app();
    let edit = state.edit;
    let at = Stage::new(extent, memory::camera(state.shown()));
    keep_fitted(at);
    remember(at, state);
    take_zoom(at.base);
    focus_on_start(at, state);
    centre(at, state);
    pair(at, state);
    let pins = Memo::new(move |_| state.pins());
    let spots = spot_memo(at, state, pins, extent);
    let sides = Memo::new(move |_| {
        let first = state
            .peek
            .get()
            .and_then(|id| spots.with(|all| all.iter().position(|s| s.id == id)));
        spots.with(|all| sides(all, at.size.get(), first))
    });
    let on_open = Callback::new(move |n: usize| open(at, state, spots, n));
    share(state, spots);
    let (draft, cross) = overlays(at, edit, extent);
    view! {
        <div class="wa-map__frame">
            <div
                class="wa-map__stage"
                class:wa-map__stage--placing=move || edit.mode.with(|mode| *mode == Mode::Placing)
                node_ref=at.node
                tabindex="0"
                aria-label=STAGE
                on:pointerdown=move |e: PointerEvent| press(&e, at, edit)
                on:pointermove=move |e: PointerEvent| drag(&e, at, edit)
                on:pointerup=move |e: PointerEvent| release(&e, at, edit)
                on:pointercancel=move |e: PointerEvent| release(&e, at, edit)
                on:click=move |e: MouseEvent| edit::tap(&e, at, edit)
                on:contextmenu=move |e: MouseEvent| e.prevent_default()
                on:keydown=move |e: KeyboardEvent| key(&e, at, state, spots, app)
            >
                <img class="wa-map__picture" src=url alt=PICTURE_ALT draggable="false" style=move || picture_style(at, extent) />
                {move || (0..pins.with(Vec::len))
                    .map(|n| view! { <PinButton n=n spots=spots sides=sides on_open=on_open /> })
                    .collect_view()}
                <Draft spot=draft />
                <Cross spot=cross />
            </div>
            {zoom_bar(at)}
        </div>
    }
}

/// Where each pin is on the stage, with its look (partner and moving pins are marked).
fn spot_memo(
    at: Stage,
    state: MapState,
    pins: Memo<Vec<PinView>>,
    extent: Point,
) -> Memo<Vec<Spot>> {
    Memo::new(move |_| {
        let (camera, size) = (at.camera.get(), at.size.get());
        let open = state.peek.get();
        let mut found = pins.with(|all| place(all, camera, size, extent));
        let with = open.and_then(|id| pins.with(|all| partner(all, id)));
        mark(&mut found, open, with, state.edit.moving_id());
        found
    })
}

/// Keeps the open pin's shared spot up to date: the pins whose tips sit together on screen.
fn share(state: MapState, spots: Memo<Vec<Spot>>) {
    Effect::new(move |_| {
        let open = state.peek.get();
        let ids = spots.with(|all| {
            let pins: Vec<(PinId, Point)> = all.iter().map(|s| (s.id, s.at)).collect();
            open.map_or_else(Vec::new, |id| sharing(&pins, id))
        });
        if state.edit.together.with_untracked(|now| *now != ids) {
            state.edit.together.set(ids);
        }
    });
}

/// Where the provisional pin and the cross are on the stage (each shown only when needed).
fn overlays(at: Stage, edit: Editing, extent: Point) -> (Memo<Option<Point>>, Memo<Option<Point>>) {
    let cross = Memo::new(move |_| {
        (edit.mode.with(|mode| *mode == Mode::Placing)).then(|| {
            let (camera, size) = (at.camera.get(), at.size.get());
            let point = edit
                .at
                .get()
                .unwrap_or_else(|| middle_of(camera, size, extent));
            on_stage(point, camera, size, extent)
        })
    });
    let draft = Memo::new(move |_| {
        edit.draft_point()
            .map(|p| on_stage(p, at.camera.get(), at.size.get(), extent))
    });
    (draft, cross)
}

/// The zoom buttons and the fit, on a surface over the picture.
fn zoom_bar(at: Stage) -> impl IntoView {
    view! {
        <div class="wa-map__zoom">
            <IconButton icon="add" label=ZOOM_IN on:click=move |_| at.zoom(1.4, None) />
            <IconButton icon="horizontal_rule" label=ZOOM_OUT on:click=move |_| at.zoom(1.0 / 1.4, None) />
            <button type="button" class="wa-btn wa-btn--text wa-map__fit" on:click=move |_| at.fit(true)>{FIT}</button>
        </div>
    }
}

/// A press on the stage: a press on the pin being moved grabs it, any other press pans.
fn press(event: &PointerEvent, at: Stage, edit: Editing) {
    let grab = moving_now(edit) && moving::on_draft(event);
    edit.pending.update_value(|scratch| scratch.grab = grab);
    pointer::down(event, at);
}

/// A moved pointer: it drags the pin being moved, or pans the picture.
fn drag(event: &PointerEvent, at: Stage, edit: Editing) {
    if edit.pending.with_value(|scratch| scratch.grab) {
        moving::drag(event, at, edit);
    } else {
        pointer::moved(event, at);
    }
}

/// A pointer lets go, or is cancelled.
fn release(event: &PointerEvent, at: Stage, edit: Editing) {
    edit.pending.update_value(|scratch| scratch.grab = false);
    pointer::up(event, at);
}

/// Keys on the stage: while placing or moving, the edit keys; otherwise the map's keys.
fn key(event: &KeyboardEvent, at: Stage, state: MapState, spots: Memo<Vec<Spot>>, app: AppState) {
    if !edit::key(event, at, state, app) {
        spots.with_untracked(|all| on_key(event, at, state, all));
    }
}

/// Whether the map is moving a pin now (untracked, for handlers).
fn moving_now(edit: Editing) -> bool {
    matches!(edit.mode.get_untracked(), Mode::Moving(..))
}

/// Opens the card of pin `n`, unless the press that ended on it was a drag or the map is
/// placing or moving a pin.
fn open(at: Stage, state: MapState, spots: Memo<Vec<Spot>>, n: usize) {
    if pointer::dragged(at) || state.edit.mode.with_untracked(|mode| *mode != Mode::Still) {
        return;
    }
    if let Some(id) = spots.with_untracked(|all| all.get(n).map(|s| s.id)) {
        state.peek.set(Some(id));
    }
}

/// The picture's box on the stage, in pixels, following the view.
fn picture_style(at: Stage, extent: Point) -> String {
    let (camera, size) = (at.camera.get(), at.size.get());
    let (x, y) = camera.to_screen(0.0, 0.0, size);
    let (w, h) = (extent.0 / camera.scale, extent.1 / camera.scale);
    format!("left:{x}px;top:{y}px;width:{w}px;height:{h}px")
}

/// Remembers the view for the session once the writer has moved it.
fn remember(at: Stage, state: MapState) {
    let shown = state.shown();
    Effect::new(move |_| {
        let camera = at.camera.get();
        if !at.fitted.get_value() {
            memory::keep(shown, camera);
        }
    });
}
