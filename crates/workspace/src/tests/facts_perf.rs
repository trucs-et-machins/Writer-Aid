//! `timeline.lens` in a long scene of a vault full of sheets with facts that change: it is
//! asked for on every change of a page.
//!
//! The bound is loose so it holds in debug builds; for real numbers run
//! `cargo test -p wa-workspace --release --locked facts_perf -- --nocapture`.

use std::time::{Duration, Instant};

use serde_json::json;
use wa_domain::{Extra, FieldChange, FieldKey, FieldValue, KindKey, Page, PageId};
use wa_domain::{StoryDate, StoryMoment};

use super::{NOW, me, ok};
use crate::state::blank_meta;
use crate::{Loaded, MemoryStore, Workspace};

const SHEETS: u8 = 200;
const LINE: &str = "The tide came in over the flats and the glass remembered every face. ";

fn page(n: u8, kind: &str, title: String, body: String) -> Page {
    let mut bytes = [3_u8; 16];
    bytes[0] = n;
    Page {
        id: PageId::from_bytes(bytes),
        meta: blank_meta(KindKey::new(kind).unwrap(), title, NOW),
        body,
        extra: Extra::new(),
    }
}

/// A character whose eyes change on day `n`.
fn sheet(n: u8) -> Page {
    let mut page = page(n, "character", format!("Warden{n}"), String::new());
    let change = FieldChange {
        from: StoryMoment::on(i64::from(n)),
        value: Some(FieldValue::Text("grey".to_owned())),
        scene: None,
        extra: Extra::new(),
    };
    let key = FieldKey::new("eyes").unwrap();
    page.meta.field_changes.insert(key, vec![change]);
    page
}

#[test]
fn a_long_scene_among_many_changing_sheets_answers_quickly() {
    let body = format!("{}Warden7 met [[Warden9]].", LINE.repeat(400));
    let mut scene = page(255, "scene", "Long".to_owned(), body);
    scene.meta.story_date = Some(StoryDate::on(8));
    let args = json!({"id": scene.id});
    let mut pages: Vec<Page> = (0..SHEETS).map(sheet).collect();
    pages.push(scene);
    let loaded = Loaded {
        pages,
        ..Loaded::default()
    };
    let mut ws = Workspace::open(loaded, me(), "Desk".to_owned(), MemoryStore::default());
    let started = Instant::now();
    let lens = ok(&mut ws, "timeline.lens", args);
    let took = started.elapsed();
    assert_eq!(super::titles(&lens["then"], "page"), ["Warden7", "Warden9"]);
    println!("{SHEETS} sheets: timeline.lens {took:?}");
    assert!(took < Duration::from_secs(2), "lens in {took:?}");
}
