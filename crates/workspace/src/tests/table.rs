//! `wiki.table`: rows of one kind with their sheet values and scene counts.

use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::{create, fresh, id_of, ok, set_meta, write};

/// Maren (41, alias "the keeper"), Iris and a trashed Anselm; two scenes and a note.
fn world() -> super::Ws {
    let mut ws = fresh();
    let maren = create(&mut ws, "character", "Maren", &Value::Null);
    set_meta(
        &mut ws,
        &maren,
        "Maren",
        &["the keeper"],
        &json!({"age": {"type": "number", "value": 41}}),
    );
    create(&mut ws, "character", "Iris", &Value::Null);
    let ghost = create(&mut ws, "character", "Anselm", &Value::Null);
    ok(&mut ws, "page.trash", json!({"id": ghost}));
    let one = id_of(&ws, "Scene 1");
    let chapter = id_of(&ws, "Chapter 1");
    let id = maren.as_str().unwrap();
    write(
        &mut ws,
        &one,
        &format!("[[@{id}]] waits. Iris-like, not Iris."),
    );
    let two = create(&mut ws, "scene", "Scene 2", &chapter);
    write(&mut ws, &two, "The keeper's lamp. Marena hums.");
    let note = create(&mut ws, "note", "Ideas", &Value::Null);
    write(
        &mut ws,
        &note,
        "Iris and Maren, in a note: not the manuscript.",
    );
    ws
}

#[test]
fn rows_carry_fields_trash_and_scene_counts() {
    let mut ws = world();
    let table = ok(&mut ws, "wiki.table", json!({"kind": "character"}));
    let rows = table["rows"].as_array().unwrap();
    let shown: Vec<(&str, u64, bool)> = rows
        .iter()
        .map(|row| {
            (
                row["meta"]["title"].as_str().unwrap(),
                row["scenes"].as_u64().unwrap(),
                row["trashed"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        shown,
        [("Anselm", 0, true), ("Iris", 1, false), ("Maren", 2, false)],
        "by title, trash included; a link, an alias, a whole word"
    );
    assert_eq!(
        rows[2]["meta"]["fields"]["age"]["value"], 41,
        "sheet values"
    );
    let keys: Vec<&str> = table["fields"]
        .as_array()
        .unwrap()
        .iter()
        .map(|field| field["key"].as_str().unwrap())
        .collect();
    assert!(keys.starts_with(&["role", "age"]), "{keys:?}");
    let hidden = ok(&mut ws, "wiki.table", json!({"kind": "dictionary"}));
    assert_eq!(hidden["rows"], json!([]), "hidden kinds have no rows");
}

#[test]
fn a_thousand_pages_over_a_long_manuscript_answer_quickly() {
    let mut ws = fresh();
    let chapter = id_of(&ws, "Chapter 1");
    for n in 0..1000 {
        create(
            &mut ws,
            "character",
            &format!("Wick{n} Harbour"),
            &Value::Null,
        );
    }
    let line = "The tide came in over the flats and the glass remembered every face. ";
    for n in 0..150 {
        let scene = create(&mut ws, "scene", &format!("S{n}"), &chapter);
        let body = format!("{}Wick{n} Harbour waved.\n", line.repeat(40));
        write(&mut ws, &scene, &body);
    }
    let started = Instant::now();
    let table = ok(&mut ws, "wiki.table", json!({"kind": "character"}));
    let took = started.elapsed();
    let rows = table["rows"].as_array().unwrap();
    assert_eq!(rows.len(), 1000);
    let named = rows.iter().filter(|row| row["scenes"] == 1).count();
    assert_eq!(named, 150, "one scene each for the first 150");
    assert!(took < Duration::from_secs(5), "wiki.table in {took:?}");
}

#[cfg(feature = "demo")]
#[test]
fn scene_counts_agree_with_appearances_in_the_demo() {
    let mut ws = crate::Workspace::demo(crate::MemoryStore::default(), super::NOW).unwrap();
    for kind in ["character", "place", "lore", "note"] {
        let table = ok(&mut ws, "wiki.table", json!({"kind": kind}));
        for row in table["rows"].as_array().unwrap() {
            if row["trashed"] == true {
                continue;
            }
            let found = ok(&mut ws, "page.appearances", json!({"id": row["id"]}));
            let title = &row["meta"]["title"];
            assert_eq!(
                row["scenes"].as_u64(),
                found
                    .as_array()
                    .and_then(|list| u64::try_from(list.len()).ok()),
                "{kind} {title}"
            );
        }
    }
}
