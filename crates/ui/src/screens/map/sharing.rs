//! The card's line for pins that share a spot: "2 pins here", and the buttons that go to the
//! previous or next of them.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, ElementChild, GetUntracked, IntoAny, IntoView, OnAttribute,
    Set, With, component, view,
};

use super::cluster::step;
use super::state::MapState;
use super::words::{NEXT_PIN, PREVIOUS_PIN, pin_count};

/// The line and the step buttons, shown only when the open pin shares its spot with another.
#[component]
pub fn Sharing(
    /// The map's state: the open pin and the pins sharing its spot.
    state: MapState,
) -> impl IntoView {
    let together = state.edit.together;
    move || {
        let count = together.with(Vec::len);
        (count > 1).then(|| {
            view! {
                <div class="wa-map__sharing">
                    <p class="wa-map__peek-copy">{format!("{} here", pin_count(count))}</p>
                    <div class="wa-map__peek-actions">
                        <button type="button" class="wa-btn wa-btn--tonal" aria-label=PREVIOUS_PIN
                            on:click=move |_| go(state, false)>"Previous"</button>
                        <button type="button" class="wa-btn wa-btn--tonal" aria-label=NEXT_PIN
                            on:click=move |_| go(state, true)>"Next"</button>
                    </div>
                </div>
            }
            .into_any()
        })
    }
}

/// Opens the previous or next pin of the group the open pin shares its spot with.
fn go(state: MapState, forward: bool) {
    let group = state.edit.together.get_untracked();
    let Some(open) = state.peek.get_untracked() else {
        return;
    };
    if let Some(next) = step(&group, open, forward) {
        state.peek.set(Some(next));
    }
}
