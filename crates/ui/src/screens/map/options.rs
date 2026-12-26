//! The map options menu: Open notes (on compact windows), Rename map, and the picture's Change
//! and Remove (after a question). One menu in the top bar, whatever the window.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, With, component, view,
};

use super::import::flow::remove;
use super::import::{ImportFlow, current_picture, words};
use super::rename;
use super::state::{Loaded, MapState};
use super::words::{MAP_OPTIONS, OPEN_NOTES, RENAME_MAP};
use crate::components::{Button, ButtonStyle, Dialog, Menu, MenuItem};
use crate::screens::search::kit::page_href;

/// The map options menu. `compact` puts Open notes in it; wide windows show it in the bar.
pub fn options(state: MapState, flow: ImportFlow, compact: bool) -> impl IntoView {
    move || {
        let has = state
            .loaded
            .with(|loaded| matches!(loaded, Loaded::Found(view) if view.picture.is_some()));
        view! { <Options state=state flow=flow compact=compact has=has /> }
    }
}

/// The menu and the removal question, for a map that is read.
#[component]
fn Options(
    /// The map's state.
    state: MapState,
    /// The picture flow of the map.
    flow: ImportFlow,
    /// Whether the window is compact (Open notes lives here).
    compact: bool,
    /// Whether the map has a picture.
    has: bool,
) -> impl IntoView {
    let removing = RwSignal::new(false);
    let id = state.id;
    view! {
        <Menu label=MAP_OPTIONS>
            {compact.then(|| view! { <MenuItem label=OPEN_NOTES icon="article" href=page_href(id) /> })}
            <MenuItem label=RENAME_MAP icon="edit" on:click=move |_| {
                let title = rename::current(state).unwrap_or_default();
                state.rename().begin(&title);
            } />
            {has.then(|| view! {
                <MenuItem label=words::CHANGE icon="image" on:click=move |_| flow.ask(current_picture(state)) />
                <MenuItem label=words::REMOVE icon="delete" danger=true on:click=move |_| removing.set(true) />
            })}
        </Menu>
        <Dialog open=removing headline=words::REMOVE_QUESTION icon="delete">
            <p class="wa-dialog__body">{words::REMOVE_BODY}</p>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| removing.set(false)>{words::CANCEL}</Button>
                <Button on:click=move |_| {
                    removing.set(false);
                    remove(flow);
                }>{words::REMOVE}</Button>
            </div>
        </Dialog>
    }
}
