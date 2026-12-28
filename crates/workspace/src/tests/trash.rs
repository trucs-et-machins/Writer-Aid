//! `trash.list`, `trash.read`, `trash.restore`, `trash.undo_restore` and a purge's `seen`.

use serde_json::{Value, json};
use wa_api::ApiError;
use wa_domain::{Page, PageId, PageRecord};

use super::{DAY, Ws, at, call, call_at, create, fresh, id_of, ok, pid, seen, titles};

fn listed(ws: &mut Ws) -> Vec<Value> {
    let list = ok(ws, "trash.list", Value::Null);
    list.as_array().unwrap().clone()
}

fn entry(ws: &mut Ws, title: &str) -> Value {
    let found = listed(ws).into_iter().find(|entry| entry["title"] == title);
    found.unwrap()
}

fn write(ws: &mut Ws, id: &Value, body: &str) {
    let args = seen(ws, json!({"id": id, "body": body}));
    ok(ws, "page.save_text", args);
}

fn trash_at(ws: &mut Ws, id: &Value, days: i64) {
    call_at(ws, "page.trash", json!({"id": id}), at(days * DAY)).unwrap();
}

/// Book › Chapter 1 › Scene 1 (trashed two days ago) and Two; the chapter trashed yesterday.
fn chapter_gone() -> (Ws, Value) {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    let two = create(&mut ws, "scene", "Two", &chapter);
    write(
        &mut ws,
        &two,
        "The tide went out. %%check%% [[Iris]] waited.",
    );
    let one = id_of(&ws, "Scene 1");
    trash_at(&mut ws, &one, -2);
    trash_at(&mut ws, &chapter, -1);
    (ws, chapter)
}

#[test]
fn the_list_shows_groups_newest_first_and_where_they_were() {
    let (mut ws, chapter) = chapter_gone();
    let list = json!(listed(&mut ws));
    assert_eq!(titles(&list, ""), ["Chapter 1", "Scene 1"], "newest first");
    let first = &list[0];
    assert_eq!(first["id"], chapter);
    assert_eq!(first["trashed"], at(-DAY).millis());
    assert_eq!(first["with"], 1, "Two comes back with it");
    assert_eq!(first["purges"], 3, "Scene 1 would be deleted with it too");
    assert_eq!(first["words"], 6, "with the words of Two");
    assert_eq!(first["parent"], "here");
    assert_eq!(first["crumbs"][0]["title"], "My Book");
    assert_eq!(first["goes"], "itself");
    let second = &list[1];
    assert_eq!(second["parent"], "trashed", "its chapter is here too");
    assert_eq!(second["goes"], "with_another", "it goes with its chapter");
}

#[test]
fn a_page_is_read_without_restoring_it() {
    let (mut ws, chapter) = chapter_gone();
    let two = id_of(&ws, "Two");
    let label = json!({"id": two, "label": "Older"});
    let snapshot = ok(&mut ws, "snapshot.take", label);
    let writes = ws.store().writes;
    let read = ok(&mut ws, "trash.read", json!({"id": chapter}));
    let below = titles(&read["below"], "");
    assert_eq!(below.len(), 2, "both scenes: {below:?}");
    let two_read = ok(&mut ws, "trash.read", json!({"id": two}));
    let body = "The tide went out. %%check%% Iris waited.";
    assert_eq!(two_read["text"]["body"], body, "comments too");
    assert_eq!(two_read["entry"]["title"], "Two", "a page inside a group");
    assert_eq!(two_read["snapshots"][0]["label"], "Older");
    let old = json!({"id": two, "snapshot": snapshot});
    let old = ok(&mut ws, "trash.read", old);
    assert_eq!(old["text"]["body"], body, "the snapshot");
    let wrong = json!({"id": chapter, "snapshot": snapshot});
    let wrong = call(&mut ws, "trash.read", wrong);
    assert_eq!(wrong, Err(ApiError::NotFound), "another page's snapshot");
    let live = id_of(&ws, "My Book");
    let live = call(&mut ws, "trash.read", json!({"id": live}));
    assert_eq!(live, Err(ApiError::NotFound), "not in the trash");
    assert_eq!(ws.store().writes, writes, "nothing was written");
}

#[test]
fn a_sheet_is_read_in_words_whatever_its_template_says() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let view = ok(&mut ws, "page.get", json!({"id": iris}));
    let key = view["template"]["fields"][0]["key"].clone();
    let label = view["template"]["fields"][0]["label"].clone();
    let id: PageId = serde_json::from_value(iris.clone()).unwrap();
    let mut page = ws.state.page(id).unwrap().clone();
    page.meta.synopsis = "Keeps the light.".to_owned();
    page.meta.fields = serde_json::from_value(json!({
        key.as_str().unwrap(): {"type": "text", "value": "Keeper"}, "zz-old": {"type": "text", "value": "Kept anyway"}
    }))
    .unwrap();
    ws.apply_page(PageRecord::Live(Box::new(page)));
    trash_at(&mut ws, &iris, 0);
    assert_eq!(entry(&mut ws, "Iris")["excerpt"], "Keeps the light.");
    let read = ok(&mut ws, "trash.read", json!({"id": iris}));
    assert_eq!(
        read["text"]["fields"],
        json!([[label, "Keeper"], ["zz-old", "Kept anyway"]])
    );
}

