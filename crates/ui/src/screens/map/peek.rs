//! The card of a pin: its name, page, kind and synopsis.
//!
//! It shows "Open page", or why the page cannot be opened. On a phone it is a bottom sheet; on a
//! desktop a side panel beside the picture. The actions slot is left empty for later actions.

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, IntoView, Memo,
    RwSignal, Set, With, WithUntracked, component, view,
};
use leptos::task::spawn_local;
use wa_api::{GetPage, PinView};
use wa_domain::PageId;

use super::actions::PinActions;
use super::settle::{copy_waiting, view::KeepChoices};
use super::sharing::Sharing;
use super::state::MapState;
use super::words::{CLOSE, CONFLICT, OPEN_PAGE, gone, heading};
use super::words_edit::{COPY_WAITS, OPEN_COPY};
use crate::components::{BottomSheet, Button, ButtonStyle, IconButton};
use crate::screens::graph::preview::preview;
use crate::screens::graph::stage::phone;
use crate::screens::search::kit::page_href;
use crate::state::{AppState, use_app};

/// The open card: a bottom sheet on phones, a side panel otherwise.
#[component]
pub fn Peek(
    /// The map's state.
    state: MapState,
) -> impl IntoView {
    let app = use_app();
    let current = Memo::new(move |_| {
        let id = state.peek.get()?;
        state.pins().into_iter().find(|pin| pin.id == id)
    });
    let shown = Memo::new(move |_| current.with(Option::is_some));
    let sheet = RwSignal::new(false);
    Effect::new(move |_| sheet.set(shown.get()));
    Effect::new(move |_| {
        if !sheet.get() {
            state.peek.set(None);
        }
    });
    Effect::new(move |_| fetch_when_needed(app, state, current.get()));
    let title = move || {
        current.with(|c| {
            c.as_ref()
                .map_or_else(String::new, |p| heading(&p.label, &p.page_title))
        })
    };
    view! {
        {move || (shown.get() && phone()).then(|| view! {
            <BottomSheet open=sheet title=title closable=true>
                {move || current.get().map(|pin| body(state, pin))}
            </BottomSheet>
        })}
        {move || (shown.get() && !phone()).then(|| view! {
            <aside class="wa-map__peek" aria-label="Pin">
                <div class="wa-map__peek-head">
                    <h2 class="wa-map__peek-title">{title}</h2>
                    <IconButton icon="close" label=CLOSE on:click=move |_| state.peek.set(None) />
                </div>
                {move || current.get().map(|pin| body(state, pin))}
            </aside>
        })}
    }
}

/// Reads the page of a pin that has one, once per page.
fn fetch_when_needed(app: AppState, state: MapState, pin: Option<PinView>) {
    let Some(pin) = pin.filter(|p| p.gone.is_none()) else {
        return;
    };
    let have = state
        .preview
        .with_untracked(|p| p.as_ref().map(|(id, _)| *id));
    if have != Some(pin.page) {
        fetch(app, state, pin.page);
    }
}

/// Reads a page's summary and kind for the card.
fn fetch(app: AppState, state: MapState, page: PageId) {
    spawn_local(async move {
        let Ok(view) = app.call(&GetPage { id: page }).await else {
            return;
        };
        let shown = app.titles.with_untracked(|titles| preview(&view, titles));
        state.preview.set(Some((page, shown)));
    });
}

/// The card's text and its actions, for one pin. A conflict copy opens with its choice, and
/// its Open page link is set apart from that choice.
fn body(state: MapState, pin: PinView) -> impl IntoView {
    let page = pin.page;
    let reason = pin.gone.map(gone);
    let conflict = pin.conflict;
    let shows_page = !pin.label.trim().is_empty();
    let page_title = pin.page_title.clone();
    let waiting = copy_waiting(&state.pins(), pin.id);
    let facts = move || {
        state.preview.with(|p| {
            p.as_ref()
                .filter(|(id, _)| *id == page)
                .map(|(_, shown)| (shown.kind.clone(), shown.summary.clone()))
        })
    };
    let copy = pin;
    let row = if conflict {
        "wa-map__peek-actions wa-map__peek-actions--apart"
    } else {
        "wa-map__peek-actions"
    };
    let link = if conflict {
        "wa-btn wa-btn--outlined"
    } else {
        "wa-btn wa-btn--filled"
    };
    view! {
        <div class="wa-map__peek-body">
            <Sharing state=state />
            {conflict.then(|| view! { <KeepChoices state=state copy=copy.clone() /> })}
            {conflict.then(|| view! { <p class="wa-map__peek-copy">{CONFLICT}</p> })}
            <dl class="wa-map__facts">
                {shows_page.then(|| view! { <dt>"Page"</dt><dd>{page_title}</dd> })}
                {move || facts().map(|(kind, _)| view! { <dt>"Kind"</dt><dd>{kind}</dd> })}
            </dl>
            {move || facts().map(|(_, summary)| (!summary.is_empty()).then(|| view! { <p class="wa-map__summary">{summary}</p> }))}
            {reason.map(|text| view! { <p class="wa-map__peek-copy wa-map__peek-gone">{text}</p> })}
            {waiting.map(|id| view! {
                <p class="wa-map__peek-copy">{COPY_WAITS}</p>
                <Button variant=ButtonStyle::Tonal on:click=move |_| state.peek.set(Some(id))>{OPEN_COPY}</Button>
            })}
            <div class=row>
                {reason.is_none().then(|| view! { <a class=link href=page_href(page)>{OPEN_PAGE}</a> })}
                <PinActions state=state pin=copy.clone() />
            </div>
        </div>
    }
}
