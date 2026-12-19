//! A small key in the corner of the stage: what the shapes and lines mean, and how to use
//! the graph. Folded until asked for.

use leptos::prelude::{ClassAttribute, ElementChild, IntoView, OnAttribute, component, view};
use web_sys::PointerEvent;

/// The key.
#[component]
pub fn Legend() -> impl IntoView {
    view! {
        <details class="wa-graph-legend" on:pointerdown=|e: PointerEvent| e.stop_propagation()>
            <summary class="wa-graph-legend__toggle">"Key"</summary>
            <ul class="wa-graph-legend__list">
                <li><svg class="wa-graph-legend__mark" viewBox="-8 -8 16 16" aria-hidden="true"><circle r="6" /></svg>"Story bible"</li>
                <li><svg class="wa-graph-legend__mark" viewBox="-8 -8 16 16" aria-hidden="true"><rect x="-5.5" y="-5.5" width="11" height="11" rx="2" /></svg>"Manuscript"</li>
                <li><svg class="wa-graph-legend__mark" viewBox="-8 -8 16 16" aria-hidden="true"><rect x="-4.6" y="-4.6" width="9.2" height="9.2" transform="rotate(45)" /></svg>"Notes and others"</li>
                <li><svg class="wa-graph-legend__line" viewBox="0 0 24 8" aria-hidden="true"><line x1="0" y1="4" x2="24" y2="4" /></svg>"Link"</li>
                <li><svg class="wa-graph-legend__line wa-graph-legend__line--relation" viewBox="0 0 24 8" aria-hidden="true"><line x1="0" y1="4" x2="24" y2="4" /></svg>"Relationship"</li>
            </ul>
            <p class="wa-graph-legend__how">"Drag from one dot to another to relate them. Arrow keys move between pages."</p>
        </details>
    }
}
