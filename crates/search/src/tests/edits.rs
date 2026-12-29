//! A changed page is found by what it says now, never by what it said before.

use super::{doc, pid};
use crate::{Index, SearchDoc};

fn found_by_text(index: &Index, word: &str) -> bool {
    index.text(word, &[], 10).iter().any(|hit| hit.id == pid(2))
}

fn found_by_title(index: &Index, word: &str) -> bool {
    index.titles(word, 10).iter().any(|hit| hit.id == pid(2))
}

fn with_neighbours(page: SearchDoc) -> Index {
    let mut index = Index::new();
    index.upsert(doc(3, "Quarry", &["Zephyr"], "note", "violet"));
    index.upsert(page);
    index.upsert(doc(1, "Quarry", &["Zephyr"], "note", "violet"));
    index
}

#[test]
fn an_edited_page_is_found_by_its_new_words_only() {
    let mut index = with_neighbours(doc(2, "Quarry", &["Zephyr"], "note", "violet"));
    index.upsert(doc(2, "Hidden", &["Kludge"], "note", "copper"));
    for (old, new) in [("quarry", "hidden"), ("violet", "copper")] {
        assert!(!found_by_text(&index, old), "still found by {old}");
        assert!(found_by_text(&index, new), "not found by {new}");
        assert_eq!(index.text(old, &[], 10).len(), 2, "neighbours lost {old}");
    }
    for (old, new) in [("quarry", "hidden"), ("zephyr", "kludge")] {
        assert!(!found_by_title(&index, old), "still found by {old}");
        assert!(found_by_title(&index, new), "not found by {new}");
        assert_eq!(index.titles(old, 10).len(), 2, "neighbours lost {old}");
    }
}

#[test]
fn a_removed_page_is_found_by_nothing_and_its_neighbours_stay() {
    let mut index = with_neighbours(doc(2, "Quarry", &["Zephyr"], "note", "violet"));
    index.remove(pid(2));
    for word in ["quarry", "violet"] {
        assert!(!found_by_text(&index, word), "still found by {word}");
        assert_eq!(index.text(word, &[], 10).len(), 2, "neighbours lost");
    }
    for word in ["quarry", "zephyr"] {
        assert!(!found_by_title(&index, word), "still found by {word}");
        assert_eq!(index.titles(word, 10).len(), 2, "neighbours lost");
    }
}

#[test]
fn the_index_is_empty_exactly_while_it_holds_no_page() {
    let mut index = Index::new();
    assert!(index.is_empty());
    index.upsert(doc(1, "", &[], "note", ""));
    assert!(!index.is_empty(), "a blank page is still a page");
    index.remove(pid(1));
    assert!(index.is_empty());
}
