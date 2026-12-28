//! `snapshot.compare`, `snapshot.bring_back` and `snapshot.undo_bring_back` (ADR 0040).

use serde_json::{Value, json};
use wa_api::ApiError;

use super::cuts::{jar, words};
use super::{NOW, Ws, at, call, call_at, create, fresh, id_of, ok, set_meta, write};

const OLD: &str = "Mara counted the lamps.\n\nThe ferry was late, and nobody said why.\n\nShe bought one ticket and folded it twice.";
const NEW: &str = "Mara counted the lamps.\n\nShe bought two tickets and folded it twice.";

fn take(ws: &mut Ws, page: &Value, label: &str, after: i64) -> Value {
    let args = json!({"id": page, "label": label});
    call_at(ws, "snapshot.take", args, at(after)).unwrap()
}

/// A scene written as `OLD`, kept, then as `NEW`; its id and the snapshot's.
fn revised() -> (Ws, Value, Value) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, OLD);
    let kept = take(&mut ws, &scene, "Draft 1", 0);
    write(&mut ws, &scene, NEW);
    (ws, scene, kept)
}

fn compare(ws: &mut Ws, page: &Value, snapshot: &Value) -> Value {
    ok(
        ws,
        "snapshot.compare",
        json!({"page": page, "snapshot": snapshot}),
    )
}

fn changes(found: &Value) -> Vec<String> {
    let passages = found["text"]["passages"].as_array().unwrap();
    passages.iter().map(|it| it["change"].to_string()).collect()
}

fn body(ws: &mut Ws, page: &Value) -> String {
    let view = ok(ws, "page.get", json!({"id": page}));
    view["page"]["body"].as_str().unwrap().to_owned()
}

fn back(page: &Value, snapshot: &Value, found: &Value, passage: usize) -> Value {
    json!({"page": page, "snapshot": snapshot, "passage": passage, "seen": found["seen"]})
}

#[test]
fn a_snapshot_is_compared_with_the_page_now_and_nothing_is_written() {
    let (mut ws, scene, kept) = revised();
    let writes = ws.store().writes;
    let found = compare(&mut ws, &scene, &kept);
    assert_eq!(changes(&found), ["\"same\"", "\"removed\"", "\"reworded\""]);
    assert_eq!(found["back"], json!([1, 2]));
    assert_eq!(
        (&found["earlier"]["label"], &found["later"]),
        (&json!("Draft 1"), &Value::Null)
    );
    assert_eq!(
        (&found["earlier"]["words"], &found["words"]),
        (&json!(20), &json!(12))
    );
    assert_eq!(
        (&found["title_was"], &found["details_differ"]),
        (&Value::Null, &json!(false))
    );
    assert_eq!(ws.store().writes, writes, "read only");
}

#[test]
fn two_snapshots_are_compared_oldest_first_and_only_read() {
    let (mut ws, scene, first) = revised();
    let second = take(&mut ws, &scene, "Draft 2", 1_000);
    write(&mut ws, &scene, "Something else.");
    let both =
        |snapshot: &Value, with: &Value| json!({"page": scene, "snapshot": snapshot, "with": with});
    let found = ok(&mut ws, "snapshot.compare", both(&second, &first));
    assert_eq!(found["earlier"]["label"], "Draft 1");
    assert_eq!(found["later"]["label"], "Draft 2");
    assert_eq!(found["back"], json!([]));
    assert_eq!(
        found,
        ok(&mut ws, "snapshot.compare", both(&first, &second))
    );
}

#[test]
fn a_new_title_and_other_details_are_named() {
    let (mut ws, scene, kept) = revised();
    set_meta(&mut ws, &scene, "The Ferry", &[], &json!({}));
    let found = compare(&mut ws, &scene, &kept);
    assert_eq!(
        (&found["title"], &found["title_was"]),
        (&json!("The Ferry"), &json!("Scene 1"))
    );
}

