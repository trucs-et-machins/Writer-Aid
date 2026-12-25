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
    let rows: Vec<(PageId, String, PinRef)> = maps
        .into_iter()
        .flat_map(|group| {
            let (map, title) = (group.map, group.map_title);
            group
                .pins
                .into_iter()
                .map(move |pin| (map, title.clone(), pin))
                .collect::<Vec<_>>()
        })
        .collect();
    let names = row_names(
        &rows
            .iter()
            .map(|(_, title, pin)| (pin.label.trim().to_owned(), shown_title(title)))
            .collect::<Vec<_>>(),
    );
    rows.into_iter()
        .zip(names)
        .map(|((map, _, pin), (headline, supporting))| {
            pin_row(map, headline, supporting, &pin).into_any()
        })
        .collect_view()
}

/// The headline and the line under it of each pin row, from (label, shown map title) pairs.
///
/// A pin's label is its headline (its map's title when it has none) with the map under it. Rows
/// that would still read the same get ", pin 1", ", pin 2" and so on.
pub fn row_names(rows: &[(String, String)]) -> Vec<(String, Option<String>)> {
    let plain: Vec<(String, Option<String>)> = rows
        .iter()
        .map(|(label, title)| {
            if label.is_empty() {
                (title.clone(), None)
            } else {
                (label.clone(), Some(title.clone()))
            }
        })
        .collect();
    plain
        .iter()
        .enumerate()
        .map(|(at, row)| {
            let same = plain.iter().filter(|other| *other == row).count();
            if same < 2 {
                return row.clone();
            }
            let number = plain
                .iter()
                .take(at + 1)
                .filter(|other| *other == row)
                .count();
            (format!("{}, pin {number}", row.0), row.1.clone())
        })
        .collect()
}

/// A pin's row: its headline, the map under it when there is one, and a mark when it is a copy
/// to settle.
fn pin_row(
    map: PageId,
    headline: String,
    supporting: Option<String>,
    pin: &PinRef,
) -> impl IntoView + use<> {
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

    use super::{pin_href, row_names};

    #[test]
    fn a_pin_links_to_its_place_on_the_map() {
        let (map, pin) = (Id::from_bytes([3; 16]), Id::from_bytes([4; 16]));
        assert_eq!(
            pin_href(map, pin),
            format!("/map/{map}?show={pin}"),
            "map and pin"
        );
    }

    #[test]
    fn a_labelled_pin_reads_by_its_label_with_the_map_under_it() {
        let rows = [
            ("Gate".to_owned(), "Harbour".to_owned()),
            (String::new(), "Harbour".to_owned()),
        ];
        assert_eq!(
            row_names(&rows),
            vec![
                ("Gate".to_owned(), Some("Harbour".to_owned())),
                ("Harbour".to_owned(), None),
            ]
        );
    }

    #[test]
    fn identical_rows_are_numbered_and_others_are_not() {
        let rows = [
            ("Gate".to_owned(), "Harbour".to_owned()),
            ("Gate".to_owned(), "Harbour".to_owned()),
            ("Gate".to_owned(), "Marsh".to_owned()),
            (String::new(), "Harbour".to_owned()),
            (String::new(), "Harbour".to_owned()),
        ];
        let names: Vec<String> = row_names(&rows)
            .into_iter()
            .map(|(headline, _)| headline)
            .collect();
        assert_eq!(
            names,
            [
                "Gate, pin 1",
                "Gate, pin 2",
                "Gate",
                "Harbour, pin 1",
                "Harbour, pin 2"
            ]
        );
    }
}
