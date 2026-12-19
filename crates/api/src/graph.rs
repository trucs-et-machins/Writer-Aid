//! The graph view: pages as dots, links and relationships as lines, laid out in memory.

use serde::{Deserialize, Serialize};
use wa_domain::{Behavior, KindKey, PageId};

use crate::Call;

/// Asks for the graph around a page (or the whole vault), laid out and ready to draw.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct GetGraph {
    /// The page in the middle; `None` for the whole vault.
    pub center: Option<PageId>,
    /// How many links away from `center` pages may be; `None` for any distance.
    pub hops: Option<u8>,
    /// Kinds left out (the centre always stays).
    pub hidden: Vec<KindKey>,
}

impl Call for GetGraph {
    const NAME: &'static str = "graph.get";
    type Reply = Graph;
}

/// A laid-out graph. Linked dots sit about 100 units apart; the centre is at the origin.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    /// The dots, the centre first, then nearest first.
    pub nodes: Vec<GraphNode>,
    /// The lines, as indexes into `nodes`.
    pub edges: Vec<GraphEdge>,
    /// Kinds of the pages within reach, before the kind filter, with their counts.
    pub kinds: Vec<GraphKind>,
    /// Pages that matched before the cap; more than `nodes.len()` when some were left out.
    pub total: u32,
}

/// One page as a dot.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct GraphNode {
    /// The page.
    pub id: PageId,
    /// Its title.
    pub title: String,
    /// Its kind.
    pub kind: KindKey,
    /// How its kind behaves (draws its shape).
    pub behavior: Behavior,
    /// Links away from the centre: 0 is the centre, 1 its neighbours; `None` without a centre.
    pub hop: Option<u8>,
    /// Lines touching it in the whole vault.
    pub degree: u32,
    /// Horizontal position.
    pub x: f64,
    /// Vertical position.
    pub y: f64,
}

/// One line between two dots.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphEdge {
    /// Index of one end in `Graph::nodes`.
    pub from: u32,
    /// Index of the other end.
    pub to: u32,
    /// A relationship record joins them (otherwise only links).
    pub relation: bool,
}

/// A kind present in the graph, for the filter chips.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphKind {
    /// The kind.
    pub kind: KindKey,
    /// Its plural label, from its template.
    pub label: String,
    /// How it behaves.
    pub behavior: Behavior,
    /// Pages of that kind within reach.
    pub count: u32,
}
