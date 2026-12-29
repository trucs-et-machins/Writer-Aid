//! Conflict copies: when a copy still holds a version, so sync need not keep it again, and
//! how a copy is tagged.

use serde_json::json;
use wa_domain::{Mark, MarkRecord, Page, PageId};

use crate::tests::marks::{mark, scene};
use crate::tests::{Ws, at, fresh, pid};
use crate::{is_copy_of, is_mark_copy_of};

/// Keeps a version of "Scene 1" with `tags` as a copy; answers the version and the copy.
fn kept(ws: &mut Ws, tags: &[&str]) -> (Page, Page) {
    let mut version = ws.state.pages[&pid(ws, "Scene 1")].clone();
    version.body = "Their version.".to_owned();
    version.meta.tags = tags.iter().map(|tag| (*tag).to_owned()).collect();
    let id = PageId::from_bytes([9; 16]);
    assert!(ws.add_conflict_copy(id, version.clone(), at(1)).unwrap());
    (version, ws.store().pages[&id].clone())
}

#[test]
fn a_copy_is_tagged_conflict_once_and_keeps_its_other_tags() {
    let cases: [(&[&str], &[&str]); 3] = [
        (&[], &["conflict"]),
        (&["sea"], &["sea", "conflict"]),
        (&["conflict", "sea"], &["conflict", "sea"]),
    ];
    for (tags, expected) in cases {
        let (version, copy) = kept(&mut fresh(), tags);
        assert_eq!(copy.meta.tags, expected);
        assert!(is_copy_of(&copy, &version), "{tags:?}");
    }
}

#[test]
fn a_copy_moved_restored_or_settled_still_holds_its_version() {
    let (version, copy) = kept(&mut fresh(), &["sea"]);
    let changes: [fn(&mut Page); 6] = [
        |it| it.meta.parent = None,
        |it| it.meta.rank = wa_domain::Rank::between(Some(&it.meta.rank), None),
        |it| it.meta.created = at(50),
        |it| it.meta.updated = at(50),
        |it| it.meta.trashed = Some(at(50)),
        |it| it.meta.tags.retain(|tag| tag != "conflict"),
    ];
    for (at, change) in changes.iter().enumerate() {
        let mut edited = copy.clone();
        change(&mut edited);
        assert!(is_copy_of(&edited, &version), "change {at}");
    }
}

#[test]
fn a_copy_that_lost_any_of_its_version_no_longer_counts_as_one() {
    let (version, copy) = kept(&mut fresh(), &["sea"]);
    let changes: [fn(&mut Page); 5] = [
        |it| it.body.push('!'),
        |it| it.meta.title.push('!'),
        |it| it.meta.synopsis.push('!'),
        |it| it.meta.tags.clear(),
        |it| {
            it.extra.insert("later".to_owned(), json!(1));
        },
    ];
    for (at, change) in changes.iter().enumerate() {
        let mut edited = copy.clone();
        change(&mut edited);
        assert!(!is_copy_of(&edited, &version), "change {at}");
    }
}

#[test]
fn a_mark_kept_under_another_id_counts_as_a_copy_until_it_is_edited() {
    let mut ws = fresh();
    let scene = scene(&mut ws);
    let ids = ["Nobody came.", "harbour"].map(|quote| mark(&mut ws, &scene, quote, "fix"));
    let [version, other] = ids.map(|id| match &ws.state.marks[&id] {
        MarkRecord::Live(mark) => Mark::clone(mark),
        MarkRecord::Gone(_) => panic!("a live mark"),
    });
    let mut copy = Mark {
        id: other.id,
        conflict: true,
        ..version.clone()
    };
    assert!(is_mark_copy_of(&copy, &version), "same mark, flagged");
    assert!(!is_mark_copy_of(&other, &version), "another passage");
    copy.note.push('!');
    assert!(!is_mark_copy_of(&copy, &version), "its note was changed");
}
