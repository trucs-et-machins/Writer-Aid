//! Property tests: no panics, marks on what was typed, clean removal.

use proptest::prelude::*;

use super::{doc, pid};
use crate::Index;
use crate::norm::Norm;

fn on_boundaries(text: &str, ranges: &[(u32, u32)]) -> bool {
    ranges.iter().all(|&(a, b)| {
        let (a, b) = (usize::try_from(a).unwrap(), usize::try_from(b).unwrap());
        a <= b && text.is_char_boundary(a) && text.is_char_boundary(b) && b <= text.len()
    })
}

fn folded(text: &str) -> String {
    Norm::new(text).chars.into_iter().collect()
}

fn under_marks<'a>(text: &'a str, ranges: &[(u32, u32)]) -> Vec<&'a str> {
    ranges
        .iter()
        .map(|&(a, b)| (usize::try_from(a).unwrap(), usize::try_from(b).unwrap()))
        .map(|(a, b)| text.get(a..b).unwrap())
        .collect()
}

proptest! {
    #[test]
    fn never_panics_and_ranges_valid(title in "\\PC{0,30}", body in "\\PC{0,400}", q in "\\PC{0,8}") {
        let mut index = Index::new();
        index.upsert(doc(1, &title, &[&title], "note", &body));
        for hit in index.titles(&q, 5) {
            let shown = hit.alias.as_deref().unwrap_or(&title);
            prop_assert!(on_boundaries(shown, &hit.ranges));
        }
        for hit in index.text(&q, &[], 5) {
            prop_assert!(on_boundaries(&hit.snippet, &hit.ranges));
        }
    }

    #[test]
    fn markup_bodies_give_valid_ranges_on_the_query_words(
        body in "[a-c *_~#>\\[\\]|%<>/\n-]{0,200}",
        q in "[a-c]{1,3}",
    ) {
        let mut index = Index::new();
        index.upsert(doc(1, "", &[], "note", &body));
        for hit in index.text(&q, &[], 3) {
            prop_assert!(on_boundaries(&hit.snippet, &hit.ranges));
            for word in under_marks(&hit.snippet, &hit.ranges) {
                prop_assert!(folded(word).starts_with(&folded(&q)), "{:?} under marks", word);
            }
        }
    }

    #[test]
    fn upsert_then_remove_is_empty(titles in prop::collection::vec("\\PC{0,12}", 0..6), body in "\\PC{0,100}") {
        let mut index = Index::new();
        for (n, t) in titles.iter().enumerate() {
            index.upsert(doc(u8::try_from(n).unwrap(), t, &[], "note", &body));
        }
        for n in 0..titles.len() {
            index.remove(pid(u8::try_from(n).unwrap()));
        }
        prop_assert!(index.is_empty());
        prop_assert!(index.postings.is_empty());
    }

    #[test]
    fn letters_typed_in_order_find_the_title_and_are_what_is_marked(
        title in "[a-dA-DéÉñü '-]{1,14}",
        keep in prop::collection::vec(any::<bool>(), 14),
    ) {
        let typed: String = title.chars().zip(keep).filter(|p| p.1).map(|p| p.0).collect();
        let mut index = Index::new();
        index.upsert(doc(1, &title, &[], "note", ""));
        let hits = index.titles(&typed, 1);
        prop_assert_eq!(hits.is_empty(), typed.trim().is_empty(), "typed {:?}", typed);
        let marks: String = hits.iter().flat_map(|hit| under_marks(&title, &hit.ranges)).collect();
        prop_assert_eq!(folded(&marks), folded(typed.trim()));
    }

    #[test]
    fn snippets_are_whole_words_of_the_page_with_the_marks_on_them(
        words in prop::collection::vec("[abéÉ]{1,9}", 1..60),
        pick in any::<prop::sample::Index>(),
    ) {
        let query = pick.get(&words);
        let mut index = Index::new();
        index.upsert(doc(1, "", &[], "note", &words.join(" ")));
        let hit = index.text(query, &[], 1).remove(0);
        let shown = hit.snippet.trim_matches('…');
        prop_assert!(shown.chars().count() <= 120);
        let whole = format!(" {} ", words.join(" "));
        let part = format!(" {shown} ");
        prop_assert!(whole.contains(&part), "cut inside a word: {:?}", shown);
        let marks = under_marks(&hit.snippet, &hit.ranges);
        let expected: Vec<&str> = shown
            .split(' ')
            .filter(|word| folded(word).starts_with(&folded(query)))
            .collect();
        prop_assert!(!marks.is_empty());
        prop_assert_eq!(marks, expected);
    }
}
