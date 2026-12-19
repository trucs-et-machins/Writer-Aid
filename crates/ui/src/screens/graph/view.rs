//! Pure parts of the graph screen: what part of the layout is on screen, which dots get a
//! label, and the ink and shape of each kind.

use wa_api::GraphNode;
use wa_domain::{Behavior, builtin};

/// Room kept around the dots when fitting, in pixels (labels hang to the right).
const MARGIN: f64 = 28.0;
/// Extra room on the right for labels, in pixels.
const LABEL_ROOM: f64 = 72.0;
/// Closest and farthest zoom, in layout units per pixel.
const SCALES: (f64, f64) = (0.05, 40.0);
/// Most labels on screen at once.
pub const LABELS_MAX: usize = 60;
/// Label font size in pixels, and the width of an average character at that size.
const FONT: (f64, f64) = (12.0, 6.6);
/// Gap between a dot's middle and its label, in pixels.
const LABEL_GAP: f64 = 11.0;
/// The same for the centre, clear of its ring.
const CENTRE_GAP: f64 = 18.0;
/// Half the room a dot takes, in pixels; labels keep off it.
const DOT_ROOM: f64 = 8.0;
/// Longest label in characters; longer titles are cut with "…".
const LABEL_CHARS: usize = 22;

/// The part of the layout on screen: its middle, and layout units per pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    /// Middle, horizontally.
    pub x: f64,
    /// Middle, vertically.
    pub y: f64,
    /// Layout units per screen pixel.
    pub scale: f64,
}

impl Default for Camera {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            scale: 1.0,
        }
    }
}

impl Camera {
    /// Every dot on a `width` × `height` pixel stage.
    pub fn fit(nodes: &[GraphNode], width: f64, height: f64) -> Self {
        let bounds = nodes
            .iter()
            .fold(None, |found: Option<(f64, f64, f64, f64)>, n| {
                Some(found.map_or((n.x, n.y, n.x, n.y), |(a, b, c, d)| {
                    (a.min(n.x), b.min(n.y), c.max(n.x), d.max(n.y))
                }))
            });
        let Some((left, top, right, bottom)) = bounds else {
            return Self::default();
        };
        let room_x = (-2.0_f64).mul_add(MARGIN, width - LABEL_ROOM).max(40.0);
        let room_y = (-2.0_f64).mul_add(MARGIN, height).max(40.0);
        let scale = ((right - left) / room_x).max((bottom - top) / room_y);
        let scale = scale.clamp(0.25, SCALES.1);
        Self {
            x: scale.mul_add(LABEL_ROOM / 2.0, f64::midpoint(left, right)),
            y: f64::midpoint(top, bottom),
            scale,
        }
    }

    /// The SVG `viewBox` for a stage of that size.
    pub fn view_box(self, width: f64, height: f64) -> String {
        let (w, h) = (width * self.scale, height * self.scale);
        format!("{} {} {w} {h}", self.x - w / 2.0, self.y - h / 2.0)
    }

    #[must_use]
    /// Moved by a drag of `dx`, `dy` pixels.
    pub fn pan(self, dx: f64, dy: f64) -> Self {
        Self {
            x: dx.mul_add(-self.scale, self.x),
            y: dy.mul_add(-self.scale, self.y),
            ..self
        }
    }

    #[must_use]
    /// Zoomed in by `factor` (above 1) or out, keeping the point under pixel `at` in place.
    pub fn zoom(self, factor: f64, at: (f64, f64), width: f64, height: f64) -> Self {
        let scale = (self.scale / factor).clamp(SCALES.0, SCALES.1);
        let (ox, oy) = (at.0 - width / 2.0, at.1 - height / 2.0);
        Self {
            x: ox.mul_add(self.scale - scale, self.x),
            y: oy.mul_add(self.scale - scale, self.y),
            scale,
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
/// In the order given (centre and neighbours first): right of its dot, else left, never
/// over another label or dot, never past the edge of the `width` × `height` stage; none once
/// `LABELS_MAX` are placed.
pub fn labelled(
    nodes: &[GraphNode],
    camera: Camera,
    (width, height): (f64, f64),
) -> Vec<Option<Side>> {
    let scale = camera.scale;
    let (half_w, half_h) = (width * scale / 2.0, height * scale / 2.0);
    let stage = (
        camera.x - half_w,
        camera.y - half_h,
        camera.x + half_w,
        camera.y + half_h,
    );
    let dot = DOT_ROOM * scale;
    let dots: Vec<Area> = nodes
        .iter()
        .map(|n| (n.x - dot, n.y - dot, n.x + dot, n.y + dot))
        .collect();
    let mut placed: Vec<Area> = Vec::new();
    nodes
        .iter()
        .enumerate()
        .map(|(at, node)| {
            if placed.len() >= LABELS_MAX {
                return None;
            }
            let free = |area: &Area| {
                let clear_of_dots = dots
                    .iter()
                    .enumerate()
                    .all(|(n, d)| n == at || !overlaps(*area, *d));
                let on_stage = stage.0 <= area.0
                    && area.2 <= stage.2
                    && stage.1 <= area.1
                    && area.3 <= stage.3;
                on_stage && clear_of_dots && placed.iter().all(|other| !overlaps(*area, *other))
            };
            let (side, area) = [Side::Right, Side::Left]
                .into_iter()
                .map(|side| (side, area(node, side, scale)))
                .find(|(_, area)| free(area))?;
            placed.push(area);
            Some(side)
        })
        .collect()
}

/// Gap between a dot's middle and its label, in pixels (more for the ringed centre).
pub fn gap(node: &GraphNode) -> f64 {
    if node.hop == Some(0) {
        CENTRE_GAP
    } else {
        LABEL_GAP
    }
}

/// The box a dot's label covers on that side, in layout units.
fn area(node: &GraphNode, side: Side, scale: f64) -> Area {
    let chars = f64::from(u32::try_from(label(&node.title).chars().count()).unwrap_or(0));
    let (near, width) = (gap(node) * scale, chars * FONT.1 * scale);
    let half = FONT.0 * 0.75 * scale;
    let (left, right) = match side {
        Side::Right => (node.x + near, node.x + near + width),
        Side::Left => (node.x - near - width, node.x - near),
    };
    (left, node.y - half, right, node.y + half)
}

const fn overlaps(a: Area, b: Area) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// The ink of a kind (0–7, a `wa-graph-ink--N` class): fixed for built-in kinds; others
/// share the last two.
pub fn ink(kind: &str) -> u8 {
    match kind {
        builtin::SCENE => 0,
        builtin::BOOK | builtin::PART | builtin::CHAPTER => 1,
        builtin::CHARACTER => 5,
        builtin::PLACE => 3,
        builtin::LORE => 4,
        builtin::NOTE => 6,
        other if other.bytes().fold(0_u8, u8::wrapping_add) % 2 == 0 => 2,
        _ => 7,
    }
}

/// The shape of a dot, so kinds differ by more than colour.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// Story-bible pages.
    Circle,
    /// Manuscript pages.
    Square,
    /// Notes and anything else.
    Diamond,
}

/// The shape for pages that behave like this.
pub const fn shape(behavior: Behavior) -> Shape {
    match behavior {
        Behavior::Bible => Shape::Circle,
        Behavior::Manuscript => Shape::Square,
        Behavior::Note | Behavior::Capture | Behavior::Template => Shape::Diamond,
    }
}

#[cfg(test)]
mod tests;
