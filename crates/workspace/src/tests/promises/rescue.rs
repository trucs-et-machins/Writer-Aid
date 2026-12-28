//! Text saved to a page that is gone: it lands in one new page, where the lost page was,
//! under what is known of it, and never in another page's rescue.

use std::collections::BTreeMap;

use serde_json::{Value, json};
use wa_api::EditableMeta;
use wa_domain::{Page, PageId, PageRecord, Tombstone};

use crate::tests::{DAY, NOW, Ws, at, call_at, create, fresh, id_of, me, ok, pid, reopened, write};
use crate::{MemoryStore, Workspace};

fn marker(id: PageId) -> Tombstone {
    Tombstone {
        id,
        deleted: NOW,
        extra: wa_domain::Extra::new(),
    }
}

/// Another device purged `id`.
fn purged_elsewhere(ws: &mut Ws, id: PageId) {
    ws.apply_page(PageRecord::Gone(Box::new(marker(id))));
}

/// Saves `body` to the page `id`; answers the page it went to.
fn type_on(ws: &mut Ws, id: PageId, body: &str) -> PageId {
    let args = json!({"id": id, "body": body, "base": ""});
    let saved = call_at(ws, "page.save_text", args, at(DAY)).unwrap();
    serde_json::from_value(saved["moved_to"].clone()).unwrap()
}

fn page(ws: &Ws, id: PageId) -> &Page {
    let stored = &ws.store().pages[&id];
    assert_eq!(stored, &ws.state.pages[&id], "on disk as in memory");
    stored
}

#[test]
fn a_rescued_page_is_a_new_page_last_where_the_lost_one_was_and_out_of_the_trash() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    create(&mut ws, "scene", "Scene 2", &chapter);
    let mut lost = ws.state.pages[&pid(&ws, "Scene 1")].clone();
    lost.meta.trashed = Some(NOW);
    let id = lost.id;
    ws.apply_page(PageRecord::Live(Box::new(lost)));
    purged_elsewhere(&mut ws, id);
    let rescue = type_on(&mut ws, id, "Typed late.");
    let rescued = page(&ws, rescue);
    assert_eq!(rescued.body, "Typed late.");
    assert_eq!(rescued.meta.parent, Some(pid(&ws, "Chapter 1")));
    assert!(rescued.meta.rank > ws.state.pages[&pid(&ws, "Scene 2")].meta.rank);
    assert_eq!(rescued.meta.trashed, None, "in the binder, not the trash");
    assert_eq!(
        (rescued.meta.created, rescued.meta.updated),
        (at(DAY), at(DAY)),
        "made now"
    );
}

#[test]
fn a_page_whose_parent_is_gone_or_in_the_trash_is_rescued_to_the_top_level() {
    for purge in [false, true] {
        let mut ws = fresh();
        let (chapter, scene) = (pid(&ws, "Chapter 1"), pid(&ws, "Scene 1"));
        purged_elsewhere(&mut ws, scene);
        ok(&mut ws, "page.trash", json!({"id": chapter}));
        if purge {
            ok(&mut ws, "page.purge", json!({"id": chapter}));
        }
        let rescue = type_on(&mut ws, scene, "Typed late.");
        assert_eq!(page(&ws, rescue).meta.parent, None, "purged: {purge}");
        let tree = ok(&mut ws, "binder.tree", Value::Null);
        assert_eq!(tree[1]["page"]["id"], json!(rescue), "beside the book");
    }
}

#[test]
fn after_a_lock_a_lost_page_is_rescued_from_its_own_newest_snapshot() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let lost = id_of(&ws, "Scene 1");
    let other = create(&mut ws, "scene", "Scene 2", &chapter);
    let steps = [
        (&lost, "First draft."),
        (&lost, "Second draft."),
        (&other, "Not this one."),
    ];
    for (minute, (id, body)) in (1..).zip(steps) {
        write(&mut ws, id, body);
        let args = json!({"id": id, "label": ""});
        call_at(&mut ws, "snapshot.take", args, at(minute * 60_000)).unwrap();
    }
    let id = pid(&ws, "Scene 1");
    let base = EditableMeta::of(&ws.state.pages[&id].meta);
    let mut loaded = ws.store().loaded();
    loaded.pages.retain(|page| page.id != id);
    loaded.tombstones.push(marker(id));
    let store = MemoryStore::default();
    let mut later = Workspace::open(loaded, me(), "Desktop".to_owned(), store);
    let mut meta = base.clone();
    meta.synopsis = "Typed late.".to_owned();
    let args = json!({"id": id, "meta": meta, "base": base});
    let saved = ok(&mut later, "page.save_details", args);
    let rescue: PageId = serde_json::from_value(saved["moved_to"].clone()).unwrap();
    let rescued = page(&later, rescue);
    assert_eq!(rescued.body, "Second draft.", "the text it last held");
    assert_eq!(rescued.meta.title, "Scene 1 (conflict copy)");
    assert_eq!(rescued.meta.synopsis, "Typed late.", "and what was typed");
}

#[test]
fn each_lost_page_gets_a_rescue_page_of_its_own() {
    let mut ws = fresh();
    let mut rescues = BTreeMap::new();
    for n in 0..=255_u8 {
        let mut bytes = [6; 16];
        bytes[15] = n;
        let text = format!("Text {n}.");
        let rescue = type_on(&mut ws, PageId::from_bytes(bytes), &text);
        assert_eq!(rescues.insert(rescue, text), None, "another page's rescue");
    }
    for (id, text) in rescues {
        assert_eq!(page(&ws, id).body, text, "each text is kept");
    }
}

#[test]
fn a_rescue_page_the_writer_purged_stays_gone_after_a_lock() {
    let mut ws = fresh();
    let lost = PageId::from_bytes([5; 16]);
    let first = type_on(&mut ws, lost, "Once.");
    ok(&mut ws, "page.trash", json!({"id": first}));
    ok(&mut ws, "page.purge", json!({"id": first}));
    let mut later = reopened(&ws);
    let second = type_on(&mut later, lost, "Twice.");
    assert_ne!(second, first, "a new page");
    assert_eq!(page(&later, second).body, "Twice.");
    let loaded = later.store().loaded();
    assert!(loaded.pages.iter().all(|page| page.id != first));
}
