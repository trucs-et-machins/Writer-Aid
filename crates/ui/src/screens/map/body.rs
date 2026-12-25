//! The map screen's body under its bar: the phase (not read, not here, or the map), the picture
//! with its pins, and the edit bar and pin list. A reload updates the parts in place.

use leptos::prelude::{ClassAttribute, ElementChild, Get, IntoAny, IntoView, Memo, With, view};

use super::bar::EditBar;
use super::canvas::MapCanvas;
use super::import::{ImportDialog, ImportFlow};
use super::list::PinList;
use super::peek::Peek;
use super::picture::{PictureEmpty, PictureNote, bar_shown, listed_without_picture};
use super::rename::RenameDialog;
use super::state::{Loaded, MapState, Picture};
use super::words::{LOADING, MISSING_BODY, MISSING_TITLE};
use crate::components::EmptyState;

/// What the map screen shows: not yet read, not here, or the map. Only a change of this rebuilds
/// the screen; a reload with the map still there updates its parts in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The first answer has not come.
    Waiting,
    /// No live map has this id.
    Missing,
    /// The map is read.
    Found,
}

/// The body under the bar, by phase.
pub fn body(state: MapState, flow: ImportFlow) -> impl IntoView {
    let phase = Memo::new(move |_| {
        state.loaded.with(|l| match l {
            Loaded::Waiting => Phase::Waiting,
            Loaded::Missing => Phase::Missing,
            Loaded::Found(_) => Phase::Found,
        })
    });
    move || match phase.get() {
        Phase::Waiting => view! { <p class="wa-map__note">{LOADING}</p> }.into_any(),
        Phase::Missing => view! {
            <EmptyState icon="location_on" title=MISSING_TITLE body=MISSING_BODY />
        }
        .into_any(),
        Phase::Found => found(state, flow).into_any(),
    }
}

/// The read map: the picture with its pins, the card, the edit bar and the pin list.
fn found(state: MapState, flow: ImportFlow) -> impl IntoView {
    let bar = Memo::new(move |_| bar_shown(state.has_picture(), state.pins().len()));
    let listed =
        Memo::new(move |_| listed_without_picture(state.has_picture(), state.pins().len()));
    view! {
        <div class="wa-map__main">
            {move || picture_area(state, flow)}
            <Peek state=state />
            <ImportDialog flow=flow />
            <RenameDialog state=state />
        </div>
        {move || bar.get().then(|| view! { <EditBar state=state /> })}
        {move || (state.list.get() || listed.get()).then(|| view! { <PinList state=state /> })}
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
