//! Tests of `cargo xtask gallery --check`: which shots are stale, and the `checked.toml` text.

use std::collections::BTreeMap;

use super::gallery_check::{Taken, checked_text, parse_checked, stale_shots};

fn hashes(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(shot, hash)| ((*shot).to_owned(), (*hash).to_owned()))
        .collect()
}

fn taken(shot: &str, picture: bool, hash: &str) -> Taken {
    Taken {
        shot: shot.to_owned(),
        picture,
        hash: hash.to_owned(),
    }
}

#[test]
fn a_recorded_hash_that_matches_is_up_to_date() {
    let recorded = hashes(&[("desk", "h1")]);
    assert!(
        stale_shots(&[taken("desk", true, "h1")], &recorded).is_empty(),
        "same content"
    );
}

#[test]
fn a_different_hash_is_stale() {
    let recorded = hashes(&[("desk", "h1")]);
    assert_eq!(
        stale_shots(&[taken("desk", true, "h2")], &recorded),
        vec!["desk".to_owned()],
        "changed content"
    );
}

#[test]
fn a_shot_with_no_record_is_stale() {
    assert_eq!(
        stale_shots(&[taken("desk", true, "h1")], &BTreeMap::new()),
        vec!["desk".to_owned()],
        "never recorded"
    );
}

#[test]
fn a_missing_picture_is_stale_even_when_the_hash_matches() {
    let recorded = hashes(&[("desk", "h1")]);
    assert_eq!(
        stale_shots(&[taken("desk", false, "h1")], &recorded),
        vec!["desk".to_owned()],
        "no file"
    );
}

#[test]
fn stale_shots_keep_the_order_given() {
    let recorded = hashes(&[("b", "x"), ("a", "x"), ("c", "x")]);
    let input = [
        taken("c", true, "y"),
        taken("a", true, "x"),
        taken("b", true, "y"),
    ];
    assert_eq!(
        stale_shots(&input, &recorded),
        vec!["c".to_owned(), "b".to_owned()],
        "in the order of the screens"
    );
}

#[test]
fn checked_text_is_sorted_whatever_the_insertion_order() {
    let forward = checked_text(&hashes(&[("a", "1"), ("b", "2")]));
    let backward = checked_text(&hashes(&[("b", "2"), ("a", "1")]));
    assert_eq!(forward, backward, "same bytes");
    assert!(
        forward.contains("\"a\" = \"1\"\n\"b\" = \"2\"\n"),
        "sorted rows"
    );
    assert!(
        forward.starts_with("# Written by `cargo xtask gallery`"),
        "header"
    );
}

#[test]
fn checked_text_reads_back_to_the_same_hashes() {
    let recorded = hashes(&[("desk-light-desktop", "abc"), ("wiki", "def")]);
    assert_eq!(
        parse_checked(&checked_text(&recorded)).unwrap(),
        recorded,
        "round trip"
    );
}

#[test]
fn an_empty_or_broken_file_is_read_as_it_is() {
    assert!(parse_checked("").unwrap().is_empty(), "empty");
    assert!(parse_checked("[hashes]\n").unwrap().is_empty(), "no rows");
    assert!(parse_checked("[hashes\n").is_err(), "broken TOML");
}
