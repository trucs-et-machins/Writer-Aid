//! A sheet as of a scene (`/page/:id?as-of=<scene id>`): what is true then, to read only, so
//! nobody types today's words into another time (ADR 0038).

use leptos::prelude::{
    AddAnyAttr, AriaAttributes, ClassAttribute, Effect, ElementChild, Get, GetUntracked, GetValue,
    IntoAny, IntoView, Memo, RwSignal, Set, StoredValue, UpdateValue, component, view,
};
use leptos::task::spawn_local;
use leptos_router::NavigateOptions;
use leptos_router::hooks::{use_location, use_navigate};
use wa_api::{GetSheetAsOf, SheetAsOf};
use wa_domain::PageId;

use super::super::changes;
use super::super::page_id;
use super::super::session::PageState;
use super::super::text::shown_title;
use super::then::ThenLines;
use crate::components::IconButton;
use crate::screens::search::kit::page_href;
use crate::state::use_app;

/// The query key naming the scene.
pub const KEY: &str = "as-of";

/// The address of sheet `page` as of `scene`.
pub fn href(page: PageId, scene: PageId) -> String {
    format!("{}?{KEY}={scene}", page_href(page))
}

/// The scene a query string asks for.
pub fn scene_of(search: &str) -> Option<PageId> {
    let (_key, id) = crate::start::pairs(search).find(|(key, _value)| *key == KEY)?;
    page_id(id)
}

/// The scene the address on screen asks for.
pub fn asked() -> Memo<Option<PageId>> {
    let location = use_location();
    Memo::new(move |_| scene_of(&location.search.get()))
}

/// The sheet as of `scene`, with a way back to the sheet itself.
#[component]
pub fn AsOf(
    /// The page on screen.
    state: PageState,
    /// The scene.
    scene: PageId,
) -> impl IntoView {
    let app = use_app();
    let navigate = use_navigate();
    let found = RwSignal::new(None::<Result<SheetAsOf, ()>>);
    let asked = StoredValue::new(0_u64);
    let follow = changes::story(app);
    Effect::new(move |_| {
        follow();
        let Some(page) = state.id.get() else {
            return;
        };
        asked.update_value(|count| *count = count.wrapping_add(1));
        let mine = asked.get_value();
        spawn_local(async move {
            let reply = app.call(&GetSheetAsOf { page, scene }).await;
            if asked.try_get_value() == Some(mine) {
                found.set(Some(reply.map_err(|_error| ())));
            }
        });
    });
    let close = move |_| {
        if let Some(page) = state.id.get_untracked() {
            navigate(&page_href(page), NavigateOptions::default());
        }
    };
    view! {
        <section class="wa-card wa-card--outlined wa-sheet-card wa-as-of" aria-label="Sheet as of a scene">
            <header class="wa-as-of__head">
                <div class="wa-sheet-card__heading">{move || heading(found.get().as_ref(), scene)}</div>
                <IconButton icon="close" label="Back to the whole sheet" on:click=close />
            </header>
            {move || body(found.get())}
        </section>
    }
}

fn heading(found: Option<&Result<SheetAsOf, ()>>, scene: PageId) -> impl IntoView + use<> {
    let seen = found.and_then(|found| found.as_ref().ok());
    let title = seen.map_or_else(String::new, |seen| shown_title(&seen.scene.title));
    let when = seen.and_then(|seen| seen.when.clone());
    view! {
        <h2 class="wa-card__title">"As of "<a class="wa-as-of__scene" href=page_href(scene)>{title}</a></h2>
        <p class="wa-card__subtitle">{when}</p>
    }
}

fn body(found: Option<Result<SheetAsOf, ()>>) -> impl IntoView {
    let line = |text: &'static str| view! { <p class="wa-details__empty">{text}</p> }.into_any();
    match found {
        None => ().into_any(),
        Some(Err(())) => line("That scene is not here, or it is in the trash."),
        Some(Ok(seen)) => match seen.sheet {
            None => line("That scene has no story date. Give it one to see what is true then."),
            Some(sheet) if sheet.facts.is_empty() && sheet.relations.is_empty() => {
                line("Nothing is known about it then.")
            },
            Some(sheet) => {
                view! { <ThenLines facts=sheet.facts relations=sheet.relations /> }.into_any()
            },
        },
    }
}

#[cfg(test)]
mod tests {
    use wa_domain::PageId;

    use super::{href, scene_of};

    #[test]
    fn the_address_names_the_scene() {
        let (page, scene) = (PageId::from_bytes([1; 16]), PageId::from_bytes([2; 16]));
        let address = href(page, scene);
        let (_path, search) = address.split_once('?').unwrap();
        assert_eq!(scene_of(&format!("?{search}")), Some(scene));
        assert_eq!(scene_of("?as-of=nonsense"), None);
        assert_eq!(scene_of("?details"), None);
    }
}
