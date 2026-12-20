//! The graph's keys: arrows move between neighbours, Enter opens the panel, Escape closes
//! it, + and − zoom, 0 fits. Pure.

use wa_api::{GraphEdge, GraphNode};

/// What a key asks of the graph.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// Move to the dot that way (x, y steps of −1, 0 or 1).
    Step(i8, i8),
    /// Open the page in the panel.
    Open,
    /// Close the panel, then the highlight.
    Close,
    /// Zoom in.
    In,
    /// Zoom out.
    Out,
    /// Show every dot.
    Fit,
}

/// The key named by `KeyboardEvent.key`, if the graph uses it.
pub fn key(name: &str) -> Option<Key> {
    Some(match name {
        "ArrowLeft" => Key::Step(-1, 0),
        "ArrowRight" => Key::Step(1, 0),
        "ArrowUp" => Key::Step(0, -1),
        "ArrowDown" => Key::Step(0, 1),
        "Enter" | " " => Key::Open,
        "Escape" => Key::Close,
        "+" | "=" => Key::In,
        "-" | "_" => Key::Out,
        "0" => Key::Fit,
        _ => return None,
    })
}

/// The dot to move to from dot `from` that way: a neighbour if one lies that way, else
/// the nearest dot that way. Closer and straighter ahead wins.
pub fn step(nodes: &[GraphNode], edges: &[GraphEdge], from: usize, way: (i8, i8)) -> Option<usize> {
    let here = nodes.get(from)?;
    let (wx, wy) = (f64::from(way.0), f64::from(way.1));
    let score = |n: usize| {
        let there = nodes.get(n)?;
        let (dx, dy) = (there.x - here.x, there.y - here.y);
        let length = dx.hypot(dy);
        let ahead = if length > 0.0 {
            wx.mul_add(dx, wy * dy) / length
        } else {
            0.0
        };
        (ahead > 0.3).then_some(length * (2.0 - ahead))
    };
    let best = |candidates: &mut dyn Iterator<Item = usize>| {
        candidates
            .filter(|n| *n != from)
            .filter_map(|n| Some((n, score(n)?)))
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(n, _)| n)
    };
    let neighbours = edges.iter().filter_map(|edge| {
        let (a, b) = (
            usize::try_from(edge.from).ok()?,
            usize::try_from(edge.to).ok()?,
        );
        match (a == from, b == from) {
            (true, _) => Some(b),
            (_, true) => Some(a),
            _ => None,
        }
    });
    best(&mut neighbours.into_iter()).or_else(|| best(&mut (0..nodes.len())))
}

#[cfg(test)]
mod tests {
    use wa_api::{GraphEdge, GraphNode};
    use wa_domain::{Behavior, KindKey, PageId};

    use super::{Key, key, step};

    fn node(n: u8, x: f64, y: f64) -> GraphNode {
        GraphNode {
            id: PageId::from_bytes([n; 16]),
            title: String::new(),
            kind: KindKey::new("note").unwrap(),
            behavior: Behavior::Note,
            hop: None,
            degree: 1,
            x,
            y,
        }
    }

    #[test]
    fn arrows_follow_the_lines_first() {
        let nodes = [
            node(0, 0.0, 0.0),
            node(1, 100.0, 10.0),
            node(2, 40.0, 0.0),
            node(3, 0.0, -100.0),
        ];
        let edges = [
            GraphEdge {
                from: 0,
                to: 1,
                relation: false,
            },
            GraphEdge {
                from: 3,
                to: 0,
                relation: true,
            },
        ];
        assert_eq!(
            step(&nodes, &edges, 0, (1, 0)),
            Some(1),
            "the neighbour, not the nearer dot"
        );
        assert_eq!(step(&nodes, &edges, 0, (0, -1)), Some(3), "up a line");
        assert_eq!(step(&nodes, &edges, 1, (-1, 0)), Some(0), "back along it");
        assert_eq!(
            step(&nodes, &[], 0, (1, 0)),
            Some(2),
            "no line: the nearest that way"
        );
        assert_eq!(step(&nodes, &edges, 0, (-1, 0)), None, "nothing that way");
    }

    #[test]
    fn keys_map_to_actions() {
        assert_eq!(key("ArrowDown"), Some(Key::Step(0, 1)));
        assert_eq!(key("Enter"), Some(Key::Open));
        assert_eq!(key("Escape"), Some(Key::Close));
        assert_eq!(key("+"), Some(Key::In));
        assert_eq!(key("-"), Some(Key::Out));
        assert_eq!(key("a"), None);
    }
}
