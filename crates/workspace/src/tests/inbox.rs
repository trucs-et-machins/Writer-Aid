//! `inbox.capture`, `inbox.list` and `inbox.file`.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::PageId;

use super::{at, call, call_at, create, fresh, id_of, ok, pid, titles, write};

#[test]
fn captures_take_their_first_line_and_list_newest_first() {
    let mut ws = fresh();
    let first = ok(
        &mut ws,
        "inbox.capture",
        json!({"text": "fog as memory loss?\nmaybe"}),
    );
    let second = json!({"text": "Maren hums when she lies"});
    call_at(&mut ws, "inbox.capture", second, at(60_000)).unwrap();
    let inbox = ok(&mut ws, "inbox.list", Value::Null);
    let expected = ["Maren hums when she lies", "fog as memory loss?"];
    assert_eq!(titles(&inbox, ""), expected, "newest first");
    assert_eq!(inbox[1]["kind"], "capture", "captures have their own kind");
    let view = ok(&mut ws, "page.get", json!({"id": first}));
    assert_eq!(
        view["page"]["body"], "fog as memory loss?\nmaybe",
        "the body keeps every line"
    );
    let wiki = ok(&mut ws, "wiki.list", Value::Null);
    let in_wiki = wiki
        .as_array()
        .unwrap()
        .iter()
        .any(|group| group["label"] == "Inbox");
    assert!(!in_wiki, "captures stay out of the wiki");
    let blank = call(&mut ws, "inbox.capture", json!({"text": "  \n "}));
    assert!(
        matches!(blank, Err(ApiError::Invalid(_))),
        "a blank capture is refused"
    );
}

#[test]
fn filing_by_append_adds_the_text_and_trashes_the_capture() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Start.");
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "An idea"}));
    let filed = json!({"capture": idea, "target": scene, "mode": "append"});
    assert_eq!(
        ok(&mut ws, "inbox.file", filed),
        Value::Null,
        "filing answers nothing"
    );
    let target = ok(&mut ws, "page.get", json!({"id": scene}));
    assert_eq!(
        target["page"]["body"], "Start.\n\nAn idea",
        "appended after a blank line"
    );
    assert_eq!(
        ok(&mut ws, "inbox.list", Value::Null),
        json!([]),
        "the inbox is empty"
    );
    let empty = create(&mut ws, "note", "Empty", &Value::Null);
    let other = ok(&mut ws, "inbox.capture", json!({"text": "Fresh"}));
    ok(
        &mut ws,
        "inbox.file",
        json!({"capture": other, "target": empty, "mode": "append"}),
    );
    let note = ok(&mut ws, "page.get", json!({"id": empty}));
    assert_eq!(
        note["page"]["body"], "Fresh",
        "an empty page just takes the text"
    );
}

#[test]
fn filing_as_a_child_note_moves_the_capture() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "She hums"}));
    let filed = json!({"capture": idea, "target": iris, "mode": "as_child_note"});
    ok(&mut ws, "inbox.file", filed);
    let view = ok(&mut ws, "page.get", json!({"id": idea}));
    assert_eq!(view["page"]["meta"]["kind"], "note", "now a note");
    assert_eq!(view["page"]["meta"]["parent"], iris, "under the target");
    assert_eq!(view["crumbs"][0]["title"], "Iris", "the crumbs show it");
    assert_eq!(
        ok(&mut ws, "inbox.list", Value::Null),
        json!([]),
        "out of the inbox"
    );
}

#[test]
fn filing_refuses_what_is_not_a_capture() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let idea = ok(&mut ws, "inbox.capture", json!({"text": "An idea"}));
    let cases = [
        json!({"capture": scene, "target": idea, "mode": "append"}),
        json!({"capture": idea, "target": idea, "mode": "append"}),
    ];
    for case in cases {
        let refused = call(&mut ws, "inbox.file", case);
        assert!(
            matches!(refused, Err(ApiError::Invalid(_))),
            "refused: {refused:?}"
        );
    }
    ok(&mut ws, "page.trash", json!({"id": scene}));
    let into_trash = json!({"capture": idea, "target": scene, "mode": "append"});
    let trashed = call(&mut ws, "inbox.file", into_trash);
    assert!(
        matches!(trashed, Err(ApiError::Invalid(_))),
        "the target must be live"
    );
    let unknown = PageId::from_bytes([3; 16]);
    let missing = json!({"capture": idea, "target": unknown, "mode": "append"});
    let answer = call(&mut ws, "inbox.file", missing);
    assert_eq!(answer, Err(ApiError::NotFound), "unknown target");
}

#[test]
fn a_sealed_capture_is_filed_under_its_id_and_time_and_found_by_search() {
    let mut ws = fresh();
    let id = PageId::from_bytes([42; 16]);
    let sealed_at = at(3_600_000);
    let writes = ws.store().writes;
    let filed = ws.file_sealed(id, "Lighthouse idea\nsecond line".to_owned(), sealed_at);
    assert_eq!(filed, Ok(true), "filed");
    assert_eq!(ws.store().writes, writes + 1, "one file written");
    let page = &ws.state.pages[&id];
    assert_eq!(page.meta.created, sealed_at, "created when it was sealed");
    assert_eq!(page.body, "Lighthouse idea\nsecond line", "the exact text");
    let list = ok(&mut ws, "inbox.list", Value::Null);
    assert_eq!(titles(&list, ""), ["Lighthouse idea"], "in the inbox");
    assert_eq!(list[0]["id"], json!(id), "under the given id");
    let query = json!({"query": "lighthouse", "kinds": [], "limit": 10});
    let hits = ok(&mut ws, "search.text", query);
    assert_eq!(hits[0]["page"]["id"], json!(id), "found by search");
}

#[test]
fn a_sealed_capture_never_replaces_a_page_that_was_used() {
    let mut ws = fresh();
    ok(&mut ws, "inbox.capture", json!({"text": "Live one"}));
    ok(&mut ws, "inbox.capture", json!({"text": "Trashed one"}));
    ok(&mut ws, "inbox.capture", json!({"text": "Purged one"}));
    let live = pid(&ws, "Live one");
    let trashed = pid(&ws, "Trashed one");
    let purged = pid(&ws, "Purged one");
    ok(&mut ws, "page.trash", json!({"id": trashed}));
    ok(&mut ws, "page.trash", json!({"id": purged}));
    ok(&mut ws, "page.purge", json!({"id": purged}));
    for id in [live, trashed, purged] {
        let writes = ws.store().writes;
        let answer = ws.file_sealed(id, "Other text".to_owned(), at(9));
        assert_eq!(answer, Ok(false), "{id} was used before");
        assert_eq!(ws.store().writes, writes, "nothing written for {id}");
    }
    assert!(
        ws.state
            .pages
            .values()
            .all(|page| page.body != "Other text"),
        "no page took the text"
    );
}

#[test]
fn a_blank_or_refused_sealed_capture_leaves_memory_unchanged() {
    let mut ws = fresh();
    let id = PageId::from_bytes([43; 16]);
    let blank = ws.file_sealed(id, " \n\t ".to_owned(), at(0));
    assert!(matches!(blank, Err(ApiError::Invalid(_))), "{blank:?}");
    assert!(!ws.state.pages.contains_key(&id), "blank text is not filed");
    ws.store_mut().refuse = true;
    let failed = ws.file_sealed(id, "Lost?".to_owned(), at(0));
    assert!(matches!(failed, Err(ApiError::Storage(_))), "{failed:?}");
    assert!(!ws.state.pages.contains_key(&id), "memory matches the disk");
    assert_eq!(ok(&mut ws, "inbox.list", Value::Null), json!([]));
}
