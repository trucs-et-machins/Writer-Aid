//! "On maps": the maps that show this page, each pin linking to its place on its map.

use leptos::prelude::{
    ClassAttribute, CollectView, Effect, ElementChild, Get, GetUntracked, IntoAny, IntoView,
    RwSignal, Set, Show, With, component, view,
};
use leptos::task::spawn_local;
use wa_api::{MapPins, PinOnPage, PinRef};
use wa_domain::{PageId, PinId};

use super::super::session::PageState;
use super::super::text::shown_title;
use super::super::{changes, saver};
use crate::components::{Icon, ListItem};
use crate::state::{AppState, use_app};

/// The section listing the maps that show the page on screen; hidden when it is on none.
#[component]
pub fn OnMaps(
    /// The page on screen.
    state: PageState,
) -> impl IntoView {
    let app = use_app();
    let maps = RwSignal::new(Vec::<MapPins>::new());
    follow(app, state, maps);
    let any = move || maps.with(|list| list.iter().any(|group| !group.pins.is_empty()));
    view! {
        <Show when=any>
            <section class="wa-details__section wa-details__maps">
                <h3 class="wa-details__title">"On maps"</h3>
                <div class="wa-list wa-details__mentions">
                    {move || pin_rows(maps.get())}
                </div>
            </section>
        </Show>
    }
}

/// The address of a pin on its map: the map screen, showing that pin.
pub fn pin_href(map: PageId, pin: PinId) -> String {
    format!("/map/{map}?show={pin}")
}

/// One row per pin, grouped by map as `pin.on_page` answers them.
fn pin_rows(maps: Vec<MapPins>) -> impl IntoView {
    maps.into_iter()
        .flat_map(|group| {
            let (map, title) = (group.map, group.map_title);
            group
                .pins
                .into_iter()
                .map(move |pin| pin_row(map, &title, &pin).into_any())
                .collect::<Vec<_>>()
        })
        .collect_view()
}

/// A pin's row: its label with the map under it (the map alone when it has no label), and a
/// mark when it is a copy to settle.
fn pin_row(map: PageId, map_title: &str, pin: &PinRef) -> impl IntoView + use<> {
    let label = pin.label.trim();
    let (headline, supporting) = if label.is_empty() {
        (shown_title(map_title), None)
    } else {
        (label.to_owned(), Some(shown_title(map_title)))
    };
    let trailing = pin.conflict.then(|| "To settle".to_owned());
    view! {
        <ListItem
            headline=headline
            supporting=supporting
            trailing=trailing
            href=pin_href(map, pin.id)
            leading=move || view! { <Icon name="map" /> }.into_any()
        />
    }
}

/// Reloads the pins when pages change, or another page opens.
fn follow(app: AppState, state: PageState, maps: RwSignal<Vec<MapPins>>) {
    Effect::new(move |_| {
        changes::track();
        load(app, state, state.id.get(), maps);
    });
}

fn load(app: AppState, state: PageState, id: Option<PageId>, maps: RwSignal<Vec<MapPins>>) {
    let Some(id) = id else {
        maps.set(Vec::new());
        return;
    };
    spawn_local(async move {
        saver::settled().await;
        if let Ok(found) = app.call(&PinOnPage { page: id }).await
            && state.id.try_get_untracked() == Some(Some(id))
            && maps.try_get_untracked().is_some_and(|shown| shown != found)
        {
            let _gone: Option<Vec<MapPins>> = maps.try_set(found);
        }
    });
}

#[cfg(test)]
mod tests {
    use wa_domain::Id;

    use super::pin_href;

    #[test]
    fn a_pin_links_to_its_place_on_the_map() {
        let (map, pin) = (Id::from_bytes([3; 16]), Id::from_bytes([4; 16]));
        assert_eq!(
            pin_href(map, pin),
            format!("/map/{map}?show={pin}"),
            "map and pin"
        );
    }
}
