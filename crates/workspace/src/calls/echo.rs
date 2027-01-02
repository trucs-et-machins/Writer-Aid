//! `echo.list` and `echo.show` (ADR 0044): phrases that come back in the manuscript, worked
//! out in memory from the text as it is now. Nothing is stored.

use std::collections::BTreeMap;

use wa_api::{
    ApiError, Echo, EchoChapter, EchoList, EchoPlace, EchoSpot, Excerpt, FindEchoes, ShowEchoes,
};
use wa_domain::{Behavior, FoundEcho, Page, PageId, echo_key, find_echoes, strip_comments};

use super::ledger::Places;
use super::mentions::plain_names;
use super::reading::{self, chapter_of, is_trashed};
use super::replace::around::Around;
use super::replace::is_copy;
use crate::state::State;

/// The phrases that come back, strongest first, at most [`FindEchoes::LIMIT`].
pub(crate) fn list(state: &State) -> Result<EchoList, ApiError> {
    let ids = reading::ids(state, None)?;
    let pages: Vec<&Page> = ids
        .iter()
        .filter_map(|id| state.pages.get(id))
        .filter(|page| !is_copy(page))
        .collect();
    let bodies: Vec<&str> = pages.iter().map(|page| page.body.as_str()).collect();
    let mut found = find_echoes(&bodies, &names(state));
    let more = found.len() > FindEchoes::LIMIT;
    found.truncate(FindEchoes::LIMIT);
    let places = Places::of(state);
    let homes: Vec<Home<'_>> = pages
        .iter()
        .map(|page| Home::of(state, &places, page))
        .collect();
    let echoes = found.into_iter().map(|it| echo(it, &pages, &homes));
    Ok(EchoList {
        echoes: echoes.collect(),
        more,
    })
}

/// The places asked for that still say the phrase, each in its sentence.
pub(crate) fn show(state: &State, call: &ShowEchoes) -> Vec<EchoPlace> {
    let mut texts = BTreeMap::new();
    call.spots
        .iter()
        .filter_map(|spot| place(state, &mut texts, &call.key, spot))
        .collect()
}

/// The titles and aliases of the wiki's live pages, which are no echo.
fn names(state: &State) -> Vec<String> {
    state
        .pages
        .values()
        .filter(|page| state.behavior(&page.meta.kind) == Behavior::Bible)
        .filter(|page| !is_trashed(state, page))
        .flat_map(plain_names)
        .collect()
}

/// Where a page stands: its chapter, or itself when outside every chapter.
struct Home<'a> {
    id: PageId,
    number: Option<u32>,
    title: &'a str,
}

impl<'a> Home<'a> {
    fn of(state: &'a State, places: &Places, page: &'a Page) -> Self {
        let chapter = chapter_of(state, page);
        let at = chapter.unwrap_or(page);
        Self {
            id: at.id,
            number: chapter.and_then(|it| places.chapters.get(&it.id).copied()),
            title: &at.meta.title,
        }
    }
}

/// One phrase as the screen lists it: its places and the chapters that hold them.
fn echo(found: FoundEcho, pages: &[&Page], homes: &[Home<'_>]) -> Echo {
    let mut chapters: Vec<(PageId, EchoChapter)> = Vec::new();
    let mut spots = Vec::new();
    for at in found.places {
        let (Some(page), Some(home)) = (pages.get(at.body), homes.get(at.body)) else {
            continue;
        };
        spots.push(EchoSpot {
            page: page.id,
            at: offset(at.at.start),
            len: offset(at.at.len()),
        });
        match chapters.iter_mut().find(|(id, _)| *id == home.id) {
            Some((_, chapter)) => chapter.count = chapter.count.saturating_add(1),
            None => chapters.push((
                home.id,
                EchoChapter {
                    number: home.number,
                    title: home.title.to_owned(),
                    count: 1,
                },
            )),
        }
    }
    Echo {
        key: found.key,
        phrase: found.phrase,
        nearest: offset(found.nearest),
        chapters: chapters.into_iter().map(|(_, chapter)| chapter).collect(),
        spots,
    }
}

/// The place at `spot`, unless its page is gone or trashed, or no longer says `key` there.
fn place<'a>(
    state: &'a State,
    texts: &mut BTreeMap<PageId, Around<'a>>,
    key: &str,
    spot: &EchoSpot,
) -> Option<EchoPlace> {
    let page = state.pages.get(&spot.page)?;
    if is_trashed(state, page) {
        return None;
    }
    let start = usize::try_from(spot.at).ok()?;
    let at = start..start.checked_add(usize::try_from(spot.len).ok()?)?;
    page.body.get(at.clone())?;
    if echo_key(&page.body, at.clone()).as_deref() != Some(key) {
        return None;
    }
    let around = texts
        .entry(page.id)
        .or_insert_with(|| Around::new(state, &page.body));
    let excerpt = excerpt(around, &at)?;
    let parent = page.meta.parent.and_then(|id| state.pages.get(&id));
    Some(EchoPlace {
        page: state.summary(page),
        under: parent.map(|above| above.meta.title.clone()),
        at: spot.at,
        excerpt,
    })
}

/// The sentence around `at`; `None` when the place is inside a comment, which never shows.
fn excerpt(around: &Around<'_>, at: &core::ops::Range<usize>) -> Option<Excerpt> {
    let whole = around.whole_links(at);
    let sides = around.sides(&whole);
    if sides.comment {
        return None;
    }
    let mut excerpt = around.excerpt(&whole, &sides);
    excerpt.found = strip_comments(&excerpt.found);
    Some(excerpt)
}

fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}
