//! Gliding the camera smoothly from one view to another, one animation frame at a time.

use leptos::prelude::{GetValue, Set, request_animation_frame};

use super::camera::Camera;
use super::stage::Stage;

/// How long a glide takes, in milliseconds.
const GLIDE_MS: f64 = 320.0;

/// One frame of a glide; asks for the next until it ends.
pub fn frame(
    at: Stage,
    mine: u32,
    (from, goal): (Camera, Camera),
    start: f64,
    done: Box<dyn FnOnce()>,
) {
    request_animation_frame(move || {
        if at.glides.try_get_value() != Some(mine) {
            return;
        }
        let t = ((js_sys::Date::now() - start) / GLIDE_MS).min(1.0);
        at.camera.set(from.towards(goal, ease(t)));
        if t < 1.0 {
            frame(at, mine, (from, goal), start, done);
        } else {
            done();
        }
    });
}

/// Slow, fast, slow.
pub fn ease(t: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0f64).mul_add(t, 2.0).powi(3) / 2.0
    }
}

/// Whether the writer asked for less motion.
pub fn still() -> bool {
    web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches())
}

#[cfg(test)]
mod tests {
    use super::ease;

    #[test]
    fn glides_ease_in_and_out() {
        assert!(
            ease(0.0).abs() < 1e-9 && (ease(1.0) - 1.0).abs() < 1e-9,
            "ends"
        );
        assert!((ease(0.5) - 0.5).abs() < 1e-9, "middle");
        assert!(ease(0.1) < 0.1 && ease(0.9) > 0.9, "slow at both ends");
    }
}
