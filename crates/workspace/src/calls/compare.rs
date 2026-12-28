//! `snapshot.compare`, `snapshot.bring_back` and `snapshot.undo_bring_back` (ADR 0040).

use core::hash::{Hash as _, Hasher as _};
use std::hash::DefaultHasher;

use wa_api::{
    ApiError, BringBack, BroughtBack, CompareSnapshot, SaveBody, Saved, SnapshotCompared,
    UndoBringBack,
};
use wa_domain::{Comparison, PageId, PageMeta, Snapshot, SnapshotId, can_bring_back, count_words};

use super::history::info;
use super::pages;
use crate::backlinks;
use crate::ctx::Ctx;
use crate::state::{State, invalid};

/// A snapshot of `page` next to its text now, or next to another snapshot of it.
pub(crate) fn read(state: &State, call: &CompareSnapshot) -> Result<SnapshotCompared, ApiError> {
    let page = state.page(call.page)?;
    let mut earlier = find(state, call.page, call.snapshot)?;
    let mut later = None;
    if let Some(with) = call.with {
        let other = find(state, call.page, with)?;
        let first = (other.taken, other.id) < (earlier.taken, earlier.id);
        later = Some(if first { earlier } else { other });
        if first {
            earlier = other;
        }
    }
    let (meta, body) = later.map_or((&page.meta, &page.body), |it| (&it.meta, &it.body));
    let text = compared(state, &earlier.body, body);
    let trashed = page.meta.trashed.is_some();
    let back = if trashed || later.is_some() {
        Vec::new()
    } else {
        let passages = text.passages.iter().enumerate();
        passages
            .filter(|(_, passage)| can_bring_back(&earlier.body, body, passage))
            .map(|(index, _)| index)
            .collect()
    };
    Ok(SnapshotCompared {
        title: page.meta.title.clone(),
        trashed,
        earlier: info(earlier),
        later: later.map(info),
        words: count_words(body),
        title_was: (earlier.meta.title != meta.title).then(|| earlier.meta.title.clone()),
        details_differ: details_differ(&earlier.meta, meta),
        back,
        seen: seen(&earlier.body, body, &text),
        text,
    })
}

/// Snapshot `id`, if it is one of `page`.
fn find(state: &State, page: PageId, id: SnapshotId) -> Result<&Snapshot, ApiError> {
    let found = state.snapshots.get(&id).filter(|it| it.page == page);
    found.ok_or(ApiError::NotFound)
}

fn compared(state: &State, old: &str, new: &str) -> Comparison {
    wa_domain::compare(old, new, &|link| match backlinks::visible(state, link) {
        shown if shown.is_empty() => "(missing page)".to_owned(),
        shown => shown,
    })
}

/// Whether what a restore puts back besides title and text differs.
fn details_differ(was: &PageMeta, now: &PageMeta) -> bool {
    (was.status, &was.synopsis, &was.fields) != (now.status, &now.synopsis, &now.fields)
}

/// Names two texts and how they were compared: a page renamed since shows other words in a
/// link, so passages may be paired in another way. Never stored.
fn seen(old: &str, new: &str, text: &Comparison) -> String {
    let mut hasher = DefaultHasher::new();
    (old, new).hash(&mut hasher);
    for passage in &text.passages {
        for span in [passage.was, passage.now] {
            span.map(|span| (span.start, span.end)).hash(&mut hasher);
        }
    }
    format!("{:016x}", hasher.finish())
}

/// Puts a passage back through the ordinary text save, if both texts are still those shown.
pub(crate) fn bring_back(cx: &mut Ctx<'_>, call: &BringBack) -> Result<BroughtBack, ApiError> {
    let before = cx.state.live(call.page)?.body.clone();
    let old = &find(cx.state, call.page, call.snapshot)?.body;
    let text = compared(cx.state, old, &before);
    if seen(old, &before, &text) != call.seen {
        return Err(ApiError::Conflict);
    }
    let after = wa_domain::bring_back(old, &before, &text, call.passage)
        .ok_or_else(|| invalid("this passage cannot be brought back"))?;
    let undo = UndoBringBack {
        page: call.page,
        before,
        after,
    };
    let saved = save(cx, undo.page, &undo.before, &undo.after)?;
    Ok(BroughtBack { undo, saved })
}

/// Puts back the text from before, if the page still holds what the writer brought back.
pub(crate) fn undo(cx: &mut Ctx<'_>, call: &UndoBringBack) -> Result<Saved, ApiError> {
    if cx.state.live(call.page)?.body != call.after {
        return Err(ApiError::Conflict);
    }
    save(cx, call.page, &call.after, &call.before)
}

fn save(cx: &mut Ctx<'_>, id: PageId, base: &str, body: &str) -> Result<Saved, ApiError> {
    let call = SaveBody {
        id,
        body: body.to_owned(),
        base: base.to_owned(),
    };
    pages::save_body(cx, call)
}
