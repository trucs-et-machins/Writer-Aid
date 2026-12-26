//! Which pin gets its label beside it, and on which side: never over another label or another
//! pin's head, never past the stage edge, at most `LABELS_MAX` at once. Pure, so tested.

use super::pin::Spot;
use crate::view::camera::Point;

/// Most labels on the stage at once; the rest are reached through the list.
pub const LABELS_MAX: usize = 40;
/// Label font size in pixels.
const FONT: f64 = 14.0;
/// Width of an average character, as a share of the font size.
const CHAR: f64 = 0.58;
/// Gap between a pin's head and its label, in pixels.
const GAP: f64 = 14.0;
/// Padding inside a label box, in pixels.
const PAD: f64 = 8.0;
/// Height of a label box, in pixels.
const LINE: f64 = 25.0;
/// The head of a pin: its centre sits this far above the tip, in pixels.
const HEAD_UP: f64 = 21.0;
/// Half the width of a pin's head, in pixels.
const HEAD_HALF: f64 = 10.0;

/// Which side of its pin a label sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Reads on from the head.
    Right,
    /// Ends at the head.
    Left,
}

/// A box: left, top, right, bottom, in stage pixels.
type Area = (f64, f64, f64, f64);

/// The side of each pin's label, or `None` where it gets none. Spots marked `first` (the
/// one whose card is open) are placed before the rest.
pub fn sides(spots: &[Spot], size: Point, first: Option<usize>) -> Vec<Option<Side>> {
    let heads: Vec<Area> = spots.iter().map(head).collect();
    let order = first
        .filter(|n| *n < spots.len())
        .into_iter()
        .chain((0..spots.len()).filter(|n| Some(*n) != first));
    let mut chosen = vec![None; spots.len()];
    let mut placed: Vec<Area> = Vec::new();
    for at in order {
        if placed.len() >= LABELS_MAX {
            break;
        }
        let Some(spot) = spots.get(at) else { continue };
        let found = [Side::Right, Side::Left]
            .into_iter()
            .map(|side| (side, boxed(spot, side)))
            .find(|(_, area)| free(*area, size, &heads, at, &placed));
        if let (Some((side, area)), Some(slot)) = (found, chosen.get_mut(at)) {
            placed.push(area);
            *slot = Some(side);
        }
    }
    chosen
}

/// The box of a pin's head, where a label must not cover it.
fn head(spot: &Spot) -> Area {
    let (x, y) = spot.at;
    (
        x - HEAD_HALF,
        y - HEAD_UP - HEAD_HALF,
        x + HEAD_HALF,
        y - HEAD_UP + HEAD_HALF,
    )
}

/// The box a label takes on one side of a pin.
fn boxed(spot: &Spot, side: Side) -> Area {
    let (x, y) = spot.at;
    let chars = f64::from(u32::try_from(spot.text.chars().count()).unwrap_or(u32::MAX));
    let width = chars.mul_add(FONT * CHAR, PAD * 2.0);
    let top = y - HEAD_UP - LINE / 2.0;
    match side {
        Side::Right => (x + GAP, top, x + GAP + width, top + LINE),
        Side::Left => (x - GAP - width, top, x - GAP, top + LINE),
    }
}

/// Whether a label box fits: on the stage, clear of every head and of labels placed.
fn free(area: Area, size: Point, heads: &[Area], at: usize, placed: &[Area]) -> bool {
    let on_stage = area.0 >= 0.0 && area.1 >= 0.0 && area.2 <= size.0 && area.3 <= size.1;
    let clear_of_heads = heads
        .iter()
        .enumerate()
        .all(|(n, head)| n == at || !overlaps(area, *head));
    on_stage && clear_of_heads && placed.iter().all(|other| !overlaps(area, *other))
}

/// Whether two boxes share any area.
const fn overlaps(a: Area, b: Area) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

#[cfg(test)]
mod tests {
    use super::{LABELS_MAX, Side, sides};
    use crate::screens::map::pin::{Look, Spot};

    fn spot(x: f64, y: f64, text: &str) -> Spot {
        Spot {
            id: wa_domain::Id::from_bytes([0; 16]),
            at: (x, y),
            text: text.to_owned(),
            name: text.to_owned(),
            look: Look::default(),
        }
    }

    #[test]
    fn a_lone_pin_gets_its_label_on_the_right() {
        let found = sides(&[spot(200.0, 200.0, "Archive door")], (400.0, 400.0), None);
        assert_eq!(found, vec![Some(Side::Right)]);
    }

    #[test]
    fn a_label_at_the_right_edge_turns_left() {
        let found = sides(&[spot(390.0, 200.0, "Archive door")], (400.0, 400.0), None);
        assert_eq!(found, vec![Some(Side::Left)]);
    }

    #[test]
    fn close_pins_do_not_get_overlapping_labels() {
        let spots = [
            spot(100.0, 100.0, "Maren's boat"),
            spot(104.0, 104.0, "Maren's boat"),
        ];
        let found = sides(&spots, (400.0, 400.0), None);
        assert_eq!(found[0], Some(Side::Right));
        assert_eq!(found[1], None, "the second has no room beside the first");
    }

    #[test]
    fn the_open_pin_is_placed_first() {
        let spots = [
            spot(100.0, 100.0, "A long label"),
            spot(104.0, 104.0, "Another"),
        ];
        let found = sides(&spots, (400.0, 400.0), Some(1));
        assert_eq!(found[1], Some(Side::Right), "the open pin keeps its label");
        assert_eq!(found[0], None);
    }

    #[test]
    fn no_more_than_the_maximum_are_labelled() {
        let spots: Vec<Spot> = (0..(LABELS_MAX + 10))
            .map(|n| {
                spot(
                    f64::from(u32::try_from(n).unwrap_or(0)).mul_add(60.0, 10.0),
                    50.0,
                    "x",
                )
            })
            .collect();
        let found = sides(&spots, (100_000.0, 400.0), None);
        assert!(found.iter().flatten().count() <= LABELS_MAX);
    }
}
