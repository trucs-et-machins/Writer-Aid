//! How big dots and labels are at a zoom, and which dots get a label: never two labels over
//! each other, over a dot or past the edge of the stage.

use wa_api::GraphNode;

use crate::view::camera::{Camera, Point};

/// Most labels on screen at once.
pub const LABELS_MAX: usize = 60;
/// Longest label in characters; longer titles are cut with "…".
const LABEL_CHARS: usize = 22;
/// Windows narrower than this (in pixels) are phones: smaller dots and text, a sheet.
pub const COMPACT: f64 = 600.0;
/// Width of an average character, as a share of the font size.
const CHAR: f64 = 0.56;

/// Dot radius and label size in pixels, at one zoom on one stage.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizes {
    /// Radius of a plain dot.
    pub dot: f64,
    /// Label font size.
    pub font: f64,
}

impl Sizes {
    /// The sizes at `scale` (layout units per pixel) in a window `width` pixels wide: they
    /// grow a little as the writer zooms in, within limits; phones stay smaller.
    pub fn at(scale: f64, width: f64) -> Self {
        let zoom = (1.0 / scale.max(1e-6)).powf(0.3);
        if width < COMPACT {
            Self {
                dot: (7.0 * zoom).clamp(6.5, 9.0),
                font: (12.0 * zoom).clamp(11.0, 14.0),
            }
        } else {
            Self {
                dot: (9.5 * zoom).clamp(8.5, 13.0),
                font: (14.5 * zoom).clamp(13.0, 19.0),
            }
        }
    }

    /// How far a pointer may be from a dot's middle and still be on it, in pixels.
    pub fn reach(self, touch: bool) -> f64 {
        if touch {
            self.dot.mul_add(1.5, 10.0)
        } else {
            self.dot + 6.0
        }
    }

    /// Gap between a dot's middle and its label (more for the ringed centre).
    pub fn gap(self, node: &GraphNode) -> f64 {
        if node.hop == Some(0) {
            self.dot.mul_add(1.8, 6.0)
        } else {
            self.dot + 6.0
        }
    }
}

/// The label shown for a title: at most `LABEL_CHARS` characters.
pub fn label(title: &str) -> String {
    let title = title.trim();
    let shown = if title.is_empty() { "Untitled" } else { title };
    if shown.chars().count() <= LABEL_CHARS {
        return shown.to_owned();
    }
    let cut: String = shown.chars().take(LABEL_CHARS - 1).collect();
    format!("{}…", cut.trim_end())
}

/// Which side of its dot a label sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    /// Reads on from the dot.
    Right,
    /// Ends at the dot.
    Left,
}

/// A box: left, top, right, bottom.
type Area = (f64, f64, f64, f64);

/// Where each dot's label goes at this zoom, or `None`.
///
/// Dots marked in `first` (the one pointed at and its neighbours) go first, then the rest
/// in the order given (centre and neighbours first): right of its dot, else left, never over
/// another label or dot, never past the edge of the stage; none once `LABELS_MAX` are placed.
pub fn labelled(
    nodes: &[GraphNode],
    (camera, stage): (Camera, Point),
    sizes: Sizes,
    first: Option<&[bool]>,
) -> Vec<Option<Side>> {
    let scale = camera.scale;
    let (half_w, half_h) = (stage.0 * scale / 2.0, stage.1 * scale / 2.0);
    let edge = (
        camera.x - half_w,
        camera.y - half_h,
        camera.x + half_w,
        camera.y + half_h,
    );
    let dot = (sizes.dot + 1.0) * scale;
    let dots: Vec<Area> = nodes
        .iter()
        .map(|n| (n.x - dot, n.y - dot, n.x + dot, n.y + dot))
        .collect();
    let marked = |n: usize| first.is_some_and(|lit| lit.get(n).copied().unwrap_or(false));
    let order = (0..nodes.len())
        .filter(|n| marked(*n))
        .chain((0..nodes.len()).filter(|n| !marked(*n)));
    let mut chosen = vec![None; nodes.len()];
    let mut placed: Vec<Area> = Vec::new();
    for at in order {
        let Some(node) = nodes.get(at) else { continue };
        if placed.len() >= LABELS_MAX {
            break;
        }
        let free = |area: &Area| {
            let clear_of_dots = dots
                .iter()
                .enumerate()
                .all(|(n, d)| n == at || !overlaps(*area, *d));
            let on_stage =
                edge.0 <= area.0 && area.2 <= edge.2 && edge.1 <= area.1 && area.3 <= edge.3;
            on_stage && clear_of_dots && placed.iter().all(|other| !overlaps(*area, *other))
        };
        let found = [Side::Right, Side::Left]
            .into_iter()
            .map(|side| (side, area(node, side, sizes, scale)))
            .find(|(_, area)| free(area));
        if let (Some((side, area)), Some(slot)) = (found, chosen.get_mut(at)) {
            placed.push(area);
            *slot = Some(side);
        }
    }
    chosen
}

/// The box a dot's label covers on that side, in layout units.
fn area(node: &GraphNode, side: Side, sizes: Sizes, scale: f64) -> Area {
    let chars = f64::from(u32::try_from(label(&node.title).chars().count()).unwrap_or(0));
    let (near, width) = (sizes.gap(node) * scale, chars * sizes.font * CHAR * scale);
    let half = sizes.font * 0.7 * scale;
    let (left, right) = match side {
        Side::Right => (node.x + near, node.x + near + width),
        Side::Left => (node.x - near - width, node.x - near),
    };
    (left, node.y - half, right, node.y + half)
}

const fn overlaps(a: Area, b: Area) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

#[cfg(test)]
mod tests;
