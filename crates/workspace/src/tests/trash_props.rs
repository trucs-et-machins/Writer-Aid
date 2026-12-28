//! Whatever the tree looks like, every trashed page is within reach, and "all" is all.

use proptest::prelude::{Strategy, any, prop};
use proptest::{prop_assert, prop_assert_eq, proptest};
use serde_json::{Value, json};
use wa_domain::{PageId, PageRecord};

use super::{DAY, Ws, at, fresh, ok, pid};

fn listed(ws: &mut Ws) -> Vec<Value> {
    let list = ok(ws, "trash.list", Value::Null);
    list.as_array().unwrap().clone()
}

/// Pages under one another at random (cycles included), some trashed at one of three times.
fn vaults() -> impl Strategy<Value = Vec<(Option<usize>, Option<i64>)>> {
    let page = (
        prop::option::of(0..9_usize),
        prop::option::weighted(0.8, 0..3_i64),
    );
    prop::collection::vec(page, 1..9)
}

proptest! {
    #[test]
    fn every_trashed_page_is_in_one_group_and_all_empties_the_trash(
        shape in vaults(), pick in any::<prop::sample::Index>()
    ) {
        let mut ws = fresh();
        let sample = ws.state.page(pid(&ws, "Scene 1")).unwrap().clone();
        let id = |at: usize| PageId::from_bytes([u8::try_from(at + 1).unwrap(); 16]);
        for (at_index, (parent, trashed)) in shape.iter().enumerate() {
            let mut page = sample.clone();
            page.id = id(at_index);
            page.meta.parent = parent.map(id);
            page.meta.trashed = trashed.map(|days| at(-days * DAY));
            ws.apply_page(PageRecord::Live(Box::new(page)));
        }
        let trashed = shape.iter().filter(|(_, when)| when.is_some()).count();
        let list = listed(&mut ws);
        let sum = |key: &str, some: &[&Value]| -> u64 {
            some.iter().map(|entry| entry[key].as_u64().unwrap()).sum()
        };
        let all: Vec<&Value> = list.iter().collect();
        let count = u64::try_from(trashed).unwrap();
        prop_assert_eq!(sum("with", &all) + sum_len(&all), count, "each in one group");
        let outer: Vec<&Value> = all.iter().copied().filter(|it| it["goes"] == "itself").collect();
        prop_assert_eq!(sum("purges", &outer), count, "each deleted once");
        if !list.is_empty() {
            let one = pick.get(&list);
            let args = json!({"id": one["id"]});
            let restored = ok(&mut ws, "trash.restore", args);
            let back = u64::try_from(restored["pages"].as_array().unwrap().len()).unwrap();
            prop_assert_eq!(back, one["with"].as_u64().unwrap() + 1);
            ok(&mut ws, "trash.undo_restore", json!({"restored": restored}));
        }
        for entry in listed(&mut ws).iter().filter(|it| it["goes"] == "itself") {
            ok(&mut ws, "page.purge", json!({"id": entry["id"], "seen": entry["seen"]}));
        }
        prop_assert!(listed(&mut ws).is_empty());
        let live = ws.state.pages.values().filter(|page| page.meta.trashed.is_some());
        prop_assert_eq!(live.count(), 0, "nothing left behind");
    }
}

fn sum_len(list: &[&Value]) -> u64 {
    u64::try_from(list.len()).unwrap()
}
