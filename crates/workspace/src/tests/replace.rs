//! Listing the places of a word and replacing the ticked ones (ADR 0039).

use serde_json::{Value, json};
use wa_domain::{Page, PageId};

use super::marks::mark;
use super::{NOW, Ws, call, create, fresh, id_of, ok, set_meta, write};

/// The call for `find` → `with` in the whole manuscript, whole words, any capitals.
pub(super) fn what(find: &str, with: &str) -> Value {
    json!({"find": find, "with": with, "how": {"whole_words": true, "same_case": false},
        "root": null, "wiki": false})
}

/// The same with the wiki.
pub(super) fn everywhere(find: &str, with: &str) -> Value {
    let mut what = what(find, with);
    what["wiki"] = json!(true);
    what
}

pub(super) fn find(ws: &mut Ws, what: &Value) -> Value {
    ok(ws, "replace.find", json!({"what": what}))
}

/// The answer of a list with every place ticked that is not in doubt.
pub(super) fn ticks(list: &Value) -> Vec<Value> {
    let pages = list["pages"].as_array().unwrap().iter();
    pages
        .map(|page| {
            let spots = page["spots"].as_array().unwrap().iter();
            let sure = spots.filter(|spot| spot["doubt"].is_null());
            let at: Vec<&Value> = sure.map(|spot| &spot["at"]).collect();
            json!({"id": page["page"]["id"], "seen": page["seen"], "spots": at})
        })
        .filter(|page| page["spots"] != json!([]))
        .collect()
}

pub(super) fn run(ws: &mut Ws, what: &Value, pages: &[Value]) -> Value {
    ok(ws, "replace.run", json!({"what": what, "pages": pages}))
}

/// Finds, ticks what is sure, replaces.
pub(super) fn replace(ws: &mut Ws, what: &Value) -> Value {
    let list = find(ws, what);
    run(ws, what, &ticks(&list))
}

pub(super) fn page(ws: &Ws, id: &Value) -> Page {
    let id: PageId = serde_json::from_value(id.clone()).unwrap();
    ws.state.pages[&id].clone()
}

fn found(list: &Value) -> Vec<String> {
    let pages = list["pages"].as_array().unwrap().iter();
    let spots = pages.flat_map(|page| page["spots"].as_array().unwrap());
    spots
        .map(|spot| {
            let excerpt = &spot["excerpt"];
            let part = |key: &str| excerpt[key].as_str().unwrap().to_owned();
            format!("{}<{}>{}", part("before"), part("found"), part("after"))
        })
        .collect()
}

#[test]
fn places_are_shown_in_their_sentence() {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    let id = iris.as_str().unwrap();
    let body = format!(
        "First line.\nd’[[@{id}|Iris Vane]]’s lamp %%check%% near Iris.\n%%ask Iris about [[Iris]]%%\n[[@{id}]]"
    );
    write(&mut ws, &scene, &body);
    let list = find(&mut ws, &what("Iris", "Maeve"));
    assert_eq!(
        found(&list),
        [
            "d’<Iris> Vane’s lamp  near Iris.",
            "d’Iris Vane’s lamp  near <Iris>.",
            "ask <Iris> about Iris",
            "ask Iris about <Iris>",
        ]
    );
    let spots = &list["pages"][0]["spots"];
    assert_eq!(
        (&spots[0]["comment"], &spots[2]["comment"]),
        (&json!(false), &json!(true))
    );
    assert_eq!(spots[0]["hint"], "elision", "d’ before an M");
    assert_eq!(list["pages"][0]["under"], "Chapter 1");
    assert_eq!(list["named"][0]["title"], "Iris", "a page is called that");
    assert_eq!(list["follow"], 1, "one link shows its title");
    replace(&mut ws, &what("Iris", "Maeve"));
    assert_eq!(
        page(&ws, &scene).body,
        format!(
            "First line.\nd’[[@{id}|Maeve Vane]]’s lamp %%check%% near Maeve.\n%%ask Maeve about [[@{id}|Maeve]]%%\n[[@{id}]]"
        )
    );
}