#[test]
fn a_paragraph_comes_back_and_the_undo_takes_it_away() {
    let (mut ws, scene, kept) = revised();
    let found = compare(&mut ws, &scene, &kept);
    let pages = ws.state.pages.len();
    let done = ok(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &found, 1),
    );
    assert_eq!(
        body(&mut ws, &scene),
        OLD.replace("one ticket", "two tickets")
    );
    let after = compare(&mut ws, &scene, &kept);
    assert_eq!(changes(&after), ["\"same\"", "\"same\"", "\"reworded\""]);
    ok(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &after, 2),
    );
    assert_eq!(body(&mut ws, &scene), OLD);
    let late = call(&mut ws, "snapshot.undo_bring_back", done["undo"].clone());
    assert_eq!(late, Err(ApiError::Conflict), "the page changed since");
    assert_eq!(body(&mut ws, &scene), OLD);
    write(&mut ws, &scene, done["undo"]["after"].as_str().unwrap());
    ok(&mut ws, "snapshot.undo_bring_back", done["undo"].clone());
    assert_eq!(body(&mut ws, &scene), NEW);
    assert_eq!(ws.state.pages.len(), pages, "no conflict copy");
}

#[test]
fn a_page_changed_since_it_was_shown_is_left_alone() {
    let (mut ws, scene, kept) = revised();
    let found = compare(&mut ws, &scene, &kept);
    write(&mut ws, &scene, "Typed on.");
    let refused = call(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &found, 1),
    );
    assert_eq!(refused, Err(ApiError::Conflict));
    assert_eq!(body(&mut ws, &scene), "Typed on.");
    let same = compare(&mut ws, &scene, &kept);
    let wrong = call(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &same, 99),
    );
    assert!(matches!(wrong, Err(ApiError::Invalid(_))), "{wrong:?}");
}

#[test]
fn a_renamed_page_shown_in_a_link_asks_for_another_look() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let link = format!("[[@{}]]", iris.as_str().unwrap());
    write(&mut ws, &scene, &format!("{link}\n\nThe end."));
    let kept = take(&mut ws, &scene, "Draft 1", 0);
    write(&mut ws, &scene, "Iris\n\nThe end, then.");
    let found = compare(&mut ws, &scene, &kept);
    assert_eq!(changes(&found)[0], "\"same\"", "a link reads as its words");
    set_meta(&mut ws, &iris, "Vesper", &[], &json!({}));
    let refused = call(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &found, 1),
    );
    assert_eq!(refused, Err(ApiError::Conflict));
}

#[test]
fn a_page_in_the_trash_is_compared_but_not_brought_back() {
    let (mut ws, scene, kept) = revised();
    let found = compare(&mut ws, &scene, &kept);
    ok(&mut ws, "page.trash", json!({"id": scene}));
    let trashed = compare(&mut ws, &scene, &kept);
    assert_eq!(
        (&trashed["trashed"], &trashed["back"]),
        (&json!(true), &json!([]))
    );
    let refused = call(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &found, 1),
    );
    assert!(matches!(refused, Err(ApiError::Invalid(_))), "{refused:?}");
    assert!(
        ws.state
            .pages
            .values()
            .any(|page| page.meta.trashed.is_some()),
        "still there"
    );
}

#[test]
fn a_long_rewording_brought_over_is_kept_in_the_jar() {
    let (mut ws, scene, kept) = revised();
    ws.cuts().tick(NOW).unwrap();
    let long = words("gull", 60);
    write(&mut ws, &scene, &format!("{OLD} {long}"));
    let found = compare(&mut ws, &scene, &kept);
    assert_eq!(found["back"], json!([2]));
    let done = ok(
        &mut ws,
        "snapshot.bring_back",
        back(&scene, &kept, &found, 2),
    );
    assert_eq!(body(&mut ws, &scene), OLD);
    assert_eq!(done["saved"]["cut"], "kept");
    assert_eq!(jar(&mut ws).len(), 1, "what it replaced is not lost");
    ok(&mut ws, "snapshot.undo_bring_back", done["undo"].clone());
    assert_eq!(jar(&mut ws).len(), 0, "back on the page");
}

#[test]
fn only_a_snapshot_of_that_page_is_compared() {
    let (mut ws, scene, kept) = revised();
    let other = create(&mut ws, "scene", "Other", &Value::Null);
    let args = json!({"page": other, "snapshot": kept});
    assert_eq!(
        call(&mut ws, "snapshot.compare", args),
        Err(ApiError::NotFound)
    );
    let nowhere = json!({"page": scene, "snapshot": "00000000000000000000000000"});
    assert_eq!(
        call(&mut ws, "snapshot.compare", nowhere),
        Err(ApiError::NotFound)
    );
}
