//! Zooming with a wheel or a touchpad: pure, so tested without a browser.
//!
//! A touchpad pinch arrives as a wheel event with Ctrl held (Chromium, Firefox, recent
//! `WebKitGTK`) or as the `WebKit` events `gesturestart` / `gesturechange` / `gestureend`. Over the stage
//! every one of them zooms the graph and is prevented, so the app itself never zooms.

/// The events the stage takes over (its listeners are not passive).
pub const TAKEN: [&str; 4] = ["wheel", "gesturestart", "gesturechange", "gestureend"];

/// Pixels in a wheel "line" (`deltaMode` 1).
const LINE: f64 = 16.0;
/// Zoom per wheel pixel: a pinch sends small steps, a mouse wheel large ones.
const RATE: (f64, f64) = (0.012, 0.0018);
/// Most one event may zoom, in or out.
const STEP: f64 = 1.6;

/// A wheel event, as read from the browser.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// `deltaY`: positive scrolls down (zooms out).
    pub dy: f64,
    /// `deltaMode`: 0 pixels, 1 lines, 2 pages.
    pub mode: u32,
    /// Ctrl (or ⌘) held: a touchpad pinch, or a deliberate zoom.
    pub ctrl: bool,
}

/// What the stage does with an event.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Answer {
    /// Zoom by this factor around the pointer (1: none).
    pub factor: f64,
    /// Stop the browser's own handling (scrolling or zooming the whole app).
    pub prevent: bool,
}

/// The answer to a wheel event over the stage, `page` pixels high.
pub fn wheel(event: Wheel, page: f64) -> Answer {
    let pixels = match event.mode {
        1 => event.dy * LINE,
        2 => event.dy * page,
        _ => event.dy,
    };
    let rate = if event.ctrl { RATE.0 } else { RATE.1 };
    Answer {
        factor: (-pixels * rate).exp().clamp(1.0 / STEP, STEP),
        prevent: true,
    }
}

/// A `WebKit` pinch in progress: its `scale` is counted from the start of the gesture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pinch {
    last: f64,
}

impl Default for Pinch {
    fn default() -> Self {
        Self { last: 1.0 }
    }
}

impl Pinch {
    /// `gesturestart`: a new pinch begins.
    pub const fn start(&mut self) -> Answer {
        self.last = 1.0;
        Answer {
            factor: 1.0,
            prevent: true,
        }
    }

    /// `gesturechange` with its `scale`: the zoom since the last change.
    pub fn change(&mut self, scale: f64) -> Answer {
        let factor = if scale > 0.0 && self.last > 0.0 {
            (scale / self.last).clamp(1.0 / STEP, STEP)
        } else {
            1.0
        };
        if scale > 0.0 {
            self.last = scale;
        }
        Answer {
            factor,
            prevent: true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Pinch, TAKEN, Wheel, wheel};

    #[test]
    fn a_touchpad_pinch_zooms_the_stage_and_is_prevented() {
        let spread = wheel(
            Wheel {
                dy: -10.0,
                mode: 0,
                ctrl: true,
            },
            800.0,
        );
        assert!(spread.prevent, "the app does not zoom");
        assert!(spread.factor > 1.1, "the graph zooms in: {}", spread.factor);
        let squeeze = wheel(
            Wheel {
                dy: 10.0,
                mode: 0,
                ctrl: true,
            },
            800.0,
        );
        assert!(squeeze.prevent && squeeze.factor < 1.0, "and out");
        assert!(
            TAKEN.contains(&"wheel") && TAKEN.contains(&"gesturechange"),
            "taken"
        );
    }

    #[test]
    fn a_mouse_wheel_zooms_gently_and_never_jumps() {
        let notch = wheel(
            Wheel {
                dy: 100.0,
                mode: 0,
                ctrl: false,
            },
            800.0,
        );
        assert!(notch.prevent, "the pane does not scroll");
        assert!(notch.factor > 0.7 && notch.factor < 1.0, "{}", notch.factor);
        let lines = wheel(
            Wheel {
                dy: 3.0,
                mode: 1,
                ctrl: false,
            },
            800.0,
        );
        assert!(lines.factor < 1.0, "lines count as pixels");
        let page = wheel(
            Wheel {
                dy: -1.0,
                mode: 2,
                ctrl: true,
            },
            800.0,
        );
        assert!((page.factor - 1.6).abs() < 1e-9, "clamped");
    }

    #[test]
    fn webkit_pinches_zoom_by_the_change() {
        let mut pinch = Pinch::default();
        assert!(pinch.start().prevent, "start is prevented");
        assert!(
            (pinch.change(1.25).factor - 1.25).abs() < 1e-9,
            "first step"
        );
        assert!(
            (pinch.change(1.5).factor - 1.2).abs() < 1e-9,
            "since the last"
        );
        assert!(
            (pinch.change(0.0).factor - 1.0).abs() < 1e-9,
            "nonsense ignored"
        );
        let _restart = pinch.start();
        assert!((pinch.change(0.5).factor - 0.625).abs() < 1e-9, "clamped");
    }
}
