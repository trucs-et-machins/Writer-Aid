//! `names.close` on a synthetic 150,000-word manuscript with 300 wiki pages.
//!
//! Ignored: run `cargo test -p wa-workspace --release --locked close_perf -- --ignored --nocapture`.

use core::fmt::Write as _;
use std::time::{Duration, Instant};

use serde_json::Value;
use wa_domain::{KindKey, Page, PageId, Timestamp};

use super::me;
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const SCENES: u32 = 375;
const PAGES: u32 = 300;
const LINE: &str = "The tide came in over the flats and the glass remembered every face. ";

fn id(n: u32) -> PageId {
    let mut bytes = [0_u8; 16];
    bytes[..4].copy_from_slice(&n.to_be_bytes());
    bytes[15] = 1;
    PageId::from_bytes(bytes)
}

fn page(n: u32, kind: &str, title: String, body: String) -> Page {
    let meta = blank_meta(
        KindKey::new(kind).unwrap(),
        title,
        Timestamp::from_millis(0),
    );
    Page {
        id: id(n),
        meta,
        body,
        extra: wa_domain::Extra::new(),
    }
}

/// A made-up word of letters for `n`, capitalised: a different one for each.
fn name(n: u32) -> String {
    let parts = [
        "bar", "cel", "dim", "fon", "gul", "hes", "jor", "kam", "lun", "mer",
    ];
    let digit = |at: u32| parts[(n / 10_u32.pow(at) % 10) as usize];
    let word = format!("{}{}{}", digit(0), digit(1), digit(2));
    format!("{}{}", word[..1].to_uppercase(), &word[1..])
}

/// About 400 words: plain lines, names of pages, and a slip or two.
fn scene_body(n: u32) -> String {
    let mut body = LINE.repeat(30);
    for k in 0..6 {
        write!(
            body,
            "\nThen {} Vance met them. ",
            name((n * 7 + k * 53) % PAGES)
        )
        .unwrap();
    }
    writeln!(
        body,
        "Later {}e waited with Wick{}.",
        name(n % PAGES),
        n % 40
    )
    .unwrap();
    body
}

#[test]
#[ignore = "timing: run in release"]
fn a_long_manuscript_and_a_large_wiki_answer_quickly() {
    let mut pages: Vec<Page> = (0..PAGES)
        .map(|n| page(n, "character", format!("{} Vance", name(n)), String::new()))
        .collect();
    pages
        .extend((0..SCENES).map(|n| page(PAGES + n, "scene", format!("Scene {n}"), scene_body(n))));
    let words: u32 = pages
        .iter()
        .map(|page| wa_domain::count_words(&page.body))
        .sum();
    assert!(words > 150_000, "{words} words");
    let loaded = Loaded {
        pages,
        ..Loaded::default()
    };
    let mut ws = Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default());
    let started = Instant::now();
    let found = super::ok(&mut ws, "names.close", Value::Null);
    let time = started.elapsed();
    let slips = found["list"].as_array().map_or(0, Vec::len);
    println!("{words} words, {PAGES} pages: names.close {time:?}, {slips} words found");
    assert!(slips > 0, "the slips are found");
    assert!(time < Duration::from_secs(5), "answered in {time:?}");
}
