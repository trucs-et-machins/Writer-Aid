//! Added words when two devices hold a dictionary page each.

use serde_json::json;
use wa_domain::{Page, PageId, PageRecord, builtin};

use crate::tests::{Ws, at, call_at, fresh, ok};

/// The dictionary pages, the conflict copy last.
fn pages(ws: &Ws) -> Vec<&Page> {
    let pages = ws.state.pages.values();
    let mut found: Vec<&Page> = pages
        .filter(|page| page.meta.kind.as_str() == builtin::DICTIONARY)
        .collect();
    found.sort_by_key(|page| page.meta.tags.len());
    found
}

#[test]
fn words_go_to_the_original_page_and_a_clear_trashes_only_its_older_copy() {
    let mut ws = fresh();
    call_at(&mut ws, "dictionary.add", json!({"word": "Iris"}), at(10)).unwrap();
    let mut copy = pages(&ws)[0].clone();
    copy.id = PageId::from_bytes([0; 16]);
    copy.meta.created = at(0);
    copy.meta.tags = vec!["conflict".to_owned()];
    copy.body = copy.body.replace("Iris", "Maren");
    ws.apply_page(PageRecord::Live(Box::new(copy.clone())));
    let words = call_at(&mut ws, "dictionary.add", json!({"word": "Corvin"}), at(20));
    assert_eq!(words.unwrap(), json!(["Corvin", "Iris", "Maren"]));
    let held = pages(&ws);
    assert!(held[0].body.contains("Corvin"), "in the original");
    assert_eq!(held[1], &copy, "the copy is as it was");
    call_at(&mut ws, "dictionary.clear", json!(null), at(30)).unwrap();
    let trashed: Vec<bool> = pages(&ws)
        .iter()
        .map(|page| page.meta.trashed.is_some())
        .collect();
    assert_eq!(trashed, [false, true], "the original stays in use");
    assert_eq!(ok(&mut ws, "dictionary.get", json!(null)), json!([]));
}
