//! `graph.get`: pages as dots and their links as lines, around a page or for the whole
//! vault, filtered by kind, capped and laid out in memory. Nothing is stored.

pub(crate) mod layout;
mod whole;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use wa_api::{GetGraph, Graph, GraphEdge, GraphKind, GraphNode};
use wa_domain::KindKey;

use self::layout::layout;
use self::whole::{Whole, distances, whole};
use crate::state::State;
use crate::text::fold;

/// The most dots one graph shows: the nearest (or, without a centre, the most linked) stay.
pub(crate) const MAX_DOTS: usize = 200;

/// The graph asked for. A centre that is not a dot (a template, a page in the trash)
/// gives the whole vault; so does a centre with any distance (`hops: None`), with
/// unconnected pages after the connected ones.
pub(crate) fn get(state: &State, call: &GetGraph) -> Graph {
    let all = whole(state);
    let center = call
        .center
        .and_then(|id| all.pages.iter().position(|page| page.id == id));
    let hops = center.map_or_else(
        || vec![None; all.pages.len()],
        |start| distances(&all.near, start, call.hops),
    );
    let reach: Vec<usize> = (0..all.pages.len())
        .filter(|dot| {
            center.is_none() || call.hops.is_none() || hops.get(*dot).copied().flatten().is_some()
        })
        .collect();
    let kinds = kinds(state, &all, &reach);
    let hidden: BTreeSet<&KindKey> = call.hidden.iter().collect();
    let mut picked: Vec<usize> = reach
        .into_iter()
        .filter(|dot| {
            Some(*dot) == center
                || !all
                    .pages
                    .get(*dot)
                    .is_some_and(|p| hidden.contains(&p.meta.kind))
        })
        .collect();
    let total = u32::try_from(picked.len()).unwrap_or(u32::MAX);
    picked.sort_by_key(|dot| {
        let hop = hops.get(*dot).copied().flatten().unwrap_or(u8::MAX);
        (hop, Reverse(degree(&all, *dot)), *dot)
    });
    picked.truncate(MAX_DOTS);
    let (nodes, edges) = draw(state, &all, &picked, &hops, center.is_some());
    Graph {
        nodes,
        edges,
        kinds,
        total,
    }
}

/// Dots and lines for the `picked` dots, laid out.
fn draw(
    state: &State,
    all: &Whole<'_>,
    picked: &[usize],
    hops: &[Option<u8>],
    pinned: bool,
) -> (Vec<GraphNode>, Vec<GraphEdge>) {
    let local: BTreeMap<usize, usize> = picked
        .iter()
        .enumerate()
        .map(|(n, dot)| (*dot, n))
        .collect();
    let mut pairs = Vec::new();
    let mut edges = Vec::new();
    for ((a, b), relation) in &all.lines {
        if let (Some(from), Some(to)) = (local.get(a), local.get(b)) {
            pairs.push((*from, *to));
            edges.push(GraphEdge {
                from: u32::try_from(*from).unwrap_or(u32::MAX),
                to: u32::try_from(*to).unwrap_or(u32::MAX),
                relation: *relation,
            });
        }
    }
    let points = layout(picked.len(), &pairs, pinned);
    let nodes = picked
        .iter()
        .zip(points)
        .filter_map(|(dot, point)| {
            let page = all.pages.get(*dot)?;
            Some(GraphNode {
                id: page.id,
                title: page.meta.title.clone(),
                kind: page.meta.kind.clone(),
                behavior: state.behavior(&page.meta.kind),
                hop: hops.get(*dot).copied().flatten(),
                degree: degree(all, *dot),
                x: point.x,
                y: point.y,
            })
        })
        .collect();
    (nodes, edges)
}

fn degree(all: &Whole<'_>, dot: usize) -> u32 {
    all.near
        .get(dot)
        .map_or(0, |near| u32::try_from(near.len()).unwrap_or(u32::MAX))
}

/// The kinds of the dots within reach, by behaviour then label, with their counts.
fn kinds(state: &State, all: &Whole<'_>, reach: &[usize]) -> Vec<GraphKind> {
    let mut counts: BTreeMap<&KindKey, u32> = BTreeMap::new();
    for page in reach.iter().filter_map(|dot| all.pages.get(*dot)) {
        let count = counts.entry(&page.meta.kind).or_default();
        *count = count.saturating_add(1);
    }
    let mut found: Vec<GraphKind> = counts
        .into_iter()
        .map(|(kind, count)| GraphKind {
            kind: kind.clone(),
            label: state
                .template(kind)
                .map_or_else(|| kind.to_string(), |page| page.meta.title.clone()),
            behavior: state.behavior(kind),
            count,
        })
        .collect();
    found.sort_by_cached_key(|kind| (kind.behavior, fold(&kind.label)));
    found
}
