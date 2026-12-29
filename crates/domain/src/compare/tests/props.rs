use proptest::prelude::*;

use super::plain;
use crate::compare::{Change, Comparison, Passage, Side, Span, bring_back};

/// A line of a few words from a small list, so that texts share many; some blank, some marked.
fn some_line() -> impl Strategy<Value = String> {
    let word = prop::sample::select(vec![
        "the",
        "sea",
        "rose",
        "*and*",
        "Iris",
        "l’eau",
        "\u{ab}\u{a0}oui\u{a0}\u{bb}",
        "...",
        "%%",
        "[[Iris|her]]",
        "never",
        "again",
        "a",
        "quay.",
    ]);
    let start = prop::sample::select(vec!["", "", "", "# ", "> ", "- ", "\u{2003}"]);
    (start, prop::collection::vec(word, 0..12))
        .prop_map(|(start, words)| format!("{start}{}", words.join(" ")))
}

fn text() -> impl Strategy<Value = String> {
    let gap = prop::sample::select(vec!["\n", "\n\n", "\r\n"]);
    prop::collection::vec((some_line(), gap), 0..14).prop_map(|lines| {
        lines
            .into_iter()
            .flat_map(|(line, end)| [line, end.to_owned()])
            .collect()
    })
}

/// Two texts that share lines in any order.
fn versions() -> impl Strategy<Value = (String, String)> {
    (
        prop::collection::vec(some_line(), 1..10),
        any::<u64>(),
        text(),
    )
        .prop_map(|(lines, seed, other)| {
            let old = lines.join("\n\n");
            let mut new = lines;
            let len = u64::try_from(new.len()).unwrap();
            let at = |by: u64| usize::try_from(seed / by % len).unwrap();
            new.swap(at(1), at(97));
            new.remove(at(7));
            new.insert(0, other);
            (old, new.join("\n\n"))
        })
}

fn letters(text: &str) -> String {
    let same = text.replace(['\u{ab}', '\u{bb}'], "\"").replace('…', "...");
    same.chars().filter(|c| !c.is_whitespace()).collect()
}

/// The words of one text as the comparison shows them.
fn shown(found: &Comparison, side: Side) -> String {
    let runs = found.passages.iter().flat_map(|it| &it.runs);
    let kept = runs.filter(|run| run.side == Side::Both || run.side == side);
    letters(&kept.map(|run| run.text.as_str()).collect::<String>())
}

/// Whether `spans` are in order and hold every byte of `text` but blank space.
fn cover(text: &str, spans: &[Span]) -> bool {
    let mut from = 0;
    let blank =
        |start: usize, end: usize| text.get(start..end).is_some_and(|it| it.trim().is_empty());
    for span in spans {
        if !blank(from, span.start) {
            return false;
        }
        from = span.end;
    }
    blank(from, text.len())
}

fn sorted(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = text.lines().map(|it| it.trim().to_owned()).collect();
    lines.retain(|line| !line.is_empty());
    lines.sort();
    lines
}

const fn arrived(passage: &Passage) -> bool {
    matches!(passage.change, Change::MovedHere(_))
}

proptest! {
    #[test]
    fn every_passage_of_both_texts_is_shown_once((old, new) in versions()) {
        let found = plain(&old, &new);
        let now: Vec<Span> = found.passages.iter().filter_map(|it| it.now).collect();
        prop_assert!(cover(&new, &now), "newer: {found:?}");
        let was: Vec<Span> = found.passages.iter().filter(|it| !arrived(it)).filter_map(|it| it.was).collect();
        prop_assert!(cover(&old, &was), "older: {found:?}");
        for (index, passage) in found.passages.iter().enumerate() {
            if let Change::MovedAway(to) = passage.change {
                prop_assert_eq!(found.passages[to].change, Change::MovedHere(index));
                prop_assert_eq!(found.passages[to].was, passage.was);
            }
        }
    }

    #[test]
    fn the_newer_text_reads_through((old, new) in versions()) {
        let same = plain(&new, &new);
        prop_assert_eq!(shown(&plain(&old, &new), Side::New), shown(&same, Side::Both));
        prop_assert!(same.passages.iter().all(|it| it.change == Change::Same));
        prop_assert_eq!(same.restyled, 0);
    }

    #[test]
    fn nothing_of_the_older_text_is_left_out((old, new) in versions()) {
        let count = |text: &str| { let mut it: Vec<char> = text.chars().collect(); it.sort_unstable(); it };
        let all = shown(&plain(&old, &old), Side::Both);
        prop_assert_eq!(count(&shown(&plain(&old, &new), Side::Old)), count(&all));
    }

    #[test]
    fn bringing_back_touches_only_that_passage((old, new) in versions()) {
        let found = plain(&old, &new);
        for (index, passage) in found.passages.iter().enumerate() {
            let Some(result) = bring_back(&old, &new, &found, index) else { continue };
            let mut expected = sorted(&new);
            if let Some(now) = passage.now {
                for line in sorted(new.get(now.start..now.end).unwrap()) {
                    let at = expected.iter().position(|it| *it == line).unwrap();
                    expected.remove(at);
                }
            }
            if let Some(was) = passage.was {
                expected.extend(sorted(old.get(was.start..was.end).unwrap()));
            }
            expected.sort();
            prop_assert_eq!(sorted(&result), expected);
        }
    }

    #[test]
    fn any_text_is_safe(old in any::<String>(), new in any::<String>()) {
        let found = plain(&old, &new);
        for index in 0..found.passages.len() {
            let _maybe = bring_back(&old, &new, &found, index);
        }
    }
}

/// The lines of `text` that have words, as typed.
fn written(text: &str) -> Vec<&str> {
    text.lines()
        .filter(|line| !line.trim().is_empty())
        .collect()
}

proptest! {
    #[test]
    fn taking_out_leaves_every_other_line_as_typed((old, new) in versions()) {
        let found = plain(&old, &new);
        for (index, passage) in found.passages.iter().enumerate() {
            if passage.change != Change::Added {
                continue;
            }
            let Some(result) = bring_back(&old, &new, &found, index) else { continue };
            let now = passage.now.unwrap();
            let above = new.get(..now.start).unwrap();
            let line = above.rfind('\n').map_or(0, |at| at + 1);
            let first = written(new.get(..line).unwrap()).len();
            let mut expected = written(&new);
            let gone = written(new.get(now.start..now.end).unwrap()).len();
            expected.drain(first..first + gone);
            prop_assert_eq!(written(&result), expected, "{}", new);
        }
    }
}
