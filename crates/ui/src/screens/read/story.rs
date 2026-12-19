//! The setup a payoff pays off, picked in the mark dialog from the ledger (ADR 0025).

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoView,
    OnAttribute, PropAttribute, RwSignal, Set, Show, Signal, component, event_target_value, view,
};
use leptos::task::spawn_local;
use wa_api::{Ledger, LedgerEnd, ListLedger};
use wa_domain::MarkId;

use crate::state::use_app;

/// Where an end sits, short: "Ch. 2" or the page's title.
pub fn place(end: &LedgerEnd) -> String {
    end.chapter
        .map_or_else(|| end.page_title.clone(), |number| format!("Ch. {number}"))
}

/// The setups to offer, open ones first: id and the words shown.
pub fn choices(ledger: &Ledger) -> Vec<(MarkId, String)> {
    let open = ledger.open.iter().map(|row| (row, "open"));
    let paid = ledger.paid.iter().map(|row| (row, "paid off"));
    open.chain(paid)
        .map(|(row, state)| {
            let end = &row.setup;
            (end.mark, format!("{} · {} · {state}", end.note, place(end)))
        })
        .collect()
}

/// A menu of the vault's setups, loaded each time it shows.
#[component]
pub fn SetupPick(
    /// The setup chosen.
    choice: RwSignal<Option<MarkId>>,
    /// Whether it shows: the kind is Payoff.
    shown: Signal<bool>,
) -> impl IntoView {
    let app = use_app();
    let setups = RwSignal::new(None::<Vec<(MarkId, String)>>);
    Effect::new(move |_| {
        if shown.get() {
            spawn_local(async move {
                match app.call(&ListLedger).await {
                    Ok(ledger) => setups.set(Some(choices(&ledger))),
                    Err(error) => app.toasts.error(&error),
                }
            });
        }
    });
    let options = move || {
        let chosen = choice.get_untracked();
        setups
            .get()
            .unwrap_or_default()
            .into_iter()
            .map(|(id, words)| {
                view! { <option value=id.to_string() prop:selected=chosen == Some(id)>{words}</option> }
            })
            .collect_view()
    };
    let pick = move |event| choice.set(event_target_value(&event).parse().ok());
    let none = move || setups.get().is_some_and(|all| all.is_empty());
    view! {
        <Show when=move || shown.get()>
            <label class="wa-markdialog__setup">
                <span class="wa-markdialog__label">"Pays off"</span>
                <select class="wa-select" aria-label="Pays off" on:change=pick>
                    <option value="" prop:selected=move || choice.get().is_none()>"Pick a setup…"</option>
                    {options}
                </select>
            </label>
            <Show when=none>
                <p class="wa-markdialog__hint">"No setups yet. Mark the promise first, as a Setup."</p>
            </Show>
        </Show>
    }
}
