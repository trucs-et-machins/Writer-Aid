//! `graph.get` and the layout on 1,000 pages joined by 5,000 links.
//!
//! The bounds are loose so they hold in debug builds; for real numbers run
//! `cargo test -p wa-workspace --release --locked graph_perf -- --nocapture`.

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::json;
use wa_domain::{KindKey, Page, PageId, Timestamp};

use super::{me, ok};
use crate::calls::graph::MAX_DOTS;
use crate::calls::graph::layout::layout;
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const PAGES: usize = 1_000;
/// Each page links this far ahead: five links each, 5,000 lines in all.
const STEPS: [usize; 5] = [1, 7, 31, 101, 313];

fn id(n: usize) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..8].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 3;
    PageId::from_bytes(bytes)
}

fn page(n: usize) -> Page {
    let kind = KindKey::new(["character", "place", "note", "scene"][n % 4]).unwrap();
    let mut body = String::from("Rain on the glass.\n");
    for step in STEPS {
        writeln!(body, "See [[@{}]].", id((n + step) % PAGES)).unwrap();
    }
    Page {
        id: id(n),
        meta: blank_meta(kind, format!("Page {n}"), Timestamp::from_millis(0)),
        body,
        extra: wa_domain::Extra::new(),
    }
}

#[test]
fn a_big_graph_is_built_and_laid_out_quickly() {
    let loaded = Loaded {
        pages: (0..PAGES).map(page).collect(),
        ..Loaded::default()
    };
    let mut ws = Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default());
    let ask = |center: Option<PageId>, hops: Option<u8>| json!({"center": center, "hops": hops, "hidden": ["note"]});
    let (whole, capped) = timed(|| ok(&mut ws, "graph.get", ask(None, None)));
    assert_eq!(whole["nodes"].as_array().unwrap().len(), MAX_DOTS, "capped");
    assert_eq!(whole["total"], PAGES / 4 * 3, "every page but the notes");
    let (near, centred) = timed(|| ok(&mut ws, "graph.get", ask(Some(id(0)), Some(2))));
    assert_eq!(near["nodes"][0]["hop"], 0, "centre first");
    let edges: Vec<(usize, usize)> = (0..PAGES)
        .flat_map(|n| STEPS.map(|step| (n, (n + step) % PAGES)))
        .collect();
    assert_eq!(edges.len(), 5_000, "lines");
    let (points, full) = timed(|| layout(PAGES, &edges, false));
    assert!(
        points.iter().all(|p| p.x.is_finite() && p.y.is_finite()),
        "finite"
    );
    println!("graph.get whole {capped:?}, around a page {centred:?}; layout of all {full:?}");
    assert!(capped < Duration::from_secs(5), "graph.get in {capped:?}");
    assert!(
        centred < Duration::from_secs(5),
        "graph.get around a page in {centred:?}"
    );
    assert!(
        full < Duration::from_secs(30),
        "layout of 1,000 dots in {full:?}"
    );
}

/// Runs `f` and says how long it took.
fn timed<T>(f: impl FnOnce() -> T) -> (T, Duration) {
    let started = Instant::now();
    let found = f();
    (found, started.elapsed())
}
