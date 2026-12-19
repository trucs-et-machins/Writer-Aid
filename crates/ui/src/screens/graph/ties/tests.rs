use wa_api::{GraphEdge, GraphNode, RelationDraft, RelationGroup, RelationRow};
use wa_domain::{Behavior, KindKey, PageId, RelationId};

use super::{line_text, lines, link_form, roles, ties};

fn id(n: u8) -> PageId {
    PageId::from_bytes([n; 16])
}

fn node(n: u8, title: &str) -> GraphNode {
    GraphNode {
        id: id(n),
        title: title.to_owned(),
        kind: KindKey::new("character").unwrap(),
        behavior: Behavior::Bible,
        hop: None,
        degree: 1,
        x: 0.0,
        y: 0.0,
    }
}

fn row(rel: u8, from: u8, to: u8, label: &str, back: &str) -> RelationRow {
    RelationRow {
        id: RelationId::from_bytes([rel; 16]),
        other: id(to),
        title: String::new(),
        kind: None,
        role: String::new(),
        conflict: false,
        draft: RelationDraft {
            from: Some(id(from)),
            to: Some(id(to)),
            label: label.to_owned(),
            back: back.to_owned(),
            ..RelationDraft::default()
        },
    }
}

fn group(page: u8, rows: Vec<RelationRow>) -> RelationGroup {
    RelationGroup {
        page: id(page),
        title: String::new(),
        kind: KindKey::new("character").unwrap(),
        rows,
    }
}

#[test]
fn relationships_name_lines_and_cards() {
    let mentor = row(7, 2, 1, "mentor of", "student of");
    let found = ties(&[group(1, vec![mentor.clone()]), group(2, vec![mentor])]);
    assert_eq!(found.len(), 1, "each relationship once");
    assert_eq!(roles(&found, id(2), id(1)), ["mentor of"], "from Maren");
    assert_eq!(roles(&found, id(1), id(2)), ["student of"], "from Iris");
    let (iris, maren, pell) = (node(1, "Iris"), node(2, "Maren"), node(3, "Pell"));
    assert_eq!(line_text(&found, &maren, &iris), "Maren: mentor of Iris");
    assert_eq!(line_text(&found, &iris, &pell), "link", "a plain link");
}

#[test]
fn a_new_relationship_draws_its_line_at_once() {
    let nodes = [node(1, "Iris"), node(2, "Maren"), node(3, "Pell")];
    let base = [GraphEdge {
        from: 0,
        to: 1,
        relation: false,
    }];
    assert_eq!(lines(&nodes, &base, &[]), base, "nothing new");
    let found = ties(&[group(
        1,
        vec![
            row(1, 1, 2, "a", "b"),
            row(2, 3, 1, "c", "d"),
            row(3, 1, 9, "e", "f"),
        ],
    )]);
    let drawn = lines(&nodes, &base, &found);
    assert_eq!(
        drawn.len(),
        2,
        "one new line; a page off the graph draws none"
    );
    assert!(drawn.iter().all(|e| e.relation), "both are relationships");
    assert!(
        drawn.iter().any(|e| (e.from, e.to) == (0, 2)),
        "Iris to Pell: {drawn:?}"
    );
}

#[test]
fn a_link_drawn_on_the_graph_opens_the_dialog_with_both_pages() {
    let form = link_form(id(1), id(2)).unwrap();
    assert_eq!((form.page, form.other), (Some(id(1)), Some(id(2))), "both");
    assert_eq!(form.id, None, "a new relationship");
    assert_eq!(
        form.problem(),
        Some("Say how they relate, both ways."),
        "asks how"
    );
    assert!(link_form(id(1), id(1)).is_none(), "not to itself");
}
