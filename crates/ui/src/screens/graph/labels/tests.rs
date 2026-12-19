use wa_api::GraphNode;
use wa_domain::{Behavior, KindKey, PageId};

use super::{LABELS_MAX, Side, Sizes, label, labelled};
use crate::screens::graph::view::Camera;

fn node(n: u8, title: &str, x: f64, y: f64) -> GraphNode {
    GraphNode {
        id: PageId::from_bytes([n; 16]),
        title: title.to_owned(),
        kind: KindKey::new("character").unwrap(),
        behavior: Behavior::Bible,
        hop: None,
        degree: 1,
        x,
        y,
    }
}

/// A stage so big no label reaches its edge (and wide: desktop sizes).
const BIG: (f64, f64) = (1e6, 1e6);

fn wide(scale: f64) -> Camera {
    Camera {
        x: 0.0,
        y: 0.0,
        scale,
    }
}

#[test]
fn labels_stay_on_the_stage() {
    let edge = [node(1, "Iris Vantongeren", 180.0, 0.0)];
    let small = (400.0, 300.0);
    assert_eq!(
        labelled(&edge, (wide(1.0), small), Sizes::at(1.0, small.0), None),
        [Some(Side::Left)],
        "no room on the right"
    );
    let out = [node(1, "Iris", 900.0, 0.0)];
    assert_eq!(
        labelled(&out, (wide(1.0), small), Sizes::at(1.0, small.0), None),
        [None],
        "off the stage"
    );
}

#[test]
fn labels_keep_off_dots_and_each_other() {
    let nodes = [
        node(1, "Iris", 0.0, 0.0),
        node(2, "Maren", 12.0, 2.0),
        node(3, "Gullmere", 0.0, 200.0),
    ];
    let (right, left) = (Some(Side::Right), Some(Side::Left));
    assert_eq!(
        labelled(&nodes, (wide(1.0), BIG), Sizes::at(1.0, BIG.0), None),
        [left, right, right],
        "Maren's dot pushes Iris left"
    );
    assert_eq!(
        labelled(&nodes, (wide(0.01), BIG), Sizes::at(0.01, BIG.0), None),
        [right, right, right],
        "zoomed in, room for all"
    );
    let blocked = [
        node(1, "Iris", 0.0, 0.0),
        node(2, "Maren", 0.0, 100.0),
        node(3, "Pell", 30.0, 100.0),
    ];
    assert_eq!(
        labelled(&blocked, (wide(1.0), BIG), Sizes::at(1.0, BIG.0), None),
        [right, left, right],
        "Pell's dot pushes Maren left"
    );
}

#[test]
fn overlapping_labels_are_hidden_and_the_pointed_go_first() {
    let (right, left) = (Some(Side::Right), Some(Side::Left));
    let crowded = [1, 2, 3].map(|n| node(n, "Iris", 0.0, f64::from(n)));
    assert_eq!(
        labelled(&crowded, (wide(1.0), BIG), Sizes::at(1.0, BIG.0), None),
        [right, left, None],
        "a third has no side left"
    );
    let lit = [false, false, true];
    assert_eq!(
        labelled(
            &crowded,
            (wide(1.0), BIG),
            Sizes::at(1.0, BIG.0),
            Some(&lit)
        ),
        [left, None, right],
        "the dot pointed at keeps its label"
    );
    let many: Vec<GraphNode> = (0..200_u8)
        .map(|n| node(n, "X", 0.0, f64::from(n) * 100.0))
        .collect();
    let shown = labelled(&many, (wide(1.0), BIG), Sizes::at(1.0, BIG.0), None)
        .into_iter()
        .flatten()
        .count();
    assert_eq!(shown, LABELS_MAX, "capped");
}

#[test]
fn sizes_follow_the_zoom_within_limits() {
    let desk = Sizes::at(1.0, 1200.0);
    let phone = Sizes::at(1.0, 390.0);
    assert!(
        desk.dot > phone.dot && desk.font > phone.font,
        "desktop is bigger"
    );
    assert!(desk.font >= 14.0, "readable on a desktop: {}", desk.font);
    let close = Sizes::at(0.1, 1200.0);
    let far = Sizes::at(10.0, 1200.0);
    assert!(
        close.font > desk.font && desk.font > far.font,
        "follows the zoom"
    );
    assert!(
        (Sizes::at(1e-6, 1200.0).font - 19.0).abs() < 1e-9,
        "upper limit"
    );
    assert!(
        (Sizes::at(1e6, 1200.0).font - 13.0).abs() < 1e-9,
        "lower limit"
    );
    assert!(
        desk.reach(true) > desk.reach(false),
        "fingers reach further"
    );
}

#[test]
fn long_titles_are_cut() {
    assert_eq!(label("Iris"), "Iris", "short");
    assert_eq!(label("  "), "Untitled", "blank");
    let long = label("The Long Night of the Gullmere Archive");
    assert!(long.ends_with('…') && long.chars().count() <= 22, "{long}");
}
