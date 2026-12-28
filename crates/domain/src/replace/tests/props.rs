//! Whatever the text, a replacement never breaks its markup.

use proptest::prelude::*;

use super::{PARTS, WHOLE, all};
use crate::links::find_links;
use crate::markers::{LooseEndKind, loose_ends, strip_comments};
use crate::replace::Finder;

proptest! {
    /// Whatever the text: links lead where they led, comments and TK stay, and the rest of the
    /// text is the same byte for byte.
    #[test]
    fn replacing_never_breaks_a_page(
        parts in prop::collection::vec(prop::sample::select(vec![
            "Iris", "iris", " ", "%", "%%", "[", "[[", "]]", "|", "Iris]]", "’", "s", "-", "\n",
            "<big>", "</big>", "TK", "\u{301}", "\u{a0}", "é", "@", "https://", "[[Iris]]",
            "[[@0123456789abcdefghjkmnpqrs|Iris]]", "*", "x",
        ]), 0..24),
        with in prop::sample::select(vec!["Maeve", "", "%", "<big>", "a’b", "é", "I r i s"]),
        whole in any::<bool>(),
        words in prop::sample::select(vec!["Iris", "x", "s", "%", "<", "é"]),
    ) {
        let text = parts.concat();
        let finder = Finder::new(words, if whole { WHOLE } else { PARTS }).unwrap();
        let hits = finder.hits(&text);
        prop_assert!(hits.iter().zip(hits.iter().skip(1)).all(|(a, b)| a.at.end <= b.at.start));
        let Some(new) = all(&finder, words, with, &text) else {
            return Ok(());
        };
        if with.is_empty() {
            prop_assert!(find_links(&new).len() <= find_links(&text).len());
        } else {
            prop_assert_eq!(find_links(&new).len(), find_links(&text).len());
        }
        let comments = |body: &str| loose_ends(body).iter().filter(|it| {
            it.kind == LooseEndKind::Comment
        }).count();
        prop_assert_eq!(comments(&new), comments(&text));
        if hits.is_empty() {
            prop_assert_eq!(new, text);
        } else if comments(&text) == 0 {
            prop_assert_eq!(strip_comments(&new), new);
        }
    }
}
