//! Placing a page between siblings that share a rank touches as few pages as it can: every
//! page rewritten is one more that can conflict with another device.

use serde_json::json;
use wa_domain::{PageId, Rank};

use crate::tests::{NOW, Ws, at, call_at, create, fresh, id_of, pid};
use crate::tree;

/// The pages of "Chapter 1", in order.
fn order(ws: &Ws) -> Vec<PageId> {
    let parent = Some(pid(ws, "Chapter 1"));
    let kids = tree::siblings(&ws.state, parent, None);
    kids.iter().map(|page| page.id).collect()
}

#[test]
fn only_the_siblings_that_share_a_rank_are_rewritten() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let ranks = [("A", "V"), ("B", "V"), ("C", "V"), ("D", "W"), ("E", "X")];
    for (title, rank) in ranks {
        create(&mut ws, "scene", title, &chapter);
        let id = pid(&ws, title);
        ws.state.pages.get_mut(&id).unwrap().meta.rank = Rank::parse(rank).unwrap();
    }
    let mut expected = order(&ws);
    let args = json!({"kind": "scene", "title": "New", "parent": chapter, "after": expected[1]});
    let new = call_at(&mut ws, "page.create", args, at(9)).unwrap();
    expected.insert(2, serde_json::from_value(new).unwrap());
    assert_eq!(
        order(&ws),
        expected,
        "the order is kept around the new page"
    );
    for (title, rank) in [("D", "W"), ("E", "X")] {
        let page = &ws.state.pages[&pid(&ws, title)];
        assert_eq!((page.meta.rank.as_str(), page.meta.updated), (rank, NOW));
    }
}
