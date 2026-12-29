//! `graph.get`: hops from the centre, the kind filter, neighbours, relationships and the cap.

use serde_json::{Value, json};
use wa_domain::{Extra, PageId, PageRecord, Relation, RelationId};

use super::{NOW, Ws, create, fresh, id_of, ok, pid, write};
use crate::calls::graph::MAX_DOTS;

/// Scene 1 → Iris → Gullmere → The Glass; Maren alone; a trashed page links to Iris.
fn world() -> Ws {
    let mut ws = fresh();
    let iris = create(&mut ws, "character", "Iris", &Value::Null);
    let gullmere = create(&mut ws, "place", "Gullmere", &Value::Null);
    let glass = create(&mut ws, "lore", "The Glass", &Value::Null);
    create(&mut ws, "character", "Maren", &Value::Null);
    let scene = id_of(&ws, "Scene 1");
    write(&mut ws, &scene, "Rain. [[Iris]] waits.");
    write(&mut ws, &iris, "She grew up in [[gullmere]].");
    let to_glass = format!("The [[@{}]] hums.", glass.as_str().unwrap());
    write(&mut ws, &gullmere, &to_glass);
    let cut = create(&mut ws, "note", "Cut", &Value::Null);
    write(&mut ws, &cut, "[[Iris]]");
    ok(&mut ws, "page.trash", json!({"id": cut}));
    ws
}

fn graph(ws: &mut Ws, center: Option<&str>, hops: Option<u8>, hidden: &[&str]) -> Value {
    let center = center.map(|title| pid(ws, title));
    ok(
        ws,
        "graph.get",
        json!({"center": center, "hops": hops, "hidden": hidden}),
    )
}

/// Titles with their hop, in the order given.
fn dots(graph: &Value) -> Vec<(String, Value)> {
    let nodes = graph["nodes"].as_array().unwrap();
    nodes
        .iter()
        .map(|n| (n["title"].as_str().unwrap().to_owned(), n["hop"].clone()))
        .collect()
}

fn titles(graph: &Value) -> Vec<String> {
    dots(graph).into_iter().map(|(title, _)| title).collect()
}

#[test]
fn hops_limit_how_far_the_graph_reaches() {
    let mut ws = world();
    let one = graph(&mut ws, Some("Iris"), Some(1), &[]);
    assert_eq!(
        dots(&one),
        vec![
            ("Iris".to_owned(), json!(0)),
            ("Gullmere".to_owned(), json!(1)),
            ("Scene 1".to_owned(), json!(1))
        ],
        "the centre, then its neighbours"
    );
    let two = graph(&mut ws, Some("Scene 1"), Some(2), &[]);
    assert_eq!(titles(&two), ["Scene 1", "Iris", "Gullmere"], "two hops");
}

#[test]
fn any_distance_around_a_centre_is_the_whole_vault() {
    let mut ws = world();
    let all = graph(&mut ws, Some("Scene 1"), None, &[]);
    let shown = titles(&all);
    assert_eq!(
        shown[..4],
        ["Scene 1", "Iris", "Gullmere", "The Glass"],
        "the centre, then connected pages, nearest first"
    );
    let mut rest = shown[4..].to_vec();
    rest.sort();
    assert_eq!(
        rest,
        ["Chapter 1", "Maren", "My Book"],
        "then the unconnected"
    );
    assert_eq!(dots(&all)[0].1, json!(0), "the centre stays marked");
    assert!(
        dots(&all)[4..].iter().all(|(_, hop)| hop.is_null()),
        "unconnected pages have no hop"
    );
    assert_eq!(all["total"], 7, "total");
}

#[test]
fn without_a_centre_every_page_shows_but_templates_and_the_trash() {
    let mut ws = world();
    let whole = graph(&mut ws, None, Some(1), &[]);
    let mut shown = titles(&whole);
    shown.sort();
    assert_eq!(
        shown,
        [
            "Chapter 1",
            "Gullmere",
            "Iris",
            "Maren",
            "My Book",
            "Scene 1",
            "The Glass"
        ],
        "no templates, no trash"
    );
    assert!(
        whole["nodes"]
            .as_array()
            .unwrap()
            .iter()
            .all(|n| n["hop"].is_null()),
        "no hops"
    );
    assert_eq!(whole["edges"].as_array().unwrap().len(), 3, "three links");
}

