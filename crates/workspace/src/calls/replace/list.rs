//! `replace.find`: every place on the pages asked for, for the writer to tick.

use std::collections::BTreeSet;

use wa_api::{
    ApiError, FindToReplace, ReplaceList, ReplacePage, ReplaceSpot, ReplaceWhat, SpotAt, SpotDoubt,
    SpotHint, SpotPlace,
};
use wa_domain::{
    Behavior, Doubt, Finder, Hint, LinkTarget, Page, PageId, find_links, hint, is_hidden_kind,
};

use super::around::Around;
use super::page::{becomes, offset, parts};
use super::{finder, is_copy, seen};
use crate::calls::story::calendar;
use crate::calls::{facts, reading};
use crate::state::State;
use crate::text::{fold, title_key};

/// Lists the places, changing nothing.
pub(crate) fn list(state: &State, what: &ReplaceWhat) -> Result<ReplaceList, ApiError> {
    let finder = finder(what)?;
    let named = named(state, &finder);
    let ids: BTreeSet<PageId> = named.iter().map(|page| page.id).collect();
    let mut found = ReplaceList {
        named: named.iter().map(|page| state.summary(page)).collect(),
        ..ReplaceList::default()
    };
    let mut total = 0;
    for page in scope(state, what)? {
        let mut spots = spots(state, page, what, &finder);
        if is_copy(page) {
            found.copies += u32::from(!spots.is_empty());
            continue;
        }
        found.follow = found.follow.saturating_add(following(page, &ids));
        if spots.is_empty() {
            continue;
        }
        let room = FindToReplace::LIMIT - total;
        found.more |= spots.len() > room;
        spots.truncate(room);
        total += spots.len();
        if spots.is_empty() {
            continue;
        }
        let parent = page.meta.parent.and_then(|id| state.pages.get(&id));
        found.pages.push(ReplacePage {
            page: state.summary(page),
            under: parent.map(|above| above.meta.title.clone()),
            seen: seen(page),
            spots,
        });
    }
    Ok(found)
}

/// The pages to search: manuscript in order, then the wiki and notes by title if asked.
fn scope<'a>(state: &'a State, what: &ReplaceWhat) -> Result<Vec<&'a Page>, ApiError> {
    let ids = reading::ids(state, what.root)?;
    let mut pages: Vec<&Page> = ids.iter().filter_map(|id| state.pages.get(id)).collect();
    if what.wiki {
        let mut others: Vec<&Page> = others(state)
            .filter(|page| Some(page.id) != what.root)
            .collect();
        others.sort_by_cached_key(|page| title_key(page));
        pages.extend(others);
    }
    Ok(pages)
}

/// The live pages of the wiki, and notes.
fn others(state: &State) -> impl Iterator<Item = &Page> {
    state
        .pages
        .values()
        .filter(|page| page.meta.trashed.is_none() && !is_hidden_kind(&page.meta.kind))
        .filter(|page| {
            let behavior = state.behavior(&page.meta.kind);
            matches!(behavior, Behavior::Bible | Behavior::Note)
        })
}

/// The pages the words are a name of.
fn named<'a>(state: &'a State, finder: &Finder) -> Vec<&'a Page> {
    let mut named: Vec<&Page> = others(state)
        .filter(|page| !is_copy(page))
        .filter(|page| {
            let mut names = core::iter::once(&page.meta.title).chain(&page.meta.aliases);
            names.any(|name| finder.hits(name).iter().any(|hit| hit.doubt.is_none()))
        })
        .collect();
    named.sort_by_cached_key(|page| title_key(page));
    named
}

/// Links on `page` that show the title of one of `names`.
fn following(page: &Page, names: &BTreeSet<PageId>) -> u32 {
    if names.is_empty() {
        return 0;
    }
    let links = find_links(&page.body).into_iter();
    let shows_title = links.filter(|link| match (&link.target, &link.label) {
        (LinkTarget::Page(id), None) => names.contains(id),
        (LinkTarget::Page(_) | LinkTarget::Title(_), _) => false,
    });
    offset(shows_title.count())
}

/// The places on one page that would read differently.
fn spots(state: &State, page: &Page, what: &ReplaceWhat, finder: &Finder) -> Vec<ReplaceSpot> {
    let mut spots = Vec::new();
    for (place, text) in parts(state, page) {
        let hits = finder.hits(text);
        if hits.is_empty() {
            continue;
        }
        let around = Around::new(state, text);
        let linked = place == SpotPlace::Title && is_linked(state, text);
        for hit in hits {
            let new = becomes(what, text, &hit);
            let old = text.get(hit.at.clone()).unwrap_or_default();
            if new == old {
                continue;
            }
            let sides = around.sides(&hit.at);
            spots.push(ReplaceSpot {
                label: label(state, page, &place),
                excerpt: around.excerpt(&hit.at, &sides),
                comment: sides.comment,
                doubt: hit
                    .doubt
                    .or_else(|| {
                        let with = what.with.trim_matches(' ');
                        let is_new = finder.is_new(text, &hit.at, with);
                        is_new.then_some(Doubt::AlreadyNew)
                    })
                    .map(doubt)
                    .or_else(|| linked.then_some(SpotDoubt::LinkedTitle)),
                hint: hint(&sides.before, old, &new, &sides.after).map(advice),
                becomes: new,
                at: SpotAt {
                    place: place.clone(),
                    offset: offset(hit.at.start),
                },
            });
        }
    }
    spots
}

/// Whether a `[[Title]]` link somewhere uses this title.
fn is_linked(state: &State, title: &str) -> bool {
    let title = fold(title);
    let mut links = state.derived.outgoing();
    links.any(|(_, _, names)| names.contains(&title))
}

/// The label of the sheet field a place is in, with the date for what it becomes then.
fn label(state: &State, page: &Page, place: &SpotPlace) -> Option<String> {
    let name = |key| facts::label(state, &page.meta.kind, key);
    match place {
        SpotPlace::Field(key) => Some(name(key)),
        SpotPlace::Change(key, at) => {
            let changes = page.meta.field_changes.get(key)?;
            let change = changes.get(usize::try_from(*at).ok()?)?;
            let when = change.from.name(&calendar(state));
            Some(format!("{}, from {when}", name(key)))
        },
        SpotPlace::Title | SpotPlace::Synopsis | SpotPlace::Text => None,
    }
}

const fn doubt(doubt: Doubt) -> SpotDoubt {
    match doubt {
        Doubt::Compound => SpotDoubt::Compound,
        Doubt::Lowercase => SpotDoubt::Lowercase,
        Doubt::AlreadyNew => SpotDoubt::AlreadyNew,
    }
}

const fn advice(hint: Hint) -> SpotHint {
    match hint {
        Hint::Elision => SpotHint::Elision,
        Hint::Possessive => SpotHint::Possessive,
    }
}
