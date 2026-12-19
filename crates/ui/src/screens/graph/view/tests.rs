use wa_api::GraphNode;
use wa_domain::{Behavior, KindKey, PageId};

use super::{Camera, Shape, hit, ink, shape};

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

fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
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
    let stage = (400.0_f64, 300.0_f64);
    let at = (300.0_f64, 50.0_f64);
    let zoomed = camera.zoom(2.0, at, stage.0, stage.1);
    assert!((zoomed.scale - 0.5).abs() < 1e-9, "twice as close");
    assert!(
        close(camera.to_layout(at, stage), zoomed.to_layout(at, stage)),
        "fixed point"
    );
    let panned = camera.pan(10.0, -20.0);
    assert_eq!(
        (panned.x, panned.y),
        (-10.0, 20.0),
        "drag moves the view the other way"
    );
    let far = camera.zoom(1e-9, at, stage.0, stage.1);
    assert!((far.scale - 40.0).abs() < 1e-9, "clamped");
}

#[test]
fn screen_and_layout_points_round_trip() {
    let camera = Camera {
        x: 40.0,
        y: -10.0,
        scale: 0.5,
    };
    let stage = (800.0, 600.0);
    let point = camera.to_screen(100.0, 20.0, stage);
    assert!(close(point, (520.0, 360.0)), "{point:?}");
    assert!(close(camera.to_layout(point, stage), (100.0, 20.0)), "back");
}

#[test]
fn a_panel_opening_does_not_move_the_dots() {
    let camera = Camera {
        x: 5.0,
        y: 5.0,
        scale: 2.0,
    };
    let (wide, narrow) = ((1000.0, 600.0), (640.0, 600.0));
    let moved = camera.resized(wide, narrow);
    let before = camera.to_screen(30.0, 40.0, wide);
    let after = moved.to_screen(30.0, 40.0, narrow);
    assert!(close(before, after), "{before:?} {after:?}");
}

#[test]
fn moving_towards_a_view_ends_there() {
    let from = Camera::default();
    let goal = Camera {
        x: 100.0,
        y: -50.0,
        scale: 0.25,
    };
    assert_eq!(from.towards(goal, 0.0), from, "start");
    assert_eq!(from.towards(goal, 1.0), goal, "end");
    let half = from.towards(goal, 0.5);
    assert!((half.scale - 0.5).abs() < 1e-9, "zoom moves on a log scale");
    assert!((half.x - 50.0).abs() < 1e-9, "halfway");
    assert!(
        (from.on(3.0, 4.0, 0.5).scale - 0.5).abs() < 1e-9,
        "comes closer"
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
