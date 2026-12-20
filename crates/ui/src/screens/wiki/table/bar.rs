//! Above the table: one chip per kind (with its page count), then the filter chips with
//! counts, how many rows show, and Clear.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, GlobalAttributes,
    IntoView, OnAttribute, Set, Update, With, component, view,
};
use wa_api::KindGroup;
use wa_domain::Behavior;

use super::Table;
use super::filter::{Filters, chip_label, count, found, offered};
use crate::components::{Chip, ChipStyle};
use crate::screens::wiki::state::{query, use_groups};
use crate::state::use_app;

/// One chip per story-bible or note kind; the chosen one is the table's.
#[component]
pub fn KindChips(
    /// The shared table.
    table: Table,
) -> impl IntoView {
    let app = use_app();
    let groups = use_groups(app);
    let chips = move || {
        groups
            .get()
            .unwrap_or_default()
            .into_iter()
            .filter(|group| matches!(group.behavior, Behavior::Bible | Behavior::Note))
            .map(|group: KindGroup| {
                let kind = group.kind.clone();
                let chosen = table.kind.with(|on| on.as_ref() == Some(&kind));
                let label = format!("{} {}", group.label, group.pages.len());
                view! {
                    <Chip
                        variant=ChipStyle::Filter
                        selected=chosen
                        on:click=move |_| {
                            if !chosen {
                                table.data.set(None);
                                table.kind.set(Some(kind.clone()));
                            }
                        }
                    >
                        {label}
                    </Chip>
                }
            })
            .collect_view()
    };
    view! { <div class="wa-wtable__kinds" role="group" aria-label="Kind">{chips}</div> }
}

/// The filter chips with counts, "12 of 40" and Clear.
#[component]
pub fn FilterBar(
    /// The shared table.
    table: Table,
) -> impl IntoView {
    let chips = move || {
        let needle = query();
        let filters = table.filters.get();
        table.data.with(|data| {
            let data = data.as_ref()?;
            let rows = found(&data.rows, &needle);
            let chips = offered(&data.rows, &data.fields)
                .into_iter()
                .map(|chip| {
                    let on = filters.is_on(&chip);
                    let label = format!(
                        "{} {}",
                        chip_label(&chip, &data.fields),
                        count(&rows, &filters, &chip)
                    );
                    view! {
                        <Chip
                            variant=ChipStyle::Filter
                            selected=on
                            on:click=move |_| table.filters.update(|chosen| chosen.toggle(&chip))
                        >
                            {label}
                        </Chip>
                    }
                })
                .collect_view();
            Some(chips)
        })
    };
    let summary = move || {
        let (lines, searched) = table.lines.get();
        format!("{} of {searched} pages", lines.len())
    };
    let changed = move || table.filters.with(|filters| *filters != Filters::default());
    view! {
        <div class="wa-wtable__filters" role="group" aria-label="Filters">{chips}</div>
        <div class="wa-wtable__summary">
            <span class="wa-wtable__count" aria-live="polite">{summary}</span>
            {move || changed().then(|| view! {
                <button
                    type="button"
                    class="wa-btn wa-btn--text wa-wtable__clear"
                    on:click=move |_| table.filters.set(Filters::default())
                >
                    "Clear"
                </button>
            })}
        </div>
    }
}
