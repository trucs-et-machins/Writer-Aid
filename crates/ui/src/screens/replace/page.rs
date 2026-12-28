//! One page of the list: its places, each with a tick.

use leptos::prelude::{
    AriaAttributes, ClassAttribute, CollectView, ElementChild, Get, IntoView, OnAttribute,
    PropAttribute, RwSignal, Show, StoredValue, Update, With, WithValue, component,
    event_target_checked, view,
};
use wa_api::{ReplacePage, ReplaceSpot, SpotPlace};

use super::state::Replacing;
use super::text::{doubt, hint, place};
use super::ticks::{is_ticked, on_page, set, set_page};
use crate::components::{Icon, IconButton, aria_bool};
use crate::screens::page::text::shown_title;
use crate::screens::search::kit::{page_at, page_href};

/// A page and its places.
#[component]
pub fn PageGroup(
    /// The screen.
    state: Replacing,
    /// The page.
    page: ReplacePage,
    /// Whether its places show at first.
    open: bool,
) -> impl IntoView {
    let open = RwSignal::new(open);
    let title = shown_title(&page.page.title);
    let (all, under, tick) = (
        page.spots.len(),
        page.under.clone(),
        format!("All in {title}"),
    );
    let page = StoredValue::new(page);
    let ticked = move || {
        state
            .flipped
            .with(|flipped| page.with_value(|page| on_page(page, flipped)))
    };
    let turn = move |on: bool| {
        state
            .flipped
            .update(|flipped| page.with_value(|page| set_page(page, flipped, on)));
    };
    view! {
        <section class="wa-replace__page">
            <div class="wa-replace__head">
                <label class="wa-replace__tick">
                    <input
                        type="checkbox"
                        class="wa-check__box"
                        aria-label=tick
                        prop:checked=move || ticked() == all
                        prop:indeterminate=move || (1..all).contains(&ticked())
                        on:change=move |event| turn(event_target_checked(&event))
                    />
                </label>
                <button
                    type="button"
                    class="wa-replace__fold"
                    aria-expanded=move || aria_bool(open.get())
                    on:click=move |_| open.update(|open| *open = !*open)
                >
                    <span class="wa-replace__title">{title}</span>
                    {under.map(|under| view! { <span class="wa-replace__under">{shown_title(&under)}</span> })}
                    <span class="wa-replace__count">{move || format!("{} of {all}", ticked())}</span>
                    <Icon name="expand_more" class="wa-replace__chevron" />
                </button>
            </div>
            <Show when=move || open.get()><Spots state=state page=page /></Show>
        </section>
    }
}

/// The places of a page.
#[component]
fn Spots(state: Replacing, page: StoredValue<ReplacePage>) -> impl IntoView {
    let rows = page.with_value(|page| {
        let bare = ReplacePage {
            spots: Vec::new(),
            ..page.clone()
        };
        let each = page.spots.iter().cloned();
        each.map(|spot| view! { <SpotRow state=state page=bare.clone() spot=spot /> })
            .collect_view()
    });
    view! { <ul class="wa-replace__spots">{rows}</ul> }
}

/// One place: what goes, what comes, and what to look at.
#[component]
fn SpotRow(state: Replacing, page: ReplacePage, spot: ReplaceSpot) -> impl IntoView {
    let href = match spot.at.place {
        SpotPlace::Text => page_at(page.page.id, spot.at.offset),
        SpotPlace::Title | SpotPlace::Synopsis | SpotPlace::Field(_) | SpotPlace::Change(..) => {
            page_href(page.page.id)
        },
    };
    let tags = [place(&spot), spot.doubt.map(|it| doubt(it).to_owned())]
        .into_iter()
        .flatten()
        .map(|tag| view! { <span class="wa-replace__tag">{tag}</span> })
        .collect_view();
    let advice = spot
        .hint
        .map(|it| view! { <span class="wa-replace__tag wa-replace__tag--look">{hint(it)}</span> });
    let excerpt = spot.excerpt.clone();
    let becomes = spot.becomes.clone();
    let held = StoredValue::new((
        ReplacePage {
            spots: Vec::new(),
            ..page
        },
        spot,
    ));
    let ticked = move || {
        state
            .flipped
            .with(|flipped| held.with_value(|(of, it)| is_ticked(of, it, flipped)))
    };
    let turn = move |event| {
        let on = event_target_checked(&event);
        state
            .flipped
            .update(|flipped| held.with_value(|(of, it)| set(of, it, flipped, on)));
    };
    view! {
        <li class="wa-replace__spot" class:wa-replace__spot--off=move || !ticked()>
            <label class="wa-replace__choice">
                <input type="checkbox" class="wa-check__box" prop:checked=ticked on:change=turn />
                <span class="wa-replace__text">
                    {excerpt.before}
                    <del>{excerpt.found}</del>
                    <ins>{becomes}</ins>
                    {excerpt.after}
                    {tags}
                    {advice}
                </span>
            </label>
            <IconButton icon="chevron_right" label="Open the page here" href=href class="wa-replace__go" />
        </li>
    }
}
