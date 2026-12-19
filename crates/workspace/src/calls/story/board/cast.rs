//! The characters of the vault and which of them a scene names, matched as
//! `page.appearances` does (links by id, title or alias; plain-text names). Each scene is
//! scanned once for every character.

use std::collections::BTreeSet;

use wa_api::BoardCharacter;
use wa_api::saving::CONFLICT_TAG;
use wa_domain::{Page, PageId, StoryCalendar, builtin, find_links, find_mentions};

use crate::backlinks::{names, points_at};
use crate::calls::mentions::plain_names;
use crate::state::State;

/// Live characters (conflict copies left out) and the names they answer to.
pub(super) struct Cast<'a> {
    pages: Vec<&'a Page>,
    folded: Vec<BTreeSet<String>>,
    plain: Vec<String>,
    owners: Vec<usize>,
}

impl<'a> Cast<'a> {
    /// Every live character of the vault, by id.
    pub(super) fn new(state: &'a State) -> Self {
        let pages: Vec<&Page> = state
            .pages
            .values()
            .filter(|page| page.meta.trashed.is_none())
            .filter(|page| page.meta.kind.as_str() == builtin::CHARACTER)
            .filter(|page| !page.meta.tags.iter().any(|tag| tag == CONFLICT_TAG))
            .collect();
        let mut plain = Vec::new();
        let mut owners = Vec::new();
        for (at, page) in pages.iter().enumerate() {
            let own = plain_names(page);
            owners.extend(own.iter().map(|_| at));
            plain.extend(own);
        }
        Self {
            folded: pages.iter().map(|page| names(page)).collect(),
            pages,
            plain,
            owners,
        }
    }

    /// The page id of character `n`.
    pub(super) fn id(&self, n: usize) -> Option<PageId> {
        self.pages.get(n).map(|page| page.id)
    }

    /// The characters `scene` names, in order of their first spot.
    pub(super) fn named_in(&self, scene: &Page) -> Vec<usize> {
        let body = scene.body.as_str();
        let mut spots: Vec<(usize, usize)> = Vec::new();
        for link in find_links(body) {
            for (who, (page, folded)) in self.pages.iter().zip(&self.folded).enumerate() {
                if page.id != scene.id && points_at(&link, page.id, folded) {
                    spots.push((link.start, who));
                }
            }
        }
        for mention in find_mentions(body, &self.plain) {
            if let Some(&who) = self.owners.get(mention.name)
                && self.id(who) != Some(scene.id)
            {
                spots.push((mention.start, who));
            }
        }
        spots.sort_unstable();
        let mut seen = BTreeSet::new();
        spots
            .into_iter()
            .filter_map(|(_, who)| seen.insert(who).then_some(who))
            .collect()
    }
}

/// The lanes: characters of `order` (indexes into the cast) with their lives.
pub(super) fn characters(
    state: &State,
    cast: &Cast<'_>,
    order: &[usize],
    calendar: &StoryCalendar,
) -> Vec<BoardCharacter> {
    order
        .iter()
        .filter_map(|&n| cast.pages.get(n))
        .map(|page| {
            let life = page.meta.story_date.clone();
            let born = life
                .as_ref()
                .map_or_else(String::new, |d| d.start.name(calendar));
            let died = life
                .as_ref()
                .and_then(|d| d.end.as_ref())
                .map_or_else(String::new, |end| end.name(calendar));
            BoardCharacter {
                page: state.summary(page),
                life,
                born,
                died,
            }
        })
        .collect()
}
