//! Scenes without a date, in a tray beside the axis (folded above it on a phone), so they
//! stay in sight.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, IntoView, WithValue, view,
};

use super::board::Board;
use crate::screens::graph::stage::phone;
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::page_href;

/// The tray, when some scenes have no date.
pub fn tray(board: Board) -> Option<impl IntoView> {
    let pages = board.model.with_value(|m| m.undated.clone());
    (!pages.is_empty()).then(|| {
        let heading = format!("Not dated yet · {}", pages.len());
        let rows = pages.into_iter().map(|page| {
            view! { <li><a class="wa-vtl-tray__link" href=page_href(page.id)>{shown_title(&page.title)}</a></li> }
        });
        view! {
            <aside class="wa-vtl-tray" aria-label="Scenes without a date">
                <details open=!phone()>
                    <summary class="wa-vtl-tray__heading">{heading}</summary>
                    <ul class="wa-vtl-tray__list">{rows.collect_view()}</ul>
                    <p class="wa-vtl-tray__note">"Give a scene a story date in its details to place it on the axis."</p>
                </details>
            </aside>
        }
    })
}
