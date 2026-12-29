//! The scene lens: what is around a dated page in story time.
//!
//! The scenes just before and
//! after it on the timeline, the age then of the dated characters it links to, and what is true
//! then of the sheets it names (ADR 0038).

use leptos::prelude::{
    ClassAttribute, CollectView, Effect, ElementChild, Get, GetValue, IntoView, Memo, RwSignal,
    Set, StoredValue, Track, UpdateValue, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{AgeAt, GetLens, Lens, Neighbor, SheetThen};
use wa_domain::PageId;

use super::super::changes;
use super::super::session::PageState;
use super::super::sheet::as_of;
use super::super::sheet::then::ThenLines;
use super::super::text::shown_title;
use crate::components::ListItem;
use crate::screens::search::kit::page_href;
use crate::screens::timeline::text::distance;
use crate::state::use_app;

/// The lens: for a page with a date, and a line for a scene that wants one.
#[component]
pub fn SceneLens(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let lens = follow(state);
    move || {
        let on_screen = state.id.get();
        let held = lens.get().filter(|(id, _)| Some(*id) == on_screen);
        let found = held.map_or_else(Lens::default, |(_, found)| found);
        let (previous, next, then) = (found.previous, found.next, found.then);
        let ages = found.ages;
        let alone = ages
            .iter()
            .filter(|age| !then.iter().any(|sheet| sheet.page.id == age.page.id))
            .cloned()
            .collect::<Vec<_>>();
        let empty = previous.is_none() && next.is_none() && ages.is_empty() && then.is_empty();
        let around = (previous.is_some() || next.is_some()).then(|| {
            view! {
                <section class="wa-details__section wa-lens">
                    <h3 class="wa-details__title">"Around it in story time"</h3>
                    <div class="wa-list">
                        {previous.map(|near| neighbor(&near, true))}
                        {next.map(|near| neighbor(&near, false))}
                    </div>
                </section>
            }
        });
        let shown = (!empty).then(|| {
            view! {
                {around}
                {(!alone.is_empty()).then(|| ages_then(alone))}
                {(!then.is_empty()).then(|| true_then(then, &ages, on_screen))}
            }
        });
        let wants = found.wants_date.then(|| {
            view! {
                <p class="wa-details__empty">"Give this scene a date to see what is true then in the sheets it names."</p>
            }
        });
        view! { {shown}{wants} }
    }
}

/// The lens of the page on screen, asked for again when something in it may have changed. A
/// late answer never replaces a newer one.
fn follow(state: PageState) -> RwSignal<Option<(PageId, Lens)>> {
    let app = use_app();
    let lens = RwSignal::new(None::<(PageId, Lens)>);
    let asked = StoredValue::new(0_u64);
    let changed = changes::story(app);
    let date = Memo::new(move |_| state.meta.with(|meta| meta.story_date.clone()));
    Effect::new(move |_| {
        changed();
        date.track();
        let Some(id) = state.id.get() else {
            lens.set(None);
            return;
        };
        asked.update_value(|count| *count = count.wrapping_add(1));
        let mine = asked.get_value();
        spawn_local(async move {
            let found = app.call(&GetLens { id }).await;
            if asked.try_get_value() == Some(mine) {
                lens.set(found.ok().map(|found| (id, found)));
            }
        });
    });
    lens
}

/// The dated characters the scene links to, with their age then.
fn ages_then(ages: Vec<AgeAt>) -> impl IntoView {
    view! {
        <section class="wa-details__section wa-lens">
            <h3 class="wa-details__title">"Ages then"</h3>
            <ul class="wa-lens__ages">
                {ages.into_iter().map(|age| view! {
                    <li>
                        <a class="wa-lens__who" href=page_href(age.page.id)>{shown_title(&age.page.title)}</a>
                        <span class="wa-lens__age">{age.age}</span>
                    </li>
                }).collect_view()}
            </ul>
        </section>
    }
}

/// Each sheet by name, opening it as of the scene on screen, its age and what holds then.
fn true_then(then: Vec<SheetThen>, ages: &[AgeAt], scene: Option<PageId>) -> impl IntoView + use<> {
    let sheets = then.into_iter().map(|sheet| {
        let id = sheet.page.id;
        let age = ages.iter().find(|age| age.page.id == id);
        let age = age.map(|age| age.age.clone());
        let to = scene.map_or_else(|| page_href(id), |scene| as_of::href(id, scene));
        view! {
            <li class="wa-lens__sheet">
                <p class="wa-lens__head">
                    <a class="wa-lens__who" href=to>{shown_title(&sheet.page.title)}</a>
                    <span class="wa-lens__age">{age}</span>
                </p>
                <ThenLines facts=sheet.facts relations=sheet.relations />
            </li>
        }
    });
    view! {
        <section class="wa-details__section wa-lens">
            <h3 class="wa-details__title">"True then"</h3>
            <ul class="wa-lens__then">{sheets.collect_view()}</ul>
        </section>
    }
}

fn neighbor(near: &Neighbor, before: bool) -> impl IntoView + use<> {
    let icon = if before {
        "arrow_back"
    } else {
        "chevron_right"
    };
    let supporting = distance(near.days, before);
    view! {
        <ListItem
            headline=shown_title(&near.page.title)
            supporting=supporting
            href=page_href(near.page.id)
            icon=icon
        />
    }
}
