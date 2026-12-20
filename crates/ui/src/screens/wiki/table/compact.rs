//! The table on phones: one line per page, the first two shown columns under its title
//! ("Role: Protagonist · Age: 41"), in the table's sort.

use leptos::prelude::{ClassAttribute, ElementChild, For, Get, IntoView, With, component, view};
use wa_api::Column;
use wa_domain::FieldDef;

use super::model::Line;
use super::{Table, prefs};
use crate::components::EmptyState;
use crate::screens::search::kit::page_href;
use crate::state::use_app;

/// How many columns show under each title.
const UNDER: usize = 2;

/// "Role: Protagonist · Age: 41" from the first columns; blank cells are left out.
pub fn under(line: &Line, shown: &[Column], fields: &[FieldDef]) -> String {
    shown
        .iter()
        .zip(&line.cells)
        .take(UNDER)
        .filter(|(_, words)| !words.is_empty() && words.as_str() != "—")
        .map(|(column, words)| format!("{}: {words}", prefs::label(column, fields)))
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The list.
#[component]
pub fn CompactList(
    /// The shared table.
    table: Table,
) -> impl IntoView {
    let app = use_app();
    let items = move || {
        let fields = table.fields();
        let shown = prefs::shown(&table.view(app), &fields);
        let (lines, _) = table.lines.get();
        lines
            .into_iter()
            .map(|line| {
                let under = under(&line, &shown, &fields);
                (line, under)
            })
            .collect::<Vec<_>>()
    };
    let empty = move || table.lines.with(|(lines, _)| lines.is_empty());
    view! {
        <ul class="wa-wtable__list">
            <For each=items key=Clone::clone let((line, under))>
                <li>
                    <a class=if line.trashed { "wa-wtable__item wa-wtable__row--trashed" } else { "wa-wtable__item" } href=page_href(line.id)>
                        <span class="wa-wtable__item-title">{line.title}</span>
                        <span class="wa-wtable__item-under">{under}</span>
                    </a>
                </li>
            </For>
        </ul>
        {move || empty().then(|| view! {
            <EmptyState icon="search" title="No pages here" body="Nothing matches the search and chips. Clear them to see every page." />
        })}
    }
}
