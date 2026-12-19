use wa_api::GraphNode;
use wa_domain::{Behavior, KindKey, PageId};

use super::{Camera, LABELS_MAX, Shape, Side, ink, label, labelled, shape};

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

/// A stage so big no label reaches its edge.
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
        labelled(&edge, wide(1.0), small),
        [Some(Side::Left)],
        "no room on the right"
    );
    let out = [node(1, "Iris", 900.0, 0.0)];
    assert_eq!(labelled(&out, wide(1.0), small), [None], "off the stage");
}

#[test]
fn fitting_shows_every_dot() {
    let nodes = [node(1, "A", -300.0, -50.0), node(2, "B", 500.0, 120.0)];
    let camera = Camera::fit(&nodes, 400.0, 800.0);
    let (w, h) = (400.0 * camera.scale, 800.0 * camera.scale);
    for n in &nodes {
        assert!((n.x - camera.x).abs() < w / 2.0, "x of {}", n.title);
        assert!((n.y - camera.y).abs() < h / 2.0, "y of {}", n.title);
    }
    assert_eq!(
        Camera::fit(&[], 400.0, 800.0),
        Camera::default(),
        "nothing to fit"
    );
}

#[test]
fn zooming_keeps_the_point_under_the_pointer() {
    let camera = Camera::default();
    let (width, height) = (400.0_f64, 300.0_f64);
    let at = (300.0_f64, 50.0_f64);
    let under = |c: Camera| {
        (
            (at.0 - width / 2.0).mul_add(c.scale, c.x),
            (at.1 - height / 2.0).mul_add(c.scale, c.y),
        )
    };
    let zoomed = camera.zoom(2.0, at, width, height);
    assert!((zoomed.scale - 0.5).abs() < 1e-9, "twice as close");
    let (before, after) = (under(camera), under(zoomed));
    assert!(
        (before.0 - after.0).abs() < 1e-9 && (before.1 - after.1).abs() < 1e-9,
        "fixed point"
    );
    let panned = camera.pan(10.0, -20.0);
    assert_eq!(
        (panned.x, panned.y),
        (-10.0, 20.0),
        "drag moves the view the other way"
    );
}

#[test]
fn labels_keep_off_dots_and_each_other() {
    let nodes = [
        node(1, "Iris", 0.0, 0.0),
        node(2, "Maren", 5.0, 2.0),
        node(3, "Gullmere", 0.0, 200.0),
    ];
    let (right, left) = (Some(Side::Right), Some(Side::Left));
    assert_eq!(
        labelled(&nodes, wide(1.0), BIG),
        [left, right, right],
        "Maren's dot pushes Iris left"
    );
    assert_eq!(
        labelled(&nodes, wide(0.01), BIG),
        [right, right, right],
        "zoomed in, room for all"
    );
    let blocked = [
        node(1, "Iris", 0.0, 0.0),
        node(2, "Maren", 0.0, 100.0),
        node(3, "Pell", 30.0, 100.0),
    ];
    assert_eq!(
        labelled(&blocked, wide(1.0), BIG),
        [right, left, right],
        "Pell's dot pushes Maren left"
    );
    let crowded = [1, 2, 3].map(|n| node(n, "Iris", 0.0, f64::from(n)));
    assert_eq!(
        labelled(&crowded, wide(1.0), BIG),
        [right, left, None],
        "a third has no side left"
    );
    let many: Vec<GraphNode> = (0..200_u8)
        .map(|n| node(n, "X", 0.0, f64::from(n) * 100.0))
        .collect();
    let shown = labelled(&many, wide(1.0), BIG)
        .into_iter()
        .flatten()
        .count();
    assert_eq!(shown, LABELS_MAX, "capped");
}

#[test]
fn long_titles_are_cut() {
    assert_eq!(label("Iris"), "Iris", "short");
    assert_eq!(label("  "), "Untitled", "blank");
    let long = label("The Long Night of the Gullmere Archive");
    assert!(long.ends_with('…') && long.chars().count() <= 22, "{long}");
}

#[test]
fn kinds_have_steady_inks_and_shapes() {
    assert_eq!(ink("scene"), 0, "scene");
    assert_eq!(ink("chapter"), ink("book"), "structure shares an ink");
    assert_ne!(ink("character"), ink("place"), "bible kinds differ");
    assert!([2, 7].contains(&ink("spaceship")), "custom kinds");
    assert_eq!(ink("spaceship"), ink("spaceship"), "steady");
    assert_eq!(
        shape(Behavior::Manuscript),
        Shape::Square,
        "scenes are squares"
    );
    assert_eq!(
        shape(Behavior::Bible),
        Shape::Circle,
        "characters are circles"
    );
}
