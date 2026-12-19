//! Pointers on the graph: one finger (or the mouse) drags the view, two pinch it.
//! Pure, so the arithmetic is tested without a browser.

/// Pixels a pointer may move before a press counts as a drag (and opens no page).
const SLOP: f64 = 6.0;

/// What a pointer move asks of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// Move the view by this many pixels.
    Pan(f64, f64),
    /// Zoom by this factor around this pixel, then move by the last two numbers.
    Pinch(f64, (f64, f64), f64, f64),
}

/// The pointers pressed on the stage, in stage pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointers {
    down: Vec<(i32, f64, f64)>,
    travel: f64,
}

impl Pointers {
    /// A pointer goes down; the first one starts a new press.
    pub fn press(&mut self, id: i32, x: f64, y: f64) {
        if self.down.is_empty() {
            self.travel = 0.0;
        }
        self.down.retain(|p| p.0 != id);
        self.down.push((id, x, y));
    }

    /// A pointer moves: what the view should do, if anything.
    pub fn track(&mut self, id: i32, x: f64, y: f64) -> Option<Gesture> {
        let before = self.middle_and_spread();
        let (_, old_x, old_y) = *self.down.iter().find(|p| p.0 == id)?;
        if let Some(slot) = self.down.iter_mut().find(|p| p.0 == id) {
            *slot = (id, x, y);
        }
        self.travel += (x - old_x).hypot(y - old_y);
        if !self.dragged() {
            return None;
        }
        match (before, self.middle_and_spread()) {
            (Some((m0, s0)), Some((m1, s1))) if s0 > 0.0 && s1 > 0.0 => {
                Some(Gesture::Pinch(s1 / s0, m1, m1.0 - m0.0, m1.1 - m0.1))
            },
            _ if self.down.len() == 1 => Some(Gesture::Pan(x - old_x, y - old_y)),
            _ => None,
        }
    }

    /// A pointer lets go (or is cancelled).
    pub fn release(&mut self, id: i32) {
        self.down.retain(|p| p.0 != id);
    }

    /// Whether this press moved far enough to be a drag, not a tap.
    pub fn dragged(&self) -> bool {
        self.travel > SLOP
    }

    /// With two pointers down: their middle and the distance between them.
    fn middle_and_spread(&self) -> Option<((f64, f64), f64)> {
        let [(_, ax, ay), (_, bx, by)] = self.down.as_slice() else {
            return None;
        };
        Some((((ax + bx) / 2.0, (ay + by) / 2.0), (ax - bx).hypot(ay - by)))
    }
}

#[cfg(test)]
mod tests {
    use super::{Gesture, Pointers};

    #[test]
    fn a_small_wobble_is_still_a_tap() {
        let mut pointers = Pointers::default();
        pointers.press(1, 10.0, 10.0);
        assert_eq!(pointers.track(1, 12.0, 11.0), None, "within the slop");
        assert!(!pointers.dragged(), "a tap");
        assert_eq!(
            pointers.track(1, 22.0, 11.0),
            Some(Gesture::Pan(10.0, 0.0)),
            "a drag"
        );
        assert!(pointers.dragged(), "dragged");
        pointers.release(1);
        pointers.press(1, 0.0, 0.0);
        assert!(!pointers.dragged(), "a new press starts afresh");
    }

    #[test]
    fn two_fingers_pinch() {
        let mut pointers = Pointers::default();
        pointers.press(1, 100.0, 100.0);
        pointers.press(2, 200.0, 100.0);
        let pinch = pointers.track(2, 300.0, 100.0);
        assert_eq!(
            pinch,
            Some(Gesture::Pinch(2.0, (200.0, 100.0), 50.0, 0.0)),
            "spread twice"
        );
        pointers.release(2);
        assert_eq!(
            pointers.track(1, 90.0, 100.0),
            Some(Gesture::Pan(-10.0, 0.0)),
            "back to a drag"
        );
        assert_eq!(pointers.track(9, 0.0, 0.0), None, "unknown pointer");
    }
}
