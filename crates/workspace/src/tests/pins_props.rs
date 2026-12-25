//! Random pin events keep the reverse index (by page) and the forward index (by map) equal
//! to the pins held (ADR 0029). Saves, page and map purges and sweeps are among the events.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::{ProptestConfig, Strategy};
use proptest::{collection, prop_oneof, proptest};
use serde_json::json;
use wa_domain::{PageId, PinId, PinRecord};

use super::pins::{held, map_page, spot_page};
use super::{NOW, Ws, call, fresh};
use crate::PinDraft;
use crate::pins::draft_of;

/// Maps and spots made before the events run.
const MAPS: u8 = 2;
const SPOTS: u8 = 2;

#[derive(Clone, Debug)]
enum Event {
    Apply(u8, u8, u8, bool),
    Remove(u8),
    Forget(u8),
    Copy(u8, u8, u8),
    Save(u8, u8, u8),
    PurgeSpot(u8),
    PurgeMap(u8),
    Sweep,
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        (0..6u8, 0..3u8, 0..3u8, proptest::bool::ANY)
            .prop_map(|(id, map, page, conflict)| Event::Apply(id, map, page, conflict)),
        (0..6u8).prop_map(Event::Remove),
        (0..6u8).prop_map(Event::Forget),
        (0..6u8, 0..3u8, 0..3u8).prop_map(|(id, map, page)| Event::Copy(id, map, page)),
        (0..MAPS, 0..SPOTS, 0..3u8).prop_map(|(map, page, label)| Event::Save(map, page, label)),
        (0..SPOTS).prop_map(Event::PurgeSpot),
        (0..MAPS).prop_map(Event::PurgeMap),
        proptest::strategy::Just(Event::Sweep),
    ]
}

fn pin_id(n: u8) -> PinId {
    PinId::from_bytes([n; 16])
}

fn page_id(n: u8) -> PageId {
    PageId::from_bytes([n + 100; 16])
}

/// Both indexes must hold exactly what the pins say.
fn assert_indexes(ws: &Ws) {
    let mut by_page: BTreeMap<PageId, BTreeSet<PinId>> = BTreeMap::new();
    let mut by_map: BTreeMap<PageId, BTreeSet<PinId>> = BTreeMap::new();
    for pin in ws.state.pins.all() {
        by_page.entry(pin.page).or_default().insert(pin.id);
        by_map.entry(pin.map).or_default().insert(pin.id);
    }
    assert_eq!(
        ws.state.pins.reverse, by_page,
        "reverse index equals the pins"
    );
    assert_eq!(
        ws.state.pins.forward, by_map,
        "forward index equals the pins"
    );
}

/// Removes the pin `id` as it is held, when it is.
fn remove(ws: &mut Ws, id: PinId) {
    let Some(base) = ws.pins().get(id).map(draft_of) else {
        return;
    };
    drop(ws.pins().remove(id, &base, NOW));
}

/// Trashes and purges `page`; a page that is gone already answers an error, which is fine.
fn purge(ws: &mut Ws, page: PageId) {
    drop(call(ws, "page.trash", json!({"id": page})));
    drop(call(ws, "page.purge", json!({"id": page})));
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn reverse_index_equals_forward_after_any_order(
        events in collection::vec(event(), 0..40),
    ) {
        let mut ws = fresh();
        let maps: Vec<PageId> = (0..usize::from(MAPS)).map(|i| map_page(&mut ws, &format!("Map {i}"))).collect();
        let spots: Vec<PageId> = (0..usize::from(SPOTS)).map(|i| spot_page(&mut ws, &format!("Spot {i}"))).collect();
        for event in events {
            match event {
                Event::Apply(id, map, page, conflict) => {
                    let pin = held(pin_id(id), page_id(map), page_id(page), conflict);
                    ws.pins().apply(PinRecord::Live(Box::new(pin)));
                },
                Event::Remove(id) => remove(&mut ws, pin_id(id)),
                Event::Forget(id) => ws.pins().forget(pin_id(id)),
                Event::Copy(id, map, page) => {
                    let version = held(pin_id(id), page_id(map), page_id(page), false);
                    drop(ws.pins().add_copy(pin_id(id), version, NOW));
                },
                Event::Save(map, page, label) => {
                    let draft = PinDraft {
                        map: maps[usize::from(map)],
                        page: spots[usize::from(page)],
                        x: 1,
                        y: 1,
                        label: "x".repeat(usize::from(label)),
                    };
                    drop(ws.pins().save(draft, None, None, NOW));
                },
                Event::PurgeSpot(page) => purge(&mut ws, spots[usize::from(page)]),
                Event::PurgeMap(map) => purge(&mut ws, maps[usize::from(map)]),
                Event::Sweep => drop(ws.pins().sweep(NOW)),
            }
            assert_indexes(&ws);
        }
    }
}
