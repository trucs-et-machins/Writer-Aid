//! `wiki.table`: hidden pages stay hidden, and a scene counts only where a name really stands.

use serde_json::{Value, json};

use crate::tests::{create, fresh, id_of, ok, write};

#[test]
fn the_dictionary_and_the_calendar_never_show_as_rows() {
    let mut ws = fresh();
    ok(&mut ws, "dictionary.add", json!({"word": "Iris"}));
    let calendar = json!({"months": [{"name": "Thaw", "days": 30}]});
    ok(&mut ws, "calendar.set", json!({"calendar": calendar}));
    for kind in ["dictionary", "calendar"] {
        let table = ok(&mut ws, "wiki.table", json!({"kind": kind}));
        assert_eq!(table["rows"], json!([]), "{kind}");
    }
}

#[test]
fn a_scene_counts_where_the_whole_name_stands_whatever_marks_it_ends_with() {
    let cases = [
        ("Wick Harbour", "Wick Harbour was quiet.", 1),
        (
            "Wick Harbour",
            "The harbour at Wick: Harbour, then Wick.",
            0,
        ),
        ("Tom Jr.", "Then Tom Jr. left.", 1),
        ("Tom Jr.", "Tom and Jr left.", 0),
        ("Iris", "Irises.", 0),
    ];
    for (name, body, scenes) in cases {
        let mut ws = fresh();
        create(&mut ws, "character", name, &Value::Null);
        let scene = id_of(&ws, "Scene 1");
        write(&mut ws, &scene, body);
        let table = ok(&mut ws, "wiki.table", json!({"kind": "character"}));
        assert_eq!(table["rows"][0]["scenes"], scenes, "{name}: {body}");
    }
}
