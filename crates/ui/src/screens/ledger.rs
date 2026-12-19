//! The setup/payoff ledger (`/ledger`): the story's promises and where they are kept.
//!
//! Open setups first, then those paid off with where both ends are ("Ch. 2 → Ch. 5"),
//! then payoffs whose setup is gone. Each end opens the editor at its passage (ADR 0025).

pub mod text;

use leptos::either::EitherOf3;
use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, RwSignal, Set,
    component, view,
};
use leptos::task::spawn_local;
use wa_api::{Ledger, LedgerEnd, LedgerSetup, ListLedger};
use wa_domain::MarkKind;

use self::text::{counts, end_href, where_it_is};
use super::PaneBody;
use super::read::kinds::{kind_class, kind_name};
use crate::components::{EmptyState, IconButton, TopBar};
use crate::state::use_app;

/// The ledger screen.
#[component]
pub fn LedgerScreen() -> impl IntoView {
    let app = use_app();
    let ledger = RwSignal::new(None::<Ledger>);
    spawn_local(async move {
        match app.call(&ListLedger).await {
            Ok(found) => ledger.set(Some(found)),
            Err(error) => app.toasts.error(&error),
        }
    });
    let body = move || match ledger.get() {
        None => EitherOf3::A(view! { <p class="wa-ledger__count">"Opening the ledger…"</p> }),
        Some(found) if counts(&found).is_none() => EitherOf3::B(view! {
            <EmptyState icon="link" title="No setups yet" body="While reading, select a promise the story makes and mark it as a Setup. Mark where it is kept as its Payoff.">
                <a class="wa-btn wa-btn--tonal" href="/read">"Read the manuscript"</a>
            </EmptyState>
        }),
        Some(found) => EitherOf3::C(sections(found)),
    };
    view! {
        <TopBar title="Setups and payoffs" back="/marks">
            <IconButton icon="visibility" label="Read the manuscript" href="/read" />
        </TopBar>
        <PaneBody>
            <div class="wa-ledger">{body}</div>
        </PaneBody>
    }
}

fn sections(found: Ledger) -> impl IntoView {
    let summary = counts(&found).unwrap_or_default();
    let open = (!found.open.is_empty()).then(|| {
        let rows = found.open.into_iter().map(open_row).collect_view();
        view! { <h2 class="wa-ledger__heading">"Open"</h2><div class="wa-ledger__list">{rows}</div> }
    });
    let paid = (!found.paid.is_empty()).then(|| {
        let rows = found.paid.into_iter().map(paid_row).collect_view();
        view! { <h2 class="wa-ledger__heading">"Paid off"</h2><div class="wa-ledger__list">{rows}</div> }
    });
    let orphans = (!found.orphans.is_empty()).then(|| {
        let rows = found.orphans.into_iter().map(orphan_row).collect_view();
        view! {
            <h2 class="wa-ledger__heading">"Payoffs without a setup"</h2>
            <p class="wa-ledger__hint">"Their setup was deleted or is in the trash."</p>
            <div class="wa-ledger__list">{rows}</div>
        }
    });
    view! { <p class="wa-ledger__count">{summary}</p>{open}{paid}{orphans} }
}

/// A kind tag, as in the revision queue.
fn tag(kind: MarkKind) -> impl IntoView {
    view! {
        <span class=format!("wa-markkind wa-markkind--tag {}", kind_class(kind))>
            <span class="wa-markkind__dot"></span>
            {kind_name(kind)}
        </span>
    }
}

/// One end as a link to its passage: where it is, and its quote.
fn end_link(end: LedgerEnd) -> impl IntoView {
    let (place, warning) = where_it_is(&end);
    let href = end_href(&end);
    view! {
        <a class="wa-ledger__end" href=href>
            <span class="wa-ledger__place">{place}</span>
            <q class="wa-ledger__quote">{end.quote}</q>
            {warning.map(|text| view! { <span class="wa-ledger__warning">{text}</span> })}
        </a>
    }
}

fn open_row(row: LedgerSetup) -> impl IntoView {
    let end = row.setup;
    let label = end.note.clone();
    view! {
        <article class="wa-ledger__item">
            <div class="wa-ledger__title">{tag(MarkKind::Setup)}<strong>{label}</strong></div>
            {end_link(end)}
        </article>
    }
}

fn paid_row(row: LedgerSetup) -> impl IntoView {
    let setup = row.setup;
    let label = setup.note.clone();
    let payoffs = row
        .payoffs
        .into_iter()
        .map(|end| view! { <span class="wa-ledger__arrow" aria-hidden="true">"→"</span>{end_link(end)} })
        .collect_view();
    view! {
        <article class="wa-ledger__item">
            <div class="wa-ledger__title">{tag(MarkKind::Setup)}<strong>{label}</strong></div>
            <div class="wa-ledger__route">{end_link(setup)}{payoffs}</div>
        </article>
    }
}

fn orphan_row(end: LedgerEnd) -> impl IntoView {
    let note = (!end.note.is_empty()).then(|| view! { <strong>{end.note.clone()}</strong> });
    view! {
        <article class="wa-ledger__item">
            <div class="wa-ledger__title">{tag(MarkKind::Payoff)}{note}</div>
            {end_link(end)}
        </article>
    }
}
