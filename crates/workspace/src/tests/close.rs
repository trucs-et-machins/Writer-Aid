//! `names.close`, and the fix it leads to: a `replace.run` of one spot, undone by `replace.undo`.

use serde_json::{Value, json};

use super::{Ws, create, fresh, id_of, ok, set_meta, write};

/// A new vault with these wiki pages, and "Scene 1" holding `body`.
fn with(pages: &[(&str, &str)], body: &str) -> (Ws, Value) {
    let mut ws = fresh();
    for (kind, title) in pages {
        create(&mut ws, kind, title, &Value::Null);
    }
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, body);
    (ws, scene)
}

fn close(ws: &mut Ws) -> Value {
    ok(ws, "names.close", Value::Null)
}

/// Each word found with the word it should be.
fn words(ws: &mut Ws) -> Vec<(String, String)> {
    let list = close(ws);
    let text = |value: &Value| value.as_str().unwrap().to_owned();
    let names = list["list"].as_array().unwrap().iter();
    names
        .map(|it| (text(&it["found"]), text(&it["name"])))
        .collect()
}

fn pair(found: &str, name: &str) -> (String, String) {
    (found.to_owned(), name.to_owned())
}

/// What the screen sends to fix one spot: exactly these values.
fn fix(ws: &mut Ws, name: &Value, spot: &Value) -> Value {
    let what = json!({"find": name["found"], "with": name["name"],
        "how": {"whole_words": true, "same_case": true}, "root": null, "wiki": false});
    let page = json!({"id": spot["scene"], "seen": spot["seen"],
        "spots": [{"place": "text", "offset": spot["at"]}]});
    ok(ws, "replace.run", json!({"what": what, "pages": [page]}))
}

fn body(ws: &mut Ws, scene: &Value) -> String {
    let page = ok(ws, "page.get", json!({"id": scene}));
    page["page"]["body"].as_str().unwrap().to_owned()
}

/// Fixes every spot, one call each and the list made again, then undoes the last fix.
fn fix_all(ws: &mut Ws, scene: &Value) -> String {
    loop {
        let list = close(ws);
        let Some(name) = list["list"].get(0) else {
            break;
        };
        let before = body(ws, scene);
        let done = fix(ws, name, &name["spots"][0]);
        assert_eq!(
            (&done["pages"], &done["spots"]),
            (&json!(1), &json!(1)),
            "{done}"
        );
        assert_eq!(done["skipped"], json!([]), "nothing skipped");
        let after = body(ws, scene);
        let undone = ok(ws, "replace.undo", json!({"undo": done["undo"]}));
        assert_eq!(undone["pages"], 1, "{undone}");
        assert_eq!(body(ws, scene), before, "undo restores the text");
        let list = close(ws);
        fix(ws, &list["list"][0], &list["list"][0]["spots"][0]);
        assert_eq!(body(ws, scene), after, "the same fix again");
    }
    body(ws, scene)
}

#[test]
fn an_english_slip_is_shown_in_its_sentence() {
    let body = "Rain. Then Thessalie’s lamp went out.\nLater Thessalie left.";
    let (mut ws, scene) = with(&[("character", "Thessaly Brandt")], body);
    let list = close(&mut ws);
    assert_eq!(list["more"], false);
    let name = &list["list"][0];
    assert_eq!(
        (&name["found"], &name["name"], &name["how"]),
        (&json!("Thessalie"), &json!("Thessaly"), &json!("sound"))
    );
    assert_eq!(name["page"]["title"], "Thessaly Brandt");
    let spot = &name["spots"][0];
    assert_eq!(
        (&spot["scene"], &spot["title"]),
        (&scene, &json!("Scene 1"))
    );
    assert_eq!(spot["excerpt"]["found"], "Thessalie");
    assert_eq!(spot["excerpt"]["after"], "’s lamp went out.");
    let fixed = fix_all(&mut ws, &scene);
    assert_eq!(
        fixed,
        "Rain. Then Thessaly’s lamp went out.\nLater Thessaly left."
    );
    assert_eq!(words(&mut ws), [], "nothing left");
}

