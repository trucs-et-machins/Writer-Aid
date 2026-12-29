//! Taking an added paragraph out of the page again through `snapshot.bring_back`.

use serde_json::{Value, json};
use wa_api::ApiError;

use super::cuts::{jar, words};
use super::{NOW, Ws, at, call, call_at, fresh, id_of, ok, write};

const A: &str = "Mara counted the lamps one by one.";
const B: &str = "The ferry was late, and nobody said why.";
const NEW: &str = "A gull sat on the rail and watched her.";

/// A scene kept as `old` in a snapshot and then written as `new`; its id and the snapshot's.
fn revised(old: &str, new: &str) -> (Ws, Value, Value) {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, old);
    let args = json!({"id": scene, "label": "Draft 1"});
    let kept = call_at(&mut ws, "snapshot.take", args, at(0)).unwrap();
    write(&mut ws, &scene, new);
    (ws, scene, kept)
}

fn compare(ws: &mut Ws, page: &Value, snapshot: &Value) -> Value {
    let args = json!({"page": page, "snapshot": snapshot});
    ok(ws, "snapshot.compare", args)
}

fn body(ws: &mut Ws, page: &Value) -> String {
    let view = ok(ws, "page.get", json!({"id": page}));
    view["page"]["body"].as_str().unwrap().to_owned()
}

fn request(page: &Value, snapshot: &Value, found: &Value, passage: &Value) -> Value {
    json!({"page": page, "snapshot": snapshot, "passage": passage, "seen": found["seen"]})
}

/// The passages marked added that the screen can take out.
fn added(found: &Value) -> Vec<Value> {
    let passages = found["text"]["passages"].as_array().unwrap();
    let offered = found["back"].as_array().unwrap().iter();
    let is = |at: &&Value| passages[at.as_u64().unwrap() as usize]["change"] == "added";
    offered.filter(is).cloned().collect()
}

/// Takes out the only added passage of `new` and expects `left`; the undo gives `new` again.
fn takes_out(old: &str, new: &str, left: &str) {
    let (mut ws, scene, kept) = revised(old, new);
    let found = compare(&mut ws, &scene, &kept);
    let offered = added(&found);
    assert_eq!(offered.len(), 1, "{new:?}: {found}");
    let pages = ws.state.pages.len();
    let args = request(&scene, &kept, &found, &offered[0]);
    let done = ok(&mut ws, "snapshot.bring_back", args);
    assert_eq!(body(&mut ws, &scene), left, "from {new:?}");
    ok(&mut ws, "snapshot.undo_bring_back", done["undo"].clone());
    assert_eq!(body(&mut ws, &scene), new, "undone");
    assert_eq!(ws.state.pages.len(), pages, "no conflict copy");
}

#[test]
fn an_added_paragraph_in_the_middle_goes_and_comes_back_with_undo() {
    let old = format!("{A}\n\n{B}");
    takes_out(&old, &format!("{A}\n\n{NEW}\n\n{B}"), &old);
    let tight = format!("{A}\n{B}");
    takes_out(&tight, &format!("{A}\n{NEW}\n{B}"), &tight);
}

#[test]
fn the_first_and_the_last_paragraph_go_without_leaving_blank_lines() {
    takes_out(A, &format!("{NEW}\n\n{A}"), A);
    takes_out(A, &format!("{A}\n\n{NEW}"), A);
    takes_out(
        &format!("{A}\n"),
        &format!("{A}\n\n{NEW}\n"),
        &format!("{A}\n"),
    );
    takes_out("", NEW, "");
}

#[test]
fn the_wider_gap_and_the_next_indent_are_kept() {
    let new = format!("{A}\n{NEW}\n\n\u{2003}{B}");
    takes_out(
        &format!("{A}\n\n\u{2003}{B}"),
        &new,
        &format!("{A}\n\n\u{2003}{B}"),
    );
    let windows = format!("{A}\r\n\r\n{NEW}\r\n\r\n{B}\r\n");
    let left = format!("{A}\r\n\r\n{B}\r\n");
    takes_out(&left, &windows, &left);
}

#[test]
fn only_the_copy_that_was_added_of_a_repeated_paragraph_goes() {
    let old = format!("{B}\n\n{A}\n\n{B}");
    let new = format!("{B}\n\n{A}\n\n{B}\n\n{B}");
    takes_out(&old, &new, &old);
    takes_out(A, &format!("{A}\n\n{A}"), A);
}

#[test]
fn scene_breaks_headings_links_and_comments_go_whole() {
    let old = format!("{A}\n\n{B}");
    for part in [
        "* * *",
        "## A new morning on the quay",
        "> [[Iris|She]] waited by the *old* crane.",
        "%% cut this later,\n\nmaybe %%",
        "The rope creaked. %% why? %%",
    ] {
        takes_out(&old, &format!("{A}\n\n{part}\n\n{B}"), &old);
    }
}

#[test]
fn comments_that_could_change_what_follows_are_left_alone() {
    let old = format!("{A}\n\n{B}");
    for new in [
        format!("{A}\n\n%% {NEW}\n\n{B}"),
        format!("{A}\n\n```\n{NEW}\n```\n\n{B}"),
    ] {
        let (mut ws, scene, kept) = revised(&old, &new);
        let found = compare(&mut ws, &scene, &kept);
        for at in added(&found) {
            let span = &found["text"]["passages"][at.as_u64().unwrap() as usize]["now"];
            let from = span["start"].as_u64().unwrap() as usize;
            let part = &new[from..span["end"].as_u64().unwrap() as usize];
            assert!(!part.contains("%%") && !part.contains("```"), "{part:?}");
        }
    }
}

#[test]
fn a_page_changed_since_it_was_shown_loses_nothing() {
    let (mut ws, scene, kept) = revised(A, &format!("{A}\n\n{NEW}"));
    let found = compare(&mut ws, &scene, &kept);
    let offered = added(&found);
    let typed = format!("{A}\n\n{NEW}\n\n{B}");
    write(&mut ws, &scene, &typed);
    let args = request(&scene, &kept, &found, &offered[0]);
    let refused = call(&mut ws, "snapshot.bring_back", args);
    assert_eq!(refused, Err(ApiError::Conflict));
    assert_eq!(body(&mut ws, &scene), typed);
}

#[test]
fn a_long_paragraph_taken_out_is_kept_in_cuts() {
    let long = words("gull", 60);
    let (mut ws, scene, kept) = revised(A, &format!("{A}\n\n{long}"));
    ws.cuts().tick(NOW).unwrap();
    let found = compare(&mut ws, &scene, &kept);
    let args = request(&scene, &kept, &found, &added(&found)[0]);
    let done = ok(&mut ws, "snapshot.bring_back", args);
    assert_eq!(body(&mut ws, &scene), A);
    assert_eq!(done["saved"]["cut"], "kept");
    assert_eq!(jar(&mut ws).len(), 1);
    ok(&mut ws, "snapshot.undo_bring_back", done["undo"].clone());
    assert_eq!(jar(&mut ws).len(), 0, "back on the page");
}
