use super::{Camera, Scales};

const SCALES: Scales = Scales {
    closest: 0.05,
    farthest: 40.0,
};

fn close(a: (f64, f64), b: (f64, f64)) -> bool {
    (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9
}

#[test]
fn zooming_keeps_the_point_under_the_pointer() {
    let camera = Camera::default();
    let stage = (400.0_f64, 300.0_f64);
    let at = (300.0_f64, 50.0_f64);
    let zoomed = camera.zoom(2.0, at, stage, SCALES);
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
    let far = camera.zoom(1e-9, at, stage, SCALES);
    assert!((far.scale - 40.0).abs() < 1e-9, "clamped");
}

#[test]
fn zoom_stops_at_the_given_limits() {
    let camera = Camera::default();
    let limits = Scales {
        closest: 0.5,
        farthest: 2.0,
    };
    let stage = (100.0, 100.0);
    let near = camera.zoom(100.0, (50.0, 50.0), stage, limits);
    assert!((near.scale - 0.5).abs() < 1e-9, "closest limit");
    let out = camera.zoom(0.1, (50.0, 50.0), stage, limits);
    assert!((out.scale - 2.0).abs() < 1e-9, "farthest limit");
}

#[test]
fn fitting_a_box_shows_all_of_it_within_the_limits() {
    let camera = Camera::fit_box(
        (-300.0, -50.0, 500.0, 120.0),
        (200.0, 400.0),
        Scales {
            closest: 0.25,
            farthest: 40.0,
        },
    );
    assert!(
        (camera.x - 100.0).abs() < 1e-9 && (camera.y - 35.0).abs() < 1e-9,
        "middle"
    );
    assert!((camera.scale - 4.0).abs() < 1e-9, "fits the wider side");
    let tiny = Camera::fit_box((0.0, 0.0, 1.0, 1.0), (200.0, 400.0), SCALES);
    assert!(
        (tiny.scale - SCALES.closest).abs() < 1e-9,
        "held at the closest"
    );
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
