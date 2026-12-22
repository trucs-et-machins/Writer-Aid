//! Random pin events keep the reverse index (by page) and the forward index (by map) equal
//! to the pins held (ADR 0029).

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::{ProptestConfig, Strategy};
use proptest::{collection, prop_oneof, proptest};
use wa_domain::{PageId, PinId, PinRecord};

use super::pins::held;
use super::{NOW, Ws, fresh};

#[derive(Clone, Debug)]
enum Event {
    Apply(u8, u8, u8, bool),
    Remove(u8),
    Forget(u8),
    Copy(u8, u8, u8),
}

fn event() -> impl Strategy<Value = Event> {
    prop_oneof![
        (0..6u8, 0..3u8, 0..3u8, proptest::bool::ANY)
            .prop_map(|(id, map, page, conflict)| Event::Apply(id, map, page, conflict)),
        (0..6u8).prop_map(Event::Remove),
        (0..6u8).prop_map(Event::Forget),
        (0..6u8, 0..3u8, 0..3u8).prop_map(|(id, map, page)| Event::Copy(id, map, page)),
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    #[test]
    fn reverse_index_equals_forward_after_any_order(
        events in collection::vec(event(), 0..40),
    ) {
        let mut ws = fresh();
        for event in events {
            match event {
                Event::Apply(id, map, page, conflict) => {
                    let pin = held(pin_id(id), page_id(map), page_id(page), conflict);
                    ws.pins().apply(PinRecord::Live(Box::new(pin)));
                },
                Event::Remove(id) => {
                    drop(ws.pins().remove(pin_id(id), NOW));
                },
                Event::Forget(id) => ws.pins().forget(pin_id(id)),
                Event::Copy(id, map, page) => {
                    let version = held(pin_id(id), page_id(map), page_id(page), false);
                    drop(ws.pins().add_copy(pin_id(id), version, NOW));
                },
            }
            assert_indexes(&ws);
        }
    }
}
