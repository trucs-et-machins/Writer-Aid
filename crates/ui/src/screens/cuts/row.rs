//! One cut in the list: how long and how old it is, where it was, how it starts.

use leptos::prelude::{ClassAttribute, ElementChild, IntoView, component, view};
use wa_api::CutEntry;
use wa_domain::PageId;

use super::cut_href;
use super::text::{leaving, meta, title};
use crate::clock;
use crate::screens::page::text::shown_title;

/// A cut. The whole row opens it.
#[component]
pub fn Row(
    /// The cut.
    cut: CutEntry,
    /// The page the list is limited to, for the way back.
    from: Option<PageId>,
) -> impl IntoView {
    let href = cut_href(cut.id, from);
    let under = cut.under.as_deref().map(shown_title);
    let last = leaving(cut.days_left);
    view! {
        <li class="wa-trash__item">
            <a class="wa-trash__text" href=href>
                <span class="wa-trash__meta">{meta(&cut, clock::now())}</span>
                <span class="wa-trash__title">{title(&cut)}</span>
                {under.map(|line| view! { <span class="wa-trash__place">{line}</span> })}
                <span class="wa-trash__excerpt">{cut.excerpt}</span>
                {last.map(|line| view! { <span class="wa-cuts__leaving">{line}</span> })}
            </a>
        </li>
    }
}