#[test]
fn the_kind_filter_hides_kinds_but_never_the_centre() {
    let mut ws = world();
    let found = graph(&mut ws, Some("Iris"), Some(1), &["place", "character"]);
    assert_eq!(
        titles(&found),
        ["Iris", "Scene 1"],
        "Gullmere hidden, Iris kept"
    );
    let kinds: Vec<(&str, u64)> = found["kinds"]
        .as_array()
        .unwrap()
        .iter()
        .map(|k| (k["kind"].as_str().unwrap(), k["count"].as_u64().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        [("scene", 1), ("character", 1), ("place", 1)],
        "chips before the filter"
    );
    assert_eq!(found["total"], 2, "total after the filter");
}

#[test]
fn neighbours_are_marked_and_lines_join_them_to_the_centre() {
    let mut ws = world();
    let (iris, maren) = (pid(&ws, "Iris"), pid(&ws, "Maren"));
    relate(&mut ws, iris, maren);
    let found = graph(&mut ws, Some("Iris"), Some(2), &[]);
    let near: Vec<String> = dots(&found)
        .into_iter()
        .filter(|(_, hop)| hop == &json!(1))
        .map(|(title, _)| title)
        .collect();
    assert_eq!(near, ["Gullmere", "Maren", "Scene 1"], "neighbours");
    let edges = found["edges"].as_array().unwrap();
    let to_centre = edges
        .iter()
        .filter(|e| e["from"] == 0 || e["to"] == 0)
        .count();
    assert_eq!(to_centre, 3, "one line per neighbour");
    let relations = edges.iter().filter(|e| e["relation"] == true).count();
    assert_eq!(relations, 1, "the relationship line");
    let centre = &found["nodes"][0];
    assert_eq!(
        (centre["x"].as_f64(), centre["y"].as_f64()),
        (Some(0.0), Some(0.0)),
        "pinned"
    );
}

#[test]
fn big_vaults_are_capped_most_linked_first() {
    let mut ws = fresh();
    let hub = create(&mut ws, "lore", "Hub", &Value::Null);
    write(&mut ws, &hub, "The centre of things.");
    for n in 0..MAX_DOTS + 20 {
        let note = create(&mut ws, "note", &format!("Note {n}"), &Value::Null);
        write(&mut ws, &note, "See [[Hub]].");
    }
    let found = graph(&mut ws, None, None, &[]);
    assert_eq!(found["nodes"].as_array().unwrap().len(), MAX_DOTS, "capped");
    assert_eq!(
        found["total"],
        MAX_DOTS + 24,
        "notes, hub, book, chapter, scene"
    );
    assert_eq!(found["nodes"][0]["title"], "Hub", "most linked first");
}

#[test]
fn an_unknown_centre_gives_the_whole_vault() {
    let mut ws = world();
    let nowhere = PageId::from_bytes([9; 16]);
    let found = ok(
        &mut ws,
        "graph.get",
        json!({"center": nowhere, "hops": 1, "hidden": []}),
    );
    assert_eq!(found["nodes"].as_array().unwrap().len(), 7, "everything");
}

#[test]
fn a_tagged_page_shows_and_its_conflict_copy_does_not() {
    let mut ws = world();
    let iris = pid(&ws, "Iris");
    let mut version = ws.state.pages[&iris].clone();
    version.meta.tags = vec!["lead".to_owned()];
    ws.apply_page(PageRecord::Live(Box::new(version.clone())));
    let copy = PageId::from_bytes([8; 16]);
    assert!(ws.add_conflict_copy(copy, version, NOW).unwrap(), "added");
    let whole = graph(&mut ws, None, None, &[]);
    let shown: Vec<&Value> = whole["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["id"])
        .collect();
    assert!(shown.contains(&&json!(iris)), "the tagged page");
    assert!(!shown.contains(&&json!(copy)), "its copy");
}

/// Puts a relationship in memory, as sync would.
fn relate(ws: &mut Ws, from: PageId, to: PageId) {
    let relation = Relation {
        id: RelationId::from_bytes([3; 16]),
        from,
        to,
        label: "sister of".to_owned(),
        back: "sister of".to_owned(),
        note: String::new(),
        start: None,
        end: None,
        conflict: false,
        created: NOW,
        updated: NOW,
        extra: Extra::new(),
    };
    ws.state.relations.insert(relation.id, relation);
}
