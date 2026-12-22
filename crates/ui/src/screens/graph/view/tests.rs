use wa_api::GraphNode;
use wa_domain::{Behavior, KindKey, PageId};

use super::{Shape, fit_nodes, hit, ink, shape};
use crate::view::camera::Camera;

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

#[test]
fn fitting_shows_every_dot() {
    let nodes = [node(1, "A", -300.0, -50.0), node(2, "B", 500.0, 120.0)];
    let camera = fit_nodes(&nodes, 400.0, 800.0);
    let (w, h) = (400.0 * camera.scale, 800.0 * camera.scale);
    for n in &nodes {
        assert!((n.x - camera.x).abs() < w / 2.0, "x of {}", n.title);
        assert!((n.y - camera.y).abs() < h / 2.0, "y of {}", n.title);
    }
    assert_eq!(
        fit_nodes(&[], 400.0, 800.0),
        Camera::default(),
        "nothing to fit"
    );
}

#[test]
fn the_nearest_dot_within_reach_is_hit() {
    let nodes = [node(1, "A", 0.0, 0.0), node(2, "B", 30.0, 0.0)];
    let camera = Camera::default();
    let stage = (200.0, 200.0);
    assert_eq!(hit(&nodes, camera, stage, (104.0, 100.0), 12.0), Some(0));
    assert_eq!(hit(&nodes, camera, stage, (122.0, 100.0), 12.0), Some(1));
    assert_eq!(hit(&nodes, camera, stage, (100.0, 150.0), 12.0), None);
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
