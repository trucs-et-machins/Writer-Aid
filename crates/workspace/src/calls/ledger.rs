//! `ledger.list` and the rules of setup and payoff marks (ADR 0025): a payoff names its
//! setup by id, so the setup's file never changes when it is paid off.

use std::collections::BTreeMap;

use wa_api::{ApiError, Ledger, LedgerEnd, LedgerSetup};
use wa_domain::{Mark, MarkId, MarkKind, MarkRecord, Page, PageId, builtin};

use super::reading::{chapter_of, is_trashed};
use crate::state::{State, invalid};
use crate::text::title_key;
use crate::tree;

/// Longest setup label, in bytes.
pub(crate) const MAX_LABEL: usize = 120;

/// Checks the story side of a new or changed mark: a setup needs a short label, a payoff
/// a live setup. Answers the setup a payoff pays off, `None` for every other kind.
pub(crate) fn check(
    state: &State,
    kind: MarkKind,
    note: &str,
    pays_off: Option<MarkId>,
) -> Result<Option<MarkId>, ApiError> {
    match kind {
        MarkKind::Setup if note.trim().is_empty() => Err(invalid("give the setup a short label")),
        MarkKind::Setup if note.trim().len() > MAX_LABEL => {
            Err(invalid("keep the label short, a few words"))
        },
        MarkKind::Payoff => match pays_off.and_then(|id| setup(state, id)) {
            Some(found) => Ok(Some(found.id)),
            None => Err(invalid("pick the setup this pays off")),
        },
        MarkKind::Setup
        | MarkKind::Fix
        | MarkKind::Cut
        | MarkKind::Check
        | MarkKind::Idea
        | MarkKind::Good => Ok(None),
    }
}

/// The live setup mark `id`.
pub(crate) fn setup(state: &State, id: MarkId) -> Option<&Mark> {
    match state.marks.get(&id) {
        Some(MarkRecord::Live(mark)) if mark.kind == MarkKind::Setup => Some(mark),
        Some(MarkRecord::Live(_) | MarkRecord::Gone(_)) | None => None,
    }
}

/// Where pages sit: their place in manuscript order and their chapter's number.
pub(crate) struct Places {
    /// Manuscript pages in binder order.
    pub(crate) order: BTreeMap<PageId, usize>,
    chapters: BTreeMap<PageId, u32>,
}

impl Places {
    /// Works out the binder order once.
    pub(crate) fn of(state: &State) -> Self {
        let mut ids = Vec::new();
        tree::flatten(&tree::binder(state), &mut ids);
        let is_chapter = |id: &&PageId| {
            state
                .pages
                .get(id)
                .is_some_and(|page| page.meta.kind.as_str() == builtin::CHAPTER)
        };
        let chapters = ids.iter().filter(is_chapter).copied().zip(1..).collect();
        let order = ids.into_iter().zip(0..).collect();
        Self { order, chapters }
    }

    /// The number of chapter `id` in the manuscript.
    pub(crate) fn chapter_number(&self, id: PageId) -> Option<u32> {
        self.chapters.get(&id).copied()
    }
}

/// The ledger: paid and open setups, then orphan payoffs.
pub(crate) fn list(state: &State) -> Ledger {
    let places = Places::of(state);
    let mut setups: BTreeMap<MarkId, (Sort, LedgerSetup)> = BTreeMap::new();
    let mut payoffs = Vec::new();
    for mark in shown(state) {
        let Some((sort, end)) = end_of(state, &places, mark) else {
            continue;
        };
        if mark.kind == MarkKind::Setup {
            let row = LedgerSetup {
                setup: end,
                payoffs: Vec::new(),
            };
            setups.insert(mark.id, (sort, row));
        } else {
            payoffs.push((sort, mark.pays_off, end));
        }
    }
    payoffs.sort_by(|a, b| a.0.cmp(&b.0));
    let mut ledger = Ledger::default();
    for (_, pays_off, end) in payoffs {
        match pays_off.and_then(|id| setups.get_mut(&id)) {
            Some((_, row)) => row.payoffs.push(end),
            None => ledger.orphans.push(end),
        }
    }
    let mut rows: Vec<(Sort, LedgerSetup)> = setups.into_values().collect();
    rows.sort_by(|a, b| a.0.cmp(&b.0));
    for (_, row) in rows {
        if row.payoffs.is_empty() {
            ledger.open.push(row);
        } else {
            ledger.paid.push(row);
        }
    }
    ledger
}

/// How ends sort: manuscript place, then page title, then place in the page.
type Sort = (usize, (String, PageId), (bool, Option<u32>), MarkId);

/// Live story marks.
fn shown(state: &State) -> impl Iterator<Item = &Mark> {
    state.marks.values().filter_map(|record| match record {
        MarkRecord::Live(mark) if mark.kind.is_story() => Some(&**mark),
        MarkRecord::Live(_) | MarkRecord::Gone(_) => None,
    })
}

/// The row of `mark` and where it sorts; `None` if its page is gone or in the trash.
fn end_of(state: &State, places: &Places, mark: &Mark) -> Option<(Sort, LedgerEnd)> {
    let page: &Page = state.pages.get(&mark.page)?;
    if is_trashed(state, page) {
        return None;
    }
    let chapter = chapter_of(state, page);
    let at = mark
        .anchor
        .locate(&page.body)
        .and_then(|at| u32::try_from(at.start).ok());
    let end = LedgerEnd {
        mark: mark.id,
        page: page.id,
        page_title: page.meta.title.clone(),
        chapter: chapter.and_then(|it| places.chapters.get(&it.id).copied()),
        chapter_title: chapter.map_or_else(String::new, |it| it.meta.title.clone()),
        quote: mark.anchor.quote.clone(),
        note: mark.note.clone(),
        at,
        conflict: mark.conflict,
    };
    let place = places.order.get(&page.id).copied().unwrap_or(usize::MAX);
    Some(((place, title_key(page), (at.is_none(), at), mark.id), end))
}
