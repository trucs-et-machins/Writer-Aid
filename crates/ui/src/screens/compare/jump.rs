//! Going from change to change.

use leptos::prelude::{RwSignal, Set, document, request_animation_frame};
use wasm_bindgen::JsCast as _;
use web_sys::HtmlElement;

use super::passage::anchor;
use super::plan::{Place, jump};
use crate::platform::focus;

/// Goes to the next or the previous of the changes `stops`, seen from where the reader is.
pub fn step(stops: &[usize], at: RwSignal<Option<usize>>, now: Option<usize>, forward: bool) {
    let places: Vec<Place> = stops.iter().map(|index| place(*index)).collect();
    if let Some(next) = jump(now, &places, forward) {
        at.set(Some(next));
        if let Some(index) = stops.get(next) {
            go(*index);
        }
    }
}

/// Shows passage `index`, once what is being drawn is on screen.
pub fn go(index: usize) {
    request_animation_frame(move || {
        if let Some(element) = element(index) {
            focus::go_to(&element);
        }
    });
}

fn element(index: usize) -> Option<HtmlElement> {
    let found = document().get_element_by_id(&anchor(index))?;
    found.dyn_into::<HtmlElement>().ok()
}

/// Where passage `index` is; one not drawn yet is further down.
fn place(index: usize) -> Place {
    let around = |element: &HtmlElement| {
        let pane = element.closest(".wa-pane__body").ok().flatten()?;
        let bar = pane.query_selector(".wa-compare__bar").ok().flatten();
        let pane = pane.get_bounding_client_rect();
        let top = bar.map_or_else(|| pane.top(), |bar| bar.get_bounding_client_rect().bottom());
        Some((top, pane.bottom()))
    };
    let Some(shown) = element(index) else {
        return Place::Below;
    };
    let Some((top, bottom)) = around(&shown) else {
        return Place::Below;
    };
    let rect = shown.get_bounding_client_rect();
    if rect.bottom() <= top {
        Place::Above
    } else if rect.top() >= bottom {
        Place::Below
    } else {
        Place::Seen
    }
}
