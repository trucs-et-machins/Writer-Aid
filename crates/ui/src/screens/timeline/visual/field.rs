//! The drawn timeline: the axis, the lane names and the field.
//!
//! Blocks, lines and markers on a field which drags, pinches and zooms by itself (never the whole app), with the card of
//! what is pointed at and the zoom buttons.

use leptos::ev::MouseEvent;
use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, ElementChild, For, Get, GlobalAttributes, IntoView,
    Memo, NodeRefAttribute, OnAttribute, component, view,
};
use web_sys::{KeyboardEvent, PointerEvent};

use super::board::{Board, items_now};
use super::card::card;
use super::draw::{axis, bands, item, names, today};
use super::lanes::picker;
use super::listen::{fit, follow_size, on_key, take_wheel};
use super::pointer;
use crate::components::IconButton;

/// The axis, the lanes and the field, filling their box.
#[component]
pub fn Field(
    /// The screen's shared state.
    board: Board,
    /// Whether the view came back from earlier in the session.
    kept: bool,
) -> impl IntoView {
    take_wheel(board.stage);
    follow_size(board, kept);
    let at = board.stage;
    let items = Memo::new(move |_| items_now(board));
    view! {
        <div class="wa-vtl" class:wa-vtl--down=move || at.vertical.get()>
            <div class="wa-vtl__corner" aria-hidden="true"></div>
            {axis(board)}
            {names(board)}
            <div
                class="wa-vtl__field"
                node_ref=at.node
                tabindex="0"
                aria-label="Story time. Arrow keys move, + and − zoom, 0 shows every scene."
                on:pointerdown=move |e: PointerEvent| pointer::down(&e, board)
                on:pointermove=move |e: PointerEvent| pointer::moved(&e, board)
                on:pointerup=move |e: PointerEvent| pointer::up(&e, board)
                on:pointercancel=move |e: PointerEvent| pointer::cancel(&e, board)
                on:pointerleave=move |e: PointerEvent| pointer::left(&e, board)
                on:contextmenu=move |e: MouseEvent| e.prevent_default()
                on:keydown=move |e: KeyboardEvent| on_key(&e, board)
            >
                {bands(board)}
                <For each=move || items.get() key=|i| *i children=move |i| item(board, i) />
                {today(board)}
                {card(board)}
            </div>
            <div class="wa-vtl__foot" on:pointerdown=|e: PointerEvent| e.stop_propagation()>
                {move || at.vertical.get().then(|| picker(board))}
                <div class="wa-graph__zoom wa-vtl__zoom">
                    <IconButton icon="add" label="Zoom in" on:click=move |_| at.zoom(1.4, None) />
                    <IconButton icon="horizontal_rule" label="Zoom out" on:click=move |_| at.zoom(1.0 / 1.4, None) />
                    <button type="button" class="wa-btn wa-btn--text wa-graph__fit" on:click=move |_| fit(board)>"Fit"</button>
                </div>
            </div>
        </div>
    }
}
