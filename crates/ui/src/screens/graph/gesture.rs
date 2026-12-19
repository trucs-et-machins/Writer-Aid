//! Pointers on the graph: one finger (or the mouse) drags the view, two pinch it.
//!
//! A press on a dot that does not move is a tap; with the mouse, dragging from a dot draws
//! a link (on a phone, after a long press). Pure, so tested without a browser.

/// Pixels a pointer may move before a press counts as a drag (and opens no page).
const SLOP: f64 = 6.0;

/// What a pointer move asks of the view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gesture {
    /// Move the view by this many pixels.
    Pan(f64, f64),
    /// Zoom by this factor around this pixel, then move by the last two numbers.
    Pinch(f64, (f64, f64), f64, f64),
    /// Draw a link from the pressed dot to this pixel.
    Link(f64, f64),
}

/// What a press amounted to once the last pointer lets go.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Release {
    /// A tap, on this dot or on the empty stage.
    Tap(Option<usize>),
    /// A link drawn from the first dot to the second.
    Link(usize, usize),
}

/// What a press has become so far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Phase {
    /// Down, perhaps moving.
    #[default]
    Down,
    /// A long press showed the dot's card.
    Held,
    /// It draws a link.
    Linking,
    /// Two pointers took part, or one was cancelled: nothing comes of it.
    Spoiled,
}

/// The press in progress: where it began and what it became.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Press {
    /// The dot it began on.
    dot: Option<usize>,
    /// Made with a finger.
    touch: bool,
    /// What it became.
    phase: Phase,
}

/// The pointers pressed on the stage, in stage pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pointers {
    down: Vec<(i32, f64, f64)>,
    travel: f64,
    press: Press,
}

impl Pointers {
    /// A pointer goes down, on a dot or not; the first one starts a new press.
    pub fn press(&mut self, id: i32, (x, y): (f64, f64), dot: Option<usize>, touch: bool) {
        if self.down.is_empty() {
            self.travel = 0.0;
            self.press = Press {
                dot,
                touch,
                phase: Phase::Down,
            };
        } else {
            self.press.phase = Phase::Spoiled;
        }
        self.down.retain(|p| p.0 != id);
        self.down.push((id, x, y));
    }

    /// A long press: the dot whose card to show, while one still pointer rests on it.
    pub fn hold(&mut self) -> Option<usize> {
        let still = self.down.len() == 1 && !self.dragged() && self.press.phase == Phase::Down;
        let dot = self.press.dot.filter(|_| still)?;
        self.press.phase = Phase::Held;
        Some(dot)
    }

    /// A pointer moves: what the view should do, if anything.
    pub fn track(&mut self, id: i32, x: f64, y: f64) -> Option<Gesture> {
        let before = self.middle_and_spread();
        let (_, old_x, old_y) = *self.down.iter().find(|p| p.0 == id)?;
        if let Some(slot) = self.down.iter_mut().find(|p| p.0 == id) {
            *slot = (id, x, y);
        }
        let was_drag = self.dragged();
        self.travel += (x - old_x).hypot(y - old_y);
        if !self.dragged() {
            return None;
        }
        let p = self.press;
        if !was_drag
            && p.dot.is_some()
            && (p.phase == Phase::Held || !p.touch && p.phase == Phase::Down)
        {
            self.press.phase = Phase::Linking;
        }
        match (before, self.middle_and_spread()) {
            (Some((m0, s0)), Some((m1, s1))) if s0 > 0.0 && s1 > 0.0 => {
                Some(Gesture::Pinch(s1 / s0, m1, m1.0 - m0.0, m1.1 - m0.1))
            },
            _ if self.down.len() == 1 && self.linking() => Some(Gesture::Link(x, y)),
            _ if self.down.len() == 1 => Some(Gesture::Pan(x - old_x, y - old_y)),
            _ => None,
        }
    }

    /// A pointer lets go over `over` (the dot under it, if any): what the press amounted
    /// to, once it was the last one and only one pointer took part.
    pub fn release(&mut self, id: i32, over: Option<usize>) -> Option<Release> {
        let known = self.down.iter().any(|p| p.0 == id);
        self.down.retain(|p| p.0 != id);
        if !known || !self.down.is_empty() {
            return None;
        }
        match self.press.phase {
            Phase::Linking => {
                let from = self.press.dot?;
                let to = over.filter(|to| *to != from)?;
                Some(Release::Link(from, to))
            },
            Phase::Down => (!self.dragged()).then_some(Release::Tap(self.press.dot)),
            Phase::Held | Phase::Spoiled => None,
        }
    }

    /// A pointer is cancelled: nothing comes of the press.
    pub fn cancel(&mut self, id: i32) {
        self.down.retain(|p| p.0 != id);
        self.press.phase = Phase::Spoiled;
    }

    /// Whether any pointer is down.
    pub const fn pressed(&self) -> bool {
        !self.down.is_empty()
    }

    /// Whether this press moved far enough to be a drag, not a tap.
    pub fn dragged(&self) -> bool {
        self.travel > SLOP
    }

    /// Whether this press draws a link.
    pub const fn linking(&self) -> bool {
        matches!(self.press.phase, Phase::Linking)
    }

    /// The dot this press began on.
    pub const fn from(&self) -> Option<usize> {
        self.press.dot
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
mod tests;
