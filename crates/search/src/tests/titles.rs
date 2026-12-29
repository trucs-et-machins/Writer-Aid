//! Which titles a typed query finds, in what order, and which letters are marked.

use super::{doc, marked};
use crate::Index;

fn index_of(titles: &[&str]) -> Index {
    let mut index = Index::new();
    for (n, title) in titles.iter().enumerate() {
        index.upsert(doc(u8::try_from(n).unwrap(), title, &[], "note", ""));
    }
    index
}

fn found(query: &str, titles: &[&str]) -> Vec<String> {
    let hits = index_of(titles).titles(query, titles.len());
    hits.iter()
        .map(|hit| titles[usize::from(hit.id.as_bytes()[15])].to_owned())
        .collect()
}

#[test]
fn closer_titles_come_first() {
    let long_exact = format!("The {}End", "Very ".repeat(18));
    let long_prefix = format!("{long_exact} Again");
    let cases: [(&str, &str, &[&str]); 7] = [
        (
            "exact, prefix, word start, inside a word, scattered; however long each is",
            "ÁRT",
            &[
                "Art",
                "Arthur and the Long Road Home at Last",
                "The Lighthouse Keeper's Art",
                "Martin",
                "Abbey Road Tour",
            ],
        ),
        (
            "an exact title wins even when very long",
            &long_exact,
            &[&long_exact, &long_prefix],
        ),
        (
            "of two titles starting with the query, the shorter",
            "mar",
            &["Mary", "Mara and the Lighthouse Keepers"],
        ),
        (
            "of two equally scattered titles, the shorter",
            "mry",
            &["Mercy", "Marley the Lighthouse Keeper"],
        ),
        (
            "one forgotten letter beats letters scattered over many words",
            "elzabeth",
            &["Elizabeth", "Eel Zoo Cabbage The Hat"],
        ),
        (
            "initials beat letters inside a word",
            "jb",
            &["John Baker", "Jacob"],
        ),
        (
            "a title whose last letter fits best at a word start",
            "eb",
            &["Elmo Bob", "Elmo Crab"],
        ),
    ];
    for (promise, query, expected) in cases {
        let mut shuffled = expected.to_vec();
        shuffled.reverse();
        assert_eq!(found(query, &shuffled), expected, "{promise}");
    }
}

#[test]
fn letters_missing_from_the_title_or_out_of_order_find_nothing() {
    for query in ["martinz", "nitram", "mm", "  ", "\u{301}"] {
        assert_eq!(
            found(query, &["Martin"]),
            Vec::<String>::new(),
            "query {query:?}"
        );
    }
}

#[test]
fn marks_show_which_letters_matched() {
    let cases = [
        (
            "a word start before an earlier inner match",
            "art",
            "Martin [Art]hur",
        ),
        ("the first of several inner matches", "an", "B[an]ana"),
        ("a forgotten letter stays unmarked", "mrtin", "[M]a[rtin]"),
        ("the accent belongs to the letter", "elo", "[Élo]die"),
        ("an accent stored on its own too", "elo", "[E\u{301}lo]die"),
        (
            "and at the end of the marked letters",
            "ame",
            "[A\u{302}me\u{301}]s",
        ),
        ("the last letter at a word start", "eb", "[E]lmb [B]ob"),
        (
            "a middle letter at a word start",
            "ebx",
            "[E]lmb [B]ob O[x]",
        ),
        ("the first of equal last letters", "ca", "[C]obr[a] Lava"),
        (
            "the first of equal middle letters",
            "cax",
            "[C]obr[a] Lava O[x]",
        ),
    ];
    for (promise, query, expected) in cases {
        let title = expected.replace(['[', ']'], "");
        let hit = index_of(&[&title]).titles(query, 1).remove(0);
        assert_eq!(marked(&title, &hit.ranges), expected, "{promise}");
    }
}

#[test]
fn an_alias_is_shown_only_when_it_matches_better_than_the_title() {
    let shown = |title: &str, alias: &str| {
        let mut index = Index::new();
        index.upsert(doc(1, title, &[alias], "note", ""));
        index.titles("anna", 1).remove(0).alias
    };
    assert_eq!(shown("Anna", "ANNA"), None, "equally good: the title");
    assert_eq!(shown("Anna", "Joanna"), None, "worse: the title");
    assert_eq!(shown("Joanna", "Anna"), Some("Anna".to_owned()));
}
