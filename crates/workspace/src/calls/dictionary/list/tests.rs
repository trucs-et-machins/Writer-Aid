//! The text of a dictionary page and how copies merge.

use wa_domain::Timestamp;

use super::WordList;

fn at(millis: i64) -> Timestamp {
    Timestamp::from_millis(millis)
}

#[test]
fn the_body_round_trips_and_ignores_what_it_does_not_know() {
    let mut list = WordList::default();
    list.add("a’b", at(5));
    list.add("Zoë", at(7));
    assert_eq!(WordList::parse(&list.body()), list);
    assert_eq!(WordList::parse("just a header"), WordList::default());
    let old = WordList::parse("header\n\nIris\nMaren\n");
    assert_eq!(old.sorted(), ["Iris", "Maren"], "a list without times");
}

#[test]
fn a_stale_copy_never_brings_cleared_words_back() {
    let mut stale = WordList::default();
    stale.add("Old", at(10));
    let mut cleared = stale.clone();
    cleared.clear(at(20));
    stale.add("New", at(30));
    let mut merged = WordList::parse(&cleared.body());
    merged.merge(&WordList::parse(&stale.body()));
    assert_eq!(
        merged.sorted(),
        ["New"],
        "only the word added after the clear"
    );
    assert_eq!(merged.cleared, 20);
}

#[test]
fn the_newest_of_two_clears_wins_and_a_slow_clock_still_moves_on() {
    let mut list = WordList::default();
    list.add("Iris", at(10));
    list.clear(at(20));
    list.add("Maren", at(15));
    assert_eq!(
        list.sorted(),
        ["Maren"],
        "added after the clear, despite the clock"
    );
    list.clear(at(5));
    assert!(list.words.is_empty());
    assert!(list.cleared > 20, "a second clear is newer than the first");
}

fn merged(a: &WordList, b: &WordList) -> WordList {
    let mut merged = WordList::parse(&a.body());
    merged.merge(&WordList::parse(&b.body()));
    merged
}

#[test]
fn a_removal_beats_an_older_add_from_another_copy_and_a_new_add_beats_it() {
    let mut stale = WordList::default();
    stale.add("Iris", at(10));
    stale.add("Maren", at(10));
    let mut here = stale.clone();
    here.remove("Iris", at(20));
    assert_eq!(
        WordList::parse(&here.body()),
        here,
        "the removal round-trips"
    );
    assert_eq!(merged(&here, &stale).sorted(), ["Maren"], "stays removed");
    assert_eq!(merged(&stale, &here).sorted(), ["Maren"], "in either order");
    let mut later = stale.clone();
    later.add("Iris", at(30));
    assert_eq!(
        merged(&here, &later).sorted(),
        ["Iris", "Maren"],
        "added after"
    );
    here.add("Iris", at(15));
    assert!(here.words["Iris"] > 20, "a slow clock still re-adds");
    assert!(here.removed.is_empty(), "the removal is forgotten");
    assert_eq!(merged(&here, &stale).sorted(), ["Iris", "Maren"]);
}

#[test]
fn a_clear_forgets_removals_and_a_removal_after_it_still_counts() {
    let mut list = WordList::default();
    list.add("Iris", at(10));
    list.remove("Iris", at(20));
    let before = list.clone();
    list.clear(at(30));
    assert!(list.removed.is_empty(), "older than the clear");
    assert_eq!(merged(&list, &before).sorted(), Vec::<String>::new());
    list.add("Maren", at(40));
    let mut other = list.clone();
    other.remove("Maren", at(50));
    list.clear(at(45));
    let both = merged(&list, &other);
    assert!(both.words.is_empty());
    assert_eq!(both.removed["Maren"], 50, "newer than the clear, so kept");
}

#[test]
fn builds_before_removals_skip_the_new_lines() {
    let mut list = WordList::default();
    list.add("Maren", at(10));
    list.add("Iris", at(10));
    list.remove("Iris", at(20));
    let body = list.body();
    let old: Vec<&str> = body
        .split_once("\n\n")
        .unwrap()
        .1
        .lines()
        .filter_map(|line| line.split_once('\t').map(|(word, _)| word.trim()))
        .filter(|word| !word.is_empty())
        .collect();
    assert_eq!(old, ["Maren"], "how 0.5.2 reads the lines");
}

#[test]
fn a_clear_or_a_removal_beats_an_add_of_the_same_moment_on_another_device() {
    let mut theirs = WordList::default();
    theirs.add("Iris", at(20));
    theirs.add("Maren", at(21));
    let mut cleared = WordList::default();
    cleared.clear(at(20));
    let mut removed = WordList::default();
    removed.add("Iris", at(10));
    removed.remove("Iris", at(20));
    for here in [&cleared, &removed] {
        assert_eq!(merged(here, &theirs).sorted(), ["Maren"], "{here:?}");
        assert_eq!(merged(&theirs, here).sorted(), ["Maren"], "{here:?}");
    }
}

#[test]
fn a_cleared_page_names_no_word_even_one_removed_in_the_same_moment() {
    let mut list = WordList::default();
    list.add("Iris", at(10));
    list.remove("Iris", at(20));
    list.clear(at(20));
    assert!(!list.body().contains("Iris"), "{}", list.body());
}
