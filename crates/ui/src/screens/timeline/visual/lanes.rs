//! Choosing the character lanes: on wide windows a "Characters" dialog to hide, show and
//! reorder them; on a phone a picker for the one shown beside "All scenes".

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView,
    OnAttribute, PropAttribute, RwSignal, Set, Update, With, WithValue, view,
};
use web_sys::Event;

use super::board::Board;
use crate::components::{Button, ButtonStyle, Dialog, IconButton};

/// Moves character `n` one place earlier (`up`) or later in `order`.
pub fn shift(order: &mut [usize], n: usize, up: bool) {
    let Some(at) = order.iter().position(|o| *o == n) else {
        return;
    };
    let other = if up { at.checked_sub(1) } else { Some(at + 1) };
    if let Some(other) = other.filter(|o| *o < order.len()) {
        order.swap(at, other);
    }
}

/// Hides character `n`, or shows them again.
pub fn flip(hidden: &mut Vec<usize>, n: usize) {
    if let Some(at) = hidden.iter().position(|h| *h == n) {
        hidden.remove(at);
    } else {
        hidden.push(n);
    }
}

/// The dialog listing every character lane.
pub fn dialog(board: Board, open: RwSignal<bool>) -> impl IntoView {
    let rows = move || {
        board.order.get().into_iter().map(|n| {
            let name = board.model.with_value(|m| m.people.get(n).map_or_default(|p| p.title.clone()));
            let shown = move || !board.hidden.with(|h| h.contains(&n));
            let eye = move || if shown() { "visibility" } else { "visibility_off" };
            let called = name.clone();
            let label = move || if shown() { format!("Hide {called}") } else { format!("Show {called}") };
            view! {
                <li class="wa-vtl-lanes__row" class:wa-vtl-lanes__row--off=move || !shown()>
                    <IconButton icon=eye label=label on:click=move |_| board.hidden.update(|h| flip(h, n)) />
                    <span class="wa-vtl-lanes__name">{name}</span>
                    <button type="button" class="wa-btn wa-btn--text wa-vtl-lanes__move" aria-label="Move up"
                        on:click=move |_| board.order.update(|o| shift(o, n, true))>"↑"</button>
                    <button type="button" class="wa-btn wa-btn--text wa-vtl-lanes__move" aria-label="Move down"
                        on:click=move |_| board.order.update(|o| shift(o, n, false))>"↓"</button>
                </li>
            }
        }).collect_view()
    };
    view! {
        <Dialog open=open headline="Characters" icon="person">
            <p class="wa-vtl-lanes__how">"One lane per character named in a dated scene. Hide lanes or move them."</p>
            <ul class="wa-vtl-lanes">{rows}</ul>
            <div class="wa-dialog__actions">
                <Button variant=ButtonStyle::Text on:click=move |_| board.hidden.set(Vec::new())>"Show all"</Button>
                <Button variant=ButtonStyle::Filled on:click=move |_| open.set(false)>"Done"</Button>
            </div>
        </Dialog>
    }
}

/// The phone's picker: which character's lane shows beside "All scenes".
pub fn picker(board: Board) -> impl IntoView {
    let options = move || {
        board.model.with_value(|m| {
            m.people
                .iter()
                .enumerate()
                .map(|(n, p)| {
                    view! { <option value=n.to_string()>{p.title.clone()}</option> }
                })
                .collect_view()
        })
    };
    let chosen = move || {
        board
            .picked
            .get()
            .map_or_else(String::new, |n| n.to_string())
    };
    let pick = move |e: Event| {
        let value = leptos::prelude::event_target_value(&e);
        board.picked.set(value.parse().ok());
    };
    view! {
        <label class="wa-vtl__picker">
            <span class="wa-vtl__picker-label">"Character"</span>
            <select class="wa-select" aria-label="Character beside all scenes" prop:value=chosen on:change=pick>
                {options}
            </select>
        </label>
    }
}

#[cfg(test)]
mod tests {
    use super::{flip, shift};

    #[test]
    fn lanes_move_and_hide() {
        let mut order = vec![0, 1, 2];
        shift(&mut order, 2, true);
        assert_eq!(order, [0, 2, 1], "up one");
        shift(&mut order, 0, true);
        assert_eq!(order, [0, 2, 1], "the first stays first");
        shift(&mut order, 1, false);
        assert_eq!(order, [0, 2, 1], "the last stays last");
        let mut hidden = Vec::new();
        flip(&mut hidden, 1);
        assert_eq!(hidden, [1]);
        flip(&mut hidden, 1);
        assert!(hidden.is_empty(), "shown again");
    }
}