#[test]
fn a_tree_restored_from_the_middle_and_taken_back_is_as_before() {
    let mut ws = fresh();
    let (book, chapter) = (id_of(&ws, "My Book"), id_of(&ws, "Chapter 1"));
    trash_at(&mut ws, &book, -1);
    let before = listed(&mut ws);
    let restored = ok(&mut ws, "trash.restore", json!({"id": chapter}));
    assert_eq!(
        restored["pages"].as_array().unwrap().len(),
        2,
        "and Scene 1"
    );
    assert_eq!(restored["parent"], "trashed");
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    assert_eq!(titles(&tree, "page"), ["Chapter 1"], "on its own");
    let late = create(&mut ws, "scene", "Late", &chapter);
    ok(&mut ws, "trash.undo_restore", json!({"restored": restored}));
    let after = listed(&mut ws);
    assert_eq!(after.len(), before.len(), "one group again");
    assert_eq!(after[0]["trashed"], before[0]["trashed"], "the same time");
    assert_eq!(after[0]["with"], 2);
    let late = ok(&mut ws, "page.get", json!({"id": late}));
    assert_eq!(late["page"]["meta"]["trashed"], Value::Null, "stays");
    let again = ok(&mut ws, "trash.restore", json!({"id": book}));
    assert_eq!(again["pages"].as_array().unwrap().len(), 3);
    let twice = call(&mut ws, "trash.restore", json!({"id": book}));
    assert_eq!(twice, Err(ApiError::NotFound), "no longer in the trash");
}

#[test]
fn a_page_whose_parent_was_deleted_comes_back_on_its_own() {
    let (mut ws, chapter) = chapter_gone();
    let two = id_of(&ws, "Two");
    ok(&mut ws, "trash.restore", json!({"id": two}));
    ok(&mut ws, "page.purge", json!({"id": chapter}));
    trash_at(&mut ws, &two, 0);
    assert_eq!(entry(&mut ws, "Two")["parent"], "gone");
    let restored = ok(&mut ws, "trash.restore", json!({"id": two}));
    assert_eq!(restored["parent"], "gone");
    let tree = ok(&mut ws, "binder.tree", Value::Null);
    assert_eq!(titles(&tree, "page"), ["My Book", "Two"]);
}

#[test]
fn a_deletion_takes_only_what_the_writer_saw() {
    let (mut ws, chapter) = chapter_gone();
    let two = id_of(&ws, "Two");
    let agreed = json!({"id": chapter, "seen": entry(&mut ws, "Chapter 1")["seen"]});
    let gone = ws.store().tombstones.len();
    let mut edited: Page = ws.state.page(pid(&ws, "Two")).unwrap().clone();
    edited.body.push_str(" Another device wrote this.");
    let before = ws.state.page(edited.id).unwrap().clone();
    ws.apply_page(PageRecord::Live(Box::new(edited)));
    let refused = |held: &mut Ws, why: &str| {
        let answer = call(held, "page.purge", agreed.clone());
        assert_eq!(answer, Err(ApiError::Conflict), "{why}");
        assert_eq!(
            held.store().tombstones.len(),
            gone,
            "{why}: nothing deleted"
        );
    };
    refused(&mut ws, "a page below changed");
    ws.apply_page(PageRecord::Live(Box::new(before)));
    ok(&mut ws, "snapshot.take", json!({"id": two, "label": "x"}));
    refused(&mut ws, "a snapshot more");
    ok(&mut ws, "trash.restore", json!({"id": chapter}));
    refused(&mut ws, "restored");
    trash_at(&mut ws, &chapter, 0);
    refused(&mut ws, "trashed again");
    let now = json!({"id": chapter, "seen": entry(&mut ws, "Chapter 1")["seen"]});
    ok(&mut ws, "page.purge", now.clone());
    assert_eq!(listed(&mut ws), Vec::<Value>::new());
    let twice = call(&mut ws, "page.purge", now);
    assert_eq!(twice, Err(ApiError::NotFound), "already deleted");
}

#[test]
fn a_restore_stopped_part_way_leaves_the_rest_in_the_list() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    trash_at(&mut ws, &book, -1);
    let mut first = ws.state.page(pid(&ws, "My Book")).unwrap().clone();
    first.meta.trashed = None;
    ws.apply_page(PageRecord::Live(Box::new(first)));
    let list = json!(listed(&mut ws));
    assert_eq!(titles(&list, ""), ["Chapter 1"], "with its scene");
    assert_eq!(list[0]["with"], 1);
}

#[test]
fn captures_copies_and_the_hidden_dictionary() {
    let mut ws = fresh();
    let capture = ok(&mut ws, "inbox.capture", json!({"text": "A line"}));
    trash_at(&mut ws, &capture, 0);
    let line = entry(&mut ws, "A line");
    assert_eq!(
        (&line["behavior"], &line["parent"]),
        (&json!("capture"), &json!("top"))
    );
    ok(&mut ws, "dictionary.add", json!({"word": "wa"}));
    let hidden = ws.state.pages.values();
    let hidden = hidden.filter(|page| page.meta.kind.as_str() == "dictionary");
    let hidden: Vec<PageId> = hidden.map(|page| page.id).collect();
    ok(&mut ws, "page.trash", json!({"id": hidden[0]}));
    assert_eq!(listed(&mut ws).len(), 1, "not the dictionary");
    let read = call(&mut ws, "trash.read", json!({"id": hidden[0]}));
    assert_eq!(read, Err(ApiError::NotFound));
}
