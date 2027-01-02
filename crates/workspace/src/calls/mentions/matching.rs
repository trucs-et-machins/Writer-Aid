//! The one way a page is found in a text: by a link to it, or by its title or an alias.

use std::collections::BTreeSet;

use wa_domain::{Link, Page, PageId, find_links, find_mentions};

use super::plain_names;
use crate::backlinks::{names, points_at};

/// A page that texts can name.
pub(crate) struct Target {
    /// The page.
    pub(crate) id: PageId,
    folded: BTreeSet<String>,
    plain: Vec<String>,
    words: Vec<Vec<String>>,
}

impl Target {
    /// How `page` can be named.
    pub(crate) fn of(page: &Page) -> Self {
        let plain = plain_names(page);
        Self {
            id: page.id,
            folded: names(page),
            words: plain.iter().map(|name| words_of(name).collect()).collect(),
            plain,
        }
    }
}

/// A text read once, ready to be matched against many targets.
pub(crate) struct Scanned<'a> {
    body: &'a str,
    links: Vec<Link>,
    words: BTreeSet<String>,
}

impl<'a> Scanned<'a> {
    /// The links and words of `body`.
    pub(crate) fn of(body: &'a str) -> Self {
        Self {
            body,
            links: find_links(body),
            words: words_of(body).collect(),
        }
    }
}

/// Where `text` names `target`, as `(start, end, linked)` in order; the words of the text
/// rule out most names before the search for them.
pub(crate) fn spots(text: &Scanned<'_>, target: &Target) -> Vec<(usize, usize, bool)> {
    let mut spots: Vec<(usize, usize, bool)> = text
        .links
        .iter()
        .filter(|link| points_at(link, target.id, &target.folded))
        .map(|link| (link.start, link.end, true))
        .collect();
    let maybe = target
        .words
        .iter()
        .any(|name| name.iter().all(|word| text.words.contains(word)));
    if maybe {
        spots.extend(
            find_mentions(text.body, &target.plain)
                .into_iter()
                .map(|mention| (mention.start, mention.end, false)),
        );
    }
    spots.sort_unstable();
    spots
}

/// The words of `text` with case evened out: a whole-word mention's words are always
/// among them.
fn words_of(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| word.to_uppercase().to_lowercase())
}
