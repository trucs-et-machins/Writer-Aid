//! Relationships on the graph: their words for lines and cards, the lines a new one adds at
//! once, and the form that a link drawn on the graph opens. Pure.

use std::collections::BTreeSet;

use wa_api::{GraphEdge, GraphNode, RelationGroup};
use wa_domain::{PageId, RelationId};

use crate::screens::page::details::relations::form::Form;
use crate::screens::page::text::shown_title;

/// One relationship: what `from` is to `to` (`label`), and back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tie {
    /// One page.
    pub from: PageId,
    /// The other page.
    pub to: PageId,
    /// What `from` is to `to`, such as "mentor of".
    pub label: String,
    /// What `to` is to `from`.
    pub back: String,
}

/// Every relationship once, from the vault-wide list.
pub fn ties(groups: &[RelationGroup]) -> Vec<Tie> {
    let mut seen = BTreeSet::<RelationId>::new();
    groups
        .iter()
        .flat_map(|group| &group.rows)
        .filter(|row| seen.insert(row.id))
        .filter_map(|row| {
            Some(Tie {
                from: row.draft.from?,
                to: row.draft.to?,
                label: row.draft.label.trim().to_owned(),
                back: row.draft.back.trim().to_owned(),
            })
        })
        .collect()
}

/// What `page` is to `other`, for each of their relationships ("mentor of").
pub fn roles(ties: &[Tie], page: PageId, other: PageId) -> Vec<String> {
    ties.iter()
        .filter_map(|tie| {
            if (tie.from, tie.to) == (page, other) {
                Some(tie.label.clone())
            } else if (tie.from, tie.to) == (other, page) {
                Some(tie.back.clone())
            } else {
                None
            }
        })
        .filter(|role| !role.is_empty())
        .collect()
}

/// What a line between two dots says: "Maren: mentor of Iris", or "link" without one.
pub fn line_text(ties: &[Tie], a: &GraphNode, b: &GraphNode) -> String {
    let roles = roles(ties, a.id, b.id);
    if roles.is_empty() {
        return "link".to_owned();
    }
    let (from, to) = (shown_title(&a.title), shown_title(&b.title));
    format!("{from}: {} {to}", roles.join(", "))
}

/// The lines to draw: the graph's own, marked as relationships where one now joins them,
/// and a new line for each relationship between two drawn dots that had none.
pub fn lines(nodes: &[GraphNode], base: &[GraphEdge], ties: &[Tie]) -> Vec<GraphEdge> {
    let at = |id: PageId| {
        let n = nodes.iter().position(|node| node.id == id)?;
        u32::try_from(n).ok()
    };
    let pairs: BTreeSet<(u32, u32)> = ties
        .iter()
        .filter_map(|tie| Some(ordered(at(tie.from)?, at(tie.to)?)))
        .filter(|(a, b)| a != b)
        .collect();
    let mut out: Vec<GraphEdge> = base
        .iter()
        .map(|edge| GraphEdge {
            relation: edge.relation || pairs.contains(&ordered(edge.from, edge.to)),
            ..*edge
        })
        .collect();
    let drawn: BTreeSet<(u32, u32)> = base.iter().map(|e| ordered(e.from, e.to)).collect();
    out.extend(pairs.difference(&drawn).map(|&(from, to)| GraphEdge {
        from,
        to,
        relation: true,
    }));
    out
}

/// The relationship dialog for a link drawn from one page to another; none to itself.
pub fn link_form(from: PageId, to: PageId) -> Option<Form> {
    (from != to).then(|| Form {
        other: Some(to),
        ..Form::new(from)
    })
}

const fn ordered(a: u32, b: u32) -> (u32, u32) {
    if a <= b { (a, b) } else { (b, a) }
}

#[cfg(test)]
mod tests;
