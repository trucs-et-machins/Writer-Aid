//! The picture on its stage, with its pins over it and the zoom buttons. The stage fits the
//! picture until the writer moves it; each pin is a real button, placed where its point is.

use leptos::ev::{KeyboardEvent, MouseEvent, PointerEvent};
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, Callback, ClassAttribute, CollectView, Effect, ElementChild, Get,
    GetValue, GlobalAttributes, IntoView, Memo, NodeRefAttribute, OnAttribute, Set, StyleAttribute,
    With, WithUntracked, component, view,
};
use wa_api::PinView;

use super::keys::on_key;
use super::labels::sides;
use super::memory;
use super::pin::{PinButton, Spot, spots as place};
use super::pointer;
use super::stage::{Stage, keep_fitted};
use super::state::MapState;
use super::words::{FIT, PICTURE_ALT, STAGE, ZOOM_IN, ZOOM_OUT};
use crate::components::IconButton;
use crate::view::camera::Point;
use crate::view::listen::take_zoom;

/// The picture with its pins, on a stage that fills its box.
#[component]
pub fn MapCanvas(
    /// The picture's `data:` URL.
    url: String,
    /// The picture's size in pixels.
    extent: Point,
    /// The map's state: its pins and the open card.
    state: MapState,
) -> impl IntoView {
    let at = Stage::new(extent, memory::camera(state.shown()));
    keep_fitted(at);
    remember(at, state);
    take_zoom(at.base);
    let pins = Memo::new(move |_| state.pins());
    let spots = Memo::new(move |_| {
        let (camera, size) = (at.camera.get(), at.size.get());
        pins.with(|all: &Vec<PinView>| place(all, camera, size, extent))
    });
    let sides = Memo::new(move |_| {
        let first = state
            .peek
            .get()
            .and_then(|id| spots.with(|all| all.iter().position(|s| s.id == id)));
        spots.with(|all| sides(all, at.size.get(), first))
    });
    let on_open = Callback::new(move |n: usize| open(at, state, spots, n));
    view! {
        <div class="wa-map__frame">
            <div
                class="wa-map__stage"
                node_ref=at.node
                tabindex="0"
                aria-label=STAGE
                on:pointerdown=move |e: PointerEvent| pointer::down(&e, at)
                on:pointermove=move |e: PointerEvent| pointer::moved(&e, at)
                on:pointerup=move |e: PointerEvent| pointer::up(&e, at)
                on:pointercancel=move |e: PointerEvent| pointer::cancel(&e, at)
                on:contextmenu=move |e: MouseEvent| e.prevent_default()
                on:keydown=move |e: KeyboardEvent| spots.with_untracked(|all| on_key(&e, at, state, all))
            >
                <img class="wa-map__picture" src=url alt=PICTURE_ALT draggable="false" style=move || picture_style(at, extent) />
                {move || (0..pins.with(Vec::len))
                    .map(|n| view! { <PinButton n=n spots=spots sides=sides on_open=on_open /> })
                    .collect_view()}
            </div>
            <div class="wa-map__zoom">
                <IconButton icon="add" label=ZOOM_IN on:click=move |_| at.zoom(1.4, None) />
                <IconButton icon="horizontal_rule" label=ZOOM_OUT on:click=move |_| at.zoom(1.0 / 1.4, None) />
                <button type="button" class="wa-btn wa-btn--text wa-map__fit" on:click=move |_| at.fit(true)>{FIT}</button>
            </div>
        </div>
    }
}

/// Opens the card of pin `n`, unless the press that ended on it was a drag.
fn open(at: Stage, state: MapState, spots: Memo<Vec<Spot>>, n: usize) {
    if pointer::dragged(at) {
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