#[test]
fn a_chapter_the_book_and_the_wiki_are_searched_as_asked() {
    let mut ws = fresh();
    let book = id_of(&ws, "My Book");
    let other = create(&mut ws, "chapter", "Chapter 2", &book);
    write(&mut ws, &other, "Iris left.");
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Iris came.");
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "Iris wins.");
    let capture = ok(&mut ws, "inbox.capture", json!({"text": "Iris idea"}));
    let titles = |list: &Value| super::titles(&list["pages"], "page");
    let list = find(&mut ws, &what("iris", "Maeve"));
    assert_eq!(titles(&list), ["Scene 1", "Chapter 2"], "in binder order");
    let list = find(&mut ws, &everywhere("iris", "Maeve"));
    assert_eq!(titles(&list), ["Scene 1", "Chapter 2", "Plan"]);
    let mut one = what("iris", "Maeve");
    one["root"] = id_of(&ws, "Chapter 1");
    assert_eq!(titles(&find(&mut ws, &one)), ["Scene 1"]);
    one["root"] = capture;
    ok(&mut ws, "page.trash", json!({"id": one["root"]}));
    let gone = call(&mut ws, "replace.find", json!({"what": one}));
    assert!(gone.is_err(), "that page is in the trash");
}

#[test]
fn titles_details_and_names_follow_their_own_rules() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    let args = json!({"title": "Iris goes", "status": null, "synopsis": "Iris leaves home.",
        "tags": ["Iris"], "aliases": ["Iris day"], "fields": {}});
    let args = super::seen(&ws, json!({"id": scene, "meta": args}));
    ok(&mut ws, "page.save_details", args);
    let iris = create(&mut ws, "character", "x", &Value::Null);
    let fields = json!({"role": {"type": "text", "value": "Iris keeps the light"}});
    set_meta(&mut ws, &iris, "Iris", &["Iris Vane"], &fields);
    let done = replace(&mut ws, &everywhere("Iris", "Maeve"));
    assert_eq!((&done["pages"], &done["spots"]), (&json!(2), &json!(3)));
    let meta = page(&ws, &scene).meta;
    assert_eq!(meta.title, "Maeve goes");
    assert_eq!(meta.synopsis, "Maeve leaves home.");
    assert_eq!(
        (meta.tags, meta.aliases),
        (vec!["Iris".into()], vec!["Iris day".into()])
    );
    let meta = page(&ws, &iris).meta;
    assert_eq!(meta.title, "Iris", "renaming the page is the way");
    assert_eq!(meta.aliases, ["Iris Vane"]);
    let fields = serde_json::to_string(&meta.fields).unwrap();
    assert!(fields.contains("Maeve keeps the light"), "{fields}");
}

#[test]
fn a_title_that_links_lead_to_starts_unticked() {
    let mut ws = fresh();
    let note = create(&mut ws, "note", "Plan", &Value::Null);
    write(&mut ws, &note, "See [[scene 1]].");
    let list = find(&mut ws, &what("Scene", "Part"));
    assert_eq!(list["pages"][0]["spots"][0]["doubt"], "linked_title");
}

#[test]
fn only_ticked_places_change_and_marks_follow() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Iris ran. Iris hid. Iris slept.");
    mark(&mut ws, &scene, "Iris hid.", "fix");
    mark(&mut ws, &scene, "ran", "cut");
    let what = what("Iris", "Bo");
    let mut pages = ticks(&find(&mut ws, &what));
    pages[0]["spots"].as_array_mut().unwrap().remove(0);
    let before = page(&ws, &scene);
    let done = run(&mut ws, &what, &pages);
    assert_eq!((&done["pages"], &done["spots"]), (&json!(1), &json!(2)));
    let after = page(&ws, &scene);
    assert_eq!(after.body, "Iris ran. Bo hid. Bo slept.");
    let mut spans = ok(&mut ws, "mark.page", json!({"id": scene}));
    let spans = spans.as_array_mut().unwrap();
    spans.sort_by_key(|span| span["from"].as_u64());
    let texts: Vec<&str> = spans
        .iter()
        .map(|span| {
            let at = |key: &str| usize::try_from(span[key].as_u64().unwrap()).unwrap();
            after.body.get(at("from")..at("to")).unwrap()
        })
        .collect();
    assert_eq!(texts, ["ran", "Bo hid."], "on the new words");
    let kept: Vec<_> = ws.state.snapshots.values().cloned().collect();
    assert_eq!(kept.len(), 1);
    assert_eq!((&kept[0].body, &kept[0].meta), (&before.body, &before.meta));
    assert_eq!(kept[0].label, "Before replacing “Iris” with “Bo”");
    ok(&mut ws, "snapshot.restore", json!({"snapshot": kept[0].id}));
    assert_eq!(page(&ws, &scene).body, before.body, "the later way back");
}

#[test]
fn new_words_do_not_count_as_written_today() {
    let mut ws = fresh();
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Iris came.");
    let today = |ws: &mut Ws| ok(ws, "stats.week", json!({"utc_offset_minutes": 0}));
    let before = today(&mut ws);
    replace(&mut ws, &what("Iris", "The keeper of the light"));
    assert_eq!(today(&mut ws), before);
    assert_eq!(page(&ws, &scene).meta.updated, NOW);
}