#[test]
fn a_french_elision_and_lost_accents_are_fixed() {
    let body = "Le rire d’Eloise. Puis l’ami d’Éloise partit avec Eloïse.";
    let (mut ws, scene) = with(&[("character", "Éloïse")], body);
    let found = words(&mut ws);
    assert_eq!(
        found,
        [
            pair("Eloise", "Éloïse"),
            pair("Éloise", "Éloïse"),
            pair("Eloïse", "Éloïse")
        ]
    );
    let fixed = fix_all(&mut ws, &scene);
    assert_eq!(
        fixed,
        "Le rire d’Éloïse. Puis l’ami d’Éloïse partit avec Éloïse."
    );
}

#[test]
fn decomposed_accents_are_fixed_where_they_stand() {
    let body = "Alors Elo\u{308}ise vint, et d’E\u{301}loise aussi.";
    let (mut ws, scene) = with(&[("character", "Éloïse")], body);
    assert_eq!(words(&mut ws).len(), 2);
    let fixed = fix_all(&mut ws, &scene);
    assert_eq!(fixed, "Alors Éloïse vint, et d’Éloïse aussi.");
}

#[test]
fn lost_hyphens_and_apostrophes_are_fixed() {
    let pages = [("place", "Port-Ervel"), ("character", "O’Neill")];
    let body = "They saw Port Ervel at dawn. There ONeill waited.";
    let (mut ws, scene) = with(&pages, body);
    assert_eq!(
        words(&mut ws),
        [pair("Port Ervel", "Port-Ervel"), pair("ONeill", "O’Neill")]
    );
    let fixed = fix_all(&mut ws, &scene);
    assert_eq!(fixed, "They saw Port-Ervel at dawn. There O’Neill waited.");
}

#[test]
fn a_page_changed_since_the_list_is_skipped() {
    let (mut ws, scene) = with(&[("character", "Thessaly")], "Then Thessalie left.");
    let list = close(&mut ws);
    write(&mut ws, &scene, "Then Thessalie left again.");
    let done = fix(&mut ws, &list["list"][0], &list["list"][0]["spots"][0]);
    assert_eq!(done["pages"], 0);
    assert_eq!(done["skipped"][0]["why"], "changed");
    assert_eq!(body(&mut ws, &scene), "Then Thessalie left again.");
}

#[test]
fn trashed_and_renamed_pages_take_effect_at_once() {
    let (mut ws, _scene) = with(&[("character", "Thessaly")], "Then Thessalie left.");
    let page = id_of(&ws, "Thessaly");
    assert_eq!(words(&mut ws).len(), 1);
    set_meta(&mut ws, &page, "Thessalie", &[], &json!({}));
    assert_eq!(words(&mut ws), [], "renamed to the word");
    set_meta(&mut ws, &page, "Marrow", &["Thessaly"], &json!({}));
    assert_eq!(
        words(&mut ws),
        [pair("Thessalie", "Thessaly")],
        "an alias is a name"
    );
    ok(&mut ws, "page.trash", json!({"id": page}));
    assert_eq!(words(&mut ws), [], "trashed");
}

#[test]
fn notes_scene_titles_and_dictionary_words_give_nothing() {
    let (mut ws, scene) = with(&[("note", "Thessaly")], "Then Thessalie left.");
    set_meta(&mut ws, &scene, "Thessaly", &[], &json!({}));
    assert_eq!(words(&mut ws), [], "a note and a scene are not names");
    create(&mut ws, "character", "Thessaly", &Value::Null);
    assert_eq!(words(&mut ws).len(), 1);
    ok(&mut ws, "dictionary.add", json!({"word": "Thessalie"}));
    assert_eq!(words(&mut ws), [], "the writer's word");
}

#[test]
fn only_so_many_places_are_sent_and_it_says_so() {
    let body = "Then Thessalie left. ".repeat(205);
    let (mut ws, _scene) = with(&[("character", "Thessaly")], &body);
    let list = close(&mut ws);
    assert_eq!(list["more"], true);
    assert_eq!(list["list"][0]["spots"].as_array().map(Vec::len), Some(200));
}

#[test]
fn nothing_is_written_by_the_list() {
    let (mut ws, _scene) = with(&[("character", "Thessaly")], "Then Thessalie left.");
    let writes = ws.store().writes;
    close(&mut ws);
    assert_eq!(ws.store().writes, writes);
}
