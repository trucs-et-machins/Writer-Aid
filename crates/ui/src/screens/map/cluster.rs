//! Pins whose tips sit on (nearly) the same spot on screen: the card of one of them says how
//! many share it and steps through them. Pure, so tested.

use wa_domain::PinId;

use crate::view::camera::Point;

/// Pins whose tips are this close on screen, in pixels, share a spot.
pub const NEAR: f64 = 14.0;

/// The pins that share a spot with `open` (itself included), in the order of `pins`.
pub fn sharing(pins: &[(PinId, Point)], open: PinId) -> Vec<PinId> {
    let Some(start) = pins.iter().position(|(id, _)| *id == open) else {
        return Vec::new();
    };
    let mut seen = vec![false; pins.len()];
    let mut todo = Vec::new();
    if let Some(first) = seen.get_mut(start) {
        *first = true;
        todo.push(start);
    }
    while let Some(at) = todo.pop() {
        let Some(&(_, from)) = pins.get(at) else {
            continue;
        };
        for (other, (mark, (_, point))) in seen.iter_mut().zip(pins).enumerate() {
            if !*mark && distance(from, *point) <= NEAR {
                *mark = true;
                todo.push(other);
            }
        }
    }
    pins.iter()
        .zip(seen)
        .filter_map(|((id, _), found)| found.then_some(*id))
        .collect()
}

/// The pin before or after `at` in `group`, wrapping round; none when `at` is not in it.
pub fn step(group: &[PinId], at: PinId, forward: bool) -> Option<PinId> {
    let n = group.len();
    let here = group.iter().position(|id| *id == at)?;
    let next = if forward {
        (here + 1) % n
    } else {
        (here + n - 1) % n
    };
    group.get(next).copied()
}

/// The distance between two stage points, in pixels.
fn distance(a: Point, b: Point) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

#[cfg(test)]
mod tests {
    use wa_domain::{Id, PinId};

    use super::{sharing, step};

    fn pin(byte: u8) -> PinId {
        Id::from_bytes([byte; 16])
    }

    #[test]
    fn pins_within_fourteen_pixels_share_a_spot_even_through_a_chain() {
        let pins = [
            (pin(1), (100.0, 100.0)),
            (pin(2), (110.0, 100.0)),
            (pin(3), (122.0, 100.0)),
            (pin(4), (300.0, 300.0)),
        ];
        assert_eq!(sharing(&pins, pin(1)), vec![pin(1), pin(2), pin(3)]);
        assert_eq!(sharing(&pins, pin(3)), vec![pin(1), pin(2), pin(3)]);
        assert_eq!(sharing(&pins, pin(4)), vec![pin(4)], "a lone pin");
        assert!(sharing(&pins, pin(9)).is_empty(), "not on the map");
    }

    #[test]
    fn stepping_goes_round_the_group_only() {
        let group = [pin(1), pin(2), pin(3)];
        assert_eq!(step(&group, pin(1), true), Some(pin(2)));
        assert_eq!(step(&group, pin(3), true), Some(pin(1)));
        assert_eq!(step(&group, pin(1), false), Some(pin(3)));
        assert_eq!(step(&group, pin(9), true), None);
    }
}
