//! The picture menu of a map that has one: change it, or remove it after a question.

use leptos::prelude::{
    AddAnyAttr, ClassAttribute, ElementChild, IntoView, RwSignal, Set, With, component, view,
};

use super::import::flow::remove;
use super::import::{ImportFlow, current_picture, words};
use super::state::MapState;
use crate::components::{Button, ButtonStyle, Dialog, Menu, MenuItem};

/// The picture menu, shown in the top bar only while the map has a picture.
pub fn menu_if_picture(state: MapState, flow: ImportFlow) -> impl IntoView {
    move || {
        let has = state.loaded.with(
            |loaded| matches!(loaded, super::state::Loaded::Found(view) if view.picture.is_some()),
        );
        has.then(|| view! { <PictureMenu state=state flow=flow /> })
    }
}

/// "Change picture" and "Remove picture", and the removal question.
#[component]
fn PictureMenu(
    /// The map's state.
    state: MapState,
    /// The picture flow of the map.
    flow: ImportFlow,
) -> impl IntoView {
    let removing = RwSignal::new(false);
    view! {
        <Menu label=words::MENU icon="image">
            <MenuItem label=words::CHANGE icon="image" on:click=move |_| flow.ask(current_picture(state)) />
            <MenuItem label=words::REMOVE icon="delete" danger=true on:click=move |_| removing.set(true) />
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
